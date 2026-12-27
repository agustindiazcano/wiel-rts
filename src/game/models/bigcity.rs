//! BIG CITY: the plan of the streets, the ground of a block and the models that only this map uses.
//! The city is a grid of 64 m blocks. Streets run along the borders between blocks, so each block
//! owns half of the streets around it and any two neighbours match.

use glam::{Mat4, Quat, Vec2, Vec3};

use super::downtown::{face, panes, rect, shop, slab, windows, Rows};
use super::lettering::text;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TAU: f32 = std::f32::consts::TAU;

pub const BLOCK: f32 = 64.0;
/// Blocks per side that somebody on foot can reach, and rows of scenery around them.
pub const BLOCKS: i32 = 31;
pub const RING: i32 = 3;
/// Blocks between the edge of the map and the old town, which counts its own from here. Its dice use
/// that count, so it stays the same however big the map is.
pub const OLD: i32 = 9;
/// Lines of the two highways: the one along Z, up to the sea, and the one along X.
pub const HIGHWAY: (i32, i32) = (25, 5);
/// First block of the military base, and its blocks per side.
pub const BASE: (i32, i32) = (25, 6);
pub const BASE_SIDE: i32 = 4;
/// Half side of the city, and of the square that units reach.
pub const HALF: f32 = BLOCK * BLOCKS as f32 * 0.5;
pub const WALK: f32 = HALF - 4.0;
pub const CURB_H: f32 = 0.15;
pub const SIDEWALK: f32 = 4.5;
const STREET_HALF: f32 = 7.0;
const AVENUE_HALF: f32 = 10.0;
const HIGHWAY_HALF: f32 = 14.0;
/// Meters of sand that go down to the water, and how deep they end.
const SHORE: f32 = 36.0;
const SHORE_DEEP: f32 = -2.3;
/// Half width of the footpaths of the park.
pub const PATH_HALF: f32 = 2.2;
pub const WATER_Y: f32 = -1.4;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum District {
    Center,
    /// Rows of brick houses, and further out houses with a garden.
    Rows,
    Homes,
    Port,
    Park,
    Bay,
    Beach,
    Forest,
    /// Farmland around the city.
    Field,
    /// Military base.
    Base,
}

impl District {
    /// Without streets nor walks of its own.
    pub fn is_wild(self) -> bool {
        matches!(self, District::Forest | District::Field | District::Base)
    }
}

pub fn district(ix: i32, iz: i32) -> District {
    let (u, w) = (ix - OLD, iz - OLD);
    let center = |i: i32| (4..=8).contains(&i);
    let ring = |i: i32| (2..=10).contains(&i);
    let base = |i: i32, first: i32| (first..first + BASE_SIDE).contains(&i);
    if iz >= BLOCKS {
        District::Bay
    } else if iz >= BLOCKS - 2 && (12..=23).contains(&ix) {
        District::Port
    } else if iz == BLOCKS - 1 {
        District::Beach
    } else if base(ix, BASE.0) && base(iz, BASE.1) {
        District::Base
    } else if ix < 5 || iz < HIGHWAY.1 && ix < 14 || ix >= HIGHWAY.0 && (14..=20).contains(&iz) {
        District::Forest
    } else if ix >= HIGHWAY.0 || iz < HIGHWAY.1 {
        District::Field
    } else if (9..=11).contains(&u) && (5..=7).contains(&w) {
        District::Park
    } else if center(u) && center(w) {
        District::Center
    } else if ring(u) && ring(w) || (12..=18).contains(&ix) && (20..=23).contains(&iz) || (12..=23).contains(&ix) && iz >= BLOCKS - 4 {
        District::Rows
    } else {
        District::Homes
    }
}

/// The big public buildings, each one with a block of its own next to where the squad starts.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Civic {
    Police,
    Hospital,
    Mall,
}

pub fn civic(ix: i32, iz: i32) -> Option<Civic> {
    match (ix - OLD, iz - OLD) {
        (8, 8) => Some(Civic::Mall),
        (5, 9) => Some(Civic::Hospital),
        (7, 9) => Some(Civic::Police),
        _ => None,
    }
}

/// What runs along one border of a block.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Street,
    Avenue,
    Path,
    Quay,
    Highway,
    /// Nothing: the ground goes on.
    Open,
}

impl Side {
    /// Half width of the roadway, 0 where nobody drives.
    pub fn road(self) -> f32 {
        match self {
            Side::Street => STREET_HALF,
            Side::Avenue => AVENUE_HALF,
            Side::Highway => HIGHWAY_HALF,
            Side::Path | Side::Quay | Side::Open => 0.0,
        }
    }

    /// Whether it has a sidewalk, with people on it.
    pub fn is_street(self) -> bool {
        matches!(self, Side::Street | Side::Avenue)
    }

    /// Meters between the border and where a lot can start.
    pub fn margin(self) -> f32 {
        match self {
            Side::Path => PATH_HALF + 0.6,
            Side::Quay => 7.0,
            Side::Open => 0.0,
            _ => self.road() + SIDEWALK,
        }
    }
}

/// The border between two neighbours: number `line` of its axis.
fn border(a: District, b: District, along_x: bool, line: i32) -> Side {
    let either = |d: District| a == d || b == d;
    if a == District::Park && b == District::Park {
        Side::Path
    } else if either(District::Bay) {
        if either(District::Beach) || a == b { Side::Open } else { Side::Quay }
    } else if a == District::Beach && b == District::Beach {
        Side::Open
    } else if line == if along_x { HIGHWAY.1 } else { HIGHWAY.0 } {
        Side::Highway
    } else if a.is_wild() && b.is_wild() {
        Side::Open
    } else if either(District::Beach) {
        // The seafront
        if a.is_wild() || b.is_wild() { Side::Open } else { Side::Avenue }
    } else if if along_x { [4, 8] } else { [4, 7] }.contains(&(line - OLD)) {
        Side::Avenue
    } else {
        Side::Street
    }
}

/// Sides of a block: -X, +X, -Z and +Z.
pub fn sides(ix: i32, iz: i32) -> [Side; 4] {
    let d = district(ix, iz);
    [
        border(d, district(ix - 1, iz), false, ix),
        border(d, district(ix + 1, iz), false, ix + 1),
        border(d, district(ix, iz - 1), true, iz),
        border(d, district(ix, iz + 1), true, iz + 1),
    ]
}

pub fn block_at(x: f32, z: f32) -> (i32, i32) {
    (((x + HALF) / BLOCK).floor() as i32, ((z + HALF) / BLOCK).floor() as i32)
}

/// Middle of a block.
pub fn middle(ix: i32, iz: i32) -> Vec3 {
    let c = |i: i32| (i as f32 + 0.5) * BLOCK - HALF;
    v3(c(ix), 0.0, c(iz))
}

pub fn height(x: f32, z: f32) -> f32 {
    let (ix, iz) = block_at(x, z);
    let d = district(ix, iz);
    if d == District::Bay {
        return if district(ix, BLOCKS - 1) == District::Beach { SHORE_DEEP } else { 0.0 };
    }
    let c = middle(ix, iz);
    let (u, w) = (x - c.x, z - c.z);
    let h = BLOCK * 0.5;
    let s = sides(ix, iz);
    let road = u < s[0].road() - h || u > h - s[1].road() || w < s[2].road() - h || w > h - s[3].road();
    if road {
        0.0
    } else if d == District::Beach {
        sand(w)
    } else {
        CURB_H
    }
}

/// Whether `p` is on the sand of the beach, dry or under the water.
pub fn on_sand(p: Vec2) -> bool {
    let (ix, iz) = block_at(p.x, p.y);
    iz == BLOCKS - 1 && district(ix, iz) == District::Beach && p.y > middle(ix, iz).z - BLOCK * 0.5 + sides(ix, iz)[2].margin()
}

/// Height of the beach, by the place in its block along Z.
fn sand(w: f32) -> f32 {
    let t = ((w - BLOCK * 0.5) / SHORE + 1.0).clamp(0.0, 1.0);
    CURB_H + (SHORE_DEEP - CURB_H) * t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------------- ground

/// Everything that makes the ground of two blocks different.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Tile {
    pub floor: District,
    pub sides: [Side; 4],
}

impl Tile {
    pub fn of(ix: i32, iz: i32) -> Self {
        // The ones that look the same share their mesh
        let floor = match district(ix, iz) {
            District::Homes => District::Park,
            District::Rows => District::Center,
            d => d,
        };
        Self { floor, sides: sides(ix, iz) }
    }
}

