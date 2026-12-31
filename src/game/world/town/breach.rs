//! Walls that break and buildings that fall. A building that nobody has touched keeps its meshes and its boxes; the
//! first damage to a floor changes that floor, and no other, for its panels (`models/town/panels.rs`). What breaks is
//! gone at once for the feet, the bullets, the view and the paths, since all of them walk the same boxes; then a
//! search from the ground (`struts.rs`) says what nothing holds any more, and that falls.
//!
//! `Game::update_ruins` hurts whoever is under it, raises the dust and throws the rubble around.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::math::Aabb;
use wiel_engine::mesh::builder::hash2;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{InstanceRaw, MeshIndex, MAT_GLOW};

use super::{Body, Building, Town, FLOORS, STEP};
use crate::game::ids::MeshId;
use crate::game::models::town::panels::{self, panels, Panel, Panels, Shape, Stuff, NOBODY};
use crate::game::models::town::{Solid, STOREY};
use crate::game::models::city_meshes;
use crate::game::struts::{GONE, NEVER};

/// Part of the damage that reaches what is behind something else.
const SHELTERED: f32 = 0.3;
/// Highest that rubble piles up, below the middle of a floor so that the paths take it for the ground, and under a
/// floor that is still there.
const HEAP: f32 = 1.5;
const HEAP_INDOORS: f32 = 1.1;
/// Difference of height between two neighbors of a heap: less than a step, so it can be walked over.
const SLOPE: f32 = 0.38;
/// Under this it is only dust.
const THIN: f32 = 0.07;
/// Parts in the air at once, and things to tell the game about.
const FALLS: usize = 384;
const NOTES: usize = 256;
const GRAVITY: f32 = 9.8;
/// Damage of a falling part to the floor that it meets, for each kilo and meter per second.
const BLOW: f32 = 0.022;

/// Something that broke or landed, for the dust, the noise and whoever is there.
#[derive(Copy, Clone, Debug)]
pub struct Broken {
    pub at: Vec3,
    /// Half size, in the axes of the map.
    pub half: Vec3,
    pub stuff: Stuff,
    pub mat: u8,
    pub col: [f32; 3],
    /// Meters per second that it was given, or with which it came down.
    pub push: Vec3,
    pub mass: f32,
    /// It fell from above onto `at`, instead of breaking there.
    pub landed: bool,
}

/// Rubble on the ground of a building, by squares of a meter in its own axes.
struct Heap {
    lo: Vec2,
    w: usize,
    h: usize,
    /// Cubic meters that came down on each square, and how high it is.
    load: Vec<f32>,
    height: Vec<f32>,
}

/// What is drawn of a building with damage: mesh, place, center, radius and whether it is seen from outside.
type Shown = (MeshIndex, InstanceRaw, Vec3, f32, bool);

pub(super) struct Wreck {
    /// Health of each panel; 0 when it is gone.
    pub(super) hp: Vec<f32>,
    /// Heat accumulated on each panel (0..1; ignites at 1.0).
    pub(super) heat: Vec<f32>,
    /// Visual char / soot on each panel (0..1), and last quantized redraw band.
    pub(super) char: Vec<f32>,
    pub(super) char_band: Vec<u8>,
    /// How much a weakened wooden floor slab is bowing/sagging before snapping (0..1).
    pub(super) sag: Vec<f32>,
    feet: Vec<u8>,
    /// Panels whose boxes have been given as lost.
    told: Vec<bool>,
    depth: Vec<u8>,
    /// Floors that are made of panels, one bit each.
    pub(super) open: u8,
    /// First box and room of each floor among the solids, once it is open.
    room: [(u32, u32); FLOORS],
    whole: [(u32, u32); FLOORS],
    heap: Heap,
    pub(super) heap_boxes: (u32, u32),
    shown: Vec<Shown>,
    /// Rubble that has not been piled up yet.
    loose: bool,
}

/// A part in the air.
struct Fall {
    building: u16,
    panel: u16,
    wait: f32,
    /// How far it has come down and how fast.
    drop: f32,
    speed: f32,
    drift: Vec2,
    lean: f32,
    spin: f32,
    axis: Vec3,
}

#[derive(Default)]
pub(super) struct Ruins {
    /// Boxes of the untouched town.
    pristine: usize,
    falls: Vec<Fall>,
    /// Active panel fires across all buildings (capped at `fire::MAX_FIRES`).
    pub(super) fires: Vec<super::fire::Burn>,
    /// Accumulator for the 5 Hz fire propagation tick.
    pub(super) fire_tick: f32,
    /// Creaking floor positions emitted since last query.
    pub(super) creaks: Vec<Vec3>,
    /// What happened since the last time that the game asked.
    notes: Vec<Broken>,
    lost: Vec<Aabb>,
    /// Area whose paths have changed.
    stale: Option<(Vec2, Vec2)>,
    changed: bool,
    pub(super) any: bool,
}

/// What the game has to know after a frame.
pub struct News<'a> {
    pub notes: &'a mut Vec<Broken>,
    /// Boxes that are not there any more: whoever slept on one has to wake up.
    pub lost: &'a mut Vec<Aabb>,
    /// Paths to look at again.
    pub stale: Option<(Vec2, Vec2)>,
    /// The shadows and what is drawn have changed.
    pub changed: bool,
}

/// How a building is, for the console.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Report {
    pub building: usize,
    pub panels: usize,
    pub gone: usize,
    pub falling: usize,
    pub fires: usize,
    pub open: u8,
    pub heap: f32,
}

impl Building {
    pub(super) fn local(&self, p: Vec3) -> Vec3 {
        let v = Vec2::new(p.x, p.z) - self.at;
        let q = match self.turn {
            0 => v,
            1 => Vec2::new(-v.y, v.x),
            2 => -v,
            _ => Vec2::new(v.y, -v.x),
        };
        Vec3::new(q.x, p.y - self.base, q.y)
    }
}

impl Wreck {
    fn new(b: &Building, p: &Panels) -> Self {
        let (mut lo, mut hi) = (Vec2::MAX, Vec2::MIN);
        for q in p.list.iter().filter(|q| q.beam && q.storey == 0) {
            lo = lo.min(Vec2::new(q.lo.x, q.lo.z));
            hi = hi.max(Vec2::new(q.hi.x, q.hi.z));
        }
        let size = (hi - lo).round().max(Vec2::ONE);
        let (w, h) = (size.x as usize, size.y as usize);
        let n = p.list.len();
        Self {
            hp: p.list.iter().map(|q| q.hp).collect(),
            heat: vec![0.0; n],
            char: vec![0.0; n],
            char_band: vec![0; n],
            sag: vec![0.0; n],
            feet: p.struts.feet.clone(),
            told: vec![false; n],
            depth: vec![0; n],
            open: 0,
            room: [(0, 0); FLOORS],
            whole: b.floors,
            heap: Heap { lo: (lo + hi - size) * 0.5, w, h, load: vec![0.0; w * h], height: vec![0.0; w * h] },
            heap_boxes: (0, 0),
            shown: Vec::new(),
            loose: false,
        }
    }
}

