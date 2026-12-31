//! PHYSICS LAB and WATER LAB: the maps where the experimental physics of `solver` and `water` is
//! tried out. The rest of the game does not use it.

pub mod solver;
pub mod stations;
pub mod water;

use std::fmt::Write;
use std::time::Instant;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use stations::{Desks, BUTTON, DESKS};
use stations::Action;
use solver::{Backend, Params, Scene, Shape, Solver, Well};
use water::{Style, Water};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::input::InputState;
use wiel_engine::physics::space::{SpaceFleet, SpaceParams, SpaceWell};
use wiel_engine::renderer::Renderer;
use wiel_engine::sea::Sea;
use wiel_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::limp::Frames;
use crate::game::models::lab::{height, RAMP_TOP};
use crate::game::models::water_lab;
use crate::game::ragdoll::{Land, Ragdolls};
use crate::game::world::World;

/// Spheres that fit in the lab (a crate takes 8).
const CAPACITY: usize = 2400;
const STEP: f32 = 1.0 / 60.0;
/// Speed of time in slow motion.
const SLOW: f32 = 0.2;
/// More than this behind and the lab slows down instead of catching up.
const MAX_STEPS: u32 = 3;
/// Time for physics in a frame. Past it, the lab goes in slow motion instead of dragging the game.
const BUDGET_MS: f32 = 12.0;
const BALL: f32 = 0.4;
const BALL_MASS: f32 = 6.0;
const CRATE_MASS: f32 = 12.0;
/// Reach of the hand to a button, and of somebody seen from outside to their desk.
const HAND: f32 = 3.0;
const NEAR_DESK: f32 = 5.0;
const BLAST_REACH: f32 = 15.0;
/// People that fit in the lab, and the speed that a blast gives them at one meter.
const PEOPLE: usize = 96;
const THROW: f32 = 26.0;
/// Impulse of a bullet, per point of damage.
const BULLET: f32 = 0.9;

/// Chamber without air or flat gravity, with a well in the middle.
pub const CHAMBER: Well = Well { at: Vec3::new(26.0, 11.0, 12.0), strength: 90.0, reach: 9.5 };
const CRATES_AT: Vec2 = Vec2::new(0.0, 14.0);
const BALLS_AT: Vec2 = Vec2::new(10.0, 27.0);
const GRAVITIES: [(f32, &str); 3] = [(20.0, "GAME"), (3.3, "MOON"), (0.0, "ZERO")];

/// Name, density in kg per cubic meter and color.
const MATERIALS: [(&str, f32, [f32; 3]); 5] = [
    ("CORK", 240.0, [1.0, 0.74, 0.42]),
    ("WOOD", 600.0, [0.86, 0.46, 0.22]),
    ("ICE", 917.0, [0.66, 0.92, 1.0]),
    ("STONE", 2600.0, [0.50, 0.50, 0.52]),
    ("IRON", 7870.0, [0.24, 0.25, 0.30]),
];
const WET_BALL: f32 = 0.45;
pub const WHIRLPOOL_AT: Vec2 = Vec2::new(16.0, -14.0);
const WHIRLPOOL: (f32, f32) = (4.5, 4.5);
/// Diaz-Cano's at strength 0.4: deep enough for its geyser.
const GOLDEN_WHIRLPOOL: (f32, f32) = (5.0, 6.4);
const SEAS: [(f32, &str); 3] = [(0.0, "CALM"), (0.16, "SWELL"), (0.42, "STORM")];
const CURRENTS: [f32; 3] = [0.0, 1.0, 2.5];

impl Land for Scene {
    fn height(&self, x: f32, z: f32, _: f32) -> f32 {
        (self.height)(x, z)
    }

    fn boxes(&self, _: Vec3, _: Vec3, f: &mut dyn FnMut(Vec3, Vec3)) {
        self.boxes.iter().for_each(|b| f(b.0, b.1));
    }

    fn half(&self) -> f32 {
        self.half
    }
}

pub struct Lab {
    solver: Solver,
    pub active: bool,
    behind: f32,
    /// Counts what was added, to spread it without repeating places.
    added: u32,
    gravity: usize,
    ice: bool,
    waves: usize,
    current: usize,
    style: Style,
    /// Buttons of the stations.
    pub desks: Desks,
    pub ragdolls: Ragdolls,
    /// Joints of who stands in the station of the ragdolls.
    frames: Frames,
    /// Times the usual one, for the explosion that comes.
    blast_scale: f32,
    /// Cost of a step, smoothed.
    pub step_ms: f32,
    /// 6-DoF Zero-G / tunable-gravity spacecraft fleet (Diaz-Cano Tech. 8 + Inverse-Archimedes 3D).
    pub fleet: SpaceFleet,
    arena: bool,
    pub space_params: SpaceParams,
}

