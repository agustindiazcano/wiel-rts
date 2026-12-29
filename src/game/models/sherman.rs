//! Medium tank of 1944: 5.9 m long, with a tall welded hull and a cast turret. In the same pieces as
//! the battle tank of `tank.rs`. The front is +Z and the ground y = 0.

use std::f32::consts::TAU;

use glam::{Mat4, Quat, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::chassis::{sprocket, Axle, Belt};
use super::tank::{extrude, link, track, weather, DARK, HOLE, STEEL};
use crate::game::ids::MeshId;

/// As in `tank.rs`: ring of the turret, axis of the gun over it, where it goes up and down, and muzzle.
pub const RING: Vec3 = Vec3::new(0.0, 1.88, 0.25);
pub const BORE: f32 = 0.36;
pub const TRUNNION: f32 = 0.72;
pub const REACH: f32 = 2.78;

const X: f32 = 1.06;
const WIDE: f32 = 0.42;
const LONG: f32 = 0.150;
/// Radius of the road wheels, of the one with teeth at the front and of the idler at the back.
const ROAD: f32 = 0.255;
const DRIVE: f32 = 0.31;
const IDLER: f32 = 0.27;
const FRONT: (f32, f32) = (2.42, 0.78);
const BACK: (f32, f32) = (-2.38, 0.62);
const BOGIES: [f32; 3] = [1.45, 0.0, -1.45];

pub static BELT: Belt = Belt { mesh: MeshId::MediumLink, x: X, wheels: [(1.82, 0.30, 0.275), (FRONT.0, FRONT.1, 0.33), (BACK.0, BACK.1, 0.29), (-1.82, 0.30, 0.275)], links: 70 };

const fn road(z: f32) -> Axle {
    sprocket(MeshId::MediumWheel, X, (z, 0.30), ROAD)
}
pub const AXLES: [Axle; 8] = [road(1.81), road(1.09), road(0.36), road(-0.36), road(-1.09), road(-1.81), sprocket(MeshId::MediumWheel, X, BACK, IDLER), sprocket(MeshId::MediumSprocket, X, FRONT, DRIVE)];

fn olive() -> Rgb {
    srgb(0.33, 0.34, 0.21)
}

fn white() -> Rgb {
    srgb(0.80, 0.80, 0.74)
}

pub fn track_link() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    link(&mut b, WIDE, LONG, false);
    b.finish()
}

/// Rubber tire on a disc with five spokes pressed in it, of the radius `r`, with its middle at `c`.
fn road_wheel(b: &mut MeshBuilder, c: Vec3, s: f32, r: f32, sides: usize) {
    let at = |x: f32| c + Vec3::X * s * x;
    b.mat(MAT_PLAIN);
    b.cyl(at(-0.12), at(0.12), r, r, sides, DARK);
    b.mat(MAT_PAINT);
    b.cyl(at(0.11), at(0.128), r * 0.80, r * 0.78, sides, mul_rgb(olive(), 0.55));
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        b.bx_rot(at(0.134) + v3(0.0, a.cos(), a.sin()) * r * 0.45, v3(0.022, r * 0.66, r * 0.24), Quat::from_rotation_x(a), olive());
    }
    b.cyl(at(0.12), at(0.165), r * 0.26, r * 0.20, sides / 2, olive());
}

fn drive_into(b: &mut MeshBuilder, c: Vec3, s: f32) {
    let at = |x: f32| c + Vec3::X * s * x;
    b.mat(MAT_GUNMETAL);
    for x in [-0.15f32, 0.15] {
        b.cyl(at(x - 0.018), at(x + 0.018), DRIVE - 0.02, DRIVE - 0.02, 18, STEEL);
        for k in 0..13 {
            let a = k as f32 / 13.0 * TAU;
            b.bx_rot(at(x) + v3(0.0, a.cos(), a.sin()) * (DRIVE - 0.01), v3(0.034, 0.07, 0.055), Quat::from_rotation_x(a), STEEL);
        }
    }
    b.mat(MAT_PAINT);
    b.cyl(at(-0.15), at(0.15), 0.20, 0.20, 16, mul_rgb(olive(), 0.6));
    b.cyl(at(0.165), at(0.215), 0.15, 0.11, 14, olive());
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        let p = at(0.165) + v3(0.0, a.cos(), a.sin()) * 0.215;
        b.cyl(p, p + Vec3::X * s * 0.014, 0.018, 0.018, 6, STEEL);
    }
}

/// With the radius that `chassis` gives to every wheel.
pub fn wheel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.set_xf(Mat4::from_scale(Vec3::splat(0.5 / ROAD)));
    road_wheel(&mut b, Vec3::ZERO, 1.0, ROAD, 20);
    b.finish()
}

