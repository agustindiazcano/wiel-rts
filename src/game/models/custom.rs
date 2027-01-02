//! Sculptable terrain and reusable water geometry for maps made in the editor.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use glam::{Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::{CHUNKS, CHUNK_QUADS};
use wiel_engine::mesh::{build_parallel, optimize, Chunk, Lod, MeshKind, MeshTraits, OptimizedMesh};
use wiel_engine::types::*;

use crate::game::custom::{Ground, Season, Shape, Size};

/// Quads per side of a tile, as in the engine's `grid`.
const QUADS: usize = CHUNKS * CHUNK_QUADS;
/// Tiles of the largest map, which are the meshes reserved for the ground.
pub const MOST_TILES: usize = 9;
const MOST_NODES: usize = QUADS * 3 + 1;
/// Untouched ground: over the water, so that there is something to dig.
pub const LEVEL: f32 = 1.5;
pub const DEEPEST: f32 = -12.0;
pub const HIGHEST: f32 = 70.0;
/// Deeper than this nobody can wade.
pub const WADE: f32 = -1.1;

/// Unit-radius water surface, with both faces for views from the shore and underneath.
pub fn water_disk() -> MeshData {
    const SIDES: usize = 96;
    let mut mesh = MeshBuilder::new(MAT_WATER);
    let rim = |i: usize| {
        let p = Vec2::from_angle(i as f32 * std::f32::consts::TAU / SIDES as f32);
        Vec3::new(p.x, 0.0, p.y)
    };
    for i in 0..SIDES {
        for normal in [Vec3::Y, Vec3::NEG_Y] {
            mesh.tri(Vec3::ZERO, rim(i), rim(i + 1), [1.0; 3], normal);
        }
    }
    mesh.finish_raw()
}
/// Level ground around a building, at least, and the meters in which it meets the land.
const APRON: f32 = 1.5;
const BLEND: f32 = 6.0;
/// No building stands lower than this: the water is at 0.
const DRY: f32 = 0.6;
/// Rise per meter that is too steep to walk.
const STEEP: f32 = 1.25;

impl Size {
    /// Tiles per side.
    pub fn tiles(self) -> usize {
        match self {
            Self::Small => 1,
            Self::Medium | Self::Large => 2,
            Self::Huge => 3,
        }
    }

    /// Meters between two nodes.
    pub fn step(self) -> f32 {
        if matches!(self, Self::Small | Self::Medium) { 1.0 } else { 2.0 }
    }

    pub fn nodes(self) -> usize {
        self.tiles() * QUADS + 1
    }

    /// Side of the ground, with the border around the arena.
    pub fn side(self) -> f32 {
        (self.tiles() * QUADS) as f32 * self.step()
    }

    /// Half side of what can be walked.
    pub fn arena(self) -> f32 {
        match self {
            Self::Small => 52.0,
            Self::Medium => 120.0,
            Self::Large => 260.0,
            Self::Huge => 420.0,
        }
    }
}

/// Copy of the heights that `terrain_height` reads from any thread without a lock.
struct Relief {
    nodes: AtomicU32,
    step: AtomicU32,
    top: AtomicU32,
    wet: AtomicBool,
    heights: [AtomicU32; MOST_NODES * MOST_NODES],
}

impl Relief {
    #[cfg(not(test))]
    const fn new() -> Self {
        Self { nodes: AtomicU32::new(0), step: AtomicU32::new(0), top: AtomicU32::new(0), wet: AtomicBool::new(false), heights: [const { AtomicU32::new(0) }; MOST_NODES * MOST_NODES] }
    }

    fn at(&self, i: usize) -> f32 {
        f32::from_bits(self.heights[i].load(Relaxed))
    }
}

#[cfg(not(test))]
static RELIEF: Relief = Relief::new();

#[cfg(not(test))]
fn relief() -> &'static Relief {
    &RELIEF
}

// Tests run in parallel: each thread has its own ground.
#[cfg(test)]
fn relief() -> &'static Relief {
    thread_local!(static OWN: &'static Relief = {
        // Zeroed on the heap: it does not fit in the stack of a test.
        let zeros: Box<Relief> = unsafe { Box::<Relief>::new_zeroed().assume_init() };
        Box::leak(zeros)
    });
    OWN.with(|r| *r)
}

/// Height of the ground, on the very triangles of the mesh. Past the edge it stays level.
pub fn height(x: f32, z: f32) -> f32 {
    let r = relief();
    let nodes = r.nodes.load(Relaxed) as usize;
    if nodes < 2 {
        return LEVEL;
    }
    let step = f32::from_bits(r.step.load(Relaxed));
    let (half, last) = ((nodes - 1) as f32 * 0.5, (nodes - 1) as f32);
    let (u, v) = ((x / step + half).clamp(0.0, last), (z / step + half).clamp(0.0, last));
    let (i, j) = ((u as usize).min(nodes - 2), (v as usize).min(nodes - 2));
    let (fx, fz) = (u - i as f32, v - j as f32);
    let k = j * nodes + i;
    let (h00, h10, h01, h11) = (r.at(k), r.at(k + 1), r.at(k + nodes), r.at(k + nodes + 1));
    if fz > fx {
        h00 + (h01 - h00) * fz + (h11 - h01) * fx
    } else {
        h00 + (h10 - h00) * fx + (h11 - h10) * fz
    }
}

