//! People on the beach of BIG CITY: under the parasols and on towels, in the water, along the shore
//! and around a net. Each one has a place, runs from shots, blasts, creatures and cars, and comes
//! back when it is over. They only move around the player.

use std::f32::consts::PI;

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::allies::make_room;
use super::gait;
use super::crowd::{dress, empty_handed};
use super::limp::Limp;
use super::ragdoll::{Form, Id};
use super::ids::MeshId;
use super::models::bigcity::{height, BALL_R, HALF, WALK, WATER_Y};
use super::soldier::{self, Hair, Look, Rest, SoldierPose, Wear};
use super::world::bigcity::shore::{blocks, plan, slope, stretch, Thing};
use super::world::World;

pub const RADIUS: f32 = 0.34;
const HEALTH: f32 = 45.0;
/// Meters from the player with which they move, and from the camera with which they are drawn.
const AWAKE: f32 = 140.0;
const SHOWN: f32 = 130.0;
/// Seconds that a scare lasts, and meters from its cause where they stop running.
const SCARE: f32 = 9.0;
const SAFE: f32 = 48.0;
const RUN: f32 = 4.2;
const WALK_PACE: f32 = 1.25;
const JOG: f32 = 2.7;
const CRAWL: f32 = 0.8;
/// Seconds to turn around at the end of a walk.
const PAUSE: f32 = 2.0;
/// Meters of water in which they walk slowly, and in which they swim.
const WADE: f32 = 0.30;
const SWIM: f32 = 0.86;
/// Limits of the sand towards the street and of the water towards the sea.
const INLAND: f32 = HALF - 48.0;
const OFFSHORE: f32 = HALF + 12.0;
/// Beyond this there is nothing to bump into.
const CLEAR: f32 = HALF - 13.0;
/// Meters around its lounger where somebody walks between the wood.
const BY_LOUNGER: f32 = 2.4;
/// Floor of the hut of the lifeguard over the sand.
const PLATFORM: f32 = 1.79;
/// Seconds that somebody lying down stands aside for the player.
const ASIDE: f32 = 1.5;
const COURTS: usize = 16;
/// Seconds of a pass and of a ball over the net, height where they hit it and gravity.
const PASS: f32 = 1.1;
const OVER: f32 = 1.5;
const HIT_Y: f32 = 2.0;
const GRAVITY: f32 = 9.8;

#[derive(Copy, Clone, Debug, PartialEq)]
enum Act {
    /// On the lounger of a parasol, or on a towel: which of the ways to rest.
    Lounge(usize),
    Towel(usize),
    /// On the sand, looking at the sea.
    Sit(usize),
    Talk,
    /// Up to the waist in the water, or up to the neck.
    Wade,
    Tread,
    /// There and back along X for this many meters, at this pace.
    Stroll(f32, f32),
    Swim(f32),
    /// Player of a court: which one, its side and which of the two.
    Play(usize, usize, usize),
    Lifeguard,
}

/// Ways to rest: two on a lounger, three on a towel and two on the sand.
const RESTS: [Rest; 5] = [
    Rest { hip: 0.45, back: 0.80, head: 0.65, legs: [[1.52, 0.04], [1.50, 0.06]], hand: Vec3::new(0.29, 0.45, 0.12) },
    Rest { hip: 0.45, back: 0.80, head: 0.55, legs: [[1.95, 1.05], [1.50, 0.06]], hand: Vec3::new(0.13, 1.00, -0.62) },
    // On the back
    Rest { hip: 0.14, back: 1.48, head: 0.95, legs: [[1.56, 0.04], [2.18, 1.46]], hand: Vec3::new(0.33, 0.06, 0.02) },
    // Sitting, with the hands behind
    Rest { hip: 0.14, back: 0.48, head: 0.25, legs: [[1.56, 0.06], [2.15, 1.44]], hand: Vec3::new(0.30, 0.06, -0.50) },
    // Holding the knees
    Rest { hip: 0.14, back: -0.28, head: 0.60, legs: [[2.20, 1.48], [2.16, 1.44]], hand: Vec3::new(0.07, 0.34, 0.47) },
];

