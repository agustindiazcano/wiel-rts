//! Vehicles that carry soldiers: transport and light helicopters, tiltrotor and assault boat.
//! Noses point to +Z. Aircraft stand on y = 0; y = 0 is the waterline of the boat.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Where the feet of each passenger go, the first ones next to the doors.
pub const HELI_SEATS: [Vec3; 10] = [
    Vec3::new(-0.80, 0.98, 0.75), Vec3::new(0.80, 0.98, 0.75), Vec3::new(-0.80, 0.98, -0.30), Vec3::new(0.80, 0.98, -0.30),
    Vec3::new(-0.80, 0.98, -1.35), Vec3::new(0.80, 0.98, -1.35), Vec3::new(-0.80, 0.98, 1.80), Vec3::new(0.80, 0.98, 1.80),
    Vec3::new(-0.80, 0.98, -2.40), Vec3::new(0.80, 0.98, -2.40),
];
pub const HELI_MAST: Vec3 = Vec3::new(0.0, 4.35, -0.2);
pub const HELI_TAIL_ROTOR: Vec3 = Vec3::new(0.34, 5.0, -11.55);
/// Eye of the pilot, just ahead of the glass.
pub const HELI_EYE: Vec3 = Vec3::new(0.0, 2.2, 6.7);
pub const ROTOR_RADIUS: f32 = 8.2;

pub const BOAT_SEATS: [Vec3; 8] = [
    Vec3::new(-0.95, 0.60, 1.5), Vec3::new(0.95, 0.60, 1.5), Vec3::new(-0.95, 0.60, 2.7), Vec3::new(0.95, 0.60, 2.7),
    Vec3::new(-0.95, 0.60, -1.7), Vec3::new(0.95, 0.60, -1.7), Vec3::new(-0.95, 0.60, -2.9), Vec3::new(0.95, 0.60, -2.9),
];
pub const BOAT_HELM: Vec3 = Vec3::new(0.0, 0.60, -0.75);

pub const JETSKI_SEATS: [Vec3; 1] = [Vec3::new(0.0, 0.56, -0.56)];
pub const JETSKI_HELM: Vec3 = Vec3::new(0.0, 0.58, -0.06);

/// Outer benches of the light helicopter: the passengers sit facing out.
pub const LITTLE_SEATS: [Vec3; 4] = [Vec3::new(-1.10, 0.76, 0.75), Vec3::new(1.10, 0.76, 0.75), Vec3::new(-1.10, 0.76, -0.20), Vec3::new(1.10, 0.76, -0.20)];
pub const LITTLE_EYE: Vec3 = Vec3::new(0.0, 1.72, 2.3);
pub const LITTLE_MAST: Vec3 = Vec3::new(0.0, 2.84, 0.1);
pub const LITTLE_TAIL_ROTOR: Vec3 = Vec3::new(0.20, 2.10, -4.62);
pub const LITTLE_RADIUS: f32 = 4.15;

/// Inside the closed cabin of the tiltrotor, from the ramp to the front.
pub const OSPREY_SEATS: [Vec3; 16] = {
    let mut s = [Vec3::ZERO; 16];
    let mut k = 0;
    while k < 16 {
        s[k] = Vec3::new(if k % 2 == 0 { -0.7 } else { 0.7 }, 0.95, -5.0 + (k / 2) as f32 * 1.1);
        k += 1;
    }
    s
};
pub const OSPREY_EYE: Vec3 = Vec3::new(0.0, 2.55, 8.8);
/// Hinge of the left engine; the right one mirrors it.
pub const OSPREY_HINGE: Vec3 = Vec3::new(7.0, 3.62, 0.2);
/// From the hinge to the rotor, along the engine.
pub const OSPREY_HUB: f32 = 2.42;
pub const OSPREY_RADIUS: f32 = 5.8;

