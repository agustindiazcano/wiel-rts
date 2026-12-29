//! Craters: explosions sink the ground for real. Around each one, tiles of a finer mesh taken from a reserved pool cover
//! the ground, whose own vertices go out of sight below them; the game never waits for the list of meshes to be sent again.
//!
//! What was dug is one field of heights per tile (`relief.rs`), made again from the list of craters when that changes.

use std::sync::OnceLock;

use glam::{Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::{CHUNKS, CHUNK_QUADS};
use wiel_engine::mesh::{Chunk, Lod, MeshKind, MeshTraits, OptimizedMesh};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::*;

use super::relief::{self, MOST_SIDE, NODES, QUADS, SLOTS};
use crate::game::ids::{MapId, MeshId};

/// Grounds that can be dug: the map and its mesh. The others are streets, decks and floors, have water at a fixed height,
/// are drawn by tiles of their own or have a battle written for the ground as it is.
pub const MAPS: [(MapId, MeshId); 3] = [(MapId::SnowTown, MeshId::TerrainSnowTown), (MapId::EarthOutpost, MeshId::Terrain), (MapId::Antarctica, MeshId::TerrainIce)];
pub const SNOW_TOWN: usize = 0;
const EARTH: usize = 1;
/// Craters at once: then the oldest one fills up.
pub const MOST: usize = 40;
/// Meters that the ground sinks at most, and those that the rim of a crater rises.
pub const DEEPEST: f32 = 1.7;
pub const RIM: f32 = 0.34;
const WIDEST: f32 = 4.2;
/// How far a crater reaches, in radii, with the earth that it threw around.
const REACH: f32 = 1.95;
/// Vertices per side of the ground as it is loaded.
const COARSE: usize = CHUNKS * CHUNK_QUADS;
const STRIDE: usize = COARSE + 1;
/// Meters that the coarse ground goes down under the tiles.
const SUNK: f32 = 8.0;

/// How much of a crater the ground lets in, from 0 (streets, ice) to 1.
pub fn looseness(map: usize, x: f32, z: f32) -> f32 {
    match map {
        SNOW_TOWN => smooth(0.75, 1.75, super::snowtown::street_gap(x, z)) * smooth(1.03, 1.12, super::snowtown::lake(x, z)),
        EARTH => 1.0,
        _ => smooth(1.32, 1.5, super::antarctica::lake(x, z)),
    }
}

/// The ground as it was loaded, by rows, and where each vertex is in its mesh.
struct Base {
    step: f32,
    vertices: Vec<Vertex>,
    slots: Vec<u16>,
    boxes: Vec<(Vec3, Vec3)>,
}

static BASES: [OnceLock<Base>; MAPS.len()] = [const { OnceLock::new() }; MAPS.len()];

impl Base {
    fn of(mesh: &OptimizedMesh) -> Self {
        let far = mesh.vertices.iter().map(|v| v.position[0]).fold(0.0, f32::max);
        let step = far * 2.0 / COARSE as f32;
        let mut base = Self {
            step,
            vertices: vec![blank(); STRIDE * STRIDE],
            slots: vec![0; STRIDE * STRIDE],
            boxes: mesh.chunks.iter().map(|c| (c.min, c.max)).collect(),
        };
        for (slot, v) in mesh.vertices.iter().enumerate() {
            let node = |c: f32| ((c + far) / step).round() as usize;
            let i = node(v.position[2]) * STRIDE + node(v.position[0]);
            (base.vertices[i], base.slots[i]) = (*v, slot as u16);
        }
        base
    }

    /// Coarse quads per side of a tile: tiles measure between 5 and 8 meters.
    fn span(&self) -> usize {
        if self.step > 1.2 { 4 } else { 8 }
    }

    fn side(&self) -> usize {
        COARSE / self.span()
    }

    fn tile(&self) -> f32 {
        self.step * self.span() as f32
    }
}

fn blank() -> Vertex {
    Vertex { position: [0.0; 3], normal: [0; 4], color: [0; 4] }
}

/// Keeps what is needed of a ground that was just made, so that nobody makes it again. `id` is its place in the list.
pub(super) fn learn(id: usize, mesh: &OptimizedMesh) {
    if let Some(k) = MAPS.iter().position(|m| m.1 as usize == id) {
        BASES[k].get_or_init(|| Base::of(mesh));
    }
}

fn base(map: usize) -> &'static Base {
    BASES[map].get_or_init(|| Base::of(&super::ready(MAPS[map].1 as usize)))
}

