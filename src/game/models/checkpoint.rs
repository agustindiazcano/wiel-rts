//! Defenses of WALL STREET: concrete, sandbags, wire, the gate of the checkpoint, its shelters, and
//! what the fight left on the street. The side that faces the enemy is +Z.

use glam::{Quat, Vec3};

use super::lettering::{flag, text};
use super::refinery;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;

/// Length of a run of barriers, sandbags and wall.
pub const BARRIER_LEN: f32 = 3.0;
pub const BAGS: Vec3 = Vec3::new(3.2, 1.35, 1.0);
pub const WALL: Vec3 = Vec3::new(6.0, 4.6, 0.6);
/// Clear width and height of the gate.
pub const GATE: (f32, f32) = (7.8, 5.0);

fn olive(k: f32) -> Rgb {
    mul_rgb(srgb(0.37, 0.37, 0.305), k)
}

/// Concrete road barrier along X. `striped`: red and white, for the lanes of the checkpoint.
pub fn jersey(striped: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let grey = srgb(0.66, 0.65, 0.62);
    let half = BARRIER_LEN * 0.5 - 0.03;
    let profile = [(0.0f32, 0.31f32), (0.08, 0.31), (0.34, 0.17), (0.92, 0.10), (0.97, 0.07)];
    let n = 10;
    let x = |k: usize| -half + 2.0 * half * k as f32 / n as f32;
    let m = b.mark();
    for k in 0..n {
        let col = if !striped {
            mul_rgb(grey, 0.92 + 0.12 * hash2(k as i32, 4))
        } else if k % 2 == 0 {
            srgb(0.66, 0.13, 0.11)
        } else {
            srgb(0.80, 0.79, 0.75)
        };
        // The stripes lean
        let lean = |y: f32| if striped { (y - 0.5) * 0.22 } else { 0.0 };
        let at = |k: usize, y: f32, z: f32| v3((x(k) + lean(y)).clamp(-half, half), y, z);
        for w in profile.windows(2) {
            let ((y0, z0), (y1, z1)) = (w[0], w[1]);
            for s in [-1.0f32, 1.0] {
                b.quad([at(k, y0, s * z0), at(k + 1, y0, s * z0), at(k + 1, y1, s * z1), at(k, y1, s * z1)], col, v3(0.0, 0.2, s));
            }
        }
        b.quad([at(k, 0.97, -0.07), at(k + 1, 0.97, -0.07), at(k + 1, 0.97, 0.07), at(k, 0.97, 0.07)], col, Vec3::Y);
    }
    for s in [-1.0f32, 1.0] {
        for w in profile.windows(2) {
            let ((y0, z0), (y1, z1)) = (w[0], w[1]);
            b.quad([v3(s * half, y0, -z0), v3(s * half, y0, z0), v3(s * half, y1, z1), v3(s * half, y1, -z1)], mul_rgb(grey, 0.7), Vec3::X * s);
        }
    }
    // Damp and tire marks climb from the ground
    b.paint(m, |p, _, c| mul_rgb(c, 0.55 + 0.45 * smooth(0.0, 0.55, p.y + 0.25 * fbm3(p * 4.0, 2))));
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 0.8 - 0.09, 0.96, 0.0), v3(s * 0.8 - 0.07, 1.06, 0.0), v3(s * 0.8 + 0.07, 1.06, 0.0), v3(s * 0.8 + 0.09, 0.96, 0.0)], 0.014, 0.014, 5, [0.08, 0.05, 0.035]);
    }
    b.finish_grounded()
}

fn bag(b: &mut MeshBuilder, c: Vec3, q: Quat, seed: i32) {
    let tone = olive(0.88 + 0.30 * hash2(seed, 5));
    let m = b.mark();
    b.blob(c, v3(0.36, 0.125, 0.22), 2.8, q, 10, tone);
    b.sculpt(m, |p, n| {
        let l = q.inverse() * (p - c);
        let end = smooth(0.24, 0.36, l.x.abs());
        c + q * v3(l.x, l.y * (1.0 - 0.45 * end), l.z) + n * (fbm3(p * 8.0, 2) - 0.5) * 0.05
    });
}

/// Chest-high wall of sandbags, two deep, along X.
pub fn bag_wall() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let mut k = 0;
    for row in 0..6 {
        let deep = if row < 5 { 2 } else { 1 };
        for d in 0..deep {
            for col in 0..5 {
                let j = |s: i32| hash2(k, s) - 0.5;
                let x = (col as f32 - 2.0) * 0.64 + if row % 2 == 0 { 0.13 } else { -0.13 } + j(1) * 0.05;
                let z = if deep == 2 { (d as f32 - 0.5) * (0.46 - row as f32 * 0.02) } else { 0.0 } + j(2) * 0.05;
                let q = Quat::from_euler(glam::EulerRot::YXZ, j(3) * 0.25, j(4) * 0.10, j(5) * 0.12);
                bag(&mut b, v3(x, 0.115 + row as f32 * 0.215, z), q, k);
                k += 1;
            }
        }
    }
    b.finish_grounded()
}

