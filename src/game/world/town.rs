//! TOWN: houses, a supermarket, a police station, a hospital, flats, a filling station and a burger
//! joint that can be entered, floor by floor, up to the roof. The buildings are not props: their boxes
//! are kept here with their real heights, so somebody can walk over or under them.
//!
//! The inside of a building is only drawn with the camera in it or near it, or with somebody of the
//! squad there. From afar its windows are dark panes.

pub mod breach;
pub mod fire;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::math::{Aabb, Frustum, Ray};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{InstanceRaw, MeshIndex};

use super::{push_prop, Siren, SirenKind, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::city_meshes;
use crate::game::models::town::{self as model, plan, road_gap, Kind, Part, Solid, FLIGHT, MAIN, RING, RING_X, RING_Z, SIDEWALK, STOREY};
use crate::game::models::traffic::{CAR, LIGHT_BAR};

pub const ARENA: f32 = 90.0;
pub const START: Vec2 = Vec2::new(0.0, -13.0);
/// Highest step that somebody takes without climbing, and the height of a body.
pub const STEP: f32 = 0.45;
const BODY: f32 = 1.7;
/// Meters per second of somebody who walks off an edge.
const FALL: f32 = 7.5;
/// Distance at which the inside shows through the windows, for each graphics mode, and with
/// somebody of the squad in it.
const NEAR: [f32; 2] = [20.0, 30.0];
const NEAR_SQUAD: f32 = 90.0;
const FLOORS: usize = 5;

type Look = [[Option<MeshIndex>; 3]; FLOORS];

pub struct Building {
    pub kind: Kind,
    pub at: Vec2,
    /// Quarter turns; 0 looks to +Z and 1 to +X.
    pub turn: u8,
    /// Height of the ground under it, which is level.
    pub base: f32,
    instance: InstanceRaw,
    /// Outer faces of the walls.
    pub lo: Vec2,
    pub hi: Vec2,
    /// Floors with a roof over them; the roof is the next one.
    pub storeys: u8,
    /// Nobody goes up to a sloped roof.
    sloped: bool,
    top: f32,
    /// Boxes of each floor in `Town::solids`.
    floors: [(u32, u32); FLOORS],
    look: Look,
    /// Model of the whole building for the distance, if it has walls.
    plain: Option<(MeshId, InstanceRaw)>,
    /// The same with its own windows and roof, for the maps whose houses have it.
    whole: Option<MeshIndex>,
    pub tint: [f32; 3],
    /// Its damage, if it has any.
    wreck: Option<Box<breach::Wreck>>,
}

impl Building {
    /// Ball around floor `k`: middle and radius.
    fn around(&self, k: usize) -> (Vec3, f32) {
        let center = Vec3::new((self.lo.x + self.hi.x) * 0.5, self.base + (k as f32 + 0.5) * STOREY, (self.lo.y + self.hi.y) * 0.5);
        (center, ((self.hi - self.lo) * 0.5 + 1.5).length() + STOREY * 0.7)
    }

    fn turned(&self, v: Vec2) -> Vec2 {
        match self.turn {
            0 => v,
            1 => Vec2::new(v.y, -v.x),
            2 => -v,
            _ => Vec2::new(-v.y, v.x),
        }
    }

    fn model(&self) -> Mat4 {
        Mat4::from_rotation_translation(Quat::from_rotation_y(self.turn as f32 * std::f32::consts::FRAC_PI_2), Vec3::new(self.at.x, self.base, self.at.y))
    }

    pub(crate) fn place(&self, v: Vec3) -> Vec3 {
        let p = self.at + self.turned(Vec2::new(v.x, v.z));
        Vec3::new(p.x, self.base + v.y, p.y)
    }

    /// Floor of whoever has the feet at `y`, from the ground up.
    fn storey(&self, y: f32) -> usize {
        ((y - self.base) / STOREY).max(0.0) as usize
    }

    fn boxed(&self, lo: Vec3, hi: Vec3) -> Aabb {
        let (a, b) = (self.place(lo), self.place(hi));
        Aabb { min: a.min(b), max: a.max(b) }
    }

    pub fn holds(&self, p: Vec2, margin: f32) -> bool {
        p.cmpge(self.lo - margin).all() && p.cmple(self.hi + margin).all()
    }

    fn gap(&self, p: Vec3) -> f32 {
        let q = Vec3::new(p.x.clamp(self.lo.x, self.hi.x), p.y.clamp(self.base, self.top), p.z.clamp(self.lo.y, self.hi.y));
        q.distance(p)
    }
}

/// One flight of stairs in its place.
#[derive(Copy, Clone, Debug)]
pub struct Ramp {
    pub building: u16,
    pub storey: u8,
    /// Height of the ground floor.
    pub base: f32,
    pub lo: Vec2,
    pub hi: Vec2,
    /// Way up.
    pub up: Vec2,
    /// It has come down.
    pub gone: bool,
}

impl Ramp {
    pub fn holds(&self, p: Vec2) -> bool {
        !self.gone && p.cmpge(self.lo).all() && p.cmple(self.hi).all()
    }

    /// Meters from the bottom end, along the way up.
    pub fn along(&self, p: Vec2) -> f32 {
        (p - (self.lo + self.hi) * 0.5).dot(self.up) + FLIGHT as f32 * 0.5
    }

    pub fn height(&self, p: Vec2) -> f32 {
        self.base + (self.storey as f32 + self.along(p) / FLIGHT as f32) * STOREY
    }
}

/// Window or door in its place, with where to stand to shoot through it.
#[derive(Copy, Clone, Debug)]
pub struct Port {
    pub building: u16,
    pub storey: u8,
    pub hole: Aabb,
    pub post: Vec3,
    pub out: Vec2,
    pub door: bool,
    /// Nobody can stand at it any more.
    pub gone: bool,
}

/// Doorway in its place, inside or outside.
#[derive(Copy, Clone, Debug)]
pub struct Door {
    #[cfg_attr(not(test), allow(dead_code))]
    pub building: u16,
    /// Middle of it, on the floor.
    pub at: Vec3,
    /// One of its two sides; in an outer wall, the street.
    pub out: Vec2,
    pub half: f32,
}

#[derive(Copy, Clone)]
struct Body {
    aabb: Aabb,
    step: bool,
    /// Outer wall, for the orders that point at one.
    wall: bool,
    /// Rubble: whoever is at it is on it.
    heap: bool,
}

/// Where an order inside a building leads.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Target {
    /// Floor or roof.
    Floor(Vec3),
    /// Index of a port.
    Window(usize),
}