/// Medium transport helicopter, 18 m long, with both side doors open.
pub fn helicopter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.27, 0.32, 0.28);
    let dark = srgb(0.15, 0.17, 0.17);
    let inside = srgb(0.20, 0.21, 0.20);
    let soot = srgb(0.10, 0.10, 0.10);
    let glass = srgb(0.12, 0.18, 0.22);
    let yellow = srgb(0.85, 0.66, 0.15);

    // Cabin: belly, floor, roof and the posts between the open doors
    b.loft(&[rz(0.0, 0.76, -3.3, 1.30, 0.28, hull).p(4.0), rz(0.0, 0.72, -2.6, 1.52, 0.34, hull).p(4.5), rz(0.0, 0.72, 2.5, 1.52, 0.34, hull).p(4.5)], 24, true, true);
    b.bx(v3(0.0, 0.95, -0.35), v3(2.94, 0.06, 5.7), dark);
    b.loft(&[rz(0.0, 3.36, -3.3, 1.40, 0.30, hull).p(4.0), rz(0.0, 3.40, -2.6, 1.54, 0.40, hull).p(4.0), rz(0.0, 3.40, 2.4, 1.54, 0.40, hull).p(4.0)], 24, true, true);
    b.bx(v3(0.0, 3.04, -0.35), v3(2.8, 0.05, 5.5), inside);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.44, 2.0, 2.30), v3(0.16, 2.3, 0.45), 0.04, hull);
        b.rbox(v3(s * 1.44, 2.0, -2.75), v3(0.16, 2.3, 1.10), 0.04, hull);
        // Sliding door parked behind the opening, with its window
        b.rbox(v3(s * 1.60, 2.05, -3.05), v3(0.09, 1.95, 1.75), 0.03, mul_rgb(hull, 0.94));
        b.bx(v3(s * 1.65, 2.42, -3.05), v3(0.02, 0.62, 0.95), glass);
        b.bx(v3(s * 1.60, 3.10, -1.1), v3(0.10, 0.08, 5.4), dark);
        b.bx(v3(s * 1.55, 0.98, -0.2), v3(0.10, 0.06, 4.4), yellow);
        // Step under the door
        b.rbox(v3(s * 1.78, 0.52, -0.1), v3(0.36, 0.06, 2.6), 0.02, dark);
    }
    b.bx(v3(0.0, 2.0, -3.2), v3(2.8, 2.2, 0.08), inside);

    b.loft(&[
        rz(0.0, 1.28, 2.35, 1.52, 0.85, hull).p(4.0),
        rz(0.0, 1.30, 3.80, 1.46, 0.82, hull).p(3.6),
        rz(0.0, 1.32, 4.85, 1.24, 0.77, hull).p(3.2),
        rz(0.0, 1.34, 5.55, 0.96, 0.69, hull),
        rz(0.0, 1.34, 6.20, 0.54, 0.43, hull),
        rz(0.0, 1.34, 6.43, 0.12, 0.10, dark),
    ], 24, true, true);
    super::aircraft::hawk(&mut b, hull, dark);
    // Aft body, tail boom, fin and stabilizer
    b.loft(
        &[
            rz(0.0, 1.98, -3.15, 1.50, 1.50, hull).p(4.0),
            rz(0.0, 2.22, -4.40, 1.18, 1.16, hull).p(3.2),
            rz(0.0, 2.62, -5.80, 0.66, 0.70, hull).p(2.6),
            rz(0.0, 2.88, -7.60, 0.42, 0.48, hull),
            rz(0.0, 3.10, -10.6, 0.27, 0.34, hull),
            rz(0.0, 3.20, -11.5, 0.10, 0.16, hull),
        ],
        22,
        true,
        true,
    );
    b.rbox_rot(v3(0.0, 4.10, -11.25), v3(0.20, 2.5, 1.05), Quat::from_rotation_x(-0.42), 0.06, hull);
    b.rbox(v3(0.0, 3.18, -10.75), v3(4.6, 0.11, 0.95), 0.04, hull);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 2.28, 3.18, -10.75), v3(0.08, 0.60, 1.05), 0.03, dark);
    }
    b.loft(&[rz(0.0, 2.94, -8.42, 0.39, 0.45, yellow), rz(0.0, 2.97, -8.78, 0.37, 0.44, yellow)], 22, false, false);

    // Engines, intakes, exhausts and rotor mast
    for s in [-1.0f32, 1.0] {
        b.loft(&[rz(s * 0.78, 3.58, -3.0, 0.34, 0.34, dark), rz(s * 0.78, 3.68, -1.6, 0.54, 0.50, hull).p(2.8), rz(s * 0.78, 3.68, 0.9, 0.54, 0.50, hull).p(2.8), rz(s * 0.78, 3.66, 1.5, 0.44, 0.42, dark)], 16, true, true);
        b.cyl(v3(s * 0.78, 3.66, 1.44), v3(s * 0.78, 3.66, 1.54), 0.36, 0.36, 14, soot);
        b.cyl(v3(s * 0.84, 3.58, -2.8), v3(s * 1.20, 3.72, -3.6), 0.30, 0.34, 12, soot);
    }
    b.loft(&[ry(0.0, 3.70, -0.2, 0.55, 1.30, hull), ry(0.0, 4.05, -0.2, 0.34, 0.60, dark), ry(0.0, 4.18, -0.2, 0.16, 0.16, dark)], 14, false, true);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 4.0, -0.2), v3(0.0, 4.42, -0.2), 0.12, 0.10, 10, soot);
    b.cyl(v3(0.05, 5.0, -11.55), v3(0.40, 5.0, -11.55), 0.09, 0.07, 8, soot);

    // Landing gear
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 1.30, 1.0, 2.35), v3(s * 1.88, 0.44, 2.35), 0.09, 0.07, 8, dark);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 1.74, 0.42, 2.35), v3(s * 2.02, 0.42, 2.35), 0.42, 0.42, 16, soot);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 1.72, 0.42, 2.35), v3(s * 2.04, 0.42, 2.35), 0.18, 0.18, 10, dark);
    }
    b.cyl(v3(0.0, 2.55, -7.4), v3(0.0, 0.34, -7.9), 0.08, 0.06, 8, dark);
    b.mat(MAT_PLAIN);
    b.cyl(v3(-0.11, 0.32, -7.9), v3(0.11, 0.32, -7.9), 0.32, 0.32, 14, soot);

    // Lights: position lamps, cabin strips and a landing light
    b.mat(MAT_GLOW);
    b.bx(v3(-2.34, 3.18, -10.4), v3(0.10, 0.10, 0.16), [0.10, 1.0, 0.25]);
    b.bx(v3(2.34, 3.18, -10.4), v3(0.10, 0.10, 0.16), [1.0, 0.06, 0.04]);
    b.bx(v3(0.0, 3.00, -0.3), v3(0.16, 0.03, 3.6), [0.9, 0.35, 0.25]);
    b.cyl(v3(0.0, 0.70, 5.30), v3(0.0, 0.76, 5.44), 0.14, 0.14, 10, [1.0, 0.95, 0.80]);
    b.finish()
}

