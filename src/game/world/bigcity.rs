//! BIG CITY, 1984 m across. What never changes and is cheap stays in memory for the whole city: the
//! solid boxes, so nobody falls or walks through a wall wherever they are, and one instance per
//! building, drawn in one of three versions by distance. What fills the streets is put together by
//! blocks around the camera and the player, a little per frame, in memory that is reserved once.
//! Each block comes from its own seed, so it is the same every time.

pub mod inside;
pub mod shore;
pub mod viaduct;

use std::time::{Duration, Instant};

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::{Spot, World};
use inside::{Inside, Site};
use shore::Thing;
use crate::game::vehicles::{Parked, VehicleKind};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::rooms::Quarters;
use crate::game::models::bigcity::{block_at, civic, Civic, district, height, middle, sides, District, Side, BENCH, BLOCK, BLOCKS, COURT, CURB_H, DUMPSTER, FENCE, FOUNTAIN_R, GANTRY, HALF, OLD, BASE, BASE_SIDE, BALE, RING, WALK, WATER_Y};
use crate::game::models::chassis::{self, Motion};
use crate::game::models::checkpoint::BARRIER_LEN;
use crate::game::models::city_meshes::{self, MODELS};
use crate::game::models::traffic::{CAR, CARGO};
use wiel_engine::math::{Aabb, Frustum};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

const PI: f32 = std::f32::consts::PI;
const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;
const WHITE: [f32; 4] = [1.0; 4];
const SEED: u64 = 0xB16_C17E;
/// Crossing where the squad starts.
pub const START: Vec2 = Vec2::new(32.0, 96.0);

/// Blocks per side with the scenery around, and in total.
const SPAN: i32 = BLOCKS + 2 * RING;
const COUNT: usize = (SPAN * SPAN) as usize;
/// Meters from the camera or the player to a block when it loads, and when it goes.
const LOAD: f32 = 150.0;
const DROP: f32 = 184.0;
/// The same around the player while the camera is somewhere else.
const NEAR_PLAYER: f32 = 70.0;
/// Blocks in memory at once, and pieces of the fullest one.
const SLOTS: usize = 128;
const PIECES: usize = 128;
/// Steps to put a block together, and the time per frame for them.
const STAGES: u8 = 6;
const BUDGET: Duration = Duration::from_micros(700);
/// Distance to the models themselves, by the size of the building.
const DETAIL: (f32, f32) = (50.0, 130.0);
/// The second simple version starts this many times further.
const SKYLINE: f32 = 2.3;
/// The same for the towers, which are seen from further away.
const TOWERS: f32 = 480.0;
/// Beyond this, the ground of a block has no paint.
const PAINT: f32 = 130.0;
/// Nothing is drawn past the fog, and the trees stop before.
const HORIZON: f32 = 1250.0;
const TREES: f32 = 620.0;
const NO_SLOT: u16 = u16::MAX;

/// Something that nobody walks through.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Solid {
    pub aabb: Aabb,
    pub stops_bullets: bool,
}

/// Building, tree or stack of containers: drawn from any distance.
#[derive(Clone, Debug)]
struct Landmark {
    inst: InstanceRaw,
    center: Vec3,
    #[cfg(feature = "cpu-assist")]
    scale: Vec3,
    radius: f32,
    model: u8,
    level: u8,
    #[cfg(feature = "cpu-assist")]
    turn: u8,
}

#[cfg(feature = "cpu-assist")]
impl Landmark {
    fn facing_walls(&self, eye: Vec3, mut register: impl FnMut(Vec3, Vec3)) {
        if self.turn >= 4 {
            return;
        }
        let Some(walls) = city_meshes::walls(self.model as usize, self.level) else { return };
        let z = city_meshes::NORMALS[self.turn as usize];
        let x = Vec3::Y.cross(z);
        let rotate = |p: Vec3| x * p.x + Vec3::Y * p.y + z * p.z;
        for (wall, normal) in walls.iter().zip(city_meshes::NORMALS) {
            let n = rotate(normal);
            let c = self.inst.translation() + rotate(self.scale * wall.center);
            if (eye - c).dot(n) < 1.0 {
                continue;
            }
            // Keep the panel inside the visible face even with quarter-turn
            // rounding. A side seen edge-on or from behind cannot hide anything.
            let h = rotate(self.scale * wall.half).abs();
            if h.y > 0.5 && h.x + h.z > 0.5 {
                let inset = (h - Vec3::splat(0.15)).max(Vec3::ZERO);
                register(c - inset, c + inset);
            }
        }
    }
}

/// Small thing of a street, drawn up to `reach` meters away.
#[derive(Clone, Debug)]
struct Piece {
    mesh: MeshId,
    inst: InstanceRaw,
    center: Vec3,
    radius: f32,
    reach: f32,
    yaw: f32,
    tint: [f32; 4],
    solid: Option<Solid>,
}

impl Piece {
    fn lift(&mut self, y: f32) {
        self.center.y += y;
        let (scale, turn, at) = (self.inst.max_scale(), Quat::from_rotation_y(self.yaw), self.inst.translation());
        self.inst = InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::splat(scale), turn, at + Vec3::Y * y), self.tint);
    }
}

struct Slot {
    block: u16,
    /// Next step to put together; `STAGES` when it is whole.
    stage: u8,
    pieces: Vec<Piece>,
}

/// What is always in memory of a block.
struct Block {
    ix: i32,
    iz: i32,
    landmarks: std::ops::Range<u32>,
    /// What can be entered or climbed.
    sites: std::ops::Range<u32>,
    center: Vec3,
    radius: f32,
    /// Ground tile; the bay has none.
    tile: Option<u16>,
    slot: u16,
    painted: bool,
    /// So far away that all its buildings are at their last version.
    resting: bool,
}

/// Solid boxes in cells of 8 m.
struct Solids {
    list: Vec<Solid>,
    starts: Vec<u32>,
    ids: Vec<u32>,
}

const CELL: f32 = 8.0;
const CELLS: usize = ((HALF + 2.0 * BLOCK) * 2.0 / CELL) as usize;

impl Solids {
    fn cell(v: f32) -> usize {
        (((v + HALF + 2.0 * BLOCK) / CELL).max(0.0) as usize).min(CELLS - 1)
    }

    fn new(list: Vec<Solid>) -> Self {
        let cells = |s: &Solid| {
            let (x, z) = (Self::cell(s.aabb.min.x)..=Self::cell(s.aabb.max.x), Self::cell(s.aabb.min.z)..=Self::cell(s.aabb.max.z));
            z.flat_map(move |j| x.clone().map(move |i| j * CELLS + i))
        };
        let mut starts = vec![0u32; CELLS * CELLS + 1];
        for c in list.iter().flat_map(cells) {
            starts[c + 1] += 1;
        }
        for i in 0..CELLS * CELLS {
            starts[i + 1] += starts[i];
        }
        let mut next = starts.clone();
        let mut ids = vec![0; starts[CELLS * CELLS] as usize];
        for (k, s) in list.iter().enumerate() {
            for c in cells(s) {
                ids[next[c] as usize] = k as u32;
                next[c] += 1;
            }
        }
        Self { list, starts, ids }
    }

    fn in_cell(&self, i: usize, j: usize) -> impl Iterator<Item = &Solid> {
        let c = j * CELLS + i;
        self.ids[self.starts[c] as usize..self.starts[c + 1] as usize].iter().map(|&k| &self.list[k as usize])
    }
}

