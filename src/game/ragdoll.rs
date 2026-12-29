//! Ragdolls: bodies that fall, tumble down stairs and fly with a blast. Thirteen points joined by distances, moved in
//! small steps over the ground and the boxes of the map. They do not touch each other. The one that settles freezes in
//! its pose and costs nothing until something wakes it up.
//!
//! Each one that moves carries a small piece of the ground and the boxes around it, asked to a `Land` when it gets to
//! another place: it is the same on a map of 100 m as on one of 9 km.
//!
//! `csrc/phys/phys_ragdoll.h` does the same, eight at a time: whoever changes a rule here changes it there.

use glam::{Mat3, Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;

use super::lab::solver::Backend;
use super::soldier::PIECES;

pub mod form;

pub use form::Form;

pub const LIMBS: usize = 13;
pub const LINKS: usize = 34;
/// Per second, in every point.
const AIR_DRAG: f32 = 0.35;
const SUBSTEPS: u32 = 8;
const MAX_SPEED: f32 = 30.0;
/// Slower than this for `SETTLED` seconds, a body freezes. After `LONGEST` it freezes as it is.
const SLEEP_SPEED: f32 = 0.35;
const SETTLED: f32 = 0.4;
const LONGEST: f32 = 10.0;
/// Whoever gets inside a box with less than this over them comes out by the top, or would go from step to step.
const STEP_UP: f32 = 0.3;
/// Points on a side of the ground that each one carries, how many go in a meter, and the boxes that it can touch in a
/// step. The same numbers are in `wiel_kernels.h`.
const PATCH: usize = 13;
const PER_METER: f32 = 2.0;
const NEAR: usize = 8;
/// Boxes around it that it remembers, to choose from them in each step.
const AROUND: usize = 40;
/// Its ground is asked again when it has gone this far from the middle, or up or down this much.
const STRAY: f32 = 1.4;
const CLIMB: f32 = 0.5;
/// Whoever stands slower than this, in m/s, is propped against something, and how hard their knees give way, in m/s2.
const PROPPED: f32 = 1.2;
const GIVE_WAY: f32 = 40.0;
/// What a body that wakes up under the ground comes up, at most.
const DEEPEST: f32 = 0.5;
/// Whoever makes room for another has moved for this long and has the trunk this close to the ground, so that nobody
/// freezes on their feet nor in the air.
const DOWN_AFTER: f32 = 0.6;
const DOWN: f32 = 0.65;
/// From the middle of a body to the end of its limbs.
const REACH: f32 = 1.3;
/// A box that nobody touches.
const NOWHERE: Vec3 = Vec3::splat(1e5);

/// What the bodies fall on.
pub trait Land {
    /// The highest ground or floor that holds, at `x` and `z`, somebody whose lowest point is at `feet`.
    fn height(&self, x: f32, z: f32, feet: f32) -> f32;
    /// Gives to `f` the solid boxes that touch the one from `lo` to `hi`. It may give more.
    fn boxes(&self, lo: Vec3, hi: Vec3, f: &mut dyn FnMut(Vec3, Vec3));
    /// Nobody goes farther than this from the middle of the map, along x or z.
    fn half(&self) -> f32;
}

/// Points, the right one first.
const HEAD: usize = 0;
const R_ARM: usize = 1;
const L_ARM: usize = 2;
const R_HIP: usize = 3;
const L_HIP: usize = 4;
const R_ELBOW: usize = 5;
const L_ELBOW: usize = 6;
const R_HAND: usize = 7;
const L_HAND: usize = 8;
const R_KNEE: usize = 9;
const L_KNEE: usize = 10;
const R_FOOT: usize = 11;
const L_FOOT: usize = 12;
/// The first ones keep their length. The others only a least distance: `LEAST`.
const RIGID: usize = 16;
const LINK: [[usize; 2]; LINKS] = [
    [1, 2], [3, 4], [1, 3], [2, 4], [1, 4], [2, 3], [0, 1], [0, 2],
    [1, 5], [2, 6], [5, 7], [6, 8], [3, 9], [4, 10], [9, 11], [10, 12],
    [0, 3], [0, 4], [1, 7], [2, 8], [3, 11], [4, 12], [9, 10], [11, 12],
    [0, 5], [0, 6], [2, 5], [1, 6], [1, 9], [2, 10], [4, 9], [3, 10], [3, 5], [4, 6],
];
const LEAST: [f32; LINKS - RIGID] = [0.56, 0.56, 0.20, 0.20, 0.30, 0.30, 0.14, 0.13, 0.17, 0.17, 0.27, 0.27, 0.28, 0.28, 0.30, 0.30, 0.14, 0.14];
const RADIUS: [f32; LIMBS] = [0.11, 0.12, 0.12, 0.12, 0.12, 0.05, 0.05, 0.05, 0.05, 0.065, 0.065, 0.06, 0.06];
/// One over the kilograms of each point.
const WEIGHT: [f32; LIMBS] = [1.0 / 6.0, 1.0 / 14.0, 1.0 / 14.0, 1.0 / 13.0, 1.0 / 13.0, 1.0 / 2.5, 1.0 / 2.5, 1.0 / 1.5, 1.0 / 1.5, 1.0 / 4.5, 1.0 / 4.5, 1.0 / 2.0, 1.0 / 2.0];
const KNEE: [[usize; 3]; 2] = [[R_HIP, R_KNEE, R_FOOT], [L_HIP, L_KNEE, L_FOOT]];
/// How far behind the first point the second one can go, seen from the trunk: thighs and head.
const AHEAD: [(usize, usize, f32); 4] = [(R_HIP, R_KNEE, -0.20), (L_HIP, L_KNEE, -0.20), (R_ARM, HEAD, -0.10), (L_ARM, HEAD, -0.10)];
/// What a bullet can meet: both ends and how thick it is.
const FLESH: [(usize, usize, f32); 11] = [
    (HEAD, HEAD, 0.14), (R_ARM, L_HIP, 0.16), (L_ARM, R_HIP, 0.16), (R_ARM, R_ELBOW, 0.07), (L_ARM, L_ELBOW, 0.07), (R_ELBOW, R_HAND, 0.06),
    (L_ELBOW, L_HAND, 0.06), (R_HIP, R_KNEE, 0.09), (L_HIP, L_KNEE, 0.09), (R_KNEE, R_FOOT, 0.08), (L_KNEE, L_FOOT, 0.08),
];

/// Eight bodies, a number of each one together. The same struct is in `wiel_kernels.h`.
#[repr(C)]
#[derive(Clone)]
pub struct Batch {
    pos: [[[f32; 8]; 3]; LIMBS],
    vel: [[[f32; 8]; 3]; LIMBS],
    least: [[f32; 8]; LINKS],
    most: [[f32; 8]; LINKS],
    awake: [f32; 8],
    speed: [f32; 8],
    size: [f32; 8],
    corner: [[f32; 8]; 2],
    ground: [[f32; 8]; PATCH * PATCH],
    lo: [[[f32; 8]; 3]; NEAR],
    hi: [[[f32; 8]; 3]; NEAR],
    boxes: u32,
}

impl Batch {
    const EMPTY: Self = Self {
        pos: [[[0.0; 8]; 3]; LIMBS],
        vel: [[[0.0; 8]; 3]; LIMBS],
        least: [[0.0; 8]; LINKS],
        most: [[f32::MAX; 8]; LINKS],
        awake: [0.0; 8],
        speed: [0.0; 8],
        size: [1.0; 8],
        corner: [[0.0; 8]; 2],
        ground: [[0.0; 8]; PATCH * PATCH],
        lo: [[[NOWHERE.x; 8]; 3]; NEAR],
        hi: [[[NOWHERE.x; 8]; 3]; NEAR],
        boxes: 0,
    };

    /// The number of boxes is one that C can walk.
    #[cfg(feature = "c-kernels")]
    pub fn fits(&self) -> bool {
        self.boxes as usize <= NEAR
    }

    /// Height of the ground of `k` and its slopes along x and z.
    fn ground_at(&self, k: usize, x: f32, z: f32) -> (f32, f32, f32) {
        let cell = |v: f32| {
            let v = (v * PER_METER).clamp(0.0, (PATCH - 1) as f32);
            let i = (v as usize).min(PATCH - 2);
            (i, v - i as f32)
        };
        let ((i, s), (j, t)) = (cell(x - self.corner[0][k]), cell(z - self.corner[1][k]));
        let at = |i: usize, j: usize| self.ground[j * PATCH + i][k];
        let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
        let both = a - b + d - c;
        (a + (b - a) * s + (c - a) * t + both * s * t, (b - a + both * t) * PER_METER, (c - a + both * s) * PER_METER)
    }

    fn box_of(&self, n: usize, k: usize) -> (Vec3, Vec3) {
        let at = |b: &[[f32; 8]; 3]| Vec3::new(b[0][k], b[1][k], b[2][k]);
        (at(&self.lo[n]), at(&self.hi[n]))
    }

    fn set_box(&mut self, n: usize, k: usize, (lo, hi): (Vec3, Vec3)) {
        for a in 0..3 {
            (self.lo[n][a][k], self.hi[n][a][k]) = (lo[a], hi[a]);
        }
    }
}

fn take(of: &[[[f32; 8]; 3]; LIMBS], k: usize) -> [Vec3; LIMBS] {
    std::array::from_fn(|i| Vec3::new(of[i][0][k], of[i][1][k], of[i][2][k]))
}

fn put(of: &mut [[[f32; 8]; 3]; LIMBS], k: usize, v: &[Vec3; LIMBS]) {
    for (to, v) in of.iter_mut().zip(v) {
        (to[0][k], to[1][k], to[2][k]) = (v.x, v.y, v.z);
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Motion {
    dt: f32,
    substeps: u32,
    gravity: f32,
    friction: f32,
    air_drag: f32,
    half: f32,
    max_speed: f32,
}

/// Out along `n` by `deep`, and held by friction.
fn push_out(at: Vec3, from: Vec3, n: Vec3, deep: f32, friction: f32) -> Vec3 {
    if deep <= 0.0 {
        return at;
    }
    let slid = at - from;
    let slid = slid - n * slid.dot(n);
    at + n * deep - slid * (friction * deep / slid.length().max(1e-9)).min(1.0)
}

fn meet_box(at: Vec3, from: &mut Vec3, r: f32, (lo, hi): (Vec3, Vec3), friction: f32) -> Vec3 {
    let to = at - at.clamp(lo, hi);
    let d = to.length();
    if d > 1e-6 {
        return push_out(at, *from, to / d, r - d, friction);
    }
    // Inside: over the step if there is little left, or by the nearest side. It comes out without any speed for it.
    let (a, b) = (at - lo, hi - at);
    let (dx, dz) = (a.x.min(b.x), a.z.min(b.z));
    let over = b.y < STEP_UP;
    let n = if !over && dx < b.y && dx < dz {
        Vec3::X * if a.x < b.x { -1.0 } else { 1.0 }
    } else if !over && dz < b.y {
        Vec3::Z * if a.z < b.z { -1.0 } else { 1.0 }
    } else {
        Vec3::Y
    };
    let out = n * (if over { b.y } else { dx.min(dz).min(b.y) } + r);
    *from += out;
    at + out
}

/// Where the points of a body can get to in `dt`.
fn swept(pos: &[Vec3; LIMBS], vel: &[Vec3; LIMBS], size: f32, dt: f32) -> (Vec3, Vec3) {
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for i in 0..LIMBS {
        let room = Vec3::splat(RADIUS[i] * size + 0.15);
        let ahead = pos[i] + vel[i] * dt;
        (lo, hi) = (lo.min(pos[i].min(ahead) - room), hi.max(pos[i].max(ahead) + room));
    }
    (lo, hi)
}

/// One step of the body `k` of a batch.
fn step_one(m: &Motion, batch: &mut Batch, k: usize) {
    let (mut pos, mut vel) = (take(&batch.pos, k), take(&batch.vel, k));
    let size = batch.size[k];
    let h = m.dt / m.substeps as f32;
    let drag = (1.0 - m.air_drag * h).max(0.0);
    for _ in 0..m.substeps {
        let mut from = pos;
        for (p, v) in pos.iter_mut().zip(&mut vel) {
            v.y -= m.gravity * h;
            *v *= drag;
            *p += *v * h;
        }
        for (l, &[a, b]) in LINK.iter().enumerate() {
            let to = pos[b] - pos[a];
            let d = to.length().max(1e-6);
            let off = d - d.max(batch.least[l][k]).min(batch.most[l][k]);
            let push = to * (off / (d * (WEIGHT[a] + WEIGHT[b])));
            pos[a] += push * WEIGHT[a];
            pos[b] -= push * WEIGHT[b];
        }
        // Knees: the shin only folds back, around the line between both hips and both shoulders.
        let side = pos[L_ARM] - pos[R_ARM] + pos[L_HIP] - pos[R_HIP];
        let side = side / side.length().max(1e-6);
        for [a, b, c] in KNEE {
            let (thigh, shin) = (pos[b] - pos[a], pos[c] - pos[b]);
            let (gc, ga) = (side.cross(thigh), side.cross(shin));
            let gb = -ga - gc;
            let w = ga.length_squared() * WEIGHT[a] + gb.length_squared() * WEIGHT[b] + gc.length_squared() * WEIGHT[c];
            let push = (-shin.dot(gc)).max(0.0) / w.max(1e-6);
            pos[a] += ga * (push * WEIGHT[a]);
            pos[b] += gb * (push * WEIGHT[b]);
            pos[c] += gc * (push * WEIGHT[c]);
        }
        let front = side.cross(pos[R_ARM] + pos[L_ARM] - pos[R_HIP] - pos[L_HIP]);
        let front = front / front.length().max(1e-6);
        for (a, b, least) in AHEAD {
            let push = (least - (pos[b] - pos[a]).dot(front)).max(0.0) / (WEIGHT[a] + WEIGHT[b]);
            pos[a] -= front * (push * WEIGHT[a]);
            pos[b] += front * (push * WEIGHT[b]);
        }
        for i in 0..LIMBS {
            let radius = RADIUS[i] * size;
            let (height, sx, sz) = batch.ground_at(k, pos[i].x, pos[i].z);
            let up = Vec3::new(-sx, 1.0, -sz).normalize();
            let mut p = push_out(pos[i], from[i], up, radius - (pos[i].y - height) * up.y, m.friction);
            for n in 0..batch.boxes as usize {
                p = meet_box(p, &mut from[i], radius, batch.box_of(n, k), m.friction);
            }
            let wall = m.half - radius;
            (p.x, p.z) = (p.x.clamp(-wall, wall), p.z.clamp(-wall, wall));
            pos[i] = p;
            let v = (p - from[i]) / h;
            vel[i] = v * (m.max_speed / v.length().max(1e-6)).min(1.0);
        }
    }
    put(&mut batch.pos, k, &pos);
    put(&mut batch.vel, k, &vel);
    batch.speed[k] = vel.iter().map(|v| v.length_squared()).fold(0.0, f32::max).sqrt();
}

/// How each piece of a skeleton moved, from its joints when it began to fall and now.
fn moved(was: &[Vec3; LIMBS], now: &[Vec3; LIMBS]) -> [Mat4; PIECES] {
    let trunk = |p: &[Vec3; LIMBS]| {
        let up = (p[R_ARM] + p[L_ARM] - p[R_HIP] - p[L_HIP]).normalize_or(Vec3::Y);
        let side = p[L_ARM] - p[R_ARM] + p[L_HIP] - p[R_HIP];
        let x = (side - up * side.dot(up)).normalize_or(up.any_orthonormal_vector());
        (Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up))), (p[R_ARM] + p[L_ARM]) * 0.5, (p[R_ARM] + p[L_ARM] + p[R_HIP] + p[L_HIP]) * 0.25)
    };
    let ((was_turn, was_neck, was_mid), (turn, neck, mid)) = (trunk(was), trunk(now));
    let whole = turn * was_turn.inverse();
    let about = |q: Quat, from: Vec3, to: Vec3| Mat4::from_rotation_translation(q, to - q * from);
    // The least turn that takes each bone to its place, after that of what it hangs from.
    let bend = |parent: Quat, was: Vec3, now: Vec3| (Quat::from_rotation_arc((parent * was).normalize_or(Vec3::Y), now.normalize_or(Vec3::Y)) * parent).normalize();
    let head = bend(whole, was[HEAD] - was_neck, now[HEAD] - neck);
    let limb = |a: usize, b: usize, c: usize| {
        let upper = bend(whole, was[b] - was[a], now[b] - now[a]);
        let lower = bend(upper, was[c] - was[b], now[c] - now[b]);
        [about(upper, was[a], now[a]), about(lower, was[b], now[b])]
    };
    let ([ru, rf], [lu, lf]) = (limb(R_ARM, R_ELBOW, R_HAND), limb(L_ARM, L_ELBOW, L_HAND));
    let ([rt, rs], [lt, ls]) = (limb(R_HIP, R_KNEE, R_FOOT), limb(L_HIP, L_KNEE, L_FOOT));
    let body = about(whole, was_mid, mid);
    [body, about(head, was_neck, neck), body, ru, rf, lu, lf, rt, rs, lt, ls]
}

