//! People of the open maps who do not fight: engineers and androids that build and repair, and the
//! scientists and workers of the colony.

use glam::{Vec2, Vec3};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::CreatureInstance;

use crate::game::allies::make_room;
use crate::game::build::Works;
use crate::game::content::CreatureId;
use crate::game::effects::Effects;
use crate::game::gait;
use crate::game::limp::{Frames, Limp};
use crate::game::ragdoll::{Form, Id};
use crate::game::ids::MapId;
use crate::game::models::planet::{COLONY, REFINERY};
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::World;
use crate::game::zombie::ZombieManager;

pub const RADIUS: f32 = 0.38;
/// Most workers at once.
pub const MOST: usize = 14;
/// How far a worker looks for something to do.
const ERRAND: f32 = 170.0;
/// A bulldozer this close makes the work go faster.
pub const DOZER_REACH: f32 = 15.0;
const DOZER_BOOST: f32 = 2.5;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Job {
    Engineer,
    Android,
    /// Lives in the colony and does not build.
    Staff(Outfit),
}

pub struct Hand {
    moves: crate::game::clip::Moves,
    pub pos: Vec2,
    vel: Vec2,
    yaw: f32,
    phase: f32,
    fear: f32,
    fall: f32,
    /// Its ragdoll, once dead.
    limp: Option<Id>,
    hp: f32,
    pub job: Job,
    /// Middle of what it works on, or where it walks to.
    site: Option<Vec2>,
    goal: Vec2,
    home: Vec2,
    think: f32,
    /// Hammering right now.
    pub busy: bool,
    seed: u32,
}

impl Hand {
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    /// Identity and fear for nearby dialogue. Androids and construction engineers do not speak civilian lines.
    pub fn voice(&self) -> Option<(Vec2, bool, bool, bool)> {
        let Job::Staff(outfit) = self.job else { return None };
        if !self.alive() { return None; }
        let female = outfit == Outfit::ScientistF;
        let scientist = matches!(outfit, Outfit::ScientistM | Outfit::ScientistF);
        Some((self.pos, female, self.fear > 0.35, scientist))
    }

    fn builds(&self) -> bool {
        !matches!(self.job, Job::Staff(_))
    }
}

#[derive(Default)]
pub struct Crew {
    pub list: Vec<Hand>,
    sparks: f32,
}

impl Crew {
    pub fn reset(&mut self, map: MapId) {
        self.list.clear();
        match map {
            MapId::Desert => (0..4).for_each(|k| self.hire(Job::Engineer, Vec2::new(-6.0 + k as f32 * 4.0, -9.0))),
            MapId::Terraformation => {
                for k in 0..5 {
                    self.hire(Job::Android, Vec2::new(-10.0 + k as f32 * 5.0, -8.0));
                }
                const STAFF: [Outfit; 4] = [Outfit::ScientistM, Outfit::Worker, Outfit::ScientistF, Outfit::Worker];
                for k in 0..14usize {
                    let at = COLONY + Vec2::new(-42.0 + k as f32 * 6.4, 9.0 + (k % 3) as f32 * 1.6 - 1.6);
                    self.hire(Job::Staff(STAFF[k % 4]), at);
                }
                for k in 0..7usize {
                    self.hire(Job::Staff(Outfit::Worker), REFINERY + Vec2::new(-12.0 + k as f32 * 4.0, 1.6));
                }
            }
            _ => {}
        }
    }

    pub fn hire(&mut self, job: Job, at: Vec2) {
        let seed = self.list.len() as u32 * 7919 + 13;
        self.list.push(Hand {
            moves: Default::default(),
            pos: at, vel: Vec2::ZERO, yaw: seed as f32, phase: 0.0, fear: 0.0, fall: 0.0, limp: None, hp: if job == Job::Android { 130.0 } else { 60.0 }, job,
            site: None, goal: at, home: at, think: (seed % 10) as f32 * 0.3, busy: false, seed,
        });
    }

    pub fn workers(&self) -> usize {
        self.list.iter().filter(|h| h.alive() && h.builds()).count()
    }

    /// The body at `at` gets up. Returns whether there was one.
    pub fn take_body(&mut self, at: Vec2) -> bool {
        let body = self.list.iter().position(|h| !h.alive() && h.job != Job::Android && h.pos.distance_squared(at) < 1.0);
        body.map(|k| self.list.swap_remove(k)).is_some()
    }

