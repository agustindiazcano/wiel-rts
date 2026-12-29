//! CHIMERA OUTBREAK: the barn with its insides, the silo, the distant versions of the houses, and the panes of
//! glass of the windows, whole and broken.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::kits::MAT_GLASS;

/// Half size of the barn and height of its side walls. Its ridge runs along Z and both gables have a doorway.
pub const HALF: Vec3 = Vec3::new(6.5, 4.2, 8.0);
const RIDGE: f32 = 4.6;
const DOOR: (f32, f32) = (2.3, 3.5);
const THICK: f32 = 0.24;
/// Windows of both side walls: middle along Z, sill, width and height.
pub const WINDOWS: [(f32, f32, f32, f32); 3] = [(-5.0, 1.25, 1.4, 1.3), (0.0, 1.25, 1.4, 1.3), (5.0, 1.25, 1.4, 1.3)];
/// Bales and partitions, as low and high corners.
const INSIDE: [(Vec3, Vec3); 8] = [
    (Vec3::new(-6.2, 0.0, -2.60), Vec3::new(-2.9, 1.35, -2.45)),
    (Vec3::new(-6.2, 0.0, 2.45), Vec3::new(-2.9, 1.35, 2.60)),
    (Vec3::new(2.9, 0.0, -2.60), Vec3::new(6.2, 1.35, -2.45)),
    (Vec3::new(2.9, 0.0, 2.45), Vec3::new(6.2, 1.35, 2.60)),
    (Vec3::new(3.7, 0.0, 5.9), Vec3::new(6.1, 1.70, 7.6)),
    (Vec3::new(-6.1, 0.0, 6.2), Vec3::new(-4.2, 0.85, 7.6)),
    (Vec3::new(4.9, 0.0, -7.5), Vec3::new(6.1, 0.95, -5.9)),
    (Vec3::new(-6.1, 0.0, -7.7), Vec3::new(-3.0, 0.90, -6.8)),
];

/// Walls of the barn around its doors and windows, without the gables.
fn walls() -> Vec<(Vec3, Vec3)> {
    let (h, (dw, dh)) = (HALF, DOOR);
    let mut out = Vec::with_capacity(30);
    for s in [-1.0f32, 1.0] {
        let mut put = |a: Vec3, b: Vec3| out.push((a.min(b), a.max(b)));
        let (z0, z1) = (s * h.z, s * (h.z - THICK));
        put(v3(-h.x, 0.0, z0), v3(-dw, h.y, z1));
        put(v3(dw, 0.0, z0), v3(h.x, h.y, z1));
        put(v3(-dw, dh, z0), v3(dw, h.y, z1));
        let (x0, x1) = (s * h.x, s * (h.x - THICK));
        let mut z = -h.z + THICK;
        for (mid, sill, w, tall) in WINDOWS {
            put(v3(x0, 0.0, z), v3(x1, h.y, mid - w * 0.5));
            put(v3(x0, 0.0, mid - w * 0.5), v3(x1, sill, mid + w * 0.5));
            put(v3(x0, sill + tall, mid - w * 0.5), v3(x1, h.y, mid + w * 0.5));
            z = mid + w * 0.5;
        }
        put(v3(x0, 0.0, z), v3(x1, h.y, h.z - THICK));
    }
    out
}

/// What is solid in the barn, from the middle of its floor.
pub fn solids() -> Vec<(Vec3, Vec3)> {
    let mut out = walls();
    out.extend(INSIDE);
    out
}