impl Heap {
    fn cell(&self, p: Vec2) -> Option<usize> {
        let q = (p - self.lo).floor();
        (q.x >= 0.0 && q.y >= 0.0 && q.x < self.w as f32 && q.y < self.h as f32).then(|| q.y as usize * self.w + q.x as usize)
    }

    fn middle(&self, i: usize) -> Vec2 {
        self.lo + Vec2::new((i % self.w) as f32 + 0.5, (i / self.w) as f32 + 0.5)
    }

    /// Spreads `volume` over the squares under a box.
    fn add(&mut self, lo: Vec3, hi: Vec3, volume: f32) {
        let (a, b) = ((Vec2::new(lo.x, lo.z) - self.lo).floor(), (Vec2::new(hi.x, hi.z) - self.lo).floor());
        let clip = |v: f32, n: usize| v.clamp(0.0, n as f32 - 1.0) as usize;
        let (x, z) = (clip(a.x, self.w)..=clip(b.x, self.w), clip(a.y, self.h)..=clip(b.y, self.h));
        let share = volume / ((x.end() - x.start() + 1) * (z.end() - z.start() + 1)) as f32;
        for j in z {
            for i in x.clone() {
                self.load[j * self.w + i] += share;
            }
        }
    }

    /// Lets what fell slide down until it can be walked on. `cap` is the highest that each square gets.
    fn settle(&mut self, cap: impl Fn(Vec2) -> f32) {
        let (w, h) = (self.w, self.h);
        for _ in 0..40 {
            let mut moved = 0.0f32;
            for i in 0..w * h {
                for (n, there) in [(i + 1, i % w + 1 < w), (i + w, i / w + 1 < h)] {
                    if there {
                        let over = self.load[i] - self.load[n];
                        let flow = (over.abs() - SLOPE * 0.7).max(0.0) * 0.45 * over.signum();
                        self.load[i] -= flow;
                        self.load[n] += flow;
                        moved = moved.max(flow.abs());
                    }
                }
            }
            if moved < 0.01 {
                break;
            }
        }
        for i in 0..w * h {
            let edge = (i % w).min(w - 1 - i % w).min(i / w).min(h - 1 - i / w) as f32;
            self.height[i] = self.load[i].min(cap(self.middle(i))).min(SLOPE * (edge + 0.5));
        }
        // No square is higher than its neighbors by more than a step
        for pass in 0..4 {
            for k in 0..w * h {
                let i = if pass % 2 == 0 { k } else { w * h - 1 - k };
                let (x, z) = ((i % w) as i32, (i / w) as i32);
                for (dx, dz) in [(1, 0), (0, 1), (1, 1), (-1, 1), (-1, 0), (0, -1), (-1, -1), (1, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    if nx >= 0 && nz >= 0 && nx < w as i32 && nz < h as i32 {
                        self.height[i] = self.height[i].min(self.height[nz as usize * w + nx as usize] + SLOPE);
                    }
                }
            }
        }
    }
}

/// The ray goes through the box, without counting its skin, before `far`.
pub(super) fn passes(b: &Aabb, from: Vec3, dir: Vec3, far: f32) -> bool {
    let skin = ((b.max - b.min) * 0.3).min(Vec3::splat(0.06));
    let inner = Aabb { min: b.min + skin, max: b.max - skin };
    inner.enter_ray(from, dir).is_some_and(|t| t < far - 0.05)
}

fn first_mesh() -> usize {
    MeshId::ALL_COUNT + city_meshes::count()
}

impl Town {
    /// Boxes of the floors `ks` of a building, the rubble with those of the ground.
    pub(super) fn boxes<'a>(&'a self, b: &'a Building, ks: std::ops::Range<usize>) -> impl Iterator<Item = &'a Body> + 'a {
        let heap = if ks.start == 0 { b.wreck.as_ref().map_or((0, 0), |w| w.heap_boxes) } else { (0, 0) };
        let heap = &self.solids[heap.0 as usize..heap.1 as usize];
        b.floors[ks].iter().flat_map(move |&(from, to)| &self.solids[from as usize..to as usize]).chain(heap)
    }

    /// Whether floor `k` of building `i` is made of panels.
    pub fn is_open(&self, i: usize, k: usize) -> bool {
        self.buildings[i].wreck.as_ref().is_some_and(|w| w.open >> k & 1 == 1)
    }

    pub fn is_damaged(&self) -> bool {
        self.ruins.any
    }

    pub(super) fn begin_ruins(&mut self) {
        self.ruins.pristine = self.solids.len();
    }

    /// Everything as it was built.
    pub fn restore(&mut self) {
        if !self.ruins.any {
            return;
        }
        for b in &mut self.buildings {
            if let Some(w) = b.wreck.take() {
                b.floors = w.whole;
            }
        }
        self.solids.truncate(self.ruins.pristine);
        self.ramps.iter_mut().for_each(|r| r.gone = false);
        self.ports.iter_mut().for_each(|p| p.gone = false);
        let r = &mut self.ruins;
        (r.any, r.stale, r.changed) = (false, None, true);
        r.falls.clear();
        r.fires.clear();
        r.fire_tick = 0.0;
        r.creaks.clear();
        r.notes.clear();
        r.lost.clear();
    }

    /// An explosion at `at` that does `power` of damage next to it and nothing from `reach` meters on. Says whether
    /// something broke; the boxes that are gone come in `news`.
    pub fn blast(&mut self, at: Vec3, reach: f32, power: f32) -> bool {
        let mut broke = false;
        for i in 0..self.buildings.len() {
            if self.buildings[i].gap(at) < reach {
                broke |= self.blast_one(i, at, reach, power);
            }
        }
        broke
    }

