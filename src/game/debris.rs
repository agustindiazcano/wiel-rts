//! Pieces of what breaks, on any map: they fly, bounce off the walls and come to rest in the solver of PHYSICS LAB
//! (`lab/solver.rs`), which here has a small fixed pool. Whatever stops leaves the solver and is only drawn, so with
//! nothing moving this costs nothing.

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{InstanceRaw, MeshIndex};

use crate::game::dice::dice;
use crate::game::ids::MeshId;
use crate::game::lab::solver::{Backend, Scene, Solver, CORNERS};
use crate::game::models::town::panels::{self, Stuff};
use crate::game::models::{city_meshes, terrain_height};
use crate::game::world::town::STEP;
use crate::game::world::World;

/// Pieces that move at once: in C17, in Rust, and in TOASTER.
const POOL: usize = if cfg!(feature = "c-kernels") { 96 } else { 48 };
const POOL_TOASTER: usize = 28;
/// Pieces that stay on the ground, and in TOASTER.
const STILL: usize = 320;
const STILL_TOASTER: usize = 90;
/// Boxes around them that the solver knows, and how often it looks for others.
const BOXES: usize = 240;
const LOOK: f32 = 0.2;
/// Whoever has not stopped by then stops anyway.
const LONGEST: f32 = 4.0;
/// Under this speed, meters per second, for this long, it is not moving.
const SLOW: f32 = 0.35;
const REST: f32 = 0.25;

struct Bit {
    half: Vec3,
    mesh: MeshIndex,
    col: [f32; 3],
    age: f32,
    slow: f32,
    was: Vec3,
}

struct Still {
    at: Vec3,
    instance: InstanceRaw,
    mesh: MeshIndex,
    radius: f32,
}

#[derive(Default)]
pub struct Debris {
    solver: Option<Box<Solver>>,
    /// In the order of the solver, which has eight spheres for each one.
    bits: Vec<Bit>,
    still: Vec<Still>,
    oldest: usize,
    look: f32,
    toaster: bool,
}

impl Debris {
    pub fn clear(&mut self) {
        // The next map has another ground
        self.solver = None;
        self.bits.clear();
        self.still.clear();
        self.oldest = 0;
    }

    pub fn set_mode(&mut self, toaster: bool) {
        self.toaster = toaster;
    }

    pub fn moving(&self) -> usize {
        self.bits.len()
    }

    pub fn resting(&self) -> usize {
        self.still.len()
    }

    /// How many pieces a panel leaves.
    pub fn share(&self) -> usize {
        if self.toaster { 3 } else { 6 }
    }

    /// Up to `n` pieces of a box around `at`, of `half` size, that leave with `push`.
    #[allow(clippy::too_many_arguments)]
    pub fn throw(&mut self, world: &World, at: Vec3, half: Vec3, stuff: Stuff, mat: u8, col: [f32; 3], push: Vec3, n: usize) {
        let pool = if self.toaster { POOL_TOASTER } else { POOL };
        if self.solver.is_none() {
            // Kept from here on: nothing else is reserved while playing
            let mut s = Solver::new(Scene { height: terrain_height, half: world.arena_half_size.min(200.0) + 4.0, boxes: Vec::with_capacity(BOXES + 8) }, POOL * CORNERS);
            s.set_backend(Backend::default());
            s.params.friction = s.params.friction.max(0.6);
            self.solver = Some(Box::new(s));
            self.bits.reserve(POOL);
            self.still.reserve(STILL);
        }
        let s = self.solver.as_mut().expect("just made");
        if self.bits.is_empty() {
            // Others may have changed since the last time
            s.scene.boxes.clear();
        }
        let mut rng = dice();
        for _ in 0..n.min(pool.saturating_sub(self.bits.len())) {
            let mut r = |lo: f32, hi: f32| rng.gen_range(lo..hi);
            let size = match stuff {
                Stuff::Wood => Vec3::new(r(0.05, 0.10), r(0.04, 0.06), r(0.25, 0.60)),
                Stuff::Metal => Vec3::new(r(0.12, 0.30), r(0.04, 0.06), r(0.15, 0.35)),
                Stuff::Soft => Vec3::new(r(0.08, 0.16), r(0.05, 0.10), r(0.08, 0.20)),
                _ => Vec3::new(r(0.10, 0.24), r(0.08, 0.17), r(0.10, 0.26)),
            };
            let place = at + Vec3::new(r(-0.8, 0.8), r(-0.8, 0.8), r(-0.8, 0.8)) * half;
            let place = place.max(Vec3::new(f32::MIN, terrain_height(place.x, place.z) + size.max_element(), f32::MIN));
            let turn = Quat::from_euler(glam::EulerRot::XYZ, r(-3.1, 3.1), r(-3.1, 3.1), r(-3.1, 3.1));
            let mass = (size.element_product() * 8.0 * stuff.density()).clamp(1.0, 60.0);
            let Some(i) = s.add_crate(place, size, turn, mass) else { break };
            let speed = push * r(0.5, 1.3) + Vec3::new(r(-1.6, 1.6), r(0.6, 3.2), r(-1.6, 1.6));
            s.shove(i, speed * mass, place + Vec3::new(r(-0.1, 0.1), r(-0.1, 0.1), r(-0.1, 0.1)));
            let k = r(0.75, 1.1);
            let mesh = MeshIndex(MeshId::ALL_COUNT + city_meshes::count() + panels::chunk(mat, i / CORNERS));
            self.bits.push(Bit { half: size, mesh, col: col.map(|c| c * k), age: 0.0, slow: 0.0, was: place });
            self.look = 0.0;
        }
    }

