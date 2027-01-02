//! The dead of the maps as ragdolls: hostiles with a human body, soldiers of the squad and people. Everybody who dies
//! gives their bones, their speed and what hit them to the same pool, and keeps the `Id` of their body. Who has no
//! place in it falls as before.

use glam::{Vec2, Vec3};
use wiel_engine::characters::Frame;
use wiel_engine::renderer::Renderer;

use super::lab::solver::Backend;
use super::ragdoll::{Form, Id, Land, Ragdolls, LIMBS};
use super::shock::Shock;
use super::soldier::{Outfit, FRAME};
use super::world::World;
use super::{terrain_height, Game};

/// Bodies on a map, still or not. The hostiles leave up to 512 (`corpse_cap` in the engine).
const CAPACITY: usize = 640;
/// That move at once in PHOTOREAL and in TOASTER: one batch of eight.
const MOVING: usize = 24;
const MOVING_TOASTER: usize = 8;
const STEP: f32 = 1.0 / 60.0;
/// More than this behind and the bodies slow down instead of catching up.
const MAX_STEPS: f32 = 3.0;
/// Impulse of a bullet per point of damage, in newton seconds, and the most that a body takes from what killed it.
const BULLET: f32 = 0.9;
const MOST_IMPULSE: f32 = 130.0;
/// Speed that a blast gives at one meter, and how much farther than its damage it pushes.
const THROW: f32 = 15.0;
const PUSHES: f32 = 1.4;
/// A hit belongs to who falls if it was this close to one of its limbs.
const TOUCH: f32 = 0.45;
/// Somebody less fallen than this, from 0 to 1, has just died.
const JUST_DIED: f32 = 0.27;
/// Height of the hands of somebody who drags a body, and from their feet to them.
const HANDS: f32 = 0.55;
const ARM: f32 = 0.45;
/// From the feet to the hips of somebody who lies stretched.
const LEGS: f32 = 0.92;

/// Joints of each outfit, which are not those of the procedural soldier when it has textures.
#[derive(Clone)]
pub struct Frames([Frame; Outfit::ALL.len()]);

impl Default for Frames {
    fn default() -> Self {
        Self([FRAME; Outfit::ALL.len()])
    }
}

impl Frames {
    pub fn of(&self, outfit: Outfit) -> &Frame {
        &self.0[outfit as usize]
    }

    /// Asks the renderer, which knows if the textured ones are in use. Returns whether something changed.
    pub fn learn(&mut self, renderer: &Renderer) -> bool {
        let mut changed = false;
        for o in Outfit::ALL {
            let now = o.frame(renderer);
            let was = &mut self.0[o as usize];
            changed |= was.shoulder != now.shoulder || was.neck != now.neck;
            *was = now;
        }
        changed
    }
}

/// How somebody leaves the hands that carried them.
#[derive(Copy, Clone, Debug)]
pub struct Loose {
    /// Feet and heading of the carrier.
    pub feet: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
}

/// Where a body lies, for the rules that think of it as a line from the feet to the head.
#[derive(Copy, Clone, Debug)]
pub struct Lying {
    pub feet: Vec2,
    /// Lowest point.
    pub low: f32,
    /// Heading from the feet to the head. `None` while it stands.
    pub head: Option<f32>,
}

pub struct Limp {
    pub pool: Ragdolls,
    pub on: bool,
    pub frames: Frames,
    /// Seconds of this frame, or of the last one.
    pub dt: f32,
    behind: f32,
    clock: f32,
    /// Where bullets and blows met somebody since the last update, and their impulse.
    hits: Vec<(Vec3, Vec3)>,
    /// Place, reach and speed of the blasts.
    blasts: Vec<(Vec3, f32, f32)>,
    /// Cost of the last frame: what it took to follow and to step them.
    pub ms: f32,
}