/// Tiles of the pool, out of sight until something is dug.
pub(super) fn pool() -> OptimizedMesh {
    let hidden = Vec3::new(0.0, -9000.0, 0.0);
    let vertices = vec![Vertex::pack_full(hidden.to_array(), [0.0, 1.0, 0.0], [0.5; 3], 0, MAT_TERRAIN); SLOTS * NODES * NODES];
    let mut indices = Vec::with_capacity(SLOTS * QUADS * QUADS * 6);
    let mut chunks = Vec::with_capacity(SLOTS);
    for slot in 0..SLOTS {
        let start = indices.len() as u32;
        for k in 0..QUADS * QUADS {
            let i00 = slot * NODES * NODES + k / QUADS * NODES + k % QUADS;
            indices.extend([i00, i00 + NODES, i00 + NODES + 1, i00, i00 + NODES + 1, i00 + 1].map(|i| i as u16));
        }
        chunks.push(Chunk { lods: vec![Lod { range: start..indices.len() as u32, error: 0.0 }], min: hidden, max: hidden });
    }
    let full = Lod { range: 0..indices.len() as u32, error: 0.0 };
    let traits = MeshTraits { kind: MeshKind::Terrain, casts_shadow: false, ..Default::default() };
    OptimizedMesh { traits, vertices, indices, lods: vec![full.clone()], shadow: full, chunks }
}

#[derive(Copy, Clone, Debug)]
pub struct Crater {
    pub at: Vec2,
    pub radius: f32,
    pub depth: f32,
    turn: f32,
}

impl Crater {
    /// Size of what a blast of `power` digs: 1 is a charge that kills at 6 meters.
    fn of(at: Vec2, power: f32) -> Self {
        let radius = (1.75 * power.max(0.0).sqrt()).clamp(0.7, 3.6);
        Self { at, radius, depth: (0.40 * radius).min(DEEPEST), turn: at.x * 1.7 + at.y * 2.3 }
    }

    /// Height at `p` against the untouched ground, and distance to the middle in radii.
    fn form(&self, p: Vec2) -> Option<(f32, f32)> {
        let d = p - self.at;
        let far = d.length();
        if far >= self.radius * REACH {
            return None;
        }
        let a = d.y.atan2(d.x);
        let q = far / (self.radius * (1.0 + 0.06 * (3.0 * a + self.turn).sin() + 0.035 * (5.0 * a + 2.1 * self.turn).sin()));
        let rim = (0.2 * self.depth).min(RIM);
        Some((if q < 1.0 { rim * q.powi(4) - self.depth * (1.0 - q.powf(2.2)) } else { rim * (1.0 - smooth(1.0, 1.7, q)) }, q))
    }

    fn reach(&self) -> f32 {
        self.radius * REACH
    }

    fn touches(&self, lo: Vec2, hi: Vec2) -> bool {
        self.at.distance_squared(self.at.clamp(lo, hi)) < self.reach() * self.reach()
    }
}

/// What the renderer has, which only changes in `send`.
struct Sent {
    map: Option<usize>,
    sunk: Vec<bool>,
    used: [bool; SLOTS],
}