/// Four blades around the origin, turning about +Y. The tail rotor is the same mesh, scaled.
pub fn rotor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let blade = srgb(0.15, 0.15, 0.16);
    b.cyl(v3(0.0, -0.12, 0.0), v3(0.0, 0.16, 0.0), 0.36, 0.26, 12, srgb(0.28, 0.28, 0.28));
    b.mat(MAT_PLAIN);
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * std::f32::consts::FRAC_PI_2);
        b.cyl(q * v3(0.18, -0.18, 0.26), q * v3(0.17, 0.08, 1.42), 0.032, 0.032, 6, blade);
        b.cyl(q * v3(0.0, -0.05, 0.88), q * v3(0.0, 0.16, 0.88), 0.13, 0.13, 10, blade);
        b.bx_rot(q * v3(0.0, 0.05, 0.9), v3(0.16, 0.10, 1.3), q, srgb(0.30, 0.30, 0.30));
        b.bx_rot(q * v3(0.05, 0.06, 4.5), v3(0.52, 0.045, 6.2), q * Quat::from_rotation_z(0.07), blade);
        b.bx_rot(q * v3(0.05, 0.06, 7.9), v3(0.52, 0.045, 0.6), q * Quat::from_rotation_z(0.07), srgb(0.80, 0.62, 0.12));
    }
    b.finish_raw()
}