impl Default for Limp {
    fn default() -> Self {
        let mut pool = Ragdolls::new(CAPACITY, MOVING);
        pool.set_backend(Backend::default());
        Self { pool, on: true, frames: Frames::default(), dt: STEP, behind: 0.0, clock: 0.0, hits: Vec::with_capacity(128), blasts: Vec::with_capacity(32), ms: 0.0 }
    }
}

impl Limp {
    pub fn reset(&mut self) {
        self.pool.clear();
        self.hits.clear();
        self.blasts.clear();
        self.behind = 0.0;
    }

    /// A bullet or a blow that met somebody at `at`. If it killed them, their body feels it.
    pub fn hit(&mut self, at: Vec3, impulse: Vec3) {
        if self.hits.len() < self.hits.capacity() {
            self.hits.push((at, impulse));
        }
    }

    pub fn bullet(&mut self, at: Vec3, dir: Vec3, damage: f32) {
        self.hit(at, dir * damage * BULLET);
    }

    /// Something went off: `radius` is how far it hurts.
    pub fn blast(&mut self, at: Vec3, radius: f32) {
        if self.blasts.len() < self.blasts.capacity() {
            self.blasts.push((at, radius * PUSHES, THROW));
        }
    }

    /// A bullet that met nobody alive: the body that stops it, and where.
    pub fn shoot(&mut self, origin: Vec3, dir: Vec3, range: f32, damage: f32) -> Option<Vec3> {
        let (t, i, part) = self.pool.trace(origin, dir, range)?;
        self.pool.shove(i, part, (dir * damage * BULLET).clamp_length_max(MOST_IMPULSE));
        Some(origin + dir * t)
    }

    /// A blow from `from` towards `dir` also moves who already lies there.
    pub fn strike(&mut self, from: Vec3, dir: Vec2, reach: f32, impulse: Vec3) {
        for i in 0..self.pool.slots() {
            let Some(at) = self.pool.middle_of(i) else { continue };
            let to = Vec2::new(at.x - from.x, at.z - from.z);
            if (at.y - from.y).abs() < 1.5 && to.length() < reach + 0.4 && to.dot(dir) > 0.3 * to.length() {
                self.pool.shove(i, self.pool.closest_part(i, from).0, impulse);
            }
        }
    }

    /// Whoever died keeps their body, or gets one: with the speed `push` when they begin to fall. If so many fall
    /// that there is no place, they do it as before, and get their body once they lie (`fallen` = 1), still until
    /// something wakes it. Whoever is `thrown` always gets one. `form` takes what it has to be fallen, 0 or 1.
    /// Returns the slot of the body.
    pub fn follow(&mut self, limp: &mut Option<Id>, fallen: f32, push: Vec3, thrown: bool, form: impl FnOnce(&Frames, f32) -> Form) -> Option<usize> {
        if let Some(i) = limp.and_then(|id| self.pool.slot(id)) {
            self.pool.keep(i);
            return Some(i);
        }
        *limp = None;
        let falls = thrown || fallen < JUST_DIED && self.pool.has_room();
        if !self.on || !falls && fallen < 1.0 {
            return None;
        }
        *limp = self.pool.add(form(&self.frames, if falls { 0.0 } else { 1.0 }), falls.then_some(push));
        let i = self.pool.slot((*limp)?)?;
        if !falls {
            return Some(i);
        }
        // What killed them.
        let mut left = MOST_IMPULSE;
        let mid = self.pool.middle_of(i)?;
        for k in 0..self.hits.len() {
            let (at, impulse) = self.hits[k];
            if at.distance_squared(mid) > 4.0 {
                continue;
            }
            let (part, away) = self.pool.closest_part(i, at);
            if away < TOUCH && left > 0.0 {
                let impulse = impulse.clamp_length_max(left);
                left -= impulse.length();
                self.pool.shove(i, part, impulse);
            }
        }
        Some(i)
    }

    /// The body of somebody alive who falls with `push` as speed. `None` if there is no place: see `Ragdolls::throw`.
    pub fn throw(&mut self, form: impl FnOnce(&Frames) -> Form, push: Vec3) -> Option<Id> {
        if !self.on || self.pool.living() * 4 >= self.pool.most * 3 || !self.pool.has_room() {
            return None;
        }
        self.pool.throw(form(&self.frames), push)
    }