/// The craters of the battle.
pub struct Ground {
    map: Option<usize>,
    craters: Vec<Crater>,
    /// Slot of each tile.
    tiles: Vec<Option<u8>>,
    /// Tile of each slot.
    owner: [Option<u16>; SLOTS],
    stale: [bool; SLOTS],
    /// Vertices of the coarse ground that are out of sight.
    sunk: Vec<bool>,
    sent: Sent,
    changed: bool,
    /// Houses and other things with foundations, which keep the ground under them: lowest and highest corner.
    pub blocks: Vec<(Vec2, Vec2)>,
    /// Low things that somebody kneels behind. No earth piles up around them: whoever is there would stand higher than the
    /// cover, and it would no longer be one.
    pub covers: Vec<(Vec2, Vec2)>,
    vertices: Vec<Vertex>,
}

impl Default for Ground {
    fn default() -> Self {
        Self {
            map: None,
            craters: Vec::with_capacity(MOST + 1),
            tiles: vec![None; MOST_SIDE * MOST_SIDE],
            owner: [None; SLOTS],
            stale: [false; SLOTS],
            sunk: vec![false; STRIDE * STRIDE],
            sent: Sent { map: None, sunk: vec![false; STRIDE * STRIDE], used: [false; SLOTS] },
            changed: false,
            blocks: Vec::with_capacity(64),
            covers: Vec::with_capacity(64),
            vertices: Vec::with_capacity(NODES * NODES),
        }
    }
}

impl Ground {
    /// The ground of `map` as it was made, without craters.
    pub fn open(&mut self, map: MapId) {
        self.map = MAPS.iter().position(|m| m.0 == map);
        self.craters.clear();
        self.tiles.fill(None);
        self.owner = [None; SLOTS];
        self.stale = [false; SLOTS];
        self.sunk.fill(false);
        self.changed = true;
        self.blocks.clear();
        self.covers.clear();
        relief::open(self.map.map(|k| (k, base(k).side(), base(k).tile())));
    }

    pub fn craters(&self) -> &[Crater] {
        &self.craters
    }

    pub fn tiles_used(&self) -> usize {
        self.owner.iter().flatten().count()
    }

    fn hardness(&self, p: Vec2) -> f32 {
        // The walls carry their weight a bit further than their edge, more than a quad of a tile
        self.blocks.iter().fold(1.0, |k, &(lo, hi)| k * smooth(0.75, 1.75, p.distance(p.clamp(lo, hi))))
    }

    /// How much of a crater there may be at `p`.
    fn room(&self, map: usize, p: Vec2) -> f32 {
        let k = looseness(map, p.x, p.y);
        if k > 0.0 { k * self.hardness(p) } else { 0.0 }
    }

    /// Meters that the ground changes at `p`, and the distance to the closest middle, in radii.
    fn form(&self, map: usize, p: Vec2) -> (f32, f32) {
        let (mut most, mut sum, mut rim, mut near) = (0.0f32, 0.0, 0.0f32, REACH);
        for (h, q) in self.craters.iter().filter_map(|c| c.form(p)) {
            most = most.max(-h);
            sum += (-h).max(0.0);
            rim = rim.max(h);
            near = near.min(q);
        }
        if near >= REACH {
            return (0.0, REACH);
        }
        let down = (most + 0.4 * (sum - most)).min(DEEPEST);
        if rim > 0.0 {
            rim *= self.covers.iter().fold(1.0, |k, &(lo, hi)| k * smooth(0.75, 1.75, p.distance(p.clamp(lo, hi))));
        }
        // The next blast takes away the rim of the one before
        ((rim * (1.0 - smooth(0.0, 0.3, down)) - down) * self.room(map, p), near)
    }

