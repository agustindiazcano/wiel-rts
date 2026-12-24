//! Bulldozer, rover, armored carrier of the colony and the large lander. Nose to +Z, wheels on y = 0.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;
const RUBBER: Rgb = [0.018, 0.018, 0.019];
const DARK: Rgb = [0.035, 0.036, 0.040];
const LAMP: Rgb = [1.0, 0.95, 0.80];
const TAIL: Rgb = [0.9, 0.05, 0.03];

/// Wheel at (x, z) of radius `r` and width `w`, with its hub on the outer side.
fn wheel(b: &mut MeshBuilder, x: f32, z: f32, r: f32, w: f32, hub: Rgb) {
    let s = x.signum();
    b.mat(MAT_MOLDED);
    let p = |k: f32| v3(x + s * k, r, z);
    b.cyl(p(-w * 0.5), p(-w * 0.36), r * 0.86, r, 22, RUBBER);
    b.cyl(p(-w * 0.36), p(w * 0.36), r, r, 22, RUBBER);
    b.cyl(p(w * 0.36), p(w * 0.5), r, r * 0.86, 22, RUBBER);
    for k in 0..16 {
        let q = Quat::from_rotation_x(k as f32 / 16.0 * TAU);
        b.bx_rot(v3(x, r, z) + q * v3(0.0, r * 0.985, 0.0), v3(w * 0.8, r * 0.05, r * 0.13), q, mul_rgb(RUBBER, 1.5));
    }
    b.mat(MAT_PAINT);
    b.cyl(p(w * 0.40), p(w * 0.53), r * 0.60, r * 0.52, 18, hub);
    b.cyl(p(w * 0.53), p(w * 0.60), r * 0.20, r * 0.16, 12, mul_rgb(hub, 0.6));
}

/// Track with its rollers: centers at `z0` and `z1`, radius `r`, width `w`.
fn track(b: &mut MeshBuilder, x: f32, z0: f32, z1: f32, r: f32, w: f32) {
    let (len, arc) = (z1 - z0, PI * r);
    let total = 2.0 * (len + arc);
    b.mat(MAT_GUNMETAL);
    for k in 0..46 {
        let d = k as f32 / 46.0 * total;
        // Along the top, around the nose, back along the bottom and around the tail
        let (p, a) = if d < len {
            (v3(x, r * 2.0, z0 + d), 0.0)
        } else if d < len + arc {
            let a = (d - len) / r;
            (v3(x, r + r * a.cos(), z1 + r * a.sin()), a)
        } else if d < 2.0 * len + arc {
            (v3(x, 0.0, z1 - (d - len - arc)), PI)
        } else {
            let a = PI + (d - 2.0 * len - arc) / r;
            (v3(x, r + r * a.cos(), z0 + r * a.sin()), a)
        };
        let q = Quat::from_rotation_x(a);
        b.bx_rot(p - q * v3(0.0, 0.04, 0.0), v3(w, 0.07, total / 46.0 * 0.92), q, DARK);
        b.bx_rot(p + q * v3(0.0, 0.005, 0.0), v3(w, 0.05, 0.05), q, mul_rgb(DARK, 1.8));
    }
    for k in 0..6 {
        let z = z0 + len * k as f32 / 5.0;
        let (r, y) = if k == 0 || k == 5 { (r * 0.86, r) } else { (r * 0.42, r * 0.42 + 0.08) };
        b.cyl(v3(x - w * 0.42, y, z), v3(x + w * 0.42, y, z), r, r, 16, mul_rgb(DARK, 2.2));
    }
}