impl Act {
    fn rest(self) -> Option<&'static Rest> {
        match self {
            Act::Lounge(k) => Some(&RESTS[k % 2]),
            Act::Towel(k) => Some(&RESTS[2 + k % 3]),
            Act::Sit(k) => Some(&RESTS[3 + k % 2]),
            _ => None,
        }
    }

    /// Whether somebody still does it at night.
    fn at_night(self) -> bool {
        matches!(self, Act::Talk | Act::Sit(_) | Act::Stroll(..))
    }
}

pub struct Bather {
    moves: crate::game::clip::Moves,
    pub pos: Vec2,
    home: Vec2,
    face: f32,
    act: Act,
    look: Look,
    yaw: f32,
    phase: f32,
    speed: f32,
    /// Seconds of its way there and back.
    walked: f32,
    hp: f32,
    fall: f32,
    /// Its ragdoll, once dead.
    limp: Option<Id>,
    /// Seconds it keeps running, from what, and 0 calm to 1 arms up.
    scared: f32,
    threat: Vec2,
    fear: f32,
    /// 0 on its feet, 1 lying or sitting.
    rest: f32,
    /// Seconds left standing aside for the player.
    aside: f32,
    /// Seconds without getting anywhere, and those left of a step to a side.
    stuck: f32,
    detour: (f32, f32),
}

impl Bather {
    pub fn alive(&self) -> bool {
        self.hp > 0.0
    }

    fn depth(&self) -> f32 {
        WATER_Y - height(self.pos.x, self.pos.y)
    }

    fn swims(&self) -> bool {
        self.depth() > SWIM && self.act != Act::Tread || self.depth() > SWIM && self.scared > 0.0
    }

    /// Whether creatures can get to it.
    fn in_reach(&self) -> bool {
        self.alive() && self.act != Act::Lifeguard && self.pos.y < WALK - 1.0
    }

    /// Where it has to be now, and where it looks.
    fn place(&self, courts: &[Court]) -> (Vec2, f32) {
        match self.act {
            Act::Stroll(span, pace) => there_and_back(self.home, span, pace, self.walked),
            Act::Swim(span) => there_and_back(self.home, span, CRAWL, self.walked),
            Act::Play(k, side, who) => {
                let c = &courts[k];
                let at = c.at + player_at(side, who, c.clock).0;
                let to = Vec2::new(c.ball.x, c.ball.z) - at;
                (at, if to.length_squared() > 0.25 { to.x.atan2(to.y) } else { self.yaw })
            }
            Act::Talk | Act::Wade | Act::Tread | Act::Lifeguard => (self.home, self.face + (self.walked * 0.4 + self.home.x).sin() * 0.35),
            _ => (self.home, self.face),
        }
    }

    /// For the voices of the people around: where, whether it is a woman, whether it is afraid and whether it is a scientist.
    pub fn voice(&self) -> Option<(Vec2, bool, bool, bool)> {
        self.alive().then_some((self.pos, self.look.wear == Wear::Swimsuit, self.fear > 0.35, false))
    }
}

/// Along X from `from`, a stop to turn around, and back.
fn there_and_back(from: Vec2, span: f32, pace: f32, t: f32) -> (Vec2, f32) {
    let go = span / pace;
    let t = t.rem_euclid((go + PAUSE) * 2.0);
    let (t, back) = if t < go + PAUSE { (t, false) } else { (t - go - PAUSE, true) };
    let along = (t * pace).min(span);
    let turned = ((t - go) / PAUSE).clamp(0.0, 1.0);
    (from + Vec2::X * if back { span - along } else { along }, PI * 0.5 + PI * (back as u32 as f32 + turned))
}

struct Court {
    at: Vec2,
    clock: f32,
    ball: Vec3,
    fall: f32,
}

