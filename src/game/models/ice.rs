//! The ice of the lake of SNOW TOWN: a sheet of loose cells that crack and then open. Their corners are not in line, so the
//! cracks and the edges of a hole look broken and not cut.
//!
//! A cell that opens changes in place: its glass becomes dark water, a bit lower. The cracks, and the thickness of the ice
//! around a hole, are a second mesh with room for every cell.

use std::sync::LazyLock;

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::OptimizedMesh;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::*;

use super::kits::MAT_GLASS;
use super::snowtown::{lake, DEPTH, ICE, LAKE};
use super::relief;
use crate::game::ids::MeshId;

/// Cells per side of the square that covers the lake, and their side in meters.
pub const SIDE: usize = 60;
const CELL: f32 = 1.0;
/// Where the feet of whoever falls in are: the head stays out.
pub const AFLOAT: f32 = -1.25;
const WATER: f32 = -0.11;
/// How thick the sheet looks.
const THICK: f32 = 0.20;
/// Kilos that a place holds for good. Nobody on foot weighs as much; a car does.
pub const HOLDS: f32 = 450.0;
/// From this much damage on, the cracks show.
const CRACKS: f32 = 0.12;
const NONE: u16 = u16::MAX;
/// Quads of each cell in the mesh of the cracks.
const MARKS: usize = 4;
const PLATES: usize = 48;

fn corner(i: usize, j: usize) -> Vec2 {
    let off = Vec2::new(hash2(i as i32, j as i32 + 400), hash2(i as i32 + 900, j as i32)) - 0.5;
    LAKE.0 + (Vec2::new(i as f32, j as f32) - SIDE as f32 * 0.5 + off * 0.56) * CELL
}

/// The corners of cell `k` of the square, around it.
fn quad(k: usize) -> [Vec2; 4] {
    let (i, j) = (k % SIDE, k / SIDE);
    [corner(i, j), corner(i, j + 1), corner(i + 1, j + 1), corner(i + 1, j)]
}

fn middle(k: usize) -> Vec2 {
    quad(k).iter().sum::<Vec2>() * 0.25
}

/// Whether `p` is in cell `k`.
pub(super) fn holds(k: usize, p: Vec2) -> bool {
    let q = quad(k);
    (0..4).all(|e| (q[(e + 1) % 4] - q[e]).perp_dot(p - q[e]) <= 0.0)
}

/// The cells that `p` may be in: with their corners moved, it is this one or one next to it.
pub(super) fn cells_at(p: Vec2) -> impl Iterator<Item = usize> {
    let at = (p - LAKE.0) / CELL + SIDE as f32 * 0.5;
    let inside = at.cmpgt(Vec2::ONE).all() && at.cmplt(Vec2::splat(SIDE as f32 - 1.0)).all();
    let (i, j) = (at.x as usize, at.y as usize);
    [0, 1, 2, 3, 4, 5, 6, 7, 8].into_iter().filter(move |_| inside).map(move |n| (j + n / 3 - 1) * SIDE + i + n % 3 - 1)
}

struct Layout {
    /// Cells of the square with ice, and the place of each one in that list.
    cells: Vec<u16>,
    index: Vec<u16>,
}

static LAYOUT: LazyLock<Layout> = LazyLock::new(|| {
    let cells: Vec<u16> = (0..SIDE * SIDE).filter(|&k| quad(k).iter().any(|c| lake(c.x, c.y) < 1.0)).map(|k| k as u16).collect();
    let mut index = vec![NONE; SIDE * SIDE];
    for (n, &k) in cells.iter().enumerate() {
        index[k as usize] = n as u16;
    }
    Layout { cells, index }
});

/// The next cell past edge `e` of cell `k`, in the order of `quad`.
fn beyond(k: usize, e: usize) -> Option<usize> {
    let (i, j) = (k % SIDE, k / SIDE);
    match e {
        0 => i.checked_sub(1).map(|i| j * SIDE + i),
        1 => (j + 1 < SIDE).then(|| (j + 1) * SIDE + i),
        2 => (i + 1 < SIDE).then(|| j * SIDE + i + 1),
        _ => j.checked_sub(1).map(|j| j * SIDE + i),
    }
    .filter(|&n| LAYOUT.index[n] != NONE)
}