/// Weathered barn, open at both ends.
pub fn barn() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let red = srgb(0.46, 0.14, 0.11);
    let trim = srgb(0.76, 0.72, 0.64);
    let tin = srgb(0.33, 0.33, 0.33);
    let timber = srgb(0.32, 0.23, 0.15);
    let hay = srgb(0.68, 0.56, 0.24);
    let (h, (dw, dh)) = (HALF, DOOR);
    let span = |b: &mut MeshBuilder, lo: Vec3, hi: Vec3, col: Rgb| b.bx((lo + hi) * 0.5, hi - lo, col);

    b.mat(MAT_TERRAIN);
    span(&mut b, v3(-h.x + 0.05, -0.1, -h.z + 0.05), v3(h.x - 0.05, 0.03, h.z - 0.05), srgb(0.33, 0.27, 0.19));
    b.mat(MAT_WOOD);
    for (k, (lo, hi)) in walls().into_iter().enumerate() {
        span(&mut b, lo, hi, mul_rgb(red, 0.88 + 0.24 * hash2(k as i32, 4)));
    }
    // Battens over the joints of the boards, on the long walls
    for s in [-1.0f32, 1.0] {
        for i in 0..21 {
            let z = -h.z + 0.4 + i as f32 * 0.76;
            if WINDOWS.iter().all(|w| (z - w.0).abs() > w.2 * 0.5 + 0.12) {
                b.bx(v3(s * (h.x + 0.02), h.y * 0.5, z), v3(0.05, h.y, 0.07), mul_rgb(red, 0.72));
            }
        }
        for (mid, sill, w, tall) in WINDOWS {
            let x = s * (h.x + 0.02);
            for (y, z, sy, sz) in [(sill - 0.05, mid, 0.10, w + 0.24), (sill + tall + 0.05, mid, 0.10, w + 0.24), (sill + tall * 0.5, mid - w * 0.5 - 0.06, tall, 0.12), (sill + tall * 0.5, mid + w * 0.5 + 0.06, tall, 0.12)] {
                b.bx(v3(x, y, z), v3(0.09, sy, sz), trim);
            }
        }
        // Gable, on both faces, and what frames the doorway
        let z = s * h.z;
        for (d, col) in [(0.0, red), (-THICK, timber)] {
            let z = z + s * d;
            let out = Vec3::Z * if d == 0.0 { s } else { -s };
            b.tri(v3(-h.x, h.y, z), v3(h.x, h.y, z), v3(0.0, h.y + RIDGE, z), col, out);
        }
        b.bx(v3(0.0, h.y + 1.7, z + s * 0.03), v3(1.5, 1.7, 0.06), srgb(0.09, 0.07, 0.06));
        for (x, y, sx, sy) in [(0.0, h.y + 0.80, 1.8, 0.14), (0.0, h.y + 2.60, 1.8, 0.14), (-0.82, h.y + 1.7, 0.14, 1.9), (0.82, h.y + 1.7, 0.14, 1.9), (0.0, dh + 0.09, dw * 2.0 + 0.5, 0.18), (-dw - 0.12, dh * 0.5, 0.22, dh), (dw + 0.12, dh * 0.5, 0.22, dh)] {
            b.bx(v3(x, y, z + s * 0.06), v3(sx, sy, 0.10), trim);
        }
        for t in [-1.0f32, 1.0] {
            b.bx(v3(t * (h.x - 0.02), h.y * 0.5, z - s * 0.02), v3(0.22, h.y, 0.22), trim);
            // Door leaf, slid to the side along its rail
            let x = t * (dw + 1.35);
            b.bx(v3(x, dh * 0.5 + 0.05, z + s * 0.17), v3(2.3, dh, 0.09), mul_rgb(red, 0.8));
            for lean in [-0.95f32, 0.95] {
                b.bx_rot(v3(x, dh * 0.5 + 0.05, z + s * 0.225), v3(0.13, dh * 1.12, 0.03), Quat::from_rotation_z(lean * 0.6), trim);
            }
        }
        b.mat(MAT_GUNMETAL);
        b.bx(v3(0.0, dh + 0.24, z + s * 0.17), v3((dw + 2.4) * 2.0, 0.07, 0.05), srgb(0.20, 0.20, 0.20));
        b.mat(MAT_WOOD);
    }
    // Posts, tie beams and rafters
    for i in 0..5 {
        let z = -6.4 + i as f32 * 3.2;
        b.bx(v3(0.0, h.y - 0.12, z), v3(h.x * 2.0 - 0.4, 0.24, 0.22), timber);
        for s in [-1.0f32, 1.0] {
            b.bx(v3(s * (h.x - 0.36), h.y * 0.5, z), v3(0.2, h.y, 0.2), timber);
            let len = (h.x * h.x + RIDGE * RIDGE).sqrt();
            b.bx_rot(v3(s * h.x * 0.5, h.y + RIDGE * 0.5 - 0.18, z), v3(len, 0.18, 0.14), Quat::from_rotation_z(-s * (RIDGE / h.x).atan()), timber);
        }
    }
    b.bx(v3(0.0, h.y + RIDGE - 0.2, 0.0), v3(0.18, 0.26, h.z * 2.0), timber);
    // Stalls
    for (lo, hi) in &INSIDE[..4] {
        for r in 0..3 {
            let y = 0.28 + r as f32 * 0.46;
            span(&mut b, v3(lo.x, y, lo.z), v3(hi.x, y + 0.26, hi.z), timber);
        }
        let x = if lo.x > 0.0 { lo.x } else { hi.x };
        b.bx(v3(x, 0.8, (lo.z + hi.z) * 0.5), v3(0.16, 1.6, 0.2), timber);
    }
    // Bench with a vise and tools over it, and a feed box
    let (lo, hi) = INSIDE[7];
    span(&mut b, v3(lo.x, hi.y - 0.08, lo.z), hi, srgb(0.42, 0.31, 0.20));
    for x in [lo.x + 0.1, hi.x - 0.1] {
        b.bx(v3(x, hi.y * 0.5, (lo.z + hi.z) * 0.5), v3(0.1, hi.y, 0.7), timber);
    }
    b.mat(MAT_GUNMETAL);
    b.bx(v3(-3.8, hi.y + 0.09, hi.z - 0.12), v3(0.24, 0.18, 0.16), srgb(0.24, 0.27, 0.30));
    for (k, x) in [-5.8f32, -5.1, -4.4, -3.7].into_iter().enumerate() {
        b.bx(v3(x, 1.95 + 0.1 * (k % 2) as f32, -h.z + THICK + 0.03), v3(0.08 + 0.05 * k as f32, 0.55, 0.03), srgb(0.30, 0.31, 0.32));
    }
    b.mat(MAT_WOOD);
    let (lo, hi) = INSIDE[6];
    span(&mut b, lo, hi, mul_rgb(timber, 1.25));
    // Bales of hay, and what fell from them
    b.mat(MAT_CLOTH);
    for (k, (lo, hi)) in INSIDE[4..6].iter().enumerate() {
        let n = ((*hi - *lo) / v3(1.15, 0.82, 0.8)).round().max(Vec3::ONE);
        let size = (*hi - *lo) / n;
        for i in 0..(n.x * n.y * n.z) as i32 {
            let c = v3((i % n.x as i32) as f32, (i / n.x as i32 % n.y as i32) as f32, (i / (n.x * n.y) as i32) as f32);
            b.rbox(*lo + (c + 0.5) * size, size - 0.03, 0.06, mul_rgb(hay, 0.82 + 0.3 * hash2(i, k as i32)));
        }
    }
    for k in 0..46 {
        let (x, z) = ((hash2(k, 1) - 0.5) * 11.0, (hash2(k, 2) - 0.5) * 14.5);
        let q = Quat::from_rotation_y(hash2(k, 3) * TAU);
        b.bx_rot(v3(x, 0.035, z), v3(0.5 + hash2(k, 5), 0.012, 0.16), q, mul_rgb(hay, 0.75));
    }
    // Tin roof in sheets, with its eaves
    b.mat(MAT_PAINT);
    let (run, rise) = (h.x + 0.55, RIDGE * (h.x + 0.55) / h.x);
    let len = (run * run + rise * rise).sqrt();
    let tilt = (RIDGE / h.x).atan();
    for s in [-1.0f32, 1.0] {
        let q = Quat::from_rotation_z(-s * tilt);
        let mid = v3(s * run * 0.5, h.y + RIDGE - rise * 0.5 + 0.12, 0.0);
        for i in 0..9 {
            let z = -7.6 + i as f32 * 1.9;
            let rust = lerp_rgb(tin, srgb(0.36, 0.20, 0.12), 0.7 * hash2(i, s as i32 + 5));
            b.bx_rot(mid + Vec3::Z * z, v3(len, 0.07, 1.9), q, rust);
            b.bx_rot(mid + v3(0.0, 0.05, z - 0.95), v3(len, 0.05, 0.08), q, mul_rgb(rust, 0.8));
        }
    }
    b.bx(v3(0.0, h.y + RIDGE + 0.14, 0.0), v3(0.5, 0.08, 17.1), mul_rgb(tin, 0.8));
    b.mat(MAT_GLOW);
    for z in [-3.2f32, 3.2] {
        b.blob(v3(0.0, h.y - 0.55, z), v3(0.13, 0.17, 0.13), 2.0, Quat::IDENTITY, 8, [1.0, 0.72, 0.36]);
    }
    b.finish()
}

