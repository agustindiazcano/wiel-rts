//! Red desert: ground, sandstone mesas, cactus and what is left of a town on the highway.

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;

/// Half side of the square that can be walked.
pub const HALF: f32 = 440.0;
pub const MAX_HEIGHT: f32 = 6.5;
/// Line of the highway, which runs along Z, and its half width.
pub const ROAD_X: f32 = 86.0;
pub const ROAD_W: f32 = 4.4;
/// Middle of the ghost town, the mine and the air strip.
pub const TOWN: Vec2 = Vec2::new(120.0, -176.0);
pub const MINE: Vec2 = Vec2::new(-226.0, 128.0);
pub const STRIP: Vec2 = Vec2::new(-210.0, -210.0);
/// Level places: middle and radius.
const LEVEL: [(Vec2, f32); 4] = [(Vec2::ZERO, 92.0), (TOWN, 74.0), (MINE, 64.0), (STRIP, 88.0)];

/// How level the ground is: 0 on the sites, 1 in the open.
fn wild(x: f32, z: f32) -> f32 {
    let mut open = 1.0f32;
    for (c, r) in LEVEL {
        let d2 = (x - c.x).powi(2) + (z - c.y).powi(2);
        let far = r + 46.0;
        if d2 < far * far {
            let t = ((d2.sqrt() - r) / 46.0).max(0.0);
            open = open.min(t * t * (3.0 - 2.0 * t));
        }
    }
    let t = (((x - ROAD_X).abs() - 9.0) / 30.0).clamp(0.0, 1.0);
    open * t * t * (3.0 - 2.0 * t)
}

pub fn height(x: f32, z: f32) -> f32 {
    let k = wild(x, z);
    if k <= 0.0 {
        return 0.0;
    }
    let dunes = (x * 0.021 + (z * 0.013).sin() * 1.4).sin() * (z * 0.017 + 0.6).cos();
    let swell = (x * 0.0083 - z * 0.0061 + 1.1).sin();
    let ripple = (x * 0.052 + z * 0.047).sin() * 0.22;
    // Always over zero, so the sites are hollows between low hills.
    k * (2.55 + dunes * 1.35 + swell * 1.30 + ripple)
}

pub fn on_road(x: f32) -> bool {
    (x - ROAD_X).abs() < ROAD_W + 1.0
}

pub fn paint(x: f32, y: f32, z: f32, _: Vec3) -> Rgb {
    let (red, sand, pale) = (srgb(0.62, 0.36, 0.23), srgb(0.76, 0.55, 0.37), srgb(0.84, 0.70, 0.52));
    let p = Vec3::new(x, 0.0, z);
    let n1 = fbm3(p * 0.017 + Vec3::splat(4.0), 4);
    let n2 = fbm3(p * 0.21, 3);
    let mut c = lerp_rgb(red, sand, smooth(0.36, 0.62, n1 + (n2 - 0.5) * 0.25));
    // Dry washes: pale silt along the low ground
    let wash = (fbm3(p * 0.009 + Vec3::splat(31.0), 3) - 0.5).abs();
    c = lerp_rgb(c, pale, smooth(0.030, 0.006, wash) * 0.75);
    c = lerp_rgb(c, sand, smooth(2.5, 5.5, y) * 0.4);
    // Packed earth of the camp and the tracks that leave it for the road, the town and the mine
    let (camp, r) = (srgb(0.66, 0.50, 0.37), (x * x + z * z).sqrt());
    c = lerp_rgb(c, camp, smooth(60.0, 38.0, r + (n2 - 0.5) * 22.0) * 0.75);
    let track = |a: Vec2, b: Vec2| {
        let (q, d) = (Vec2::new(x, z) - a, b - a);
        (q - d * (q.dot(d) / d.length_squared()).clamp(0.0, 1.0)).length()
    };
    let near = track(Vec2::ZERO, Vec2::new(ROAD_X, 0.0)).min(track(Vec2::ZERO, MINE)).min(track(MINE, STRIP));
    c = lerp_rgb(c, camp, smooth(5.2, 2.4, near + (n2 - 0.5) * 2.0) * 0.8);
    let road = (x - ROAD_X).abs();
    c = lerp_rgb(c, pale, smooth(8.5, 5.0, road + (n2 - 0.5) * 3.0) * 0.5);
    mul_rgb(c, 0.80 + 0.40 * n2)
}