/// Middle point of a ray and a segment at their closest: along the ray, along the segment and the distance.
fn closest(origin: Vec3, dir: Vec3, a: Vec3, b: Vec3) -> (f32, f32) {
    let (along, to) = (b - a, a - origin);
    let (e, f, g) = (along.length_squared(), along.dot(dir), to.dot(dir));
    let below = e - f * f;
    let s = if below > 1e-6 { ((f * g - along.dot(to)) / below).clamp(0.0, 1.0) } else { 0.0 };
    let t = (g + s * f).max(0.0);
    (t, (a + along * s).distance(origin + dir * t))
}

/// Middle of the trunk.
fn middle(p: &[Vec3; LIMBS]) -> Vec3 {
    (p[R_ARM] + p[L_ARM] + p[R_HIP] + p[L_HIP]) * 0.25
}

/// Whoever stays upright against a wall, on straight legs, would never fall: their knees give way. `true` if so.
fn buckle(batch: &mut Batch, k: usize, size: f32, dt: f32) -> bool {
    let pos = take(&batch.pos, k);
    let (chest, hips) = ((pos[R_ARM] + pos[L_ARM]) * 0.5, (pos[R_HIP] + pos[L_HIP]) * 0.5);
    let feet = pos[R_FOOT].y.min(pos[L_FOOT].y);
    // Bent over an edge the trunk is not upright, and in the air they are faster.
    if batch.speed[k] > PROPPED || hips.y - feet < 0.55 * size || chest.y - hips.y < 0.25 * size {
        return false;
    }
    let front = (pos[L_ARM] - pos[R_ARM] + pos[L_HIP] - pos[R_HIP]).cross(chest - hips).normalize_or_zero();
    let mut vel = take(&batch.vel, k);
    for knee in [R_KNEE, L_KNEE] {
        vel[knee] += front * GIVE_WAY * dt;
    }
    for hip in [R_HIP, L_HIP] {
        vel[hip] -= front * GIVE_WAY * dt * WEIGHT[hip] / WEIGHT[R_KNEE];
    }
    put(&mut batch.vel, k, &vel);
    true
}

