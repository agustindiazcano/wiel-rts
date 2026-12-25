//! Main battle tank: 7.6 m of hull, 9.8 m with its gun. The hull and the turret apart, whole, and
//! as the wreck of BLACKSTORM. The front is +Z and the ground y = 0.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::chassis::{sprocket, Axle, Belt};
use crate::game::ids::MeshId;

/// Ring of the turret, axis of its gun over the ring, where the gun goes up and down, ahead of the
/// ring, and distance from the ring to the muzzle.
pub const RING: Vec3 = Vec3::new(0.0, 1.42, -0.2);
pub const BORE: f32 = 0.45;
pub const TRUNNION: f32 = 1.30;
pub const REACH: f32 = 6.2;

pub(super) const DARK: Rgb = [0.030, 0.031, 0.030];
pub(super) const STEEL: Rgb = [0.16, 0.155, 0.145];
pub(super) const HOLE: Rgb = [0.008; 3];

fn green() -> Rgb {
    srgb(0.36, 0.38, 0.28)
}

/// Solid with the same section, (z, y), from `x0` to `x1`. The section is convex.
pub(super) fn extrude(b: &mut MeshBuilder, section: &[(f32, f32)], x0: f32, x1: f32, col: Rgb) {
    let n = section.len() as f32;
    let mid = section.iter().fold(Vec2::ZERO, |a, p| a + Vec2::new(p.0, p.1)) / n;
    let at = |k: usize, x: f32| v3(x, section[k % section.len()].1, section[k % section.len()].0);
    for k in 0..section.len() {
        let c = (at(k, 0.0) + at(k + 1, 0.0)) * 0.5 - v3(0.0, mid.y, mid.x);
        b.quad([at(k, x0), at(k, x1), at(k + 1, x1), at(k + 1, x0)], col, c);
    }
    for (x, out) in [(x0, -1.0f32), (x1, 1.0)] {
        for k in 1..section.len() - 1 {
            b.tri(at(0, x), at(k, x), at(k + 1, x), col, v3(out * (x1 - x0).signum(), 0.0, 0.0));
        }
    }
}

const SPROCKET: f32 = 0.31;
/// Middle of the wheels at both ends of the track, and of the track across.
const ENDS: [(f32, f32); 2] = [(3.25, 0.62), (-3.25, 0.64)];
pub static BELT: Belt = Belt {
    mesh: MeshId::TankLink,
    x: 1.44,
    wheels: [(2.45, 0.385, 0.36), (ENDS[0].0, ENDS[0].1, 0.36), (ENDS[1].0, ENDS[1].1, 0.36), (-2.35, 0.385, 0.36)],
    links: 84,
};
pub const AXLES: [Axle; 2] = [sprocket(MeshId::TankSprocket, 1.44, ENDS[0], SPROCKET), sprocket(MeshId::TankSprocket, 1.44, ENDS[1], SPROCKET)];

/// Link of a track of the width `w`, with its two rubber pads and the guide that goes between the wheels.
pub(super) fn link(b: &mut MeshBuilder, w: f32, long: f32, plain: bool) {
    b.mat(MAT_GUNMETAL);
    b.bx(Vec3::ZERO, v3(w, 0.040, long * 0.94), STEEL);
    if !plain {
        b.bx(v3(0.0, 0.045, 0.0), v3(0.05, 0.06, long * 0.5), STEEL);
        b.mat(MAT_PLAIN);
        for s in [-1.0f32, 1.0] {
            b.bx(v3(s * w * 0.25, -0.021, 0.0), v3(w * 0.40, 0.006, long * 0.55), DARK);
        }
    }
}

pub fn track_link() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    link(&mut b, 0.60, 0.176, false);
    b.finish()
}

/// Belt that does not move, for the models in one piece.
pub(super) fn track(b: &mut MeshBuilder, s: f32, belt: &Belt, w: f32, long: f32) {
    let mut at = Vec::with_capacity(belt.links);
    belt.each(0.0, |m| at.push(m));
    for m in at {
        b.set_xf(Mat4::from_translation(Vec3::X * s * belt.x) * m);
        link(b, w, long, true);
    }
    b.set_xf(Mat4::IDENTITY);
}

