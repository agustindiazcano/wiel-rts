//! Trees, bushes and wood of the map editor. The trees have three levels, like those of `foliage.rs`: `MeshId` is
//! the middle one, which is all that TOASTER draws, and `foliage::detailed` picks the others.

use glam::{Quat, Vec3};
use std::f32::consts::TAU;

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::jungle::leaf;
use crate::game::ids::MeshId;

/// Those with levels, in the order of `foliage.rs`.
pub const TREES: [MeshId; 3] = [MeshId::Oak, MeshId::Birch, MeshId::Willow];
/// Golden angle: turns that never line up.
const TURN: f32 = 2.399_963_1;

/// The plants of `MeshId`, from `Oak` to `Stump`.
pub fn build(id: usize) -> Option<MeshData> {
    Some(match id.checked_sub(MeshId::Oak as usize)? {
        k @ 0..=2 => tree(k, 1),
        3 => bush(false),
        4 => bush(true),
        5 => reeds(),
        6 => log(),
        7 => stump(),
        _ => return None,
    })
}

pub fn tree(kind: usize, level: usize) -> MeshData {
    match kind {
        0 => oak(level),
        1 => birch(level),
        _ => willow(level),
    }
}

/// A ball of leaves that look outwards, darker inside and below, over a dark core that closes the gaps.
/// `wide` makes up for having fewer of them.
#[allow(clippy::too_many_arguments)]
fn clump(b: &mut MeshBuilder, at: Vec3, r: Vec3, leaves: usize, size: f32, wide: f32, seed: i32, deep: Rgb, lit: Rgb) {
    b.mat(MAT_FOLIAGE);
    let core = b.mark();
    b.blob(at, r * 0.60, 2.0, Quat::from_rotation_y(seed as f32), if leaves > 12 { 8 } else { 6 }, deep);
    b.sculpt(core, |p, n| p + n * r.y * 0.30 * (hash2((p.x * 9.0) as i32 + seed, (p.z * 9.0 + p.y * 31.0) as i32) - 0.5));
    b.paint(core, |_, n, c| mul_rgb(c, 0.42 + 0.33 * (0.5 + 0.5 * n.y)));
    for j in 0..leaves {
        let (g, h) = (hash2(seed * 41 + j as i32, 7), hash2(seed * 41 + j as i32, 19));
        let up = 1.0 - 1.75 * (j as f32 + 0.5) / leaves as f32;
        let (a, flat) = (j as f32 * TURN + seed as f32, (1.0 - up * up).max(0.0).sqrt());
        let out = v3(a.cos() * flat, up, a.sin() * flat);
        // They lie on the crown as scales, and their tips stand out: seen from the front none is on its edge
        let around = v3(-out.z, 0.0, out.x).normalize_or(Vec3::X);
        let along = out.cross(around);
        let (sin, cos) = (h * TAU).sin_cos();
        let d = (around * cos + along * sin + out * (0.35 + 0.35 * g) - Vec3::Y * 0.15).normalize();
        let shade = lerp_rgb(deep, lit, (0.40 + 0.36 * up + 0.5 * (g - 0.5)).clamp(0.0, 1.0));
        let (len, n) = (size * (0.85 + 0.35 * g), (out + Vec3::Y * 0.55).normalize());
        let side = out.cross(d).normalize_or(around) * len * 0.36 * wide;
        let p = at + out * r * (0.60 + 0.24 * h) - d * len * 0.35;
        let (mid, end) = (p + d * len * 0.48 + out * len * 0.05, p + d * len - out * len * 0.10);
        b.blade(p, mid - side, mid + side, n, mul_rgb(shade, 0.62), mul_rgb(shade, 0.88), 8);
        b.blade(mid + side, mid - side, end, n, mul_rgb(shade, 0.88), shade, 20);
    }
}

/// Wide crown on a short and thick trunk, 9 m.
fn oak(level: usize) -> MeshData {
    let (leaves, size) = ([62, 26, 11][level], [0.62, 0.88, 1.25][level]);
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.36, 0.30, 0.24);
    b.tube_c(&[(v3(0.0, -0.4, 0.0), 0.62, bark), (v3(0.04, 0.7, 0.0), 0.40, bark), (v3(-0.06, 2.3, 0.05), 0.34, bark), (v3(0.05, 4.4, 0.0), 0.22, bark), (v3(0.0, 6.6, 0.0), 0.07, bark)], [9, 7, 5][level], false);
    let (deep, lit) = (srgb(0.11, 0.20, 0.07), srgb(0.35, 0.47, 0.17));
    for k in 0..9 {
        let (h, a) = (hash2(k, 11), k as f32 * TURN);
        let (out, y, r) = match k {
            0 => (0.2, 7.6, 1.75),
            1..=3 => (1.7, 6.5 + h * 0.5, 1.6),
            _ => (2.75 + h * 0.5, 4.5 + h * 1.1, 1.5),
        };
        let at = v3(a.cos() * out, y, a.sin() * out);
        if level < 2 && k > 0 {
            let root = v3(0.0, 2.2 + (y - 4.4) * 0.6, 0.0);
            b.mat(MAT_BARK);
            b.tube_c(&[(root, 0.17, bark), (root.lerp(at, 0.55) - Vec3::Y * 0.15, 0.10, bark), (at, 0.04, bark)], 4, false);
        }
        clump(&mut b, at, v3(r, r * 0.78, r), leaves, size, 1.0, k + 1, deep, lit);
    }
    b.finish_raw()
}

