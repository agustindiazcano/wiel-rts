//! Experimental physics of the PHYSICS LAB: Agustin Diaz-Cano's unified solver, ported from his
//! TypeScript engine. Contacts are solved on positions and the speed is what the body moved, so
//! piles rest without contact impulses (the literature calls this family XPBD).
//!
//! It knows nothing of the game: spheres, rigid distances between them (a box is 8 spheres), a
//! height function and solid boxes. Nothing is allocated while stepping, and the same calls give
//! the same positions.
//!
//! Differences from the original: a sleeping body wakes up when what holds it moves away, balls
//! turn (friction acts on the point of contact, so they roll), and a body has to stay slow for
//! `SLEEP_TIME` before it stops.
//!
//! With the feature `c-kernels`, on by default, a second backend steps the same bodies in C17 (`csrc/phys`): eight
//! contacts at a time, boxes as rigid bodies and impulses that last from one step to the next.

use glam::{IVec3, Mat3, Quat, Vec2, Vec3};

use super::water::{Water, Wet, DENSITY};
#[cfg(feature = "c-kernels")]
use native::Native;

#[cfg(feature = "c-kernels")]
mod native;

/// Who steps the bodies. The labs start on the default one.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Backend {
    #[cfg_attr(not(feature = "c-kernels"), default)]
    Rust,
    #[cfg_attr(feature = "c-kernels", default)]
    C17,
}

/// Keeps blasts and wells finite at distance 0 (the "saturation" of the original).
pub const SATURATION: f32 = 0.25;
/// Spheres of a box.
pub const CORNERS: usize = 8;
/// Largest sphere the hash finds.
pub const MAX_RADIUS: f32 = 0.5;

const HASH_SIZE: usize = 8192;
/// A pair closer than touching plus this is kept for the whole sub-step.
const PAIR_MARGIN: f32 = 0.08;
const PAIRS_PER_BODY: usize = 10;
const SLEEP_TIME: f32 = 0.25;
/// A contact deeper than this wakes the sleeper that an awake body presses on.
const WAKE_OVERLAP: f32 = 0.008;
/// A body that moved this far from where it last rested wakes the sleepers it touches.
const WAKE_TRAVEL: f32 = 0.01;
const BLAST_LIFT: f32 = 18.0;
const BLAST_MAX_SPEED: f32 = 60.0;
/// Turning of a solid ball against its mass: 1 / (2/5).
const BALL_SPIN: f32 = 2.5;
/// Slow drag of the water per second, for every kilogram displaced: floating bodies come to rest.
const CALMING: f32 = 1.0;
const NONE: u32 = u32::MAX;

#[derive(Copy, Clone, Debug)]
pub struct Params {
    pub gravity: f32,
    /// Contact stiffness in N/m (Hooke). Its inverse is how much a contact gives.
    pub stiffness: f32,
    pub friction: f32,
    /// Resistance to rolling, as a share of the push: the slope a resting ball holds.
    pub rolling: f32,
    /// Per second.
    pub air_drag: f32,
    pub substeps: u32,
    pub passes: u32,
    /// Slower contacts do not bounce.
    pub rest_speed: f32,
    pub sleep_speed: f32,
    pub sleep: bool,
    pub blast_power: f32,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            gravity: 20.0,
            stiffness: 100_000.0,
            friction: 0.8,
            rolling: 0.08,
            air_drag: 0.02,
            substeps: 3,
            passes: 5,
            rest_speed: 1.5,
            sleep_speed: 0.3,
            sleep: true,
            blast_power: 320.0,
        }
    }
}

/// Point that pulls with `strength / (d + 0.25)`, fading to nothing at `reach`. Inside there is
/// neither flat gravity nor air.
#[derive(Copy, Clone, Debug)]
pub struct Well {
    pub at: Vec3,
    pub strength: f32,
    pub reach: f32,
}

impl Well {
    fn pull(&self, d: f32) -> f32 {
        self.strength * (1.0 - d / self.reach).max(0.0) / (d + SATURATION)
    }

    /// Speed of a circular orbit at distance `d`.
    pub fn orbit_speed(&self, d: f32) -> f32 {
        (self.pull(d) * d).sqrt()
    }
}

/// What never moves.
pub struct Scene {
    pub height: fn(f32, f32) -> f32,
    /// Half side of the square closed by walls.
    pub half: f32,
    /// Lowest and highest corner of each solid box.
    pub boxes: Vec<(Vec3, Vec3)>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Ball,
    /// First sphere of a box; the other seven are `Part`.
    Crate,
    Part,
}

#[derive(Copy, Clone, Debug)]
struct Bone {
    a: u32,
    b: u32,
    rest: f32,
}

#[derive(Copy, Clone, Debug)]
struct Pair {
    a: u32,
    b: u32,
    /// Speed of separation owed after the sub-step.
    owed: f32,
    grip: Grip,
}

/// Push and rub of a contact during the sub-step. Friction is bounded by the whole push, not by
/// that of one pass: the last passes barely push, and what rests would creep.
#[derive(Copy, Clone, Debug, Default)]
struct Grip {
    pushed: f32,
    rubbed: f32,
}

impl Grip {
    /// How much of `wanted` friction the contact still holds.
    fn hold(&mut self, push: f32, wanted: f32, friction: f32) -> f32 {
        self.pushed += push;
        let pull = wanted.min((friction * self.pushed - self.rubbed).max(0.0));
        self.rubbed += pull;
        pull
    }
}

pub struct Solver {
    pub params: Params,
    pub scene: Scene,
    pub wells: Vec<Well>,
    pub water: Option<Water>,
    /// Somebody on foot: feet and radius. Pushes bodies and is not pushed.
    pub walker: Option<(Vec3, f32)>,
    /// Whose are the bodies that are added now. The solver does not look at it.
    pub mark: u8,
    capacity: usize,
    pub pos: Vec<Vec3>,
    vel: Vec<Vec3>,
    /// Position at the start of the sub-step.
    from: Vec<Vec3>,
    /// Position before the last step, to draw in between.
    last: Vec<Vec3>,
    /// Where the body last rested.
    anchor: Vec<Vec3>,
    rot: Vec<Quat>,
    omega: Vec<Vec3>,
    /// Turn during the sub-step.
    turn: Vec<Vec3>,
    pub radius: Vec<f32>,
    /// Cubic meters. The spheres of a box share the whole box.
    volume: Vec<f32>,
    /// The water around each body, looked up once per step, and how much of the body is under it.
    wet: Vec<Wet>,
    pub sunk: Vec<f32>,
    /// The same for the whole body it belongs to, at the start of the step.
    sunk_whole: Vec<f32>,
    inv_mass: Vec<f32>,
    spin: Vec<f32>,
    bounciness: Vec<f32>,
    shape: Vec<Shape>,
    /// First sphere of the body it belongs to (itself for a ball).
    owner: Vec<u32>,
    marks: Vec<u8>,
    touched: Vec<bool>,
    asleep: Vec<bool>,
    /// Woken since the last sub-step.
    fresh: Vec<bool>,
    any_fresh: bool,
    slow_for: Vec<f32>,
    /// Speed owed by a fixed surface, along its normal.
    rebound: Vec<(Vec3, f32)>,
    /// Of the contacts with what never moves.
    grip: Vec<Grip>,
    cell: Vec<IVec3>,
    next: Vec<u32>,
    head: Vec<u32>,
    /// Awake when the search for pairs began, as a list and by body.
    seekers: Vec<u32>,
    seeks: Vec<bool>,
    /// Side of a hash cell: the widest body and the margin.
    cell_size: f32,
    hashed: usize,
    pairs: Vec<Pair>,
    bones: Vec<Bone>,
    /// Half sides of the box between the centers of its spheres. Zero for a ball.
    arm: Vec<Vec3>,
    last_gravity: f32,
    #[cfg(feature = "c-kernels")]
    native: Option<Box<Native>>,
}

fn ball_volume(r: f32) -> f32 {
    4.0 / 3.0 * std::f32::consts::PI * r * r * r
}

/// Keeps what has a place in `to`, in the same order.
fn squeeze<T: Copy>(v: &mut Vec<T>, to: &[u32]) {
    let mut i = 0;
    v.retain(|_| {
        i += 1;
        to[i - 1] != NONE
    });
}