pub struct Town {
    pub buildings: Vec<Building>,
    solids: Vec<Body>,
    pub ramps: Vec<Ramp>,
    pub ports: Vec<Port>,
    pub doors: Vec<Door>,
    /// Floors with somebody of the squad, one bit each.
    crowd: Vec<u8>,
    /// Building of the player seen from above, and its last visible floor.
    pub cut: Option<(usize, u8)>,
    /// Last visible floor of every building in the command view.
    pub level: Option<u8>,
    pub night: bool,
    /// Meters from which a building is a single box with windows, for each graphics mode.
    pub far: Option<[f32; 2]>,
    /// Meters from which a house that has a mesh of the whole of it is drawn with that one. Only with the advanced renderer:
    /// TOASTER and PHOTOREAL without it stay as they were.
    pub whole_from: Option<f32>,
    /// What the camera sees: the inside of anything else is not even sent.
    pub view: Frustum,
    /// Insides drawn in the last frame: (buildings, floors).
    pub shown: std::cell::Cell<(u32, u32)>,
    ruins: breach::Ruins,
}

/// Floor of somebody with the feet at `y` over the ground. The middle of a flight is the border.
pub fn layer(y: f32) -> usize {
    ((y + STOREY * 0.5) / STOREY).max(0.0) as usize
}

impl Town {
    pub(super) fn new() -> Self {
        Self { buildings: Vec::new(), solids: Vec::new(), ramps: Vec::new(), ports: Vec::new(), doors: Vec::new(), crowd: Vec::new(), cut: None, level: None, night: false, far: None, whole_from: None, view: Frustum::from_view_proj(Mat4::IDENTITY), shown: Default::default(), ruins: Default::default() }
    }

    pub(super) fn build(&mut self, kind: Kind, at: (f32, f32), turn: u8, tint: [f32; 3]) {
        self.build_on(kind, at, turn, tint, 0.0);
    }