/// Slender and light, 10 m, with a white trunk that has dark marks.
fn birch(level: usize) -> MeshData {
    let (leaves, size) = ([40, 18, 9][level], [0.42, 0.60, 0.84][level]);
    let mut b = MeshBuilder::new(MAT_BARK);
    let (pale, mark) = (srgb(0.80, 0.79, 0.74), srgb(0.20, 0.19, 0.18));
    let at = |y: f32| v3(0.10 * (y * 0.6).sin(), y, 0.08 * (y * 0.45).cos() - 0.08);
    b.tube_c(&[(at(-0.4), 0.24, mark), (at(0.35), 0.17, mark), (at(0.6), 0.155, pale), (at(3.2), 0.13, pale), (at(6.0), 0.09, pale), (at(9.2), 0.03, pale)], [8, 6, 5][level], false);
    if level == 0 {
        for k in 0..14 {
            let (h, a) = (hash2(k, 31), k as f32 * TURN);
            let p = at(0.9 + k as f32 * 0.36 + h * 0.2);
            let d = v3(a.cos(), 0.0, a.sin());
            let r = 0.150 - p.y * 0.0085;
            b.bx(p + d * r, v3(0.035 + 0.05 * d.z.abs(), 0.025 + 0.03 * h, 0.035 + 0.05 * d.x.abs()), mark);
        }
    }
    let (deep, lit) = (srgb(0.19, 0.29, 0.09), srgb(0.51, 0.58, 0.22));
    for k in 0..11 {
        let (h, a) = (hash2(k, 47), k as f32 * TURN);
        let up = k as f32 / 10.0;
        let (y, out) = (3.6 + up * 5.7, (1.55 - 1.35 * up) * (0.8 + 0.4 * h));
        let mid = at(y) + v3(a.cos() * out, 0.0, a.sin() * out);
        if level < 2 {
            b.mat(MAT_BARK);
            b.tube_c(&[(at(y - 0.7), 0.045, pale), (mid, 0.015, mark)], 3, false);
        }
        let r = 1.05 - 0.45 * up;
        clump(&mut b, mid, v3(r, r * 0.95, r), leaves, size, 1.0, k + 21, deep, lit);
    }
    b.finish_raw()
}

/// Dome whose branches hang almost to the ground, 8 m. For the shore.
fn willow(level: usize) -> MeshData {
    let (strands, pieces, wide) = ([112, 64, 34][level], [6, 4, 3][level], [0.17, 0.28, 0.50][level]);
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.38, 0.33, 0.25);
    b.tube_c(&[(v3(0.0, -0.4, 0.0), 0.66, bark), (v3(0.1, 0.8, 0.0), 0.42, bark), (v3(0.25, 2.6, 0.1), 0.34, bark), (v3(0.1, 4.6, 0.0), 0.20, bark), (v3(0.0, 6.6, 0.0), 0.06, bark)], [9, 7, 5][level], false);
    if level < 2 {
        for k in 0..6 {
            let a = k as f32 * TURN;
            let d = v3(a.cos(), 0.0, a.sin());
            b.tube_c(&[(v3(0.18, 3.0, 0.05), 0.17, bark), (d * 1.4 + Vec3::Y * 5.2, 0.10, bark), (d * 2.7 + Vec3::Y * 5.7, 0.03, bark)], 4, false);
        }
    }
    let (deep, lit) = (srgb(0.17, 0.25, 0.08), srgb(0.46, 0.53, 0.20));
    for k in 0..5 {
        let a = k as f32 * TURN;
        let out = if k == 0 { 0.0 } else { 1.7 };
        clump(&mut b, v3(a.cos() * out, if k == 0 { 6.9 } else { 6.1 }, a.sin() * out), v3(1.7, 1.0, 1.7), [48, 22, 10][level], [0.60, 0.85, 1.2][level], 1.0, k + 61, deep, lit);
    }
    b.mat(MAT_FOLIAGE);
    for k in 0..strands {
        let (h, g) = (hash2(k, 83), hash2(k, 97));
        let (a, out) = (k as f32 * TURN, 1.5 + 2.0 * ((k as f32 + 0.5) / strands as f32).sqrt());
        let d = v3(a.cos(), 0.0, a.sin());
        let side = v3(-d.z, 0.0, d.x);
        let (from, to) = (6.7 - 0.13 * out * out, 0.8 + 1.9 * g);
        let point = |s: f32| d * (out + 0.55 * (s * 2.6).min(1.0) - 0.15 * s) + side * 0.25 * (h - 0.5) * s + Vec3::Y * (from + (to - from) * s);
        for i in 0..pieces {
            let (s, e) = (i as f32 / pieces as f32, ((i as f32 + 1.35) / pieces as f32).min(1.0));
            let (p, q) = (point(s), point(e));
            let shade = lerp_rgb(deep, lit, 0.25 + 0.45 * h + 0.25 * s);
            let w = side * wide * (0.55 - 0.18 * s);
            let mid = p.lerp(q, 0.42);
            let n = (d + Vec3::Y * 0.7).normalize();
            let sway = |s: f32| (10.0 + 44.0 * s) as i8;
            b.part(sway(s)).blade(p, mid - w, mid + w, n, mul_rgb(shade, 0.75), shade, sway(s + 0.1));
            b.part(sway(s)).blade(mid + w, mid - w, q, n, shade, shade, sway(e));
        }
        b.part(0);
    }
    b.finish_raw()
}