/// Layers of the sandstone, by height.
fn strata(y: f32, x: f32, z: f32) -> Rgb {
    let bands = [srgb(0.60, 0.31, 0.20), srgb(0.74, 0.46, 0.30), srgb(0.55, 0.27, 0.18), srgb(0.82, 0.62, 0.45), srgb(0.66, 0.37, 0.24)];
    let t = (y * 0.42 + fbm3(v3(x * 0.05, y * 0.1, z * 0.05), 3) * 2.4).max(0.0);
    let k = t as usize;
    lerp_rgb(bands[k % 5], bands[(k + 1) % 5], smooth(0.55, 1.0, t.fract()))
}

/// Table mountain of `radius` at the foot of its wall, over a skirt of rubble.
fn table(radius: f32, height: f32, seed: f32, rows: usize, cols: usize) -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    let m = b.mark();
    // Profile: skirt, wall with ledges, rounded edge and flat top
    let profile = |t: f32| -> (f32, f32) {
        if t < 0.24 {
            let s = t / 0.24;
            (1.42 - 0.40 * s.powf(0.7), 0.30 * s.powf(1.3))
        } else if t < 0.82 {
            let s = (t - 0.24) / 0.58;
            (1.02 - 0.14 * s - 0.035 * (s * 4.0).floor() / 4.0, 0.30 + 0.66 * s)
        } else {
            let s = (t - 0.82) / 0.18;
            (0.86 * (1.0 - s * s) + 0.001, 0.96 + 0.05 * s.sqrt())
        }
    };
    let ring: Vec<Vec<Vec3>> = (0..=rows)
        .map(|i| {
            let (r, y) = profile(i as f32 / rows as f32);
            (0..cols)
                .map(|k| {
                    let a = k as f32 / cols as f32 * TAU;
                    let d = v3(a.cos(), 0.0, a.sin());
                    let lobes = 1.0 + 0.30 * (fbm3(d * 1.7 + Vec3::splat(seed), 3) - 0.5) + 0.13 * (fbm3(d * 7.0 + v3(0.0, y * 1.2, seed), 3) - 0.5);
                    d * radius * r * lobes + Vec3::Y * (y * height - 0.6)
                })
                .collect()
        })
        .collect();
    b.skin(&ring, true, false, [1.0; 3]);
    b.paint(m, |p, n, _| {
        let rock = strata(p.y, p.x, p.z);
        let sand = srgb(0.72, 0.48, 0.32);
        let k = smooth(0.72, 0.95, n.y).max(smooth(0.30, 0.12, p.y / height) * 0.55);
        mul_rgb(lerp_rgb(rock, sand, k), 0.78 + 0.44 * fbm3(p * 0.35, 3))
    });
    b.finish()
}

pub const MESA_R: f32 = 40.0;
pub const BUTTE_R: f32 = 11.0;

pub fn mesa() -> MeshData {
    table(MESA_R, 38.0, 3.0, 22, 72)
}

pub fn butte() -> MeshData {
    table(BUTTE_R, 34.0, 11.0, 22, 40)
}

/// Rock window: two legs and the span.
pub fn rock_arch() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    let m = b.mark();
    let path: Vec<(Vec3, f32, Rgb)> = (0..=22)
        .map(|k| {
            let t = k as f32 / 22.0;
            let a = std::f32::consts::PI * t;
            let r = 2.5 + 1.7 * (2.0 * t - 1.0).abs().powi(3);
            (v3(-a.cos() * 9.5, a.sin() * 12.5 - 0.8, (t * 5.0).sin() * 0.8), r, [1.0; 3])
        })
        .collect();
    b.tube_c(&path, 18, true);
    b.sculpt(m, |p, n| p + n * ((fbm3(p * 0.42, 4) - 0.5) * 2.4));
    b.paint(m, |p, n, _| mul_rgb(lerp_rgb(strata(p.y + 9.0, p.x, p.z), srgb(0.74, 0.50, 0.34), smooth(0.75, 0.95, n.y) * 0.6), 0.8 + 0.4 * fbm3(p * 0.7, 3)));
    b.finish_grounded()
}