    pub fn update(&mut self, dt: f32, world: &World) {
        // The solver divides by the time of the step
        if self.bits.is_empty() || dt < 1e-4 {
            return;
        }
        let Some(s) = &mut self.solver else { return };
        self.look -= dt;
        if self.look <= 0.0 {
            self.look = LOOK;
            // What they may touch until the next time, never past the borders of the map
            let edge = Vec3::splat(s.scene.half);
            let (mut lo, mut hi) = (edge, -edge);
            for b in &self.bits {
                let at = b.was.clamp(-edge, edge);
                (lo, hi) = (lo.min(at), hi.max(at));
            }
            let (bits, boxes) = (&self.bits, &mut s.scene.boxes);
            boxes.clear();
            world.boxes_between(lo - 2.5, hi + 2.5, |c| {
                if boxes.len() < BOXES && bits.iter().any(|b| b.was.distance_squared(b.was.clamp(c.min, c.max)) < 2.5 * 2.5) {
                    boxes.push((c.min, c.max));
                }
            });
        }
        s.step(dt.min(1.0 / 30.0));
        let far = s.scene.half + 4.0;
        let mut done = false;
        for (k, b) in self.bits.iter_mut().enumerate() {
            let at = s.pose(k * CORNERS, 1.0).0;
            b.age += dt;
            b.slow = if at.distance_squared(b.was) < (SLOW * dt).powi(2) { b.slow + dt } else { 0.0 };
            b.was = at;
            if b.slow > REST || b.age > LONGEST || s.is_asleep(k * CORNERS) || !(at.abs().max_element() < far) {
                b.age = f32::INFINITY;
                done = true;
            }
        }
        if !done {
            return;
        }
        let most = if self.toaster { STILL_TOASTER } else { STILL };
        for (k, b) in self.bits.iter().enumerate().filter(|(_, b)| b.age.is_infinite() && b.was.abs().max_element() < far) {
            let (at, turn) = s.pose(k * CORNERS, 1.0);
            // One that got stuck in the air, between two panels, is not left there
            let r = b.half.length();
            let foot = at.y - r - 0.15;
            let on = |lo: &Vec3, hi: &Vec3| hi.y > foot && hi.y < at.y && at.x > lo.x - 0.1 && at.x < hi.x + 0.1 && at.z > lo.z - 0.1 && at.z < hi.z + 0.1;
            if foot > world.tread(Vec2::new(at.x, at.z), at.y - STEP, 1e3) && !s.scene.boxes.iter().any(|(lo, hi)| on(lo, hi)) {
                continue;
            }
            let still = Still { at, instance: instance(b, at, turn), mesh: b.mesh, radius: b.half.length() };
            if self.still.len() < most {
                self.still.push(still);
            } else {
                self.oldest = (self.oldest + 1) % self.still.len();
                self.still[self.oldest] = still;
            }
        }
        let bits = &self.bits;
        s.remove(|_, i| bits[i / CORNERS].age.is_infinite());
        self.bits.retain(|b| b.age.is_finite());
    }

    /// Takes away the pieces that rested on something that is not there any more, or that are under the rubble.
    pub fn forget(&mut self, gone: impl Fn(Vec3) -> bool) {
        self.still.retain(|s| !gone(s.at));
        self.oldest = 0;
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for s in &self.still {
            renderer.submit(s.mesh, s.instance, s.at, s.radius);
        }
        let Some(s) = &self.solver else { return };
        for (k, b) in self.bits.iter().enumerate() {
            let (at, turn) = s.pose(k * CORNERS, 1.0);
            renderer.submit(b.mesh, instance(b, at, turn), at, b.half.length());
        }
    }
}

fn instance(b: &Bit, at: Vec3, turn: Quat) -> InstanceRaw {
    InstanceRaw::new(Mat4::from_scale_rotation_translation(b.half * 2.1, turn, at), [b.col[0], b.col[1], b.col[2], 1.0])
}