impl Default for Lab {
    fn default() -> Self {
        let mut solver = Solver::new(Scene { height, half: 1.0, boxes: Vec::new() }, CAPACITY);
        solver.set_backend(Backend::default());
        Self {
            solver,
            active: false,
            behind: 0.0,
            added: 0,
            gravity: 0,
            ice: false,
            waves: 1,
            current: 0,
            style: Style::Standard,
            desks: Desks::default(),
            ragdolls: Ragdolls::new(PEOPLE, PEOPLE),
            frames: Frames::default(),
            blast_scale: 1.0,
            step_ms: 0.0,
            arena: false,
            fleet: SpaceFleet::with_capacity(256),
            space_params: SpaceParams { bounds_half: 180.0, ..SpaceParams::default() },
        }
    }
}

impl Lab {
    /// The soldiers are drawn with other joints: who still stands is made again.
    pub fn dress(&mut self, frames: &Frames) {
        self.frames = frames.clone();
        if self.active && !self.wet() && self.ragdolls.len() > 0 && self.ragdolls.standing() == self.ragdolls.len() {
            let n = self.ragdolls.len();
            self.ragdolls.clear();
            self.stand(n);
        }
    }

    /// Sets every experiment up again, or empties the lab on the other maps.
    pub fn reset(&mut self, world: &World) {
        self.active = matches!(world.map_id, MapId::PhysicsLab | MapId::WaterLab);
        let wet = world.map_id == MapId::WaterLab;
        if wet != self.wet() {
            // Each lab starts with its own settings.
            self.solver.params = Params::default();
            (self.gravity, self.ice) = (0, false);
        }
        self.solver.water = None;
        self.solver.clear();
        self.ragdolls.clear();
        self.clear_fleet();
        self.solver.wells.clear();
        self.solver.walker = None;
        self.behind = 0.0;
        self.added = 0;
        self.desks = Desks::default();
        if !self.active {
            return;
        }
        self.solver.scene.half = world.arena_half_size - 1.0;
        self.solver.scene.boxes.clear();
        self.solver.scene.boxes.extend(world.fixed().map(|c| (c.min, c.max)));
        if wet {
            self.fill_basin();
            return;
        }
        self.solver.scene.height = height;
        self.solver.wells.push(CHAMBER);
        self.ragdolls.set_backend(self.solver.backend());
        self.reset_all();
    }

    fn build_pyramids(&mut self) {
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
    }

    fn fill_basin(&mut self) {
        let s = &mut self.solver;
        s.scene.height = water_lab::height;
        s.params.gravity = water::GRAVITY;
        // Iron weighs a ton: softer contacts would let it sink into the floor.
        s.params.stiffness = 2.0e6;
        s.params.blast_power = 2500.0;
        s.water = Some(Water::new(self.style));
        self.set_waves(SEAS[self.waves].0);
        self.set_current(Vec2::X * CURRENTS[self.current]);
        self.set_whirlpool(Some(WHIRLPOOL_AT));
        for m in 0..MATERIALS.len() {
            let z = 14.0 - m as f32 * 3.4;
            self.add_material(m, Vec2::new(-9.0, z), 1.5, false);
            self.add_material(m, Vec2::new(-6.5, z), 1.5, true);
        }
        // A stack of wood to see it turn over
        for (x, z) in square(3, 1.02) {
            self.solver.add_crate(Vec3::new(9.0 + x, 0.4, 3.0 + z), Vec3::splat(0.5), Quat::IDENTITY, MATERIALS[1].1);
        }
        for (x, z) in square(2, 1.02) {
            self.solver.add_crate(Vec3::new(9.0 + x, 1.41, 3.0 + z), Vec3::splat(0.5), Quat::IDENTITY, MATERIALS[1].1);
        }
    }

    /// A ball or a block of a material, `up` meters over the water or the ground.
    fn add_material(&mut self, m: usize, at: Vec2, up: f32, ball: bool) -> Option<usize> {
        let density = MATERIALS[m].1;
        let at = Vec3::new(at.x, (self.solver.scene.height)(at.x, at.y).max(0.0) + up, at.y);
        if ball {
            self.solver.add_ball(at, Vec3::ZERO, WET_BALL, density * 4.0 / 3.0 * std::f32::consts::PI * WET_BALL.powi(3))
        } else {
            self.solver.add_crate(at, Vec3::splat(0.5), Quat::from_rotation_y(at.z), density)
        }
    }

