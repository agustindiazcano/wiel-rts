//! Planet of HIVE WORLD, made from a seed: relief with a honeycomb in it, two rivers that glow, the
//! plan of the hive, and the plants and animals. The ship that brings the marines is in `starship`.

use std::sync::OnceLock;

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::planet::{CELL, HIVE_WALL};
use super::starship;

const TAU: f32 = std::f32::consts::TAU;

/// Half of the part of the planet that can be visited.
pub const HALF: f32 = 640.0;
#[cfg(test)]
pub const MAX_HEIGHT: f32 = 12.0;
/// Level of the rivers, and of their beds: somebody can wade across.
pub const WATER: f32 = -0.35;
const BED: f32 = -1.05;
/// Side of the plan of the hive, in cells.
pub const PLAN: usize = 25;
/// Letters of the nests; `Q` is the chamber of the queen and `M` marks both mouths.
pub const NESTS: &[u8; 8] = b"abcdefgQ";
/// Meters between the middles of two cells of the honeycomb.
const COMB: f32 = 34.0;

/// Colors of a world.
#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub name: &'static str,
    ground: [Rgb; 3],
    ridge: Rgb,
    /// Water of the rivers, and what shines in them.
    river: Rgb,
    pub glow: [f32; 3],
    pub flora: [f32; 3],
    pub rock: [f32; 3],
}

const PALETTES: [Palette; 4] = [
    Palette { name: "VIOLET", ground: [[0.075, 0.050, 0.095], [0.190, 0.120, 0.170], [0.040, 0.130, 0.120]], ridge: [0.260, 0.150, 0.200], river: [0.020, 0.340, 0.260], glow: [0.15, 1.0, 0.72], flora: [1.0, 0.86, 1.10], rock: [0.62, 0.50, 0.74] },
    Palette { name: "AMBER", ground: [[0.120, 0.070, 0.030], [0.270, 0.160, 0.060], [0.090, 0.045, 0.060]], ridge: [0.420, 0.240, 0.060], river: [0.380, 0.030, 0.220], glow: [1.0, 0.25, 0.70], flora: [1.12, 0.95, 0.70], rock: [0.82, 0.62, 0.42] },
    Palette { name: "TOXIC", ground: [[0.045, 0.065, 0.040], [0.120, 0.140, 0.060], [0.140, 0.080, 0.050]], ridge: [0.200, 0.230, 0.080], river: [0.260, 0.380, 0.020], glow: [0.72, 1.0, 0.12], flora: [0.85, 1.10, 0.80], rock: [0.56, 0.62, 0.46] },
    Palette { name: "CRIMSON", ground: [[0.080, 0.035, 0.035], [0.230, 0.075, 0.055], [0.055, 0.045, 0.070]], ridge: [0.300, 0.110, 0.090], river: [0.020, 0.130, 0.460], glow: [0.20, 0.55, 1.0], flora: [1.10, 0.82, 0.82], rock: [0.74, 0.46, 0.42] },
];

/// River along a line with two waves on it.
#[derive(Copy, Clone, Debug)]
struct River {
    dir: Vec2,
    offset: f32,
    waves: [(f32, f32, f32); 2],
    half: f32,
}

impl River {
    fn random(rng: &mut StdRng) -> Self {
        Self {
            dir: Vec2::from_angle(rng.gen_range(0.0..TAU)),
            offset: rng.gen_range(-420.0..420.0),
            waves: [(rng.gen_range(24.0..52.0), rng.gen_range(0.007..0.013), rng.gen_range(0.0..TAU)), (rng.gen_range(5.0..12.0), rng.gen_range(0.028..0.045), rng.gen_range(0.0..TAU))],
            half: rng.gen_range(6.5..10.0),
        }
    }

    fn sway(&self, u: f32) -> (f32, f32) {
        self.waves.iter().fold((self.offset, 0.0), |(v, d), &(a, k, p)| (v + a * (u * k + p).sin(), d + a * k * (u * k + p).cos()))
    }

    /// Point of the middle line, and its side.
    fn at(&self, u: f32) -> (Vec2, Vec2) {
        let (v, d) = self.sway(u);
        (self.dir * u + self.dir.perp() * v, (self.dir.perp() - self.dir * d).normalize())
    }

    /// Distance from `p` to the middle line, about.
    fn gap(&self, p: Vec2) -> f32 {
        let (v, d) = self.sway(p.dot(self.dir));
        (p.dot(self.dir.perp()) - v).abs() / (1.0 + d * d).sqrt()
    }
}

/// A whole world. The same seed gives the same one.
pub struct Planet {
    pub seed: u32,
    name: String,
    pub palette: Palette,
    /// Level places to land: middle and radius. The first one is in the middle of the map.
    pub sites: [(Vec2, f32); 3],
    pub hive: Vec2,
    pub plan: [[u8; PLAN]; PLAN],
    /// Outside of each mouth, and the direction in which it opens.
    pub mouths: [(Vec2, Vec2); 2],
    rivers: [River; 2],
    phase: [f32; 5],
}