/// Bulldozer of 5.8 m with its blade.
pub fn dozer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (yellow, low) = (srgb(0.86, 0.62, 0.12), srgb(0.62, 0.43, 0.09));
    for s in [-1.0f32, 1.0] {
        track(&mut b, s * 1.12, -1.75, 1.35, 0.52, 0.58);
        b.mat(MAT_PAINT);
        b.rbox(v3(s * 1.12, 0.62, -0.2), v3(0.36, 0.42, 2.7), 0.05, low);
        b.rbox(v3(s * 1.12, 1.18, -0.6), v3(0.66, 0.08, 2.6), 0.03, low);
    }
    b.rbox(v3(0.0, 0.90, -0.1), v3(1.55, 0.72, 3.9), 0.08, low);
    b.rbox(v3(0.0, 1.62, 0.95), v3(1.25, 0.90, 1.85), 0.10, yellow);
    for k in 0..7 {
        b.bx(v3(0.0, 1.30 + k as f32 * 0.10, 1.885), v3(0.95, 0.045, 0.03), DARK);
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..5 {
            b.bx(v3(s * 0.635, 1.62, 0.45 + k as f32 * 0.20), v3(0.02, 0.45, 0.09), DARK);
        }
    }
    b.cyl(v3(0.32, 2.05, 1.0), v3(0.32, 2.75, 1.0), 0.07, 0.07, 10, DARK);
    // Cabin with its cage
    b.rbox(v3(0.0, 1.55, -0.95), v3(1.70, 0.80, 1.70), 0.06, yellow);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 2.40, -0.95), v3(1.46, 0.95, 1.46), 0.03, [0.030, 0.042, 0.050]);
    b.mat(MAT_PAINT);
    for (x, z) in [(-0.78f32, -1.72f32), (0.78, -1.72), (-0.78, -0.18), (0.78, -0.18)] {
        b.rbox(v3(x, 2.42, z), v3(0.11, 1.05, 0.11), 0.02, yellow);
    }
    b.rbox(v3(0.0, 2.98, -0.95), v3(1.85, 0.14, 1.85), 0.04, yellow);
    b.mat(MAT_GLOW);
    b.cyl(v3(0.0, 3.05, -1.3), v3(0.0, 3.22, -1.3), 0.10, 0.08, 12, [1.0, 0.50, 0.05]);
    for s in [-0.65f32, 0.65] {
        b.bx(v3(s, 2.93, 0.01), v3(0.26, 0.12, 0.05), LAMP);
    }
    // Blade: a curved plate in slats, between two arms
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 1.50, 0.55, -0.9), v3(s * 1.52, 0.50, 1.6), v3(s * 1.30, 0.50, 2.55)], 0.12, 0.12, 8, low);
        b.cyl(v3(s * 0.45, 1.45, 1.7), v3(s * 0.50, 0.95, 2.6), 0.07, 0.05, 8, mul_rgb(DARK, 4.0));
        b.rbox(v3(s * 1.74, 0.66, 2.80), v3(0.06, 1.24, 0.50), 0.02, low);
    }
    let curve = |k: f32| v3(0.0, 0.05 + k * 1.22, 2.62 + 0.34 * (2.0 * k - 1.0).powi(2));
    for i in 0..8 {
        let (p, q) = (curve(i as f32 / 8.0), curve((i + 1) as f32 / 8.0));
        let turn = Quat::from_rotation_arc(Vec3::Y, (q - p).normalize());
        b.bx_rot((p + q) * 0.5, v3(3.5, (q - p).length() * 1.06, 0.07), turn, yellow);
    }
    b.mat(MAT_GUNMETAL);
    b.bx(v3(0.0, 0.08, 3.00), v3(3.5, 0.16, 0.06), mul_rgb(DARK, 5.0));
    // Ripper
    for s in [-0.5f32, 0.0, 0.5] {
        b.tube(&[v3(s, 1.0, -2.1), v3(s, 0.75, -2.65), v3(s, 0.22, -2.55)], 0.08, 0.04, 6, mul_rgb(DARK, 2.5));
    }
    b.finish_grounded()
}