    fn blast_one(&mut self, i: usize, at: Vec3, reach: f32, power: f32) -> bool {
        let b = &self.buildings[i];
        let p = panels(b.kind);
        let local = b.local(at);
        let near: Vec<Aabb> = self.boxes(b, 0..FLOORS).map(|s| s.aabb).filter(|c| at.clamp(c.min, c.max).distance_squared(at) < reach * reach).collect();
        let mut hits: Vec<(usize, f32)> = Vec::new();
        for (n, q) in p.list.iter().enumerate() {
            let hp = b.wreck.as_ref().map_or(q.hp, |w| w.hp[n]);
            let own = q.solid != Solid::No || q.shape == Shape::Hidden;
            if hp <= 0.0 || hp.is_infinite() || !own || q.solid == Solid::Step && !q.beam {
                continue;
            }
            let face = local.clamp(q.span.0, q.span.1);
            let d = face.distance(local);
            // Not all panels are as strong as each other, so the hole has a ragged edge
            let luck = 0.88 + 0.24 * hash2(n as i32 * 7 + i as i32, (face.x * 3.0) as i32);
            let hurt = power * (1.0 - d / reach) * luck;
            if d >= reach || hurt < 4.0 {
                continue;
            }
            let to = b.place(face) - at;
            let far = to.length();
            let hidden = far > 0.1 && near.iter().any(|c| passes(c, at, to / far, far));
            hits.push((n, if hidden { hurt * SHELTERED } else { hurt }));
        }
        hits.retain(|h| h.1 >= 4.0);
        self.damage(i, &hits, Some(at))
    }

    /// Something heavy that drives into the walls: its nose is `half` wide around `at` and goes to `dir` at `speed`.
    pub fn ram(&mut self, at: Vec3, dir: Vec2, half: f32, speed: f32, weight: f32) -> bool {
        let across = dir.perp();
        let mut broke = false;
        for i in 0..self.buildings.len() {
            let b = &self.buildings[i];
            if !b.holds(Vec2::new(at.x, at.z), half + 1.0) {
                continue;
            }
            let p = panels(b.kind);
            let mut hits: Vec<(usize, f32)> = Vec::new();
            for (n, q) in p.list.iter().enumerate() {
                let hp = b.wreck.as_ref().map_or(q.hp, |w| w.hp[n]);
                if hp <= 0.0 || hp.is_infinite() || q.solid != Solid::Body || q.lo.y > at.y - b.base + 2.2 || q.hi.y < at.y - b.base + STEP {
                    continue;
                }
                let c = b.boxed(q.lo, q.hi);
                let mid = Vec2::new(c.min.x + c.max.x, c.min.z + c.max.z) * 0.5 - Vec2::new(at.x, at.z);
                let size = Vec2::new(c.max.x - c.min.x, c.max.z - c.min.z) * 0.5;
                let (deep, wide) = (dir.abs().dot(size), across.abs().dot(size));
                if mid.dot(across).abs() < half + wide - 0.05 && (mid.dot(dir) - 0.3).abs() < deep + 0.6 {
                    hits.push((n, speed * weight));
                }
            }
            broke |= self.damage(i, &hits, Some(at - Vec3::new(dir.x, 0.0, dir.y) * 2.0));
        }
        broke
    }

    /// A bullet that ends at `at`: it only wears what is already damaged.
    pub fn nick(&mut self, at: Vec3, damage: f32) {
        if !self.ruins.any {
            return;
        }
        let Some(i) = self.at(Vec2::new(at.x, at.z)).filter(|i| self.is_open(*i, self.buildings[*i].storey(at.y))) else { return };
        let b = &self.buildings[i];
        let (p, local) = (panels(b.kind), b.local(at));
        let (from, to) = p.floors[b.storey(at.y).min(FLOORS - 1)];
        let hp = &b.wreck.as_ref().expect("an open floor").hp;
        let on = |q: &Panel| q.solid == Solid::Body && local.clamp(q.lo, q.hi).distance_squared(local) < 0.01;
        if let Some(n) = (from as usize..to as usize).find(|&n| hp[n] > 0.0 && on(&p.list[n])) {
            self.damage(i, &[(n, damage)], None);
        }
    }

    /// Takes health from some panels of a building; what breaks, breaks here.
    pub(super) fn damage(&mut self, i: usize, hits: &[(usize, f32)], from: Option<Vec3>) -> bool {
        if hits.is_empty() {
            return false;
        }
        let p = panels(self.buildings[i].kind);
        self.ensure_wreck(i, p);
        let w = self.buildings[i].wreck.as_mut().expect("just made");
        let (mut broken, mut touched) = (Vec::new(), 0u8);
        for &(n, hurt) in hits {
            let q = &p.list[n];
            if w.hp[n] <= 0.0 {
                continue;
            }
            w.hp[n] = (w.hp[n] - hurt).max(0.0);
            if q.is_slab() && q.stuff == Stuff::Wood && w.hp[n] > 0.0 && w.hp[n] < q.hp * 0.65 {
                let target_sag = (1.0 - w.hp[n] / (q.hp * 0.65)).clamp(0.0, 1.0);
                if target_sag > w.sag[n] + 0.08 {
                    w.sag[n] = target_sag;
                    touched |= 1 << q.storey;
                }
            }
            if w.hp[n] <= 0.0 {
                broken.push(n);
                touched |= 1 << q.storey;
            } else if w.hp[n] < q.hp * 0.7 {
                touched |= 1 << q.storey;
            }
        }
        if touched != 0 {
            self.collapse(i, p, &broken, touched, from);
        }
        !broken.is_empty()
    }

    pub(super) fn ensure_wreck(&mut self, i: usize, p: &'static Panels) {
        if self.buildings[i].wreck.is_none() {
            let w = Wreck::new(&self.buildings[i], p);
            self.buildings[i].wreck = Some(Box::new(w));
            self.ruins.falls.reserve(FALLS.saturating_sub(self.ruins.falls.capacity()));
            self.ruins.notes.reserve(NOTES.saturating_sub(self.ruins.notes.capacity()));
            self.ruins.any = true;
        }
    }

