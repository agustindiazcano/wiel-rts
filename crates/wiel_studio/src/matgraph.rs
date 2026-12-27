//! `wgpu` Compute Shader Layered PBR Material Graph Baker (`matgraph`).
//!
//! Evaluates a declarative PBR layer stack on the GPU in `< 50 ms`:
//! - Layer 0: Base paint / metallic fill
//! - Layer 1: Micro-scratches & edge wear (`wear`)
//! - Layer 2: Ground-up road dirt / mud gradient (`dirt`)
//! - Layer 3: Battle damage / scorch / exposed primer (`damage`)
//! - Layer 4: OBB / UV-projected LAPD shield + patrol number decal (optional)
//! - Final Sobel Height-to-Normal pass outputting `albedo.png`, `orm.png`, and `normal.png`.

use std::path::{Path, PathBuf};

use bytemuck::{Pod, Zeroable};
use serde::Serialize;

use crate::rig::WearPreset;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct BakeParams {
    base_color: [f32; 4],
    accent_color: [f32; 4],
    dials: [f32; 4], // x=wear, y=dirt, z=damage, w=wetness
    pbr: [f32; 4],   // x=metallic, y=roughness, z=decal_enabled, w=resolution
}

#[derive(Debug, Clone, Serialize)]
pub struct BakeResult {
    pub resolution: u32,
    pub preset: String,
    pub decal: bool,
    pub albedo_png: String,
    pub orm_png: String,
    pub normal_png: String,
}

const MATGRAPH_WGSL: &str = r#"
struct Params {
    base_color: vec4<f32>,
    accent_color: vec4<f32>,
    dials: vec4<f32>, // x=wear, y=dirt, z=damage, w=wetness
    pbr: vec4<f32>,   // x=metallic, y=roughness, z=decal_enabled, w=resolution
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> out_albedo: array<u32>;
@group(0) @binding(2) var<storage, read_write> out_orm: array<u32>;
@group(0) @binding(3) var<storage, read_write> out_normal: array<u32>;

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let r = q + dot(q, q + 45.32);
    return fract(r.x * r.y);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var freq = p;
    for (var i = 0; i < 4; i = i + 1) {
        v = v + a * value_noise(freq);
        freq = freq * 2.07;
        a = a * 0.5;
    }
    return v;
}

fn pack_rgba8(c: vec4<f32>) -> u32 {
    let r = u32(clamp(c.r, 0.0, 1.0) * 255.0 + 0.5);
    let g = u32(clamp(c.g, 0.0, 1.0) * 255.0 + 0.5);
    let b = u32(clamp(c.b, 0.0, 1.0) * 255.0 + 0.5);
    let a = u32(clamp(c.a, 0.0, 1.0) * 255.0 + 0.5);
    return r | (g << 8u) | (b << 16u) | (a << 24u);
}

fn eval_height(uv: vec2<f32>) -> f32 {
    let wear = params.dials.x;
    let dirt = params.dials.y;
    let damage = params.dials.z;
    let micro = fbm(uv * 28.0) * 0.25;
    let scratches = smoothstep(0.76, 0.92, fbm(vec2<f32>(uv.x * 42.0, uv.y * 6.0))) * wear * 0.45;
    let mud = smoothstep(0.35, 0.85, fbm(uv * 10.0) + (uv.y - 0.55)) * dirt * 0.40;
    let dents = smoothstep(0.68, 0.88, fbm(uv * 7.0 + vec2<f32>(3.1, 1.7))) * damage * 0.55;
    return clamp(0.5 + micro * 0.1 + mud - scratches - dents, 0.0, 1.0);
}

