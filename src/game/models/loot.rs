//! Things that units carry, as they are seen on the ground: the base is at y = 0.

use glam::Quat;

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Army backpack lying on its back.
pub fn backpack() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let (cloth, dark) = (srgb(0.42, 0.42, 0.29), srgb(0.24, 0.25, 0.17));
    b.rbox(v3(0.0, 0.11, 0.0), v3(0.34, 0.20, 0.50), 0.05, cloth);
    b.rbox(v3(0.0, 0.215, -0.08), v3(0.25, 0.07, 0.24), 0.025, cloth);
    b.rbox(v3(0.0, 0.17, 0.23), v3(0.32, 0.11, 0.12), 0.04, dark);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.19, 0.10, -0.05), v3(0.08, 0.14, 0.24), 0.03, cloth);
        b.bx(v3(s * 0.08, 0.232, 0.07), v3(0.022, 0.030, 0.30), dark);
        b.tube(&[v3(s * 0.10, 0.05, 0.22), v3(s * 0.20, 0.025, 0.30), v3(s * 0.22, 0.02, 0.10), v3(s * 0.15, 0.04, -0.20)], 0.018, 0.018, 6, dark);
    }
    b.finish_grounded()
}

/// Twenty liters of fuel, standing.
pub fn jerry_can() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (red, dark) = (srgb(0.62, 0.15, 0.09), srgb(0.40, 0.09, 0.06));
    b.rbox(v3(0.0, 0.205, 0.0), v3(0.34, 0.41, 0.165), 0.035, red);
    // The pressed cross of its sides
    for s in [-1.0f32, 1.0] {
        for a in [-0.72f32, 0.72] {
            b.bx_rot(v3(0.0, 0.20, s * 0.084), v3(0.030, 0.36, 0.010), Quat::from_rotation_z(a), dark);
        }
    }
    for z in [-0.045f32, 0.0, 0.045] {
        b.rbox(v3(-0.03, 0.452, z), v3(0.17, 0.018, 0.018), 0.006, dark);
    }
    for x in [-0.105f32, 0.045] {
        b.rbox(v3(x, 0.428, 0.0), v3(0.020, 0.05, 0.11), 0.006, dark);
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.115, 0.39, 0.0), v3(0.135, 0.455, 0.0), 0.032, 0.030, 12, srgb(0.30, 0.30, 0.30));
    b.finish_grounded()
}

/// White case with a red cross.
pub fn med_case() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (white, red, trim) = (srgb(0.86, 0.86, 0.82), srgb(0.72, 0.05, 0.05), srgb(0.30, 0.31, 0.30));
    b.rbox(v3(0.0, 0.075, 0.0), v3(0.36, 0.15, 0.26), 0.025, white);
    b.bx(v3(0.0, 0.152, 0.0), v3(0.050, 0.008, 0.16), red);
    b.bx(v3(0.0, 0.1515, 0.0), v3(0.16, 0.008, 0.050), red);
    b.bx(v3(0.0, 0.085, 0.0), v3(0.364, 0.008, 0.264), trim);
    b.rbox(v3(0.0, 0.080, 0.145), v3(0.12, 0.022, 0.022), 0.006, trim);
    for x in [-0.11f32, 0.11] {
        b.bx(v3(x, 0.085, 0.133), v3(0.030, 0.045, 0.010), trim);
    }
    b.finish_grounded()
}

/// Ammunition can: any magazine or belt.
pub fn ammo_can() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (olive, dark) = (srgb(0.27, 0.31, 0.18), srgb(0.17, 0.20, 0.12));
    b.rbox(v3(0.0, 0.080, 0.0), v3(0.14, 0.16, 0.28), 0.010, olive);
    b.rbox(v3(0.0, 0.168, 0.0), v3(0.15, 0.022, 0.29), 0.006, dark);
    b.rbox(v3(0.0, 0.194, 0.0), v3(0.020, 0.012, 0.13), 0.004, dark);
    for z in [-0.06f32, 0.06] {
        b.bx(v3(0.0, 0.184, z), v3(0.016, 0.022, 0.012), dark);
    }
    b.bx(v3(0.0, 0.130, 0.143), v3(0.040, 0.070, 0.010), dark);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.071, 0.095, 0.0), v3(0.004, 0.022, 0.16), srgb(0.80, 0.66, 0.22));
    }
    b.finish_grounded()
}