fn slot(c: IVec3) -> usize {
    let h = c.x.wrapping_mul(73_856_093) ^ c.y.wrapping_mul(19_349_663) ^ c.z.wrapping_mul(83_492_791);
    h as usize & (HASH_SIZE - 1)
}

impl Solver {
    pub fn new(scene: Scene, capacity: usize) -> Self {
        Self {
            params: Params::default(),
            scene,
            wells: Vec::with_capacity(8),
            water: None,
            walker: None,
            mark: 0,
            capacity,
            pos: Vec::with_capacity(capacity),
            vel: Vec::with_capacity(capacity),
            from: Vec::with_capacity(capacity),
            last: Vec::with_capacity(capacity),
            anchor: Vec::with_capacity(capacity),
            rot: Vec::with_capacity(capacity),
            omega: Vec::with_capacity(capacity),
            turn: Vec::with_capacity(capacity),
            radius: Vec::with_capacity(capacity),
            volume: Vec::with_capacity(capacity),
            wet: Vec::with_capacity(capacity),
            sunk: Vec::with_capacity(capacity),
            sunk_whole: Vec::with_capacity(capacity),
            inv_mass: Vec::with_capacity(capacity),
            spin: Vec::with_capacity(capacity),
            bounciness: Vec::with_capacity(capacity),
            shape: Vec::with_capacity(capacity),
            owner: Vec::with_capacity(capacity),
            marks: Vec::with_capacity(capacity),
            touched: Vec::with_capacity(capacity),
            asleep: Vec::with_capacity(capacity),
            fresh: Vec::with_capacity(capacity),
            any_fresh: false,
            slow_for: Vec::with_capacity(capacity),
            rebound: Vec::with_capacity(capacity),
            grip: Vec::with_capacity(capacity),
            cell: Vec::with_capacity(capacity),
            next: Vec::with_capacity(capacity),
            head: vec![NONE; HASH_SIZE],
            seekers: Vec::with_capacity(capacity),
            seeks: Vec::with_capacity(capacity),
            cell_size: PAIR_MARGIN,
            hashed: 0,
            pairs: Vec::with_capacity(capacity * PAIRS_PER_BODY),
            bones: Vec::with_capacity(capacity / CORNERS * 28),
            arm: Vec::with_capacity(capacity),
            last_gravity: f32::NAN,
            #[cfg(feature = "c-kernels")]
            native: None,
        }
    }

    pub fn backend(&self) -> Backend {
        #[cfg(feature = "c-kernels")]
        if self.native.is_some() {
            return Backend::C17;
        }
        Backend::Rust
    }

    /// Changes who steps, with the bodies where they are. False if this build has no C17.
    pub fn set_backend(&mut self, backend: Backend) -> bool {
        if backend == self.backend() {
            return true;
        }
        #[cfg(feature = "c-kernels")]
        {
            self.native = (backend == Backend::C17).then(|| Box::new(Native::new(self.capacity)));
            // Each one has its own list of contacts.
            self.clear_hash();
            self.pairs.clear();
            self.wake_all();
            true
        }
        #[cfg(not(feature = "c-kernels"))]
        false
    }

    pub fn clear(&mut self) {
        self.clear_hash();
        #[cfg(feature = "c-kernels")]
        if let Some(n) = &mut self.native {
            n.reset();
        }
        for v in [&mut self.pos, &mut self.vel, &mut self.from, &mut self.last, &mut self.anchor, &mut self.omega, &mut self.turn, &mut self.arm] {
            v.clear();
        }
        for v in [&mut self.radius, &mut self.volume, &mut self.sunk, &mut self.sunk_whole, &mut self.inv_mass, &mut self.spin, &mut self.bounciness, &mut self.slow_for] {
            v.clear();
        }
        for v in [&mut self.touched, &mut self.asleep, &mut self.fresh] {
            v.clear();
        }
        self.rot.clear();
        self.wet.clear();
        self.shape.clear();
        self.owner.clear();
        self.marks.clear();
        self.rebound.clear();
        self.grip.clear();
        self.cell.clear();
        self.next.clear();
        self.pairs.clear();
        self.bones.clear();
        self.any_fresh = false;
        self.cell_size = PAIR_MARGIN;
    }

    /// Takes bodies away and leaves the others where they are. Those that touched one wake up.
    pub fn remove(&mut self, gone: impl Fn(&Self, usize) -> bool) {
        let n = self.len();
        self.clear_hash();
        // New place of each sphere.
        let mut to = std::mem::take(&mut self.next);
        to.clear();
        let mut kept = 0;
        for i in 0..n {
            let first = self.owner[i] as usize;
            let leaves = if first == i { gone(self, i) } else { to[first] == NONE };
            to.push(if leaves { NONE } else { kept });
            kept += !leaves as u32;
        }
        if kept as usize == n {
            self.next = to;
            return;
        }
        for i in (0..n).filter(|&i| to[i] != NONE) {
            let near = |j: usize| self.pos[i].distance_squared(self.pos[j]) < (self.radius[i] + self.radius[j] + PAIR_MARGIN).powi(2);
            if self.asleep[i] && (0..n).any(|j| to[j] == NONE && near(j)) {
                self.wake(i);
            }
        }
        for v in [&mut self.pos, &mut self.vel, &mut self.from, &mut self.last, &mut self.anchor, &mut self.omega, &mut self.turn, &mut self.arm] {
            squeeze(v, &to);
        }
        for v in [&mut self.radius, &mut self.volume, &mut self.sunk, &mut self.sunk_whole, &mut self.inv_mass, &mut self.spin, &mut self.bounciness, &mut self.slow_for] {
            squeeze(v, &to);
        }
        for v in [&mut self.touched, &mut self.asleep, &mut self.fresh] {
            squeeze(v, &to);
        }
        squeeze(&mut self.rot, &to);
        squeeze(&mut self.wet, &to);
        squeeze(&mut self.shape, &to);
        squeeze(&mut self.owner, &to);
        squeeze(&mut self.marks, &to);
        squeeze(&mut self.rebound, &to);
        squeeze(&mut self.grip, &to);
        squeeze(&mut self.cell, &to);
        self.owner.iter_mut().for_each(|o| *o = to[*o as usize]);
        self.bones.retain_mut(|b| {
            (b.a, b.b) = (to[b.a as usize], to[b.b as usize]);
            b.a != NONE
        });
        self.pairs.clear();
        to.truncate(kept as usize);
        self.next = to;
        // It keeps contacts by sphere, and they are others now.
        #[cfg(feature = "c-kernels")]
        if let Some(n) = &mut self.native {
            n.reset();
        }
    }

    pub fn mark_of(&self, i: usize) -> u8 {
        self.marks[i]
    }

    /// Half sides of a box.
    pub fn half_sides(&self, i: usize) -> Vec3 {
        self.arm[i] + self.radius[i]
    }

    pub fn len(&self) -> usize {
        self.pos.len()
    }

    /// Balls and boxes, and how many of them sleep.
    pub fn census(&self) -> (usize, usize) {
        self.bodies().fold((0, 0), |(n, s), i| (n + 1, s + self.asleep[i] as usize))
    }