    /// `build` on level ground at the height `base`.
    pub(super) fn build_on(&mut self, kind: Kind, at: (f32, f32), turn: u8, tint: [f32; 3], base: f32) {
        let ground = base;
        let p = plan(kind);
        let id = self.buildings.len() as u16;
        let at = Vec2::from(at);
        let model = Mat4::from_rotation_translation(Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2), Vec3::new(at.x, ground, at.y));
        let base = MeshId::ALL_COUNT + city_meshes::count();
        let mut look: Look = Default::default();
        for (k, parts) in look.iter_mut().enumerate() {
            for (n, part) in [Part::Shell, Part::Inside, Part::Pane].into_iter().enumerate() {
                parts[n] = model::mesh(kind, k as u8, part).map(|m| MeshIndex(base + m));
            }
        }
        let mut b = Building { kind, at, turn, base: ground, instance: InstanceRaw::new(model, [tint[0], tint[1], tint[2], 1.0]), lo: at, hi: at, storeys: p.storeys, sloped: p.flights < p.storeys, top: ground, floors: [(0, 0); FLOORS], look, plain: None, whole: model::mesh(kind, 0, Part::Far).map(|m| MeshIndex(base + m)), tint, wreck: None };
        for k in 0..FLOORS {
            let first = self.solids.len() as u32;
            for piece in p.pieces.iter().filter(|q| q.storey as usize == k && q.solid != Solid::No) {
                let aabb = b.boxed(piece.lo, piece.hi);
                b.lo = b.lo.min(Vec2::new(aabb.min.x, aabb.min.z));
                b.hi = b.hi.max(Vec2::new(aabb.max.x, aabb.max.z));
                b.top = b.top.max(aabb.max.y);
                self.solids.push(Body { aabb, step: piece.solid == Solid::Step, wall: piece.is_outer(), heap: false });
            }
            b.floors[k] = (first, self.solids.len() as u32);
        }
        if p.storeys > 0 {
            let (walls, tall) = (Vec3::new(p.half.x * 2.0 + 0.3, 1.0, p.half.y * 2.0 + 0.3), p.storeys as f32 * STOREY);
            // Its sloped roof is half as high as its walls
            let (mesh, tall) = if p.gable > 0.0 { (MeshId::AmoebaFarGable, (tall + p.gable) / 1.5) } else { (MeshId::AmoebaFarHouse, tall + 0.6) };
            let c = p.wall.0;
            b.plain = Some((mesh, InstanceRaw::new(model * Mat4::from_scale(walls * Vec3::new(1.0, tall, 1.0)), [c[0] * tint[0], c[1] * tint[1], c[2] * tint[2], 1.0])));
        }
        if let Some(w) = p.well {
            let q = b.boxed(Vec3::new(w.lo.x, 0.0, w.lo.y), Vec3::new(w.hi.x, 0.0, w.hi.y));
            for storey in 0..p.flights {
                self.ramps.push(Ramp { building: id, storey, base: ground, lo: Vec2::new(q.min.x, q.min.z), hi: Vec2::new(q.max.x, q.max.z), up: b.turned(Vec2::new(0.0, w.up)), gone: false });
            }
        }
        for &(storey, middle, out, half) in &p.doors {
            let q = b.at + b.turned(middle);
            self.doors.push(Door { building: id, at: Vec3::new(q.x, ground + storey as f32 * STOREY, q.y), out: b.turned(out), half });
        }
        for o in &p.openings {
            let post = b.at + b.turned(o.post);
            self.ports.push(Port { building: id, storey: o.storey, hole: b.boxed(o.lo, o.hi), post: Vec3::new(post.x, ground + o.storey as f32 * STOREY, post.y), out: b.turned(o.out), door: o.door, gone: false });
        }
        self.buildings.push(b);
        self.crowd.push(0);
        self.begin_ruins();
    }

    /// Tops of the tables where there may be food.
    pub fn tables(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.buildings.iter().flat_map(|b| plan(b.kind).tables.iter().map(|&t| b.place(t)))
    }

    /// Building over the point `p`.
    pub fn at(&self, p: Vec2) -> Option<usize> {
        self.buildings.iter().position(|b| b.storeys > 0 && b.holds(p, 0.0))
    }

    /// Whether somebody with the feet at `p` has a roof overhead, and which building it is.
    pub fn inside(&self, p: Vec3) -> Option<(usize, u8)> {
        let i = self.at(Vec2::new(p.x, p.z))?;
        let b = &self.buildings[i];
        let k = b.storey(p.y + STEP) as u8;
        (k < b.storeys && (b.wreck.is_none() || self.covered(b, p))).then_some((i, k))
    }

    /// Zero-allocation indoor room AABB and open window/door portals for `eye`.
    /// Returns `None` when outdoors, in top-down storey cut mode, or whenever the building has any
    /// `ruins.rs` wall/panel damage (`b.wreck.is_some()`), so exterior geometry is never culled
    /// through a blown-up wall.
    #[cfg(feature = "local-water-optics")]
    pub fn indoor_portals(&self, eye: Vec3, out: &mut [wiel_engine::RoomPortal]) -> Option<((Vec3, Vec3), usize)> {
        if self.cut.is_some() || self.level.is_some() {
            return None;
        }
        let i = self.at(Vec2::new(eye.x, eye.z))?;
        let b = &self.buildings[i];
        // Strictly bypass portal culling for any damaged/breached building (`ruins.rs`).
        if b.wreck.is_some() || b.storeys == 0 {
            return None;
        }
        let storey = b.storey(eye.y) as u8;
        if storey >= b.storeys {
            return None;
        }
        let y0 = b.base + storey as f32 * STOREY;
        let y1 = y0 + STOREY;
        if eye.y < y0 || eye.y > y1 {
            return None;
        }
        let room_min = Vec3::new(b.lo.x - 0.5, y0 - 0.3, b.lo.y - 0.5);
        let room_max = Vec3::new(b.hi.x + 0.5, y1 + 0.3, b.hi.y + 0.5);
        let mut count = 0usize;
        for port in &self.ports {
            if port.building as usize != i || port.storey != storey || port.gone {
                continue;
            }
            if count >= out.len() {
                // Too many openings on this storey to fit in caller buffer: fail open conservatively.
                return None;
            }
            let center = (port.hole.min + port.hole.max) * 0.5;
            let ext = (port.hole.max - port.hole.min) * 0.5;
            let right = Vec3::new(-port.out.y, 0.0, port.out.x).normalize_or(Vec3::X);
            let hw = (ext.x.abs().max(ext.z.abs()) + 0.15).max(0.5);
            let hh = (ext.y.abs() + 0.15).max(0.5);
            out[count] = wiel_engine::RoomPortal {
                center,
                right,
                up: Vec3::Y,
                half_size: Vec2::new(hw, hh),
                open: true,
            };
            count += 1;
        }
        Some(((room_min, room_max), count))
    }

    /// Boxes that somebody with the feet at `feet` bumps into around `p`.
    pub fn bodies(&self, p: Vec2, radius: f32, feet: f32, mut f: impl FnMut(&Aabb)) {
        let (low, high) = (feet + STEP, feet + BODY);
        for b in self.buildings.iter().filter(|b| b.holds(p, radius) && low < b.top) {
            let k = b.storey(feet);
            // The slab over the head belongs to the next floor.
            for s in self.boxes(b, k.saturating_sub(1).min(FLOORS - 1)..(k + 2).min(FLOORS)) {
                let on = s.heap && p.x >= s.aabb.min.x && p.x <= s.aabb.max.x && p.y >= s.aabb.min.z && p.y <= s.aabb.max.z;
                if !s.step && !on && s.aabb.max.y > low && s.aabb.min.y < high && s.aabb.intersects_circle_xz(p, radius) {
                    f(&s.aabb);
                }
            }
        }
    }

    /// Height of the floor, the stairs or the furniture under somebody at `p`, over the ground.
    pub fn floor(&self, p: Vec2, feet: f32) -> f32 {
        let reach = feet + STEP;
        let Some(b) = self.buildings.iter().position(|b| b.holds(p, 0.0)) else { return crate::game::models::terrain_height(p.x, p.y) };
        let mut top = self.buildings[b].base;
        for r in self.ramps.iter().filter(|r| r.building as usize == b && r.holds(p)) {
            let h = r.height(p);
            if h <= reach {
                top = top.max(h);
            }
        }
        for s in self.boxes(&self.buildings[b], 0..FLOORS) {
            let c = &s.aabb;
            if !s.step && (c.max.y <= reach || s.heap) && c.max.y > top && p.x >= c.min.x && p.x <= c.max.x && p.y >= c.min.z && p.y <= c.max.z {
                top = c.max.y;
            }
        }
        top
    }

    /// Solid at the level of the street, for what drives: whole buildings' walls and their stairs.
    pub fn street(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        let ground = self.buildings.iter().find(|b| b.holds(p, radius)).map_or(0.0, |b| b.base);
        self.bodies(p, radius, ground, &mut f);
        for r in self.ramps.iter().filter(|r| r.storey == 0 && !r.gone) {
            f(&Aabb { min: Vec3::new(r.lo.x, r.base, r.lo.y), max: Vec3::new(r.hi.x, r.base + STOREY, r.hi.y) });
        }
    }

    /// Every box at the level of the street that stops somebody on foot.
    pub fn grounded(&self) -> impl Iterator<Item = &Aabb> {
        self.buildings.iter().flat_map(|b| self.boxes(b, 0..FLOORS).filter(|s| !s.step && !s.heap && s.aabb.max.y > b.base + STEP && s.aabb.min.y < b.base + BODY)).map(|s| &s.aabb)
    }

    /// Ground-floor walls and corners of buildings within `radius` of `p`.
    pub fn grounded_near(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        for b in self.buildings.iter().filter(|b| b.holds(p, radius)) {
            for s in self.boxes(b, 0..FLOORS).filter(|s| !s.step && !s.heap && s.aabb.max.y > b.base + STEP && s.aabb.min.y < b.base + BODY) {
                f(&s.aabb);
            }
        }
    }

    fn hit(&self, ray: &Ray, range: f32, last: u8) -> Option<(f32, usize, usize, &Body)> {
        let mut best = (range, None);
        for (i, b) in self.buildings.iter().enumerate() {
            let whole = Aabb { min: Vec3::new(b.lo.x, b.base - 0.1, b.lo.y), max: Vec3::new(b.hi.x, b.top, b.hi.y) };
            if !whole.enter_ray(ray.origin, ray.dir).is_some_and(|t| t < best.0) {
                continue;
            }
            for s in b.wreck.iter().flat_map(|w| &self.solids[w.heap_boxes.0 as usize..w.heap_boxes.1 as usize]) {
                if let Some(t) = s.aabb.enter_ray(ray.origin, ray.dir).filter(|t| *t < best.0) {
                    best = (t, Some((i, 0, s)));
                }
            }
            for (k, &(from, to)) in b.floors.iter().enumerate().take(last as usize + 1) {
                let slab = Aabb { min: Vec3::new(b.lo.x, b.base + k as f32 * STOREY - 0.25, b.lo.y), max: Vec3::new(b.hi.x, b.base + (k + 1) as f32 * STOREY, b.hi.y) };
                if from == to || !slab.enter_ray(ray.origin, ray.dir).is_some_and(|t| t < best.0) {
                    continue;
                }
                for s in &self.solids[from as usize..to as usize] {
                    if let Some(t) = s.aabb.enter_ray(ray.origin, ray.dir).filter(|t| *t < best.0) {
                        best = (t, Some((i, k, s)));
                    }
                }
            }
        }
        best.1.map(|(i, k, s)| (best.0, i, k, s))
    }

    /// Building that a ray meets, and how far, with only the floors that are drawn.
    pub fn struck(&self, ray: &Ray, range: f32) -> Option<(f32, usize)> {
        self.hit(ray, range, self.level.unwrap_or(FLOORS as u8)).map(|h| (h.0, h.1))
    }

    /// A building that is not there yet, from outside.
    pub fn sketch(renderer: &mut Renderer, kind: Kind, at: Vec3, turn: u8, tint: [f32; 3]) {
        let model = Mat4::from_rotation_translation(Quat::from_rotation_y(turn as f32 * std::f32::consts::FRAC_PI_2), at);
        let radius = plan(kind).half.length() + STOREY * FLOORS as f32;
        for k in 0..FLOORS as u8 {
            for (part, tint) in [(Part::Shell, tint), (Part::Pane, [1.0; 3])] {
                if let Some(m) = model::mesh(kind, k, part) {
                    renderer.submit(MeshIndex(MeshId::ALL_COUNT + city_meshes::count() + m), InstanceRaw::new(model, [tint[0], tint[1], tint[2], 1.0]), at, radius);
                }
            }
        }
    }

    /// Distance to the wall that stops a bullet.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        self.hit(&Ray { origin, dir }, range, FLOORS as u8).map(|h| h.0)
    }

    /// Floor, roof or window under the cursor, closer than `range`. Whatever is over the visible
    /// floor does not count.
    pub fn pick(&self, ray: &Ray, range: f32) -> Option<Target> {
        let last = self.level.unwrap_or(FLOORS as u8);
        let hit = self.hit(ray, range, last).filter(|h| self.buildings[h.1].storeys > 0);
        // An open window lets the ray through, so it is looked for first.
        let limit = hit.map_or(range, |h| h.0);
        let glass = self.ports.iter().enumerate().filter(|(_, p)| !p.door && !p.gone && p.storey <= last && p.out.dot(Vec2::new(ray.dir.x, ray.dir.z)) < 0.0);
        let glass = glass.filter_map(|(i, p)| p.hole.enter_ray(ray.origin, ray.dir).filter(|t| *t < limit).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = glass {
            return Some(Target::Window(i));
        }
        let (t, i, k, s) = hit?;
        let b = &self.buildings[i];
        let at = ray.origin + ray.dir * t;
        let floor = |k: usize| {
            let p = Vec2::new(at.x, at.z).clamp(b.lo + 1.0, b.hi - 1.0);
            Target::Floor(Vec3::new(p.x, b.base + k as f32 * STOREY, p.y))
        };
        if k == b.storeys as usize && b.sloped {
            return Some(floor(k - 1));
        }
        if k == b.storeys as usize || !s.wall {
            return Some(floor(k));
        }
        let near = self.ports.iter().enumerate().filter(|(_, p)| p.building as usize == i && p.storey as usize == k && !p.door && !p.gone);
        near.min_by(|a, b| a.1.post.distance_squared(at).total_cmp(&b.1.post.distance_squared(at))).map(|(i, _)| Target::Window(i)).or(Some(floor(k)))
    }

    /// Windows of the floor of port `from`, the closest first.
    pub fn windows(&self, from: usize, out: &mut Vec<Vec3>) {
        let w = self.ports[from];
        out.clear();
        out.extend(self.ports.iter().filter(|p| p.building == w.building && p.storey == w.storey && !p.door && !p.gone).map(|p| p.post));
        out.sort_unstable_by(|a, b| a.distance_squared(w.post).total_cmp(&b.distance_squared(w.post)));
        // Two windows of a corner may share the place.
        out.dedup_by(|a, b| a.distance_squared(*b) < 0.5);
    }

    /// The window at which somebody stands, and which way it looks.
    pub fn window_at(&self, p: Vec3) -> Option<Vec2> {
        self.ports.iter().find(|w| !w.door && !w.gone && w.post.distance_squared(p) < 1.0).map(|w| w.out)
    }

    /// Best unbroken building window within `max_dist` of `pos` that faces `threat` and is not in `taken`.
    /// Zero-alloc: lets enemy soldiers enter buildings, hide inside, and fire out of windows!
    pub fn best_window(&self, pos: Vec2, threat: Vec2, max_dist: f32, reach: f32, taken: &[Vec3]) -> Option<Vec3> {
        let max_d2 = max_dist * max_dist;
        let mut best: Option<(f32, Vec3)> = None;
        for w in &self.ports {
            if w.door || w.gone {
                continue;
            }
            let p2 = Vec2::new(w.post.x, w.post.z);
            let d2 = p2.distance_squared(pos);
            if d2 > max_d2 {
                continue;
            }
            let to_threat = threat - p2;
            let td = to_threat.length();
            if td < 6.5 || td > reach || w.out.dot(to_threat / td) < 0.25 {
                continue;
            }
            if taken.iter().any(|t| t.distance_squared(w.post) < 1.5 * 1.5) {
                continue;
            }
            let score = d2.sqrt() + (w.storey as f32) * 3.5;
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, w.post));
            }
        }
        best.map(|(_, p)| p)
    }

    pub fn clear_crowd(&mut self) {
        self.crowd.fill(0);
    }

    /// Somebody of the squad has the feet at `p`: that floor has to be seen.
    pub fn mark(&mut self, p: Vec3) {
        if let Some((i, k)) = self.inside(p) {
            self.crowd[i] |= 1 << k;
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        let near = renderer.by_mode(NEAR);
        let far = self.far.map(|d| crate::game::graphics::object_reach(renderer, d));
        let whole = self.whole_from.filter(|_| renderer.is_advanced() && !self.night && self.level.is_none()).map(|d| crate::game::graphics::object_reach(renderer, [d; 2]));
        let mut shown = (0, 0);
        for (i, b) in self.buildings.iter().enumerate() {
            let gap = b.gap(eye);
            if let Some((mesh, place)) = b.plain.filter(|_| b.wreck.is_none() && far.is_some_and(|d| gap > d)) {
                let half = Vec3::new(b.hi.x - b.lo.x, b.top - b.base, b.hi.y - b.lo.y) * 0.5;
                renderer.submit(mesh, place, Vec3::new(b.lo.x, b.base, b.lo.y) + half, half.length() + 1.0);
                continue;
            }
            if let Some(mesh) = b.whole.filter(|_| b.wreck.is_none() && self.crowd[i] == 0 && self.cut.is_none_or(|c| c.0 != i) && whole.is_some_and(|d| gap > d)) {
                let half = Vec3::new(b.hi.x - b.lo.x + 2.0, b.top - b.base + 1.0, b.hi.y - b.lo.y + 2.0) * 0.5;
                let middle = Vec3::new((b.lo.x + b.hi.x) * 0.5, b.base + half.y, (b.lo.y + b.hi.y) * 0.5);
                renderer.submit_static(mesh, b.instance, middle, half.length());
                // Its shadow is still that of its floors, so that the kept one does not change
                for (k, shell) in b.look.iter().enumerate().filter_map(|(k, l)| Some((k, l[0]?))) {
                    let (center, radius) = b.around(k);
                    renderer.submit_static_shadow(shell, b.instance, center, radius);
                }
                continue;
            }
            let cut = self.cut.filter(|c| c.0 == i).map(|c| c.1).or(self.level.filter(|l| *l < b.storeys));
            let within = b.holds(Vec2::new(eye.x, eye.z), 0.0) && eye.y < b.base + b.storeys as f32 * STOREY;
            let mut floors = 0;
            if b.wreck.is_some() {
                self.draw_wreck(b, renderer, cut, gap < NEAR_SQUAD);
            }
            for (k, look) in b.look.iter().enumerate() {
                let about = |j: u8| (k as i32 - j as i32).abs() <= 1;
                let inside = match cut {
                    Some(c) => about(c),
                    None if within => about(b.storey(eye.y) as u8),
                    None => gap < near || self.crowd[i] >> k & 1 == 1 && gap < NEAR_SQUAD,
                };
                let hidden = cut.is_some_and(|c| k > c as usize);
                let (center, radius) = b.around(k);
                let open = self.is_open(i, k);
                if let Some(shell) = look[0].filter(|_| !open) {
                    if hidden {
                        renderer.submit_static_shadow(shell, b.instance, center, radius);
                    } else {
                        renderer.submit_static(shell, b.instance, center, radius);
                    }
                }
                if hidden {
                    continue;
                }
                if (inside || open && gap < NEAR_SQUAD) && self.view.contains_sphere(center, radius) {
                    if let Some(rooms) = look[1].filter(|_| !open) {
                        renderer.submit_static(rooms, b.instance.with_color([1.0; 4]), center, radius);
                        floors += 1;
                    }
                    let at = Vec3::new(b.at.x, b.base, b.at.y);
                    for (_, (_, m)) in plan(b.kind).models.iter().enumerate().filter(|(n, m)| m.0 as usize == k && (!open || self.has_model(b, *n))) {
                        m.moved(at, b.turn).submit(renderer);
                    }
                    for (_, lamp) in plan(b.kind).lamps.iter().filter(|l| l.0 as usize == k && !open) {
                        renderer.push_point_light(b.place(*lamp), 7.5, [1.0, 0.92, 0.76], if self.night { 1.5 } else { 0.8 });
                    }
                } else if let Some(pane) = look[2].filter(|_| !open) {
                    let lit = self.night && k < b.storeys as usize && (i * 7 + k * 3) % 5 < 2;
                    let tint = if lit { [16.0, 11.0, 5.0, 1.6] } else { [1.0; 4] };
                    renderer.submit_static(pane, b.instance.with_color(tint), center, radius);
                }
            }
            shown = (shown.0 + (floors > 0) as u32, shown.1 + floors);
        }
        self.draw_falls(renderer);
        self.shown.set(shown);
    }
}

