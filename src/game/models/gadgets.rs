//! Charges, the claymore and the sentry gun that a unit carries. Their bases are at y = 0 and they
//! point to +Z.

use glam::Quat;

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const OLIVE: Rgb = [0.105, 0.125, 0.055];
const DARK: Rgb = [0.030, 0.033, 0.030];

/// Two blocks taped together, with the receiver on top. `body` tells the kinds apart.
fn charge(body: Rgb, lamp: Rgb) -> MeshBuilder {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for x in [-0.075f32, 0.075] {
        b.rbox(v3(x, 0.045, 0.0), v3(0.14, 0.09, 0.30), 0.012, body);
    }
    for z in [-0.09f32, 0.09] {
        b.bx(v3(0.0, 0.046, z), v3(0.302, 0.096, 0.035), DARK);
    }
    b.rbox(v3(0.0, 0.110, 0.0), v3(0.12, 0.045, 0.10), 0.008, srgb(0.20, 0.21, 0.20));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.045, 0.13, -0.035), v3(0.055, 0.27, -0.05), 0.004, 0.003, 6, DARK);
    b.mat(MAT_PLAIN);
    b.tube(&[v3(-0.03, 0.13, 0.03), v3(-0.07, 0.15, 0.09), v3(-0.09, 0.095, 0.12)], 0.006, 0.006, 6, srgb(0.70, 0.12, 0.08));
    b.tube(&[v3(0.02, 0.13, 0.04), v3(0.05, 0.15, 0.10), v3(0.07, 0.095, 0.13)], 0.006, 0.006, 6, srgb(0.80, 0.66, 0.14));
    b.mat(MAT_GLOW);
    b.blob(v3(-0.03, 0.137, -0.02), v3(0.011, 0.009, 0.011), 2.0, Quat::IDENTITY, 8, lamp);
    b
}

pub fn c4() -> MeshData {
    charge(srgb(0.72, 0.68, 0.54), [1.0, 0.06, 0.03]).finish_grounded()
}

/// Four thin bottles of thickened fuel around the receiver.
pub fn fire_charge() -> MeshData {
    let mut b = charge(srgb(0.60, 0.20, 0.10), [1.0, 0.45, 0.05]);
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.185, 0.055, -0.15), v3(s * 0.185, 0.055, 0.13), 0.050, 0.050, 14, srgb(0.70, 0.24, 0.08));
        b.cyl(v3(s * 0.185, 0.055, 0.13), v3(s * 0.185, 0.055, 0.17), 0.022, 0.018, 10, DARK);
    }
    b.finish_grounded()
}

pub fn gas_charge() -> MeshData {
    let mut b = charge(srgb(0.30, 0.36, 0.20), [0.30, 1.0, 0.10]);
    b.mat(MAT_PAINT);
    b.cyl(v3(0.0, 0.17, -0.16), v3(0.0, 0.17, 0.14), 0.062, 0.062, 16, srgb(0.46, 0.60, 0.16));
    b.cyl(v3(0.0, 0.17, -0.02), v3(0.0, 0.17, 0.02), 0.064, 0.064, 16, srgb(0.85, 0.75, 0.12));
    b.cyl(v3(0.0, 0.17, 0.14), v3(0.0, 0.17, 0.19), 0.024, 0.020, 10, DARK);
    b.finish_grounded()
}

/// Curved mine on two pairs of legs: it throws its steel balls to +Z.
pub fn claymore() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for k in 0..7 {
        let a = (k as f32 - 3.0) * 0.17;
        // The hollow side looks back.
        let at = v3(a.sin() * 0.26, 0.20, a.cos() * 0.26 - 0.26);
        b.rbox_rot(at, v3(0.050, 0.15, 0.045), Quat::from_rotation_y(a), 0.006, OLIVE);
    }
    for s in [-1.0f32, 1.0] {
        for z in [-0.06f32, 0.06] {
            b.cyl(v3(s * 0.075, 0.14, -0.015), v3(s * 0.10, 0.0, z - 0.015), 0.006, 0.005, 6, DARK);
        }
    }
    b.rbox(v3(0.0, 0.290, -0.005), v3(0.05, 0.030, 0.03), 0.006, DARK);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.07, 0.27, -0.01), v3(s * 0.07, 0.315, -0.01), 0.011, 0.009, 8, DARK);
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.31, -0.005), v3(0.007, 0.007, 0.007), 2.0, Quat::IDENTITY, 6, [1.0, 0.08, 0.04]);
    b.finish_grounded()
}

