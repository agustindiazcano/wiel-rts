//! Ragdolls: bodies that fall, tumble down stairs and fly with a blast. Thirteen points joined by distances, moved in
//! small steps over the ground and the boxes of the map. They do not touch each other. The one that settles freezes in
//! its pose and costs nothing until something wakes it up.
//!
//! `csrc/phys/phys_ragdoll.h` does the same, eight at a time: whoever changes a rule here changes it there.

use glam::{Mat3, Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;

use super::lab::solver::Backend;
use super::soldier::{Outfit, Skeleton, PIECES};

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
/// Side of a cell of the ground that the kernels read.
const CELL: f32 = 0.5;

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
}

impl Batch {
    const EMPTY: Self = Self { pos: [[[0.0; 8]; 3]; LIMBS], vel: [[[0.0; 8]; 3]; LIMBS], least: [[0.0; 8]; LINKS], most: [[f32::MAX; 8]; LINKS], awake: [0.0; 8], speed: [0.0; 8] };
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

/// What the bodies fall on: the ground as a grid of heights, and solid boxes.
#[derive(Default)]
struct Ground {
    heights: Vec<f32>,
    side: usize,
    extent: f32,
    half: f32,
    boxes: Vec<(Vec3, Vec3)>,
}

impl Ground {
    /// Height and its slopes along x and z.
    fn at(&self, x: f32, z: f32) -> (f32, f32, f32) {
        let per = (self.side - 1) as f32 / (2.0 * self.extent);
        let cell = |v: f32| {
            let v = ((v + self.extent) * per).clamp(0.0, (self.side - 1) as f32);
            let i = (v as usize).min(self.side - 2);
            (i, v - i as f32)
        };
        let ((i, s), (j, t)) = (cell(x), cell(z));
        let at = j * self.side + i;
        let (a, b, c, d) = (self.heights[at], self.heights[at + 1], self.heights[at + self.side], self.heights[at + self.side + 1]);
        let both = a - b + d - c;
        (a + (b - a) * s + (c - a) * t + both * s * t, (b - a + both * t) * per, (c - a + both * s) * per)
    }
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

/// One step of the body `k` of a batch.
fn step_one(ground: &Ground, m: &Motion, batch: &mut Batch, k: usize) {
    let (mut pos, mut vel) = (take(&batch.pos, k), take(&batch.vel, k));
    let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
    for i in 0..LIMBS {
        let room = Vec3::splat(RADIUS[i] + 0.15);
        let ahead = pos[i] + vel[i] * m.dt;
        (lo, hi) = (lo.min(pos[i].min(ahead) - room), hi.max(pos[i].max(ahead) + room));
    }
    let mut near = [(Vec3::ZERO, Vec3::ZERO); 8];
    let mut found = 0;
    for b in ground.boxes.iter().filter(|b| b.0.cmple(hi).all() && b.1.cmpge(lo).all()).take(8) {
        near[found] = *b;
        found += 1;
    }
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
            let (height, sx, sz) = ground.at(pos[i].x, pos[i].z);
            let up = Vec3::new(-sx, 1.0, -sz).normalize();
            let mut p = push_out(pos[i], from[i], up, RADIUS[i] - (pos[i].y - height) * up.y, m.friction);
            for &b in &near[..found] {
                p = meet_box(p, &mut from[i], RADIUS[i], b, m.friction);
            }
            let wall = m.half - RADIUS[i];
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

struct Body {
    /// Bones when it was put here, and its points then.
    first: Skeleton,
    joints: [Vec3; LIMBS],
    /// Bones while it is still.
    frozen: Skeleton,
    awake: bool,
    age: f32,
    slow_for: f32,
    outfit: Outfit,
    tint: [f32; 4],
}

pub struct Ragdolls {
    pub gravity: f32,
    pub friction: f32,
    /// That move at the same time. Past it, the one that has moved the longest freezes.
    pub most: usize,
    capacity: usize,
    ground: Ground,
    batches: Vec<Batch>,
    bodies: Vec<Body>,
    /// Length of the last step, to draw between two.
    dt: f32,
    #[cfg(feature = "c-kernels")]
    native: Option<super::kernels::Phys>,
}

impl Ragdolls {
    pub fn new(capacity: usize) -> Self {
        Self {
            gravity: 9.8,
            friction: 0.5,
            most: capacity,
            capacity,
            ground: Ground::default(),
            batches: Vec::with_capacity(capacity.div_ceil(8)),
            bodies: Vec::with_capacity(capacity),
            dt: 0.0,
            #[cfg(feature = "c-kernels")]
            native: None,
        }
    }

    /// Changes who steps them. False if this build has no C17.
    pub fn set_backend(&mut self, backend: Backend) -> bool {
        #[cfg(feature = "c-kernels")]
        {
            self.native = None;
            if backend == Backend::C17 {
                self.use_isa(super::kernels::best_isa());
            }
            true
        }
        #[cfg(not(feature = "c-kernels"))]
        {
            backend == Backend::Rust
        }
    }

    #[cfg(feature = "c-kernels")]
    fn use_isa(&mut self, isa: super::kernels::Isa) {
        use super::kernels::{Box3, Phys};
        self.native = None;
        if self.ground.side == 0 {
            return;
        }
        let boxes: Vec<Box3> = self.ground.boxes.iter().map(|&(lo, hi)| Box3 { lo, hi }).collect();
        let mut phys = Phys::new(1, boxes.len(), isa);
        assert!(phys.scene(&self.ground.heights, self.ground.side, self.ground.extent, &boxes), "the map is too big for the kernels");
        self.native = Some(phys);
    }

    /// Another map: its ground up to `half` from the middle, and its boxes. Nobody is left.
    pub fn enter(&mut self, height: fn(f32, f32) -> f32, half: f32, boxes: &[(Vec3, Vec3)], backend: Backend) {
        self.clear();
        let extent = (half + 1.0).ceil();
        let side = (2.0 * extent / CELL) as usize + 1;
        let at = |k: usize| k as f32 * CELL - extent;
        let g = &mut self.ground;
        (g.side, g.extent, g.half) = (side, extent, half);
        g.heights.clear();
        g.heights.extend((0..side * side).map(|k| height(at(k % side), at(k / side))));
        g.boxes.clear();
        g.boxes.extend_from_slice(boxes);
        self.set_backend(backend);
    }

    pub fn clear(&mut self) {
        self.batches.clear();
        self.bodies.clear();
    }

    pub fn len(&self) -> usize {
        self.bodies.len()
    }

    pub fn moving(&self) -> usize {
        self.bodies.iter().filter(|b| b.awake).count()
    }

    /// Those that nothing has touched yet.
    pub fn standing(&self) -> usize {
        self.bodies.iter().filter(|b| !b.awake && b.age == 0.0).count()
    }

    /// Somebody with the bones of `skeleton`, who falls with `push` as speed or stays as they are until something
    /// wakes them up. False if nobody else fits.
    pub fn add(&mut self, skeleton: Skeleton, outfit: Outfit, tint: [f32; 4], push: Option<Vec3>) -> bool {
        let i = self.bodies.len();
        if i == self.capacity {
            return false;
        }
        if i % 8 == 0 {
            self.batches.push(Batch::EMPTY);
        }
        let joints = skeleton.joints();
        let (batch, k) = (&mut self.batches[i / 8], i % 8);
        put(&mut batch.pos, k, &joints);
        put(&mut batch.vel, k, &[Vec3::ZERO; LIMBS]);
        for (l, &[a, b]) in LINK.iter().enumerate() {
            let d = joints[a].distance(joints[b]);
            // Whoever was already closer is not pushed away.
            (batch.least[l][k], batch.most[l][k]) = if l < RIGID { (d, d) } else { (LEAST[l - RIGID].min(d), f32::MAX) };
        }
        batch.awake[k] = 0.0;
        self.bodies.push(Body { frozen: skeleton.clone(), first: skeleton, joints, awake: false, age: 0.0, slow_for: 0.0, outfit, tint });
        if let Some(v) = push {
            self.wake(i);
            put(&mut self.batches[i / 8].vel, k, &[v; LIMBS]);
        }
        true
    }

    fn wake(&mut self, i: usize) {
        if !self.bodies[i].awake && self.moving() >= self.most {
            let oldest = (0..self.len()).filter(|&j| self.bodies[j].awake).max_by(|&a, &b| self.bodies[a].age.total_cmp(&self.bodies[b].age));
            if let Some(j) = oldest {
                self.freeze(j);
            }
        }
        let b = &mut self.bodies[i];
        (b.awake, b.age, b.slow_for) = (true, 0.0, 0.0);
        self.batches[i / 8].awake[i % 8] = 1.0;
    }

    fn freeze(&mut self, i: usize) {
        let batch = &mut self.batches[i / 8];
        batch.awake[i % 8] = 0.0;
        put(&mut batch.vel, i % 8, &[Vec3::ZERO; LIMBS]);
        self.bodies[i].frozen = self.pose(i, 0.0);
        self.bodies[i].awake = false;
    }

    /// Bones `ago` seconds before the last step.
    fn pose(&self, i: usize, ago: f32) -> Skeleton {
        let (batch, k, b) = (&self.batches[i / 8], i % 8, &self.bodies[i]);
        let vel = take(&batch.vel, k);
        let mut now = take(&batch.pos, k);
        now.iter_mut().zip(vel).for_each(|(p, v)| *p -= v * ago);
        b.first.moved(&moved(&b.joints, &now))
    }

    /// Everybody in reach flies, each point by its own distance. `power` in meters per second at one meter.
    pub fn blast(&mut self, at: Vec3, reach: f32, power: f32) {
        for i in 0..self.len() {
            let pos = take(&self.batches[i / 8].pos, i % 8);
            if (pos[R_HIP] + pos[L_HIP]).distance(at * 2.0) > reach * 2.0 {
                continue;
            }
            self.wake(i);
            let batch = &mut self.batches[i / 8];
            let mut vel = take(&batch.vel, i % 8);
            for (v, p) in vel.iter_mut().zip(pos) {
                let to = p - at;
                let d = to.length();
                let out = to.normalize_or(Vec3::Y) * (power * (1.0 - d / reach).max(0.0) / (d + 0.25));
                *v += Vec3::new(out.x, out.y.abs() + out.length() * 0.35, out.z).clamp_length_max(MAX_SPEED * 0.6);
            }
            put(&mut batch.vel, i % 8, &vel);
        }
    }

    /// The body that a ray meets: distance, which one and what part.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, usize, usize)> {
        let mut best: Option<(f32, usize, usize)> = None;
        for i in 0..self.len() {
            let pos = take(&self.batches[i / 8].pos, i % 8);
            if closest(origin, dir, pos[R_HIP], pos[L_ARM]).1 > 1.3 {
                continue;
            }
            for (part, &(a, b, r)) in FLESH.iter().enumerate() {
                let (t, d) = closest(origin, dir, pos[a], pos[b]);
                let t = t - (r * r - d * d).max(0.0).sqrt();
                if d < r && t > 0.0 && t < best.map_or(range, |b| b.0) {
                    best = Some((t, i, part));
                }
            }
        }
        best
    }

    /// A hit in a part, in newton seconds: some of it stays there and the rest pushes the trunk.
    pub fn shove(&mut self, i: usize, part: usize, impulse: Vec3) {
        self.wake(i);
        let batch = &mut self.batches[i / 8];
        let mut vel = take(&batch.vel, i % 8);
        let (a, b, _) = FLESH[part];
        for j in [a, b] {
            vel[j] += (impulse * (0.2 * WEIGHT[j])).clamp_length_max(9.0);
        }
        for j in [R_ARM, L_ARM, R_HIP, L_HIP] {
            vel[j] += impulse * (0.15 * WEIGHT[j]);
        }
        put(&mut batch.vel, i % 8, &vel);
    }

    pub fn step(&mut self, dt: f32) {
        self.dt = dt;
        if self.moving() == 0 || self.ground.side == 0 {
            return;
        }
        let m = Motion { dt, substeps: SUBSTEPS, gravity: self.gravity, friction: self.friction, air_drag: AIR_DRAG, half: self.ground.half, max_speed: MAX_SPEED };
        self.advance(&m);
        for i in 0..self.len() {
            let speed = self.batches[i / 8].speed[i % 8];
            let b = &mut self.bodies[i];
            if !b.awake {
                continue;
            }
            b.age += dt;
            b.slow_for = if speed < SLEEP_SPEED { b.slow_for + dt } else { 0.0 };
            if b.slow_for > SETTLED || b.age > LONGEST {
                self.freeze(i);
            }
        }
    }

    fn advance(&mut self, m: &Motion) {
        #[cfg(feature = "c-kernels")]
        if let Some(phys) = &mut self.native {
            return phys.ragdolls(m, &mut self.batches);
        }
        for batch in &mut self.batches {
            for k in 0..8 {
                if batch.awake[k] != 0.0 {
                    step_one(&self.ground, m, batch, k);
                }
            }
        }
    }

    /// `k` goes from the step before (0) to the last one (1).
    pub fn render(&self, renderer: &mut Renderer, k: f32) {
        for (i, b) in self.bodies.iter().enumerate() {
            let drawn;
            let s = if b.awake {
                drawn = self.pose(i, self.dt * (1.0 - k));
                &drawn
            } else {
                &b.frozen
            };
            s.submit(renderer, b.outfit, b.tint, s.pelvis.w_axis.truncate());
        }
    }

    /// Highest point of each one, to look for who is still standing.
    #[cfg(test)]
    pub fn heads(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..self.len()).map(|i| take(&self.batches[i / 8].pos, i % 8)[HEAD])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::soldier::dummy;
    use crate::game::lab::tests::backends;

    const DT: f32 = 1.0 / 60.0;

    fn hills(x: f32, z: f32) -> f32 {
        (x * 0.2).sin() * 0.8 + (z * 0.15).cos() * 0.6
    }

    /// `n` people standing in a square, with stairs of boxes at x > 10.
    fn crowd(n: usize, height: fn(f32, f32) -> f32, backend: Backend) -> Ragdolls {
        let stairs: Vec<_> = (0..8).map(|k| (Vec3::new(10.0 + k as f32 * 0.5, -1.0, -6.0), Vec3::new(10.5 + k as f32 * 0.5, 0.25 * (k + 1) as f32, 6.0))).collect();
        let mut r = Ragdolls::new(n);
        r.enter(height, 40.0, &stairs, backend);
        let side = (n as f32).sqrt().ceil() as usize;
        for k in 0..n {
            let (x, z) = ((k % side) as f32 * 1.2 - side as f32 * 0.6, (k / side) as f32 * 1.2 - side as f32 * 0.6);
            assert!(r.add(dummy(Vec3::new(x, height(x, z), z), k as f32 * 0.7), Outfit::Marine, [1.0; 4], None));
        }
        r
    }

    /// Bones keep their length, knees do not turn round and nobody goes through the ground.
    fn check(r: &Ragdolls, what: &str) {
        for i in 0..r.len() {
            let (batch, k) = (&r.batches[i / 8], i % 8);
            let p = take(&batch.pos, k);
            assert!(p.iter().all(|p| p.is_finite() && p.x.abs() < 40.0 && p.z.abs() < 40.0), "{what}: {i} {p:?}");
            for (j, p) in p.iter().enumerate() {
                assert!(p.y - r.ground.at(p.x, p.z).0 > RADIUS[j] * 0.5, "{what}: point {j} of {i} is in the ground, {p}");
            }
            for (l, [a, b]) in LINK.iter().enumerate().take(RIGID) {
                let (d, want) = (p[*a].distance(p[*b]), batch.least[l][k]);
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
                let mut r = crowd(24, ground, backend);
                (0..30).for_each(|_| r.step(DT));
                assert!(r.moving() == 0 && r.heads().all(|h| h.y - ground(h.x, h.z) > 1.4), "nobody falls alone");
                r.blast(Vec3::new(0.0, ground(0.0, 0.0) + 0.3, 0.0), 15.0, 18.0);
                assert_eq!(r.moving(), 24);
                let mut top = 0.0f32;
                for step in 0..(LONGEST * 60.0) as usize + 2 {
                    r.step(DT);
                    top = r.heads().fold(top, |t, h| t.max(h.y));
                    if step % 10 == 9 {
                        check(&r, "in the air");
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
            let mut r = crowd(64, |_, _| 0.0, backend);
            r.blast(Vec3::Y * 0.3, 15.0, 18.0);
            (0..300).for_each(|_| r.step(DT));
            assert!(r.moving() < 13, "{backend:?}: {} of 64 still move after 5 s", r.moving());
        }
    }

    #[test]
    fn they_tumble_down_the_stairs() {
        for &backend in backends() {
            let mut r = crowd(1, |_, _| 0.0, backend);
            for k in 0..4 {
                assert!(k == 0 || !r.add(dummy(Vec3::ZERO, 0.0), Outfit::Marine, [1.0; 4], None));
            }
            (r.capacity, r.most) = (5, 5);
            for k in 0..4 {
                r.add(dummy(Vec3::new(13.3, 1.75, k as f32 * 1.5 - 3.0), -1.5), Outfit::Marine, [1.0; 4], Some(Vec3::new(-3.0, 0.5, 0.0)));
            }
            for step in 0..620 {
                r.step(DT);
                for i in 1..5 {
                    for (p, radius) in take(&r.batches[0].pos, i).iter().zip(RADIUS) {
                        let deep = r.ground.boxes.iter().filter(|b| b.0.cmplt(*p).all() && b.1.cmpgt(*p).all()).count();
                        assert!(deep == 0, "{backend:?}: inside a step at {step}, {p} {radius}");
                    }
                }
            }
            check(&r, "stairs");
            assert!(r.heads().skip(1).all(|h| h.x < 12.9 && h.y < 1.9), "{:?}", r.heads().collect::<Vec<_>>());
        }
    }

    /// The bones that are drawn pass through the points that move.
    #[test]
    fn the_skeleton_follows_its_points() {
        let mut r = crowd(8, |_, _| 0.0, Backend::Rust);
        r.blast(Vec3::Y * 0.3, 15.0, 18.0);
        for _ in 0..80 {
            r.step(DT);
            for i in 0..8 {
                let (s, p) = (r.pose(i, 0.0), take(&r.batches[0].pos, i));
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
            let mut r = crowd(9, |_, _| 0.0, backend);
            let head = r.heads().nth(4).unwrap();
            let (t, i, part) = r.trace(head - Vec3::Y * 0.35 + Vec3::new(0.0, 6.0, 6.0), Vec3::new(0.0, -1.0, -1.0).normalize(), 50.0).expect("a hit");
            assert!(i == 4 && t > 7.0 && t < 8.6, "{i} {t}");
            r.shove(i, part, Vec3::new(0.0, 0.0, -60.0));
            (0..620).for_each(|_| r.step(DT));
            for (k, h) in r.heads().enumerate() {
                assert_eq!(h.y < 1.0, k == 4, "{backend:?}: {k} at {h}");
            }
            assert!(r.trace(Vec3::Y * 30.0, Vec3::Y, 50.0).is_none());
            // Again on the ground, from the pose where it froze
            let before = take(&r.batches[0].pos, 4);
            r.shove(4, 0, Vec3::Y * 40.0);
            r.step(DT);
            assert!(r.moving() == 1 && before[HEAD].distance(take(&r.batches[0].pos, 4)[HEAD]) < 0.3);
        }
    }

    #[test]
    fn the_one_that_moved_the_longest_freezes_first() {
        let mut r = crowd(6, |_, _| 0.0, *backends().last().unwrap());
        r.most = 3;
        for i in 0..4 {
            r.shove(i, 1, Vec3::X * 50.0);
            r.step(DT);
        }
        assert_eq!(r.bodies.iter().map(|b| b.awake).collect::<Vec<_>>(), [false, true, true, true, false, false]);
    }

    /// Every instruction set and the twin in Rust do the same, before small differences grow.
    #[cfg(feature = "c-kernels")]
    #[test]
    fn all_of_them_agree() {
        use crate::game::kernels::Isa;
        let run = |isa: Option<Isa>| {
            let mut r = crowd(20, hills, Backend::Rust);
            if let Some(isa) = isa {
                r.use_isa(isa);
            }
            r.blast(Vec3::Y * 0.8, 15.0, 18.0);
            (0..20).for_each(|_| r.step(DT));
            (0..20).flat_map(|i| take(&r.batches[i / 8].pos, i % 8)).collect::<Vec<_>>()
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
                for (r, ms) in both.iter_mut().zip(&mut ms) {
                    let t = std::time::Instant::now();
                    if step % 30 == 0 {
                        r.blast(Vec3::new((step % 7) as f32 - 3.0, 0.3, (step % 5) as f32 - 2.0), 40.0, 25.0);
                    }
                    r.step(DT);
                    ms.push(t.elapsed().as_secs_f64() * 1e3);
                    assert_eq!(r.moving(), n);
                    // Nobody rests: what is measured is everybody moving.
                    r.bodies.iter_mut().for_each(|b| (b.age, b.slow_for) = (0.0, 0.0));
                }
            }
            both.iter().for_each(|r| check(r, "bench"));
            ms.iter_mut().for_each(|m| m.sort_by(f64::total_cmp));
            let at = |k: usize, share: usize| ms[k][360 * share / 100];
            println!("{n} ragdolls, blasts: Rust {:.3} ms (p99 {:.3}), C17 {:.3} ms (p99 {:.3}): {:.2} times faster", at(0, 50), at(0, 99), at(1, 50), at(1, 99), at(0, 50) / at(1, 50));
        }
    }
}