fn vertex(p: Vec3, n: Vec3, color: Rgb, mat: u8) -> Vertex {
    Vertex::pack_full(p.to_array(), n.to_array(), color, 0, mat)
}

fn face(k: usize, hole: bool) -> [Vertex; 4] {
    let (y, color, mat) = if hole { (WATER, srgb(0.10, 0.20, 0.24), MAT_WATER) } else { (ICE, [0.34, 0.52, 0.62], MAT_GLASS) };
    quad(k).map(|c| vertex(Vec3::new(c.x, y, c.y), Vec3::Y, color, mat))
}

fn quads(n: usize) -> Vec<u16> {
    (0..n * 4).step_by(4).flat_map(|i| [i, i + 1, i + 2, i, i + 2, i + 3].map(|v| v as u16)).collect()
}

pub fn sheet() -> MeshData {
    let vertices: Vec<Vertex> = LAYOUT.cells.iter().flat_map(|&k| face(k as usize, false)).collect();
    MeshData { indices: quads(vertices.len() / 4), vertices }
}

/// Room for the cracks and edges of every cell, out of sight.
pub fn cracks() -> MeshData {
    let n = LAYOUT.cells.len() * MARKS;
    MeshData { vertices: vec![vertex(Vec3::new(LAKE.0.x, -60.0, LAKE.0.y), Vec3::Y, [0.5; 3], MAT_PLAIN); n * 4], indices: quads(n) }
}

/// A piece of ice that floats, about a meter wide.
pub fn plate() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (top, side) = (srgb(0.80, 0.88, 0.93), srgb(0.46, 0.66, 0.74));
    let at = |k: usize, y: f32| {
        let d = Vec2::from_angle(k as f32 / 7.0 * std::f32::consts::TAU) * (0.40 + 0.18 * hash2(k as i32 % 7, 77));
        v3(d.x, y, d.y)
    };
    for k in 0..7 {
        let (p, q) = (at(k, 0.05), at((k + 1) % 7, 0.05));
        b.tri(v3(0.0, 0.055, 0.0), p, q, top, Vec3::Y);
        b.quad([p, q, at((k + 1) % 7, -0.12), at(k, -0.12)], side, (p + q).with_y(0.0));
    }
    b.finish_raw()
}

/// Turns a mesh into one whose vertices stay in their order, so that they can be found and written.
pub(super) fn in_order(mesh: MeshData, traits: wiel_engine::mesh::MeshTraits) -> OptimizedMesh {
    let full = wiel_engine::mesh::Lod { range: 0..mesh.indices.len() as u32, error: 0.0 };
    OptimizedMesh { traits, vertices: mesh.vertices, indices: mesh.indices, lods: vec![full.clone()], shadow: full, chunks: Vec::new() }
}

/// Vertices of what lies on the ice (snow, painted cracks), which goes down with it: cell, place in the mesh and vertex.
static LOAD: std::sync::OnceLock<Vec<(u16, u32, Vertex)>> = std::sync::OnceLock::new();

pub(super) fn learn(id: usize, mesh: &OptimizedMesh) {
    if id != MeshId::SnowTownDetail as usize {
        return;
    }
    LOAD.get_or_init(|| {
        let on = |v: &Vertex| {
            let p = Vec2::new(v.position[0], v.position[2]);
            let k = (v.position[1] > -0.8 && lake(p.x, p.y) < 1.0).then(|| cells_at(p).find(|&k| holds(k, p))).flatten()?;
            Some(k as u16)
        };
        mesh.vertices.iter().enumerate().filter_map(|(i, v)| on(v).map(|k| (k, i as u32, *v))).collect()
    });
}

#[derive(Copy, Clone)]
struct Plate {
    pos: Vec2,
    vel: Vec2,
    size: f32,
    yaw: f32,
    turn: f32,
    phase: f32,
}

/// What the ice did since the last time that somebody asked.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Event {
    /// New cracks around a place.
    Crack(Vec2),
    /// A cell opened.
    Open(Vec2),
}

pub struct Ice {
    on: bool,
    damage: Vec<f32>,
    /// Seconds until a cell that gave way opens.
    due: Vec<f32>,
    hole: Vec<bool>,
    stale: Vec<bool>,
    changed: bool,
    waiting: usize,
    plates: Vec<Plate>,
    pub events: Vec<Event>,
    vertices: Vec<Vertex>,
    time: f32,
}