const ASPHALT: Rgb = [0.062, 0.062, 0.064];
const PAVING: Rgb = [0.21, 0.205, 0.19];
const WHITE: Rgb = [0.50, 0.50, 0.47];
const YELLOW: Rgb = [0.52, 0.38, 0.06];
const LAWN: Rgb = [0.080, 0.108, 0.042];
const GRAVEL: Rgb = [0.30, 0.255, 0.18];

fn flat(b: &mut MeshBuilder, x: [f32; 2], z: [f32; 2], y: f32, c: Rgb) {
    if x[1] - x[0] > 1e-3 && z[1] - z[0] > 1e-3 {
        b.quad([v3(x[0], y, z[0]), v3(x[0], y, z[1]), v3(x[1], y, z[1]), v3(x[1], y, z[0])], c, Vec3::Y);
    }
}

/// `flat` cut in squares of about `step`, each with its own tone.
fn mottled(b: &mut MeshBuilder, x: [f32; 2], z: [f32; 2], y: f32, c: Rgb, step: f32, k: f32) {
    let (nx, nz) = (((x[1] - x[0]) / step).ceil().max(1.0) as i32, ((z[1] - z[0]) / step).ceil().max(1.0) as i32);
    let at = |r: [f32; 2], i: i32, n: i32| r[0] + (r[1] - r[0]) * i as f32 / n as f32;
    for i in 0..nx {
        for j in 0..nz {
            let tone = 1.0 + k * (hash2(i * 7 + x[0] as i32, j * 5 + z[0] as i32) - 0.5);
            flat(b, [at(x, i, nx), at(x, i + 1, nx)], [at(z, j, nz), at(z, j + 1, nz)], y, mul_rgb(c, tone));
        }
    }
}

/// Ground of a block around its middle. The far version keeps the shapes and drops the paint.
pub fn ground(tile: Tile, far: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let h = BLOCK * 0.5;
    let road = tile.sides.map(Side::road);
    // Raised part: from curb to curb
    let (x0, x1, z0, z1) = (-h + road[0], h - road[1], -h + road[2], h - road[3]);
    let (step, k) = if far { (BLOCK, 0.0) } else { (8.0, 0.35) };
    for (x, z) in [([-h, x0], [-h, h]), ([x1, h], [-h, h]), ([x0, x1], [-h, z0]), ([x0, x1], [z1, h])] {
        mottled(&mut b, x, z, 0.0, ASPHALT, step, k);
    }
    // Walks along the roads and the quay, and what fills the lot
    let walk = |s: Side| match s {
        Side::Quay => 7.0,
        Side::Street | Side::Avenue => SIDEWALK,
        _ => 0.0,
    };
    let (a0, a1, c0, c1) = (x0 + walk(tile.sides[0]), x1 - walk(tile.sides[1]), z0 + walk(tile.sides[2]), z1 - walk(tile.sides[3]));
    let slab = if far { BLOCK } else { 2.6 };
    let tone = if far { 0.0 } else { 0.22 };
    for (x, z) in [([x0, a0], [z0, z1]), ([a1, x1], [z0, z1]), ([a0, a1], [z0, c0]), ([a0, a1], [c1, z1])] {
        mottled(&mut b, x, z, CURB_H, PAVING, slab, tone);
    }
    let (floor, mat) = match tile.floor {
        District::Beach => (srgb(0.80, 0.72, 0.55), MAT_TERRAIN),
        District::Forest => ([0.062, 0.070, 0.030], MAT_TERRAIN),
        District::Field => ([0.150, 0.135, 0.055], MAT_TERRAIN),
        District::Base => (mul_rgb(PAVING, 0.70), MAT_CONCRETE),
        District::Homes | District::Park => (LAWN, MAT_TERRAIN),
        District::Port => (mul_rgb(PAVING, 0.62), MAT_CONCRETE),
        _ => (mul_rgb(PAVING, 0.48), MAT_CONCRETE),
    };
    b.mat(mat);
    if tile.floor == District::Beach {
        // Strips that go down to the water
        let (rows, columns) = if far { (8, 1) } else { (24, 12) };
        for j in 0..rows {
            let z = |j: i32| c0 + (c1 - c0) * j as f32 / rows as f32;
            for i in 0..columns {
                let x = |i: i32| a0 + (a1 - a0) * i as f32 / columns as f32;
                let at = |i: i32, j: i32| v3(x(i), sand(z(j)), z(j));
                // Dark where the waves reach
                let wet = smooth(-0.7, -1.3, sand(z(j)));
                let k = (1.0 - 0.45 * wet) * if far { 1.0 } else { 0.92 + 0.16 * hash2(i, j) };
                b.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], mul_rgb(floor, k), Vec3::Y);
            }
        }
    } else {
        mottled(&mut b, [a0, a1], [c0, c1], CURB_H, floor, if far { BLOCK } else { 5.0 }, if far { 0.0 } else { 0.30 });
    }
    if tile.floor == District::Field && !far {
        // Furrows
        let mut x = a0 + 4.0;
        while x < a1 - 4.0 {
            flat(&mut b, [x, x + 0.7], [c0 + 4.0, c1 - 4.0], CURB_H + 0.012, mul_rgb(floor, 0.62));
            x += 1.9;
        }
    }
    b.mat(MAT_CONCRETE);
    for (k, s) in tile.sides.into_iter().enumerate() {
        // Half of a gravel path
        let strip = |w: f32| match k {
            0 => ([-h, -h + w], [z0, z1]),
            1 => ([h - w, h], [z0, z1]),
            2 => ([x0, x1], [-h, -h + w]),
            _ => ([x0, x1], [h - w, h]),
        };
        match s {
            Side::Path => {
                let (x, z) = strip(PATH_HALF);
                flat(&mut b, x, z, CURB_H + if k < 2 { 0.014 } else { 0.018 }, GRAVEL);
            }
            Side::Quay => {
                // Wall of the dock, down to the bed of the bay
                b.quad([v3(-h, CURB_H, h), v3(h, CURB_H, h), v3(h, -5.0, h), v3(-h, -5.0, h)], mul_rgb(PAVING, 0.55), Vec3::Z);
                let (x, z) = strip(0.7);
                flat(&mut b, x, z, CURB_H + 0.014, mul_rgb(YELLOW, 0.8));
            }
            Side::Open => {}
            _ => {
                let (p, q, n) = match k {
                    0 => (v3(x0, 0.0, z0), v3(x0, 0.0, z1), Vec3::NEG_X),
                    1 => (v3(x1, 0.0, z0), v3(x1, 0.0, z1), Vec3::X),
                    2 => (v3(x0, 0.0, z0), v3(x1, 0.0, z0), Vec3::NEG_Z),
                    _ => (v3(x0, 0.0, z1), v3(x1, 0.0, z1), Vec3::Z),
                };
                b.quad([p, q, q + Vec3::Y * CURB_H, p + Vec3::Y * CURB_H], mul_rgb(PAVING, 1.1), n);
            }
        }
    }
    if far {
        return b.finish_raw();
    }

    // Paint. `u` runs along the border and `w` goes from it into the block.
    let mut mark = |k: usize, u: [f32; 2], w: [f32; 2], y: f32, c: Rgb| match k {
        0 => flat(&mut b, [-h + w[0], -h + w[1]], u, y, c),
        1 => flat(&mut b, [h - w[1], h - w[0]], u, y, c),
        2 => flat(&mut b, u, [-h + w[0], -h + w[1]], y, c),
        _ => flat(&mut b, u, [h - w[1], h - w[0]], y, c),
    };
    for k in 0..4 {
        let half = road[k];
        let ends = if k < 2 { [road[2], road[3]] } else { [road[0], road[1]] };
        let inside = if k < 2 { [z0, z1] } else { [x0, x1] };
        if half == 0.0 {
            continue;
        }
        let highway = tile.sides[k] == Side::Highway;
        let curb = [half, half + 0.26];
        mark(k, inside, curb, CURB_H + 0.012, mul_rgb(PAVING, 1.3));
        if highway {
            mark(k, [-h, h], [half - 1.7, half - 1.5], 0.018, mul_rgb(WHITE, 0.9));
        }
        // Room for the crosswalks at the crossings
        let cut = |e: f32| if e > 0.0 { e + 6.0 } else { 0.0 };
        let (from, to) = (-h + cut(ends[0]), h - cut(ends[1]));
        let mut u = from;
        let mut n = 0;
        while u < to - 0.5 {
            let end = (u + 3.0).min(to);
            mark(k, [u, end], [0.10, 0.24], 0.018, mul_rgb(YELLOW, 0.7 + 0.5 * hash2(n, k as i32)));
            if highway && n % 3 == 0 {
                for w in [4.6, 8.6] {
                    mark(k, [u, end], [w, w + 0.18], 0.018, mul_rgb(WHITE, 0.8));
                }
            } else if half > 8.0 && n % 3 == 0 {
                mark(k, [u, end], [half * 0.46, half * 0.46 + 0.15], 0.018, mul_rgb(WHITE, 0.6 + 0.5 * hash2(n, 9)));
            }
            u = end;
            n += 1;
        }
        // Bays of the parked cars
        let mut u = from + 4.0;
        while u < to - 2.0 && !highway {
            mark(k, [u, u + 0.10], [half - 2.3, half - 0.2], 0.018, mul_rgb(WHITE, 0.6));
            u += 6.4;
        }
        for (e, end) in ends.into_iter().enumerate() {
            if end == 0.0 {
                continue;
            }
            let along = |a: f32, z: f32| if e == 0 { [-h + end + a, -h + end + z] } else { [h - end - z, h - end - a] };
            let mut w = 0.35;
            while w < half - 0.6 {
                mark(k, along(0.8, 4.2), [w, w + 0.70], 0.018, mul_rgb(WHITE, 0.55 + 0.5 * hash2((w * 3.0) as i32, e as i32 + k as i32 * 3)));
                w += 1.42;
            }
            // Cars keep to the right: only one half of each arm stops here
            if (e == 0) == matches!(k, 0 | 3) {
                mark(k, along(5.0, 5.4), [0.3, half - 0.4], 0.018, mul_rgb(WHITE, 0.8));
            }
        }
    }
    // Patches, oil and manholes on the four roads
    for i in 0..26 {
        let k = i as usize % 4;
        if road[k] == 0.0 {
            continue;
        }
        let (u, w) = ((hash2(i, 3) - 0.5) * (BLOCK - 4.0), 0.8 + hash2(i, 5) * (road[k] - 2.2));
        let (l, d) = (0.4 + hash2(i, 7) * 1.5, 0.3 + hash2(i, 11) * 0.8);
        mark(k, [(u - l).max(-h), (u + l).min(h)], [w, w + d], 0.011, mul_rgb(ASPHALT, 0.55 + 0.9 * hash2(i, 13)));
    }
    // Joints of the walks
    for k in 0..4 {
        if !tile.sides[k].is_street() {
            continue;
        }
        let inside = if k < 2 { [z0, z1] } else { [x0, x1] };
        mark(k, inside, [road[k] + 2.4, road[k] + 2.45], CURB_H + 0.012, mul_rgb(PAVING, 0.6));
        let mut u = inside[0] + 2.6;
        while u < inside[1] {
            mark(k, [u, u + 0.05], [road[k] + 0.26, road[k] + SIDEWALK], CURB_H + 0.012, mul_rgb(PAVING, 0.6));
            u += 2.6;
        }
    }
    b.finish_raw()
}

