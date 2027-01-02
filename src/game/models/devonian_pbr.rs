//! High-resolution procedural PBR textures and UV-mapped `PbrAssetData` parts
//! for the playable *Dunkleosteus terrelli* in DEVONIAN REEF.

use glam::{Vec2, Vec3};
use wiel_engine::mesh::builder::{fbm3, smooth};
use wiel_engine::pbr_asset::{
    PbrAssetData, PbrMaterialData, PbrPrimitiveData, PbrTextureData, PbrVertex,
};
use wiel_engine::types::MeshData;

use super::devonian::{
    armor_eye_mesh, armor_fang_mesh, armor_shell_mesh, fin, jaw_bone_mesh, jaw_fang_mesh, tail,
    trunk,
};

const TEX_SIZE: u32 = 512;

/// The five articulated PBR parts of the playable Dunkleosteus:
/// `[armor, jaw, trunk, tail, fin]`.
pub fn build_dunkleosteus_parts() -> [PbrAssetData; 5] {
    let armor_tex = build_armor_textures();
    let skin_tex = build_skin_textures();
    let fang_mat = PbrMaterialData {
        base_color_factor: [0.92, 0.87, 0.74, 1.0],
        metallic: 0.0,
        roughness: 0.24,
        ..Default::default()
    };
    let eye_iris_mat = PbrMaterialData {
        base_color_factor: [0.84, 0.56, 0.16, 1.0],
        emissive_factor: [0.10, 0.05, 0.01],
        metallic: 0.0,
        roughness: 0.06,
        ..Default::default()
    };
    let eye_pupil_mat = PbrMaterialData {
        base_color_factor: [0.02, 0.03, 0.04, 1.0],
        metallic: 0.0,
        roughness: 0.04,
        ..Default::default()
    };

    // 0: Cranial & thoracic armor shield + upper gnathal fangs + recessed eyes
    let (iris_mesh, pupil_mesh) = armor_eye_mesh();
    let armor = pack_asset(vec![
        mesh_to_prim(
            &armor_shell_mesh(),
            Vec2::new(-1.05, 1.38),
            Vec2::new(-0.42, 0.62),
            armor_tex.clone(),
        ),
        mesh_to_prim(
            &armor_fang_mesh(),
            Vec2::new(0.50, 1.35),
            Vec2::new(-0.30, 0.15),
            fang_mat.clone(),
        ),
        mesh_to_prim(
            &iris_mesh,
            Vec2::new(0.0, 1.0),
            Vec2::new(0.0, 1.0),
            eye_iris_mat,
        ),
        mesh_to_prim(
            &pupil_mesh,
            Vec2::new(0.0, 1.0),
            Vec2::new(0.0, 1.0),
            eye_pupil_mat,
        ),
    ]);

    // 1: Articulated lower jaw + lower shearing fang-blades
    let jaw = pack_asset(vec![
        mesh_to_prim(
            &jaw_bone_mesh(),
            Vec2::new(-0.22, 1.05),
            Vec2::new(-0.30, 0.25),
            armor_tex,
        ),
        mesh_to_prim(
            &jaw_fang_mesh(),
            Vec2::new(0.0, 1.05),
            Vec2::new(-0.10, 0.30),
            fang_mat,
        ),
    ]);

    // 2: Muscular tapering trunk + dorsal & pelvic fins
    let trunk_asset = pack_asset(vec![mesh_to_prim(
        &trunk(),
        Vec2::new(-1.75, 0.45),
        Vec2::new(-0.62, 1.00),
        skin_tex.clone(),
    )]);

    // 3: Heterocercal placoderm tail
    let tail_asset = pack_asset(vec![mesh_to_prim(
        &tail(),
        Vec2::new(-1.75, 0.30),
        Vec2::new(-0.85, 1.15),
        skin_tex.clone(),
    )]);

    // 4: Swept hydrodynamic pectoral fin (mapped to upper dark marine-teal range, not white belly)
    let fin_asset = pack_asset(vec![mesh_to_prim(
        &fin(),
        Vec2::new(-1.10, 0.45),
        Vec2::new(-0.65, 0.16),
        skin_tex,
    )]);

    [armor, jaw, trunk_asset, tail_asset, fin_asset]
}