    /// Whether this is the lab with water.
    pub fn wet(&self) -> bool {
        self.solver.water.is_some()
    }

    /// Surface to draw, between the last two steps like the bodies.
    pub fn sea(&self) -> Option<Sea> {
        let water = self.solver.water.as_ref()?;
        Some(water.sea_ago(STEP - self.behind))
    }

    /// Height of the tallest wave in meters.
    pub fn set_waves(&mut self, height: f32) {
        if let Some(w) = &mut self.solver.water {
            w.target_level = height.clamp(0.0, 1.0);
        }
    }

    pub fn set_current(&mut self, flow: Vec2) {
        if let Some(w) = &mut self.solver.water {
            w.current = flow.clamp_length_max(6.0);
        }
    }

    /// Changes the formulas of the water and keeps what floats in it.
    pub fn set_style(&mut self, style: Style) {
        self.style = style;
        let Some(w) = &mut self.solver.water else { return };
        w.restyle(style);
        if w.target_depth > 0.0 {
            let at = w.sea.whirlpools[0].at;
            self.set_whirlpool(Some(at));
        }
    }

    /// Opens the whirlpool at a point, or closes it.
    pub fn set_whirlpool(&mut self, at: Option<Vec2>) {
        if let Some(w) = &mut self.solver.water {
            let (radius, depth) = if w.style() == Style::Standard { WHIRLPOOL } else { GOLDEN_WHIRLPOOL };
            w.target_depth = if at.is_some() { depth } else { 0.0 };
            if let Some(at) = at {
                (w.sea.whirlpools[0].at, w.sea.whirlpools[0].radius) = (at, radius);
            }
        }
    }

