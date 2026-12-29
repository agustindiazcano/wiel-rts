//! CHIMERA OUTBREAK (playable organism): ground of the valley with a deep clear lake, its water, and the
//! cavern of the nest under the farm. The roads and what is on the shore are in `amoeba_ground.rs`, the
//! barn, the distant houses and the glass in `amoeba_farm.rs`, and the layout in `world/amoeba.rs`.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

/// Side of the terrain mesh in meters.
pub const SIZE: f32 = 440.0;
/// Outer hills begin past the town and lake.
const RIM: f32 = 166.0;
pub const MAX_HEIGHT: f32 = 15.0;

/// Center and mean radius of the lake where the meteorite falls.
pub const LAKE: Vec2 = Vec2::new(-95.0, -95.0);
pub const LAKE_RADIUS: f32 = 46.0;
/// Impact crater inside the lake.
pub const IMPACT: Vec2 = Vec2::new(-101.0, -99.0);
/// Lake bed depth in the middle. The crater goes a bit further down.
pub const LAKE_DEPTH: f32 = 10.5;
const CRATER: f32 = 1.2;

/// Barn beside the lake and town street grid.
pub const BARN: Vec2 = Vec2::new(-36.0, -40.0);
pub const MAIN_X: f32 = 40.0;
pub const CROSS_Z: f32 = 40.0;

/// Underground nest chamber: middle of its floor (well below the lake bed), radius of the floor and
/// height of the vault over it.
pub const NEST_POS: Vec3 = Vec3::new(-40.0, -34.0, -36.0);
pub const NEST_RADIUS: f32 = 19.0;
pub const NEST_HEIGHT: f32 = 12.0;
/// Up to here the wall of the nest is upright.
const SPRING: f32 = 3.5;

/// Way with its half width.
pub struct Road {
    pub path: &'static [Vec2],
    pub half: f32,
    pub paved: bool,
}