/// Toothed wheel at the end of a track, with its middle at `c` and its face to the side `s`.
fn sprocket_into(b: &mut MeshBuilder, c: Vec3, s: f32, teeth: usize) {
    let at = |x: f32| c + Vec3::X * s * x;
    b.mat(MAT_GUNMETAL);
    b.cyl(at(-0.24), at(0.26), SPROCKET, SPROCKET, 16, DARK);
    b.cyl(at(0.24), at(0.31), 0.17, 0.14, 12, STEEL);
    for k in 0..teeth {
        let a = k as f32 / 12.0 * TAU;
        b.bx_rot(at(0.26) + v3(0.0, a.sin() * SPROCKET, a.cos() * SPROCKET), v3(0.05, 0.07, 0.07), Quat::from_rotation_x(-a), STEEL);
    }
}

/// With the radius that `chassis` gives to every wheel, and bolts that show that it turns.
pub fn drive_wheel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.set_xf(Mat4::from_scale(Vec3::splat(0.5 / SPROCKET)));
    sprocket_into(&mut b, Vec3::ZERO, 1.0, 12);
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        let p = v3(0.262, a.sin() * 0.225, a.cos() * 0.225);
        b.cyl(p, p + Vec3::X * 0.014, 0.022, 0.022, 6, STEEL);
    }
    b.finish()
}

fn wheels(b: &mut MeshBuilder, s: f32, ruin: bool, rolling: bool) {
    let round = if ruin { 12 } else { 18 };
    let x = |x: f32| s * x;
    for k in 0..7 {
        let z = 2.45 - k as f32 * 0.8;
        b.mat(MAT_PLAIN);
        b.cyl(v3(x(1.18), 0.385, z), v3(x(1.70), 0.385, z), 0.335, 0.335, round, DARK);
        b.mat(MAT_PAINT);
        b.cyl(v3(x(1.68), 0.385, z), v3(x(1.715), 0.385, z), 0.265, 0.235, round - 2, green());
        b.cyl(v3(x(1.70), 0.385, z), v3(x(1.760), 0.385, z), 0.095, 0.080, 10, mul_rgb(green(), 0.7));
    }
    for (z, y) in ENDS.into_iter().filter(|_| !rolling) {
        sprocket_into(b, v3(s * 1.44, y, z), s, if ruin { 0 } else { 12 });
    }
}