/// Bags fallen in front of the wall.
pub fn loose_bags() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    for k in 0..9 {
        let a = hash2(k, 3) * TAU;
        let r = 0.25 + 1.15 * hash2(k, 8);
        let c = v3(a.cos() * r, 0.11 + if k < 2 { 0.18 } else { 0.0 }, a.sin() * r * 0.7);
        bag(&mut b, c, Quat::from_rotation_y(hash2(k, 9) * TAU) * Quat::from_rotation_z((hash2(k, 12) - 0.5) * 0.4), k + 80);
    }
    b.finish_grounded()
}

/// Four meters of razor wire in crossed coils, along X.
pub fn razor_wire() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let steel = srgb(0.46, 0.45, 0.44);
    let (turns, steps, r) = (11, 12, 0.46f32);
    for s in [-1.0f32, 1.0] {
        let pts: Vec<Vec3> = (0..=turns * steps)
            .map(|k| {
                let t = k as f32 / (turns * steps) as f32;
                let a = s * t * turns as f32 * TAU;
                let k = r * (1.0 + 0.07 * (t * 23.0).sin());
                v3((t - 0.5) * 4.0 + 0.05 * (a * 2.0).cos(), r + a.sin() * k, a.cos() * k)
            })
            .collect();
        b.tube(&pts, 0.007, 0.007, 3, steel);
        for (i, p) in pts.iter().enumerate().step_by(2) {
            let d = Quat::from_euler(glam::EulerRot::XYZ, i as f32, i as f32 * 0.7, 0.8) * v3(0.0, 0.042, 0.0);
            for up in [Vec3::Y, Vec3::NEG_Y] {
                b.tri(*p - d, *p + v3(0.016, 0.0, 0.010), *p + d, steel, up);
            }
        }
    }
    b.finish_raw()
}

/// White square with the red cross. `r` and `up` as in `text`.
fn cross(b: &mut MeshBuilder, c: Vec3, r: Vec3, up: Vec3, size: f32) {
    let n = r.cross(up);
    let mut plate = |w: f32, h: f32, d: f32, col: Rgb| {
        let (r, u, o) = (r * w * 0.5, up * h * 0.5, c + n * d);
        b.quad([o - r - u, o + r - u, o + r + u, o - r + u], col, n);
    };
    let red = srgb(0.68, 0.08, 0.07);
    plate(size, size, 0.0, srgb(0.80, 0.80, 0.77));
    plate(size * 0.74, size * 0.25, 0.012, red);
    plate(size * 0.25, size * 0.74, 0.012, red);
}

/// Green shipping container of the medics.
pub fn med_container() -> MeshData {
    let mut b = refinery::container_shell(false, olive(0.72), olive(0.52));
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        cross(&mut b, v3(0.0, 1.35, s * 1.225), v3(s, 0.0, 0.0), Vec3::Y, 1.35);
    }
    cross(&mut b, v3(0.0, 2.60, 0.0), Vec3::X, Vec3::NEG_Z, 1.7);
    b.finish_grounded()
}

/// Guard post: cabin with windows on a concrete base, stairs at the back and a flag in front.
pub fn guard_tower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (grey, green) = (srgb(0.56, 0.56, 0.52), srgb(0.55, 0.57, 0.46));
    let deck = 3.1f32;
    b.rbox(v3(0.0, deck * 0.5, 0.0), v3(3.0, deck, 3.0), 0.05, grey);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.75, deck * 0.5, 1.51), v3(0.05, deck, 0.03), mul_rgb(grey, 0.6));
    }
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, deck + 0.08, 0.0), v3(3.9, 0.16, 3.9), 0.03, olive(0.7));
    // Cabin: low walls, corner posts, tilted panes and a wide roof
    let y = deck + 0.16;
    for s in 0..4 {
        let q = Quat::from_rotation_y(s as f32 * TAU / 4.0);
        b.bx_rot(q * v3(0.0, y + 0.5, 1.30), v3(2.7, 1.0, 0.09), q, green);
        b.bx_rot(q * v3(0.0, y + 1.02, 1.30), v3(2.8, 0.08, 0.20), q, mul_rgb(green, 0.7));
        b.bx_rot(q * v3(0.0, y + 2.05, 1.32), v3(2.8, 0.22, 0.14), q, green);
        for x in [-1.32f32, -0.44, 0.44, 1.32] {
            b.bx_rot(q * v3(x, y + 1.5, 1.32), v3(0.09, 0.95, 0.09), q, green);
        }
        b.mat(MAT_PLAIN);
        b.bx_rot(q * v3(0.0, y + 1.5, 1.27), v3(2.6, 0.90, 0.02), q, [0.030, 0.042, 0.045]);
        b.mat(MAT_PAINT);
        // Railing of the deck, open where the stairs arrive
        for x in [-1.9f32, -0.95, 0.0, 0.95] {
            b.cyl(q * v3(x, y, 1.9), q * v3(x, y + 1.0, 1.9), 0.022, 0.022, 6, olive(0.5));
        }
        if s != 1 {
            for h in [0.5f32, 1.0] {
                b.bx_rot(q * v3(0.0, y + h, 1.9), v3(3.8, 0.04, 0.04), q, olive(0.5));
            }
        }
    }
    b.rbox(v3(0.0, y + 2.26, 0.0), v3(3.9, 0.16, 3.9), 0.04, mul_rgb(green, 1.15));
    b.rbox(v3(0.0, y + 2.42, 0.0), v3(2.6, 0.18, 2.6), 0.05, mul_rgb(green, 1.05));
    b.rbox(v3(0.0, y + 2.58, 0.0), v3(0.9, 0.18, 0.9), 0.04, olive(0.6));
    // Search light
    b.cyl(v3(1.2, y + 2.34, 1.5), v3(1.2, y + 2.60, 1.5), 0.04, 0.04, 6, olive(0.4));
    b.cyl(v3(1.2, y + 2.76, 1.36), v3(1.2, y + 2.72, 1.72), 0.20, 0.24, 14, olive(0.45));
    b.mat(MAT_PLAIN);
    b.cyl(v3(1.2, y + 2.718, 1.72), v3(1.2, y + 2.716, 1.74), 0.21, 0.21, 14, [0.60, 0.60, 0.54]);
    // Stairs along the right side
    b.mat(MAT_GUNMETAL);
    let iron = [0.07, 0.07, 0.065];
    let (p, q) = (v3(2.35, 0.0, -3.4), v3(2.35, deck + 0.1, 0.6));
    let turn = Quat::from_rotation_arc(Vec3::Z, (q - p).normalize());
    for s in [-0.42f32, 0.42] {
        b.bx_rot((p + q) * 0.5 + Vec3::X * s, v3(0.05, 0.20, (q - p).length()), turn, iron);
        b.bx_rot((p + q) * 0.5 + v3(s, 0.95, 0.0), v3(0.04, 0.04, (q - p).length()), turn, iron);
        for k in 0..5 {
            let c = p.lerp(q, (k as f32 + 0.5) / 5.0) + Vec3::X * s;
            b.bx(c + Vec3::Y * 0.5, v3(0.035, 0.95, 0.035), iron);
        }
    }
    for k in 0..14 {
        b.bx(p.lerp(q, (k as f32 + 0.5) / 14.0), v3(0.84, 0.035, 0.24), iron);
    }
    b.bx(v3(2.35, deck + 0.10, 1.25), v3(0.9, 0.05, 1.3), iron);
    b.mat(MAT_CLOTH);
    flag(&mut b, v3(-1.25, deck - 0.1, 1.62), Vec3::X, Vec3::Y, 2.5, 1.45);
    b.finish_grounded()
}

