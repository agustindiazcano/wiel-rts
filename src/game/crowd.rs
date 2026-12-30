//! People of BIG CITY. They walk the sidewalks around the player, cross at the crosswalks while the
//! cars of that street have a red light, and run from shots, blasts and creatures. Nobody's looks
//! are stored in a file: clothes, skin, hair and height come from the dice.

use glam::Vec2;
use glam::Vec3;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::game::allies::make_room;
use crate::game::gait;
use crate::game::limp::Limp;
use crate::game::ragdoll::{Form, Id};
use crate::game::models::bigcity::{block_at, sides, BLOCK, BLOCKS};
use crate::game::models::terrain_height;
use crate::game::soldier::{self, Hair, Look, Outfit, SoldierPose, Wear};
use crate::game::traffic::until_green;
use crate::game::vehicles::streets::{neighbours, point, Node};
use crate::game::weapons::WeaponKind;
use crate::game::world::World;
use wiel_engine::renderer::Renderer;

/// People at once, and how far from the player they appear and leave.
pub const PEOPLE: usize = 72;
const NEAR: f32 = 38.0;
const FAR: f32 = 88.0;
/// Nobody appears closer than this in front of the camera.
const IN_SIGHT: f32 = 70.0;
const LEAVE: f32 = 105.0;
pub const RADIUS: f32 = 0.34;
const HEALTH: f32 = 45.0;
const RUN: f32 = 4.4;
/// From the curb to the middle of the sidewalk.
const WALKWAY: f32 = 2.3;
/// Seconds that a scare lasts, and that a body stays.
const SCARE: f32 = 9.0;
const BODY: f32 = 25.0;

/// Corner of a block, where two sidewalks meet.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
struct Corner {
    block: (i32, i32),
    /// On the +X and on the +Z side of the block.
    far: (bool, bool),
}

impl Corner {
    /// Where it is for somebody who walks `off` meters away from the curb. None where one of them is missing: park paths, quay, highway and open country.
    fn at(self, off: f32) -> Option<Vec2> {
        let (ix, iz) = self.block;
        let s = sides(ix, iz);
        let (a, b) = (s[self.far.0 as usize], s[2 + self.far.1 as usize]);
        let (walks, a, b) = (a.is_street() && b.is_street(), a.road(), b.road());
        if !walks {
            return None;
        }
        let low = point((ix as usize, iz as usize));
        let along = |far: bool, road: f32| if far { BLOCK - road - WALKWAY - off } else { road + WALKWAY + off };
        Some(low + Vec2::new(along(self.far.0, a), along(self.far.1, b)))
    }

    /// Where one can go from here, and the light that stops the cars on the way: around the block, or across a street.
    fn ways(self) -> [Option<(Corner, Option<(Node, Node)>)>; 4] {
        let (fx, fz) = self.far;
        let (ix, iz) = self.block;
        let across = |c: Corner, from: (i32, i32), to: (i32, i32)| {
            let inside = (0..BLOCKS).contains(&c.block.0) && (0..BLOCKS).contains(&c.block.1);
            let node = |n: (i32, i32)| (n.0 as usize, n.1 as usize);
            (inside && neighbours(node(to)).any(|n| n == node(from))).then(|| (c, Some((node(from), node(to)))))
        };
        let (lx, lz) = (ix + fx as i32, iz + fz as i32);
        [
            Some((Corner { far: (!fx, fz), ..self }, None)),
            Some((Corner { far: (fx, !fz), ..self }, None)),
            across(Corner { block: (if fx { ix + 1 } else { ix - 1 }, iz), far: (!fx, fz) }, (lx, iz + !fz as i32), (lx, lz)),
            across(Corner { block: (ix, if fz { iz + 1 } else { iz - 1 }), far: (fx, !fz) }, (ix + !fx as i32, lz), (lx, lz)),
        ]
    }
}

pub struct Person {
    moves: crate::game::clip::Moves,
    pub pos: Vec2,
    vel: Vec2,
    yaw: f32,
    phase: f32,
    /// 0 calm, 1 arms up.
    fear: f32,
    fall: f32,
    /// Its ragdoll, once dead.
    limp: Option<Id>,
    hp: f32,
    /// Seconds it keeps running, and from what.
    scared: f32,
    threat: Vec2,
    last: Corner,
    goal: Corner,
    /// Light of the street it crosses.
    light: Option<(Node, Node)>,
    /// Still at the curb, and for how long.
    waits: bool,
    waited: f32,
    /// Seconds without getting anywhere.
    stuck: f32,
    /// Seconds left of a step aside, and to which side.
    detour: (f32, f32),
    gone: f32,
    pace: f32,
    off: f32,
    look: Look,
}

