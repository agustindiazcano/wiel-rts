//! CHIMERA OUTBREAK: what lies on the ground of the valley. Roads with their sidewalks and marks, the dock with
//! its boat, plants of the lake and of its shore, the corn field and the woods on the hills around.

use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::amoeba::{height, lake_dist, road_gap, way_gap, within, Road, CROSS_Z, FIELD, LAKE, LOTS, MAIN_X, ROADS, SIZE, SQUARE};

/// The dock: its two ends along X, where it is along Z, half its width and the height of its boards.
pub const DOCK: (f32, f32, f32, f32, f32) = (-76.0, -49.5, -67.0, 1.2, 0.50);
/// Where the town has sidewalks.
const TOWN: (Vec2, Vec2) = (Vec2::new(-27.0, 30.0), Vec2::new(108.0, 113.0));
const WALK: f32 = 2.0;

/// Strip along a way, from `a` to `b` meters across, in pieces that `keep` accepts.
fn strip(b: &mut MeshBuilder, road: &Road, (a, z): (f32, f32), y: f32, step: f32, col: impl Fn(Vec2) -> Rgb, keep: impl Fn(Vec2) -> bool) {
    for w in road.path.windows(2) {
        let d = w[1] - w[0];
        let (n, side) = ((d.length() / step).ceil().max(1.0), Vec2::new(-d.y, d.x).normalize());
        for i in 0..n as i32 {
            let (p, q) = (w[0] + d * (i as f32 / n), w[0] + d * ((i + 1) as f32 / n));
            let mid = (p + q) * 0.5 + side * (a + z) * 0.5;
            if !keep(mid) {
                continue;
            }
            let at = |p: Vec2, s: f32| { let q = p + side * s; v3(q.x, y + height(q.x, q.y), q.y) };
            b.quad([at(p, a), at(q, a), at(q, z), at(p, z)], col(mid), Vec3::Y);
        }
    }
}