/// Nearest first, with the same first-index tie break as the linear scan.
struct Candidate(f32, usize);

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then_with(|| other.1.cmp(&self.1))
    }
}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Candidate {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Candidate {}

pub struct City {
    landmarks: Vec<Landmark>,
    sites: Vec<Site>,
    inside: Inside,
    blocks: Vec<Block>,
    candidates: std::collections::BinaryHeap<Candidate>,
    solids: Solids,
    /// Vehicles that somebody drove away: block, center, and place and shape of their box.
    taken: Vec<(u16, Vec3, Option<(usize, Aabb)>)>,
    slots: Vec<Slot>,
    free: Vec<u16>,
    /// Keep visited blocks resident when RAM budget allows generous slot capacity.
    retain_visited: bool,
    /// The PC ran short of RAM: the places over `SLOTS` are freed as their blocks go.
    trimming: bool,
    /// Loads everything at once the next time: the map has just opened.
    fresh: bool,
    /// What the last `stream` saw, for `render`.
    frustum: Frustum,
    focus: Vec3,
    /// How much further the streets are filled, because the camera is far.
    push: f32,
    night: bool,
    /// Longest `stream` since the last report, in milliseconds, and blocks loaded since.
    pub worst_ms: f32,
    pub loading: Loading,
    /// Times that the cached shadows had to be drawn again because of a block.
    pub redraws: u32,
    /// Sandbox: the same version of every building, at any distance.
    pub detail: Option<u8>,
    pub built: u32,
}

/// What the last frame spent on blocks.
#[derive(Copy, Clone, Default)]
pub struct Loading {
    /// A block was being loaded or discarded.
    pub busy: bool,
    /// The cached shadows had to be drawn again because of it.
    pub shadows: bool,
    pub ms: f32,
}

/// Where the camera and the player are.
pub struct View {
    pub eye: Vec3,
    /// Point that the camera looks at, and the middle of the shadows.
    pub focus: Vec3,
    pub player: Vec2,
    pub push: f32,
    /// How much a telescopic sight shrinks distances; 1 without it.
    pub lens: f32,
    pub frustum: Frustum,
    pub night: bool,
}

fn rng(ix: i32, iz: i32, stage: u64) -> StdRng {
    let (ix, iz) = (ix - OLD, iz - OLD);
    let k = ((ix + 64) as u64) << 40 | ((iz + 64) as u64) << 24 | stage;
    StdRng::seed_from_u64(SEED ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// Whether somebody on foot can be in this block.
fn inside(ix: i32, iz: i32) -> bool {
    (0..BLOCKS).contains(&ix) && (0..BLOCKS).contains(&iz)
}

fn gap(ix: i32, iz: i32, p: Vec2) -> f32 {
    let c = middle(ix, iz);
    let d = (p - Vec2::new(c.x, c.z)).abs() - BLOCK * 0.5;
    d.max(Vec2::ZERO).length()
}

/// The closest point in the middle of a street.
pub fn to_street(p: Vec2) -> Vec2 {
    let line = |v: f32| (((v + HALF) / BLOCK).round().clamp(1.0, BLOCKS as f32 - 1.0)) * BLOCK - HALF;
    let (q, l) = (p.clamp(Vec2::splat(6.0 - WALK), Vec2::splat(WALK - 6.0)), Vec2::new(line(p.x), line(p.y)));
    if (q.x - l.x).abs() < (q.y - l.y).abs() { Vec2::new(l.x, q.y) } else { Vec2::new(q.x, l.y) }
}

/// Box of `size` over the ground, turned by `yaw`. `back`: it goes back from its front.
fn solid(at: Vec3, yaw: f32, size: Vec3, back: bool, stops_bullets: bool) -> Solid {
    let (sin, cos) = yaw.sin_cos();
    let mid = if back { Vec3::new(-sin, 0.0, -cos) * size.z * 0.5 } else { Vec3::ZERO };
    let half = Vec3::new(size.x * cos.abs() + size.z * sin.abs(), 0.0, size.x * sin.abs() + size.z * cos.abs()) * 0.5;
    let c = at + mid;
    Solid { aabb: Aabb { min: c - half, max: c + half + Vec3::Y * size.y }, stops_bullets }
}

// ---------------------------------------------------------------------------------- buildings

/// Buildings and solids of a block while they are listed.
struct Lots<'a> {
    marks: &'a mut Vec<Landmark>,
    solids: &'a mut Vec<Solid>,
    sites: &'a mut Vec<Site>,
}

impl Lots<'_> {
    fn draw(&mut self, mesh: MeshId, at: Vec3, yaw: f32, scale: Vec3, tint: [f32; 4]) -> Vec3 {
        let model = city_meshes::model(mesh);
        let m = &MODELS[model];
        let size = m.size * scale;
        let rot = Quat::from_rotation_y(yaw);
        let center = at + rot * Vec3::new(0.0, size.y * 0.5, if m.front { -size.z * 0.5 } else { 0.0 });
        let radius = match mesh {
            MeshId::StreetTree => 4.4 * scale.x,
            MeshId::Gantry => 46.0,
            MeshId::TowerCrane => 66.0,
            _ => size.length() * 0.5 + 2.0,
        };
        self.marks.push(Landmark {
            inst: InstanceRaw::new(Mat4::from_scale_rotation_translation(scale, rot, at), tint),
            center, radius, model: model as u8, level: 2,
            #[cfg(feature = "cpu-assist")]
            scale,
            #[cfg(feature = "cpu-assist")]
            turn: {
                let turn = (yaw / FRAC_PI_2).round();
                if yaw == turn * FRAC_PI_2 { (turn as i32).rem_euclid(4) as u8 } else { 4 }
            },
        });
        size
    }

    fn put(&mut self, mesh: MeshId, at: Vec3, yaw: f32, scale: Vec3, tint: [f32; 4]) {
        let size = self.draw(mesh, at, yaw, scale, tint);
        let mut body = solid(at, yaw, size, MODELS[city_meshes::model(mesh)].front, true);
        if let Some(mut site) = Site::new(mesh, at, yaw, scale, body.aabb) {
            if let Some(y) = site.deck.as_ref().map(|d| d.y) {
                // The box ends at the roof: whoever stands there shoots over the edge. What goes on
                // over a terrace has a box of its own.
                if let Some((lo, hi)) = site.tier() {
                    let aabb = Aabb { min: Vec3::new(lo.x, y, lo.y), max: Vec3::new(hi.x, body.aabb.max.y, hi.y) };
                    self.solids.push(Solid { aabb, stops_bullets: true });
                }
                body.aabb.max.y = y;
                site.lower(y);
            }
            self.sites.push(site);
        }
        self.solids.push(body);
    }
}

fn stone(r: &mut StdRng) -> [f32; 4] {
    let k = r.gen_range(0.82..1.12);
    [k * r.gen_range(0.98..1.05), k, k * r.gen_range(0.92..1.02), 1.0]
}

/// The lot of a block, inside its walks: center, and half sizes along X and Z.
fn lot(ix: i32, iz: i32) -> (Vec2, Vec2) {
    let m = sides(ix, iz).map(Side::margin);
    let (c, h) = (middle(ix, iz), BLOCK * 0.5);
    let (lo, hi) = (Vec2::new(c.x - h + m[0], c.z - h + m[2]), Vec2::new(c.x + h - m[1], c.z + h - m[3]));
    ((lo + hi) * 0.5, (hi - lo) * 0.5)
}

/// A lot seen with its streets of houses along `u`: `at(u, v)` is a point of it, `yaw` the heading
/// of the fronts of the side `s`.
#[derive(Copy, Clone)]
struct Frame {
    c: Vec2,
    half: Vec2,
    turned: bool,
}

impl Frame {
    fn new(c: Vec2, half: Vec2, turned: bool) -> Self {
        Self { c, half: if turned { Vec2::new(half.y, half.x) } else { half }, turned }
    }

    fn at(&self, u: f32, v: f32) -> Vec3 {
        let p = self.c + if self.turned { Vec2::new(v, u) } else { Vec2::new(u, v) };
        Vec3::new(p.x, CURB_H, p.y)
    }

    fn yaw(&self, s: f32) -> f32 {
        match (self.turned, s > 0.0) {
            (false, true) => 0.0,
            (false, false) => PI,
            (true, true) => FRAC_PI_2,
            (true, false) => -FRAC_PI_2,
        }
    }
}

/// Buildings side by side that fill both long sides of the lot, with an alley between the two rows.
fn rows(l: &mut Lots, r: &mut StdRng, f: Frame, sets: &[&[MeshId]]) {
    let width = f.half.x * 2.0;
    let mut depth = 0.0;
    let pick = [sets[r.gen_range(0..sets.len())], sets[r.gen_range(0..sets.len())]];
    let size = |m: MeshId| MODELS[city_meshes::model(m)].size;
    for set in pick {
        depth += set.iter().map(|&m| size(m).z).fold(0.0, f32::max);
    }
    // Either there is room for somebody between the rows, or there is no gap.
    let room = f.half.y * 2.0 - depth;
    let deep = if room < 2.8 { f.half.y * 2.0 / depth } else { 1.0 };
    for (set, s) in pick.into_iter().zip([-1.0f32, 1.0]) {
        let k = width / set.iter().map(|&m| size(m).x).sum::<f32>();
        let mut u = -f.half.x;
        for &mesh in set {
            let w = size(mesh).x * k;
            l.put(mesh, f.at(u + w * 0.5, s * f.half.y), f.yaw(s), Vec3::new(k, 1.0, deep), stone(r));
            u += w;
        }
    }
}

fn center_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    use MeshId::{AdBlock, Brownstone, Exchange, Masonry, OfficeRibs, SkylineDeco, SkylineSlab, Podium, Tenement, TowerCrane, TowerGlass, TowerTall};
    let (c, half) = lot(ix, iz);
    let f = Frame::new(c, half, r.gen_bool(0.5));
    match (ix - OLD, iz - OLD) {
        (7, 6) => {
            // Square with the exchange
            let f = Frame::new(c, half, false);
            let k = f.half.x * 2.0 / MODELS[city_meshes::model(Exchange)].size.x;
            l.put(Exchange, f.at(0.0, -f.half.y + 27.0 * k), 0.0, Vec3::splat(k), WHITE);
            return;
        }
        (5, 4) => {
            // Building site
            l.put(TowerCrane, f.at(0.0, 0.0), 0.7, Vec3::ONE, WHITE);
            for (u, v, y) in [(-12.0, -14.0, 0.0), (-12.0, -14.0, 2.62), (-12.0, -10.5, 0.0), (12.0, 13.0, 0.0)] {
                l.put(MeshId::Container, f.at(u, v) + Vec3::Y * y, 0.0, Vec3::ONE, [0.62, 0.70, 0.78, 1.0]);
            }
            return;
        }
        _ => {}
    }
    let gold = [1.18, 1.04, 0.86, 1.0];
    let cold = |r: &mut StdRng| {
        let k = r.gen_range(0.78..1.0);
        [0.90 * k, 0.96 * k, 1.08 * k, 1.0]
    };
    let kind = r.gen_range(0..100);
    if kind < 55 {
        let k = f.half * 2.0 / MODELS[city_meshes::model(Podium)].size.x;
        let tint = stone(r);
        l.put(Podium, f.at(0.0, 0.0), f.yaw(1.0), Vec3::new(k.x, 1.0, k.y), tint);
    }
    match kind {
        0..=14 => l.put(SkylineDeco, f.at(0.0, 0.0), 0.0, Vec3::new(1.0, r.gen_range(0.85..1.12), 1.0), gold),
        15..=36 => {
            let tint = cold(r);
            l.put(SkylineSlab, f.at(0.0, 0.0), f.yaw(1.0), Vec3::new(1.08, r.gen_range(0.85..1.25), 1.08), tint);
        }
        37..=45 => l.put(TowerTall, f.at(0.0, 0.0), f.yaw(1.0), Vec3::new(1.2, 1.0, 1.2), stone(r)),
        46..=54 => l.put(TowerGlass, f.at(0.0, 0.0), f.yaw(1.0), Vec3::new(1.25, 1.1, 1.25), WHITE),
        55..=62 => {
            let k = f.half.x * 2.0 / 32.0;
            l.put(AdBlock, f.at(0.0, f.half.y), f.yaw(1.0), Vec3::new(k, 1.0, 0.96), WHITE);
            for s in [-1.0f32, 1.0] {
                l.put(Tenement, f.at(s * f.half.x * 0.5, -f.half.y), f.yaw(-1.0), Vec3::new(f.half.x / 16.0, 1.0, (f.half.y * 2.0 - 24.0) / 14.0), stone(r));
            }
        }
        _ => rows(l, r, f, &[&[Masonry, Tenement], &[OfficeRibs, Brownstone], &[Tenement, Masonry], &[OfficeRibs, Tenement], &[Brownstone, Masonry]]),
    }
}

fn row_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    use MeshId::{Brownstone, Masonry, Tenement};
    let (c, half) = lot(ix, iz);
    let f = Frame::new(c, half, r.gen_bool(0.5));
    let sets: [&[MeshId]; 6] = [&[Brownstone, Brownstone, Brownstone], &[Tenement, Brownstone, Brownstone], &[Brownstone, Tenement, Brownstone], &[Tenement, Tenement], &[Tenement, Masonry], &[Brownstone, Brownstone, Tenement]];
    rows(l, r, f, &sets);
}

/// Middle of the lot of a house along its row, and the houses per row.
const HOUSES: i32 = 3;

fn home_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    let (c, half) = lot(ix, iz);
    let f = Frame::new(c, half, homes_turned(ix, iz));
    let step = f.half.x * 2.0 / HOUSES as f32;
    let shop = r.gen_bool(0.22);
    let paint = [[1.0, 1.0, 0.98], [0.78, 0.88, 0.98], [0.98, 0.92, 0.72], [0.76, 0.90, 0.78], [0.96, 0.78, 0.72], [0.70, 0.72, 0.76], [0.88, 0.84, 0.76]];
    for s in [-1.0f32, 1.0] {
        for k in 0..HOUSES {
            let u = -f.half.x + (k as f32 + 0.5) * step;
            if shop && s > 0.0 && k == 0 {
                l.put(MeshId::CornerShop, f.at(-f.half.x + 7.0, f.half.y), f.yaw(s), Vec3::ONE, stone(r));
                continue;
            }
            let mesh = if r.gen_bool(0.5) { MeshId::House } else { MeshId::HouseGable };
            let [x, y, z] = paint[r.gen_range(0..paint.len())];
            let back = r.gen_range(3.6..5.0);
            l.put(mesh, f.at(u, s * (f.half.y - back)), f.yaw(s), Vec3::new(1.0, r.gen_range(0.96..1.06), 1.0), [x, y, z, 1.0]);
            if r.gen_bool(0.75) {
                // Behind the house
                let side = r.gen_range(-4.0..4.0);
                tree(l, r, f.at(u + side, s * (f.half.y - back - 11.4)));
            }
        }
    }
}

fn homes_turned(ix: i32, iz: i32) -> bool {
    (ix * 5 + iz * 3) % 4 < 2
}

fn tree(l: &mut Lots, r: &mut StdRng, at: Vec3) {
    let (k, g) = (r.gen_range(0.85..1.30), r.gen_range(0.85..1.15));
    let y = k * r.gen_range(0.9..1.15);
    l.put(MeshId::StreetTree, at, r.gen_range(0.0..6.28), Vec3::new(k, y, k), [g * r.gen_range(0.95..1.15), g, g * 0.9, 1.0]);
}

const PAINTS: [[f32; 4]; 6] = [[1.05, 0.34, 0.24, 1.0], [0.32, 0.56, 0.84, 1.0], [1.10, 0.80, 0.30, 1.0], [0.36, 0.66, 0.44, 1.0], [1.0, 1.0, 0.96, 1.0], [0.72, 0.42, 0.62, 1.0]];