/// Round bush of 1.3 m, with flowers or without.
fn bush(flowers: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (deep, lit) = if flowers { (srgb(0.12, 0.23, 0.09), srgb(0.34, 0.48, 0.20)) } else { (srgb(0.13, 0.20, 0.07), srgb(0.39, 0.45, 0.17)) };
    for k in 0..6 {
        let (h, a) = (hash2(k, 5 + flowers as i32), k as f32 * TURN);
        let out = if k == 0 { 0.0 } else { 0.55 + 0.2 * h };
        let r = 0.62 + 0.14 * h;
        clump(&mut b, v3(a.cos() * out, if k == 0 { 0.72 } else { 0.42 + 0.14 * h }, a.sin() * out), v3(r, r * 0.8, r), 44, 0.27, 1.0, k + 91 + flowers as i32 * 10, deep, lit);
    }
    if flowers {
        for k in 0..44 {
            let (h, g) = (hash2(k, 3), hash2(k, 9));
            let (a, up) = (k as f32 * TURN, 0.15 + 0.8 * h);
            let flat = (1.0 - up * up).sqrt();
            let n = v3(a.cos() * flat, up, a.sin() * flat).normalize();
            let p = n * v3(1.22, 0.90, 1.22) + Vec3::Y * 0.42;
            let color = [srgb(0.86, 0.40, 0.55), srgb(0.92, 0.72, 0.80), srgb(0.80, 0.28, 0.40)][(g * 2.99) as usize];
            let side = n.cross(Vec3::Y).normalize_or(Vec3::X) * 0.05;
            let up = side.cross(n).normalize() * 0.05;
            for (u, v) in [(side, up), (-side, -up)] {
                b.blade(p - u - v, p + u - v, p + u * 0.6 + v * 1.5, n, color, mul_rgb(color, 1.12), 20);
            }
        }
    }
    b.finish_raw()
}

/// Bulrushes of 2 m, to put at the edge of the water.
fn reeds() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (deep, lit) = (srgb(0.20, 0.26, 0.10), srgb(0.55, 0.58, 0.28));
    for k in 0..84 {
        let (h, g) = (hash2(k, 13), hash2(k, 29));
        let (a, out) = (k as f32 * TURN, 0.95 * ((k as f32 + 0.5) / 84.0).sqrt());
        let foot = v3(a.cos() * out, -0.25, a.sin() * out);
        let lean = v3((a + h * 3.0).cos(), 0.0, (a + h * 3.0).sin());
        let tall = 1.35 + 0.75 * g;
        let side = v3(-lean.z, 0.0, lean.x) * 0.030;
        let (mid, end) = (foot + Vec3::Y * tall * 0.6 + lean * 0.10, foot + Vec3::Y * tall + lean * (0.28 + 0.3 * h));
        let n = (Vec3::Y * 0.6 + lean).normalize();
        let shade = lerp_rgb(deep, lit, 0.35 + 0.5 * h);
        b.part(0).blade(foot - side, foot + side, mid, n, deep, shade, 22);
        b.part(22).blade(mid - side, mid + side, end, n, shade, lit, 46);
        if k % 9 == 0 {
            b.part(24).mat(MAT_BARK);
            b.cyl(foot + Vec3::Y * (tall + 0.02), foot + Vec3::Y * (tall + 0.26), 0.035, 0.03, 5, srgb(0.30, 0.19, 0.11));
            b.cyl(foot, foot + Vec3::Y * (tall + 0.04), 0.010, 0.010, 3, shade);
            b.mat(MAT_FOLIAGE);
        }
    }
    b.part(0);
    b.finish_raw()
}

