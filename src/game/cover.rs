//! Cover: which solid boxes of the map protect somebody from a threat, and where to stand behind them.
//!
//! Nothing is marked by hand on the maps. Every query looks at the colliders around a point, so
//! sandbags, walls, crates, parked cars and what the player builds all work the same way.

use glam::{Vec2, Vec3};
use wiel_engine::math::Aabb;

use crate::game::models::{relief, terrain_height};
use crate::game::player::Stance;
use crate::game::world::{hull, World};

/// Radius of a soldier, and the gap left to the wall so that nobody rubs against it.
const BODY: f32 = 0.42;
const GAP: f32 = 0.06;
/// Whoever is closer than this to a box makes use of it.
pub const HUG: f32 = 1.5;
/// Heights that separate what hides nobody, somebody lying, somebody kneeling and somebody standing.
const LOW: f32 = 0.55;
const KNEE: f32 = 0.80;
const CHEST: f32 = 1.35;
/// Under this top a kneeling soldier shoots over it.
const OVER: f32 = 0.92;
/// How far past the end of a wall somebody steps to lean out of it.
const OFF: f32 = 0.30;
/// Parts of the body, from the feet to the head, that are looked at one by one.
const PARTS: usize = 4;

/// Height of a body in the posture it is in.
pub fn body_height(crouch: f32, prone: f32) -> f32 {
    1.75 - 0.45 * crouch - 1.30 * prone
}

/// How much of a body something hides.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Height {
    /// Only somebody lying down.
    Low,
    /// Somebody on their knees, who rises to shoot over it.
    Medium,
    /// Somebody standing, who steps out by its end to shoot.
    High,
}

impl Height {
    pub fn name(self) -> &'static str {
        match self {
            Height::Low => "low",
            Height::Medium => "medium",
            Height::High => "high",
        }
    }
}

/// What a place behind cover depends on.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Holder {
    /// A solid box of the map (walls, sandbags, crates, rubble heaps, fallen trunks).
    Solid(Aabb),
    /// A stationary vehicle (exact rotated hull): checked again whenever it starts moving.
    Vehicle { owner: hull::Owner, tank: bool },
    /// A building window on `World::town` (index into `Town::ports`).
    Window(usize),
    /// A crater dug into the ground (`models::relief`).
    Crater,
}

/// A place behind something.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    /// Where to step out to shoot. The same place behind something low.
    pub peek: Vec2,
    /// Height of what protects it, from the ground.
    pub top: f32,
    /// From the place to what protects it: where whoever hides there looks.
    pub face: Vec2,
    pub holder: Holder,
}

/// Somebody can walk to `at`, first of all from the side away from what protects it. Between the bags, the crate and the
/// drum of a corner there are holes with room for a body and no way in.
fn has_way_in(world: &World, at: Vec2, away: Vec2) -> bool {
    const TURNS: [f32; 8] = [0.0, 0.7, -0.7, 1.4, -1.4, 2.1, -2.1, std::f32::consts::PI];
    TURNS.into_iter().any(|t| {
        let dir = Vec2::from_angle(t).rotate(away);
        [0.3, 0.6, 0.9, 1.2, 1.5].into_iter().all(|d| {
            let p = at + dir * d;
            world.resolve_circle(p, BODY).distance_squared(p) < 0.05 * 0.05
        })
    })
}

impl Spot {
    /// Low enough to shoot over it.
    pub fn is_low(&self) -> bool {
        self.top <= CHEST
    }

    pub fn height(&self) -> Height {
        if self.top < KNEE { Height::Low } else if self.is_low() { Height::Medium } else { Height::High }
    }

    pub fn is_tank(&self) -> bool {
        matches!(self.holder, Holder::Vehicle { tank: true, .. })
    }

    pub fn is_vehicle(&self) -> bool {
        matches!(self.holder, Holder::Vehicle { .. })
    }

    /// Whether what protects it is still there: the same box, vehicle, window or crater.
    pub fn stands(&self, world: &World) -> bool {
        match self.holder {
            Holder::Vehicle { owner, .. } => world.hulls.iter().find(|h| h.owner == owner).is_some_and(|h| {
                h.vel.length_squared() < 0.25 && !h.queued && (h.gap(self.at) - BODY - GAP).abs() <= 0.20 && (self.is_low() || h.gap(self.peek) >= 0.35)
            }),
            Holder::Window(idx) => world.town.as_ref().and_then(|t| t.ports.get(idx)).is_some_and(|w| !w.gone),
            Holder::Crater => relief::any() && relief::change(self.at.x, self.at.y) <= -0.35 && !relief::is_hole(self.at.x, self.at.y),
            Holder::Solid(own) => {
                let p = self.at + self.face * (BODY + GAP + 0.12);
                // Halfway up: a blast lowers the ground under it a little.
                let y = (own.min.y + own.max.y) * 0.5;
                let mut there = false;
                world.static_shields(self.at, HUG, |c| {
                    there |= *c == own || c.min.x <= p.x && p.x <= c.max.x && c.min.z <= p.y && p.y <= c.max.z && c.min.y <= y && y <= c.max.y;
                });
                there
            }
        }
    }