    /// Rows of balls and of crates at the top of the ramp, one behind the other. Crates only slide on ice.
    fn load_ramp(&mut self, rows: usize, balls: bool, crates: bool) {
        for row in 0..rows {
            let x = RAMP_TOP + 1.5 + row as f32 * 1.2;
            for k in 0..if balls { 6 } else { 0 } {
                self.solver.add_ball(Vec3::new(x, height(x, 0.0) + 0.5, k as f32 - 0.5), Vec3::ZERO, BALL, BALL_MASS);
            }
            let tilt = Quat::from_rotation_z((height(x + 1.0, 0.0) - height(x, 0.0)).atan());
            for k in 0..if crates { 3 } else { 0 } {
                self.solver.add_crate(Vec3::new(x, height(x, 0.0) + 0.53, 7.0 + k as f32 * 1.4), Vec3::splat(0.5), tilt, CRATE_MASS);
            }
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
        if self.wet() {
            return self.scatter(at, n, true);
        }
        (0..n)
            .take_while(|&k| {
                let p = at + Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 0.75;
                self.solver.add_ball(Vec3::new(p.x, height(p.x, p.y) + 9.0 + k as f32 * 0.05, p.y), Vec3::ZERO, BALL, BALL_MASS).is_some()
            })
            .count()
    }

    /// One of each material after another, falling into the water.
    fn scatter(&mut self, at: Vec2, n: usize, balls: bool) -> usize {
        (0..n)
            .take_while(|&k| {
                let p = at + Vec2::from_angle(k as f32 * 2.399_963) * ((k as f32).sqrt() * 1.2);
                let p = p.clamp(Vec2::splat(-42.0), Vec2::splat(42.0));
                self.add_material(k % MATERIALS.len(), p, 4.0 + k as f32 * 0.12, balls).is_some()
            })
            .count()
    }

    pub fn drop_crates(&mut self, at: Vec2, n: usize) -> usize {
        if self.wet() {
            return self.scatter(at, n, false);
        }
        (0..n)
            .take_while(|&k| {
                let p = at + Vec2::from_angle(k as f32 * 2.399_963) * (k as f32).sqrt() * 1.3;
                let turn = Quat::from_euler(EulerRot::YXZ, k as f32, k as f32 * 0.7, k as f32 * 0.4);
                self.solver.add_crate(Vec3::new(p.x, height(p.x, p.y) + 7.0 + k as f32 * 0.4, p.y), Vec3::splat(0.5), turn, CRATE_MASS).is_some()
            })
            .count()
    }

    /// Where a bullet meets a body or a button, which takes the hit.
    pub fn shoot(&mut self, origin: Vec3, dir: Vec3, range: f32, damage: f32) -> Option<Vec3> {
        if !self.active {
            return None;
        }
        // The desk is right behind its buttons.
        let button = (!self.wet()).then(|| stations::aimed(origin, dir, range)).flatten();
        let body = self.solver.trace(origin, dir, button.map_or(range, |b| b.0));
        if let (Some((t, desk, action)), None) = (button, body) {
            self.press(desk, action);
            return Some(origin + dir * t);
        }
        if let Some((t, i, part)) = self.ragdolls.trace(origin, dir, body.map_or(range, |b| b.0)) {
            self.ragdolls.shove(i, part, dir * damage * BULLET);
            return Some(origin + dir * t);
        }
        let (t, i) = body?;
        let at = origin + dir * t;
        self.solver.shove(i, dir * damage * BULLET, at);
        Some(at)
    }

    pub fn set_gravity(&mut self, g: f32) {
        self.solver.params.gravity = g;
    }

    /// Spawns `count` 6-DoF zero-G spacecraft around `center` (orbiting or free-floating).
    pub fn spawn_zero_g_fleet(&mut self, center: Vec3, count: usize) -> usize {
        let n = count.min(1024);
        for k in 0..n {
            let a = k as f32 * 2.399_963_2;
            let r = 3.5 + (k as f32).cbrt() * 2.2;
            let y = ((k % 9) as f32 - 4.0) * 1.4;
            let offset = Vec3::new(a.cos() * r, y, a.sin() * r);
            let tangent = Vec3::new(-a.sin(), 0.0, a.cos()) * 4.5;
            let idx = self.fleet.push(
                center + offset,
                tangent,
                Quat::from_rotation_y(-a),
                120.0,
                Vec3::new(1.2, 0.7, 2.0),
                Vec3::new(600.0, 600.0, 1400.0),
                Vec3::new(160.0, 160.0, 120.0),
                1.1,
            );
            if !self.arena || self.space_params.assist > 0.0 {
                self.fleet.set_controls(idx, Vec3::new(0.0, 0.0, 0.2), Vec3::ZERO);
            }
        }
        self.fleet.len()
    }

    fn clear_fleet(&mut self) {
        self.fleet.clear();
        self.arena = false;
        self.space_params = SpaceParams { bounds_half: 180.0, ..SpaceParams::default() };
    }

    pub fn launch_in_chamber(&mut self, count: usize) -> usize {
        if self.arena { self.clear_fleet(); }
        self.spawn_zero_g_fleet(CHAMBER.at, count)
    }

    pub fn set_zero_g_assist(&mut self, assist: f32) {
        self.space_params.assist = assist.clamp(0.0, 1.0);
    }

    pub fn set_zero_g_gravity(&mut self, gravity: Vec3) {
        self.space_params.gravity = gravity;
    }

    pub fn set_sleep(&mut self, on: bool) {
        self.solver.params.sleep = on;
    }

    pub fn backend(&self) -> Backend {
        self.solver.backend()
    }

    /// Changes who steps the bodies, which stay where they are. False if this build has no C17.
    pub fn set_backend(&mut self, backend: Backend) -> bool {
        self.step_ms = 0.0;
        self.solver.set_backend(backend) && self.ragdolls.set_backend(backend)
    }

    pub fn set_ice(&mut self, on: bool) {
        self.ice = on;
        self.solver.params.friction = if on { 0.04 } else { 0.8 };
        self.solver.wake_all();
    }

    /// Bodies, how many sleep, and spheres in use, which people do not need.
    pub fn census(&self) -> (usize, usize, usize) {
        let (n, asleep) = self.solver.census();
        let people = self.ragdolls.len();
        (n + people + self.fleet.len(), asleep + people - self.ragdolls.moving(), self.solver.len())
    }

    /// Keys of the lab. `aim` is what the cursor or the sights point at. Returns where something blew up.
    pub fn controls(&mut self, input: &InputState, aim: Option<Vec2>) -> Option<Vec3> {
        let hit = |k| input.is_key_just_pressed(k);
        let spot = aim.unwrap_or(Vec2::ZERO);
        if hit(KeyCode::KeyP) {
            self.rain(spot, if self.wet() { 25 } else { 100 });
        }
        if hit(KeyCode::KeyO) {
            self.drop_crates(spot, if self.wet() { 10 } else { 12 });
        }
        if hit(KeyCode::KeyI) {
            self.set_sleep(!self.solver.params.sleep);
        }
        if hit(KeyCode::KeyM) {
            self.set_backend(if self.backend() == Backend::Rust { Backend::C17 } else { Backend::Rust });
        }
        let ground = self.solver.scene.height;
        let blast = (hit(KeyCode::KeyK) && aim.is_some()).then(|| Vec3::new(spot.x, ground(spot.x, spot.y).max(if self.wet() { 0.0 } else { f32::MIN }) + 0.3, spot.y));
        if self.wet() {
            self.water_controls(hit, aim);
            return blast;
        }
        if hit(KeyCode::KeyL) {
            self.load_ramp(1, true, false);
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
        blast
    }

    fn water_controls(&mut self, hit: impl Fn(KeyCode) -> bool, aim: Option<Vec2>) {
        if hit(KeyCode::KeyN) {
            self.waves = (self.waves + 1) % SEAS.len();
            self.set_waves(SEAS[self.waves].0);
        }
        if hit(KeyCode::KeyY) {
            self.current = (self.current + 1) % CURRENTS.len();
            self.set_current(Vec2::X * CURRENTS[self.current]);
        }
        if hit(KeyCode::KeyL) {
            let k = Style::ALL.iter().position(|&s| s == self.style).unwrap_or(0);
            self.set_style(Style::ALL[(k + 1) % Style::ALL.len()]);
        }
        if hit(KeyCode::KeyU) {
            let open = self.solver.water.as_ref().is_some_and(|w| w.target_depth > 0.0);
            self.set_whirlpool(if open { None } else { aim.or(Some(WHIRLPOOL_AT)) });
        }
    }

    pub fn update(&mut self, dt: f32, walker: Option<(Vec3, f32)>) {
        if !self.active {
            return;
        }
        self.solver.walker = walker;
        if let Some((_, _, left)) = &mut self.desks.pressed {
            *left -= dt;
            if *left <= 0.0 {
                self.desks.pressed = None;
            }
        }
        let dt = if self.desks.slow { dt * SLOW } else { dt };
        (self.ragdolls.gravity, self.ragdolls.friction) = (self.solver.params.gravity, self.solver.params.friction.min(0.5));
        self.behind = (self.behind + dt).min(STEP * MAX_STEPS as f32);
        let mut spent = 0.0;
        while self.behind >= STEP {
            self.behind -= STEP;
            let start = Instant::now();
            self.solver.step(STEP);
            self.ragdolls.step(STEP, &self.solver.scene);
            if !self.fleet.is_empty() {
                self.space_params.dt = STEP;
                let mut wells = [SpaceWell { at: Vec3::ZERO, strength: 0.0, reach: 0.0 }; 8];
                let wc = if self.arena { 0 } else { self.solver.wells.len().min(wells.len()) };
                for (dst, src) in wells[..wc].iter_mut().zip(&self.solver.wells) {
                    *dst = SpaceWell { at: src.at, strength: src.strength, reach: src.reach };
                }
                #[cfg(test)]
                let _job = crate::game::PHYSICS_JOB.lock().unwrap();
                self.fleet.step_parallel(crate::game::workers(), &self.space_params, &wells[..wc]);
            }
            let ms = start.elapsed().as_secs_f32() * 1e3;
            // The first one after a change starts the mean again.
            self.step_ms += (ms - self.step_ms) * if self.step_ms == 0.0 { 1.0 } else { 0.05 };
            spent += ms;
            if spent > BUDGET_MS {
                self.behind = self.behind.min(STEP * 0.99);
            }
        }
    }

    /// Material of a body, by its density.
    fn material(&self, i: usize) -> usize {
        let d = self.solver.density(i);
        (0..MATERIALS.len()).min_by(|&a, &b| (MATERIALS[a].1 - d).abs().total_cmp(&(MATERIALS[b].1 - d).abs())).unwrap_or(0)
    }

    fn render_wet(&self, renderer: &mut Renderer) {
        let k = self.behind / STEP;
        for i in self.solver.bodies() {
            let (at, rot) = self.solver.pose(i, k);
            let m = self.material(i);
            let [r, g, b] = MATERIALS[m].2;
            let (mesh, size, tint) = match self.solver.shape(i) {
                Shape::Ball => (MeshId::LabBall, self.solver.radius[i], [r, g, b, 1.0]),
                // Cork and wood keep the planks
                _ if m == 0 => (MeshId::LabCrate, 1.0, [1.6, 1.45, 1.2, 1.0]),
                _ if m == 1 => (MeshId::LabCrate, 1.0, [1.0; 4]),
                _ => (MeshId::Box, 1.0, [r, g, b, 1.0]),
            };
            renderer.submit(mesh, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::splat(size), rot, at), tint), at, 0.9);
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }
        if self.wet() {
            return self.render_wet(renderer);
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
                let size = self.solver.half_sides(i) * 2.0;
                renderer.submit(MeshId::LabCrate, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, rot, at), tint), at, 0.9 * size.x);
            }
        }
        self.ragdolls.render(renderer, k, |_, _| true);
        for i in 0..self.fleet.len() {
            let mut at = self.fleet.pos(i);
            if self.arena {
                let center = stations::STATIONS[stations::ZERO_G].at;
                at += Vec3::new(center.x, 12.0, center.y);
            }
            let rot = self.fleet.rot(i);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(1.1), rot, at);
            renderer.submit(MeshId::DroneGun, InstanceRaw::new(m, [0.75, 0.90, 1.0, 1.0]), at, 1.2);
        }
        self.render_desks(renderer);
        // The chamber: its core and three hoops at the edge
        let core = Mat4::from_scale_rotation_translation(Vec3::splat(0.55), Quat::IDENTITY, CHAMBER.at);
        renderer.submit(MeshId::LabBall, InstanceRaw::new(core, [0.45, 0.80, 1.0, 2.6]), CHAMBER.at, 0.6);
        renderer.push_point_light(CHAMBER.at, 12.0, [0.35, 0.7, 1.0], 2.6);
        for turn in [Quat::IDENTITY, Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)] {
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(CHAMBER.reach), turn, CHAMBER.at);
            renderer.submit(MeshId::LabHoop, InstanceRaw::new(m, [0.30, 0.62, 0.85, 1.6]), CHAMBER.at, CHAMBER.reach);
        }
    }

    /// What a ray of the player points at, with `E` to press it. From outside the body has to be close.
    pub fn look(&mut self, origin: Vec3, dir: Vec3, inside: bool, feet: Vec2) {
        self.desks.aimed = stations::aimed(origin, dir, if inside { HAND } else { 200.0 })
            .filter(|&(_, desk, _)| self.active && !self.wet() && (inside || feet.distance(stations::desk_at(desk)) < NEAR_DESK))
            .map(|(_, desk, action)| (desk, action));
    }

    fn render_desks(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for desk in 0..DESKS {
            let at = stations::desk_at(desk);
            if Vec2::new(eye.x, eye.z).distance_squared(at) > 90.0 * 90.0 {
                continue;
            }
            for (action, back) in stations::buttons(desk) {
                let color = match action {
                    Action::Start(_) => [0.16, 0.72, 0.30],
                    Action::Clean => [0.85, 0.52, 0.10],
                    Action::Reset => [0.80, 0.16, 0.12],
                    Action::Ice if self.ice => [0.30, 0.90, 1.0],
                    Action::Slow if self.desks.slow => [0.30, 0.90, 1.0],
                    _ => [0.22, 0.42, 0.70],
                };
                let is = |a: Option<(usize, Action)>| a == Some((desk, action));
                let out = if is(self.desks.pressed.map(|(d, a, _)| (d, a))) { 0.02 } else { BUTTON.z };
                let light = if is(self.desks.aimed) { 1.7 } else { 1.0 };
                let center = back + Vec3::Z * out * 0.5;
                let m = Mat4::from_scale_rotation_translation(Vec3::new(BUTTON.x, BUTTON.y, out), Quat::IDENTITY, center);
                renderer.submit(MeshId::Box, InstanceRaw::new(m, [color[0] * light, color[1] * light, color[2] * light, 1.0]), center, 0.3);
            }
        }
    }

    /// Station of the desk in sight, with what its button does.
    fn render_desk_hud(&self, renderer: &mut Renderer) {
        let Some((desk, action)) = self.desks.aimed else { return };
        let mut text = StackText::<96>::new();
        let _ = write!(text, "{}   E: {}", stations::desk_name(desk), match action {
            Action::Less => "LESS",
            Action::More => "MORE",
            a => stations::label(desk, a),
        });
        draw_text_centered(renderer, text.as_str(), 0.5, 0.60, 0.0070, 0.018, [1.0, 0.86, 0.55, 0.95]);
        if let Some(s) = stations::STATIONS.get(desk) {
            let mut text = StackText::<96>::new();
            let _ = write!(text, "{} {}   BODIES {}", s.dial.name, self.desks.dial(desk), self.count(desk));
            draw_text_centered(renderer, text.as_str(), 0.5, 0.63, 0.0062, 0.016, [0.84, 0.90, 0.94, 0.9]);
        }
    }

    pub fn render_hud(&self, renderer: &mut Renderer) {
        let (n, asleep, spheres) = self.census();
        let p = &self.solver.params;
        let mut text = StackText::<96>::new();
        let _ = write!(text, "BODIES {n}   ASLEEP {asleep}   ROOM {}%   {} {:.2} MS", 100 - spheres * 100 / CAPACITY, match self.backend() {
            // Only a build with both can change.
            Backend::Rust if cfg!(feature = "c-kernels") => "M SOLVER RUST",
            Backend::Rust => "STEP",
            Backend::C17 => "M SOLVER C17",
        }, self.step_ms);
        draw_text_centered(renderer, if self.wet() { "WATER LAB" } else { "PHYSICS LAB" }, 0.5, 0.085, 0.0080, 0.020, [0.45, 0.85, 1.0, 0.9]);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0062, 0.016, [0.84, 0.90, 0.94, 0.9]);
        let mut text = StackText::<96>::new();
        let on = |v| if v { "ON" } else { "OFF" };
        if let Some(water) = &self.solver.water {
            self.render_water_hud(renderer, water);
            return;
        }
        let _ = write!(text, "N GRAVITY {:.1}   Y ICE {}   I SLEEP {}", p.gravity, on(self.ice), on(p.sleep));
        if !self.fleet.is_empty() {
            let _ = write!(text, "   0G SHIPS {} (ASSIST {:.2})", self.fleet.len(), self.space_params.assist);
        }
        if self.desks.slow {
            let _ = write!(text, "   SLOW MOTION");
        }
        draw_text_centered(renderer, text.as_str(), 0.5, 0.140, 0.0062, 0.016, [0.95, 0.80, 0.46, 0.92]);
        draw_text_centered(renderer, "E OR A SHOT PRESSES A BUTTON   K BLAST   P BALLS   O CRATES   T RESET ALL", 0.5, 0.928, 0.0062, 0.016, [0.62, 0.84, 0.98, 0.9]);
        self.render_desk_hud(renderer);
    }
}