impl Person {
    fn pose(&self) -> SoldierPose {
        let stride = gait::of_height(self.vel.length(), self.look.height).0;
        SoldierPose {
            ground: Vec3::new(self.pos.x, terrain_height(self.pos.x, self.pos.y), self.pos.y),
            stride,
            phase: self.phase,
            lean: 0.12 * self.fear * stride,
            death: self.fall,
            ..empty_handed(self.yaw, self.fear)
        }
    }

    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    /// Pick a consistent voice from a stable part of the pedestrian appearance.
    pub fn voice(&self) -> Option<(Vec2, bool, bool, bool)> {
        (self.alive() && self.gone <= 0.0).then_some((self.pos, self.look.shirt[0].to_bits().count_ones() % 2 == 0, self.fear > 0.35, false))
    }

    fn target(&self) -> Vec2 {
        self.goal.at(self.off).unwrap_or(self.pos)
    }
}

pub struct Crowd {
    pub list: Vec<Person>,
    rng: StdRng,
    pub on: bool,
    /// People wanted; the sandbox changes it.
    pub wanted: usize,
    fresh: bool,
    /// Last scare, and how far it is heard: for whoever is in a building.
    pub noise: Option<(Vec2, f32)>,
    /// The one that is heard farthest since the garrison listened.
    pub heard: Option<(Vec2, f32)>,
}

impl Default for Crowd {
    fn default() -> Self {
        Self { list: Vec::with_capacity(PEOPLE * 2 + 8), rng: StdRng::seed_from_u64(0xC20D), on: false, wanted: PEOPLE, fresh: true, noise: None, heard: None }
    }
}

/// Clothes, skin and hair from the dice.
pub fn dress(r: &mut StdRng) -> Look {
    const SKIN: [[f32; 3]; 6] = [[0.50, 0.31, 0.22], [0.42, 0.25, 0.17], [0.32, 0.18, 0.11], [0.22, 0.12, 0.07], [0.13, 0.07, 0.045], [0.55, 0.36, 0.27]];
    const HAIR: [[f32; 3]; 6] = [[0.03, 0.025, 0.02], [0.08, 0.045, 0.025], [0.17, 0.09, 0.04], [0.42, 0.28, 0.12], [0.30, 0.30, 0.30], [0.24, 0.07, 0.03]];
    const SHIRT: [[f32; 3]; 10] = [[0.70, 0.70, 0.68], [0.08, 0.13, 0.30], [0.42, 0.05, 0.05], [0.07, 0.20, 0.12], [0.55, 0.38, 0.10], [0.05, 0.05, 0.06], [0.26, 0.36, 0.50], [0.36, 0.14, 0.26], [0.30, 0.30, 0.32], [0.40, 0.27, 0.16]];
    const TROUSERS: [[f32; 3]; 6] = [[0.06, 0.09, 0.18], [0.10, 0.15, 0.27], [0.04, 0.04, 0.045], [0.30, 0.24, 0.16], [0.18, 0.18, 0.19], [0.14, 0.10, 0.07]];
    let tint = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k, 1.0];
    let shade = r.gen_range(0.85..1.15);
    let coat = r.gen_bool(0.35);
    Look {
        shirt: tint(SHIRT[r.gen_range(0..SHIRT.len())], if coat { shade * 0.7 } else { shade }),
        trousers: tint(TROUSERS[r.gen_range(0..TROUSERS.len())], shade),
        skin: tint(SKIN[r.gen_range(0..SKIN.len())], 1.0),
        hair: tint(HAIR[r.gen_range(0..HAIR.len())], 1.0),
        cut: [Hair::Short, Hair::Long, Hair::Short, Hair::Long, Hair::Cap, Hair::None][r.gen_range(0..6)],
        coat,
        sleeves: coat || r.gen_bool(0.4),
        height: r.gen_range(0.92..1.05),
        wear: Wear::Street,
    }
}

