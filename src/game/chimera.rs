//! CHIMERA: an organism that infects people and absorbs biomass. The colonists land next to an
//! excavation; whoever explores it wakes it up. From then on its spores contaminate, whoever turns
//! rises as a hostile, and everything that dies close to it makes it grow.

use std::fmt::Write;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{CreatureInstance, InstanceRaw};

use super::allies::Vital;
use super::cinematic::CinematicEvent;
use super::content::CreatureId;
use super::models::chimera::{CAMP, DIG, HEART, LAKE, LANDER};
use super::world::chimera::{DOORS, SACS};
use super::zombie::{Sign, DEPTH};
use super::*;

pub mod landing;
use landing::{Landing, FOOT};

/// How close to the heart somebody has to get for it to wake up.
const WAKE: f32 = 20.0;
/// From the first tremor until the sacs open and the waves begin.
const STIR: f32 = 4.0;
/// Clouds of spores: size, and seconds that they last.
const CLOUD: f32 = 3.6;
const CLOUD_LIFE: f32 = 9.0;
/// Infection per second inside a cloud: the masks of the soldiers slow it down.
const DOSE_PLAYER: f32 = 0.12;
const DOSE_ALLY: f32 = 0.085;
const DOSE_COLONIST: f32 = 0.32;
/// How fast it goes away in clean air, and with a medic at hand.
const CLEAN: f32 = 0.035;
const CLEAN_MEDIC: f32 = 0.16;
/// Over this the infection hurts the player.
const FEVER: f32 = 0.55;
/// Seconds until a body rises.
const RISE: f32 = 6.0;
/// Biomass for each growth, and how many growths there are.
const GROWTH: f32 = 4.0;
const PATCHES: usize = 26;
/// What each sac absorbs from the ground in a second, and what it gets from a dead creature.
const ROOTS: f32 = 0.005;
const REMAINS: f32 = 0.05;
/// Spores that fall on the colony when the heart comes out.
const VOLLEY: usize = 7;
/// Living hostiles over which the sacs stop brewing.
const CROWD: u32 = 60;
const LURKERS: usize = 4;
const GRAVITY: f32 = 11.0;

const MAX_SPORES: usize = 48;
const MAX_CLOUDS: usize = 40;
const MAX_BODIES: usize = 64;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Stage {
    /// Nobody has reached the excavation.
    Explore,
    Stir(f32),
    /// Seconds since the sacs opened.
    Loose(f32),
    /// The heart is dead.
    Won(f32),
}

#[derive(Copy, Clone, Debug)]
struct Spore {
    pos: Vec3,
    vel: Vec3,
}

#[derive(Copy, Clone, Debug)]
struct Cloud {
    pos: Vec2,
    size: f32,
    age: f32,
}

/// A body that the infection is taking.
#[derive(Copy, Clone, Debug)]
struct Body {
    pos: Vec2,
    left: f32,
    /// Which colonist it was.
    who: Option<usize>,
}

/// Living tissue on the ground.
#[derive(Copy, Clone, Debug)]
struct Patch {
    pos: Vec2,
    yaw: f32,
    size: f32,
    full: f32,
}

pub struct Chimera {
    pub landing: Landing,
    pub stage: Stage,
    /// What it has absorbed.
    pub biomass: f32,
    /// Infection of the player, up to 1.
    pub dose: f32,
    grown: u32,
    spores: Vec<Spore>,
    clouds: Vec<Cloud>,
    bodies: Vec<Body>,
    patches: Vec<Patch>,
    /// Seconds until the sacs brew something, a lurker is born and the fever hurts again.
    brew: f32,
    tide: f32,
    fever: f32,
    puff: f32,
}

impl Default for Chimera {
    fn default() -> Self {
        Self {
            landing: Landing::default(),
            stage: Stage::Explore,
            biomass: 0.0,
            dose: 0.0,
            grown: 0,
            spores: Vec::with_capacity(MAX_SPORES),
            clouds: Vec::with_capacity(MAX_CLOUDS),
            bodies: Vec::with_capacity(MAX_BODIES),
            patches: Vec::with_capacity(PATCHES),
            brew: 0.0,
            tide: 0.0,
            fever: 0.0,
            puff: 0.0,
        }
    }
}