/// Rover of the colony: six wheels, open frame and a pressurized cabin, 5.2 m long.
pub fn rover() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (white, orange, grey) = (srgb(0.82, 0.82, 0.80), srgb(0.86, 0.42, 0.12), srgb(0.38, 0.39, 0.41));
    for z in [-1.85f32, 0.0, 1.85] {
        for s in [-1.0f32, 1.0] {
            wheel(&mut b, s * 1.22, z, 0.56, 0.46, grey);
            b.tube(&[v3(s * 1.0, 0.56, z), v3(s * 0.75, 0.95, z), v3(s * 0.35, 0.98, z)], 0.07, 0.07, 8, grey);
        }
    }
    b.rbox(v3(0.0, 0.95, 0.0), v3(1.30, 0.34, 4.9), 0.08, grey);
    let hull = |z: f32, rx: f32, ry: f32, c: Rgb| rz(0.0, 1.78, z, rx, ry, c).p(3.6);
    b.loft(&[hull(-1.1, 0.80, 0.62, white), hull(-0.9, 0.98, 0.76, white), hull(0.9, 1.00, 0.78, white), hull(1.6, 0.92, 0.70, white), hull(2.05, 0.60, 0.44, white)], 28, true, true);
    b.loft(&[hull(-0.25, 1.012, 0.79, orange), hull(0.10, 1.014, 0.79, orange)], 28, true, true);
    // Bubble of the cabin
    b.mat(MAT_PLAIN);
    b.blob(v3(0.0, 2.02, 1.55), v3(0.74, 0.52, 0.66), 2.6, Quat::from_rotation_x(0.25), 22, [0.020, 0.045, 0.060]);
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 1.35, -1.85), v3(1.55, 0.55, 1.35), 0.06, grey);
    for (x, c) in [(-0.40f32, orange), (0.40, white)] {
        b.rbox(v3(x, 1.88, -1.85), v3(0.68, 0.52, 1.1), 0.05, c);
    }
    b.cyl(v3(-0.75, 2.4, -0.6), v3(-0.75, 3.4, -0.75), 0.02, 0.01, 6, grey);
    b.cyl(v3(0.55, 2.45, -0.5), v3(0.55, 2.75, -0.5), 0.04, 0.04, 8, grey);
    b.cyl(v3(0.55, 2.74, -0.5), v3(0.55, 2.90, -0.5), 0.05, 0.36, 18, white);
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.45, 1.36, 2.10), v3(0.34, 0.10, 0.05), LAMP);
        b.bx(v3(s * 0.62, 2.52, 0.75), v3(0.24, 0.10, 0.08), LAMP);
        b.bx(v3(s * 0.62, 1.12, -2.47), v3(0.22, 0.08, 0.03), TAIL);
    }
    b.finish_grounded()
}

/// Middle of the turret of the carrier, and how far its muzzles are.
pub const APC_GUN: Vec3 = Vec3::new(0.0, 2.92, -0.3);
pub const APC_REACH: f32 = 2.3;

/// Armored carrier: eight wheels and a wedge nose, 8 m long. The turret is apart.
pub fn apc() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (green, low) = (srgb(0.42, 0.45, 0.40), srgb(0.27, 0.29, 0.26));
    for z in [-2.75f32, -1.05, 1.05, 2.75] {
        for s in [-1.0f32, 1.0] {
            wheel(&mut b, s * 1.28, z, 0.62, 0.50, low);
        }
    }
    b.rbox(v3(0.0, 0.92, 0.0), v3(2.0, 0.55, 7.2), 0.08, low);
    let ring = |z: f32, y: f32, rx: f32, ry: f32| rz(0.0, y, z, rx, ry, green).p(6.0);
    b.loft(&[ring(-3.95, 1.85, 1.10, 0.52), ring(-3.75, 1.85, 1.38, 0.72), ring(1.7, 1.85, 1.42, 0.74), ring(2.9, 1.72, 1.36, 0.58), ring(3.95, 1.40, 1.12, 0.22)], 32, true, true);
    for s in [-1.0f32, 1.0] {
        // Skirts over the wheels and side armor
        b.rbox(v3(s * 1.44, 1.42, -0.1), v3(0.14, 0.32, 7.4), 0.04, low);
        for k in 0..5 {
            b.rbox(v3(s * 1.43, 1.98, -3.0 + k as f32 * 1.12), v3(0.10, 0.62, 1.02), 0.04, mul_rgb(green, 1.08));
        }
        b.mat(MAT_GLOW);
        b.bx(v3(s * 0.82, 1.44, 3.86), v3(0.42, 0.10, 0.06), LAMP);
        b.bx(v3(s * 1.02, 1.9, -3.94), v3(0.18, 0.12, 0.04), TAIL);
        b.mat(MAT_PAINT);
    }
    b.mat(MAT_PLAIN);
    b.bx_rot(v3(0.0, 2.14, 3.02), v3(1.7, 0.30, 0.05), Quat::from_rotation_x(-0.95), [0.025, 0.045, 0.05]);
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 1.75, -3.98), v3(1.5, 1.1, 0.08), 0.03, low);
    b.cyl(v3(0.0, 2.52, -0.3), v3(0.0, 2.68, -0.3), 0.85, 0.82, 26, low);
    for (x, z) in [(-0.7f32, -2.6f32), (0.7, -2.6)] {
        b.cyl(v3(x, 2.54, z), v3(x, 2.63, z), 0.42, 0.40, 20, low);
    }
    b.cyl(v3(-1.1, 2.5, -3.2), v3(-1.15, 4.0, -3.4), 0.02, 0.01, 6, DARK);
    b.finish_grounded()
}