    /// An explosion of `power` at `p`. Returns the middle and the reach of the ground that moved.
    pub fn dig(&mut self, p: Vec2, power: f32) -> Option<(Vec2, f32)> {
        let map = self.map?;
        let new = Crater::of(p, power);
        if self.room(map, p) < 0.5 || p.abs().max_element() + WIDEST * REACH > COARSE as f32 * 0.5 * base(map).step {
            return None;
        }
        let same = self.craters.iter().position(|c| c.at.distance(p) < 0.65 * c.radius.max(new.radius));
        let c = match same {
            Some(k) => {
                // It counts as new: the last one to fill up
                let old = self.craters.remove(k);
                let radius = (old.radius.powi(3) + 0.5 * new.radius.powi(3)).cbrt().min(WIDEST).max(old.radius);
                let share = 0.5 * (new.radius / radius).powi(3);
                Crater { at: old.at.lerp(p, share), radius, depth: (old.depth.max(new.depth) + 0.35 * new.depth).min(DEEPEST).min(0.5 * radius), turn: old.turn }
            }
            None => new,
        };
        let (mut lo, mut hi) = (c.at - WIDEST * REACH, c.at + WIDEST * REACH);
        if self.craters.len() == MOST {
            self.fill_oldest(&mut lo, &mut hi);
        }
        self.craters.push(c);
        while !self.lay(lo, hi) && self.craters.len() > 1 {
            // No tiles left
            self.fill_oldest(&mut lo, &mut hi);
        }
        relief::set_dug(true);
        self.changed = true;
        Some(((lo + hi) * 0.5, (hi - lo).max_element() * 0.5))
    }

    fn fill_oldest(&mut self, lo: &mut Vec2, hi: &mut Vec2) {
        let old = self.craters.remove(0);
        // Its tiles go back at once, or there would be no room for the new ones
        let (a, b) = (old.at - old.reach(), old.at + old.reach());
        self.lay(a, b);
        (*lo, *hi) = (lo.min(a), hi.max(b));
    }

    /// Makes the tiles between `lo` and `hi` again. `false` when they do not fit in the pool.
    fn lay(&mut self, lo: Vec2, hi: Vec2) -> bool {
        let Some(map) = self.map else { return true };
        let b = base(map);
        let (side, tile, span) = (b.side(), b.tile(), b.span());
        let half = side as f32 * 0.5;
        let index = |v: f32| ((v / tile + half).max(0.0) as usize).min(side - 1);
        let (x0, x1, z0, z1) = (index(lo.x), index(hi.x), index(lo.y), index(hi.y));
        let mut fits = true;
        for tz in z0..=z1 {
            for tx in x0..=x1 {
                let k = tz * side + tx;
                let corner = (Vec2::new(tx as f32, tz as f32) - half) * tile;
                let wanted = self.craters.iter().any(|c| c.touches(corner, corner + tile));
                match (wanted, self.tiles[k]) {
                    (false, Some(slot)) => {
                        self.owner[slot as usize] = None;
                        self.tiles[k] = None;
                        relief::set_slot(k, None);
                    }
                    (true, None) => match self.owner.iter().position(|o| o.is_none()) {
                        Some(slot) => {
                            self.owner[slot] = Some(k as u16);
                            self.tiles[k] = Some(slot as u8);
                        }
                        None => fits = false,
                    },
                    _ => {}
                }
                let Some(slot) = self.tiles[k] else { continue };
                let fine = tile / QUADS as f32;
                for n in 0..NODES * NODES {
                    let p = corner + Vec2::new((n % NODES) as f32, (n / NODES) as f32) * fine;
                    relief::set_change(slot as usize, n, self.form(map, p).0);
                }
                relief::set_slot(k, Some(slot as usize));
                self.stale[slot as usize] = true;
            }
        }
        // A vertex goes down when every tile around it is covered
        for z in z0 * span..=(z1 + 1) * span {
            for x in x0 * span..=(x1 + 1) * span {
                let covered = |x: usize, z: usize| self.tiles[z.min(side - 1) * side + x.min(side - 1)].is_some();
                let (a, c) = (x.saturating_sub(1) / span, z.saturating_sub(1) / span);
                let all = covered(a, c) && covered(x / span, c) && covered(a, z / span) && covered(x / span, z / span);
                self.sunk[z * STRIDE + x] = all;
            }
        }
        fits
    }

