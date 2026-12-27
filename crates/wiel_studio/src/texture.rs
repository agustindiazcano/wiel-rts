//! Pure-Rust reference-image texture & vertex-color projector for untextured `.glb` meshes
//! (such as geometry-only neural outputs from TripoSG).
//!
//! Automatically detects the mesh's side-profile plane, aligns left/right orientation against
//! the reference photo's silhouette, strips and edge-bleeds the studio background, bakes an
//! embedded PNG `baseColorTexture` + `TEXCOORD_0`, and writes linear `COLOR_0` + smooth `NORMAL`
//! attributes so both `wiel_studio` (textured PBR) and `wiel-rts` (`MODEL SHOWCASE` vertex color)
//! render crisp photorealistic materials with zero GPU/Colab cost.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::Path;

use glam::{Mat4, Vec3, Vec4};
use gltf_json::validation::Checked::Valid;
use gltf_json as json;
use image::{ImageFormat, Rgba, RgbaImage};
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct ProjectTextureConfig {
    pub material_name: String,
    pub metallic: f32,
    pub roughness: f32,
    pub flip_u: bool,
    pub tex_max_dim: u32,
    pub repair: bool,
}

impl Default for ProjectTextureConfig {
    fn default() -> Self {
        Self {
            material_name: "gunmetal_steel".to_string(),
            metallic: 0.48,
            roughness: 0.36,
            flip_u: false,
            tex_max_dim: 512,
            repair: false,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ProjectTextureReport {
    pub input_mesh: String,
    pub reference_image: String,
    pub output_glb: String,
    pub vertices: usize,
    pub triangles: usize,
    pub profile_axes: [String; 2],
    pub auto_flipped_u: bool,
    pub texture_size: [u32; 2],
    pub fg_bbox_px: [u32; 4],
    pub material_name: String,
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Load and bake world transforms of all triangle primitives from a `.glb` / `.gltf`.
fn load_baked_mesh(path: &Path) -> Result<(Vec<Vec3>, Vec<Vec3>, Vec<u32>), String> {
    let (doc, buffers, _) = gltf::import(path).map_err(|e| format!("Failed to import {}: {e}", path.display()))?;

    let mut positions: Vec<Vec3> = Vec::new();
    let mut normals: Vec<Vec3> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut had_any_normals = false;

    fn walk(
        node: gltf::Node<'_>,
        parent: Mat4,
        buffers: &[gltf::buffer::Data],
        positions: &mut Vec<Vec3>,
        normals: &mut Vec<Vec3>,
        indices: &mut Vec<u32>,
        had_any_normals: &mut bool,
    ) {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        let normal_mat = world.inverse().transpose();

        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(pos_iter) = reader.read_positions() else { continue };
                let base = positions.len() as u32;
                let prim_pos: Vec<Vec3> = pos_iter.map(|p| world.transform_point3(Vec3::from_array(p))).collect();
                if prim_pos.is_empty() {
                    continue;
                }
                let prim_nrm: Vec<Vec3> = if let Some(n_iter) = reader.read_normals() {
                    *had_any_normals = true;
                    n_iter
                        .map(|n| (normal_mat * Vec4::new(n[0], n[1], n[2], 0.0)).truncate().normalize_or(Vec3::Y))
                        .collect()
                } else {
                    vec![Vec3::ZERO; prim_pos.len()]
                };
                let prim_idx: Vec<u32> = if let Some(idx_iter) = reader.read_indices() {
                    idx_iter.into_u32().collect()
                } else {
                    (0..prim_pos.len() as u32).collect()
                };

                positions.extend_from_slice(&prim_pos);
                normals.extend_from_slice(&prim_nrm);
                for tri in prim_idx.chunks_exact(3) {
                    let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if a < prim_pos.len() && b < prim_pos.len() && c < prim_pos.len() {
                        indices.push(base + tri[0]);
                        indices.push(base + tri[1]);
                        indices.push(base + tri[2]);
                    }
                }
            }
        }

        for child in node.children() {
            walk(child, world, buffers, positions, normals, indices, had_any_normals);
        }
    }

    if let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) {
        for node in scene.nodes() {
            walk(node, Mat4::IDENTITY, &buffers, &mut positions, &mut normals, &mut indices, &mut had_any_normals);
        }
    }

    if positions.is_empty() || indices.is_empty() {
        return Err("Input GLB contains no triangle geometry".to_string());
    }

    // Recompute smooth area-weighted vertex normals whenever NORMAL was absent or zeroed.
    if !had_any_normals || normals.iter().any(|n| n.length_squared() < 1e-6) {
        let mut accum = vec![Vec3::ZERO; positions.len()];
        for tri in indices.chunks_exact(3) {
            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let fnrm = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
            accum[a] += fnrm;
            accum[b] += fnrm;
            accum[c] += fnrm;
        }
        for (dst, acc) in normals.iter_mut().zip(accum.into_iter()) {
            *dst = acc.normalize_or(Vec3::Y);
        }
    }

    Ok((positions, normals, indices))
}

/// Segment studio background, crop tight to foreground, and bleed foreground colors outward
/// into background pixels so silhouette edges never sample white/gray background pixels.
fn prepare_foreground_texture(img: &RgbaImage, max_dim: u32) -> Result<(RgbaImage, [u32; 4], f32), String> {
    let (w, h) = img.dimensions();
    if w < 4 || h < 4 {
        return Err("Reference image is too small".to_string());
    }

    // Estimate background color from the 4 corners (4x4 patches)
    let mut bg = [0.0_f64; 3];
    let mut bg_n = 0.0_f64;
    let corners = [(0, 0), (w - 4, 0), (0, h - 4), (w - 4, h - 4)];
    for (cx, cy) in corners {
        for dy in 0..4 {
            for dx in 0..4 {
                let p = img.get_pixel(cx + dx, cy + dy);
                bg[0] += p[0] as f64;
                bg[1] += p[1] as f64;
                bg[2] += p[2] as f64;
                bg_n += 1.0;
            }
        }
    }
    let bg_rgb = [(bg[0] / bg_n) as f32, (bg[1] / bg_n) as f32, (bg[2] / bg_n) as f32];

    let mut mask = vec![false; (w * h) as usize];
    let mut min_x = w;
    let mut min_y = h;
    let mut max_x = 0_u32;
    let mut max_y = 0_u32;

    for y in 0..h {
        for x in 0..w {
            let p = img.get_pixel(x, y);
            let dr = p[0] as f32 - bg_rgb[0];
            let dg = p[1] as f32 - bg_rgb[1];
            let db = p[2] as f32 - bg_rgb[2];
            let dist = (dr * dr + dg * dg + db * db).sqrt();
            let is_fg = p[3] > 128 && dist > 38.0;
            if is_fg {
                mask[(y * w + x) as usize] = true;
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }

    // Erode foreground mask inward by 2 pixels so anti-aliased white studio halo pixels
    // along silhouette edges are excluded before edge-bleeding.
    for _ in 0..2 {
        let prev = mask.clone();
        for y in 1..(h - 1) {
            for x in 1..(w - 1) {
                let idx = (y * w + x) as usize;
                if !prev[idx] {
                    continue;
                }
                if !prev[((y - 1) * w + x) as usize]
                    || !prev[((y + 1) * w + x) as usize]
                    || !prev[(y * w + (x - 1)) as usize]
                    || !prev[(y * w + (x + 1)) as usize]
                {
                    mask[idx] = false;
                }
            }
        }
    }

    if min_x >= max_x || min_y >= max_y {
        return Err("Could not detect foreground subject in reference image".to_string());
    }

    let cw = max_x - min_x + 1;
    let ch = max_y - min_y + 1;

    // Compute normalized horizontal centroid [0..1] of the bottom 35% of the foreground
    // (used to auto-align grip/wheel/feet left-vs-right orientation with the 3D mesh).
    let bot_y_start = min_y + ((ch as f32) * 0.65) as u32;
    let mut bot_sum_x = 0.0_f64;
    let mut bot_count = 0.0_f64;
    for y in bot_y_start..=max_y {
        for x in min_x..=max_x {
            if mask[(y * w + x) as usize] {
                bot_sum_x += (x - min_x) as f64 / cw.max(1) as f64;
                bot_count += 1.0;
            }
        }
    }
    let img_bottom_u_centroid = if bot_count > 0.0 {
        (bot_sum_x / bot_count) as f32
    } else {
        0.5
    };

    // Crop and resize to target dimensions while preserving foreground mask
    let scale = (max_dim as f32 / cw.max(ch) as f32).min(1.0);
    let tw = ((cw as f32 * scale).round() as u32).max(16);
    let th = ((ch as f32 * scale).round() as u32).max(16);

    let mut out = RgbaImage::new(tw, th);
    let mut out_mask = vec![false; (tw * th) as usize];

    for ty in 0..th {
        let sy = min_y + ((ty as f32 + 0.5) / th as f32 * ch as f32).floor().min((ch - 1) as f32) as u32;
        for tx in 0..tw {
            let sx = min_x + ((tx as f32 + 0.5) / tw as f32 * cw as f32).floor().min((cw - 1) as f32) as u32;
            let p = *img.get_pixel(sx, sy);
            out.put_pixel(tx, ty, Rgba([p[0], p[1], p[2], 255]));
            out_mask[(ty * tw + tx) as usize] = mask[(sy * w + sx) as usize];
        }
    }

    // Bleed foreground pixels outward into background pixels (32 iterations covers any silhouette margin)
    for _ in 0..32 {
        let prev = out.clone();
        let prev_mask = out_mask.clone();
        let mut filled_any = false;
        for y in 0..th {
            for x in 0..tw {
                let idx = (y * tw + x) as usize;
                if prev_mask[idx] {
                    continue;
                }
                let mut sum = [0_u32; 3];
                let mut cnt = 0_u32;
                for dy in -1_i32..=1 {
                    for dx in -1_i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0 && ny >= 0 && (nx as u32) < tw && (ny as u32) < th {
                            let nidx = (ny as u32 * tw + nx as u32) as usize;
                            if prev_mask[nidx] {
                                let np = prev.get_pixel(nx as u32, ny as u32);
                                sum[0] += np[0] as u32;
                                sum[1] += np[1] as u32;
                                sum[2] += np[2] as u32;
                                cnt += 1;
                            }
                        }
                    }
                }
                if cnt > 0 {
                    out.put_pixel(
                        x,
                        y,
                        Rgba([(sum[0] / cnt) as u8, (sum[1] / cnt) as u8, (sum[2] / cnt) as u8, 255]),
                    );
                    out_mask[idx] = true;
                    filled_any = true;
                }
            }
        }
        if !filled_any {
            break;
        }
    }

    Ok((out, [min_x, min_y, max_x, max_y], img_bottom_u_centroid))
}

fn sample_bilinear_linear_rgb(img: &RgbaImage, u: f32, v: f32) -> [f32; 3] {
    let (w, h) = img.dimensions();
    let fx = (u.clamp(0.0, 1.0) * (w - 1) as f32).clamp(0.0, (w - 1) as f32);
    let fy = (v.clamp(0.0, 1.0) * (h - 1) as f32).clamp(0.0, (h - 1) as f32);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;

    let p00 = img.get_pixel(x0, y0);
    let p10 = img.get_pixel(x1, y0);
    let p01 = img.get_pixel(x0, y1);
    let p11 = img.get_pixel(x1, y1);

    let mut out = [0.0_f32; 3];
    for c in 0..3 {
        let top = p00[c] as f32 * (1.0 - tx) + p10[c] as f32 * tx;
        let bot = p01[c] as f32 * (1.0 - tx) + p11[c] as f32 * tx;
        let srgb = (top * (1.0 - ty) + bot * ty) / 255.0;
        out[c] = srgb_to_linear(srgb);
    }
    out
}

fn pad4(buf: &mut Vec<u8>, fill: u8) {
    while buf.len() % 4 != 0 {
        buf.push(fill);
    }
}

fn pack_textured_glb(
    positions: &[Vec3],
    normals: &[Vec3],
    uvs: &[[f32; 2]],
    colors: &[[f32; 3]],
    indices: &[u32],
    png_bytes: &[u8],
    cfg: &ProjectTextureConfig,
) -> Result<Vec<u8>, String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<json::buffer::View> = Vec::new();
    let mut accessors: Vec<json::Accessor> = Vec::new();

    // 0: POSITION
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    let pos_off = bin.len();
    for &p in positions {
        min_p = min_p.min(p);
        max_p = max_p.max(p);
        for c in p.to_array() {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let pos_len = bin.len() - pos_off;
    pad4(&mut bin, 0);
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(pos_len as u64),
        byte_offset: Some(json::validation::USize64(pos_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(0)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(positions.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Vec3),
        min: Some(serde_json::json!(min_p.to_array())),
        max: Some(serde_json::json!(max_p.to_array())),
        name: None,
        normalized: false,
        sparse: None,
    });

    // 1: NORMAL
    let nrm_off = bin.len();
    for &n in normals {
        for c in n.normalize_or(Vec3::Y).to_array() {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let nrm_len = bin.len() - nrm_off;
    pad4(&mut bin, 0);
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(nrm_len as u64),
        byte_offset: Some(json::validation::USize64(nrm_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(1)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(normals.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Vec3),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });

    // 2: TEXCOORD_0
    let uv_off = bin.len();
    for uv in uvs {
        bin.extend_from_slice(&uv[0].to_le_bytes());
        bin.extend_from_slice(&uv[1].to_le_bytes());
    }
    let uv_len = bin.len() - uv_off;
    pad4(&mut bin, 0);
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(uv_len as u64),
        byte_offset: Some(json::validation::USize64(uv_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(2)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(uvs.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Vec2),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });

    // 3: COLOR_0 (VEC3 linear f32)
    let col_off = bin.len();
    for c in colors {
        bin.extend_from_slice(&c[0].to_le_bytes());
        bin.extend_from_slice(&c[1].to_le_bytes());
        bin.extend_from_slice(&c[2].to_le_bytes());
    }
    let col_len = bin.len() - col_off;
    pad4(&mut bin, 0);
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(col_len as u64),
        byte_offset: Some(json::validation::USize64(col_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(3)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(colors.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Vec3),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });

    // 4: INDICES (u32)
    let idx_off = bin.len();
    for &i in indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let idx_len = bin.len() - idx_off;
    pad4(&mut bin, 0);
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(idx_len as u64),
        byte_offset: Some(json::validation::USize64(idx_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ElementArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(4)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(indices.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::U32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Scalar),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });

    // 5: Embedded PNG image buffer view
    let img_off = bin.len();
    bin.extend_from_slice(png_bytes);
    let img_len = bin.len() - img_off;
    pad4(&mut bin, 0);
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(img_len as u64),
        byte_offset: Some(json::validation::USize64(img_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: Some("projected_albedo_png".to_string()),
        target: None,
    });

    let mut attributes = BTreeMap::new();
    attributes.insert(Valid(json::mesh::Semantic::Positions), json::Index::new(0));
    attributes.insert(Valid(json::mesh::Semantic::Normals), json::Index::new(1));
    attributes.insert(Valid(json::mesh::Semantic::TexCoords(0)), json::Index::new(2));
    attributes.insert(Valid(json::mesh::Semantic::Colors(0)), json::Index::new(3));

    let root = json::Root {
        asset: json::Asset {
            generator: Some("wiel_studio texture projector".to_string()),
            version: "2.0".to_string(),
            ..Default::default()
        },
        buffers: vec![json::Buffer {
            byte_length: json::validation::USize64(bin.len() as u64),
            extensions: Default::default(),
            extras: Default::default(),
            name: None,
            uri: None,
        }],
        buffer_views: views,
        accessors,
        images: vec![json::Image {
            buffer_view: Some(json::Index::new(5)),
            mime_type: Some(json::image::MimeType("image/png".to_string())),
            name: Some("projected_albedo".to_string()),
            uri: None,
            extensions: Default::default(),
            extras: Default::default(),
        }],
        textures: vec![json::Texture {
            name: Some("projected_albedo_tex".to_string()),
            sampler: None,
            source: json::Index::new(0),
            extensions: Default::default(),
            extras: Default::default(),
        }],
        materials: vec![json::Material {
            name: Some(cfg.material_name.clone()),
            pbr_metallic_roughness: json::material::PbrMetallicRoughness {
                base_color_factor: json::material::PbrBaseColorFactor([1.0, 1.0, 1.0, 1.0]),
                base_color_texture: Some(json::texture::Info {
                    index: json::Index::new(0),
                    tex_coord: 0,
                    extensions: Default::default(),
                    extras: Default::default(),
                }),
                metallic_factor: json::material::StrengthFactor(cfg.metallic.clamp(0.0, 1.0)),
                roughness_factor: json::material::StrengthFactor(cfg.roughness.clamp(0.04, 1.0)),
                metallic_roughness_texture: None,
                extensions: Default::default(),
                extras: Default::default(),
            },
            ..Default::default()
        }],
        meshes: vec![json::Mesh {
            name: Some("textured_mesh".to_string()),
            primitives: vec![json::mesh::Primitive {
                attributes,
                indices: Some(json::Index::new(4)),
                material: Some(json::Index::new(0)),
                mode: Valid(json::mesh::Mode::Triangles),
                targets: None,
                extensions: Default::default(),
                extras: Default::default(),
            }],
            weights: None,
            extensions: Default::default(),
            extras: Default::default(),
        }],
        nodes: vec![json::Node {
            name: Some("textured_root".to_string()),
            mesh: Some(json::Index::new(0)),
            ..Default::default()
        }],
        scenes: vec![json::Scene {
            name: Some("StudioScene".to_string()),
            nodes: vec![json::Index::new(0)],
            extensions: Default::default(),
            extras: Default::default(),
        }],
        scene: Some(json::Index::new(0)),
        ..Default::default()
    };

    let mut json_bytes = serde_json::to_vec(&root).map_err(|e| format!("glTF JSON error: {e}"))?;
    pad4(&mut json_bytes, b' ');
    pad4(&mut bin, 0);

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2_u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534A_u32.to_le_bytes()); // JSON
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E4942_u32.to_le_bytes()); // BIN
    glb.extend_from_slice(&bin);
    Ok(glb)
}

/// Project a reference studio photo onto an untextured `.glb` mesh, writing `NORMAL`,
/// `TEXCOORD_0`, `COLOR_0` (linear RGB for `wiel-rts` vertex-color rendering), and an embedded
/// PNG `baseColorTexture` for PBR viewers.
pub fn project_reference_texture(
    mesh_path: &Path,
    image_path: &Path,
    out_path: &Path,
    cfg: &ProjectTextureConfig,
) -> Result<ProjectTextureReport, String> {
    let (mut positions, mut normals, mut indices) = load_baked_mesh(mesh_path)?;
    if cfg.repair {
        let mut rmesh = crate::repair::RepairableMesh {
            positions,
            normals,
            uvs: Vec::new(),
            colors: Vec::new(),
            has_uvs: false,
            has_colors: false,
            indices,
        };
        crate::repair::repair_mesh_data(&mut rmesh, &crate::repair::RepairConfig::default());
        positions = rmesh.positions;
        normals = rmesh.normals;
        indices = rmesh.indices;
    }

    let mut bmin = Vec3::splat(f32::INFINITY);
    let mut bmax = Vec3::splat(f32::NEG_INFINITY);
    for &p in &positions {
        bmin = bmin.min(p);
        bmax = bmax.max(p);
    }
    let ext = (bmax - bmin).max(Vec3::splat(1e-5));

    // Side-profile plane: Y is always vertical (v), and whichever of X or Z is wider is horizontal (u).
    let u_axis = if ext.x >= ext.z { 0usize } else { 2usize };
    let v_axis = 1usize;
    let axis_names = ["X", "Y", "Z"];

    let src_img = image::open(image_path)
        .map_err(|e| format!("Failed to open reference image {}: {e}", image_path.display()))?
        .to_rgba8();
    let (tex_img, fg_bbox_px, img_bottom_u_centroid) = prepare_foreground_texture(&src_img, cfg.tex_max_dim)?;

    // Auto-align left/right orientation by comparing the bottom-35% horizontal centroid of the mesh
    // against the bottom-35% horizontal centroid of the foreground photo.
    let bot_y_thresh = bmin[v_axis] + ext[v_axis] * 0.35;
    let mut mesh_bot_sum_u = 0.0_f64;
    let mut mesh_bot_cnt = 0.0_f64;
    for &p in &positions {
        if p[v_axis] <= bot_y_thresh {
            mesh_bot_sum_u += ((p[u_axis] - bmin[u_axis]) / ext[u_axis]) as f64;
            mesh_bot_cnt += 1.0;
        }
    }
    let mesh_bottom_u_centroid = if mesh_bot_cnt > 0.0 {
        (mesh_bot_sum_u / mesh_bot_cnt) as f32
    } else {
        0.5
    };
    let auto_flip = (mesh_bottom_u_centroid - 0.5) * (img_bottom_u_centroid - 0.5) < 0.0;
    let do_flip = auto_flip ^ cfg.flip_u;

    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(positions.len());
    let mut colors: Vec<[f32; 3]> = Vec::with_capacity(positions.len());
    for &p in &positions {
        let mut u = ((p[u_axis] - bmin[u_axis]) / ext[u_axis]).clamp(0.002, 0.998);
        if do_flip {
            u = 1.0 - u;
        }
        let v = (1.0 - (p[v_axis] - bmin[v_axis]) / ext[v_axis]).clamp(0.002, 0.998);
        uvs.push([u, v]);
        colors.push(sample_bilinear_linear_rgb(&tex_img, u, v));
    }

    let mut png_bytes = Vec::new();
    tex_img
        .write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png)
        .map_err(|e| format!("Failed to encode projected PNG: {e}"))?;

    let glb_bytes = pack_textured_glb(&positions, &normals, &uvs, &colors, &indices, &png_bytes, cfg)?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(out_path, &glb_bytes)
        .map_err(|e| format!("Failed to write {}: {e}", out_path.display()))?;

    Ok(ProjectTextureReport {
        input_mesh: mesh_path.display().to_string(),
        reference_image: image_path.display().to_string(),
        output_glb: out_path.display().to_string(),
        vertices: positions.len(),
        triangles: indices.len() / 3,
        profile_axes: [axis_names[u_axis].to_string(), axis_names[v_axis].to_string()],
        auto_flipped_u: do_flip,
        texture_size: [tex_img.width(), tex_img.height()],
        fg_bbox_px,
        material_name: cfg.material_name.clone(),
    })
}