    /// Returns whether it died.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let h = &mut self.list[i];
        h.hp -= damage;
        !h.alive()
    }

    /// `dozers`: where the bulldozers are.
    #[allow(clippy::too_many_arguments)]
    pub fn update(&mut self, dt: f32, works: &mut Works, world: &World, nav: &mut Nav, zombies: &ZombieManager, dozers: &[Vec2], player: Vec2, effects: &mut Effects) {
        self.sparks -= dt;
        let spark = self.sparks <= 0.0;
        if spark {
            self.sparks = 0.12;
        }
        for i in 0..self.list.len() {
            let h = &mut self.list[i];
            if !h.alive() {
                h.fall += dt;
                h.busy = false;
                continue;
            }
            // Far from the player nobody sees the colony at work.
            if !h.builds() && h.pos.distance_squared(player) > 210.0 * 210.0 {
                continue;
            }
            h.think -= dt;
            h.busy = false;
            let threat = zombies.find_nearest_alive(h.pos, if h.builds() { 7.0 } else { 18.0 }).map(|k| zombies.position(k));
            h.fear += (threat.is_some() as i32 as f32 - h.fear) * (1.0 - (-5.0 * dt).exp());
            let mut speed = 1.3;
            if let Some(t) = threat {
                // Away from it, and home if that is not the same way
                let away = h.pos + (h.pos - t).normalize_or(Vec2::X) * 9.0;
                h.goal = if (h.home - h.pos).dot(h.pos - t) > 0.0 && h.home.distance(h.pos) > 3.0 { h.home } else { world.resolve_circle(away, RADIUS) };
                (h.site, speed) = (None, 4.7);
            } else if h.builds() {
                if h.think <= 0.0 {
                    h.think = 0.6;
                    let pending = works.list.iter().filter(|s| s.needs_work() && s.at.distance(h.pos) < ERRAND);
                    // What is unfinished comes before repairs.
                    let far = |s: &crate::game::build::Site| s.gap(h.pos) + if s.done() { 60.0 } else { 0.0 };
                    h.site = pending.min_by(|a, b| far(a).total_cmp(&far(b))).map(|s| s.at);
                }
                match h.site.and_then(|at| works.list.iter().position(|s| s.at == at && s.needs_work())) {
                    Some(k) => {
                        let site = works.list[k];
                        speed = 4.0;
                        if site.gap(h.pos) < 1.9 {
                            h.goal = h.pos;
                            h.busy = true;
                            let boost = if dozers.iter().any(|d| site.gap(*d) < DOZER_REACH) { DOZER_BOOST } else { 1.0 };
                            works.labor(k, dt * boost);
                            let to = site.at - h.pos;
                            h.yaw = turn_to(h.yaw, to.x.atan2(to.y), 8.0 * dt);
                            if spark && (h.seed + (self.sparks * 997.0) as u32) % 3 != 0 {
                                let at = Vec3::new(h.pos.x, terrain_height(h.pos.x, h.pos.y) + 1.0, h.pos.y) + Vec3::new(h.yaw.sin(), 0.0, h.yaw.cos()) * 0.8;
                                effects.spawn_sparks(at, -to.normalize_or(Vec2::Y), 2);
                            }
                        } else {
                            h.goal = world.resolve_circle(site.bench(h.pos), RADIUS);
                        }
                    }
                    None => {
                        h.site = None;
                        if h.pos.distance(h.home) > 9.0 {
                            (h.goal, speed) = (h.home, 3.4);
                        }
                    }
                }
            } else if h.think <= 0.0 && h.pos.distance(h.goal) < 0.8 {
                // From one place to another around where it works
                h.seed = h.seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                let r = |k: u32| ((h.seed >> k) & 0xff) as f32 / 255.0;
                h.think = 2.0 + r(8) * 7.0;
                h.goal = world.resolve_circle(h.home + Vec2::from_angle(r(12) * 6.28) * (2.0 + 11.0 * r(18)), RADIUS);
            }
            let arrived = h.pos.distance(h.goal) < 0.5;
            let want = if arrived { Vec2::ZERO } else { nav.steer(h.pos, h.goal) * speed };
            h.vel = h.vel.lerp(want, 1.0 - (-8.0 * dt).exp());
            let next = world.resolve_circle(h.pos + h.vel * dt, RADIUS);
            // A wall in the way of somebody who only strolls: another place.
            if !h.builds() && threat.is_none() && !arrived && next.distance(h.pos) < speed * dt * 0.2 {
                h.goal = h.pos;
            }
            h.pos = make_room(next, player);
            let v = h.vel.length();
            h.phase += gait::pace(v) * dt;
            if v > 0.3 {
                h.yaw = turn_to(h.yaw, h.vel.x.atan2(h.vel.y), 7.0 * dt);
            }
        }
        // They keep some room between them.
        for i in 0..self.list.len() {
            for k in 0..i {
                let d = self.list[i].pos - self.list[k].pos;
                if d.length_squared() < 0.64 && self.list[i].alive() && self.list[k].alive() {
                    let push = d.normalize_or(Vec2::X) * (0.8 - d.length()) * 0.5;
                    self.list[i].pos = world.resolve_circle(self.list[i].pos + push, RADIUS);
                    self.list[k].pos = world.resolve_circle(self.list[k].pos - push, RADIUS);
                }
            }
        }
        self.list.retain(|h| h.fall < 25.0);
    }

    fn form(&self, i: usize, death: f32, frames: &Frames) -> Form {
        let h = &self.list[i];
        let outfit = if let Job::Staff(o) = h.job { o } else { Outfit::Worker };
        let p = SoldierPose { death, ..pose(h, Vec3::new(h.pos.x, terrain_height(h.pos.x, h.pos.y), h.pos.y), outfit, 0.0) };
        Form::soldier(soldier::pose(&p, frames.of(outfit)), outfit, p.tint)
    }

    /// Gives a ragdoll to whoever has just died. The androids have another skeleton.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.list.len() {
            let a = &self.list[i];
            if a.alive() || a.job == Job::Android {
                self.list[i].limp = None;
                continue;
            }
            let (mut id, fall, push) = (a.limp, a.fall.min(1.0), Vec3::new(a.vel.x, 0.0, a.vel.y));
            limp.follow(&mut id, fall, push, false, |frames, death| self.form(i, death, frames));
            self.list[i].limp = id;
        }
    }

    pub fn render(&self, renderer: &mut Renderer, time: f32) {
        let eye = renderer.camera_pos();
        for h in &self.list {
            let ground = Vec3::new(h.pos.x, terrain_height(h.pos.x, h.pos.y), h.pos.y);
            if h.limp.is_some() || ground.distance_squared(eye) > 150.0 * 150.0 {
                continue;
            }
            // Bent over the work, up and down with the hammer
            let swing = if h.busy { (time * 7.0 + h.seed as f32).sin() * 0.5 + 0.5 } else { 0.0 };
            let Job::Staff(outfit) = h.job else {
                if h.job == Job::Android {
                    let inst = CreatureInstance {
                        pos_scale: [ground.x, ground.y, ground.z, 1.0],
                        anim_params: [h.yaw, if h.busy { time * 6.0 } else { h.phase }, if h.alive() { -1.0 } else { h.fall }],
                        color: [250, 250, 250, 0],
                    };
                    renderer.submit_creature(CreatureId::BuilderDroid, inst, ground + Vec3::Y, 1.6);
                    continue;
                }
                soldier::submit_moving(renderer, &pose(h, ground, Outfit::Worker, swing), &h.moves);
                continue;
            };
            soldier::submit_moving(renderer, &pose(h, ground, outfit, swing), &h.moves);
        }
    }
}