/// Water of the bay, from the quay to the horizon, around (0, 0, HALF).
pub fn bay() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WATER);
    for i in 0..52 {
        for j in 0..14 {
            // It starts under the quay, where the sand goes down to it
            let (x, z) = (-2600.0 + i as f32 * 100.0, j as f32 * 100.0 - 30.0);
            flat(&mut b, [x, x + 100.0], [z, z + 100.0], WATER_Y, srgb(0.13, 0.24, 0.27));
        }
    }
    b.finish_raw()
}

/// Land past the last block and the bed of the bay, so that nothing ends in the sky.
pub fn outskirts() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (r, e) = (HALF + RING as f32 * BLOCK, 2600.0);
    let land = [0.10, 0.11, 0.09];
    for (x, z) in [([-e, e], [-e, -r]), ([-e, -r], [-r, HALF]), ([r, e], [-r, HALF])] {
        flat(&mut b, x, z, -0.02, land);
    }
    flat(&mut b, [-e, e], [HALF, HALF + 1400.0], -5.0, [0.02, 0.035, 0.04]);
    b.finish_raw()
}

// ---------------------------------------------------------------------------------- homes

/// House with a garden: front plane z = 0, porch in front of it.
pub const HOUSE: Vec3 = v3c(10.0, 8.4, 9.0);

const fn v3c(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Two storeys of clapboard under a gable roof. `kind` 0: gable to the sides; 1: gable to the street.
pub fn house(kind: usize) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let Vec3 { x: w, y: top, z: d } = HOUSE;
    let eave = 5.7;
    // Nearly white: each house has its own tint.
    let (wall, trim) = (srgb(0.80, 0.79, 0.75), srgb(0.90, 0.89, 0.86));
    for s in 0..4 {
        let len = face(&mut b, s, w, d);
        let cols = if s % 2 == 0 { 4 } else { 3 };
        windows(&mut b, len, Rows { y0: 0.35, floor: 2.65, rows: 2, cols, win: (1.0, 1.35), sill: 0.75, depth: 0.10, wall, trim, mat: MAT_PLAIN, lit: 0.18, seed: 11 + s as i32 + kind as i32 * 9, dressed: false });
        b.mat(MAT_CONCRETE);
        slab(&mut b, [-len * 0.5, len * 0.5], [0.0, 0.35], [-0.1, 0.08], [0.16, 0.155, 0.15]);
        // Clapboards and corner boards
        b.mat(MAT_PLAIN);
        for k in 0..3 {
            let y = [0.36, 3.0, eave - 0.12][k];
            slab(&mut b, [-len * 0.5, len * 0.5], [y, y + 0.12], [0.0, 0.05], trim);
        }
        for x in [-len * 0.5 + 0.09, len * 0.5 - 0.09] {
            slab(&mut b, [x - 0.09, x + 0.09], [0.35, eave], [0.0, 0.06], trim);
        }
    }
    b.set_xf(Mat4::IDENTITY);
    // Roof: ridge along X, or along Z
    let shingle = srgb(0.36, 0.33, 0.32);
    let (o, y0) = (0.45f32, eave - 0.15);
    let (hx, zf, zb) = (w * 0.5 + o, o, -d - o);
    let mid = -d * 0.5;
    b.mat(MAT_STONE);
    let mut slope = |p: [Vec3; 4], n: Vec3| {
        // Courses of shingles
        for k in 0..6 {
            let (a, z) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
            let c = mul_rgb(shingle, 0.86 + 0.24 * hash2(k, kind as i32));
            b.quad([p[0].lerp(p[3], a), p[1].lerp(p[2], a), p[1].lerp(p[2], z), p[0].lerp(p[3], z)], c, n);
        }
        let drop = Vec3::Y * -0.16;
        b.quad([p[0] + drop, p[1] + drop, p[2] + drop, p[3] + drop], [0.08; 3], -n);
        b.quad([p[0], p[1], p[1] + drop, p[0] + drop], trim, v3(n.x, 0.0, n.z));
    };
    if kind == 0 {
        slope([v3(-hx, y0, zf), v3(hx, y0, zf), v3(hx, top, mid), v3(-hx, top, mid)], v3(0.0, 1.0, 0.5));
        slope([v3(-hx, y0, zb), v3(hx, y0, zb), v3(hx, top, mid), v3(-hx, top, mid)], v3(0.0, 1.0, -0.5));
        b.mat(MAT_PLAIN);
        for s in [-1.0f32, 1.0] {
            b.tri(v3(s * w * 0.5, eave, 0.0), v3(s * w * 0.5, eave, -d), v3(s * w * 0.5, top - 0.1, mid), wall, Vec3::X * s);
        }
    } else {
        slope([v3(-hx, y0, zf), v3(-hx, y0, zb), v3(0.0, top, zb), v3(0.0, top, zf)], v3(-0.5, 1.0, 0.0));
        slope([v3(hx, y0, zf), v3(hx, y0, zb), v3(0.0, top, zb), v3(0.0, top, zf)], v3(0.5, 1.0, 0.0));
        b.mat(MAT_PLAIN);
        for (z, s) in [(0.0f32, 1.0f32), (-d, -1.0)] {
            b.tri(v3(-w * 0.5, eave, z), v3(w * 0.5, eave, z), v3(0.0, top - 0.1, z), wall, Vec3::Z * s);
        }
        b.mat(MAT_PLAIN);
        rect(&mut b, [-0.5, 0.5], [6.2, 7.1], 0.03, [0.05, 0.06, 0.07]);
    }
    // Chimney
    b.mat(MAT_STONE);
    b.bx(v3(w * 0.28, 7.5, -d * 0.66), v3(0.8, 3.0, 0.8), srgb(0.46, 0.27, 0.22));
    b.bx(v3(w * 0.28, 9.0, -d * 0.66), v3(0.95, 0.16, 0.95), [0.14; 3]);
    // Porch: deck, steps, posts, roof and door
    let px = if kind == 0 { 0.0 } else { -2.4 };
    b.mat(MAT_WOOD);
    b.bx(v3(px, 0.17, 0.95), v3(4.2, 0.34, 1.9), srgb(0.44, 0.40, 0.36));
    b.bx(v3(px, 0.08, 2.05), v3(1.5, 0.16, 0.4), srgb(0.44, 0.40, 0.36));
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(px + s * 1.95, 1.5, 1.75), v3(0.14, 2.4, 0.14), trim);
    }
    b.bx(v3(px, 2.76, 0.98), v3(4.5, 0.16, 2.1), mul_rgb(shingle, 1.0));
    let paint = [srgb(0.46, 0.13, 0.11), srgb(0.13, 0.25, 0.36)][kind % 2];
    b.bx(v3(px, 1.36, 0.02), v3(1.02, 2.05, 0.10), paint);
    b.bx(v3(px + 0.38, 1.30, 0.10), v3(0.07, 0.07, 0.07), [0.45, 0.38, 0.18]);
    b.finish_raw()
}