pub fn drive_wheel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.set_xf(Mat4::from_scale(Vec3::splat(0.5 / DRIVE)));
    drive_into(&mut b, Vec3::ZERO, 1.0);
    b.finish()
}

/// White star with its middle at `c`, on a plate that looks to `out`; `up` is one of its points.
fn star(b: &mut MeshBuilder, c: Vec3, out: Vec3, up: Vec3, r: f32) {
    let side = up.cross(out).normalize();
    let p = |k: usize| {
        let (a, r) = (k as f32 / 10.0 * TAU, if k % 2 == 0 { r } else { r * 0.382 });
        c + (up * a.cos() + side * a.sin()) * r
    };
    b.mat(MAT_PLAIN);
    for k in 0..10 {
        b.tri(c, p(k), p(k + 1), white(), out);
    }
    b.mat(MAT_PAINT);
}

/// `rolling` leaves out the tracks and the wheels, which `chassis` draws apart.
fn hull_into(b: &mut MeshBuilder, rolling: bool) {
    let paint = olive();
    b.mat(MAT_PAINT);
    // Lower hull with its round nose, and the upper one over the tracks
    extrude(b, &[(2.30, 0.45), (2.68, 0.52), (2.90, 0.70), (2.93, 0.92), (2.76, 1.20), (-2.78, 1.20), (-2.86, 0.80), (-2.55, 0.45)], -0.82, 0.82, paint);
    extrude(b, &[(2.78, 1.17), (1.74, 1.84), (0.90, 1.88), (-1.30, 1.88), (-2.62, 1.72), (-2.90, 1.17)], -1.29, 1.29, paint);
    // Bolted joints of the nose
    for x in [-0.80f32, -0.28, 0.28, 0.80] {
        for (z, y, a) in [(2.80f32, 0.60f32, 0.75f32), (2.93, 0.81, 0.13), (2.86, 1.05, -0.55)] {
            b.rbox_rot(v3(x, y, z), v3(0.045, 0.22, 0.06), Quat::from_rotation_x(a), 0.012, mul_rgb(paint, 0.95));
        }
    }
    let slope = Quat::from_rotation_x((0.67f32 / 1.04).atan() - std::f32::consts::FRAC_PI_2);
    // Point of the front plate: `h` from 0 at its foot to 1, and out of it
    let on = |x: f32, h: f32, up: f32| v3(x, 1.17 + 0.67 * h, 2.78 - 1.04 * h) + slope * v3(0.0, 0.0, up);
    for s in [-1.0f32, 1.0] {
        if !rolling {
            track(b, s, &BELT, WIDE, LONG);
            for a in &AXLES[..7] {
                road_wheel(b, v3(s * a.x, a.y, a.z), s, a.radius, 9);
            }
            drive_into(b, v3(s * X, FRONT.1, FRONT.0), s);
        }
        // Bogies: the bracket with its springs, the arms of the two wheels and the return roller
        for z in BOGIES {
            b.mat(MAT_PAINT);
            b.rbox(v3(s * 1.02, 0.62, z), v3(0.34, 0.34, 0.30), 0.04, mul_rgb(paint, 0.92));
            b.rbox(v3(s * 1.08, 0.43, z), v3(0.28, 0.10, 0.52), 0.03, mul_rgb(paint, 0.86));
            for e in [-1.0f32, 1.0] {
                b.rbox_rot(v3(s * 1.215, 0.385, z + e * 0.21), v3(0.05, 0.10, 0.36), Quat::from_rotation_x(e * 0.42), 0.02, paint);
            }
            b.rbox(v3(s * 0.96, 0.83, z - 0.16), v3(0.20, 0.10, 0.14), 0.02, paint);
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(s * 0.90, 0.875, z - 0.20), v3(s * 1.22, 0.875, z - 0.20), 0.075, 0.075, 12, STEEL);
        }
        b.mat(MAT_PAINT);
        // Fenders, and the hood of the driver on one side and of the gunner of the hull on the other
        b.rbox(v3(s * 1.06, 1.155, 2.62), v3(0.46, 0.03, 0.46), 0.01, paint);
        b.rbox(v3(s * 0.62, 1.84, 1.42), v3(0.60, 0.18, 0.56), 0.05, paint);
        b.cyl(v3(s * 0.62, 1.92, 1.34), v3(s * 0.62, 1.955, 1.34), 0.23, 0.21, 16, mul_rgb(paint, 0.94));
        b.rbox(v3(s * 0.62, 1.985, 1.44), v3(0.18, 0.08, 0.09), 0.015, mul_rgb(paint, 0.8));
        // Lamps with their guards
        b.mat(MAT_PLAIN);
        b.cyl(on(s * 0.98, 0.34, 0.06), on(s * 0.98, 0.34, 0.06) + Vec3::Z * 0.10, 0.075, 0.085, 12, DARK);
        b.mat(MAT_GLOW);
        b.cyl(on(s * 0.98, 0.34, 0.06) + Vec3::Z * 0.10, on(s * 0.98, 0.34, 0.06) + Vec3::Z * 0.115, 0.070, 0.066, 12, [1.0, 0.95, 0.80]);
        b.bx(v3(s * 0.98, 1.46, -2.80), v3(0.14, 0.08, 0.05), [1.0, 0.04, 0.02]);
        b.mat(MAT_GUNMETAL);
        for x in [0.84f32, 1.12] {
            let p = |h: f32, up: f32| on(s * x, h, up);
            b.tube(&[p(0.10, 0.0), p(0.24, 0.24), p(0.50, 0.24), p(0.60, 0.0)], 0.012, 0.012, 5, STEEL);
        }
        // Hooks for towing
        for (z, y) in [(2.93f32, 0.66f32), (-2.86, 0.62)] {
            b.rbox(v3(s * 0.62, y, z), v3(0.07, 0.16, 0.14), 0.02, STEEL);
            b.cyl(v3(s * 0.62 - 0.08, y - 0.04, z + z.signum() * 0.08), v3(s * 0.62 + 0.08, y - 0.04, z + z.signum() * 0.08), 0.026, 0.026, 8, STEEL);
        }
        // Plates welded in front of the ammunition, stars and lifting eyes
        b.mat(MAT_PAINT);
        for z in [0.95f32, -0.95] {
            b.rbox(v3(s * 1.30, 1.53, z), v3(0.05, 0.46, 0.68), 0.015, mul_rgb(paint, 0.96));
        }
        star(b, v3(s * 1.297, 1.53, 0.0), v3(s, 0.0, 0.0), Vec3::Y, 0.24);
        // Tools and a cable along the top
        b.mat(MAT_WOOD);
        b.cyl(v3(s * 1.10, 1.905, 0.55), v3(s * 1.10, 1.905, -0.75), 0.020, 0.020, 6, srgb(0.52, 0.40, 0.25));
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(s * 1.10, 1.905, 0.66), v3(0.16, 0.03, 0.26), 0.01, STEEL);
        let cable: Vec<Vec3> = (0..=8).map(|k| v3(s * (1.20 + 0.015 * (k as f32 * 2.1).sin()), 1.90, 0.9 - k as f32 * 0.25)).collect();
        b.tube(&cable, 0.016, 0.016, 5, STEEL);
        b.mat(MAT_PAINT);
    }
    // Machine gun of the hull, on the right
    b.rbox_rot(on(-0.62, 0.46, 0.02), v3(0.34, 0.34, 0.10), slope, 0.05, paint);
    b.mat(MAT_GUNMETAL);
    b.cyl(on(-0.62, 0.46, 0.05), on(-0.62, 0.46, 0.05) + v3(0.0, 0.02, 0.10), 0.075, 0.060, 12, DARK);
    b.cyl(on(-0.62, 0.46, 0.05) + v3(0.0, 0.02, 0.08), on(-0.62, 0.46, 0.05) + v3(0.0, 0.04, 0.42), 0.022, 0.018, 8, DARK);
    // Spare links on the front plate, and its star
    for k in 0..5 {
        b.rbox_rot(on(-0.34 + k as f32 * 0.17, 0.12, 0.03), v3(0.15, 0.16, 0.05), slope, 0.012, STEEL);
    }
    star(b, on(0.0, 0.62, 0.012), slope * Vec3::Z, slope * Vec3::Y, 0.20);
    // Engine deck: grilles with their slats, caps, and the doors and exhaust behind
    let deck = |x: f32, z: f32, up: f32| v3(x, 1.88 - (-1.30 - z).max(0.0) * 0.1212 + up, z);
    let tilt = Quat::from_rotation_x(-0.1206);
    b.mat(MAT_PLAIN);
    b.bx_rot(deck(0.0, -1.95, 0.004), v3(1.30, 0.012, 0.98), tilt, HOLE);
    b.mat(MAT_PAINT);
    for k in 0..12 {
        b.bx_rot(deck(0.0, -2.38 + k as f32 * 0.078, 0.022), v3(1.32, 0.012, 0.052), Quat::from_rotation_x(-0.55), mul_rgb(paint, 0.86));
    }
    b.bx_rot(deck(0.0, -1.95, 0.024), v3(0.05, 0.03, 0.98), tilt, paint);
    for (x, z) in [(0.95f32, -1.45f32), (-0.95, -1.45), (0.95, -1.95), (-0.95, -1.95)] {
        b.cyl(deck(x, z, 0.0), deck(x, z, 0.035), 0.12, 0.11, 14, mul_rgb(paint, 0.92));
    }
    b.rbox(v3(0.0, 0.84, -2.84), v3(1.10, 0.52, 0.05), 0.015, mul_rgb(paint, 0.94));
    b.bx(v3(0.0, 0.84, -2.872), v3(0.014, 0.50, 0.012), HOLE);
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.38, 1.10, -2.80), v3(s * 0.38, 1.04, -2.98), 0.060, 0.060, 10, [0.12, 0.085, 0.06]);
    }
    // Box with the belongings of the crew
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 1.47, -2.86), v3(1.50, 0.34, 0.22), 0.03, mul_rgb(paint, 0.9));
    b.mat(MAT_CLOTH);
    b.cyl(v3(-0.62, 1.73, -2.72), v3(0.50, 1.73, -2.72), 0.11, 0.11, 12, srgb(0.42, 0.40, 0.28));
    b.mat(MAT_PAINT);
    b.cyl(v3(0.0, 1.86, 0.25), v3(0.0, 1.92, 0.25), 0.93, 0.91, 26, mul_rgb(paint, 0.85));
}