pub const SILO: (f32, f32) = (2.3, 11.0);

/// Silo of corrugated metal with its ladder.
pub fn silo() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let tin = srgb(0.56, 0.58, 0.58);
    let (r, h) = SILO;
    for i in 0..10 {
        let y = i as f32 * h * 0.08;
        let c = mul_rgb(tin, 0.85 + 0.2 * hash2(i, 3));
        b.cyl(v3(0.0, y, 0.0), v3(0.0, y + h * 0.08, 0.0), r, r, 20, c);
        b.cyl(v3(0.0, y + h * 0.08 - 0.06, 0.0), v3(0.0, y + h * 0.08 + 0.02, 0.0), r + 0.05, r + 0.05, 20, mul_rgb(c, 0.75));
    }
    b.blob(v3(0.0, h * 0.8, 0.0), v3(r + 0.06, h * 0.2, r + 0.06), 2.0, Quat::IDENTITY, 20, mul_rgb(tin, 0.9));
    b.mat(MAT_GUNMETAL);
    for s in [-0.24f32, 0.24] {
        b.bx(v3(s, h * 0.42, -r - 0.16), v3(0.05, h * 0.84, 0.05), srgb(0.22, 0.22, 0.22));
    }
    for i in 0..24 {
        b.bx(v3(0.0, 0.3 + i as f32 * 0.37, -r - 0.16), v3(0.48, 0.04, 0.04), srgb(0.22, 0.22, 0.22));
    }
    b.finish_grounded()
}