    /// Which way to lean at `peek` for somebody who looks along `yaw`: 1 to the right, -1 to the left.
    pub fn side(&self, yaw: f32) -> f32 {
        let out = self.peek - self.at;
        if out.length_squared() < 0.01 { 0.0 } else { out.dot(crate::game::lean::right_of(yaw)).signum() }
    }

    /// Posture that hides whoever is there.
    pub fn hide(&self) -> Stance {
        if self.top < KNEE { Stance::Prone } else { Stance::Crouched }
    }

    /// Posture to shoot from there: the lowest one that clears the top.
    pub fn fire(&self) -> Stance {
        if self.top < OVER || !self.is_low() { Stance::Crouched } else { Stance::Standing }
    }
}

/// What somebody looks for.
#[derive(Copy, Clone, Debug)]
pub struct Search {
    /// Who looks for cover, and what from.
    pub from: Vec2,
    pub threat: Vec2,
    /// The place has to be this close to `anchor`.
    pub anchor: Vec2,
    pub leash: f32,
    /// And this far from the threat.
    pub gap: f32,
    /// Only something to shoot over.
    pub low_only: bool,
    /// Only places at least this much closer to the threat than `from`. 0: anywhere.
    pub advance: f32,
    /// For a hostile: it also looks for a clear line of fire, and likes high walls more than the squad does.
    pub foe: bool,
}

/// The four sides of a box: outward normal, middle of the side and half of its length.
fn sides(c: &Aabb) -> [(Vec2, Vec2, f32); 4] {
    let (lo, hi) = (Vec2::new(c.min.x, c.min.z), Vec2::new(c.max.x, c.max.z));
    let (m, h) = ((lo + hi) * 0.5, (hi - lo) * 0.5);
    [
        (Vec2::X, m + Vec2::X * h.x, h.y),
        (Vec2::NEG_X, m - Vec2::X * h.x, h.y),
        (Vec2::Y, m + Vec2::Y * h.y, h.x),
        (Vec2::NEG_Y, m - Vec2::Y * h.y, h.x),
    ]
}

/// Whether the box `c` is between the eyes at `threat` and the chest of somebody hiding at `at`.
fn between(c: &Aabb, threat: Vec2, at: Vec2, ground: f32, top: f32) -> bool {
    let eye = Vec3::new(threat.x, ground + 1.45, threat.y);
    let chest = Vec3::new(at.x, ground + (top * 0.55).min(0.9), at.y);
    let to = chest - eye;
    let d = to.length().max(0.01);
    c.enter_ray(eye, to / d).is_some_and(|t| t < d)
}

/// Whether `p` overlaps any vehicle hull other than `skip`.
fn in_other_hull(world: &World, p: Vec2, skip: Option<hull::Owner>) -> bool {
    world.hulls.iter().any(|h| Some(h.owner) != skip && h.gap(p) < BODY)
}