/// Light helicopter, 7.5 m long: egg-shaped cabin, skids and a bench on each side.
pub fn little_bird() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.17, 0.19, 0.17);
    let trim = srgb(0.11, 0.12, 0.12);
    let glass = srgb(0.10, 0.16, 0.20);
    let soot = srgb(0.05, 0.05, 0.05);
    b.loft(&[
        rz(0.0, 1.48, -1.10, 0.23, 0.30, hull),
        rz(0.0, 1.44, -0.48, 0.69, 0.76, hull),
        rz(0.0, 1.44, 0.62, 0.76, 0.84, hull),
        rz(0.0, 0.95, 0.83, 0.66, 0.34, hull),
        rz(0.0, 0.96, 1.55, 0.48, 0.21, hull),
        rz(0.0, 1.16, 1.95, 0.20, 0.11, hull),
    ], 24, true, true);
    super::aircraft::little(&mut b, hull, trim);
    // Bubble canopy with its frames
    b.mat(MAT_GUNMETAL);
    b.loft(&[rz(0.0, 1.60, 0.62, 0.79, 0.72, glass), rz(0.0, 1.55, 1.10, 0.74, 0.70, glass), rz(0.0, 1.48, 1.55, 0.58, 0.56, glass), rz(0.0, 1.42, 1.90, 0.36, 0.35, glass), rz(0.0, 1.38, 2.10, 0.06, 0.06, glass)], 24, true, true);
    b.mat(MAT_PLAIN);
    for (z, y, rx, ry) in [(0.66f32, 1.60f32, 0.81f32, 0.74f32), (1.24, 1.53, 0.70, 0.67)] {
        b.loft(&[rz(0.0, y, z - 0.035, rx, ry, hull), rz(0.0, y, z + 0.035, rx, ry, hull)], 24, true, true);
    }
    b.tube(&[v3(0.0, 2.28, 0.75), v3(0.0, 2.25, 1.10), v3(0.0, 2.04, 1.55), v3(0.0, 1.77, 1.90), v3(0.0, 1.43, 2.10), v3(0.0, 1.20, 1.96)], 0.035, 0.035, 6, hull);
    for s in [-1.0f32, 1.0] {
        // Open door, dark inside
        b.rbox(v3(s * 0.735, 1.52, 0.05), v3(0.07, 0.98, 0.86), 0.03, soot);
        b.rbox(v3(s * 0.75, 1.02, 0.05), v3(0.10, 0.06, 0.98), 0.02, trim);
    }
    // Engine, exhaust and tail
    b.loft(&[rz(0.0, 2.12, -1.15, 0.20, 0.20, trim), rz(0.0, 2.22, -0.55, 0.44, 0.32, hull).p(2.6), rz(0.0, 2.26, 0.35, 0.38, 0.26, hull).p(2.6), rz(0.0, 2.18, 0.95, 0.12, 0.10, trim)], 18, true, true);
    b.cyl(v3(0.0, 1.62, -0.95), v3(0.0, 1.55, -1.42), 0.21, 0.23, 12, soot);
    b.loft(&[rz(0.0, 1.70, -0.70, 0.52, 0.56, hull), rz(0.0, 1.86, -1.45, 0.25, 0.28, hull), rz(0.0, 1.97, -2.40, 0.145, 0.16, hull), rz(0.0, 2.08, -4.45, 0.10, 0.11, hull), rz(0.0, 2.10, -4.78, 0.03, 0.04, hull)], 16, true, true);
    b.rbox_rot(v3(0.0, 2.62, -4.62), v3(0.08, 1.25, 0.52), Quat::from_rotation_x(-0.28), 0.03, hull);
    b.rbox_rot(v3(0.0, 1.68, -4.52), v3(0.07, 0.75, 0.42), Quat::from_rotation_x(0.30), 0.03, hull);
    b.rbox(v3(0.0, 3.20, -4.82), v3(1.65, 0.06, 0.46), 0.02, hull);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.83, 3.20, -4.84), v3(0.05, 0.42, 0.54), 0.02, hull);
        // Skids and struts
        b.tube(&[v3(s * 0.98, 0.05, -1.25), v3(s * 0.98, 0.05, 1.55), v3(s * 0.98, 0.14, 1.90), v3(s * 0.98, 0.32, 2.12)], 0.045, 0.045, 8, trim);
        for z in [-0.60f32, 1.05] {
            b.tube(&[v3(s * 0.45, 0.86, z), v3(s * 0.82, 0.62, z), v3(s * 0.98, 0.06, z)], 0.045, 0.040, 8, trim);
        }
        // Bench
        b.rbox(v3(s * 1.05, 0.71, 0.28), v3(0.44, 0.07, 1.95), 0.02, trim);
        for z in [-0.45f32, 1.00] {
            b.cyl(v3(s * 0.60, 0.95, z), v3(s * 1.20, 0.70, z), 0.025, 0.025, 6, trim);
        }
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 2.42, 0.1), v3(0.0, 2.86, 0.1), 0.075, 0.06, 10, srgb(0.3, 0.3, 0.3));
    b.cyl(v3(0.02, 2.10, -4.62), v3(0.22, 2.10, -4.62), 0.05, 0.04, 8, soot);
    b.mat(MAT_GLOW);
    b.bx(v3(-0.86, 3.20, -4.60), v3(0.06, 0.06, 0.08), [0.10, 1.0, 0.25]);
    b.bx(v3(0.86, 3.20, -4.60), v3(0.06, 0.06, 0.08), [1.0, 0.06, 0.04]);
    b.cyl(v3(0.0, 0.80, 1.45), v3(0.0, 0.84, 1.56), 0.10, 0.10, 10, [1.0, 0.95, 0.80]);
    b.finish()
}