/// Building with a gable roof for the distance. `along_x`: the ridge runs along X.
struct Gable {
    size: Vec3,
    eave: f32,
    along_x: bool,
    wall: Rgb,
    roof: Rgb,
}

impl Gable {
    /// `panes` draws the openings of one side: side, its length.
    fn build(&self, mut panes: impl FnMut(&mut MeshBuilder, usize, f32)) -> MeshBuilder {
        let mut b = MeshBuilder::new(MAT_PLAIN);
        let Vec3 { x: w, y: top, z: d } = self.size;
        let e = self.eave;
        for s in 0..4 {
            let len = face(&mut b, s, w, d);
            rect(&mut b, [-len * 0.5, len * 0.5], [0.0, e], 0.0, self.wall);
            panes(&mut b, s, len);
        }
        b.set_xf(Mat4::IDENTITY);
        b.mat(MAT_STONE);
        let (hx, mid, o) = (w * 0.5, -d * 0.5, 0.4);
        if self.along_x {
            for (z, n) in [(o, 0.5f32), (-d - o, -0.5)] {
                b.quad([v3(-hx - o, e - 0.15, z), v3(hx + o, e - 0.15, z), v3(hx + o, top, mid), v3(-hx - o, top, mid)], self.roof, v3(0.0, 1.0, n));
            }
            b.mat(MAT_PLAIN);
            for s in [-1.0f32, 1.0] {
                b.tri(v3(s * hx, e, 0.0), v3(s * hx, e, -d), v3(s * hx, top - 0.1, mid), self.wall, Vec3::X * s);
            }
        } else {
            for s in [-1.0f32, 1.0] {
                b.quad([v3(s * (hx + o), e - 0.15, o), v3(s * (hx + o), e - 0.15, -d - o), v3(0.0, top, -d - o), v3(0.0, top, o)], self.roof, v3(s * 0.5, 1.0, 0.0));
            }
            b.mat(MAT_PLAIN);
            for (z, n) in [(0.0, Vec3::Z), (-d, Vec3::NEG_Z)] {
                b.tri(v3(-hx, e, z), v3(hx, e, z), v3(0.0, top - 0.1, z), self.wall, n);
            }
        }
        b
    }
}

pub fn house_far(kind: usize, far: bool) -> MeshData {
    let g = Gable { size: HOUSE, eave: 5.7, along_x: kind == 0, wall: srgb(0.78, 0.77, 0.73), roof: srgb(0.35, 0.32, 0.31) };
    let mut b = g.build(|b, s, len| {
        let cols = if s % 2 == 0 { 4 } else { 3 };
        for r in 0..2 {
            for c in 0..cols {
                if far && (c + r) % 2 == 0 {
                    continue;
                }
                let x = -len * 0.5 + (c as f32 + 0.5) * len / cols as f32;
                let y = 0.35 + 0.75 + r as f32 * 2.65;
                let lit = hash2(c as i32 * 5 + 11 + s as i32 + kind as i32 * 9, r * 3 + (11 + s as i32 + kind as i32 * 9) * 7) < 0.18;
                b.mat(if lit { MAT_GLOW } else { MAT_PLAIN });
                rect(b, [x - 0.5, x + 0.5], [y, y + 1.35], 0.08, if lit { [0.16, 0.12, 0.07] } else { [0.05, 0.06, 0.07] });
            }
        }
        b.mat(MAT_PLAIN);
    });
    let px = if kind == 0 { 0.0 } else { -2.4 };
    b.mat(MAT_STONE);
    b.bx(v3(HOUSE.x * 0.28, 7.5, -HOUSE.z * 0.66), v3(0.8, 3.0, 0.8), srgb(0.46, 0.27, 0.22));
    b.bx(v3(px, 2.76, 0.98), v3(4.5, 0.16, 2.1), srgb(0.35, 0.32, 0.31));
    b.finish_raw()
}

pub fn warehouse_far(far: bool) -> MeshData {
    let sheet = srgb(0.60, 0.62, 0.62);
    let g = Gable { size: WAREHOUSE, eave: 8.2, along_x: true, wall: sheet, roof: srgb(0.45, 0.45, 0.44) };
    g.build(|b, s, len| {
        rect(b, [-len * 0.5, len * 0.5], [0.0, 1.1], 0.08, [0.20, 0.20, 0.19]);
        for k in 0..if far { 0 } else { (len / 4.0) as i32 } {
            let x = -len * 0.5 + 1.0 + k as f32 * 4.0;
            rect(b, [x, x + 2.6], [6.3, 7.4], 0.10, mul_rgb([0.07, 0.09, 0.10], 0.7 + 0.7 * hash2(k, 5)));
        }
        if s % 2 == 0 {
            for k in 0..4 {
                let x = -12.6 + k as f32 * 8.4;
                rect(b, [x - 2.0, x + 2.0], [0.0, 4.4], 0.2, srgb(0.46, 0.39, 0.25));
            }
            rect(b, [-7.4, 7.4], [5.35, 6.25], 0.14, srgb(0.22, 0.33, 0.42));
        }
    })
    .finish_raw()
}

/// Two floors of shops and lobbies around the foot of a tower.
pub const PODIUM: Vec3 = v3c(39.0, 8.6, 39.0);

pub fn podium() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let Vec3 { x: w, y: h, z: d } = PODIUM;
    let stone = srgb(0.66, 0.64, 0.60);
    let names = [["NORTHWIND BANK", "CAFE ALBA"], ["ORBIT BOOKS", "FERRO SHOES"], ["DELTA TRAVEL", "HALO OPTICS"], ["PAPER LANE", "RIVER GRILL"]];
    for s in 0..4 {
        // Around the origin, not behind its front
        b.set_xf(Mat4::IDENTITY);
        let len = if s % 2 == 0 { w } else { d };
        let out = Quat::from_rotation_y(s as f32 * TAU * 0.25);
        b.set_xf(Mat4::from_rotation_translation(out, out * v3(0.0, 0.0, len * 0.5)));
        let bays = [-len * 0.5 + 0.8, -len * 0.5 + 10.6, len * 0.5 - 10.6, len * 0.5 - 0.8];
        let paint = [srgb(0.15, 0.22, 0.32), srgb(0.42, 0.14, 0.12), srgb(0.14, 0.28, 0.20), srgb(0.24, 0.20, 0.17)];
        shop(&mut b, [bays[0], bays[1] - 0.5], 4.6, names[s][0], paint[s], None, s as i32);
        shop(&mut b, [bays[2] + 0.5, bays[3]], 4.6, names[s][1], paint[(s + 2) % 4], Some(paint[(s + 2) % 4]), s as i32 + 4);
        // Lobby: tall glass between columns
        b.mat(MAT_PLAIN);
        panes(&mut b, [bays[1], bays[2]], [0.0, 4.6], -0.9, [0.045, 0.060, 0.070]);
        b.mat(MAT_GLOW);
        rect(&mut b, [bays[1] + 1.2, bays[2] - 1.2], [3.7, 3.9], -0.86, [0.32, 0.26, 0.16]);
        b.mat(MAT_PAINT);
        let n = 9;
        for k in 0..=n {
            let x = bays[1] + (bays[2] - bays[1]) * k as f32 / n as f32;
            slab(&mut b, [x - 0.05, x + 0.05], [0.0, 4.6], [-0.9, -0.8], [0.10; 3]);
        }
        b.mat(MAT_CONCRETE);
        for x in [-len * 0.5 + 0.4, bays[1] - 0.25, bays[1] + 5.6, bays[2] - 5.6, bays[2] + 0.25, len * 0.5 - 0.4] {
            slab(&mut b, [x - 0.4, x + 0.4], [0.0, 4.6], [-0.9, 0.06], stone);
        }
        rect(&mut b, [-len * 0.5, len * 0.5], [4.6, 5.3], 0.0, stone);
        rect(&mut b, [-len * 0.5, len * 0.5], [7.6, h], 0.0, stone);
        slab(&mut b, [-len * 0.5 - 0.3, len * 0.5 + 0.3], [h - 0.25, h + 0.1], [0.0, 0.3], mul_rgb(stone, 1.08));
        slab(&mut b, [-len * 0.5, len * 0.5], [4.6, 4.85], [0.0, 0.35], mul_rgb(stone, 1.05));
        // Second floor
        let n = 12;
        let step = len / n as f32;
        for k in 0..n {
            let x = -len * 0.5 + k as f32 * step;
            b.mat(MAT_CONCRETE);
            rect(&mut b, [x, x + 0.6], [5.3, 7.6], 0.0, stone);
            b.quad([v3(x + 0.6, 5.3, 0.0), v3(x + 0.6, 5.3, -0.3), v3(x + 0.6, 7.6, -0.3), v3(x + 0.6, 7.6, 0.0)], mul_rgb(stone, 0.6), Vec3::X);
            let lit = hash2(k, s as i32 + 20) < 0.2;
            b.mat(if lit { MAT_GLOW } else { MAT_PLAIN });
            panes(&mut b, [x + 0.6, x + step], [5.3, 7.6], -0.3, if lit { [0.16, 0.13, 0.08] } else { mul_rgb([0.045, 0.058, 0.070], 0.7 + 0.6 * hash2(k, s as i32)) });
        }
    }
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_CONCRETE);
    flat(&mut b, [-w * 0.5, w * 0.5], [-d * 0.5, d * 0.5], h - 0.1, [0.13, 0.13, 0.125]);
    b.finish_raw()
}

