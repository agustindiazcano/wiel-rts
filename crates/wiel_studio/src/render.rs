//! Headless `wgpu` 6-view turnaround renderer & deterministic mesh validator (`validate_and_render`).
//!
//! Renders Front, Back, Left, Right, Top, and 3/4 Hero views into a 3×2 contact-sheet PNG
//! (`1536×1024`) and emits a deterministic JSON report covering manifoldness, outward normals,
//! triangle/vertex budgets, physical scale in meters, and `Y = 0` grounding.

use std::collections::HashMap;
use std::path::Path;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};
use serde::Serialize;
use wgpu::util::DeviceExt;

const VIEW_W: u32 = 512;
const VIEW_H: u32 = 512;
const SHEET_COLS: u32 = 3;
const SHEET_ROWS: u32 = 2;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct GpuVertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    col: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub pass: bool,
    pub source_path: String,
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

struct LoadedScene {
    vertices: Vec<GpuVertex>,
    indices: Vec<u32>,
    bounds_min: Vec3,
    bounds_max: Vec3,
    materials: usize,
}

fn load_glb_scene(path: &Path) -> Result<LoadedScene, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let (doc, buffers, _) = gltf::import_slice(&bytes).map_err(|e| format!("gltf parse: {e}"))?;

    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut bounds_min = Vec3::splat(f32::MAX);
    let mut bounds_max = Vec3::splat(f32::MIN);

    fn walk(
        node: gltf::Node<'_>,
        parent: Mat4,
        buffers: &[gltf::buffer::Data],
        vertices: &mut Vec<GpuVertex>,
        indices: &mut Vec<u32>,
        bounds_min: &mut Vec3,
        bounds_max: &mut Vec3,
    ) {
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
                let normals: Vec<Vec3> = reader
                    .read_normals()
                    .map(|it| {
                        it.map(|n| (normal_mat * Vec4::new(n[0], n[1], n[2], 0.0)).truncate().normalize_or(Vec3::Y))
                            .collect()
                    })
                    .unwrap_or_else(|| vec![Vec3::Y; positions.len()]);

                let base_color = prim.material().pbr_metallic_roughness().base_color_factor();
                let base_vert = vertices.len() as u32;

                for (i, &p) in positions.iter().enumerate() {
                    *bounds_min = bounds_min.min(p);
                    *bounds_max = bounds_max.max(p);
                    let n = normals.get(i).copied().unwrap_or(Vec3::Y);
                    vertices.push(GpuVertex {
                        pos: p.to_array(),
                        nrm: n.to_array(),
                        col: base_color,
                    });
                }

                if let Some(idx_iter) = reader.read_indices() {
                    for idx in idx_iter.into_u32() {
                        indices.push(base_vert + idx);
                    }
                } else {
                    for i in 0..positions.len() as u32 {
                        indices.push(base_vert + i);
                    }
                }
            }
        }

        for child in node.children() {
            walk(child, world, buffers, vertices, indices, bounds_min, bounds_max);
        }
    }

    if let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) {
        for node in scene.nodes() {
            walk(node, Mat4::IDENTITY, &buffers, &mut vertices, &mut indices, &mut bounds_min, &mut bounds_max);
        }
    } else {
        for node in doc.nodes() {
            walk(node, Mat4::IDENTITY, &buffers, &mut vertices, &mut indices, &mut bounds_min, &mut bounds_max);
        }
    }

    if vertices.is_empty() || indices.is_empty() {
        return Err("GLB contains no renderable triangles".into());
    }

    Ok(LoadedScene {
        vertices,
        indices,
        bounds_min,
        bounds_max,
        materials: doc.materials().count(),
    })
}

fn quantize_pos(p: [f32; 3]) -> [i32; 3] {
    [
        (p[0] * 10_000.0).round() as i32,
        (p[1] * 10_000.0).round() as i32,
        (p[2] * 10_000.0).round() as i32,
    ]
}