fn mesh_to_prim(
    mesh: &MeshData,
    z_range: Vec2,
    y_range: Vec2,
    material: PbrMaterialData,
) -> PbrPrimitiveData {
    let z_span = (z_range.y - z_range.x).max(0.01);
    let y_span = (y_range.y - y_range.x).max(0.01);
    let vertices = mesh
        .vertices
        .iter()
        .map(|v| {
            let p = v.position;
            let u = ((p[2] - z_range.x) / z_span).clamp(0.0, 1.0);
            let vv = (1.0 - (p[1] - y_range.x) / y_span).clamp(0.0, 1.0);
            let n = decode_normal(v.normal);
            PbrVertex {
                position: p,
                normal: n.to_array(),
                uv: [u, vv],
                color: [1.0, 1.0, 1.0, 1.0],
                joints: [0, 0, 0, 0],
                weights: [1.0, 0.0, 0.0, 0.0],
            }
        })
        .collect();
    let indices = mesh.indices.iter().map(|&i| i as u32).collect();
    PbrPrimitiveData {
        vertices,
        indices,
        material,
    }
}

fn decode_normal(n: [i8; 4]) -> Vec3 {
    Vec3::new(n[0] as f32 / 127.0, n[1] as f32 / 127.0, n[2] as f32 / 127.0).normalize_or_zero()
}

fn pack_asset(primitives: Vec<PbrPrimitiveData>) -> PbrAssetData {
    let mut bmin = Vec3::splat(f32::INFINITY);
    let mut bmax = Vec3::splat(f32::NEG_INFINITY);
    for p in &primitives {
        for v in &p.vertices {
            let pos = Vec3::from_array(v.position);
            bmin = bmin.min(pos);
            bmax = bmax.max(pos);
        }
    }
    let radius = ((bmax - bmin).length() * 0.5).max(0.5);
    PbrAssetData {
        primitives,
        nodes: Vec::new(),
        skin: None,
        animations: Vec::new(),
        bounds_min: bmin,
        bounds_max: bmax,
        radius,
    }
}