struct Body {
    /// Bones when it was put here, and its points then.
    first: Form,
    joints: [Vec3; LIMBS],
    /// Bones and points while it is still.
    frozen: Form,
    still: [Vec3; LIMBS],
    /// Its place in the batches while it moves.
    lane: Option<usize>,
    age: f32,
    slow_for: f32,
    /// Times the size of a person.
    size: f32,
    /// Somebody has said that it is still needed.
    kept: bool,
    /// Something near it changed: it wakes up as soon as there is a place.
    stirred: bool,
    /// It is getting up, or was when something threw it: `first` is how it lay.
    risen: bool,
    /// It belongs to somebody alive, who said so in the last frame, and in this one.
    alive: bool,
    said: bool,
    /// How much of a push it takes, over that of a person.
    light: f32,
    turn: u32,
    /// Where its ground was asked, and the boxes around.
    asked: Vec3,
    around: [(Vec3, Vec3); AROUND],
    known: usize,
}

/// A body of the pool, that nobody else gets when it leaves.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Id {
    pub(super) slot: u32,
    turn: u32,
}

pub struct Ragdolls {
    pub gravity: f32,
    pub friction: f32,
    /// That move at the same time. Past it, the one on the ground that has moved the longest freezes.
    pub most: usize,
    capacity: usize,
    batches: Vec<Batch>,
    /// Who moves in each place of the batches.
    lanes: Vec<Option<usize>>,
    /// Empty where somebody left.
    bodies: Vec<Option<Body>>,
    turn: u32,
    /// Length of the last step, to draw between two.
    dt: f32,
    backend: Backend,
    #[cfg(feature = "c-kernels")]
    isa: super::kernels::Isa,
}

impl Ragdolls {
    /// `most` of `capacity` can move at once.
    pub fn new(capacity: usize, most: usize) -> Self {
        let batches = most.div_ceil(8);
        Self {
            gravity: 9.8,
            friction: 0.5,
            most,
            capacity,
            batches: vec![Batch::EMPTY; batches],
            lanes: vec![None; batches * 8],
            bodies: Vec::with_capacity(capacity),
            turn: 0,
            dt: 0.0,
            backend: Backend::Rust,
            #[cfg(feature = "c-kernels")]
            isa: super::kernels::best_isa(),
        }
    }

    /// Changes who steps them. False if this build has no C17.
    pub fn set_backend(&mut self, backend: Backend) -> bool {
        let there = cfg!(feature = "c-kernels") || backend == Backend::Rust;
        if there {
            self.backend = backend;
        }
        there
    }

    pub fn clear(&mut self) {
        self.bodies.clear();
        self.lanes.fill(None);
        self.batches.iter_mut().for_each(|b| b.awake = [0.0; 8]);
    }