/// Stacks of containers in rows with lanes between them, from `z0` to `z1` of the lot.
fn yard(l: &mut Lots, r: &mut StdRng, c: Vec2, half: Vec2, z0: f32, z1: f32) {
    let mut z = z0 + 1.4;
    let mut n = 0;
    while z < z1 - 1.2 {
        for k in 0..5 {
            let x = -half.x + 3.4 + k as f32 * 8.6;
            if x > half.x - 3.0 {
                break;
            }
            let high = [0, 1, 2, 2, 3][r.gen_range(0..5)];
            for level in 0..high {
                let at = Vec3::new(c.x + x, CURB_H + level as f32 * 2.62, c.y + z);
                l.draw(MeshId::Container, at, if r.gen_bool(0.5) { 0.0 } else { PI }, Vec3::ONE, PAINTS[r.gen_range(0..6)]);
            }
            if high > 0 {
                let size = Vec3::new(6.1, high as f32 * 2.62, 2.44);
                l.solids.push(solid(Vec3::new(c.x + x, CURB_H, c.y + z), 0.0, size, false, true));
            }
        }
        // Two rows back to back, then a lane
        n += 1;
        z += if n % 2 == 1 { 2.6 } else { 6.4 };
    }
}

fn port_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    let (c, half) = lot(ix, iz);
    if sides(ix, iz)[3] == Side::Quay {
        yard(l, r, c, half, -half.y, half.y - 14.0);
        if ((ix - OLD) * 7 + 3) % 5 != 0 {
            // At the edge of the water, on its rails
            let at = Vec3::new(c.x, CURB_H, middle(ix, iz).z + BLOCK * 0.5 - 6.0 - GANTRY.1);
            l.draw(MeshId::Gantry, at, 0.0, Vec3::ONE, WHITE);
            for x in [-GANTRY.0, GANTRY.0] {
                for z in [-GANTRY.1, GANTRY.1] {
                    l.solids.push(solid(at + Vec3::new(x, 0.0, z), 0.0, Vec3::new(4.4, 11.0, 1.3), false, true));
                }
            }
        }
        return;
    }
    let f = Frame::new(c, half, false);
    match r.gen_range(0..4) {
        0 => {
            for s in [-1.0f32, 1.0] {
                l.put(MeshId::Warehouse, f.at(0.0, s * f.half.y), f.yaw(s), Vec3::new(f.half.x / 17.0, 1.0, 1.0), stone(r));
            }
        }
        1 => {
            for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                l.put(MeshId::StorageTank, f.at(x * (f.half.x - 8.0), z * (f.half.y - 8.0)), x + z, Vec3::splat(1.15), stone(r));
            }
        }
        _ => {
            l.put(MeshId::Warehouse, f.at(0.0, -f.half.y), PI, Vec3::new(f.half.x / 17.0, 1.0, 1.0), stone(r));
            yard(l, r, c, half, -half.y + 22.5, half.y);
        }
    }
}

fn park_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    let (c, half) = lot(ix, iz);
    let middle_block = (ix - OLD, iz - OLD) == (10, 6);
    let mut spots: [Vec2; 30] = [Vec2::INFINITY; 30];
    let mut n = 0;
    for _ in 0..90 {
        let p = Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 2.0);
        // Clearings: one wide in each block, and the square of the fountain
        let open = if middle_block { p.length() < 15.0 } else { p.distance(Vec2::new(6.0, -5.0)) < 9.0 };
        if n == spots.len() || open || spots[..n].iter().any(|q| q.distance(p) < 4.6) {
            continue;
        }
        spots[n] = p;
        n += 1;
        tree(l, r, Vec3::new(c.x + p.x, CURB_H, c.y + p.y));
    }
}

/// Trees over the lot of a block, `gap` meters apart, where `free` says so.
fn grove(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32, tries: usize, gap: f32, pines: f64, free: impl Fn(Vec2) -> bool) {
    let (c, half) = lot(ix, iz);
    let mut spots = [Vec2::INFINITY; 48];
    let mut n = 0;
    for _ in 0..tries {
        let p = Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 1.6);
        if n == spots.len() || !free(p) || spots[..n].iter().any(|q| q.distance(p) < gap) {
            continue;
        }
        spots[n] = p;
        n += 1;
        let at = Vec3::new(c.x + p.x, CURB_H, c.y + p.y);
        if r.gen_bool(pines) {
            let k = r.gen_range(0.9..1.5);
            l.put(MeshId::Tree, at, r.gen_range(0.0..6.28), Vec3::new(k, k * r.gen_range(1.1..1.5), k), [0.88, 0.95, 0.86, 1.0]);
        } else {
            tree(l, r, at);
        }
    }
}

fn forest_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    // Clearings here and there
    let hole = Vec2::new(r.gen_range(-18.0..18.0), r.gen_range(-18.0..18.0));
    let wide = r.gen_range(0.0..15.0);
    grove(l, r, ix, iz, 70, 5.4, 0.62, |p| p.distance(hole) > wide);
}

/// Farmland: now and then a house with its barn, and rows of trees.
fn field_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    let (c, half) = lot(ix, iz);
    let f = Frame::new(c, half, r.gen_bool(0.5));
    let farm = r.gen_bool(0.34);
    if farm {
        l.put(MeshId::HouseGable, f.at(-10.0, -6.0), f.yaw(1.0), Vec3::ONE, [0.98, 0.95, 0.86, 1.0]);
        l.put(MeshId::Warehouse, f.at(12.0, -12.0), f.yaw(1.0), Vec3::new(0.55, 0.75, 0.8), [1.20, 0.52, 0.42, 1.0]);
    }
    let turned = f.turned;
    grove(l, r, ix, iz, if farm { 14 } else { 5 }, 7.0, 0.25, |p| {
        let (u, v) = if turned { (p.y, p.x) } else { (p.x, p.y) };
        !farm || v > 6.0 || u.abs() > 26.0
    });
}

/// The hut of the lifeguard is a piece; here are the palms' neighbours that are seen from afar.
fn beach_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    if let Some(x) = shore::shop(ix, iz) {
        // A shop on the seafront. Its dice were the first two.
        let _ = (r.gen_bool(0.55), r.gen_range(-12.0..12.0f32));
        let (c, half) = lot(ix, iz);
        let at = Vec3::new(x, CURB_H, c.y - half.y + 0.5);
        l.put(MeshId::CornerShop, at, PI, Vec3::ONE, stone(r));
    }
}

/// Whether the side `k` of a block of the base has its wall, and whether that has a gate.
fn base_wall(ix: i32, iz: i32, k: usize) -> Option<bool> {
    let (a, b) = (ix - BASE.0, iz - BASE.1);
    let last = BASE_SIDE - 1;
    [a == 0, a == last, b == 0, b == last][k].then_some(if k < 2 { b } else { a } % 2 == 1)
}

/// Middle and way out of every gate of the base.
pub fn base_gates() -> impl Iterator<Item = (Vec2, f32)> {
    let blocks = (0..BASE_SIDE).flat_map(|a| (0..BASE_SIDE).map(move |b| (BASE.0 + a, BASE.1 + b)));
    blocks.flat_map(|(ix, iz)| {
        let open = move |k: &usize| base_wall(ix, iz, *k) == Some(true);
        (0..4).filter(open).map(move |k| (on_side(ix, iz, k, 0.0, sides(ix, iz)[k].margin() + 0.6), OUT[k]))
    })
}

/// What the barracks at `p` are for: two rows of two in each block.
fn quarters_at(p: Vec2) -> Quarters {
    let (ix, iz) = block_at(p.x, p.y);
    let c = middle(ix, iz);
    let other = (ix - BASE.0).rem_euclid(4) as usize;
    match (p.y > c.z, p.x > lot(ix, iz).0.x) {
        (false, _) => Quarters::Bunks,
        (true, false) => [Quarters::Mess, Quarters::Command, Quarters::Armory, Quarters::Mess][other],
        (true, true) => [Quarters::Armory, Quarters::Bunks, Quarters::Command, Quarters::Bunks][other],
    }
}

fn base_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32) {
    let (c, half) = lot(ix, iz);
    let f = Frame::new(c, half, false);
    let (a, b) = (ix - BASE.0, iz - BASE.1);
    let concrete = [1.0, 1.0, 0.97, 1.0];
    for k in 0..4 {
        let Some(gate) = base_wall(ix, iz, k) else { continue };
        let inset = sides(ix, iz)[k].margin() + 0.6;
        // Pieces of 6 m, stretched to fill the side
        for n in 0..10 {
            if gate && (4..6).contains(&n) {
                continue;
            }
            // Not across the road that runs along the base
            if k > 1 && n < 3 && sides(ix, iz)[0] == Side::Highway {
                continue;
            }
            let p = on_side(ix, iz, k, -28.8 + n as f32 * 6.4, inset);
            l.put(MeshId::GateWall, Vec3::new(p.x, CURB_H, p.y), OUT[k], Vec3::new(6.4 / 6.0, 1.0, 1.0), concrete);
        }
        if gate {
            let p = on_side(ix, iz, k, 11.0, inset + 4.6);
            l.put(MeshId::GuardTower, Vec3::new(p.x, CURB_H, p.y), OUT[k], Vec3::ONE, WHITE);
        }
    }
    match b {
        0 => {
            // In two rows that look at each other
            for (u, v) in [(-11.0, -4.0), (11.0, -4.0), (-11.0, 7.0), (11.0, 7.0)] {
                l.put(MeshId::CityBarracks, f.at(u, v), if v > 0.0 { PI } else { 0.0 }, Vec3::ONE, concrete);
            }
        }
        1 if a != 1 => {
            l.put(MeshId::Warehouse, f.at(0.0, -9.0), PI, Vec3::new(0.9, 1.0, 1.0), [0.72, 0.78, 0.62, 1.0]);
            for n in 0..3 {
                l.put(MeshId::Container, f.at(-9.0 + n as f32 * 9.0, 18.0), 0.0, Vec3::ONE, [0.42, 0.48, 0.34, 1.0]);
            }
        }
        3 if a == 3 => l.put(MeshId::StorageTank, f.at(4.0, 4.0), r.gen_range(0.0..6.28), Vec3::splat(1.1), concrete),
        _ => {}
    }
}

/// Mesh of a public building, and the meters between the walk of the street behind it and its front:
/// all of them look to -Z.
fn civic_front(c: Civic) -> (MeshId, f32) {
    match c {
        Civic::Police => (MeshId::CityPolice, 14.5),
        Civic::Hospital => (MeshId::CityHospital, 16.5),
        Civic::Mall => (MeshId::CityMall, 1.6),
    }
}

fn civic_block(l: &mut Lots, r: &mut StdRng, ix: i32, iz: i32, what: Civic) {
    let (c, half) = lot(ix, iz);
    let (mesh, front) = civic_front(what);
    let k = (half.x * 2.0 / MODELS[city_meshes::model(mesh)].size.x).min(1.0);
    debug_assert!(k == 1.0, "{what:?} does not fit in its lot");
    l.put(mesh, Vec3::new(c.x, CURB_H, c.y - half.y + front), PI, Vec3::ONE, WHITE);
    if what != Civic::Mall {
        // A tree at each corner of the forecourt
        for s in [-1.0f32, 1.0] {
            tree(l, r, Vec3::new(c.x + s * (half.x - 1.6), CURB_H, c.y - half.y + 2.0));
        }
    }
}