pub fn roads() -> MeshData {
    let mut b = MeshBuilder::new(MAT_TERRAIN);
    let asphalt = srgb(0.20, 0.205, 0.215);
    let dirt = srgb(0.40, 0.33, 0.24);
    let slab = srgb(0.50, 0.50, 0.48);
    let paint = srgb(0.74, 0.73, 0.68);
    let worn = |c: Rgb, p: Vec2| mul_rgb(c, 0.80 + 0.36 * fbm3(v3(p.x, 0.0, p.y) * 0.22, 3));
    // Two ruts and the grass between them
    for (k, r) in ROADS.iter().enumerate().filter(|r| !r.1.paved) {
        let y = 0.012 + k as f32 * 0.0015;
        for s in [-1.0f32, 1.0] {
            strip(&mut b, r, (s * 0.95 - 0.42, s * 0.95 + 0.42), y, 2.0, |p| mul_rgb(worn(dirt, p), 0.82), |p| ROADS.iter().filter(|q| q.paved).all(|q| way_gap(q, p) > -0.3));
        }
    }
    b.mat(MAT_CONCRETE);
    for (lo, hi) in LOTS {
        let c = (lo + hi) * 0.5;
        b.bx(v3(c.x, 0.0, c.y), v3(hi.x - lo.x, 0.05, hi.y - lo.y), mul_rgb(asphalt, 1.25));
    }
    for (k, r) in ROADS.iter().enumerate().filter(|r| r.1.paved) {
        let y = 0.034 + k as f32 * 0.003;
        // An avenue goes over the streets that it crosses
        let mine = |p: Vec2| ROADS.iter().enumerate().all(|(j, q)| j <= k || !q.paved || way_gap(q, p) > -q.half);
        strip(&mut b, r, (-r.half, 0.0), y, 4.0, |p| worn(asphalt, p), mine);
        strip(&mut b, r, (0.0, r.half), y, 4.0, |p| worn(asphalt, p), mine);
    }
    let crossing = |k: usize, p: Vec2, more: f32| ROADS.iter().enumerate().any(|(j, q)| j != k && q.paved && way_gap(q, p) < more);
    for (k, r) in ROADS.iter().enumerate().filter(|r| r.1.paved) {
        let along = |p: Vec2| if r.path[0].x == r.path[1].x { p.y } else { p.x };
        for s in [-1.0f32, 1.0] {
            // Sidewalk with its curb
            let (near, far) = (s * r.half, s * (r.half + WALK));
            strip(&mut b, r, (near, far), 0.085, 1.0, |p| mul_rgb(worn(slab, p), if (along(p).abs() as i32) % 2 == 0 { 1.0 } else { 0.92 }), |p| within(TOWN, p, 0.0) && !crossing(k, p, 0.4));
            strip(&mut b, r, (near, near - s * 0.14), 0.088, 1.0, |_| mul_rgb(slab, 1.2), |p| within(TOWN, p, 0.0) && !crossing(k, p, 0.4));
        }
        b.mat(MAT_PLAIN);
        strip(&mut b, r, (-0.08, 0.08), 0.062, 1.5, |_| paint, |p| (along(p) / 1.5).floor() as i32 % 4 < 2 && !crossing(k, p, 2.0));
        b.mat(MAT_CONCRETE);
    }
    // Zebra crossings around the corners of the avenue
    b.mat(MAT_PLAIN);
    for (z, half) in [(CROSS_Z, 4.5), (104.0, 4.0)] {
        for s in [-1.0f32, 1.0] {
            for i in 0..9 {
                b.quad(rect(v3(MAIN_X - 4.2 + i as f32 * 1.05, 0.064, z + s * (half + 1.7)), 0.28, 1.1), paint, Vec3::Y);
            }
        }
    }
    // Places in the lots
    for i in 0..6 {
        b.quad(rect(v3(6.5, 0.032, 50.0 + i as f32 * 5.0), 4.2, 0.07), paint, Vec3::Y);
    }
    b.mat(MAT_CONCRETE);
    let (lo, hi) = SQUARE;
    let n = ((hi - lo) / 2.0).ceil();
    for i in 0..(n.x * n.y) as i32 {
        let c = Vec2::new((i % n.x as i32) as f32, (i / n.x as i32) as f32);
        let p = lo + (c + 0.5) * (hi - lo) / n;
        let light = (c.x + c.y) as i32 % 2 == 0;
        b.quad(rect(v3(p.x, 0.05, p.y), (hi.x - lo.x) / n.x * 0.5 - 0.02, (hi.y - lo.y) / n.y * 0.5 - 0.02), mul_rgb(slab, if light { 1.05 } else { 0.78 }), Vec3::Y);
    }
    b.finish_raw()
}

fn rect(c: Vec3, x: f32, z: f32) -> [Vec3; 4] {
    [c + v3(-x, 0.0, -z), c + v3(-x, 0.0, z), c + v3(x, 0.0, z), c + v3(x, 0.0, -z)]
}