    /// First sphere of every ball and box.
    pub fn bodies(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.len()).filter(|&i| self.shape[i] != Shape::Part)
    }

    pub fn shape(&self, i: usize) -> Shape {
        self.shape[i]
    }

    /// Kilograms per cubic meter.
    pub fn density(&self, i: usize) -> f32 {
        1.0 / (self.inv_mass[i] * self.volume[i])
    }

    /// Share of a whole body that is under water.
    pub fn submerged(&self, i: usize) -> f32 {
        let parts = self.parts(i);
        let n = parts.len() as f32;
        parts.map(|j| self.sunk[j]).sum::<f32>() / n
    }

    pub fn is_asleep(&self, i: usize) -> bool {
        self.asleep[i]
    }

    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, at: Vec3, vel: Vec3, radius: f32, volume: f32, mass: f32, spin: f32, bounciness: f32, shape: Shape, owner: usize) {
        self.pos.push(at);
        self.vel.push(vel);
        self.from.push(at);
        self.last.push(at);
        self.anchor.push(at);
        self.rot.push(Quat::IDENTITY);
        self.omega.push(Vec3::ZERO);
        self.turn.push(Vec3::ZERO);
        self.radius.push(radius);
        self.cell_size = self.cell_size.max(2.0 * radius + PAIR_MARGIN);
        self.volume.push(volume);
        self.wet.push(Wet::default());
        self.sunk.push(0.0);
        self.sunk_whole.push(0.0);
        self.inv_mass.push(1.0 / mass);
        self.spin.push(spin);
        self.bounciness.push(bounciness);
        self.shape.push(shape);
        self.owner.push(owner as u32);
        self.marks.push(self.mark);
        self.touched.push(false);
        self.asleep.push(false);
        self.fresh.push(false);
        self.slow_for.push(0.0);
        self.rebound.push((Vec3::Y, 0.0));
        self.grip.push(Grip::default());
        self.cell.push(IVec3::ZERO);
        self.next.push(NONE);
        self.arm.push(Vec3::ZERO);
    }

    /// `None` when there is no room left.
    pub fn add_ball(&mut self, at: Vec3, vel: Vec3, radius: f32, mass: f32) -> Option<usize> {
        let i = self.len();
        if i >= self.capacity {
            return None;
        }
        // 1 - 0.273, the "silk viscosity" of the original.
        let radius = radius.min(MAX_RADIUS);
        self.push(at, vel, radius, ball_volume(radius), mass, BALL_SPIN, 0.727, Shape::Ball, i);
        Some(i)
    }

    /// Eight spheres at the corners, held by the 28 distances between them.
    pub fn add_crate(&mut self, at: Vec3, half: Vec3, rot: Quat, mass: f32) -> Option<usize> {
        let first = self.len();
        if first + CORNERS > self.capacity {
            return None;
        }
        let r = (half.min_element() * 0.5).min(MAX_RADIUS);
        let arm = half - Vec3::splat(r);
        for c in 0..CORNERS {
            let sign = |bit: usize| if c & bit != 0 { 1.0 } else { -1.0 };
            let corner = rot * (arm * Vec3::new(sign(1), sign(2), sign(4)));
            let shape = if c == 0 { Shape::Crate } else { Shape::Part };
            self.push(at + corner, Vec3::ZERO, r, half.element_product(), mass / CORNERS as f32, 0.0, 0.25, shape, first);
            self.arm[first + c] = arm;
        }
        for a in first..first + CORNERS {
            for b in a + 1..first + CORNERS {
                self.bones.push(Bone { a: a as u32, b: b as u32, rest: self.pos[a].distance(self.pos[b]) });
            }
        }
        Some(first)
    }

    fn parts(&self, i: usize) -> std::ops::Range<usize> {
        let first = self.owner[i] as usize;
        first..first + if self.shape[first] == Shape::Ball { 1 } else { CORNERS }
    }

    /// Center and turn, `k` (0 to 1) of the way through the last step.
    pub fn pose(&self, i: usize, k: f32) -> (Vec3, Quat) {
        let at = |j: usize| self.last[j].lerp(self.pos[j], k);
        if self.shape[i] == Shape::Ball {
            return (at(i), self.rot[i]);
        }
        let (mut center, mut x, mut y) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        for (c, j) in self.parts(i).enumerate() {
            let p = at(j);
            center += p;
            x += if c & 1 != 0 { p } else { -p };
            y += if c & 2 != 0 { p } else { -p };
        }
        let x = x.normalize_or(Vec3::X);
        let y = (y - x * y.dot(x)).normalize_or(x.any_orthonormal_vector());
        (center / CORNERS as f32, Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
    }

    fn wake(&mut self, i: usize) {
        if !self.asleep[i] {
            return;
        }
        for j in self.parts(i) {
            self.asleep[j] = false;
            self.fresh[j] = true;
            self.slow_for[j] = 0.0;
        }
        self.any_fresh = true;
    }

    pub fn wake_all(&mut self) {
        (0..self.len()).for_each(|i| self.wake(i));
    }

    /// Pushes a body at a point. A box shares it among its spheres by how near they are, so it turns.
    pub fn shove(&mut self, i: usize, impulse: Vec3, at: Vec3) {
        self.wake(i);
        let parts = self.parts(i);
        if parts.len() == 1 {
            self.vel[i] += impulse * self.inv_mass[i];
            // Hit off center: it turns as well.
            self.omega[i] += (at - self.pos[i]).cross(impulse) * (self.inv_mass[i] * self.spin[i] / (self.radius[i] * self.radius[i]));
            return;
        }
        let near = |s: &Self, j: usize| 1.0 / (s.pos[j].distance_squared(at) + 0.05);
        let sum: f32 = parts.clone().map(|j| near(self, j)).sum();
        for j in parts {
            let share = near(self, j) / sum;
            self.vel[j] += impulse * (share * self.inv_mass[j]);
        }
    }

    /// Blast with impulse `power (1 - d/R) / (d + 0.25)` plus a lift, up to 60 m/s.
    pub fn blast(&mut self, at: Vec3, reach: f32) {
        #[cfg(feature = "c-kernels")]
        if self.native.is_some() {
            return self.blast_native(at, reach);
        }
        for i in 0..self.len() {
            let to = self.pos[i] - at;
            let d = to.length();
            if d >= reach {
                continue;
            }
            self.wake(i);
            let fall = 1.0 - d / reach;
            // The spheres of a box share the impulse of the whole.
            let share = self.inv_mass[i] / self.parts(i).len() as f32;
            let out = to.normalize_or(Vec3::Y) * (self.params.blast_power * fall / (d + SATURATION));
            let kick = Vec3::new(out.x, out.y.abs() + BLAST_LIFT * fall, out.z) * share;
            self.vel[i] += kick.clamp_length_max(BLAST_MAX_SPEED);
        }
    }

    /// Nearest body that a ray meets: distance and body.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, usize)> {
        let mut best = None;
        let mut reach = range;
        for i in self.bodies() {
            let t = if self.shape[i] == Shape::Ball {
                let to = self.pos[i] - origin;
                let along = to.dot(dir);
                let left = self.radius[i] * self.radius[i] - (to.length_squared() - along * along);
                if left < 0.0 { continue } else { along - left.sqrt() }
            } else {
                let (center, rot) = self.pose(i, 1.0);
                // Half sides: half the distance along each edge, plus the radius of the corners.
                let half = Vec3::new(self.pos[i].distance(self.pos[i + 1]), self.pos[i].distance(self.pos[i + 2]), self.pos[i].distance(self.pos[i + 4])) * 0.5 + self.radius[i];
                let inv = rot.inverse();
                let (o, d) = (inv * (origin - center), (inv * dir).recip());
                let (a, b) = ((-half - o) * d, (half - o) * d);
                let (enter, exit) = (a.min(b).max_element(), a.max(b).min_element());
                if enter > exit { continue } else { enter }
            };
            if t > 0.0 && t < reach {
                reach = t;
                best = Some((t, i));
            }
        }
        best
    }

    /// One fixed step.
    pub fn step(&mut self, dt: f32) {
        self.last.copy_from_slice(&self.pos);
        if self.params.gravity != self.last_gravity {
            self.last_gravity = self.params.gravity;
            self.wake_all();
        }
        if !self.params.sleep {
            self.wake_all();
        }
        #[cfg(feature = "c-kernels")]
        if self.native.is_some() {
            return self.step_native(dt);
        }
        if let Some((feet, r)) = self.walker {
            for i in 0..self.len() {
                if self.asleep[i] && walker_push(self.pos[i], self.radius[i], feet, r).is_some() {
                    self.wake(i);
                }
            }
        }
        self.look_at_the_water(dt);
        let n = self.params.substeps.max(1);
        for _ in 0..n {
            self.substep(dt / n as f32);
        }
    }

    fn substep(&mut self, h: f32) {
        self.wake_the_unsupported();
        self.predict(h);
        self.find_pairs();
        for pass in 0..self.params.passes {
            self.solve_bones();
            self.solve_pairs(h);
            for i in 0..self.len() {
                if !self.asleep[i] {
                    self.solve_fixed(i, pass == 0, h);
                }
            }
        }
        for i in 0..self.len() {
            if !self.asleep[i] {
                self.vel[i] = (self.pos[i] - self.from[i]) / h;
                if self.spin[i] > 0.0 {
                    self.omega[i] = self.turn[i] / h;
                    self.rot[i] = (Quat::from_scaled_axis(self.turn[i]) * self.rot[i]).normalize();
                }
            }
        }
        self.give_back_bounces();
        self.fall_asleep(h);
    }

    fn leaves(&self, i: usize) -> bool {
        self.vel[i].length_squared() > self.params.sleep_speed.powi(2) || self.pos[i].distance_squared(self.anchor[i]) > WAKE_TRAVEL * WAKE_TRAVEL
    }

    /// A body that moves away wakes the sleepers that were touching it, which may rest on it.
    fn wake_the_unsupported(&mut self) {
        for k in 0..self.pairs.len() {
            let Pair { a, b, .. } = self.pairs[k];
            let (a, b) = (a as usize, b as usize);
            match (self.asleep[a], self.asleep[b]) {
                (true, false) if self.leaves(b) => self.wake(a),
                (false, true) if self.leaves(a) => self.wake(b),
                _ => {}
            }
        }
        // Pairs of two sleepers are not listed: whoever was just woken looks around once.
        if !std::mem::take(&mut self.any_fresh) {
            return;
        }
        for i in 0..self.hashed {
            if !std::mem::take(&mut self.fresh[i]) || !self.leaves(i) {
                continue;
            }
            for k in 0..27 {
                let c = self.cell[i] + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
                let mut j = self.head[slot(c)];
                while j != NONE {
                    let o = j as usize;
                    j = self.next[o];
                    let reach = self.radius[i] + self.radius[o] + PAIR_MARGIN;
                    if self.asleep[o] && self.pos[i].distance_squared(self.pos[o]) < reach * reach {
                        self.wake(o);
                    }
                }
            }
        }
    }

    fn predict(&mut self, h: f32) {
        let drag = (1.0 - self.params.air_drag * h).max(0.0);
        for i in 0..self.pos.len() {
            let p = self.pos[i];
            self.from[i] = p;
            self.touched[i] = false;
            self.rebound[i].1 = 0.0;
            self.grip[i] = Grip::default();
            if self.asleep[i] {
                continue;
            }
            let mut v = self.vel[i];
            let mut floating = false;
            for w in &self.wells {
                let to = w.at - p;
                let d = to.length();
                if d < w.reach {
                    floating = true;
                    v += to * (w.pull(d) * h / d.max(1e-4));
                }
            }
            if !floating {
                if self.sunk[i] > 0.0 || self.water.is_some() {
                    v = self.swim(i, v, h);
                } else {
                    v.y -= self.params.gravity * h;
                }
                v *= drag;
            }
            self.vel[i] = v;
            self.pos[i] = p + v * h;
            self.turn[i] = self.omega[i] * h;
        }
    }

    /// Water around every body. What sleeps wakes when the waves reach it or the flow can drag it.
    fn look_at_the_water(&mut self, dt: f32) {
        let Some(mut water) = self.water.take() else { return };
        water.advance(dt);
        for i in 0..self.len() {
            let wet = water.sample(self.pos[i]);
            self.wet[i] = wet;
            self.sunk[i] = self.share_under(i, self.pos[i].y);
            if self.asleep[i] && self.sunk[i] > 0.0 {
                let displaced = DENSITY * self.volume[i];
                let weight = (1.0 / self.inv_mass[i] - displaced) * self.params.gravity;
                let drag = 0.5 * DENSITY * self.face(i) * wet.flow.length_squared();
                if self.sunk[i] < 1.0 || drag > self.params.friction * 0.5 * weight {
                    self.wake(i);
                }
            }
        }
        self.water = Some(water);
        for i in 0..self.len() {
            if self.shape[i] != Shape::Part {
                let whole = self.submerged(i);
                self.parts(i).for_each(|j| self.sunk_whole[j] = whole);
            }
        }
        self.shoot_geysers();
    }

    /// What the author's whirlpool swallowed goes back up.
    fn shoot_geysers(&mut self) {
        for i in 0..self.len() {
            if self.shape[i] == Shape::Part {
                continue;
            }
            if let Some(v) = self.water.as_ref().and_then(|w| w.geyser(self.pos[i])) {
                self.wake(i);
                self.parts(i).for_each(|j| self.vel[j] = v);
            }
        }
    }

    /// Share of the body under the surface with its center at `y`.
    fn share_under(&self, i: usize, y: f32) -> f32 {
        let r = self.radius[i];
        let d = (self.wet[i].surface - y + r).clamp(0.0, 2.0 * r);
        if self.shape[i] == Shape::Ball {
            // Cap of a sphere
            d * d * (3.0 * r - d) / (4.0 * r * r * r)
        } else {
            d / (2.0 * r)
        }
    }

    /// Area that meets the water times its drag coefficient.
    fn face(&self, i: usize) -> f32 {
        let r = self.radius[i];
        if self.shape[i] == Shape::Ball {
            0.47 * std::f32::consts::PI * r * r
        } else {
            // An eighth of a box of side 4 r
            1.05 * 2.0 * r * r
        }
    }

    /// Speed after `h` with weight, Archimedes' push and the drag of the water.
    fn swim(&mut self, i: usize, mut v: Vec3, h: f32) -> Vec3 {
        let g = self.params.gravity;
        self.sunk[i] = self.share_under(i, self.pos[i].y);
        let mass = 1.0 / self.inv_mass[i];
        let displaced = DENSITY * self.volume[i] * self.sunk[i];
        // A body that speeds up takes along half of the water it displaces. The corners of a box do
        // it together: one by one, the dry ones would weigh more than the wet ones push.
        let moved = mass + 0.5 * DENSITY * self.volume[i] * self.sunk_whole[i];
        v += (self.wet[i].up * displaced - Vec3::Y * mass) * (g * h / moved);
        if displaced > 0.0 {
            let slip = v - self.wet[i].flow;
            let drag = (0.5 * DENSITY * self.face(i) * self.sunk[i] * slip.length() + CALMING * displaced) / moved;
            v = self.wet[i].flow + slip / (1.0 + drag * h);
            self.omega[i] /= 1.0 + 1.5 * self.sunk[i] * h;
        }
        v
    }

    fn clear_hash(&mut self) {
        for c in &self.cell[..self.hashed] {
            self.head[slot(*c)] = NONE;
        }
        self.hashed = 0;
    }

    fn find_pairs(&mut self) {
        self.clear_hash();
        self.seekers.clear();
        self.seeks.clear();
        let n = self.len();
        for i in 0..n {
            let c = (self.pos[i] / self.cell_size).floor().as_ivec3();
            self.cell[i] = c;
            let s = slot(c);
            self.next[i] = self.head[s];
            self.head[s] = i as u32;
            self.seeks.push(!self.asleep[i]);
            if !self.asleep[i] {
                self.seekers.push(i as u32);
            }
        }
        self.hashed = n;
        self.pairs.clear();
        let (rest, sleep_wake) = (self.params.rest_speed, self.params.rest_speed * 0.5);
        // Two sleepers never pair, so they do not search. With few of them it is cheaper that all
        // the bodies search half of the neighborhood: the other half finds them.
        let few = self.seekers.len() * 2 < n;
        for turn in 0..if few { self.seekers.len() } else { n } {
            let i = if few { self.seekers[turn] as usize } else { turn };
            for k in if few { 0 } else { 13 }..27 {
                let c = self.cell[i] + IVec3::new(k % 3 - 1, k / 3 % 3 - 1, k / 9 - 1);
                let mut j = self.head[slot(c)];
                while j != NONE {
                    let o = j as usize;
                    j = self.next[o];
                    // Other cells may share the slot.
                    if self.cell[o] != c || (few && self.seeks[o] && o <= i) || (!few && k == 13 && o <= i) || self.owner[o] == self.owner[i] || (self.asleep[i] && self.asleep[o]) {
                        continue;
                    }
                    let to = self.pos[i] - self.pos[o];
                    let reach = self.radius[i] + self.radius[o] + PAIR_MARGIN;
                    let d2 = to.length_squared();
                    if d2 >= reach * reach || d2 < 1e-10 || self.pairs.len() == self.pairs.capacity() {
                        continue;
                    }
                    let closing = (self.vel[o] - self.vel[i]).dot(to) / d2.sqrt();
                    let owed = if closing > rest { closing * self.bounciness[i].min(self.bounciness[o]) } else { 0.0 };
                    self.pairs.push(Pair { a: i as u32, b: o as u32, owed, grip: Grip::default() });
                    if closing > sleep_wake {
                        self.wake(i);
                        self.wake(o);
                    }
                }
            }
        }
    }

    fn solve_bones(&mut self) {
        for b in &self.bones {
            let (i, j) = (b.a as usize, b.b as usize);
            if self.asleep[i] {
                continue;
            }
            let to = self.pos[j] - self.pos[i];
            let d = to.length().max(1e-6);
            let fix = to * ((d - b.rest) / d * 0.5);
            self.pos[i] += fix;
            self.pos[j] -= fix;
        }
    }

    /// `overlap / (wa + wb + 1/(k h^2))`, then Coulomb friction on what the surfaces slid.
    fn solve_pairs(&mut self, h: f32) {
        let give = 1.0 / (self.params.stiffness * h * h);
        for k in 0..self.pairs.len() {
            let (a, b) = (self.pairs[k].a as usize, self.pairs[k].b as usize);
            let to = self.pos[a] - self.pos[b];
            let reach = self.radius[a] + self.radius[b];
            let d2 = to.length_squared();
            if d2 >= reach * reach || d2 < 1e-10 {
                continue;
            }
            self.touched[a] = true;
            self.touched[b] = true;
            let d = d2.sqrt();
            let n = to / d;
            let overlap = reach - d;
            if overlap > WAKE_OVERLAP {
                self.wake(a);
                self.wake(b);
            }
            // A sleeper is a fixed support.
            let wa = if self.asleep[a] { 0.0 } else { self.inv_mass[a] };
            let wb = if self.asleep[b] { 0.0 } else { self.inv_mass[b] };
            if wa + wb == 0.0 {
                continue;
            }
            let push = overlap / (wa + wb + give);
            self.pos[a] += n * (push * wa);
            self.pos[b] -= n * (push * wb);

            let (ra, rb) = (self.radius[a], self.radius[b]);
            let slid_a = self.pos[a] - self.from[a] - self.turn[a].cross(n * ra);
            let slid_b = self.pos[b] - self.from[b] + self.turn[b].cross(n * rb);
            let slid = slid_a - slid_b;
            let slid = slid - n * slid.dot(n);
            let len = slid.length();
            if len > 1e-9 {
                let t = slid / len;
                let wanted = len / (wa * (1.0 + self.spin[a]) + wb * (1.0 + self.spin[b]));
                let pull = self.pairs[k].grip.hold(push, wanted, self.params.friction);
                self.pos[a] -= t * (pull * wa);
                self.pos[b] += t * (pull * wb);
                let axis = n.cross(t) * pull;
                self.turn[a] += axis * (wa * self.spin[a] / ra);
                self.turn[b] += axis * (wb * self.spin[b] / rb);
            }
            self.resist_rolling(a, push * wa);
            self.resist_rolling(b, push * wb);
        }
    }

    /// Ground, solid boxes, walls and the walker.
    fn solve_fixed(&mut self, i: usize, first: bool, h: f32) {
        let r = self.radius[i];
        let p = self.pos[i];
        let height = self.scene.height;
        let ground = height(p.x, p.z);
        // Nothing slopes more than 60 degrees: above this no ground can touch it.
        if p.y - ground < r * 2.0 {
            let slope = Vec2::new(height(p.x + 0.1, p.z) - height(p.x - 0.1, p.z), height(p.x, p.z + 0.1) - height(p.x, p.z - 0.1)) * 5.0;
            let n = Vec3::new(-slope.x, 1.0, -slope.y).normalize();
            let deep = r - (p.y - ground) * n.y;
            if deep > 0.0 {
                self.push_out(i, n, deep, 1.0, first, h);
            }
        }
        for k in 0..self.scene.boxes.len() {
            let (lo, hi) = self.scene.boxes[k];
            let p = self.pos[i];
            let to = p - p.clamp(lo, hi);
            let d2 = to.length_squared();
            if d2 >= r * r {
                continue;
            }
            if d2 > 1e-10 {
                let d = d2.sqrt();
                self.push_out(i, to / d, r - d, 0.55, first, h);
            } else {
                // Center inside: out through the closest face, never down.
                let faces = [(Vec3::Y, hi.y - p.y), (Vec3::X, hi.x - p.x), (Vec3::NEG_X, p.x - lo.x), (Vec3::Z, hi.z - p.z), (Vec3::NEG_Z, p.z - lo.z)];
                let (n, d) = faces.into_iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((Vec3::Y, 0.0));
                self.push_out(i, n, d + r, 0.55, first, h);
            }
        }
        if let Some((feet, wr)) = self.walker {
            if let Some((n, deep)) = walker_push(self.pos[i], r, feet, wr) {
                self.push_out(i, n, deep, 0.0, first, h);
            }
        }
        let limit = self.scene.half - r;
        let p = self.pos[i];
        for (n, out) in [(Vec3::X, -limit - p.x), (Vec3::NEG_X, p.x - limit), (Vec3::Z, -limit - p.z), (Vec3::NEG_Z, p.z - limit)] {
            if out > 0.0 {
                self.push_out(i, n, out, 0.55, first, h);
            }
        }
    }

    /// Moves a body out of a fixed surface and rubs off its sliding. `lively` scales the bounce.
    fn push_out(&mut self, i: usize, n: Vec3, deep: f32, lively: f32, first: bool, h: f32) {
        self.touched[i] = true;
        let w = self.inv_mass[i];
        if first {
            let closing = -self.vel[i].dot(n);
            let owed = closing * self.bounciness[i] * lively;
            if closing > self.params.rest_speed && owed > self.rebound[i].1 {
                self.rebound[i] = (n, owed);
            }
        }
        let push = deep / (w + 1.0 / (self.params.stiffness * h * h));
        self.pos[i] += n * (push * w);
        let r = self.radius[i];
        let slid = self.pos[i] - self.from[i] - self.turn[i].cross(n * r);
        let slid = slid - n * slid.dot(n);
        let len = slid.length();
        if len > 1e-9 {
            let t = slid / len;
            let pull = self.grip[i].hold(push, len / (w * (1.0 + self.spin[i])), self.params.friction);
            self.pos[i] -= t * (pull * w);
            self.turn[i] += n.cross(t) * (pull * w * self.spin[i] / r);
        }
        self.resist_rolling(i, push * w);
    }

    /// `moved`: how far the push took the body.
    fn resist_rolling(&mut self, i: usize, moved: f32) {
        let len = self.turn[i].length();
        if len > 1e-9 {
            let loss = self.params.rolling * moved * self.spin[i] / self.radius[i];
            self.turn[i] *= (1.0 - loss / len).max(0.0);
        }
    }

    fn give_back_bounces(&mut self) {
        for i in 0..self.len() {
            let (n, owed) = self.rebound[i];
            if owed > 0.0 && !self.asleep[i] {
                let v = self.vel[i].dot(n);
                self.vel[i] += n * (owed - v).max(0.0);
            }
        }
        for k in 0..self.pairs.len() {
            let Pair { a, b, owed, .. } = self.pairs[k];
            if owed <= 0.0 {
                continue;
            }
            let (a, b) = (a as usize, b as usize);
            let to = self.pos[a] - self.pos[b];
            // Passed close by without touching.
            if to.length() > self.radius[a] + self.radius[b] + 0.01 {
                continue;
            }
            let n = to.normalize_or(Vec3::Y);
            let missing = owed - (self.vel[a] - self.vel[b]).dot(n);
            if missing > 0.0 {
                let (wa, wb) = (self.inv_mass[a], self.inv_mass[b]);
                let j = missing / (wa + wb);
                self.vel[a] += n * (j * wa);
                self.vel[b] -= n * (j * wb);
            }
        }
    }

    /// A body rests as a whole: something touches it and all of it has been slow for a while.
    fn fall_asleep(&mut self, h: f32) {
        if !self.params.sleep {
            return;
        }
        let limit = self.params.sleep_speed.powi(2);
        for i in 0..self.len() {
            if self.shape[i] == Shape::Part || self.asleep[i] {
                continue;
            }
            let parts = self.parts(i);
            // What floats never rests.
            let floats = parts.clone().any(|j| self.sunk[j] > 0.0 && self.sunk[j] < 1.0);
            let resting = !floats && parts.clone().any(|j| self.touched[j]) && parts.clone().all(|j| self.vel[j].length_squared() < limit);
            self.slow_for[i] = if resting { self.slow_for[i] + h } else { 0.0 };
            if self.slow_for[i] < SLEEP_TIME {
                continue;
            }
            for j in parts {
                self.asleep[j] = true;
                self.vel[j] = Vec3::ZERO;
                self.omega[j] = Vec3::ZERO;
                self.anchor[j] = self.pos[j];
            }
        }
    }

    /// Changes when any position does: equal runs give equal hashes.
    #[cfg(test)]
    fn hash(&self) -> u32 {
        self.pos.iter().flat_map(|p| p.to_array()).fold(2_166_136_261, |h: u32, v| (h ^ v.to_bits()).wrapping_mul(16_777_619))
    }
}

