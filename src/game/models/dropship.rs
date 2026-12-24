//! 14: UD-4 style armored VTOL dropship (~15 m, nose +Z, gear on y = 0, rear ramp at -Z).
//! Engine and ramp positions are shared with `game::cinematic` (nacelles at x = +-5.1).

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

pub fn build() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let hull = srgb(0.60, 0.62, 0.56);
    let dark = srgb(0.40, 0.42, 0.39);
    let panel = srgb(0.52, 0.54, 0.49);
    let engine = srgb(0.36, 0.36, 0.37);
    let stripe = srgb(0.82, 0.64, 0.20);
    let soot = srgb(0.14, 0.13, 0.13);
    let glow = [1.0, 0.62, 0.25];

    // Fuselage: one continuous armored loft, open at the rear bay
    b.loft(
        &[
            rz(0.0, 2.85, -4.95, 1.86, 1.42, hull).p(5.0),
            rz(0.0, 2.80, -4.40, 2.02, 1.50, hull).p(5.0),
            rz(0.0, 2.75, -1.00, 2.08, 1.55, hull).p(5.0),
            rz(0.0, 2.72, 2.40, 2.00, 1.48, hull).p(4.6),
            rz(0.0, 2.62, 4.20, 1.70, 1.28, hull).p(4.2),
            rz(0.0, 2.45, 5.60, 1.18, 0.92, hull).p(3.8),
            rz(0.0, 2.28, 6.90, 0.66, 0.56, hull).p(3.4),
            rz(0.0, 2.20, 7.45, 0.34, 0.30, hull).p(3.0),
            rz(0.0, 2.18, 7.60, 0.10, 0.10, hull),
        ],
        32,
        false,
        true,
    );
    // Door frame. The ramp and the cabin are meshes of their own.
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.84, 2.75, -5.00), v3(0.22, 2.80, 0.22), 0.05, dark);
    }
    b.rbox(v3(0.0, 4.18, -5.00), v3(3.80, 0.24, 0.22), 0.05, dark);

    // Dorsal spine: intakes, vents, antenna farm
    b.loft(&[rz(0.0, 4.20, -4.60, 0.90, 0.34, panel).p(4.0), rz(0.0, 4.32, -3.60, 1.10, 0.44, panel).p(4.0), rz(0.0, 4.30, 1.20, 1.00, 0.42, panel).p(4.0), rz(0.0, 4.10, 2.90, 0.70, 0.30, panel).p(4.0)], 18, true, true);
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.55, 4.62, 1.10), v3(0.55, 0.30, 0.90), 0.05, soot);
        for k in 0..5 {
            b.rbox_rot(v3(s * 0.55, 4.74, -2.60 + k as f32 * 0.34), v3(0.62, 0.05, 0.22), Quat::from_rotation_x(0.45), 0.01, soot);
        }
    }
    b.mat(MAT_PAINT);
    b.cyl(v3(0.3, 4.70, -1.8), v3(0.3, 5.60, -2.0), 0.018, 0.010, 6, dark);
    b.cyl(v3(-0.4, 4.70, 0.2), v3(-0.4, 5.30, 0.1), 0.018, 0.010, 6, dark);
    b.blob(v3(0.0, 4.78, -0.7), v3(0.30, 0.20, 0.42), 2.2, Quat::IDENTITY, 14, hull);

    // Flank armor panels, hazard chevrons, grab rails, running lights
    for s in [-1.0f32, 1.0] {
        for (z, w, h) in [(-3.55f32, 1.50f32, 1.55f32), (-1.85, 1.60, 1.75), (1.55, 1.40, 1.60)] {
            b.rbox(v3(s * 2.06, 2.70, z), v3(0.10, h, w), 0.03, panel);
            for (dy, dz) in [(-0.42f32, -0.42f32), (0.42, -0.42), (-0.42, 0.42), (0.42, 0.42)] {
                let p = v3(s * 2.10, 2.70 + dy * h, z + dz * w);
                b.cyl(p, p + v3(s * 0.025, 0.0, 0.0), 0.030, 0.024, 6, dark);
            }
        }
        b.rbox(v3(s * 2.12, 3.38, -2.70), v3(0.02, 0.12, 3.10), 0.004, stripe);
        for k in 0..6 {
            b.bx_rot(v3(s * 2.118, 1.86, -4.10 + k as f32 * 0.26), v3(0.02, 0.24, 0.10), Quat::from_rotation_x(0.6), if k % 2 == 0 { stripe } else { soot });
        }
        b.mat(MAT_PLAIN);
        b.blob(v3(s * 1.98, 3.90, 2.20), v3(0.07, 0.07, 0.12), 2.0, Quat::IDENTITY, 8, if s > 0.0 { srgb(0.95, 0.20, 0.15) } else { srgb(0.20, 0.90, 0.35) });
        b.mat(MAT_PAINT);

        // Anhedral stub wing with folded missile racks
        let wing = |x: f32, y: f32, z0: f32, z1: f32, t: f32| Ring { c: v3(s * x, y, (z0 + z1) * 0.5), u: Vec3::Z * ((z1 - z0) * 0.5), v: Vec3::Y * t, p: 3.0, col: hull };
        b.loft(&[wing(1.80, 3.32, -2.60, 1.60, 0.24), wing(2.90, 3.24, -2.30, 1.20, 0.19), wing(4.40, 3.10, -1.90, 0.75, 0.15)], 18, true, true);
        b.rbox(v3(s * 3.35, 3.02, 1.05), v3(0.9, 0.05, 0.30), 0.015, stripe);

        // VTOL nacelle: intake lip, fan disc, banded casing, exhaust petals
        let c = v3(s * 5.1, 3.0, -0.6);
        let ring = |z: f32, r: f32, col: Rgb| rz(c.x, c.y, c.z + z, r, r, col);
        b.loft(&[ring(2.15, 0.70, soot), ring(2.52, 0.76, engine), ring(2.62, 0.84, engine), ring(2.52, 0.95, engine), ring(1.60, 1.02, hull), ring(0.20, 1.04, hull), ring(-1.40, 0.98, hull), ring(-2.30, 0.84, engine), ring(-2.80, 0.72, engine), ring(-2.80, 0.62, soot), ring(-2.40, 0.52, glow)], 28, false, false);
        b.mat(MAT_GUNMETAL);
        for k in 0..14 {
            let a = k as f32 / 14.0 * std::f32::consts::TAU;
            let dir = v3(a.cos(), a.sin(), 0.0);
            b.quad([c + v3(0.0, 0.0, 2.20) + dir * 0.16, c + v3(0.0, 0.0, 2.12) + dir * 0.74, c + v3(0.0, 0.0, 2.24) + Quat::from_rotation_z(0.36) * dir * 0.74, c + v3(0.0, 0.0, 2.26) + Quat::from_rotation_z(0.36) * dir * 0.16], engine, Vec3::Z);
        }
        b.loft(&[ring(2.10, 0.24, engine), ring(2.36, 0.20, engine), ring(2.52, 0.03, stripe)], 14, false, true);
        b.cyl(c + v3(0.0, 0.0, 2.02), c + v3(0.0, 0.0, 2.06), 0.72, 0.72, 20, soot);
        b.cyl(c - v3(0.0, 0.0, 2.42), c - v3(0.0, 0.0, 2.38), 0.54, 0.54, 20, glow);
        b.mat(MAT_PAINT);
        for z in [-1.0f32, 0.9] {
            b.cyl(c + v3(0.0, 0.0, z), c + v3(0.0, 0.0, z + 0.14), 1.06, 1.06, 28, panel);
        }
        // Ventral thrust nozzle
        let vz = c.z + 0.6;
        b.loft(&[ry(c.x, 2.20, vz, 0.74, 0.74, engine), ry(c.x, 1.98, vz, 0.66, 0.66, engine), ry(c.x, 1.86, vz, 0.60, 0.60, soot), ry(c.x, 1.86, vz, 0.52, 0.52, soot), ry(c.x, 1.98, vz, 0.44, 0.44, glow)], 20, false, true);
        // Rocket pod with tubes
        let p = c + v3(-s * 0.95, -0.92, 0.9);
        b.rbox(p + v3(0.0, 0.42, 0.0), v3(0.14, 0.50, 0.90), 0.03, dark);
        b.loft(&[rz(p.x, p.y, p.z - 1.0, 0.18, 0.18, dark), rz(p.x, p.y, p.z - 0.85, 0.27, 0.27, dark), rz(p.x, p.y, p.z + 1.0, 0.27, 0.27, dark)], 16, true, true);
        b.mat(MAT_PLAIN);
        for k in 0..7 {
            let a = k as f32 / 6.0 * std::f32::consts::TAU;
            let o = if k == 6 { Vec3::ZERO } else { v3(a.cos(), a.sin(), 0.0) * 0.17 };
            b.cyl(p + o + v3(0.0, 0.0, 1.0), p + o + v3(0.0, 0.0, 1.015), 0.058, 0.058, 10, soot);
            b.cyl(p + o + v3(0.0, 0.0, 1.01), p + o + v3(0.0, 0.0, 1.06), 0.036, 0.004, 8, srgb(0.72, 0.20, 0.14));
        }
        b.mat(MAT_PAINT);

        // Canted twin tails with rudder line
        let tail = |t: f32, z0: f32, z1: f32| Ring { c: v3(s * (1.25 + t * 0.62), 4.20 + t * 1.75, (z0 + z1) * 0.5), u: Vec3::Z * ((z1 - z0) * 0.5), v: Vec3::X * (0.11 - 0.05 * t), p: 2.6, col: hull };
        b.loft(&[tail(0.0, -5.30, -2.90), tail(0.5, -5.45, -3.70), tail(1.0, -5.60, -4.45)], 14, true, true);
        b.rbox_rot(v3(s * 1.80, 5.72, -5.02), v3(0.16, 0.26, 1.02), Quat::from_rotation_z(-s * 0.34), 0.02, stripe);

        // Landing gear: oleo struts, drag links, articulated pads, bay doors
        for (x, z) in [(1.60f32, 3.0f32), (1.70, -3.6)] {
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(s * x, 1.65, z), v3(s * x, 0.72, z), 0.130, 0.130, 12, engine);
            b.cyl(v3(s * x, 0.72, z), v3(s * x, 0.14, z), 0.080, 0.080, 12, srgb(0.74, 0.74, 0.75));
            b.cyl(v3(s * x, 0.60, z + 0.10), v3(s * x, 1.45, z + 0.80), 0.050, 0.050, 8, engine);
            b.mat(MAT_PAINT);
            b.loft(&[ry(s * x, 0.18, z, 0.18, 0.24, dark).p(3.0), ry(s * x, 0.10, z, 0.40, 0.54, dark).p(3.0), ry(s * x, 0.0, z, 0.42, 0.56, dark).p(3.0)], 16, true, true);
            b.rbox_rot(v3(s * (x + 0.40), 1.20, z), v3(0.05, 0.70, 1.10), Quat::from_rotation_z(s * 0.35), 0.015, panel);
        }
    }

    // Chin turret: ball mount with a rotary cannon
    b.blob(v3(0.0, 1.48, 5.75), v3(0.42, 0.36, 0.46), 2.4, Quat::IDENTITY, 18, dark);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.34, 6.05), v3(0.0, 1.30, 6.65), 0.17, 0.17, 14, engine);
    for k in 0..6 {
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let o = v3(a.cos(), a.sin(), 0.0) * 0.085;
        b.cyl(v3(0.0, 1.30, 6.60) + o, v3(0.0, 1.24, 8.10) + o, 0.030, 0.030, 8, srgb(0.28, 0.28, 0.30));
    }
    for z in [7.1f32, 7.9] {
        b.cyl(v3(0.0, 1.30 - (z - 6.6) * 0.04, z), v3(0.0, 1.30 - (z - 6.6) * 0.04, z + 0.06), 0.125, 0.125, 14, engine);
    }
    // Belly keel and exhaust-stained underside
    b.mat(MAT_PAINT);
    b.loft(&[rz(0.0, 1.30, -4.70, 1.20, 0.18, dark).p(4.0), rz(0.0, 1.22, -3.20, 1.45, 0.28, dark).p(4.0), rz(0.0, 1.22, 2.60, 1.35, 0.28, dark).p(4.0), rz(0.0, 1.42, 4.40, 0.80, 0.18, dark).p(4.0)], 18, true, true);
    let m = Mark::start();
    b.paint(m, |p, _, c| {
        let streak = smooth(0.50, 0.75, fbm3(v3(p.x * 1.2, p.y * 1.2, p.z * 0.22), 4));
        let low = smooth(2.2, 1.0, p.y) * 0.35;
        if c == glow { c } else { mul_rgb(c, 1.0 - 0.38 * streak - low) }
    });
    b.finish()
}