/// Picket fence along X, 4 m.
pub const FENCE: Vec3 = v3c(4.0, 1.05, 0.10);
/// Posts of the signs over the highway, from its middle: on the walls of the viaduct.
const SIGN_POST: f32 = super::viaduct::WIDE - 0.15;

/// Signs over both ways of the highway, across X. Who drives to +Z reads the back.
pub fn road_sign() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let steel = srgb(0.52, 0.54, 0.55);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * SIGN_POST, 0.0, 0.0), v3(s * SIGN_POST, 7.6, 0.0), 0.20, 0.16, 10, steel);
    }
    for y in [6.2f32, 7.4] {
        b.bx(v3(0.0, y, 0.0), v3(SIGN_POST * 2.0, 0.14, 0.14), steel);
    }
    for k in 0..20 {
        let x = |k: i32| -SIGN_POST + k as f32 * SIGN_POST * 0.1;
        let (a, c) = if k % 2 == 0 { (6.2, 7.4) } else { (7.4, 6.2) };
        b.cyl(v3(x(k), a, 0.0), v3(x(k + 1), c, 0.0), 0.05, 0.05, 5, steel);
    }
    b.mat(MAT_PAINT);
    let green = srgb(0.03, 0.30, 0.17);
    for (s, lines) in [(1.0f32, ["CITY CENTER", "FOREST"]), (-1.0, ["BEACH", "HARBOR"])] {
        // Over the lanes of who reads it
        let c = v3(s * 4.0, 6.8, s * 0.22);
        b.rbox(c, v3(7.0, 2.6, 0.10), 0.04, green);
        for (k, line) in lines.into_iter().enumerate() {
            text(&mut b, line, c + v3(0.0, 0.25 - k as f32 * 1.15, s * 0.07), Vec3::X * s, Vec3::Y, 0.62, [0.72; 3]);
        }
    }
    b.finish_raw()
}

/// Parasol with two loungers under it.
pub fn parasol() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.72, 0.62, 0.46);
    b.cyl(v3(0.0, -0.2, 0.0), v3(0.0, 2.35, 0.0), 0.03, 0.03, 8, wood);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.95, 0.30, 0.2), v3(0.62, 0.07, 1.30), wood);
        b.bx_rot(v3(s * 0.95, 0.52, -0.72), v3(0.62, 0.07, 0.72), Quat::from_rotation_x(0.75), wood);
        for (x, z) in [(-0.27f32, -0.35f32), (0.27, -0.35), (-0.27, 0.75), (0.27, 0.75)] {
            b.bx(v3(s * 0.95 + x, 0.10, z), v3(0.05, 0.42, 0.05), wood);
        }
    }
    b.mat(MAT_PLAIN);
    // The tint paints one of every two pieces of the cloth
    for k in 0..12 {
        let p = |k: i32, r: f32, y: f32| v3((k as f32 * TAU / 12.0).cos() * r, y, (k as f32 * TAU / 12.0).sin() * r);
        let c = if k % 2 == 0 { [0.72, 0.72, 0.70] } else { [0.70, 0.10, 0.07] };
        let (top, a, z) = (v3(0.0, 2.45, 0.0), p(k, 1.55, 1.98), p(k + 1, 1.55, 1.98));
        b.tri(top, a, z, c, Vec3::Y);
        b.tri(top - Vec3::Y * 0.02, a - Vec3::Y * 0.02, z - Vec3::Y * 0.02, mul_rgb(c, 0.55), Vec3::NEG_Y);
    }
    b.finish_raw()
}

/// Towel for one, along Z. The tint is the color of its stripes.
pub fn towel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    for k in 0..10 {
        let z = -0.855 + k as f32 * 0.19;
        b.bx(v3(0.0, 0.012, z), v3(0.95, 0.024, 0.19), if k % 3 == 1 { [0.30; 3] } else { [0.92; 3] });
    }
    b.finish_raw()
}

/// Half length and half width of a volleyball court, and height of its net.
pub const COURT: [f32; 3] = [6.0, 3.2, 2.24];

/// Net of a volleyball court, across X, with the ropes that mark the court on the sand.
pub fn volley_net() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let [length, width, top] = COURT;
    let post = width + 0.35;
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(0.0, -0.3, s * post), v3(0.0, top + 0.10, s * post), 0.045, 0.045, 8, srgb(0.20, 0.38, 0.62));
        b.bx(v3(0.0, 0.0, s * width), v3(length * 2.0, 0.03, 0.05), [0.10, 0.20, 0.45]);
        b.bx(v3(s * length, 0.0, 0.0), v3(0.05, 0.03, width * 2.0), [0.10, 0.20, 0.45]);
    }
    let white = [0.72, 0.72, 0.70];
    for (y, h) in [(top - 0.035, 0.07), (top - 0.95, 0.05)] {
        b.bx(v3(0.0, y, 0.0), v3(0.025, h, post * 2.0), white);
    }
    for k in 1..6 {
        b.bx(v3(0.0, top - 0.95 + k as f32 * 0.155, 0.0), v3(0.008, 0.010, post * 2.0), [0.10; 3]);
    }
    for k in 1..36 {
        b.bx(v3(0.0, top - 0.49, -post + k as f32 * post / 18.0), v3(0.008, 0.88, 0.010), [0.10; 3]);
    }
    b.finish_raw()
}

pub const BALL_R: f32 = 0.115;

/// Ball around its center.
pub fn beach_ball() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let m = b.mark();
    b.blob(Vec3::ZERO, Vec3::splat(BALL_R), 2.0, Quat::IDENTITY, 12, [0.75, 0.74, 0.68]);
    b.paint(m, |p, _, c| if (p.z.atan2(p.x) / TAU * 6.0).rem_euclid(2.0) < 1.0 { [0.72, 0.52, 0.05] } else { c });
    b.finish_raw()
}

/// Hut of the lifeguard on its posts. Front to +Z.
pub fn lifeguard() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let (wood, red, white) = (srgb(0.62, 0.52, 0.38), srgb(0.72, 0.13, 0.09), srgb(0.88, 0.86, 0.80));
    for (x, z) in [(-1.3f32, -1.3f32), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
        b.cyl(v3(x * 1.15, -0.4, z * 1.15), v3(x, 1.7, z), 0.10, 0.09, 8, wood);
        b.bx(v3(x, 2.95, z), v3(0.12, 2.4, 0.12), white);
    }
    b.bx(v3(0.0, 1.72, 0.35), v3(3.2, 0.14, 3.9), wood);
    for k in 0..5 {
        let y = 1.95 + k as f32 * 0.24;
        let c = if k % 2 == 0 { red } else { white };
        b.bx(v3(0.0, y, -1.3), v3(2.7, 0.22, 0.06), c);
        for s in [-1.3f32, 1.3] {
            b.bx(v3(s, y, 0.0), v3(0.06, 0.22, 2.6), c);
        }
    }
    b.bx_rot(v3(0.0, 4.35, -0.75), v3(3.5, 0.10, 2.0), Quat::from_rotation_x(-0.30), red);
    b.bx_rot(v3(0.0, 4.35, 0.98), v3(3.5, 0.10, 2.0), Quat::from_rotation_x(0.30), red);
    // Ramp
    b.bx_rot(v3(0.0, 0.80, 3.55), v3(1.1, 0.10, 3.2), Quat::from_rotation_x(0.58), wood);
    b.finish_raw()
}

