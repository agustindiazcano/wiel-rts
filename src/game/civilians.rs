//! Scientists and workers of LV-2, and the containment alarm that turns their shift into a rout.
//! The colonists of CHIMERA are the same people: they come out of a ship and work at several places.

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::game::models::terrain_height;
use wiel_engine::renderer::Renderer;
use crate::game::allies::make_room;
use crate::game::gait;
use crate::game::limp::{Frames, Limp};
use crate::game::ragdoll::{Form, Id};
use crate::game::nav::Nav;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::refinery::{HABITAT_DOORS, WAREHOUSE};
use crate::game::world::World;
use crate::game::models::machines::{HOLD_Y, HOLD_Z, RAMP};

const COUNT: usize = 30;
pub const RADIUS: f32 = 0.38;
const HEALTH: f32 = 45.0;
const STROLL: f32 = 1.25;
const RUN: f32 = 4.6;

#[derive(Copy, Clone, Debug, PartialEq)]
enum State {
    /// In the hold of the ship, until the timer ends: then down the ramp.
    Aboard(f32),
    /// From the ramp to its place of work.
    Arriving,
    /// At work until the timer ends.
    Busy(f32),
    Walking(Vec2),
    /// Frozen by the sirens until the timer ends.
    Startled(f32),
    /// Running to one of the shelters.
    Fleeing(usize),
    /// Behind the door of a shelter.
    Safe,
    Dead,
    /// The infection has taken the body: it walks among the hostiles.
    Turned,
}

pub struct Civilian {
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
    state: State,
    outfit: Outfit,
    tint: [f32; 4],
    /// Middle of the place where it works, and how far it strolls.
    home: Vec2,
    range: Vec2,
    /// Share of the infection that it takes to turn.
    pub load: f32,
}

impl Civilian {
    /// Its body is on the ground.
    pub fn dead(&self) -> bool {
        self.state == State::Dead
    }

    /// Still out there: a target for the creatures.
    pub fn exposed(&self) -> bool {
        !matches!(self.state, State::Safe | State::Dead | State::Turned)
    }

    /// Identity and fear for nearby dialogue. People still aboard or in a shelter cannot be heard.
    pub fn voice(&self) -> Option<(Vec2, bool, bool, bool)> {
        if self.hp <= 0.0 || matches!(self.state, State::Aboard(_) | State::Arriving | State::Safe | State::Dead | State::Turned) {
            return None;
        }
        let female = self.outfit == Outfit::ScientistF;
        let scientist = matches!(self.outfit, Outfit::ScientistM | Outfit::ScientistF);
        Some((self.pos, female, self.fear > 0.35, scientist))
    }
}

pub struct Civilians {
    pub list: Vec<Civilian>,
    rng: StdRng,
    /// Shelters.
    doors: &'static [Vec2],
    /// Ship that they come out of, with its ramp to +Z.
    ship: Option<Vec2>,
}

impl Default for Civilians {
    fn default() -> Self {
        Self { list: Vec::with_capacity(COUNT), rng: StdRng::seed_from_u64(0x0C1), doors: &HABITAT_DOORS, ship: None }
    }
}

impl Civilians {
    /// Spreads the shift over the warehouse.
    pub fn spawn(&mut self, nav: &Nav) {
        self.clear(&HABITAT_DOORS, None);
        self.post(COUNT, WAREHOUSE, Vec2::new(18.5, 12.5), nav);
    }

    /// Nobody left, and where those who come next take shelter and arrive from.
    pub fn clear(&mut self, doors: &'static [Vec2], ship: Option<Vec2>) {
        self.list.clear();
        (self.doors, self.ship) = (doors, ship);
    }

    /// `n` people already at work around `home`.
    pub fn post(&mut self, n: usize, home: Vec2, range: Vec2, nav: &Nav) {
        let goal = self.list.len() + n;
        while self.list.len() < goal {
            let pos = self.spot(home, range);
            if nav.is_blocked(pos) || self.list.iter().any(|c| c.pos.distance_squared(pos) < 1.6) {
                continue;
            }
            let state = State::Busy(self.rng.gen_range(0.5..7.0));
            let yaw = self.rng.gen_range(0.0..6.28);
            self.push(pos, yaw, state, home, range);
        }
    }

    /// One more in the hold of the ship, behind the previous ones, bound for `home`.
    pub fn board(&mut self, home: Vec2, range: Vec2) {
        let Some(ship) = self.ship else { return };
        let k = self.list.iter().filter(|c| matches!(c.state, State::Aboard(_))).count();
        let pos = ship + Vec2::new(if k % 2 == 0 { -0.8 } else { 0.8 }, 12.5 - (k / 2) as f32 * 1.4);
        self.push(pos, 0.0, State::Aboard(2.6 + 0.45 * k as f32), home, range);
    }