/// Time of the hit that comes before `t` seconds of a game, its number, and how far the ball is on the way to the next one.
fn rally(t: f32) -> (u32, f32, f32) {
    let pair = (t / (PASS + OVER)).floor();
    let t = t - pair * (PASS + OVER);
    if t < PASS { (pair as u32 * 2, t / PASS, PASS) } else { (pair as u32 * 2 + 1, (t - PASS) / OVER, OVER) }
}

fn dice(n: u32) -> f32 {
    let h = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    ((h ^ h >> 15).wrapping_mul(0x85eb_ca6b) >> 8) as f32 / (1u32 << 24) as f32
}

/// Side and player of the hit `n`, and where it is on the court. Each side passes the ball once and sends it back.
fn hit(n: u32) -> (usize, usize, Vec2) {
    let side = (n / 2 % 2) as usize;
    let who = ((dice(n / 2) < 0.5) as u32 ^ n % 2) as usize;
    (side, who, stand(side, who) + Vec2::new(dice(n + 500) - 0.5, dice(n + 900) - 0.5) * 1.5)
}

/// Where a player waits, seen from the net.
fn stand(side: usize, who: usize) -> Vec2 {
    let s = if side == 0 { -1.0 } else { 1.0 };
    Vec2::new(s * if who == 0 { 2.0 } else { 4.2 }, s * if who == 0 { 1.2 } else { -1.2 })
}

/// Where a player is after `t` seconds of a game, seen from the net, and how high its hands are.
fn player_at(side: usize, who: usize, t: f32) -> (Vec2, f32) {
    let (n, k, _) = rally(t);
    let smooth = |k: f32| k * k * (3.0 - 2.0 * k);
    let (home, last, next) = (stand(side, who), hit(n), hit(n + 1));
    if (next.0, next.1) == (side, who) {
        (home.lerp(next.2, smooth(k)), smooth(((k - 0.55) / 0.35).clamp(0.0, 1.0)))
    } else if (last.0, last.1) == (side, who) {
        (last.2.lerp(home, smooth(k)), smooth((1.0 - k / 0.4).clamp(0.0, 1.0)))
    } else {
        (home, 0.0)
    }
}

/// The ball after `t` seconds of a game, seen from the foot of the net.
fn ball_at(t: f32) -> Vec3 {
    let (n, k, takes) = rally(t);
    let p = hit(n).2.lerp(hit(n + 1).2, k);
    Vec3::new(p.x, HIT_Y + 0.5 * GRAVITY * takes * takes * k * (1.0 - k), p.y)
}

pub struct Beach {
    pub list: Vec<Bather>,
    courts: Vec<Court>,
    clock: f32,
    /// At night only whoever walks or talks is there.
    night: bool,
}

impl Default for Beach {
    fn default() -> Self {
        Self { list: Vec::with_capacity(384), courts: Vec::with_capacity(COURTS), clock: 0.0, night: false }
    }
}

/// What somebody wears at the beach.
fn swimwear(r: &mut StdRng) -> Look {
    const CLOTH: [[f32; 3]; 9] = [[0.70, 0.06, 0.05], [0.04, 0.16, 0.46], [0.03, 0.03, 0.04], [0.75, 0.42, 0.04], [0.04, 0.38, 0.34], [0.62, 0.62, 0.58], [0.48, 0.08, 0.26], [0.10, 0.34, 0.10], [0.80, 0.24, 0.12]];
    let mut cloth = || {
        let [x, y, z] = CLOTH[r.gen_range(0..CLOTH.len())];
        [x, y, z, 1.0]
    };
    let (shirt, trousers) = (cloth(), cloth());
    let wear = [Wear::Swimsuit, Wear::Trunks, Wear::Swimsuit, Wear::Trunks, Wear::Tee][r.gen_range(0..5)];
    let look = dress(r);
    let cut = match wear {
        Wear::Swimsuit if r.gen_bool(0.8) => Hair::Long,
        Wear::Trunks if look.cut == Hair::Long => Hair::Short,
        _ => look.cut,
    };
    Look { shirt, trousers, coat: false, sleeves: false, cut, wear, ..look }
}