/// Generates 512×512 PBR maps (Albedo, Normal, ORM) for *Dunkleosteus* bony osteoderm armor:
/// deep slate-bronze dorsal plates, warm aged-bone ridges, recessed cranial sutures,
/// pale sandy-cream ventral throat, and pitted wet dermal relief.
fn build_armor_textures() -> PbrMaterialData {
    let n = TEX_SIZE as usize;
    let mut heights = vec![0.0f32; n * n];
    let mut albedo = vec![0u8; n * n * 4];
    let mut orm = vec![0u8; n * n * 4];

    for y in 0..n {
        let v = y as f32 / (n - 1) as f32; // 0 = dorsal top, 1 = ventral bottom
        for x in 0..n {
            let u = x as f32 / (n - 1) as f32; // 0 = back collar, 1 = snout tip
            let p = Vec3::new(u * 6.0, v * 4.5, 0.35);

            // Organic bone grain & mottled ocean camouflage
            let broad = fbm3(p * 1.15, 4);
            let fine = fbm3(p * 5.8 + Vec3::new(4.1, 2.3, 0.0), 3);
            let pits = fbm3(p * 14.0 + Vec3::new(11.0, 7.0, 1.5), 2);

            // Delicate anatomical cranial & thoracic plate sutures (natural recessed bone seams)
            let s_collar = ((u - 0.24) + (v - 0.45) * 0.26 + (broad - 0.5) * 0.05).abs();
            let s_cheek = ((u - 0.58) - (v - 0.38) * 0.38 + (broad - 0.5) * 0.04).abs();
            let s_brow = ((v - 0.28) - (u - 0.65).powi(2) * 0.30 + (fine - 0.5) * 0.025).abs();
            let suture = smooth(0.002, 0.009, s_collar)
                * smooth(0.002, 0.009, s_cheek)
                * smooth(0.003, 0.011, s_brow);

            // Subtle osteoderm radial ridges & dermal tubercles
            let tubercle = smooth(0.38, 0.74, pits) * 0.42;
            let ridge = ((u * 30.0 + v * 11.0 + broad * 4.5).sin() * 0.5 + 0.5) * 0.20;
            let h = (0.55 + (broad - 0.5) * 0.28 + tubercle + ridge) * (0.55 + 0.45 * suture);
            heights[y * n + x] = h;

            // Countershaded marine predator palette:
            // Deep oceanic bronze-slate dorsal -> weathered olive-bronze flank -> warm cream throat
            let dorsal = [0.14, 0.22, 0.24];
            let bronze = [0.42, 0.36, 0.24];
            let flank = [0.27, 0.35, 0.32];
            let belly = [0.76, 0.72, 0.58];
            let seam_col = [0.10, 0.13, 0.12];

            let plate_mix = lerp3(dorsal, bronze, smooth(0.28, 0.74, broad) * 0.78);
            let flank_mix = lerp3(plate_mix, flank, smooth(0.22, 0.62, v));
            let mut col = lerp3(flank_mix, belly, smooth(0.68, 0.94, v));

            // Organic mottled marbling & bony tubercle highlights
            let band = ((u * 20.0 + broad * 5.5).sin() * 0.5 + 0.5) * (1.0 - smooth(0.38, 0.72, v));
            col = scale3(col, 0.84 + 0.22 * band + 0.14 * tubercle);

            // Warm weathered-bone edge along snout & plate rims
            let rim_wear = smooth(0.70, 0.96, u) * (1.0 - smooth(0.55, 0.85, v)) * 0.24;
            col = lerp3(col, [0.60, 0.54, 0.40], rim_wear);

            // Subtle natural darkening in bone sutures (never harsh black bars)
            col = lerp3(seam_col, col, 0.66 + 0.34 * suture);

            let idx = (y * n + x) * 4;
            albedo[idx] = to_u8(col[0]);
            albedo[idx + 1] = to_u8(col[1]);
            albedo[idx + 2] = to_u8(col[2]);
            albedo[idx + 3] = 255;

            let ao = (0.68 + 0.32 * suture) * (0.86 + 0.14 * smooth(0.2, 0.8, h));
            let rough = (0.30 + (1.0 - suture) * 0.26 + (1.0 - tubercle) * 0.10).clamp(0.20, 0.68);
            orm[idx] = to_u8(ao);
            orm[idx + 1] = to_u8(rough);
            orm[idx + 2] = to_u8(0.04); // slight mineral sheen on wet bone
            orm[idx + 3] = 255;
        }
    }

    let normal = height_to_normal(&heights, n, 2.6);
    PbrMaterialData {
        base_color_factor: [1.0, 1.0, 1.0, 1.0],
        metallic: 0.04,
        roughness: 1.0, // driven by ORM G channel
        base_color_tex: Some(PbrTextureData {
            width: TEX_SIZE,
            height: TEX_SIZE,
            rgba: albedo,
        }),
        normal_tex: Some(PbrTextureData {
            width: TEX_SIZE,
            height: TEX_SIZE,
            rgba: normal,
        }),
        orm_tex: Some(PbrTextureData {
            width: TEX_SIZE,
            height: TEX_SIZE,
            rgba: orm,
        }),
        ..Default::default()
    }
}