static SEED: OnceLock<u32> = OnceLock::new();
static WORLD: OnceLock<Planet> = OnceLock::new();

/// Chooses the world of this run. Only counts before anything asks for it, because its ground is built
/// when the game starts.
pub fn choose(seed: u32) {
    let _ = SEED.set(seed);
}

/// The world of this run.
pub fn world() -> &'static Planet {
    WORLD.get_or_init(|| Planet::new(*SEED.get_or_init(|| 1)))
}

pub fn height(x: f32, z: f32) -> f32 {
    world().height(x, z)
}

pub fn paint(x: f32, y: f32, z: f32, _: Vec3) -> Rgb {
    world().paint(x, y, z)
}

/// Ground of the whole map: the planet, and the decks of the ship high above it.
pub fn floor(x: f32, z: f32) -> f32 {
    if starship::over_deck(x, z) { starship::ALTITUDE } else { height(x, z) }
}

/// Distance to the closest wall of the honeycomb, in cells, and a number for the cell.
fn comb(p: Vec2) -> (f32, f32) {
    let q = p / COMB;
    let r = Vec2::new(1.0, 1.732_050_8);
    let near = |o: Vec2| (q - o).rem_euclid(r) - r * 0.5;
    let (a, b) = (near(Vec2::ZERO), near(r * 0.5));
    let g = if a.length_squared() < b.length_squared() { a } else { b };
    let d = g.abs();
    let id = ((q - g) * 4.0).round();
    (0.5 - d.dot(r * 0.5).max(d.x), hash2(id.x as i32, id.y as i32))
}