pub const BALE: Vec3 = v3c(1.5, 1.5, 1.3);

/// Round bale of hay, lying on its side.
pub fn hay_bale() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let hay = srgb(0.70, 0.58, 0.31);
    b.cyl(v3(0.0, BALE.y * 0.5, -BALE.z * 0.5), v3(0.0, BALE.y * 0.5, BALE.z * 0.5), BALE.y * 0.5, BALE.y * 0.5, 16, hay);
    for s in [-1.0f32, 1.0] {
        for r in [0.6f32, 0.4, 0.2] {
            b.cyl(v3(0.0, BALE.y * 0.5, s * BALE.z * 0.5), v3(0.0, BALE.y * 0.5, s * (BALE.z * 0.5 + 0.02 * (0.8 - r))), r, r, 14, mul_rgb(hay, 0.6 + r * 0.6));
        }
    }
    b.finish_grounded()
}


pub fn fence() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let c = srgb(0.86, 0.85, 0.81);
    for y in [0.32f32, 0.78] {
        b.bx(v3(0.0, y, -0.035), v3(FENCE.x, 0.08, 0.04), mul_rgb(c, 0.85));
    }
    for k in 0..20 {
        let x = -FENCE.x * 0.5 + 0.1 + k as f32 * 0.2;
        b.bx(v3(x, 0.50, 0.0), v3(0.10, 0.90, 0.025), mul_rgb(c, 0.92 + 0.12 * hash2(k, 1)));
        b.tri(v3(x - 0.05, 0.95, 0.0125), v3(x + 0.05, 0.95, 0.0125), v3(x, 1.04, 0.0), c, Vec3::Z);
        b.tri(v3(x - 0.05, 0.95, -0.0125), v3(x + 0.05, 0.95, -0.0125), v3(x, 1.04, 0.0), c, Vec3::NEG_Z);
    }
    b.finish_raw()
}

/// Leafy tree of the streets and the park, 7.6 m. `lod` 0 to 2.
pub fn street_tree(lod: u8) -> MeshData {
    let mut b = MeshBuilder::new(MAT_BARK);
    let bark = srgb(0.38, 0.32, 0.27);
    let sides = [9, 5, 3][lod as usize];
    b.tube(&[v3(0.0, -0.1, 0.0), v3(0.04, 1.6, 0.02), v3(-0.02, 4.4, 0.0)], 0.20, 0.10, sides, bark);
    if lod == 0 {
        for k in 0..5 {
            let d = Quat::from_rotation_y(k as f32 * 1.26) * Vec3::X;
            b.cyl(v3(0.0, 2.3 + 0.25 * k as f32, 0.0), d * 1.3 + Vec3::Y * (3.9 + 0.2 * k as f32), 0.07, 0.03, 5, bark);
        }
    }
    b.mat(MAT_FOLIAGE);
    let (deep, lit) = (srgb(0.15, 0.20, 0.11), srgb(0.35, 0.41, 0.21));
    let m = b.mark();
    let clumps: [(Vec3, f32); 7] = [
        (v3(0.0, 5.3, 0.0), 1.75), (v3(1.25, 4.5, 0.35), 1.25), (v3(-1.15, 4.6, 0.55), 1.30), (v3(0.25, 4.4, -1.30), 1.25),
        (v3(-0.35, 4.7, 1.35), 1.15), (v3(0.35, 6.45, -0.15), 1.15), (v3(-0.75, 5.8, -0.75), 1.10),
    ];
    let segs = [12, 6, 5][lod as usize];
    for (k, (c, r)) in clumps.into_iter().enumerate().take(if lod == 2 { 4 } else { 7 }) {
        let grow = [1.0, 1.05, 1.25][lod as usize];
        b.blob(c, v3(r, r * 0.86, r) * grow, 2.0, Quat::from_rotation_y(k as f32), segs, lit);
    }
    if lod == 0 {
        b.sculpt(m, |p, n| p + n * (fbm3(p * 2.3, 3) - 0.42) * 1.1);
    }
    b.paint(m, |p, n, _| {
        let up = (n.y * 0.5 + 0.5) * 0.65 + ((p.y - 3.4) / 4.0).clamp(0.0, 1.0) * 0.35;
        let c = lerp_rgb(deep, lit, up);
        if lod == 0 { mul_rgb(c, 0.75 + 0.5 * fbm3(p * 5.0, 2)) } else { c }
    });
    if lod == 0 {
        // Loose leaves break the outline
        for k in 0..460 {
            let (c, r) = clumps[k as usize % 7];
            let (a, s) = (hash2(k, 3) * TAU, hash2(k, 5) * 2.0 - 0.75);
            let d = v3(a.cos(), s, a.sin()).normalize();
            let p = c + d * r * 1.02;
            let side = d.cross(Vec3::Y).normalize_or(Vec3::X) * 0.15;
            let shade = mul_rgb(lerp_rgb(deep, lit, d.y * 0.5 + 0.5), 0.8 + 0.5 * hash2(k, 7));
            b.blade(p - side, p + side, p + d * 0.26 + side.cross(d) * (hash2(k, 13) - 0.5) * 1.6 + Vec3::Y * (hash2(k, 11) - 0.7) * 0.35, d, shade, shade, 20);
        }
    }
    b.finish_raw()
}

// ---------------------------------------------------------------------------------- port

/// Front plane z = 0, like the other buildings.
pub const WAREHOUSE: Vec3 = v3c(34.0, 10.5, 18.0);

pub fn warehouse() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let Vec3 { x: w, y: top, z: d } = WAREHOUSE;
    let eave = 8.2;
    let (sheet, dark) = (srgb(0.62, 0.64, 0.64), srgb(0.24, 0.26, 0.28));
    for s in 0..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_CONCRETE);
        slab(&mut b, [-len * 0.5, len * 0.5], [0.0, 1.1], [-0.1, 0.10], [0.20, 0.20, 0.19]);
        b.mat(MAT_PAINT);
        rect(&mut b, [-len * 0.5, len * 0.5], [1.1, eave], 0.0, sheet);
        let n = (len / 1.0) as i32;
        for k in 0..n {
            let x = -len * 0.5 + (k as f32 + 0.5) * len / n as f32;
            slab(&mut b, [x - 0.22, x + 0.22], [1.1, eave], [0.0, 0.07], mul_rgb(sheet, 0.90 + 0.14 * hash2(k, s as i32)));
        }
        // Strip of dirty glass under the eaves
        b.mat(MAT_PLAIN);
        for k in 0..(len / 4.0) as i32 {
            let x = -len * 0.5 + 1.0 + k as f32 * 4.0;
            rect(&mut b, [x, x + 2.6], [6.3, 7.4], 0.09, mul_rgb([0.07, 0.09, 0.10], 0.7 + 0.7 * hash2(k, 5)));
        }
        if s % 2 == 0 {
            for k in 0..4 {
                let x = -12.6 + k as f32 * 8.4;
                b.mat(MAT_PAINT);
                slab(&mut b, [x - 2.2, x + 2.2], [0.0, 4.6], [0.0, 0.16], dark);
                for r in 0..11 {
                    slab(&mut b, [x - 2.0, x + 2.0], [r as f32 * 0.40, r as f32 * 0.40 + 0.35], [0.16, 0.20], srgb(0.50, 0.42, 0.26));
                }
                for e in [-1.0f32, 1.0] {
                    b.bx(v3(x + e * 2.5, 0.5, 0.45), v3(0.22, 1.0, 0.22), YELLOW);
                }
                b.mat(MAT_GLOW);
                b.bx(v3(x, 5.05, 0.35), v3(0.6, 0.10, 0.20), [0.85, 0.62, 0.34]);
            }
            b.mat(MAT_PAINT);
            slab(&mut b, [-7.4, 7.4], [5.35, 6.25], [0.0, 0.14], srgb(0.15, 0.27, 0.38));
            text(&mut b, "SOUTHPORT FREIGHT", v3(0.0, 5.50, 0.155), Vec3::X, Vec3::Y, 0.62, [0.62, 0.62, 0.58]);
        }
    }
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_PAINT);
    let (hx, mid) = (w * 0.5 + 0.4, -d * 0.5);
    let roof = srgb(0.46, 0.46, 0.45);
    for (z, n) in [(0.4f32, 1.0f32), (-d - 0.4, -1.0)] {
        for k in 0..17 {
            let (a, e) = (-hx + 2.0 * hx * k as f32 / 17.0, -hx + 2.0 * hx * (k + 1) as f32 / 17.0);
            let c = mul_rgb(if k % 5 == 2 { [0.42, 0.46, 0.46] } else { roof }, 0.86 + 0.2 * hash2(k, 3));
            b.quad([v3(a, eave, z), v3(e, eave, z), v3(e, top, mid), v3(a, top, mid)], c, v3(0.0, 1.0, 0.3 * n));
        }
        b.quad([v3(-hx, eave - 0.3, z), v3(hx, eave - 0.3, z), v3(hx, eave, z), v3(-hx, eave, z)], dark, Vec3::Z * n);
    }
    for s in [-1.0f32, 1.0] {
        b.tri(v3(s * w * 0.5, eave, 0.0), v3(s * w * 0.5, eave, -d), v3(s * w * 0.5, top, mid), sheet, Vec3::X * s);
    }
    for k in 0..4 {
        b.cyl(v3(-12.0 + k as f32 * 8.0, top - 0.3, mid), v3(-12.0 + k as f32 * 8.0, top + 0.8, mid), 0.55, 0.55, 10, dark);
    }
    b.finish_raw()
}

