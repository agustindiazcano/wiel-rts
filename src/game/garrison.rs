//! The soldiers of the military base of BIG CITY: sentries at the gates, patrols, a platoon that
//! drills, mechanics and whoever talks between the barracks. They leave people alone and shoot at
//! the creatures that come close. They only exist around the player.

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use wiel_engine::renderer::Renderer;

use super::allies::{make_room, AllyShot};
use super::ballistics::Zone;
use super::gait;
use super::crowd::empty_handed;
use super::limp::{Frames, Limp};
use super::ragdoll::{Form, Id};
use super::models::bigcity::{middle, BASE, BASE_SIDE, BLOCK};
use super::models::terrain_height;
use super::soldier::{self, muzzle_world, Outfit, SoldierPose};
use super::weapons::WeaponKind;
use super::world::bigcity::base_gates;
use super::world::World;
use super::zombie::ZombieManager;

pub const RADIUS: f32 = 0.36;
const HEALTH: f32 = 120.0;
/// Meters from the player to the base with which it comes alive, and to a soldier that is drawn.
const AWAKE: f32 = 150.0;
const SHOWN: f32 = 150.0;
const SIGHT: f32 = 42.0;
const DAMAGE: f32 = 24.0;
/// Seconds between the shots of a burst and between bursts, and shots of each one.
const PACE: f32 = 0.11;
const BREATH: f32 = 0.9;
const BURST: u8 = 4;
/// Seconds that they stay on guard after a noise.
const WARY: f32 = 6.0;
const WALK: f32 = 1.25;
const RUN: f32 = 3.6;
/// Meters behind its place from which a group waits for somebody.
const LAG: f32 = 1.5;
/// Seconds of the drill to about-face.
const HALT: f32 = 3.0;
/// Meters that the platoon marches.
const YARD: f32 = 30.0;
const GROUPS: usize = 4;

#[derive(Copy, Clone, Debug, PartialEq)]
enum Duty {
    /// Still at its place, looking around by this much.
    Post(f32),
    /// Talks to somebody in front of it.
    Talk,
    /// Kneels by a vehicle, at work.
    Repair,
    /// Marches with the platoon, back and forth.
    Drill,
    /// Around a rectangle of the lanes of the base, this many meters ahead.
    Patrol { group: usize, lo: Vec2, hi: Vec2, ahead: f32 },
}

pub struct Trooper {
    moves: crate::game::clip::Moves,
    pub pos: Vec2,
    home: Vec2,
    face: f32,
    duty: Duty,
    outfit: Outfit,
    yaw: f32,
    phase: f32,
    speed: f32,
    hp: f32,
    fall: f32,
    /// Its ragdoll, once dead.
    limp: Option<Id>,
    /// Seconds on guard, and what against.
    wary: f32,
    threat: Vec2,
    target: Option<usize>,
    look: f32,
    cooldown: f32,
    burst: u8,
    aim: f32,
    recoil: f32,
}

impl Trooper {
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    fn ground(&self) -> Vec3 {
        Vec3::new(self.pos.x, terrain_height(self.pos.x, self.pos.y), self.pos.y)
    }

    /// Where it has to be after its group walked `walked` meters (seconds for the drill), and where it looks.
    fn place(&self, clock: f32, walked: &[f32; GROUPS]) -> (Vec2, f32) {
        match self.duty {
            Duty::Post(turn) => (self.home, self.face + (clock * 0.35 + self.home.x).sin() * turn),
            Duty::Talk => (self.home, self.face + (clock * 0.5 + self.home.y).sin() * 0.2),
            Duty::Repair => (self.home, self.face),
            Duty::Drill => {
                let (along, yaw) = march(walked[0]);
                (self.home + Vec2::X * along, yaw)
            }
            Duty::Patrol { group, lo, hi, ahead } => around(lo, hi, walked[group] + ahead),
        }
    }
}

/// How far along the yard the platoon is after `t` seconds, and where it looks.
fn march(t: f32) -> (f32, f32) {
    let go = YARD / WALK;
    let t = t % ((go + HALT) * 2.0);
    let (t, back) = if t < go + HALT { (t, false) } else { (t - go - HALT, true) };
    let along = (t * WALK).min(YARD);
    let turned = ((t - go) / HALT * 2.0 - 0.5).clamp(0.0, 1.0);
    (if back { YARD - along } else { along }, PI * 0.5 + PI * (back as u32 as f32 + turned))
}