/// Boulder of red sandstone, about 3 m wide.
pub fn boulder() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    for (c, r, s) in [(v3(0.0, 0.7, 0.0), v3(1.55, 1.15, 1.25), 2.0f32), (v3(1.3, 0.25, 0.7), v3(0.62, 0.44, 0.55), 6.0)] {
        let m = b.mark();
        b.blob(c, r, 2.8, Quat::from_rotation_y(s), 18, [1.0; 3]);
        b.sculpt(m, |p, n| {
            let q = noise3(p * 1.1 + Vec3::splat(s));
            p + n * (((q * 4.0).round() / 4.0 - 0.5) * 0.55 + (fbm3(p * 2.4, 3) - 0.5) * 0.25)
        });
        b.paint(m, |p, _, _| mul_rgb(strata(p.y * 2.0 + s, p.x * 3.0, p.z * 3.0), 0.8 + 0.4 * fbm3(p * 2.0, 3)));
    }
    b.finish_grounded()
}

/// Ribbed column of a cactus along a path.
fn ribbed(b: &mut MeshBuilder, path: &[Vec3], r: f32, col: Rgb) {
    let rows: Vec<Vec<Vec3>> = path
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let next = if i + 1 < path.len() { path[i + 1] - *p } else { *p - path[i - 1] };
            let q = Quat::from_rotation_arc(Vec3::Y, next.normalize());
            let end = (path.len() - 1 - i) as f32;
            let k = if end < 2.0 { [0.05, 0.72, 1.0][end as usize] } else { 1.0 };
            (0..24)
                .map(|s| {
                    let a = s as f32 / 24.0 * TAU;
                    let rib = if s % 2 == 0 { 1.0 } else { 0.80 };
                    *p + q * v3(a.cos(), 0.0, a.sin()) * r * k * rib
                })
                .collect()
        })
        .collect();
    b.skin(&rows, true, false, col);
}

/// Saguaro of 6 m with two arms.
pub fn saguaro() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let green = srgb(0.36, 0.47, 0.27);
    let m = b.mark();
    ribbed(&mut b, &(0..=14).map(|k| v3(0.06 * (k as f32 * 0.5).sin(), k as f32 * 0.43 - 0.1, 0.0)).collect::<Vec<_>>(), 0.27, green);
    for (s, y, up) in [(-1.0f32, 2.1f32, 2.3f32), (1.0, 2.9, 1.7)] {
        let mut arm = vec![v3(s * 0.16, y, 0.0), v3(s * 0.50, y + 0.02, 0.0), v3(s * 0.78, y + 0.16, 0.0), v3(s * 0.88, y + 0.45, 0.0)];
        arm.extend((1..=5).map(|k| v3(s * 0.90, y + 0.45 + up * k as f32 / 5.0, 0.0)));
        ribbed(&mut b, &arm, 0.19, green);
    }
    b.paint(m, |p, _, c| mul_rgb(lerp_rgb(c, srgb(0.52, 0.46, 0.30), smooth(1.0, 0.0, p.y) * 0.6), 0.8 + 0.4 * noise3(p * 6.0)));
    b.finish_grounded()
}

/// Dry bush: thin branches in a ball.
pub fn sagebrush() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (base, tip) = (srgb(0.42, 0.36, 0.24), srgb(0.60, 0.60, 0.42));
    for k in 0..64 {
        let (h, g) = (hash2(k, 3), hash2(k, 9));
        let a = k as f32 * 2.399;
        let up = 0.25 + 0.75 * h;
        let d = v3(a.cos() * (1.0 - up * 0.6), up, a.sin() * (1.0 - up * 0.6)).normalize();
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * (0.035 + 0.03 * g);
        let end = d * (0.42 + 0.36 * g);
        let n = (d + Vec3::Y * 0.6).normalize();
        b.blade(d * 0.06 - side, d * 0.06 + side, end, n, base, tip, 0);
        let q = end * 0.62;
        let e = (d + side.normalize_or(Vec3::X) * 0.7).normalize();
        b.blade(q - side * 0.7, q + side * 0.7, q + e * 0.30, n, base, tip, 0);
    }
    b.finish_raw()
}

