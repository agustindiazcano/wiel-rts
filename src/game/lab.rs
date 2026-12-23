//! PHYSICS LAB: the map where the experimental physics of `solver` is tried out. The rest of the
//! game does not use it.

pub mod solver;

use std::fmt::Write;
use std::time::Instant;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use solver::{Scene, Shape, Solver, Well};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::models::lab::{height, RAMP_TOP};
use crate::game::world::World;

/// Spheres that fit in the lab (a crate takes 8).
const CAPACITY: usize = 2400;
const STEP: f32 = 1.0 / 60.0;
/// More than this behind and the lab slows down instead of catching up.
const MAX_STEPS: u32 = 3;
/// Time for physics in a frame. Past it, the lab goes in slow motion instead of dragging the game.
const BUDGET_MS: f32 = 12.0;
const BALL: f32 = 0.4;
const BALL_MASS: f32 = 6.0;
const CRATE_MASS: f32 = 12.0;
const BLAST_REACH: f32 = 15.0;
/// Impulse of a bullet, per point of damage.
const BULLET: f32 = 0.9;

/// Chamber without air or flat gravity, with a well in the middle.
pub const CHAMBER: Well = Well { at: Vec3::new(26.0, 11.0, 12.0), strength: 90.0, reach: 9.5 };
const CRATES_AT: Vec2 = Vec2::new(0.0, 14.0);
const BALLS_AT: Vec2 = Vec2::new(10.0, 27.0);
const GRAVITIES: [(f32, &str); 3] = [(20.0, "GAME"), (3.3, "MOON"), (0.0, "ZERO")];

pub struct Lab {
    solver: Solver,
    pub active: bool,
    behind: f32,
    /// Counts what was added, to spread it without repeating places.
    added: u32,
    gravity: usize,
    ice: bool,
    /// Cost of a step, smoothed.
    pub step_ms: f32,
}

impl Default for Lab {
    fn default() -> Self {
        Self {
            solver: Solver::new(Scene { height, half: 1.0, boxes: Vec::new() }, CAPACITY),
            active: false,
            behind: 0.0,
            added: 0,
            gravity: 0,
            ice: false,
            step_ms: 0.0,
        }
    }
}

impl Lab {
    /// Sets every experiment up again, or empties the lab on the other maps.
    pub fn reset(&mut self, world: &World) {
        self.active = world.map_id == MapId::PhysicsLab;
        self.solver.clear();
        self.solver.wells.clear();
        self.solver.walker = None;
        self.behind = 0.0;
        self.added = 0;
        if !self.active {
            return;
        }
        self.solver.scene.half = world.arena_half_size - 1.0;
        self.solver.scene.boxes.clear();
        self.solver.scene.boxes.extend(world.props.iter().filter_map(|p| p.collider).map(|c| (c.min, c.max)));
        self.solver.wells.push(CHAMBER);

        for layer in 0..5 {
            for (x, z) in square(5 - layer, 1.0) {
                let at = Vec3::new(CRATES_AT.x + x, 0.5 + layer as f32, CRATES_AT.y + z);
                self.solver.add_crate(at, Vec3::splat(0.5), Quat::IDENTITY, CRATE_MASS);
            }
        }
        for layer in 0..6 {
            for (x, z) in square(6 - layer, 2.0 * BALL) {
                let y = BALL + layer as f32 * BALL * std::f32::consts::SQRT_2;
                self.solver.add_ball(Vec3::new(BALLS_AT.x + x, y, BALLS_AT.y + z), Vec3::ZERO, BALL, BALL_MASS);
            }
        }
        self.load_ramp(true);
        for _ in 0..12 {
            self.launch();
        }
    }