/// `rolling` leaves out the tracks and the wheels that `chassis` draws apart.
fn hull_into(b: &mut MeshBuilder, ruin: bool, rolling: bool) {
    let paint = green();
    b.mat(MAT_PAINT);
    // Tub between the tracks, and the sponsons over them
    extrude(b, &[(3.35, 0.45), (3.80, 0.95), (2.20, 1.42), (-3.72, 1.42), (-3.80, 1.20), (-3.45, 0.50)], -1.12, 1.12, paint);
    for s in [-1.0f32, 1.0] {
        extrude(b, &[(3.78, 0.985), (2.20, 1.42), (-3.72, 1.42), (-3.76, 1.03)], s * 1.12, s * 1.78, paint);
        if !rolling {
            track(b, s, &BELT, 0.60, 0.176);
        }
        wheels(b, s, ruin, rolling);
        b.mat(MAT_PAINT);
        // Skirts, with their bolts
        for k in 0..7 {
            if ruin && matches!((k, s > 0.0), (1 | 2 | 5, true) | (4, false)) {
                continue;
            }
            let z = 2.86 - k as f32 * 0.945;
            let lean = if ruin { 0.10 * hash2(k, s as i32) } else { 0.0 };
            b.rbox_rot(v3(s * 1.815, 0.99, z), v3(0.05, 0.62, 0.915), Quat::from_rotation_z(s * lean), 0.014, mul_rgb(paint, 0.96));
            b.mat(MAT_GUNMETAL);
            for dz in if ruin { &[][..] } else { &[-0.32f32, 0.32] } {
                b.cyl(v3(s * 1.835, 1.22, z + *dz), v3(s * 1.850, 1.22, z + *dz), 0.024, 0.024, 6, STEEL);
            }
            b.mat(MAT_PAINT);
        }
        // Rubber flaps
        b.mat(MAT_PLAIN);
        b.rbox_rot(v3(s * 1.45, 0.80, 3.80), v3(0.62, 0.36, 0.03), Quat::from_rotation_x(-0.15), 0.01, DARK);
        b.rbox(v3(s * 1.45, 0.86, -3.77), v3(0.62, 0.40, 0.03), 0.01, DARK);
        // Headlights with their guards, tow hooks and tail lamps
        let slope = Quat::from_rotation_x(0.286);
        b.mat(MAT_PAINT);
        b.rbox_rot(v3(s * 1.32, 1.17, 3.36), v3(0.34, 0.16, 0.18), slope, 0.03, paint);
        b.mat(if ruin { MAT_PLAIN } else { MAT_GLOW });
        for x in [1.23f32, 1.41] {
            b.cyl(v3(s * x, 1.18, 3.44), v3(s * x, 1.175, 3.47), 0.060, 0.055, 12, if ruin { HOLE } else { [1.0, 0.95, 0.80] });
        }
        b.bx(v3(s * 0.95, 1.22, -3.80), v3(0.18, 0.10, 0.04), if ruin { HOLE } else { [1.0, 0.04, 0.02] });
        b.mat(MAT_GUNMETAL);
        b.tube(&[v3(s * 1.12, 1.12, 3.52), v3(s * 1.12, 1.34, 3.50), v3(s * 1.52, 1.34, 3.50), v3(s * 1.52, 1.12, 3.52)], 0.014, 0.014, 5, STEEL);
        for (z, y) in [(3.62f32, 0.80f32), (-3.78, 0.78)] {
            b.rbox(v3(s * 0.72, y, z), v3(0.10, 0.18, 0.14), 0.03, STEEL);
            b.cyl(v3(s * 0.72 - 0.10, y - 0.06, z + z.signum() * 0.09), v3(s * 0.72 + 0.10, y - 0.06, z + z.signum() * 0.09), 0.030, 0.030, 8, STEEL);
        }
        // Tow cable along the side, clipped to the deck
        let cable: Vec<Vec3> = (0..=10).map(|k| v3(s * (1.60 + 0.03 * (k as f32 * 1.9).sin()), 1.445, 1.9 - k as f32 * 0.42)).collect();
        b.tube(&cable, 0.020, 0.020, 5, STEEL);
        // Boxes on the fenders
        b.mat(MAT_PAINT);
        b.rbox(v3(s * 1.52, 1.53, -3.10), v3(0.46, 0.22, 1.05), 0.03, mul_rgb(paint, 0.92));
    }
    // Hatch of the driver with three periscopes, and the wave board on the slope
    b.rbox(v3(0.0, 1.445, 1.72), v3(0.78, 0.07, 0.62), 0.03, mul_rgb(paint, 0.94));
    b.mat(MAT_PLAIN);
    for x in [-0.24f32, 0.0, 0.24] {
        b.rbox(v3(x, 1.50, 2.02), v3(0.18, 0.09, 0.10), 0.015, mul_rgb(paint, 0.8));
        b.bx(v3(x, 1.505, 2.073), v3(0.14, 0.05, 0.006), [0.03, 0.06, 0.08]);
    }
    b.mat(MAT_PAINT);
    let slope = Quat::from_rotation_x((0.47f32 / 1.60).atan());
    let on = |x: f32, k: f32, up: f32| v3(x, 1.42 - 0.47 * k, 2.20 + 1.60 * k) + slope * (Vec3::Y * up);
    b.rbox_rot(on(0.0, 0.42, 0.03), v3(2.10, 0.06, 0.05), slope, 0.015, paint);
    // Spare links on the front
    b.mat(MAT_GUNMETAL);
    for k in 0..6 {
        b.rbox_rot(on(-0.70 + k as f32 * 0.28, 0.70, 0.03), v3(0.25, 0.06, 0.15), slope, 0.015, STEEL);
    }
    // Engine deck: grilles with their slats, and the exhaust behind
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.52, 1.428, -2.95), v3(0.86, 0.02, 1.20), HOLE);
        b.bx(v3(s * 0.52, 0.0, 0.0) + v3(0.0, 1.05, -3.70), v3(0.80, 0.24, 0.10), HOLE);
    }
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        for k in 0..if ruin { 0 } else { 11 } {
            b.bx_rot(v3(s * 0.52, 1.440, -3.50 + k as f32 * 0.11), v3(0.88, 0.012, 0.075), Quat::from_rotation_x(-0.5), mul_rgb(paint, 0.85));
        }
        for k in 0..5 {
            b.bx_rot(v3(s * 0.52, 0.98 + k as f32 * 0.055, -3.76), v3(0.82, 0.012, 0.06), Quat::from_rotation_x(0.6), mul_rgb(paint, 0.75));
        }
    }
    b.cyl(v3(0.0, 1.41, -0.2), v3(0.0, 1.47, -0.2), 1.22, 1.20, 28, mul_rgb(paint, 0.8));
}