/// The point `s` meters along the sides of a rectangle, and the way there.
fn around(lo: Vec2, hi: Vec2, s: f32) -> (Vec2, f32) {
    let size = hi - lo;
    let s = s.rem_euclid((size.x + size.y) * 2.0);
    if s < size.x {
        (Vec2::new(lo.x + s, lo.y), PI * 0.5)
    } else if s < size.x + size.y {
        (Vec2::new(hi.x, lo.y + s - size.x), 0.0)
    } else if s < size.x * 2.0 + size.y {
        (Vec2::new(hi.x - (s - size.x - size.y), hi.y), -PI * 0.5)
    } else {
        (Vec2::new(lo.x, hi.y - (s - size.x * 2.0 - size.y)), PI)
    }
}

fn turn(from: f32, to: f32, most: f32) -> f32 {
    from + ((to - from + PI).rem_euclid(PI * 2.0) - PI).clamp(-most, most)
}

pub struct Garrison {
    pub list: Vec<Trooper>,
    clock: f32,
    /// Seconds of the drill and meters of each patrol: they stop while somebody fights or is left behind.
    walked: [f32; GROUPS],
}

impl Default for Garrison {
    fn default() -> Self {
        Self { list: Vec::with_capacity(96), clock: 0.0, walked: [0.0; GROUPS] }
    }
}

/// Corners of the base.
fn grounds() -> (Vec2, Vec2) {
    let c = middle(BASE.0, BASE.1);
    let lo = Vec2::new(c.x, c.z) - BLOCK * 0.5;
    (lo, lo + BLOCK * BASE_SIDE as f32)
}

impl Garrison {
    /// Everybody at their place; nobody where `on` is false.
    pub fn reset(&mut self, on: bool) {
        self.list.clear();
        (self.clock, self.walked) = (0.0, [0.0; GROUPS]);
        if !on {
            return;
        }
        let (lo, _) = grounds();
        let block = |a: i32, b: i32| lo + (Vec2::new(a as f32, b as f32) + 0.5) * BLOCK;
        for (at, out) in base_gates() {
            let (way, side) = (Vec2::new(out.sin(), out.cos()), Vec2::new(out.cos(), -out.sin()));
            for s in [-1.0f32, 1.0] {
                self.enlist(at + side * s * 5.0 - way * 1.4, out, Duty::Post(0.5));
            }
        }
        // The platoon and its sergeant, in the free half of the yard with the radios
        let yard = block(1, 1) - Vec2::new(YARD * 0.5, 22.0);
        for i in 0..4 {
            for j in 0..4 {
                self.enlist(yard + Vec2::new(i as f32 * 1.5 - 2.25, j as f32 * 1.4 - 2.1), PI * 0.5, Duty::Drill);
            }
        }
        self.enlist(yard + Vec2::new(0.0, 4.2), PI * 0.5, Duty::Drill);
        // In pairs along the lanes between the blocks
        let lane = |a: i32, b: i32| lo + Vec2::new(a as f32, b as f32) * BLOCK;
        for (group, a, b, from) in [(1, lane(1, 1), lane(3, 3), 40.0), (2, lane(1, 1), lane(2, 2), 0.0), (3, lane(2, 2), lane(3, 3), 90.0)] {
            for k in 0..2 {
                let duty = Duty::Patrol { group, lo: a + 1.5, hi: b - 1.5, ahead: from - k as f32 * 1.7 };
                self.enlist(a, 0.0, duty);
            }
        }
        for a in 0..BASE_SIDE {
            // Between the barracks, face to face
            let c = block(a, 0);
            for (u, v) in [(-6.0f32, 1.2f32), (7.0, 0.6)] {
                for s in [-1.0f32, 1.0] {
                    self.enlist(c + Vec2::new(u + s * 0.75, v), -s * PI * 0.5, Duty::Talk);
                }
            }
            // By the tanks and the trucks
            let c = block(a, 2);
            self.enlist(c + Vec2::new(if a == 0 { -3.0 } else { -10.0 }, -5.0), PI * 0.5, Duty::Repair);
            self.enlist(c + Vec2::new(10.0, 3.6), 0.0, Duty::Post(0.6));
        }
        let (clock, walked) = (self.clock, self.walked);
        for t in &mut self.list {
            (t.pos, t.yaw) = t.place(clock, &walked);
        }
    }