impl Beach {
    /// Everybody at their place; nobody where `on` is false.
    pub fn reset(&mut self, on: bool) {
        self.list.clear();
        self.courts.clear();
        self.clock = 0.0;
        if !on {
            return;
        }
        for (ix, iz) in blocks() {
            let shore = plan(ix, iz);
            let r = &mut StdRng::seed_from_u64(0xBEAC_4000 + ix as u64);
            let mid = shore.iter().map(|t| t.1.x).sum::<f32>() / shore.iter().count().max(1) as f32;
            let (lo, hi) = stretch(mid);
            let (lo, hi) = (lo + 6.0, hi - 6.0);
            let c = ((ix as f32 + 0.5) / super::models::bigcity::BLOCKS as f32 * 2.0 - 1.0) * HALF;
            for (what, at, yaw) in shore.iter() {
                let across = Vec2::new(yaw.cos(), -yaw.sin());
                let ahead = Vec2::new(yaw.sin(), yaw.cos());
                match what {
                    Thing::Shade => {
                        for s in [-1.0f32, 1.0] {
                            if r.gen_bool(if shore.busy { 0.34 } else { 0.10 }) {
                                let way = r.gen_range(0..2);
                                self.settle(r, at + across * s * 0.95 - ahead * 0.34, yaw, Act::Lounge(way));
                            }
                        }
                    }
                    Thing::Towel if r.gen_bool(0.85) => {
                        let way = r.gen_range(0..3);
                        self.settle(r, at, yaw, Act::Towel(way));
                    }
                    Thing::Court if self.courts.len() < COURTS => {
                        let k = self.courts.len();
                        self.courts.push(Court { at, clock: 0.0, ball: Vec3::new(at.x, height(at.x, at.y) + HIT_Y, at.y), fall: 0.0 });
                        for (side, who) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                            self.settle(r, at + stand(side, who), if side == 0 { PI * 0.5 } else { -PI * 0.5 }, Act::Play(k, side, who));
                        }
                    }
                    Thing::Hut => self.settle(r, at + Vec2::Y * 1.75, 0.0, Act::Lifeguard),
                    _ => {}
                }
            }
            if !shore.busy {
                continue;
            }
            // Pairs that talk where the waves end, and whoever sits there
            let slot = |r: &mut StdRng, n: i32| c - 26.0 + n as f32 * 13.0 + r.gen_range(-3.0..3.0);
            let n = r.gen_range(0..2);
            let x = slot(r, n);
            for s in [-1.0f32, 1.0] {
                self.settle(r, Vec2::new(x + s * 0.6, HALF - 19.6), -s * PI * 0.5, Act::Talk);
            }
            for k in 0..2 {
                let x = slot(r, 2 + k);
                let (z, way) = (HALF - 21.6 + r.gen_range(-0.2..0.2), r.gen_range(0..2));
                self.settle(r, Vec2::new(x, z), 0.0, Act::Sit(way));
            }
            for n in 0..5 {
                let x = slot(r, n);
                let (out, face) = (r.gen_range(0.0..3.0), r.gen_range(-3.1..3.1));
                match r.gen_range(0..3) {
                    0 => self.settle(r, Vec2::new(x, HALF - 9.5 + out), face, Act::Wade),
                    1 => self.settle(r, Vec2::new(x, HALF + 0.8 + out), face, Act::Tread),
                    _ => {
                        let from = x.min(hi - 24.0);
                        self.settle(r, Vec2::new(from, HALF + 5.5 + n as f32 * 1.1), PI * 0.5, Act::Swim(24.0));
                    }
                }
            }
            // One pair along the shore, or somebody who jogs
            let span = 70.0;
            let from = (c - span * 0.5).clamp(lo, hi - span);
            let ahead = r.gen_range(0.0..80.0);
            let lane = HALF - 17.6 + (ix % 3) as f32 * 0.9;
            for k in 0..if ix % 3 == 0 { 1 } else { 2 } {
                self.settle(r, Vec2::new(from, lane + k as f32 * 0.85), PI * 0.5, Act::Stroll(span, if ix % 3 == 0 { JOG } else { WALK_PACE }));
                if let Some(b) = self.list.last_mut() {
                    b.walked = ahead;
                }
            }
        }
        for b in &mut self.list {
            (b.pos, b.yaw) = b.place(&self.courts);
        }
    }

    fn settle(&mut self, r: &mut StdRng, home: Vec2, face: f32, act: Act) {
        if self.list.len() == self.list.capacity() {
            debug_assert!(false, "too many people on the beach");
            return;
        }
        let mut look = swimwear(r);
        if act == Act::Lifeguard {
            look = Look { shirt: [0.75, 0.52, 0.04, 1.0], trousers: [0.62, 0.04, 0.03, 1.0], wear: Wear::Tee, cut: Hair::Cap, ..look };
        }
        self.list.push(Bather {
            moves: Default::default(),
            pos: home, home, face, act, look, yaw: face, phase: r.gen_range(0.0..6.28), speed: 0.0, walked: r.gen_range(0.0..30.0), hp: HEALTH, fall: 0.0, limp: None, scared: 0.0, threat: Vec2::ZERO,
            fear: 0.0, rest: act.rest().is_some() as u32 as f32, aside: 0.0, stuck: 0.0, detour: (0.0, 1.0),
        });
    }

    fn is_out(&self, b: &Bather) -> bool {
        !self.night || b.act.at_night() || !b.alive()
    }

    /// Those that creatures go for: alive, on the sand and within `reach` of `p`.
    pub fn exposed(&self, p: Vec2, reach: f32) -> impl Iterator<Item = (usize, Vec2)> + '_ {
        self.list.iter().enumerate().filter(move |(_, b)| b.pos.distance_squared(p) < reach * reach && b.in_reach() && self.is_out(b)).map(|(i, b)| (i, b.pos))
    }

    /// Whoever can be heard.
    pub fn voices(&self) -> impl Iterator<Item = (Vec2, bool, bool, bool)> + '_ {
        self.list.iter().filter(|b| self.is_out(b)).filter_map(Bather::voice)
    }

    /// Returns true when the wound was fatal.
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let b = &mut self.list[i];
        let before = b.alive();
        b.hp -= damage;
        before && !b.alive()
    }

    /// The body at `at` gets up. Returns whether there was one.
    pub fn take_body(&mut self, at: Vec2) -> bool {
        let body = self.list.iter().position(|b| !b.alive() && b.pos.distance_squared(at) < 1.0);
        body.map(|k| self.list.swap_remove(k)).is_some()
    }

    /// Everybody within `reach` of `at` runs away from it.
    pub fn alarm(&mut self, at: Vec2, reach: f32) {
        for b in self.list.iter_mut().filter(|b| b.pos.distance_squared(at) < reach * reach) {
            (b.scared, b.threat) = (SCARE, at);
        }
    }

    pub fn is_near(&self, p: Vec2) -> bool {
        !self.list.is_empty() && p.y > INLAND - AWAKE
    }

    /// Moves whoever is close to `focus`. `noise` is the last one and how far it is heard.
    pub fn update(&mut self, dt: f32, player: Vec2, focus: Vec2, noise: Option<(Vec2, f32)>, night: bool, world: &World) {
        self.night = night;
        if !self.is_near(focus) {
            return;
        }
        if let Some((at, reach)) = noise {
            self.alarm(at, reach);
        }
        let mut driven = false;
        for h in world.hulls.iter().filter(|h| h.pos.z > INLAND) {
            driven = true;
            if h.vel.length_squared() > 4.0 {
                self.alarm(h.xz() + h.vel * 0.5, h.front + 7.0);
            }
        }
        self.clock += dt;
        let awake = |p: Vec2| p.distance_squared(focus) < AWAKE * AWAKE;
        // A game goes on while its four players are at it
        let mut ready = [0u8; COURTS];
        for b in self.list.iter().filter(|b| b.alive() && b.scared <= 0.0) {
            if let Act::Play(k, ..) = b.act {
                ready[k] += (b.pos.distance_squared(b.place(&self.courts).0) < 1.0) as u8;
            }
        }
        for (c, ready) in self.courts.iter_mut().zip(ready).filter(|(c, _)| awake(c.at)) {
            let foot = Vec3::new(c.at.x, height(c.at.x, c.at.y), c.at.y);
            if ready < 4 {
                // It drops, and the next game starts from the serve
                c.fall += GRAVITY * dt;
                c.ball.y = (c.ball.y - c.fall * dt).max(foot.y + BALL_R);
                c.clock = 0.0;
                continue;
            }
            c.fall = 0.0;
            let to = foot + ball_at(c.clock) - c.ball;
            // Somebody brings it back
            let step = 7.0 * dt;
            if c.clock > 0.0 || to.length() < step {
                c.clock += dt;
                c.ball = foot + ball_at(c.clock);
            } else {
                c.ball += to.normalize_or_zero() * step;
            }
        }
        let courts = &self.courts;
        for b in self.list.iter_mut().filter(|b| awake(b.pos)) {
            if !b.alive() {
                b.fall = (b.fall + dt * 2.6).min(1.0);
                continue;
            }
            b.scared = (b.scared - dt).max(0.0);
            let afraid = b.scared > 0.0;
            b.fear += (afraid as u32 as f32 - b.fear) * (5.0 * dt).min(1.0);
            let (place, face) = b.place(courts);
            if b.act == Act::Lifeguard {
                b.walked += dt;
                let to = b.threat - b.pos;
                b.yaw = turn(b.yaw, if afraid { to.x.atan2(to.y) } else { face }, 3.0 * dt);
                continue;
            }
            // Lying down, it only gets up for the player who comes on foot over its towel
            let near = b.pos.distance_squared(player);
            if b.act.rest().is_some() && !matches!(b.act, Act::Lounge(_)) && near < if b.aside > 0.0 { 2.6 } else { 0.8 } {
                b.aside = ASIDE;
            }
            b.aside = (b.aside - dt).max(0.0);
            let away = b.pos - b.threat;
            let (goal, face) = if afraid {
                let to = if away.length_squared() < SAFE * SAFE { b.pos + away.normalize_or(Vec2::NEG_Y) * 8.0 } else { b.pos };
                let (lo, hi) = stretch(b.home.x);
                (to.clamp(Vec2::new(lo + 4.0, INLAND), Vec2::new(hi - 4.0, OFFSHORE)), (-away.x).atan2(-away.y))
            } else if b.aside > 0.0 {
                (b.pos, face)
            } else {
                (place, face)
            };
            let to = goal - b.pos;
            let far = to.length();
            let settled = !afraid && b.aside <= 0.0 && far < 0.05;
            let resting = settled && b.act.rest().is_some();
            b.rest = (b.rest + dt * if resting { 1.3 } else { -2.4 }).clamp(0.0, 1.0);
            if !afraid && far < 1.0 {
                b.walked += dt;
            }
            let depth = b.depth();
            let pace = match b.act {
                _ if afraid => RUN,
                Act::Play(..) => 3.0,
                Act::Stroll(_, pace) => pace * if far > 1.0 { 1.0 } else { 1.4 },
                Act::Swim(_) => CRAWL * 1.4,
                _ => WALK_PACE,
            };
            let pace = if depth > SWIM { pace.min(1.3) } else if depth > WADE { pace * 0.55 } else { pace };
            let dir = to.normalize_or_zero();
            let mut step = dir * far.min(pace * dt);
            if b.detour.0 > 0.0 {
                b.detour.0 -= dt;
                step = (dir.perp() * b.detour.1 + dir * 0.2).normalize_or_zero() * pace * dt;
            }
            if b.rest > 0.15 {
                step = Vec2::ZERO;
            }
            let before = b.pos;
            let mut next = b.pos + step;
            if b.rest < 0.5 && depth < SWIM {
                next = make_room(next, player);
            }
            let by_lounger = matches!(b.act, Act::Lounge(_)) && next.distance_squared(b.home) < BY_LOUNGER * BY_LOUNGER;
            if next != b.pos && next.y < CLEAR && !by_lounger {
                if driven {
                    next = world.leave_hulls(next, RADIUS, height(next.x, next.y) + 0.05);
                }
                next = world.resolve_circle(next, RADIUS);
            }
            // Whatever pushes them, nobody jumps
            b.pos += (next - b.pos).clamp_length_max(RUN * 1.5 * dt);
            let went = b.pos - before;
            let speed = went.length() / dt.max(1e-4);
            b.speed += (speed - b.speed) * (10.0 * dt).min(1.0);
            b.stuck = if step != Vec2::ZERO && far > 0.5 && speed < pace * 0.3 { b.stuck + dt } else { (b.stuck - dt).max(0.0) };
            if b.stuck > 0.4 && b.detour.0 <= 0.0 {
                b.detour = (if b.detour.1 > 0.0 { 0.8 } else { 1.6 }, -b.detour.1);
            }
            b.phase += dt * if depth > SWIM { 1.2 + 1.6 * b.speed } else { gait::of_height(b.speed, b.look.height).1 };
            let heading = if far > 0.4 && speed > 0.2 && !matches!(b.act, Act::Play(..) if !afraid) { went.x.atan2(went.y) } else { face };
            b.yaw = turn(b.yaw, heading, if afraid { 9.0 } else { 4.5 } * dt);
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        let eye = Vec2::new(eye.x, eye.z);
        for b in self.list.iter().filter(|b| b.pos.distance_squared(eye) < SHOWN * SHOWN && b.limp.is_none() && self.is_out(b)) {
            self.draw(renderer, b);
        }
        for c in self.courts.iter().filter(|c| !self.night && c.at.distance_squared(eye) < 80.0 * 80.0) {
            let spin = glam::Quat::from_rotation_x(c.clock * 3.0) * glam::Quat::from_rotation_y(c.clock * 2.0);
            renderer.submit(MeshId::BeachBall, InstanceRaw::new(glam::Mat4::from_rotation_translation(spin, c.ball), [1.0; 4]), c.ball, BALL_R * 1.5);
        }
    }

    fn draw(&self, renderer: &mut Renderer, b: &Bather) {
        let ground = Vec3::new(b.pos.x, height(b.pos.x, b.pos.y), b.pos.y);
        let bob = (self.clock * 1.7 + b.home.x).sin();
        if b.alive() {
            if b.swims() {
                b.moves.reset();
                let at = Vec3::new(ground.x, WATER_Y + 0.02 * bob, ground.z);
                return soldier::submit_figure(renderer, &soldier::swimming(at, b.yaw, b.phase), at, &b.look);
            }
            if let Some(rest) = b.act.rest().filter(|_| b.rest > 0.0) {
                b.moves.reset();
                let k = b.rest * b.rest * (3.0 - 2.0 * b.rest);
                return soldier::submit_figure(renderer, &soldier::resting(ground, b.yaw, slope(b.pos), k, rest), ground, &b.look);
            }
        }
        soldier::submit_passerby_moving(renderer, &self.pose(b, ground, bob), &b.look, &b.moves);
    }

    /// Somebody on their feet at `ground`; `bob` goes with the waves.
    fn pose(&self, b: &Bather, mut ground: Vec3, bob: f32) -> SoldierPose {
        let raised = match b.act {
            Act::Play(k, side, who) if b.scared <= 0.0 => player_at(side, who, self.courts[k].clock).1,
            // Hands on the water
            Act::Tread => 0.30 + 0.12 * bob,
            Act::Wade => 0.14 + 0.10 * bob,
            Act::Talk => 0.10 + 0.10 * bob.max(0.0),
            _ => 0.0,
        };
        match b.act {
            Act::Lifeguard => ground.y = height(b.home.x, b.home.y - 1.75) + PLATFORM,
            // The bottom is a little deeper than it looks from above
            Act::Tread if b.alive() => ground.y = WATER_Y - 1.32 * b.look.height + 0.03 * bob,
            Act::Swim(_) if !b.alive() => ground.y = WATER_Y - 0.25,
            _ => {}
        }
        // Whoever cannot run any farther hides its head
        let cornered = b.fear * (1.0 - b.speed).clamp(0.0, 1.0) * (b.act != Act::Lifeguard && b.depth() < WADE) as u32 as f32;
        let stride = gait::of_height(b.speed, b.look.height).0;
        SoldierPose {
            ground,
            stride,
            phase: b.phase,
            lean: 0.12 * b.fear * stride,
            crouch: 0.9 * cornered,
            death: b.fall,
            ..empty_handed(b.yaw, if b.act == Act::Lifeguard { 0.0 } else { raised.max(b.fear) })
        }
    }

    /// Whoever was sitting or lying on the sand falls from there.
    fn form(&self, i: usize, death: f32) -> Form {
        let b = &self.list[i];
        let ground = Vec3::new(b.pos.x, height(b.pos.x, b.pos.y), b.pos.y);
        if let Some(rest) = b.act.rest().filter(|_| b.rest > 0.0 && death == 0.0) {
            return Form::passerby(soldier::resting(ground, b.yaw, slope(b.pos), b.rest * b.rest * (3.0 - 2.0 * b.rest), rest), ground, b.look);
        }
        let p = SoldierPose { death, ..self.pose(b, ground, 0.0) };
        Form::passerby(soldier::plain(&p), p.ground, b.look)
    }

    /// Gives a ragdoll to whoever has just died.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.list.len() {
            let a = &self.list[i];
            // Whoever swims floats, which a ragdoll does not.
            if a.alive() || a.swims() {
                self.list[i].limp = None;
                continue;
            }
            let (mut id, fall, push) = (a.limp, a.fall, Vec3::new(a.yaw.sin(), 0.0, a.yaw.cos()) * a.speed);
            limp.follow(&mut id, fall, push, false, |_, death| self.form(i, death));
            self.list[i].limp = id;
        }
    }

    /// Camera beside whoever does `what` closest to `near`.
    pub fn portrait(&self, what: &str, near: Vec2) -> Option<(Vec3, Vec3)> {
        let does = |b: &&Bather| match b.act {
            Act::Lounge(_) => what == "lounge",
            Act::Towel(_) => what == "towel",
            Act::Sit(_) => what == "sit",
            Act::Talk => what == "talk",
            Act::Wade => what == "wade",
            Act::Tread => what == "tread",
            Act::Stroll(..) => what == "stroll",
            Act::Swim(_) => what == "swim",
            Act::Play(..) => what == "play",
            Act::Lifeguard => what == "lifeguard",
        };
        let b = self.list.iter().filter(|b| b.alive()).filter(does).min_by(|a, b| a.pos.distance_squared(near).total_cmp(&b.pos.distance_squared(near)))?;
        let floor = if b.act == Act::Lifeguard { height(b.pos.x, b.pos.y) + PLATFORM } else { height(b.pos.x, b.pos.y).max(WATER_Y - 0.5) };
        let ground = Vec3::new(b.pos.x, floor, b.pos.y);
        let front = Vec3::new((b.yaw + 0.9).sin(), 0.0, (b.yaw + 0.9).cos());
        Some((ground + front * 2.6 + Vec3::Y * 1.5, ground + Vec3::Y * 0.6))
    }

    /// How many are up, and how many of them are afraid.
    pub fn count(&self) -> (usize, usize) {
        let up = || self.list.iter().filter(|b| b.alive() && self.is_out(b));
        (up().count(), up().filter(|b| b.scared > 0.0).count())
    }
}

fn turn(from: f32, to: f32, most: f32) -> f32 {
    from + ((to - from + PI).rem_euclid(PI * 2.0) - PI).clamp(-most, most)
}

#[cfg(test)]
mod tests;