fn analyze_scene(scene: &LoadedScene, source_path: &Path, out_png: Option<&Path>) -> ValidationReport {
    let mut edge_counts: HashMap<([i32; 3], [i32; 3]), usize> = HashMap::new();
    let mut degenerate = 0usize;
    let mut good_area = 0.0_f32;
    let mut bad_area = 0.0_f32;

    for tri in scene.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= scene.vertices.len() || b >= scene.vertices.len() || c >= scene.vertices.len() {
            continue;
        }
        let va = &scene.vertices[a];
        let vb = &scene.vertices[b];
        let vc = &scene.vertices[c];
        let pa = Vec3::from_array(va.pos);
        let pb = Vec3::from_array(vb.pos);
        let pc = Vec3::from_array(vc.pos);
        let g = (pb - pa).cross(pc - pa);
        let area = g.length();
        if area < 1e-8 {
            degenerate += 1;
        } else {
            let n_sum = Vec3::from_array(va.nrm) + Vec3::from_array(vb.nrm) + Vec3::from_array(vc.nrm);
            if g.dot(n_sum) >= 0.0 {
                good_area += area;
            } else {
                bad_area += area;
            }
        }

        let qa = quantize_pos(va.pos);
        let qb = quantize_pos(vb.pos);
        let qc = quantize_pos(vc.pos);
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
        vertices: scene.vertices.len(),
        triangles: scene.indices.len() / 3,
        u16_engine_compatible: scene.vertices.len() <= u16::MAX as usize,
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
};
@group(0) @binding(0) var<uniform> cam: Camera;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) nrm: vec3<f32>,
    @location(2) col: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_nrm: vec3<f32>,
    @location(2) col: vec4<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var out: VsOut;
    out.clip = cam.view_proj * vec4<f32>(v.pos, 1.0);
    out.world_pos = v.pos;
    out.world_nrm = normalize(v.nrm);
    out.col = v.col;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let n = normalize(in.world_nrm);
    let v = normalize(cam.eye.xyz - in.world_pos);

    // 3-point photography studio rig (warm key, cool rim, neutral fill)
    let key_dir = normalize(vec3<f32>(0.55, 0.78, 0.62));
    let rim_dir = normalize(vec3<f32>(-0.70, 0.45, -0.65));
    let fill_dir = normalize(vec3<f32>(-0.45, 0.35, 0.55));

    let ndl_key = max(dot(n, key_dir), 0.0);
    let ndl_rim = max(dot(n, rim_dir), 0.0);
    let ndl_fill = max(dot(n, fill_dir), 0.0);

    let h = normalize(key_dir + v);
    let spec = pow(max(dot(n, h), 0.0), 48.0) * 0.35;
    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.18;

    let hemi = mix(vec3<f32>(0.10, 0.11, 0.13), vec3<f32>(0.24, 0.27, 0.32), n.y * 0.5 + 0.5);
    let light = hemi
        + vec3<f32>(1.05, 0.99, 0.92) * ndl_key * 0.95
        + vec3<f32>(0.36, 0.72, 1.00) * ndl_rim * 0.42
        + vec3<f32>(0.75, 0.70, 0.65) * ndl_fill * 0.28;

    let rgb = in.col.rgb * light + vec3<f32>(spec + fresnel);
    return vec4<f32>(rgb, 1.0);
}
"#;

pub fn validate_and_render(glb_path: &Path, out_png: &Path) -> Result<ValidationReport, String> {
    let scene = load_glb_scene(glb_path)?;
    let report = analyze_scene(&scene, glb_path, Some(out_png));
    render_six_view_sheet(&scene, out_png)?;
    Ok(report)
}

fn render_six_view_sheet(scene: &LoadedScene, out_png: &Path) -> Result<(), String> {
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
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("studio_pl"),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("studio_pipe"),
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
                ],
            }],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: Some(wgpu::BlendState::REPLACE),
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
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });

    let vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("vbuf"),
        contents: bytemuck::cast_slice(&scene.vertices),
        usage: wgpu::BufferUsages::VERTEX,
    });
    let ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("ibuf"),
        contents: bytemuck::cast_slice(&scene.indices),
        usage: wgpu::BufferUsages::INDEX,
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

    // 6 canonical turnaround views: Front, Back, Left, Right, Top, 3/4 Hero
    let views: [(Vec3, Vec3); 6] = [
        (center + Vec3::new(0.0, radius * 0.15, dist), Vec3::Y),
        (center + Vec3::new(0.0, radius * 0.15, -dist), Vec3::Y),
        (center + Vec3::new(-dist, radius * 0.15, 0.0), Vec3::Y),
        (center + Vec3::new(dist, radius * 0.15, 0.0), Vec3::Y),
        (center + Vec3::new(0.0, dist, 0.001), -Vec3::Z),
        (center + Vec3::new(dist * 0.72, radius * 0.65, dist * 0.72), Vec3::Y),
    ];

    let mut sheet = image::RgbaImage::new(VIEW_W * SHEET_COLS, VIEW_H * SHEET_ROWS);

    for (idx, &(eye, up)) in views.iter().enumerate() {
        let view = Mat4::look_at_rh(eye, center, up);
        let uniform = CameraUniform {
            view_proj: (proj * view).to_cols_array_2d(),
            eye: [eye.x, eye.y, eye.z, 1.0],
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
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.055, g: 0.068, b: 0.088, a: 1.0 }),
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
            pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..scene.indices.len() as u32, 0, 0..1);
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
        let report = analyze_scene(&scene, &glb_path, None);
        assert!(report.pass, "expected pass, got {report:?}");
        assert!(report.manifold);
        assert!(report.grounded_y0);
        assert!(report.outward_normals_ratio > 0.99);
        assert!((report.scale_m[2] - 4.95).abs() < 0.05);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