/// Straight sides between two outlines, (x, z), and the cover on top.
fn prism(b: &mut MeshBuilder, low: &[(f32, f32)], high: &[(f32, f32)], y: [f32; 2], col: Rgb) {
    let n = low.len();
    let (l, h) = (|k: usize| v3(low[k % n].0, y[0], low[k % n].1), |k: usize| v3(high[k % n].0, y[1], high[k % n].1));
    let mid = v3(0.0, (y[0] + y[1]) * 0.5, -0.3);
    for k in 0..n {
        b.quad([l(k), l(k + 1), h(k + 1), h(k)], col, (l(k) + h(k + 1)) * 0.5 - mid);
        b.tri(v3(0.0, y[1] + 0.02, -0.3), h(k), h(k + 1), col, Vec3::Y);
        b.tri(v3(0.0, y[0], -0.3), l(k), l(k + 1), mul_rgb(col, 0.4), Vec3::NEG_Y);
    }
}

/// Outline of the right half, from the front to the back, and its mirror.
fn both(half: &[(f32, f32)]) -> Vec<(f32, f32)> {
    half.iter().copied().chain(half.iter().rev().map(|p| (-p.0, p.1))).collect()
}

/// The turret without its gun, with the middle of its ring at `at`.
fn turret_into(b: &mut MeshBuilder, at: Mat4, ruin: bool) {
    let paint = green();
    let low = both(&[(0.52, 1.72), (1.52, 0.72), (1.56, -1.30), (1.18, -1.95)]);
    let high = both(&[(0.48, 1.30), (1.24, 0.42), (1.26, -1.28), (1.02, -1.86)]);
    b.set_xf(at);
    b.mat(MAT_PAINT);
    prism(b, &low, &high, [0.06, 0.82], paint);
    // Bolted armor on the cheeks
    for s in [-1.0f32, 1.0] {
        let turn = Quat::from_rotation_y(s * 0.785);
        for k in 0..3 {
            let t = 0.18 + k as f32 * 0.32;
            let p = v3(s * (0.52 + t), 0.42, 1.60 - t * 1.03);
            b.rbox_rot(p + turn * v3(0.0, 0.0, 0.02), v3(0.42, 0.56, 0.10), turn * Quat::from_rotation_x(-0.42), 0.025, mul_rgb(paint, 0.97));
        }
        // Smoke launchers
        b.mat(MAT_GUNMETAL);
        for k in 0..if ruin { 0 } else { 6 } {
            let d = Quat::from_rotation_y(s * (0.45 + (k % 3) as f32 * 0.22)) * v3(0.0, 0.42, 1.0).normalize();
            let p = v3(s * 1.52, 0.40 + (k / 3) as f32 * 0.14, -0.02 - (k % 3) as f32 * 0.17);
            b.cyl(p, p + d * 0.26, 0.045, 0.045, 8, DARK);
        }
        // Stowage box, handrail and hooks
        b.mat(MAT_PAINT);
        b.rbox(v3(s * 1.50, 0.40, -0.92), v3(0.16, 0.42, 0.66), 0.03, mul_rgb(paint, 0.92));
        b.mat(MAT_GUNMETAL);
        b.tube(&[v3(s * 1.10, 0.84, -0.15), v3(s * 1.10, 0.93, -0.18), v3(s * 1.10, 0.93, -0.92), v3(s * 1.10, 0.84, -0.95)], 0.013, 0.013, 5, STEEL);
        // Aerials
        b.cyl(v3(s * 0.88, 0.82, -1.62), v3(s * 0.88, 0.92, -1.62), 0.045, 0.035, 8, DARK);
        if !ruin {
            b.cyl(v3(s * 0.88, 0.92, -1.62), v3(s * 0.90, 1.75, -1.80), 0.010, 0.005, 4, DARK);
        }
    }
    // Basket at the back with what the crew carries
    for y in [0.22f32, 0.44, 0.66] {
        b.tube(&[v3(-1.16, y, -1.92), v3(-1.10, y, -2.42), v3(1.10, y, -2.42), v3(1.16, y, -1.92)], 0.014, 0.014, 5, STEEL);
    }
    for x in [-1.10f32, -0.55, 0.0, 0.55, 1.10] {
        b.cyl(v3(x, 0.20, -2.42), v3(x, 0.68, -2.42), 0.012, 0.012, 5, STEEL);
    }
    b.bx(v3(0.0, 0.20, -2.16), v3(2.20, 0.02, 0.50), DARK);
    if !ruin {
        b.mat(MAT_CLOTH);
        for (x, y, r, l) in [(-0.62f32, 0.36f32, 0.14f32, 0.84f32), (0.38, 0.35, 0.13, 0.96), (-0.30, 0.60, 0.11, 0.80)] {
            b.cyl(v3(x - l * 0.5, y, -2.16), v3(x + l * 0.5, y, -2.16), r, r, 12, srgb(0.38, 0.37, 0.28));
        }
        b.mat(MAT_PAINT);
        b.rbox(v3(0.76, 0.62, -2.15), v3(0.36, 0.30, 0.34), 0.03, srgb(0.30, 0.31, 0.22));
    }
    // Cupola of the commander with its periscopes
    b.mat(MAT_PAINT);
    let c = v3(-0.52, 0.82, -0.42);
    b.cyl(c, c + Vec3::Y * 0.12, 0.42, 0.39, 22, mul_rgb(paint, 0.92));
    b.cyl(c + Vec3::Y * 0.12, c + Vec3::Y * 0.17, 0.31, 0.27, 20, paint);
    b.mat(MAT_PLAIN);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        b.bx_rot(c + v3(a.sin() * 0.385, 0.11, a.cos() * 0.385), v3(0.14, 0.055, 0.05), Quat::from_rotation_y(a), [0.03, 0.06, 0.08]);
    }
    // Hatch of the loader with the heavy machine gun
    b.mat(MAT_PAINT);
    let l = v3(0.52, 0.82, -0.42);
    b.cyl(l, l + Vec3::Y * 0.06, 0.37, 0.35, 20, mul_rgb(paint, 0.92));
    b.rbox(l + v3(0.0, 0.075, 0.0), v3(0.46, 0.05, 0.46), 0.02, paint);
    if !ruin {
        b.mat(MAT_GUNMETAL);
        let g = v3(0.52, 1.10, 0.02);
        b.cyl(v3(0.52, 0.86, -0.02), g, 0.030, 0.026, 8, DARK);
        b.rbox(g + v3(0.0, 0.05, -0.12), v3(0.10, 0.13, 0.52), 0.02, DARK);
        b.cyl(g + v3(0.0, 0.06, 0.14), g + v3(0.0, 0.06, 0.92), 0.020, 0.016, 8, DARK);
        b.cyl(g + v3(0.0, 0.06, 0.14), g + v3(0.0, 0.06, 0.52), 0.032, 0.032, 8, STEEL);
        b.rbox(g + v3(0.15, 0.03, -0.06), v3(0.14, 0.18, 0.26), 0.015, srgb(0.30, 0.31, 0.22));
    }
    // Sights of the gunner and of the commander
    b.mat(MAT_PAINT);
    b.rbox(v3(-0.72, 0.92, 0.30), v3(0.34, 0.24, 0.40), 0.03, paint);
    b.cyl(v3(-0.10, 0.82, 0.02), v3(-0.10, 1.10, 0.02), 0.13, 0.12, 14, paint);
    b.mat(MAT_PLAIN);
    b.bx(v3(-0.72, 0.93, 0.505), v3(0.24, 0.14, 0.012), [0.05, 0.03, 0.06]);
    b.bx(v3(-0.10, 1.00, 0.145), v3(0.12, 0.10, 0.02), [0.05, 0.03, 0.06]);
    b.set_xf(Mat4::IDENTITY);
}