    /// Balls and crates at the top of the ramp. Crates only slide on ice.
    fn load_ramp(&mut self, crates: bool) {
        let x = RAMP_TOP + 1.5;
        for k in 0..6 {
            self.solver.add_ball(Vec3::new(x, height(x, 0.0) + 0.5, k as f32 - 0.5), Vec3::ZERO, BALL, BALL_MASS);
        }
        let tilt = Quat::from_rotation_z(((height(x + 1.0, 0.0) - height(x, 0.0)) / 1.0).atan());
        for k in 0..if crates { 3 } else { 0 } {
            self.solver.add_crate(Vec3::new(x, height(x, 0.0) + 0.53, 7.0 + k as f32 * 1.4), Vec3::splat(0.5), tilt, CRATE_MASS);
        }
    }

    /// A ball in a circular orbit. There are four rings, each with its radius and plane, so the
    /// first ones do not meet.
    pub fn launch(&mut self) {
        let (ring, k) = ((self.added % 4) as f32, (self.added / 4) as f32);
        self.added += 1;
        let d = 3.0 + ring * 1.4;
        let plane = Quat::from_euler(EulerRot::YXZ, ring * 1.3, 0.25 + ring * 0.35, 0.0) * Quat::from_rotation_y(k * 2.399_963);
        self.solver.add_ball(CHAMBER.at + plane * Vec3::X * d, plane * Vec3::Z * CHAMBER.orbit_speed(d), 0.3, 2.5);
    }

    /// Balls in a spiral over `at`. Returns how many fitted.
    pub fn rain(&mut self, at: Vec2, n: usize) -> usize {
        (0..n)
            .take_while(|&k| {
                let p = at + Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 0.75;
                self.solver.add_ball(Vec3::new(p.x, height(p.x, p.y) + 9.0 + k as f32 * 0.05, p.y), Vec3::ZERO, BALL, BALL_MASS).is_some()
            })
            .count()
    }

    pub fn drop_crates(&mut self, at: Vec2, n: usize) -> usize {
        (0..n)
            .take_while(|&k| {
                let p = at + Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 1.3;
                let turn = Quat::from_euler(EulerRot::YXZ, k as f32, k as f32 * 0.7, k as f32 * 0.4);
                self.solver.add_crate(Vec3::new(p.x, height(p.x, p.y) + 7.0 + k as f32 * 0.4, p.y), Vec3::splat(0.5), turn, CRATE_MASS).is_some()
            })
            .count()
    }

    pub fn blast(&mut self, at: Vec3) {
        if self.active {
            self.solver.blast(at, BLAST_REACH);
        }
    }

    /// Where a bullet meets a body, which takes the hit.
    pub fn shoot(&mut self, origin: Vec3, dir: Vec3, range: f32, damage: f32) -> Option<Vec3> {
        if !self.active {
            return None;
        }
        let (t, i) = self.solver.trace(origin, dir, range)?;
        let at = origin + dir * t;
        self.solver.shove(i, dir * damage * BULLET, at);
        Some(at)
    }

    pub fn set_gravity(&mut self, g: f32) {
        self.solver.params.gravity = g;
    }

    pub fn set_sleep(&mut self, on: bool) {
        self.solver.params.sleep = on;
    }

    pub fn set_ice(&mut self, on: bool) {
        self.ice = on;
        self.solver.params.friction = if on { 0.04 } else { 0.8 };
        self.solver.wake_all();
    }

    /// Bodies, how many sleep, and spheres in use.
    pub fn census(&self) -> (usize, usize, usize) {
        let (n, asleep) = self.solver.census();
        (n, asleep, self.solver.len())
    }