impl World {
    /// Where somebody on foot ends when walking to `p` with the feet at `feet`.
    pub fn settle(&self, mut p: Vec2, radius: f32, feet: f32) -> Vec2 {
        if let Some(q) = self.city.as_ref().and_then(|c| c.settle(p, radius, feet)) {
            return q;
        }
        if self.town.is_none() && !self.yard.as_ref().is_some_and(|y| y.holds(p)) {
            return self.resolve_circle(p, radius);
        }
        for _ in 0..2 {
            let cur = p;
            self.near(cur, radius, |c| {
                if c.max.y > feet + STEP && c.min.y < feet + BODY {
                    p = c.resolve_circle_xz(p, radius);
                }
            });
            let cur = p;
            if let Some(town) = &self.town {
                town.bodies(cur, radius, feet, |c| p = c.resolve_circle_xz(p, radius));
            }
        }
        let limit = self.arena_half_size - radius;
        p.clamp(Vec2::splat(-limit), Vec2::splat(limit))
    }

    /// Height on which something falls at `p`.
    pub fn rest(&self, p: Vec3) -> f32 {
        match &self.town {
            Some(town) => town.floor(Vec2::new(p.x, p.z), p.y).max(self.kit_floor(Vec2::new(p.x, p.z), p.y)),
            None => self.city_floor(Vec2::new(p.x, p.z), p.y),
        }
    }