const fn p(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

/// Avenue, side streets and dirt lanes.
pub const ROADS: [Road; 10] = [
    Road { path: &[p(MAIN_X, -4.0), p(MAIN_X, 218.0)], half: 5.0, paved: true },
    Road { path: &[p(-70.0, CROSS_Z), p(150.0, CROSS_Z)], half: 4.5, paved: true },
    Road { path: &[p(-20.0, 104.0), p(140.0, 104.0)], half: 4.0, paved: true },
    Road { path: &[p(-20.0, CROSS_Z), p(-20.0, 104.0)], half: 4.0, paved: true },
    Road { path: &[p(100.0, CROSS_Z), p(100.0, 104.0)], half: 4.0, paved: true },
    // From the end of the avenue past the corral to the front of the barn and the dock
    Road { path: &[p(MAIN_X, -4.0), p(10.0, -5.0), p(-14.0, -20.0), p(-19.0, -44.0), p(-36.0, -58.0), p(-49.5, -67.0)], half: 2.6, paved: false },
    // To the farmhouse, on to the cottages and back to the town
    Road { path: &[p(-14.0, -20.0), p(-40.0, -22.0), p(-62.0, -8.0), p(-80.0, 14.0), p(-70.0, CROSS_Z)], half: 2.2, paved: false },
    // To the cabins of the forest
    Road { path: &[p(MAIN_X, -4.0), p(74.0, -26.0), p(104.0, -62.0), p(128.0, -100.0)], half: 2.2, paved: false },
    Road { path: &[p(10.0, -5.0), p(12.0, -58.0), p(30.0, -104.0)], half: 2.0, paved: false },
    Road { path: &[p(-80.0, 14.0), p(-122.0, 20.0)], half: 2.0, paved: false },
];

/// Paved lots: filling station, market and police.
pub const LOTS: [(Vec2, Vec2); 3] = [(p(50.0, 2.0), p(75.0, 35.5)), (p(2.0, 47.0), p(11.0, 78.0)), (p(65.0, 48.0), p(73.0, 70.0))];
/// The square, with its fountain.
pub const SQUARE: (Vec2, Vec2) = (p(48.0, 74.0), p(76.0, 97.0));
/// Field of crops, between furrows along Z.
pub const FIELD: (Vec2, Vec2) = (p(24.0, -92.0), p(66.0, -46.0));
/// Grass of the corral.
pub const CORRAL: (Vec2, Vec2) = (p(-12.0, -56.0), p(6.0, -30.0));

pub fn within((lo, hi): (Vec2, Vec2), q: Vec2, more: f32) -> bool {
    q.cmpge(lo - more).all() && q.cmple(hi + more).all()
}

/// Normalized lake radius: `0.0` at center, `1.0` at shoreline, `> 1.0` on dry land.
pub fn lake_dist(x: f32, z: f32) -> f32 {
    let d = Vec2::new(x, z) - LAKE;
    d.length() / (LAKE_RADIUS * shore(d.y.atan2(d.x)))
}

/// How much further than the mean radius the shore is at the angle `a`.
fn shore(a: f32) -> f32 {
    1.0 + 0.07 * (a * 2.0 + 0.5).sin() + 0.05 * (a * 3.0 - 0.9).sin() + 0.025 * (a * 5.0).cos()
}

/// Meters to one of the ways, negative on it.
pub fn way_gap(road: &Road, q: Vec2) -> f32 {
    road.path.windows(2).map(|w| {
        let d = w[1] - w[0];
        let t = ((q - w[0]).dot(d) / d.length_squared()).clamp(0.0, 1.0);
        q.distance(w[0] + d * t)
    }).fold(f32::MAX, f32::min) - road.half
}

/// Signed distance to the closest road (negative on asphalt/dirt road).
pub fn road_gap(x: f32, z: f32) -> f32 {
    ROADS.iter().map(|r| way_gap(r, Vec2::new(x, z))).fold(f32::MAX, f32::min)
}

/// Terrain surface height. Flat (`0.0`) across the farm and town so enterable buildings sit level, with a
/// low bank around the lake, a gentle slope down to its bed and wooded hills beyond `RIM`.
pub fn height(x: f32, z: f32) -> f32 {
    let l = lake_dist(x, z);
    if l < 1.36 {
        if l >= 1.0 {
            // The path to the dock goes through the bank
            let open = smooth(0.0, 4.0, road_gap(x, z));
            return 0.38 * smooth(1.0, 1.10, l) * smooth(1.36, 1.16, l) * open;
        }
        let r = Vec2::new(x, z).distance(IMPACT);
        // Shallows for the first meters, and then the slope
        let basin = -0.7 * smooth(1.0, 0.86, l) - (LAKE_DEPTH - 0.7) * smooth(0.97, 0.10, l);
        // Spread the rim over the basin slope so their gradients do not form a step.
        let crater = -CRATER * smooth(10.0, 1.0, r) + 0.2 * smooth(15.0, 10.0, r) * smooth(7.0, 10.0, r);
        let rough = 0.15 * (x * 0.31 + 1.3).sin() * (z * 0.27).cos() * smooth(0.85, 0.5, l);
        return basin + crater + rough;
    }
    let r = x.abs().max(z.abs());
    if r <= RIM {
        return 0.0;
    }
    let hill = 9.5 + 3.2 * (x * 0.045).sin() * (z * 0.040).cos() + 1.4 * (x * 0.09 - z * 0.07).sin();
    let pass = 0.02 + 0.98 * smooth(4.0, 22.0, (x - MAIN_X).abs());
    hill * smooth(RIM, 214.0, r) * pass
}

/// Ground soil tint for explosions.
pub fn soil(x: f32, z: f32) -> Option<[u8; 3]> {
    (lake_dist(x, z) > 1.02 && road_gap(x, z) > 0.4).then_some([62, 54, 42])
}

/// Valley ground mesh: meadow, pine needles, muddy shore and lake bed. The roads lie on it, apart.
pub fn terrain() -> MeshData {
    let meadow = srgb(0.24, 0.33, 0.18);
    let dry = srgb(0.38, 0.38, 0.20);
    let forest = srgb(0.15, 0.21, 0.12);
    let dirt = srgb(0.36, 0.30, 0.22);
    let mud = srgb(0.28, 0.24, 0.17);
    let sand = srgb(0.46, 0.42, 0.32);
    let (silt, weed) = (srgb(0.66, 0.64, 0.51), srgb(0.36, 0.42, 0.26));
    let scorched = srgb(0.12, 0.10, 0.11);

    grid(SIZE, MAT_TERRAIN, height, |x, y, z, n| {
        let q = Vec3::new(x, 0.0, z);
        let at = Vec2::new(x, z);
        let (n1, n2) = (fbm3(q * 0.045 + Vec3::splat(13.0), 4), fbm3(q * 0.5, 3));
        let mut c = lerp_rgb(meadow, forest, smooth(0.42, 0.66, n1));
        c = lerp_rgb(c, dry, smooth(0.52, 0.72, fbm3(q * 0.09 + Vec3::splat(41.0), 3)) * 0.6);
        c = lerp_rgb(c, dirt, smooth(1.8, -0.8, road_gap(x, z) + (n2 - 0.5) * 1.6) * 0.9);
        if within(CORRAL, at, 0.0) || at.distance(BARN) < 13.0 {
            c = lerp_rgb(c, dirt, 0.35 + 0.45 * n2);
        }
        if within(FIELD, at, 1.0) {
            c = lerp_rgb(srgb(0.24, 0.17, 0.11), dirt, n2);
        }
        let l = lake_dist(x, z);
        if l < 1.3 {
            c = lerp_rgb(c, mud, smooth(1.3, 1.06, l + (n2 - 0.5) * 0.12) * 0.8);
            c = lerp_rgb(c, sand, smooth(1.03, 0.97, l));
            c = lerp_rgb(c, silt, smooth(-1.0, -4.5, y));
            c = lerp_rgb(c, weed, smooth(0.52, 0.66, fbm3(q * 0.16 + Vec3::splat(23.0), 3)) * smooth(-1.0, -3.0, y) * 0.8);
        }
        // Scorched meteorite impact basin under the lake
        let r = at.distance(IMPACT);
        if r < 14.0 {
            c = lerp_rgb(c, scorched, smooth(9.0, 2.5, r) * 0.8);
        }
        // Steep outer hills show dark rock
        c = lerp_rgb(c, srgb(0.24, 0.25, 0.24), smooth(0.92, 0.78, n.y) * smooth(1.0, 1.3, l));
        mul_rgb(c, 0.80 + 0.38 * n2)
    })
}

/// Clear water surface of the lake at `Y = 0.0`. Its edge is under the bank.
pub fn water() -> MeshData {
    const SIDES: usize = 72;
    const RINGS: usize = 8;
    let mut b = MeshBuilder::new(MAT_WATER);
    let deep = srgb(0.05, 0.18, 0.21);
    let shallow = srgb(0.14, 0.26, 0.24);
    let at = |ring: usize, k: usize| {
        let a = (k % SIDES) as f32 / SIDES as f32 * TAU;
        let r = (LAKE_RADIUS * shore(a) * 1.07 * ring as f32 / RINGS as f32).max(0.05);
        v3(LAKE.x + a.cos() * r, 0.0, LAKE.y + a.sin() * r)
    };
    for ring in 0..RINGS {
        let c = lerp_rgb(deep, shallow, smooth(0.45, 1.0, ring as f32 / (RINGS - 1) as f32));
        for k in 0..SIDES {
            b.quad([at(ring, k), at(ring, k + 1), at(ring + 1, k + 1), at(ring + 1, k)], c, Vec3::Y);
        }
    }
    b.finish_raw()
}

/// The surface of the lake from below: a silver sheet with ripples, which hides what is out of the water.
pub fn surface() -> MeshData {
    const STEP: f32 = 1.4;
    const SIDE: usize = 78;
    let (dim, bright) = (srgb(0.06, 0.20, 0.25), srgb(0.20, 0.42, 0.46));
    let mut m = MeshData { vertices: Vec::new(), indices: Vec::new() };
    let place = |i: usize, k: usize| v3(LAKE.x + (i as f32 - SIDE as f32 * 0.5) * STEP, -0.04, LAKE.y + (k as f32 - SIDE as f32 * 0.5) * STEP);
    for k in 0..=SIDE {
        for i in 0..=SIDE {
            let p = place(i, k);
            // Thin bright lines where the ripples meet
            let w = 1.0 - (fbm3(p * v3(0.26, 1.0, 0.34), 2) - 0.5).abs() * 6.0;
            m.vertices.push(Vertex::pack_full(p.to_array(), [0.0, -1.0, 0.0], lerp_rgb(dim, bright, w.clamp(0.0, 1.0).powi(2)), 0, MAT_GLOW));
            if i < SIDE && k < SIDE {
                let q = p + v3(STEP * 0.5, 0.0, STEP * 0.5);
                if lake_dist(q.x, q.z) < 1.06 {
                    let at = |i: usize, k: usize| (k * (SIDE + 1) + i) as u16;
                    m.indices.extend([at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k), at(i + 1, k + 1), at(i, k + 1)]);
                }
            }
        }
    }
    m
}