    /// The list of meshes was sent whole: the renderer has none of this.
    pub fn lost(&mut self) {
        self.sent.sunk.fill(false);
        self.sent.used = [false; SLOTS];
        for (stale, owner) in self.stale.iter_mut().zip(&self.owner) {
            *stale = owner.is_some();
        }
        self.changed = true;
    }

    /// Sends what changed. Call it before the frame begins.
    pub fn send(&mut self, renderer: &mut Renderer) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        if self.sent.map != self.map {
            if let Some(old) = self.sent.map {
                let whole = std::mem::take(&mut self.sent.sunk);
                self.sent.sunk = vec![false; STRIDE * STRIDE];
                level(renderer, old, &whole, &self.sent.sunk);
            }
            self.sent.map = self.map;
        }
        for slot in 0..SLOTS {
            match self.owner[slot] {
                Some(tile) if self.stale[slot] => {
                    let (lo, hi) = self.weave(tile as usize);
                    renderer.write_vertices(MeshId::GroundPatches, (slot * NODES * NODES) as u32, &self.vertices);
                    renderer.shape_chunk(MeshId::GroundPatches, slot, lo, hi, true);
                }
                None if self.sent.used[slot] => {
                    let hidden = Vec3::new(0.0, -9000.0, 0.0);
                    renderer.shape_chunk(MeshId::GroundPatches, slot, hidden, hidden, true);
                }
                _ => {}
            }
            self.sent.used[slot] = self.owner[slot].is_some();
        }
        self.stale = [false; SLOTS];
        if let Some(map) = self.map {
            level(renderer, map, &self.sent.sunk, &self.sunk);
            self.sent.sunk.copy_from_slice(&self.sunk);
        }
    }

    /// Leaves in `vertices` those of a tile, and returns its box.
    fn weave(&mut self, tile: usize) -> (Vec3, Vec3) {
        self.vertices.clear();
        let Some(map) = self.map else { return (Vec3::ZERO, Vec3::ZERO) };
        let b = base(map);
        let (side, span) = (b.side(), b.span());
        let (tx, tz) = (tile % side, tile / side);
        let corner = (Vec2::new(tx as f32, tz as f32) - side as f32 * 0.5) * b.tile();
        let fine = b.tile() / QUADS as f32;
        // One more row on each side, for the slopes
        const WIDE: usize = NODES + 2;
        let mut form = [(0.0f32, 0.0f32); WIDE * WIDE];
        for (k, f) in form.iter_mut().enumerate() {
            *f = self.form(map, corner + (Vec2::new((k % WIDE) as f32, (k / WIDE) as f32) - 1.0) * fine);
        }
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        let per = QUADS / span;
        for n in 0..NODES * NODES {
            let (i, j) = (n % NODES, n / NODES);
            let (ci, cj) = ((i / per).min(span - 1), (j / per).min(span - 1));
            let (fx, fz) = ((i - ci * per) as f32 / per as f32, (j - cj * per) as f32 / per as f32);
            let at = (tz * span + cj) * STRIDE + tx * span + ci;
            // On the triangles of the ground that it covers
            let w = if fz > fx { [1.0 - fz, 0.0, fz - fx, fx] } else { [1.0 - fx, fx - fz, 0.0, fz] };
            let four = [at, at + 1, at + STRIDE, at + STRIDE + 1].map(|k| &b.vertices[k]);
            let mix = |f: fn(&Vertex, usize) -> f32, c: usize| (0..4).map(|k| w[k] * f(four[k], c)).sum::<f32>();
            let p = corner + Vec2::new(i as f32, j as f32) * fine;
            let k = (j + 1) * WIDE + i + 1;
            let (change, near) = form[k];
            let y = mix(|v, c| v.position[c], 1) + change;
            let normal = Vec3::from([0, 1, 2].map(|c| mix(|v, c| v.normal[c] as f32 / 127.0, c)));
            let slope = Vec2::new(form[k + 1].0 - form[k - 1].0, form[k + WIDE].0 - form[k - WIDE].0) / (2.0 * fine);
            let normal = if slope == Vec2::ZERO { normal } else { Vec3::new(normal.x / normal.y - slope.x, 1.0, normal.z / normal.y - slope.y).normalize() };
            let color = [0, 1, 2].map(|c| mix(|v, c| v.color[c] as f32 / 255.0, c));
            let (color, earth) = if near < REACH { paint(map, color, p, change, near, self.room(map, p)) } else { (color, false) };
            let mut v = Vertex::pack_full([p.x, y, p.y], normal.to_array(), color, 0, if earth { MAT_TERRAIN } else { four[0].color[3] });
            if !earth && w[0] < 1.0 && four.iter().any(|q| q.color[3] != four[0].color[3]) {
                // The material of the closest corner
                let most = (0..4).max_by(|&a, &b| w[a].total_cmp(&w[b])).unwrap_or(0);
                v.color[3] = four[most].color[3];
            }
            (lo, hi) = (lo.min(Vec3::from(v.position)), hi.max(Vec3::from(v.position)));
            self.vertices.push(v);
        }
        (lo, hi)
    }
}