impl Crowd {
    /// Empties the sidewalks; `on` says whether the map has people.
    pub fn reset(&mut self, on: bool) {
        self.list.clear();
        (self.on, self.fresh) = (on, true);
        self.rng = StdRng::seed_from_u64(0xC20D);
    }

    /// People that creatures go for: alive and within `reach` of `p`.
    pub fn exposed(&self, p: Vec2, reach: f32) -> impl Iterator<Item = (usize, Vec2)> + '_ {
        self.list.iter().enumerate().filter(move |(_, c)| c.alive() && c.pos.distance_squared(p) < reach * reach).map(|(i, c)| (i, c.pos))
    }

    /// Returns true when the wound was fatal.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let c = &mut self.list[i];
        let before = c.alive();
        c.hp -= damage;
        before && !c.alive()
    }

    /// The body at `at` gets up. Returns whether there was one.
    pub fn take_body(&mut self, at: Vec2) -> bool {
        let body = self.list.iter().position(|c| !c.alive() && c.pos.distance_squared(at) < 1.0);
        body.map(|k| self.list.swap_remove(k)).is_some()
    }

    /// Everybody within `reach` of `at` runs away from it.
    pub fn alarm(&mut self, at: Vec2, reach: f32) {
        self.noise = Some((at, reach));
        self.heard = self.heard.filter(|h| h.1 > reach).or(self.noise);
        for c in &mut self.list {
            if c.alive() && c.pos.distance_squared(at) < reach * reach {
                if c.scared <= 0.0 && !c.waits && c.light.is_none() && (c.target() - c.pos).dot(at - c.pos) > 0.0 {
                    // Not toward the noise
                    std::mem::swap(&mut c.goal, &mut c.last);
                }
                (c.scared, c.threat, c.waits) = (SCARE, at, false);
            }
        }
    }

    /// The driver of a car that somebody takes gets out at `at` and runs.
    pub fn driver(&mut self, at: Vec2, thief: Vec2) {
        let (ix, iz) = block_at(at.x, at.y);
        let block = (ix.clamp(0, BLOCKS - 1), iz.clamp(0, BLOCKS - 1));
        let corners = [(false, false), (true, false), (false, true), (true, true)].map(|far| Corner { block, far });
        let far = |c: &Corner| c.at(0.0).map(|p| p.distance(at));
        let Some(goal) = corners.into_iter().filter(|c| far(c).is_some()).min_by(|a, b| far(a).unwrap_or(0.0).total_cmp(&far(b).unwrap_or(0.0))) else { return };
        if self.list.len() < self.list.capacity() {
            let mut c = self.person(at, goal, goal, 0.0);
            (c.scared, c.threat, c.fear) = (SCARE, thief, 0.6);
            self.list.push(c);
        }
    }

    fn person(&mut self, pos: Vec2, last: Corner, goal: Corner, off: f32) -> Person {
        let r = &mut self.rng;
        Person {
            moves: Default::default(),
            pos, last, goal, off, vel: Vec2::ZERO, yaw: r.gen_range(0.0..6.28), phase: r.gen_range(0.0..6.28), fear: 0.0, fall: 0.0, limp: None, hp: HEALTH, scared: 0.0, threat: Vec2::ZERO,
            light: None, waits: false, waited: 0.0, stuck: 0.0, detour: (0.0, 1.0), gone: 0.0, pace: r.gen_range(1.15..1.65), look: dress(r),
        }
    }

    fn appear(&mut self, focus: Vec2, look: Vec2, world: &World) {
        let near = if self.fresh { 7.0 } else { NEAR };
        let r = &mut self.rng;
        let at = focus + Vec2::from_angle(r.gen_range(0.0..std::f32::consts::TAU)) * r.gen_range(near..FAR);
        let block = block_at(at.x, at.y);
        if !(0..BLOCKS).contains(&block.0) || !(0..BLOCKS).contains(&block.1) {
            return;
        }
        let last = Corner { block, far: (r.gen(), r.gen()) };
        let goal = Corner { far: if r.gen() { (!last.far.0, last.far.1) } else { (last.far.0, !last.far.1) }, ..last };
        let (off, t) = (r.gen_range(-0.55..0.55), r.gen_range(0.05..0.95));
        let (Some(a), Some(b)) = (last.at(off), goal.at(off)) else { return };
        let pos = a.lerp(b, t);
        let away = pos.distance(focus);
        let free = world.resolve_circle(pos, RADIUS).distance_squared(pos) < 1e-4 && self.list.iter().all(|c| c.pos.distance_squared(pos) > 2.0);
        let seen = !self.fresh && away < IN_SIGHT && (pos - focus).dot(look) > 0.35 * away;
        if (near..FAR).contains(&away) && !seen && free {
            let mut c = self.person(pos, last, goal, off);
            c.yaw = (b - a).x.atan2((b - a).y);
            self.list.push(c);
        }
    }

    /// Next corner for somebody who got to `c.goal`.
    fn choose(rng: &mut StdRng, c: &mut Person) {
        let here = c.goal;
        let mut best: Option<(f32, Corner, Option<(Node, Node)>)> = None;
        for (next, light) in here.ways().into_iter().flatten() {
            let Some(p) = next.at(c.off) else { continue };
            let mut worth = rng.gen_range(0.0..1.0);
            if c.scared > 0.0 {
                worth = p.distance(c.threat);
            } else if next == c.last {
                worth -= 1.0;
            }
            if best.map_or(true, |b| worth > b.0) {
                best = Some((worth, next, light));
            }
        }
        let Some((_, next, light)) = best else { return };
        (c.last, c.goal, c.light) = (here, next, light);
        (c.waits, c.waited) = (light.is_some() && c.scared <= 0.0, 0.0);
    }

    /// Moves everybody. `focus` is what the player looks at, `look` the way of the camera and `time` the clock of the lights.
    pub fn update(&mut self, dt: f32, focus: Vec2, look: Vec2, player: Vec2, time: f32, world: &World) {
        if !self.on {
            return;
        }
        self.list.retain(|c| c.pos.distance_squared(focus) < LEAVE * LEAVE && c.gone < BODY && c.stuck < 12.0);
        for _ in 0..if self.fresh { 2500 } else { 4 } {
            if self.list.len() < self.wanted {
                self.appear(focus, look, world);
            }
        }
        if self.wanted == 0 {
            self.list.clear();
        }
        self.fresh = false;
        for i in 0..self.list.len() {
            let mut push = Vec2::ZERO;
            let at = self.list[i].pos;
            for (j, other) in self.list.iter().enumerate() {
                let away = at - other.pos;
                let d2 = away.length_squared();
                if j != i && other.alive() && d2 < 0.64 && d2 > 1e-6 {
                    // Each one steps to its right, so that two never block each other
                    push += (away + Vec2::new(away.y, -away.x) * 0.6) * (0.8 / d2.sqrt() - 1.0);
                }
            }
            let c = &mut self.list[i];
            if !c.alive() {
                c.fall = (c.fall + dt * 2.6).min(1.0);
                c.gone += dt;
                continue;
            }
            c.scared = (c.scared - dt).max(0.0);
            let mut to = c.target() - c.pos;
            if to.length_squared() < 0.2 {
                Self::choose(&mut self.rng, c);
                to = c.target() - c.pos;
            }
            let dir = to.normalize_or_zero();
            let mut speed = if c.scared > 0.0 { RUN } else { c.pace };
            if let Some((from, node)) = c.light {
                if c.waits {
                    c.waited += dt;
                    let need = to.length() / (c.pace * 1.35) + 1.0;
                    let coming = world.hulls.iter().any(|h| h.vel.length_squared() > 4.0 && (1..5).any(|k| h.gap(c.pos + dir * (k as f32 * 4.0) - h.vel) < 1.5));
                    c.waits = !(until_green(time, from, node) > need && !coming);
                    speed = 0.0;
                    if c.waited > 45.0 {
                        // Tired of it: around the block
                        (c.goal, c.light, c.waits) = (c.last, None, false);
                    }
                } else if c.scared <= 0.0 {
                    speed *= 1.35;
                }
            }
            let mut want = dir * speed;
            if c.detour.0 > 0.0 && speed > 0.0 {
                c.detour.0 -= dt;
                want = (Vec2::new(-dir.y, dir.x) * c.detour.1 + dir * 0.15).normalize_or_zero() * speed;
            }
            for h in &world.hulls {
                if h.xz().distance_squared(c.pos) > 900.0 {
                    continue;
                }
                let fast = h.vel.length();
                if fast < 1.2 {
                    continue;
                }
                let (way, rel) = (h.vel / fast, c.pos - h.xz());
                let (ahead, side) = (rel.dot(way), rel.dot(Vec2::new(-way.y, way.x)));
                if ahead < 0.0 || ahead > h.front + fast * 1.1 {
                    continue;
                }
                if side.abs() < h.half + 0.7 {
                    // In its way: out to the closest side
                    want = Vec2::new(-way.y, way.x) * side.signum() * RUN;
                } else if side.abs() < h.half + 2.2 && want.dot(Vec2::new(-way.y, way.x)) * side < 0.0 {
                    want = Vec2::ZERO;
                }
            }
            c.fear += ((c.scared > 0.0) as u32 as f32 - c.fear) * (5.0 * dt).min(1.0);
            c.vel += (want - c.vel) * (8.0 * dt).min(1.0);
            let before = c.pos;
            let next = make_room(c.pos + (c.vel + push * 3.0) * dt, player);
            let next = world.leave_hulls(next, RADIUS, terrain_height(next.x, next.y) + 0.05);
            c.pos = world.resolve_circle(next, RADIUS);
            let went = c.pos.distance(before) / dt.max(1e-4);
            c.stuck = if want.length_squared() > 0.5 && went < 0.3 { c.stuck + dt } else { (c.stuck - dt).max(0.0) };
            if c.stuck > 0.6 && c.detour.0 <= 0.0 {
                // Something solid ahead: one side first, then farther to the other
                c.detour = (if c.detour.1 > 0.0 { 1.0 } else { 2.0 }, -c.detour.1);
            }
            if c.stuck > 2.5 && c.light.is_none() {
                std::mem::swap(&mut c.goal, &mut c.last);
                c.stuck = 0.5;
            }
            let speed = c.vel.length();
            if speed > 0.25 {
                c.yaw = turn(c.yaw, c.vel.x.atan2(c.vel.y), 9.0 * dt);
                c.phase += gait::of_height(speed, c.look.height).1 * dt;
            } else if c.waits {
                c.yaw = turn(c.yaw, dir.x.atan2(dir.y), 4.0 * dt);
            }
        }
    }

    /// Camera in front of somebody who is up.
    pub fn portrait(&self, k: usize) -> Option<(Vec3, Vec3)> {
        let c = self.list.iter().filter(|c| c.alive()).nth(k)?;
        let ground = Vec3::new(c.pos.x, terrain_height(c.pos.x, c.pos.y), c.pos.y);
        let front = Vec3::new((c.yaw + 0.5).sin(), 0.0, (c.yaw + 0.5).cos());
        Some((ground + front * 2.3 + Vec3::Y * 1.45, ground + Vec3::Y * 0.95))
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for c in self.list.iter().filter(|c| c.limp.is_none()) {
            soldier::submit_passerby_moving(renderer, &c.pose(), &c.look, &c.moves);
        }
    }

    fn form(&self, i: usize, death: f32) -> Form {
        let c = &self.list[i];
        let p = SoldierPose { death, ..c.pose() };
        Form::passerby(soldier::plain(&p), p.ground, c.look)
    }

    /// Gives a ragdoll to whoever has just died.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.list.len() {
            let a = &self.list[i];
            if a.alive() {
                self.list[i].limp = None;
                continue;
            }
            let (mut id, fall, push) = (a.limp, a.fall, Vec3::new(a.vel.x, 0.0, a.vel.y));
            limp.follow(&mut id, fall, push, false, |_, death| self.form(i, death));
            self.list[i].limp = id;
        }
    }
}