pub fn ceiling() -> f32 {
    f32::from_bits(relief().top.load(Relaxed))
}

/// Some of the ground is under water.
pub fn wet() -> bool {
    relief().wet.load(Relaxed)
}

/// Whether somebody can stand at `p`: neither deep water nor a cliff.
pub fn standable(p: Vec2, plan: Option<&crate::game::custom::Plan>) -> bool {
    let h = height(p.x, p.y);
    if let Some(can) = super::decks::footing(h, p) {
        return can;
    }
    let surface = plan.map_or(Some(0.0), |plan| plan.water_at(p, h).map(|water| water.level));
    if surface.is_some_and(|y| h - y < WADE) {
        return false;
    }
    let slope = Vec2::new(height(p.x + 0.8, p.y) - height(p.x - 0.8, p.y), height(p.x, p.y + 0.8) - height(p.x, p.y - 0.8)) / 1.6;
    slope.length_squared() < STEEP * STEEP
}

/// Closest point to `p` where somebody can stand, or `p` when there is none around.
pub fn footing(p: Vec2, plan: &crate::game::custom::Plan) -> Vec2 {
    if standable(p, Some(plan)) {
        return p;
    }
    for ring in 1..60 {
        let r = 0.25 * ring as f32 * (1.0 + ring as f32 * 0.03);
        let found = (0..24).map(|k| p + Vec2::from_angle(k as f32 / 24.0 * std::f32::consts::TAU) * r).find(|&q| standable(q, Some(plan)));
        if let Some(q) = found {
            return q;
        }
    }
    p
}

/// Nodes from `x0` to `x1` and from `z0` to `z1`, both included.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Area {
    pub x0: usize,
    pub z0: usize,
    pub x1: usize,
    pub z1: usize,
}

impl Area {
    pub fn join(self, o: Area) -> Area {
        Area { x0: self.x0.min(o.x0), z0: self.z0.min(o.z0), x1: self.x1.max(o.x1), z1: self.z1.max(o.z1) }
    }

    fn rows(self, nodes: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
        (self.z0..=self.z1).map(move |z| z * nodes + self.x0..z * nodes + self.x1 + 1)
    }
}

/// Heights and textures of a part of the ground, for the undo list.
#[derive(Clone)]
pub struct Patch {
    pub area: Area,
    heights: Vec<f32>,
    paint: Vec<Ground>,
}

/// Level ground under a building. It is not saved: it comes from the buildings of the map, and without them the land is
/// as it was.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Pad {
    /// Corners of the building.
    pub lo: Vec2,
    pub hi: Vec2,
    pub y: f32,
}

#[derive(Clone)]
pub struct Land {
    pub size: Size,
    /// The land as it was sculpted, which is what is saved.
    pub heights: Vec<f32>,
    pads: Vec<Pad>,
    /// Heights with the level ground of the buildings; empty while there are none.
    shown: Vec<f32>,
    pub paint: Vec<Ground>,
    /// Tiles whose mesh is older than the ground, one bit each.
    pub stale: u16,
    /// Tiles drawn with the quick mesh of the editor.
    pub drafts: u16,
}

impl Land {
    pub fn new(size: Size, shape: Shape, ground: Ground, seed: u32) -> Self {
        let nodes = size.nodes();
        let mut land = Self::blank(size, ground);
        let rows = build_parallel(nodes, |z| (0..nodes).map(|x| relief_of(shape, seed, land.spot(z * nodes + x), size.arena()).clamp(DEEPEST, HIGHEST)).collect::<Vec<f32>>());
        land.heights = rows.concat();
        land
    }

    /// Level ground. The game only sees it after `publish_all`.
    pub fn blank(size: Size, ground: Ground) -> Self {
        let nodes = size.nodes();
        let tiles = size.tiles();
        Self { size, heights: vec![LEVEL; nodes * nodes], pads: Vec::new(), shown: Vec::new(), paint: vec![ground; nodes * nodes], stale: ((1u32 << (tiles * tiles)) - 1) as u16, drafts: 0 }
    }

    pub fn whole(&self) -> Area {
        let last = self.size.nodes() - 1;
        Area { x0: 0, z0: 0, x1: last, z1: last }
    }

    /// Place of node `i` on the map.
    pub fn spot(&self, i: usize) -> Vec2 {
        let (n, half) = (self.size.nodes(), self.size.side() * 0.5);
        Vec2::new((i % n) as f32, (i / n) as f32) * self.size.step() - half
    }

    /// Nodes in the square of half side `reach` around `p`, or `None` off the map.
    pub fn around(&self, p: Vec2, reach: f32) -> Option<Area> {
        self.within(p - reach, p + reach)
    }

    /// Nodes in the box from `lo` to `hi`, or `None` off the map.
    pub fn within(&self, lo: Vec2, hi: Vec2) -> Option<Area> {
        let (last, half, step) = ((self.size.nodes() - 1) as f32, self.size.side() * 0.5, self.size.step());
        let (lo, hi) = (((lo + half) / step).ceil(), ((hi + half) / step).floor());
        if hi.min_element() < 0.0 || lo.max_element() > last || lo.x > hi.x || lo.y > hi.y {
            return None;
        }
        let at = |v: f32| v.clamp(0.0, last) as usize;
        Some(Area { x0: at(lo.x), z0: at(lo.y), x1: at(hi.x), z1: at(hi.y) })
    }