/// Mantlet and gun, for the ring at `at`. `droop` lowers it.
fn gun_into(b: &mut MeshBuilder, at: Mat4, droop: f32) {
    let paint = green();
    b.set_xf(at * Mat4::from_translation(v3(0.0, BORE, TRUNNION)) * Mat4::from_rotation_x(droop));
    let z = |z: f32| v3(0.0, 0.0, z - TRUNNION);
    b.mat(MAT_PAINT);
    b.rbox(z(1.62), v3(0.94, 0.60, 0.62), 0.08, paint);
    b.cyl(z(1.90), z(2.25), 0.21, 0.15, 16, paint);
    b.cyl(z(2.20), z(3.55), 0.105, 0.100, 16, paint);
    b.cyl(z(3.55), z(3.65), 0.100, 0.145, 16, paint);
    b.cyl(z(3.65), z(4.25), 0.145, 0.145, 16, paint);
    b.cyl(z(4.25), z(4.35), 0.145, 0.095, 16, paint);
    b.cyl(z(4.35), z(REACH - 0.02), 0.092, 0.080, 16, paint);
    b.mat(MAT_GUNMETAL);
    for k in [2.75f32, 3.20, 4.85, 5.40] {
        b.cyl(z(k), z(k + 0.05), 0.112, 0.112, 14, STEEL);
    }
    b.cyl(z(REACH - 0.14), z(REACH), 0.092, 0.092, 14, STEEL);
    b.rbox(z(REACH - 0.10) + Vec3::Y * 0.105, v3(0.05, 0.05, 0.10), 0.01, STEEL);
    b.mat(MAT_PLAIN);
    b.cyl(z(REACH - 0.01), z(REACH + 0.002), 0.062, 0.062, 12, HOLE);
    // Machine gun beside the gun
    b.cyl(v3(0.30, 0.05, 0.62), v3(0.30, 0.05, 0.66), 0.040, 0.036, 8, HOLE);
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_PAINT);
}