impl Lab {
    /// How much of each material is under water: what floats shows its density.
    fn render_water_hud(&self, renderer: &mut Renderer, water: &Water) {
        let mut text = StackText::<96>::new();
        let whirl = if water.target_depth > 0.0 { "ON" } else { "OFF" };
        let _ = write!(text, "N SEA {}   Y CURRENT {:.1} M/S   U WHIRLPOOL {whirl}", SEAS[self.waves].1, water.current.length());
        draw_text_centered(renderer, text.as_str(), 0.5, 0.140, 0.0062, 0.016, [0.95, 0.80, 0.46, 0.92]);
        let mut sums = [(0.0f32, 0u32); MATERIALS.len()];
        for i in self.solver.bodies() {
            // What lies dry on the beach says nothing.
            let sunk = self.solver.submerged(i);
            if sunk > 0.0 {
                let s = &mut sums[self.material(i)];
                *s = (s.0 + sunk, s.1 + 1);
            }
        }
        let mut text = StackText::<96>::new();
        let _ = write!(text, "UNDER WATER ");
        for ((name, ..), (sum, n)) in MATERIALS.iter().zip(sums).filter(|(_, s)| s.1 > 0) {
            let _ = write!(text, "  {name} {:.0}%", sum / n as f32 * 100.0);
        }
        draw_text_centered(renderer, text.as_str(), 0.5, 0.165, 0.0062, 0.016, [0.70, 0.92, 0.98, 0.9]);
        let mut text = StackText::<48>::new();
        let _ = write!(text, "L FORMULAS: {}", self.style.label());
        draw_text_centered(renderer, text.as_str(), 0.5, 0.190, 0.0070, 0.018, [1.0, 0.86, 0.40, 0.95]);
        draw_text_centered(renderer, "K BLAST   P BALLS   O BLOCKS   T RESET", 0.5, 0.928, 0.0062, 0.016, [0.62, 0.84, 0.98, 0.9]);
    }
}