/// Color of the ground around a crater, and whether the earth under the snow shows. `near` is the distance to its middle,
/// in radii.
fn paint(map: usize, old: Rgb, p: Vec2, change: f32, near: f32, room: f32) -> (Rgb, bool) {
    let q = Vec3::new(p.x, 0.0, p.y);
    let (n1, n2) = (fbm3(q * 0.9 + Vec3::splat(3.0), 3), fbm3(q * 2.7, 2));
    let snowy = map != EARTH;
    let earth = match map {
        SNOW_TOWN => srgb(0.25, 0.19, 0.14),
        EARTH => srgb(0.27, 0.21, 0.15),
        _ => srgb(0.27, 0.26, 0.25),
    };
    let earth = mul_rgb(earth, 0.65 + 0.7 * n2);
    let deep = if snowy { smooth(0.10, 0.34, -change + (n1 - 0.5) * 0.24) } else { smooth(0.02, 0.25, -change) };
    // Clods all around, fewer the farther
    let thrown = smooth(1.95, 0.9, near) * smooth(0.40, 0.62, n1 + 0.25 * smooth(1.6, 0.9, near) - 0.1) * if snowy { 0.75 } else { 0.9 };
    let share = deep.max(thrown) * room;
    // A triangle has one material: it changes where the color is already that of the earth, or the border looks like a saw
    let burnt = smooth(0.95, 0.15, near) * 0.62 * room;
    (mul_rgb(lerp_rgb(old, earth, share), 1.0 - burnt), deep * room > 0.85)
}