/// Hinge of the ramp and its length. The mesh lies along -Z from the hinge.
pub const HINGE: Vec3 = Vec3::new(0.0, 1.42, -4.98);
pub const RAMP: f32 = 2.95;
/// Glass and frames over the cockpit. It is not drawn from inside, where it would cover the view.
pub fn canopy() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let dark = srgb(0.40, 0.42, 0.39);
    let glass = srgb(0.20, 0.26, 0.28);
    for (z0, y0, z1, y1, w) in [(3.10f32, 4.22f32, 4.55f32, 3.82f32, 0.74f32), (4.70, 3.76, 6.15, 3.12, 0.58)] {
        b.mat(MAT_GUNMETAL);
        b.loft(&[rz(0.0, y0 - 0.34, z0, w * 0.86, 0.46, glass).p(3.2), rz(0.0, y0 - 0.28, z0 + 0.45, w, 0.60, glass).p(3.2), rz(0.0, y1 - 0.34, z1 - 0.20, w * 0.90, 0.46, glass).p(3.2), rz(0.0, y1 - 0.56, z1 + 0.12, w * 0.62, 0.22, glass).p(3.2)], 18, false, true);
        b.mat(MAT_PAINT);
        for t in [0.02f32, 0.38, 0.74] {
            let z = z0 + (z1 - z0) * t;
            let y = y0 - 0.32 + (y1 - y0) * t;
            b.loft(&[rz(0.0, y, z - 0.035, w * 1.03, 0.60, dark).p(3.2), rz(0.0, y, z + 0.035, w * 1.03, 0.60, dark).p(3.2)], 18, false, false);
        }
        b.rbox_rot(v3(0.0, (y0 + y1) * 0.5 + 0.20, (z0 + z1) * 0.5), v3(0.07, 0.07, z1 - z0), Quat::from_rotation_x((y0 - y1).atan2(z1 - z0)), 0.02, dark);
    }
    b.finish()
}