/// Ship-to-shore crane. It stands on four legs at the edge of the quay with its boom to +Z.
/// Half gauge along X and along Z.
pub const GANTRY: (f32, f32) = (8.0, 6.0);

pub fn gantry() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (blue, white) = (srgb(0.16, 0.34, 0.52), srgb(0.78, 0.78, 0.75));
    let bar = |b: &mut MeshBuilder, p: Vec3, q: Vec3, t: f32, c: Rgb| {
        b.bx_rot((p + q) * 0.5, v3(t, t, (q - p).length()), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), c);
    };
    let (gx, gz) = GANTRY;
    let deck = 27.0;
    for x in [-gx, gx] {
        for z in [-gz, gz] {
            b.bx(v3(x, 0.7, z), v3(4.2, 0.9, 0.9), YELLOW);
            for k in 0..4 {
                b.cyl(v3(x - 1.5 + k as f32, 0.4, z - 0.2), v3(x - 1.5 + k as f32, 0.4, z + 0.2), 0.4, 0.4, 8, [0.04; 3]);
            }
            bar(&mut b, v3(x, 1.0, z), v3(x, deck, z), 1.1, blue);
        }
        bar(&mut b, v3(x, 11.0, -gz), v3(x, 11.0, gz), 1.0, blue);
        bar(&mut b, v3(x, deck, -gz), v3(x, deck, gz), 1.1, blue);
        bar(&mut b, v3(x, 11.5, -gz), v3(x, deck - 0.6, gz), 0.45, blue);
        // Mast
        bar(&mut b, v3(x, deck, gz), v3(x * 0.4, deck + 15.0, gz - 2.0), 0.8, blue);
        bar(&mut b, v3(x, deck, -gz), v3(x * 0.4, deck + 15.0, gz - 2.0), 0.5, blue);
    }
    for z in [-gz, gz] {
        bar(&mut b, v3(-gx, deck, z), v3(gx, deck, z), 1.2, blue);
        bar(&mut b, v3(-gx, 11.0, z), v3(gx, 11.0, z), 0.9, blue);
    }
    // Boom: two girders with a lattice
    let (tail, tip) = (-20.0f32, 38.0f32);
    for x in [-2.0f32, 2.0] {
        bar(&mut b, v3(x, deck + 1.2, tail), v3(x, deck + 1.2, tip), 0.9, white);
    }
    for k in 0..15 {
        let z = tail + k as f32 * 4.0;
        let s = if k % 2 == 0 { 2.0 } else { -2.0 };
        bar(&mut b, v3(-s, deck + 1.2, z), v3(s, deck + 1.2, (z + 4.0).min(tip)), 0.3, white);
    }
    let head = v3(0.0, deck + 15.0, gz - 2.0);
    bar(&mut b, head - Vec3::X * gx * 0.4, head + Vec3::X * gx * 0.4, 0.8, blue);
    for x in [-2.0f32, 2.0] {
        for z in [20.0f32, 35.0, tail + 1.0] {
            bar(&mut b, v3(x, head.y, head.z), v3(x, deck + 1.6, z), 0.22, blue);
        }
    }
    b.bx(v3(0.0, deck + 3.4, -14.0), v3(6.0, 3.6, 9.0), white);
    // Trolley, cabin, spreader and its box
    b.bx(v3(0.0, deck + 0.3, 17.0), v3(4.6, 0.9, 3.4), YELLOW);
    b.bx(v3(2.8, deck - 1.4, 14.6), v3(1.8, 2.2, 2.2), white);
    b.mat(MAT_PLAIN);
    b.bx(v3(2.8, deck - 1.5, 15.75), v3(1.5, 1.4, 0.06), [0.05, 0.08, 0.10]);
    b.mat(MAT_PAINT);
    for (x, z) in [(-1.0f32, 16.2f32), (1.0, 16.2), (-1.0, 17.8), (1.0, 17.8)] {
        b.bx(v3(x, deck - 5.2, z), v3(0.07, 10.4, 0.07), [0.04; 3]);
    }
    b.bx(v3(0.0, deck - 10.6, 17.0), v3(6.1, 0.5, 2.4), YELLOW);
    b.bx(v3(0.0, deck - 12.2, 17.0), v3(6.1, 2.6, 2.44), srgb(0.58, 0.18, 0.13));
    b.mat(MAT_GLOW);
    b.bx(v3(0.0, head.y + 0.6, head.z), Vec3::splat(0.5), [1.0, 0.10, 0.05]);
    b.finish_raw()
}

/// Container ship, 96 m, bow at +X, waterline at y = 0.
pub fn cargo_ship() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (hull, red) = (srgb(0.12, 0.17, 0.24), srgb(0.44, 0.12, 0.10));
    // Plan of the hull: (x, half beam)
    let plan: [(f32, f32); 8] = [(-48.0, 5.4), (-45.0, 7.2), (-38.0, 8.0), (20.0, 8.0), (32.0, 7.0), (40.0, 4.6), (46.0, 1.9), (49.0, 0.15)];
    let deck = |x: f32| 6.2 + 2.6 * smooth(30.0, 48.0, x);
    for w in plan.windows(2) {
        let ((x0, a), (x1, c)) = (w[0], w[1]);
        for s in [-1.0f32, 1.0] {
            let n = v3((a - c).max(0.0) * 0.8, 0.0, s * (x1 - x0));
            for (y0, y1, col) in [(-1.5f32, 0.7f32, red), (0.7, 1.0, srgb(0.7, 0.7, 0.68))] {
                b.quad([v3(x0, y0, s * a), v3(x1, y0, s * c), v3(x1, y1, s * c), v3(x0, y1, s * a)], col, n);
            }
            b.quad([v3(x0, 1.0, s * a), v3(x1, 1.0, s * c), v3(x1, deck(x1), s * c), v3(x0, deck(x0), s * a)], hull, n);
        }
        b.quad([v3(x0, deck(x0) - 0.9, -a), v3(x1, deck(x1) - 0.9, -c), v3(x1, deck(x1) - 0.9, c), v3(x0, deck(x0) - 0.9, a)], srgb(0.36, 0.22, 0.18), Vec3::Y);
    }
    b.quad([v3(-48.0, -1.5, -5.4), v3(-48.0, -1.5, 5.4), v3(-48.0, 6.2, 5.4), v3(-48.0, 6.2, -5.4)], hull, Vec3::NEG_X);
    for s in [0.0f32, 0.5] {
        b.set_xf(Mat4::from_rotation_y(s * TAU));
        text(&mut b, "MERIDIAN LINE", v3(0.0, 2.6, 8.03), Vec3::X, Vec3::Y, 2.0, [0.66, 0.66, 0.63]);
    }
    b.set_xf(Mat4::IDENTITY);
    // Bridge
    let white = srgb(0.84, 0.84, 0.81);
    for k in 0..5 {
        let y = 5.4 + k as f32 * 2.8;
        b.bx(v3(-37.0, y + 1.3, 0.0), v3(9.0 - 0.5 * k as f32, 2.6, 13.0 - k as f32 * 0.6), white);
        b.mat(MAT_PLAIN);
        b.bx(v3(-37.0, y + 1.5, 0.0), v3(9.08 - 0.5 * k as f32, 0.7, 12.0 - k as f32 * 0.6), [0.05, 0.07, 0.08]);
        b.mat(MAT_PAINT);
    }
    b.bx(v3(-35.5, 20.2, 0.0), v3(4.0, 0.4, 16.4), white);
    b.cyl(v3(-41.0, 14.0, 0.0), v3(-41.0, 23.0, 0.0), 1.5, 1.3, 12, srgb(0.62, 0.24, 0.12));
    b.cyl(v3(-35.0, 20.0, 0.0), v3(-35.0, 27.0, 0.0), 0.16, 0.08, 6, white);
    // Stacks of containers
    let paint = [srgb(0.60, 0.20, 0.14), srgb(0.18, 0.36, 0.52), srgb(0.72, 0.52, 0.18), srgb(0.24, 0.42, 0.30), srgb(0.64, 0.64, 0.61), srgb(0.48, 0.26, 0.42)];
    for i in 0..9 {
        for j in 0..5 {
            let high = 2 + (hash2(i, j + 3) * 3.4) as i32;
            for l in 0..high {
                let c = paint[(hash2(i * 5 + l, j * 3 + l) * 5.99) as usize];
                b.bx(v3(-27.5 + i as f32 * 6.4, 6.6 + l as f32 * 2.62, (j as f32 - 2.0) * 2.55), v3(6.1, 2.55, 2.44), mul_rgb(c, 0.9 + 0.2 * hash2(l, i)));
            }
        }
    }
    b.finish_raw()
}