    /// Floor of a kit, if there is one at `p`, on the maps that also have buildings.
    fn kit_floor(&self, p: Vec2, feet: f32) -> f32 {
        self.yard.as_ref().filter(|y| y.holds(p)).map_or(f32::MIN, |y| y.floor(p, feet))
    }

    /// Floor or roof of BIG CITY that holds somebody at `p`; anywhere else, the ground.
    fn city_floor(&self, p: Vec2, feet: f32) -> f32 {
        if let Some(yard) = &self.yard {
            return yard.floor(p, feet);
        }
        self.city.as_ref().and_then(|c| c.floor(p, feet)).unwrap_or_else(|| super::terrain_height(p.x, p.y))
    }

    /// Ground under a body that falls, whose lowest point is `p.y`: that of `rest`, but on TOWN only the stairs, since
    /// the floors are among `boxes_between`.
    pub fn ground_of_bodies(&self, p: Vec3) -> f32 {
        let at = Vec2::new(p.x, p.z);
        match &self.town {
            Some(town) => {
                // Half a meter around too, since this is asked on a grid and there are walls at both sides. Whoever lies
                // across them has the feet well under the head: half a floor tells one flight from the next.
                let near = town.ramps.iter().filter(|r| !r.gone).map(|r| (r, at.clamp(r.lo, r.hi))).filter(|(_, on)| on.distance(at) <= 0.75);
                near.map(|(r, on)| r.height(on)).filter(|h| *h <= p.y + STOREY * 0.5).fold(self.kit_floor(at, p.y).max(super::terrain_height(at.x, at.y)), f32::max)
            }
            None => self.rest(p),
        }
    }

    /// Every solid box that touches the one from `lo` to `hi`, and maybe others: things, walls, floors and closed doors.
    pub fn boxes_between(&self, lo: Vec3, hi: Vec3, mut f: impl FnMut(&Aabb)) {
        let (p, half) = (Vec2::new(lo.x + hi.x, lo.z + hi.z) * 0.5, (hi - lo) * 0.5);
        // Whoever is in a building of BIG CITY is not inside the box that it is from the street.
        let own = self.city.as_ref().and_then(|c| c.own_box((lo + hi) * 0.5));
        self.near(p, half.x.max(half.z) * std::f32::consts::SQRT_2, |b| {
            if Some(*b) != own {
                f(b);
            }
        });
        if let Some(city) = self.city.as_ref().filter(|_| own.is_some()) {
            city.room_boxes(&mut f);
        }
        if let Some(town) = &self.town {
            let touches = |b: &Aabb| b.min.cmple(hi).all() && b.max.cmpge(lo).all();
            for b in town.buildings.iter().filter(|b| b.holds(p, half.x.max(half.z))) {
                town.boxes(b, 0..FLOORS).filter(|s| !s.step && touches(&s.aabb)).for_each(|s| f(&s.aabb));
            }
        }
        for o in &self.barriers.list {
            if let Some(b) = o.shut_box() {
                f(&b);
            }
        }
    }