/// Best place to hide around `s.anchor` that is not next to one of `taken`. No allocations.
/// `detour` says how many meters more it costs to get to a place: infinity rules it out, and then
/// the next best one is taken.
pub fn find(world: &World, s: &Search, taken: &[Vec2], detour: impl Fn(Vec2) -> f32) -> Option<Spot> {
    let mut best: Option<(f32, Spot)> = None;
    let here = s.from.distance(s.threat);
    let sherman_owner = world.sherman().map(|h| h.owner);
    let threat_chest = Vec3::new(s.threat.x, terrain_height(s.threat.x, s.threat.y) + 1.25, s.threat.y);
    let tall_pen = if s.foe { 0.35 } else { 2.0 };

    // 1. Stationary vehicles (exact rotated hull OBB): cars, trucks, APCs, tanks and stopped traffic.
    for h in &world.hulls {
        if h.vel.length_squared() >= 0.25 || h.queued || h.top < LOW || (s.low_only && h.top > CHEST) || h.gap(s.anchor) > s.leash {
            continue;
        }
        let is_tank = sherman_owner == Some(h.owner);
        let body = Aabb { min: Vec3::new(-h.half, 0.0, h.back), max: Vec3::new(h.half, h.top, h.front) };
        let threat = h.local(s.threat);
        let leash = if is_tank && h.gap(s.anchor) < 0.5 { s.leash.max(4.5) } else { s.leash };
        for (n, face, half) in sides(&body) {
            let to = threat - face;
            if n.dot(to) > -0.35 * to.length() || half < 0.28 {
                continue;
            }
            let out = face + n * (BODY + GAP);
            if h.top <= CHEST {
                let along = n.perp();
                let mine = (h.local(s.from) - out).dot(along);
                let reach = (half - 0.25).max(0.0);
                let near = mine.clamp(-reach, reach);
                for t in [near, (near + 1.5).min(reach), (near - 1.5).max(-reach)] {
                    let local = out + along * t;
                    let at = h.at(local);
                    let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                    if far > leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance
                        || taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3)
                        || !between(&body, threat, local, 0.0, h.top)
                        || in_other_hull(world, at, Some(h.owner))
                        || world.resolve_circle(at, BODY).distance_squared(at) > 0.02
                    {
                        continue;
                    }
                    let away = (h.at(local + n) - at).normalize_or(Vec2::Y);
                    if !has_way_in(world, at, away) {
                        continue;
                    }
                    let toward = if s.advance > 0.0 { 0.0 } else { (here - gap).max(0.0) * 0.6 };
                    let blind_pen = if s.foe {
                        let peek_eye = Vec3::new(at.x, terrain_height(at.x, at.y) + 1.55, at.y);
                        if world.in_sight(peek_eye, threat_chest) { 0.0 } else { 6.0 }
                    } else {
                        0.0
                    };
                    let score = at.distance(s.from) + 0.3 * far + toward + blind_pen + detour(at);
                    if score < best.map_or(f32::INFINITY, |b| b.0) {
                        best = Some((score, Spot { at, peek: at, top: h.top, face: -away, holder: Holder::Vehicle { owner: h.owner, tank: is_tank } }));
                    }
                }
            } else {
                for sign in [-1.0, 1.0] {
                    let along = n.perp() * sign;
                    let local = out + along * (half - 0.35).max(0.0);
                    let at = h.at(local);
                    // Oblique fire can still clip the far corner after a short step.
                    let Some(peek) = (1..=5).find_map(|step| {
                        let p = out + along * (half + OFF * step as f32);
                        (!between(&body, threat, p, 0.0, h.top)).then(|| h.at(p))
                    }) else { continue };
                    let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                    if far > leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance
                        || taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3)
                        || !between(&body, threat, local, 0.0, h.top)
                        || in_other_hull(world, at, Some(h.owner))
                        || in_other_hull(world, peek, Some(h.owner))
                        || world.resolve_circle(at, BODY).distance_squared(at) > 0.02
                        || world.resolve_circle(peek, BODY).distance_squared(peek) > 0.04
                    {
                        continue;
                    }
                    let toward = if s.advance > 0.0 || is_tank { 0.0 } else { (here - gap).max(0.0) * 0.6 };
                    let bonus = if is_tank { -2.0 } else { tall_pen };
                    let score = at.distance(s.from) + 0.3 * far + toward + detour(at) + bonus;
                    if score < best.map_or(f32::INFINITY, |b| b.0) {
                        best = Some((score, Spot { at, peek, top: h.top, face: (h.at(local - n) - at).normalize_or(Vec2::Y), holder: Holder::Vehicle { owner: h.owner, tank: is_tank } }));
                    }
                }
            }
        }
    }

    // 2. Static walls, sandbags, crates, building corners, rubble heaps and fallen trunks.
    world.static_shields(s.anchor, s.leash, |c| {
        let middle = Vec2::new(c.min.x + c.max.x, c.min.z + c.max.z) * 0.5;
        let ground = terrain_height(middle.x, middle.y);
        let top = c.max.y - ground;
        if top < LOW || c.min.y - ground > 0.4 || s.low_only && top > CHEST {
            return;
        }
        for (n, face, half) in sides(c) {
            let to = s.threat - face;
            // The side that looks away from the threat, and wide enough to hide somebody.
            if n.dot(to) > -0.35 * to.length() || half < 0.28 {
                continue;
            }
            let along = n.perp();
            let out = face + n * (BODY + GAP);
            let mine = (s.from - out).dot(along);
            let tries: [(f32, f32); 3] = if top <= CHEST {
                let reach = (half - 0.25).max(0.0);
                let near = mine.clamp(-reach, reach);
                [(near, 0.0), ((near + 1.5).min(reach), 0.0), ((near - 1.5).max(-reach), 0.0)]
            } else {
                // Behind a high wall or building corner only the ends let you lean out and shoot.
                let end = (half - 0.25).max(0.0);
                [(end, 1.0), (-end, -1.0), (f32::NAN, 0.0)]
            };
            for (t, corner_sign) in tries.into_iter().filter(|(t, _)| t.is_finite()) {
                let at = out + along * t;
                let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance {
                    continue;
                }
                if taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3) {
                    continue;
                }
                let toward = if s.advance > 0.0 { 0.0 } else { (here - gap).max(0.0) * 0.6 };
                let width_bonus = if s.foe && half >= 0.9 { 0.8 } else { 0.0 };
                let score = at.distance(s.from) + 0.3 * far + toward + if top > CHEST { tall_pen } else { 0.0 } - width_bonus;
                if best.is_some_and(|b| b.0 <= score) || !between(c, s.threat, at, ground, top) {
                    continue;
                }
                // Room for a body, on firm ground.
                if in_other_hull(world, at, None) || world.resolve_circle(at, BODY).distance_squared(at) > 0.02 {
                    continue;
                }
                if !has_way_in(world, at, n) {
                    continue;
                }
                // For high cover corners, probe step-out offsets so oblique fire clears the corner cleanly.
                let (peek, blind_pen) = if top <= CHEST {
                    let pen = if s.foe {
                        let peek_eye = Vec3::new(at.x, terrain_height(at.x, at.y) + 1.55, at.y);
                        if world.in_sight(peek_eye, threat_chest) { 0.0 } else { 6.0 }
                    } else {
                        0.0
                    };
                    (at, pen)
                } else if !s.foe {
                    let mut chosen: Option<(Vec2, f32)> = None;
                    for off in [0.36, 0.54, 0.72, 0.96, 1.25] {
                        let cand = at + along * corner_sign * (half - t.abs() + off);
                        if in_other_hull(world, cand, None) || world.resolve_circle(cand, BODY).distance_squared(cand) > 0.04 {
                            continue;
                        }
                        if !between(c, s.threat, cand, ground, top) {
                            chosen = Some((cand, 0.0));
                            break;
                        }
                        if chosen.is_none() {
                            chosen = Some((cand, 6.0));
                        }
                    }
                    let Some(pair) = chosen else { continue };
                    pair
                } else {
                    let mut chosen: Option<(Vec2, f32)> = None;
                    for off in [0.36, 0.54, 0.72] {
                        let cand = at + along * corner_sign * (half - t.abs() + off);
                        if in_other_hull(world, cand, None) || world.resolve_circle(cand, BODY).distance_squared(cand) > 0.04 {
                            continue;
                        }
                        let peek_eye = Vec3::new(cand.x, terrain_height(cand.x, cand.y) + 1.45, cand.y);
                        if world.in_sight(peek_eye, threat_chest) {
                            chosen = Some((cand, 0.0));
                            break;
                        }
                        if chosen.is_none() {
                            chosen = Some((cand, 6.0));
                        }
                    }
                    let Some(pair) = chosen else { continue };
                    pair
                };
                let score = score + blind_pen + detour(at);
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek, top, face: -n, holder: Holder::Solid(*c) }));
                }
            }
        }
    });

    // 3. Craters dug into the ground: low/medium shoot-over cover tucked against the threat-facing rim.
    if !world.craters.is_empty() && relief::any() {
        for cr in &world.craters {
            if cr.depth < 0.45 || cr.at.distance(s.anchor) > s.leash + cr.radius {
                continue;
            }
            let to_threat = (s.threat - cr.at).normalize_or(Vec2::Y);
            let perp = to_threat.perp();
            let rim_p = cr.at + to_threat * (cr.radius * 0.98);
            let rim_y = terrain_height(rim_p.x, rim_p.y);
            for off in [0.0_f32, 0.42, -0.42] {
                let at = cr.at + to_threat * (cr.radius * 0.32) + perp * (cr.radius * off);
                if relief::is_hole(at.x, at.y) || relief::change(at.x, at.y) > -0.35 {
                    continue;
                }
                let top = (rim_y - terrain_height(at.x, at.y)).min(CHEST);
                if top < LOW {
                    continue;
                }
                let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance {
                    continue;
                }
                if taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3) {
                    continue;
                }
                let toward = if s.advance > 0.0 { 0.0 } else { (here - gap).max(0.0) * 0.6 };
                let base = at.distance(s.from) + 0.3 * far + toward;
                if best.is_some_and(|b| b.0 <= base) {
                    continue;
                }
                if in_other_hull(world, at, None) || world.resolve_circle(at, BODY).distance_squared(at) > 0.02 {
                    continue;
                }
                if !has_way_in(world, at, -to_threat) {
                    continue;
                }
                let blind_pen = if s.foe {
                    let peek_eye = Vec3::new(at.x, terrain_height(at.x, at.y) + 1.55, at.y);
                    if world.in_sight(peek_eye, threat_chest) { 0.0 } else { 6.0 }
                } else {
                    0.0
                };
                let score = base + blind_pen + detour(at);
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek: at, top, face: to_threat, holder: Holder::Crater }));
                }
            }
        }
    }

    best.map(|b| b.1)
}

