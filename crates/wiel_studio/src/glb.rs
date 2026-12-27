//! Native deterministic binary glTF 2.0 (`.glb`) packer built on `gltf-json`, plus multi-part
//! parametric sample builders for all 8 hero showcase bays so agents and users can test the full
//! export -> validate -> hot-reload pipeline immediately.

use std::collections::BTreeMap;
use std::path::Path;

use glam::{Mat4, Vec3};
use gltf_json as json;
use json::validation::Checked::Valid;
use json::Index;

use crate::anim::{AnimClipData, TrackProperty};
use crate::geom::{make_capsule, make_lathe, make_loft};
use crate::ir::{AssetCategory, AssetIr, AssetMeta, GlassPbr, JointSpec, LoftSection, MaterialSpec, MeshSource, PartNode};
use crate::mesh_ops::{csg_boolean, subdivide_loop};

pub const HERO_BAYS: [&str; 8] = [
    "lapd_officer_f",
    "us_sheriff_m",
    "brown_horse",
    "lapd_cruiser",
    "uh1_huey",
    "revolver",
    "desert_eagle",
    "shotgun",
];

#[derive(Clone, Debug)]
pub struct TriMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// Builds a closed, outward-wound manifold box centered in XZ and grounded at Y=0..size.y
/// (or centered around origin when `centered_y` is true) with clean per-face UVs.
pub fn make_box(size: [f32; 3], centered_y: bool) -> TriMesh {
    let hx = size[0] * 0.5;
    let hz = size[2] * 0.5;
    let (y0, y1) = if centered_y {
        (-size[1] * 0.5, size[1] * 0.5)
    } else {
        (0.0, size[1])
    };
    let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
        // +Z front
        ([[-hx, y0, hz], [hx, y0, hz], [hx, y1, hz], [-hx, y1, hz]], [0.0, 0.0, 1.0]),
        // -Z back
        ([[hx, y0, -hz], [-hx, y0, -hz], [-hx, y1, -hz], [hx, y1, -hz]], [0.0, 0.0, -1.0]),
        // +X right
        ([[hx, y0, hz], [hx, y0, -hz], [hx, y1, -hz], [hx, y1, hz]], [1.0, 0.0, 0.0]),
        // -X left
        ([[-hx, y0, -hz], [-hx, y0, hz], [-hx, y1, hz], [-hx, y1, -hz]], [-1.0, 0.0, 0.0]),
        // +Y top
        ([[-hx, y1, hz], [hx, y1, hz], [hx, y1, -hz], [-hx, y1, -hz]], [0.0, 1.0, 0.0]),
        // -Y bottom
        ([[-hx, y0, -hz], [hx, y0, -hz], [hx, y0, hz], [-hx, y0, hz]], [0.0, -1.0, 0.0]),
    ];
    let quad_uv: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for (quad, n) in faces {
        let base = positions.len() as u32;
        positions.extend_from_slice(&quad);
        normals.extend_from_slice(&[n; 4]);
        uvs.extend_from_slice(&quad_uv);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    TriMesh { positions, normals, uvs, indices }
}

/// Builds a closed, outward-wound manifold tapered frustum grounded at `y = 0..height`.
/// Used for sloped car windshields/greenhouses, beveled hoods, and helicopter canopies.
pub fn make_frustum(bottom_size: [f32; 2], top_size: [f32; 2], height: f32, top_offset_xz: [f32; 2]) -> TriMesh {
    let (bx, bz) = (bottom_size[0] * 0.5, bottom_size[1] * 0.5);
    let (tx, tz) = (top_size[0] * 0.5, top_size[1] * 0.5);
    let (ox, oz) = (top_offset_xz[0], top_offset_xz[1]);

    let b_fl = [-bx, 0.0, bz];
    let b_fr = [bx, 0.0, bz];
    let b_br = [bx, 0.0, -bz];
    let b_bl = [-bx, 0.0, -bz];

    let t_fl = [ox - tx, height, oz + tz];
    let t_fr = [ox + tx, height, oz + tz];
    let t_br = [ox + tx, height, oz - tz];
    let t_bl = [ox - tx, height, oz - tz];

    let quads: [[[f32; 3]; 4]; 6] = [
        [b_fl, b_fr, t_fr, t_fl], // +Z front slope
        [b_br, b_bl, t_bl, t_br], // -Z rear slope
        [b_fr, b_br, t_br, t_fr], // +X right slope
        [b_bl, b_fl, t_fl, t_bl], // -X left slope
        [t_fl, t_fr, t_br, t_bl], // +Y top
        [b_bl, b_br, b_fr, b_fl], // -Y bottom
    ];
    let quad_uv: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let mut positions = Vec::with_capacity(24);
    let mut normals = Vec::with_capacity(24);
    let mut uvs = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for quad in quads {
        let p0 = Vec3::from_array(quad[0]);
        let p1 = Vec3::from_array(quad[1]);
        let p2 = Vec3::from_array(quad[2]);
        let n = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Y).to_array();
        let base = positions.len() as u32;
        positions.extend_from_slice(&quad);
        normals.extend_from_slice(&[n; 4]);
        uvs.extend_from_slice(&quad_uv);
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    TriMesh { positions, normals, uvs, indices }
}