fn on_ground(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y)
}

impl Chimera {
    /// Everything as at the start, keeping the memory.
    fn reset(&mut self) {
        self.landing.settle();
        self.stage = Stage::Explore;
        (self.biomass, self.dose, self.grown) = (0.0, 0.0, 0);
        (self.brew, self.tide, self.fever, self.puff) = (12.0, 20.0, 0.0, 0.0);
        self.spores.clear();
        self.clouds.clear();
        self.bodies.clear();
        self.patches.clear();
    }

    pub fn loose(&self) -> bool {
        matches!(self.stage, Stage::Loose(_))
    }

    /// Launches a spore that falls at `to`.
    fn launch(&mut self, from: Vec3, to: Vec3) {
        if self.spores.len() < MAX_SPORES {
            let time = (Vec2::new(to.x - from.x, to.z - from.z).length() / 13.0).max(0.7);
            let vel = (to - from) / time + Vec3::Y * 0.5 * GRAVITY * time;
            self.spores.push(Spore { pos: from, vel });
        }
    }

    fn spread(&mut self, pos: Vec2, size: f32) {
        if self.clouds.len() < MAX_CLOUDS {
            self.clouds.push(Cloud { pos, size, age: 0.0 });
        }
    }

    /// How thick the spores are at `p`, from 0 to 1.
    fn thick(&self, p: Vec2) -> f32 {
        self.clouds
            .iter()
            .filter(|c| c.pos.distance_squared(p) < c.size * c.size)
            .map(|c| ((CLOUD_LIFE - c.age) / 2.0).clamp(0.0, 1.0))
            .fold(0.0, f32::max)
    }

    fn claim(&mut self, pos: Vec2, who: Option<usize>) {
        if self.bodies.len() < MAX_BODIES {
            self.bodies.push(Body { pos, left: RISE, who });
        }
    }

    /// Whether what dies at `p` feeds it.
    fn reaches(&self, p: Vec2) -> bool {
        self.patches.iter().any(|c| c.pos.distance_squared(p) < (c.size * 2.2).powi(2))
    }

    /// One more patch, each one farther from the heart.
    fn grow(&mut self, world: &World) {
        let k = self.patches.len();
        if k < PATCHES {
            let r = 2.6 * (k as f32 + 1.5).sqrt();
            let pos = HEART + Vec2::from_angle(k as f32 * 2.399) * r;
            // Not over the lake nor inside a rock
            let pos = world.resolve_circle(pos, 0.6);
            self.patches.push(Patch { pos, yaw: k as f32 * 1.7, size: 0.05, full: 1.5 + 0.35 * (k % 3) as f32 });
        }
    }
}

/// What rises from somebody.
fn risen(rng: &mut impl Rng) -> ZombieKind {
    match rng.gen_range(0..10) {
        0..=4 => ZombieKind::Shambler,
        5..=6 => ZombieKind::Runner,
        _ => ZombieKind::Amalgam,
    }
}

impl Game {
    /// The colony before the ships land. On the other maps, nothing.
    pub(super) fn begin_chimera(&mut self) {
        self.chimera.reset();
        if self.world.map_id != MapId::Chimera {
            return;
        }
        self.zombies.hold = true;
        self.world.alarm = false;
        self.civilians.clear(&DOORS, Some(LANDER));
        // The survey team came ahead.
        self.civilians.post(4, HEART - Vec2::Y * 9.0, Vec2::new(6.0, 3.5), &self.nav);
        for k in 0..LURKERS {
            self.zombies.hatch_kind(LAKE + Vec2::from_angle(k as f32 * 1.57) * 11.0, LAKE, ZombieKind::Lurker);
        }
        self.board_colonists();
        self.civilians.hurry(&self.nav);
        self.land_marines();
        for a in &mut self.allies.allies {
            a.pos = a.order_pos.take().unwrap_or(a.pos);
        }
    }