/// Dock of old boards, the boat tied to it, and the pads that float near the shore.
pub fn shore() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.40, 0.33, 0.25);
    let (x0, x1, z, half, y) = DOCK;
    let n = ((x1 - x0) / 0.26) as i32;
    for i in 0..n {
        let x = x0 + (i as f32 + 0.5) * 0.26;
        let warp = (hash2(i, 9) - 0.5) * 0.03;
        b.bx_rot(v3(x, y - 0.03 + warp, z + warp * 3.0), v3(0.235, 0.05, half * 2.0), Quat::from_rotation_y(warp), mul_rgb(wood, 0.72 + 0.5 * hash2(i, 2)));
    }
    for s in [-1.0f32, 1.0] {
        b.bx(v3((x0 + x1) * 0.5, y - 0.14, z + s * (half - 0.2)), v3(x1 - x0, 0.16, 0.12), mul_rgb(wood, 0.7));
        for i in 0..8 {
            let x = x0 + 0.3 + i as f32 * 3.6;
            let zz = z + s * (half + 0.05);
            let foot = height(x, zz) - 0.4;
            b.cyl(v3(x, foot, zz), v3(x, y + if i % 2 == 0 { 0.75 } else { 0.1 }, zz), 0.13, 0.11, 8, mul_rgb(wood, 0.62));
        }
    }
    boat(&mut b, v3(x0 + 5.0, 0.0, z + 2.6), 0.12);
    // Rope from its bow to a post
    b.mat(MAT_CLOTH);
    b.tube(&[v3(x0 + 7.5, y + 0.45, z + half), v3(x0 + 7.4, 0.35, z + 1.9), v3(x0 + 7.15, 0.44, z + 2.4)], 0.02, 0.02, 5, srgb(0.62, 0.55, 0.40));
    b.mat(MAT_FOLIAGE);
    for k in 0..150 {
        let a = hash2(k / 6, 71) * TAU + (hash2(k, 72) - 0.5) * 0.12;
        let p = LAKE + Vec2::from_angle(a) * (super::amoeba::LAKE_RADIUS * (0.80 + 0.13 * hash2(k, 73)));
        let r = 0.22 + 0.32 * hash2(k, 74);
        if !(0.7..0.97).contains(&lake_dist(p.x, p.y)) || (p.y - z).abs() < 5.0 && p.x > x0 - 3.0 {
            continue;
        }
        let (c, turn) = (v3(p.x, 0.045 + 0.02 * hash2(k, 75), p.y), hash2(k, 76) * TAU);
        let col = lerp_rgb(srgb(0.20, 0.38, 0.17), srgb(0.34, 0.44, 0.18), hash2(k, 77));
        // A disc without the slice where its stem is
        for i in 0..9 {
            let at = |i: i32| c + v3((turn + i as f32 * 0.66).cos() * r, 0.0, (turn + i as f32 * 0.66).sin() * r);
            b.tri(c, at(i), at(i + 1), col, Vec3::Y);
        }
        if k % 7 == 0 {
            for i in 0..6 {
                let d = Vec2::from_angle(i as f32 * TAU / 6.0);
                b.blade(c + v3(-d.y * 0.05, 0.02, d.x * 0.05), c + v3(d.y * 0.05, 0.02, -d.x * 0.05), c + v3(d.x * 0.15, 0.17, d.y * 0.15), Vec3::Y, srgb(0.86, 0.62, 0.72), srgb(0.95, 0.90, 0.92), 0);
            }
        }
    }
    b.finish()
}