/// Builds a closed, outward-wound manifold cylinder along Y (`y = 0..height`, or centered if `centered_y`).
pub fn make_cylinder(radius: f32, height: f32, segments: u32, centered_y: bool) -> TriMesh {
    let segs = segments.max(6);
    let (y0, y1) = if centered_y { (-height * 0.5, height * 0.5) } else { (0.0, height) };
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    // Side quads
    for i in 0..segs {
        let u0 = i as f32 / segs as f32;
        let u1 = (i + 1) as f32 / segs as f32;
        let a0 = u0 * std::f32::consts::TAU;
        let a1 = u1 * std::f32::consts::TAU;
        let (c0, s0) = (a0.cos(), a0.sin());
        let (c1, s1) = (a1.cos(), a1.sin());
        let base = positions.len() as u32;
        positions.push([radius * c0, y0, radius * s0]);
        positions.push([radius * c1, y0, radius * s1]);
        positions.push([radius * c1, y1, radius * s1]);
        positions.push([radius * c0, y1, radius * s0]);
        normals.push([c0, 0.0, s0]);
        normals.push([c1, 0.0, s1]);
        normals.push([c1, 0.0, s1]);
        normals.push([c0, 0.0, s0]);
        uvs.push([u0, 1.0]);
        uvs.push([u1, 1.0]);
        uvs.push([u1, 0.0]);
        uvs.push([u0, 0.0]);
        // Outward winding for +Y axis cylinder (CCW from outside)
        indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    }

    // Top cap (+Y)
    let top_center = positions.len() as u32;
    positions.push([0.0, y1, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        positions.push([radius * a.cos(), y1, radius * a.sin()]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
    }
    for i in 0..segs {
        let next = (i + 1) % segs;
        indices.extend_from_slice(&[top_center, top_center + 1 + next, top_center + 1 + i]);
    }

    // Bottom cap (-Y)
    let bot_center = positions.len() as u32;
    positions.push([0.0, y0, 0.0]);
    normals.push([0.0, -1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
        positions.push([radius * a.cos(), y0, radius * a.sin()]);
        normals.push([0.0, -1.0, 0.0]);
        uvs.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
    }
    for i in 0..segs {
        let next = (i + 1) % segs;
        indices.extend_from_slice(&[bot_center, bot_center + 1 + i, bot_center + 1 + next]);
    }

    TriMesh { positions, normals, uvs, indices }
}

fn compile_mesh_source(src: &MeshSource) -> TriMesh {
    match src {
        MeshSource::ParametricBox { size } => make_box(*size, false),
        MeshSource::ParametricFrustum { bottom_size, top_size, height, top_offset_xz } => {
            make_frustum(*bottom_size, *top_size, *height, *top_offset_xz)
        }
        MeshSource::ParametricCylinder { radius, height, segments } => make_cylinder(*radius, *height, *segments, true),
        MeshSource::ParametricLathe { profile, segments } => make_lathe(profile, *segments),
        MeshSource::ParametricLoft { sections } => make_loft(sections),
        MeshSource::ParametricCapsule { radius, total_height, segments } => make_capsule(*radius, *total_height, *segments),
        MeshSource::Subdivided { base, levels } => {
            let m = compile_mesh_source(base);
            subdivide_loop(&m, *levels)
        }
        MeshSource::CsgOp { op, a, b, b_offset } => {
            let ma = compile_mesh_source(a);
            let mut mb = compile_mesh_source(b);
            for p in &mut mb.positions {
                p[0] += b_offset[0];
                p[1] += b_offset[1];
                p[2] += b_offset[2];
            }
            csg_boolean(&ma, &mb, *op)
        }
        MeshSource::NeuralRaw { .. } | MeshSource::Kitbash { .. } => make_box([1.0, 1.0, 1.0], false),
    }
}

/// Packs an `AssetIr` into a deterministic, 4-byte-aligned binary `.glb` buffer using `gltf-json`.
#[allow(dead_code)]
pub fn pack_ir_to_glb(ir: &AssetIr) -> Result<Vec<u8>, String> {
    pack_ir_with_clips_to_glb(ir, &[])
}

/// Packs an `AssetIr` together with optional glTF 2.0 keyframe `AnimClipData` tracks into `.glb`.
pub fn pack_ir_with_clips_to_glb(ir: &AssetIr, clips: &[AnimClipData]) -> Result<Vec<u8>, String> {
    pack_ir_full_to_glb(ir, clips, &[])
}

/// Packs an `AssetIr`, optional animation clips, and optional embedded PNG `baseColorTexture`s
/// (`(material_name, png_bytes)`) into a deterministic binary `.glb`.
pub fn pack_ir_full_to_glb(
    ir: &AssetIr,
    clips: &[AnimClipData],
    embedded_textures: &[(&str, &[u8])],
) -> Result<Vec<u8>, String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views: Vec<json::buffer::View> = Vec::new();
    let mut accessors: Vec<json::Accessor> = Vec::new();
    let mut meshes: Vec<json::Mesh> = Vec::new();
    let mut nodes: Vec<json::Node> = Vec::new();
    let mut materials: Vec<json::Material> = Vec::new();
    let mut images: Vec<json::Image> = Vec::new();
    let mut textures: Vec<json::Texture> = Vec::new();
    let mut samplers: Vec<json::texture::Sampler> = Vec::new();
    let mut mat_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut extensions_used: Vec<String> = Vec::new();

    if !embedded_textures.is_empty() {
        samplers.push(json::texture::Sampler {
            mag_filter: Some(Valid(json::texture::MagFilter::Linear)),
            min_filter: Some(Valid(json::texture::MinFilter::Linear)),
            wrap_s: Valid(json::texture::WrappingMode::Repeat),
            wrap_t: Valid(json::texture::WrappingMode::Repeat),
            name: Some("default_linear".into()),
            extensions: None,
            extras: Default::default(),
        });
    }

    let mut register_ext = |ext: &str| {
        if !extensions_used.iter().any(|e| e == ext) {
            extensions_used.push(ext.to_string());
        }
    };

    for m in &ir.materials {
        let idx = materials.len();
        mat_map.insert(m.name.clone(), idx);

        let mut base_tex_info = None;
        if let Some((_, png_bytes)) = embedded_textures.iter().find(|(n, _)| *n == m.name) {
            while bin.len() % 4 != 0 {
                bin.push(0);
            }
            let off = bin.len();
            bin.extend_from_slice(png_bytes);
            let bv = Index::new(buffer_views.len() as u32);
            buffer_views.push(json::buffer::View {
                buffer: Index::new(0),
                byte_length: json::validation::USize64(png_bytes.len() as u64),
                byte_offset: Some(json::validation::USize64(off as u64)),
                byte_stride: None,
                name: Some(format!("{}_png", m.name)),
                target: None,
                extensions: None,
                extras: Default::default(),
            });
            let img_idx = Index::new(images.len() as u32);
            images.push(json::Image {
                buffer_view: Some(bv),
                mime_type: Some(json::image::MimeType("image/png".into())),
                name: Some(m.name.clone()),
                uri: None,
                extensions: None,
                extras: Default::default(),
            });
            let tex_idx = Index::new(textures.len() as u32);
            textures.push(json::Texture {
                name: Some(m.name.clone()),
                sampler: Some(Index::new(0)),
                source: img_idx,
                extensions: None,
                extras: Default::default(),
            });
            base_tex_info = Some(json::texture::Info {
                index: tex_idx,
                tex_coord: 0,
                extensions: None,
                extras: Default::default(),
            });
        }

        let mut ext = json::extensions::material::Material::default();
        if let Some(glass) = &m.glass {
            register_ext("KHR_materials_transmission");
            register_ext("KHR_materials_ior");
            register_ext("KHR_materials_volume");
            ext.transmission = Some(json::extensions::material::Transmission {
                transmission_factor: json::extensions::material::TransmissionFactor(glass.transmission_factor),
                transmission_texture: None,
                extras: Default::default(),
            });
            ext.ior = Some(json::extensions::material::Ior {
                ior: json::extensions::material::IndexOfRefraction(glass.ior),
                extras: Default::default(),
            });
            ext.volume = Some(json::extensions::material::Volume {
                thickness_factor: json::extensions::material::ThicknessFactor(glass.thickness_factor),
                thickness_texture: None,
                attenuation_distance: json::extensions::material::AttenuationDistance(glass.attenuation_distance),
                attenuation_color: json::extensions::material::AttenuationColor(glass.attenuation_color),
                extras: Default::default(),
            });
        }

        let has_ext = m.glass.is_some();
        materials.push(json::Material {
            name: Some(m.name.clone()),
            pbr_metallic_roughness: json::material::PbrMetallicRoughness {
                base_color_factor: json::material::PbrBaseColorFactor(if base_tex_info.is_some() {
                    [1.0, 1.0, 1.0, m.base_color[3]]
                } else {
                    m.base_color
                }),
                base_color_texture: base_tex_info,
                metallic_factor: json::material::StrengthFactor(m.metallic),
                roughness_factor: json::material::StrengthFactor(m.roughness),
                ..Default::default()
            },
            emissive_factor: json::material::EmissiveFactor(m.emissive),
            alpha_mode: Valid(if m.glass.is_some() {
                json::material::AlphaMode::Blend
            } else {
                json::material::AlphaMode::Opaque
            }),
            extensions: has_ext.then_some(ext),
            ..Default::default()
        });
    }

    fn append_bytes(bin: &mut Vec<u8>, data: &[u8]) -> (usize, usize) {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        let offset = bin.len();
        bin.extend_from_slice(data);
        (offset, data.len())
    }

    #[allow(clippy::too_many_arguments)]
    fn add_part(
        part: &PartNode,
        mat_map: &BTreeMap<String, usize>,
        bin: &mut Vec<u8>,
        buffer_views: &mut Vec<json::buffer::View>,
        accessors: &mut Vec<json::Accessor>,
        meshes: &mut Vec<json::Mesh>,
        nodes: &mut Vec<json::Node>,
    ) -> usize {
        let tri = compile_mesh_source(&part.mesh_source);

        // Positions
        let mut min_p = Vec3::splat(f32::MAX);
        let mut max_p = Vec3::splat(f32::MIN);
        let mut pos_bytes = Vec::with_capacity(tri.positions.len() * 12);
        for p in &tri.positions {
            let v = Vec3::from_array(*p);
            min_p = min_p.min(v);
            max_p = max_p.max(v);
            for f in p {
                pos_bytes.extend_from_slice(&f.to_le_bytes());
            }
        }
        let (pos_off, pos_len) = append_bytes(bin, &pos_bytes);
        let pos_view = Index::new(buffer_views.len() as u32);
        buffer_views.push(json::buffer::View {
            buffer: Index::new(0),
            byte_length: json::validation::USize64(pos_len as u64),
            byte_offset: Some(json::validation::USize64(pos_off as u64)),
            byte_stride: None,
            name: None,
            target: Some(Valid(json::buffer::Target::ArrayBuffer)),
            extensions: None,
            extras: Default::default(),
        });
        let pos_acc = Index::new(accessors.len() as u32);
        accessors.push(json::Accessor {
            buffer_view: Some(pos_view),
            byte_offset: Some(json::validation::USize64(0)),
            count: json::validation::USize64(tri.positions.len() as u64),
            component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
            extensions: None,
            extras: Default::default(),
            type_: Valid(json::accessor::Type::Vec3),
            min: Some(json::Value::from(vec![min_p.x, min_p.y, min_p.z])),
            max: Some(json::Value::from(vec![max_p.x, max_p.y, max_p.z])),
            name: None,
            normalized: false,
            sparse: None,
        });

        // Normals
        let mut nrm_bytes = Vec::with_capacity(tri.normals.len() * 12);
        for n in &tri.normals {
            for f in n {
                nrm_bytes.extend_from_slice(&f.to_le_bytes());
            }
        }
        let (nrm_off, nrm_len) = append_bytes(bin, &nrm_bytes);
        let nrm_view = Index::new(buffer_views.len() as u32);
        buffer_views.push(json::buffer::View {
            buffer: Index::new(0),
            byte_length: json::validation::USize64(nrm_len as u64),
            byte_offset: Some(json::validation::USize64(nrm_off as u64)),
            byte_stride: None,
            name: None,
            target: Some(Valid(json::buffer::Target::ArrayBuffer)),
            extensions: None,
            extras: Default::default(),
        });
        let nrm_acc = Index::new(accessors.len() as u32);
        accessors.push(json::Accessor {
            buffer_view: Some(nrm_view),
            byte_offset: Some(json::validation::USize64(0)),
            count: json::validation::USize64(tri.normals.len() as u64),
            component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
            extensions: None,
            extras: Default::default(),
            type_: Valid(json::accessor::Type::Vec3),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        });

        // Indices (u16 when possible for engine compatibility)
        let use_u16 = tri.positions.len() <= u16::MAX as usize;
        let mut idx_bytes = Vec::with_capacity(tri.indices.len() * if use_u16 { 2 } else { 4 });
        if use_u16 {
            for &i in &tri.indices {
                idx_bytes.extend_from_slice(&(i as u16).to_le_bytes());
            }
        } else {
            for &i in &tri.indices {
                idx_bytes.extend_from_slice(&i.to_le_bytes());
            }
        }
        let (idx_off, idx_len) = append_bytes(bin, &idx_bytes);
        let idx_view = Index::new(buffer_views.len() as u32);
        buffer_views.push(json::buffer::View {
            buffer: Index::new(0),
            byte_length: json::validation::USize64(idx_len as u64),
            byte_offset: Some(json::validation::USize64(idx_off as u64)),
            byte_stride: None,
            name: None,
            target: Some(Valid(json::buffer::Target::ElementArrayBuffer)),
            extensions: None,
            extras: Default::default(),
        });
        let idx_acc = Index::new(accessors.len() as u32);
        accessors.push(json::Accessor {
            buffer_view: Some(idx_view),
            byte_offset: Some(json::validation::USize64(0)),
            count: json::validation::USize64(tri.indices.len() as u64),
            component_type: Valid(json::accessor::GenericComponentType(if use_u16 {
                json::accessor::ComponentType::U16
            } else {
                json::accessor::ComponentType::U32
            })),
            extensions: None,
            extras: Default::default(),
            type_: Valid(json::accessor::Type::Scalar),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        });

        // Texcoords (TEXCOORD_0)
        let mut uv_bytes = Vec::with_capacity(tri.uvs.len() * 8);
        for uv in &tri.uvs {
            uv_bytes.extend_from_slice(&uv[0].to_le_bytes());
            uv_bytes.extend_from_slice(&uv[1].to_le_bytes());
        }
        let (uv_off, uv_len) = append_bytes(bin, &uv_bytes);
        let uv_view = Index::new(buffer_views.len() as u32);
        buffer_views.push(json::buffer::View {
            buffer: Index::new(0),
            byte_length: json::validation::USize64(uv_len as u64),
            byte_offset: Some(json::validation::USize64(uv_off as u64)),
            byte_stride: None,
            name: None,
            target: Some(Valid(json::buffer::Target::ArrayBuffer)),
            extensions: None,
            extras: Default::default(),
        });
        let uv_acc = Index::new(accessors.len() as u32);
        accessors.push(json::Accessor {
            buffer_view: Some(uv_view),
            byte_offset: Some(json::validation::USize64(0)),
            count: json::validation::USize64(tri.uvs.len() as u64),
            component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
            extensions: None,
            extras: Default::default(),
            type_: Valid(json::accessor::Type::Vec2),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        });

        let mut attributes = BTreeMap::new();
        attributes.insert(Valid(json::mesh::Semantic::Positions), pos_acc);
        attributes.insert(Valid(json::mesh::Semantic::Normals), nrm_acc);
        attributes.insert(Valid(json::mesh::Semantic::TexCoords(0)), uv_acc);

        let mat_idx = mat_map.get(&part.material_ref).map(|&i| Index::new(i as u32));
        let mesh_idx = Index::new(meshes.len() as u32);
        meshes.push(json::Mesh {
            name: Some(part.name.clone()),
            primitives: vec![json::mesh::Primitive {
                attributes,
                indices: Some(idx_acc),
                material: mat_idx,
                mode: Valid(json::mesh::Mode::Triangles),
                targets: None,
                extensions: None,
                extras: Default::default(),
            }],
            weights: None,
            extensions: None,
            extras: Default::default(),
        });

        let mut child_indices = Vec::new();
        for child in &part.children {
            let ci = add_part(child, mat_map, bin, buffer_views, accessors, meshes, nodes);
            child_indices.push(Index::new(ci as u32));
        }

        let node_idx = nodes.len();
        nodes.push(json::Node {
            name: Some(part.name.clone()),
            mesh: Some(mesh_idx),
            children: if child_indices.is_empty() { None } else { Some(child_indices) },
            translation: Some(part.translation),
            rotation: Some(json::scene::UnitQuaternion(part.rotation)),
            scale: Some(part.scale),
            camera: None,
            matrix: None,
            skin: None,
            weights: None,
            extensions: None,
            extras: Default::default(),
        });
        node_idx
    }

    let mut root_nodes = Vec::new();
    for part in &ir.parts {
        let ni = add_part(part, &mat_map, &mut bin, &mut buffer_views, &mut accessors, &mut meshes, &mut nodes);
        root_nodes.push(Index::new(ni as u32));
    }

    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let active_tissue: Vec<_> = ir.soft_tissue.iter().filter(|z| z.enabled).collect();
    let root_extras = if active_tissue.is_empty() {
        Default::default()
    } else {
        let raw = serde_json::json!({ "wiel_physics": active_tissue }).to_string();
        json::extras::RawValue::from_string(raw).ok()
    };

    let mut animations: Vec<json::Animation> = Vec::new();
    for clip in clips {
        let mut channels = Vec::new();
        let mut samplers = Vec::new();
        for track in &clip.tracks {
            let Some(node_idx) = nodes.iter().position(|n| n.name.as_deref() == Some(track.node_name.as_str())) else {
                continue;
            };
            if track.times.is_empty() {
                continue;
            }
            // Input keyframe times (SCALAR f32)
            let t_min = track.times.iter().copied().fold(f32::INFINITY, f32::min);
            let t_max = track.times.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let mut t_bytes = Vec::with_capacity(track.times.len() * 4);
            for &t in &track.times {
                t_bytes.extend_from_slice(&t.to_le_bytes());
            }
            let (t_off, t_len) = append_bytes(&mut bin, &t_bytes);
            let t_view = Index::new(buffer_views.len() as u32);
            buffer_views.push(json::buffer::View {
                buffer: Index::new(0),
                byte_length: json::validation::USize64(t_len as u64),
                byte_offset: Some(json::validation::USize64(t_off as u64)),
                byte_stride: None,
                name: None,
                target: None,
                extensions: None,
                extras: Default::default(),
            });
            let t_acc = Index::new(accessors.len() as u32);
            accessors.push(json::Accessor {
                buffer_view: Some(t_view),
                byte_offset: Some(json::validation::USize64(0)),
                count: json::validation::USize64(track.times.len() as u64),
                component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
                extensions: None,
                extras: Default::default(),
                type_: Valid(json::accessor::Type::Scalar),
                min: Some(json::Value::from(vec![t_min])),
                max: Some(json::Value::from(vec![t_max])),
                name: None,
                normalized: false,
                sparse: None,
            });

            // Output values (VEC3 translation or VEC4 quaternion rotation)
            let (out_acc, path_prop) = match &track.property {
                TrackProperty::Translation(vals) => {
                    let mut v_bytes = Vec::with_capacity(vals.len() * 12);
                    for v in vals {
                        for f in v {
                            v_bytes.extend_from_slice(&f.to_le_bytes());
                        }
                    }
                    let (v_off, v_len) = append_bytes(&mut bin, &v_bytes);
                    let v_view = Index::new(buffer_views.len() as u32);
                    buffer_views.push(json::buffer::View {
                        buffer: Index::new(0),
                        byte_length: json::validation::USize64(v_len as u64),
                        byte_offset: Some(json::validation::USize64(v_off as u64)),
                        byte_stride: None,
                        name: None,
                        target: None,
                        extensions: None,
                        extras: Default::default(),
                    });
                    let acc = Index::new(accessors.len() as u32);
                    accessors.push(json::Accessor {
                        buffer_view: Some(v_view),
                        byte_offset: Some(json::validation::USize64(0)),
                        count: json::validation::USize64(vals.len() as u64),
                        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
                        extensions: None,
                        extras: Default::default(),
                        type_: Valid(json::accessor::Type::Vec3),
                        min: None,
                        max: None,
                        name: None,
                        normalized: false,
                        sparse: None,
                    });
                    (acc, json::animation::Property::Translation)
                }
                TrackProperty::Rotation(vals) => {
                    let mut v_bytes = Vec::with_capacity(vals.len() * 16);
                    for q in vals {
                        for f in q {
                            v_bytes.extend_from_slice(&f.to_le_bytes());
                        }
                    }
                    let (v_off, v_len) = append_bytes(&mut bin, &v_bytes);
                    let v_view = Index::new(buffer_views.len() as u32);
                    buffer_views.push(json::buffer::View {
                        buffer: Index::new(0),
                        byte_length: json::validation::USize64(v_len as u64),
                        byte_offset: Some(json::validation::USize64(v_off as u64)),
                        byte_stride: None,
                        name: None,
                        target: None,
                        extensions: None,
                        extras: Default::default(),
                    });
                    let acc = Index::new(accessors.len() as u32);
                    accessors.push(json::Accessor {
                        buffer_view: Some(v_view),
                        byte_offset: Some(json::validation::USize64(0)),
                        count: json::validation::USize64(vals.len() as u64),
                        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
                        extensions: None,
                        extras: Default::default(),
                        type_: Valid(json::accessor::Type::Vec4),
                        min: None,
                        max: None,
                        name: None,
                        normalized: false,
                        sparse: None,
                    });
                    (acc, json::animation::Property::Rotation)
                }
            };

            let sampler_idx = Index::new(samplers.len() as u32);
            samplers.push(json::animation::Sampler {
                input: t_acc,
                interpolation: Valid(json::animation::Interpolation::Linear),
                output: out_acc,
                extensions: None,
                extras: Default::default(),
            });
            channels.push(json::animation::Channel {
                sampler: sampler_idx,
                target: json::animation::Target {
                    node: Index::new(node_idx as u32),
                    path: Valid(path_prop),
                    extensions: None,
                    extras: Default::default(),
                },
                extensions: None,
                extras: Default::default(),
            });
        }
        if !channels.is_empty() {
            animations.push(json::Animation {
                name: Some(clip.name.clone()),
                channels,
                samplers,
                extensions: None,
                extras: Default::default(),
            });
        }
    }

    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let root = json::Root {
        asset: json::Asset {
            generator: Some(format!("wiel_studio {}", env!("CARGO_PKG_VERSION"))),
            version: "2.0".into(),
            ..Default::default()
        },
        extensions_used,
        animations,
        buffers: vec![json::Buffer {
            byte_length: json::validation::USize64(bin.len() as u64),
            uri: None,
            name: None,
            extensions: None,
            extras: Default::default(),
        }],
        buffer_views,
        accessors,
        materials,
        images,
        textures,
        samplers,
        meshes,
        nodes,
        scene: Some(Index::new(0)),
        scenes: vec![json::Scene {
            name: Some(ir.meta.id.clone()),
            nodes: root_nodes,
            extensions: None,
            extras: root_extras,
        }],
        ..Default::default()
    };

    let mut json_bytes = serde_json::to_vec(&root).map_err(|e| format!("serialize glTF JSON: {e}"))?;
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // JSON
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // BIN
    glb.extend_from_slice(&bin);
    Ok(glb)
}

/// Builds a multi-part sample `AssetIr` for any of the 8 showcase hero bays, grounded at `Y = 0`
/// with realistic meter-scale proportions and distinct materials (including transmissive glass).
pub fn sample_ir_for_bay(bay_id: &str) -> AssetIr {
    let part = |name: &str, t: [f32; 3], rot: [f32; 4], mat: &str, src: MeshSource, joint: JointSpec| PartNode {
        name: name.into(),
        translation: t,
        rotation: rot,
        scale: [1.0, 1.0, 1.0],
        pivot: [0.0, 0.0, 0.0],
        joint,
        material_ref: mat.into(),
        mesh_source: src,
        symmetry_axis: Some("X".into()),
        children: vec![],
    };
    let id_rot = [0.0, 0.0, 0.0, 1.0];
    let wheel_rot = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2).to_array();

    match bay_id {
        "lapd_cruiser" => AssetIr {
            schema_version: "1.0".into(),
            meta: AssetMeta {
                id: "lapd_cruiser".into(),
                category: AssetCategory::Vehicle,
                target_scale_m: [1.92, 1.48, 4.95],
                lod_budgets: [35_000, 14_000, 5_000],
                up_axis: "+Y".into(),
                forward_axis: "+Z".into(),
            },
            materials: vec![
                MaterialSpec { name: "lapd_black_clearcoat".into(), base_color: [0.035, 0.04, 0.05, 1.0], metallic: 0.28, roughness: 0.16, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.05, damage: 0.0, wetness: 0.0, dirt: 0.02 },
                MaterialSpec { name: "lapd_white_door_enamel".into(), base_color: [0.88, 0.90, 0.92, 1.0], metallic: 0.10, roughness: 0.18, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.05, damage: 0.0, wetness: 0.0, dirt: 0.02 },
                MaterialSpec {
                    name: "windshield_glass".into(),
                    base_color: [0.68, 0.82, 0.90, 0.35],
                    metallic: 0.0,
                    roughness: 0.03,
                    emissive: [0.0; 3],
                    glass: Some(GlassPbr {
                        transmission_factor: 0.94,
                        ior: 1.52,
                        thickness_factor: 0.006,
                        attenuation_color: [0.85, 0.95, 0.92],
                        attenuation_distance: 0.5,
                    }),
                    clearcoat: None,
                    wear: 0.0,
                    dirt: 0.02,
                    damage: 0.0,
                    wetness: 0.0,
                },
                MaterialSpec { name: "rubber_tire_molded".into(), base_color: [0.04, 0.04, 0.045, 1.0], metallic: 0.0, roughness: 0.86, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.15, damage: 0.0, wetness: 0.0, dirt: 0.12 },
                MaterialSpec { name: "chrome_rim_gunmetal".into(), base_color: [0.76, 0.78, 0.80, 1.0], metallic: 0.92, roughness: 0.18, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.05, damage: 0.0, wetness: 0.0, dirt: 0.02 },
                MaterialSpec { name: "cabin_interior_molded".into(), base_color: [0.10, 0.11, 0.13, 1.0], metallic: 0.0, roughness: 0.78, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.05, damage: 0.0, wetness: 0.0, dirt: 0.02 },
                MaterialSpec { name: "lightbar_red_glow".into(), base_color: [0.95, 0.10, 0.10, 1.0], metallic: 0.0, roughness: 0.18, emissive: [1.0, 0.10, 0.10], glass: None, clearcoat: None, wear: 0.0, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                MaterialSpec { name: "lightbar_blue_glow".into(), base_color: [0.10, 0.35, 1.0, 1.0], metallic: 0.0, roughness: 0.18, emissive: [0.10, 0.35, 1.0], glass: None, clearcoat: None, wear: 0.0, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                MaterialSpec { name: "headlight_white_glow".into(), base_color: [1.0, 0.96, 0.86, 1.0], metallic: 0.0, roughness: 0.12, emissive: [1.0, 0.95, 0.82], glass: None, clearcoat: None, wear: 0.0, damage: 0.0, wetness: 0.0, dirt: 0.0 },
            ],
            parts: vec![
                // Contoured aerodynamic Crown Victoria LAPD body loft (beveled rear trunk -> cabin beltline -> sloped hood -> nose)
                part(
                    "chassis_lower",
                    [0.0, 0.0, 0.0],
                    id_rot,
                    "lapd_black_clearcoat",
                    MeshSource::ParametricLoft {
                        sections: vec![
                            LoftSection { z: -2.475, width: 1.72, height: 0.48, y_bottom: 0.28, bevel_top: 0.22, bevel_bottom: 0.16 },
                            LoftSection { z: -2.10, width: 1.86, height: 0.56, y_bottom: 0.26, bevel_top: 0.18, bevel_bottom: 0.14 },
                            LoftSection { z: -1.15, width: 1.88, height: 0.59, y_bottom: 0.25, bevel_top: 0.16, bevel_bottom: 0.12 },
                            LoftSection { z: 0.85, width: 1.88, height: 0.59, y_bottom: 0.25, bevel_top: 0.16, bevel_bottom: 0.12 },
                            LoftSection { z: 1.85, width: 1.84, height: 0.52, y_bottom: 0.26, bevel_top: 0.22, bevel_bottom: 0.14 },
                            LoftSection { z: 2.475, width: 1.66, height: 0.40, y_bottom: 0.28, bevel_top: 0.28, bevel_bottom: 0.18 },
                        ],
                    },
                    JointSpec::Fixed,
                ),
                part("bumper_front", [0.0, 0.24, 2.48], id_rot, "rubber_tire_molded", MeshSource::ParametricBox { size: [1.74, 0.18, 0.14] }, JointSpec::Fixed),
                part("pushbar_front", [0.0, 0.34, 2.58], id_rot, "chrome_rim_gunmetal", MeshSource::ParametricBox { size: [0.84, 0.40, 0.08] }, JointSpec::Fixed),
                part("bumper_rear", [0.0, 0.24, -2.48], id_rot, "rubber_tire_molded", MeshSource::ParametricBox { size: [1.78, 0.18, 0.14] }, JointSpec::Fixed),
                part("headlight_l", [-0.62, 0.52, 2.46], id_rot, "headlight_white_glow", MeshSource::ParametricBox { size: [0.30, 0.12, 0.07] }, JointSpec::Fixed),
                part("headlight_r", [0.62, 0.52, 2.46], id_rot, "headlight_white_glow", MeshSource::ParametricBox { size: [0.30, 0.12, 0.07] }, JointSpec::Fixed),
                part("taillight_l", [-0.62, 0.56, -2.46], id_rot, "lightbar_red_glow", MeshSource::ParametricBox { size: [0.34, 0.13, 0.07] }, JointSpec::Fixed),
                part("taillight_r", [0.62, 0.56, -2.46], id_rot, "lightbar_red_glow", MeshSource::ParametricBox { size: [0.34, 0.13, 0.07] }, JointSpec::Fixed),
                // Independent white LAPD doors (auto-rigged with front hinges)
                part("door_fl", [-0.94, 0.28, 0.48], id_rot, "lapd_white_door_enamel", MeshSource::ParametricBox { size: [0.07, 0.54, 1.04] }, JointSpec::Fixed),
                part("door_fr", [0.94, 0.28, 0.48], id_rot, "lapd_white_door_enamel", MeshSource::ParametricBox { size: [0.07, 0.54, 1.04] }, JointSpec::Fixed),
                part("door_rl", [-0.94, 0.28, -0.62], id_rot, "lapd_white_door_enamel", MeshSource::ParametricBox { size: [0.07, 0.54, 1.02] }, JointSpec::Fixed),
                part("door_rr", [0.94, 0.28, -0.62], id_rot, "lapd_white_door_enamel", MeshSource::ParametricBox { size: [0.07, 0.54, 1.02] }, JointSpec::Fixed),
                // Cabin interior (seats + dash) visible behind transparent windshield
                part("cabin_interior", [0.0, 0.62, -0.10], id_rot, "cabin_interior_molded", MeshSource::ParametricBox { size: [1.30, 0.50, 1.65] }, JointSpec::Fixed),
                // Aerodynamic roof & sloped glass greenhouse
                part("roof_white", [0.0, 1.32, -0.18], id_rot, "lapd_white_door_enamel", MeshSource::ParametricFrustum { bottom_size: [1.38, 1.68], top_size: [1.24, 1.50], height: 0.10, top_offset_xz: [0.0, 0.0] }, JointSpec::Fixed),
                part("windshield", [0.0, 0.82, -0.15], id_rot, "windshield_glass", MeshSource::ParametricFrustum { bottom_size: [1.62, 2.48], top_size: [1.34, 1.62], height: 0.50, top_offset_xz: [0.0, -0.03] }, JointSpec::Fixed),
                // Roof lightbar rail + red/white/blue beacons
                part("lightbar_rail", [0.0, 1.43, -0.05], id_rot, "chrome_rim_gunmetal", MeshSource::ParametricBox { size: [1.22, 0.04, 0.22] }, JointSpec::Fixed),
                part("lightbar_red", [-0.38, 1.47, -0.05], id_rot, "lightbar_red_glow", MeshSource::ParametricBox { size: [0.40, 0.10, 0.20] }, JointSpec::Fixed),
                part("lightbar_center", [0.0, 1.47, -0.05], id_rot, "headlight_white_glow", MeshSource::ParametricBox { size: [0.20, 0.10, 0.20] }, JointSpec::Fixed),
                part("lightbar_blue", [0.38, 1.47, -0.05], id_rot, "lightbar_blue_glow", MeshSource::ParametricBox { size: [0.40, 0.10, 0.20] }, JointSpec::Fixed),
                // 4 Curved-sidewall tires (`ParametricLathe`) + chrome rims (auto-rigged revolute)
                part("wheel_fl", [-0.92, 0.34, 1.48], wheel_rot, "rubber_tire_molded", MeshSource::ParametricLathe { profile: vec![[0.24, -0.13], [0.33, -0.11], [0.34, -0.06], [0.34, 0.06], [0.33, 0.11], [0.24, 0.13]], segments: 24 }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -360.0, max_deg: 360.0 }),
                part("wheel_fr", [0.92, 0.34, 1.48], wheel_rot, "rubber_tire_molded", MeshSource::ParametricLathe { profile: vec![[0.24, -0.13], [0.33, -0.11], [0.34, -0.06], [0.34, 0.06], [0.33, 0.11], [0.24, 0.13]], segments: 24 }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -360.0, max_deg: 360.0 }),
                part("wheel_rl", [-0.92, 0.34, -1.48], wheel_rot, "rubber_tire_molded", MeshSource::ParametricLathe { profile: vec![[0.24, -0.13], [0.33, -0.11], [0.34, -0.06], [0.34, 0.06], [0.33, 0.11], [0.24, 0.13]], segments: 24 }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -360.0, max_deg: 360.0 }),
                part("wheel_rr", [0.92, 0.34, -1.48], wheel_rot, "rubber_tire_molded", MeshSource::ParametricLathe { profile: vec![[0.24, -0.13], [0.33, -0.11], [0.34, -0.06], [0.34, 0.06], [0.33, 0.11], [0.24, 0.13]], segments: 24 }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -360.0, max_deg: 360.0 }),
                part("rim_fl", [-0.95, 0.34, 1.48], wheel_rot, "chrome_rim_gunmetal", MeshSource::ParametricCylinder { radius: 0.20, height: 0.24, segments: 18 }, JointSpec::Fixed),
                part("rim_fr", [0.95, 0.34, 1.48], wheel_rot, "chrome_rim_gunmetal", MeshSource::ParametricCylinder { radius: 0.20, height: 0.24, segments: 18 }, JointSpec::Fixed),
                part("rim_rl", [-0.95, 0.34, -1.48], wheel_rot, "chrome_rim_gunmetal", MeshSource::ParametricCylinder { radius: 0.20, height: 0.24, segments: 18 }, JointSpec::Fixed),
                part("rim_rr", [0.95, 0.34, -1.48], wheel_rot, "chrome_rim_gunmetal", MeshSource::ParametricCylinder { radius: 0.20, height: 0.24, segments: 18 }, JointSpec::Fixed),
            ],
            rig: None,
            soft_tissue: vec![],
        },
        "uh1_huey" => AssetIr {
            schema_version: "1.0".into(),
            meta: AssetMeta {
                id: "uh1_huey".into(),
                category: AssetCategory::Aircraft,
                target_scale_m: [2.62, 3.60, 12.70],
                lod_budgets: [45_000, 18_000, 6_000],
                up_axis: "+Y".into(),
                forward_axis: "+Z".into(),
            },
            materials: vec![
                MaterialSpec { name: "olive_fuselage_anodized".into(), base_color: [0.18, 0.24, 0.14, 1.0], metallic: 0.42, roughness: 0.45, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.2, damage: 0.0, wetness: 0.0, dirt: 0.1 },
                MaterialSpec {
                    name: "canopy_glass".into(),
                    base_color: [0.68, 0.80, 0.86, 0.35],
                    metallic: 0.0,
                    roughness: 0.05,
                    emissive: [0.0; 3],
                    glass: Some(GlassPbr {
                        transmission_factor: 0.92,
                        ior: 1.58,
                        thickness_factor: 0.008,
                        attenuation_color: [0.80, 0.90, 0.88],
                        attenuation_distance: 0.6,
                    }),
                    clearcoat: None,
                    wear: 0.0,
                    dirt: 0.0,
                    damage: 0.0,
                    wetness: 0.0,
                },
                MaterialSpec { name: "rotor_gunmetal".into(), base_color: [0.12, 0.13, 0.14, 1.0], metallic: 0.78, roughness: 0.34, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.1, damage: 0.0, wetness: 0.0, dirt: 0.05 },
            ],
            parts: vec![
                part("skid_l", [-1.05, 0.0, 0.4], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.12, 0.10, 4.6] }, JointSpec::Fixed),
                part("skid_r", [1.05, 0.0, 0.4], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.12, 0.10, 4.6] }, JointSpec::Fixed),
                part("strut_fl", [-0.96, 0.08, 1.5], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.10, 0.56, 0.10] }, JointSpec::Fixed),
                part("strut_fr", [0.96, 0.08, 1.5], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.10, 0.56, 0.10] }, JointSpec::Fixed),
                part("strut_rl", [-0.96, 0.08, -0.7], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.10, 0.56, 0.10] }, JointSpec::Fixed),
                part("strut_rr", [0.96, 0.08, -0.7], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.10, 0.56, 0.10] }, JointSpec::Fixed),
                // Aerodynamic lofted UH-1 Huey fuselage + tapered tail boom
                part(
                    "fuselage",
                    [0.0, 0.0, 0.0],
                    id_rot,
                    "olive_fuselage_anodized",
                    MeshSource::ParametricLoft {
                        sections: vec![
                            LoftSection { z: -7.10, width: 0.26, height: 0.36, y_bottom: 1.40, bevel_top: 0.22, bevel_bottom: 0.22 },
                            LoftSection { z: -2.20, width: 0.72, height: 0.78, y_bottom: 1.15, bevel_top: 0.24, bevel_bottom: 0.24 },
                            LoftSection { z: -1.65, width: 2.05, height: 1.56, y_bottom: 0.58, bevel_top: 0.26, bevel_bottom: 0.20 },
                            LoftSection { z: 2.40, width: 2.20, height: 1.58, y_bottom: 0.58, bevel_top: 0.26, bevel_bottom: 0.20 },
                            LoftSection { z: 3.15, width: 1.92, height: 0.92, y_bottom: 0.62, bevel_top: 0.30, bevel_bottom: 0.24 },
                        ],
                    },
                    JointSpec::Fixed,
                ),
                part("sliding_door_l", [-1.13, 0.74, 0.3], id_rot, "olive_fuselage_anodized", MeshSource::ParametricBox { size: [0.07, 1.18, 1.85] }, JointSpec::Prismatic { axis: [0.0, 0.0, -1.0], min_m: 0.0, max_m: 1.4 }),
                part("sliding_door_r", [1.13, 0.74, 0.3], id_rot, "olive_fuselage_anodized", MeshSource::ParametricBox { size: [0.07, 1.18, 1.85] }, JointSpec::Prismatic { axis: [0.0, 0.0, -1.0], min_m: 0.0, max_m: 1.4 }),
                part("canopy", [0.0, 0.84, 3.25], id_rot, "canopy_glass", MeshSource::ParametricFrustum { bottom_size: [1.94, 1.75], top_size: [1.46, 0.95], height: 1.22, top_offset_xz: [0.0, -0.38] }, JointSpec::Fixed),
                part("turbine_exhaust", [0.0, 2.13, -1.65], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.64, 0.42, 1.35] }, JointSpec::Fixed),
                part("tail_fin", [0.0, 1.45, -6.9], id_rot, "olive_fuselage_anodized", MeshSource::ParametricFrustum { bottom_size: [0.22, 1.05], top_size: [0.12, 0.55], height: 1.65, top_offset_xz: [0.0, -0.22] }, JointSpec::Fixed),
                part("tail_rotor", [0.22, 2.35, -7.0], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [0.06, 2.20, 0.18] }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -360.0, max_deg: 360.0 }),
                part("rotor_mast", [0.0, 2.75, 0.3], id_rot, "rotor_gunmetal", MeshSource::ParametricCylinder { radius: 0.16, height: 1.25, segments: 12 }, JointSpec::Fixed),
                part("main_rotor", [0.0, 3.38, 0.3], id_rot, "rotor_gunmetal", MeshSource::ParametricBox { size: [12.4, 0.06, 0.44] }, JointSpec::Revolute { axis: [0.0, 1.0, 0.0], min_deg: -360.0, max_deg: 360.0 }),
            ],
            rig: None,
            soft_tissue: vec![],
        },
        "revolver" => {
            let cyl_rot = glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2).to_array();
            AssetIr {
                schema_version: "1.0".into(),
                meta: AssetMeta {
                    id: "revolver".into(),
                    category: AssetCategory::Firearm,
                    target_scale_m: [0.044, 0.155, 0.285],
                    lod_budgets: [8_000, 3_500, 1_200],
                    up_axis: "+Y".into(),
                    forward_axis: "+Z".into(),
                },
                materials: vec![
                    MaterialSpec { name: "blued_steel_gunmetal".into(), base_color: [0.18, 0.20, 0.23, 1.0], metallic: 0.88, roughness: 0.24, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.12, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                    MaterialSpec { name: "walnut_grip_molded".into(), base_color: [0.30, 0.15, 0.06, 1.0], metallic: 0.0, roughness: 0.62, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.08, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                ],
                parts: vec![
                    part("grip", [0.0, 0.0, -0.095], id_rot, "walnut_grip_molded", MeshSource::ParametricFrustum { bottom_size: [0.036, 0.056], top_size: [0.030, 0.042], height: 0.092, top_offset_xz: [0.0, 0.018] }, JointSpec::Fixed),
                    part("frame", [0.0, 0.072, -0.020], id_rot, "blued_steel_gunmetal", MeshSource::ParametricBox { size: [0.026, 0.068, 0.125] }, JointSpec::Fixed),
                    part("cylinder", [0.0, 0.110, 0.002], cyl_rot, "blued_steel_gunmetal", MeshSource::ParametricCylinder { radius: 0.022, height: 0.044, segments: 18 }, JointSpec::Revolute { axis: [0.0, 0.0, 1.0], min_deg: 0.0, max_deg: 60.0 }),
                    part("barrel", [0.0, 0.114, 0.098], id_rot, "blued_steel_gunmetal", MeshSource::ParametricBox { size: [0.020, 0.028, 0.135] }, JointSpec::Fixed),
                    part("front_sight", [0.0, 0.142, 0.154], id_rot, "blued_steel_gunmetal", MeshSource::ParametricBox { size: [0.006, 0.012, 0.018] }, JointSpec::Fixed),
                    part("hammer", [0.0, 0.128, -0.074], id_rot, "blued_steel_gunmetal", MeshSource::ParametricBox { size: [0.012, 0.026, 0.022] }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -35.0, max_deg: 5.0 }),
                    part("trigger", [0.0, 0.066, -0.016], id_rot, "blued_steel_gunmetal", MeshSource::ParametricBox { size: [0.008, 0.024, 0.010] }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -25.0, max_deg: 0.0 }),
                ],
                rig: None,
                soft_tissue: vec![],
            }
        }
        "desert_eagle" => AssetIr {
            schema_version: "1.0".into(),
            meta: AssetMeta {
                id: "desert_eagle".into(),
                category: AssetCategory::Firearm,
                target_scale_m: [0.042, 0.162, 0.272],
                lod_budgets: [8_000, 3_500, 1_200],
                up_axis: "+Y".into(),
                forward_axis: "+Z".into(),
            },
            materials: vec![
                MaterialSpec { name: "brushed_chrome_gunmetal".into(), base_color: [0.68, 0.70, 0.73, 1.0], metallic: 0.92, roughness: 0.20, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.08, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                MaterialSpec { name: "polymer_grip_molded".into(), base_color: [0.06, 0.06, 0.07, 1.0], metallic: 0.0, roughness: 0.82, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.10, damage: 0.0, wetness: 0.0, dirt: 0.0 },
            ],
            parts: vec![
                part("grip", [0.0, 0.0, -0.082], id_rot, "polymer_grip_molded", MeshSource::ParametricFrustum { bottom_size: [0.038, 0.056], top_size: [0.036, 0.052], height: 0.098, top_offset_xz: [0.0, 0.016] }, JointSpec::Fixed),
                part("magazine", [0.0, 0.002, -0.082], id_rot, "brushed_chrome_gunmetal", MeshSource::ParametricBox { size: [0.026, 0.092, 0.042] }, JointSpec::Prismatic { axis: [0.0, -1.0, 0.0], min_m: 0.0, max_m: 0.12 }),
                part("frame", [0.0, 0.088, 0.002], id_rot, "brushed_chrome_gunmetal", MeshSource::ParametricBox { size: [0.036, 0.028, 0.240] }, JointSpec::Fixed),
                part("slide", [0.0, 0.116, -0.032], id_rot, "brushed_chrome_gunmetal", MeshSource::ParametricBox { size: [0.038, 0.040, 0.175] }, JointSpec::Prismatic { axis: [0.0, 0.0, -1.0], min_m: 0.0, max_m: 0.07 }),
                part("barrel", [0.0, 0.118, 0.092], id_rot, "brushed_chrome_gunmetal", MeshSource::ParametricFrustum { bottom_size: [0.034, 0.110], top_size: [0.022, 0.108], height: 0.038, top_offset_xz: [0.0, 0.0] }, JointSpec::Fixed),
                part("hammer", [0.0, 0.124, -0.122], id_rot, "polymer_grip_molded", MeshSource::ParametricBox { size: [0.014, 0.022, 0.018] }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -30.0, max_deg: 0.0 }),
                part("trigger", [0.0, 0.068, -0.018], id_rot, "polymer_grip_molded", MeshSource::ParametricBox { size: [0.009, 0.022, 0.010] }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -20.0, max_deg: 0.0 }),
            ],
            rig: None,
            soft_tissue: vec![],
        },
        "shotgun" => AssetIr {
            schema_version: "1.0".into(),
            meta: AssetMeta {
                id: "shotgun".into(),
                category: AssetCategory::Firearm,
                target_scale_m: [0.056, 0.195, 1.020],
                lod_budgets: [10_000, 4_500, 1_500],
                up_axis: "+Y".into(),
                forward_axis: "+Z".into(),
            },
            materials: vec![
                MaterialSpec { name: "parkerized_steel_gunmetal".into(), base_color: [0.14, 0.15, 0.17, 1.0], metallic: 0.84, roughness: 0.36, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.18, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                MaterialSpec { name: "oiled_walnut_molded".into(), base_color: [0.27, 0.14, 0.06, 1.0], metallic: 0.0, roughness: 0.58, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.12, damage: 0.0, wetness: 0.0, dirt: 0.0 },
            ],
            parts: vec![
                part("stock", [0.0, 0.0, -0.340], id_rot, "oiled_walnut_molded", MeshSource::ParametricFrustum { bottom_size: [0.044, 0.340], top_size: [0.036, 0.320], height: 0.125, top_offset_xz: [0.0, 0.01] }, JointSpec::Fixed),
                part("receiver", [0.0, 0.088, -0.050], id_rot, "parkerized_steel_gunmetal", MeshSource::ParametricBox { size: [0.046, 0.068, 0.240] }, JointSpec::Fixed),
                part("bolt", [0.020, 0.118, -0.030], id_rot, "parkerized_steel_gunmetal", MeshSource::ParametricBox { size: [0.012, 0.024, 0.085] }, JointSpec::Prismatic { axis: [0.0, 0.0, -1.0], min_m: 0.0, max_m: 0.09 }),
                part("barrel_tube", [0.0, 0.132, 0.285], id_rot, "parkerized_steel_gunmetal", MeshSource::ParametricBox { size: [0.026, 0.028, 0.450] }, JointSpec::Fixed),
                part("mag_tube", [0.0, 0.102, 0.260], id_rot, "parkerized_steel_gunmetal", MeshSource::ParametricBox { size: [0.024, 0.024, 0.400] }, JointSpec::Fixed),
                part("forend_pump", [0.0, 0.088, 0.240], id_rot, "oiled_walnut_molded", MeshSource::ParametricBox { size: [0.052, 0.052, 0.200] }, JointSpec::Prismatic { axis: [0.0, 0.0, -1.0], min_m: 0.0, max_m: 0.11 }),
                part("trigger", [0.0, 0.064, -0.115], id_rot, "parkerized_steel_gunmetal", MeshSource::ParametricBox { size: [0.008, 0.024, 0.012] }, JointSpec::Revolute { axis: [1.0, 0.0, 0.0], min_deg: -20.0, max_deg: 0.0 }),
            ],
            rig: None,
            soft_tissue: vec![],
        },
        "brown_horse" => AssetIr {
            schema_version: "1.0".into(),
            meta: AssetMeta {
                id: "brown_horse".into(),
                category: AssetCategory::Animal,
                target_scale_m: [0.72, 1.96, 2.42],
                lod_budgets: [28_000, 11_000, 4_000],
                up_axis: "+Y".into(),
                forward_axis: "+Z".into(),
            },
            materials: vec![
                MaterialSpec { name: "bay_coat_twill".into(), base_color: [0.32, 0.16, 0.07, 1.0], metallic: 0.0, roughness: 0.68, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.0, damage: 0.0, wetness: 0.0, dirt: 0.08 },
                MaterialSpec { name: "mane_hair_twill".into(), base_color: [0.06, 0.04, 0.03, 1.0], metallic: 0.0, roughness: 0.84, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.0, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                MaterialSpec { name: "hoof_molded".into(), base_color: [0.08, 0.07, 0.06, 1.0], metallic: 0.0, roughness: 0.45, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.1, damage: 0.0, wetness: 0.0, dirt: 0.15 },
                MaterialSpec { name: "saddle_leather_molded".into(), base_color: [0.18, 0.09, 0.04, 1.0], metallic: 0.0, roughness: 0.50, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.1, damage: 0.0, wetness: 0.0, dirt: 0.05 },
            ],
            parts: vec![
                // 4 hooves + articulated lower/upper legs
                part("hoof_fl", [-0.21, 0.0, 0.64], id_rot, "hoof_molded", MeshSource::ParametricBox { size: [0.11, 0.10, 0.13] }, JointSpec::Fixed),
                part("hoof_fr", [0.21, 0.0, 0.64], id_rot, "hoof_molded", MeshSource::ParametricBox { size: [0.11, 0.10, 0.13] }, JointSpec::Fixed),
                part("hoof_rl", [-0.21, 0.0, -0.64], id_rot, "hoof_molded", MeshSource::ParametricBox { size: [0.11, 0.10, 0.13] }, JointSpec::Fixed),
                part("hoof_rr", [0.21, 0.0, -0.64], id_rot, "hoof_molded", MeshSource::ParametricBox { size: [0.11, 0.10, 0.13] }, JointSpec::Fixed),
                part("leg_fl", [-0.21, 0.10, 0.64], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.10, 0.11], top_size: [0.16, 0.20], height: 0.88, top_offset_xz: [0.0, -0.02] }, JointSpec::Fixed),
                part("leg_fr", [0.21, 0.10, 0.64], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.10, 0.11], top_size: [0.16, 0.20], height: 0.88, top_offset_xz: [0.0, -0.02] }, JointSpec::Fixed),
                part("leg_rl", [-0.21, 0.10, -0.64], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.10, 0.12], top_size: [0.19, 0.26], height: 0.90, top_offset_xz: [0.0, 0.02] }, JointSpec::Fixed),
                part("leg_rr", [0.21, 0.10, -0.64], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.10, 0.12], top_size: [0.19, 0.26], height: 0.90, top_offset_xz: [0.0, 0.02] }, JointSpec::Fixed),
                // Contoured equine torso loft (hindquarters -> barrel -> deep chest)
                part(
                    "barrel_torso",
                    [0.0, 0.0, 0.0],
                    id_rot,
                    "bay_coat_twill",
                    MeshSource::ParametricLoft {
                        sections: vec![
                            LoftSection { z: -0.84, width: 0.48, height: 0.56, y_bottom: 0.98, bevel_top: 0.34, bevel_bottom: 0.30 },
                            LoftSection { z: -0.45, width: 0.64, height: 0.68, y_bottom: 0.94, bevel_top: 0.30, bevel_bottom: 0.28 },
                            LoftSection { z: 0.10, width: 0.58, height: 0.64, y_bottom: 0.92, bevel_top: 0.32, bevel_bottom: 0.30 },
                            LoftSection { z: 0.65, width: 0.62, height: 0.70, y_bottom: 0.90, bevel_top: 0.30, bevel_bottom: 0.28 },
                            LoftSection { z: 0.90, width: 0.46, height: 0.54, y_bottom: 0.98, bevel_top: 0.36, bevel_bottom: 0.32 },
                        ],
                    },
                    JointSpec::Fixed,
                ),
                part("saddle", [0.0, 1.56, -0.04], id_rot, "saddle_leather_molded", MeshSource::ParametricBox { size: [0.68, 0.10, 0.56] }, JointSpec::Fixed),
                // Sloped equine neck, head/muzzle, ears, mane & tail
                part("neck", [0.0, 1.32, 0.68], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.34, 0.44], top_size: [0.22, 0.28], height: 0.56, top_offset_xz: [0.0, 0.24] }, JointSpec::Fixed),
                part("mane", [0.0, 1.44, 0.56], id_rot, "mane_hair_twill", MeshSource::ParametricFrustum { bottom_size: [0.08, 0.14], top_size: [0.06, 0.12], height: 0.50, top_offset_xz: [0.0, 0.22] }, JointSpec::Fixed),
                part("head", [0.0, 1.64, 1.06], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.22, 0.54], top_size: [0.16, 0.34], height: 0.26, top_offset_xz: [0.0, -0.08] }, JointSpec::Fixed),
                part("ear_l", [-0.08, 1.90, 0.94], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.05, 0.06], top_size: [0.02, 0.02], height: 0.12, top_offset_xz: [0.0, 0.01] }, JointSpec::Fixed),
                part("ear_r", [0.08, 1.90, 0.94], id_rot, "bay_coat_twill", MeshSource::ParametricFrustum { bottom_size: [0.05, 0.06], top_size: [0.02, 0.02], height: 0.12, top_offset_xz: [0.0, 0.01] }, JointSpec::Fixed),
                part("tail", [0.0, 0.66, -0.88], id_rot, "mane_hair_twill", MeshSource::ParametricFrustum { bottom_size: [0.16, 0.16], top_size: [0.09, 0.10], height: 0.84, top_offset_xz: [0.0, 0.06] }, JointSpec::Fixed),
            ],
            rig: None,
            soft_tissue: vec![],
        },
        _ => {
            let is_sheriff = bay_id == "us_sheriff_m";
            let h = if is_sheriff { 1.82 } else { 1.70 };
            let s = h / 1.75;
            let shirt = if is_sheriff { [0.58, 0.49, 0.34, 1.0] } else { [0.07, 0.11, 0.21, 1.0] };
            let pants = if is_sheriff { [0.24, 0.17, 0.10, 1.0] } else { [0.06, 0.09, 0.18, 1.0] };
            let hat_col = if is_sheriff { [0.46, 0.37, 0.24, 1.0] } else { [0.05, 0.08, 0.15, 1.0] };
            AssetIr {
                schema_version: "1.0".into(),
                meta: AssetMeta {
                    id: bay_id.into(),
                    category: AssetCategory::Human,
                    target_scale_m: [0.52 * s, h, 0.34 * s],
                    lod_budgets: [25_000, 10_000, 3_500],
                    up_axis: "+Y".into(),
                    forward_axis: "+Z".into(),
                },
                materials: vec![
                    MaterialSpec { name: "uniform_shirt_twill".into(), base_color: shirt, metallic: 0.0, roughness: 0.78, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.05, damage: 0.0, wetness: 0.0, dirt: 0.04 },
                    MaterialSpec { name: "uniform_pants_twill".into(), base_color: pants, metallic: 0.0, roughness: 0.80, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.06, damage: 0.0, wetness: 0.0, dirt: 0.06 },
                    MaterialSpec { name: "skin_plain".into(), base_color: [0.76, 0.58, 0.46, 1.0], metallic: 0.0, roughness: 0.50, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.0, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                    MaterialSpec { name: "leather_gear_molded".into(), base_color: [0.06, 0.05, 0.05, 1.0], metallic: 0.0, roughness: 0.42, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.10, damage: 0.0, wetness: 0.0, dirt: 0.08 },
                    MaterialSpec { name: "brass_badge_gunmetal".into(), base_color: [0.85, 0.68, 0.20, 1.0], metallic: 0.92, roughness: 0.22, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.04, damage: 0.0, wetness: 0.0, dirt: 0.0 },
                    MaterialSpec { name: "hat_felt_twill".into(), base_color: hat_col, metallic: 0.0, roughness: 0.84, emissive: [0.0; 3], glass: None, clearcoat: None, wear: 0.05, damage: 0.0, wetness: 0.0, dirt: 0.04 },
                ],
                parts: vec![
                    // Boots, shins, thighs, pelvis & duty belt
                    part("boot_l", [-0.10 * s, 0.0, 0.02 * s], id_rot, "leather_gear_molded", MeshSource::ParametricBox { size: [0.11 * s, 0.14 * s, 0.24 * s] }, JointSpec::Fixed),
                    part("boot_r", [0.10 * s, 0.0, 0.02 * s], id_rot, "leather_gear_molded", MeshSource::ParametricBox { size: [0.11 * s, 0.14 * s, 0.24 * s] }, JointSpec::Fixed),
                    part("shin_l", [-0.10 * s, 0.14 * s, 0.0], id_rot, "uniform_pants_twill", MeshSource::ParametricBox { size: [0.12 * s, 0.34 * s, 0.13 * s] }, JointSpec::Fixed),
                    part("shin_r", [0.10 * s, 0.14 * s, 0.0], id_rot, "uniform_pants_twill", MeshSource::ParametricBox { size: [0.12 * s, 0.34 * s, 0.13 * s] }, JointSpec::Fixed),
                    part("thigh_l", [-0.10 * s, 0.48 * s, 0.0], id_rot, "uniform_pants_twill", MeshSource::ParametricBox { size: [0.14 * s, 0.38 * s, 0.15 * s] }, JointSpec::Fixed),
                    part("thigh_r", [0.10 * s, 0.48 * s, 0.0], id_rot, "uniform_pants_twill", MeshSource::ParametricBox { size: [0.14 * s, 0.38 * s, 0.15 * s] }, JointSpec::Fixed),
                    part("pelvis", [0.0, 0.84 * s, 0.0], id_rot, "uniform_pants_twill", MeshSource::ParametricBox { size: [0.34 * s, 0.14 * s, 0.21 * s] }, JointSpec::Fixed),
                    part("duty_belt", [0.0, 0.94 * s, 0.0], id_rot, "leather_gear_molded", MeshSource::ParametricBox { size: [0.37 * s, 0.06 * s, 0.24 * s] }, JointSpec::Fixed),
                    part("holster", [0.20 * s, 0.78 * s, 0.02 * s], id_rot, "leather_gear_molded", MeshSource::ParametricBox { size: [0.07 * s, 0.18 * s, 0.10 * s] }, JointSpec::Fixed),
                    // Torso, badge, radio, upper/lower arms & hands
                    part("torso", [0.0, 0.975 * s, 0.0], id_rot, "uniform_shirt_twill", MeshSource::ParametricFrustum { bottom_size: [0.336 * s, 0.206 * s], top_size: [0.42 * s, 0.24 * s], height: 0.465 * s, top_offset_xz: [0.0, 0.0] }, JointSpec::Fixed),
                    part("badge", [-0.10 * s, 1.30 * s, 0.12 * s], id_rot, "brass_badge_gunmetal", MeshSource::ParametricBox { size: [0.05 * s, 0.06 * s, 0.02 * s] }, JointSpec::Fixed),
                    part("arm_l", [-0.25 * s, 1.10 * s, 0.0], id_rot, "uniform_shirt_twill", MeshSource::ParametricCapsule { radius: 0.056 * s, total_height: 0.33 * s, segments: 12 }, JointSpec::Fixed),
                    part("arm_r", [0.25 * s, 1.10 * s, 0.0], id_rot, "uniform_shirt_twill", MeshSource::ParametricCapsule { radius: 0.056 * s, total_height: 0.33 * s, segments: 12 }, JointSpec::Fixed),
                    part("forearm_l", [-0.25 * s, 0.82 * s, 0.02 * s], id_rot, "skin_plain", MeshSource::ParametricCapsule { radius: 0.044 * s, total_height: 0.31 * s, segments: 12 }, JointSpec::Fixed),
                    part("forearm_r", [0.25 * s, 0.82 * s, 0.02 * s], id_rot, "skin_plain", MeshSource::ParametricCapsule { radius: 0.044 * s, total_height: 0.31 * s, segments: 12 }, JointSpec::Fixed),
                    // Neck, rounded head (`ParametricCapsule`) & police cap / molded Stetson hat
                    part("neck", [0.0, 1.43 * s, 0.0], id_rot, "skin_plain", MeshSource::ParametricCylinder { radius: 0.058 * s, height: 0.10 * s, segments: 12 }, JointSpec::Fixed),
                    part("head", [0.0, 1.49 * s, 0.01 * s], id_rot, "skin_plain", MeshSource::ParametricCapsule { radius: 0.102 * s, total_height: 0.23 * s, segments: 16 }, JointSpec::Fixed),
                    part(
                        if is_sheriff { "stetson_brim" } else { "cap_visor" },
                        [0.0, 1.69 * s, if is_sheriff { 0.01 * s } else { 0.06 * s }],
                        id_rot,
                        "hat_felt_twill",
                        MeshSource::ParametricBox { size: if is_sheriff { [0.38 * s, 0.025 * s, 0.42 * s] } else { [0.21 * s, 0.025 * s, 0.28 * s] } },
                        JointSpec::Fixed,
                    ),
                    part("hat_crown", [0.0, 1.71 * s, 0.01 * s], id_rot, "hat_felt_twill", MeshSource::ParametricFrustum { bottom_size: [0.20 * s, 0.22 * s], top_size: [0.16 * s, 0.18 * s], height: 0.09 * s, top_offset_xz: [0.0, 0.0] }, JointSpec::Fixed),
                ],
                rig: None,
                soft_tissue: vec![],
            }
        }
    }
}

