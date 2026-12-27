//! Headless `wgpu` 6-view turnaround renderer & deterministic mesh validator (`validate_and_render`).
//!
//! Supports 5 diagnostic render modes:
//! - `shaded`: 3-point photography studio lighting
//! - `wireframe`: crisp barycentric triangle edge overlay on clay shading
//! - `normals`: world-space normal map visualization (`N * 0.5 + 0.5`)
//! - `silhouette`: binary white-on-black silhouette mask (for IoU reference comparison)
//! - `uv`: procedural checker pattern over UV coordinates (with planar fallback)

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use serde::{Deserialize, Serialize};
use wgpu::util::DeviceExt;

const VIEW_W: u32 = 512;
const VIEW_H: u32 = 512;
const SHEET_COLS: u32 = 3;
const SHEET_ROWS: u32 = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderMode {
    Shaded,
    Wireframe,
    Normals,
    Silhouette,
    Uv,
}

impl RenderMode {
    pub const ALL: [Self; 5] = [
        Self::Shaded,
        Self::Wireframe,
        Self::Normals,
        Self::Silhouette,
        Self::Uv,
    ];

    pub fn from_name(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "shaded" => Some(Self::Shaded),
            "wireframe" | "wire" => Some(Self::Wireframe),
            "normals" | "normal" => Some(Self::Normals),
            "silhouette" | "mask" => Some(Self::Silhouette),
            "uv" | "checker" => Some(Self::Uv),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Shaded => "shaded",
            Self::Wireframe => "wireframe",
            Self::Normals => "normals",
            Self::Silhouette => "silhouette",
            Self::Uv => "uv",
        }
    }

    fn shader_id(self) -> u32 {
        match self {
            Self::Shaded => 0,
            Self::Wireframe => 1,
            Self::Normals => 2,
            Self::Silhouette => 3,
            Self::Uv => 4,
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    col: [f32; 4],
    uv: [f32; 2],
    bary: [f32; 3],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    mode_pad: [u32; 4],
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub pass: bool,
    pub source_path: String,
    pub mode: String,
    pub vertices: usize,
    pub triangles: usize,
    pub u16_engine_compatible: bool,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub scale_m: [f32; 3],
    pub grounded_y0: bool,
    pub manifold: bool,
    pub non_manifold_edges: usize,
    pub boundary_edges: usize,
    pub degenerate_triangles: usize,
    pub outward_normals_ratio: f32,
    pub materials: usize,
    pub output_png: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectReport {
    pub source_path: String,
    pub nodes: Vec<String>,
    pub materials: Vec<String>,
    pub extensions_used: Vec<String>,
    pub vertices: usize,
    pub triangles: usize,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub scale_m: [f32; 3],
    pub grounded_y0: bool,
}

struct DrawBatch {
    first_vertex: u32,
    vertex_count: u32,
    image_index: Option<usize>,
    transparent: bool,
}

struct DecodedImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

struct LoadedScene {
    /// Indexed geometry for deterministic manifold & normal QA.
    raw_positions: Vec<[f32; 3]>,
    raw_normals: Vec<[f32; 3]>,
    raw_indices: Vec<u32>,
    /// Expanded non-indexed triangle vertices with barycentric coordinates for wireframe overlay.
    gpu_vertices: Vec<GpuVertex>,
    batches: Vec<DrawBatch>,
    images: Vec<DecodedImage>,
    bounds_min: Vec3,
    bounds_max: Vec3,
    materials: usize,
    node_names: Vec<String>,
    material_names: Vec<String>,
    extensions_used: Vec<String>,
}

fn decode_gltf_image(img: &gltf::image::Data) -> DecodedImage {
    let px_count = (img.width * img.height) as usize;
    let rgba = match img.format {
        gltf::image::Format::R8G8B8A8 => img.pixels.clone(),
        gltf::image::Format::R8G8B8 => {
            let mut out = Vec::with_capacity(px_count * 4);
            for rgb in img.pixels.chunks_exact(3) {
                out.extend_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
            }
            out
        }
        gltf::image::Format::R8 => {
            let mut out = Vec::with_capacity(px_count * 4);
            for &g in &img.pixels {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        _ => vec![255u8; px_count * 4],
    };
    DecodedImage { width: img.width.max(1), height: img.height.max(1), rgba }
}

fn load_glb_scene(path: &Path) -> Result<LoadedScene, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let (doc, buffers, gltf_images) = gltf::import_slice(&bytes).map_err(|e| format!("gltf parse: {e}"))?;
    let images: Vec<DecodedImage> = gltf_images.iter().map(decode_gltf_image).collect();

    let mut raw_positions = Vec::new();
    let mut raw_normals = Vec::new();
    let mut raw_indices = Vec::new();
    let mut gpu_vertices = Vec::new();
    let mut batches = Vec::new();
    let mut bounds_min = Vec3::splat(f32::MAX);
    let mut bounds_max = Vec3::splat(f32::MIN);
    let mut node_names = Vec::new();

    #[allow(clippy::too_many_arguments)]
    fn walk(
        node: gltf::Node<'_>,
        parent: Mat4,
        buffers: &[gltf::buffer::Data],
        raw_positions: &mut Vec<[f32; 3]>,
        raw_normals: &mut Vec<[f32; 3]>,
        raw_indices: &mut Vec<u32>,
        gpu_vertices: &mut Vec<GpuVertex>,
        batches: &mut Vec<DrawBatch>,
        bounds_min: &mut Vec3,
        bounds_max: &mut Vec3,
        node_names: &mut Vec<String>,
    ) {
        if let Some(name) = node.name() {
            node_names.push(name.to_string());
        }
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        let normal_mat = world.inverse().transpose();

        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(pos_iter) = reader.read_positions() else { continue };
                let positions: Vec<Vec3> = pos_iter.map(|p| world.transform_point3(Vec3::from_array(p))).collect();
                if positions.is_empty() {
                    continue;
                }
                let prim_indices: Vec<u32> = if let Some(idx_iter) = reader.read_indices() {
                    idx_iter.into_u32().collect()
                } else {
                    (0..positions.len() as u32).collect()
                };
                let normals: Vec<Vec3> = reader
                    .read_normals()
                    .map(|it| {
                        it.map(|n| (normal_mat * Vec4::new(n[0], n[1], n[2], 0.0)).truncate().normalize_or(Vec3::Y))
                            .collect()
                    })
                    .unwrap_or_else(|| {
                        let mut acc = vec![Vec3::ZERO; positions.len()];
                        for tri in prim_indices.chunks_exact(3) {
                            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                            if a < positions.len() && b < positions.len() && c < positions.len() {
                                let fnrm = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
                                acc[a] += fnrm;
                                acc[b] += fnrm;
                                acc[c] += fnrm;
                            }
                        }
                        acc.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
                    });
                let vertex_colors: Option<Vec<[f32; 4]>> = reader
                    .read_colors(0)
                    .map(|c| c.into_rgba_f32().collect());
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|tc| tc.into_f32().collect())
                    .unwrap_or_else(|| {
                        // Tri-planar fallback UV for diagnostic checker
                        positions
                            .iter()
                            .zip(normals.iter())
                            .map(|(p, n)| {
                                let an = n.abs();
                                if an.y >= an.x && an.y >= an.z {
                                    [p.x, p.z]
                                } else if an.x >= an.z {
                                    [p.z, p.y]
                                } else {
                                    [p.x, p.y]
                                }
                            })
                            .collect()
                    });

                let pbr = prim.material().pbr_metallic_roughness();
                let base_color = pbr.base_color_factor();
                let transparent = prim.material().alpha_mode() == gltf::material::AlphaMode::Blend || base_color[3] < 0.95;
                let image_index = pbr.base_color_texture().map(|info| info.texture().source().index());
                let base_vert = raw_positions.len() as u32;
                let first_gpu = gpu_vertices.len() as u32;

                for (i, &p) in positions.iter().enumerate() {
                    *bounds_min = bounds_min.min(p);
                    *bounds_max = bounds_max.max(p);
                    let n = normals.get(i).copied().unwrap_or(Vec3::Y);
                    raw_positions.push(p.to_array());
                    raw_normals.push(n.to_array());
                }

                for tri in prim_indices.chunks_exact(3) {
                    let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if a >= positions.len() || b >= positions.len() || c >= positions.len() {
                        continue;
                    }
                    raw_indices.push(base_vert + tri[0]);
                    raw_indices.push(base_vert + tri[1]);
                    raw_indices.push(base_vert + tri[2]);

                    let barys = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
                    for (slot, vi) in [a, b, c].into_iter().enumerate() {
                        let col = if image_index.is_none() {
                            if let Some(vc) = vertex_colors.as_ref().and_then(|v| v.get(vi)) {
                                [
                                    base_color[0] * vc[0],
                                    base_color[1] * vc[1],
                                    base_color[2] * vc[2],
                                    base_color[3] * vc[3],
                                ]
                            } else {
                                base_color
                            }
                        } else {
                            base_color
                        };
                        gpu_vertices.push(GpuVertex {
                            pos: positions[vi].to_array(),
                            nrm: normals.get(vi).copied().unwrap_or(Vec3::Y).to_array(),
                            col,
                            uv: uvs.get(vi).copied().unwrap_or([0.0, 0.0]),
                            bary: barys[slot],
                        });
                    }
                }

                let count_gpu = gpu_vertices.len() as u32 - first_gpu;
                if count_gpu > 0 {
                    batches.push(DrawBatch {
                        first_vertex: first_gpu,
                        vertex_count: count_gpu,
                        image_index,
                        transparent,
                    });
                }
            }
        }

        for child in node.children() {
            walk(
                child,
                world,
                buffers,
                raw_positions,
                raw_normals,
                raw_indices,
                gpu_vertices,
                batches,
                bounds_min,
                bounds_max,
                node_names,
            );
        }
    }

    if let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) {
        for node in scene.nodes() {
            walk(
                node,
                Mat4::IDENTITY,
                &buffers,
                &mut raw_positions,
                &mut raw_normals,
                &mut raw_indices,
                &mut gpu_vertices,
                &mut batches,
                &mut bounds_min,
                &mut bounds_max,
                &mut node_names,
            );
        }
    } else {
        for node in doc.nodes() {
            walk(
                node,
                Mat4::IDENTITY,
                &buffers,
                &mut raw_positions,
                &mut raw_normals,
                &mut raw_indices,
                &mut gpu_vertices,
                &mut batches,
                &mut bounds_min,
                &mut bounds_max,
                &mut node_names,
            );
        }
    }

    if raw_positions.is_empty() || raw_indices.is_empty() {
        return Err("GLB contains no renderable triangles".into());
    }

    let material_names = doc
        .materials()
        .enumerate()
        .map(|(i, m)| m.name().map(str::to_string).unwrap_or_else(|| format!("material_{i}")))
        .collect();
    let extensions_used = doc.extensions_used().map(str::to_string).collect();

    Ok(LoadedScene {
        raw_positions,
        raw_normals,
        raw_indices,
        gpu_vertices,
        batches,
        images,
        bounds_min,
        bounds_max,
        materials: doc.materials().count(),
        node_names,
        material_names,
        extensions_used,
    })
}

