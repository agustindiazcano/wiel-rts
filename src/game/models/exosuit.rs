//! Breacher exosuit: three meters of armor around a pilot who can be seen in it. Every part has its
//! pivot at the origin and hangs from it; `game/exosuit.rs` puts them together.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const STEEL: Rgb = [0.115, 0.122, 0.130];
const DARK: Rgb = [0.028, 0.030, 0.034];
const STRIPE: Rgb = [0.560, 0.330, 0.020];

fn paint() -> Rgb {
    srgb(0.40, 0.43, 0.33)
}

/// Hips over the ground, length of the thigh and of the shin with its foot.
pub const HIPS: f32 = 1.42;
pub const THIGH: f32 = 0.62;
pub const HIP_X: f32 = 0.40;
/// Shoulder from the hips, and length of the upper arm.
pub const SHOULDER: Vec3 = Vec3::new(0.86, 0.98, 0.02);
pub const UPPER_ARM: f32 = 0.52;
/// End of the barrels, from the elbow.
pub const MUZZLE: f32 = 1.28;

/// Torso, with an open cage where the pilot is. Its origin is between the hips.
pub fn body() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let coat = paint();
    b.rbox(v3(0.0, 0.02, 0.0), v3(0.74, 0.36, 0.52), 0.06, mul_rgb(coat, 0.7));
    b.rbox(v3(0.0, 0.34, 0.16), v3(0.92, 0.34, 0.50), 0.08, coat);
    b.rbox(v3(0.0, 0.72, -0.40), v3(1.16, 1.12, 0.34), 0.08, mul_rgb(coat, 0.85));
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.54, 0.62, 0.02), v3(0.20, 0.72, 0.72), 0.06, coat);
        b.rbox(v3(s * 0.66, 1.05, -0.04), v3(0.44, 0.34, 0.62), 0.08, mul_rgb(coat, 0.9));
        b.mat(MAT_GUNMETAL);
        // Cage in front of the pilot and over them
        b.tube(&[v3(s * 0.44, 0.52, 0.42), v3(s * 0.46, 0.96, 0.50), v3(s * 0.36, 1.44, 0.30), v3(s * 0.32, 1.52, -0.30)], 0.040, 0.040, 7, STEEL);
        b.cyl(v3(s * 0.70, 0.95, -0.62), v3(s * 0.70, 1.55, -0.66), 0.075, 0.09, 8, DARK);
        // Lamps
        b.rbox(v3(s * 0.62, 1.28, 0.24), v3(0.26, 0.16, 0.14), 0.03, DARK);
        b.mat(MAT_GLOW);
        b.bx(v3(s * 0.62, 1.28, 0.315), v3(0.20, 0.10, 0.02), [1.0, 0.92, 0.72]);
        b.mat(MAT_PAINT);
    }
    b.mat(MAT_GUNMETAL);
    for (y, z, w) in [(0.96f32, 0.50f32, 0.46f32), (1.44, 0.30, 0.36), (1.52, -0.30, 0.32)] {
        b.cyl(v3(-w, y, z), v3(w, y, z), 0.036, 0.036, 7, STEEL);
    }
    // Reactor on the back
    b.cyl(v3(-0.42, 0.62, -0.74), v3(0.42, 0.62, -0.74), 0.24, 0.24, 14, STEEL);
    b.rbox(v3(0.0, 1.05, -0.68), v3(0.70, 0.42, 0.30), 0.05, DARK);
    b.mat(MAT_GLOW);
    for k in 0..4 {
        b.bx(v3(-0.30 + 0.2 * k as f32, 0.62, -0.985), v3(0.10, 0.18, 0.02), [0.16, 0.72, 0.95]);
    }
    // Rockets over the left shoulder
    b.mat(MAT_PAINT);
    b.rbox(v3(0.74, 1.55, -0.16), v3(0.46, 0.38, 0.74), 0.04, mul_rgb(coat, 0.8));
    b.mat(MAT_PLAIN);
    for k in 0..6 {
        let c = v3(0.61 + 0.13 * (k % 3) as f32, 1.47 + 0.16 * (k / 3) as f32, 0.215);
        b.cyl(c, c + Vec3::Z * 0.01, 0.052, 0.052, 8, [0.30, 0.05, 0.02]);
    }
    b.mat(MAT_PAINT);
    for k in 0..6 {
        b.bx(v3(-0.40 + 0.16 * k as f32, 0.44, 0.412), v3(0.08, 0.10, 0.012), if k % 2 == 0 { STRIPE } else { DARK });
    }
    b.finish_raw()
}