    /// People can be over each other on this map.
    pub fn has_floors(&self) -> bool {
        self.town.is_some() || self.city.is_some() || self.yard.is_some()
    }

    /// Somebody at `p` is on a floor or a roof of BIG CITY, or in its doorway; or on the floors of a kit.
    pub fn indoors(&self, p: Vec3) -> bool {
        if let Some(yard) = &self.yard {
            return p.y > 0.05 && self.town.is_none() || yard.holds(Vec2::new(p.x, p.z));
        }
        self.city.as_ref().is_some_and(|c| c.place_of(p) != super::bigcity::inside::Place::Street)
    }

    /// Highest that the feet get under the ceiling over somebody at `p`.
    pub fn ceiling(&self, p: Vec2, feet: f32) -> Option<f32> {
        match &self.town {
            Some(town) => town.inside(Vec3::new(p.x, feet, p.y)).map(|(i, k)| town.buildings[i].base + (k + 1) as f32 * STOREY - 1.95),
            None => self.city.as_ref().and_then(|c| c.ceiling(p, feet)),
        }
    }

    /// Somebody at `p` is on a floor that is taken away to look inside a building.
    pub fn veiled(&self, p: Vec3) -> bool {
        self.town.as_ref().is_some_and(|t| {
            let over = |b: &Building, k: u8| p.y > b.base + (k + 1) as f32 * STOREY - 1.0;
            let at = Vec2::new(p.x, p.z);
            t.level.is_some_and(|k| t.at(at).is_some_and(|i| over(&t.buildings[i], k))) || t.cut.is_some_and(|(i, k)| over(&t.buildings[i], k) && t.buildings[i].holds(at, 0.0))
        })
    }

    /// Nothing solid between two points.
    pub fn in_sight(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let d = way.length().max(0.01);
        !matches!(self.trace(from, way / d, d - self.slack()), Some((_, super::Surface::Wall)))
    }

    /// `in_sight` for somebody who looks for another: hills hide too.
    pub fn seen(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let d = way.length().max(0.01);
        self.trace(from, way / d, d - self.slack()).is_none()
    }

    /// Meters before somebody where what is in between no longer hides them: they lean on it. Between
    /// thin walls it is almost nothing, or whoever leans on the other side would be in sight.
    fn slack(&self) -> f32 {
        if matches!(self.map_id, super::MapId::Hollow | super::MapId::Vault) { 0.12 } else { 0.6 }
    }

    /// Height of the feet of somebody at `p` who had them at `feet`: up a step or a flight at once,
    /// down at the speed of a fall. Outside of a town, the ground.
    pub fn tread(&self, p: Vec2, feet: f32, dt: f32) -> f32 {
        match &self.town {
            Some(town) => town.floor(p, feet).max(self.kit_floor(p, feet)).max(feet - FALL * dt),
            None if self.city.is_some() || self.yard.is_some() => {
                // On the street the ground is followed as anywhere else.
                let ground = self.city_floor(p, feet);
                if self.indoors(Vec3::new(p.x, feet, p.y)) { ground.max(feet - FALL * dt) } else { ground }
            }
            None => super::terrain_height(p.x, p.y),
        }
    }
}

// ------------------------------------------------------------------------------------- map

const WHITE: [f32; 4] = [1.0; 4];
const PI: f32 = std::f32::consts::PI;
const FRAC_PI_2: f32 = PI * 0.5;

/// Paved lots: parking places and the filling station.
pub const LOTS: [((f32, f32), (f32, f32)); 6] = [
    ((13.0, 10.0), (47.0, 30.4)),
    ((-18.0, 28.0), (-10.0, 50.0)),
    ((-28.0, 10.0), (-20.0, 27.0)),
    ((11.0, -46.0), (37.0, -10.0)),
    ((38.0, -17.0), (56.0, -10.0)),
    ((-36.0, -13.0), (-10.0, -10.0)),
];

/// The ends of the roads and the corners of the town.
const ENTRIES: [Vec2; 8] = [
    Vec2::new(0.0, 88.0), Vec2::new(0.0, -88.0), Vec2::new(88.0, 0.0), Vec2::new(-88.0, 0.0),
    Vec2::new(80.0, 68.0), Vec2::new(-80.0, 68.0), Vec2::new(80.0, -68.0), Vec2::new(-80.0, -68.0),
];

fn buildings(town: &mut Town) {
    use Kind::*;
    let w = [1.0; 3];
    town.build(Market, (30.0, 40.0), 2, w);
    town.build(Police, (-26.0, 39.0), 1, w);
    town.build(Hospital, (-42.0, 19.0), 2, w);
    town.build(Canopy, (24.0, -21.0), 0, w);
    town.build(Station, (24.0, -38.0), 0, w);
    town.build(Burger, (47.0, -24.0), 0, w);
    town.build(Flats, (-22.0, -20.0), 0, w);
    // Houses: cream, sky, mint, brick, sand and lilac
    let paint = [[1.0, 0.97, 0.86], [0.70, 0.84, 1.0], [0.76, 0.98, 0.80], [0.92, 0.58, 0.48], [0.95, 0.82, 0.58], [0.88, 0.80, 0.98]];
    let mut n = 0;
    let mut house = |x: f32, z: f32, turn: u8| {
        town.build(if n % 3 == 1 { HouseB } else { HouseA }, (x, z), turn, paint[(n * 5 + n / 6) % 6]);
        n += 1;
    };
    house(-46.0, -19.0, 0);
    house(-46.0, 42.0, 0);
    house(48.0, -44.0, 1);
    for x in [-18.0, -33.0, -48.0] {
        house(x, -43.0, 2);
    }
    for x in [-49.0, -32.0, -17.0, 17.0, 33.0, 50.0] {
        house(x, 76.0, 2);
        house(x, -76.0, 0);
    }
    for z in [-50.0, -33.0, -17.0, 17.0, 33.0, 50.0] {
        house(80.0, z, 3);
        house(-80.0, z, 1);
    }
}

pub(super) struct Yard {
    pub(super) props: Vec<StaticProp>,
    pub(super) sirens: Vec<Siren>,
}

impl Yard {
    pub(super) fn put(&mut self, mesh: MeshId, x: f32, z: f32, yaw: f32, size: Option<Vec3>, blocks: bool) {
        push_prop(&mut self.props, mesh, Vec2::new(x, z), yaw, Vec3::ONE, WHITE, size, blocks);
    }