pub fn inspect_glb(path: &Path) -> Result<InspectReport, String> {
    let scene = load_glb_scene(path)?;
    let scale = scene.bounds_max - scene.bounds_min;
    Ok(InspectReport {
        source_path: path.display().to_string(),
        nodes: scene.node_names,
        materials: scene.material_names,
        extensions_used: scene.extensions_used,
        vertices: scene.raw_positions.len(),
        triangles: scene.raw_indices.len() / 3,
        bounds_min: scene.bounds_min.to_array(),
        bounds_max: scene.bounds_max.to_array(),
        scale_m: scale.to_array(),
        grounded_y0: scene.bounds_min.y.abs() <= 0.025,
    })
}

fn quantize_pos(p: [f32; 3]) -> [i32; 3] {
    [
        (p[0] * 10_000.0).round() as i32,
        (p[1] * 10_000.0).round() as i32,
        (p[2] * 10_000.0).round() as i32,
    ]
}

fn analyze_scene(scene: &LoadedScene, source_path: &Path, mode: RenderMode, out_png: Option<&Path>) -> ValidationReport {
    let mut edge_counts: HashMap<([i32; 3], [i32; 3]), usize> = HashMap::new();
    let mut degenerate = 0usize;
    let mut good_area = 0.0_f32;
    let mut bad_area = 0.0_f32;

    for tri in scene.raw_indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= scene.raw_positions.len() || b >= scene.raw_positions.len() || c >= scene.raw_positions.len() {
            continue;
        }
        let pa = Vec3::from_array(scene.raw_positions[a]);
        let pb = Vec3::from_array(scene.raw_positions[b]);
        let pc = Vec3::from_array(scene.raw_positions[c]);
        let g = (pb - pa).cross(pc - pa);
        let area = g.length();
        if area < 1e-8 {
            degenerate += 1;
        } else {
            let n_sum = Vec3::from_array(scene.raw_normals[a])
                + Vec3::from_array(scene.raw_normals[b])
                + Vec3::from_array(scene.raw_normals[c]);
            if g.dot(n_sum) >= 0.0 {
                good_area += area;
            } else {
                bad_area += area;
            }
        }

        let qa = quantize_pos(scene.raw_positions[a]);
        let qb = quantize_pos(scene.raw_positions[b]);
        let qc = quantize_pos(scene.raw_positions[c]);
        for (u, v) in [(qa, qb), (qb, qc), (qc, qa)] {
            let key = if u <= v { (u, v) } else { (v, u) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }

    let non_manifold_edges = edge_counts.values().filter(|&&c| c > 2).count();
    let boundary_edges = edge_counts.values().filter(|&&c| c == 1).count();
    let outward_ratio = good_area / (good_area + bad_area).max(1e-9);
    let scale = scene.bounds_max - scene.bounds_min;
    let grounded = scene.bounds_min.y.abs() <= 0.025;
    let manifold = non_manifold_edges == 0 && boundary_edges == 0 && degenerate == 0;
    let pass = manifold && outward_ratio >= 0.98 && grounded && scale.min_element() > 0.001;

    ValidationReport {
        pass,
        source_path: source_path.display().to_string(),
        mode: mode.label().to_string(),
        vertices: scene.raw_positions.len(),
        triangles: scene.raw_indices.len() / 3,
        u16_engine_compatible: scene.raw_positions.len() <= u16::MAX as usize,
        bounds_min: scene.bounds_min.to_array(),
        bounds_max: scene.bounds_max.to_array(),
        scale_m: scale.to_array(),
        grounded_y0: grounded,
        manifold,
        non_manifold_edges,
        boundary_edges,
        degenerate_triangles: degenerate,
        outward_normals_ratio: outward_ratio,
        materials: scene.materials,
        output_png: out_png.map(|p| p.display().to_string()),
    }
}

const SHADER_WGSL: &str = r#"
struct Camera {
    view_proj: mat4x4<f32>,
    eye: vec4<f32>,
    mode_pad: vec4<u32>,
};
@group(0) @binding(0) var<uniform> cam: Camera;
@group(1) @binding(0) var base_tex: texture_2d<f32>;
@group(1) @binding(1) var base_samp: sampler;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) col: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) bary: vec3<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_nrm: vec3<f32>,
    @location(2) col: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) bary: vec3<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = cam.view_proj * vec4<f32>(v.pos, 1.0);
    out.world_pos = v.pos;
    out.world_nrm = normalize(v.nrm);
    out.col = v.col;
    out.uv = v.uv;
    out.bary = v.bary;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let mode = cam.mode_pad.x;
    let n = normalize(in.world_nrm);

    // Mode 3: Binary Silhouette Mask
    if (mode == 3u) {
        return vec4<f32>(1.0, 1.0, 1.0, 1.0);
    }

    // Mode 2: World-Space Normal Visualization
    if (mode == 2u) {
        return vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    }

    let v = normalize(cam.eye.xyz - in.world_pos);
    let key_dir = normalize(vec3<f32>(0.55, 0.78, 0.62));
    let rim_dir = normalize(vec3<f32>(-0.70, 0.45, -0.65));
    let fill_dir = normalize(vec3<f32>(-0.45, 0.35, 0.55));

    let ndl_key = max(dot(n, key_dir), 0.0);
    let ndl_rim = max(dot(n, rim_dir), 0.0);
    let ndl_fill = max(dot(n, fill_dir), 0.0);

    // Mode 1: Wireframe Overlay on Clay Shading
    if (mode == 1u) {
        let d = fwidth(in.bary);
        let a3 = smoothstep(vec3<f32>(0.0), d * 1.45, in.bary);
        let edge = 1.0 - min(min(a3.x, a3.y), a3.z);
        let clay = vec3<f32>(0.42, 0.45, 0.50) * (0.28 + 0.72 * ndl_key + 0.25 * ndl_fill);
        let wire = vec3<f32>(0.98, 0.68, 0.18);
        return vec4<f32>(mix(clay, wire, edge), 1.0);
    }

    // Mode 4: UV Checker
    if (mode == 4u) {
        let cell = floor(in.uv * 4.0);
        let chk = (i32(cell.x) + i32(cell.y)) & 1;
        let a = vec3<f32>(0.12, 0.55, 0.72);
        let b = vec3<f32>(0.86, 0.88, 0.90);
        let base = select(a, b, chk == 0);
        return vec4<f32>(base * (0.35 + 0.65 * ndl_key), 1.0);
    }

    // Mode 0: 3-Point Studio Shaded
    let h = normalize(key_dir + v);
    let spec = pow(max(dot(n, h), 0.0), 48.0) * 0.35;
    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.18;
    let hemi = mix(vec3<f32>(0.10, 0.11, 0.13), vec3<f32>(0.24, 0.27, 0.32), n.y * 0.5 + 0.5);
    let light = hemi
        + vec3<f32>(1.05, 0.99, 0.92) * ndl_key * 0.95
        + vec3<f32>(0.36, 0.72, 1.00) * ndl_rim * 0.42
        + vec3<f32>(0.75, 0.70, 0.65) * ndl_fill * 0.28;

    let tex_col = textureSample(base_tex, base_samp, in.uv);
    let albedo = in.col.rgb * tex_col.rgb;
    let rgb = albedo * light + vec3<f32>(spec + fresnel);
    if (in.col.a < 0.95) {
        let ndv = max(dot(n, v), 0.0);
        let schlick = 0.04 + 0.96 * pow(1.0 - ndv, 4.0);
        let glass_rgb = mix(albedo * light * 0.65, vec3<f32>(0.85, 0.94, 1.0), schlick * 0.75) + vec3<f32>(spec * 1.8);
        let alpha = clamp(in.col.a * 0.55 + schlick * 0.68, 0.16, 0.92);
        return vec4<f32>(glass_rgb, alpha);
    }
    return vec4<f32>(rgb, 1.0);
}
"#;