/// Height of the hinge of the sentry, and from it to the muzzle.
pub const HINGE: f32 = 0.86;
pub const MUZZLE: f32 = 0.78;

/// Three legs and the column.
pub fn sentry_base() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let steel = srgb(0.42, 0.44, 0.42);
    for k in 0..3 {
        let q = Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 3.0);
        b.cyl(q * v3(0.0, 0.52, 0.05), q * v3(0.0, 0.05, 0.52), 0.030, 0.024, 10, steel);
        b.cyl(q * v3(0.0, 0.26, 0.05), q * v3(0.0, 0.22, 0.34), 0.014, 0.014, 8, steel);
        b.rbox_rot(q * v3(0.0, 0.025, 0.54), v3(0.13, 0.05, 0.16), q, 0.012, DARK);
    }
    b.mat(MAT_PAINT);
    b.cyl(v3(0.0, 0.20, 0.0), v3(0.0, 0.70, 0.0), 0.062, 0.055, 16, OLIVE);
    b.cyl(v3(0.0, 0.66, 0.0), v3(0.0, 0.73, 0.0), 0.115, 0.115, 20, DARK);
    b.finish_grounded()
}

/// What turns: the hinge is at the origin.
pub fn sentry_head() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.135, -0.03, 0.0), v3(0.030, 0.22, 0.16), 0.010, DARK);
    }
    b.rbox(v3(0.0, 0.02, -0.06), v3(0.22, 0.20, 0.52), 0.030, OLIVE);
    b.rbox(v3(0.0, 0.135, -0.10), v3(0.13, 0.05, 0.26), 0.012, DARK);
    // Ammunition box on its left, with the belt
    b.rbox(v3(0.23, -0.03, -0.06), v3(0.15, 0.22, 0.30), 0.016, mul_rgb(OLIVE, 0.75));
    b.mat(MAT_GUNMETAL);
    b.tube(&[v3(0.22, 0.08, -0.02), v3(0.17, 0.12, 0.0), v3(0.10, 0.07, 0.02)], 0.026, 0.026, 8, srgb(0.72, 0.56, 0.22));
    let steel = srgb(0.30, 0.31, 0.32);
    for x in [-0.045f32, 0.045] {
        b.cyl(v3(x, 0.02, 0.18), v3(x, 0.02, MUZZLE), 0.020, 0.017, 12, steel);
        b.cyl(v3(x, 0.02, MUZZLE - 0.10), v3(x, 0.02, MUZZLE), 0.028, 0.028, 12, steel);
    }
    b.cyl(v3(0.0, 0.02, 0.20), v3(0.0, 0.02, 0.46), 0.075, 0.068, 16, mul_rgb(steel, 0.8));
    // Its eye
    b.mat(MAT_PAINT);
    b.rbox(v3(-0.155, 0.10, 0.12), v3(0.09, 0.08, 0.14), 0.012, DARK);
    b.mat(MAT_GLOW);
    b.cyl(v3(-0.155, 0.10, 0.185), v3(-0.155, 0.10, 0.196), 0.026, 0.026, 14, [1.0, 0.10, 0.04]);
    b.finish()
}

/// Folded in its case.
pub fn sentry_case() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.17, 0.0), v3(0.82, 0.30, 0.42), 0.025, OLIVE);
    b.bx(v3(0.0, 0.19, 0.0), v3(0.83, 0.012, 0.43), DARK);
    for x in [-0.25f32, 0.25] {
        b.rbox(v3(x, 0.20, 0.215), v3(0.06, 0.08, 0.02), 0.006, srgb(0.50, 0.50, 0.46));
    }
    b.tube(&[v3(-0.09, 0.23, 0.215), v3(-0.07, 0.26, 0.25), v3(0.07, 0.26, 0.25), v3(0.09, 0.23, 0.215)], 0.012, 0.012, 8, DARK);
    b.finish_grounded()
}