/// The cast turret without its gun, with the middle of its ring at `at`.
fn turret_into(b: &mut MeshBuilder, at: Mat4) {
    let paint = olive();
    b.set_xf(at);
    b.mat(MAT_PAINT);
    // The bustle at the back carries the radio
    b.loft(
        &[ry(0.0, 0.03, -0.08, 0.86, 0.94, mul_rgb(paint, 0.9)).p(2.4), ry(0.0, 0.16, -0.14, 0.95, 1.10, paint).p(2.5), ry(0.0, 0.40, -0.18, 0.92, 1.14, paint).p(2.5), ry(0.0, 0.62, -0.18, 0.80, 1.02, paint).p(2.4), ry(0.0, 0.72, -0.18, 0.64, 0.84, paint).p(2.3), ry(0.0, 0.75, -0.18, 0.30, 0.40, paint).p(2.0)],
        22,
        true,
        true,
    );
    // Flat face that carries the mantlet
    b.rbox(v3(0.0, BORE, 0.62), v3(1.34, 0.56, 0.36), 0.09, paint);
    for s in [-1.0f32, 1.0] {
        star(b, v3(s * 0.948, 0.38, -0.30), v3(s, 0.10, 0.0).normalize(), v3(-s * 0.10, 1.0, 0.0).normalize(), 0.17);
        b.mat(MAT_GUNMETAL);
        b.tube(&[v3(s * 0.66, 0.62, 0.42), v3(s * 0.72, 0.72, 0.42), v3(s * 0.72, 0.72, 0.30), v3(s * 0.66, 0.62, 0.30)], 0.016, 0.016, 5, STEEL);
        b.mat(MAT_PAINT);
    }
    // Hatch of the commander on the right with its ring, and the one of the loader
    let c = v3(-0.36, 0.73, -0.30);
    b.cyl(c, c + Vec3::Y * 0.10, 0.37, 0.34, 22, paint);
    b.cyl(c + Vec3::Y * 0.10, c + Vec3::Y * 0.13, 0.27, 0.25, 18, mul_rgb(paint, 0.92));
    b.cyl(v3(0.38, 0.72, -0.26), v3(0.38, 0.775, -0.26), 0.25, 0.24, 18, mul_rgb(paint, 0.92));
    b.mat(MAT_PLAIN);
    for k in 0..6 {
        let a = k as f32 / 6.0 * TAU;
        b.bx_rot(c + v3(a.sin() * 0.335, 0.095, a.cos() * 0.335), v3(0.13, 0.05, 0.05), Quat::from_rotation_y(a), [0.03, 0.06, 0.08]);
    }
    b.mat(MAT_PAINT);
    b.rbox(v3(0.30, 0.79, 0.24), v3(0.15, 0.10, 0.12), 0.02, mul_rgb(paint, 0.85));
    b.rbox(v3(-0.36, 0.79, 0.24), v3(0.15, 0.10, 0.12), 0.02, mul_rgb(paint, 0.85));
    // Heavy machine gun on its post, at rest toward the front, and an aerial
    b.mat(MAT_GUNMETAL);
    let g = v3(0.02, 1.05, -0.62);
    b.cyl(v3(0.02, 0.72, -0.62), g, 0.032, 0.026, 8, DARK);
    b.rbox(g + v3(0.0, 0.06, 0.02), v3(0.10, 0.13, 0.56), 0.02, DARK);
    b.cyl(g + v3(0.0, 0.07, 0.28), g + v3(0.0, 0.07, 1.10), 0.020, 0.016, 8, DARK);
    b.cyl(g + v3(0.0, 0.07, 0.28), g + v3(0.0, 0.07, 0.62), 0.032, 0.032, 8, STEEL);
    b.rbox(g + v3(0.14, 0.04, 0.06), v3(0.13, 0.17, 0.26), 0.015, srgb(0.28, 0.29, 0.18));
    b.cyl(v3(-0.42, 0.66, -0.98), v3(-0.42, 0.76, -0.98), 0.045, 0.035, 8, DARK);
    b.cyl(v3(-0.42, 0.76, -0.98), v3(-0.44, 1.75, -1.10), 0.009, 0.005, 4, DARK);
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_PAINT);
}