    /// Changes every node of `area` with `f(place, height, texture)`.
    pub fn alter(&mut self, area: Area, mut f: impl FnMut(Vec2, f32, Ground) -> (f32, Ground)) {
        let nodes = self.size.nodes();
        for i in area.rows(nodes).flatten() {
            let (h, g) = f(self.spot(i), self.heights[i], self.paint[i]);
            (self.heights[i], self.paint[i]) = (h.clamp(DEEPEST, HIGHEST), g);
        }
        self.touch(area);
    }

    pub fn cut(&self, area: Area) -> Patch {
        let nodes = self.size.nodes();
        let mut patch = Patch { area, heights: Vec::new(), paint: Vec::new() };
        for row in area.rows(nodes) {
            patch.heights.extend_from_slice(&self.heights[row.clone()]);
            patch.paint.extend_from_slice(&self.paint[row]);
        }
        patch
    }

    pub fn paste(&mut self, patch: &Patch) {
        let (nodes, width) = (self.size.nodes(), patch.area.x1 - patch.area.x0 + 1);
        for (k, row) in patch.area.rows(nodes).enumerate() {
            let from = k * width..(k + 1) * width;
            self.heights[row.clone()].copy_from_slice(&patch.heights[from.clone()]);
            self.paint[row].copy_from_slice(&patch.paint[from]);
        }
        self.touch(patch.area);
    }

    /// The ground that is walked and drawn: the land, level under the buildings.
    pub fn level(&self) -> &[f32] {
        if self.pads.is_empty() { &self.heights } else { &self.shown }
    }

    pub fn pads(&self) -> &[Pad] {
        &self.pads
    }

    /// Levels the ground under these buildings, and only under these.
    pub fn set_pads(&mut self, boxes: impl Iterator<Item = (Vec2, Vec2)>) {
        let old = std::mem::take(&mut self.pads);
        self.pads.extend(boxes.map(|(lo, hi)| Pad { lo, hi, y: LEVEL }));
        self.bed();
        let changed = old.iter().filter(|p| !self.pads.contains(p)).chain(self.pads.iter().filter(|p| !old.contains(p)));
        let area = changed.filter_map(|p| self.under(p)).reduce(Area::join);
        if let Some(area) = area {
            self.show(area);
        }
    }

    /// Meters of level ground around a building: the triangles that touch it have to be level whole.
    fn apron(&self) -> f32 {
        APRON.max(self.size.step())
    }

    /// Nodes that a building may move.
    fn under(&self, p: &Pad) -> Option<Area> {
        let reach = self.apron() + BLEND;
        self.within(p.lo - reach, p.hi + reach)
    }

    /// Height of each building: the average of the land under it, shared by those that stand next to each other.
    fn bed(&mut self) {
        let n = self.pads.len();
        let apron = self.apron();
        let mut row: Vec<usize> = (0..n).collect();
        for i in 0..n {
            for j in 0..i {
                let (a, b) = (self.pads[i], self.pads[j]);
                if (a.lo - apron * 2.0).cmplt(b.hi).all() && (a.hi + apron * 2.0).cmpgt(b.lo).all() && row[i] != row[j] {
                    let (keep, gone) = (row[j], row[i]);
                    row.iter_mut().filter(|r| **r == gone).for_each(|r| *r = keep);
                }
            }
        }
        let nodes = self.size.nodes();
        let mut sums = vec![(0.0f32, 0usize); n];
        for (p, r) in self.pads.iter().zip(&row) {
            for i in self.within(p.lo, p.hi).into_iter().flat_map(|a| a.rows(nodes)).flatten() {
                sums[*r] = (sums[*r].0 + self.heights[i], sums[*r].1 + 1);
            }
        }
        for (p, r) in self.pads.iter_mut().zip(&row) {
            p.y = if sums[*r].1 > 0 { (sums[*r].0 / sums[*r].1 as f32).max(DRY) } else { LEVEL };
        }
    }

    /// Writes `shown` again.
    fn flatten(&mut self) {
        self.shown.clear();
        if self.pads.is_empty() {
            return;
        }
        self.shown.extend_from_slice(&self.heights);
        let (nodes, apron) = (self.size.nodes(), self.apron());
        // First where they meet the land, and then what is level, which nobody else may move
        for level in [false, true] {
            for p in &self.pads {
                for i in self.under(p).into_iter().flat_map(|a| a.rows(nodes)).flatten() {
                    let q = self.spot(i);
                    let out = (p.lo - q).max(q - p.hi).max(Vec2::ZERO);
                    let on = out.max_element() <= apron + 1e-3;
                    if on && level {
                        self.shown[i] = p.y;
                    } else if !on && !level {
                        self.shown[i] += (p.y - self.shown[i]) * smooth(apron + BLEND, apron, out.length());
                    }
                }
            }
        }
    }