/// Angles of the ramp around X: down on the ground, and closed against the frame.
const DOWN: f32 = -0.479;
const SHUT: f32 = 1.50;
/// Floor of the cabin and how far back it can be walked on.
pub const FLOOR: f32 = 1.46;
pub const SILL: f32 = -4.90;
/// Wall between the cabin and the cockpit, and half the width of its doorway.
pub const BULKHEAD: f32 = 1.45;
pub const DOORWAY: f32 = 0.48;
/// Benches: distance to the middle of the ship, height, and where each marine sits along them.
pub const BENCH_X: f32 = 1.36;
pub const BENCH_Y: f32 = FLOOR + 0.46;
pub const BENCH_Z: [f32; 5] = [0.70, -0.40, -1.50, -2.60, -3.70];
/// Seats of the pilot, at the left, and of the copilot.
pub const PILOT: Vec3 = Vec3::new(0.62, FLOOR + 0.44, 2.95);

/// Angle of the ramp from 0, closed, to 1, down.
pub fn ramp_angle(open: f32) -> f32 {
    SHUT + (DOWN - SHUT) * open.clamp(0.0, 1.0)
}

/// Height of the ramp, once down, under somebody at `z`.
pub fn ramp_height(z: f32) -> f32 {
    (HINGE.y + 0.07 + (z - HINGE.z) * 0.52).max(0.0)
}