@compute @workgroup_size(8, 8, 1)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let res = u32(params.pbr.w);
    if (gid.x >= res || gid.y >= res) {
        return;
    }
    let uv = (vec2<f32>(f32(gid.x), f32(gid.y)) + vec2<f32>(0.5)) / f32(res);
    let wear = params.dials.x;
    let dirt = params.dials.y;
    let damage = params.dials.z;
    let wetness = params.dials.w;

    // Layer 0: Base Paint / Metal Fill
    var albedo = params.base_color.rgb;
    var rough = params.pbr.y;
    var metal = params.pbr.x;
    var ao = 1.0 - smoothstep(0.0, 0.08, min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y))) * 0.0 + 0.0;
    let border = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
    ao = mix(0.72, 1.0, smoothstep(0.0, 0.06, border));

    // Layer 4 (under grime): Optional OBB-Projected LAPD Door Shield & Patrol Stripe Decal
    if (params.pbr.z > 0.5) {
        // Horizontal navy patrol stripe
        let stripe = step(0.54, uv.y) * step(uv.y, 0.62);
        albedo = mix(albedo, params.accent_color.rgb, stripe * 0.92);
        // Shield emblem centered at (0.5, 0.36)
        let d = (uv - vec2<f32>(0.50, 0.36)) * vec2<f32>(1.25, 1.0);
        let shield_r = length(d);
        let shield_mask = step(shield_r, 0.115) * step(-0.10, d.y);
        let star_ring = step(0.075, shield_r) * step(shield_r, 0.115);
        albedo = mix(albedo, vec3<f32>(0.85, 0.68, 0.22), shield_mask * 0.95);
        albedo = mix(albedo, vec3<f32>(0.08, 0.14, 0.28), star_ring * 0.85);
        metal = mix(metal, 0.78, shield_mask);
        rough = mix(rough, 0.24, shield_mask);
    }

    // Layer 1: Edge Wear & Micro-Scratches
    let edge_mask = (1.0 - smoothstep(0.0, 0.09, border)) * fbm(uv * 16.0);
    let scratch_mask = smoothstep(0.74, 0.90, fbm(vec2<f32>(uv.x * 42.0, uv.y * 6.0)));
    let wear_amt = clamp((edge_mask * 1.3 + scratch_mask * 0.7) * wear, 0.0, 1.0);
    albedo = mix(albedo, vec3<f32>(0.58, 0.60, 0.63), wear_amt * 0.85);
    metal = mix(metal, 0.85, wear_amt * 0.8);
    rough = mix(rough, 0.38, wear_amt);

    // Layer 2: Ground-Up Road Dirt & Splatter
    let dirt_grad = smoothstep(0.45, 0.98, uv.y + (fbm(uv * 9.0) - 0.5) * 0.45);
    let dirt_amt = clamp(dirt_grad * dirt, 0.0, 1.0);
    albedo = mix(albedo, vec3<f32>(0.24, 0.20, 0.15), dirt_amt * 0.88);
    metal = mix(metal, 0.0, dirt_amt);
    rough = mix(rough, 0.92, dirt_amt);

    // Layer 3: Battle Damage / Soot & Chipped Primer
    let dmg_noise = smoothstep(0.62, 0.84, fbm(uv * 7.0 + vec2<f32>(3.1, 1.7)));
    let dmg_amt = clamp(dmg_noise * damage, 0.0, 1.0);
    albedo = mix(albedo, vec3<f32>(0.09, 0.08, 0.08), dmg_amt * 0.90);
    rough = mix(rough, 0.88, dmg_amt);

    // Wetness sheen modifier
    rough = clamp(rough * (1.0 - wetness * 0.55), 0.05, 0.98);
    albedo = albedo * (1.0 - wetness * 0.18);

    // Height-to-Normal Sobel pass
    let texel = 1.0 / f32(res);
    let hl = eval_height(uv + vec2<f32>(-texel, 0.0));
    let hr = eval_height(uv + vec2<f32>(texel, 0.0));
    let hd = eval_height(uv + vec2<f32>(0.0, -texel));
    let hu = eval_height(uv + vec2<f32>(0.0, texel));
    let strength = 2.6;
    let n = normalize(vec3<f32>((hl - hr) * strength, (hd - hu) * strength, 1.0));
    let n_enc = n * 0.5 + vec3<f32>(0.5);

    let idx = gid.y * res + gid.x;
    out_albedo[idx] = pack_rgba8(vec4<f32>(albedo, 1.0));
    out_orm[idx] = pack_rgba8(vec4<f32>(ao, rough, metal, 1.0));
    out_normal[idx] = pack_rgba8(vec4<f32>(n_enc, 1.0));
}
"#;