    /// Starts the landing: the marines and the colonists are still in the air.
    pub(super) fn start_landing(&mut self) {
        self.allies.reset();
        self.civilians.list.truncate(4);
        self.chimera.landing.start();
    }

    fn board_colonists(&mut self) {
        for k in 0..16 {
            let (home, range) = match k % 4 {
                0 => (CAMP + Vec2::new(-4.0, 6.0), Vec2::new(5.0, 4.0)),
                1 => (CAMP + Vec2::new(-22.0, 6.0), Vec2::new(5.0, 3.0)),
                2 => (CAMP + Vec2::new(1.0, -9.0), Vec2::new(7.0, 3.5)),
                _ => (CAMP + Vec2::new(7.0, 11.0), Vec2::new(5.0, 3.0)),
            };
            self.civilians.board(home, range);
        }
    }

    /// The squad and the player come down the ramp of the dropship.
    fn land_marines(&mut self) {
        self.player.position = FOOT + Vec2::new(0.0, 3.0);
        self.player.yaw = 0.0;
        // Over the shoulder, toward the colony
        (self.camera.yaw, self.camera.pitch) = (std::f32::consts::PI, 0.42);
        self.allies.spawn_platoon(FOOT + Vec2::new(0.0, 6.0));
        for (k, a) in self.allies.allies.iter_mut().enumerate() {
            let goal = a.pos;
            a.order(goal, goal);
            a.pos = FOOT + Vec2::new(if k % 2 == 0 { -0.8 } else { 0.8 }, 0.8 + (k / 2) as f32 * 0.9);
        }
    }

    /// One step of the opening.
    pub(super) fn update_landing(&mut self, dt: f32, skip: bool) {
        let event = self.chimera.landing.update(dt, skip, &mut self.camera, &mut self.effects, &mut self.ordnance);
        if self.chimera.landing.landed() && self.civilians.list.len() <= 4 {
            self.board_colonists();
        }
        self.civilians.update(dt, &self.world, &mut self.nav, self.player.position);
        self.ordnance.update(dt);
        if event == CinematicEvent::Deploy || event == CinematicEvent::Finished && self.allies.count() == 0 {
            self.land_marines();
        }
        if skip {
            self.civilians.hurry(&self.nav);
        }
        if event == CinematicEvent::Finished {
            for a in &mut self.allies.allies {
                a.order_pos = None;
            }
            self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
        }
    }

    pub(super) fn update_chimera(&mut self, dt: f32) {
        const RESCUE_GOLD: u32 = 15;
        if dt <= 0.0 {
            return;
        }
        let rescued = self.civilians.update(dt, &self.world, &mut self.nav, self.player.position);
        self.player.add_reward(RESCUE_GOLD * rescued, 5 * rescued);
        match self.chimera.stage {
            Stage::Explore => {
                let close = |p: Vec2| p.distance_squared(HEART) < WAKE * WAKE;
                if self.player.alive && close(self.player.position) || self.allies.allies.iter().any(|a| a.is_up() && close(a.pos)) {
                    self.wake_chimera();
                }
            }
            Stage::Stir(t) => {
                self.chimera.stage = Stage::Stir(t + dt);
                self.camera.add_shake(0.10, 0.1);
                if t < 1.5 && t + dt >= 1.5 {
                    self.volley();
                }
                if t + dt >= STIR {
                    self.open_sacs();
                }
            }
            Stage::Loose(t) => {
                self.chimera.stage = Stage::Loose(t + dt);
                self.brew(dt);
            }
            Stage::Won(t) => self.chimera.stage = Stage::Won(t + dt),
        }
        self.follow_signs();
        self.absorb();
        self.fly_spores(dt);
        self.infect(dt);
        self.raise_bodies(dt);
        for p in &mut self.chimera.patches {
            p.size += (p.full - p.size) * (0.5 * dt).min(1.0);
        }
    }