    /// Somebody at `feet` pulls the body in slot `i`.
    pub fn drag(&mut self, i: usize, feet: Vec3) {
        let neck = self.pool.neck(i);
        let back = Vec2::new(neck.x - feet.x, neck.z - feet.z).normalize_or(Vec2::Y) * ARM;
        self.pool.drag(i, feet + Vec3::new(back.x, HANDS, back.y));
    }

    pub fn lying(&self, i: usize) -> Lying {
        let (hips, low, up) = self.pool.lies(i);
        let flat = Vec2::new(up.x, up.z);
        let stands = up.y > flat.length();
        let along = if stands { Vec2::ZERO } else { flat.normalize_or_zero() };
        Lying { feet: Vec2::new(hips.x, hips.z) - along * LEGS, low, head: (!stands).then(|| along.x.atan2(along.y)) }
    }

    /// The floor, the wall or the ground between `lo` and `hi` changed: whoever lay there falls. For walls that break and
    /// craters.
    pub fn disturb(&mut self, lo: Vec3, hi: Vec3) {
        self.pool.disturb(lo, hi);
    }

    /// What drives over the bodies pushes them.
    fn plow(&mut self, world: &World) {
        for h in world.hulls.iter().filter(|h| h.vel.length_squared() > 1.0) {
            let long = h.front.max(-h.back) + 1.5;
            for i in 0..self.pool.slots() {
                let Some(at) = self.pool.middle_of(i).filter(|p| Vec2::new(p.x, p.z).distance_squared(h.xz()) < long * long) else { continue };
                if at.y > h.pos.y + h.top + 1.0 || at.y < h.pos.y - 1.0 {
                    continue;
                }
                let to = Vec3::new(h.vel.x, 0.12 * h.vel.length().min(8.0), h.vel.y) * 1.05;
                self.pool.plow(i, |p| (h.gap(Vec2::new(p.x, p.z)) < 0.12 && (-0.3..h.top).contains(&(p.y - h.pos.y))).then_some(to));
            }
        }
    }

    /// What the console says of them.
    pub fn report(&self) {
        println!("[console] ragdolls={} bodies={} moving={} living={} most={} ms={:.3}", if self.on { "on" } else { "off" }, self.pool.len(), self.pool.moving(), self.pool.living(), self.pool.most, self.ms);
    }

    /// Without them, who dies falls as before: to compare both.
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        if !on {
            self.reset();
        }
    }

    #[cfg(test)]
    pub(super) fn step(&mut self, dt: f32, world: &World) {
        self.step_with_contacts(dt, world, |_, _| {});
    }

    fn step_with_contacts(&mut self, dt: f32, world: &World, mut contact: impl FnMut(Vec3, f32)) {
        self.dt = dt;
        // Those that hit somebody alive on the ground, or who has just died there.
        for (at, impulse) in self.hits.drain(..) {
            self.pool.sting(at, impulse.clamp_length_max(MOST_IMPULSE), TOUCH);
        }
        for (at, reach, power) in self.blasts.drain(..) {
            let shock = Shock { at, radius: reach, damage: 0.0 };
            self.pool.blast_through(at, reach, power, |feet, tall| shock.open(world, feet, tall));
        }
        self.pool.sweep();
        self.plow(world);
        self.behind = (self.behind + dt).min(STEP * MAX_STEPS);
        let wet = world.has_water_contacts();
        while self.behind >= STEP {
            self.behind -= STEP;
            let mut before = [(0, [Vec3::ZERO; LIMBS], 0.0); MOVING];
            let mut count = 0;
            if wet {
                for i in self.pool.moving_slots() {
                    if let Some(points) = self.pool.water_points(i) {
                        before[count] = (i, points, -self.pool.place(i).1.y);
                        count += 1;
                    }
                }
            }
            self.pool.step(STEP, world);
            for (i, from, incoming) in &before[..count] {
                let Some(to) = self.pool.water_points(*i) else { continue };
                let first = from.iter().copied().zip(to).filter_map(|(a, b)| {
                    let descent = a.y - b.y;
                    let speed = (descent / STEP).max(*incoming);
                    if speed < 1.5 {
                        return None;
                    }
                    let hit = super::water_contact::entry(world, a, b)?;
                    Some(((a.y - hit.y) / descent, hit, speed))
                }).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, hit, speed)) = first {
                    self.pool.mark_water_hit(*i);
                    contact(hit, (speed * 0.065).clamp(0.32, 1.45));
                }
            }
        }
    }

    /// `own` is the body through whose eyes it is seen: it would fill the view.
    pub fn render(&self, renderer: &mut Renderer, world: &World, own: Option<Id>) {
        let own = own.and_then(|id| self.pool.slot(id));
        self.pool.render(renderer, self.behind / STEP, |i, at| Some(i) != own && !world.veiled(at));
    }
}

