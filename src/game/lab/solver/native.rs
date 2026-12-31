//! The C17 backend of the solver: what `Solver` hands over to `wiel_engine::physics` in each step.

use glam::Vec3;

use super::super::water::Water;
use super::{Shape, Solver, BLAST_LIFT, BLAST_MAX_SPEED};
use wiel_engine::physics::{self, Blast, Bodies, Box3, Isa, Phys, Step, WellAt};

/// Its contacts keep their impulses, so it needs fewer passes over them than the other backend.
const SUBSTEPS: u32 = 4;
/// Side of a cell of the ground that is handed over, in meters.
const CELL: f32 = 0.5;

pub(super) struct Native {
    phys: Phys,
    isa: Isa,
    capacity: usize,
    /// Boxes that fit.
    room: usize,
    /// Ground and walls that C has, to notice when they are others.
    known: Option<(usize, f32)>,
    boxes: Vec<Box3>,
    heights: Vec<f32>,
    wells: Vec<WellAt>,
    share: Vec<f32>,
    kick: Vec<Vec3>,
}

impl Native {
    pub fn new(capacity: usize) -> Self {
        Self::with(capacity, physics::best_isa())
    }

    pub fn with(capacity: usize, isa: Isa) -> Self {
        let room = 256;
        Self {
            phys: Phys::new(capacity, room, isa),
            isa,
            capacity,
            room,
            known: None,
            boxes: Vec::with_capacity(room),
            heights: Vec::new(),
            wells: Vec::with_capacity(8),
            share: Vec::with_capacity(capacity),
            kick: Vec::with_capacity(capacity),
        }
    }

    pub fn reset(&mut self) {
        self.phys.reset();
    }

    /// Hands the ground and the boxes over, only when they change.
    fn see(&mut self, scene: &super::Scene) {
        let key = (scene.height as usize, scene.half);
        let same = self.boxes.len() == scene.boxes.len() && self.boxes.iter().zip(&scene.boxes).all(|(a, b)| (a.lo, a.hi) == *b);
        if self.known == Some(key) && same {
            return;
        }
        self.boxes.clear();
        self.boxes.extend(scene.boxes.iter().map(|&(lo, hi)| Box3 { lo, hi }));
        if self.boxes.len() > self.room {
            self.room = self.boxes.len().next_power_of_two();
            self.phys = Phys::new(self.capacity, self.room, self.isa);
        }
        let extent = (scene.half + 1.0).ceil();
        let side = (2.0 * extent / CELL) as usize + 1;
        let at = |k: usize| k as f32 * CELL - extent;
        // On the maps the boxes change with every wall that breaks, and the ground does not
        if self.known != Some(key) {
            self.heights.clear();
            self.heights.extend((0..side * side).map(|k| (scene.height)(at(k % side), at(k / side))));
        }
        assert!(self.phys.scene(&self.heights, side, extent, &self.boxes), "the lab is too big for the kernels");
        self.known = Some(key);
    }
}

impl Solver {
    #[cfg(test)]
    pub(super) fn use_isa(&mut self, isa: Isa) {
        self.native = Some(Box::new(Native::with(self.capacity, isa)));
    }

    pub(super) fn step_native(&mut self, dt: f32) {
        let Some(mut native) = self.native.take() else { return };
        native.see(&self.scene);
        if let Some(w) = &mut self.water {
            w.advance(dt);
        }
        self.shoot_geysers();
        native.wells.clear();
        native.wells.extend(self.wells.iter().map(|w| WellAt { at: w.at, strength: w.strength, reach: w.reach }));
        let water = self.water.as_ref().map(Water::shape);
        let p = &self.params;
        let step = Step {
            dt,
            substeps: SUBSTEPS,
            gravity: p.gravity,
            friction: p.friction,
            rolling: p.rolling,
            air_drag: p.air_drag,
            rest_speed: p.rest_speed,
            sleep_speed: p.sleep_speed,
            sleep: p.sleep,
            half: self.scene.half,
            walker: self.walker,
            wells: &native.wells,
            water: water.as_ref(),
        };
        let bodies = Bodies {
            pos: &mut self.pos,
            vel: &mut self.vel,
            omega: &mut self.omega,
            rot: &mut self.rot,
            anchor: &mut self.anchor,
            arm: &self.arm,
            radius: &self.radius,
            volume: &self.volume,
            inv_mass: &self.inv_mass,
            bounciness: &self.bounciness,
            owner: &self.owner,
            slow_for: &mut self.slow_for,
            sunk: &mut self.sunk,
            asleep: &mut self.asleep,
            fresh: &mut self.fresh,
            any_fresh: &mut self.any_fresh,
        };
        native.phys.step(&step, bodies);
        self.native = Some(native);
    }