/// Bark, what the saw left, and moss.
fn wood() -> (Rgb, Rgb, Rgb) {
    (srgb(0.33, 0.26, 0.19), srgb(0.63, 0.50, 0.34), srgb(0.25, 0.32, 0.13))
}

/// Trunk on the ground along x, 4 m, with moss on it. It gives cover to who lies or crouches.
fn log() -> MeshData {
    let (bark, cut, moss) = wood();
    let mut b = MeshBuilder::new(MAT_BARK);
    b.tube_c(&[(v3(-2.0, 0.34, 0.05), 0.37, bark), (v3(-0.8, 0.33, 0.0), 0.36, bark), (v3(0.7, 0.31, -0.04), 0.33, bark), (v3(2.0, 0.29, 0.05), 0.29, bark)], 11, false);
    for (x, y, r, s) in [(-2.0, 0.34, 0.37, -1.0), (2.0, 0.29, 0.29, 1.0)] {
        b.mat(MAT_WOOD);
        b.cyl(v3(x - 0.02 * s, y, 0.05), v3(x + 0.015 * s, y, 0.05), r * 0.93, r * 0.90, 11, cut);
        b.cyl(v3(x, y, 0.05), v3(x + 0.022 * s, y, 0.05), r * 0.42, r * 0.40, 9, mul_rgb(cut, 0.78));
    }
    b.mat(MAT_BARK);
    b.tube_c(&[(v3(-0.5, 0.5, 0.1), 0.11, bark), (v3(-0.75, 0.92, 0.42), 0.07, bark), (v3(-0.85, 1.12, 0.52), 0.05, bark)], 6, true);
    b.tube_c(&[(v3(1.0, 0.4, -0.15), 0.09, bark), (v3(1.25, 0.50, -0.62), 0.05, bark)], 6, true);
    b.mat(MAT_FOLIAGE);
    for k in 0..26 {
        let (h, g) = (hash2(k, 61), hash2(k, 67));
        let x = -1.7 + 3.2 * h;
        let a = (g - 0.5) * 1.3;
        let p = v3(x, 0.32 + a.cos() * 0.345, a.sin() * 0.345);
        leaf(&mut b, p, v3((k as f32 * TURN).cos(), 0.15, (k as f32 * TURN).sin()).normalize(), 0.20, 0.17, moss, mul_rgb(moss, 1.35), 2);
    }
    b.finish_raw()
}

/// What is left of a tree that was cut, 0.6 m.
fn stump() -> MeshData {
    let (bark, cut, _) = wood();
    let mut b = MeshBuilder::new(MAT_BARK);
    b.tube_c(&[(v3(0.0, -0.3, 0.0), 0.58, bark), (v3(0.0, 0.14, 0.0), 0.43, bark), (v3(0.0, 0.56, 0.0), 0.38, bark)], 12, false);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + 0.5 * hash2(k, 71);
        let d = v3(a.cos(), 0.0, a.sin());
        b.cyl(d * 0.26 + Vec3::Y * 0.26, d * (0.85 + 0.2 * hash2(k, 73)) - Vec3::Y * 0.14, 0.13, 0.05, 6, mul_rgb(bark, 0.92));
    }
    b.mat(MAT_WOOD);
    b.cyl(v3(0.0, 0.54, 0.0), v3(0.0, 0.585, 0.0), 0.37, 0.355, 12, cut);
    b.cyl(v3(0.03, 0.56, 0.0), v3(0.03, 0.592, 0.0), 0.20, 0.19, 10, mul_rgb(cut, 0.80));
    b.cyl(v3(0.03, 0.56, 0.0), v3(0.03, 0.598, 0.0), 0.08, 0.07, 8, mul_rgb(cut, 0.62));
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_get_lighter_with_the_distance_and_keep_their_size() {
        let size = |m: &MeshData| m.vertices.iter().fold((0f32, 0f32), |(y, r), v| (y.max(v.position[1]), r.max(v.position[0].hypot(v.position[2]))));
        for kind in 0..TREES.len() {
            let levels = [0, 1, 2].map(|l| tree(kind, l));
            let tris = levels.each_ref().map(|m| m.indices.len() / 3);
            println!("{:?}: {tris:?} {:?}", TREES[kind], size(&levels[1]));
            assert!(tris[0] < 4600 && tris[1] < 2000 && tris[2] < 1000 && tris[2] * 3 < tris[0]);
            for far in &levels[1..] {
                let ((y, r), (fy, fr)) = (size(&levels[0]), size(far));
                assert!((y - fy).abs() < 0.8 && (r - fr).abs() < 0.8);
            }
        }
    }
}