/// Thigh, from the hip down.
pub fn thigh() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.cyl(v3(-0.17, 0.0, 0.0), v3(0.17, 0.0, 0.0), 0.17, 0.17, 12, STEEL);
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, -0.32, 0.03), v3(0.30, 0.50, 0.36), 0.06, paint());
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.18, -THIGH, 0.0), v3(0.18, -THIGH, 0.0), 0.13, 0.13, 12, DARK);
    b.cyl(v3(0.0, -0.10, -0.20), v3(0.0, -0.56, -0.16), 0.045, 0.035, 7, [0.35, 0.36, 0.38]);
    b.finish_raw()
}

/// Shin and foot, from the knee down to the ground.
pub fn shin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let drop = HIPS - THIGH;
    b.rbox(v3(0.0, -0.30, 0.02), v3(0.32, 0.56, 0.38), 0.07, mul_rgb(paint(), 0.92));
    b.rbox(v3(0.0, -0.05, 0.20), v3(0.28, 0.24, 0.10), 0.03, mul_rgb(paint(), 0.7));
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.10 - drop, 0.10), v3(0.42, 0.20, 0.78), 0.05, STEEL);
    b.rbox(v3(0.0, 0.05 - drop, 0.42), v3(0.44, 0.10, 0.24), 0.03, DARK);
    b.cyl(v3(-0.14, 0.24 - drop, 0.0), v3(0.14, 0.24 - drop, 0.0), 0.11, 0.11, 10, DARK);
    b.finish_raw()
}

/// Upper arm, from the shoulder down.
pub fn arm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.blob(Vec3::ZERO, Vec3::splat(0.20), 2.0, Quat::IDENTITY, 12, STEEL);
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, -0.26, 0.0), v3(0.24, 0.40, 0.28), 0.05, paint());
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.15, -UPPER_ARM, 0.0), v3(0.15, -UPPER_ARM, 0.0), 0.12, 0.12, 10, DARK);
    b.finish_raw()
}

/// Forearm with the rotary cannon, from the elbow toward +Z, without its barrels.
pub fn cannon() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.0, 0.20), v3(0.28, 0.30, 0.62), 0.05, paint());
    b.rbox(v3(0.0, 0.17, 0.12), v3(0.18, 0.08, 0.40), 0.02, mul_rgb(paint(), 0.7));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.0, 0.50), v3(0.0, 0.0, 0.66), 0.165, 0.150, 14, DARK);
    b.rbox(v3(-0.20, -0.04, 0.16), v3(0.16, 0.30, 0.36), 0.03, STEEL);
    // Belt of rounds up to the back
    let path: Vec<Vec3> = (0..=8).map(|k| { let t = k as f32 / 8.0; v3(-0.26 - 0.06 * (t * PI).sin(), 0.05 + 0.10 * t, 0.10 - 0.42 * t) }).collect();
    b.tube(&path, 0.055, 0.055, 6, [0.36, 0.24, 0.07]);
    b.mat(MAT_PAINT);
    for k in 0..4 {
        b.bx(v3(0.1425, 0.0, 0.02 + 0.10 * k as f32), v3(0.006, 0.16, 0.05), if k % 2 == 0 { STRIPE } else { DARK });
    }
    b.finish_raw()
}