/// How a person (a column 1.8 m tall) pushes a sphere: direction and depth.
fn walker_push(p: Vec3, r: f32, feet: Vec3, wr: f32) -> Option<(Vec3, f32)> {
    let to = p - feet.with_y(p.y.clamp(feet.y + wr, feet.y + 1.8 - wr));
    let d = to.length();
    (d < r + wr).then(|| (to.normalize_or(Vec3::X), r + wr - d))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Every test runs on each backend.
    macro_rules! on_each_backend {
        ($($(#[$note:meta])* $name:ident),* $(,)?) => {
            mod rust {
                $(#[test] $(#[$note])* fn $name() { super::$name(super::Backend::Rust) })*
            }
            #[cfg(feature = "c-kernels")]
            mod c17 {
                $(#[test] $(#[$note])* fn $name() { super::$name(super::Backend::C17) })*
            }
        };
    }

    on_each_backend!(
        pyramids_hold_for_ten_seconds,
        a_sleeper_falls_when_its_support_leaves,
        balls_roll_down_a_slope_and_crates_stay_until_it_is_ice,
        orbits_last_and_a_well_holds_what_is_inside,
        a_big_mess_stays_finite_inside_the_walls_and_repeats,
        floating_bodies_sink_by_their_density,
        stones_sink_at_their_terminal_speed,
        currents_carry_and_whirlpools_catch,
        the_golden_whirlpool_shoots_back_what_it_swallows,
        waves_wake_what_they_reach,
        a_ray_hits_the_nearest_body,
        #[ignore] lab_cost,
        #[ignore] water_lab_cost,
    );

    use super::super::water::GRAVITY;

    fn on(mut s: Solver, b: Backend) -> Solver {
        assert!(s.set_backend(b));
        s
    }

    fn flat(b: Backend) -> Solver {
        on(Solver::new(Scene { height: |_, _| 0.0, half: 60.0, boxes: Vec::new() }, 3000), b)
    }

    fn run(s: &mut Solver, seconds: f32) {
        (0..(seconds / DT) as usize).for_each(|_| s.step(DT));
    }

    fn ball_pyramid(s: &mut Solver) -> usize {
        let mut top = 0;
        for layer in 0..6 {
            let side = 6 - layer;
            for k in 0..side * side {
                let c = |v: usize| v as f32 - (side - 1) as f32 * 0.5;
                top = s.add_ball(Vec3::new(c(k % side), 0.5 + layer as f32 * 0.5f32.sqrt(), c(k / side)), Vec3::ZERO, 0.5, 6.0).unwrap();
            }
        }
        top
    }

    fn crate_pyramid(s: &mut Solver) -> usize {
        let mut top = 0;
        for layer in 0..5 {
            let side = 5 - layer;
            for k in 0..side * side {
                let c = |v: usize| v as f32 - (side - 1) as f32 * 0.5;
                top = s.add_crate(Vec3::new(c(k % side), 0.5 + layer as f32, c(k / side)), Vec3::splat(0.5), Quat::IDENTITY, 25.0).unwrap();
            }
        }
        top
    }

    fn pyramids_hold_for_ten_seconds(b: Backend) {
        for (name, build) in [("balls", ball_pyramid as fn(&mut Solver) -> usize), ("crates", crate_pyramid)] {
            for sleep in [true, false] {
                let mut s = flat(b);
                s.params.sleep = sleep;
                let top = build(&mut s);
                let from = s.pose(top, 1.0).0;
                run(&mut s, 10.0);
                let moved = s.pose(top, 1.0).0.distance(from);
                println!("{b:?}: {name} sleep {sleep}: apex moved {:.2} cm, {:?}", moved * 100.0, s.census());
                // Without impulses that last, balls that can roll creep apart until they fall asleep.
                let limit = match (b, name, sleep) { (Backend::C17, ..) | (_, "crates", _) => 0.01, (_, _, true) => 0.025, _ => continue };
                assert!(moved < limit, "{name} sleep {sleep}: {moved} m");
            }
        }
    }

    fn a_sleeper_falls_when_its_support_leaves(b: Backend) {
        for push in [2.0, 10.0, 30.0] {
            let mut s = flat(b);
            let low = s.add_ball(Vec3::new(0.0, 0.5, 0.0), Vec3::ZERO, 0.5, 6.0).unwrap();
            let high = s.add_ball(Vec3::new(0.0, 1.5, 0.0), Vec3::ZERO, 0.5, 6.0).unwrap();
            run(&mut s, 2.0);
            assert!(s.is_asleep(low) && s.is_asleep(high));
            s.shove(low, Vec3::X * push * 6.0, s.pos[low]);
            run(&mut s, 4.0);
            // On the floor, or still balanced on the other one
            let held = s.pos[high].distance(s.pos[low]) < 1.01;
            assert!(s.pos[high].y < 0.6 || (held && push < 5.0), "push {push}: floats at {}", s.pos[high]);
        }
        // Crates: the one in the middle of a tower goes, the ones above come down.
        let mut s = flat(b);
        let tower: Vec<usize> = (0..4).map(|k| s.add_crate(Vec3::new(0.0, 0.5 + k as f32, 0.0), Vec3::splat(0.5), Quat::IDENTITY, 25.0).unwrap()).collect();
        run(&mut s, 2.0);
        assert_eq!(s.census(), (4, 4));
        s.shove(tower[1], Vec3::X * 25.0 * 14.0, s.pose(tower[1], 1.0).0);
        run(&mut s, 4.0);
        assert!(s.pose(tower[3], 1.0).0.y < 2.9);
    }

    fn balls_roll_down_a_slope_and_crates_stay_until_it_is_ice(b: Backend) {
        let mut s = on(Solver::new(Scene { height: |x, _| -0.25 * x, half: 60.0, boxes: Vec::new() }, 100), b);
        let tilt = Quat::from_rotation_z(-0.25f32.atan());
        let ball = s.add_ball(Vec3::new(0.0, 0.52, 0.0), Vec3::ZERO, 0.5, 6.0).unwrap();
        let load = s.add_crate(Vec3::new(0.0, 0.52, 5.0), Vec3::splat(0.5), tilt, 25.0).unwrap();
        run(&mut s, 2.0);
        // A rolling solid ball: 5/7 g (sin a - 0.08 cos a), that is 4.5 m along x in 2 s
        let (x, from) = (s.pos[ball].x, s.pose(load, 1.0).0);
        assert!((4.0..5.0).contains(&x), "ball at {x}");
        // Without slipping, the turn matches the path.
        assert!((s.omega[ball].length() * 0.5 / s.vel[ball].length() - 1.0).abs() < 0.05);
        assert!(from.x.abs() < 0.1, "crate at {from}");
        s.params.friction = 0.05;
        s.wake_all();
        run(&mut s, 2.0);
        assert!(s.pose(load, 1.0).0.x > 3.0);
    }

    fn orbits_last_and_a_well_holds_what_is_inside(b: Backend) {
        let mut s = flat(b);
        let w = Well { at: Vec3::new(0.0, 20.0, 0.0), strength: 90.0, reach: 12.0 };
        s.wells.push(w);
        let ball = s.add_ball(w.at + Vec3::X * 5.0, Vec3::Z * w.orbit_speed(5.0), 0.3, 2.0).unwrap();
        for _ in 0..60 * 60 {
            s.step(DT);
            let d = s.pos[ball].distance(w.at);
            assert!((4.9..5.1).contains(&d), "radius {d}");
        }
    }

    fn a_big_mess_stays_finite_inside_the_walls_and_repeats(b: Backend) {
        let mess = || {
            let mut s = on(Solver::new(Scene { height: |_, _| 0.0, half: 12.0, boxes: vec![(Vec3::new(3.0, 0.0, 3.0), Vec3::new(5.0, 2.0, 6.0))] }, 1500), b);
            crate_pyramid(&mut s);
            for k in 0..300 {
                let p = Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 0.5;
                s.add_ball(Vec3::new(p.x, 9.0 + k as f32 * 0.05, p.y), Vec3::ZERO, 0.3 + 0.2 * (k % 3) as f32 * 0.5, 4.0);
            }
            for k in 0..420 {
                if k % 120 == 100 {
                    s.blast(Vec3::new(1.0, 0.3, 0.0), 15.0);
                }
                s.step(DT);
            }
            s
        };
        let (a, again) = (mess(), mess());
        assert_eq!(a.hash(), again.hash());
        for (p, r) in a.pos.iter().zip(&a.radius) {
            assert!(p.is_finite() && p.y > r - 0.15 && p.x.abs() < 12.1 && p.z.abs() < 12.1, "{p}");
        }
        for bone in &a.bones {
            let d = a.pos[bone.a as usize].distance(a.pos[bone.b as usize]);
            assert!((d - bone.rest).abs() < 0.15 * bone.rest, "{d} of {}", bone.rest);
        }
    }

    /// Deep water without ground near.
    fn pool(b: Backend) -> Solver {
        let mut s = Solver::new(Scene { height: |_, _| -30.0, half: 60.0, boxes: Vec::new() }, 1200);
        s.params.gravity = GRAVITY;
        s.params.stiffness = 2.0e6;
        s.water = Some(Water::default());
        on(s, b)
    }

    /// Archimedes: a floating body sinks the share of itself that its density is of the water's.
    fn floating_bodies_sink_by_their_density(b: Backend) {
        let mut s = pool(b);
        let bodies: Vec<(usize, f32)> = [240.0, 600.0, 917.0]
            .into_iter()
            .enumerate()
            .flat_map(|(k, d)| {
                let x = k as f32 * 4.0;
                let ball = s.add_ball(Vec3::new(x, 1.0, 0.0), Vec3::ZERO, 0.45, d * ball_volume(0.45)).unwrap();
                let block = s.add_crate(Vec3::new(x, 1.5, 6.0), Vec3::splat(0.5), Quat::from_rotation_x(0.3), d).unwrap();
                [(ball, d), (block, d)]
            })
            .collect();
        run(&mut s, 20.0);
        for (i, d) in bodies {
            assert!((s.density(i) - d).abs() < 1.0);
            println!("density {d}: {:.3} under water", s.submerged(i));
            assert!((s.submerged(i) - d / DENSITY).abs() < 0.01, "{d}: {}", s.submerged(i));
        }
    }

    /// A stone ball sinks at the speed where drag and weight match.
    fn stones_sink_at_their_terminal_speed(b: Backend) {
        let mut s = pool(b);
        let r = 0.3;
        let i = s.add_ball(Vec3::new(0.0, -1.0, 0.0), Vec3::ZERO, r, 2600.0 * ball_volume(r)).unwrap();
        run(&mut s, 3.0);
        let y = s.pos[i].y;
        run(&mut s, 0.5);
        let speed = (y - s.pos[i].y) / 0.5;
        // (2600 - 1000) V g = 0.47 pi r^2 1000 v^2 / 2, less the slow drag
        let ideal = (1.6 * ball_volume(r) * GRAVITY * 2.0 / (0.47 * std::f32::consts::PI * r * r)).sqrt();
        assert!(speed > ideal * 0.8 && speed <= ideal * 1.01, "{speed} m/s, {ideal} without slow drag");
    }

    fn currents_carry_and_whirlpools_catch(b: Backend) {
        let mut s = pool(b);
        let i = s.add_ball(Vec3::ZERO, Vec3::ZERO, 0.4, 600.0 * ball_volume(0.4)).unwrap();
        s.water.as_mut().unwrap().current = Vec2::new(1.5, 0.0);
        run(&mut s, 10.0);
        assert!((12.0..15.1).contains(&s.pos[i].x), "{}", s.pos[i]);

        let mut s = pool(b);
        let water = s.water.as_mut().unwrap();
        (water.sea.whirlpools[0].radius, water.target_depth) = (5.0, 2.5);
        let wood = s.add_ball(Vec3::new(12.0, 0.0, 0.0), Vec3::ZERO, 0.4, 600.0 * ball_volume(0.4)).unwrap();
        run(&mut s, 40.0);
        let p = s.pos[wood];
        assert!(Vec2::new(p.x, p.z).length() < 3.5 && p.y < -1.0, "{p}");
        // The water closes and it comes back up.
        s.water.as_mut().unwrap().target_depth = 0.0;
        run(&mut s, 15.0);
        assert!(s.pos[wood].y > -0.4, "{}", s.pos[wood]);
    }

    fn the_golden_whirlpool_shoots_back_what_it_swallows(b: Backend) {
        let mut s = pool(b);
        let mut water = Water::new(super::super::water::Style::Golden);
        (water.sea.whirlpools[0].radius, water.target_depth) = (5.0, 6.4);
        s.water = Some(water);
        let i = s.add_ball(Vec3::new(9.0, 0.0, 0.0), Vec3::ZERO, 0.4, 600.0 * ball_volume(0.4)).unwrap();
        let (mut lowest, mut highest) = (0.0f32, f32::MIN);
        for _ in 0..60 * 40 {
            s.step(DT);
            lowest = lowest.min(s.pos[i].y);
            if lowest < -4.5 {
                highest = highest.max(s.pos[i].y);
            }
        }
        assert!(lowest < -4.5 && highest > 1.0, "{lowest} {highest}");
    }

    fn waves_wake_what_they_reach(b: Backend) {
        let mut s = pool(b);
        s.scene.height = |_, _| 0.1;
        let i = s.add_ball(Vec3::new(0.0, 0.5, 0.0), Vec3::ZERO, 0.4, 600.0 * ball_volume(0.4)).unwrap();
        run(&mut s, 3.0);
        assert!(s.is_asleep(i));
        s.water.as_mut().unwrap().target_level = 0.4;
        run(&mut s, 4.0);
        assert!(!s.is_asleep(i) && s.pos.iter().all(|p| p.is_finite()));
    }

    fn a_ray_hits_the_nearest_body(b: Backend) {
        let mut s = flat(b);
        s.add_ball(Vec3::new(0.0, 1.0, 10.0), Vec3::ZERO, 0.5, 6.0);
        let load = s.add_crate(Vec3::new(0.0, 1.0, 5.0), Vec3::splat(0.5), Quat::IDENTITY, 25.0).unwrap();
        let (t, i) = s.trace(Vec3::Y, Vec3::Z, 50.0).unwrap();
        assert!(i == load && (t - 4.5).abs() < 1e-3);
        assert!(s.trace(Vec3::Y, Vec3::Z, 4.0).is_none() && s.trace(Vec3::Y, Vec3::X, 50.0).is_none());
    }

    /// Mean and 99th percentile of the cost of a step, in ms.
    fn time(s: &mut Solver, steps: usize) -> (f64, f64) {
        let mut ms: Vec<f64> = (0..steps)
            .map(|_| {
                let t = std::time::Instant::now();
                s.step(DT);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        ms.sort_by(f64::total_cmp);
        (ms.iter().sum::<f64>() / steps as f64, ms[steps * 99 / 100])
    }

    /// Cost: `cargo test --release lab_cost -- --ignored --nocapture --test-threads=1`.
    fn lab_cost(b: Backend) {
        for n in [100, 300, 1000, 2400] {
            let mut s = flat(b);
            for k in 0..n {
                let p = Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 0.7;
                s.add_ball(Vec3::new(p.x, 4.0 + k as f32 * 0.03, p.y), Vec3::ZERO, 0.5, 6.0);
            }
            let fall = time(&mut s, 300);
            run(&mut s, 10.0);
            println!("{b:?}: {n} balls: falling mean {:.3} ms p99 {:.3}, at rest {:.3} ms, {:?}", fall.0, fall.1, time(&mut s, 120).0, s.census());
            s.params.sleep = false;
            let awake = time(&mut s, 120);
            println!("{b:?}: {n} balls: on the ground, all awake: mean {:.3} ms p99 {:.3}", awake.0, awake.1);
        }
        let mut s = flat(b);
        crate_pyramid(&mut s);
        s.params.sleep = false;
        let awake = time(&mut s, 300);
        println!("{b:?}: 55 crates awake: mean {:.3} ms p99 {:.3}", awake.0, awake.1);
    }

    /// Cost of `stormy_basin`. Same command as `lab_cost`, with its own name.
    fn water_lab_cost(b: Backend) {
        use super::super::water::Style;
        for style in Style::ALL {
            let mut s = stormy_basin(b, style);
            run(&mut s, 3.0);
            let cost = time(&mut s, 300);
            println!("{b:?}: {style:?}: 500 floating bodies ({} spheres): mean {:.3} ms p99 {:.3}, {:?}", s.len(), cost.0, cost.1, s.census());
        }
    }

    /// 400 balls and 100 blocks of cork, wood and ice in the basin of WATER LAB, with a storm and
    /// the whirlpool open.
    fn stormy_basin(b: Backend, style: super::super::water::Style) -> Solver {
        let mut s = pool(b);
        s.scene.height = crate::game::models::water_lab::height;
        s.scene.half = 43.0;
        let mut water = Water::new(style);
        water.target_level = 0.42;
        (water.sea.whirlpools[0].at, water.sea.whirlpools[0].radius) = (Vec2::new(16.0, -14.0), 4.5);
        water.target_depth = 4.5;
        s.water = Some(water);
        for k in 0..500 {
            let p = Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 1.2 - Vec2::Y * 12.0;
            let density = [240.0, 600.0, 917.0][k % 3];
            if k % 5 == 0 {
                s.add_crate(Vec3::new(p.x, 1.0, p.y), Vec3::splat(0.5), Quat::from_rotation_y(k as f32), density).unwrap();
            } else {
                s.add_ball(Vec3::new(p.x, 1.0, p.y), Vec3::ZERO, 0.45, density * ball_volume(0.45)).unwrap();
            }
        }
        s
    }

    /// Balls in layers over a square, enough to press on each other.
    #[cfg(feature = "c-kernels")]
    fn heap(b: Backend, n: usize, side: usize) -> Solver {
        let mut s = flat(b);
        for k in 0..n {
            let (layer, k) = (k / (side * side), k % (side * side));
            let c = |v: usize| (v as f32 - side as f32 * 0.5) * 1.02 + (layer % 2) as f32 * 0.4;
            s.add_ball(Vec3::new(c(k % side), 0.5 + layer as f32 * 0.98, c(k / side)), Vec3::ZERO, 0.5, 6.0).unwrap();
        }
        s.params.sleep = false;
        s
    }

    /// Both backends in turns, a step each, so that the clock of the processor is the same for the
    /// two: `cargo test --release side_by_side -- --ignored --nocapture`.
    #[cfg(feature = "c-kernels")]
    #[test]
    #[ignore]
    fn side_by_side() {
        type Build = fn(Backend) -> Solver;
        use super::super::water::Style;
        let scenes: [(&str, Build); 8] = [
            ("1000 balls falling", |b| {
                let mut s = flat(b);
                for k in 0..1000 {
                    let p = Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 0.7;
                    s.add_ball(Vec3::new(p.x, 4.0 + k as f32 * 0.03, p.y), Vec3::ZERO, 0.5, 6.0);
                }
                s
            }),
            ("1000 balls in a heap", |b| heap(b, 1000, 14)),
            ("2400 balls in a heap", |b| heap(b, 2400, 20)),
            ("55 crates awake", |b| {
                let mut s = flat(b);
                crate_pyramid(&mut s);
                s.params.sleep = false;
                s
            }),
            ("300 crates awake", |b| {
                let mut s = flat(b);
                s.params.sleep = false;
                for k in 0..300 {
                    s.add_crate(Vec3::new((k % 10) as f32 * 1.05, 0.5 + (k / 60) as f32, (k / 10 % 6) as f32 * 1.05), Vec3::splat(0.5), Quat::IDENTITY, 25.0).unwrap();
                }
                s
            }),
            ("water, standard", |b| stormy_basin(b, Style::Standard)),
            ("water, golden", |b| stormy_basin(b, Style::Golden)),
            ("water, sapito", |b| stormy_basin(b, Style::Sapito)),
        ];
        for (name, build) in scenes {
            let mut both = [build(Backend::Rust), build(Backend::C17)];
            let mut ms = [Vec::new(), Vec::new()];
            for _ in 0..240 {
                for (s, ms) in both.iter_mut().zip(&mut ms) {
                    let t = std::time::Instant::now();
                    s.step(DT);
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                }
            }
            ms.iter_mut().for_each(|m| m.sort_by(f64::total_cmp));
            let at = |k: usize, share: usize| ms[k][240 * share / 100];
            println!("{name}: Rust {:.3} ms (p99 {:.3}), C17 {:.3} ms (p99 {:.3}): {:.2} times faster", at(0, 50), at(0, 99), at(1, 50), at(1, 99), at(0, 50) / at(1, 50));
        }
    }

    /// Far beyond what the labs hold: thousands of bodies, clouds that crash into each other and
    /// blasts twice a second. In turns, like `side_by_side`, and with the blasts in the cost.
    #[cfg(feature = "c-kernels")]
    #[test]
    #[ignore]
    fn stress_side_by_side() {
        const STEPS: usize = 180;
        fn wide(b: Backend) -> Solver {
            let mut s = on(Solver::new(Scene { height: |_, _| 0.0, half: 60.0, boxes: Vec::new() }, 10_000), b);
            s.params.sleep = false;
            s
        }
        fn balls(b: Backend, n: usize, side: usize) -> Solver {
            let mut s = wide(b);
            for k in 0..n {
                let (layer, k) = (k / (side * side), k % (side * side));
                let c = |v: usize| (v as f32 - side as f32 * 0.5) * 1.02 + (layer % 2) as f32 * 0.4;
                s.add_ball(Vec3::new(c(k % side), 0.5 + layer as f32 * 0.98, c(k / side)), Vec3::ZERO, 0.5, 6.0).unwrap();
            }
            s
        }
        fn crates(b: Backend, n: usize, side: usize) -> Solver {
            let mut s = wide(b);
            for k in 0..n {
                let c = |v: usize| (v as f32 - side as f32 * 0.5) * 1.05;
                let at = Vec3::new(c(k % side), 0.5 + (k / (side * side)) as f32, c(k / side % side));
                s.add_crate(at, Vec3::splat(0.5), Quat::IDENTITY, 25.0).unwrap();
            }
            s
        }
        type Build = fn(Backend) -> Solver;
        let scenes: [(&str, bool, Build); 6] = [
            ("5000 balls in a heap", false, |b| balls(b, 5000, 28)),
            ("10000 balls in a heap", false, |b| balls(b, 10_000, 40)),
            ("4000 balls, two clouds that crash", false, |b| {
                let mut s = wide(b);
                for k in 0..4000 {
                    let (way, k) = (if k < 2000 { 1.0 } else { -1.0 }, k % 2000);
                    let at = Vec3::new(-way * (4.0 + (k / 200) as f32 * 1.1), 0.6 + (k / 20 % 10) as f32 * 1.1, (k % 20) as f32 * 1.1 - 11.0);
                    s.add_ball(at, Vec3::X * way * 15.0, 0.5, 6.0).unwrap();
                }
                s
            }),
            ("1000 crates stacked", false, |b| crates(b, 1000, 16)),
            ("2000 balls, blasts", true, |b| balls(b, 2000, 24)),
            ("300 crates, blasts", true, |b| crates(b, 300, 10)),
        ];
        for (name, blasts, build) in scenes {
            let mut both = [build(Backend::Rust), build(Backend::C17)];
            let mut ms = [Vec::new(), Vec::new()];
            for step in 0..STEPS {
                for (s, ms) in both.iter_mut().zip(&mut ms) {
                    let t = std::time::Instant::now();
                    if blasts && step % 30 == 10 {
                        s.blast(Vec3::new((step % 7) as f32 - 3.0, 0.3, (step % 5) as f32 - 2.0), 8.0);
                    }
                    s.step(DT);
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                }
            }
            for s in &both {
                assert!(s.pos.iter().all(|p| p.is_finite() && p.y > -0.5 && p.x.abs() < 61.0 && p.z.abs() < 61.0), "{name}: {:?}", s.backend());
            }
            ms.iter_mut().for_each(|m| m.sort_by(f64::total_cmp));
            let at = |k: usize, share: usize| ms[k][STEPS * share / 100];
            println!("{name}: Rust {:.2} ms (p99 {:.2}), C17 {:.2} ms (p99 {:.2}): {:.2} times faster", at(0, 50), at(0, 99), at(1, 50), at(1, 99), at(0, 50) / at(1, 50));
        }
    }
}