/// Ring segment on a wall that faces +Z.
fn arc(b: &mut MeshBuilder, c: Vec3, r: [f32; 2], from: f32, to: f32, n: usize, col: Rgb) {
    let at = |k: usize, r: f32| {
        let a = from + (to - from) * k as f32 / n as f32;
        c + v3(a.cos() * r, a.sin() * r, 0.0)
    };
    for k in 0..n {
        b.quad([at(k, r[0]), at(k + 1, r[0]), at(k + 1, r[1]), at(k, r[1])], col, Vec3::Z);
    }
}

/// Tall concrete panel with the army tape. `marked`: the one that says which checkpoint this is.
pub fn gate_wall(marked: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let grey = srgb(0.52, 0.54, 0.55);
    let Vec3 { x: w, y: h, z: d } = WALL;
    for k in 0..3 {
        let x = (k as f32 - 1.0) * 2.0;
        b.rbox(v3(x, h * 0.5, 0.0), v3(1.97, h, 0.42), 0.05, mul_rgb(grey, 0.94 + 0.06 * k as f32));
        b.rbox(v3(x, 0.2, 0.0), v3(1.97, 0.4, d + 0.5), 0.05, mul_rgb(grey, 0.85));
        for s in [-1.0f32, 1.0] {
            let c = v3(x, h - 0.8, s * 0.213);
            for i in 0..12 {
                let p = |i: i32| c + v3((i as f32 * TAU / 12.0).cos() * 0.13, (i as f32 * TAU / 12.0).sin() * 0.13, 0.0);
                b.tri(c, p(i), p(i + 1), [0.018; 3], Vec3::Z * s);
            }
            // Water stains under the holes
            b.quad([v3(x - 0.05, h - 2.6, s * 0.214), v3(x + 0.03, h - 2.6, s * 0.214), v3(x + 0.11, h - 0.93, s * 0.214), v3(x - 0.10, h - 0.93, s * 0.214)], mul_rgb(grey, 0.55), Vec3::Z * s);
        }
    }
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        let z = s * 0.216;
        b.quad([v3(-w * 0.5, 1.15, z), v3(w * 0.5, 1.15, z), v3(w * 0.5, 1.43, z), v3(-w * 0.5, 1.43, z)], [0.02; 3], Vec3::Z * s);
        for y in [1.15f32, 1.40] {
            b.quad([v3(-w * 0.5, y, z * 1.02), v3(w * 0.5, y, z * 1.02), v3(w * 0.5, y + 0.03, z * 1.02), v3(-w * 0.5, y + 0.03, z * 1.02)], srgb(0.80, 0.68, 0.18), Vec3::Z * s);
        }
        for k in 0..3 {
            text(&mut b, "US ARMY", v3((k as f32 - 1.0) * 2.0, 1.225, z * 1.03), v3(s, 0.0, 0.0), Vec3::Y, 0.14, srgb(0.85, 0.83, 0.75));
        }
    }
    if marked {
        let pale = srgb(0.74, 0.75, 0.74);
        text(&mut b, "CP 01", v3(0.55, 3.25, 0.222), Vec3::X, Vec3::Y, 0.52, pale);
        // Biohazard
        let c = v3(-1.95, 2.72, 0.222);
        arc(&mut b, c, [0.17, 0.24], 0.0, TAU, 24, pale);
        for k in 0..3 {
            let a = TAU * (0.25 + k as f32 / 3.0);
            let o = c + v3(a.cos(), a.sin(), 0.0) * 0.33;
            arc(&mut b, o, [0.25, 0.36], a - 2.45, a + 2.45, 20, pale);
        }
        text(&mut b, "BIOHAZARD", v3(-1.95, 1.90, 0.222), Vec3::X, Vec3::Y, 0.17, pale);
        // Sign
        b.mat(MAT_PLAIN);
        b.bx(v3(0.55, 2.30, 0.24), v3(1.45, 1.15, 0.03), srgb(0.82, 0.81, 0.77));
        b.bx(v3(0.55, 2.72, 0.245), v3(1.35, 0.24, 0.03), srgb(0.70, 0.12, 0.10));
        text(&mut b, "CAUTION", v3(0.55, 2.65, 0.275), Vec3::X, Vec3::Y, 0.15, srgb(0.85, 0.84, 0.80));
        for (k, s) in ["RESTRICTED AREA", "LETHAL FORCE", "AUTHORIZED", "KEEP HANDS UP"].into_iter().enumerate() {
            text(&mut b, s, v3(0.55, 2.42 - k as f32 * 0.17, 0.270), Vec3::X, Vec3::Y, 0.095, [0.03; 3]);
        }
    }
    b.finish_grounded()
}