/// Rowing boat along X with its oars inside.
fn boat(b: &mut MeshBuilder, at: Vec3, yaw: f32) {
    let q = Quat::from_rotation_y(yaw);
    let paint = srgb(0.20, 0.36, 0.40);
    let inside = srgb(0.46, 0.36, 0.25);
    // Half width, height of the edge and of the keel at each station
    let row = |i: usize, thin: f32| -> Vec<Vec3> {
        let t = i as f32 / 8.0 * 2.0 - 1.0;
        let w = (0.72 * (1.0 - t.abs().powf(2.6)) + if t < 0.0 { 0.20 * -t } else { 0.02 } - thin).max(0.01);
        let (top, keel) = (0.40 + 0.16 * t * t, -0.16 + 0.14 * t.max(0.0).powi(3) + thin);
        [(-1.0, top), (-0.86, 0.10), (-0.45, keel), (0.0, keel - 0.02), (0.45, keel), (0.86, 0.10), (1.0, top)].iter().map(|&(s, y)| at + q * v3(t * 1.9, y, s * w)).collect()
    };
    let rows = |thin: f32| (0..=8).map(|i| row(i, thin)).collect::<Vec<_>>();
    b.skin(&rows(0.0), false, true, paint);
    b.skin(&rows(0.05), false, false, inside);
    for i in 0..8 {
        for k in [0usize, 6] {
            let (p, r, s, t) = (row(i, 0.0)[k], row(i + 1, 0.0)[k], row(i + 1, 0.05)[k], row(i, 0.05)[k]);
            b.quad([p, r, s, t], mul_rgb(paint, 1.5), Vec3::Y);
        }
    }
    let stern = row(0, 0.0);
    for k in 1..6 {
        for s in [-1.0f32, 1.0] {
            b.tri(stern[0], stern[k], stern[k + 1], paint, q * Vec3::X * s);
        }
    }
    for x in [-1.0f32, 0.1, 1.0] {
        b.bx_rot(at + q * v3(x, 0.22, 0.0), v3(0.26, 0.04, if x > 0.5 { 0.95 } else { 1.30 }), q, inside);
    }
    for s in [-1.0f32, 1.0] {
        b.bx_rot(at + q * v3(-0.2, 0.30, s * 0.30), v3(2.3, 0.04, 0.05), q, srgb(0.58, 0.46, 0.30));
        b.bx_rot(at + q * v3(1.1, 0.30, s * 0.30), v3(0.55, 0.02, 0.15), q, srgb(0.58, 0.46, 0.30));
    }
}

/// Weeds of the bed of the lake, 1 m high and rooted at the origin: they are stretched to their depth.
pub fn kelp() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (low, top) = (srgb(0.26, 0.42, 0.17), srgb(0.72, 0.80, 0.34));
    for k in 0..12 {
        let a = k as f32 * 2.399;
        let (root, tall) = (v3(a.cos(), 0.0, a.sin()) * 0.42 * hash2(k, 1), 0.45 + 0.55 * hash2(k, 2));
        let side = v3(-(a * 1.7).sin(), 0.0, (a * 1.7).cos());
        let n = v3(side.z, 0.35, -side.x).normalize();
        let mid = |i: i32| {
            let t = i as f32 / 5.0;
            root + v3(0.16 * (t * 5.0 + a).sin() * t, t * tall, 0.16 * (t * 4.0 + a * 2.0).cos() * t)
        };
        for i in 0..5 {
            let (w, c0, c1) = (0.055 * (1.0 - i as f32 * 0.14), lerp_rgb(low, top, i as f32 / 5.0), lerp_rgb(low, top, (i + 1) as f32 / 5.0));
            let bend = i as i8 / 2;
            b.blade(mid(i) - side * w, mid(i) + side * w, mid(i + 1), n, c0, c1, bend);
            if i > 0 {
                // Leaf to one side
                let s = if i % 2 == 0 { 1.0 } else { -1.0 };
                b.blade(mid(i), mid(i) + Vec3::Y * 0.05, mid(i) + side * (s * 0.17) + Vec3::Y * 0.10, n, c0, c1, bend);
            }
        }
    }
    b.finish_raw()
}

/// Clump of reeds with some cattails, 1.7 m high.
pub fn reeds() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (low, tip) = (srgb(0.20, 0.27, 0.12), srgb(0.48, 0.50, 0.24));
    for k in 0..26 {
        let a = k as f32 * 2.399;
        let root = v3(a.cos(), 0.0, a.sin()) * 0.62 * hash2(k, 1).sqrt();
        let lean = v3(a.cos(), 0.0, a.sin()) * (0.12 + 0.35 * hash2(k, 3));
        let side = v3(-(a * 2.3).sin(), 0.0, (a * 2.3).cos()) * 0.022;
        let tall = 1.0 + 0.7 * hash2(k, 2);
        b.blade(root - side, root + side, root + lean + Vec3::Y * tall, v3(a.cos(), 0.6, a.sin()).normalize(), low, tip, 2);
    }
    for k in 0..4 {
        let a = k as f32 * 1.9;
        let (root, top) = (v3(a.cos() * 0.3, 0.0, a.sin() * 0.3), v3(a.cos() * 0.42, 1.55 + 0.2 * hash2(k, 8), a.sin() * 0.42));
        b.mat(MAT_BARK);
        b.cyl(root, top, 0.010, 0.008, 4, low);
        b.cyl(top - Vec3::Y * 0.26, top - Vec3::Y * 0.06, 0.028, 0.028, 6, srgb(0.27, 0.16, 0.09));
    }
    b.finish_raw()
}