/// Dust on what is low and wear on the edges of the plates.
pub(super) fn weather(b: &mut MeshBuilder, m: Mark) {
    b.paint(m, |p, _, c| {
        let dust = smooth(1.15, 0.25, p.y) * (0.35 + 0.65 * fbm3(p * 1.7, 3));
        lerp_rgb(mul_rgb(c, 0.86 + 0.28 * fbm3(p * 0.9 + Vec3::splat(4.0), 2)), srgb(0.44, 0.39, 0.30), if c[0] > 0.9 { 0.0 } else { dust * 0.55 })
    });
}

pub fn hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, false, false);
    weather(&mut b, Mark::start());
    b.finish_grounded()
}

/// The hull without its tracks.
pub fn rolling() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, false, true);
    weather(&mut b, Mark::start());
    b.finish_grounded()
}

/// The origin is `RING`.
pub fn turret() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    turret_into(&mut b, Mat4::IDENTITY, false);
    b.finish()
}

/// The origin is where it goes up and down.
pub fn gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    gun_into(&mut b, Mat4::from_translation(v3(0.0, -BORE, -TRUNNION)), 0.0);
    b.finish()
}

pub fn whole() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, false, false);
    weather(&mut b, Mark::start());
    turret_into(&mut b, Mat4::from_translation(RING), false);
    gun_into(&mut b, Mat4::from_translation(RING), 0.0);
    b.finish_grounded()
}

/// Burnt out, with the turret off its ring, plates gone and the gun down.
pub fn wreck() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, true, false);
    let off = Mat4::from_rotation_translation(Quat::from_rotation_y(0.6) * Quat::from_rotation_z(0.10), v3(0.18, 1.52, -0.35));
    turret_into(&mut b, off, true);
    gun_into(&mut b, off, 0.17);
    b.paint(Mark::start(), |p, n, c| {
        let soot = smooth(0.30, 0.62, fbm3(p * 0.9 + Vec3::splat(3.0), 3) + 0.16 * n.y);
        let rust = smooth(0.52, 0.70, fbm3(p * 2.6, 3));
        lerp_rgb(lerp_rgb(mul_rgb(c, 0.75), srgb(0.40, 0.23, 0.14), rust * 0.7), [0.014, 0.013, 0.012], soot * 0.88)
    });
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tank_has_its_real_size() {
        let bounds = |m: &MeshData| m.vertices.iter().map(|v| Vec3::from_array(v.position)).fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p)));
        let (lo, hi) = bounds(&whole());
        let size = hi - lo;
        println!("{lo} {hi}, {} triangles", whole().indices.len() / 3);
        assert!((size.x - 3.7).abs() < 0.19 && (size.z - 9.8).abs() < 0.3 && lo.y.abs() < 0.03, "{size}");
        // The muzzle is where the shells come from
        let (_, hi) = bounds(&gun());
        assert!((hi.z + TRUNNION - REACH).abs() < 0.02, "{hi}");
        assert!(whole().indices.len() / 3 <= 14_000);
        assert!(wreck().indices.len() / 3 <= whole().indices.len() / 3);
    }
}