    /// The land of `area` has changed.
    fn touch(&mut self, mut area: Area) {
        if !self.pads.is_empty() {
            let old = self.pads.clone();
            self.bed();
            // A building that goes up or down takes along all the ground around it.
            for a in old.iter().zip(&self.pads).filter(|(a, b)| a != b).filter_map(|(_, p)| self.under(p)) {
                area = area.join(a);
            }
        }
        self.show(area);
    }

    /// Publishes the heights of `area` and marks the tiles that show it, with their neighbors, which
    /// share the normals of the border.
    fn show(&mut self, area: Area) {
        self.flatten();
        self.publish(area);
        let tiles = self.size.tiles();
        for tz in 0..tiles {
            for tx in 0..tiles {
                let hit = |t: usize, a: usize, b: usize| b + 1 >= t * QUADS && a <= (t + 1) * QUADS + 1;
                if hit(tx, area.x0, area.x1) && hit(tz, area.z0, area.z1) {
                    self.stale |= 1 << (tz * tiles + tx);
                }
            }
        }
    }

    fn publish(&self, area: Area) {
        let r = relief();
        let nodes = self.size.nodes();
        let level = self.level();
        for i in area.rows(nodes).flatten() {
            r.heights[i].store(level[i].to_bits(), Relaxed);
        }
        r.nodes.store(nodes as u32, Relaxed);
        r.step.store(self.size.step().to_bits(), Relaxed);
        let (lo, hi) = level.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)));
        r.top.store((hi + 0.01).to_bits(), Relaxed);
        r.wet.store(lo < 0.0, Relaxed);
    }

    /// Makes this the ground of the game again.
    pub fn publish_all(&self) {
        self.publish(self.whole());
    }

    /// Corner of the mesh at node `x`, `z`. Textures are kept node by node: here each one spreads over its
    /// neighbors, which turns the steps of a border into a line, and the shader does the rest.
    fn vertex(&self, x: usize, z: usize, at: Vec3, normal: Vec3, season: Season, snow: f32) -> Vertex {
        const SPREAD: [f32; 3] = [1.0, 2.0, 1.0];
        let nodes = self.size.nodes();
        let paint = |x: usize, z: usize| self.paint[z.min(nodes - 1) * nodes + x.min(nodes - 1)];
        let own = paint(x, z);
        if own == Ground::Lava {
            return Vertex::pack_full(at.to_array(), normal.to_array(), color(own, season, snow, at, normal), 0, own.material());
        }
        let mut much = [0.0f32; Ground::ALL.len()];
        for (dz, a) in SPREAD.iter().enumerate() {
            for (dx, b) in SPREAD.iter().enumerate() {
                much[paint((x + dx).saturating_sub(1), (z + dz).saturating_sub(1)) as usize] += a * b;
            }
        }
        // Lava shines by itself and does not mix.
        much[Ground::Lava as usize] = 0.0;
        let total: f32 = much.iter().sum();
        let (mut tint, mut slots) = ([0.0; 3], [0.0f32; GROUND_MATERIALS.len()]);
        for (g, share) in Ground::ALL.into_iter().zip(much.map(|m| m / total)).filter(|(_, s)| *s > 0.0) {
            let c = color(g, season, snow, at, normal);
            tint = [0, 1, 2].map(|k| tint[k] + c[k] * share);
            slots[GROUND_MATERIALS.iter().position(|&m| m == g.material()).unwrap_or(0)] += share;
        }
        // Dedicated engine surface shaders (`MAT_SNOW`, `MAT_ICE`, and POM `MAT_SAND`/`MAT_ASPHALT`).
        if matches!(own, Ground::Snow | Ground::Ice) {
            return Vertex::pack_full(at.to_array(), normal.to_array(), tint, 0, own.material());
        }
        #[cfg(feature = "local-water-optics")]
        if matches!(own, Ground::Sand | Ground::RedSand | Ground::Asphalt) && much[own as usize] / total > 0.85 {
            return Vertex::pack_full(at.to_array(), normal.to_array(), tint, 0, own.material());
        }
        let first = (0..slots.len()).fold(0, |a, b| if slots[b] > slots[a] { b } else { a });
        let second = (0..slots.len()).filter(|&k| k != first).fold(None, |a: Option<usize>, b| if a.is_none_or(|a| slots[b] > slots[a]) { Some(b) } else { a }).unwrap_or(first);
        let share = slots[second] / (slots[first] + slots[second]);
        Vertex::ground(at.to_array(), normal.to_array(), tint, GROUND_MATERIALS[first], GROUND_MATERIALS[second], share)
    }

    /// Mesh of tile `k`. `draft` skips the simpler levels, which take most of the time.
    pub fn mesh(&self, k: usize, season: Season, snow: f32, draft: bool) -> OptimizedMesh {
        let (tiles, nodes, step) = (self.size.tiles(), self.size.nodes(), self.size.step());
        let (ox, oz) = (k % tiles * QUADS, k / tiles * QUADS);
        let level = self.level();
        let h = |x: usize, z: usize| level[z.min(nodes - 1) * nodes + x.min(nodes - 1)];
        let mut vertices = Vec::with_capacity((QUADS + 1) * (QUADS + 1));
        for z in oz..=oz + QUADS {
            for x in ox..=ox + QUADS {
                let i = z * nodes + x;
                let (p, y) = (self.spot(i), level[i]);
                let normal = Vec3::new(h(x.saturating_sub(1), z) - h(x + 1, z), 2.0 * step, h(x, z.saturating_sub(1)) - h(x, z + 1)).normalize();
                vertices.push(self.vertex(x, z, Vec3::new(p.x, y, p.y), normal, season, snow));
            }
        }
        let mut indices = Vec::with_capacity(QUADS * QUADS * 6);
        let (stride, q) = ((QUADS + 1) as u16, CHUNK_QUADS as u16);
        for chunk in 0..(CHUNKS * CHUNKS) as u16 {
            let (cx, cz) = (chunk % CHUNKS as u16 * q, chunk / CHUNKS as u16 * q);
            for k in 0..q * q {
                let i00 = (cz + k / q) * stride + cx + k % q;
                let (i10, i01, i11) = (i00 + 1, i00 + stride, i00 + stride + 1);
                indices.extend_from_slice(&[i00, i01, i11, i00, i11, i10]);
            }
        }
        if !draft {
            return optimize(MeshData { vertices, indices }, traits());
        }
        let per_chunk = CHUNK_QUADS * CHUNK_QUADS * 6;
        let chunks = (0..CHUNKS * CHUNKS).map(|c| {
            let range = c * per_chunk..(c + 1) * per_chunk;
            let (min, max) = indices[range.clone()].iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &i| {
                let p = Vec3::from(vertices[i as usize].position);
                (lo.min(p), hi.max(p))
            });
            Chunk { lods: vec![Lod { range: range.start as u32..range.end as u32, error: 0.0 }], min, max }
        });
        let chunks = chunks.collect();
        let full = Lod { range: 0..indices.len() as u32, error: 0.0 };
        OptimizedMesh { traits: traits(), vertices, indices, lods: vec![full.clone()], shadow: full, chunks }
    }
}