/// Patch of living tissue over the ground, about 1 m in radius and to be stretched only along it: a thin mat that
/// ends in lobes and threads, with roots that crawl out of it. The heights are in meters: it covers a kerb.
pub fn creep() -> MeshData {
    const SIDES: usize = 120;
    const ROWS: usize = 9;
    let (deep, flesh, wet) = (srgb(0.20, 0.07, 0.10), srgb(0.42, 0.14, 0.17), srgb(0.60, 0.28, 0.27));
    let mut m = MeshData { vertices: Vec::new(), indices: Vec::new() };
    // Lobes of several sizes: no straight stretch is longer than a few centimeters
    let rim = |a: f32| {
        let d = v3(a.cos(), 0.0, a.sin());
        let lobes = 0.62 + 0.55 * fbm3(d * 1.7 + Vec3::splat(4.0), 3);
        lobes + 0.34 * (fbm3(d * 7.0 + Vec3::splat(31.0), 3) - 0.35).max(0.0)
    };
    for row in 0..=ROWS {
        let t = row as f32 / ROWS as f32;
        for k in 0..SIDES {
            let a = k as f32 / SIDES as f32 * TAU;
            let p = v3(a.cos(), 0.0, a.sin()) * (rim(a) * t).max(0.004);
            let n = fbm3(p * 5.0 + Vec3::splat(12.0), 4);
            let y = 0.075 * smooth(1.0, 0.72, t) * (0.55 + 0.9 * n) - 0.13 * smooth(0.90, 1.0, t);
            let c = lerp_rgb(lerp_rgb(deep, flesh, smooth(0.36, 0.60, n)), wet, smooth(0.60, 0.74, fbm3(p * 9.0, 3)) * 0.8);
            let c = lerp_rgb(c, deep, smooth(0.72, 1.0, t) * 0.7);
            let slope = v3(a.cos(), 0.0, a.sin()) * (0.5 * smooth(0.7, 1.0, t)) + v3(n - 0.5, 0.0, fbm3(p * 6.0, 2) - 0.5) * 0.9;
            m.vertices.push(Vertex::pack_full((p + Vec3::Y * y).to_array(), (Vec3::Y + slope).normalize().to_array(), c, 0, MAT_SKIN));
            if row < ROWS {
                let at = |row: usize, k: usize| (row * SIDES + k % SIDES) as u16;
                m.indices.extend([at(row, k), at(row + 1, k + 1), at(row + 1, k), at(row, k), at(row, k + 1), at(row + 1, k + 1)]);
            }
        }
    }
    let mut b = MeshBuilder::new(MAT_SKIN);
    for k in 0..34 {
        let a = k as f32 * 2.399 + hash2(k, 3);
        let (from, long, bend) = (rim(a) * 0.62, 0.42 + 0.42 * hash2(k, 4), (hash2(k, 5) - 0.5) * 1.6);
        let path: Vec<(Vec3, f32, Rgb)> = (0..=9).map(|i| {
            let t = i as f32 / 9.0;
            let w = a + bend * t * t * 0.5 + 0.05 * (t * 12.0 + k as f32).sin();
            let q = from + long * t;
            (v3(w.cos() * q, 0.045 - 0.13 * t * t, w.sin() * q), 0.017 * (1.0 - 0.85 * t), lerp_rgb(flesh, deep, t))
        }).collect();
        b.tube_c(&path, 5, true);
    }
    let roots = b.finish_raw();
    let first = m.vertices.len() as u16;
    m.vertices.extend(roots.vertices);
    m.indices.extend(roots.indices.iter().map(|i| i + first));
    m
}