/// Pillars and beam of the gate, with a lamp over the road.
pub fn gate_portal() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let grey = srgb(0.46, 0.47, 0.48);
    let (w, h) = GATE;
    for s in [-1.0f32, 1.0] {
        let x = s * (w * 0.5 + 0.55);
        b.rbox(v3(x, h * 0.5 + 0.9, 0.0), v3(1.1, h + 1.8, 1.2), 0.06, grey);
        b.rbox(v3(x, 0.25, 0.0), v3(1.4, 0.5, 1.5), 0.05, mul_rgb(grey, 0.85));
        // Hazard stripes on the inner corner
        b.mat(MAT_PAINT);
        for k in 0..8 {
            let c = if k % 2 == 0 { srgb(0.80, 0.62, 0.10) } else { [0.02; 3] };
            b.bx(v3(x - s * 0.555, 0.75 + k as f32 * 0.25, 0.0), v3(0.03, 0.25, 1.0), c);
        }
        b.mat(MAT_CONCRETE);
    }
    b.rbox(v3(0.0, h + 0.80, 0.0), v3(w + 1.2, 1.6, 0.9), 0.06, mul_rgb(grey, 0.92));
    b.mat(MAT_PLAIN);
    text(&mut b, "CHECKPOINT 01", v3(0.0, h + 0.60, 0.462), Vec3::X, Vec3::Y, 0.56, srgb(0.74, 0.75, 0.74));
    text(&mut b, "EVACUATION", v3(0.0, h + 0.60, -0.462), Vec3::NEG_X, Vec3::Y, 0.56, srgb(0.74, 0.75, 0.74));
    b.mat(MAT_GUNMETAL);
    for x in [-2.4f32, 2.4] {
        b.bx(v3(x, h + 1.7, 0.75), v3(0.08, 0.08, 0.7), [0.05; 3]);
        b.rbox(v3(x, h + 1.72, 1.1), v3(0.60, 0.34, 0.20), 0.03, [0.05; 3]);
        b.mat(MAT_GLOW);
        b.bx(v3(x, h + 1.72, 1.205), v3(0.52, 0.26, 0.02), [0.85, 0.80, 0.62]);
        b.mat(MAT_GUNMETAL);
    }
    b.finish_grounded()
}