impl Planet {
    pub fn new(seed: u32) -> Self {
        let mut rng = StdRng::seed_from_u64(0x41E7_0000_0000 ^ (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let palette = PALETTES[seed as usize % PALETTES.len()];
        let away = rng.gen_range(0.0..TAU);
        let hive = Vec2::from_angle(away) * rng.gen_range(300.0..370.0);
        // The other two sites, on the sides that the hive leaves free
        let turn = rng.gen_range(1.7..2.3f32);
        let other = |rng: &mut StdRng, a: f32| (Vec2::from_angle(away + a) * rng.gen_range(290.0..420.0), 34.0);
        let sites = [(Vec2::ZERO, 46.0), other(&mut rng, turn), other(&mut rng, turn + rng_side(turn))];
        let clear = |r: &River| {
            let spots = sites.iter().map(|s| (s.0, s.1 + 26.0)).chain([(hive, 146.0)]);
            // In range over the whole circle, not only at its middle: the river curves.
            spots.into_iter().all(|(c, d)| r.gap(c) > d && (0..12).all(|k| r.gap(c + Vec2::from_angle(k as f32 * TAU / 12.0) * d * 0.8) > d * 0.12))
        };
        let mut rivers: Vec<River> = Vec::with_capacity(2);
        while rivers.len() < 2 {
            let r = River::random(&mut rng);
            // Close enough to the first site to be seen soon, and not two in the same valley
            let seen = r.gap(Vec2::ZERO) < if rivers.is_empty() { 190.0 } else { 420.0 };
            if clear(&r) && seen && rivers.iter().all(|o| o.dir.dot(r.dir).abs() < 0.85) {
                rivers.push(r);
            }
        }
        let (plan, mouths) = dig(&mut rng, hive);
        Self { seed, name: format!("KX-{}", 100 + seed % 900), palette, sites, hive, plan, mouths, rivers: [rivers[0], rivers[1]], phase: std::array::from_fn(|_| rng.gen_range(0.0..TAU)) }
    }

    /// What the instruments of the ship call it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Distance to the middle of the closest river and half of its width.
    fn river(&self, p: Vec2) -> (f32, f32) {
        let [a, b] = [&self.rivers[0], &self.rivers[1]].map(|r| (r.gap(p), r.half));
        if a.0 - a.1 < b.0 - b.1 { a } else { b }
    }

    /// Meters from the bank, negative in the water.
    pub fn shore(&self, p: Vec2) -> f32 {
        let (d, half) = self.river(p);
        d - half
    }

    fn wild(&self, p: Vec2) -> f32 {
        let mut open = 1.0f32;
        for (c, r) in self.sites.into_iter().chain([(self.hive, 136.0)]) {
            let d2 = p.distance_squared(c);
            let far = r + 54.0;
            if d2 < far * far {
                open = open.min(smooth(0.0, 54.0, d2.sqrt() - r));
            }
        }
        open
    }

    /// How much of the honeycomb shows at `p`: all around the hive, and in patches elsewhere.
    fn combed(&self, p: Vec2) -> f32 {
        let near = smooth(300.0, 170.0, p.distance(self.hive));
        let patch = (p.x * 0.0083 + self.phase[3]).sin() * (p.y * 0.0091 + self.phase[4]).cos();
        near.max(smooth(0.25, 0.60, patch))
    }

    pub fn height(&self, x: f32, z: f32) -> f32 {
        let p = Vec2::new(x, z);
        let k = self.wild(p);
        let mut h = 0.0;
        if k > 0.0 {
            let [a, b, c, d, _] = self.phase;
            let ridge = 1.0 - (x * 0.011 + (z * 0.009 + a).sin() * 1.8 + b).sin().powi(2);
            let swell = (x * 0.0068 + z * 0.0091 + c).sin();
            let folds = (x * 0.026 - z * 0.021 + d).sin() * (z * 0.023 + a).cos();
            h = 2.6 + ridge * 3.0 + swell * 1.9 + folds * 1.1;
            let show = self.combed(p);
            if show > 0.0 {
                let (edge, id) = comb(p);
                // Walls around sunken cells, worn down here and there
                h += show * (smooth(0.115, 0.03, edge) * 1.5 - 0.5 * id * smooth(0.10, 0.22, edge));
            }
            h = h.max(0.05) * k;
        }
        let (gap, half) = self.river(p);
        let bank = smooth(half + 24.0, half - 2.5, gap);
        h + (BED - h) * bank
    }

    fn paint(&self, x: f32, y: f32, z: f32) -> Rgb {
        let (p, q) = (Vec3::new(x, 0.0, z), Vec2::new(x, z));
        let [low, high, moss] = self.palette.ground;
        let n1 = fbm3(p * 0.013 + Vec3::splat(8.0 + self.phase[0]), 4);
        let n2 = fbm3(p * 0.19, 3);
        let n3 = fbm3(p * 0.024 + Vec3::splat(60.0 + self.phase[1]), 3);
        let mut c = lerp_rgb(low, high, smooth(0.42, 0.64, n1 + (n2 - 0.5) * 0.2));
        c = lerp_rgb(c, moss, smooth(0.52, 0.66, n3) * 0.75);
        c = lerp_rgb(c, high, smooth(4.5, 8.5, y) * 0.4);
        // Resin on the walls of the honeycomb, and dark cells
        let (edge, id) = comb(q);
        let show = self.combed(q) * smooth(0.0, 0.5, self.wild(q));
        c = lerp_rgb(c, mul_rgb(self.palette.ridge, 0.75 + 0.5 * n2), show * smooth(0.13, 0.04, edge + (n2 - 0.5) * 0.05) * 0.9);
        c = mul_rgb(c, 1.0 - show * smooth(0.10, 0.24, edge) * (0.25 + 0.30 * id));
        // Secretion of the hive, with veins
        let w = p + Vec3::new(fbm3(p * 0.06, 3), 0.0, fbm3(p * 0.06 + Vec3::splat(40.0), 3)) * 26.0;
        let vein = (1.0 - (fbm3(w * 0.045, 3) - 0.5).abs() * 8.0).clamp(0.0, 1.0);
        let creep = smooth(210.0, 122.0, q.distance(self.hive) + (fbm3(p * 0.03, 3) - 0.5) * 90.0);
        c = lerp_rgb(c, lerp_rgb([0.030, 0.022, 0.032], mul_rgb(self.palette.ridge, 0.45), vein), creep * (0.62 + 0.38 * vein));
        // Wet banks, stained by the water
        let wet = smooth(9.0, 0.0, self.shore(q) + (n2 - 0.5) * 8.0);
        c = lerp_rgb(c, lerp_rgb([0.020, 0.022, 0.026], self.palette.river, 0.45), wet * 0.85);
        // Burnt ground where ships land
        let pad = q.length();
        c = lerp_rgb(c, [0.022, 0.020, 0.022], smooth(17.0, 6.0, pad + (n2 - 0.5) * 9.0) * 0.8);
        mul_rgb(c, 0.78 + 0.44 * n2)
    }

    fn cell_at(&self, row: usize, col: usize) -> Vec2 {
        self.hive + (Vec2::new(col as f32, row as f32) - (PLAN / 2) as f32) * CELL
    }

    /// Every cell of the hive: middle, whether it is open, and whether a solid one is seen from somewhere.
    pub fn cells(&self) -> impl Iterator<Item = (Vec2, bool, bool)> + '_ {
        (0..PLAN * PLAN).map(|k| {
            let (row, col) = (k / PLAN, k % PLAN);
            let open = |r: usize, c: usize| r < PLAN && c < PLAN && self.plan[r][c] != b'#';
            let near = (0..9).any(|j| open((row + j / 3).wrapping_sub(1), (col + j % 3).wrapping_sub(1)));
            let crust = (Vec2::new(col as f32, row as f32) - (PLAN / 2) as f32).length() < 11.0;
            (self.cell_at(row, col), open(row, col), near || crust)
        })
    }

    /// Whether `p` is in an open cell of the hive.
    pub fn in_hive(&self, p: Vec2) -> bool {
        let c = ((p - self.hive) / CELL + (PLAN / 2) as f32).round();
        c.cmpge(Vec2::ZERO).all() && c.cmplt(Vec2::splat(PLAN as f32)).all() && self.plan[c.y as usize][c.x as usize] != b'#'
    }

    /// Middle of the cell marked with `mark`.
    pub fn mark(&self, mark: u8) -> Vec2 {
        let spot = (0..PLAN * PLAN).find(|k| self.plan[k / PLAN][k % PLAN] == mark);
        spot.map_or(self.hive, |k| self.cell_at(k / PLAN, k % PLAN))
    }

    /// Places along the rivers, `step` meters from each other: point, side and half width.
    pub fn banks(&self, step: f32) -> impl Iterator<Item = (Vec2, Vec2, f32)> + '_ {
        let n = (HALF * 2.8 / step) as i32;
        self.rivers.iter().flat_map(move |r| (0..n).map(move |k| {
            let (p, side) = r.at((k - n / 2) as f32 * step);
            (p, side, r.half)
        })).filter(|(p, _, _)| p.abs().max_element() < HALF + 90.0)
    }