impl Default for Ice {
    fn default() -> Self {
        let n = LAYOUT.cells.len();
        Self {
            on: false, damage: vec![0.0; n], due: vec![0.0; n], hole: vec![false; n], stale: vec![false; n], changed: false, waiting: 0,
            plates: Vec::with_capacity(PLATES), events: Vec::with_capacity(n), vertices: Vec::with_capacity(MARKS * 4), time: 0.0,
        }
    }
}

impl Ice {
    /// Whole again. `on`: this map has the lake.
    pub fn open(&mut self, on: bool) {
        for n in 0..self.damage.len() {
            self.stale[n] |= self.damage[n] > 0.0 || self.hole[n];
        }
        self.damage.fill(0.0);
        self.due.fill(0.0);
        self.hole.fill(false);
        self.plates.clear();
        self.events.clear();
        (self.on, self.waiting, self.changed) = (on, 0, true);
    }

    pub fn holes(&self) -> usize {
        self.hole.iter().filter(|h| **h).count()
    }

    pub fn cracked(&self) -> usize {
        (0..self.damage.len()).filter(|&n| !self.hole[n] && self.damage[n] > CRACKS).count()
    }

    /// Cells whose middle is closer than `reach` to `p`, with the distance.
    fn around(p: Vec2, reach: f32) -> impl Iterator<Item = (usize, f32)> {
        let at = |v: f32| (v / CELL + SIDE as f32 * 0.5).clamp(0.0, SIDE as f32 - 1.0) as usize;
        let (lo, hi) = (p - LAKE.0 - reach - CELL, p - LAKE.0 + reach + CELL);
        let (x, z) = (at(lo.x)..=at(hi.x), at(lo.y)..=at(hi.y));
        z.flat_map(move |j| x.clone().map(move |i| j * SIDE + i)).filter_map(move |k| {
            let d = middle(k).distance(p);
            (LAYOUT.index[k] != NONE && d < reach).then_some((LAYOUT.index[k] as usize, d))
        })
    }

    fn harm(&mut self, n: usize, by: f32, wait: f32) {
        if self.hole[n] || by <= 0.0 {
            return;
        }
        // In steps, so that its mesh is not made again on each frame
        let step = |d: f32| (d * 6.0) as u32;
        let old = self.damage[n];
        self.damage[n] = old + by;
        if old <= CRACKS && old + by > CRACKS {
            self.events.push(Event::Crack(middle(LAYOUT.cells[n] as usize)));
        }
        if step(old.min(1.0)) != step(self.damage[n].min(1.0)) || old <= CRACKS && old + by > CRACKS {
            self.stain(n);
        }
        if self.damage[n] >= 1.0 && self.due[n] <= 0.0 {
            self.due[n] = wait.max(0.02);
            self.waiting += 1;
        }
    }

    fn stain(&mut self, n: usize) {
        (self.stale[n], self.changed) = (true, true);
    }

    /// An explosion of `power` on the ice, 1 being a charge that kills at 6 meters: a hole, and cracks around it.
    pub fn blast(&mut self, p: Vec2, power: f32) {
        let open = 1.7 * power.max(0.0).sqrt();
        self.shatter(p, open, open * 2.4);
    }

    /// Opens a hole of radius `open` after a moment, with cracks up to `cracks`.
    pub fn shatter(&mut self, p: Vec2, open: f32, cracks: f32) {
        if !self.on {
            return;
        }
        // The one where it goes off, however small
        let own = cells_at(p).find(|&k| LAYOUT.index[k] != NONE && holds(k, p)).map(|k| LAYOUT.index[k] as usize);
        for (n, d) in Self::around(p, cracks.max(open).max(1.0)) {
            let rough = 0.75 + 0.5 * hash2(n as i32, 31);
            if d < open * rough || open > 0.0 && own == Some(n) {
                self.harm(n, 1.0, 0.16 + 0.11 * d);
            } else if d < cracks {
                // Those that were already bad give way too
                self.harm(n, 0.75 * (1.0 - (d - open) / (cracks - open).max(0.1)) * rough, 0.35 + 0.1 * d);
            }
        }
    }