/// Executes the WGSL compute Material Graph baker on headless `wgpu` and saves `albedo.png`,
/// `orm.png`, and `normal.png` to `out_dir`.
pub fn bake_material_graph(
    stem: &str,
    base_color: [f32; 4],
    accent_color: [f32; 4],
    preset: WearPreset,
    decal: bool,
    resolution: u32,
    out_dir: &Path,
) -> Result<BakeResult, String> {
    let res = resolution.clamp(64, 2048);
    let (wear, dirt, damage, wetness) = match preset {
        WearPreset::FactoryNew => (0.04, 0.02, 0.0, 0.05),
        WearPreset::PatrolWorn => (0.42, 0.45, 0.08, 0.12),
        WearPreset::BattleDamaged => (0.85, 0.72, 0.80, 0.18),
    };

    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12 | wgpu::Backends::VULKAN | wgpu::Backends::METAL,
        ..Default::default()
    });
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
    }))
    .ok_or("no headless wgpu adapter found for compute bake")?;

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("wiel_studio_matgraph"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults(),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .map_err(|e| format!("request_device: {e}"))?;

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("matgraph_wgsl"),
        source: wgpu::ShaderSource::Wgsl(MATGRAPH_WGSL.into()),
    });

    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("matgraph_bgl"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            storage_entry(1),
            storage_entry(2),
            storage_entry(3),
        ],
    });
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("matgraph_pl"),
        bind_group_layouts: &[&bgl],
        push_constant_ranges: &[],
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("matgraph_pipe"),
        layout: Some(&pl),
        module: &shader,
        entry_point: Some("cs_main"),
        compilation_options: Default::default(),
        cache: None,
    });

    let params = BakeParams {
        base_color,
        accent_color,
        dials: [wear, dirt, damage, wetness],
        pbr: [0.12, 0.22, if decal { 1.0 } else { 0.0 }, res as f32],
    };
    let param_buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("matgraph_params"),
        size: std::mem::size_of::<BakeParams>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&param_buf, 0, bytemuck::bytes_of(&params));

    let buf_size = (res as u64) * (res as u64) * 4;
    let make_storage = |label| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: buf_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        })
    };
    let albedo_buf = make_storage("out_albedo");
    let orm_buf = make_storage("out_orm");
    let normal_buf = make_storage("out_normal");

    let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("matgraph_bg"),
        layout: &bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: param_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: albedo_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: orm_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: normal_buf.as_entire_binding() },
        ],
    });

    let read_albedo = make_readback(&device, buf_size, "rb_albedo");
    let read_orm = make_readback(&device, buf_size, "rb_orm");
    let read_normal = make_readback(&device, buf_size, "rb_normal");

    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("matgraph_pass"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bg, &[]);
        let wg = (res + 7) / 8;
        pass.dispatch_workgroups(wg, wg, 1);
    }
    enc.copy_buffer_to_buffer(&albedo_buf, 0, &read_albedo, 0, buf_size);
    enc.copy_buffer_to_buffer(&orm_buf, 0, &read_orm, 0, buf_size);
    enc.copy_buffer_to_buffer(&normal_buf, 0, &read_normal, 0, buf_size);
    queue.submit(Some(enc.finish()));

    std::fs::create_dir_all(out_dir).map_err(|e| format!("create dir: {e}"))?;
    let albedo_path = out_dir.join(format!("{stem}_albedo.png"));
    let orm_path = out_dir.join(format!("{stem}_orm.png"));
    let normal_path = out_dir.join(format!("{stem}_normal.png"));

    save_rgba_buffer(&device, &read_albedo, res, &albedo_path)?;
    save_rgba_buffer(&device, &read_orm, res, &orm_path)?;
    save_rgba_buffer(&device, &read_normal, res, &normal_path)?;

    Ok(BakeResult {
        resolution: res,
        preset: preset.label().to_string(),
        decal,
        albedo_png: albedo_path.display().to_string(),
        orm_png: orm_path.display().to_string(),
        normal_png: normal_path.display().to_string(),
    })
}

/// Executes the WGSL compute Material Graph baker and returns the baked albedo texture as
/// in-memory PNG bytes ready to embed directly into a `.glb` `baseColorTexture`.
pub fn bake_albedo_png_bytes(
    base_color: [f32; 4],
    accent_color: [f32; 4],
    dials: [f32; 4],
    decal: bool,
    resolution: u32,
) -> Result<Vec<u8>, String> {
    let dir = std::env::temp_dir().join(format!("wiel_mat_embed_{}", std::process::id()));
    let preset = if dials[2] > 0.4 {
        WearPreset::BattleDamaged
    } else if dials[0] > 0.2 || dials[1] > 0.2 {
        WearPreset::PatrolWorn
    } else {
        WearPreset::FactoryNew
    };
    let res = bake_material_graph("embed", base_color, accent_color, preset, decal, resolution, &dir)?;
    let bytes = std::fs::read(&res.albedo_png).map_err(|e| format!("read baked png: {e}"))?;
    let _ = std::fs::remove_dir_all(&dir);
    Ok(bytes)
}

fn storage_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: false },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn make_readback(device: &wgpu::Device, size: u64, label: &str) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

fn save_rgba_buffer(device: &wgpu::Device, buf: &wgpu::Buffer, res: u32, path: &PathBuf) -> Result<(), String> {
    let slice = buf.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::Maintain::Wait);
    rx.recv().map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    let mapped = slice.get_mapped_range();
    let img = image::RgbaImage::from_raw(res, res, mapped.to_vec())
        .ok_or_else(|| "failed to build RgbaImage from GPU buffer".to_string())?;
    drop(mapped);
    buf.unmap();
    img.save(path).map_err(|e| format!("save {}: {e}", path.display()))
}