    /// Surface of both rivers.
    fn water(&self) -> MeshData {
        let mut b = MeshBuilder::new(MAT_WATER);
        for (n, r) in self.rivers.iter().enumerate() {
            let y = WATER - 0.012 * n as f32;
            let reach = HALF * 1.45;
            let rows: Vec<Vec<Vec3>> = (0..=250)
                .map(|i| {
                    let (p, side) = r.at(-reach + i as f32 * reach / 125.0);
                    (0..=8).map(|k| { let q = p + side * (k as f32 / 4.0 - 1.0) * (r.half + 7.0); v3(q.x, y, q.y) }).collect()
                })
                .collect();
            let up = (rows[0][1] - rows[0][0]).cross(rows[1][0] - rows[0][0]).y > 0.0;
            let m = b.mark();
            b.skin(&rows, false, !up, self.palette.river);
            b.paint(m, |p, _, c| {
                let streak = fbm3(p * 0.11, 3);
                lerp_rgb(mul_rgb(c, 0.55), mul_rgb(self.palette.glow, 0.55), smooth(0.50, 0.72, streak))
            });
        }
        b.finish_raw()
    }
}

/// The second side site goes on around the circle, away from the first one.
fn rng_side(turn: f32) -> f32 {
    TAU - 2.0 * turn + 0.15
}

/// Digs the hive: a chamber in eight of nine places, galleries that join them all, and two mouths. The
/// first mouth looks at the middle of the map and the queen lives as far from it as possible.
fn dig(rng: &mut StdRng, hive: Vec2) -> ([[u8; PLAN]; PLAN], [(Vec2, Vec2); 2]) {
    type Spot = (i32, i32);
    let mut plan = [[b'#'; PLAN]; PLAN];
    let mid = (PLAN / 2) as i32;
    let last = PLAN as i32 - 1;
    // Side that faces the landing site, as (row, column) steps
    let face: Spot = if hive.x.abs() > hive.y.abs() { (0, -(hive.x.signum() as i32)) } else { (-(hive.y.signum() as i32), 0) };
    let flank: Spot = if rng.gen() { (face.1, face.0) } else { (-face.1, -face.0) };
    let mut spots: Vec<Spot> = (0..9).map(|k| (4 + k / 3 * 8 + rng.gen_range(-1..=1), 4 + k % 3 * 8 + rng.gen_range(-1..=1))).collect();
    let far = |s: &Spot| -((s.0 - mid) * face.0 + (s.1 - mid) * face.1);
    spots.sort_by_key(|s| std::cmp::Reverse(far(s) * 100 + (s.0 * 7 + s.1 * 3) % 50));
    let queen = spots.remove(0);
    let spare = rng.gen_range(0..spots.len());
    spots.remove(spare);
    spots.push(queen);
    let mut carve = |r: i32, c: i32| {
        if r > 0 && c > 0 && r < last && c < last {
            plan[r as usize][c as usize] = b'.';
        }
    };
    for (k, &(r, c)) in spots.iter().enumerate() {
        let wide: i32 = if k == 7 { 3 } else { 2 };
        for dr in -wide..=wide {
            for dc in -wide..=wide {
                if dr.abs() + dc.abs() < wide * 2 {
                    carve(r + dr, c + dc);
                }
            }
        }
    }
    let mut gallery = |a: Spot, b: Spot, across: bool| {
        let (mut r, mut c) = a;
        for turn in [across, !across] {
            while if turn { c != b.1 } else { r != b.0 } {
                if turn { c += (b.1 - c).signum() } else { r += (b.0 - r).signum() }
                carve(r, c);
            }
        }
    };
    let gap = |a: Spot, b: Spot| (a.0 - b.0).abs() + (a.1 - b.1).abs();
    // Each chamber to the closest one that is joined already, and a few more to walk in circles
    for k in 1..spots.len() {
        let near = (0..k).min_by_key(|&j| gap(spots[j], spots[k])).unwrap_or(0);
        gallery(spots[near], spots[k], rng.gen());
    }
    for _ in 0..3 {
        let (a, b) = (rng.gen_range(0..spots.len()), rng.gen_range(0..spots.len()));
        gallery(spots[a], spots[b], rng.gen());
    }
    let doors = [face, flank].map(|d| {
        let edge = |k: i32, s: Spot| if k == 0 { s } else if d.0 != 0 { (mid + d.0 * mid, s.1) } else { (s.0, mid + d.1 * mid) };
        let near = spots.iter().copied().min_by_key(|&s| gap(s, (mid + d.0 * mid, mid + d.1 * mid))).unwrap_or((mid, mid));
        let door = edge(1, near);
        gallery(near, door, d.1 != 0);
        (door, d)
    });
    for (mark, &(r, c)) in NESTS.iter().zip(&spots) {
        plan[r as usize][c as usize] = *mark;
    }
    let mouths = doors.map(|((r, c), d)| {
        plan[r as usize][c as usize] = b'M';
        let out = Vec2::new(d.1 as f32, d.0 as f32);
        (hive + Vec2::new((c - mid) as f32, (r - mid) as f32) * CELL + out * CELL * 0.5, out)
    });
    (plan, mouths)
}