pub fn validate_and_render_mode(
    glb_path: &Path,
    out_png: &Path,
    mode: RenderMode,
) -> Result<ValidationReport, String> {
    let scene = load_glb_scene(glb_path)?;
    let report = analyze_scene(&scene, glb_path, mode, Some(out_png));
    render_six_view_sheets(&scene, &[(mode, out_png.to_path_buf())])?;
    Ok(report)
}

pub fn validate_and_render_all(
    glb_path: &Path,
    out_dir: &Path,
) -> Result<(ValidationReport, Vec<(String, PathBuf)>), String> {
    let scene = load_glb_scene(glb_path)?;
    let stem = glb_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");
    let targets: Vec<(RenderMode, PathBuf)> = RenderMode::ALL
        .iter()
        .map(|&m| (m, out_dir.join(format!("{stem}_{}.png", m.label()))))
        .collect();
    render_six_view_sheets(&scene, &targets)?;
    let report = analyze_scene(&scene, glb_path, RenderMode::Shaded, Some(&targets[0].1));
    let paths = targets
        .into_iter()
        .map(|(m, p)| (m.label().to_string(), p))
        .collect();
    Ok((report, paths))
}

fn render_six_view_sheets(scene: &LoadedScene, targets: &[(RenderMode, PathBuf)]) -> Result<(), String> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL,
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .ok_or("no headless wgpu adapter found")?;

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("wiel_studio_headless"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .map_err(|e| format!("request_device: {e}"))?;

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("studio_turnaround_wgsl"),
        source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
    });

    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("cam_bgl"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        }],
    });
    let tex_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("tex_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("studio_pl"),
        bind_group_layouts: &[&bgl, &tex_bgl],
        push_constant_ranges: &[],
    });

    let make_pipeline = |label, blend, depth_write| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<GpuVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 0, shader_location: 0 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 12, shader_location: 1 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x4, offset: 24, shader_location: 2 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x2, offset: 40, shader_location: 3 },
                        wgpu::VertexAttribute { format: wgpu::VertexFormat::Float32x3, offset: 48, shader_location: 4 },
                    ],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                front_face: wgpu::FrontFace::Ccw,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: depth_write,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        })
    };
    let pipeline = make_pipeline("studio_pipe_opaque", wgpu::BlendState::REPLACE, true);
    let glass_pipeline = make_pipeline("studio_pipe_glass", wgpu::BlendState::ALPHA_BLENDING, false);

    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("vbuf"),
        contents: bytemuck::cast_slice(&scene.gpu_vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let cam_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cam_buf"),
        size: std::mem::size_of::<CameraUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("cam_bg"),
        layout: &bgl,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: cam_buf.as_entire_binding() }],
    });

    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("base_samp"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let upload_tex = |w: u32, h: u32, rgba: &[u8]| {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glb_tex"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let view = tex.create_view(&Default::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("tex_bg"),
            layout: &tex_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
            ],
        })
    };
    let white_bg = upload_tex(1, 1, &[255, 255, 255, 255]);
    let img_bgs: Vec<wgpu::BindGroup> = scene
        .images
        .iter()
        .map(|im| upload_tex(im.width, im.height, &im.rgba))
        .collect();

    let color_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("color_rt"),
        size: wgpu::Extent3d { width: VIEW_W, height: VIEW_H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let color_view = color_tex.create_view(&Default::default());

    let depth_tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth_rt"),
        size: wgpu::Extent3d { width: VIEW_W, height: VIEW_H, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let depth_view = depth_tex.create_view(&Default::default());

    let bytes_per_row = ((VIEW_W * 4 + 255) / 256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: (bytes_per_row * VIEW_H) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let center = (scene.bounds_min + scene.bounds_max) * 0.5;
    let radius = ((scene.bounds_max - scene.bounds_min) * 0.5).length().max(0.25);
    let dist = radius * 2.55;
    let proj = Mat4::perspective_rh(40.0_f32.to_radians(), 1.0, (dist * 0.02).max(0.01), dist * 12.0);

    let views: [(Vec3, Vec3); 6] = [
        (center + Vec3::new(0.0, radius * 0.15, dist), Vec3::Y),
        (center + Vec3::new(0.0, radius * 0.15, -dist), Vec3::Y),
        (center + Vec3::new(-dist, radius * 0.15, 0.0), Vec3::Y),
        (center + Vec3::new(dist, radius * 0.15, 0.0), Vec3::Y),
        (center + Vec3::new(0.0, dist, 0.001), -Vec3::Z),
        (center + Vec3::new(dist * 0.72, radius * 0.65, dist * 0.72), Vec3::Y),
    ];

    for (mode, out_png) in targets {
        let clear_color = if *mode == RenderMode::Silhouette {
            wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 }
        } else {
            wgpu::Color { r: 0.055, g: 0.068, b: 0.088, a: 1.0 }
        };
        let mut sheet = image::RgbaImage::new(VIEW_W * SHEET_COLS, VIEW_H * SHEET_ROWS);

        for (idx, &(eye, up)) in views.iter().enumerate() {
            let view = Mat4::look_at_rh(eye, center, up);
            let uniform = CameraUniform {
                view_proj: (proj * view).to_cols_array_2d(),
                eye: [eye.x, eye.y, eye.z, 1.0],
                mode_pad: [mode.shader_id(), 0, 0, 0],
            };
            queue.write_buffer(&cam_buf, 0, bytemuck::bytes_of(&uniform));

            let mut encoder = device.create_command_encoder(&Default::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("turnaround_pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear_color),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_pipeline(&pipeline);
                pass.set_bind_group(0, &bg, &[]);
                pass.set_vertex_buffer(0, vbuf.slice(..));
                // Pass 1: all opaque geometry (including cabin interiors)
                for batch in scene.batches.iter().filter(|b| !b.transparent || *mode != RenderMode::Shaded) {
                    let tbg = batch
                        .image_index
                        .and_then(|i| img_bgs.get(i))
                        .unwrap_or(&white_bg);
                    pass.set_bind_group(1, tbg, &[]);
                    pass.draw(batch.first_vertex..(batch.first_vertex + batch.vertex_count), 0..1);
                }
                // Pass 2: Fresnel transmissive glass over opaque interiors
                if *mode == RenderMode::Shaded {
                    pass.set_pipeline(&glass_pipeline);
                    for batch in scene.batches.iter().filter(|b| b.transparent) {
                        let tbg = batch
                            .image_index
                            .and_then(|i| img_bgs.get(i))
                            .unwrap_or(&white_bg);
                        pass.set_bind_group(1, tbg, &[]);
                        pass.draw(batch.first_vertex..(batch.first_vertex + batch.vertex_count), 0..1);
                    }
                }
            }
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &color_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(bytes_per_row),
                        rows_per_image: Some(VIEW_H),
                    },
                },
                wgpu::Extent3d { width: VIEW_W, height: VIEW_H, depth_or_array_layers: 1 },
            );
            queue.submit(Some(encoder.finish()));

            let slice = readback.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |res| {
                let _ = tx.send(res);
            });
            device.poll(wgpu::Maintain::Wait);
            rx.recv().map_err(|e| format!("map recv: {e}"))?.map_err(|e| format!("map_async: {e}"))?;

            let mapped = slice.get_mapped_range();
            let col_x = (idx as u32 % SHEET_COLS) * VIEW_W;
            let row_y = (idx as u32 / SHEET_COLS) * VIEW_H;
            for y in 0..VIEW_H {
                let src_row = &mapped[(y * bytes_per_row) as usize..(y * bytes_per_row + VIEW_W * 4) as usize];
                for x in 0..VIEW_W {
                    let p = (x * 4) as usize;
                    sheet.put_pixel(
                        col_x + x,
                        row_y + y,
                        image::Rgba([src_row[p], src_row[p + 1], src_row[p + 2], src_row[p + 3]]),
                    );
                }
            }
            drop(mapped);
            readback.unmap();
        }

        if let Some(parent) = out_png.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("create png dir: {e}"))?;
            }
        }
        sheet.save(out_png).map_err(|e| format!("save png: {e}"))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::export_sample_glb;

    #[test]
    fn sample_lapd_cruiser_passes_deterministic_geometry_validation() {
        let dir = std::env::temp_dir().join(format!("wiel_studio_val_{}", std::process::id()));
        let glb_path = dir.join("lapd_cruiser.glb");
        export_sample_glb("lapd_cruiser", &glb_path).expect("export sample");
        let scene = load_glb_scene(&glb_path).expect("load scene");
        let report = analyze_scene(&scene, &glb_path, RenderMode::Shaded, None);
        assert!(report.pass, "expected pass, got {report:?}");
        assert!(report.manifold);
        assert!(report.grounded_y0);
        assert!(report.outward_normals_ratio > 0.99);
        assert!((4.85..=5.30).contains(&report.scale_m[2]), "unexpected cruiser length {}", report.scale_m[2]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