/// House seen from afar, in a box of 1 m on the ground: walls that take the tint, dark windows and some lit.
/// The one with a sloped roof has its ridge along X, half as high again.
pub fn far_house(gable: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    b.bx(v3(0.0, 0.5, 0.0), Vec3::ONE, [0.9; 3]);
    let roof = srgb(0.20, 0.17, 0.16);
    if gable {
        let (e, top) = (0.54, 1.5);
        for s in [-1.0f32, 1.0] {
            b.quad([v3(-e, 0.98, s * e), v3(e, 0.98, s * e), v3(e, top, 0.0), v3(-e, top, 0.0)], roof, v3(0.0, 1.0, s));
            b.tri(v3(s * 0.5, 1.0, -0.5), v3(s * 0.5, 1.0, 0.5), v3(s * 0.5, top - 0.02, 0.0), [0.8; 3], Vec3::X * s);
        }
    } else {
        b.bx(v3(0.0, 1.0, 0.0), v3(1.02, 0.03, 1.02), roof);
    }
    for side in 0..4 {
        let q = Quat::from_rotation_y(side as f32 * TAU / 4.0);
        for i in 0..8 {
            let (u, y) = (-0.36 + (i % 4) as f32 * 0.24, if i < 4 { 0.26 } else { 0.72 });
            let lit = (i * 5 + side * 3) % 7 == 0;
            b.mat(if lit { MAT_GLOW } else { MAT_PLAIN });
            let c = if lit { [0.62, 0.42, 0.18] } else { [0.030, 0.042, 0.052] };
            let (w, h) = (0.06, 0.11);
            b.quad([v3(u - w, y - h, 0.503), v3(u + w, y - h, 0.503), v3(u + w, y + h, 0.503), v3(u - w, y + h, 0.503)].map(|p| q * p), c, q * Vec3::Z);
        }
    }
    b.finish_raw()
}

/// Sheet of glass of 1 x 1 m that looks to +Z, with its middle at the origin.
pub fn pane() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GLASS);
    b.bx(Vec3::ZERO, v3(1.0, 1.0, 0.012), [0.30, 0.42, 0.46]);
    b.finish_raw()
}

/// What stays in the frame when it breaks: teeth of glass along the four sides.
pub fn shards() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GLASS);
    let glass = [0.55, 0.70, 0.74];
    for side in 0..4 {
        let q = Quat::from_rotation_z(side as f32 * TAU / 4.0);
        let mut u = -0.5f32;
        let mut k = 0;
        while u < 0.49 {
            let w = (0.07 + 0.15 * hash2(k, side)).min(0.5 - u);
            let tall = 0.04 + 0.24 * hash2(k, side + 20) * hash2(k, side + 40);
            let tip = u + w * (0.2 + 0.6 * hash2(k, side + 60));
            for s in [-1.0f32, 1.0] {
                b.tri(q * v3(u, -0.5, s * 0.006), q * v3(u + w, -0.5, s * 0.006), q * v3(tip, tall - 0.5, s * 0.006), glass, Vec3::Z * s);
            }
            u += w;
            k += 1;
        }
    }
    b.finish_raw()
}