pub fn river_water() -> MeshData {
    world().water()
}

/// Seven wax cells stuck together, some of them full of something that shines.
pub fn hex_comb() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let (wax, rim) = (srgb(0.46, 0.33, 0.20), srgb(0.66, 0.50, 0.28));
    for k in 0..7 {
        let a = k as f32 * TAU / 6.0;
        let c = if k == 6 { Vec3::ZERO } else { v3(a.cos(), 0.0, a.sin()) * 1.72 };
        let h = if k == 6 { 2.7 } else { 0.9 + 1.5 * hash2(k, 31) };
        let hex = |r: f32, y: f32| -> Vec<Vec3> { (0..6).map(|j| { let t = (j as f32 + 0.5) * TAU / 6.0; c + v3(t.cos() * r, y, t.sin() * r) }).collect() };
        let deep = h - 0.35 - 0.5 * hash2(k, 5);
        b.mat(MAT_SKIN);
        b.skin(&[hex(1.10, -0.3), hex(1.02, h * 0.55), hex(1.0, h)], true, true, wax);
        b.skin(&[hex(1.0, h), hex(0.80, h + 0.06)], true, true, rim);
        b.skin(&[hex(0.80, h + 0.06), hex(0.78, deep)], true, true, mul_rgb(wax, 0.6));
        let full = hash2(k, 77) > 0.35;
        b.mat(if full { MAT_GLOW } else { MAT_SKIN });
        let lid = hex(0.79, deep + 0.02);
        for j in 1..5 {
            b.tri(lid[0], lid[j], lid[j + 1], if full { [1.0, 0.55, 0.10] } else { [0.02, 0.014, 0.010] }, Vec3::Y);
        }
    }
    b.finish()
}

/// Mound of 16 m, twisted and full of holes with light inside.
pub fn hive_tower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let (flesh, bone) = (srgb(0.33, 0.25, 0.25), srgb(0.58, 0.47, 0.38));
    let m = b.mark();
    let rows: Vec<Vec<Vec3>> = (0..=22)
        .map(|i| {
            let t = i as f32 / 22.0;
            let r = 3.0 * (1.0 - t).powf(0.75) + 0.10 + 0.35 * (t * 14.0).sin().max(0.0) * (1.0 - t);
            let bend = v3((t * 2.6).sin() * 1.1, 0.0, (t * 3.4).cos() * 0.6 - 0.6);
            (0..28).map(|k| {
                let a = k as f32 / 28.0 * TAU;
                let w = 1.0 + 0.16 * (a * 5.0 + t * 7.0).sin();
                bend + v3(a.cos() * r * w, t * 16.3 - 0.4, a.sin() * r * w)
            }).collect()
        })
        .collect();
    b.skin(&rows, true, true, flesh);
    b.paint(m, |p, _, c| lerp_rgb(c, bone, smooth(0.50, 0.72, fbm3(p * 0.8, 3)) * 0.8));
    for k in 0..16 {
        let t = 0.10 + 0.72 * hash2(k, 3);
        let a = k as f32 * 2.399;
        let r = 3.0 * (1.0 - t).powf(0.75) + 0.05;
        let at = v3((t * 2.6).sin() * 1.1 + a.cos() * r, t * 16.3 - 0.4, (t * 3.4).cos() * 0.6 - 0.6 + a.sin() * r);
        let q = Quat::from_rotation_arc(Vec3::Z, v3(a.cos(), 0.0, a.sin()));
        b.mat(MAT_RESIN);
        b.blob(at, v3(0.52, 0.62, 0.34), 2.0, q, 12, bone);
        b.mat(MAT_GLOW);
        b.blob(at + q * Vec3::Z * 0.16, v3(0.32, 0.40, 0.24), 2.0, q, 10, [1.0, 0.46, 0.12]);
    }
    b.finish()
}

