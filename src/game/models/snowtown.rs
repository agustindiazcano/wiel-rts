//! SNOW TOWN: snow with its streets, and a frozen lake whose ice lets the bottom show. The feet are at
//! height 0 everywhere, also on the ice: only the mesh goes down to the bottom. The layout of the town
//! is in `world/snowtown.rs`.

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

use super::kits::MAT_GLASS;

const SIZE: f32 = 224.0;
/// Center of the lake and its radius, before the bends of its shore.
pub const LAKE: (Vec2, f32) = (Vec2::new(41.0, 32.0), 23.0);
/// Meters from the ice to the bottom, and how deep the sheet is under the feet.
pub const DEPTH: f32 = 2.6;
const ICE: f32 = -0.03;
/// Half width of the street along Z and of the one along X, and where that one is.
pub const MAIN: f32 = 5.0;
pub const CROSS: f32 = 4.5;
pub const CROSS_Z: f32 = -8.0;
/// The hills around start past the last houses.
const RIM: f32 = 80.0;
pub const MAX_HEIGHT: f32 = 9.0;

/// 0 in the middle of the lake and 1 on its shore.
pub fn lake(x: f32, z: f32) -> f32 {
    let d = Vec2::new(x, z) - LAKE.0;
    let a = d.y.atan2(d.x);
    d.length() / (LAKE.1 * (1.0 + 0.09 * (a * 2.0 + 0.6).sin() + 0.06 * (a * 3.0 - 1.1).sin() + 0.03 * (a * 7.0).cos()))
}

/// Meters to the closest street, negative on it.
pub fn street_gap(x: f32, z: f32) -> f32 {
    (x.abs() - MAIN).min((z - CROSS_Z).abs() - CROSS)
}

pub fn height(x: f32, z: f32) -> f32 {
    let r = x.abs().max(z.abs());
    if r <= RIM {
        return 0.0;
    }
    // The streets leave between the hills
    let hill = 7.0 + 2.0 * (x * 0.06).sin() * (z * 0.05).cos();
    hill * smooth(RIM, 108.0, r) * (0.15 + 0.85 * smooth(2.0, 16.0, street_gap(x, z)))
}

/// What an explosion throws up here: snow, or nothing on the ice.
pub fn soil(x: f32, z: f32) -> Option<[u8; 3]> {
    (lake(x, z) > 1.0).then_some([150, 160, 172])
}

fn bottom(x: f32, z: f32) -> f32 {
    let l = lake(x, z);
    -(DEPTH + 0.35 * (x * 0.5).sin() * (z * 0.43).cos()) * smooth(1.0, 0.62, l)
}

pub fn ground() -> MeshData {
    let (snow, blue) = (srgb(0.88, 0.90, 0.94), srgb(0.68, 0.77, 0.87));
    let (packed, slush) = (srgb(0.66, 0.67, 0.69), srgb(0.44, 0.42, 0.40));
    let (gravel, deep) = (srgb(0.42, 0.44, 0.40), srgb(0.05, 0.17, 0.22));
    let mut mesh = grid(SIZE, MAT_SNOW, |x, z| height(x, z) + bottom(x, z), |x, y, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let (n1, n2) = (fbm3(p * 0.09 + Vec3::splat(4.0), 4), fbm3(p * 0.6, 3));
        let mut c = lerp_rgb(snow, blue, smooth(0.46, 0.68, n1) * 0.45 + smooth(0.99, 0.90, n.y) * 0.35);
        let gap = street_gap(x, z) + (n2 - 0.5) * 2.4;
        c = lerp_rgb(c, lerp_rgb(packed, slush, smooth(0.42, 0.66, fbm3(p * 0.25 + Vec3::splat(9.0), 3)) * 0.8), smooth(0.4, -1.2, gap));
        if lake(x, z) < 1.0 {
            // The water takes the light of what is under it
            c = lerp_rgb(c, lerp_rgb(gravel, deep, smooth(-0.3, -DEPTH, y)), smooth(1.0, 0.93, lake(x, z)));
        }
        mul_rgb(c, 0.90 + 0.18 * n2)
    });
    for v in mesh.vertices.iter_mut().filter(|v| lake(v.position[0], v.position[2]) < 0.95) {
        v.color[3] = MAT_TERRAIN;
    }
    mesh
}

/// The sheet of ice: clear, so the bottom shows through it.
pub fn ice() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GLASS);
    let clear = [0.34, 0.52, 0.62];
    let edge = |k: usize, t: f32| {
        let d = Vec2::from_angle(k as f32 / 64.0 * std::f32::consts::TAU);
        // The shore along this direction, a bit under the snow
        let unit = lake(LAKE.0.x + d.x, LAKE.0.y + d.y);
        let p = LAKE.0 + d * (1.04 * t / unit);
        v3(p.x, ICE, p.y)
    };
    for k in 0..64 {
        for ring in 0..4 {
            let (t0, t1) = (ring as f32 * 0.25, (ring + 1) as f32 * 0.25);
            b.quad([edge(k, t0.max(0.001)), edge(k, t1), edge(k + 1, t1), edge(k + 1, t0.max(0.001))], clear, Vec3::Y);
        }
    }
    b.finish_raw()
}