/// Mantlet and gun, for the ring at `at`.
fn gun_into(b: &mut MeshBuilder, at: Mat4) {
    let paint = olive();
    b.set_xf(at * Mat4::from_translation(v3(0.0, BORE, TRUNNION)));
    let z = |z: f32| v3(0.0, 0.0, z - TRUNNION);
    b.mat(MAT_PAINT);
    // Round shield as wide as the face of the turret
    b.loft(&[-0.60f32, -0.56, 0.56, 0.60].map(|x| Ring { c: v3(x, 0.0, 0.10), u: Vec3::Y * if x.abs() > 0.58 { 0.20 } else { 0.255 }, v: Vec3::Z * if x.abs() > 0.58 { 0.13 } else { 0.18 }, p: 2.6, col: paint }), 18, true, true);
    b.cyl(z(0.90), z(1.16), 0.155, 0.115, 16, paint);
    b.cyl(z(1.14), z(1.60), 0.090, 0.085, 16, paint);
    b.cyl(z(1.60), z(REACH - 0.02), 0.076, 0.058, 16, paint);
    b.mat(MAT_GUNMETAL);
    b.cyl(z(REACH - 0.06), z(REACH), 0.062, 0.062, 14, STEEL);
    b.mat(MAT_PLAIN);
    b.cyl(z(REACH - 0.01), z(REACH + 0.002), 0.038, 0.038, 10, HOLE);
    // Machine gun and sight beside it
    b.cyl(v3(0.34, 0.03, 0.24), v3(0.34, 0.03, 0.34), 0.030, 0.026, 8, HOLE);
    b.cyl(v3(-0.36, 0.06, 0.24), v3(-0.36, 0.06, 0.29), 0.035, 0.035, 8, [0.05, 0.03, 0.06]);
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_PAINT);
}