/// Radius of the free room of the nest at the height `h` over its floor.
pub fn cavern_radius(h: f32) -> f32 {
    let t = ((h - SPRING) / (NEST_HEIGHT - SPRING)).clamp(0.0, 1.0);
    NEST_RADIUS * (1.0 - t * t).sqrt()
}

/// Closest place to `eye` for a camera inside the cavern of the nest: off its floor, its walls and its vault.
pub fn cavern_eye(eye: Vec3) -> Vec3 {
    let h = (eye.y - NEST_POS.y).clamp(0.45, NEST_HEIGHT - 2.4);
    let off = Vec2::new(eye.x - NEST_POS.x, eye.z - NEST_POS.z).clamp_length_max(cavern_radius(h + 0.8) - 1.7);
    Vec3::new(NEST_POS.x + off.x, NEST_POS.y + h, NEST_POS.z + off.y)
}

/// Whether `q` is down in the nest, where there is neither water nor sky.
pub fn in_nest(q: Vec3) -> bool {
    q.y < NEST_POS.y + NEST_HEIGHT + 3.0
}

/// Cavern of the nest, closed over the head: floor, ribs that meet at the top, resin beds for the
/// prisoners and glowing veins. Its faces look inside.
pub fn cavern() -> MeshData {
    const SEGS: usize = 40;
    const ROWS: usize = 9;
    let floor_a = srgb(0.30, 0.16, 0.18);
    let floor_b = srgb(0.34, 0.15, 0.16);
    let wall_a = srgb(0.36, 0.21, 0.24);
    let wall_b = srgb(0.56, 0.29, 0.30);
    let rib = srgb(0.45, 0.22, 0.21);
    let vein = srgb(0.20, 0.58, 0.49);
    let faint = srgb(0.13, 0.36, 0.31);
    let amber = srgb(0.95, 0.52, 0.18);
    let r = NEST_RADIUS;
    let turn = |k: usize| (k % SEGS) as f32 / SEGS as f32 * TAU;

    let mut b = MeshBuilder::new(MAT_TERRAIN);
    let ground = b.mark();
    for ring in 0..6 {
        let (r0, r1) = (((r + 1.0) * ring as f32 / 6.0).max(0.05), (r + 1.0) * (ring + 1) as f32 / 6.0);
        let y = |a: f32, q: f32| 0.05 * (a * 5.0 + q).sin() * smooth(3.0, 6.0, q);
        for k in 0..SEGS {
            let (a0, a1) = (turn(k), turn(k + 1));
            let at = |a: f32, q: f32| v3(a.cos() * q, y(a, q), a.sin() * q);
            b.quad([at(a0, r0), at(a0, r1), at(a1, r1), at(a1, r0)], floor_b, Vec3::Y);
        }
    }
    b.paint(ground, |p, _, c| mul_rgb(lerp_rgb(c, floor_a, smooth(2.0, r, p.length())), 0.72 + 0.56 * fbm3(p * 0.45 + Vec3::splat(9.0), 3)));
    // Wall and vault in one skin, with folds
    b.mat(MAT_ROCK);
    let skin = |row: usize, k: usize| {
        let a = turn(k);
        let h = NEST_HEIGHT * (row as f32 / ROWS as f32 * PI * 0.5).sin();
        let fold = 0.35 * (a * 5.0 + h * 0.5).sin() + 0.25 * (a * 9.0 - h).sin();
        let q = (cavern_radius(h) + fold * smooth(NEST_HEIGHT, NEST_HEIGHT * 0.6, h) + 0.7).max(0.02);
        let q = if row == ROWS { 0.02 } else { q };
        v3(a.cos() * q, h - if row == 0 { 0.3 } else { 0.0 }, a.sin() * q)
    };
    for row in 0..ROWS {
        for k in 0..SEGS {
            let corners = [skin(row, k), skin(row + 1, k), skin(row + 1, k + 1), skin(row, k + 1)];
            let mid = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
            let c = lerp_rgb(wall_a, wall_b, fbm3(mid * 0.35 + Vec3::splat(5.0), 3));
            b.quad(corners, c, v3(0.0, 2.0, 0.0) - mid);
        }
    }
    b.mat(MAT_CHITIN);
    for slot in 0..8 {
        let a = slot as f32 / 8.0 * TAU + PI * 0.125;
        let (dir, side) = (v3(a.cos(), 0.0, a.sin()), v3(-a.sin(), 0.0, a.cos()));
        // Two ribs frame each prisoner and lean on each other high over the room
        for s in [-1.0, 1.0] {
            let path: Vec<(Vec3, f32, Rgb)> = (0..9)
                .map(|i| {
                    let t = i as f32 / 8.0;
                    let h = (NEST_HEIGHT - 0.6) * (t * PI * 0.5).sin();
                    let q = cavern_radius(h) + 0.25;
                    (dir * q + side * (s * 1.5 * (1.0 - t * 0.7)) + Vec3::Y * (h - 0.2), 0.42 * (1.0 - 0.55 * t), rib)
                })
                .collect();
            b.tube_c(&path, 7, true);
        }
        b.blob(dir * (r - 0.35) + Vec3::Y * 1.6, v3(0.75, 1.75, 1.15), 2.2, Quat::from_rotation_y(-a), 10, wall_b);
        // Growths between them
        let m = a + PI * 0.125;
        let foot = v3(m.cos(), 0.0, m.sin()) * (r - 1.1);
        for i in 0..3 {
            let k = 0.35 + 0.3 * hash2(slot, i + 3);
            b.blob(foot + v3(hash2(slot, i) - 0.5, 0.15, hash2(slot, i + 9) - 0.5) * 2.0, v3(k, k * 1.3, k), 2.0, Quat::IDENTITY, 7, wall_b);
        }
    }
    b.blob(v3(0.0, 0.15, 0.0), v3(3.6, 0.75, 3.6), 2.0, Quat::IDENTITY, 16, wall_b);
    // Veins across the floor to the heart and up the wall, and sacs of light between the ribs
    b.mat(MAT_GLOW);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU + PI * 0.25;
        // Half sunk in the floor, thinner and dimmer the further from the heart, with two branches each
        let along = |t: f32, off: f32| {
            let w = a + 0.055 * (t * 9.0 + k as f32 * 1.7).sin() + 0.022 * (t * 23.0 + k as f32).sin() + off;
            let q = 3.4 + (r - 3.4) * t;
            v3(w.cos() * q, 0.035, w.sin() * q)
        };
        let trunk: Vec<(Vec3, f32, Rgb)> = (0..=26).map(|i| {
            let t = i as f32 / 26.0;
            (along(t, 0.0), 0.042 * (1.0 - 0.6 * t), lerp_rgb(vein, faint, t))
        }).collect();
        b.tube_c(&trunk, 5, true);
        for (from, side) in [(0.28f32, 1.0f32), (0.52, -1.0)] {
            let twig: Vec<(Vec3, f32, Rgb)> = (0..=12).map(|i| {
                let t = i as f32 / 12.0;
                let s = from + 0.40 * t;
                (along(s, side * (0.26 * t + 0.03 * (t * 11.0).sin() * t)), 0.022 * (1.0 - 0.8 * t), lerp_rgb(vein, faint, s + 0.2 * t))
            }).collect();
            b.tube_c(&twig, 4, true);
        }
        for i in 0..3 {
            let (w, h) = (a + 0.10 * (i as f32 - 1.0), 2.6 + 1.1 * i as f32);
            let q = cavern_radius(h) - 0.05;
            let m = b.mark();
            b.blob(v3(w.cos() * q, h, w.sin() * q), Vec3::splat(0.11 + 0.035 * i as f32), 2.0, Quat::IDENTITY, 16, if k % 2 == 0 { amber } else { vein });
            // Bright in the middle and as dark as the wall at the edge: self-lit, a single color looks flat
            let inward = v3(-w.cos(), 0.0, -w.sin());
            b.paint(m, |_, n, c| lerp_rgb(wall_b, c, smooth(0.15, 0.95, n.dot(inward))));
        }
    }
    b.finish_raw()
}

