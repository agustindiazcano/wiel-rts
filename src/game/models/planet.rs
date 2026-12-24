//! Planet of TERRAFORMATION: ground, plants, crystals and the hive.

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;

pub const HALF: f32 = 660.0;
pub const MAX_HEIGHT: f32 = 9.5;
/// Where the big ship lands, the colony, the refinery and the middle of the hive.
pub const LANDING: Vec2 = Vec2::new(0.0, -40.0);
pub const COLONY: Vec2 = Vec2::new(-30.0, -240.0);
pub const REFINERY: Vec2 = Vec2::new(250.0, -150.0);
pub const HIVE: Vec2 = Vec2::new(-40.0, 330.0);
const LEVEL: [(Vec2, f32); 4] = [(LANDING, 96.0), (COLONY, 92.0), (REFINERY, 86.0), (HIVE, 136.0)];

fn wild(x: f32, z: f32) -> f32 {
    let mut open = 1.0f32;
    for (c, r) in LEVEL {
        let d2 = (x - c.x).powi(2) + (z - c.y).powi(2);
        let far = r + 54.0;
        if d2 < far * far {
            let t = ((d2.sqrt() - r) / 54.0).max(0.0);
            open = open.min(t * t * (3.0 - 2.0 * t));
        }
    }
    open
}

pub fn height(x: f32, z: f32) -> f32 {
    let k = wild(x, z);
    if k <= 0.0 {
        return 0.0;
    }
    let ridge = 1.0 - (x * 0.012 + (z * 0.009).sin() * 1.8).sin().powi(2);
    let swell = (x * 0.0071 + z * 0.0093 + 0.4).sin();
    let folds = (x * 0.027 - z * 0.022).sin() * (z * 0.024 + 1.0).cos();
    k * (2.6 + ridge * 3.0 + swell * 1.9 + folds * 1.1)
}

/// How much of the ground the hive covers with its secretion, from 0 to 1.
fn creep(x: f32, z: f32, n: f32) -> f32 {
    let d = Vec2::new(x, z).distance(HIVE) + (n - 0.5) * 90.0;
    smooth(200.0, 122.0, d)
}

pub fn paint(x: f32, y: f32, z: f32, _: Vec3) -> Rgb {
    let (basalt, ash, rust, moss) = (srgb(0.33, 0.34, 0.37), srgb(0.54, 0.51, 0.48), srgb(0.46, 0.31, 0.25), srgb(0.24, 0.38, 0.34));
    let p = Vec3::new(x, 0.0, z);
    let n1 = fbm3(p * 0.013 + Vec3::splat(8.0), 4);
    let n2 = fbm3(p * 0.19, 3);
    let n3 = fbm3(p * 0.022 + Vec3::splat(60.0), 3);
    let mut c = lerp_rgb(basalt, ash, smooth(0.42, 0.64, n1 + (n2 - 0.5) * 0.2));
    c = lerp_rgb(c, rust, smooth(0.55, 0.68, n3) * 0.7);
    // What the terraforming has brought to life, around the colony
    let green = smooth(330.0, 60.0, Vec2::new(x, z).distance(COLONY)) * smooth(0.40, 0.58, fbm3(p * 0.05 + Vec3::splat(17.0), 3));
    c = lerp_rgb(c, moss, green * 0.75);
    c = lerp_rgb(c, ash, smooth(4.5, 8.0, y) * 0.35);
    let w = p + Vec3::new(fbm3(p * 0.06, 3), 0.0, fbm3(p * 0.06 + Vec3::splat(40.0), 3)) * 26.0;
    let vein = (1.0 - (fbm3(w * 0.045, 3) - 0.5).abs() * 8.0).clamp(0.0, 1.0);
    let k = creep(x, z, fbm3(p * 0.03, 3));
    c = lerp_rgb(c, lerp_rgb(srgb(0.20, 0.17, 0.20), srgb(0.31, 0.22, 0.25), vein), k * (0.62 + 0.38 * vein));
    // Burnt ground under the ships
    let pad = Vec2::new(x, z).distance(LANDING);
    c = lerp_rgb(c, srgb(0.17, 0.16, 0.16), smooth(30.0, 12.0, pad + (n2 - 0.5) * 14.0) * 0.8);
    mul_rgb(c, 0.78 + 0.44 * n2)
}