fn traits() -> MeshTraits {
    MeshTraits { kind: MeshKind::Terrain, casts_shadow: false, ..Default::default() }
}

/// Holds the place of a tile in the list of meshes until a map needs it.
pub fn empty() -> MeshData {
    let vertices = [[0.0, -50.0, 0.0], [0.0, -50.0, 0.1], [0.1, -50.0, 0.0]].map(|p| Vertex::pack_full(p, [0.0, 1.0, 0.0], [0.5; 3], 0, MAT_TERRAIN)).to_vec();
    MeshData { vertices, indices: vec![0, 1, 2] }
}

pub fn placeholder() -> OptimizedMesh {
    optimize(empty(), MeshTraits { kind: MeshKind::Full, casts_shadow: false, ..Default::default() })
}

/// Height of a new map at `p`. The middle, where the player starts, is dry and almost level.
fn relief_of(shape: Shape, seed: u32, p: Vec2, arena: f32) -> f32 {
    let at = |scale: f32, k: f32| Vec3::new(p.x * scale + seed as f32 * 7.31 + k, k * 3.7, p.y * scale - seed as f32 * 4.17);
    let noise = |scale: f32, k: f32| fbm3(at(scale, k), 4);
    let r = p.length();
    let away = smooth(12.0, 40.0, r);
    let soft = |amount: f32| LEVEL + (noise(0.022, 1.0) - 0.32).max(0.0) * amount * away;
    // Carves down to `bed` where `d` is small.
    let carve = |h: f32, d: f32, width: f32, bed: f32| {
        let k = smooth(width * 1.9, width * 0.7, d);
        h + (bed - h) * k
    };
    let bend = |s: f32| (s * 0.021 + seed as f32).sin() * 13.0 + (s * 0.047 + seed as f32 * 2.0).sin() * 5.0;
    match shape {
        Shape::Flat => LEVEL,
        Shape::Hills => soft(30.0),
        Shape::Mountains => {
            let ridge = 1.0 - (noise(0.011, 5.0) * 2.0 - 1.0).abs();
            soft(9.0) + ridge.powi(3) * (28.0 + arena * 0.08) * smooth(arena * 0.30, arena * 0.85, r)
        }
        Shape::Dunes => {
            let wave = (p.x * 0.085 + p.y * 0.035 + noise(0.02, 3.0) * 7.0).sin() * 0.5 + 0.5;
            LEVEL + (wave * wave * 4.2 + noise(0.03, 8.0) * 2.0) * away
        }
        Shape::Valley => {
            let side = smooth(arena * 0.35, arena, (p.x - bend(p.y) * 0.5).abs());
            let h = soft(7.0) + side * (12.0 + 26.0 * noise(0.016, 6.0));
            carve(h, (p.x - 30.0 - bend(p.y)).abs(), 7.0, -2.6)
        }
        Shape::Lakes => {
            let hole = smooth(0.40, 0.31, noise(0.017, 9.0)) * smooth(16.0, 34.0, r);
            soft(12.0) * (1.0 - hole) - 3.4 * hole
        }
        Shape::Island => {
            let shore = arena * 0.74 + (noise(0.02, 11.0) - 0.5) * arena * 0.36;
            soft(16.0) + (-7.5 - soft(16.0)) * smooth(shore - 9.0, shore + 16.0, r)
        }
        Shape::Canyon => {
            let d = (p.x - bend(p.y)).abs() + (noise(0.04, 13.0) - 0.5) * 12.0;
            soft(4.0) + 17.0 * smooth(26.0, 34.0, d) + 7.0 * smooth(52.0, 58.0, d)
        }
    }
}