    /// Heavy weight (vehicles, exosuit, big creatures, crowds) standing on an upper wooden floor
    /// weakens, sags, creaks, and eventually breaks through the floorboards.
    pub fn weigh_floor(&mut self, at: Vec3, kilos: f32, dt: f32) -> bool {
        if kilos < 350.0 {
            return false;
        }
        let Some(i) = self.at(Vec2::new(at.x, at.z)) else { return false };
        let b = &self.buildings[i];
        let over = at.y - b.base;
        if over < 1.5 {
            return false;
        }
        let p = panels(b.kind);
        let local = b.local(at);
        let hit = (0..p.list.len()).find(|&n| {
            let q = &p.list[n];
            q.is_slab()
                && q.stuff == Stuff::Wood
                && q.beam
                && (q.hi.y - over).abs() < 0.35
                && local.x >= q.lo.x - 0.15
                && local.x <= q.hi.x + 0.15
                && local.z >= q.lo.z - 0.15
                && local.z <= q.hi.z + 0.15
        });
        let Some(n) = hit else { return false };
        let q = &p.list[n];
        let already_weak = self.buildings[i].wreck.as_ref().is_some_and(|w| w.hp[n] < q.hp * 0.75 || w.char[n] > 0.2);
        // Intact wooden floors hold normal soldiers; vehicles (>= 1,200 kg), exosuits, or heavy loads on weakened boards wear them down.
        let threshold = if already_weak { 350.0 } else { 850.0 };
        if kilos < threshold {
            return false;
        }
        let rate = (kilos - threshold * 0.5) * if already_weak { 0.045 } else { 0.030 };
        self.ensure_wreck(i, p);
        let w = self.buildings[i].wreck.as_mut().expect("just made");
        if w.hp[n] <= 0.0 {
            return false;
        }
        let was_sag = w.sag[n];
        let prev_hp = w.hp[n];
        let dmg = rate * dt;
        // Let planks visibly sag and creak for a beat before snapping.
        if prev_hp - dmg <= 0.0 && w.sag[n] < 0.92 {
            w.hp[n] = (q.hp * 0.08).min(prev_hp);
            w.sag[n] = (w.sag[n] + dt * 2.2).min(1.0);
            if was_sag < 0.35 && self.ruins.creaks.len() < 16 {
                self.ruins.creaks.push(at);
            }
            if (w.sag[n] * 4.0) as u8 != (was_sag * 4.0) as u8 {
                let open_mask = 1u8 << q.storey;
                if w.open & open_mask == 0 {
                    let mut wreck = self.buildings[i].wreck.take().expect("checked");
                    self.open_floor(i, p, &mut wreck, q.storey as usize);
                    wreck.open |= open_mask;
                    self.buildings[i].wreck = Some(wreck);
                }
                self.redraw(i);
            }
            return false;
        }
        if was_sag < 0.25 && prev_hp < q.hp * 0.65 && self.ruins.creaks.len() < 16 {
            self.ruins.creaks.push(at);
        }
        self.damage(i, &[(n, dmg)], Some(at + Vec3::Y))
    }

    /// Takes `broken` away, and everything that hung from it or is left without anything under it.
    fn collapse(&mut self, i: usize, p: &'static Panels, broken: &[usize], mut touched: u8, from: Option<Vec3>) {
        let mut wreck = self.buildings[i].wreck.take().expect("a damaged building");
        let w = &mut *wreck;
        let b = &self.buildings[i];
        for &n in broken {
            w.feet[n] = GONE;
            let q = &p.list[n];
            if self.ruins.notes.len() < NOTES {
                let c = b.boxed(q.span.0, q.span.1);
                let at = (c.min + c.max) * 0.5;
                let push = from.map_or(Vec3::ZERO, |f| (at - f).normalize_or(Vec3::Y) * 5.0);
                self.ruins.notes.push(Broken { at, half: (c.max - c.min) * 0.5, stuff: q.stuff, mat: q.mat, col: tint(b, q), push, mass: q.volume() * q.stuff.density(), landed: false });
            }
            // Part of it stays at the foot of the hole
            if q.lo.y < STOREY {
                w.heap.add(q.lo, q.hi, q.volume() * if q.stuff == Stuff::Wood { 0.12 } else { 0.28 });
                w.loose = true;
            }
        }
        let mut dead: Vec<bool> = w.hp.iter().map(|hp| *hp <= 0.0).collect();
        if broken.iter().any(|&n| p.list[n].beam) {
            p.struts.hold(&w.feet, &mut w.depth);
            let mid = self.at_middle(i);
            for (n, q) in p.list.iter().enumerate() {
                if !q.beam || dead[n] || w.depth[n] != NEVER {
                    continue;
                }
                (w.hp[n], w.feet[n], dead[n]) = (0.0, GONE, true);
                touched |= 1 << q.storey;
                self.ruins.drop(b, i, n, q, mid);
            }
        }
        // Whatever hung from them goes too: the paint, the furniture and what is on it
        loop {
            let mut more = false;
            for (n, q) in p.list.iter().enumerate() {
                if !dead[n] && q.host != NOBODY && dead[q.host as usize] {
                    (w.hp[n], w.feet[n], dead[n], more) = (0.0, GONE, true, true);
                    touched |= 1 << q.storey;
                    // Only what is big enough to be missed is seen falling
                    if q.volume() > 0.25 && q.outer && q.lo.y > 1.0 {
                        self.ruins.drop(b, i, n, q, Vec2::ZERO);
                    }
                }
            }
            if !more {
                break;
            }
        }
        let floors = w.open | touched;
        for k in 0..FLOORS {
            if touched >> k & 1 == 1 {
                self.open_floor(i, p, w, k);
            }
        }
        w.open = floors;
        // Flights that are gone, and windows without a floor to stand on
        for r in self.ramps.iter_mut().filter(|r| r.building as usize == i) {
            r.gone |= p.flights.get(r.storey as usize).is_some_and(|f| dead[*f as usize]);
        }
        self.buildings[i].wreck = Some(wreck);
        for n in 0..self.ports.len() {
            let port = self.ports[n];
            if port.building as usize == i && port.storey > 0 && !port.gone {
                self.ports[n].gone = self.floor(Vec2::new(port.post.x, port.post.z), port.post.y) < port.post.y - 0.3;
            }
        }
        self.redraw(i);
        let b = &self.buildings[i];
        self.ruins.touch(b.lo - 1.0, b.hi + 1.0);
    }

    fn at_middle(&self, i: usize) -> Vec2 {
        (self.buildings[i].lo + self.buildings[i].hi) * 0.5
    }

    /// Changes the boxes of floor `k` for those of the panels that are left.
    pub(super) fn open_floor(&mut self, i: usize, p: &Panels, w: &mut Wreck, k: usize) {
        let (from, to) = p.floors[k];
        let list = from as usize..to as usize;
        let b = &self.buildings[i];
        if w.open >> k & 1 == 0 {
            let first = self.solids.len() as u32;
            let n = list.clone().filter(|&n| p.list[n].solid != Solid::No).count() as u32;
            w.room[k] = (first, n);
            self.solids.resize((first + n) as usize, Body { aabb: Aabb { min: Vec3::ZERO, max: Vec3::ZERO }, step: false, wall: false, heap: false });
        }
        let (first, room) = w.room[k];
        let lost = &mut self.ruins.lost;
        let mut at = first as usize;
        for n in list {
            let q = &p.list[n];
            if q.solid == Solid::No {
                continue;
            }
            let aabb = b.boxed(q.lo, q.hi);
            if w.hp[n] > 0.0 {
                self.solids[at] = Body { aabb, step: q.solid == Solid::Step, wall: q.outer, heap: false };
                at += 1;
            } else if !std::mem::replace(&mut w.told[n], true) && lost.len() < NOTES * 2 {
                lost.push(aabb);
            }
        }
        debug_assert!(at as u32 <= first + room);
        self.buildings[i].floors[k] = (first, at as u32);
    }