/// Hides the vertices of the ground of `map` that go under the tiles, and brings back those that no longer do.
fn level(renderer: &mut Renderer, map: usize, old: &[bool], new: &[bool]) {
    let (b, mesh) = (base(map), MAPS[map].1);
    let mut touched = [false; CHUNKS * CHUNKS];
    for i in (0..old.len()).filter(|&i| old[i] != new[i]) {
        let mut v = b.vertices[i];
        if new[i] {
            v.position[1] -= SUNK;
        }
        renderer.write_vertices(mesh, b.slots[i] as u32, &[v]);
        let (x, z) = (i % STRIDE, i / STRIDE);
        for (cx, cz) in [(x, z), (x.saturating_sub(1), z), (x, z.saturating_sub(1)), (x.saturating_sub(1), z.saturating_sub(1))] {
            touched[(cz / CHUNK_QUADS).min(CHUNKS - 1) * CHUNKS + (cx / CHUNK_QUADS).min(CHUNKS - 1)] = true;
        }
    }
    for k in (0..touched.len()).filter(|&k| touched[k]) {
        let (x, z) = (k % CHUNKS * CHUNK_QUADS, k / CHUNKS * CHUNK_QUADS);
        let whole = (z..=z + CHUNK_QUADS).any(|z| new[z * STRIDE + x..=z * STRIDE + x + CHUNK_QUADS].contains(&true));
        renderer.shape_chunk(mesh, k, b.boxes[k].0, b.boxes[k].1, whole);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, terrain_ceiling, terrain_height, GroundProfile};

    const FIELD: Vec2 = Vec2::new(30.0, -52.0);

    fn snow() -> Ground {
        set_ground_profile(GroundProfile::SnowTown);
        let mut g = Ground::default();
        g.open(MapId::SnowTown);
        g
    }

    fn at(p: Vec2) -> f32 {
        terrain_height(p.x, p.y)
    }

    #[test]
    fn a_blast_sinks_the_ground_and_raises_a_rim() {
        let mut g = snow();
        let (mid, reach) = g.dig(FIELD, 1.0).expect("the field is soft");
        let c = g.craters()[0];
        assert!((at(FIELD) + c.depth).abs() < 0.03, "{} against {}", at(FIELD), c.depth);
        let rim = (0..40).map(|k| at(FIELD + Vec2::from_angle(k as f32 * 0.157) * c.radius * 1.05)).fold(0.0, f32::max);
        assert!((0.05..RIM + 0.01).contains(&rim), "{rim}");
        assert!(terrain_ceiling() >= rim);
        assert_eq!(at(FIELD + Vec2::X * (c.radius * REACH + 0.6)), 0.0);
        assert!(mid.distance(FIELD) < 1.0 && reach >= c.radius);
        // A bigger one digs more
        g.dig(FIELD + Vec2::new(22.0, 0.0), 3.0);
        assert!(at(FIELD + Vec2::new(22.0, 0.0)) < at(FIELD) - 0.2);
    }

    #[test]
    fn blasts_on_the_same_place_dig_deeper_up_to_a_limit() {
        let mut g = snow();
        let mut last = 0.0;
        for k in 0..30 {
            g.dig(FIELD + Vec2::from_angle(k as f32) * 0.4, 1.5);
            let low = (0..400).map(|i| at(FIELD + Vec2::new((i % 20) as f32 - 10.0, (i / 20) as f32 - 10.0) * 0.4)).fold(0.0, f32::min);
            assert!(low <= last + 0.02 && low >= -DEEPEST - 1e-4, "{k}: {low} after {last}");
            last = low;
        }
        assert!(last < -DEEPEST * 0.95, "{last}");
        assert_eq!(g.craters().len(), 1);
    }

    #[test]
    fn the_oldest_crater_fills_up_and_the_tiles_never_run_out() {
        let mut g = snow();
        assert!(g.dig(FIELD, 1.0).is_some());
        let mut dug = 0;
        for k in 0..900 {
            let p = Vec2::new((k % 30) as f32 * 4.6 - 66.0, (k / 30) as f32 * 4.6 - 66.0);
            if p.distance(FIELD) > 9.0 && g.dig(p, 0.4 + (k % 7) as f32 * 0.5).is_some() {
                dug += 1;
                assert!(g.craters().len() <= MOST && g.tiles_used() <= SLOTS);
                let c = *g.craters().last().unwrap();
                assert!(at(c.at) < -0.1, "{c:?} was not dug: {}", at(c.at));
            }
        }
        assert!(dug > 200, "{dug}");
        assert_eq!(at(FIELD), 0.0);
        // Every tile belongs to a crater that is still there
        for (k, slot) in g.tiles.iter().enumerate() {
            let Some(slot) = slot else { continue };
            assert_eq!(g.owner[*slot as usize], Some(k as u16));
        }
    }

    #[test]
    fn streets_and_foundations_do_not_sink() {
        let mut g = snow();
        g.blocks.push((FIELD - 3.0, FIELD + 3.0));
        for k in 0..40 {
            g.dig(FIELD + Vec2::from_angle(k as f32 * 0.7) * (4.4 + (k % 5) as f32 * 0.3), 4.0);
            g.dig(Vec2::new(5.8 + (k % 4) as f32, -30.0 + k as f32), 4.0);
        }
        assert!(!g.craters().is_empty());
        for k in 0..900 {
            let p = FIELD - 3.0 + Vec2::new((k % 30) as f32, (k / 30) as f32) * 0.2;
            assert_eq!(at(p), 0.0, "the foundation moved at {p}");
            let p = Vec2::new((k % 30) as f32 * 0.33 - 4.8, (k / 30) as f32 * 4.0 - 60.0);
            assert_eq!(at(p), 0.0, "the street moved at {p}");
        }
        assert!(g.dig(FIELD, 3.0).is_none() && g.dig(Vec2::ZERO, 3.0).is_none());
        // Nor the ice: that breaks
        assert!(g.dig(Vec2::new(41.0, 32.0), 3.0).is_none());
    }

    #[test]
    fn without_craters_the_ground_is_the_same_bit_by_bit() {
        for (map, profile) in [(MapId::SnowTown, GroundProfile::SnowTown), (MapId::EarthOutpost, GroundProfile::Rolling), (MapId::Antarctica, GroundProfile::Antarctica)] {
            set_ground_profile(profile);
            let points = || (0..4000).map(|k| Vec2::new((k % 63) as f32 * 3.17 - 99.0, (k / 63) as f32 * 3.03 - 95.0));
            let before: Vec<u32> = points().map(|p| at(p).to_bits()).collect();
            let mut g = Ground::default();
            g.open(map);
            assert!(points().zip(&before).all(|(p, b)| at(p).to_bits() == *b), "{map:?} changed by itself");
            let (mid, reach) = g.dig(FIELD, 2.0).unwrap();
            // Far from the crater, neither
            assert!(points().zip(&before).filter(|(p, _)| p.distance(mid) > reach * 1.5 + 8.0).all(|(p, b)| at(p).to_bits() == *b), "{map:?} changed far away");
            assert!(points().zip(&before).any(|(p, b)| at(p).to_bits() != *b));
            g.open(map);
            assert!(points().zip(&before).all(|(p, b)| at(p).to_bits() == *b), "{map:?} was not restored");
        }
    }

    /// The tiles draw what is stepped on, meet the ground around them, and hide the rest of it.
    #[test]
    fn the_mesh_is_the_ground_that_is_stepped_on() {
        for (map, profile) in [(MapId::SnowTown, GroundProfile::SnowTown), (MapId::EarthOutpost, GroundProfile::Rolling)] {
            set_ground_profile(profile);
            let mut g = Ground::default();
            g.open(map);
            g.dig(FIELD, 2.0);
            g.dig(FIELD + 3.0, 1.0);
            let b = base(g.map.unwrap());
            let owners: Vec<u16> = g.owner.iter().flatten().copied().collect();
            for tile in owners {
                g.weave(tile as usize);
                for v in &g.vertices {
                    let [x, y, z] = v.position;
                    // Between the vertices of the ground there may be some centimeters, as before
                    assert!((y - at(Vec2::new(x, z))).abs() < 0.06, "{map:?} {x} {z}: {y} against {}", at(Vec2::new(x, z)));
                }
            }
            for (i, v) in b.vertices.iter().enumerate() {
                let p = Vec2::new(v.position[0], v.position[2]);
                if relief::change(p.x, p.y).abs() > 1e-3 {
                    assert!(g.sunk[i], "the old ground shows at {p}");
                }
            }
        }
    }
}