/// Communications shelter on wheels with its satellite dish.
pub fn comm_shelter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let green = olive(1.05);
    b.rbox(v3(0.0, 1.95, 0.0), v3(2.35, 2.10, 5.0), 0.07, green);
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 0.80, 0.0), v3(2.0, 0.18, 5.1), olive(0.45));
    for s in [-1.0f32, 1.0] {
        for z in [-1.0f32, 0.15] {
            b.mat(MAT_PLAIN);
            b.cyl(v3(s * 0.85, 0.45, z), v3(s * 1.17, 0.45, z), 0.45, 0.45, 18, [0.02; 3]);
            b.mat(MAT_PAINT);
            b.cyl(v3(s * 1.15, 0.45, z), v3(s * 1.19, 0.45, z), 0.24, 0.22, 12, olive(0.6));
        }
        // Outriggers and ribs
        for z in [-2.3f32, 2.3] {
            b.cyl(v3(s * 1.05, 0.05, z), v3(s * 1.05, 0.85, z), 0.045, 0.045, 8, olive(0.5));
            b.cyl(v3(s * 1.05, 0.0, z), v3(s * 1.05, 0.06, z), 0.18, 0.16, 10, olive(0.5));
        }
        for k in 0..5 {
            b.bx(v3(s * 1.185, 1.95, -2.2 + k as f32 * 1.1), v3(0.03, 1.95, 0.07), olive(0.8));
        }
        // Air conditioner grilles
        b.bx(v3(s * 1.19, 2.35, 1.2), v3(0.10, 0.70, 0.85), olive(0.7));
        for k in 0..7 {
            b.bx(v3(s * 1.245, 2.08 + k as f32 * 0.09, 1.2), v3(0.02, 0.035, 0.75), [0.02; 3]);
        }
    }
    // Rear door, steps, power box and cables; tow bar in front
    b.rbox(v3(0.35, 1.85, -2.53), v3(0.95, 1.75, 0.06), 0.02, olive(0.85));
    b.bx(v3(0.0, 1.85, -2.58), v3(0.08, 0.16, 0.05), [0.03; 3]);
    b.bx(v3(0.35, 0.50, -2.85), v3(0.9, 0.05, 0.4), olive(0.45));
    b.bx(v3(-0.75, 1.55, -2.58), v3(0.55, 0.75, 0.16), olive(0.6));
    b.tube(&[v3(-0.75, 1.2, -2.62), v3(-0.8, 0.4, -2.8), v3(-1.1, 0.05, -3.2), v3(-2.0, 0.05, -3.5)], 0.035, 0.035, 6, [0.015; 3]);
    for s in [-1.0f32, 1.0] {
        let (p, q) = (v3(s * 0.7, 0.75, 2.5), v3(0.0, 0.62, 3.6));
        b.bx_rot((p + q) * 0.5, v3(0.09, 0.09, (q - p).length()), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), olive(0.45));
    }
    for s in [-1.0f32, 1.0] {
        text(&mut b, "SIGNAL 7", v3(s * 1.225, 1.35, -1.0), v3(0.0, 0.0, -s), Vec3::Y, 0.22, srgb(0.74, 0.73, 0.65));
    }
    // Dish
    let c = v3(0.0, 4.35, -1.1);
    let q = Quat::from_rotation_y(0.55) * Quat::from_rotation_x(-0.75);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 3.0, -1.1), v3(0.0, 3.35, -1.1), 0.42, 0.34, 16, olive(0.5));
    b.cyl(v3(0.0, 3.3, -1.1), c - q * v3(0.0, 0.0, 0.25), 0.11, 0.09, 10, olive(0.5));
    b.mat(MAT_PAINT);
    let bowl = srgb(0.68, 0.69, 0.66);
    for side in [0.0f32, -0.05] {
        let ring = |r: f32| -> Vec<Vec3> { (0..28).map(|k| c + q * v3((k as f32 * TAU / 28.0).cos() * r, (k as f32 * TAU / 28.0).sin() * r, r * r * 0.32 + side)).collect() };
        let col = if side == 0.0 { bowl } else { mul_rgb(bowl, 0.55) };
        for w in [0.02f32, 0.35, 0.7, 1.0, 1.25].windows(2) {
            let (p, o) = (ring(w[0]), ring(w[1]));
            for k in 0..28 {
                let j = (k + 1) % 28;
                b.quad([p[k], p[j], o[j], o[k]], col, q * Vec3::Z * if side == 0.0 { 1.0 } else { -1.0 });
            }
        }
    }
    for k in 0..3 {
        let a = k as f32 * TAU / 3.0 + 0.5;
        b.cyl(c + q * v3(a.cos() * 1.15, a.sin() * 1.15, 0.42), c + q * v3(0.0, 0.0, 1.15), 0.018, 0.018, 5, olive(0.5));
    }
    b.cyl(c + q * v3(0.0, 0.0, 1.02), c + q * v3(0.0, 0.0, 1.28), 0.10, 0.06, 10, [0.05; 3]);
    b.cyl(v3(0.8, 3.0, 2.0), v3(0.85, 6.2, 2.1), 0.022, 0.008, 5, [0.04; 3]);
    b.finish_grounded()
}

/// Five public telephones on a wall.
pub fn payphones() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let steel = [0.20, 0.21, 0.22];
    b.bx(v3(0.0, 1.25, -0.02), v3(4.2, 1.7, 0.06), [0.07, 0.075, 0.08]);
    for k in 0..5 {
        let x = -1.64 + k as f32 * 0.82;
        for s in [-1.0f32, 1.0] {
            b.bx(v3(x + s * 0.36, 1.40, 0.22), v3(0.04, 1.15, 0.46), steel);
        }
        b.bx(v3(x, 1.98, 0.22), v3(0.76, 0.05, 0.46), steel);
        b.bx(v3(x, 2.10, 0.24), v3(0.70, 0.19, 0.06), srgb(0.20, 0.33, 0.58));
        text(&mut b, "PHONE", v3(x, 2.055, 0.272), Vec3::X, Vec3::Y, 0.10, [0.65; 3]);
        b.rbox(v3(x, 1.42, 0.12), v3(0.34, 0.62, 0.20), 0.03, [0.028, 0.028, 0.03]);
        b.bx(v3(x + 0.06, 1.42, 0.225), v3(0.16, 0.20, 0.015), steel);
        for i in 0..12 {
            b.bx(v3(x + 0.01 + (i % 3) as f32 * 0.05, 1.36 + (i / 3) as f32 * 0.045, 0.236), v3(0.032, 0.028, 0.012), [0.5; 3]);
        }
        // Handset: on its hook, or hanging
        let fallen = k == 1 || k == 4;
        let y = if fallen { 0.72 } else { 1.45 };
        b.rbox(v3(x - 0.11, y, 0.26), v3(0.055, 0.24, 0.06), 0.02, [0.015; 3]);
        b.tube(&[v3(x - 0.11, 1.16, 0.22), v3(x - 0.13, if fallen { 0.95 } else { 0.90 }, 0.28), v3(x - 0.11, y - 0.12, 0.26)], 0.012, 0.012, 5, steel);
    }
    b.finish_raw()
}