    /// Piles up what has fallen in building `i`.
    fn pile(&mut self, i: usize) {
        let mut wreck = self.buildings[i].wreck.take().expect("a damaged building");
        let (p, w) = (panels(self.buildings[i].kind), &mut *wreck);
        w.loose = false;
        let (from, to) = p.floors[1];
        let roofed: Vec<(Vec3, Vec3)> = (from as usize..to as usize).filter(|&n| w.hp[n] > 0.0 && p.list[n].is_slab()).map(|n| (p.list[n].lo, p.list[n].hi)).collect();
        w.heap.settle(|c| if roofed.iter().any(|r| c.x > r.0.x && c.x < r.1.x && c.y > r.0.z && c.y < r.1.z) { HEAP_INDOORS } else { HEAP });
        if w.heap_boxes == (0, 0) {
            let first = self.solids.len() as u32;
            self.solids.resize(self.solids.len() + w.heap.load.len(), Body { aabb: Aabb { min: Vec3::ZERO, max: Vec3::ZERO }, step: false, wall: false, heap: true });
            w.heap_boxes = (first, first);
        }
        let mut at = w.heap_boxes.0 as usize;
        for (n, h) in w.heap.height.iter().enumerate().filter(|(_, h)| **h > THIN) {
            let c = w.heap.middle(n);
            let aabb = self.buildings[i].boxed(Vec3::new(c.x - 0.5, 0.0, c.y - 0.5), Vec3::new(c.x + 0.5, *h, c.y + 0.5));
            self.solids[at] = Body { aabb, step: false, wall: false, heap: true };
            at += 1;
        }
        w.heap_boxes.1 = at as u32;
        let b = &mut self.buildings[i];
        b.wreck = Some(wreck);
        let (lo, hi) = (b.lo - 1.0, b.hi + 1.0);
        self.redraw(i);
        self.ruins.touch(lo, hi);
    }