/// Pose of somebody without a weapon.
pub fn empty_handed(yaw: f32, fear: f32) -> SoldierPose {
    SoldierPose {
        ground: Vec3::ZERO, yaw, stride: 0.0, phase: 0.0, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0, weapon: WeaponKind::Pistol,
        unarmed: Some(fear), seated: false, crouch: 0.0, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None, haul: None, outfit: Outfit::Marine, tint: [1.0; 4],
    }
}

fn turn(from: f32, to: f32, step: f32) -> f32 {
    let d = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + d.clamp(-step.max(0.0), step.max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::traffic::Traffic;
    use crate::game::vehicles::streets::width;

    const DT: f32 = 1.0 / 30.0;
    const START: Vec2 = Vec2::new(32.0, 96.0);

    #[test]
    fn people_cross_among_the_cars_without_being_run_over() {
        set_ground_profile(GroundProfile::BigCity);
        let mut world = World::generate(MapId::BigCity);
        let (mut traffic, mut crowd) = (Traffic::default(), Crowd::default());
        traffic.reset(true);
        crowd.reset(true);
        let (mut crossed, mut walked, mut hits, mut driven, mut worst) = (0, 0.0, 0, 0.0, 0.0f32);
        for k in 0..(150.0 / DT) as usize {
            world.people.clear();
            world.people.extend(crowd.list.iter().map(|c| c.pos));
            traffic.update(DT, START, Vec2::ZERO, &world);
            world.clear_hulls();
            traffic.list_hulls(&mut world);
            let before = crowd.list.iter().filter(|c| c.light.is_some() && !c.waits).count();
            crowd.update(DT, START, Vec2::ZERO, Vec2::splat(9999.0), traffic.time, &world);
            crossed += (crowd.list.iter().filter(|c| c.light.is_some() && !c.waits).count() > before) as u32;
            walked += crowd.list.iter().map(|c| c.vel.length() * DT).sum::<f32>();
            driven += traffic.cars.iter().map(|c| c.speed * DT).sum::<f32>();
            for c in &crowd.list {
                if c.stuck > 5.0 && c.stuck < 5.05 {
                    println!("stuck at {:.1} s: {:.1} to {:.1} crossing {:?}", k as f32 * DT, c.pos, c.target(), c.light);
                }
                worst = worst.max(c.stuck);
                if world.hulls.iter().any(|h| h.vel.length() > 1.5 && h.gap(c.pos) < 0.2) {
                    hits += 1;
                    if hits < 6 {
                        println!("hit at {:.1} s: {:.1} crossing {:?}", k as f32 * DT, c.pos, c.light);
                    }
                }
            }
        }
        println!("{} people walked {walked:.0} m, crossed {crossed} times, cars went {driven:.0} m, stuck {worst:.1} s", crowd.list.len());
        assert!(crowd.list.len() >= PEOPLE - 3);
        assert_eq!(hits, 0);
        assert!(crossed > 25 && walked > 2500.0);
        assert!(driven > 8000.0, "the people stopped the traffic: {driven}");
    }

    #[test]
    fn a_shot_clears_the_sidewalk_around_it() {
        set_ground_profile(GroundProfile::BigCity);
        let world = World::generate(MapId::BigCity);
        let mut crowd = Crowd::default();
        crowd.reset(true);
        crowd.update(DT, START, Vec2::ZERO, START, 0.0, &world);
        let close = |c: &Crowd| c.exposed(START, 28.0).map(|e| e.0).collect::<Vec<_>>();
        let there = close(&crowd);
        assert!(there.len() >= 3, "only {} people close", there.len());
        let mean = |c: &Crowd| there.iter().map(|&i| c.list[i].pos.distance(START)).sum::<f32>() / there.len() as f32;
        let before = mean(&crowd);
        crowd.alarm(START, 30.0);
        for _ in 0..180 {
            crowd.update(DT, START, Vec2::ZERO, START, 0.0, &world);
        }
        let after = mean(&crowd);
        println!("{} people, from {before:.0} m to {after:.0} m", there.len());
        assert!(after > before + 8.0);
        assert!(crowd.list.iter().any(|c| c.fear > 0.8));
        assert!(crowd.hurt(there[0], 100.0) && !crowd.hurt(there[0], 1.0));
    }

    /// Every crossing on foot goes over a road that has a light for its cars.
    #[test]
    fn crosswalks_join_corners_across_one_street() {
        for ix in 0..BLOCKS {
            for iz in 0..BLOCKS {
                for far in [(false, false), (true, false), (false, true), (true, true)] {
                    let c = Corner { block: (ix, iz), far };
                    let Some(a) = c.at(0.0) else { continue };
                    for (next, light) in c.ways().into_iter().flatten() {
                        let (Some((from, to)), Some(b)) = (light, next.at(0.0)) else { continue };
                        let across = 2.0 * (width(from, to) + WALKWAY);
                        assert!((a.distance(b) - across).abs() < 3.1, "{c:?} to {next:?}: {} for {across}", a.distance(b));
                    }
                }
            }
        }
    }
}