/// Corn in rows: tall enough to hide in it.
pub fn corn() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (low, tip) = (srgb(0.22, 0.32, 0.12), srgb(0.52, 0.52, 0.24));
    let (lo, hi) = FIELD;
    let mut k = 0;
    let mut x = lo.x + 0.8;
    while x < hi.x {
        let mut z = lo.y + 0.5;
        while z < hi.y {
            k += 1;
            z += 0.85 + 0.35 * hash2(k, 1);
            let p = v3(x + 0.2 * (hash2(k, 2) - 0.5), 0.0, z);
            if hash2(k, 3) < 0.06 || road_gap(p.x, p.z) < 0.8 {
                continue;
            }
            let (a, tall) = (hash2(k, 4) * TAU, 1.7 + 0.5 * hash2(k, 5));
            let d = v3(a.cos(), 0.0, a.sin());
            let s = v3(-d.z, 0.0, d.x);
            b.blade(p - s * 0.05, p + s * 0.05, p + Vec3::Y * tall, (d + Vec3::Y * 0.4).normalize(), low, tip, 1);
            for i in 0..4 {
                let (side, y) = (if i % 2 == 0 { d } else { -d }, 0.35 + i as f32 * 0.33);
                let out = side * 0.55 + s * 0.12 * (i as f32 - 1.5);
                b.blade(p + Vec3::Y * y, p + Vec3::Y * (y + 0.12), p + out + Vec3::Y * (y + 0.18), (Vec3::Y + side * 0.3).normalize(), low, tip, 1);
            }
        }
        x += 1.6;
    }
    b.finish_raw()
}

/// Pines on the hills around, seen from the valley: cones without much more.
pub fn woods() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let half = SIZE * 0.5 - 4.0;
    for k in 0..1500 {
        let p = Vec2::new(hash2(k, 11) - 0.5, hash2(k, 12) - 0.5) * half * 2.0;
        if p.abs().max_element() < 178.0 || (p.x - MAIN_X).abs() < 11.0 {
            continue;
        }
        let (h, r) = (7.0 + 5.0 * hash2(k, 13), 1.7 + 1.1 * hash2(k, 14));
        let base = v3(p.x, height(p.x, p.y) + 0.3, p.y);
        let col = mul_rgb(srgb(0.20, 0.30, 0.19), 0.75 + 0.5 * hash2(k, 15));
        for tier in 0..2 {
            let (y0, y1, r) = (h * 0.38 * tier as f32, h * (0.62 + 0.38 * tier as f32), r * (1.0 - 0.38 * tier as f32));
            for i in 0..5 {
                let at = |i: i32| { let a = i as f32 * TAU / 5.0 + tier as f32; base + v3(a.cos() * r, y0, a.sin() * r) };
                let mid = (at(i) + at(i + 1)) * 0.5 - base;
                b.tri(at(i), at(i + 1), base + Vec3::Y * y1, col, v3(mid.x, 0.4, mid.z));
            }
        }
    }
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_lies_on_the_ground_is_light_and_within_the_valley() {
        for (name, m, most) in [("roads", roads(), 9000), ("shore", shore(), 9000), ("corn", corn(), 14000), ("woods", woods(), 9000), ("kelp", kelp(), 300), ("creep", creep(), 6500), ("reeds", reeds(), 250)] {
            let tris = m.indices.len() / 3;
            println!("{name}: {tris} tris");
            assert!(tris <= most && m.vertices.len() < 65_000, "{name}: {tris}");
            assert!(m.vertices.iter().all(|v| v.position[0].abs() < SIZE * 0.5 && v.position[2].abs() < SIZE * 0.5), "{name}");
        }
    }
}