/// Crates, pallets and open ammunition boxes.
pub fn ammo_stack() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.58, 0.49, 0.34);
    for k in 0..7 {
        b.bx(v3(-1.05 + k as f32 * 0.35, 0.13, 0.0), v3(0.24, 0.03, 1.5), mul_rgb(wood, 0.8 + 0.3 * hash2(k, 1)));
    }
    for z in [-0.65f32, 0.0, 0.65] {
        b.bx(v3(0.0, 0.06, z), v3(2.4, 0.10, 0.10), mul_rgb(wood, 0.7));
    }
    let crate_at = |b: &mut MeshBuilder, c: Vec3, s: Vec3, yaw: f32, col: Rgb| {
        let q = Quat::from_rotation_y(yaw);
        b.mat(MAT_WOOD);
        b.bx_rot(c, s, q, col);
        for x in [-0.38f32, 0.38] {
            for (o, z) in [(v3(x * s.x, 0.0, s.z * 0.5 + 0.012), v3(0.08, s.y, 0.025)), (v3(x * s.x, 0.0, -s.z * 0.5 - 0.012), v3(0.08, s.y, 0.025)), (v3(x * s.x, s.y * 0.5 + 0.012, 0.0), v3(0.08, 0.025, s.z))] {
                b.bx_rot(c + q * o, z, q, mul_rgb(col, 0.75));
            }
        }
        b.mat(MAT_GUNMETAL);
        for e in [-1.0f32, 1.0] {
            b.bx_rot(c + q * v3(e * (s.x * 0.5 + 0.02), 0.0, 0.0), v3(0.03, 0.05, 0.22), q, [0.05; 3]);
        }
    };
    let green = srgb(0.38, 0.40, 0.27);
    for (c, s, yaw, col) in [
        (v3(-0.62, 0.37, -0.30), v3(1.05, 0.42, 0.62), 0.04, wood),
        (v3(-0.58, 0.37, 0.42), v3(1.05, 0.42, 0.62), -0.06, wood),
        (v3(0.62, 0.37, -0.28), v3(1.15, 0.42, 0.62), 0.05, green),
        (v3(-0.60, 0.80, -0.25), v3(1.05, 0.42, 0.62), 0.16, mul_rgb(wood, 1.1)),
        (v3(0.55, 0.74, -0.30), v3(0.95, 0.32, 0.50), -0.20, green),
        (v3(-0.45, 1.20, -0.20), v3(0.95, 0.36, 0.55), -0.12, green),
    ] {
        crate_at(&mut b, c, s, yaw, col);
    }
    // Open box with belts
    b.mat(MAT_WOOD);
    let o = v3(0.62, 0.16, 0.42);
    b.bx(o + v3(0.0, 0.02, 0.0), v3(1.05, 0.04, 0.60), wood);
    for (c, s) in [(v3(0.0, 0.17, 0.29), v3(1.05, 0.34, 0.03)), (v3(0.0, 0.17, -0.29), v3(1.05, 0.34, 0.03)), (v3(0.51, 0.17, 0.0), v3(0.03, 0.34, 0.60)), (v3(-0.51, 0.17, 0.0), v3(0.03, 0.34, 0.60))] {
        b.bx(o + c, s, wood);
    }
    b.bx_rot(o + v3(0.1, 0.20, 0.55), v3(1.05, 0.03, 0.60), Quat::from_rotation_x(1.15), mul_rgb(wood, 0.85));
    b.mat(MAT_GUNMETAL);
    for i in 0..15 {
        for j in 0..2 {
            let p = o + v3(-0.44 + i as f32 * 0.062, 0.27, -0.13 + j as f32 * 0.26);
            b.cyl(p - Vec3::Z * 0.09, p + Vec3::Z * 0.05, 0.018, 0.018, 6, srgb(0.72, 0.56, 0.24));
            b.cyl(p + Vec3::Z * 0.05, p + Vec3::Z * 0.10, 0.013, 0.003, 6, srgb(0.55, 0.32, 0.18));
        }
    }
    // Steel cans
    b.mat(MAT_PAINT);
    for (k, (x, z)) in [(1.35f32, -0.5f32), (1.42, -0.1), (-1.40, 0.3), (-1.36, 0.62), (1.05, 0.98)].into_iter().enumerate() {
        b.rbox(v3(x, 0.14, z), v3(0.17, 0.26, 0.31), 0.02, olive(0.65 + 0.1 * (k % 3) as f32));
        b.bx(v3(x, 0.285, z), v3(0.03, 0.02, 0.18), [0.03; 3]);
    }
    b.finish_grounded()
}