pub fn export_ir_file(ir: &AssetIr, out_path: &Path) -> Result<usize, String> {
    export_ir_with_clips_file(ir, &[], out_path)
}

pub fn export_ir_with_clips_file(ir: &AssetIr, clips: &[AnimClipData], out_path: &Path) -> Result<usize, String> {
    export_ir_full_file(ir, clips, &[], out_path)
}

pub fn export_ir_full_file(
    ir: &AssetIr,
    clips: &[AnimClipData],
    embedded_textures: &[(&str, &[u8])],
    out_path: &Path,
) -> Result<usize, String> {
    let bytes = pack_ir_full_to_glb(ir, clips, embedded_textures)?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
        }
    }
    std::fs::write(out_path, &bytes).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(bytes.len())
}

pub fn export_sample_glb(bay_id: &str, out_path: &Path) -> Result<(usize, AssetIr), String> {
    let ir = sample_ir_for_bay(bay_id);
    let len = export_ir_file(&ir, out_path)?;
    Ok((len, ir))
}

/// Ensures `Mat4` is linked cleanly in this module if needed later.
#[allow(dead_code)]
fn _identity() -> Mat4 {
    Mat4::IDENTITY
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_lapd_cruiser_glb_loads_cleanly_with_gltf_crate() {
        let ir = sample_ir_for_bay("lapd_cruiser");
        let bytes = pack_ir_to_glb(&ir).expect("pack glb");
        assert_eq!(&bytes[0..4], b"glTF");
        let (doc, buffers, _) = gltf::import_slice(&bytes).expect("valid glTF 2.0");
        assert_eq!(buffers.len(), 1);
        assert!(doc.meshes().count() >= 10);
        assert!(doc.materials().count() >= 5);
        assert!(doc.extensions_used().any(|e| e == "KHR_materials_transmission"));
    }
}
