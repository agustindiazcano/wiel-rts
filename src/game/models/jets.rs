//! Fighter that takes off and lands vertically, with its moving parts apart. Nose to +Z, wheels
//! on y = 0.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Hinge of the exhaust nozzle, which points to -Z in flight and down to hover.
pub const NOZZLE: Vec3 = Vec3::new(0.0, 2.05, -5.75);
/// Hinge of the door over the lift fan, behind the cockpit.
pub const FAN_DOOR: Vec3 = Vec3::new(0.0, 3.02, 0.35);
/// Missile rails under the wings.
pub const RAILS: [Vec3; 4] = [Vec3::new(2.5, 1.62, -1.6), Vec3::new(-2.5, 1.62, -1.6), Vec3::new(3.7, 1.72, -2.0), Vec3::new(-3.7, 1.72, -2.0)];

/// Flat panel between a root and a tip edge, both given front to back.
fn panel(b: &mut MeshBuilder, root: [Vec3; 2], tip: [Vec3; 2], thick: Vec3, col: Rgb) {
    let (t, h) = (thick * 0.5, thick.normalize());
    let up = [root[0] + t, tip[0] + t * 0.5, tip[1] + t * 0.5, root[1] + t];
    let low = [root[0] - t, tip[0] - t * 0.5, tip[1] - t * 0.5, root[1] - t];
    b.quad(up, col, h);
    b.quad(low, mul_rgb(col, 0.86), -h);
    let middle = (root[0] + root[1] + tip[0] + tip[1]) * 0.25;
    for k in 0..4 {
        let m = (k + 1) % 4;
        let q = [up[k], up[m], low[m], low[k]];
        b.quad(q, mul_rgb(col, 0.92), (q[0] + q[1] + q[2] + q[3]) * 0.25 - middle);
    }
}

pub fn body() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (grey, light, dark) = (srgb(0.40, 0.43, 0.46), srgb(0.50, 0.53, 0.56), srgb(0.25, 0.27, 0.29));
    b.loft(
        &[
            rz(0.0, 2.05, -5.7, 0.95, 0.86, dark).p(2.6),
            rz(0.0, 2.08, -4.2, 1.45, 0.95, grey).p(3.0),
            rz(0.0, 2.05, -1.0, 1.75, 0.98, grey).p(3.4),
            rz(0.0, 2.05, 1.8, 1.62, 0.96, grey).p(3.2),
            rz(0.0, 2.05, 4.0, 1.02, 0.84, grey).p(2.6),
            rz(0.0, 1.98, 6.0, 0.62, 0.56, grey).p(2.3),
            rz(0.0, 1.92, 7.4, 0.28, 0.27, light),
            rz(0.0, 1.90, 8.1, 0.03, 0.03, light),
        ],
        26,
        true,
        true,
    );
    // Spine behind the cockpit and the canopy
    b.loft(&[rz(0.0, 2.85, -3.6, 0.35, 0.15, grey), rz(0.0, 2.92, -1.6, 0.72, 0.34, grey).p(2.6), rz(0.0, 2.92, 1.2, 0.74, 0.36, grey).p(2.6), rz(0.0, 2.86, 2.2, 0.56, 0.34, grey)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.blob(v3(0.0, 2.72, 3.55), v3(0.50, 0.58, 1.65), 2.0, Quat::from_rotation_x(0.09), 18, srgb(0.115, 0.17, 0.21));
    b.mat(MAT_PLAIN);
    // Cockpit bows follow the inclined canopy.
    for z in [-0.95f32, 0.90] {
        let radius = (1.0 - (z / 1.65).powi(2)).sqrt();
        let bow = std::array::from_fn::<_, 13, _>(|i| {
            let a = i as f32 * std::f32::consts::PI / 12.0;
            v3(0.0, 2.72, 3.55) + Quat::from_rotation_x(0.09) * v3(0.50 * radius * a.cos(), 0.58 * radius * a.sin(), z)
        });
        b.tube(&bow, 0.035, 0.035, 6, dark);
    }
    b.loft(&[rz(0.0, 1.98, 6.00, 0.63, 0.57, dark).p(2.3), rz(0.0, 1.975, 6.10, 0.61, 0.55, dark).p(2.3)], 26, false, false);
    // Hole of the lift fan, seen when its door opens
    b.cyl(v3(0.0, 3.24, 1.0), v3(0.0, 3.29, 1.0), 0.60, 0.60, 18, srgb(0.03, 0.03, 0.03));
    for i in 0..16 {
        let q = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 16.0);
        b.bx_rot(v3(0.0, 3.30, 1.0) + q * v3(0.0, 0.0, 0.35), v3(0.083, 0.018, 0.45), q * Quat::from_rotation_y(0.21), dark);
    }
    b.cyl(v3(0.0, 3.29, 1.0), v3(0.0, 3.34, 1.0), 0.18, 0.13, 16, grey);
    for s in [-1.0f32, 1.0] {
        // Control surface seams and identification bands on the fins.
        b.cyl(v3(s * 1.82, 2.235, -2.88), v3(s * 5.31, 2.103, -2.46), 0.018, 0.018, 5, dark);
        panel(&mut b, [v3(s * 1.94, 4.50, -5.08), v3(s * 1.94, 4.50, -6.44)],
            [v3(s * 2.05, 4.75, -5.30), v3(s * 2.05, 4.75, -6.50)], v3(s * 0.14, -0.06, 0.0), dark);
        // The cheek ducts taper into the wing roots behind the inlet lips.
        b.loft(&[
            rz(s * 1.39, 2.10, -0.75, 0.30, 0.35, grey),
            rz(s * 1.55, 2.09, 1.40, 0.47, 0.59, grey).p(3.0),
            rz(s * 1.42, 2.10, 3.31, 0.40, 0.62, grey).p(3.4),
            rz(s * 1.42, 2.10, 3.36, 0.34, 0.55, light).p(3.4),
            rz(s * 1.42, 2.10, 3.16, 0.29, 0.49, srgb(0.03, 0.04, 0.05)).p(3.4),
        ], 16, true, true);
        super::aircraft::number(&mut b, s, v3(s * 1.934, 1.98, 2.00), "08", 0.23, dark);
        // Wing, tailplane and canted fin
        panel(&mut b, [v3(s * 1.4, 2.15, 1.5), v3(s * 1.4, 2.15, -3.7)], [v3(s * 5.35, 2.05, -1.35), v3(s * 5.35, 2.05, -2.75)], v3(0.0, 0.20, 0.0), light);
        panel(&mut b, [v3(s * 1.1, 2.10, -4.3), v3(s * 1.1, 2.10, -6.6)], [v3(s * 3.35, 2.05, -5.9), v3(s * 3.35, 2.05, -7.2)], v3(0.0, 0.12, 0.0), light);
        panel(&mut b, [v3(s * 1.15, 2.75, -3.6), v3(s * 1.15, 2.75, -6.0)], [v3(s * 2.05, 4.75, -5.3), v3(s * 2.05, 4.75, -6.5)], v3(s * 0.11, -0.05, 0.0), grey);
        b.rbox(v3(s * 1.05, 2.35, -5.1), v3(0.5, 0.7, 2.0), 0.10, grey);
        // Dull star on the wing and a stripe on the fin
        b.bx(v3(s * 3.4, 2.225, -1.6), v3(0.9, 0.02, 0.24), dark);
        b.bx(v3(s * 3.4, 2.225, -1.6), v3(0.24, 0.022, 0.9), dark);
        // Rails with their missiles are drawn apart; these are the pylons
        for x in [2.5f32, 3.7] {
            b.rbox(v3(s * x, 1.90, -1.5 - (x - 2.5) * 0.35), v3(0.10, 0.36, 1.3), 0.03, dark);
        }
    }
    b.mat(MAT_GLOW);
    b.bx(v3(5.40, 2.05, -1.7), v3(0.06, 0.08, 0.25), [1.0, 0.06, 0.04]);
    b.bx(v3(-5.40, 2.05, -1.7), v3(0.06, 0.08, 0.25), [0.10, 1.0, 0.25]);
    b.finish()
}