pub fn hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, false);
    weather(&mut b, Mark::start());
    b.finish_grounded()
}

/// The hull without its tracks and wheels.
pub fn rolling() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, true);
    weather(&mut b, Mark::start());
    b.finish_grounded()
}

/// The origin is `RING`.
pub fn turret() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    turret_into(&mut b, Mat4::IDENTITY);
    b.finish()
}

/// The origin is where it goes up and down.
pub fn gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    gun_into(&mut b, Mat4::from_translation(v3(0.0, -BORE, -TRUNNION)));
    b.finish()
}

pub fn whole() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    hull_into(&mut b, false);
    weather(&mut b, Mark::start());
    turret_into(&mut b, Mat4::from_translation(RING));
    gun_into(&mut b, Mat4::from_translation(RING));
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_medium_tank_has_its_real_size() {
        let bounds = |m: &MeshData| m.vertices.iter().map(|v| Vec3::from_array(v.position)).fold((Vec3::MAX, Vec3::MIN), |(l, h), p| (l.min(p), h.max(p)));
        let (lo, hi) = bounds(&hull());
        println!("{lo} {hi}, {} triangles, whole {}", hull().indices.len() / 3, whole().indices.len() / 3);
        let size = hi - lo;
        assert!((size.x - 2.62).abs() < 0.15 && (size.z - 5.9).abs() < 0.15 && lo.y.abs() < 0.03, "{size}");
        // The muzzle is where the shells come from
        assert!((bounds(&gun()).1.z + TRUNNION - REACH).abs() < 0.02);
        assert!(whole().indices.len() / 3 <= 12_000);
    }
}