/// Generates 512×512 PBR maps (Albedo, Normal, ORM) for sleek wet countershaded placoderm skin,
/// shark-like dorsal saddle bars, lateral sensory line, and delicate fin-ray relief.
fn build_skin_textures() -> PbrMaterialData {
    let n = TEX_SIZE as usize;
    let mut heights = vec![0.0f32; n * n];
    let mut albedo = vec![0u8; n * n * 4];
    let mut orm = vec![0u8; n * n * 4];

    for y in 0..n {
        let v = y as f32 / (n - 1) as f32; // 0 = top, 1 = belly
        for x in 0..n {
            let u = x as f32 / (n - 1) as f32; // 0 = tail tip, 1 = shoulder
            let p = Vec3::new(u * 5.5, v * 4.0, 2.7);

            let mottle = fbm3(p * 1.4, 4);
            let micro = fbm3(p * 16.0, 2);

            // Sleek tiger/mackerel marine saddle markings on upper flanks
            let saddle_wave = (u * 28.0 + (mottle - 0.5) * 4.2 + v * 3.5).sin();
            let saddle = smooth(0.15, 0.85, saddle_wave) * (1.0 - smooth(0.42, 0.68, v));

            // Faint lateral line running mid-flank
            let lat_line = 1.0 - smooth(0.006, 0.020, (v - 0.48 - (u - 0.5) * 0.06).abs());

            // Fine dermal denticle / fin-ray texture (very subtle & smooth, no chitin noise!)
            let ray = ((u * 55.0 + v * 20.0).sin() * 0.5 + 0.5) * 0.14;
            let h = 0.50 + (mottle - 0.5) * 0.10 + (micro - 0.5) * 0.08 + ray - lat_line * 0.16;
            heights[y * n + x] = h;

            let dorsal = [0.11, 0.21, 0.27];
            let mid = [0.22, 0.35, 0.38];
            let bronze_tint = [0.33, 0.35, 0.28];
            let belly = [0.80, 0.78, 0.68];
            let stripe_col = [0.07, 0.13, 0.17];

            let upper = lerp3(dorsal, bronze_tint, smooth(0.35, 0.75, mottle) * 0.45);
            let flank = lerp3(upper, mid, smooth(0.20, 0.58, v));
            let mut col = lerp3(flank, belly, smooth(0.72, 0.96, v));
            col = lerp3(col, stripe_col, saddle * 0.52);
            col = lerp3(col, [0.44, 0.52, 0.50], lat_line * 0.30);

            // Darker predatory trailing edge near tail/fin tips
            let tip_dark = 1.0 - smooth(0.0, 0.18, u) * 0.22;
            col = scale3(col, tip_dark);

            let idx = (y * n + x) * 4;
            albedo[idx] = to_u8(col[0]);
            albedo[idx + 1] = to_u8(col[1]);
            albedo[idx + 2] = to_u8(col[2]);
            albedo[idx + 3] = 255;

            let ao = 0.90 + 0.10 * smooth(0.2, 0.8, h) - lat_line * 0.12;
            let rough = (0.22 + (1.0 - v) * 0.06 + (micro - 0.5) * 0.06).clamp(0.16, 0.38);
            orm[idx] = to_u8(ao);
            orm[idx + 1] = to_u8(rough);
            orm[idx + 2] = 0;
            orm[idx + 3] = 255;
        }
    }

    let normal = height_to_normal(&heights, n, 1.35);
    PbrMaterialData {
        base_color_factor: [1.0, 1.0, 1.0, 1.0],
        metallic: 0.0,
        roughness: 1.0,
        base_color_tex: Some(PbrTextureData {
            width: TEX_SIZE,
            height: TEX_SIZE,
            rgba: albedo,
        }),
        normal_tex: Some(PbrTextureData {
            width: TEX_SIZE,
            height: TEX_SIZE,
            rgba: normal,
        }),
        orm_tex: Some(PbrTextureData {
            width: TEX_SIZE,
            height: TEX_SIZE,
            rgba: orm,
        }),
        ..Default::default()
    }
}

fn height_to_normal(heights: &[f32], n: usize, strength: f32) -> Vec<u8> {
    let mut out = vec![0u8; n * n * 4];
    for y in 0..n {
        let ym = y.saturating_sub(1);
        let yp = (y + 1).min(n - 1);
        for x in 0..n {
            let xm = x.saturating_sub(1);
            let xp = (x + 1).min(n - 1);
            let dx = (heights[y * n + xp] - heights[y * n + xm]) * strength;
            let dy = (heights[yp * n + x] - heights[ym * n + x]) * strength;
            let nrm = Vec3::new(-dx, -dy, 1.0).normalize();
            let idx = (y * n + x) * 4;
            out[idx] = to_u8(nrm.x * 0.5 + 0.5);
            out[idx + 1] = to_u8(nrm.y * 0.5 + 0.5);
            out[idx + 2] = to_u8(nrm.z * 0.5 + 0.5);
            out[idx + 3] = 255;
        }
    }
    out
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn scale3(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}