/// Round exhaust around its hinge.
pub fn nozzle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (metal, soot) = (srgb(0.30, 0.29, 0.28), srgb(0.04, 0.04, 0.04));
    b.blob(Vec3::ZERO, v3(0.78, 0.78, 0.78), 2.0, Quat::IDENTITY, 16, metal);
    b.loft(&[rz(0.0, 0.0, 0.1, 0.76, 0.76, metal), rz(0.0, 0.0, -0.9, 0.70, 0.70, metal), rz(0.0, 0.0, -1.55, 0.54, 0.54, mul_rgb(metal, 0.7))], 20, true, true);
    b.cyl(v3(0.0, 0.0, -1.54), v3(0.0, 0.0, -1.58), 0.46, 0.46, 18, soot);
    for k in 0..12 {
        let q = Quat::from_rotation_z(k as f32 * 0.5236);
        b.bx_rot(q * v3(0.0, 0.63, -1.2), v3(0.05, 0.05, 0.7), q * Quat::from_rotation_x(0.22), mul_rgb(metal, 0.6));
    }
    b.finish()
}

/// The three wheels and their legs.
pub fn gear() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (leg, tire) = (srgb(0.62, 0.63, 0.62), srgb(0.05, 0.05, 0.05));
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.25, 1.5, -1.9), v3(s * 1.75, 0.38, -2.0), 0.09, 0.08, 8, leg);
        b.cyl(v3(s * 1.68, 0.38, -2.0), v3(s * 1.98, 0.38, -2.0), 0.38, 0.38, 16, tire);
        b.bx_rot(v3(s * 1.55, 1.05, -1.4), v3(0.05, 0.75, 1.0), Quat::from_rotation_z(s * 0.35), srgb(0.50, 0.53, 0.56));
        super::aircraft::hub(&mut b, v3(s * 1.981, 0.38, -2.0), s, 0.38);
        super::aircraft::hub(&mut b, v3(s * 0.201, 0.28, 4.6), s, 0.28);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.06, 0.28, 4.6), v3(s * 0.20, 0.28, 4.6), 0.28, 0.28, 14, tire);
    }
    b.cyl(v3(0.0, 1.4, 4.4), v3(0.0, 0.28, 4.6), 0.08, 0.06, 8, leg);
    b.finish()
}