/// Ramp of the bay, with treads on the side that people walk on.
pub fn ramp() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (dark, panel, stripe) = (srgb(0.40, 0.42, 0.39), srgb(0.52, 0.54, 0.49), srgb(0.82, 0.64, 0.20));
    b.rbox(v3(0.0, 0.0, -RAMP * 0.5), v3(3.40, 0.12, RAMP), 0.03, panel);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.60, 0.07, -RAMP * 0.5), v3(0.12, 0.03, RAMP * 0.96), 0.005, stripe);
        b.rbox(v3(s * 0.85, -0.08, -RAMP * 0.5), v3(0.16, 0.08, RAMP * 0.90), 0.02, dark);
    }
    b.mat(MAT_GUNMETAL);
    for k in 0..12 {
        b.rbox(v3(0.0, 0.07, -0.16 - k as f32 * 0.24), v3(2.90, 0.04, 0.07), 0.01, dark);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            b.bx(v3(s * 1.47, 0.075, -0.4 - k as f32 * 0.72), v3(0.05, 0.03, 0.16), [1.0, 0.62, 0.18]);
        }
    }
    b.finish()
}

/// Inside of the ship: cabin with two benches, bulkhead and cockpit. Its walls only have the side that
/// is seen from inside, and the windshield is a hole: the hull outside does not show its back.
pub fn cabin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (wall, trim, deck) = (srgb(0.50, 0.53, 0.52), srgb(0.30, 0.32, 0.33), srgb(0.27, 0.28, 0.29));
    let (seat, strap, stripe) = (srgb(0.40, 0.23, 0.14), srgb(0.62, 0.55, 0.36), srgb(0.82, 0.64, 0.20));
    let (white, amber, cyan) = ([1.0, 0.93, 0.80], [1.0, 0.55, 0.12], [0.25, 0.80, 1.0]);

    // Shell: half section (x, y) from the floor up to the ceiling, along the ship
    let section = |z: f32| -> [Vec3; 6] {
        let t = smooth(3.0, 4.9, z);
        let l = |a: f32, b: f32| a + (b - a) * t;
        [v3(l(1.68, 1.05), l(FLOOR, 1.60), z), v3(l(1.76, 1.18), l(2.05, 1.95), z), v3(l(1.77, 1.20), l(2.75, 2.25), z), v3(l(1.72, 1.16), l(3.35, 2.42), z), v3(l(1.32, 0.90), l(3.95, 2.46), z), v3(l(0.70, 0.40), l(4.08, 2.48), z)]
    };
    let mut z0 = -4.95;
    let ribs = [-4.05, -3.15, -2.05, -0.95, 0.15, 1.05, BULKHEAD, 2.10, 2.80, 3.40, 4.10, 4.90];
    for (n, &z1) in ribs.iter().enumerate() {
        let (a, c) = (section(z0), section(z1));
        let mid = v3(0.0, 2.7, (z0 + z1) * 0.5);
        for s in [-1.0f32, 1.0] {
            let m = v3(s, 1.0, 1.0);
            for k in 0..5 {
                // Past the brow, what is over the sill is window.
                if z0 >= 3.39 && k >= 2 {
                    continue;
                }
                let p = [a[k] * m, a[k + 1] * m, c[k + 1] * m, c[k] * m];
                b.quad(p, mul_rgb(wall, if k == 1 { 0.72 } else { 0.95 }), mid - (p[0] + p[2]) * 0.5);
            }
        }
        if z0 < 3.39 {
            b.quad([a[5], a[5] * v3(-1.0, 1.0, 1.0), c[5] * v3(-1.0, 1.0, 1.0), c[5]], mul_rgb(wall, 0.6), -Vec3::Y);
        }
        b.quad([a[0], a[0] * v3(-1.0, 1.0, 1.0), c[0] * v3(-1.0, 1.0, 1.0), c[0]], deck, Vec3::Y);
        // Ribs
        if n < 9 && n != 6 {
            for s in [-1.0f32, 1.0] {
                let pts: Vec<Vec3> = c.iter().map(|p| *p * v3(s, 1.0, 1.0)).collect();
                b.tube(&pts, 0.055, 0.055, 6, trim);
            }
        }
        z0 = z1;
    }

    // Nose, under the dashboard
    let n = section(4.90);
    b.quad([n[0], n[0] * v3(-1.0, 1.0, 1.0), v3(-1.20, 2.42, 4.90), v3(1.20, 2.42, 4.90)], mul_rgb(wall, 0.5), -Vec3::Z);

    // Deck: tread plates and yellow edges of the aisle
    b.mat(MAT_GUNMETAL);
    for k in 0..18 {
        b.rbox(v3(0.0, FLOOR + 0.008, -4.74 + k as f32 * 0.345), v3(1.50, 0.022, 0.30), 0.006, mul_rgb(deck, if k % 2 == 0 { 1.25 } else { 1.05 }));
    }
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.80, FLOOR + 0.010, -1.75), v3(0.05, 0.016, 6.2), stripe);
    }

    // Benches, backs and harness of each marine
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(s * 1.42, BENCH_Y - 0.10, -1.50), v3(0.50, 0.06, 5.50), 0.02, trim);
        for z in [-4.1f32, -2.05, 0.0, 1.1] {
            b.cyl(v3(s * 1.24, FLOOR, z), v3(s * 1.24, BENCH_Y - 0.10, z), 0.03, 0.03, 6, trim);
        }
        for z in BENCH_Z {
            b.mat(MAT_CLOTH);
            b.rbox(v3(s * 1.40, BENCH_Y - 0.04, z), v3(0.48, 0.09, 0.62), 0.035, seat);
            b.rbox(v3(s * 1.655, BENCH_Y + 0.42, z), v3(0.10, 0.72, 0.58), 0.035, seat);
            b.rbox(v3(s * 1.63, BENCH_Y + 0.95, z), v3(0.13, 0.22, 0.34), 0.04, mul_rgb(seat, 0.8));
            for d in [-0.20f32, 0.20] {
                b.bx(v3(s * 1.595, BENCH_Y + 0.44, z + d), v3(0.02, 0.70, 0.05), strap);
            }
            b.mat(MAT_PLAIN);
            b.bx(v3(s * 1.71, 3.28, z), v3(0.03, 0.10, 0.22), trim);
        }
        // Overhead: bins, grab rail and light strips
        b.mat(MAT_PAINT);
        for k in 0..4 {
            b.rbox(v3(s * 1.30, 3.62, -3.60 + k as f32 * 1.36), v3(0.46, 0.34, 1.20), 0.05, mul_rgb(wall, 0.8));
        }
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.88, 3.46, -4.6), v3(s * 0.88, 3.46, 1.3), 0.022, 0.022, 8, stripe);
        for k in 0..5 {
            b.cyl(v3(s * 0.88, 3.46, -4.5 + k as f32 * 1.4), v3(s * 0.88, 4.02, -4.5 + k as f32 * 1.4), 0.016, 0.016, 5, trim);
        }
        b.mat(MAT_GLOW);
        b.bx(v3(s * 0.52, 4.055, -1.7), v3(0.10, 0.03, 5.6), white);
        b.bx(v3(s * 1.13, FLOOR + 0.03, -1.5), v3(0.02, 0.03, 5.4), [0.9, 0.16, 0.08]);
        b.mat(MAT_PAINT);
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.18, 4.00, -4.9), v3(0.18, 4.00, 1.4), 0.05, 0.05, 8, trim);
    b.cyl(v3(-0.10, 4.02, -4.9), v3(-0.10, 4.02, 1.4), 0.035, 0.035, 8, stripe);
    // Fire extinguisher and medical kit by the ramp
    b.cyl(v3(1.58, 2.30, -4.52), v3(1.58, 2.78, -4.52), 0.09, 0.09, 12, srgb(0.75, 0.10, 0.07));
    b.mat(MAT_PAINT);
    b.rbox(v3(-1.64, 2.62, -4.52), v3(0.16, 0.42, 0.42), 0.03, srgb(0.86, 0.86, 0.82));
    b.bx(v3(-1.555, 2.62, -4.52), v3(0.012, 0.26, 0.08), srgb(0.78, 0.08, 0.06));
    b.bx(v3(-1.555, 2.62, -4.52), v3(0.012, 0.08, 0.26), srgb(0.78, 0.08, 0.06));
    // Switch box of the ramp
    b.rbox(v3(1.67, 2.95, -4.30), v3(0.10, 0.34, 0.26), 0.02, trim);
    b.mat(MAT_GLOW);
    b.bx(v3(1.61, 3.02, -4.30), v3(0.02, 0.07, 0.07), [0.2, 1.0, 0.35]);
    b.bx(v3(1.61, 2.88, -4.30), v3(0.02, 0.07, 0.07), [1.0, 0.18, 0.08]);

    // Bulkhead with the doorway to the cockpit
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * (DOORWAY + 1.78) * 0.5, 2.62, BULKHEAD), v3(1.78 - DOORWAY, 2.32, 0.10), 0.02, mul_rgb(wall, 0.82));
        b.rbox(v3(s * (DOORWAY + 0.04), 2.48, BULKHEAD), v3(0.10, 2.06, 0.18), 0.03, stripe);
        b.mat(MAT_PLAIN);
        b.rbox(v3(s * 1.12, 2.95, BULKHEAD - 0.06), v3(0.62, 0.42, 0.05), 0.02, [0.012, 0.016, 0.02]);
        b.mat(MAT_GLOW);
        for k in 0..5 {
            b.bx(v3(s * (0.98 + 0.05 * hash2(k, 3)), 3.09 - 0.07 * k as f32, BULKHEAD - 0.09), v3(0.16 + 0.24 * hash2(k, 7), 0.018, 0.01), if s > 0.0 { cyan } else { amber });
        }
        b.mat(MAT_PAINT);
    }
    b.rbox(v3(0.0, 3.80, BULKHEAD), v3(2.70, 0.54, 0.10), 0.02, mul_rgb(wall, 0.82));
    b.rbox(v3(0.0, 3.55, BULKHEAD), v3(1.14, 0.10, 0.18), 0.03, stripe);
    b.mat(MAT_GLOW);
    b.bx(v3(0.0, 3.72, BULKHEAD - 0.07), v3(0.70, 0.07, 0.02), [0.2, 1.0, 0.45]);

    // Two seats
    for s in [-1.0f32, 1.0] {
        let p = PILOT * v3(s, 1.0, 1.0);
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(p.x, FLOOR + 0.17, p.z - 0.05), v3(0.36, 0.34, 0.44), 0.04, trim);
        b.mat(MAT_CLOTH);
        b.rbox(v3(p.x, p.y - 0.05, p.z), v3(0.54, 0.14, 0.56), 0.05, mul_rgb(seat, 0.55));
        b.rbox_rot(v3(p.x, p.y + 0.42, p.z - 0.34), v3(0.54, 0.86, 0.13), Quat::from_rotation_x(-0.12), 0.05, mul_rgb(seat, 0.55));
        b.rbox_rot(v3(p.x, p.y + 0.94, p.z - 0.42), v3(0.30, 0.22, 0.12), Quat::from_rotation_x(-0.12), 0.05, mul_rgb(seat, 0.45));
        b.mat(MAT_PAINT);
        for d in [-0.33f32, 0.33] {
            b.rbox(v3(p.x + d, p.y + 0.20, p.z + 0.02), v3(0.07, 0.06, 0.42), 0.02, trim);
        }
        // Stick and throttle
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(p.x, FLOOR + 0.02, p.z + 0.62), v3(p.x, FLOOR + 0.62, p.z + 0.50), 0.028, 0.022, 8, trim);
        b.blob(v3(p.x, FLOOR + 0.68, p.z + 0.49), v3(0.045, 0.085, 0.05), 2.4, Quat::IDENTITY, 10, [0.02; 3]);
    }

    // Dashboard under the windshield: screens, buttons and a hooded top
    b.mat(MAT_PAINT);
    b.rbox_rot(v3(0.0, 2.10, 4.42), v3(2.10, 0.62, 0.10), Quat::from_rotation_x(0.42), 0.03, trim);
    b.rbox(v3(0.0, 2.39, 4.62), v3(2.16, 0.07, 0.62), 0.03, [0.035, 0.037, 0.04]);
    b.rbox(v3(0.0, FLOOR + 0.30, 3.45), v3(0.40, 0.60, 1.60), 0.04, trim);
    let face = |x: f32, y: f32| v3(x, 2.10, 4.42) + Quat::from_rotation_x(0.42) * v3(0.0, y, -0.062);
    let q = Quat::from_rotation_x(0.42);
    for (x, w, col, seed) in [(-0.80f32, 0.38f32, amber, 1), (-0.36, 0.38, cyan, 2), (0.36, 0.38, cyan, 3), (0.80, 0.38, [0.3, 1.0, 0.45], 4)] {
        b.mat(MAT_PLAIN);
        b.bx_rot(face(x, 0.04), v3(w, 0.34, 0.012), q, [0.006, 0.012, 0.016]);
        b.mat(MAT_GLOW);
        for k in 0..6 {
            let long = w * (0.25 + 0.55 * hash2(k, seed));
            b.bx_rot(face(x + (w - 0.05 - long) * 0.5, 0.17 - 0.05 * k as f32) + v3(0.0, 0.0, -0.008), v3(long, 0.013, 0.006), q, mul_rgb(col, 0.8));
        }
    }
    b.mat(MAT_GLOW);
    for k in 0..16 {
        let x = -0.93 + k as f32 * 0.124;
        b.bx_rot(face(x, -0.22) + v3(0.0, 0.0, -0.004), v3(0.045, 0.030, 0.012), q, [amber, cyan, [0.9, 0.15, 0.1], [0.2, 0.9, 0.3]][(hash2(k, 21) * 3.99) as usize]);
        b.bx(v3(-0.12 + (k % 4) as f32 * 0.08, FLOOR + 0.605, 3.0 + (k / 4) as f32 * 0.22), v3(0.035, 0.014, 0.05), [cyan, amber][k as usize % 2]);
    }
    // Overhead panel and the frame of the windshield
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 3.90, 2.60), v3(1.10, 0.16, 1.10), 0.04, trim);
    b.mat(MAT_GLOW);
    for k in 0..24 {
        b.bx(v3(-0.42 + (k % 8) as f32 * 0.12, 3.815, 2.26 + (k / 8) as f32 * 0.30), v3(0.035, 0.014, 0.05), [amber, cyan, [0.2, 0.9, 0.3]][k as usize % 3]);
    }
    b.mat(MAT_PAINT);
    let brow = section(3.40);
    for s in [-1.0f32, 1.0] {
        let m = v3(s, 1.0, 1.0);
        b.tube(&[brow[3] * m, v3(1.17, 2.44, 4.88) * m], 0.055, 0.055, 7, trim);
        b.tube(&[brow[5] * m, v3(0.42, 2.44, 4.92) * m], 0.045, 0.045, 7, trim);
        b.tube(&[brow[2] * m, section(4.90)[2] * m], 0.05, 0.05, 7, trim);
    }
    let bar: Vec<Vec3> = brow[2..].iter().copied().chain(brow[2..].iter().rev().map(|p| *p * v3(-1.0, 1.0, 1.0))).collect();
    b.tube(&bar, 0.06, 0.06, 7, trim);
    b.finish_raw()
}