/// Everything of a block that is always in memory.
fn landmarks(ix: i32, iz: i32, l: &mut Lots) {
    viaduct::raise(l, ix, iz);
    let mut r = rng(ix, iz, 99);
    let d = district(ix, iz);
    match d {
        _ if civic(ix, iz).is_some() => civic_block(l, &mut r, ix, iz, civic(ix, iz).expect("just seen")),
        District::Center => center_block(l, &mut r, ix, iz),
        District::Rows => row_block(l, &mut r, ix, iz),
        District::Homes => home_block(l, &mut r, ix, iz),
        District::Port => port_block(l, &mut r, ix, iz),
        District::Park => park_block(l, &mut r, ix, iz),
        District::Beach => return beach_block(l, &mut r, ix, iz),
        District::Forest => return forest_block(l, &mut r, ix, iz),
        District::Field => return field_block(l, &mut r, ix, iz),
        District::Base => return base_block(l, &mut r, ix, iz),
        District::Bay => {
            if iz == BLOCKS && [12, 17, 22].contains(&ix) {
                let c = middle(ix, iz);
                l.draw(MeshId::CargoShip, Vec3::new(c.x + 20.0, WATER_Y, HALF + 13.0), if ix == 17 { PI } else { 0.0 }, Vec3::ONE, WHITE);
            }
            return;
        }
    }
    // Trees along the walks
    if matches!(d, District::Rows | District::Homes) || d == District::Center && r.gen_bool(0.4) {
        for (k, s) in sides(ix, iz).into_iter().enumerate() {
            if !s.is_street() {
                continue;
            }
            for u in [-20.5f32, -6.5, 6.5, 20.5] {
                if u.abs() < BLOCK * 0.5 - 11.0 - 3.0 && r.gen_bool(0.62) {
                    let p = on_side(ix, iz, k, u, s.road() + 1.15);
                    tree(l, &mut r, Vec3::new(p.x, CURB_H, p.y));
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------- streets

/// Point beside the border `k` of a block: `u` along it from the middle, `w` into the block.
fn on_side(ix: i32, iz: i32, k: usize, u: f32, w: f32) -> Vec2 {
    let (c, h) = (middle(ix, iz), BLOCK * 0.5);
    let p = match k {
        0 => Vec2::new(-h + w, u),
        1 => Vec2::new(h - w, u),
        2 => Vec2::new(u, -h + w),
        _ => Vec2::new(u, h - w),
    };
    Vec2::new(c.x, c.z) + p
}

/// Heading of the traffic on this side of the border `k`, and heading from the block to the road.
const FLOW: [f32; 4] = [PI, 0.0, FRAC_PI_2, -FRAC_PI_2];
const OUT: [f32; 4] = [-FRAC_PI_2, FRAC_PI_2, PI, 0.0];

/// How a kind of piece looks: size of its solid box and distance to which it is drawn.
#[derive(Copy, Clone)]
struct Kind {
    mesh: MeshId,
    scale: f32,
    size: Option<Vec3>,
    stops: bool,
    radius: f32,
    reach: f32,
}

const fn kind(mesh: MeshId, scale: f32, size: Option<Vec3>, stops: bool, radius: f32, reach: f32) -> Kind {
    Kind { mesh, scale, size, stops, radius, reach }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

const LAMP: Kind = kind(MeshId::StreetLamp, 1.3, Some(v(0.5, 9.0, 0.5)), false, 5.5, 135.0);
const LIGHTS: Kind = kind(MeshId::TrafficPost, 1.25, Some(v(0.45, 7.5, 0.45)), false, 5.5, 130.0);
const HYDRANT: Kind = kind(MeshId::Hydrant, 1.0, Some(v(0.5, 0.9, 0.5)), false, 0.8, 60.0);
const PAPERS: Kind = kind(MeshId::NewsBoxes, 1.0, Some(v(1.9, 1.3, 0.5)), false, 1.3, 70.0);
const PHONES: Kind = kind(MeshId::Payphones, 1.0, Some(v(4.2, 2.2, 0.6)), false, 2.6, 80.0);
const SEAT: Kind = kind(MeshId::Bench, 1.0, Some(BENCH), false, 1.2, 70.0);
const BIN: Kind = kind(MeshId::Dumpster, 1.0, Some(DUMPSTER), true, 1.6, 75.0);
const PICKETS: Kind = kind(MeshId::Fence, 1.0, Some(v(FENCE.x, FENCE.y, 0.5)), false, 2.2, 90.0);
const POST: Kind = kind(MeshId::Bollard, 1.0, Some(v(0.8, 0.8, 0.8)), false, 0.8, 70.0);
const STRIPES: Kind = kind(MeshId::StripedBarrier, 1.0, Some(v(BARRIER_LEN + 0.2, 0.95, 0.62)), false, 1.8, 120.0);
const CRATES: Kind = kind(MeshId::Crate, 1.0, Some(v(1.4, 1.2, 1.4)), true, 1.4, 80.0);
const MEDIAN: Kind = kind(MeshId::JerseyBarrier, 1.0, Some(v(3.0, 0.95, 0.62)), false, 1.8, 140.0);
const SIGNS: Kind = kind(MeshId::RoadSign, 1.0, None, false, 16.0, 150.0);
const SHADE: Kind = kind(MeshId::Parasol, 1.0, Some(v(2.6, 0.6, 1.8)), false, 2.4, 140.0);
const HUT: Kind = kind(MeshId::Lifeguard, 1.0, Some(v(3.2, 4.5, 3.4)), false, 4.6, 150.0);
const NET: Kind = kind(MeshId::VolleyNet, 1.0, Some(v(0.2, COURT[2], COURT[1] * 2.0 + 0.8)), false, 7.2, 110.0);
const TOWEL: Kind = kind(MeshId::BeachTowel, 1.0, None, false, 1.1, 90.0);
const TOWELS: [[f32; 4]; 6] = [[0.85, 0.30, 0.22, 1.0], [0.20, 0.50, 0.80, 1.0], [0.95, 0.75, 0.25, 1.0], [0.25, 0.65, 0.50, 1.0], [0.85, 0.85, 0.82, 1.0], [0.60, 0.35, 0.65, 1.0]];
const PALM: Kind = kind(MeshId::Palm, 1.0, Some(v(0.5, 5.0, 0.5)), true, 5.5, 150.0);
const HAY: Kind = kind(MeshId::HayBale, 1.0, Some(BALE), true, 1.2, 130.0);
const ROCK: Kind = kind(MeshId::Rock, 0.55, None, false, 1.0, 90.0);
const PUMPS: Kind = kind(MeshId::GasStation, 1.3, Some(v(9.6, 2.2, 2.1)), true, 8.5, 150.0);
const AMMO: Kind = kind(MeshId::AmmoStack, 1.0, Some(v(2.4, 1.3, 1.5)), false, 1.6, 100.0);
const RADIO: Kind = kind(MeshId::CommShelter, 1.0, Some(v(2.5, 3.0, 5.2)), true, 3.6, 150.0);
const JET: Kind = kind(MeshId::Jet, 1.0, Some(v(3.0, 3.6, 13.0)), true, 9.0, 150.0);
const COPTER: Kind = kind(MeshId::Helicopter, 1.0, Some(v(3.0, 3.4, 9.0)), true, 9.8, 150.0);
const DRUM: Kind = kind(MeshId::Barrel, 0.8, Some(v(0.8, 0.9, 0.8)), true, 0.8, 60.0);
const GRASS: Kind = kind(MeshId::GrassPatch, 1.0, None, false, 1.9, 38.0);
const WATERWORKS: Kind = kind(MeshId::Fountain, 1.0, Some(v(FOUNTAIN_R * 2.0, 3.0, FOUNTAIN_R * 2.0)), false, 6.6, 150.0);

/// A car of the size used in WALL STREET.
const fn car(mesh: MeshId) -> Kind {
    kind(mesh, 1.10, Some(v(CAR.x * 1.10, CAR.y * 1.10, CAR.z * 1.10)), true, 3.6, 125.0)
}

/// The rest of the cars, with their own size.
const fn sized(mesh: MeshId, size: Vec3) -> Kind {
    kind(mesh, 1.10, Some(v(size.x * 1.10, size.y * 1.10, size.z * 1.10)), true, 3.6, 125.0)
}

const fn bike(mesh: MeshId) -> Kind {
    kind(mesh, 1.0, Some(v(0.8, 1.1, 2.1)), false, 1.4, 90.0)
}

const TRUCK: Kind = kind(MeshId::CargoTruck, 1.05, Some(v(CARGO.x * 1.05, CARGO.y * 1.05, CARGO.z * 1.05)), true, 5.4, 140.0);

fn push(out: &mut Vec<Piece>, kind: Kind, at: Vec2, yaw: f32, tint: [f32; 4]) {
    if out.len() == PIECES {
        debug_assert!(false, "block with too many pieces");
        return;
    }
    let base = Vec3::new(at.x, height(at.x, at.y), at.y);
    let m = Mat4::from_scale_rotation_translation(Vec3::splat(kind.scale), Quat::from_rotation_y(yaw), base);
    out.push(Piece {
        mesh: kind.mesh,
        inst: InstanceRaw::new(m, tint),
        center: base + Vec3::Y * kind.size.map_or(0.4, |s| s.y * 0.5),
        radius: kind.radius,
        reach: kind.reach,
        yaw,
        tint,
        solid: kind.size.map(|s| solid(base, yaw, s, false, kind.stops)),
    });
}

fn any_car(r: &mut StdRng) -> (Kind, [f32; 4]) {
    let c = |r: f32, g: f32, b: f32| [r, g, b, 1.0];
    let paint = [c(0.62, 0.08, 0.05), c(0.13, 0.24, 0.22), c(0.52, 0.53, 0.52), c(0.07, 0.10, 0.26), c(0.68, 0.68, 0.66), c(0.36, 0.29, 0.20), c(0.05, 0.05, 0.055), c(0.20, 0.34, 0.52)];
    let paint = paint[r.gen_range(0..paint.len())];
    match r.gen_range(0..10) {
        0..=2 => (car(MeshId::Saloon), paint),
        3 => (sized(MeshId::Hatchback, v(1.80, 1.46, 4.2)), paint),
        4 => (sized(MeshId::Suv, v(1.96, 1.76, 4.9)), paint),
        5 => (sized(MeshId::PanelVan, v(1.97, 2.06, 5.3)), WHITE),
        6..=7 => (car(MeshId::Cab), WHITE),
        _ => (car(MeshId::Pickup), paint),
    }
}

/// One step of what fills a block: its four sides, the corners and the lot.
fn furnish(ix: i32, iz: i32, stage: u8, out: &mut Vec<Piece>) {
    let mut r = rng(ix, iz, stage as u64);
    let d = district(ix, iz);
    if d == District::Bay {
        return;
    }
    let all = sides(ix, iz);
    match stage {
        0..=3 => side(&mut r, ix, iz, stage as usize, all[stage as usize], d, out),
        4 => {
            // Lights over the road where the traffic of each side stops
            for (k, (sx, sz)) in [(-1.0f32, -1.0f32), (1.0, 1.0), (1.0, -1.0), (-1.0, 1.0)].into_iter().enumerate() {
                let (a, b) = (all[(sx > 0.0) as usize], all[2 + (sz > 0.0) as usize]);
                if a.road() == 0.0 || b.road() == 0.0 {
                    continue;
                }
                let (c, h) = (middle(ix, iz), BLOCK * 0.5);
                let at = Vec2::new(c.x + sx * (h - a.road() - 0.9), c.z + sz * (h - b.road() - 0.9));
                push(out, LIGHTS, at, OUT[k], WHITE);
            }
        }
        _ => interior(&mut r, ix, iz, d, out),
    }
}

fn side(r: &mut StdRng, ix: i32, iz: i32, k: usize, s: Side, d: District, out: &mut Vec<Piece>) {
    let at = |u: f32, w: f32| on_side(ix, iz, k, u, w);
    let road = s.road();
    // Limits of the city
    let edge = [ix == 0, ix == BLOCKS - 1, iz == 0, iz == BLOCKS - 1][k];
    if edge && s == Side::Open && k == 3 {
        // The sea
    } else if edge && (d.is_wild() || d == District::Beach) {
        // Barriers on the road and a fence over the grass
        for n in 0..16 {
            let p = at(-30.0 + n as f32 * 4.0, 3.0);
            push(out, if height(p.x, p.y) == 0.0 { STRIPES } else { PICKETS }, p, OUT[k], WHITE);
        }
    } else if edge {
        for n in 0..20 {
            push(out, STRIPES, at(-30.4 + n as f32 * 3.2, 3.0), OUT[k], WHITE);
        }
    }
    match s {
        Side::Path => {
            for u in [-18.0f32, 14.0] {
                push(out, SEAT, at(u, 3.1), OUT[k], WHITE);
            }
            push(out, LAMP, at(-2.0, 3.0), OUT[k], WHITE);
            return;
        }
        Side::Quay => {
            for n in 0..6 {
                push(out, POST, at(-26.0 + n as f32 * 10.4, 1.1), 0.0, WHITE);
            }
            push(out, LAMP, at(-15.0, 6.2), OUT[k], WHITE);
            return;
        }
        Side::Open => return,
        Side::Highway => {
            push(out, LAMP, at(0.0, road + 0.9), OUT[k], WHITE);
            // What stands in the middle belongs to one of the two blocks
            if k % 2 == 1 {
                for n in 0..9 {
                    push(out, MEDIAN, at(-12.0 + n as f32 * 3.0, 0.0), OUT[k], WHITE);
                }
                if if k == 1 { iz } else { ix } % 3 == 1 {
                    // On the viaduct
                    let p = at(17.0, 0.0);
                    let y = viaduct::deck(p) - height(p.x, p.y);
                    push(out, SIGNS, p, if k == 1 { 0.0 } else { FRAC_PI_2 }, WHITE);
                    if let Some(sign) = out.last_mut() {
                        sign.lift(y);
                    }
                }
            }
            return;
        }
        _ => {}
    }
    for u in [-13.5f32, 13.5] {
        push(out, LAMP, at(u, road + 0.9), OUT[k], WHITE);
    }
    let flow = FLOW[k];
    // Parked at the curb, in the painted bays
    if !edge {
        let full = match d {
            District::Center => 0.62,
            District::Rows => 0.55,
            District::Port => 0.25,
            _ => 0.32,
        };
        // From another source of luck: the rest of the city stays as it was.
        let mut bikes = rng(ix, iz, 100 + k as u64);
        let mut late = rng(ix, iz, 200 + k as u64);
        for n in 0..6 {
            let u = -16.4 + n as f32 * 6.4;
            if u > BLOCK * 0.5 - 20.0 {
                continue;
            }
            if !r.gen_bool(full) {
                if d != District::Port && bikes.gen_bool(0.22) {
                    for m in 0..bikes.gen_range(1..=2) {
                        let model = bike([MeshId::Motorcycle, MeshId::MotorcycleBlack][bikes.gen_range(0..2)]);
                        push(out, model, at(u - 0.8 + m as f32 * 1.5, road - 1.2), flow + 0.95 + bikes.gen_range(-0.1..0.1), WHITE);
                    }
                } else if late.gen_bool(if matches!(d, District::Center | District::Rows) { 0.6 } else { 0.25 }) {
                    let (kind, tint) = any_car(&mut late);
                    push(out, kind, at(u, road - 1.25), flow, tint);
                }
                continue;
            }
            let (kind, tint) = any_car(r);
            let (kind, tint) = if late.gen_bool(0.05) { (car(MeshId::PatrolCar), WHITE) } else { (kind, tint) };
            push(out, kind, at(u + r.gen_range(-0.2..0.2), road - 1.25), flow + r.gen_range(-0.03..0.03), tint);
        }
        // The lanes are free for the traffic. The dice that once left cars on them still roll, or the
        // rest of the city would change.
        r.gen_range(-12.0..12.0f32);
        match r.gen_range(0..100) {
            0..=8 if s == Side::Avenue => {
                r.gen_range(0..2);
            }
            0..=26 if d == District::Port => {}
            0..=30 => {
                any_car(r);
                r.gen_range(-0.05..0.05f32);
            }
            _ => {}
        }
    }
    if r.gen_bool(0.5) {
        push(out, HYDRANT, at(9.6, road + 0.8), OUT[k], WHITE);
    }
    match d {
        District::Center => {
            if r.gen_bool(0.55) {
                push(out, PAPERS, at(-10.4, road + 0.75), OUT[k], WHITE);
            }
            if r.gen_bool(0.25) {
                push(out, PHONES, at(3.0, road + 0.8), OUT[k], WHITE);
            }
        }
        District::Rows if r.gen_bool(0.3) => push(out, PAPERS, at(-10.4, road + 0.75), OUT[k], WHITE),
        District::Park => {
            for u in [-7.0f32, 7.0] {
                push(out, SEAT, at(u, road + 3.6), OUT[k], WHITE);
            }
        }
        _ => {}
    }
}

fn interior(r: &mut StdRng, ix: i32, iz: i32, d: District, out: &mut Vec<Piece>) {
    let (c, half) = lot(ix, iz);
    if let Some(what) = civic(ix, iz) {
        let top = c.y - half.y;
        match what {
            Civic::Police => {
                // Patrol cars at both sides of the way in
                for x in [-15.0f32, -11.6, -8.2, 8.2, 11.6, 15.0] {
                    push(out, car(MeshId::PatrolCar), Vec2::new(c.x + x, top + 7.4), PI, WHITE);
                }
                for x in [-5.2f32, 5.2] {
                    push(out, SEAT, Vec2::new(c.x + x, top + 11.8), PI, WHITE);
                }
                push(out, BIN, Vec2::new(c.x + 12.0, top + 34.4), 0.0, WHITE);
            }
            Civic::Hospital => {
                // The front of the building looks to -Z: its left is at +X
                let door = c.x + 5.7;
                for (x, z, yaw) in [(door + 0.4, 8.4, FRAC_PI_2), (door + 9.6, 8.4, FRAC_PI_2), (c.x - 14.6, 8.0, PI)] {
                    push(out, sized(MeshId::Ambulance, v(2.2, 2.8, 6.2)), Vec2::new(x, top + z), yaw, WHITE);
                }
                for x in [-9.0f32, -4.0] {
                    push(out, SEAT, Vec2::new(c.x + x, top + 14.6), PI, WHITE);
                }
                push(out, LAMP, Vec2::new(c.x - 6.5, top + 3.0), PI, WHITE);
            }
            Civic::Mall => {}
        }
        return;
    }
    match d {
        District::Homes => {
            // Fences between the gardens and along the backs
            let f = Frame::new(c, half, homes_turned(ix, iz));
            let step = f.half.x * 2.0 / HOUSES as f32;
            let across = f.yaw(1.0) + FRAC_PI_2;
            for s in [-1.0f32, 1.0] {
                for k in 1..HOUSES {
                    let u = -f.half.x + k as f32 * step;
                    for n in 0..2 {
                        let p = f.at(u, s * (f.half.y - 9.0 - n as f32 * FENCE.x));
                        push(out, PICKETS, Vec2::new(p.x, p.z), across, WHITE);
                    }
                }
                if r.gen_bool(0.6) {
                    let p = f.at(s * (f.half.x - 2.0), s * 1.0);
                    push(out, BIN, Vec2::new(p.x, p.z), f.yaw(1.0), WHITE);
                }
            }
            for _ in 0..14 {
                let p = c + Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 1.0);
                push(out, GRASS, p, r.gen_range(0.0..6.28), [0.80, 0.95, 0.62, 1.0]);
            }
        }
        District::Park => {
            if (ix - OLD, iz - OLD) == (10, 6) {
                push(out, WATERWORKS, c, 0.0, WHITE);
                for k in 0..8 {
                    let a = k as f32 * PI / 4.0 + PI / 8.0;
                    push(out, SEAT, c + Vec2::new(a.sin(), a.cos()) * 9.6, a + PI, WHITE);
                }
            }
            for _ in 0..46 {
                let p = c + Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 1.0);
                if p.distance(c) > 8.0 || (ix - OLD, iz - OLD) != (10, 6) {
                    push(out, GRASS, p, r.gen_range(0.0..6.28), [0.80, 0.95, 0.62, 1.0]);
                }
            }
        }
        District::Beach => {
            for (what, p, yaw) in shore::plan(ix, iz).iter() {
                match what {
                    Thing::Palm => push(out, PALM, p, yaw, [1.05, 1.05, 0.95, 1.0]),
                    Thing::Hut => push(out, HUT, p, yaw, WHITE),
                    Thing::Shade => push(out, SHADE, p, yaw, WHITE),
                    Thing::Court => push(out, NET, p, yaw, WHITE),
                    Thing::Towel => push(out, TOWEL, p, yaw, TOWELS[(p.x * 7.0).rem_euclid(TOWELS.len() as f32) as usize]),
                }
            }
        }
        District::Forest => {
            for _ in 0..5 {
                let p = c + Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 2.0);
                push(out, ROCK, p, r.gen_range(0.0..6.28), [0.80, 0.84, 0.74, 1.0]);
            }
            for _ in 0..40 {
                let p = c + Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 1.0);
                push(out, GRASS, p, r.gen_range(0.0..6.28), [0.62, 0.80, 0.50, 1.0]);
            }
        }
        District::Field => {
            let by_road = sides(ix, iz).iter().position(|s| *s == Side::Highway);
            if let Some(k) = by_road.filter(|_| (ix * 3 + iz) % 5 == 0) {
                // Filling station beside the highway
                push(out, PUMPS, on_side(ix, iz, k, 0.0, Side::Highway.road() + 10.0), OUT[k], WHITE);
                push(out, car(MeshId::Pickup), on_side(ix, iz, k, 2.0, Side::Highway.road() + 14.0), OUT[k] + FRAC_PI_2, [0.52, 0.53, 0.52, 1.0]);
            }
            for _ in 0..4 {
                let p = c + Vec2::new(r.gen_range(-0.9..0.9), r.gen_range(0.35..0.95)) * half;
                push(out, HAY, p, r.gen_range(0.0..6.28), WHITE);
            }
            for _ in 0..26 {
                let p = c + Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (half - 1.0);
                push(out, GRASS, p, r.gen_range(0.0..6.28), [1.10, 1.0, 0.55, 1.0]);
            }
        }
        District::Base => {
            let army = [1.0, 0.98, 0.88, 1.0];
            let at = |u: f32, v: f32| c + Vec2::new(u, v);
            match (ix - BASE.0, iz - BASE.1) {
                (1, 1) => {
                    // Radio and ammunition
                    push(out, RADIO, at(-8.0, 0.0), 0.0, WHITE);
                    push(out, RADIO, at(8.0, 0.0), 0.0, WHITE);
                    for n in 0..5 {
                        push(out, AMMO, at(-12.0 + n as f32 * 6.0, 14.0), 0.0, WHITE);
                    }
                }
                (a, 2) => {
                    // Motor pool: heavy ones in front, light ones behind
                    for n in 0..4 {
                        let heavy = if a % 2 == 0 { sized(MeshId::Tank, v(3.6, 2.5, 7.6)) } else { TRUCK };
                        push(out, heavy, at(-15.0 + n as f32 * 10.0, -6.0), 0.0, if a % 2 == 0 { WHITE } else { army });
                        push(out, sized(MeshId::Humvee, v(2.4, 2.0, 5.2)), at(-15.0 + n as f32 * 10.0, 12.0), PI, army);
                    }
                }
                (a, 3) if a < 3 => {
                    // Airfield
                    for n in 0..2 {
                        push(out, if a == 1 { COPTER } else { JET }, at(-13.0 + n as f32 * 26.0, -4.0), 0.0, WHITE);
                    }
                    push(out, AMMO, at(0.0, 12.0), 0.0, WHITE);
                }
                _ => {}
            }
        }
        District::Port => {
            let quay = sides(ix, iz)[3] == Side::Quay;
            for n in 0..3 {
                let at = c + Vec2::new(-half.x + 0.9 + n as f32 * 1.5, half.y - if quay { 1.2 } else { -1.4 });
                push(out, if n == 0 { DRUM } else { CRATES }, at, r.gen_range(-0.2..0.2), [1.0, 0.92, 0.78, 1.0]);
            }
        }
        _ => {
            // At the mouths of the alley, against the walls
            for s in [-1.0f32, 1.0] {
                if r.gen_bool(0.5) {
                    let at = c + Vec2::new(s * (half.x + 0.9), r.gen_range(-0.4..0.4) * half.y);
                    push(out, BIN, at, FRAC_PI_2, WHITE);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------- the city

impl City {
    pub fn new() -> Self {
        let mut marks = Vec::with_capacity(24_000);
        let mut solids = Vec::with_capacity(40_000);
        let mut blocks = Vec::with_capacity(COUNT);
        let mut sites = Vec::with_capacity(4096);
        let mut pieces = Vec::with_capacity(PIECES);
        // The old town goes first: the numbers of its buildings do not depend on the rest.
        let old = |i: i32| (OLD..OLD + 13).contains(&i);
        for first_part in [true, false] {
            for (iz, ix) in (-RING..BLOCKS + RING).flat_map(|iz| (-RING..BLOCKS + RING).map(move |ix| (iz, ix))) {
                if (old(ix) && old(iz)) != first_part {
                    continue;
                }
                let first = marks.len();
                let first_site = sites.len();
                landmarks(ix, iz, &mut Lots { marks: &mut marks, solids: &mut solids, sites: &mut sites });
                if !inside(ix, iz) {
                    sites.truncate(first_site);
                }
                inside::settle_block(first_site, &mut sites);
                // The solids of the streets come from the same steps that fill them later.
                for stage in 0..STAGES {
                    furnish(ix, iz, stage, &mut pieces);
                }
                solids.extend(pieces.drain(..).filter_map(|p| p.solid));
                let c = middle(ix, iz);
                let top = marks[first..].iter().map(|m| m.center.y + m.radius).fold(10.0, f32::max);
                let center = c + Vec3::Y * top * 0.5;
                let radius = marks[first..].iter().map(|m| m.center.distance(center) + m.radius).fold((BLOCK * 0.7072).hypot(top * 0.5), f32::max);
                let tile = (district(ix, iz) != District::Bay).then(|| city_meshes::tile(ix, iz) as u16);
                blocks.push(Block { ix, iz, landmarks: first as u32..marks.len() as u32, sites: first_site as u32..sites.len() as u32, center, radius, tile, slot: NO_SLOT, painted: false, resting: false });
            }
        }
        solids.retain(|s| s.aabb.max.x > -HALF - BLOCK && s.aabb.min.x < HALF + BLOCK && s.aabb.max.z > -HALF - BLOCK && s.aabb.min.z < HALF + BLOCK);
        marks.shrink_to_fit();
        solids.shrink_to_fit();
        let solids = Solids::new(solids);
        inside::find_entrances(&mut sites, &solids);
        sites.shrink_to_fit();
        let slot_cap = wiel_engine::memory::MemoryBudget::default().city_block_slots().max(SLOTS);
        Self {
            landmarks: marks,
            sites,
            inside: Inside::new(),
            candidates: std::collections::BinaryHeap::with_capacity(blocks.len()),
            blocks,
            solids,
            taken: Vec::new(),
            slots: (0..slot_cap).map(|_| Slot { block: 0, stage: 0, pieces: Vec::with_capacity(PIECES) }).collect(),
            free: (0..slot_cap as u16).rev().collect(),
            retain_visited: slot_cap > SLOTS,
            trimming: false,
            fresh: true,
            frustum: Frustum::from_view_proj(Mat4::IDENTITY),
            focus: Vec3::ZERO,
            push: 0.0,
            night: false,
            worst_ms: 0.0,
            loading: Loading::default(),
            redraws: 0,
            detail: None,
            built: 0,
        }
    }

    pub fn for_each_parked(&self, p: Vec2, reach: f32, mut f: impl FnMut(Parked)) {
        for b in self.blocks.iter().filter(|b| b.slot != NO_SLOT && gap(b.ix, b.iz, p) < reach) {
            let slot = &self.slots[b.slot as usize];
            // Half a block may still show what was taken.
            for q in slot.pieces.iter().filter(|_| slot.stage == STAGES) {
                if Vec2::new(q.center.x, q.center.z).distance_squared(p) < reach * reach && VehicleKind::of(q.mesh).is_some() {
                    f(Parked { mesh: q.mesh, pos: q.inst.translation(), yaw: q.yaw, scale: q.inst.max_scale(), tint: q.tint, spot: Spot::Street(slot.block, q.center) });
                }
            }
        }
    }

    pub fn take(&mut self, block: u16, center: Vec3) {
        let away = Aabb { min: Vec3::splat(-1e6), max: Vec3::splat(-1e6) };
        let middle = |a: &Aabb| (a.min + a.max) * 0.5;
        let solid = self.solids.list.iter().position(|s| middle(&s.aabb).distance_squared(center) < 1e-3);
        let old = solid.map(|k| (k, std::mem::replace(&mut self.solids.list[k].aabb, away)));
        self.taken.push((block, center, old));
        let slot = self.blocks[block as usize].slot;
        if slot != NO_SLOT {
            self.slots[slot as usize].pieces.retain(|p| p.center.distance_squared(center) > 1e-4);
        }
    }

    pub fn put_back(&mut self) {
        while let Some((block, _, solid)) = self.taken.pop() {
            if let Some((k, aabb)) = solid {
                self.solids.list[k].aabb = aabb;
            }
            // The block is put together again
            let k = std::mem::replace(&mut self.blocks[block as usize].slot, NO_SLOT);
            if k != NO_SLOT {
                self.slots[k as usize].pieces.clear();
                self.free.push(k);
            }
        }
    }

    pub fn solids(&self) -> impl Iterator<Item = &Aabb> {
        self.solids.list.iter().map(|s| &s.aabb)
    }

    /// Solids that may touch the square of half side `r` around `p`. Some come more than once.
    pub fn near(&self, p: Vec2, r: f32, mut f: impl FnMut(&Aabb)) {
        for j in Solids::cell(p.y - r)..=Solids::cell(p.y + r) {
            for i in Solids::cell(p.x - r)..=Solids::cell(p.x + r) {
                self.solids.in_cell(i, j).for_each(|s| f(&s.aabb));
            }
        }
    }

    /// Distance to the first solid that stops a bullet: walks the cells under the ray.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        let own = self.own_box(origin);
        let room = own.and_then(|_| self.trace_room(origin, dir, range));
        let mut best = room.unwrap_or(range);
        let mut found = room.is_some();
        let mut s = 0.0;
        // Half a cell per step, looking at the cells around each point.
        while s <= best + CELL {
            let p = origin + dir * s.min(range);
            for j in Solids::cell(p.z - CELL * 0.3)..=Solids::cell(p.z + CELL * 0.3) {
                for i in Solids::cell(p.x - CELL * 0.3)..=Solids::cell(p.x + CELL * 0.3) {
                    for solid in self.solids.in_cell(i, j).filter(|s| s.stops_bullets && Some(s.aabb) != own) {
                        if let Some(t) = solid.aabb.enter_ray(origin, dir).filter(|&t| t < best) {
                            (best, found) = (t, true);
                        }
                    }
                }
            }
            if s >= range {
                break;
            }
            s += CELL * 0.5;
        }
        found.then_some(best)
    }

    /// Keeps only the blocks around the view from now on, and frees the memory of the others.
    pub fn trim(&mut self) {
        self.retain_visited = false;
        self.trimming = self.slots.len() > SLOTS;
    }

    /// Frees the places over `SLOTS` from the end, up to the first one that is in use.
    fn free_places(&mut self) {
        while self.slots.len() > SLOTS && self.slots.last().is_some_and(|s| self.blocks[s.block as usize].slot as usize != self.slots.len() - 1) {
            self.slots.pop();
        }
        let left = self.slots.len();
        self.free.retain(|&k| (k as usize) < left);
        if left <= SLOTS {
            self.slots.shrink_to_fit();
            self.trimming = false;
        }
    }

    /// Loads and drops blocks for a view, a little at a time. Returns whether the shadows around
    /// its focus changed.
    pub fn stream(&mut self, view: &View) -> bool {
        let start = Instant::now();
        (self.frustum, self.focus, self.push, self.night) = (view.frustum, view.focus, view.push, view.night);
        let (eye, focus) = (Vec2::new(view.eye.x, view.eye.z), Vec2::new(view.focus.x, view.focus.z));
        // Meters that are missing to the edge of the area around each point; negative inside it.
        let outside = |b: &Block, slack: f32| {
            let camera = gap(b.ix, b.iz, eye).min(gap(b.ix, b.iz, focus)) - LOAD - view.push;
            camera.min(gap(b.ix, b.iz, view.player) - NEAR_PLAYER) - slack
        };
        let shaded = |b: &Block| gap(b.ix, b.iz, focus) < 64.0;
        let (mut shadows, mut busy) = (false, false);
        // A fresh view can replace the whole visible set in one frame. Reserve
        // enough slots for that jump before retaining distant blocks.
        let reserve = if self.fresh && self.retain_visited {
            let missing = self.blocks.iter().filter(|b| b.tile.is_some() && b.slot == NO_SLOT && outside(b, 0.0) <= 0.0).count();
            (missing + 1).max(24)
        } else {
            24
        };
        if !self.retain_visited || self.free.len() < reserve {
            for k in 0..self.slots.len() {
                let slot = &mut self.slots[k];
                let block = &mut self.blocks[slot.block as usize];
                if block.slot != k as u16 {
                    continue;
                }
                if outside(block, DROP - LOAD) > 0.0 {
                    block.slot = NO_SLOT;
                    busy = true;
                    shadows |= shaded(block);
                    slot.pieces.clear();
                    self.free.push(k as u16);
                    if self.retain_visited && self.free.len() >= reserve.max(48) {
                        break;
                    }
                }
            }
        }
        if self.trimming {
            self.free_places();
        }
        // A fresh view finishes each selected block, so its priorities stay valid
        // until this call returns. Timed updates can stop halfway through a block.
        let missing = |b: &Block, slots: &[Slot]| b.tile.is_some() && (b.slot == NO_SLOT || slots[b.slot as usize].stage < STAGES);
        if self.fresh {
            self.candidates.clear();
            for (i, b) in self.blocks.iter().enumerate() {
                if missing(b, &self.slots) {
                    let distance = outside(b, 0.0);
                    if distance <= 0.0 {
                        self.candidates.push(Candidate(distance, i));
                    }
                }
            }
        }
        loop {
            let next = if self.fresh {
                self.candidates.pop().map(|c| c.1)
            } else {
                self.blocks.iter().enumerate()
                    .filter(|(_, b)| missing(b, &self.slots))
                    .map(|(i, b)| (i, outside(b, 0.0)))
                    .filter(|n| n.1 <= 0.0)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(i, _)| i)
            };
            let Some(i) = next else { break };
            busy = true;
            let block = &mut self.blocks[i];
            if block.slot == NO_SLOT {
                let Some(k) = self.free.pop() else { break };
                block.slot = k;
                let slot = &mut self.slots[k as usize];
                (slot.block, slot.stage) = (i as u16, 0);
                slot.pieces.clear();
            }
            let slot = &mut self.slots[block.slot as usize];
            while slot.stage < STAGES && (self.fresh || start.elapsed() < BUDGET) {
                furnish(block.ix, block.iz, slot.stage, &mut slot.pieces);
                slot.stage += 1;
            }
            if slot.stage == STAGES {
                let gone = &self.taken;
                slot.pieces.retain(|p| !gone.iter().any(|t| t.0 as usize == i && t.1.distance_squared(p.center) < 1e-4));
                self.built += 1;
                shadows |= shaded(block);
            }
            if !self.fresh && start.elapsed() >= BUDGET {
                break;
            }
        }
        self.fresh = false;
        self.pick_versions(view.eye, view.lens);
        self.redraws += shadows as u32;
        self.loading = Loading { busy, shadows, ms: start.elapsed().as_secs_f32() * 1e3 };
        self.worst_ms = self.worst_ms.max(self.loading.ms);
        shadows
    }

    /// Chooses the version of every building. Going back takes a little more than changing did, so
    /// nothing flickers at the limit.
    fn pick_versions(&mut self, eye: Vec3, lens: f32) {
        for b in &mut self.blocks {
            // Too far for any other version than the last: looked at once
            let distant = self.detail.is_none() && gap(b.ix, b.iz, Vec2::new(eye.x, eye.z)) * lens > TOWERS * 1.08 + 70.0;
            if distant && b.resting {
                continue;
            }
            b.resting = distant;
            let whole = b.slot != NO_SLOT && self.slots[b.slot as usize].stage == STAGES;
            let far = |c: Vec3, above: f32| Vec3::new(c.x - eye.x, (eye.y - above).max(0.0), c.z - eye.z).length() * lens;
            let paint = far(middle(b.ix, b.iz), 0.0);
            b.painted = paint < PAINT * if b.painted { 1.08 } else { 1.0 };
            for m in &mut self.landmarks[b.landmarks.start as usize..b.landmarks.end as usize] {
                let near = (m.radius * 7.0).clamp(DETAIL.0, DETAIL.1);
                let d = far(m.center, m.center.y * 2.0);
                if let Some(level) = self.detail {
                    m.level = level;
                    continue;
                }
                let skyline = if city_meshes::is_plain(m.model as usize) { TOWERS } else { near * SKYLINE };
                let (first, second) = (near * if m.level == 0 { 1.08 } else { 1.0 }, skyline * if m.level < 2 { 1.08 } else { 1.0 });
                m.level = if d < first && (whole || !inside(b.ix, b.iz)) { 0 } else { 1 + (d >= second) as u8 };
            }
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        let tower = self.tower_overhead(eye);
        let hidden = |m: &Landmark| {
            let c = Vec2::new(m.center.x, m.center.z);
            tower.is_some_and(|(lo, hi)| lo.cmple(c).all() && hi.cmpge(c).all()) && MODELS[m.model as usize].mesh != MeshId::Podium
        };
        #[cfg(feature = "cpu-assist")]
        if renderer.cpu_assist_active() {
            for b in &self.blocks {
                if !self.frustum.contains_sphere(b.center, b.radius) {
                    continue;
                }
                for m in &self.landmarks[b.landmarks.start as usize..b.landmarks.end as usize] {
                    // Only nearby buildings with appreciable angular size.
                    if !hidden(m) && m.center.distance_squared(eye) < (m.radius * 16.0).min(300.0).powi(2)
                        && self.frustum.contains_sphere(m.center, m.radius)
                    {
                        m.facing_walls(eye, |lo, hi| { renderer.occluder(lo, hi); });
                    }
                }
            }
        }
        let at = |m: Vec3| InstanceRaw::new(Mat4::from_translation(m), WHITE);
        renderer.submit_uncullable(MeshId::Outskirts, at(Vec3::ZERO));
        if self.focus.z > -HALF {
            renderer.submit_uncullable(MeshId::Bay, at(Vec3::Z * HALF));
        }
        // First, because only so many lights fit in a frame
        self.render_inside(renderer);
        // The nearest lamps light the street at night (classic takes 12 closest, SRS renders all 24 at O(1)).
        let mut lamps = [(f32::MAX, Vec3::ZERO); 24];
        let mut strips = [(f32::MAX, Vec3::ZERO, Vec3::X, 2.0_f32); 8];
        for b in &self.blocks {
            // What is out of the view can still cast a shadow into it.
            let near = b.center.with_y(0.0).distance(self.focus.with_y(0.0)) < 110.0;
            if !near && !self.frustum.contains_sphere(b.center, b.radius) {
                continue;
            }
            let away = b.center.with_y(0.0).distance(eye.with_y(0.0));
            if away > HORIZON {
                continue;
            }
            if let Some(tile) = b.tile {
                renderer.submit_static(city_meshes::ground(tile as usize, !b.painted), at(middle(b.ix, b.iz)), middle(b.ix, b.iz), 46.0);
            }
            for m in &self.landmarks[b.landmarks.start as usize..b.landmarks.end as usize] {
                let mesh = city_meshes::at_level(m.model as usize, m.level);
                if away > TREES && matches!(MODELS[m.model as usize].mesh, MeshId::StreetTree | MeshId::Tree) {
                    continue;
                }
                if hidden(m) {
                    renderer.submit_static_shadow(mesh, m.inst, m.center, m.radius);
                } else {
                    renderer.submit_static(mesh, m.inst, m.center, m.radius);
                    if self.night && renderer.is_advanced() && renderer.quality().area_lights && away < 85.0 {
                        let d = m.center.distance_squared(eye);
                        if d < 75.0 * 75.0 {
                            m.facing_walls(eye, |lo, hi| {
                                let mid = (lo + hi) * 0.5;
                                let md = mid.distance_squared(eye);
                                let worst = strips.iter_mut().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
                                if md < worst.0 {
                                    let dx = (hi.x - lo.x).abs();
                                    let dz = (hi.z - lo.z).abs();
                                    let (right, half_w) = if dx >= dz { (Vec3::X, (dx * 0.38).clamp(1.5, 6.0)) } else { (Vec3::Z, (dz * 0.38).clamp(1.5, 6.0)) };
                                    *worst = (md, Vec3::new(mid.x, lo.y + 3.2, mid.z), right, half_w);
                                }
                            });
                        }
                    }
                }
            }
            if b.slot == NO_SLOT {
                continue;
            }
            for p in &self.slots[b.slot as usize].pieces {
                let reach = p.reach + self.push;
                let d2 = p.center.distance_squared(eye);
                if d2 > reach * reach {
                    continue;
                }
                // Grows out of the ground over the last meters instead of popping up.
                let k = (1.0 - d2.sqrt() / reach) / 0.12;
                if k < 1.0 {
                    let mut inst = p.inst;
                    inst.scale_local_y(k);
                    renderer.submit_static(p.mesh, inst, p.center, p.radius);
                } else if chassis::of(p.mesh).is_some() {
                    let m = Mat4::from_scale_rotation_translation(Vec3::splat(p.inst.max_scale()), Quat::from_rotation_y(p.yaw), p.inst.translation());
                    chassis::draw(renderer, p.mesh, &m, p.tint, p.center, p.radius, Motion::default(), true);
                } else {
                    renderer.submit_static(p.mesh, p.inst, p.center, p.radius);
                }
                if self.night && p.mesh == MeshId::StreetLamp {
                    let d = p.center.distance_squared(self.focus).min(p.center.distance_squared(eye));
                    let worst = lamps.iter_mut().max_by(|a, b| a.0.total_cmp(&b.0)).expect("some lamps");
                    if d < worst.0 {
                        let head = p.inst.translation() + Vec3::new(p.yaw.sin() * 1.9, 6.6, p.yaw.cos() * 1.9) * LAMP.scale;
                        *worst = (d, head);
                    }
                }
            }
        }
        for (d, head) in lamps.into_iter().filter(|l| l.0 < 70.0 * 70.0) {
            // They fade with the distance, so one that takes the place of another does not show.
            let k = (1.0 - d.sqrt() / 70.0).min(0.5) * 2.0;
            renderer.push_point_light(head, 17.0, [1.0, 0.74, 0.44], 1.9 * k);
        }
        if self.night && renderer.is_advanced() && renderer.quality().area_lights {
            for (d, center, right, half_w) in strips.into_iter().filter(|s| s.0 < 75.0 * 75.0) {
                let k = (1.0 - d.sqrt() / 75.0).min(0.5) * 2.0;
                renderer.push_area_light(wiel_engine::lights::AreaLight {
                    center,
                    right,
                    up: Vec3::Y,
                    half_size: [half_w, 0.75],
                    color: [1.0, 0.84, 0.58],
                    intensity: 1.55 * k,
                    radius: 18.0,
                    two_sided: true,
                });
            }
        }
    }

    /// Blocks and pieces in memory, and the bytes reserved for the city.
    pub fn usage(&self) -> (usize, usize, usize) {
        let used = self.slots.len() - self.free.len();
        let pieces = self.slots.iter().map(|s| s.pieces.len()).sum();
        let of = |n: usize, size: usize| n * size;
        let bytes = of(self.landmarks.capacity(), size_of::<Landmark>())
            + of(self.blocks.capacity(), size_of::<Block>())
            + of(self.candidates.capacity(), size_of::<Candidate>())
            + self.building_bytes()
            + of(self.solids.list.capacity(), size_of::<Solid>())
            + of(self.solids.starts.capacity() + self.solids.ids.capacity(), 4)
            + of(self.slots.iter().map(|s| s.pieces.capacity()).sum(), size_of::<Piece>())
            + of(self.slots.capacity(), size_of::<Slot>());
        (used, pieces, bytes)
    }
}

pub(super) fn generate(map: MapId) -> World {
    let mut world = World::finalize(Vec::new(), HALF, map, WHITE);
    world.walk_half = WALK;
    world.city = Some(Box::new(City::new()));
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    fn world() -> World {
        set_ground_profile(GroundProfile::BigCity);
        World::generate(MapId::BigCity)
    }

    fn view(p: Vec2, height: f32) -> View {
        let focus = Vec3::new(p.x, 1.0, p.y);
        let eye = focus + Vec3::new(0.0, height, height * 0.7 + 4.0);
        View { eye, focus, player: p, push: (height - 40.0).max(0.0), lens: 1.0, frustum: Frustum::from_view_proj(Mat4::IDENTITY), night: false }
    }

    fn describe(pieces: &[Piece]) -> String {
        format!("{pieces:?}")
    }

    #[cfg(feature = "cpu-assist")]
    #[test]
    fn walls_follow_the_rendered_version_and_placement() {
        let mut marks = Vec::new();
        let mut solids = Vec::new();
        let mut sites = Vec::new();
        let mut lots = Lots { marks: &mut marks, solids: &mut solids, sites: &mut sites };
        let at = Vec3::new(40.0, 2.0, 8.0);
        for yaw in [FRAC_PI_2, 0.4] {
            lots.draw(MeshId::House, at, yaw, Vec3::new(2.0, 1.0, 1.5), WHITE);
        }
        let eye = at + Vec3::X * 12.0;
        let mut panels = Vec::new();
        marks[0].facing_walls(eye, |a, b| panels.push((a, b)));
        assert_eq!(panels.len(), 1);
        let (a, b) = panels[0];
        assert_eq!((a.x, b.x), (at.x, at.x));
        assert!(a.z > at.z - 10.0 && b.z < at.z + 10.0);
        assert!(a.y > at.y && b.y < at.y + 5.7);
        marks[0].facing_walls(marks[0].center, |_, _| panic!("inside the house"));
        marks[1].facing_walls(eye, |_, _| panic!("oblique wall"));
        marks[0].level = 0;
        marks[0].facing_walls(eye, |_, _| panic!("detailed house has no solid panel"));
    }

    #[test]
    fn fresh_queue_matches_scan_order_without_growing() {
        let mut city = world().city.unwrap();
        let cap = city.candidates.capacity();
        let mut expected = Vec::new();
        for (i, b) in city.blocks.iter().enumerate() {
            let distance = gap(b.ix, b.iz, Vec2::ZERO);
            city.candidates.push(Candidate(distance, i));
            expected.push((i, distance));
        }
        expected.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (i, _) in expected {
            assert_eq!(city.candidates.pop().unwrap().1, i);
        }
        assert_eq!(city.candidates.capacity(), cap);
    }

    #[test]
    fn a_block_is_the_same_every_time() {
        set_ground_profile(GroundProfile::BigCity);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for iz in -RING..BLOCKS + RING {
            for ix in -RING..BLOCKS + RING {
                (a.clear(), b.clear());
                (0..STAGES).for_each(|s| furnish(ix, iz, s, &mut a));
                (0..STAGES).for_each(|s| furnish(ix, iz, s, &mut b));
                assert_eq!(describe(&a), describe(&b));
                assert!(a.len() < PIECES, "{ix} {iz}: {}", a.len());
            }
        }
        // And after leaving it and coming back (force eviction regardless of host RAM cache)
        let mut city = world().city.unwrap();
        city.retain_visited = false;
        let find = |c: &City| c.slots.iter().find(|s| c.blocks[s.block as usize].slot != NO_SLOT && (c.blocks[s.block as usize].ix, c.blocks[s.block as usize].iz) == (7 + OLD, 7 + OLD)).map(|s| describe(&s.pieces));
        city.stream(&view(START, 10.0));
        let first = find(&city).expect("the block of the squad is loaded");
        city.fresh = true;
        city.stream(&view(Vec2::new(-390.0, -390.0), 10.0));
        assert!(find(&city).is_none());
        city.fresh = true;
        city.stream(&view(START, 10.0));
        assert_eq!(find(&city).unwrap(), first);
    }

    #[test]
    fn memory_does_not_grow_while_walking_around() {
        let mut city = world().city.unwrap();
        let (_, _, bytes) = city.usage();
        println!("{} KB, {} landmarks, {} solids", bytes / 1024, city.landmarks.len(), city.solids.list.len());
        let mut most = 0;
        for lap in 0..3 {
            for k in 0..600 {
                let a = k as f32 / 600.0 * std::f32::consts::TAU;
                let p = Vec2::new(a.cos(), (a * 2.0).sin()) * 390.0;
                // Half of the way from high up, with the camera far from the player
                let mut v = view(p, if k % 200 < 100 { 12.0 } else { 150.0 });
                if k % 200 > 150 {
                    v.player = -p;
                }
                city.fresh = true;
                city.stream(&v);
                most = most.max(city.usage().0);
                assert!(!city.free.is_empty(), "lap {lap}: no room for more blocks");
                // Everything that can be seen in detail is there
                for b in city.blocks.iter().filter(|b| b.tile.is_some()) {
                    if gap(b.ix, b.iz, Vec2::new(v.eye.x, v.eye.z)) < LOAD {
                        assert_eq!(city.slots[b.slot as usize].stage, STAGES);
                    }
                }
            }
            assert_eq!(city.usage().2, bytes);
        }
        println!("at most {most} blocks");
    }

    /// Short of memory, the city goes back to its smallest size, and still loads everything around the view.
    #[test]
    fn trimming_frees_the_places_and_the_city_still_loads() {
        let mut city = world().city.unwrap();
        while city.slots.len() < SLOTS + 80 {
            city.free.insert(0, city.slots.len() as u16);
            city.slots.push(Slot { block: 0, stage: 0, pieces: Vec::with_capacity(PIECES) });
        }
        city.retain_visited = true;
        for k in 0..60 {
            city.fresh = true;
            city.stream(&view(Vec2::new(-390.0 + 13.0 * k as f32, -200.0), 10.0));
        }
        let before = city.usage();
        city.trim();
        for k in 0..60 {
            city.fresh = true;
            let v = view(Vec2::new(390.0 - 13.0 * k as f32, 200.0), 10.0);
            city.stream(&v);
            for b in city.blocks.iter().filter(|b| b.tile.is_some() && gap(b.ix, b.iz, Vec2::new(v.eye.x, v.eye.z)) < LOAD) {
                assert_eq!(city.slots[b.slot as usize].stage, STAGES);
            }
        }
        assert_eq!(city.slots.len(), SLOTS);
        assert!(!city.trimming && city.usage().2 < before.2);
        let used = city.blocks.iter().filter(|b| b.slot != NO_SLOT).count();
        assert_eq!(used + city.free.len(), SLOTS);
    }

    #[test]
    fn loading_is_spread_over_frames() {
        let mut city = world().city.unwrap();
        city.stream(&view(START, 10.0));
        city.stream(&view(-START, 10.0));
        let mut frames = 1;
        while city.blocks.iter().any(|b| b.tile.is_some() && gap(b.ix, b.iz, -START) < LOAD && (b.slot == NO_SLOT || city.slots[b.slot as usize].stage < STAGES)) {
            city.stream(&view(-START, 10.0));
            frames += 1;
            assert!(frames < 2000);
        }
        println!("{frames} frames, worst {:.3} ms", city.worst_ms);
    }

    /// Walks with a soldier's radius and checks that it never ends inside a solid box.
    fn walk(world: &World, nav: &mut Nav, from: Vec2, goal: Vec2) {
        let mut p = world.resolve_circle(from, 0.42);
        let mut steps = 0;
        while p.distance(goal) > 2.0 {
            nav.begin_frame();
            let next = world.resolve_circle(p + nav.steer(p, goal) * 0.25, 0.42);
            assert!(next.distance(p) < 1.2, "jumped from {p} to {next}");
            p = next;
            world.near(p, 0.5, |c| {
                let q = Vec2::new(p.x.clamp(c.min.x, c.max.x), p.y.clamp(c.min.z, c.max.z));
                assert!(q.distance(p) > 0.15, "inside a wall at {p}: {c:?}");
            });
            steps += 1;
            assert!(steps < 24_000, "from {from} to {goal}: stuck at {p}");
        }
    }

    #[test]
    fn the_city_can_be_crossed_from_end_to_end() {
        let world = world();
        let mut nav = Nav::new(&world);
        let e = WALK - 8.0;
        for (a, b) in [((-e, -e), (e, e)), ((e, -e), (-e, e)), ((-e, 0.0), (e, 20.0)), ((10.0, e), (-10.0, -e))] {
            walk(&world, &mut nav, Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
        }
    }

    #[test]
    fn every_block_is_connected() {
        let world = world();
        let mut nav = Nav::new(&world);
        let corners = (0..=BLOCKS).flat_map(|i| (0..=BLOCKS).map(move |j| Vec2::new(i as f32, j as f32) * BLOCK - HALF)).map(|p| p.clamp(Vec2::splat(6.0 - WALK), Vec2::splat(WALK - 6.0)));
        assert_eq!(nav.cut_off(corners, START), 0, "crossings without a way");
        let old = [(6, 6), (2, 9), (0, 0), (12, 1), (3, 11), (10, 6), (9, 5)].map(|(a, b)| (a + OLD, b + OLD));
        let around = [(14, 29), (20, 30), (3, 30), (28, 30), (2, 2), (28, 17), (26, 7), (27, 9), (20, 2)];
        for (ix, iz) in old.into_iter().chain(around) {
            // The walk in front of the block
            let p = on_side(ix, iz, 2, 0.0, 9.5);
            walk(&world, &mut nav, START, p);
        }
    }

    #[test]
    fn soldiers_find_their_way_between_any_two_points() {
        let world = world();
        let mut nav = Nav::new(&world);
        let mut r = StdRng::seed_from_u64(5);
        for _ in 0..24 {
            let mut p = || loop {
                let p = Vec2::new(r.gen_range(-1.0..1.0), r.gen_range(-1.0..1.0)) * (WALK - 4.0);
                if !nav.is_blocked(p) && nav.cut_off(std::iter::once(p), START) == 0 {
                    return p;
                }
            };
            let (a, b) = (p(), p());
            walk(&world, &mut nav, a, b);
        }
    }

    #[test]
    fn nobody_runs_through_the_walls_at_the_edges_of_blocks() {
        let world = world();
        let nav = Nav::new(&world);
        let mut r = StdRng::seed_from_u64(9);
        for k in 0..400 {
            // Straight across a border, at the speed of a dash and with the longest frame
            let line = r.gen_range(0..=BLOCKS) as f32 * BLOCK - HALF;
            let (u, s) = (r.gen_range(-WALK..WALK), if k % 4 < 2 { 1.0 } else { -1.0 });
            let turn = |a: f32, b: f32| if k % 2 == 0 { Vec2::new(a, b) } else { Vec2::new(b, a) };
            let mut p = turn(line - s * 24.0, u).clamp(Vec2::splat(1.0 - WALK), Vec2::splat(WALK - 1.0));
            if nav.is_blocked(p) {
                continue;
            }
            // Every thick box of the city that touches the strip it runs along, without the grid
            // A step of 1.1 m from its face ends 0.68 m inside: thinner ones than twice that can be crossed.
            let (a, b) = (p, p + turn(s * 88.0, 0.0));
            let (lo, hi) = (a.min(b) - Vec2::splat(12.0), a.max(b) + Vec2::splat(12.0));
            let walls: Vec<&Aabb> = world.colliders().filter(|c| c.max.y > 1.0 && (c.max - c.min).with_y(9.0).min_element() > 1.36 && c.max.x > lo.x && c.min.x < hi.x && c.max.z > lo.y && c.min.z < hi.y).collect();
            for _ in 0..80 {
                assert!(p.cmpge(lo).all() && p.cmple(hi).all());
                let next = world.resolve_circle(p + turn(s * 1.1, 0.0), 0.42);
                assert!(next.x.abs() <= WALK && next.y.abs() <= WALK);
                for c in &walls {
                    // A step may cut the corner of a box while sliding around it, but not its middle
                    let inner = Aabb { min: (c.min + Vec3::splat(0.4)).with_y(-1.0), max: (c.max - Vec3::splat(0.4)).with_y(c.max.y) };
                    let through = inner.enter_ray(Vec3::new(p.x, 0.5, p.y), Vec3::new(next.x - p.x, 0.0, next.y - p.y)).is_some_and(|t| t < 1.0);
                    assert!(!through, "{p} -> {next} through {c:?}");
                }
                p = next;
            }
        }
    }

    #[test]
    fn bullets_stop_where_every_box_is_checked() {
        let world = world();
        let city = world.city.as_ref().unwrap();
        let mut r = StdRng::seed_from_u64(3);
        for _ in 0..3000 {
            let o = Vec3::new(r.gen_range(-WALK..WALK), r.gen_range(0.5..12.0), r.gen_range(-WALK..WALK));
            let d = Vec3::new(r.gen_range(-1.0..1.0), r.gen_range(-0.2..0.2), r.gen_range(-1.0..1.0)).normalize_or(Vec3::X);
            let all = city.solids.list.iter().filter(|s| s.stops_bullets).filter_map(|s| s.aabb.enter_ray(o, d)).filter(|&t| t < 90.0).fold(f32::MAX, f32::min);
            let got = city.trace(o, d, 90.0).unwrap_or(f32::MAX);
            assert!((all - got).abs() < 1e-3 || all == got, "{o} {d}: {got} against {all}");
        }
    }
}