    /// Makes again the list of what is drawn of building `i`.
    pub(super) fn redraw(&mut self, i: usize) {
        let mut wreck = self.buildings[i].wreck.take().expect("a damaged building");
        let (b, w) = (&self.buildings[i], &mut *wreck);
        let (p, model) = (panels(b.kind), b.model());
        w.shown.clear();
        for (n, q) in p.list.iter().enumerate() {
            if w.hp[n] <= 0.0 || q.shape == Shape::Hidden || w.open >> q.storey & 1 == 0 {
                continue;
            }
            let c = b.boxed(q.lo, q.hi);
            // Soot, fire charring and cracks on what has been hit; the lamps are out
            let k = if q.hp.is_infinite() { 1.0 } else { 0.55 + 0.45 * (w.hp[n] / q.hp) };
            let k = if q.mat == MAT_GLOW { 0.12 } else { k * (0.95 + 0.1 * hash2(n as i32, 3)) };
            let char_k = w.char[n].clamp(0.0, 1.0);
            let mut t = tint(b, q).map(|v| v * k);
            if char_k > 0.01 {
                const CHARCOAL: [f32; 3] = [0.07, 0.055, 0.045];
                for ch in 0..3 {
                    t[ch] = t[ch] + (CHARCOAL[ch] - t[ch]) * char_k;
                }
            }
            let mut local_at = q.at;
            let sag = w.sag[n];
            if sag > 0.02 && q.is_slab() {
                let mid = q.middle();
                let sign = if hash2(n as i32, 11) > 0.5 { 1.0 } else { -1.0 };
                let tilt = Quat::from_euler(glam::EulerRot::YXZ, 0.0, 0.09 * sag * sign, 0.07 * sag * -sign);
                let drop = Vec3::new(0.0, -0.15 * sag, 0.0);
                local_at = Mat4::from_translation(mid + drop) * Mat4::from_quat(tilt) * Mat4::from_translation(-mid) * q.at;
            }
            let mesh = MeshIndex(first_mesh() + panels::mesh(q.shape, q.mat));
            w.shown.push((mesh, InstanceRaw::new(model * local_at, [t[0], t[1], t[2], 1.0]), (c.min + c.max) * 0.5, (c.max - c.min).length() * 0.5 + 0.05, q.outer));

            // Splintered / jagged edges where this surviving panel borders a broken hole.
            if q.beam && q.shape == Shape::Block {
                let mut splinters = 0u8;
                let qmid = q.middle();
                for &nb in p.struts.neighbors(n) {
                    let j = nb as usize;
                    if w.hp[j] > 0.0 || splinters >= 2 {
                        continue;
                    }
                    let r = &p.list[j];
                    if r.storey != q.storey {
                        continue;
                    }
                    let diff = r.middle() - qmid;
                    let horiz = Vec2::new(diff.x, diff.z);
                    if horiz.length_squared() < 0.04 {
                        continue;
                    }
                    let edge_pt = r.middle().clamp(q.lo, q.hi);
                    let dir = Vec3::new(horiz.x, 0.0, horiz.y).normalize();
                    let out = edge_pt + dir * 0.14;
                    let yaw = dir.x.atan2(dir.z);
                    let tilt = if q.is_slab() { 0.22 } else { 0.12 };
                    let rot = Quat::from_euler(glam::EulerRot::YXZ, yaw, tilt, (hash2(n as i32 + j as i32, 7) - 0.5) * 0.4);
                    let scale = if q.is_slab() { Vec3::new(0.36, 0.09, 0.28) } else { Vec3::new(0.26, 0.34, 0.22) };
                    let sm = Mat4::from_scale_rotation_translation(scale, rot, out);
                    let chunk_mesh = MeshIndex(first_mesh() + panels::chunk(q.mat, n + j));
                    w.shown.push((chunk_mesh, InstanceRaw::new(model * sm, [t[0] * 0.9, t[1] * 0.9, t[2] * 0.9, 1.0]), b.place(out), 0.45, q.outer));
                    splinters += 1;
                }
            }
        }
        for &(storey, host, slot) in &p.signs {
            if w.open >> storey & 1 == 1 && (host == NOBODY || w.hp[host as usize] > 0.0) {
                let center = (b.lo + b.hi) * 0.5;
                w.shown.push((MeshIndex(first_mesh() + panels::sign(slot)), b.instance.with_color([1.0; 4]), Vec3::new(center.x, b.base + storey as f32 * STOREY + 1.6, center.y), (b.hi - b.lo).length() * 0.5 + 2.0, true));
            }
        }
        let wooden = p.list.iter().any(|q| q.beam && q.outer && q.storey == 0 && q.stuff == Stuff::Wood);
        for (n, h) in w.heap.height.iter().enumerate().filter(|(_, h)| **h > THIN) {
            let c = w.heap.middle(n);
            let turn = Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2 * (hash2(n as i32, 5) * 4.0).floor());
            let at = Mat4::from_translation(Vec3::new(c.x, 0.0, c.y)) * turn * Mat4::from_scale(Vec3::new(1.0, *h * 1.02, 1.0));
            let mesh = MeshIndex(first_mesh() + panels::heap(wooden, n * 7 / 3));
            w.shown.push((mesh, InstanceRaw::new(model * at, [1.0; 4]), b.place(Vec3::new(c.x, h * 0.5, c.y)), 1.4, true));
        }
        self.buildings[i].wreck = Some(wreck);
        self.ruins.changed = true;
    }

    /// Moves what falls. Nothing to do costs nothing.
    pub fn update_ruins(&mut self, dt: f32) {
        if !self.ruins.any {
            return;
        }
        let mut falls = std::mem::take(&mut self.ruins.falls);
        let mut k = 0;
        while k < falls.len() {
            let f = &mut falls[k];
            f.wait -= dt;
            if f.wait > 0.0 {
                k += 1;
                continue;
            }
            let b = &self.buildings[f.building as usize];
            let q = &panels(b.kind).list[f.panel as usize];
            let c = b.boxed(q.lo, q.hi);
            f.speed += GRAVITY * dt;
            f.drop += f.speed * dt;
            f.lean = (f.lean + f.spin * dt).clamp(-0.9, 0.9);
            let mid = (c.min + c.max) * 0.5 + Vec3::new(f.drift.x, 0.0, f.drift.y) * f.drop;
            let half = (c.max - c.min) * 0.5;
            let bottom = c.min.y - f.drop;
            let ground = self.floor(Vec2::new(mid.x, mid.z), bottom.max(b.base) + 0.05);
            if bottom > ground {
                k += 1;
                continue;
            }
            let (speed, i) = (f.speed, f.building as usize);
            let mass = q.volume() * q.stuff.density();
            let at = Vec3::new(mid.x, ground, mid.z);
            if self.ruins.notes.len() < NOTES {
                self.ruins.notes.push(Broken { at, half, stuff: q.stuff, mat: q.mat, col: tint(b, q), push: Vec3::NEG_Y * speed, mass, landed: true });
            }
            let (local, over) = (b.local(at), ground - b.base);
            let flat = Vec3::new(1.0, 0.0, 1.0);
            let size = (q.hi - q.lo) * 0.5;
            falls.swap_remove(k);
            if over < HEAP + 0.1 {
                // Broken things take more room than whole ones
                let w = self.buildings[i].wreck.as_mut().expect("it fell from there");
                w.heap.add(local - size * flat, local + size * flat, q.volume() * 1.25);
                w.loose = true;
            } else {
                // On a floor that is still there: it may bring it down too
                let p = panels(self.buildings[i].kind);
                let w = self.buildings[i].wreck.as_ref().expect("it fell from there");
                let under = |q: &Panel| q.is_slab() && (q.hi.y - over).abs() < 0.12 && q.beam && local.x >= q.lo.x && local.x <= q.hi.x && local.z >= q.lo.z && local.z <= q.hi.z;
                if let Some(n) = p.list.iter().enumerate().position(|(n, q)| w.hp[n] > 0.0 && under(q)) {
                    // `damage` may add more of them
                    self.ruins.falls = falls;
                    self.damage(i, &[(n, mass * speed * BLOW)], None);
                    falls = std::mem::take(&mut self.ruins.falls);
                }
            }
        }
        self.ruins.falls = falls;
        if self.ruins.falls.is_empty() {
            self.pile_up();
        }
    }

    fn pile_up(&mut self) {
        for i in 0..self.buildings.len() {
            if self.buildings[i].wreck.as_ref().is_some_and(|w| w.loose) {
                self.pile(i);
            }
        }
    }

    /// What happened since the last time. The game empties the lists.
    pub fn news(&mut self) -> News<'_> {
        let r = &mut self.ruins;
        // While things fall the paths change every moment: they are done once
        let stale = if r.falls.is_empty() { r.stale.take() } else { None };
        News { notes: &mut r.notes, lost: &mut r.lost, stale, changed: std::mem::take(&mut r.changed) }
    }

    pub fn has_news(&self) -> bool {
        self.ruins.any && (!self.ruins.falls.is_empty() || !self.ruins.fires.is_empty() || !self.ruins.notes.is_empty() || !self.ruins.lost.is_empty() || self.ruins.changed || self.ruins.stale.is_some()) || self.ruins.changed
    }

    /// Low walls and heaps of the damaged buildings, for whoever looks for cover.
    pub fn low_walls(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        if !self.ruins.any {
            return;
        }
        for b in self.buildings.iter().filter(|b| b.wreck.is_some() && b.holds(p, radius)) {
            for s in self.boxes(b, 0..1).filter(|s| !s.step && s.aabb.min.y < b.base + 0.3 && s.aabb.max.y > b.base + 0.6 && s.aabb.max.y < b.base + 1.7) {
                f(&s.aabb);
            }
        }
    }

    /// Height of the top of the rubble at `p`, or `f32::MIN` where there is none.
    pub fn heap(&self, p: Vec2) -> f32 {
        if !self.ruins.any {
            return f32::MIN;
        }
        let Some(b) = self.buildings.iter().find(|b| b.wreck.is_some() && b.holds(p, 0.0)) else { return f32::MIN };
        let q = b.local(Vec3::new(p.x, 0.0, p.y));
        let h = &b.wreck.as_ref().expect("checked").heap;
        b.base + h.cell(Vec2::new(q.x, q.z)).map_or(0.0, |c| h.height[c]).max(0.0)
    }

    /// Whether something solid is over somebody at `p`, on a building with damage.
    pub(super) fn covered(&self, b: &Building, p: Vec3) -> bool {
        self.boxes(b, 0..FLOORS).any(|s| !s.step && s.aabb.min.y > p.y + 1.0 && p.x >= s.aabb.min.x && p.x <= s.aabb.max.x && p.z >= s.aabb.min.z && p.z <= s.aabb.max.z)
    }

    pub fn report(&self, i: usize) -> Report {
        let b = &self.buildings[i];
        let list = &panels(b.kind).list;
        let gone = b.wreck.as_ref().map_or(0, |w| w.hp.iter().zip(list).filter(|(hp, q)| **hp <= 0.0 && q.beam).count());
        Report {
            building: i,
            panels: list.iter().filter(|q| q.beam).count(),
            gone,
            falling: self.ruins.falls.iter().filter(|f| f.building as usize == i).count(),
            fires: self.ruins.fires.iter().filter(|f| f.building as usize == i).count(),
            open: b.wreck.as_ref().map_or(0, |w| w.open),
            heap: b.wreck.as_ref().map_or(0.0, |w| w.heap.height.iter().copied().fold(0.0, f32::max)),
        }
    }

    /// Whether model `n` of the plan of a building is still there.
    pub(super) fn has_model(&self, b: &Building, n: usize) -> bool {
        b.wreck.as_ref().is_none_or(|w| w.hp[panels(b.kind).models[n] as usize] > 0.0)
    }

    /// Draws the open floors of a building. `within` says which insides are looked at.
    pub(super) fn draw_wreck(&self, b: &Building, renderer: &mut Renderer, last: Option<u8>, inside: bool) {
        let Some(w) = b.wreck.as_ref() else { return };
        for (mesh, instance, center, radius, outer) in &w.shown {
            if last.is_some_and(|l| center.y > b.base + (l + 1) as f32 * STOREY - 0.05) {
                if *outer {
                    renderer.submit_static_shadow(*mesh, *instance, *center, *radius);
                }
            } else if *outer || inside {
                renderer.submit_static(*mesh, *instance, *center, *radius);
            }
        }
    }

    pub(super) fn draw_falls(&self, renderer: &mut Renderer) {
        for f in &self.ruins.falls {
            let b = &self.buildings[f.building as usize];
            let q = &panels(b.kind).list[f.panel as usize];
            let c = b.boxed(q.lo, q.hi);
            let mid = (c.min + c.max) * 0.5;
            let shift = Vec3::new(f.drift.x * f.drop, -f.drop, f.drift.y * f.drop);
            let turn = Mat4::from_translation(mid + shift) * Mat4::from_quat(Quat::from_axis_angle(f.axis, f.lean)) * Mat4::from_translation(-mid);
            let t = tint(b, q).map(|v| v * 0.8);
            renderer.submit(MeshIndex(first_mesh() + panels::mesh(q.shape, q.mat)), InstanceRaw::new(turn * b.model() * q.at, [t[0], t[1], t[2], 1.0]), mid + shift, (c.max - c.min).length() * 0.5 + 0.1);
        }
    }
}