    /// Whoever is still on the way appears at its place of work.
    pub fn hurry(&mut self, nav: &Nav) {
        for i in 0..self.list.len() {
            let c = &self.list[i];
            if matches!(c.state, State::Aboard(_) | State::Arriving) {
                let (home, range) = (c.home, c.range);
                let spot = (0..40).map(|_| self.spot(home, range)).find(|&p| !nav.is_blocked(p)).unwrap_or(home);
                (self.list[i].pos, self.list[i].state) = (spot, State::Busy(1.0));
            }
        }
    }

    fn push(&mut self, pos: Vec2, yaw: f32, state: State, home: Vec2, range: Vec2) {
        const OUTFITS: [Outfit; 5] = [Outfit::ScientistM, Outfit::Worker, Outfit::ScientistF, Outfit::Worker, Outfit::ScientistM];
        let k = self.list.len();
        let shade = self.rng.gen_range(0.86..1.08);
        self.list.push(Civilian {
            moves: Default::default(),
            pos,
            vel: Vec2::ZERO,
            yaw,
            phase: self.rng.gen_range(0.0..6.28),
            fear: 0.0,
            fall: 0.0,
            limp: None,
            hp: HEALTH,
            state,
            outfit: OUTFITS[k % OUTFITS.len()],
            tint: [shade, shade, shade, 1.0],
            home,
            range,
            load: 0.0,
        });
    }

    fn spot(&mut self, home: Vec2, range: Vec2) -> Vec2 {
        home + Vec2::new(self.rng.gen_range(-range.x..range.x), self.rng.gen_range(-range.y..range.y))
    }

    /// The infection takes the body, alive or dead. `None` if it is no longer there.
    pub fn turn(&mut self, i: usize) -> Option<Vec2> {
        let c = &mut self.list[i];
        if matches!(c.state, State::Safe | State::Turned) {
            return None;
        }
        c.state = State::Turned;
        Some(c.pos)
    }

    pub fn panic(&mut self) {
        for c in &mut self.list {
            if c.exposed() {
                c.state = State::Startled(self.rng.gen_range(0.4..7.5));
            }
        }
    }