/// Best unbroken window on the soldier's current building and floor facing `threat`. Zero allocations.
pub fn find_window(world: &World, feet: Vec3, threat: Vec2, anchor: Vec2, leash: f32, taken: &[Vec2]) -> Option<Spot> {
    let town = world.town.as_ref()?;
    let (building, storey) = town.inside(feet)?;
    let from = Vec2::new(feet.x, feet.z);
    let mut best: Option<(f32, Spot)> = None;
    for (idx, w) in town.ports.iter().enumerate() {
        if w.door || w.gone || w.building as usize != building || w.storey != storey {
            continue;
        }
        let at = Vec2::new(w.post.x, w.post.z);
        let far = at.distance(anchor);
        if far > leash {
            continue;
        }
        let to = threat - at;
        let td = to.length();
        if td < 4.0 || w.out.dot(to / td) < 0.25 {
            continue;
        }
        if taken.iter().any(|p| p.distance_squared(at) < 1.3 * 1.3) {
            continue;
        }
        let top = (w.hole.min.y - w.post.y).clamp(0.85, 1.25);
        let score = at.distance(from) + 0.3 * far;
        if score < best.map_or(f32::INFINITY, |b| b.0) {
            best = Some((score, Spot { at, peek: at, top, face: w.out, holder: Holder::Window(idx) }));
        }
    }
    best.map(|b| b.1)
}