    pub(super) fn blast_native(&mut self, at: Vec3, reach: f32) {
        let Some(mut native) = self.native.take() else { return };
        native.share.clear();
        // The spheres of a box share the impulse of the whole.
        native.share.extend(self.inv_mass.iter().zip(&self.shape).map(|(w, s)| if *s == Shape::Ball { *w } else { w / super::CORNERS as f32 }));
        native.kick.clear();
        native.kick.resize(self.pos.len(), Vec3::ZERO);
        let blast = Blast { at, reach, power: self.params.blast_power, lift: BLAST_LIFT, max_speed: BLAST_MAX_SPEED };
        physics::blast(&self.pos, &native.share, blast, &mut native.kick);
        for i in 0..self.pos.len() {
            if native.kick[i] != Vec3::ZERO {
                self.wake(i);
                self.vel[i] += native.kick[i];
            }
        }
        self.native = Some(native);
    }
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::super::{Backend, Params, Scene};
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// Whatever processor plays, piles hold.
    #[test]
    fn every_instruction_set_holds_a_tower() {
        for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2] {
            let mut s = Solver::new(Scene { height: |_, _| 0.0, half: 20.0, boxes: Vec::new() }, 200);
            s.use_isa(isa);
            s.params = Params { sleep: false, ..Params::default() };
            let tops: Vec<usize> = (0..8).map(|k| s.add_crate(Vec3::new(0.0, 0.5 + k as f32, 0.0), Vec3::splat(0.5), Quat::IDENTITY, 25.0).unwrap()).collect();
            let ball = s.add_ball(Vec3::new(5.0, 6.0, 0.0), Vec3::X * 2.0, 0.4, 6.0).unwrap();
            (0..300).for_each(|_| s.step(DT));
            let top = s.pose(tops[7], 1.0).0;
            assert!(top.distance(Vec3::Y * 7.5) < 0.02, "{isa:?}: {top}");
            assert!((s.pos[ball].y - 0.4).abs() < 0.01 && s.pos[ball].x > 7.0, "{isa:?}: {}", s.pos[ball]);
        }
    }

    /// The tree finds the same boxes as looking at all of them, also when there are more than fit
    /// at first.
    #[test]
    fn balls_rest_on_the_box_under_them() {
        let top = |k: usize| 0.5 + (k * 7 % 5) as f32 * 0.6;
        let place = |k: usize| Vec3::new((k % 20) as f32 * 2.5 - 24.0, 0.0, (k / 20) as f32 * 2.5 - 24.0);
        let boxes = (0..400).map(|k| (place(k) - Vec3::new(0.8, 0.0, 0.8), place(k) + Vec3::new(0.8, top(k), 0.8))).collect();
        let mut s = Solver::new(Scene { height: |_, _| 0.0, half: 40.0, boxes }, 500);
        assert!(s.set_backend(Backend::C17));
        for k in 0..400 {
            s.add_ball(place(k) + Vec3::Y * (top(k) + 1.0), Vec3::ZERO, 0.4, 6.0).unwrap();
        }
        (0..240).for_each(|_| s.step(DT));
        for k in 0..400 {
            let p = s.pos[k];
            assert!(p.distance(place(k) + Vec3::Y * (top(k) + 0.4)) < 0.02, "{k}: {p}");
        }
        assert_eq!(s.census(), (400, 400));
    }

    /// Boards and plates, much longer than thick, tumble and stop.
    #[test]
    fn flat_boxes_do_not_spin_up() {
        for isa in [Isa::Scalar, Isa::Sse2, Isa::Avx2] {
            let mut s = Solver::new(Scene { height: |_, _| 0.0, half: 40.0, boxes: Vec::new() }, 30 * 8);
            s.use_isa(isa);
            for k in 0..30 {
                let half = [Vec3::new(0.06, 0.04, 0.55), Vec3::new(0.30, 0.04, 0.30), Vec3::new(0.10, 0.17, 0.24)][k % 3];
                let turn = Quat::from_euler(glam::EulerRot::XYZ, k as f32 * 0.7, k as f32 * 1.3, 0.4);
                let i = s.add_crate(Vec3::new((k % 6) as f32 * 1.6, 1.5, (k / 6) as f32 * 1.6), half, turn, 8.0).unwrap();
                s.shove(i, Vec3::new(30.0, 20.0, -25.0), s.pose(i, 1.0).0 + Vec3::splat(0.1));
            }
            let mut fastest = 0.0f32;
            for t in 0..360 {
                s.step(DT);
                if t > 180 {
                    fastest = s.vel.iter().fold(fastest, |m, v| m.max(v.length()));
                }
            }
            assert!(fastest < 3.0, "{isa:?}: {fastest} m/s");
            assert!(s.pos.iter().all(|p| p.y > 0.0 && p.y < 1.5));
        }
    }

    #[test]
    fn a_blast_throws_as_in_rust() {
        let build = |b: Backend| {
            let mut s = Solver::new(Scene { height: |_, _| 0.0, half: 40.0, boxes: Vec::new() }, 500);
            assert!(s.set_backend(b));
            for k in 0..60 {
                s.add_ball(Vec3::new(k as f32 * 0.3 - 6.0, 1.0, k as f32 % 7.0), Vec3::ZERO, 0.4, 6.0);
            }
            s.add_crate(Vec3::new(1.0, 1.0, -2.0), Vec3::splat(0.5), Quat::IDENTITY, 12.0);
            s.blast(Vec3::new(0.0, 0.3, 0.0), 8.0);
            s.vel
        };
        for (a, b) in build(Backend::Rust).iter().zip(build(Backend::C17)) {
            assert!(a.distance(b) < 1e-3 * (1.0 + a.length()), "{a} and {b}");
        }
    }
}