    /// Something of `kilos` stands on a circle for `dt` seconds. Fast enough, a car gets to the other side.
    pub fn press(&mut self, p: Vec2, radius: f32, kilos: f32, dt: f32) {
        if !self.on || kilos <= HOLDS || !relief::on_ice(p.x, p.y) {
            return;
        }
        let rate = (0.33 * (kilos / HOLDS - 1.0)).min(3.0);
        for (n, d) in Self::around(p, radius * 1.7) {
            let k = if d < radius { 1.0 } else { 0.35 * (1.0 - (d - radius) / (radius * 0.7)) };
            self.harm(n, rate * k * dt * (0.8 + 0.4 * hash2(n as i32, 57)), 0.25);
        }
    }

    pub fn update(&mut self, dt: f32) {
        if !self.on {
            return;
        }
        self.time += dt;
        if self.waiting > 0 {
            for n in 0..self.due.len() {
                if self.due[n] > 0.0 {
                    self.due[n] -= dt;
                    if self.due[n] <= 0.0 {
                        self.waiting -= 1;
                        self.give_way(n);
                    }
                }
            }
        }
        for i in 0..self.plates.len() {
            let mut p = self.plates[i];
            p.vel *= 1.0 - (0.5 * dt).min(1.0);
            // A slow drift that comes and goes
            p.vel += Vec2::from_angle(p.phase + self.time * 0.23) * 0.05 * dt;
            let next = p.pos + p.vel * dt;
            let ahead = next + p.vel.normalize_or_zero() * p.size * 0.35;
            if relief::is_hole(ahead.x, ahead.y) {
                p.pos = next;
            } else {
                p.vel *= -0.4;
                p.turn *= -0.7;
            }
            p.yaw += p.turn * dt;
            p.turn *= 1.0 - (0.25 * dt).min(1.0);
            self.plates[i] = p;
        }
    }

    fn give_way(&mut self, n: usize) {
        let k = LAYOUT.cells[n] as usize;
        self.hole[n] = true;
        relief::set_hole(k);
        self.stain(n);
        let at = middle(k);
        self.events.push(Event::Open(at));
        for next in (0..4).filter_map(|e| beyond(k, e)) {
            let m = LAYOUT.index[next] as usize;
            self.stain(m);
            // What is left with water on three sides does not hold
            if !self.hole[m] && (0..4).filter_map(|e| beyond(next, e)).filter(|&q| self.hole[LAYOUT.index[q] as usize]).count() >= 3 {
                self.harm(m, 1.0, 0.5);
            }
        }
        if hash2(k as i32, 5) < 0.55 {
            let plate = Plate {
                pos: at,
                vel: Vec2::from_angle(hash2(k as i32, 6) * 6.28) * 0.35,
                size: 0.55 + 0.5 * hash2(k as i32, 8),
                yaw: hash2(k as i32, 9) * 6.28,
                turn: (hash2(k as i32, 10) - 0.5) * 1.4,
                phase: hash2(k as i32, 11) * 6.28,
            };
            if self.plates.len() == PLATES {
                self.plates.remove(0);
            }
            self.plates.push(plate);
        }
    }

    /// Somebody or something stirs the water at `p`.
    pub fn stir(&mut self, p: Vec2, push: f32) {
        for q in self.plates.iter_mut().filter(|q| q.pos.distance(p) < 2.2) {
            let away = (q.pos - p).normalize_or(Vec2::X);
            q.vel = (q.vel + away * push).clamp_length_max(1.4);
            q.turn += push * 0.6 * if q.phase > 3.0 { 1.0 } else { -1.0 };
        }
    }

    /// The list of meshes was sent whole.
    pub fn lost(&mut self) {
        for n in 0..self.damage.len() {
            self.stale[n] = self.damage[n] > 0.0 || self.hole[n];
        }
        self.changed = true;
    }