/// Centers of a `side` x `side` layer.
fn square(side: usize, step: f32) -> impl Iterator<Item = (f32, f32)> {
    let c = move |v: usize| (v as f32 - (side - 1) as f32 * 0.5) * step;
    (0..side * side).map(move |k| (c(k % side), c(k / side)))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    /// Every backend of this build.
    pub(in crate::game) fn backends() -> &'static [Backend] {
        if cfg!(feature = "c-kernels") { &[Backend::Rust, Backend::C17] } else { &[Backend::Rust] }
    }

    pub(super) fn lab(backend: Backend) -> Lab {
        set_ground_profile(GroundProfile::Lab);
        let mut lab = Lab::default();
        assert!(lab.set_backend(backend));
        lab.reset(&World::generate(MapId::PhysicsLab));
        lab
    }

    fn run(lab: &mut Lab, seconds: f32) {
        (0..(seconds * 60.0) as usize).for_each(|_| lab.update(STEP * 1.0001, None));
    }

    #[test]
    fn the_experiments_start_as_planned() {
        backends().iter().for_each(|&b| the_experiments_start_as_planned_on(b));
    }

    fn the_experiments_start_as_planned_on(backend: Backend) {
        let mut lab = lab(backend);
        assert_eq!(lab.census().0, 55 + 91 + 27 + 12);
        // Only what the first ones do: the pile to crush would be in the middle of the list.
        lab.press(stations::CRUSHING, Action::Clean);
        lab.press(stations::RAMP, Action::Start(0));
        lab.press(stations::RAMP, Action::Start(1));
        lab.press(stations::ORBITS, Action::Start(0));
        assert_eq!(lab.census().0, 55 + 91 + 9 + 12 + 12);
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
        backends().iter().for_each(|&b| it_fills_up_and_empties_on(b));
    }

    fn it_fills_up_and_empties_on(backend: Backend) {
        let mut lab = lab(backend);
        assert!(lab.rain(Vec2::ZERO, 100) == 100 && lab.drop_crates(Vec2::ZERO, 12) == 12);
        while lab.rain(Vec2::ZERO, 100) == 100 {}
        assert_eq!((lab.census().2, lab.drop_crates(Vec2::ZERO, 1)), (CAPACITY, 0));
        run(&mut lab, 0.2);
        set_ground_profile(GroundProfile::Rolling);
        lab.reset(&World::generate(MapId::EarthOutpost));
        assert!(!lab.active && lab.census().2 == 0 && lab.shoot(Vec3::Y, Vec3::X, 50.0, 10.0).is_none());
    }

    #[test]
    fn the_basin_floats_what_it_should() {
        backends().iter().for_each(|&b| the_basin_floats_what_it_should_on(b));
    }

    fn the_basin_floats_what_it_should_on(backend: Backend) {
        set_ground_profile(GroundProfile::WaterLab);
        let mut lab = Lab::default();
        assert!(lab.set_backend(backend));
        lab.reset(&World::generate(MapId::WaterLab));
        assert!(lab.wet() && lab.sea().is_some());
        lab.set_whirlpool(None);
        run(&mut lab, 12.0);
        for i in lab.solver.bodies() {
            let (p, m) = (lab.solver.pose(i, 1.0).0, lab.material(i));
            let ground = water_lab::height(p.x, p.z);
            assert!(p.is_finite() && p.y > ground, "{m}: {p}");
            assert!(if m < 3 { p.y > -1.5 } else { p.y < ground + 1.0 }, "{} at {p}, ground {ground}", MATERIALS[m].0);
        }
        for style in Style::ALL {
            lab.set_style(style);
            run(&mut lab, 1.0);
            assert_eq!(lab.sea().unwrap().optics as usize, style as usize);
        }
        lab.set_waves(1.0);
        lab.blast(Vec3::new(-8.0, 0.3, 8.0));
        lab.rain(Vec2::new(-20.0, -10.0), 50);
        run(&mut lab, 5.0);
        assert!(lab.solver.pos.iter().all(|p| p.is_finite()));
        // Back to dry land with its own settings
        set_ground_profile(GroundProfile::Lab);
        lab.reset(&World::generate(MapId::PhysicsLab));
        assert!(!lab.wet() && lab.solver.params.gravity == 20.0);
    }

    #[test]
    fn bullets_and_the_player_push() {
        backends().iter().for_each(|&b| bullets_and_the_player_push_on(b));
    }

    fn bullets_and_the_player_push_on(backend: Backend) {
        let mut lab = lab(backend);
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

    #[test]
    fn it_starts_in_c17_if_the_build_has_it() {
        assert_eq!(Lab::default().backend(), *backends().last().unwrap());
    }

    /// Changing in the middle of everything moves nobody.
    #[cfg(feature = "c-kernels")]
    #[test]
    fn the_backend_changes_without_a_jolt() {
        let mut lab = lab(Backend::Rust);
        for backend in [Backend::C17, Backend::Rust, Backend::C17] {
            run(&mut lab, 2.0);
            let before: Vec<Vec3> = lab.solver.bodies().take(55 + 91).map(|i| lab.solver.pose(i, 1.0).0).collect();
            assert!(lab.set_backend(backend) && lab.backend() == backend);
            run(&mut lab, 2.0);
            for (i, from) in lab.solver.bodies().zip(before) {
                let moved = lab.solver.pose(i, 1.0).0.distance(from);
                assert!(moved < 0.03, "{backend:?}: body {i} moved {moved}");
            }
        }
    }
}