/// Blades around the origin, turning about +Y.
fn blades(count: usize, radius: f32, chord: (f32, f32), hub: f32) -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.cyl(v3(0.0, -hub * 0.35, 0.0), v3(0.0, hub * 0.45, 0.0), hub, hub * 0.7, 12, srgb(0.28, 0.28, 0.28));
    b.mat(MAT_PLAIN);
    let blade = srgb(0.13, 0.13, 0.14);
    for k in 0..count {
        let q = Quat::from_rotation_y(k as f32 / count as f32 * std::f32::consts::TAU);
        let (a, t) = (radius * 0.18, radius * 0.93);
        let part = |b: &mut MeshBuilder, r0: f32, r1: f32, w: f32, twist: f32, col: Rgb| {
            b.bx_rot(q * v3(0.0, 0.04, (r0 + r1) * 0.5), v3(w, 0.04, r1 - r0), q * Quat::from_rotation_z(twist), col);
        };
        part(&mut b, 0.0, a, chord.0 * 0.4, 0.0, srgb(0.30, 0.30, 0.30));
        part(&mut b, a, radius * 0.55, chord.0, 0.16, blade);
        part(&mut b, radius * 0.55, t, chord.1, 0.08, blade);
        part(&mut b, t, radius, chord.1, 0.08, srgb(0.80, 0.62, 0.12));
    }
    b.finish_raw()
}

pub fn little_rotor() -> MeshData {
    blades(5, LITTLE_RADIUS, (0.20, 0.18), 0.17)
}

pub fn prop_rotor() -> MeshData {
    blades(3, OSPREY_RADIUS, (0.86, 0.58), 0.42)
}

/// Tiltrotor transport, 17.5 m long and 15 m from engine to engine, with the rear ramp down.
/// The engines are `nacelle`.
pub fn osprey() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.44, 0.48, 0.50);
    let top = srgb(0.36, 0.40, 0.43);
    let dark = srgb(0.20, 0.22, 0.23);
    let soot = srgb(0.05, 0.05, 0.05);
    b.loft(
        &[
            rz(0.0, 1.98, -6.40, 1.18, 1.05, hull).p(4.2),
            rz(0.0, 1.90, -4.20, 1.34, 1.28, hull).p(4.5),
            rz(0.0, 1.90, 4.60, 1.34, 1.28, hull).p(4.5),
            rz(0.0, 1.90, 5.18, 1.32, 1.24, hull).p(4.0),
            rz(0.0, 1.42, 5.30, 1.29, 0.79, hull).p(3.6),
            rz(0.0, 1.42, 5.90, 1.26, 0.79, hull).p(3.6),
            rz(0.0, 1.40, 7.20, 0.95, 0.61, hull).p(2.8),
            rz(0.0, 1.52, 8.20, 0.50, 0.50, hull).p(2.3),
            rz(0.0, 1.46, 8.65, 0.08, 0.08, hull),
        ],
        32,
        true,
        true,
    );
    // Upswept tail over the ramp
    b.loft(&[rz(0.0, 2.36, -6.30, 1.18, 0.66, hull).p(4.0), rz(0.0, 2.62, -7.50, 0.92, 0.48, hull).p(3.4), rz(0.0, 2.90, -8.80, 0.52, 0.28, hull).p(2.6), rz(0.0, 2.98, -9.40, 0.12, 0.10, hull)], 22, true, true);
    b.bx(v3(0.0, 1.62, -6.42), v3(1.95, 1.50, 0.06), soot);
    b.bx_rot(v3(0.0, 0.50, -7.35), v3(1.95, 0.10, 2.25), Quat::from_rotation_x(-0.40), dark);
    super::aircraft::tiltrotor(&mut b, top);
    // Wing, its fairing and the fuel sponsons
    b.rbox(v3(0.0, 3.62, 0.15), v3(13.4, 0.44, 2.35), 0.16, top);
    b.rbox(v3(0.0, 3.44, -1.10), v3(13.0, 0.20, 0.70), 0.05, hull);
    b.loft(&[rz(0.0, 3.22, -3.2, 0.60, 0.20, top), rz(0.0, 3.40, -1.8, 1.10, 0.52, top).p(3.0), rz(0.0, 3.40, 1.9, 1.10, 0.52, top).p(3.0), rz(0.0, 3.20, 3.4, 0.55, 0.20, top)], 20, true, true);
    for s in [-1.0f32, 1.0] {
        b.loft(&[rz(s * 1.42, 1.02, -3.4, 0.20, 0.26, hull), rz(s * 1.55, 1.05, -2.0, 0.46, 0.52, hull).p(2.8), rz(s * 1.55, 1.05, 1.6, 0.46, 0.52, hull).p(2.8), rz(s * 1.42, 1.02, 3.0, 0.16, 0.22, hull)], 16, true, true);
        b.rbox(v3(s * 1.33, 1.85, 4.75), v3(0.05, 1.75, 0.90), 0.02, mul_rgb(hull, 0.86));
        // Twin fins
        b.rbox_rot(v3(s * 2.75, 3.62, -8.75), v3(0.16, 2.70, 1.60), Quat::from_rotation_x(-0.12), 0.05, hull);
        // Main wheels
        b.cyl(v3(s * 1.55, 0.9, -1.3), v3(s * 1.62, 0.36, -1.3), 0.10, 0.08, 8, dark);
        for z in [-1.62f32, -0.96] {
            b.cyl(v3(s * 1.46, 0.36, z), v3(s * 1.78, 0.36, z), 0.36, 0.36, 16, soot);
        }
        b.cyl(v3(s * 0.08, 0.30, 6.2), v3(s * 0.26, 0.30, 6.2), 0.30, 0.30, 14, soot);
    }
    b.rbox(v3(0.0, 3.06, -8.70), v3(5.6, 0.15, 1.35), 0.05, hull);
    b.cyl(v3(0.0, 1.0, 6.0), v3(0.0, 0.32, 6.2), 0.09, 0.07, 8, dark);
    b.mat(MAT_GLOW);
    b.bx(v3(-2.86, 4.92, -9.0), v3(0.08, 0.08, 0.14), [0.10, 1.0, 0.25]);
    b.bx(v3(2.86, 4.92, -9.0), v3(0.08, 0.08, 0.14), [1.0, 0.06, 0.04]);
    b.bx(v3(0.0, 2.24, -6.46), v3(1.2, 0.05, 0.05), [0.9, 0.40, 0.28]);
    b.cyl(v3(0.0, 0.78, 6.75), v3(0.0, 0.84, 6.90), 0.14, 0.14, 10, [1.0, 0.95, 0.80]);
    b.finish()
}