    pub fn send(&mut self, renderer: &mut Renderer) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        for n in 0..self.stale.len() {
            if !std::mem::take(&mut self.stale[n]) {
                continue;
            }
            let k = LAYOUT.cells[n] as usize;
            renderer.write_vertices(MeshId::SnowTownIce, (n * 4) as u32, &face(k, self.hole[n]));
            self.mark(n);
            renderer.write_vertices(MeshId::IceCracks, (n * MARKS * 4) as u32, &self.vertices);
            for (_, slot, v) in LOAD.get().into_iter().flatten().filter(|l| l.0 as usize == k) {
                let mut v = *v;
                if self.hole[n] {
                    v.position[1] -= 0.6;
                }
                renderer.write_vertices(MeshId::SnowTownDetail, *slot, &[v]);
            }
        }
    }

    /// Leaves in `vertices` the cracks of cell `n`, or the edges of the ice around its hole.
    fn mark(&mut self, n: usize) {
        self.vertices.clear();
        let k = LAYOUT.cells[n] as usize;
        let (q, mid) = (quad(k), middle(k));
        let hidden = [vertex(Vec3::new(mid.x, -60.0, mid.y), Vec3::Y, [0.5; 3], MAT_PLAIN); 4];
        let worn = self.damage[n].min(1.0);
        for e in 0..MARKS {
            let (a, b) = (q[e], q[(e + 1) % 4]);
            if self.hole[n] {
                let shut = beyond(k, e).is_none_or(|m| !self.hole[LAYOUT.index[m] as usize]);
                if !shut {
                    self.vertices.extend(hidden);
                    continue;
                }
                let inward = (mid - (a + b) * 0.5).normalize_or(Vec2::X);
                let (n, top, low) = (Vec3::new(inward.x, 0.25, inward.y).normalize(), srgb(0.80, 0.90, 0.95), srgb(0.34, 0.56, 0.66));
                let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
                let mut wall = [vertex(at(a, ICE + 0.012), n, top, MAT_PLAIN), vertex(at(b, ICE + 0.012), n, top, MAT_PLAIN), vertex(at(b, ICE - THICK), n, low, MAT_PLAIN), vertex(at(a, ICE - THICK), n, low, MAT_PLAIN)];
                face_to(&mut wall, n);
                self.vertices.extend(wall);
                continue;
            }
            if worn <= CRACKS {
                self.vertices.extend(hidden);
                continue;
            }
            // Two along its sides, and two across it from a corner
            let (p, r) = match e {
                0 | 3 => (a, b),
                1 => (q[(n * 7) % 4], mid + (q[(n * 7 + 2) % 4] - mid) * worn),
                _ => (q[(n * 7 + 1) % 4], mid + (q[(n * 7 + 3) % 4] - mid) * (worn * 1.6 - 0.6)),
            };
            let shown = match e {
                0 | 3 => hash2(n as i32, e as i32 + 60) < 0.45 + worn,
                1 => true,
                _ => worn > 0.5,
            };
            if !shown {
                self.vertices.extend(hidden);
                continue;
            }
            let side = (r - p).perp().normalize_or(Vec2::X) * (0.007 + 0.016 * worn * (0.6 + 0.8 * hash2(n as i32, e as i32 + 90)));
            let color = mul_rgb(srgb(0.88, 0.95, 0.99), 0.85);
            let y = ICE + 0.012;
            let thin = 0.45;
            let mut line = [p - side, r - side * thin, r + side * thin, p + side].map(|c| vertex(Vec3::new(c.x, y, c.y), Vec3::Y, color, MAT_PLAIN));
            face_to(&mut line, Vec3::Y);
            self.vertices.extend(line);
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.on {
            return;
        }
        if self.holes() + self.cracked() > 0 {
            renderer.submit_uncullable(MeshId::IceCracks, InstanceRaw::new(glam::Mat4::IDENTITY, [1.0; 4]));
        }
        for p in &self.plates {
            let t = self.time * 0.9 + p.phase;
            let at = Vec3::new(p.pos.x, WATER + 0.02 + 0.018 * t.sin(), p.pos.y);
            let rot = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(0.035 * (t * 0.8).cos()) * Quat::from_rotation_z(0.03 * (t * 1.1).sin());
            let m = glam::Mat4::from_scale_rotation_translation(Vec3::new(p.size, 1.0, p.size), rot, at);
            renderer.submit(MeshId::IcePlate, InstanceRaw::new(m, [1.0; 4]), at, 0.8);
        }
    }
}