/// Best solid shelter around `s.anchor` that breaks line-of-sight from `s.threat`, without
/// requiring a clear rifle `peek` line-of-fire (`peek == at`). Zero allocations.
pub fn find_hide(world: &World, s: &Search, taken: &[Vec2], detour: impl Fn(Vec2) -> f32) -> Option<Spot> {
    let mut best: Option<(f32, Spot)> = None;
    let here = s.from.distance(s.threat);
    let sherman_owner = world.sherman().map(|h| h.owner);
    for h in &world.hulls {
        if h.vel.length_squared() >= 0.25 || h.queued || h.top < LOW || (s.low_only && h.top > CHEST) || h.gap(s.anchor) > s.leash {
            continue;
        }
        let is_tank = sherman_owner == Some(h.owner);
        let body = Aabb { min: Vec3::new(-h.half, 0.0, h.back), max: Vec3::new(h.half, h.top, h.front) };
        let threat = h.local(s.threat);
        for (n, face, half) in sides(&body) {
            let to = threat - face;
            if n.dot(to) > -0.35 * to.length() || half < 0.28 {
                continue;
            }
            let along = n.perp();
            let out = face + n * (BODY + GAP);
            let mine = (h.local(s.from) - out).dot(along);
            let reach = (half - 0.25).max(0.0);
            let near = mine.clamp(-reach, reach);
            for t in [near, (near + 1.5).min(reach), (near - 1.5).max(-reach)] {
                let local = out + along * t;
                let at = h.at(local);
                let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance
                    || taken.iter().any(|p| p.distance_squared(at) < 1.1 * 1.1)
                    || !between(&body, threat, local, 0.0, h.top)
                    || in_other_hull(world, at, Some(h.owner))
                    || world.resolve_circle(at, BODY).distance_squared(at) > 0.02
                {
                    continue;
                }
                let away = (h.at(local + n) - at).normalize_or(Vec2::Y);
                if !has_way_in(world, at, away) {
                    continue;
                }
                let score = at.distance(s.from) + 0.3 * far + detour(at);
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek: at, top: h.top, face: -away, holder: Holder::Vehicle { owner: h.owner, tank: is_tank } }));
                }
            }
        }
    }
    world.static_shields(s.anchor, s.leash, |c| {
        let middle = Vec2::new(c.min.x + c.max.x, c.min.z + c.max.z) * 0.5;
        let ground = terrain_height(middle.x, middle.y);
        let top = c.max.y - ground;
        if top < LOW || c.min.y - ground > 0.4 || s.low_only && top > CHEST {
            return;
        }
        for (n, face, half) in sides(c) {
            let to = s.threat - face;
            if n.dot(to) > -0.35 * to.length() || half < 0.28 {
                continue;
            }
            let along = n.perp();
            let out = face + n * (BODY + GAP);
            let mine = (s.from - out).dot(along);
            let reach = (half - 0.25).max(0.0);
            let near = mine.clamp(-reach, reach);
            let width_bonus = if half >= 0.9 { 0.8 } else { 0.0 };
            for t in [near, (near + 1.5).min(reach), (near - 1.5).max(-reach)] {
                let at = out + along * t;
                let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
                if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance {
                    continue;
                }
                if taken.iter().any(|p| p.distance_squared(at) < 1.1 * 1.1) {
                    continue;
                }
                let base = at.distance(s.from) + 0.3 * far - width_bonus;
                if best.is_some_and(|b| b.0 <= base) || !between(c, s.threat, at, ground, top) {
                    continue;
                }
                if in_other_hull(world, at, None) || world.resolve_circle(at, BODY).distance_squared(at) > 0.02 {
                    continue;
                }
                if !has_way_in(world, at, n) {
                    continue;
                }
                let score = base + detour(at);
                if score < best.map_or(f32::INFINITY, |b| b.0) {
                    best = Some((score, Spot { at, peek: at, top, face: -n, holder: Holder::Solid(*c) }));
                }
            }
        }
    });
    if !world.craters.is_empty() && relief::any() {
        for cr in &world.craters {
            if cr.depth < 0.45 || cr.at.distance(s.anchor) > s.leash + cr.radius {
                continue;
            }
            let to_threat = (s.threat - cr.at).normalize_or(Vec2::Y);
            let rim_p = cr.at + to_threat * (cr.radius * 0.98);
            let rim_y = terrain_height(rim_p.x, rim_p.y);
            let at = cr.at + to_threat * (cr.radius * 0.32);
            if relief::is_hole(at.x, at.y) || relief::change(at.x, at.y) > -0.35 {
                continue;
            }
            let top = (rim_y - terrain_height(at.x, at.y)).min(CHEST);
            if top < LOW {
                continue;
            }
            let (far, gap) = (at.distance(s.anchor), at.distance(s.threat));
            if far > s.leash || gap < s.gap || s.advance > 0.0 && gap > here - s.advance
                || taken.iter().any(|p| p.distance_squared(at) < 1.1 * 1.1)
                || in_other_hull(world, at, None)
                || world.resolve_circle(at, BODY).distance_squared(at) > 0.02
                || !has_way_in(world, at, -to_threat)
            {
                continue;
            }
            let score = at.distance(s.from) + 0.3 * far + detour(at);
            if score < best.map_or(f32::INFINITY, |b| b.0) {
                best = Some((score, Spot { at, peek: at, top, face: to_threat, holder: Holder::Crater }));
            }
        }
    }
    best.map(|b| b.1)
}