/// Engine of the tiltrotor pointing up, around its hinge.
pub fn nacelle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let hull = srgb(0.38, 0.42, 0.45);
    let dark = srgb(0.16, 0.17, 0.18);
    b.loft(
        &[ry(0.0, -1.95, 0.0, 0.40, 0.46, dark), ry(0.0, -1.45, 0.0, 0.60, 0.68, hull).p(2.8), ry(0.0, 0.50, 0.0, 0.66, 0.76, hull).p(2.8), ry(0.0, 1.55, 0.0, 0.52, 0.56, hull), ry(0.0, 2.10, 0.0, 0.30, 0.30, dark)],
        22,
        true,
        true,
    );
    b.cyl(v3(0.0, -1.94, 0.0), v3(0.0, -2.02, 0.0), 0.32, 0.32, 14, srgb(0.03, 0.03, 0.03));
    super::aircraft::gearbox(&mut b, hull, dark);
    // Air intake under the spinner
    b.rbox(v3(0.0, 1.20, 0.56), v3(0.62, 0.80, 0.36), 0.08, hull);
    b.bx(v3(0.0, 1.62, 0.58), v3(0.46, 0.04, 0.24), srgb(0.03, 0.03, 0.03));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 2.05, 0.0), v3(0.0, 2.50, 0.0), 0.20, 0.16, 12, dark);
    b.blob(v3(0.0, 2.62, 0.0), v3(0.30, 0.34, 0.30), 2.0, Quat::IDENTITY, 12, hull);
    b.finish()
}

/// Flat ring of radius 1 that marks selected vehicles.
pub fn select_ring() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    const N: usize = 48;
    let at = |k: usize, r: f32| {
        let a = k as f32 / N as f32 * std::f32::consts::TAU;
        v3(a.cos() * r, 0.0, a.sin() * r)
    };
    for k in 0..N {
        b.quad([at(k, 0.93), at(k + 1, 0.93), at(k + 1, 1.0), at(k, 1.0)], [1.0; 3], Vec3::Y);
    }
    b.finish_raw()
}