/// Plant of 7 m: a bent stalk with a wide cap that glows underneath.
pub fn cap_tree() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let (stalk, cap, glow) = (srgb(0.42, 0.40, 0.44), srgb(0.42, 0.24, 0.38), [0.20, 0.85, 0.80]);
    let at = |t: f32| v3((t * 2.0).sin() * 0.7, t * 6.2 - 0.2, (t * 1.4).sin() * 0.3);
    b.tube_c(&(0..=9).map(|k| { let t = k as f32 / 9.0; (at(t), 0.42 * (1.0 - t).powi(2) + 0.17, stalk) }).collect::<Vec<_>>(), 12, true);
    let top = at(1.0);
    let ring = |r: f32, y: f32| -> Vec<Vec3> {
        (0..26).map(|k| { let a = k as f32 / 26.0 * TAU; let w = 1.0 + 0.09 * (a * 5.0).sin(); top + v3(a.cos() * r * w, y, a.sin() * r * w) }).collect()
    };
    let m = b.mark();
    b.skin(&[ring(2.5, -0.55), ring(2.35, -0.10), ring(1.8, 0.35), ring(1.0, 0.68), ring(0.01, 0.80)], true, false, cap);
    b.paint(m, |p, _, c| lerp_rgb(c, srgb(0.70, 0.56, 0.52), smooth(0.62, 0.72, noise3(p * 2.6))));
    b.skin(&[ring(0.15, -0.35), ring(1.2, -0.28), ring(2.5, -0.55)], true, false, mul_rgb(cap, 0.5));
    b.mat(MAT_GLOW);
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let d = v3(a.cos(), 0.0, a.sin());
        b.cyl(top + d * 2.0 - Vec3::Y * 0.46, top + d * 2.0 - Vec3::Y * (0.75 + 0.5 * hash2(k, 2)), 0.028, 0.045, 5, glow);
    }
    b.finish()
}

/// Low plants: curled fronds with lit tips.
pub fn frond() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    for k in 0..11 {
        let a = k as f32 * 2.399;
        let (h, d) = (0.55 + 0.75 * hash2(k, 4), v3(a.cos(), 0.0, a.sin()));
        let pts: Vec<Vec3> = (0..=7).map(|i| { let t = i as f32 / 7.0; d * (0.08 + 0.55 * t * t) + Vec3::Y * (h * (t * 2.2).sin()) }).collect();
        b.mat(MAT_SKIN);
        b.tube(&pts, 0.055, 0.014, 6, srgb(0.27, 0.42, 0.40));
        b.mat(MAT_GLOW);
        b.blob(pts[7], Vec3::splat(0.045), 2.0, Quat::IDENTITY, 6, [0.25, 0.90, 0.75]);
    }
    b.finish()
}

/// Cluster of crystals, 2.5 m high.
pub fn crystal() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (deep, lit) = (srgb(0.20, 0.34, 0.52), srgb(0.48, 0.74, 0.86));
    for k in 0..9 {
        let a = k as f32 * 2.399;
        let r = if k == 0 { 0.0 } else { 0.25 + 0.5 * hash2(k, 1) };
        let h = if k == 0 { 2.6 } else { 0.7 + 1.3 * hash2(k, 5) };
        let base = v3(a.cos() * r, -0.15, a.sin() * r);
        let dir = (Vec3::Y + v3(a.cos(), 0.0, a.sin()) * r * 0.9).normalize();
        let w = 0.10 + h * 0.075;
        let col = lerp_rgb(deep, lit, hash2(k, 8));
        b.cyl(base, base + dir * h * 0.82, w * 0.85, w, 6, col);
        b.cyl(base + dir * h * 0.82, base + dir * h, w, 0.004, 6, lerp_rgb(col, lit, 0.6));
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.12, 0.0), v3(0.42, 0.14, 0.42), 2.0, Quat::IDENTITY, 10, [0.18, 0.55, 0.95]);
    b.finish()
}

/// Side of the cells of the hive and height of its walls.
pub const CELL: f32 = 8.0;
pub const HIVE_WALL: f32 = 5.6;
const FLESH: Rgb = [0.080, 0.060, 0.068];
const BONE: Rgb = [0.200, 0.150, 0.135];