impl Ground {
    pub fn material(self) -> u8 {
        match self {
            Self::Rock | Self::Gravel | Self::GigerBone | Self::CorrodedCrust | Self::BiolumBasalt => MAT_ROCK,
            Self::Snow => MAT_SNOW,
            Self::Ice => MAT_ICE,
            Self::PaleTissue => MAT_PLAIN,
            Self::Concrete => MAT_CONCRETE,
            #[cfg(feature = "local-water-optics")]
            Self::Asphalt => MAT_ASPHALT,
            #[cfg(not(feature = "local-water-optics"))]
            Self::Asphalt => MAT_CONCRETE,
            #[cfg(feature = "local-water-optics")]
            Self::Sand | Self::RedSand => MAT_SAND,
            Self::Lava => MAT_GLOW,
            Self::Alien
            | Self::EmeraldMembrane
            | Self::CarapaceWave
            | Self::BiomechTendon
            | Self::BronzeRibs
            | Self::ReptileFlesh
            | Self::CrimsonViscera => MAT_RESIN,
            _ => MAT_TERRAIN,
        }
    }

    /// Changes with the seasons, and shows rock where it is steep.
    fn natural(self) -> bool {
        !matches!(
            self,
            Self::Concrete
                | Self::Asphalt
                | Self::Lava
                | Self::Ice
                | Self::Alien
                | Self::EmeraldMembrane
                | Self::GigerBone
                | Self::CarapaceWave
                | Self::BiomechTendon
                | Self::BiolumBasalt
                | Self::CorrodedCrust
                | Self::BronzeRibs
                | Self::ReptileFlesh
                | Self::CrimsonViscera
                | Self::PaleTissue
        )
    }

    pub fn grows(self) -> bool {
        matches!(self, Self::Grass | Self::DryGrass | Self::Forest)
    }

    /// The two colors that alternate.
    pub fn tones(self) -> [Rgb; 2] {
        match self {
            Self::Grass => [srgb(0.33, 0.42, 0.19), srgb(0.45, 0.47, 0.26)],
            Self::DryGrass => [srgb(0.55, 0.50, 0.31), srgb(0.46, 0.43, 0.25)],
            Self::Forest => [srgb(0.28, 0.30, 0.16), srgb(0.36, 0.29, 0.20)],
            Self::Dirt => [srgb(0.50, 0.42, 0.32), srgb(0.40, 0.33, 0.25)],
            Self::Mud => [srgb(0.31, 0.25, 0.19), srgb(0.24, 0.20, 0.16)],
            Self::Sand => [srgb(0.80, 0.72, 0.54), srgb(0.71, 0.62, 0.45)],
            Self::RedSand => [srgb(0.68, 0.40, 0.25), srgb(0.56, 0.31, 0.20)],
            Self::Gravel => [srgb(0.52, 0.51, 0.49), srgb(0.41, 0.40, 0.38)],
            Self::Rock => [srgb(0.42, 0.40, 0.37), srgb(0.32, 0.31, 0.30)],
            Self::Snow => [srgb(0.86, 0.89, 0.93), srgb(0.74, 0.81, 0.89)],
            Self::Ice => [srgb(0.52, 0.70, 0.80), srgb(0.32, 0.50, 0.62)],
            Self::Concrete => [srgb(0.56, 0.56, 0.54), srgb(0.48, 0.48, 0.47)],
            Self::Asphalt => [srgb(0.22, 0.22, 0.23), srgb(0.27, 0.27, 0.27)],
            Self::Ash => [srgb(0.21, 0.20, 0.20), srgb(0.31, 0.30, 0.29)],
            Self::Lava => [srgb(1.0, 0.42, 0.06), srgb(0.24, 0.05, 0.02)],
            Self::Alien => [srgb(0.30, 0.24, 0.36), srgb(0.20, 0.30, 0.30)],
            Self::EmeraldMembrane => [srgb(0.06, 0.34, 0.14), srgb(0.18, 0.58, 0.26)],
            Self::GigerBone => [srgb(0.36, 0.33, 0.27), srgb(0.58, 0.54, 0.45)],
            Self::CarapaceWave => [srgb(0.12, 0.16, 0.22), srgb(0.36, 0.34, 0.28)],
            Self::BiomechTendon => [srgb(0.16, 0.13, 0.12), srgb(0.36, 0.30, 0.26)],
            Self::BiolumBasalt => [srgb(0.14, 0.14, 0.19), srgb(0.18, 0.68, 0.82)],
            Self::CorrodedCrust => [srgb(0.14, 0.15, 0.16), srgb(0.48, 0.32, 0.20)],
            Self::BronzeRibs => [srgb(0.16, 0.15, 0.10), srgb(0.46, 0.42, 0.24)],
            Self::ReptileFlesh => [srgb(0.14, 0.34, 0.32), srgb(0.42, 0.62, 0.60)],
            Self::CrimsonViscera => [srgb(0.28, 0.06, 0.06), srgb(0.58, 0.46, 0.48)],
            Self::PaleTissue => [srgb(0.46, 0.46, 0.42), srgb(0.70, 0.70, 0.66)],
        }
    }
}