/// Turns a quad so that its front looks to `n`.
fn face_to(q: &mut [Vertex; 4], n: Vec3) {
    let p = |k: usize| Vec3::from(q[k].position);
    if (p(1) - p(0)).cross(p(2) - p(0)).dot(n) < 0.0 {
        q.swap(1, 3);
    }
}

/// Height at which something that went through the ice stops.
pub fn bed(x: f32, z: f32) -> f32 {
    super::snowtown::bottom(x, z).clamp(-DEPTH - 0.4, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{craters::Ground, set_ground_profile, terrain_height, GroundProfile};

    const SPOT: Vec2 = Vec2::new(39.0, 30.0);

    fn lake_ice() -> Ice {
        set_ground_profile(GroundProfile::SnowTown);
        Ground::default().open(MapId::SnowTown);
        let mut ice = Ice::default();
        ice.open(true);
        ice
    }

    fn press(ice: &mut Ice, kilos: f32, seconds: f32) {
        for _ in 0..(seconds * 60.0) as usize {
            ice.press(SPOT, 1.4, kilos, 1.0 / 60.0);
            ice.update(1.0 / 60.0);
        }
    }

    #[test]
    fn the_ice_holds_a_person_and_not_a_tank_nor_a_blast() {
        let mut ice = lake_ice();
        press(&mut ice, 120.0, 60.0);
        press(&mut ice, 380.0, 60.0);
        assert!(ice.holes() == 0 && ice.cracked() == 0 && terrain_height(SPOT.x, SPOT.y) == 0.0);
        // The cracks warn before a car goes down, and time enough passes
        press(&mut ice, 1500.0, 0.5);
        assert!(ice.cracked() > 0 && ice.holes() == 0, "{} {}", ice.cracked(), ice.holes());
        press(&mut ice, 1500.0, 3.0);
        assert!(ice.holes() > 0 && terrain_height(SPOT.x, SPOT.y) == AFLOAT);
        let mut ice = lake_ice();
        press(&mut ice, 40_000.0, 0.8);
        assert!(ice.holes() > 0);
        let mut ice = lake_ice();
        ice.blast(SPOT, 1.0);
        ice.update(0.01);
        assert!(ice.cracked() > 8 && ice.holes() == 0, "first it cracks");
        (0..90).for_each(|_| ice.update(1.0 / 60.0));
        assert!((4..40).contains(&ice.holes()), "{}", ice.holes());
        assert!(relief::is_hole(SPOT.x, SPOT.y) && !relief::is_hole(SPOT.x + 9.0, SPOT.y));
        // The land around does not break
        let shore = LAKE.0 + Vec2::X * 40.0;
        ice.blast(shore, 3.0);
        (0..90).for_each(|_| ice.update(1.0 / 60.0));
        assert!(!relief::is_hole(shore.x, shore.y));
        ice.open(true);
        assert!(ice.holes() == 0);
    }

    #[test]
    fn every_point_of_the_lake_is_in_one_cell() {
        lake_ice();
        for i in 0..8000 {
            let p = LAKE.0 + Vec2::new(hash2(i, 1) - 0.5, hash2(i, 2) - 0.5) * 56.0;
            if lake(p.x, p.y) < 0.98 {
                let n = cells_at(p).filter(|&k| holds(k, p)).count();
                assert!(n == 1 || (0..9).any(|k| cells_at(p + Vec2::from_angle(k as f32) * 1e-3).filter(|&c| holds(c, p + Vec2::from_angle(k as f32) * 1e-3)).count() == 1), "{p}: {n}");
                assert!(cells_at(p).filter(|&k| holds(k, p)).all(|k| LAYOUT.index[k] != NONE));
            }
        }
        assert!(LAYOUT.cells.len() * MARKS * 4 < 65_536);
    }

    #[test]
    fn plates_stay_in_the_water() {
        let mut ice = lake_ice();
        ice.blast(SPOT, 3.0);
        for k in 0..3600 {
            ice.update(1.0 / 60.0);
            if k % 200 == 0 {
                ice.stir(SPOT, 0.8);
            }
            assert!(ice.plates.iter().all(|p| relief::is_hole(p.pos.x, p.pos.y)));
        }
        assert!(ice.plates.len() > 3);
    }
}