/// Solid cell of the hive: ribbed flesh on the four sides.
pub fn hive_block() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let m = b.mark();
    let half = CELL * 0.5;
    // Square column, dense enough to be carved
    let rows: Vec<Vec<Vec3>> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            (0..64)
                .map(|k| {
                    let (s, u) = (k / 16, (k % 16) as f32 / 16.0 * 2.0 - 1.0);
                    let q = Quat::from_rotation_y(-(s as f32) * TAU / 4.0);
                    let bulge = 1.0 - 0.055 * (t * 3.14).sin();
                    q * v3(half * bulge, 0.0, u * half * bulge) + Vec3::Y * (t * (HIVE_WALL + 0.3) - 0.2)
                })
                .collect()
        })
        .collect();
    b.skin(&rows, true, true, FLESH);
    b.sculpt(m, |p, n| {
        // Kept level at the edges, so neighbours close the wall.
        let edge = smooth(half, half - 1.0, p.x.abs().min(p.z.abs()));
        let ribs = ((p.x + p.z) * 2.6 + (p.y * 0.9).sin() * 0.8).sin();
        p + n * ((fbm3(p * 0.8, 3) - 0.5) * 0.9 + ribs * 0.12) * edge
    });
    b.paint(m, |p, _, c| lerp_rgb(c, BONE, smooth(0.35, 0.95, ((p.x + p.z) * 2.6 + (p.y * 0.9).sin() * 0.8).sin()) * 0.75));
    // Seen from above once the roof is hidden
    let top = b.mark();
    let lid: Vec<Vec<Vec3>> = (0..=10)
        .map(|i| (0..=10).map(|k| {
            let (x, z) = (-half + k as f32 * CELL / 10.0, -half + i as f32 * CELL / 10.0);
            let dome = (1.0 - (x / half).powi(2)) * (1.0 - (z / half).powi(2));
            v3(x, HIVE_WALL + 0.1 + dome * (0.5 + fbm3(v3(x, 3.0, z) * 0.8, 3) * 1.2), z)
        }).collect())
        .collect();
    b.skin(&lid, false, true, FLESH);
    b.paint(top, |p, _, c| lerp_rgb(c, BONE, smooth(0.5, 0.75, fbm3(p * 1.1, 3)) * 0.6));
    for s in 0..4 {
        let q = Quat::from_rotation_y(s as f32 * TAU / 4.0);
        for k in 0..3 {
            let x = -2.6 + k as f32 * 2.6 + hash2(k, s) * 0.7;
            let pts: Vec<Vec3> = (0..=8).map(|i| { let t = i as f32 / 8.0; q * v3(x + (t * 5.0 + k as f32).sin() * 0.45, t * HIVE_WALL, half + 0.05 + 0.18 * (t * 3.14).sin()) }).collect();
            b.tube(&pts, 0.21, 0.13, 8, lerp_rgb(FLESH, BONE, 0.4));
        }
    }
    b.finish()
}

/// Roof over one cell. It domes a little, with drops hanging inside and lit pores.
pub fn hive_roof() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let half = CELL * 0.5;
    for (lift, flip) in [(1.7f32, true), (0.0, false)] {
        let m = b.mark();
        let rows: Vec<Vec<Vec3>> = (0..=12)
            .map(|i| (0..=12).map(|k| {
                let (x, z) = (-half + k as f32 * CELL / 12.0, -half + i as f32 * CELL / 12.0);
                let dome = (1.0 - (x / half).powi(2)) * (1.0 - (z / half).powi(2));
                v3(x, HIVE_WALL + dome * lift + (fbm3(v3(x, lift, z) * 0.7, 3) - 0.5) * dome * 1.5 + if lift > 0.0 { 0.35 } else { 0.0 }, z)
            }).collect())
            .collect();
        b.skin(&rows, false, flip, FLESH);
        b.paint(m, |p, _, c| lerp_rgb(c, BONE, smooth(0.5, 0.75, fbm3(p * 1.1, 3)) * 0.7));
    }
    for k in 0..6 {
        let (x, z) = ((hash2(k, 1) - 0.5) * 6.0, (hash2(k, 2) - 0.5) * 6.0);
        b.cyl(v3(x, HIVE_WALL + 0.3, z), v3(x, HIVE_WALL - 0.5 - 1.1 * hash2(k, 3), z), 0.17, 0.012, 7, BONE);
    }
    b.mat(MAT_GLOW);
    for k in 0..3 {
        let (x, z) = ((hash2(k, 11) - 0.5) * 5.0, (hash2(k, 12) - 0.5) * 5.0);
        b.blob(v3(x, HIVE_WALL - 0.02, z), v3(0.20, 0.07, 0.20), 2.0, Quat::IDENTITY, 8, [0.95, 0.40, 0.12]);
    }
    b.finish()
}

/// Mouth of the hive: ribs that arch over an 8 m wide way, seen along Z.
pub fn hive_mouth() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    for k in 0..6 {
        let z = k as f32 * 1.5 - 3.6;
        let w = 5.2 - 0.12 * k as f32;
        let m = b.mark();
        let path: Vec<(Vec3, f32, Rgb)> = (0..=18)
            .map(|i| {
                let a = std::f32::consts::PI * i as f32 / 18.0;
                (v3(-a.cos() * w, a.sin().max(0.0).powf(0.7) * (7.4 - 0.25 * k as f32) - 0.2, z - a.sin() * 0.9), 0.62 - 0.26 * a.sin(), lerp_rgb(FLESH, BONE, 0.55))
            })
            .collect();
        b.tube_c(&path, 10, true);
        b.sculpt(m, |p, n| p + n * (fbm3(p * 1.6, 3) - 0.5) * 0.4);
    }
    for k in 0..7 {
        let x = -3.0 + k as f32;
        let y = 7.2 * (1.0 - (x / 5.6).powi(2)).powf(0.4) - 0.3;
        b.cyl(v3(x, y, -4.4), v3(x * 0.92, y - 1.1 - 0.5 * hash2(k, 6), -4.8), 0.18, 0.01, 7, srgb(0.70, 0.62, 0.50));
    }
    b.finish()
}