    /// Sandbox: `chimera wake|open|kill|dose N|info`.
    pub(super) fn chimera_command(&mut self, what: Option<&str>, value: Option<f32>) {
        if self.world.map_id != MapId::Chimera {
            println!("[console] chimera only works on that map");
            return;
        }
        match what {
            Some("wake") if self.chimera.stage == Stage::Explore => self.wake_chimera(),
            Some("open") => {
                if self.chimera.stage == Stage::Explore {
                    self.wake_chimera();
                }
                if matches!(self.chimera.stage, Stage::Stir(_)) {
                    self.open_sacs();
                }
            }
            Some("kill") => {
                // First what shields it
                for kind in [ZombieKind::Sac, ZombieKind::Heart] {
                    self.zombies.slay(kind);
                }
            }
            Some("dose") => self.chimera.dose = value.unwrap_or(0.0).clamp(0.0, 1.0),
            _ => {}
        }
        let c = &self.chimera;
        println!(
            "[console] chimera stage={:?} biomass={:.1} patches={} spores={} clouds={} bodies={} dose={:.2} sacs={} people={:?}",
            c.stage, c.biomass, c.patches.len(), c.spores.len(), c.clouds.len(), c.bodies.len(), c.dose, self.zombies.count_of(ZombieKind::Sac), self.civilians.tally()
        );
    }

    /// Somebody got too close: the heart comes out of the ground over the survey team.
    fn wake_chimera(&mut self) {
        self.chimera.stage = Stage::Stir(0.0);
        self.world.alarm = true;
        self.zombies.hatch_kind(HEART, DIG, ZombieKind::Heart);
        self.sound.play(Sfx::Boom, on_ground(HEART, 1.0));
        self.sound.play(Sfx::BeastDeath, on_ground(HEART, 2.0));
        self.camera.add_shake(0.8, 1.2);
        for k in 0..5 {
            self.chimera.grow(&self.world);
            let p = HEART + Vec2::from_angle(k as f32 * 1.257) * 4.5;
            self.effects.spawn_dirt(on_ground(p, 0.0));
            self.ordnance.smoke(on_ground(p, 0.8), Vec3::new(0.0, 2.2, 0.0), 2.4, 2.6, 0.30);
        }
        for k in 0..3 {
            self.chimera.spread(HEART + Vec2::new(k as f32 * 5.0 - 5.0, -9.0), CLOUD);
        }
        // Nobody of the survey team gets away
        for c in self.civilians.list.iter_mut().filter(|c| c.exposed() && c.pos.distance_squared(HEART) < WAKE * WAKE) {
            c.dose = c.dose.max(0.45);
        }
    }

    fn open_sacs(&mut self) {
        self.chimera.stage = Stage::Loose(0.0);
        self.zombies.hold = false;
        for p in SACS {
            self.zombies.hatch_kind(p, DIG, ZombieKind::Sac);
            self.effects.spawn_dirt(on_ground(p, 0.0));
            self.ordnance.smoke(on_ground(p, 0.6), Vec3::Y * 1.6, 1.8, 2.0, 0.30);
        }
        self.civilians.panic();
        self.sound.play(Sfx::Boom, on_ground(DIG, 1.0));
        self.camera.add_shake(0.5, 0.6);
    }

    /// The first spores reach the colony before the alarm makes sense to anybody.
    fn volley(&mut self) {
        let mut rng = rand::thread_rng();
        for _ in 0..VOLLEY {
            let n = self.civilians.list.len().max(1);
            let Some(c) = self.civilians.list.get(rng.gen_range(0..n)) else { return };
            if c.exposed() {
                self.chimera.launch(on_ground(HEART, 6.2), on_ground(c.pos, 0.0));
            }
        }
    }