/// Swelling of 10 m with folds that run down from pores that shine.
pub fn hive_mound() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let (flesh, bone) = (srgb(0.33, 0.27, 0.27), srgb(0.55, 0.45, 0.36));
    let m = b.mark();
    let rows: Vec<Vec<Vec3>> = (0..=14)
        .map(|i| {
            let t = i as f32 / 14.0;
            let r = 5.2 * (1.0 - t * t).sqrt().max(0.02);
            (0..36).map(|k| {
                let a = k as f32 / 36.0 * TAU;
                let fold = 1.0 + (0.10 * (a * 7.0 + (t * 5.0).sin()).sin() + 0.07 * (a * 3.0 + 1.0).sin()) * (1.0 - t * 0.6);
                v3(a.cos() * r * fold, t.powf(0.8) * 3.3 - 0.2 + 0.25 * (a * 7.0 + 0.8).sin() * (1.0 - t) * t * 4.0, a.sin() * r * fold)
            }).collect()
        })
        .collect();
    b.skin(&rows, true, true, flesh);
    b.paint(m, |p, _, c| lerp_rgb(c, bone, smooth(0.48, 0.70, fbm3(p * 0.7, 3)) * 0.75));
    for k in 0..7 {
        let a = k as f32 * 2.399;
        let t = 0.35 + 0.5 * hash2(k, 21);
        let r = 5.2 * (1.0 - t * t).sqrt();
        let at = v3(a.cos() * r, t.powf(0.8) * 3.3 - 0.2, a.sin() * r);
        let q = Quat::from_rotation_arc(Vec3::Z, v3(a.cos(), 0.9, a.sin()).normalize());
        b.mat(MAT_RESIN);
        b.blob(at, v3(0.55, 0.55, 0.30), 2.0, q, 12, bone);
        b.mat(MAT_GLOW);
        b.blob(at + q * Vec3::Z * 0.16, v3(0.30, 0.30, 0.20), 2.0, q, 10, [1.0, 0.46, 0.12]);
    }
    b.finish()
}

/// Ribs of something that died long ago: an arch of 11 m to walk under.
pub fn rib_arch() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let bone = srgb(0.70, 0.64, 0.54);
    for k in 0..5 {
        let z = k as f32 * 2.3 - 4.6;
        let size = 1.0 - 0.09 * (k as f32 - 1.6).abs();
        for s in [-1.0f32, 1.0] {
            let path: Vec<(Vec3, f32, Rgb)> = (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    let a = t * 1.45;
                    (v3(s * 5.4 * size * a.cos(), a.sin() * 7.4 * size - 0.4, z + t * 0.8), (0.42 - 0.24 * t) * size, mul_rgb(bone, 0.75 + 0.3 * t))
                })
                .collect();
            b.tube_c(&path, 9, true);
        }
    }
    let spine: Vec<(Vec3, f32, Rgb)> = (0..=24).map(|i| { let t = i as f32 / 24.0; (v3(0.0, 6.9 - 1.3 * (t * 2.0 - 0.8).powi(2), t * 11.6 - 5.2), if i % 2 == 0 { 0.62 } else { 0.40 }, bone) }).collect();
    b.tube_c(&spine, 10, true);
    b.finish()
}

/// Bladders on stalks, swollen with light.
pub fn spore_pod() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let (stalk, skin) = (srgb(0.30, 0.34, 0.33), srgb(0.58, 0.34, 0.44));
    for k in 0..5 {
        let a = k as f32 * 2.399;
        let (h, r) = (0.8 + 1.7 * hash2(k, 8), 0.30 + 0.26 * hash2(k, 9));
        let foot = v3(a.cos(), 0.0, a.sin()) * (0.25 + 0.65 * hash2(k, 10));
        let top = foot * 1.7 + Vec3::Y * h;
        b.mat(MAT_SKIN);
        b.tube(&[foot - Vec3::Y * 0.2, foot * 1.1 + Vec3::Y * h * 0.5, top], 0.10, 0.06, 7, stalk);
        let m = b.mark();
        b.blob(top + Vec3::Y * r * 0.7, v3(r, r * 1.35, r), 2.2, Quat::IDENTITY, 14, skin);
        b.paint(m, |p, _, c| lerp_rgb(c, mul_rgb(skin, 0.35), smooth(0.2, 0.9, ((p - top).x.atan2((p - top).z) * 6.0).sin())));
        b.mat(MAT_GLOW);
        b.blob(top + Vec3::Y * r * 1.95, v3(r * 0.42, r * 0.26, r * 0.42), 2.0, Quat::IDENTITY, 10, [1.0, 0.60, 0.85]);
    }
    b.finish()
}