/// Heavy machine gun on a tripod, over a platform of bags so that it clears the wall.
pub fn tripod_gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    for k in 0..12 {
        let (r, c) = (k / 6, k % 6);
        bag(&mut b, v3((c % 3) as f32 * 0.55 - 0.55, 0.12 + r as f32 * 0.21, (c / 3) as f32 * 0.42 - 0.2), Quat::from_rotation_y((hash2(k, 6) - 0.5) * 0.3), k + 200);
    }
    b.mat(MAT_GUNMETAL);
    let dark = [0.028, 0.028, 0.03];
    let head = v3(0.0, 1.28, 0.05);
    for p in [v3(-0.55, 0.46, -0.45), v3(0.55, 0.46, -0.45), v3(0.0, 0.46, 0.55)] {
        b.cyl(head, p, 0.032, 0.026, 8, olive(0.4));
        b.blob(p, v3(0.07, 0.03, 0.07), 2.0, Quat::IDENTITY, 8, dark);
    }
    b.cyl(head - Vec3::Y * 0.05, head + Vec3::Y * 0.12, 0.055, 0.045, 10, dark);
    // Receiver, cooling jacket, barrel, spade grips and sights
    b.rbox(head + v3(0.0, 0.22, -0.10), v3(0.12, 0.17, 0.72), 0.02, dark);
    b.rbox(head + v3(0.0, 0.32, -0.06), v3(0.09, 0.05, 0.50), 0.015, dark);
    b.cyl(head + v3(0.0, 0.23, 0.26), head + v3(0.0, 0.23, 0.62), 0.044, 0.044, 12, dark);
    for k in 0..5 {
        b.cyl(head + v3(0.0, 0.23, 0.31 + k as f32 * 0.065), head + v3(0.0, 0.23, 0.33 + k as f32 * 0.065), 0.050, 0.050, 12, [0.012; 3]);
    }
    b.cyl(head + v3(0.0, 0.23, 0.62), head + v3(0.0, 0.23, 1.30), 0.024, 0.019, 10, dark);
    b.cyl(head + v3(0.0, 0.23, 1.26), head + v3(0.0, 0.23, 1.36), 0.030, 0.034, 10, dark);
    for s in [-1.0f32, 1.0] {
        b.cyl(head + v3(s * 0.09, 0.14, -0.55), head + v3(s * 0.09, 0.32, -0.55), 0.02, 0.02, 8, [0.05, 0.035, 0.025]);
    }
    b.bx(head + v3(0.0, 0.23, -0.52), v3(0.22, 0.04, 0.10), dark);
    b.bx(head + v3(0.0, 0.39, -0.26), v3(0.05, 0.10, 0.015), dark);
    // Ammunition can and its belt
    b.mat(MAT_PAINT);
    b.rbox(head + v3(0.25, 0.10, 0.0), v3(0.17, 0.24, 0.31), 0.02, olive(0.75));
    b.mat(MAT_GUNMETAL);
    for k in 0..7 {
        let t = k as f32 / 6.0;
        let p = head + v3(0.24 - 0.18 * t, 0.23 + 0.05 * (t * 3.1).sin(), 0.0);
        b.cyl(p - Vec3::Z * 0.06, p + Vec3::Z * 0.07, 0.013, 0.006, 6, srgb(0.72, 0.56, 0.24));
    }
    b.finish_grounded()
}

/// One of the dead, face down or up, with the stain under it.
fn body(b: &mut MeshBuilder, at: Vec3, yaw: f32, seed: i32) {
    let h = |k: i32| hash2(seed, k);
    let q = Quat::from_rotation_y(yaw);
    let p = |x: f32, y: f32, z: f32| at + q * v3(x, y, z);
    let cloth = [srgb(0.20, 0.23, 0.31), srgb(0.36, 0.33, 0.29), srgb(0.17, 0.16, 0.17), srgb(0.40, 0.20, 0.16), srgb(0.28, 0.32, 0.27), srgb(0.46, 0.44, 0.40)];
    let (shirt, pants) = (cloth[(h(1) * 5.99) as usize], cloth[(h(2) * 2.99) as usize]);
    let (skin, hair) = (srgb(0.47, 0.44, 0.39), mul_rgb(srgb(0.24, 0.18, 0.14), 0.4 + h(3)));
    b.mat(MAT_PLAIN);
    let stain = |k: i32| {
        let a = (k % 11) as f32 * TAU / 11.0;
        let r = 0.45 + 0.65 * hash2(seed * 3 + k % 11, 7);
        p(a.cos() * r * 0.8, 0.022, 0.25 + a.sin() * r)
    };
    for k in 0..11 {
        b.tri(p(0.0, 0.024, 0.25), stain(k), stain(k + 1), [0.050, 0.004, 0.004], Vec3::Y);
    }
    b.mat(MAT_CLOTH);
    let twist = (h(4) - 0.5) * 0.5;
    b.tube_c(&[(p(0.0, 0.13, -0.12), 0.155, pants), (p(twist * 0.1, 0.15, 0.08), 0.165, shirt), (p(twist * 0.2, 0.16, 0.34), 0.185, shirt), (p(twist * 0.3, 0.14, 0.54), 0.10, shirt)], 10, true);
    for s in [-1.0f32, 1.0] {
        // Legs bent at random
        let (k, f) = ((h(5 + s as i32) - 0.35) * 0.45, (h(8 + s as i32) - 0.5) * 0.5);
        let knee = p(s * (0.14 + k.abs() * 0.4), 0.12 + k.max(0.0) * 0.35, -0.55);
        let foot = p(s * (0.16 + f * 0.5), 0.08, -0.98 + k.abs() * 0.3);
        b.tube(&[p(s * 0.09, 0.13, -0.10), knee, foot], 0.098, 0.062, 8, pants);
        b.mat(MAT_PLAIN);
        b.blob(foot + q * v3(s * 0.05, 0.0, -0.06), v3(0.055, 0.06, 0.13), 2.4, q * Quat::from_rotation_y(s * 0.7), 8, [0.018; 3]);
        b.mat(MAT_CLOTH);
        // Arms thrown out or under the head
        let (a, w) = (h(11 + s as i32), h(14 + s as i32));
        let shoulder = p(s * 0.19 + twist * 0.25, 0.15, 0.46);
        let elbow = p(s * (0.34 + 0.12 * a), 0.09, 0.34 + 0.42 * a);
        let hand = p(s * (0.36 + 0.30 * w), 0.05, 0.42 + 0.62 * a * w + 0.1);
        b.tube(&[shoulder, elbow, shoulder.lerp(hand, 0.9)], 0.062, 0.042, 7, shirt);
        b.mat(MAT_SKIN);
        b.blob(hand, v3(0.05, 0.028, 0.075), 2.0, q * Quat::from_rotation_y(a * 2.0), 7, skin);
        b.mat(MAT_CLOTH);
    }
    b.mat(MAT_SKIN);
    let head = p(twist * 0.45, 0.115, 0.74);
    b.cyl(p(twist * 0.32, 0.13, 0.54), head, 0.055, 0.055, 8, skin);
    b.blob(head, v3(0.085, 0.10, 0.115), 2.2, q, 10, skin);
    b.mat(MAT_CLOTH);
    b.blob(head + v3(0.0, 0.022, 0.0) + q * v3(0.0, 0.0, 0.028), v3(0.094, 0.098, 0.105), 2.2, q, 10, hair);
}