    /// What the creatures did in the last update, to be seen and heard.
    fn follow_signs(&mut self) {
        for k in 0..self.zombies.signs.len() {
            match self.zombies.signs[k] {
                Sign::Splash(at) => {
                    self.ordnance.splash(at, 0.45);
                    self.effects.spawn_spray(at + Vec3::Y * 0.4, Vec3::Y * 3.5, 1.2);
                    self.sound.play(Sfx::Dash, at);
                }
                Sign::Furrow(at) => {
                    self.effects.spawn_dirt(at);
                    self.ordnance.smoke(at + Vec3::Y * 0.2, Vec3::Y * 0.7, 0.7, 0.9, 0.30);
                }
                Sign::Burst(at) => {
                    for _ in 0..5 {
                        self.effects.spawn_dirt(at);
                    }
                    self.ordnance.smoke(at + Vec3::Y * 0.6, Vec3::Y * 2.0, 2.2, 1.6, 0.28);
                    self.sound.play(Sfx::Boom, at);
                    let near = 1.0 - at.distance(self.player.world_pos()) / 30.0;
                    self.camera.add_shake(0.5 * near.max(0.0), 0.35);
                }
                Sign::Spit(from, to) => {
                    let mut rng = rand::thread_rng();
                    let off = Vec3::new(rng.gen_range(-1.6..1.6), 0.0, rng.gen_range(-1.6..1.6));
                    self.chimera.launch(from, to + off);
                    self.ordnance.spores(from, Vec3::Y * 1.5, 0.7, 0.8);
                    self.sound.play(Sfx::XenoIdle, from);
                }
            }
        }
    }

    /// Takes note of who has died since the last step.
    fn absorb(&mut self) {
        for k in 0..self.zombies.fallen.len() {
            let f = self.zombies.fallen[k];
            let p = Vec2::new(f.pos.x, f.pos.z);
            match f.kind {
                ZombieKind::Sower => self.chimera.spread(p, CLOUD),
                ZombieKind::Sac => {
                    self.chimera.spread(p, CLOUD + 1.4);
                    self.ordnance.explosion(f.pos + Vec3::Y * 1.2, 0.6);
                    self.sound.play(Sfx::Boom, f.pos);
                }
                ZombieKind::Heart => self.kill_chimera(),
                _ => {}
            }
            if self.chimera.loose() {
                self.chimera.biomass += if self.chimera.reaches(p) { 5.0 * REMAINS } else { REMAINS };
            }
        }
        if !self.chimera.loose() && !matches!(self.chimera.stage, Stage::Stir(_)) {
            return;
        }
        // The dead soldiers; those of the colony are noted in `infect`.
        for a in &mut self.allies.allies {
            if matches!(a.vital, Vital::Dead(_)) && a.dose >= 0.0 {
                a.dose = -1.0;
                self.chimera.claim(a.pos, None);
            }
        }
    }

    fn kill_chimera(&mut self) {
        self.chimera.stage = Stage::Won(0.0);
        self.zombies.hold = true;
        self.world.alarm = false;
        self.chimera.bodies.clear();
        for k in 0..8 {
            let p = HEART + Vec2::from_angle(k as f32 * 0.785) * 3.0;
            self.ordnance.explosion(on_ground(p, 1.0 + (k % 3) as f32 * 1.6), 0.9);
        }
        self.sound.play(Sfx::Boom, on_ground(HEART, 2.0));
        self.camera.add_shake(1.0, 1.2);
        self.player.add_reward(2000, 800);
    }