/// Animal that floats like a jellyfish, 3 m across.
pub fn drifter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let ring = |r: f32, y: f32| -> Vec<Vec3> { (0..24).map(|k| { let a = k as f32 / 24.0 * TAU; let w = 1.0 + 0.07 * (a * 6.0).sin(); v3(a.cos() * r * w, y, a.sin() * r * w) }).collect() };
    let m = b.mark();
    b.skin(&[ring(1.45, 0.0), ring(1.5, 0.30), ring(1.25, 0.80), ring(0.7, 1.12), ring(0.01, 1.24)], true, true, srgb(0.52, 0.46, 0.66));
    b.paint(m, |p, _, c| lerp_rgb(c, srgb(0.80, 0.62, 0.78), smooth(0.4, 0.9, (p.x.atan2(p.z) * 6.0).sin())));
    b.skin(&[ring(0.01, 0.34), ring(0.9, 0.22), ring(1.45, 0.0)], true, true, srgb(0.30, 0.24, 0.42));
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        let d = v3(a.cos(), 0.0, a.sin());
        let long = 1.8 + 1.6 * hash2(k, 4);
        let path: Vec<Vec3> = (0..=8).map(|i| { let t = i as f32 / 8.0; d * (1.0 - 0.35 * t + 0.14 * (t * 9.0 + k as f32).sin()) - Vec3::Y * long * t }).collect();
        b.mat(MAT_SKIN);
        b.tube(&path, 0.055, 0.012, 5, srgb(0.62, 0.50, 0.70));
        b.mat(MAT_GLOW);
        b.blob(path[8], Vec3::splat(0.06), 2.0, Quat::IDENTITY, 6, [0.35, 0.95, 1.0]);
    }
    b.blob(v3(0.0, 0.14, 0.0), v3(0.55, 0.26, 0.55), 2.0, Quat::IDENTITY, 12, [0.30, 0.75, 1.0]);
    b.finish_raw()
}

/// Body of a flier, nose +Z, and one of its wings, the left one: it hangs from the origin along +X.
pub fn skimmer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let (back, belly) = (srgb(0.26, 0.24, 0.32), srgb(0.62, 0.52, 0.44));
    let m = b.mark();
    b.loft(&[rz(0.0, 0.0, -1.0, 0.10, 0.08, back), rz(0.0, 0.0, -0.4, 0.34, 0.20, back), rz(0.0, 0.02, 0.5, 0.38, 0.24, back), rz(0.0, 0.0, 1.1, 0.22, 0.16, back), rz(0.0, -0.04, 1.45, 0.06, 0.05, back)], 14, true, true);
    b.paint(m, |_, n, c| lerp_rgb(c, belly, smooth(0.1, -0.6, n.y)));
    b.tube(&[v3(0.0, 0.0, -0.9), v3(0.0, 0.05, -1.9), v3(0.0, -0.02, -3.0)], 0.09, 0.012, 6, back);
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.17, 0.06, 1.12), Vec3::splat(0.05), 2.0, Quat::IDENTITY, 6, [1.0, 0.75, 0.2]);
    }
    b.finish_raw()
}

pub fn skimmer_wing() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let wing = |t: f32| Ring { c: v3(2.3 * t, 0.10 * (t * 3.0).sin(), 0.35 - 0.85 * t * t), u: Vec3::Z * (0.80 * (1.0 - t).powf(0.6) + 0.03), v: Vec3::Y * (0.050 - 0.036 * t), p: 2.4, col: lerp_rgb(srgb(0.28, 0.25, 0.34), srgb(0.58, 0.36, 0.40), t) };
    b.loft(&[wing(0.0), wing(0.25), wing(0.5), wing(0.75), wing(1.0)], 12, true, true);
    b.finish_raw()
}

/// Peaceful grazer of 3 m that crawls like a snail under a plated shell. Nose +Z.
pub fn crawler() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let (skin, shell, edge) = (srgb(0.50, 0.44, 0.40), srgb(0.30, 0.34, 0.36), srgb(0.62, 0.54, 0.36));
    b.loft(&[rz(0.0, 0.14, -1.7, 0.16, 0.12, skin), rz(0.0, 0.24, -1.0, 0.62, 0.24, skin), rz(0.0, 0.30, 0.4, 0.70, 0.30, skin), rz(0.0, 0.42, 1.3, 0.44, 0.34, skin), rz(0.0, 0.50, 1.75, 0.20, 0.18, skin)], 16, true, true);
    b.mat(MAT_CHITIN);
    for k in 0..6 {
        let t = k as f32 / 5.0;
        let size = 1.0 - (t - 0.45).powi(2) * 1.6;
        b.blob(v3(0.0, 0.34, -1.25 + t * 2.0), v3(0.98 * size, 0.98 * size, 0.42), 2.3, Quat::from_rotation_x(-0.35), 18, if k % 2 == 0 { shell } else { mul_rgb(shell, 1.25) });
        b.cyl(v3(0.0, 0.34 + 0.86 * size, -1.32 + t * 2.0), v3(0.0, 0.55 + 1.02 * size, -1.60 + t * 2.0), 0.10, 0.01, 6, edge);
    }
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_SKIN);
        b.tube(&[v3(s * 0.12, 0.60, 1.55), v3(s * 0.28, 1.0, 1.85), v3(s * 0.34, 1.12, 2.10)], 0.045, 0.025, 6, skin);
        b.mat(MAT_GLOW);
        b.blob(v3(s * 0.34, 1.14, 2.12), Vec3::splat(0.075), 2.0, Quat::IDENTITY, 8, [0.45, 1.0, 0.55]);
    }
    b.finish()
}