    /// Returns true when the wound was fatal.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let c = &mut self.list[i];
        if !c.exposed() {
            return false;
        }
        c.hp -= damage;
        if c.hp <= 0.0 {
            c.state = State::Dead;
        }
        c.hp <= 0.0
    }

    /// The body at `at` gets up. Returns whether there was one.
    pub fn take_body(&mut self, at: Vec2) -> bool {
        let body = self.list.iter_mut().find(|c| c.state == State::Dead && c.pos.distance_squared(at) < 1.0);
        body.map(|c| c.state = State::Turned).is_some()
    }

    /// People still exposed, in a shelter and dead.
    pub fn tally(&self) -> [u32; 3] {
        let count = |f: fn(&Civilian) -> bool| self.list.iter().filter(|c| f(c)).count() as u32;
        [count(Civilian::exposed), count(|c| c.state == State::Safe), count(|c| matches!(c.state, State::Dead | State::Turned))]
    }

    /// Moves everybody. Returns how many reached a shelter in this step.
    pub fn update(&mut self, dt: f32, world: &World, nav: &mut Nav, player: Vec2) -> u32 {
        let mut rescued = 0;
        for i in 0..self.list.len() {
            let mut push = Vec2::ZERO;
            let at = self.list[i].pos;
            for (j, other) in self.list.iter().enumerate() {
                let away = at - other.pos;
                let d2 = away.length_squared();
                if j != i && other.exposed() && d2 < 0.72 && d2 > 1e-6 {
                    push += away * (0.85 / d2.sqrt() - 1.0);
                }
            }
            // A stroll only goes where the way is clear, so it never needs a path of its own.
            let next = self.spot(self.list[i].home, self.list[i].range);
            let pause = self.rng.gen_range(2.5..9.0);
            let c = &mut self.list[i];
            let mut want = Vec2::ZERO;
            match c.state {
                State::Turned => continue,
                State::Aboard(t) => {
                    c.state = State::Aboard(t - dt);
                    if t <= 0.0 {
                        // Straight down the ramp: the walls of the ship are on both sides.
                        c.vel += (Vec2::Y * STROLL * 1.7 - c.vel) * (6.0 * dt).min(1.0);
                        c.pos += c.vel * dt;
                        c.phase += gait::pace(c.vel.length()) * dt;
                        if self.ship.map_or(true, |s| c.pos.y > s.y + HOLD_Z + RAMP + 0.5) {
                            c.state = State::Arriving;
                        }
                    }
                    continue;
                }
                State::Arriving => {
                    want = nav.steer(c.pos, c.home) * STROLL * 2.0;
                    if (c.pos - c.home).abs().cmplt(c.range.max(Vec2::splat(2.0))).all() {
                        c.state = State::Busy(pause * 0.3);
                    }
                }
                State::Dead => {
                    c.fall = (c.fall + dt * 2.6).min(1.0);
                    continue;
                }
                State::Safe => continue,
                State::Busy(t) if t > 0.0 => {
                    c.state = State::Busy(t - dt);
                    // Look at the soldiers when they walk by
                    let to = player - c.pos;
                    if to.length_squared() < 20.0 {
                        c.yaw = turn(c.yaw, to.x.atan2(to.y), 3.0 * dt);
                    }
                }
                State::Busy(_) => {
                    if !nav.is_blocked(next) && nav.clear(c.pos, next) {
                        c.state = State::Walking(next);
                    }
                }
                State::Walking(goal) => {
                    let to = goal - c.pos;
                    want = to.normalize_or_zero() * STROLL;
                    if to.length_squared() < 0.16 || !nav.clear(c.pos, goal) {
                        c.state = State::Busy(pause);
                    }
                }
                State::Startled(t) if t > 0.0 => {
                    c.state = State::Startled(t - dt);
                    c.yaw += (t * 9.0).sin() * 2.5 * dt;
                }
                State::Startled(_) => c.state = State::Fleeing(if self.doors.len() > 2 { closest(self.doors, c.pos) } else { i % self.doors.len() }),
                State::Fleeing(k) => {
                    let door = self.doors[k];
                    want = nav.steer(c.pos, door) * RUN;
                    if c.pos.distance_squared(door) < 1.4 {
                        c.state = State::Safe;
                        rescued += 1;
                        continue;
                    }
                }
            }
            let scared = matches!(c.state, State::Startled(_) | State::Fleeing(_));
            c.fear += (scared as u32 as f32 - c.fear) * (5.0 * dt).min(1.0);
            c.vel += (want - c.vel) * (8.0 * dt).min(1.0);
            c.pos = world.resolve_circle(make_room(c.pos + (c.vel + push * 3.0) * dt, player), RADIUS);
            let speed = c.vel.length();
            if speed > 0.25 {
                c.yaw = turn(c.yaw, c.vel.x.atan2(c.vel.y), 9.0 * dt);
                c.phase += gait::pace(speed) * dt;
            }
        }
        rescued
    }

    fn pose(&self, c: &Civilian) -> SoldierPose {
        let stride = gait::stride(c.vel.length());
        SoldierPose {
            ground: Vec3::new(c.pos.x, terrain_height(c.pos.x, c.pos.y) + self.ship.map_or(0.0, |s| on_ramp(c.pos - s)), c.pos.y),
            yaw: c.yaw,
            stride: if c.vel.length_squared() < 0.02 { 0.0 } else { stride },
            phase: c.phase,
            move_angle: 0.0,
            lean: 0.12 * c.fear * stride,
            recoil: 0.0,
            reload: 0.0,
            death: c.fall,
            weapon: WeaponKind::Pistol,
            unarmed: Some(c.fear),
            seated: false, crouch: 0.0, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None,
            haul: None,
            outfit: c.outfit,
            tint: c.tint,
        }
    }

    fn form(&self, i: usize, death: f32, frames: &Frames) -> Form {
        let p = SoldierPose { death, ..self.pose(&self.list[i]) };
        Form::soldier(soldier::pose(&p, frames.of(p.outfit)), p.outfit, p.tint)
    }

    /// Gives a ragdoll to whoever has just died.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.list.len() {
            let a = &self.list[i];
            if !a.dead() {
                self.list[i].limp = None;
                continue;
            }
            let (mut id, fall, push) = (a.limp, a.fall, Vec3::new(a.vel.x, 0.0, a.vel.y));
            limp.follow(&mut id, fall, push, false, |frames, death| self.form(i, death, frames));
            self.list[i].limp = id;
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for c in &self.list {
            if matches!(c.state, State::Safe | State::Turned) || c.limp.is_some() {
                continue;
            }
            soldier::submit_moving(renderer, &self.pose(c), &c.moves);
        }
    }
}

/// Height over the ground of somebody at `p` from the middle of the ship, in its hold or on its ramp.
fn on_ramp(p: Vec2) -> f32 {
    if p.x.abs() > 4.0 || p.y < -4.0 { 0.0 } else { HOLD_Y * (1.0 - (p.y - HOLD_Z) / (RAMP * 0.95)).clamp(0.0, 1.0) }
}

fn closest(doors: &[Vec2], p: Vec2) -> usize {
    (0..doors.len()).min_by(|&a, &b| doors[a].distance_squared(p).total_cmp(&doors[b].distance_squared(p))).unwrap_or(0)
}