    fn all(&self) -> impl Iterator<Item = (usize, &Body)> + '_ {
        self.bodies.iter().enumerate().filter_map(|(i, b)| Some((i, b.as_ref()?)))
    }

    /// Whoever is in a slot that is not empty.
    fn body(&self, i: usize) -> &Body {
        self.bodies[i].as_ref().expect("somebody in the slot")
    }

    fn body_mut(&mut self, i: usize) -> &mut Body {
        self.bodies[i].as_mut().expect("somebody in the slot")
    }

    pub fn len(&self) -> usize {
        self.all().count()
    }

    pub fn moving(&self) -> usize {
        self.lanes.iter().flatten().count()
    }

    /// Those that nothing has touched yet.
    pub fn standing(&self) -> usize {
        self.all().filter(|(_, b)| b.lane.is_none() && b.age == 0.0).count()
    }

    /// How many slots there are, with somebody or empty.
    pub fn slots(&self) -> usize {
        self.bodies.len()
    }

    /// Middle of the trunk of whoever is in slot `i`.
    pub fn middle_of(&self, i: usize) -> Option<Vec3> {
        self.bodies[i].as_ref().map(|_| middle(&self.points(i)))
    }

    /// The slot of a body, if it is still here.
    pub fn slot(&self, id: Id) -> Option<usize> {
        let i = id.slot as usize;
        self.bodies.get(i)?.as_ref().filter(|b| b.turn == id.turn).map(|_| i)
    }

    /// Somebody with the bones of `form`, who falls with `push` as speed or stays as they are until something wakes
    /// them up. `None` if nobody else fits. Whoever falls takes the place of the one that has moved the longest.
    pub fn add(&mut self, form: Form, push: Option<Vec3>) -> Option<Id> {
        let i = match self.bodies.iter().position(Option::is_none) {
            Some(i) => i,
            None if self.bodies.len() < self.capacity => {
                self.bodies.push(None);
                self.bodies.len() - 1
            }
            None => return None,
        };
        let joints = form.joints();
        self.turn = self.turn.wrapping_add(1);
        let (size, light) = (form.size(), (80.0 / form.weight()).powf(0.6).clamp(0.2, 1.4));
        let around = [(NOWHERE, NOWHERE); AROUND];
        self.bodies[i] = Some(Body { frozen: form.clone(), first: form, joints, still: joints, lane: None, age: 0.0, slow_for: 0.0, size, kept: true, stirred: false, risen: false, alive: false, said: false, light, turn: self.turn, asked: NOWHERE, around, known: 0 });
        if let Some(v) = push {
            self.wake(i, true);
            self.set_speed(i, |_, _| v);
        }
        Some(Id { slot: i as u32, turn: self.turn })
    }

    pub fn remove(&mut self, i: usize) {
        if let Some(l) = self.bodies[i].take().and_then(|b| b.lane) {
            self.lanes[l] = None;
            self.batches[l / 8].awake[l % 8] = 0.0;
        }
    }

    /// Whoever needs a body says so before each `sweep`, which takes away the others.
    pub fn keep(&mut self, i: usize) {
        self.body_mut(i).kept = true;
    }

    pub fn sweep(&mut self) {
        for i in 0..self.bodies.len() {
            if self.bodies[i].as_mut().is_some_and(|b| !std::mem::take(&mut b.kept)) {
                self.remove(i);
            } else if let Some(b) = &mut self.bodies[i] {
                b.alive = std::mem::take(&mut b.said);
            }
        }
    }

    /// Those that move and belong to somebody alive.
    pub fn living(&self) -> usize {
        self.lanes.iter().flatten().filter(|i| self.body(**i).alive).count()
    }

    /// Somebody alive falls with `push` as speed, the feet first: before the dead, whose place it can take, but only if
    /// nobody has to freeze in the air for it. Some places are always left for the dead.
    pub fn throw(&mut self, form: Form, push: Vec3) -> Option<Id> {
        if self.living() * 4 >= self.most.min(self.lanes.len()) * 3 || !self.has_room() {
            return None;
        }
        let id = self.add(form, Some(push))?;
        self.keep_alive(id.slot as usize);
        self.body_mut(id.slot as usize).alive = true;
        let mid = self.place(id.slot as usize).0;
        self.set_speed(id.slot as usize, |p, v| v * (1.0 - 0.3 * (p.y - mid.y)).clamp(0.6, 1.4));
        Some(id)
    }

    /// Like `keep`, by somebody who is alive.
    pub fn keep_alive(&mut self, i: usize) {
        let b = self.body_mut(i);
        (b.kept, b.said) = (true, true);
    }

    /// Its owner died: if it was getting up, it falls.
    pub fn drop_again(&mut self, i: usize) {
        let b = self.body_mut(i);
        b.said = false;
        if b.risen {
            self.wake(i, true);
        }
    }

    /// Whoever lies in `i` gets up: `k` of the way from how it lay to `to`.
    pub fn raise(&mut self, i: usize, to: &Form, k: f32) {
        self.freeze(i);
        let b = self.body_mut(i);
        if !std::mem::replace(&mut b.risen, true) {
            (b.first, b.joints) = (b.frozen.clone(), b.still);
        }
        b.frozen = b.first.toward(to, k);
        b.still = b.frozen.joints();
    }

    /// What held the bodies between `lo` and `hi` is gone, or something else is there: those that lie wake up and those
    /// that move look at the ground again. If they do not all fit at once, the others follow when there is room.
    pub fn disturb(&mut self, lo: Vec3, hi: Vec3) {
        for i in 0..self.bodies.len() {
            let Some(b) = &self.bodies[i] else { continue };
            let room = Vec3::splat(0.25 * b.size);
            if !b.risen && self.points(i).iter().any(|p| p.cmpge(lo - room).all() && p.cmple(hi + room).all()) {
                let b = self.body_mut(i);
                (b.asked, b.stirred) = (NOWHERE, b.lane.is_none());
            }
        }
    }

    /// Something solid goes through the bodies: `f` gives the speed of what is at a point, if there is anything.
    pub fn plow(&mut self, i: usize, f: impl Fn(Vec3) -> Option<Vec3>) {
        if self.points(i).iter().any(|p| f(*p).is_some()) {
            // It drags all of it, not only what it touches.
            let speed = self.points(i).iter().find_map(|p| f(*p)).unwrap_or_default();
            self.set_speed(i, |p, v| f(p).map_or(v.lerp(speed, 0.12), |to| Vec3::new(to.x, v.y.max(to.y), to.z)));
        }
    }

    /// Speed of the trunk of `i`: 0 if it is still.
    pub fn speed(&self, i: usize) -> f32 {
        self.place(i).1.length()
    }

    /// Head, neck, hips, right and left knee and foot of `i`, and its size.
    pub fn outline(&self, i: usize) -> ([Vec3; 7], f32) {
        let p = self.points(i);
        ([p[HEAD], (p[R_ARM] + p[L_ARM]) * 0.5, (p[R_HIP] + p[L_HIP]) * 0.5, p[R_KNEE], p[L_KNEE], p[R_FOOT], p[L_FOOT]], self.body(i).size)
    }

    /// Where `i` lies and where it would face on its feet: toward its feet if it lies on its back, toward its head if
    /// not.
    pub fn lies_facing(&self, i: usize) -> super::tumble::Lies {
        let p = self.points(i);
        let (hips, low, up) = self.lies(i);
        let front = (p[L_ARM] - p[R_ARM] + p[L_HIP] - p[R_HIP]).cross(p[R_ARM] + p[L_ARM] - p[R_HIP] - p[L_HIP]);
        let way = if self.body(i).first.sprawls() { up } else if up.y > Vec3::new(up.x, 0.0, up.z).length() { front } else if front.y > 0.0 { -up } else { up };
        super::tumble::Lies { hips, low, yaw: way.x.atan2(way.z) }
    }

    /// Changes the color of `i`.
    pub fn tint(&mut self, i: usize, tint: [f32; 4]) {
        let b = self.body_mut(i);
        b.first.set_tint(tint);
        b.frozen.set_tint(tint);
    }

    /// A hit at `at` on whoever is alive and not getting up, or was until now. `true` if it met somebody.
    pub fn sting(&mut self, at: Vec3, impulse: Vec3, touch: f32) -> bool {
        for i in 0..self.bodies.len() {
            if self.bodies[i].as_ref().is_none_or(|b| !b.alive || b.risen && b.said) || self.place(i).0.distance_squared(at) > 6.0 {
                continue;
            }
            let (part, away) = self.closest_part(i, at);
            if away < touch * self.body(i).size {
                self.shove(i, part, impulse);
                return true;
            }
        }
        false
    }

    /// The one that makes room for another: of those on the ground, the one that has moved the longest.
    fn oldest(&self, forced: bool) -> Option<usize> {
        let down = |&(l, i): &(usize, usize)| {
            let (batch, k) = (&self.batches[l / 8], l % 8);
            let b = self.body(i);
            let mid = middle(&take(&batch.pos, k));
            !b.alive && !b.said && (forced || b.age > DOWN_AFTER && (batch.speed[k] < SLEEP_SPEED * 2.0 || mid.y - batch.ground_at(k, mid.x, mid.z).0 < DOWN * b.size))
        };
        let moving = self.lanes.iter().enumerate().filter_map(|(l, i)| Some((l, (*i)?)));
        moving.filter(down).max_by(|a, b| self.body(a.1).age.total_cmp(&self.body(b.1).age)).map(|m| m.1)
    }

    /// There is a place for another that falls.
    pub fn has_room(&self) -> bool {
        self.moving() < self.most.min(self.lanes.len()) || self.oldest(false).is_some()
    }

    /// Gives `i` a place in the batches, that of another one if there is none left. `None` if nobody can leave theirs;
    /// `forced`, somebody leaves it wherever they are.
    fn wake(&mut self, i: usize, forced: bool) -> Option<usize> {
        let b = self.body_mut(i);
        if b.lane.is_some() {
            (b.age, b.slow_for) = (0.0, 0.0);
            return b.lane;
        }
        let most = self.most.min(self.lanes.len());
        while self.moving() >= most {
            let oldest = self.oldest(false).or_else(|| self.oldest(true).filter(|_| forced))?;
            self.freeze(oldest);
        }
        let l = self.lanes.iter().position(Option::is_none)?;
        self.lanes[l] = Some(i);
        let b = self.bodies[i].as_mut()?;
        // Something may have changed around it since it froze.
        (b.lane, b.asked, b.age, b.slow_for, b.risen) = (Some(l), NOWHERE, 0.0, 0.0, false);
        let (batch, k) = (&mut self.batches[l / 8], l % 8);
        put(&mut batch.pos, k, &b.still);
        put(&mut batch.vel, k, &[Vec3::ZERO; LIMBS]);
        for (n, &[p, q]) in LINK.iter().enumerate() {
            let d = b.joints[p].distance(b.joints[q]);
            // Whoever was already closer is not pushed away.
            (batch.least[n][k], batch.most[n][k]) = if n < RIGID { (d, d) } else { ((LEAST[n - RIGID] * b.size).min(d), f32::MAX) };
        }
        (batch.awake[k], batch.size[k], batch.speed[k]) = (1.0, b.size, 0.0);
        Some(l)
    }

    fn freeze(&mut self, i: usize) {
        let Some(l) = self.body(i).lane else { return };
        let (frozen, still) = (self.pose(i, 0.0), self.points(i));
        let b = self.body_mut(i);
        (b.frozen, b.still, b.lane) = (frozen, still, None);
        self.lanes[l] = None;
        self.batches[l / 8].awake[l % 8] = 0.0;
    }

    /// Where the points of a body are.
    fn points(&self, i: usize) -> [Vec3; LIMBS] {
        let b = self.body(i);
        b.lane.map_or(b.still, |l| take(&self.batches[l / 8].pos, l % 8))
    }

    /// Bones `ago` seconds before the last step.
    fn pose(&self, i: usize, ago: f32) -> Form {
        let b = self.body(i);
        let Some(l) = b.lane else { return b.frozen.clone() };
        let vel = take(&self.batches[l / 8].vel, l % 8);
        let mut now = take(&self.batches[l / 8].pos, l % 8);
        now.iter_mut().zip(vel).for_each(|(p, v)| *p -= v * ago);
        b.first.moved(&moved(&b.joints, &now))
    }

    /// Middle of the trunk of `i` and its speed.
    pub fn place(&self, i: usize) -> (Vec3, Vec3) {
        let vel = self.body(i).lane.map_or(Vec3::ZERO, |l| middle(&take(&self.batches[l / 8].vel, l % 8)));
        (middle(&self.points(i)), vel)
    }

    /// Where its hips are, the lowest of its points, and the way from the hips to the head.
    pub fn lies(&self, i: usize) -> (Vec3, f32, Vec3) {
        let p = self.points(i);
        let hips = (p[R_HIP] + p[L_HIP]) * 0.5;
        (hips, p.iter().fold(f32::MAX, |y, p| y.min(p.y)), p[HEAD] - hips)
    }

    /// Takes limbs from `i`: bits of `zombie::flesh`.
    pub fn maim(&mut self, i: usize, limbs: u8) {
        let b = self.body_mut(i);
        for form in [&mut b.first, &mut b.frozen] {
            if let Form::Soldier { lost, .. } | Form::Infected { lost, .. } | Form::Creature { lost, .. } = form {
                *lost = limbs;
            }
        }
    }

    /// It has hit something: it loses most of its speed.
    pub fn check(&mut self, i: usize) {
        self.set_speed(i, |_, v| Vec3::new(v.x * 0.15, v.y, v.z * 0.15));
    }

    pub fn is_moving(&self, i: usize) -> bool {
        self.body(i).lane.is_some()
    }

    /// Wakes `i` and changes the speed of each point, from its place and the speed that it has.
    fn set_speed(&mut self, i: usize, mut f: impl FnMut(Vec3, Vec3) -> Vec3) {
        let Some(l) = self.wake(i, false) else { return };
        let batch = &mut self.batches[l / 8];
        let (pos, mut vel) = (take(&batch.pos, l % 8), take(&batch.vel, l % 8));
        vel.iter_mut().zip(pos).for_each(|(v, p)| *v = f(p, *v));
        put(&mut batch.vel, l % 8, &vel);
    }

    /// Everybody in reach flies, each point by its own distance. `power` in meters per second at one meter.
    pub fn blast(&mut self, at: Vec3, reach: f32, power: f32) {
        self.blast_through(at, reach, power, |_, _| 1.0);
    }

    /// The same, with something in between: `open` says how much gets to a body, from its lowest point and its height.
    pub fn blast_through(&mut self, at: Vec3, reach: f32, power: f32, open: impl Fn(Vec3, f32) -> f32) {
        // If not all of them can move, those that are closer do.
        for (near, far) in [(-1.0, reach * 0.35), (reach * 0.35, reach)] {
            self.blast_ring(at, near..far, reach, power, &open);
        }
    }

    fn blast_ring(&mut self, at: Vec3, ring: std::ops::Range<f32>, reach: f32, power: f32, open: &impl Fn(Vec3, f32) -> f32) {
        for i in 0..self.bodies.len() {
            if self.bodies[i].is_none() || !ring.contains(&middle(&self.points(i)).distance(at)) {
                continue;
            }
            let b = self.body(i);
            // Whoever this same blast has just thrown already has its speed.
            if b.alive && b.lane.is_some() && b.age == 0.0 {
                continue;
            }
            let (_, low, _) = self.lies(i);
            let mid = middle(&self.points(i));
            let power = power * self.body(i).light * open(Vec3::new(mid.x, low, mid.z), ((mid.y - low) * 1.3).max(0.35));
            if power < 0.05 {
                continue;
            }
            self.set_speed(i, |p, v| {
                let to = p - at;
                let d = to.length();
                let out = to.normalize_or(Vec3::Y) * (power * (1.0 - d / reach).max(0.0) / (d + 0.25));
                v + Vec3::new(out.x, out.y.abs() + out.length() * 0.35, out.z).clamp_length_max(MAX_SPEED * 0.6)
            });
        }
    }

    /// The body of somebody dead that a ray meets: distance, which one and what part.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, usize, usize)> {
        let mut best: Option<(f32, usize, usize)> = None;
        for (i, b) in self.all().filter(|(_, b)| !b.alive) {
            let pos = self.points(i);
            if closest(origin, dir, pos[R_HIP], pos[L_ARM]).1 > REACH * b.size {
                continue;
            }
            for (part, &(from, to, r)) in FLESH.iter().enumerate() {
                let r = r * b.size;
                let (t, d) = closest(origin, dir, pos[from], pos[to]);
                let t = t - (r * r - d * d).max(0.0).sqrt();
                if d < r && t > 0.0 && t < best.map_or(range, |b| b.0) {
                    best = Some((t, i, part));
                }
            }
        }
        best
    }

    /// Between both shoulders of `i`.
    pub fn neck(&self, i: usize) -> Vec3 {
        let p = self.points(i);
        (p[R_ARM] + p[L_ARM]) * 0.5
    }

    /// The part of `i` that is closest to a point, for `shove`, and how far it is.
    pub fn closest_part(&self, i: usize, at: Vec3) -> (usize, f32) {
        let pos = self.points(i);
        let away = |&(a, b, _): &(usize, usize, f32)| {
            let along = pos[b] - pos[a];
            let s = ((at - pos[a]).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (pos[a] + along * s).distance(at)
        };
        FLESH.iter().map(away).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, f32::MAX))
    }

    /// A hit in a part, in newton seconds: some of it stays there and the rest pushes the trunk.
    pub fn shove(&mut self, i: usize, part: usize, impulse: Vec3) {
        let Some(l) = self.wake(i, false) else { return };
        let impulse = impulse * self.body(i).light;
        let batch = &mut self.batches[l / 8];
        let mut vel = take(&batch.vel, l % 8);
        let (a, b, _) = FLESH[part];
        for j in [a, b] {
            vel[j] += (impulse * (0.2 * WEIGHT[j])).clamp_length_max(9.0);
        }
        for j in [R_ARM, L_ARM, R_HIP, L_HIP] {
            vel[j] += impulse * (0.15 * WEIGHT[j]);
        }
        put(&mut batch.vel, l % 8, &vel);
    }

    /// Whoever holds `i` by the shoulders takes them to `hand`; the rest of the body follows.
    pub fn drag(&mut self, i: usize, hand: Vec3) {
        let Some(l) = self.wake(i, true) else { return };
        let batch = &mut self.batches[l / 8];
        let (pos, mut vel) = (take(&batch.pos, l % 8), take(&batch.vel, l % 8));
        let neck = (pos[R_ARM] + pos[L_ARM]) * 0.5;
        // In about a tenth of a second, and never as a jerk.
        let pull = ((hand - neck) * 10.0).clamp_length_max(6.0);
        for j in [R_ARM, L_ARM] {
            vel[j] = pull;
        }
        vel[HEAD] = vel[HEAD].lerp(pull, 0.5);
        put(&mut batch.vel, l % 8, &vel);
    }

    /// Asks `land` for the ground around `i`, if it has left the piece that it knew, and chooses the boxes that it can
    /// touch in this step.
    fn look(&mut self, i: usize, l: usize, dt: f32, land: &dyn Land) {
        let Some(b) = self.bodies[i].as_mut() else { return };
        let (batch, k) = (&mut self.batches[l / 8], l % 8);
        let (mut pos, vel) = (take(&batch.pos, k), take(&batch.vel, k));
        let mid = middle(&pos);
        let (far, new) = (mid - b.asked, b.asked == NOWHERE);
        if far.x.abs().max(far.z.abs()) > STRAY || far.y.abs() > CLIMB {
            b.asked = mid;
            let feet = pos.iter().fold(f32::MAX, |y, p| y.min(p.y));
            // On the corners of a grid of the whole map, so that the ground does not change under it.
            let corner = |v: f32| (v * PER_METER).round() / PER_METER - (PATCH / 2) as f32 / PER_METER;
            let (x, z) = (corner(mid.x), corner(mid.z));
            (batch.corner[0][k], batch.corner[1][k]) = (x, z);
            for (n, g) in batch.ground.iter_mut().enumerate() {
                g[k] = land.height(x + (n % PATCH) as f32 / PER_METER, z + (n / PATCH) as f32 / PER_METER, feet);
            }
            if new {
                // Whoever crawled has the hands under the ground, and would jump out of it.
                let deep = (0..LIMBS).map(|j| batch.ground_at(k, pos[j].x, pos[j].z).0 + RADIUS[j] * b.size - pos[j].y).fold(0.0, f32::max);
                pos.iter_mut().for_each(|p| p.y += deep.min(DEEPEST));
                put(&mut batch.pos, k, &pos);
            }
            let room = Vec3::new(STRAY, CLIMB, STRAY) + Vec3::splat(REACH * b.size + 0.7);
            let (lo, hi) = (mid - room, mid + room);
            let (around, known) = (&mut b.around, &mut b.known);
            *known = 0;
            land.boxes(lo, hi, &mut |a, c| {
                if *known < AROUND && a.cmple(hi).all() && c.cmpge(lo).all() {
                    around[*known] = (a, c);
                    *known += 1;
                }
            });
        }
        let (lo, hi) = swept(&pos, &vel, b.size, dt);
        // The closest to the trunk, if there are too many.
        let mut near = [(f32::MAX, (NOWHERE, NOWHERE)); NEAR];
        for &(a, c) in b.around[..b.known].iter().filter(|b| b.0.cmple(hi).all() && b.1.cmpge(lo).all()) {
            let d = mid.distance_squared(mid.clamp(a, c));
            if d < near[NEAR - 1].0 {
                let at = near.partition_point(|n| n.0 <= d);
                near.copy_within(at..NEAR - 1, at + 1);
                near[at] = (d, (a, c));
            }
        }
        for (n, (d, found)) in near.into_iter().enumerate() {
            batch.set_box(n, k, found);
            if d < f32::MAX {
                batch.boxes = batch.boxes.max(n as u32 + 1);
            }
        }
    }

    pub fn step(&mut self, dt: f32, land: &dyn Land) {
        self.dt = dt;
        for i in 0..self.bodies.len() {
            if self.bodies[i].as_ref().is_some_and(|b| b.stirred) && self.wake(i, false).is_some() {
                self.body_mut(i).stirred = false;
            }
        }
        if self.moving() == 0 {
            return;
        }
        self.batches.iter_mut().for_each(|b| b.boxes = 0);
        for l in 0..self.lanes.len() {
            if let Some(i) = self.lanes[l] {
                self.look(i, l, dt, land);
            }
        }
        let m = Motion { dt, substeps: SUBSTEPS, gravity: self.gravity, friction: self.friction, air_drag: AIR_DRAG, half: land.half(), max_speed: MAX_SPEED };
        self.advance(&m);
        for l in 0..self.lanes.len() {
            let Some(i) = self.lanes[l] else { continue };
            let size = self.body(i).size;
            let batch = &mut self.batches[l / 8];
            let speed = batch.speed[l % 8];
            let propped = buckle(batch, l % 8, size, dt);
            let b = self.body_mut(i);
            b.age += dt;
            b.slow_for = if speed < SLEEP_SPEED && !propped { b.slow_for + dt } else { 0.0 };
            if b.slow_for > SETTLED || b.age > LONGEST {
                self.freeze(i);
            }
        }
    }

    fn advance(&mut self, m: &Motion) {
        #[cfg(feature = "c-kernels")]
        if self.backend == Backend::C17 {
            return super::kernels::ragdolls(self.isa, m, &mut self.batches);
        }
        for batch in &mut self.batches {
            for k in 0..8 {
                if batch.awake[k] != 0.0 {
                    step_one(m, batch, k);
                }
            }
        }
    }

    /// `k` goes from the step before (0) to the last one (1). `seen` says which ones, from their middle.
    pub fn render(&self, renderer: &mut Renderer, k: f32, seen: impl Fn(usize, Vec3) -> bool) {
        for (i, b) in self.all().filter(|(i, _)| seen(*i, self.place(*i).0)) {
            if b.lane.is_some() {
                self.pose(i, self.dt * (1.0 - k)).submit(renderer);
            } else {
                b.frozen.submit(renderer);
            }
        }
    }

    /// Highest point of each one, to look for who is still standing.
    #[cfg(test)]
    pub fn heads(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.all().map(|(i, _)| self.points(i)[HEAD])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::soldier::{dummy, Outfit, FRAME};
    use crate::game::lab::tests::backends;

    const DT: f32 = 1.0 / 60.0;

    /// A ground with boxes, for the tests.
    struct Yard {
        height: fn(f32, f32) -> f32,
        boxes: Vec<(Vec3, Vec3)>,
    }

    impl Land for Yard {
        fn height(&self, x: f32, z: f32, _: f32) -> f32 {
            (self.height)(x, z)
        }

        fn boxes(&self, _: Vec3, _: Vec3, f: &mut dyn FnMut(Vec3, Vec3)) {
            self.boxes.iter().for_each(|b| f(b.0, b.1));
        }

        fn half(&self) -> f32 {
            40.0
        }
    }

    fn someone(at: Vec3, yaw: f32) -> Form {
        Form::soldier(dummy(at, yaw, &FRAME), Outfit::Marine, [1.0; 4])
    }

    fn hills(x: f32, z: f32) -> f32 {
        (x * 0.2).sin() * 0.8 + (z * 0.15).cos() * 0.6
    }

    /// `n` people standing in a square, with stairs of boxes at x > 10.
    fn crowd(n: usize, height: fn(f32, f32) -> f32, backend: Backend) -> (Ragdolls, Yard) {
        let stairs: Vec<_> = (0..8).map(|k| (Vec3::new(10.0 + k as f32 * 0.5, -1.0, -6.0), Vec3::new(10.5 + k as f32 * 0.5, 0.25 * (k + 1) as f32, 6.0))).collect();
        let mut r = Ragdolls::new(n, n);
        assert!(r.set_backend(backend));
        let side = (n as f32).sqrt().ceil() as usize;
        for k in 0..n {
            let (x, z) = ((k % side) as f32 * 1.2 - side as f32 * 0.6, (k / side) as f32 * 1.2 - side as f32 * 0.6);
            assert!(r.add(someone(Vec3::new(x, height(x, z), z), k as f32 * 0.7), None).is_some());
        }
        (r, Yard { height, boxes: stairs })
    }

    /// Bones keep their length, knees do not turn round and nobody goes through the ground.
    fn check(r: &Ragdolls, yard: &Yard, what: &str) {
        for i in 0..r.len() {
            let (p, was) = (r.points(i), r.body(i).joints);
            assert!(p.iter().all(|p| p.is_finite() && p.x.abs() < 40.0 && p.z.abs() < 40.0), "{what}: {i} {p:?}");
            for (j, p) in p.iter().enumerate() {
                assert!(p.y - (yard.height)(p.x, p.z) > RADIUS[j] * 0.5, "{what}: point {j} of {i} is in the ground, {p}");
            }
            for (l, [a, b]) in LINK.iter().enumerate().take(RIGID) {
                let (d, want) = (p[*a].distance(p[*b]), was[*a].distance(was[*b]));
                assert!((d - want).abs() < 0.03 + want * 0.06, "{what}: bone {l} of {i} is {d}, not {want}");
            }
            let side = p[L_ARM] - p[R_ARM] + p[L_HIP] - p[R_HIP];
            for [a, b, c] in KNEE {
                let bent = (p[c] - p[b]).normalize().dot(side.normalize().cross((p[b] - p[a]).normalize()));
                assert!(bent > -0.25, "{what}: a knee of {i} bends the wrong way, {bent}");
            }
        }
    }

    #[test]
    fn a_blast_throws_them_and_they_settle() {
        for &backend in backends() {
            for ground in [|_, _| 0.0, hills as fn(f32, f32) -> f32] {
                let (mut r, yard) = crowd(24, ground, backend);
                (0..30).for_each(|_| r.step(DT, &yard));
                assert!(r.moving() == 0 && r.heads().all(|h| h.y - ground(h.x, h.z) > 1.4), "nobody falls alone");
                r.blast(Vec3::new(0.0, ground(0.0, 0.0) + 0.3, 0.0), 15.0, 18.0);
                assert_eq!(r.moving(), 24);
                let mut top = 0.0f32;
                for step in 0..(LONGEST * 60.0) as usize + 2 {
                    r.step(DT, &yard);
                    top = r.heads().fold(top, |t, h| t.max(h.y));
                    if step % 10 == 9 {
                        check(&r, &yard, "in the air");
                    }
                }
                assert!(top > 2.5, "{backend:?}: they only reached {top}");
                assert_eq!(r.moving(), 0);
                assert!(r.heads().all(|h| h.y - ground(h.x, h.z) < 1.0), "{backend:?}: somebody still stands");
            }
        }
    }

    /// They stop by themselves long before they are stopped.
    #[test]
    fn most_settle_in_a_few_seconds() {
        for &backend in backends() {
            let (mut r, yard) = crowd(64, |_, _| 0.0, backend);
            r.blast(Vec3::Y * 0.3, 15.0, 18.0);
            (0..300).for_each(|_| r.step(DT, &yard));
            assert!(r.moving() < 13, "{backend:?}: {} of 64 still move after 5 s", r.moving());
        }
    }

    #[test]
    fn they_tumble_down_the_stairs() {
        for &backend in backends() {
            let (_, yard) = crowd(1, |_, _| 0.0, backend);
            let mut r = Ragdolls::new(4, 4);
            assert!(r.set_backend(backend));
            for k in 0..4 {
                r.add(someone(Vec3::new(13.3, 1.75, k as f32 * 1.5 - 3.0), -1.5), Some(Vec3::new(-3.0, 0.5, 0.0)));
            }
            assert!(r.add(someone(Vec3::ZERO, 0.0), None).is_none(), "one more does not fit");
            for step in 0..620 {
                r.step(DT, &yard);
                for i in 0..4 {
                    for (p, radius) in r.points(i).iter().zip(RADIUS) {
                        let deep = yard.boxes.iter().filter(|b| b.0.cmplt(*p).all() && b.1.cmpgt(*p).all()).count();
                        assert!(deep == 0, "{backend:?}: inside a step at {step}, {p} {radius}");
                    }
                }
            }
            check(&r, &yard, "stairs");
            assert!(r.heads().all(|h| h.x < 12.9 && h.y < 1.9), "{:?}", r.heads().collect::<Vec<_>>());
        }
    }

    /// The bones that are drawn pass through the points that move.
    #[test]
    fn the_skeleton_follows_its_points() {
        let (mut r, yard) = crowd(8, |_, _| 0.0, Backend::Rust);
        r.blast(Vec3::Y * 0.3, 15.0, 18.0);
        for _ in 0..80 {
            r.step(DT, &yard);
            for i in 0..8 {
                let (form, p) = (r.pose(i, 0.0), r.points(i));
                let Form::Soldier { bones: s, .. } = &form else { panic!("a soldier") };
                for (j, (a, b)) in s.joints().iter().zip(p).enumerate() {
                    assert!(a.distance(b) < 0.05, "point {j} of {i}: {a} against {b}");
                }
                for m in s.palette() {
                    assert!((m.determinant() - 1.0).abs() < 1e-2, "a bone changed its size");
                }
            }
        }
    }

    #[test]
    fn a_bullet_knocks_down_only_who_it_hits() {
        for &backend in backends() {
            let (mut r, yard) = crowd(9, |_, _| 0.0, backend);
            let head = r.heads().nth(4).unwrap();
            let (t, i, part) = r.trace(head - Vec3::Y * 0.35 + Vec3::new(0.0, 6.0, 6.0), Vec3::new(0.0, -1.0, -1.0).normalize(), 50.0).expect("a hit");
            assert!(i == 4 && t > 7.0 && t < 8.6, "{i} {t}");
            r.shove(i, part, Vec3::new(0.0, 0.0, -60.0));
            (0..620).for_each(|_| r.step(DT, &yard));
            for (k, h) in r.heads().enumerate() {
                assert_eq!(h.y < 1.0, k == 4, "{backend:?}: {k} at {h}");
            }
            assert!(r.trace(Vec3::Y * 30.0, Vec3::Y, 50.0).is_none());
            // Again on the ground, from the pose where it froze
            let before = r.points(4);
            r.shove(4, 0, Vec3::Y * 40.0);
            r.step(DT, &yard);
            assert!(r.moving() == 1 && before[HEAD].distance(r.points(4)[HEAD]) < 0.3);
        }
    }

    #[test]
    fn the_one_that_moved_the_longest_freezes_first() {
        let (mut r, yard) = crowd(6, |_, _| 0.0, *backends().last().unwrap());
        r.most = 3;
        for i in 0..3 {
            r.shove(i, 1, Vec3::X * 50.0);
            r.step(DT, &yard);
        }
        // Nobody freezes on their feet: there is no place for another yet.
        r.shove(3, 1, Vec3::X * 50.0);
        assert!(!r.has_room() && !r.is_moving(3));
        (0..70).for_each(|_| r.step(DT, &yard));
        assert_eq!(r.moving(), 3, "they still move");
        r.shove(3, 1, Vec3::X * 50.0);
        assert_eq!((0..6).map(|i| r.is_moving(i)).collect::<Vec<_>>(), [false, true, true, true, false, false]);
    }

    /// Pushed against a wall from any side, nobody stays on their feet.
    #[test]
    fn nobody_stays_on_their_feet_against_a_wall() {
        for &backend in backends() {
            let mut r = Ragdolls::new(64, 64);
            assert!(r.set_backend(backend));
            let yard = Yard { height: |_, _| 0.0, boxes: vec![(Vec3::new(-39.0, 0.0, 0.0), Vec3::new(39.0, 1.4, 1.0))] };
            for n in 0..64 {
                let (turn, push) = ((n % 16) as f32 * std::f32::consts::TAU / 16.0, 0.5 + (n / 16) as f32);
                r.add(someone(Vec3::new(n as f32 - 32.0, 0.0, -0.35), turn), Some(Vec3::Z * push));
            }
            for _ in 0..600 {
                r.step(DT, &yard);
            }
            let up: Vec<_> = (0..64).filter(|&i| middle(&r.points(i)).y > 0.65 && middle(&r.points(i)).z < 0.0).collect();
            assert!(up.is_empty(), "{backend:?}: {up:?} still stand");
        }
    }

    #[test]
    fn whoever_dies_crawling_does_not_jump() {
        for &backend in backends() {
            let mut r = Ragdolls::new(1, 1);
            assert!(r.set_backend(backend));
            let yard = Yard { height: |_, _| 0.0, boxes: Vec::new() };
            r.add(Form::infected(&form::Corpse { feet: Vec3::ZERO, yaw: 0.4, size: 1.2, crawl: 1.0, flat: 0.0, lost: 0, tint: [1.0; 4] }), Some(Vec3::ZERO));
            for _ in 0..300 {
                r.step(DT, &yard);
                assert!(r.points(0).iter().all(|p| p.y < 1.0), "{backend:?}: {:?}", r.points(0));
            }
        }
    }

    /// The floor goes away: those who lay on it fall, all of them, even if they do not fit at once.
    #[test]
    fn they_fall_when_the_floor_goes() {
        for backend in backends() {
            let floor = (Vec3::new(-8.0, 2.0, -8.0), Vec3::new(8.0, 2.3, 8.0));
            let mut yard = Yard { height: |_, _| 0.0, boxes: vec![floor] };
            let mut r = Ragdolls::new(16, 8);
            r.set_backend(*backend);
            for k in 0..12 {
                r.add(someone(Vec3::new((k % 4) as f32 * 2.0 - 3.0, 2.3, (k / 4) as f32 * 2.0 - 2.0), k as f32), None);
            }
            for k in 0..12 {
                r.shove(k, 1, Vec3::X * 60.0);
                (0..90).for_each(|_| r.step(DT, &yard));
            }
            (0..700).for_each(|_| r.step(DT, &yard));
            assert!((0..12).all(|i| r.lies(i).0.y > 2.2) && r.moving() == 0);
            yard.boxes.clear();
            r.disturb(floor.0, floor.1);
            (0..1500).for_each(|_| r.step(DT, &yard));
            for i in 0..12 {
                assert!(r.lies(i).0.y < 0.7, "{i} floats at {}", r.lies(i).0);
            }
        }
    }

    /// Whoever nobody keeps leaves, and an old name does not find the next one in the slot.
    #[test]
    fn a_body_that_nobody_keeps_leaves() {
        let mut r = Ragdolls::new(2, 1);
        let ids = [0.0, 3.0].map(|x| r.add(someone(Vec3::X * x, 0.0), Some(Vec3::ZERO)).unwrap());
        assert_eq!((r.len(), r.moving()), (2, 1));
        r.sweep();
        r.keep(r.slot(ids[1]).unwrap());
        r.sweep();
        assert!(r.slot(ids[0]).is_none() && r.slot(ids[1]) == Some(1) && r.len() == 1);
        let new = r.add(someone(Vec3::ZERO, 0.0), None).unwrap();
        assert!(r.slot(ids[0]).is_none() && r.slot(new) == Some(0));
    }

    /// Far from the middle of a map, where a grid of all of it would not fit.
    #[test]
    fn they_fall_the_same_far_away() {
        struct Far;
        impl Land for Far {
            fn height(&self, x: f32, _: f32, feet: f32) -> f32 {
                // A floor over the ground: it only holds who is over it.
                if x > 4000.0 && feet > 2.5 { 3.0 } else { 0.0 }
            }
            fn boxes(&self, _: Vec3, _: Vec3, _: &mut dyn FnMut(Vec3, Vec3)) {}
            fn half(&self) -> f32 {
                4500.0
            }
        }
        for &backend in backends() {
            let mut r = Ragdolls::new(2, 2);
            assert!(r.set_backend(backend));
            r.add(someone(Vec3::new(4100.0, 3.0, -4100.0), 0.0), Some(Vec3::X));
            r.add(someone(Vec3::new(4100.0, 0.0, -4100.0), 0.0), Some(Vec3::X));
            (0..620).for_each(|_| r.step(DT, &Far));
            let h: Vec<_> = r.heads().map(|h| h.y).collect();
            assert!((3.0..3.8).contains(&h[0]) && (0.0..0.8).contains(&h[1]), "{backend:?}: {h:?}");
        }
    }

    /// Every instruction set and the twin in Rust do the same, before small differences grow.
    #[cfg(feature = "c-kernels")]
    #[test]
    fn all_of_them_agree() {
        use crate::game::kernels::Isa;
        let run = |isa: Option<Isa>| {
            let (mut r, yard) = crowd(20, hills, if isa.is_some() { Backend::C17 } else { Backend::Rust });
            r.isa = isa.unwrap_or(r.isa);
            r.blast(Vec3::Y * 0.8, 15.0, 18.0);
            (0..20).for_each(|_| r.step(DT, &yard));
            (0..20).flat_map(|i| r.points(i)).collect::<Vec<_>>()
        };
        let rust = run(None);
        for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2] {
            let far = run(Some(isa)).iter().zip(&rust).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
            assert!(far < 0.02, "{isa:?} is {far} m away");
        }
    }

    /// Blasts twice a second among many, in turns: `cargo test --release ragdolls_side_by_side -- --ignored --nocapture`.
    #[cfg(feature = "c-kernels")]
    #[test]
    #[ignore]
    fn ragdolls_side_by_side() {
        for n in [24, 96, 200, 1000] {
            let mut both = [crowd(n, |_, _| 0.0, Backend::Rust), crowd(n, |_, _| 0.0, Backend::C17)];
            let mut ms = [Vec::new(), Vec::new()];
            for step in 0..360 {
                for ((r, yard), ms) in both.iter_mut().zip(&mut ms) {
                    let t = std::time::Instant::now();
                    if step % 30 == 0 {
                        r.blast(Vec3::new((step % 7) as f32 - 3.0, 0.3, (step % 5) as f32 - 2.0), 40.0, 25.0);
                    }
                    r.step(DT, yard);
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                    assert_eq!(r.moving(), n);
                    // Nobody rests: what is measured is everybody moving.
                    r.bodies.iter_mut().flatten().for_each(|b| (b.age, b.slow_for) = (0.0, 0.0));
                }
            }
            both.iter().for_each(|(r, yard)| check(r, yard, "bench"));
            ms.iter_mut().for_each(|m| m.sort_by(f64::total_cmp));
            let at = |k: usize, share: usize| ms[k][360 * share / 100];
            println!("{n} ragdolls, blasts: Rust {:.3} ms (p99 {:.3}), C17 {:.3} ms (p99 {:.3}): {:.2} times faster", at(0, 50), at(0, 99), at(1, 50), at(1, 99), at(0, 50) / at(1, 50));
        }
    }
}