/// Agave: thick leaves around a stalk with dry flowers.
pub fn yucca() -> MeshData {
    let mut b = MeshBuilder::new(MAT_FOLIAGE);
    let (base, tip) = (srgb(0.40, 0.48, 0.34), srgb(0.66, 0.68, 0.46));
    for k in 0..34 {
        let a = k as f32 * 2.399;
        let up = 0.18 + 0.80 * (k as f32 / 34.0);
        let d = v3(a.cos() * (1.0 - up * 0.75), up, a.sin() * (1.0 - up * 0.75)).normalize();
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * 0.055;
        b.blade(d * 0.08 - side, d * 0.08 + side, d * 0.92, (d + Vec3::Y).normalize(), base, tip, 0);
    }
    b.mat(MAT_WOOD);
    b.cyl(v3(0.0, 0.0, 0.0), v3(0.05, 2.3, 0.0), 0.035, 0.018, 6, srgb(0.58, 0.48, 0.30));
    for k in 0..8 {
        let a = k as f32 * 2.399;
        b.blob(v3(0.05 + a.cos() * 0.12, 1.55 + k as f32 * 0.10, a.sin() * 0.12), Vec3::splat(0.055), 2.0, Quat::IDENTITY, 6, srgb(0.80, 0.72, 0.52));
    }
    b.finish()
}

/// Stretch of highway, 40 m along Z, with its yellow line and patched cracks.
pub fn highway() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (tar, dark) = (srgb(0.31, 0.30, 0.30), srgb(0.17, 0.16, 0.16));
    let m = b.mark();
    for k in 0..20 {
        let (z0, z1) = (-20.0 + k as f32 * 2.0, -18.0 + k as f32 * 2.0);
        for i in 0..4 {
            let x = |i: i32| -ROAD_W + i as f32 * ROAD_W * 0.5;
            b.quad([v3(x(i), 0.04, z0), v3(x(i + 1), 0.04, z0), v3(x(i + 1), 0.04, z1), v3(x(i), 0.04, z1)], tar, Vec3::Y);
        }
    }
    b.paint(m, |p, _, c| lerp_rgb(mul_rgb(c, 0.75 + 0.5 * fbm3(p * 0.6, 3)), srgb(0.66, 0.50, 0.36), smooth(ROAD_W - 1.4, ROAD_W, p.x.abs()) * 0.55));
    b.mat(MAT_PLAIN);
    for s in [-0.14f32, 0.14] {
        b.quad([v3(s - 0.05, 0.05, -20.0), v3(s + 0.05, 0.05, -20.0), v3(s + 0.05, 0.05, 20.0), v3(s - 0.05, 0.05, 20.0)], srgb(0.80, 0.62, 0.20), Vec3::Y);
    }
    for k in 0..9 {
        let z = -18.0 + k as f32 * 4.3;
        let x = (hash2(k, 7) - 0.5) * 6.0;
        b.quad([v3(x - 1.4, 0.047, z), v3(x + 1.3, 0.047, z + 0.7), v3(x + 1.3, 0.047, z + 0.78), v3(x - 1.4, 0.047, z + 0.09)], dark, Vec3::Y);
    }
    b.finish_raw()
}