/// What makes the ice look thick: cracks that go down into it, bubbles, snow that the wind left on it and stones at
/// the bottom. And the marks of the wheels on the streets.
pub fn detail() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let white = srgb(0.80, 0.90, 0.96);
    let on = |p: Vec2, l: f32| lake(p.x, p.y) < l;
    let spot = |k: i32, reach: f32| LAKE.0 + Vec2::from_angle(hash2(k, 3) * std::f32::consts::TAU) * hash2(k, 8).sqrt() * LAKE.1 * reach;
    // Each crack is a curtain that starts on the surface; its branches are shorter
    for k in 0..26 {
        let (mut p, mut a) = (spot(k, 0.8), hash2(k, 21) * std::f32::consts::TAU);
        let steps = if k % 3 == 0 { 16 } else { 7 };
        let deep = 0.05 + 0.16 * hash2(k, 5);
        for i in 0..steps {
            a += (hash2(k * 31 + i, 17) - 0.5) * 1.1;
            let q = p + Vec2::from_angle(a) * (0.7 + 0.9 * hash2(k, i));
            if !on(q, 0.96) {
                break;
            }
            let lean = Vec2::from_angle(a + 1.57) * (hash2(k, i + 50) - 0.5) * 0.3;
            let end = 1.0 - i as f32 / steps as f32;
            let (y, low) = (ICE - 0.02, ICE - 0.02 - deep * (0.3 + 0.7 * end));
            let quad = [v3(p.x, y, p.y), v3(q.x, y, q.y), v3(q.x + lean.x, low, q.y + lean.y), v3(p.x + lean.x, low, p.y + lean.y)];
            let n = Vec2::from_angle(a + 1.57);
            for s in [1.0, -1.0] {
                b.quad(quad, mul_rgb(white, 0.40 + 0.20 * end), v3(n.x * s, 0.2, n.y * s));
            }
            let w = n * (0.012 + 0.02 * end);
            b.quad([v3(p.x - w.x, 0.0 + ICE + 0.004, p.y - w.y), v3(q.x - w.x, ICE + 0.004, q.y - w.y), v3(q.x + w.x, ICE + 0.004, q.y + w.y), v3(p.x + w.x, ICE + 0.004, p.y + w.y)], white, Vec3::Y);
            p = q;
        }
    }
    // Bubbles, in columns
    for k in 0..90 {
        let p = spot(k + 100, 0.85);
        for i in 0..3 {
            let r = 0.03 + 0.08 * hash2(k, i + 40);
            b.blob(v3(p.x + 0.12 * i as f32 * (hash2(k, i) - 0.5), ICE - 0.08 - 0.16 * i as f32, p.y), v3(r, r * 0.22, r), 2.0, Quat::IDENTITY, 6, white);
        }
    }
    b.mat(MAT_ROCK);
    for k in 0..46 {
        let p = spot(k + 300, 0.9);
        let r = 0.18 + 0.55 * hash2(k, 60) * hash2(k, 61);
        b.blob(v3(p.x, bottom(p.x, p.y), p.y), v3(r, r * 0.6, r * 0.85), 2.4, Quat::from_rotation_y(k as f32), 7, mul_rgb(srgb(0.24, 0.33, 0.35), 0.5 + 0.5 * hash2(k, 62)));
    }
    b.mat(MAT_SNOW);
    let snow = srgb(0.88, 0.90, 0.94);
    for k in 0..30 {
        let p = spot(k + 500, 0.98);
        let r = 0.7 + 2.3 * hash2(k, 70);
        b.blob(v3(p.x, ICE, p.y), v3(r, 0.03 + 0.012 * r, r * (0.35 + 0.3 * hash2(k, 71))), 2.0, Quat::from_rotation_y(0.5 + 0.5 * hash2(k, 72)), 18, snow);
    }
    // Ruts of the wheels
    let mark = mul_rgb(srgb(0.50, 0.50, 0.51), 0.8);
    for (along_z, c) in [(true, -2.6f32), (true, -1.0), (true, 1.1), (true, 2.7), (false, CROSS_Z - 2.3), (false, CROSS_Z - 0.8), (false, CROSS_Z + 0.9), (false, CROSS_Z + 2.4)] {
        let bend = |u: f32| c + 0.28 * (u * 0.11 + c).sin() + 0.10 * (u * 0.31).sin();
        for i in 0..75 {
            let (u, e) = (-75.0 + i as f32 * 2.0, -73.0 + i as f32 * 2.0);
            let at = |u: f32, w: f32| if along_z { v3(bend(u) + w, 0.012, u) } else { v3(u, 0.014, bend(u) + w) };
            b.quad([at(u, -0.13), at(e, -0.13), at(e, 0.13), at(u, 0.13)], mul_rgb(mark, 0.9 + 0.2 * hash2(i, c as i32)), Vec3::Y);
        }
    }
    b.finish_raw()
}