/// Turret of the carrier with twin guns. The origin is `APC_GUN`.
pub fn apc_turret() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let green = srgb(0.42, 0.45, 0.40);
    b.loft(&[ry(0.0, -0.24, 0.0, 0.80, 0.92, green).p(3.4), ry(0.0, 0.08, -0.05, 0.72, 0.82, green).p(3.4), ry(0.0, 0.26, -0.1, 0.42, 0.50, green).p(3.4)], 24, true, true);
    b.mat(MAT_GUNMETAL);
    for s in [-0.62f32, 0.62] {
        b.rbox(v3(s, 0.0, 0.40), v3(0.26, 0.26, 0.95), 0.04, DARK);
        b.cyl(v3(s, 0.0, 0.8), v3(s, 0.0, 2.3), 0.055, 0.05, 10, DARK);
        b.cyl(v3(s, 0.0, 2.1), v3(s, 0.0, 2.3), 0.075, 0.075, 10, DARK);
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.10, 0.80), v3(0.10, 0.05, 0.05), 2.0, Quat::IDENTITY, 8, [1.0, 0.12, 0.06]);
    b.finish()
}

/// Floor of the hold of the lander, front edge where its ramp hangs, and its engines.
pub const HOLD_Y: f32 = 2.8;
pub const HOLD_Z: f32 = 16.0;
pub const RAMP: f32 = 9.6;
pub const ENGINES: [Vec3; 4] = [Vec3::new(-14.5, 3.2, 10.0), Vec3::new(14.5, 3.2, 10.0), Vec3::new(-14.5, 3.2, -12.0), Vec3::new(14.5, 3.2, -12.0)];