    fn fly_spores(&mut self, dt: f32) {
        let mut k = 0;
        while k < self.chimera.spores.len() {
            let s = &mut self.chimera.spores[k];
            s.vel.y -= GRAVITY * dt;
            s.pos += s.vel * dt;
            let at = s.pos;
            if at.y > terrain_height(at.x, at.z).max(0.0) + 0.2 {
                k += 1;
                continue;
            }
            self.chimera.spores.swap_remove(k);
            let p = Vec2::new(at.x, at.z);
            self.chimera.spread(p, CLOUD);
            self.sound.play(Sfx::HitFlesh, at);
            for i in 0..5 {
                let out = Vec2::from_angle(i as f32 * 1.257);
                self.ordnance.spores(at + Vec3::Y * 0.5, Vec3::new(out.x * 2.6, 0.5, out.y * 2.6), 1.3, 2.2);
            }
        }
        self.chimera.puff -= dt;
        let puff = self.chimera.puff <= 0.0;
        if puff {
            self.chimera.puff = 0.22;
        }
        self.chimera.clouds.retain_mut(|c| {
            c.age += dt;
            c.age < CLOUD_LIFE
        });
        if puff {
            let mut rng = rand::thread_rng();
            for c in &self.chimera.clouds {
                let p = c.pos + Vec2::from_angle(rng.gen_range(0.0..6.28)) * c.size * rng.gen_range(0.0f32..0.85);
                self.ordnance.spores(on_ground(p, rng.gen_range(0.3..1.5)), Vec3::new(0.3, 0.22, 0.1), 1.5, 2.4);
            }
        }
    }

    /// The spores contaminate whoever breathes them.
    fn infect(&mut self, dt: f32) {
        let mut rng = rand::thread_rng();
        let doctor = |p: Vec2, list: &[super::allies::Ally]| list.iter().any(|a| a.role == super::allies::Role::Medic && a.is_up() && a.pos.distance_squared(p) < 30.0);
        // Player
        let thick = self.chimera.thick(self.player.position);
        if self.player.alive && self.player.aboard.is_none() && !self.god_mode && thick > 0.0 {
            self.chimera.dose = (self.chimera.dose + DOSE_PLAYER * thick * dt).min(1.0);
        } else {
            let clean = if doctor(self.player.position, &self.allies.allies) { CLEAN_MEDIC } else { CLEAN };
            self.chimera.dose = (self.chimera.dose - clean * dt).max(0.0);
        }
        self.chimera.fever -= dt;
        if self.chimera.dose > FEVER && self.chimera.fever <= 0.0 && self.player.alive && !self.god_mode {
            self.chimera.fever = 0.8;
            self.player.take_damage(1.5 + 8.0 * (self.chimera.dose - FEVER));
            self.effects.trigger_damage(0.25 + 0.4 * self.chimera.dose);
        }
        // Squad
        for i in 0..self.allies.allies.len() {
            let a = &self.allies.allies[i];
            if a.dose < 0.0 || matches!(a.vital, Vital::Dead(_)) {
                continue;
            }
            let (at, thick, treated) = (a.pos, self.chimera.thick(a.pos), a.healing > 0.0);
            let dose = if thick > 0.0 && a.seat.is_none() { a.dose + DOSE_ALLY * thick * dt } else if treated || a.dose > 0.0 && doctor(at, &self.allies.allies) { a.dose - CLEAN_MEDIC * dt } else { a.dose - CLEAN * dt };
            let a = &mut self.allies.allies[i];
            a.dose = dose.max(0.0);
            if a.dose >= 1.0 {
                (a.vital, a.dose, a.selected) = (Vital::Dead(0.0), -1.0, false);
                self.turn_into(at, ZombieKind::Amalgam);
            }
        }
        // Colonists
        for i in 0..self.civilians.list.len() {
            let c = &self.civilians.list[i];
            let (at, thick) = (c.pos, self.chimera.thick(c.pos));
            if c.exposed() {
                let c = &mut self.civilians.list[i];
                c.dose = (c.dose + if thick > 0.0 { DOSE_COLONIST * thick } else { -CLEAN } * dt).max(0.0);
                if c.dose >= 1.0 && self.civilians.turn(i).is_some() {
                    self.turn_into(at, risen(&mut rng));
                }
            } else if c.dead() && c.dose >= 0.0 {
                self.civilians.list[i].dose = -1.0;
                self.chimera.claim(at, Some(i));
            }
        }
    }