/// Color of a panel in its place.
fn tint(b: &Building, q: &Panel) -> [f32; 3] {
    if q.outer { [q.col[0] * b.tint[0], q.col[1] * b.tint[1], q.col[2] * b.tint[2]] } else { q.col }
}

impl Ruins {
    fn touch(&mut self, lo: Vec2, hi: Vec2) {
        self.stale = Some(self.stale.map_or((lo, hi), |s| (s.0.min(lo), s.1.max(hi))));
    }

    /// Part `n` of building `i` starts to fall.
    fn drop(&mut self, b: &Building, i: usize, n: usize, q: &Panel, middle: Vec2) {
        if self.falls.len() >= FALLS || q.shape == Shape::Hidden {
            return;
        }
        let r = |k: i32| hash2(n as i32 * 3 + 1, k + i as i32);
        let mid = b.place(q.middle());
        let out = Vec2::new(mid.x, mid.z) - middle;
        // The snow over a board goes with it, without a middle to lean from
        let drift = if middle == Vec2::ZERO { Vec2::ZERO } else { out.normalize_or_zero() * (0.02 + 0.06 * r(1)) };
        let axis = Vec3::new(out.y, 0.0, -out.x).normalize_or(Vec3::X);
        let lowest = q.storey.saturating_sub(1) as f32;
        self.falls.push(Fall { building: i as u16, panel: n as u16, wait: 0.10 * lowest + 0.16 * r(2), drop: 0.0, speed: 0.0, drift, lean: 0.0, spin: (r(3) - 0.35) * 0.9, axis });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::town::Kind;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;
    use crate::game::world::World;

    const DT: f32 = 1.0 / 60.0;

    fn scene() -> (World, Nav, usize) {
        set_ground_profile(GroundProfile::Town);
        let world = World::generate(MapId::Town);
        let nav = Nav::new(&world);
        let house = world.town.as_ref().unwrap().buildings.iter().position(|b| b.kind == Kind::HouseA).unwrap();
        (world, nav, house)
    }

    fn boxes(t: &Town, i: usize) -> Vec<Aabb> {
        t.boxes(&t.buildings[i], 0..FLOORS).map(|s| s.aabb).collect()
    }

    /// Until nothing falls.
    fn settle(world: &mut World, nav: &mut Nav) -> Vec<Broken> {
        let mut all = Vec::new();
        for _ in 0..900 {
            let town = world.town.as_mut().unwrap();
            town.update_ruins(DT);
            let news = town.news();
            all.append(news.notes);
            news.lost.clear();
            if let Some((lo, hi)) = news.stale {
                nav.touch(world, lo, hi);
            }
        }
        assert!(world.town.as_ref().unwrap().ruins.falls.is_empty());
        all
    }

    /// Takes away every wall of the ground floor whose middle `which` accepts, in the axes of the building.
    fn undermine(world: &mut World, i: usize, which: impl Fn(Vec3) -> bool) {
        let town = world.town.as_mut().unwrap();
        let hits: Vec<_> = panels(town.buildings[i].kind).list.iter().enumerate().filter(|(_, q)| q.beam && q.storey == 0 && which(q.middle())).map(|(n, _)| (n, 1e6)).collect();
        town.damage(i, &hits, None);
    }

    #[test]
    fn a_hole_lets_bullets_eyes_and_people_through() {
        let (mut world, mut nav, i) = scene();
        let town = world.town.as_ref().unwrap();
        let before: Vec<_> = (0..town.buildings.len()).map(|k| boxes(town, k)).collect();
        // The right wall, between a window and the corner
        let b = &town.buildings[i];
        let (out, within) = (b.place(Vec3::new(7.6, 0.0, 4.4)), b.place(Vec3::new(3.5, 0.0, 4.4)));
        let hit = b.place(Vec3::new(5.75, 1.2, 4.4));
        let up = Vec3::Y * 1.2;
        assert!(!world.seen(out + up, within + up) && !nav.clear_to(out, within));
        for _ in 0..3 {
            world.town.as_mut().unwrap().blast(hit, 4.6, 280.0);
        }
        settle(&mut world, &mut nav);
        assert!(world.seen(out + up, within + up) && world.in_sight(within + up, out + up));
        assert!(world.town.as_ref().unwrap().trace(out + up, (within - out).normalize(), 4.0).is_none());
        assert!(nav.clear_to(out, within), "nobody can walk through the hole");
        // Somebody walks through it
        let (mut p, mut feet) = (Vec2::new(out.x, out.z), 0.0);
        let goal = Vec2::new(within.x, within.z);
        for _ in 0..400 {
            p = world.settle(p + (goal - p).clamp_length_max(0.05), 0.4, feet);
            feet = world.tread(p, feet, DT);
        }
        assert!(p.distance(goal) < 0.3, "stuck at {p}, going to {goal}");
        // The rest of the house stands, and nobody else has noticed
        let town = world.town.as_ref().unwrap();
        assert!(town.report(i).gone < 24, "{:?}", town.report(i));
        for k in (0..before.len()).filter(|k| *k != i) {
            assert!(town.buildings[k].wreck.is_none() && boxes(town, k) == before[k]);
        }
    }

    #[test]
    fn rifles_do_nothing_and_a_rocket_does() {
        let (mut world, _, i) = scene();
        let town = world.town.as_mut().unwrap();
        let hit = town.buildings[i].place(Vec3::new(5.75, 1.2, 4.4));
        (0..50).for_each(|_| town.nick(hit, 40.0));
        assert!(!town.is_damaged());
        assert!(town.blast(hit, 4.6, 260.0));
        // Far from it nothing is felt
        assert!(!town.blast(hit + Vec3::Y * 30.0, 4.6, 260.0));
    }

    #[test]
    fn what_nothing_holds_comes_down_and_the_rest_stays() {
        let (mut world, mut nav, i) = scene();
        let town = world.town.as_ref().unwrap();
        let list = &panels(town.buildings[i].kind).list;
        undermine(&mut world, i, |p| p.x > -1.5);
        let w = world.town.as_ref().unwrap().buildings[i].wreck.as_ref().unwrap();
        let there = |far: bool| {
            let (mut n, mut all) = (0, 0);
            for (k, q) in list.iter().enumerate().filter(|(_, q)| q.beam && q.storey >= 1 && if far { q.middle().x > 3.0 } else { q.middle().x < -4.5 }) {
                all += 1;
                n += (w.hp[k] > 0.0) as i32;
                assert!(w.hp[k] <= 0.0 || w.depth[k] <= panels(Kind::HouseA).struts.limit[k], "{q:?}");
            }
            n as f32 / all as f32
        };
        assert!(there(true) < 0.2, "{} of what was in the air", there(true));
        assert!(there(false) > 0.9, "only {} of what is held", there(false));
        let notes = settle(&mut world, &mut nav);
        assert!(notes.iter().filter(|n| n.landed && n.mass > 50.0).count() > 10);
        assert!(world.town.as_ref().unwrap().report(i).heap > 0.4);
    }

    #[test]
    fn a_heap_can_be_walked_over_and_the_map_comes_back() {
        let (mut world, mut nav, i) = scene();
        let town = world.town.as_ref().unwrap();
        let (before, b) = (boxes(town, i), &town.buildings[i]);
        let (lo, hi) = (b.lo, b.hi);
        undermine(&mut world, i, |_| true);
        settle(&mut world, &mut nav);
        let town = world.town.as_ref().unwrap();
        let r = town.report(i);
        assert!(r.gone == r.panels && r.heap > 0.7, "{r:?}");
        // From everywhere around to the middle, and back
        let middle = (lo + hi) * 0.5;
        for k in 0..16 {
            let start = middle + Vec2::from_angle(k as f32 * 0.39) * ((hi - lo).max_element() * 0.75 + 0.5);
            let (mut p, mut feet) = (start, 0.0);
            let mut top = 0.0f32;
            for goal in [middle, start] {
                for _ in 0..500 {
                    p = world.settle(p + (goal - p).clamp_length_max(0.05), 0.4, feet);
                    feet = world.tread(p, feet, DT);
                    top = top.max(feet);
                }
                // A car or a tree may be in the way outside
                assert!(p.distance(goal) < 0.4 || goal == start, "stuck at {p} with the feet at {feet}, going to {goal}");
            }
            assert!(top > 0.6);
        }
        // Whoever was there is on it, and not in it
        let feet = world.tread(middle, 0.0, DT);
        assert!((feet - town.heap(middle)).abs() < 0.01 && world.settle(middle, 0.4, feet).distance(middle) < 0.01);
        // The paths that were looked at again are those of a new search
        let mut fresh = Nav::new(&world);
        let (a, c) = (nav.floors.as_mut().unwrap(), fresh.floors.as_mut().unwrap());
        assert!(a.same(c));
        world.town.as_mut().unwrap().restore();
        nav.rebuild(&world);
        let town = world.town.as_ref().unwrap();
        assert!(boxes(town, i) == before && !town.is_damaged() && town.ramps.iter().all(|r| !r.gone) && town.ports.iter().all(|p| !p.gone));
        assert!(nav.floors.as_ref().unwrap().same(Nav::new(&world).floors.as_ref().unwrap()));
    }

    /// Every kind of building of both towns, hit until little is left: nothing breaks but the walls.
    #[test]
    fn all_of_them_can_be_torn_down() {
        for (map, ground) in [(MapId::Town, GroundProfile::Town), (MapId::SnowTown, GroundProfile::SnowTown)] {
            set_ground_profile(ground);
            let mut world = World::generate(map);
            let mut nav = Nav::new(&world);
            let n = world.town.as_ref().unwrap().buildings.len();
            let mut kinds: Vec<Kind> = Vec::new();
            for i in 0..n {
                let b = &world.town.as_ref().unwrap().buildings[i];
                if kinds.contains(&b.kind) {
                    continue;
                }
                kinds.push(b.kind);
                let (lo, hi, top) = (b.lo, b.hi, b.top);
                for k in 0..14 {
                    let r = |s: i32| hash2(k * 7 + i as i32, s);
                    let at = Vec3::new(lo.x + (hi.x - lo.x) * r(1), top * 0.6 * r(2), lo.y + (hi.y - lo.y) * r(3));
                    world.town.as_mut().unwrap().blast(at, 7.0, 700.0);
                    for _ in 0..20 {
                        world.town.as_mut().unwrap().update_ruins(DT);
                    }
                }
                undermine(&mut world, i, |_| true);
                settle(&mut world, &mut nav);
                let r = world.town.as_ref().unwrap().report(i);
                assert_eq!(r.gone, r.panels, "{r:?}");
            }
            assert!(nav.floors.as_ref().unwrap().same(Nav::new(&world).floors.as_ref().unwrap()));
        }
    }
}