/// The six barrels, around the axis on which they turn.
pub fn barrels() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    for k in 0..6 {
        let (s, c) = (k as f32 / 6.0 * TAU).sin_cos();
        b.cyl(v3(c * 0.092, s * 0.092, 0.60), v3(c * 0.092, s * 0.092, MUZZLE), 0.030, 0.028, 8, STEEL);
        b.cyl(v3(c * 0.092, s * 0.092, MUZZLE - 0.002), v3(c * 0.092, s * 0.092, MUZZLE + 0.002), 0.019, 0.019, 8, [0.004; 3]);
    }
    for z in [0.78f32, 1.02, 1.22] {
        b.cyl(v3(0.0, 0.0, z - 0.018), v3(0.0, 0.0, z + 0.018), 0.132, 0.132, 14, DARK);
    }
    b.finish_raw()
}

/// Forearm with the flamethrower, and the claw under it.
pub fn torch() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.0, 0.18), v3(0.28, 0.28, 0.58), 0.05, paint());
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.05, 0.40), v3(0.0, 0.05, 0.98), 0.075, 0.060, 10, STEEL);
    b.cyl(v3(0.0, 0.05, 0.94), v3(0.0, 0.05, 1.08), 0.085, 0.105, 12, DARK);
    b.cyl(v3(0.19, 0.06, -0.02), v3(0.19, 0.06, 0.44), 0.085, 0.085, 10, [0.42, 0.10, 0.05]);
    b.tube(&[v3(0.19, 0.06, 0.44), v3(0.16, 0.12, 0.58), v3(0.05, 0.10, 0.62)], 0.022, 0.022, 6, DARK);
    for s in [-1.0f32, 0.0, 1.0] {
        b.tube(&[v3(s * 0.09, -0.12, 0.42), v3(s * 0.15, -0.16, 0.64), v3(s * 0.08, -0.12, 0.84)], 0.042, 0.020, 6, STEEL);
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, -0.045, 1.05), Vec3::splat(0.022), 2.0, Quat::IDENTITY, 6, [0.25, 0.55, 1.0]);
    b.finish_raw()
}

/// What the pilot has around their eyes: x to the right, y up and z ahead of the view.
pub fn cockpit() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (edge, col) = (mul_rgb(DARK, 1.5), mul_rgb(STEEL, 0.8));
    for s in [-1.0f32, 1.0] {
        // Posts of the cage, that open toward the bottom
        b.tube(&[v3(s * 0.46, 0.44, 0.62), v3(s * 0.60, 0.12, 0.70), v3(s * 0.66, -0.20, 0.66), v3(s * 0.60, -0.50, 0.56)], 0.028, 0.034, 8, col);
        b.tube(&[v3(s * 0.46, 0.44, 0.62), v3(s * 0.52, 0.47, 0.20), v3(s * 0.52, 0.44, -0.20)], 0.028, 0.028, 8, col);
        b.rbox_rot(v3(s * 0.47, -0.395, 0.62), v3(0.24, 0.07, 0.16), Quat::from_rotation_z(s * 0.22), 0.012, edge);
        b.mat(MAT_GLOW);
        for k in 0..3 {
            b.bx(v3(s * (0.40 + 0.055 * k as f32), -0.366 + 0.012 * k as f32, 0.545), v3(0.026, 0.012, 0.006), [[0.10, 0.75, 0.35], [0.75, 0.42, 0.06], [0.70, 0.08, 0.04]][k]);
        }
        b.mat(MAT_GUNMETAL);
    }
    b.cyl(v3(-0.47, 0.44, 0.62), v3(0.47, 0.44, 0.62), 0.030, 0.030, 8, col);
    b.rbox(v3(0.0, 0.455, 0.60), v3(0.26, 0.055, 0.10), 0.012, edge);
    // Dash
    b.rbox_rot(v3(0.0, -0.46, 0.60), v3(1.05, 0.10, 0.20), Quat::from_rotation_x(0.35), 0.02, edge);
    b.mat(MAT_GLOW);
    b.bx_rot(v3(0.0, -0.402, 0.60), v3(0.30, 0.004, 0.09), Quat::from_rotation_x(0.35), [0.02, 0.10, 0.075]);
    b.finish_raw()
}