impl Land for World {
    fn height(&self, x: f32, z: f32, feet: f32) -> f32 {
        self.ground_of_bodies(Vec3::new(x, feet, z))
    }

    fn boxes(&self, lo: Vec3, hi: Vec3, f: &mut dyn FnMut(Vec3, Vec3)) {
        self.boxes_between(lo, hi, |b| f(b.min, b.max));
    }

    fn half(&self) -> f32 {
        if self.city.is_some() { self.walk_half } else { self.arena_half_size }
    }
}

impl Game {
    /// Kills every hostile and passerby within `reach` of the player with a push away from there, to try how they fall.
    /// Returns how many.
    pub(super) fn fell(&mut self, reach: f32) -> usize {
        let from = self.player.world_pos();
        let mut n = 0;
        for i in 0..self.zombies.count_all() {
            let to = self.zombies.feet(i) - from;
            if self.zombies.is_alive(i) && to.length() < reach && self.zombies.hurt(i, 1e6) {
                self.limp.bullet(from + to + Vec3::Y * 1.3, to.normalize_or(Vec3::Z), 60.0);
                n += 1;
            }
        }
        for i in 0..self.crowd.list.len() {
            let at = self.crowd.list[i].pos;
            let to = Vec3::new(at.x - from.x, 0.0, at.y - from.z);
            if to.length() < reach && self.crowd.hurt(i, 1e6) {
                self.limp.bullet(Vec3::new(at.x, terrain_height(at.x, at.y) + 1.3, at.y), to.normalize_or(Vec3::Z), 60.0);
                n += 1;
            }
        }
        n
    }

    /// Gives a body to whoever has just died, follows those that there are and moves them. After everything else.
    pub(super) fn update_limp(&mut self) {
        let start = std::time::Instant::now();
        // In a menu the time does not pass.
        let dt = (self.elapsed - self.limp.clock).clamp(0.0, 0.1);
        self.limp.clock = self.elapsed;
        if dt == 0.0 {
            return;
        }
        self.limp.dt = dt;
        self.limp.pool.most = if self.menu.graphics.mode() == wiel_engine::types::GraphicsMode::Toaster { MOVING_TOASTER } else { MOVING };
        let limp = &mut self.limp;
        self.zombies.go_limp(limp);
        self.player.tumble(limp);
        self.allies.go_limp(limp);
        self.civilians.go_limp(limp);
        self.crew.go_limp(limp);
        self.crowd.go_limp(limp);
        self.garrison.go_limp(limp);
        self.beach.go_limp(limp);
        self.dday.go_limp(limp);
        limp.step_with_contacts(dt, &self.world, |hit, size| {
            super::water_contact::impact(&mut self.ordnance, &mut self.effects, hit, size);
        });
        limp.ms = start.elapsed().as_secs_f32() * 1e3;
    }
}

#[cfg(test)]
mod tests;