    /// Somebody at `at` is now part of the organism.
    fn turn_into(&mut self, at: Vec2, kind: ZombieKind) {
        self.chimera.biomass += 1.0;
        self.zombies.hatch_kind(at, self.player.position, kind);
        for _ in 0..4 {
            self.ordnance.spores(on_ground(at, 0.9), Vec3::Y * 0.8, 0.9, 1.4);
        }
        self.effects.spawn_human_blood(on_ground(at, 1.1), Vec2::Y, true);
        self.sound.play(Sfx::ZombieAttack, on_ground(at, 1.2));
    }

    fn raise_bodies(&mut self, dt: f32) {
        let mut k = 0;
        while k < self.chimera.bodies.len() {
            let b = &mut self.chimera.bodies[k];
            b.left -= dt;
            if b.left > 0.0 {
                k += 1;
                continue;
            }
            let b = self.chimera.bodies.swap_remove(k);
            if let Some(i) = b.who {
                self.civilians.turn(i);
            }
            let kind = risen(&mut rand::thread_rng());
            self.turn_into(b.pos, kind);
        }
    }

    /// The sacs send out creatures, the lake gives birth to others and the biomass makes it grow.
    fn brew(&mut self, dt: f32) {
        let mut rng = rand::thread_rng();
        self.chimera.biomass += ROOTS * self.zombies.count_of(ZombieKind::Sac) as f32 * dt;
        self.chimera.brew -= dt;
        if self.chimera.brew <= 0.0 {
            let sacs = self.zombies.count_of(ZombieKind::Sac);
            self.chimera.brew = 15.0 - 1.2 * sacs as f32;
            if sacs > 0 && self.zombies.alive_count() < CROWD {
                if let Some(at) = self.zombies.place_of(ZombieKind::Sac, rng.gen_range(0..sacs)) {
                    let kind = match rng.gen_range(0..10) {
                        0..=4 => ZombieKind::Amalgam,
                        5..=7 => ZombieKind::Harpy,
                        _ => ZombieKind::Sower,
                    };
                    let out = at + (self.player.position - at).normalize_or(Vec2::NEG_Y) * 2.6;
                    self.zombies.hatch_kind(out, self.player.position, kind);
                    self.ordnance.spores(on_ground(at, 2.9), Vec3::Y * 1.6, 1.4, 1.8);
                }
            }
        }
        self.chimera.tide -= dt;
        if self.chimera.tide <= 0.0 {
            self.chimera.tide = 24.0;
            if self.zombies.count_of(ZombieKind::Lurker) < LURKERS {
                self.zombies.hatch_kind(LAKE + Vec2::from_angle(rng.gen_range(0.0..6.28)) * 6.0, LAKE, ZombieKind::Lurker);
            }
        }
        if self.chimera.biomass >= GROWTH * (self.chimera.grown + 1) as f32 {
            self.chimera.grown += 1;
            self.chimera.grow(&self.world);
            self.chimera.grow(&self.world);
            if self.zombies.alive_count() < CROWD + 20 {
                let out = HEART + Vec2::from_angle(rng.gen_range(3.6..5.8)) * 5.5;
                self.zombies.hatch_kind(out, self.player.position, if self.chimera.grown % 2 == 0 { ZombieKind::Worm } else { ZombieKind::Amalgam });
            }
        }
    }