/// Lamps of the nest: where the sacs of light are, over its floor, and their colors.
pub const NEST_LIGHTS: [(Vec3, [f32; 3]); 8] = [
    (Vec3::new(12.9, 3.6, 5.4), WARM),
    (Vec3::new(5.4, 3.6, 12.9), PALE),
    (Vec3::new(-5.4, 3.6, 12.9), WARM),
    (Vec3::new(-12.9, 3.6, 5.4), PALE),
    (Vec3::new(-12.9, 3.6, -5.4), WARM),
    (Vec3::new(-5.4, 3.6, -12.9), PALE),
    (Vec3::new(5.4, 3.6, -12.9), WARM),
    (Vec3::new(12.9, 3.6, -5.4), PALE),
];
const WARM: [f32; 3] = [1.0, 0.70, 0.46];
const PALE: [f32; 3] = [0.72, 0.92, 0.80];

/// Returns the world position and inward-facing yaw of wall cocoon slot `slot` (`0..8`) inside the nest.
pub fn cocoon_slot(slot: usize) -> (Vec3, f32) {
    let a = (slot % 8) as f32 / 8.0 * TAU + PI * 0.125;
    let dist = NEST_RADIUS - 1.55;
    let pos = NEST_POS + Vec3::new(a.cos() * dist, 1.35, a.sin() * dist);
    // Face inward toward the center of the chamber
    let yaw = (-a.cos()).atan2(-a.sin());
    (pos, yaw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lake_is_deep_with_a_gentle_shore_and_the_rest_is_level() {
        assert!((-12.0..-8.0).contains(&height(LAKE.x, LAKE.y)), "{}", height(LAKE.x, LAKE.y));
        assert!(height(IMPACT.x, IMPACT.y) < height(LAKE.x, LAKE.y));
        for q in [BARN, Vec2::new(MAIN_X, CROSS_Z), Vec2::new(MAIN_X, RIM)] {
            assert_eq!(height(q.x, q.y), 0.0);
        }
        // Walking in from any side: nothing steeper than one in two, and shallow at first
        for k in 0..48 {
            let dir = Vec2::from_angle(k as f32 / 48.0 * TAU);
            let mut last = f32::NAN;
            for i in 0..140 {
                let q = LAKE + dir * i as f32 * 0.5;
                let (h, l) = (height(q.x, q.y), lake_dist(q.x, q.y));
                assert!(last.is_nan() || (h - last).abs() < 0.27, "{q}: {last} to {h}");
                assert!(l < 1.0 || h >= 0.0, "{q}: {h}");
                assert!(!(0.95..1.0).contains(&l) || h > -0.8, "{q}: {h}");
                last = h;
            }
        }
    }

    #[test]
    fn the_nest_is_under_the_bed_and_its_camera_stays_inside() {
        assert!(NEST_POS.y + NEST_HEIGHT < -LAKE_DEPTH - CRATER - 5.0);
        for k in 0..400i32 {
            let far = Vec3::new(hash2(k, 1) - 0.5, hash2(k, 2) - 0.5, hash2(k, 3) - 0.5) * 90.0;
            let q = cavern_eye(NEST_POS + far);
            assert!(in_nest(q) && cavern_eye(q).distance(q) < 1e-3);
            let (h, off) = (q.y - NEST_POS.y, Vec2::new(q.x - NEST_POS.x, q.z - NEST_POS.z).length());
            assert!(h > 0.4 && h < NEST_HEIGHT - 2.0 && off < cavern_radius(h) - 0.8, "{q}");
        }
        assert!(!in_nest(Vec3::new(IMPACT.x, height(IMPACT.x, IMPACT.y), IMPACT.y)));
    }
}