    pub(super) fn vehicle(&mut self, mesh: MeshId, x: f32, z: f32, yaw: f32, color: [f32; 4]) {
        let (size, scale) = match mesh {
            MeshId::SchoolBus => (Vec3::new(2.54, 3.1, 9.9), 1.0),
            MeshId::Bulldozer => (Vec3::new(3.3, 2.7, 5.4), 1.0),
            MeshId::Ambulance => (Vec3::new(2.2, 2.8, 6.2), 1.1),
            _ => (CAR, 1.10),
        };
        push_prop(&mut self.props, mesh, Vec2::new(x, z), yaw, Vec3::splat(scale), color, Some(size * scale), true);
        let rot = Quat::from_rotation_y(yaw);
        let phase = (self.sirens.len() as f32 * 0.37).fract();
        let bar = match mesh {
            MeshId::PatrolCar => (LIGHT_BAR, SirenKind::Police),
            MeshId::Ambulance => (Vec3::new(0.0, 2.86, 2.0), SirenKind::Ambulance),
            _ => return,
        };
        self.sirens.push(Siren { pos: Vec3::new(x, 0.0, z) + rot * bar.0 * scale, rot, kind: bar.1, phase });
    }
}

fn vehicles(s: &mut Yard) {
    use MeshId::{Ambulance, Bulldozer, Cab, Pickup, PatrolCar, Saloon, SchoolBus};
    let c = |r: f32, g: f32, b: f32| [r, g, b, 1.0];
    for (mesh, x, z, yaw, color) in [
        // In front of the police station
        (PatrolCar, -14.0, 31.0, FRAC_PI_2, WHITE),
        (PatrolCar, -14.0, 35.0, FRAC_PI_2, WHITE),
        (PatrolCar, -14.0, 45.0, FRAC_PI_2, WHITE),
        (PatrolCar, 4.4, 24.0, PI, WHITE),
        (Ambulance, -24.0, 17.0, PI, WHITE),
        (SchoolBus, -4.4, -34.0, 0.0, WHITE),
        (Bulldozer, 42.0, 14.6, -FRAC_PI_2, WHITE),
        // Customers
        (Saloon, 18.0, 25.0, PI, c(0.62, 0.08, 0.05)),
        (Saloon, 27.0, 25.0, 0.0, c(0.52, 0.53, 0.52)),
        (Pickup, 33.0, 24.6, PI, c(0.13, 0.24, 0.22)),
        (Cab, 22.5, 14.0, -FRAC_PI_2, WHITE),
        (Saloon, 26.2, -21.0, 0.0, c(0.07, 0.10, 0.26)),
        (Pickup, 41.0, -13.6, FRAC_PI_2, c(0.55, 0.40, 0.12)),
        // Along the streets
        (Saloon, -30.0, -5.6, FRAC_PI_2, c(0.68, 0.68, 0.66)),
        (Saloon, 60.6, 28.0, PI, c(0.36, 0.29, 0.20)),
        (Saloon, -67.4, -30.0, 0.0, c(0.10, 0.22, 0.42)),
        (Pickup, -30.0, 63.4, FRAC_PI_2, c(0.60, 0.60, 0.58)),
        (Saloon, 28.0, -63.4, -FRAC_PI_2, c(0.42, 0.06, 0.06)),
    ] {
        s.vehicle(mesh, x, z, yaw, color);
    }
}