/// Rigid assault boat, 10 m long: inflatable collar, console, radar arch and two outboards.
pub fn boat() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.30, 0.34, 0.36);
    let deck = srgb(0.36, 0.37, 0.36);
    let collar = srgb(0.17, 0.19, 0.20);
    let dark = srgb(0.12, 0.13, 0.14);
    b.loft(
        &[
            rz(0.0, 0.02, -4.7, 1.35, 0.52, hull).p(3.4),
            rz(0.0, 0.00, -2.0, 1.45, 0.55, hull).p(3.0),
            rz(0.0, 0.04, 1.5, 1.40, 0.55, hull).p(2.6),
            rz(0.0, 0.22, 3.6, 0.98, 0.48, hull).p(2.2),
            rz(0.0, 0.50, 4.9, 0.42, 0.34, hull),
            rz(0.0, 0.66, 5.4, 0.10, 0.12, hull),
        ],
        22,
        true,
        true,
    );
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 0.55, -1.2), v3(2.7, 0.08, 6.9), deck);
    b.bx(v3(0.0, 0.56, 2.9), v3(2.0, 0.08, 1.6), deck);
    b.mat(MAT_CLOTH);
    // Collar: one tube around the bow, open at the stern
    let side = |s: f32| [v3(s * 1.55, 0.62, -4.9), v3(s * 1.58, 0.62, -1.0), v3(s * 1.52, 0.66, 2.0), v3(s * 1.10, 0.76, 3.9), v3(s * 0.45, 0.90, 5.2)];
    let mut path: Vec<Vec3> = side(-1.0).to_vec();
    path.push(v3(0.0, 0.95, 5.5));
    path.extend(side(1.0).iter().rev());
    b.tube(&path, 0.33, 0.33, 14, collar);
    // Console with wheel and windscreen
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 1.10, 0.05), v3(0.95, 1.05, 0.70), 0.08, hull);
    b.bx_rot(v3(0.0, 1.72, 0.30), v3(0.92, 0.24, 0.03), Quat::from_rotation_x(-0.45), srgb(0.15, 0.22, 0.26));
    b.cyl(v3(0.0, 1.42, -0.34), v3(0.0, 1.46, -0.42), 0.22, 0.22, 14, dark);
    // Arch with radar and lights
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 1.25, 0.70, -4.1), v3(s * 1.20, 2.50, -4.4), v3(s * 0.70, 2.85, -4.45)], 0.055, 0.055, 8, dark);
        for z in [-3.3f32, -2.2, 1.0, 2.2] {
            b.cyl(v3(s * 1.38, 0.75, z), v3(s * 1.38, 1.35, z), 0.028, 0.028, 6, dark);
        }
        b.cyl(v3(s * 1.38, 1.35, -3.3), v3(s * 1.38, 1.35, 2.2), 0.028, 0.028, 6, dark);
        // Outboards
        b.mat(MAT_PAINT);
        b.rbox(v3(s * 0.55, 1.02, -5.10), v3(0.52, 0.80, 0.75), 0.12, dark);
        b.rbox(v3(s * 0.55, 0.20, -5.05), v3(0.18, 1.10, 0.30), 0.05, dark);
        b.mat(MAT_GUNMETAL);
    }
    b.cyl(v3(-0.72, 2.85, -4.45), v3(0.72, 2.85, -4.45), 0.055, 0.055, 8, dark);
    b.mat(MAT_PAINT);
    b.cyl(v3(0.0, 2.92, -4.45), v3(0.0, 3.16, -4.45), 0.34, 0.30, 16, srgb(0.75, 0.76, 0.74));
    // Bow gun
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.62, 3.7), v3(0.0, 1.35, 3.7), 0.06, 0.05, 8, dark);
    b.rbox(v3(0.0, 1.42, 3.75), v3(0.14, 0.18, 0.75), 0.03, dark);
    b.cyl(v3(0.0, 1.45, 4.1), v3(0.0, 1.45, 5.1), 0.035, 0.03, 8, dark);
    b.mat(MAT_GLOW);
    b.bx(v3(0.62, 2.93, -4.40), v3(0.10, 0.08, 0.10), [1.0, 0.06, 0.04]);
    b.bx(v3(-0.62, 2.93, -4.40), v3(0.10, 0.08, 0.10), [0.10, 1.0, 0.25]);
    b.finish()
}