/// Share of a body, from 0 to 1, that the boxes, vehicles, window sills or crater rim next to it
/// hide from somebody looking or shooting from `eye`. Walls farther away are for `World::trace`.
pub fn shelter(world: &World, eye: Vec3, feet: Vec3, height: f32) -> f32 {
    let at = Vec2::new(feet.x, feet.z);
    let mut hid = [false; PARTS];
    for h in world.hulls.iter().filter(|h| h.vel.length_squared() < 0.25 && h.gap(at) <= HUG) {
        for (k, hidden) in hid.iter_mut().enumerate().filter(|(_, h)| !**h) {
            let to = feet + Vec3::Y * height * (0.12 + 0.84 * k as f32 / (PARTS - 1) as f32) - eye;
            let d = to.length().max(0.01);
            *hidden = h.hit(eye, to / d, d).is_some();
        }
    }
    let mut check_box = |c: &Aabb| {
        // On top of it, it protects from nobody.
        if c.max.y <= feet.y + 0.1 {
            return;
        }
        for (k, h) in hid.iter_mut().enumerate().filter(|(_, h)| !**h) {
            let part = feet + Vec3::Y * height * (0.12 + 0.84 * k as f32 / (PARTS - 1) as f32);
            let to = part - eye;
            let d = to.length().max(0.01);
            *h = c.enter_ray(eye, to / d).is_some_and(|t| t < d);
        }
    };
    world.static_shields(at, HUG, &mut check_box);
    // Interior walls and window sills on any floor of TOWN / SNOW TOWN / SIEGE.
    if let Some(town) = &world.town {
        if town.inside(feet).is_some() {
            town.bodies(at, HUG, feet.y, &mut check_box);
        }
    }
    // Crater rim occlusion when standing or lying inside a dug crater.
    if relief::any() && relief::change(at.x, at.y) < -0.20 {
        for (k, h) in hid.iter_mut().enumerate().filter(|(_, h)| !**h) {
            let part = feet + Vec3::Y * height * (0.12 + 0.84 * k as f32 / (PARTS - 1) as f32);
            let to = eye - part;
            let d = to.length();
            if d < 0.8 {
                continue;
            }
            let dir = to / d;
            *h = [0.6_f32, 1.2, 1.9, 2.7].into_iter().any(|step| {
                if step >= d {
                    return false;
                }
                let p = part + dir * step;
                terrain_height(p.x, p.z) > p.y + 0.02
            });
        }
    }
    hid.iter().filter(|h| **h).count() as f32 / PARTS as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    fn search(from: Vec2, threat: Vec2, leash: f32) -> Search {
        Search { from, threat, anchor: from, leash, gap: 5.0, low_only: false, advance: 0.0, foe: false }
    }

    #[test]
    fn cover_is_found_and_protects_on_every_map_with_objects() {
        for map in [MapId::EarthOutpost, MapId::AlienHive, MapId::NeonCity, MapId::WallStreet, MapId::Fortress, MapId::Normandy, MapId::Antarctica] {
            let world = World::generate(map);
            let (mut found, mut hidden) = (0, 0.0);
            for k in 0..60 {
                let from = Vec2::from_angle(k as f32 * 2.4) * (4.0 + k as f32 * 0.6);
                let threat = from + Vec2::from_angle(k as f32 * 1.7) * 24.0;
                if let Some(s) = find(&world, &search(from, threat, 13.0), &[], |_| 0.0) {
                    let g = |p: Vec2, h: f32| Vec3::new(p.x, terrain_height(p.x, p.y) + h, p.y);
                    let height = match s.hide() { Stance::Prone => body_height(0.0, 1.0), _ => body_height(1.0, 0.0) };
                    let hid = shelter(&world, g(threat, 1.45), g(s.at, 0.0), height);
                    assert!(s.at.distance(from) <= 13.01 && s.at.distance(threat) >= 5.0);
                    assert!(hid >= 0.5, "{map:?}: {s:?} from {threat} hides {hid}");
                    found += 1;
                    hidden += hid;
                }
            }
            assert!(found >= 5, "{map:?}: only {found}");
            assert!(hidden / found as f32 > 0.7, "{map:?}: {}", hidden / found as f32);
        }
    }

    #[test]
    fn two_soldiers_do_not_share_a_place() {
        let world = World::generate(MapId::EarthOutpost);
        let s = search(Vec2::new(7.0, 7.0), Vec2::new(30.0, 30.0), 8.0);
        let a = find(&world, &s, &[], |_| 0.0).unwrap();
        let b = find(&world, &s, &[a.at], |_| 0.0).unwrap();
        assert!(a.at.distance(b.at) >= 1.3);
    }

    #[test]
    fn find_hide_finds_shelter_without_peek_and_spaces_units() {
        let world = World::generate(MapId::EarthOutpost);
        let s = search(Vec2::new(7.0, 7.0), Vec2::new(30.0, 30.0), 8.0);
        let a = find_hide(&world, &s, &[], |_| 0.0).unwrap();
        assert_eq!(a.peek, a.at);
        let b = find_hide(&world, &s, &[a.at], |_| 0.0).unwrap();
        assert_eq!(b.peek, b.at);
        assert!(a.at.distance(b.at) >= 1.1);
    }

    #[test]
    fn sandbags_hide_a_kneeling_soldier_only_from_the_other_side() {
        let world = World::generate(MapId::EarthOutpost);
        // The ring of sandbags at 16 m: this one is on the X axis.
        let bags = world.props.iter().filter(|p| p.mesh == crate::game::ids::MeshId::Sandbag).min_by(|a, b| {
            let d = |p: &crate::game::world::StaticProp| Vec2::new(p.transform.position.x - 16.0, p.transform.position.z).length();
            d(a).total_cmp(&d(b))
        });
        let c = bags.unwrap().collider.unwrap();
        let feet = Vec3::new(c.min.x - 0.5, terrain_height(c.min.x - 0.5, 0.0), (c.min.z + c.max.z) * 0.5);
        let eye = |x: f32| Vec3::new(x, feet.y + 1.4, feet.z);
        let kneeling = body_height(1.0, 0.0);
        assert!(shelter(&world, eye(feet.x + 25.0), feet, kneeling) >= 0.5);
        assert_eq!(shelter(&world, eye(feet.x - 25.0), feet, kneeling), 0.0);
        assert!(shelter(&world, eye(feet.x + 25.0), feet, body_height(0.0, 0.0)) < shelter(&world, eye(feet.x + 25.0), feet, kneeling));
        assert_eq!(shelter(&world, eye(feet.x + 25.0), feet, body_height(0.0, 1.0)), 1.0);
    }

    #[test]
    fn stationary_vehicle_rotated_hull_is_cover_until_it_moves() {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.retain(|p| p.center.length() > 30.0);
        world.index_colliders();
        let owner = hull::Owner::Vehicle(0);
        let pos = Vec3::new(0.0, terrain_height(0.0, 0.0), 0.0);
        // Sedan rotated 45 degrees: low/medium shoot-over cover.
        world.add_hull(hull::Hull::new(owner, pos, std::f32::consts::FRAC_PI_4, (0.95, -2.2, 2.2), 1.25, Vec2::ZERO));
        let threat = Vec2::new(20.0, 20.0);
        let s = find(&world, &search(Vec2::new(-3.0, -3.0), threat, 8.0), &[], |_| 0.0).expect("cover behind rotated car");
        assert!(s.is_vehicle() && !s.is_tank() && s.is_low());
        assert!(s.stands(&world));
        let g = |p: Vec2, h: f32| Vec3::new(p.x, terrain_height(p.x, p.y) + h, p.y);
        assert!(shelter(&world, g(threat, 1.45), g(s.at, 0.0), body_height(1.0, 0.0)) >= 0.5);

        // Once the car starts moving, the cover no longer holds and is not offered.
        world.hulls[0].vel = Vec2::new(3.0, 0.0);
        assert!(!s.stands(&world));
        assert!(find(&world, &search(Vec2::new(-3.0, -3.0), threat, 8.0), &[], |_| 0.0).is_none());

        // Tall stationary truck: high cover with corner peek clearing the hull.
        world.hulls[0] = hull::Hull::new(owner, pos, std::f32::consts::FRAC_PI_4, (1.2, -3.0, 3.0), 2.4, Vec2::ZERO);
        let tall = find(&world, &search(Vec2::new(-3.0, -3.0), threat, 8.0), &[], |_| 0.0).expect("corner cover behind tall truck");
        assert!(tall.is_vehicle() && !tall.is_low() && tall.peek != tall.at);
        assert!(tall.stands(&world));
    }

    #[test]
    fn high_corner_peek_clears_oblique_wall() {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.retain(|p| p.center.length() > 30.0);
        let y = terrain_height(0.0, 0.0);
        crate::game::world::push_prop(
            &mut world.props,
            crate::game::ids::MeshId::HouseWall,
            Vec2::ZERO,
            0.0,
            Vec3::ONE,
            [1.0; 4],
            Some(Vec3::new(4.0, 2.8, 0.6)),
            true,
        );
        world.index_colliders();
        // Oblique threat at 45 degrees: stepping out must clear the wall.
        let threat = Vec2::new(18.0, 18.0);
        let s = find(&world, &search(Vec2::new(-1.5, -2.0), threat, 8.0), &[], |_| 0.0).expect("corner cover");
        assert_eq!(s.height(), Height::High);
        assert!(s.peek != s.at);
        let Holder::Solid(wall) = s.holder else { panic!("expected wall box") };
        assert!(!between(&wall, threat, s.peek, y, s.top), "peek must clear oblique wall corner");
    }

    #[test]
    fn building_window_gives_cover_and_shelter_until_blown_out() {
        let mut world = World::generate(MapId::Town);
        let town = world.town.as_ref().expect("town");
        // Pick any ground-floor unbroken window.
        let (idx, port) = town.ports.iter().enumerate().find(|(_, p)| !p.door && !p.gone && p.storey == 0).expect("window");
        let post_xz = Vec2::new(port.post.x, port.post.z);
        let threat = post_xz + port.out * 22.0;
        let spot = find_window(&world, port.post, threat, post_xz, 10.0, &[]).expect("window cover");
        assert_eq!(spot.holder, Holder::Window(idx));
        assert!(spot.stands(&world));
        let eye = Vec3::new(threat.x, port.post.y + 1.45, threat.y);
        let hid = shelter(&world, eye, port.post, body_height(1.0, 0.0));
        assert!(hid >= 0.5, "crouching behind window sill should shelter ({hid})");

        // Blowing out the window invalidates the cover spot.
        world.town.as_mut().unwrap().ports[idx].gone = true;
        assert!(!spot.stands(&world));
    }

    #[test]
    fn collapsed_building_rubble_heap_gives_cover() {
        let mut world = World::generate(MapId::Town);
        let town = world.town.as_mut().expect("town");
        let b_at = town.buildings[0].at;
        let b_base = town.buildings[0].base;
        // Blast the first building until rubble piles up.
        for k in 0..4 {
            let off = Vec3::new((k % 2) as f32 * 2.5 - 1.2, b_base + 1.2, (k / 2) as f32 * 2.5 - 1.2);
            town.blast(Vec3::new(b_at.x, 0.0, b_at.y) + off, 7.0, 900.0);
        }
        for _ in 0..240 {
            town.update_ruins(1.0 / 60.0);
        }
        let mut heaps = 0;
        world.town.as_ref().unwrap().low_walls(b_at, 20.0, |_| heaps += 1);
        assert!(heaps > 0, "damaged building should produce low_walls/rubble cover boxes");
        let threat = b_at + Vec2::new(26.0, 0.0);
        let from = b_at - Vec2::new(8.0, 0.0);
        let s = find(&world, &search(from, threat, 14.0), &[], |_| 0.0).expect("cover behind rubble");
        assert!(s.stands(&world));
    }

    #[test]
    fn crater_gives_low_or_medium_cover_and_rim_shelter() {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.retain(|p| p.center.length() > 30.0);
        world.index_colliders();
        let mut soil = crate::game::soil::Soil::of(&world);
        // Dig a deep crater at origin (power = 2.5 => radius ~2.77 m, depth ~1.11 m).
        soil.ground.dig(Vec2::ZERO, 2.5).expect("dig crater");
        world.craters.clear();
        world.craters.extend_from_slice(soil.ground.craters());
        let threat = Vec2::new(25.0, 0.0);
        let s = find(&world, &search(Vec2::new(-3.0, 0.0), threat, 10.0), &[], |_| 0.0).expect("cover inside crater");
        assert_eq!(s.holder, Holder::Crater);
        assert!(s.stands(&world));
        let g = |p: Vec2, h: f32| Vec3::new(p.x, terrain_height(p.x, p.y) + h, p.y);
        let h_body = match s.hide() { Stance::Prone => body_height(0.0, 1.0), _ => body_height(1.0, 0.0) };
        let hid = shelter(&world, g(threat, 1.45), g(s.at, 0.0), h_body);
        assert!(hid >= 0.5, "crater rim should shelter {hid}");

        // Restoring the ground removes the crater cover.
        soil.ground.open(MapId::EarthOutpost);
        world.craters.clear();
        assert!(!s.stands(&world));
    }
}