/// Heavy lander: 46 m long, with an open hold at the nose between four lift engines. The ramp is apart.
pub fn lander() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (hull, dark, stripe) = (srgb(0.60, 0.61, 0.60), srgb(0.30, 0.31, 0.33), srgb(0.80, 0.50, 0.14));
    let m = b.mark();
    // Hull over the hold, from the tail to the brow of the gate
    let ring = |z: f32, y: f32, rx: f32, ry: f32, c: Rgb| rz(0.0, y, z, rx, ry, c).p(5.0);
    b.loft(
        &[
            ring(-22.0, 10.4, 4.2, 1.6, dark),
            ring(-20.5, 10.8, 7.6, 2.8, hull),
            ring(-12.0, 11.0, 9.0, 3.0, hull),
            ring(2.0, 11.1, 9.0, 3.1, hull),
            ring(12.0, 11.3, 8.6, 3.0, hull),
            ring(18.0, 11.6, 7.4, 2.4, hull),
            ring(22.0, 11.6, 4.6, 1.5, hull),
            ring(23.6, 11.6, 1.6, 0.6, hull),
        ],
        40,
        true,
        true,
    );
    b.paint(m, |p, _, c| {
        let seam = ((p.z * 0.5).rem_euclid(1.0) - 0.5).abs().min(((p.x * 0.45).rem_euclid(1.0) - 0.5).abs());
        let c = if (p.z - 6.0).abs() < 0.9 { stripe } else { c };
        mul_rgb(lerp_rgb(c, dark, smooth(0.05, 0.02, seam) * 0.5), 0.82 + 0.30 * fbm3(p * 0.6, 3))
    });
    // Bridge
    b.loft(&[ry(0.0, 13.2, 13.0, 4.2, 4.0, hull).p(4.0), ry(0.0, 15.2, 12.2, 3.4, 3.0, hull).p(4.0), ry(0.0, 15.9, 11.6, 2.2, 1.8, dark).p(4.0)], 28, true, true);
    b.mat(MAT_GLOW);
    b.bx_rot(v3(0.0, 14.5, 16.0), v3(5.0, 0.55, 0.10), Quat::from_rotation_x(-0.35), [0.55, 0.75, 0.85]);
    b.mat(MAT_PAINT);
    // Hold: floor, side walls and back, open to the front
    b.rbox(v3(0.0, HOLD_Y - 0.25, -2.0), v3(14.0, 0.5, 36.0), 0.08, dark);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 7.1, 5.3, -2.0), v3(0.7, 5.6, 36.0), 0.10, hull);
        for k in 0..7 {
            let z = -17.0 + k as f32 * 5.2;
            b.rbox(v3(s * 6.6, 5.0, z), v3(0.45, 4.8, 0.5), 0.05, dark);
            b.rbox(v3(s * 7.6, 5.2, z), v3(0.5, 5.2, 1.0), 0.08, mul_rgb(hull, 0.85));
        }
        b.mat(MAT_GLOW);
        b.bx(v3(s * 6.68, 7.4, -2.0), v3(0.06, 0.14, 33.0), [0.95, 0.90, 0.75]);
        b.bx(v3(s * 6.9, 5.2, 16.02), v3(0.30, 4.6, 0.10), [1.0, 0.55, 0.10]);
        b.mat(MAT_PAINT);
    }
    b.rbox(v3(0.0, 5.3, -19.8), v3(14.4, 5.6, 0.5), 0.08, dark);
    b.rbox(v3(0.0, 8.1, 14.0), v3(14.6, 0.7, 4.0), 0.12, hull);
    // Lift engines on short wings, with landing legs
    for e in ENGINES {
        let s = e.x.signum();
        b.rbox(v3(s * 10.0, 8.6, e.z), v3(6.0, 1.3, 4.4), 0.25, hull);
        let at = |y: f32, r: f32, c: Rgb| ry(e.x, e.y + y, e.z, r, r, c);
        b.loft(&[at(0.0, 1.75, dark), at(1.0, 2.25, dark), at(2.2, 2.45, hull), at(7.0, 2.45, hull), at(8.2, 1.9, hull), at(8.4, 1.6, [0.01; 3])], 28, true, true);
        b.mat(MAT_GLOW);
        b.cyl(e - Vec3::Y * 0.05, e + Vec3::Y * 0.01, 1.35, 1.35, 24, [1.0, 0.50, 0.16]);
        b.mat(MAT_PAINT);
        let foot = v3(s * 11.4, 0.0, e.z);
        b.cyl(foot + Vec3::Y * 0.5, v3(s * 8.4, 7.6, e.z), 0.34, 0.42, 12, dark);
        b.cyl(foot + Vec3::Y * 0.6, v3(s * 9.2, 4.0, e.z + 2.0), 0.16, 0.16, 8, dark);
        b.cyl(foot, foot + Vec3::Y * 0.5, 1.5, 1.1, 20, dark);
    }
    // Main engines and fins at the tail
    for x in [-3.6f32, 0.0, 3.6] {
        b.cyl(v3(x, 10.4, -24.2), v3(x, 10.4, -21.5), 1.5, 1.1, 22, dark);
        b.mat(MAT_GLOW);
        b.cyl(v3(x, 10.4, -24.25), v3(x, 10.4, -24.19), 1.1, 1.1, 22, [0.9, 0.42, 0.14]);
        b.mat(MAT_PAINT);
    }
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(v3(s * 7.6, 15.2, -17.5), v3(0.5, 6.5, 5.0), Quat::from_rotation_z(-s * 0.35), 0.15, stripe);
    }
    b.finish()
}

/// Ramp of the lander, hinged at the edge of the hold (origin) and reaching `RAMP` meters to +Z.
pub fn lander_ramp() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let dark = srgb(0.36, 0.37, 0.39);
    b.rbox(v3(0.0, -0.14, RAMP * 0.5), v3(12.6, 0.28, RAMP), 0.06, dark);
    b.mat(MAT_GUNMETAL);
    for k in 0..18 {
        b.bx(v3(0.0, 0.02, 0.4 + k as f32 * 0.52), v3(11.6, 0.05, 0.09), mul_rgb(dark, 0.6));
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 6.15, 0.02, RAMP * 0.5), v3(0.10, 0.05, RAMP * 0.95), [1.0, 0.55, 0.10]);
    }
    b.finish()
}