    fn enlist(&mut self, home: Vec2, face: f32, duty: Duty) {
        let k = self.list.len();
        let outfit = match duty {
            Duty::Repair => Outfit::Worker,
            _ if k % 5 == 3 => Outfit::MarineF,
            _ => Outfit::Marine,
        };
        self.list.push(Trooper {
            moves: Default::default(),
            pos: home, home, face, duty, outfit, yaw: face, phase: if duty == Duty::Drill { 0.0 } else { k as f32 * 1.3 }, speed: 0.0, hp: HEALTH, fall: 0.0, limp: None,
            wary: 0.0, threat: Vec2::ZERO, target: None, look: k as f32 * 0.037 % 0.4, cooldown: 0.0, burst: BURST, aim: 0.0, recoil: 0.0,
        });
    }

    /// Those that creatures go for: alive and within `reach` of `p`.
    pub fn exposed(&self, p: Vec2, reach: f32) -> impl Iterator<Item = (usize, Vec2)> + '_ {
        self.list.iter().enumerate().filter(move |(_, t)| t.alive() && t.pos.distance_squared(p) < reach * reach).map(|(i, t)| (i, t.pos))
    }

    /// Returns true when the wound was fatal.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let t = &mut self.list[i];
        let before = t.alive();
        t.hp -= damage;
        before && !t.alive()
    }

    /// The body at `at` gets up. Returns whether there was one.
    pub fn take_body(&mut self, at: Vec2) -> bool {
        let body = self.list.iter().position(|t| !t.alive() && t.pos.distance_squared(at) < 1.0);
        body.map(|k| self.list.swap_remove(k)).is_some()
    }

    /// Whoever hears a noise at `at` looks there, ready to shoot.
    fn alarm(&mut self, at: Vec2, reach: f32) {
        for t in self.list.iter_mut().filter(|t| t.pos.distance_squared(at) < reach * reach) {
            (t.wary, t.threat) = (WARY, at);
        }
    }

    pub fn is_near(&self, p: Vec2) -> bool {
        let (lo, hi) = grounds();
        !self.list.is_empty() && p.distance_squared(p.clamp(lo, hi)) < AWAKE * AWAKE
    }

    /// Moves everybody and leaves in `shots` what they fire. `noise` is the last one and how far it is heard.
    pub fn update(&mut self, dt: f32, player: Vec2, focus: Vec2, noise: Option<(Vec2, f32)>, zombies: &ZombieManager, world: &World, shots: &mut Vec<AllyShot>) {
        if !self.is_near(focus) {
            return;
        }
        if let Some((at, reach)) = noise {
            self.alarm(at, reach);
        }
        self.clock += dt;
        let mut held = [false; GROUPS];
        for t in self.list.iter().filter(|t| t.alive()) {
            let group = match t.duty {
                Duty::Drill => 0,
                Duty::Patrol { group, .. } => group,
                _ => continue,
            };
            held[group] |= t.wary > 0.0 || t.place(self.clock, &self.walked).0.distance_squared(t.pos) > LAG * LAG;
        }
        for (k, w) in self.walked.iter_mut().enumerate().filter(|(k, _)| !held[*k]) {
            *w += dt * if k == 0 { 1.0 } else { WALK };
        }
        let (clock, walked) = (self.clock, self.walked);
        for t in &mut self.list {
            if !t.alive() {
                t.fall = (t.fall + dt * 2.6).min(1.0);
                continue;
            }
            t.wary = (t.wary - dt).max(0.0);
            t.cooldown = (t.cooldown - dt).max(0.0);
            t.recoil = (t.recoil - dt * 9.0).max(0.0);
            t.look -= dt;
            if t.look <= 0.0 || t.target.is_some_and(|k| !zombies.is_alive(k)) {
                t.look = 0.4;
                let eye = t.ground() + Vec3::Y * 1.6;
                t.target = zombies.find_in_sight(eye, SIGHT, |p| world.in_sight(eye, p));
            }
            if let Some(k) = t.target {
                (t.wary, t.threat) = (WARY, zombies.position(k));
            }
            // On guard they stay where they are
            let ready = t.wary > 0.0;
            let (goal, face) = if ready { (t.pos, (t.threat.x - t.pos.x).atan2(t.threat.y - t.pos.y)) } else { t.place(clock, &walked) };
            let to = goal - t.pos;
            let far = to.length();
            let pace = if far > LAG * 2.0 { RUN } else { WALK * 1.5 };
            let before = t.pos;
            let next = make_room(t.pos + to.normalize_or_zero() * far.min(pace * dt), player);
            if next != t.pos {
                let next = world.leave_hulls(next, RADIUS, terrain_height(next.x, next.y) + 0.05);
                t.pos = world.resolve_circle(next, RADIUS);
            }
            let went = t.pos - before;
            t.speed += (went.length() / dt.max(1e-4) - t.speed) * (10.0 * dt).min(1.0);
            t.phase += if t.speed > 0.2 { gait::pace(t.speed) * dt } else { 0.0 };
            let heading = if far > 0.4 && went.length_squared() > 1e-6 { went.x.atan2(went.y) } else { face };
            t.yaw = turn(t.yaw, heading, if ready { 7.0 } else { 4.0 } * dt);
            let armed = t.duty != Duty::Repair;
            t.aim += ((t.target.is_some() && armed) as u32 as f32 - t.aim) * (8.0 * dt).min(1.0);
            let Some(k) = t.target.filter(|_| armed && t.aim > 0.8 && t.cooldown <= 0.0) else { continue };
            let muzzle = muzzle_world(t.ground(), t.yaw, WeaponKind::AssaultRifle);
            let dir = (zombies.aim_point(k, Zone::Torso) - muzzle).normalize_or(Vec3::Z);
            if Vec2::new(dir.x, dir.z).normalize_or_zero().dot(Vec2::new(t.yaw.sin(), t.yaw.cos())) < 0.98 {
                continue;
            }
            t.burst -= 1;
            // Not all of the shots go where they should
            let stray = Vec3::new((clock * 37.0 + t.home.x).sin(), (clock * 53.0 + t.home.y).sin() * 0.6, (clock * 41.0).cos()) * 0.018;
            t.cooldown = if t.burst == 0 { BREATH } else { PACE };
            t.burst = if t.burst == 0 { BURST } else { t.burst };
            t.recoil = 1.0;
            shots.push(AllyShot { muzzle, dir: (dir + stray).normalize(), range: SIGHT + 10.0, damage: DAMAGE, weapon: WeaponKind::AssaultRifle });
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for t in self.list.iter().filter(|t| t.limp.is_none() && t.pos.distance_squared(Vec2::new(eye.x, eye.z)) < SHOWN * SHOWN) {
            soldier::submit_moving(renderer, &self.pose(t), &t.moves);
        }
    }

    fn pose(&self, t: &Trooper) -> SoldierPose {
        let works = t.duty == Duty::Repair && t.wary <= 0.0;
        SoldierPose {
            ground: t.ground(),
            stride: if t.speed < 0.2 { 0.0 } else { gait::stride(t.speed) },
            phase: t.phase,
            death: t.fall,
            recoil: t.recoil,
            sights: t.aim,
            weapon: WeaponKind::AssaultRifle,
            // Off guard the rifle is not in the hands of whoever drills or talks
            unarmed: match t.duty {
                Duty::Repair => Some(if works { 0.30 + 0.08 * (self.clock * 3.0).sin() } else { 0.0 }),
                Duty::Talk | Duty::Drill => (t.wary <= 0.0).then_some(0.0),
                _ => None,
            },
            crouch: if works { 0.9 } else { 0.0 },
            outfit: t.outfit,
            ..empty_handed(t.yaw, 0.0)
        }
    }

    fn form(&self, i: usize, death: f32, frames: &Frames) -> Form {
        let p = SoldierPose { death, ..self.pose(&self.list[i]) };
        let bones = soldier::pose(&p, frames.of(p.outfit));
        Form::Soldier { bones, outfit: p.outfit, tint: p.tint, weapon: p.unarmed.is_none().then_some(p.weapon), lost: 0 }
    }

    /// Gives a ragdoll to whoever has just died.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.list.len() {
            let a = &self.list[i];
            if a.alive() {
                self.list[i].limp = None;
                continue;
            }
            let (mut id, fall, push) = (a.limp, a.fall, Vec3::new(a.yaw.sin(), 0.0, a.yaw.cos()) * a.speed);
            limp.follow(&mut id, fall, push, false, |frames, death| self.form(i, death, frames));
            self.list[i].limp = id;
        }
    }
}

#[cfg(test)]
mod tests;