    /// Keys of the lab. `aim` is what the cursor or the sights point at. Returns where something blew up.
    pub fn controls(&mut self, input: &InputState, aim: Option<Vec2>) -> Option<Vec3> {
        let hit = |k| input.is_key_just_pressed(k);
        let spot = aim.unwrap_or(Vec2::ZERO);
        if hit(KeyCode::KeyP) {
            self.rain(spot, 100);
        }
        if hit(KeyCode::KeyO) {
            self.drop_crates(spot, 12);
        }
        if hit(KeyCode::KeyL) {
            self.load_ramp(false);
        }
        if hit(KeyCode::KeyU) {
            self.launch();
        }
        if hit(KeyCode::KeyN) {
            self.gravity = (self.gravity + 1) % GRAVITIES.len();
            self.set_gravity(GRAVITIES[self.gravity].0);
        }
        if hit(KeyCode::KeyY) {
            self.set_ice(!self.ice);
        }
        if hit(KeyCode::KeyI) {
            self.set_sleep(!self.solver.params.sleep);
        }
        (hit(KeyCode::KeyK) && aim.is_some()).then(|| Vec3::new(spot.x, height(spot.x, spot.y) + 0.3, spot.y))
    }

    pub fn update(&mut self, dt: f32, walker: Option<(Vec3, f32)>) {
        if !self.active {
            return;
        }
        self.solver.walker = walker;
        self.behind = (self.behind + dt).min(STEP * MAX_STEPS as f32);
        let mut spent = 0.0;
        while self.behind >= STEP {
            self.behind -= STEP;
            let start = Instant::now();
            self.solver.step(STEP);
            let ms = start.elapsed().as_secs_f32() * 1e3;
            self.step_ms += (ms - self.step_ms) * 0.05;
            spent += ms;
            if spent > BUDGET_MS {
                self.behind = self.behind.min(STEP * 0.99);
            }
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }
        let k = self.behind / STEP;
        for i in self.solver.bodies() {
            let (at, rot) = self.solver.pose(i, k);
            let asleep = self.solver.is_asleep(i);
            if self.solver.shape(i) == Shape::Ball {
                let r = self.solver.radius[i];
                let tint = if asleep { [0.42, 0.52, 0.66, 1.0] } else { [1.0, 0.72, 0.36, 1.0] };
                renderer.submit(MeshId::LabBall, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::splat(r), rot, at), tint), at, r);
            } else {
                let tint = if asleep { [0.62, 0.74, 0.92, 1.0] } else { [1.0, 0.94, 0.82, 1.0] };
                renderer.submit(MeshId::LabCrate, InstanceRaw::new(Mat4::from_rotation_translation(rot, at), tint), at, 0.9);
            }
        }
        // The chamber: its core and three hoops at the edge
        let core = Mat4::from_scale_rotation_translation(Vec3::splat(0.55), Quat::IDENTITY, CHAMBER.at);
        renderer.submit(MeshId::LabBall, InstanceRaw::new(core, [0.45, 0.80, 1.0, 2.6]), CHAMBER.at, 0.6);
        renderer.push_point_light(CHAMBER.at, 12.0, [0.35, 0.7, 1.0], 2.6);
        for turn in [Quat::IDENTITY, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)] {
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(CHAMBER.reach), turn, CHAMBER.at);
            renderer.submit(MeshId::LabHoop, InstanceRaw::new(m, [0.30, 0.62, 0.85, 1.6]), CHAMBER.at, CHAMBER.reach);
        }
    }

    pub fn render_hud(&self, renderer: &mut Renderer) {
        let (n, asleep, spheres) = self.census();
        let p = &self.solver.params;
        let mut text = StackText::<96>::new();
        let _ = write!(text, "BODIES {n}   ASLEEP {asleep}   ROOM {}%   STEP {:.2} MS", 100 - spheres * 100 / CAPACITY, self.step_ms);
        draw_text_centered(renderer, "PHYSICS LAB", 0.5, 0.085, 0.0080, 0.020, [0.45, 0.85, 1.0, 0.9]);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0062, 0.016, [0.84, 0.90, 0.94, 0.9]);
        let mut text = StackText::<96>::new();
        let on = |v| if v { "ON" } else { "OFF" };
        let _ = write!(text, "N GRAVITY {:.1}   Y ICE {}   I SLEEP {}", p.gravity, on(self.ice), on(p.sleep));
        draw_text_centered(renderer, text.as_str(), 0.5, 0.140, 0.0062, 0.016, [0.95, 0.80, 0.46, 0.92]);
        draw_text_centered(renderer, "K BLAST   P BALLS   O CRATES   L RAMP   U ORBIT   T RESET", 0.5, 0.928, 0.0062, 0.016, [0.62, 0.84, 0.98, 0.9]);
    }
}