/// Water tower on four legs, 13 m high.
pub fn water_tower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let (wood, rust) = (srgb(0.46, 0.34, 0.24), srgb(0.48, 0.26, 0.16));
    for s in 0..4 {
        let a = s as f32 * TAU / 4.0 + TAU / 8.0;
        let d = v3(a.cos(), 0.0, a.sin());
        let e = v3((a + TAU / 4.0).cos(), 0.0, (a + TAU / 4.0).sin());
        b.cyl(d * 2.9, d * 2.0 + Vec3::Y * 7.6, 0.15, 0.13, 7, wood);
        for y in [0.3f32, 0.65] {
            let at = |d: Vec3, y: f32| d * (2.9 - 0.9 * y) + Vec3::Y * 7.6 * y;
            b.cyl(at(d, y), at(e, y), 0.07, 0.07, 5, wood);
            b.cyl(at(d, y - 0.28), at(e, y), 0.04, 0.04, 5, rust);
        }
    }
    b.cyl(v3(0.0, 7.5, 0.0), v3(0.0, 7.7, 0.0), 2.5, 2.5, 20, wood);
    let m = b.mark();
    b.cyl(v3(0.0, 7.7, 0.0), v3(0.0, 11.4, 0.0), 2.05, 1.95, 28, wood);
    b.paint(m, |p, _, c| mul_rgb(c, 0.65 + 0.5 * noise3(v3(p.x * 3.0, p.y * 0.2, p.z * 3.0))));
    b.mat(MAT_GUNMETAL);
    for y in [8.2f32, 9.5, 10.8] {
        b.cyl(v3(0.0, y, 0.0), v3(0.0, y + 0.1, 0.0), 2.09, 2.09, 28, rust);
    }
    b.cyl(v3(0.0, 11.4, 0.0), v3(0.0, 12.9, 0.0), 2.35, 0.08, 20, srgb(0.42, 0.36, 0.32));
    b.cyl(v3(0.0, 0.0, 0.0), v3(0.0, 7.6, 0.0), 0.10, 0.10, 8, rust);
    b.finish_grounded()
}

/// Wind pump of 9 m, still.
pub fn windmill() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (iron, pale) = (srgb(0.40, 0.36, 0.33), srgb(0.70, 0.66, 0.60));
    for s in 0..4 {
        let a = s as f32 * TAU / 4.0 + TAU / 8.0;
        let (d, e) = (v3(a.cos(), 0.0, a.sin()), v3((a + TAU / 4.0).cos(), 0.0, (a + TAU / 4.0).sin()));
        b.cyl(d * 1.3, d * 0.16 + Vec3::Y * 8.4, 0.05, 0.04, 5, iron);
        for k in 0..4 {
            let at = |d: Vec3, t: f32| d * (1.3 - 1.14 * t) + Vec3::Y * 8.4 * t;
            b.cyl(at(d, k as f32 * 0.24 + 0.02), at(e, k as f32 * 0.24 + 0.24), 0.022, 0.022, 4, iron);
        }
    }
    let hub = v3(0.0, 8.7, 0.45);
    b.cyl(v3(0.0, 8.7, -0.4), hub + Vec3::Z * 0.1, 0.13, 0.13, 10, iron);
    for k in 0..16 {
        let q = Quat::from_rotation_z(k as f32 / 16.0 * TAU);
        b.bx_rot(hub + q * v3(0.0, 0.92, 0.0), v3(0.26, 1.2, 0.02), q * Quat::from_rotation_y(0.5), pale);
    }
    b.bx(v3(0.0, 8.7, -1.2), v3(0.03, 0.75, 1.3), pale);
    b.finish_grounded()
}

/// Roof of a filling station over two pumps, 10 x 7 m.
pub fn gas_station() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (white, red) = (srgb(0.80, 0.76, 0.68), srgb(0.62, 0.16, 0.11));
    b.rbox(v3(0.0, 4.5, 0.0), v3(10.0, 0.5, 7.0), 0.06, white);
    b.rbox(v3(0.0, 4.5, 0.0), v3(10.1, 0.18, 7.1), 0.04, red);
    b.mat(MAT_CONCRETE);
    b.rbox(v3(0.0, 0.09, 0.0), v3(7.4, 0.18, 1.6), 0.04, srgb(0.62, 0.58, 0.52));
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 3.1, 0.1, 0.0), v3(s * 3.1, 4.3, 0.0), 0.16, 0.16, 10, white);
        b.rbox(v3(s * 1.3, 0.95, 0.0), v3(0.75, 1.6, 0.5), 0.06, red);
        b.rbox(v3(s * 1.3, 1.95, 0.0), v3(0.62, 0.42, 0.44), 0.05, white);
        b.bx(v3(s * 1.3, 1.30, 0.255), v3(0.45, 0.30, 0.02), [0.02, 0.02, 0.02]);
        b.tube(&[v3(s * 1.70, 1.3, 0.0), v3(s * 1.95, 0.7, 0.1), v3(s * 1.85, 0.35, 0.1), v3(s * 1.72, 1.0, 0.18)], 0.025, 0.025, 6, [0.02; 3]);
    }
    b.finish_grounded()
}