    pub(super) fn render_chimera(&self, renderer: &mut Renderer) {
        if self.world.map_id != MapId::Chimera {
            return;
        }
        let c = &self.chimera;
        c.landing.render(renderer);
        if c.stage == Stage::Explore {
            // Only its back shows.
            let at = on_ground(HEART, -DEPTH);
            let inst = CreatureInstance { pos_scale: [at.x, at.y, at.z, 1.0], anim_params: [0.0, 0.0, 0.0], color: [214, 214, 214, 0] };
            renderer.submit_creature(CreatureId::ChimeraHeart, inst, at + Vec3::Y * 4.0, 9.0);
        }
        for p in &c.patches {
            let at = on_ground(p.pos, 0.0);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(p.size, 1.0, p.size), Quat::from_rotation_y(p.yaw), at);
            renderer.submit(MeshId::Creep, InstanceRaw::new(m, [1.0; 4]), at, 2.0 * p.size + 0.5);
        }
        for s in &c.spores {
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(0.34), Quat::from_rotation_y(s.pos.x), s.pos);
            renderer.submit(MeshId::Particle, InstanceRaw::new(m, [0.80, 0.95, 0.22, 1.6]), s.pos, 0.6);
            ordnance::glow(renderer, s.pos, 1.5, [170, 220, 60], 0.7);
        }
        if matches!(c.stage, Stage::Stir(_) | Stage::Loose(_)) {
            let beat = 0.75 + 0.25 * (self.elapsed * 2.6).sin();
            renderer.push_point_light(on_ground(HEART, 4.0) - Vec3::Z * 3.5, 17.0, [0.85, 0.90, 0.25], 2.0 * beat);
        }
    }

    pub(super) fn render_chimera_hud(&self, renderer: &mut Renderer) {
        let c = &self.chimera;
        let banner = match c.stage {
            Stage::Stir(t) => Some((t, "SOMETHING IS MOVING UNDER THE GROUND")),
            Stage::Loose(t) if t < 6.0 => Some((t + STIR, "CHIMERA VIRUS RELEASED")),
            _ => None,
        };
        if let Some((t, text)) = banner {
            let a = (0.72 + 0.28 * (t * 9.0).sin()) * (6.0 + STIR - t).clamp(0.0, 1.0);
            renderer.submit_hud_rect(0.0, 0.17, 1.0, 0.125, [0.16, 0.20, 0.01, 0.62 * a]);
            for y in [0.17, 0.289] {
                renderer.submit_hud_rect(0.0, y, 1.0, 0.006, [0.75, 0.95, 0.15, a]);
            }
            draw_text_centered(renderer, "BIOHAZARD ALERT", 0.5, 0.188, 0.0190, 0.046, [0.85, 1.0, 0.25, a]);
            draw_text_centered(renderer, text, 0.5, 0.249, 0.0115, 0.028, [1.0, 0.85, 0.40, a]);
        } else {
            let sacs = self.zombies.count_of(ZombieKind::Sac);
            let task = match c.stage {
                Stage::Explore => "OBJECTIVE: CONTACT THE SURVEY TEAM AT THE EXCAVATION TO THE SOUTH",
                Stage::Won(_) => "THE CHIMERA IS DEAD - KILL WHAT IS LEFT OF IT",
                _ if sacs > 0 => "OBJECTIVE: DESTROY THE BROOD SACS THAT SHIELD THE HEART",
                _ => "OBJECTIVE: DESTROY THE HEART OF THE CHIMERA",
            };
            draw_text_centered(renderer, task, 0.5, 0.115, 0.0070, 0.018, [0.86, 0.95, 0.46, 0.92]);
            if c.loose() {
                let [out, safe, lost] = self.civilians.tally();
                let mut text = StackText::<80>::new();
                let _ = write!(text, "SACS {sacs}   BIOMASS {:.0}   COLONISTS {out}   SAFE {safe}   LOST {lost}", c.biomass);
                draw_text_centered(renderer, text.as_str(), 0.5, 0.142, 0.0062, 0.016, [0.84, 0.88, 0.86, 0.9]);
            }
        }
        if c.dose > 0.01 {
            let hot = c.dose > FEVER;
            let color = if hot { [1.0, 0.35, 0.12, 0.95] } else { [0.72, 0.92, 0.18, 0.9] };
            renderer.submit_hud_rect(0.40, 0.845, 0.20, 0.014, [0.02, 0.03, 0.02, 0.7]);
            renderer.submit_hud_rect(0.402, 0.848, 0.196 * c.dose, 0.008, color);
            draw_text_centered(renderer, if hot { "INFECTION - GET TO A MEDIC" } else { "INFECTION - LEAVE THE SPORES" }, 0.5, 0.822, 0.0062, 0.016, color);
        }
    }
}

#[cfg(test)]
mod tests;