fn color(ground: Ground, season: Season, snow_cover: f32, p: Vec3, n: Vec3) -> Rgb {
    let flat = Vec3::new(p.x, 0.0, p.z);
    let n1 = fbm3(flat * 0.11 + Vec3::splat(5.0), 4);
    let n2 = fbm3(flat * 0.6, 3);
    let [a, b] = ground.tones();
    let mut c = lerp_rgb(a, b, smooth(0.38, 0.62, n1));
    if ground == Ground::Lava {
        return lerp_rgb(b, a, smooth(0.40, 0.56, n2));
    }
    if (ground as usize) >= crate::game::custom::LIBRARY_GROUND_START {
        // Multi-scale ridged organic/biomechanical veining for library paint brushes
        let ridge = 1.0 - (fbm3(flat * 0.42 + Vec3::new(n1 * 2.4, 0.0, n2 * 2.4), 3) * 2.0 - 1.0).abs();
        let vein = smooth(0.55, 0.90, ridge);
        let base = lerp_rgb(a, b, smooth(0.30, 0.72, n1 * 0.55 + n2 * 0.45));
        let styled = if ground == Ground::BiolumBasalt {
            let glow = lerp_rgb(b, srgb(0.68, 0.24, 0.92), smooth(0.35, 0.65, n1));
            lerp_rgb(a, glow, vein * 0.85)
        } else if ground == Ground::CarapaceWave || ground == Ground::BronzeRibs {
            let wave = ((p.x * 1.1 + p.z * 0.7 + n1 * 5.0).sin() * 0.5 + 0.5).powf(2.0);
            lerp_rgb(base, b, wave * 0.55 + vein * 0.35)
        } else {
            lerp_rgb(base, b, vein * 0.48)
        };
        return mul_rgb(styled, 0.78 + 0.44 * n2);
    }
    if ground.natural() {
        if ground.grows() {
            c = match season {
                Season::Spring => lerp_rgb(c, srgb(0.36, 0.52, 0.18), 0.45),
                Season::Summer => c,
                Season::Autumn => lerp_rgb(c, srgb(0.50, 0.37, 0.17), 0.30 + 0.40 * smooth(0.42, 0.60, n2)),
                Season::Winter => lerp_rgb(c, srgb(0.44, 0.40, 0.33), 0.5),
            };
        }
        let [rock, _] = Ground::Rock.tones();
        c = lerp_rgb(c, rock, smooth(0.86, 0.72, n.y) * 0.9);
        if snow_cover > 0.0 {
            let [snow, blue] = Ground::Snow.tones();
            // The less there is, the more it keeps to patches.
            let bare = 0.45 * (1.0 - snow_cover);
            let cover = smooth(0.68, 0.86, n.y) * smooth(0.20 + bare, 0.40 + bare, n2 + 0.10) * (snow_cover * 3.0).min(1.0) * smooth(-0.1, 0.5, p.y);
            c = lerp_rgb(c, lerp_rgb(snow, blue, smooth(0.45, 0.68, n1) * 0.6), cover * 0.94);
        }
    }
    // Damp shore, then pale sand under the water.
    let [sand, wet] = Ground::Sand.tones();
    if ground.natural() {
        c = lerp_rgb(c, lerp_rgb(wet, sand, smooth(0.0, 0.5, p.y)), smooth(0.75, 0.25, p.y + (n2 - 0.5) * 0.5) * 0.75);
    }
    c = lerp_rgb(c, sand, smooth(-0.2, -1.2, p.y) * 0.5);
    mul_rgb(c, 0.80 + 0.40 * n2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::custom::{Ground, Shape, Size};

    #[test]
    fn heights_match_the_mesh() {
        for size in [Size::Small, Size::Large] {
            let land = Land::new(size, Shape::Mountains, Ground::Grass, 3);
            land.publish_all();
            let mesh = land.mesh(0, Season::Summer, 0.0, true);
            assert_eq!(mesh.chunks.len(), CHUNKS * CHUNKS);
            for t in mesh.indices.chunks_exact(3).step_by(37) {
                let c = t.iter().map(|&i| Vec3::from(mesh.vertices[i as usize].position)).sum::<Vec3>() / 3.0;
                assert!((height(c.x, c.z) - c.y).abs() < 1e-2, "{c} {}", height(c.x, c.z));
            }
        }
    }

    /// The border of a diagonal road goes little by little, and only along the border.
    #[test]
    fn textures_mix_only_where_they_meet() {
        let mut land = Land::new(Size::Small, Shape::Flat, Ground::Grass, 3);
        let whole = land.whole();
        land.alter(whole, |p, h, g| (h, if (p.x - p.y).abs() < 6.0 { Ground::Concrete } else { g }));
        let mesh = land.mesh(0, Season::Summer, 0.0, true);
        let mut mixed = 0;
        for v in &mesh.vertices {
            assert!((MAT_GROUND..MAT_GROUND + 25).contains(&v.color[3]) && (-127..=0).contains(&v.normal[3]));
            let off = ((v.position[0] - v.position[2]).abs() - 6.0).abs();
            if v.normal[3] != 0 {
                mixed += 1;
                assert!(off < 5.0, "{off}");
            }
        }
        assert!(mixed > 300);
    }

    #[test]
    fn snow_ice_and_pom_grounds_bind_dedicated_materials() {
        assert_eq!(Ground::Snow.material(), MAT_SNOW);
        assert_eq!(Ground::Ice.material(), MAT_ICE);
        let snow_land = Land::new(Size::Small, Shape::Flat, Ground::Snow, 1);
        let snow_mesh = snow_land.mesh(0, Season::Winter, 0.0, true);
        assert!(snow_mesh.vertices.iter().all(|v| v.color[3] == MAT_SNOW));
        let ice_land = Land::new(Size::Small, Shape::Flat, Ground::Ice, 1);
        let ice_mesh = ice_land.mesh(0, Season::Winter, 0.0, true);
        assert!(ice_mesh.vertices.iter().all(|v| v.color[3] == MAT_ICE));
        #[cfg(feature = "local-water-optics")]
        {
            assert_eq!(Ground::Sand.material(), MAT_SAND);
            assert_eq!(Ground::Asphalt.material(), MAT_ASPHALT);
            let sand_land = Land::new(Size::Small, Shape::Flat, Ground::Sand, 1);
            let sand_mesh = sand_land.mesh(0, Season::Summer, 0.0, true);
            assert!(sand_mesh.vertices.iter().all(|v| v.color[3] == MAT_SAND));
        }
    }

    #[test]
    fn every_shape_starts_dry_and_within_limits() {
        for shape in Shape::ALL {
            for seed in 0..6 {
                let land = Land::new(Size::Medium, shape, Ground::Sand, seed);
                land.publish_all();
                assert!(land.heights.iter().all(|h| (DEEPEST..=HIGHEST).contains(h) && *h <= ceiling()));
                assert!(standable(Vec2::ZERO, None), "{shape:?} {seed}");
                let watery = matches!(shape, Shape::Valley | Shape::Lakes | Shape::Island);
                assert!(wet() || !watery, "{shape:?} {seed} has no water");
            }
        }
    }

    /// It is level under a building and around it, meets the land without a step, and is not in what is saved.
    #[test]
    fn the_ground_is_level_under_a_building_and_the_land_stays_as_it_was() {
        for size in [Size::Medium, Size::Large] {
            let mut land = Land::new(size, Shape::Hills, Ground::Grass, 5);
            land.publish_all();
            let (raw, was) = (land.heights.clone(), |p: Vec2| height(p.x, p.y));
            let (lo, hi) = (Vec2::new(41.0, 48.0), Vec2::new(55.0, 58.0));
            let before = was(Vec2::new(60.0, 53.0));
            // The last two stand together, and share their height
            let boxes = [(lo, hi), (Vec2::new(-60.0, 50.0), Vec2::new(-50.0, 60.0)), (Vec2::new(-49.0, 50.0), Vec2::new(-39.0, 60.0))];
            land.set_pads(boxes.into_iter());
            assert!(land.pads()[1].y == land.pads()[2].y && land.pads()[0].y != land.pads()[1].y);
            for (p, (lo, hi)) in land.pads().iter().zip(boxes) {
                for k in 0..400 {
                    let q = (lo - 0.4).lerp(hi + 0.4, 0.0) + (hi - lo + 0.8) * Vec2::new((k % 20) as f32, (k / 20) as f32) / 19.0;
                    assert!((height(q.x, q.y) - p.y).abs() < 1e-3, "{size:?} {q}");
                }
            }
            assert!(land.heights == raw);
            // Sculpting around it takes it along
            let y = land.pads()[0].y;
            let area = land.around((lo + hi) * 0.5, 14.0).unwrap();
            land.alter(area, |_, h, g| (h + 2.0, g));
            assert!((land.pads()[0].y - y - 2.0).abs() < 1e-3 && (height(48.0, 53.0) - y - 2.0).abs() < 1e-3);
            land.alter(area, |_, h, g| (h - 2.0, g));
            land.set_pads(std::iter::empty());
            assert!(land.heights.iter().zip(&raw).all(|(a, b)| (a - b).abs() < 1e-4) && (was(Vec2::new(60.0, 53.0)) - before).abs() < 1e-3);
        }
    }

    #[test]
    fn a_patch_puts_the_ground_back() {
        let mut land = Land::new(Size::Medium, Shape::Hills, Ground::Grass, 1);
        land.publish_all();
        let before = land.clone();
        land.stale = 0;
        let area = land.around(Vec2::new(-90.0, -90.0), 12.0).unwrap();
        let old = land.cut(area);
        land.alter(area, |_, _, _| (-4.0, Ground::Mud));
        assert_eq!(land.stale, 1, "only the first tile changed");
        let plan = crate::game::custom::Plan::default();
        assert!(height(-90.0, -90.0) < -1.0 && !standable(Vec2::splat(-90.0), Some(&plan)));
        assert!(standable(footing(Vec2::splat(-90.0), &plan), Some(&plan)));
        land.paste(&old);
        assert!(land.heights == before.heights && land.paint == before.paint);
        assert!(land.around(Vec2::splat(900.0), 5.0).is_none());
    }
}