fn pose(h: &Hand, ground: Vec3, outfit: Outfit, swing: f32) -> SoldierPose {
    let v = h.vel.length();
    SoldierPose {
        ground,
        yaw: h.yaw,
        stride: if v < 0.15 { 0.0 } else { gait::stride(v) },
        phase: h.phase,
        move_angle: 0.0,
        lean: 0.12 * h.fear + if h.busy { 0.16 + 0.18 * swing } else { 0.0 },
        recoil: 0.0,
        reload: 0.0,
        death: h.fall,
        weapon: WeaponKind::Pistol,
        unarmed: Some(h.fear.max(swing * 0.35)),
        seated: false,
        crouch: if h.busy { 0.35 } else { 0.0 },
        prone: 0.0,
        sights: 0.0,
        tilt: 0.0, offhand: None,
        haul: None,
        outfit,
        tint: [1.0; 4],
    }
}

fn turn_to(from: f32, to: f32, step: f32) -> f32 {
    let d = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + d.clamp(-step, step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::build::Role;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn the_crew_raises_what_is_marked_and_a_bulldozer_helps() {
        let mut seconds = [0.0f32; 2];
        for (k, dozers) in [&[][..], &[Vec2::new(-30.0, 14.0)][..]].into_iter().enumerate() {
            set_ground_profile(GroundProfile::Desert);
            let mut world = World::generate(MapId::Desert);
            let mut nav = Nav::new(&world);
            let mut works = Works::default();
            works.reset(MapId::Desert, &mut world, &mut nav);
            let mut zombies = ZombieManager::new();
            zombies.set_map(&world);
            let (mut crew, mut effects) = (Crew::default(), Effects::new());
            crew.reset(MapId::Desert);
            works.place(Role::Wall, Vec2::new(-34.0, 20.0), 1);
            works.place(Role::Bunker, Vec2::new(-38.0, 10.0), 0);
            works.settle(&mut world, &mut nav);
            while works.list.iter().any(|s| !s.done()) && seconds[k] < 90.0 {
                nav.begin_frame();
                crew.update(1.0 / 30.0, &mut works, &world, &mut nav, &zombies, dozers, Vec2::ZERO, &mut effects);
                works.settle(&mut world, &mut nav);
                seconds[k] += 1.0 / 30.0;
            }
        }
        assert!(seconds[0] < 60.0 && seconds[1] < seconds[0] - 1.0, "{seconds:?}");
    }
}