/// Roofs of the hive are at this height: nothing that flies goes lower over them.
pub const ROOFS: f32 = HIVE_WALL + 4.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seed_gives_a_world_that_can_be_played() {
        for seed in 0..60 {
            let w = Planet::new(seed);
            for (c, r) in w.sites {
                assert!(c.abs().max_element() + r < HALF - 20.0, "seed {seed}: site at {c}");
                assert!(c == Vec2::ZERO || c.distance(w.hive) > 230.0, "seed {seed}: site {c} next to the hive");
                for k in 0..40 {
                    let p = c + Vec2::from_angle(k as f32 * 2.4) * r * (k as f32 / 40.0).sqrt() * 0.9;
                    assert!(w.height(p.x, p.y).abs() < 0.05, "seed {seed}: {p} is not level");
                }
            }
            assert!(w.sites[1].0.distance(w.sites[2].0) > 150.0, "seed {seed}: sites together");
            // Every open cell can be reached from the mouth, and the nests are there
            let start = (0..PLAN * PLAN).find(|k| w.plan[k / PLAN][k % PLAN] == b'M').expect("mouth");
            let mut seen = [false; PLAN * PLAN];
            let mut list = vec![start];
            while let Some(k) = list.pop() {
                if std::mem::replace(&mut seen[k], true) {
                    continue;
                }
                let (r, c) = (k / PLAN, k % PLAN);
                for (dr, dc) in [(0i32, 1i32), (1, 0), (0, -1), (-1, 0)] {
                    let (r, c) = (r as i32 + dr, c as i32 + dc);
                    if (0..PLAN as i32).contains(&r) && (0..PLAN as i32).contains(&c) && w.plan[r as usize][c as usize] != b'#' {
                        list.push(r as usize * PLAN + c as usize);
                    }
                }
            }
            let cells = |f: &dyn Fn(u8) -> bool| (0..PLAN * PLAN).filter(|&k| f(w.plan[k / PLAN][k % PLAN])).collect::<Vec<_>>();
            assert!(cells(&|c| c != b'#').iter().all(|&k| seen[k]), "seed {seed}: a gallery is cut off");
            assert!(NESTS.iter().all(|&n| cells(&|c| c == n).len() == 1), "seed {seed}: a nest is missing");
            assert_eq!(cells(&|c| c == b'M').len(), 2, "seed {seed}: mouths");
            assert!(w.mark(b'Q').distance(w.mouths[0].0) > 60.0, "seed {seed}: the queen is at the door");
        }
    }

    /// Volume enclosed by a mesh: negative if its faces look inward.
    fn volume(m: &MeshData) -> f32 {
        let p = |i: u16| Vec3::from_array(m.vertices[i as usize].position);
        m.indices.chunks_exact(3).map(|t| p(t[0]).dot(p(t[1]).cross(p(t[2])))).sum::<f32>() / 6.0
    }

    #[test]
    fn nothing_is_inside_out() {
        for (name, m) in [("comb", hex_comb()), ("tower", hive_tower()), ("mound", hive_mound()), ("ribs", rib_arch()), ("pod", spore_pod()), ("drifter", drifter()), ("skimmer", skimmer()), ("wing", skimmer_wing()), ("crawler", crawler()), ("asteroid", starship::asteroid())] {
            assert!(volume(&m) > 0.0, "{name}: {}", volume(&m));
        }
    }

    #[test]
    fn the_ground_is_gentle_and_the_rivers_can_be_waded() {
        for seed in 0..12 {
            let w = Planet::new(seed);
            let mut wet = 0;
            for k in 0..20_000 {
                let p = Vec2::new((k % 200) as f32 - 99.5, (k / 200) as f32 * 2.0 - 99.5) * 6.4;
                let h = w.height(p.x, p.y);
                assert!((BED - 0.01..MAX_HEIGHT).contains(&h), "seed {seed}: height {h} at {p}");
                let slope = Vec2::new(w.height(p.x + 0.5, p.y) - h, w.height(p.x, p.y + 0.5) - h).length() * 2.0;
                assert!(slope < 1.1, "seed {seed}: slope {slope} at {p}");
                wet += (h < WATER) as usize;
            }
            assert!(wet > 150, "seed {seed}: only {wet} wet points");
        }
    }
}