/// Bodies on the street. Two arrangements.
pub fn fallen(kind: i32) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let n = if kind == 0 { 4 } else { 3 };
    for k in 0..n {
        let s = k + kind * 17 + 3;
        let (a, r) = (k as f32 * TAU / n as f32 + hash2(s, 90), 0.75 + 0.75 * hash2(s, 91));
        let up = if kind == 1 && k == 2 { 0.20 } else { 0.0 };
        body(&mut b, v3(a.cos() * r, up, a.sin() * r), hash2(s, 92) * TAU, s);
    }
    b.finish_grounded()
}

pub fn hydrant() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (red, cap) = (srgb(0.62, 0.15, 0.11), srgb(0.70, 0.68, 0.60));
    let r = |y: f32, r: f32, c: Rgb| ry(0.0, y, 0.0, r, r, c);
    b.loft(&[r(0.0, 0.19, red), r(0.06, 0.19, red), r(0.07, 0.13, red), r(0.55, 0.125, red), r(0.57, 0.17, red), r(0.62, 0.17, red), r(0.63, 0.14, cap), r(0.74, 0.11, cap), r(0.80, 0.05, cap), r(0.86, 0.045, cap)], 16, true, true);
    b.cyl(v3(-0.23, 0.42, 0.0), v3(0.23, 0.42, 0.0), 0.062, 0.062, 10, red);
    b.cyl(v3(0.0, 0.40, 0.0), v3(0.0, 0.40, 0.24), 0.085, 0.085, 12, red);
    for (p, q, k) in [(v3(-0.23, 0.42, 0.0), v3(-0.27, 0.42, 0.0), 0.075f32), (v3(0.23, 0.42, 0.0), v3(0.27, 0.42, 0.0), 0.075), (v3(0.0, 0.40, 0.24), v3(0.0, 0.40, 0.29), 0.10)] {
        b.cyl(p, q, k, k, 6, cap);
    }
    b.finish_grounded()
}

/// Three newspaper boxes in a row.
pub fn news_boxes() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for (k, (col, name)) in [(srgb(0.16, 0.30, 0.55), "TIMES"), (srgb(0.66, 0.15, 0.12), "POST"), (srgb(0.80, 0.62, 0.14), "FREE")].into_iter().enumerate() {
        let x = (k as f32 - 1.0) * 0.62;
        let c = v3(x, 0.0, 0.0);
        for (sx, sz) in [(-0.2f32, -0.17f32), (0.2, -0.17), (-0.2, 0.17), (0.2, 0.17)] {
            b.bx(c + v3(sx, 0.18, sz), v3(0.04, 0.36, 0.04), [0.03; 3]);
        }
        b.rbox(c + v3(0.0, 0.78, 0.0), v3(0.52, 0.86, 0.44), 0.035, col);
        b.mat(MAT_PLAIN);
        b.bx(c + v3(0.0, 0.92, 0.222), v3(0.40, 0.36, 0.01), [0.03, 0.035, 0.04]);
        b.bx(c + v3(0.0, 0.90, 0.226), v3(0.34, 0.26, 0.01), [0.38, 0.37, 0.33]);
        b.mat(MAT_PAINT);
        text(&mut b, name, c + v3(0.0, 0.52, 0.232), Vec3::X, Vec3::Y, 0.11, [0.68, 0.67, 0.62]);
        b.rbox(c + v3(0.12, 1.26, 0.05), v3(0.16, 0.13, 0.22), 0.02, [0.06; 3]);
    }
    b.finish_grounded()
}