/// Mooring post of the quay.
pub fn bollard() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let c = [0.05, 0.048, 0.045];
    let r = |y: f32, r: f32| ry(0.0, y, 0.0, r, r, c);
    b.loft(&[r(0.0, 0.42), r(0.10, 0.40), r(0.12, 0.22), r(0.52, 0.20), r(0.60, 0.34), r(0.72, 0.34), r(0.78, 0.22)], 14, true, true);
    b.finish_grounded()
}

// ---------------------------------------------------------------------------------- park and streets

pub const BENCH: Vec3 = v3c(1.8, 0.85, 0.7);

pub fn bench() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let wood = srgb(0.46, 0.31, 0.19);
    for k in 0..4 {
        b.rbox(v3(0.0, 0.45, 0.22 - k as f32 * 0.13), v3(BENCH.x, 0.045, 0.11), 0.01, mul_rgb(wood, 0.9 + 0.2 * hash2(k, 2)));
    }
    for k in 0..3 {
        b.rbox_rot(v3(0.0, 0.58 + k as f32 * 0.13, -0.26 - k as f32 * 0.03), v3(BENCH.x, 0.10, 0.04), Quat::from_rotation_x(-0.22), 0.01, wood);
    }
    b.mat(MAT_GUNMETAL);
    for s in [-0.75f32, 0.75] {
        b.bx(v3(s, 0.21, 0.18), v3(0.06, 0.42, 0.06), [0.03; 3]);
        b.bx_rot(v3(s, 0.43, -0.26), v3(0.06, 0.88, 0.06), Quat::from_rotation_x(-0.18), [0.03; 3]);
        b.bx(v3(s, 0.41, -0.02), v3(0.06, 0.05, 0.5), [0.03; 3]);
        b.bx(v3(s, 0.64, 0.02), v3(0.06, 0.04, 0.46), [0.03; 3]);
    }
    b.finish_grounded()
}

pub const FOUNTAIN_R: f32 = 5.2;

pub fn fountain() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let stone = srgb(0.70, 0.68, 0.62);
    let r = |y: f32, r: f32| ry(0.0, y, 0.0, r, r, stone);
    let e = FOUNTAIN_R;
    b.loft(&[r(0.0, e), r(0.12, e), r(0.14, e - 0.2), r(0.62, e - 0.2), r(0.66, e), r(0.80, e), r(0.80, e - 0.55), r(0.40, e - 0.6)], 36, false, false);
    b.loft(&[r(0.3, 0.9), r(0.8, 0.55), r(1.9, 0.38), r(2.2, 0.6), r(2.5, 2.1), r(2.72, 2.2), r(2.70, 2.0), r(2.5, 1.7)], 24, false, false);
    b.loft(&[r(2.4, 0.3), r(3.4, 0.22), r(3.6, 0.4), r(3.8, 0.95), r(3.92, 0.98), r(3.85, 0.7)], 18, false, true);
    b.mat(MAT_ANODIZED);
    let water = srgb(0.30, 0.44, 0.48);
    for (y, r) in [(0.60f32, e - 0.5), (2.62, 1.95)] {
        for k in 0..28 {
            let p = |i: i32| v3((i as f32 / 28.0 * TAU).cos() * r, y, (i as f32 / 28.0 * TAU).sin() * r);
            b.tri(v3(0.0, y, 0.0), p(k), p(k + 1), water, Vec3::Y);
        }
    }
    // Falling water
    b.mat(MAT_PLAIN);
    for k in 0..24 {
        let d = Quat::from_rotation_y(k as f32 / 24.0 * TAU) * Vec3::X;
        b.cyl(d * 2.2 + Vec3::Y * 2.66, d * 2.55 + Vec3::Y * 0.6, 0.02, 0.05, 4, srgb(0.70, 0.78, 0.80));
        if k % 3 == 0 {
            b.cyl(d * 0.95 + Vec3::Y * 3.88, d * 1.2 + Vec3::Y * 2.6, 0.015, 0.035, 4, srgb(0.70, 0.78, 0.80));
        }
    }
    b.finish_raw()
}

pub const DUMPSTER: Vec3 = v3c(2.2, 1.45, 1.2);

pub fn dumpster() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let c = srgb(0.20, 0.34, 0.25);
    b.rbox(v3(0.0, 0.70, 0.0), v3(2.1, 1.05, 1.1), 0.03, c);
    for k in 0..5 {
        for s in [-1.0f32, 1.0] {
            b.bx(v3(-0.9 + k as f32 * 0.45, 0.70, s * 0.57), v3(0.08, 1.0, 0.07), mul_rgb(c, 0.8));
        }
    }
    b.mat(MAT_MOLDED);
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(v3(s * 0.52, 1.30, 0.0), v3(1.02, 0.07, 1.18), Quat::from_rotation_x(0.12), 0.02, [0.035; 3]);
        for z in [-0.4f32, 0.4] {
            b.cyl(v3(s * 0.85 - 0.04, 0.10, z), v3(s * 0.85 + 0.04, 0.10, z), 0.10, 0.10, 8, [0.02; 3]);
        }
    }
    b.finish_grounded()
}

/// Corner shop on one floor, for the streets of houses. Front plane z = 0.
pub const CORNER: Vec3 = v3c(14.0, 5.2, 11.0);

pub fn corner_shop() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let Vec3 { x: w, y: h, z: d } = CORNER;
    let brick = srgb(0.52, 0.34, 0.27);
    for s in 0..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_STONE);
        rect(&mut b, [-len * 0.5, len * 0.5], [if s == 0 { 3.6 } else { 0.0 }, h], 0.0, brick);
        b.mat(MAT_CONCRETE);
        slab(&mut b, [-len * 0.5 - 0.12, len * 0.5 + 0.12], [h - 0.2, h + 0.1], [-0.3, 0.12], [0.24, 0.23, 0.21]);
        if s == 0 {
            shop(&mut b, [-6.7, -0.3], 3.6, "LUCKY MART", srgb(0.62, 0.16, 0.12), Some(srgb(0.62, 0.20, 0.15)), 2);
            shop(&mut b, [0.3, 6.7], 3.6, "SUDS LAUNDRY", srgb(0.14, 0.34, 0.46), None, 5);
            b.mat(MAT_STONE);
            for x in [[-7.0, -6.7], [-0.3, 0.3], [6.7, 7.0]] {
                slab(&mut b, x, [0.0, 3.6], [-0.4, 0.05], brick);
            }
        }
    }
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_CONCRETE);
    flat(&mut b, [-w * 0.5, w * 0.5], [-d, 0.0], h - 0.25, [0.10, 0.10, 0.10]);
    b.mat(MAT_PAINT);
    b.bx(v3(-3.0, h + 0.5, -6.0), v3(2.2, 1.4, 1.8), [0.36, 0.37, 0.37]);
    b.finish_raw()
}