fn furniture(s: &mut Yard, town: &Town, rng: &mut StdRng) {
    let lamp = |s: &mut Yard, x: f32, z: f32, yaw: f32| {
        push_prop(&mut s.props, MeshId::StreetLamp, Vec2::new(x, z), yaw, Vec3::splat(1.1), WHITE, Some(Vec3::new(0.4, 8.0, 0.4)), false);
    };
    let walk = MAIN + 0.8;
    for e in [-1.0f32, 1.0] {
        for u in [-46.0f32, -28.0, 28.0, 46.0] {
            lamp(s, e * walk, u + e * 4.0, -e * FRAC_PI_2);
            lamp(s, u - e * 4.0, e * walk, if e > 0.0 { PI } else { 0.0 });
        }
        for u in [-40.0f32, -14.0, 14.0, 40.0] {
            lamp(s, e * (RING_X - RING - 0.8), u, e * FRAC_PI_2);
            lamp(s, u, e * (RING_Z - RING - 0.8), if e > 0.0 { 0.0 } else { PI });
        }
    }
    let hydrant = Some(Vec3::new(0.5, 0.9, 0.5));
    for (x, z) in [(9.4, 12.0), (-9.4, -12.0), (57.0, -30.0), (-57.0, 30.0)] {
        s.put(MeshId::Hydrant, x, z, 0.0, hydrant, false);
    }
    for (x, z, yaw) in [(-40.0, 10.6, PI), (-46.0, 10.6, PI), (43.0, -16.4, 0.0), (-17.0, -12.0, 0.0), (-26.0, -12.0, 0.0)] {
        s.put(MeshId::Bench, x, z, yaw, Some(Vec3::new(1.8, 0.8, 0.6)), false);
    }
    for (x, z, yaw) in [(48.0, 41.0, FRAC_PI_2), (37.0, -31.5, 0.0), (-33.0, -21.0, FRAC_PI_2), (17.0, -45.6, 0.0)] {
        s.put(MeshId::Dumpster, x, z, yaw, Some(Vec3::new(2.0, 1.3, 1.2)), true);
    }
    for (x, z, yaw) in [(10.8, -9.4, 0.0), (-9.4, 26.0, FRAC_PI_2)] {
        s.put(MeshId::NewsBoxes, x, z, yaw, Some(Vec3::new(1.9, 1.3, 0.5)), false);
    }
    // Trees in the yards, away from doors, roads and lots
    let mut trees: Vec<Vec2> = Vec::new();
    for _ in 0..900 {
        let p = Vec2::new(rng.gen_range(-88.0..88.0), rng.gen_range(-88.0..88.0f32));
        let lot = LOTS.iter().any(|(a, b)| p.cmpge(Vec2::from(*a) - 1.0).all() && p.cmple(Vec2::from(*b) + 1.0).all());
        let taken = trees.iter().any(|t| t.distance(p) < 6.5) || ENTRIES.iter().any(|e| e.distance(p) < 4.0);
        if trees.len() < 54 && !lot && !taken && road_gap(p.x, p.y) > SIDEWALK + 1.0 && !town.buildings.iter().any(|b| b.holds(p, 2.4)) {
            trees.push(p);
            let k = rng.gen_range(0.75..1.05);
            push_prop(&mut s.props, MeshId::StreetTree, p, rng.gen_range(0.0..6.28), Vec3::splat(k), WHITE, Some(Vec3::new(0.6, 5.0, 0.6)), true);
        }
    }
    // The woods around, beyond the last houses
    for _ in 0..150 {
        let p = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * rng.gen_range(98.0..142.0);
        if p.abs().max_element() < ARENA + 4.0 || road_gap(p.x, p.y) < 5.0 {
            continue;
        }
        let (w, h, t) = (rng.gen_range(1.1..1.9), rng.gen_range(1.2..2.2), rng.gen_range(0.74..1.08));
        push_prop(&mut s.props, MeshId::Tree, p, rng.gen_range(0.0..6.28), Vec3::new(w, h, w), [t, t * 1.02, t * 0.92, 1.0], None, false);
    }
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x70B1_2026);
    let mut town = Box::new(Town::new());
    buildings(&mut town);
    let mut s = Yard { props: Vec::with_capacity(360), sirens: Vec::with_capacity(8) };
    vehicles(&mut s);
    furniture(&mut s, &town, &mut rng);
    let mut world = World::finalize(s.props, ARENA, MapId::Town, WHITE);
    world.spawn_points.extend(ENTRIES);
    world.sirens = s.sirens;
    world.town = Some(town);
    world
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    fn scene() -> (World, Nav) {
        set_ground_profile(GroundProfile::Town);
        let world = World::generate(MapId::Town);
        let nav = Nav::new(&world);
        (world, nav)
    }

    #[test]
    fn buildings_stand_apart_and_off_the_roads() {
        let (world, _) = scene();
        let town = world.town.as_ref().unwrap();
        for (i, b) in town.buildings.iter().enumerate() {
            for q in &town.buildings[..i] {
                let over = b.lo.max(q.lo).cmplt(b.hi.min(q.hi)).all();
                assert!(!over, "{:?} {} and {:?} {}", b.kind, b.at, q.kind, q.at);
            }
            for c in [b.lo, b.hi, Vec2::new(b.lo.x, b.hi.y), Vec2::new(b.hi.x, b.lo.y)] {
                assert!(road_gap(c.x, c.y) > SIDEWALK - 0.6, "{:?} {} is on a road", b.kind, b.at);
                assert!(c.abs().max_element() < ARENA - 1.0);
            }
            for p in world.props.iter().filter_map(|p| p.collider.as_ref()) {
                let over = b.lo.cmplt(Vec2::new(p.max.x, p.max.z)).all() && b.hi.cmpgt(Vec2::new(p.min.x, p.min.z)).all();
                assert!(!over || b.storeys == 0, "{p:?} is in {:?} {}", b.kind, b.at);
            }
        }
    }

    #[test]
    fn every_floor_roof_and_window_can_be_reached_on_foot() {
        let (world, nav) = scene();
        all_within_reach(&world, nav, START);
    }

    #[test]
    fn bullets_go_through_windows_and_not_through_walls_or_floors() {
        windows_open(&scene().0);
    }

    pub fn all_within_reach(world: &World, mut nav: Nav, start: Vec2) {
        let town = world.town.as_ref().unwrap();
        let reach = nav.floors.as_mut().unwrap().reach(Vec3::new(start.x, super::super::terrain_height(start.x, start.y), start.y));
        let mut lost = Vec::new();
        for p in &town.ports {
            if !reach(p.post) {
                lost.push(format!("{:?} floor {} port at {}", town.buildings[p.building as usize].kind, p.storey, p.post));
            }
        }
        for b in town.buildings.iter().filter(|b| b.storeys > 0) {
            for k in 0..=b.storeys - b.sloped as u8 {
                // Every corner of the floor
                for c in [b.lo + 1.7, b.hi - 1.7, Vec2::new(b.lo.x + 1.7, b.hi.y - 1.7), Vec2::new(b.hi.x - 1.7, b.lo.y + 1.7)] {
                    if !reach(Vec3::new(c.x, b.base + k as f32 * STOREY, c.y)) {
                        lost.push(format!("{:?} {} floor {k} corner {c}", b.kind, b.at));
                    }
                }
            }
        }
        for e in &world.spawn_points {
            assert!(reach(Vec3::new(e.x, 0.0, e.y)), "entry {e}");
        }
        lost.sort();
        lost.dedup();
        assert!(lost.is_empty(), "{} places cut off:\n{}", lost.len(), lost.join("\n"));
    }

    pub fn windows_open(world: &World) {
        let town = world.town.as_ref().unwrap();
        let mut blocked = Vec::new();
        for p in town.ports.iter().filter(|p| !p.door) {
            let eye = p.post + Vec3::Y * 1.45;
            let out = Vec3::new(p.out.x, 0.0, p.out.y);
            assert!(town.trace(eye, out, 1.6).is_none(), "{:?} {} does not open", town.buildings[p.building as usize].kind, p.post);
            if town.trace(eye, Vec3::NEG_Y, 1.4).is_some() {
                let b = &town.buildings[p.building as usize];
                blocked.push(format!("{:?} floor {} window {} (building at {}, turn {})", b.kind, p.storey, p.post, b.at, b.turn));
            }
            if p.storey > 0 {
                assert!(town.trace(eye, Vec3::NEG_Y, 1.7).is_some(), "no floor at {}", p.post);
            }
            // Down to the street
            let steep = (out * 2.0 - Vec3::Y * 0.5).normalize();
            assert!(town.trace(eye, steep, 1.5).is_none(), "{} cannot shoot down", p.post);
        }
        assert!(blocked.is_empty(), "furniture in the place of the shooter:\n{}", blocked.join("\n"));
        for b in town.buildings.iter().filter(|b| b.storeys > 0) {
            let corner = Vec3::new(b.lo.x - 2.0, b.base + 0.4, b.lo.y + 0.6);
            assert!(town.trace(corner, Vec3::X, 5.0).is_some_and(|t| t < 2.5), "{:?}", b.kind);
        }
    }

    #[test]
    fn the_cursor_finds_roofs_and_windows() {
        let (world, _) = scene();
        let mut world = world;
        let town = world.town.as_mut().unwrap();
        let flats = town.buildings.iter().position(|b| b.kind == Kind::Flats).unwrap();
        let c = town.buildings[flats].at;
        let down = |x: f32, z: f32| Ray { origin: Vec3::new(x, 60.0, z), dir: Vec3::NEG_Y };
        assert_eq!(town.pick(&down(c.x + 3.3, c.y + 3.4), 900.0), Some(Target::Floor(Vec3::new(c.x + 3.3, 4.0 * STOREY, c.y + 3.4))));
        town.level = Some(1);
        assert_eq!(town.pick(&down(c.x + 3.3, c.y + 4.4), 900.0), Some(Target::Floor(Vec3::new(c.x + 3.3, STOREY, c.y + 4.4))));
        town.level = None;
        let (i, w) = town.ports.iter().enumerate().find(|(_, p)| p.building as usize == flats && p.storey == 2 && !p.door).unwrap();
        let from = w.post + Vec3::new(w.out.x * 20.0, 12.0, w.out.y * 20.0);
        let dir = ((w.hole.min + w.hole.max) * 0.5 - from).normalize();
        assert_eq!(town.pick(&Ray { origin: from, dir }, 900.0), Some(Target::Window(i)));
    }
}