/// Centers of a `side` x `side` layer.
fn square(side: usize, step: f32) -> impl Iterator<Item = (f32, f32)> {
    let c = move |v: usize| (v as f32 - (side - 1) as f32 * 0.5) * step;
    (0..side * side).map(move |k| (c(k % side), c(k / side)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    fn lab() -> Lab {
        set_ground_profile(GroundProfile::Lab);
        let mut lab = Lab::default();
        lab.reset(&World::generate(MapId::PhysicsLab));
        lab
    }

    fn run(lab: &mut Lab, seconds: f32) {
        (0..(seconds * 60.0) as usize).for_each(|_| lab.update(STEP * 1.0001, None));
    }

    #[test]
    fn the_experiments_start_as_planned() {
        let mut lab = lab();
        let (n, ..) = lab.census();
        assert_eq!(n, 55 + 91 + 9 + 12);
        run(&mut lab, 6.0);
        let bodies: Vec<Vec3> = lab.solver.bodies().map(|i| lab.solver.pose(i, 1.0).0).collect();
        // Both pyramids still stand
        assert!(bodies[54].y > 4.48, "crates {}", bodies[54]);
        assert!(bodies[54 + 91].y > BALL * 7.95, "balls {}", bodies[54 + 91]);
        // Six balls came down the ramp, three crates did not
        assert!(bodies[146..152].iter().all(|p| p.y < 0.5), "{:?}", &bodies[146..152]);
        assert!(bodies[152..155].iter().all(|p| p.y > 3.0), "{:?}", &bodies[152..155]);
        // The orbits stay in the chamber
        assert!(bodies[155..].iter().all(|p| p.distance(CHAMBER.at) < CHAMBER.reach), "{:?}", &bodies[155..]);
        lab.set_ice(true);
        run(&mut lab, 5.0);
        assert!(lab.solver.bodies().skip(152).take(3).all(|i| lab.solver.pose(i, 1.0).0.y < 1.5));
    }

    #[test]
    fn it_fills_up_and_empties() {
        let mut lab = lab();
        assert!(lab.rain(Vec2::ZERO, 100) == 100 && lab.drop_crates(Vec2::ZERO, 12) == 12);
        while lab.rain(Vec2::ZERO, 100) == 100 {}
        assert_eq!((lab.census().2, lab.drop_crates(Vec2::ZERO, 1)), (CAPACITY, 0));
        run(&mut lab, 0.2);
        set_ground_profile(GroundProfile::Rolling);
        lab.reset(&World::generate(MapId::EarthOutpost));
        assert!(!lab.active && lab.census().2 == 0 && lab.shoot(Vec3::Y, Vec3::X, 50.0, 10.0).is_none());
    }

    #[test]
    fn bullets_and_the_player_push() {
        let mut lab = lab();
        run(&mut lab, 1.0);
        let apex = |l: &Lab| l.solver.pose(l.solver.bodies().nth(54).unwrap(), 1.0).0;
        let from = apex(&lab);
        assert!(lab.shoot(from - Vec3::Z * 10.0, Vec3::Z, 50.0, 120.0).is_some());
        run(&mut lab, 1.0);
        assert!(apex(&lab).z > from.z + 0.05);
        // Through a corner of the pyramid, on foot
        let corner = lab.solver.pose(0, 1.0).0;
        for k in 0..90 {
            lab.update(STEP * 1.0001, Some((Vec3::new(corner.x, 0.0, corner.z - 2.0 + k as f32 * 0.04), 0.42)));
        }
        assert!(lab.solver.pose(0, 1.0).0.distance(corner) > 0.3);
    }
}