fn turn(from: f32, to: f32, step: f32) -> f32 {
    let d = (to - from + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    from + d.clamp(-step.max(0.0), step.max(0.0))
}

/// Seconds of calm after the squad enters the warehouse.
const CALM: f32 = 11.0;
/// From the first siren until the containers burst.
const WARNING: f32 = 4.5;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Stage {
    /// Nobody entered the warehouse yet.
    Approach,
    Calm(f32),
    Alarm(f32),
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Incident {
    /// Sirens go off.
    Alarm,
    /// Containers burst and the creatures come out.
    Breach,
}

/// Script of the contamination.
pub struct Outbreak {
    pub stage: Stage,
}

impl Outbreak {
    pub fn new() -> Self {
        Self { stage: Stage::Approach }
    }

    pub fn update(&mut self, dt: f32, inside: bool) -> Option<Incident> {
        match self.stage {
            Stage::Approach if inside => self.stage = Stage::Calm(0.0),
            Stage::Approach => {}
            Stage::Calm(t) if t + dt < CALM => self.stage = Stage::Calm(t + dt),
            Stage::Calm(_) => {
                self.stage = Stage::Alarm(0.0);
                return Some(Incident::Alarm);
            }
            Stage::Alarm(t) => {
                self.stage = Stage::Alarm(t + dt);
                if t < WARNING && t + dt >= WARNING {
                    return Some(Incident::Breach);
                }
            }
        }
        None
    }

    /// The sirens stay in the background once the message is clear.
    pub fn siren_gain(&self) -> f32 {
        match self.stage {
            Stage::Alarm(t) => 0.17 - 0.12 * ((t - 9.0) / 5.0).clamp(0.0, 1.0),
            _ => 0.10,
        }
    }

    /// Flashing warning: the opacity of the banner while it shows.
    pub fn banner(&self) -> Option<f32> {
        match self.stage {
            Stage::Alarm(t) if t < 9.0 => Some((0.72 + 0.28 * (t * 9.0).sin()) * (9.0 - t).min(1.0)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    #[test]
    fn nothing_happens_until_somebody_enters() {
        let mut o = Outbreak::new();
        for _ in 0..10_000 {
            assert_eq!(o.update(0.1, false), None);
        }
        let mut seen = Vec::new();
        for k in 0..400 {
            // Leaving again does not stop it
            if let Some(e) = o.update(0.1, k == 0) {
                seen.push((e, k as f32 * 0.1));
            }
        }
        assert_eq!(seen.iter().map(|s| s.0).collect::<Vec<_>>(), [Incident::Alarm, Incident::Breach]);
        assert!((seen[0].1 - CALM).abs() < 0.5 && (seen[1].1 - seen[0].1 - WARNING).abs() < 0.3);
    }

    #[test]
    fn the_shift_works_in_the_warehouse_and_flees_to_the_shelters() {
        let world = World::generate(MapId::Refinery);
        let mut nav = Nav::new(&world);
        let mut people = Civilians::default();
        people.spawn(&nav);
        assert_eq!(people.list.len(), 30);
        for _ in 0..600 {
            people.update(0.05, &world, &mut nav, Vec2::ZERO);
        }
        assert!(people.list.iter().all(|c| crate::game::world::refinery::inside(c.pos)));
        people.panic();
        let mut rescued = 0;
        for _ in 0..1400 {
            rescued += people.update(0.05, &world, &mut nav, Vec2::ZERO);
        }
        assert_eq!((rescued, people.tally()), (30, [0, 30, 0]));
    }

    #[test]
    fn colonists_go_down_the_ramp_to_work_and_the_infection_takes_some() {
        use crate::game::models::chimera::{CAMP, LANDER};
        use crate::game::world::chimera::DOORS;
        crate::game::models::set_ground_profile(crate::game::models::GroundProfile::Chimera);
        let world = World::generate(MapId::Chimera);
        let mut nav = Nav::new(&world);
        let mut people = Civilians::default();
        people.clear(&DOORS, Some(LANDER));
        for _ in 0..12 {
            people.board(CAMP, Vec2::new(9.0, 6.0));
        }
        for _ in 0..1000 {
            people.update(0.05, &world, &mut nav, Vec2::ZERO);
        }
        assert!(people.list.iter().all(|c| c.pos.distance(CAMP) < 14.0), "somebody got lost");
        assert!(people.turn(0).is_some() && people.turn(0).is_none());
        people.panic();
        for _ in 0..800 {
            people.update(0.05, &world, &mut nav, Vec2::ZERO);
        }
        assert_eq!(people.tally(), [0, 11, 1]);
    }
}