/// Compact sculpted personal watercraft, 2.9 m long x 1.1 m wide: V-hull, deck, handlebars,
/// stepped saddle seat, jet propulsion nozzle, and vibrant racing livery.
pub fn jet_ski() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull_lower = srgb(0.08, 0.11, 0.14);
    let livery = srgb(0.05, 0.72, 0.88);
    let accent = srgb(0.96, 0.42, 0.08);
    let deck_white = srgb(0.90, 0.92, 0.94);
    let seat_black = srgb(0.10, 0.11, 0.12);
    let metal = srgb(0.24, 0.26, 0.28);
    let visor = srgb(0.08, 0.14, 0.20);

    // Sculpted lower V-hull & planing chines (z = -1.42 .. +1.45, waterline at y = 0.0)
    b.loft(
        &[
            rz(0.0, 0.10, -1.42, 0.44, 0.16, hull_lower).p(2.8),
            rz(0.0, 0.06, -0.75, 0.54, 0.20, hull_lower).p(2.6),
            rz(0.0, 0.08, 0.15, 0.55, 0.22, hull_lower).p(2.4),
            rz(0.0, 0.16, 0.90, 0.42, 0.20, hull_lower).p(2.0),
            rz(0.0, 0.28, 1.32, 0.20, 0.14, hull_lower),
            rz(0.0, 0.34, 1.45, 0.05, 0.05, accent),
        ],
        18,
        true,
        true,
    );

    // Upper body cowling with vibrant racing livery & bumper rub rail
    b.loft(
        &[
            rz(0.0, 0.28, -1.36, 0.46, 0.14, livery).p(3.0),
            rz(0.0, 0.32, -0.55, 0.54, 0.18, livery).p(2.8),
            rz(0.0, 0.38, 0.35, 0.52, 0.20, deck_white).p(2.6),
            rz(0.0, 0.44, 0.92, 0.38, 0.17, livery).p(2.2),
            rz(0.0, 0.38, 1.34, 0.16, 0.10, accent),
        ],
        18,
        true,
        true,
    );

    // Side accent stripes & rubber rub-rail along gunwales
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.tube(
            &[
                v3(s * 0.46, 0.22, -1.36),
                v3(s * 0.55, 0.22, -0.50),
                v3(s * 0.54, 0.25, 0.30),
                v3(s * 0.40, 0.30, 0.95),
                v3(s * 0.14, 0.33, 1.38),
            ],
            0.036,
            0.032,
            8,
            seat_black,
        );
        // Non-slip footwell mats
        b.rbox(v3(s * 0.33, 0.34, -0.45), v3(0.20, 0.03, 1.15), 0.01, seat_black);
        // Racing side stripe
        b.rbox_rot(v3(s * 0.48, 0.36, 0.10), v3(0.04, 0.07, 1.05), Quat::from_rotation_y(s * 0.06), 0.01, accent);
    }

    // Rear boarding platform
    b.rbox(v3(0.0, 0.28, -1.24), v3(0.84, 0.06, 0.34), 0.02, seat_black);

    // Front hood cowl & tinted sport visor
    b.mat(MAT_PAINT);
    b.rbox_rot(v3(0.0, 0.54, 0.68), v3(0.50, 0.22, 0.66), Quat::from_rotation_x(0.24), 0.06, livery);
    b.rbox_rot(v3(0.0, 0.72, 0.50), v3(0.36, 0.14, 0.30), Quat::from_rotation_x(-0.48), 0.03, visor);

    // Stepped sculpted saddle seat (matches JETSKI_HELM y=0.58 z=-0.06 and JETSKI_SEATS y=0.56 z=-0.56)
    b.mat(MAT_CLOTH);
    b.rbox(v3(0.0, 0.54, -0.34), v3(0.34, 0.18, 1.08), 0.07, seat_black);
    b.rbox(v3(0.0, 0.60, -0.78), v3(0.32, 0.12, 0.28), 0.05, accent);

    // Steering column, handlebars & grips
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.56, 0.46), v3(0.0, 0.84, 0.32), 0.045, 0.038, 8, metal);
    b.rbox(v3(0.0, 0.84, 0.30), v3(0.18, 0.07, 0.09), 0.02, seat_black);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.06, 0.84, 0.30), v3(s * 0.34, 0.82, 0.22), 0.022, 0.020, 8, metal);
        b.cyl(v3(s * 0.30, 0.82, 0.23), v3(s * 0.42, 0.81, 0.19), 0.027, 0.027, 8, seat_black);
    }

    // Stern jet-pump nozzle & reverse bucket
    b.cyl(v3(0.0, 0.10, -1.36), v3(0.0, 0.10, -1.56), 0.11, 0.085, 12, metal);
    b.cyl(v3(0.0, 0.10, -1.54), v3(0.0, 0.10, -1.58), 0.065, 0.065, 10, seat_black);

    // Compact bow navigation lights & instrument dash glow
    b.mat(MAT_GLOW);
    b.bx(v3(-0.22, 0.52, 1.05), v3(0.06, 0.04, 0.08), [0.10, 1.0, 0.25]);
    b.bx(v3(0.22, 0.52, 1.05), v3(0.06, 0.04, 0.08), [1.0, 0.08, 0.04]);
    b.bx(v3(0.0, 0.78, 0.38), v3(0.10, 0.04, 0.03), [0.15, 0.85, 1.0]);
    b.finish()
}
