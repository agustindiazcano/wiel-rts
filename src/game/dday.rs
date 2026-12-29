//! OMAHA BEACH: one battle that goes on from the first shot of the cinematic to the last nest.
//! Landing craft come in waves, their infantry crosses the sand by stages, the cannons of the bluff
//! fire at the boats, and the machine guns get relieved until nobody is left to do it.
//!
//! The Germans are soldiers of `ZombieManager` with a `Post`; everything else lives here.

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ballistics::Zone;
use crate::game::effects::Effects;
use crate::game::gait;
use crate::game::limp::{Frames, Limp};
use crate::game::ragdoll::{Form, Id};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::normandy::{waterline, BOW, DECK, GUNS, GUN_MUZZLE, GUN_PIVOT, NESTS, SHORE};
use crate::game::models::terrain_height;
use crate::game::ordnance::Ordnance;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::sound::bank::Sfx;
use crate::game::track::smooth;
use crate::game::weapons::WeaponKind;
use crate::game::world::normandy::{posts, LANES, OURS};
use crate::game::world::{Surface, World};
use crate::game::zombie::{Haze, Post, ZombieManager};

/// When the first wave and ours reach the sand, and when the player takes over.
const FIRST: f32 = 27.0;
const SECOND: f32 = 57.0;
pub const END: f32 = 59.0;
/// Seconds between the waves that follow.
const WAVE_GAP: f32 = 30.0;

const BOAT_SPEED: f32 = 6.5;
/// How long a boat stays on the sand, and when it is out of sight.
const STAY: f32 = 15.0;
const GONE: f32 = 62.0;
const CARGO: u32 = 10;
/// Top of the floor over the keel, and height of the keel: the floor stays dry over the waves.
const FLOOR: f32 = 0.76;
const DRAFT: f32 = -0.50;
/// How far from the water line the bow stops.
const SHALLOW: f32 = 9.0;

const MAX_TROOPS: usize = 72;
const MAX_BODIES: usize = 36;
const TROOPER_HP: f32 = 26.0;
/// Speed on the sand and in the water.
const RUN: f32 = 4.3;
const WADING: f32 = 2.4;
/// Lines that the infantry takes one after the other: obstacles, shingle, flat and foot of the bluff.
const LINES: [f32; 4] = [SHORE + 27.0, SHORE + 65.0, SHORE + 88.0, SHORE + 106.0];

const RELIEFS: u8 = 2;
const RELIEF_TIME: f32 = 13.0;
/// Nobody relieves a nest with the player this close.
const RELIEF_CLEAR: f32 = 15.0;
const SHELL_SPEED: f32 = 250.0;

const SMOKE_TIME: f32 = 24.0;
const SMOKE_RADIUS: f32 = 7.0;

/// Starts of the shots of the cinematic.
const SHOTS: [f32; 9] = [0.0, 6.5, 12.5, 17.5, 22.0, 27.0, 34.5, 40.0, 46.0];
const OUR_BOAT: f32 = 52.0;

#[derive(Copy, Clone, Debug)]
struct Boat {
    id: u32,
    x: f32,
    /// When its bow touches the sand.
    lands: f32,
    /// The cannons are sure to hit it then.
    doom: Option<f32>,
    /// When it was hit.
    hit: Option<f32>,
    aboard: u32,
    next: f32,
    blaze: f32,
}

impl Boat {
    fn new(id: u32, x: f32, lands: f32) -> Self {
        Self { id, x, lands, doom: None, hit: None, aboard: CARGO, next: 1.0, blaze: 0.0 }
    }

    /// Center of the keel and attitude.
    fn pose(&self, t: f32) -> (Vec3, Quat) {
        let stop = waterline(self.x) - SHALLOW - BOW;
        let at = self.hit.map_or(t, |h| t.min(h) + (1.0 - (-(t - h).max(0.0) * 0.7).exp()) * 0.8);
        let left = self.lands - at;
        let z = if left > 0.0 {
            // Slows down on the last meters
            stop - BOAT_SPEED * (left - 2.0 * (1.0 - (-left * 0.5).exp()))
        } else {
            let back = (-left - STAY).max(0.0);
            stop - if back < 4.0 { 0.6 * back * back } else { 9.6 + 4.8 * (back - 4.0) }
        };
        let afloat = if left > 0.5 || -left > STAY + 1.0 { 1.0 } else { 0.15 };
        let k = t * 1.35 + self.x * 0.7;
        let mut pos = Vec3::new(self.x, DRAFT + 0.08 * k.sin() * afloat, z);
        let mut rot = Quat::from_rotation_x(0.024 * (k * 0.9).cos() * afloat) * Quat::from_rotation_z(0.025 * (k * 0.7).sin() * afloat);
        if let Some(h) = self.hit {
            let k = smooth(0.5, 11.0, t - h);
            let deep = (terrain_height(pos.x, pos.z) - 2.6).min(-2.4);
            pos.y += deep * k;
            let side = if self.id % 2 == 0 { 1.0 } else { -1.0 };
            rot = rot * Quat::from_rotation_z(side * 0.42 * k) * Quat::from_rotation_x(0.22 * k);
        }
        (pos, rot)
    }

    /// 0 up, 1 on the sand.
    fn ramp(&self, t: f32) -> f32 {
        if self.hit.is_some() { 0.0 } else { smooth(0.1, 1.0, t - self.lands) * smooth(STAY + 2.5, STAY + 0.5, t - self.lands) }
    }

    fn incoming(&self, t: f32) -> bool {
        self.hit.is_none() && t < self.lands
    }
}

#[derive(Copy, Clone, Debug)]
struct Trooper {
    pos: Vec2,
    yaw: f32,
    speed: f32,
    phase: f32,
    hp: f32,
    weapon: WeaponKind,
    /// Line it is going to or lying at, and the seconds it still waits there.
    stage: usize,
    /// Slot behind the Sherman during the second dash up the beach.
    tank_slot: Option<usize>,
    goal: Vec2,
    wait: f32,
    cool: f32,
    flash: f32,
    crouch: f32,
    prone: f32,
    low: bool,
    fall: f32,
    /// Its ragdoll, once dead.
    limp: Option<Id>,
    /// Seconds since it was killed.
    dead: Option<f32>,
}

/// Shell of a cannon on its way.
#[derive(Copy, Clone, Debug)]
struct Shell {
    at: Vec3,
    left: f32,
    boat: Option<u32>,
}

#[derive(Copy, Clone, Debug)]
struct Cannon {
    dir: Vec3,
    cool: f32,
    recoil: f32,
    wrecked: bool,
    silent: bool,
    smoke: f32,
}

#[derive(Copy, Clone, Debug)]
struct Nest {
    reliefs: u8,
    empty: f32,
    silent: bool,
}

/// Explosion that the game has to resolve.
#[derive(Copy, Clone, Debug)]
pub struct Blast {
    pub pos: Vec3,
    pub radius: f32,
    pub damage: f32,
    /// From the fleet: it hurts the Germans.
    pub ours: bool,
}

/// What the player sees announced.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum News {
    Nest,
    Cannon,
    Secured,
}

pub struct Dday {
    /// The map is this one.
    pub on: bool,
    /// The cinematic plays.
    pub active: bool,
    pub t: f32,
    boats: Vec<Boat>,
    troops: Vec<Trooper>,
    shells: Vec<Shell>,
    cannons: [Cannon; GUNS.len()],
    nests: [Nest; NESTS.len()],
    next_id: u32,
    next_wave: f32,
    mortar: f32,
    fleet: f32,
    /// Shells of the fleet that the player called: seconds left and where.
    barrage: Vec<(f32, Vec3)>,
    screens: Vec<(Vec2, f32, f32)>,
    news: Option<(News, f32)>,
    pub secured: bool,
    /// News of the last update, for the reward.
    pub fresh: Option<News>,
    pub noises: Vec<(Sfx, Vec3)>,
    pub gunfire: Vec<(WeaponKind, Vec3)>,
    pub blasts: Vec<Blast>,
}

impl Trooper {
    fn pose(&self) -> SoldierPose {
        SoldierPose {
            ground: on_ground(self.pos),
            yaw: self.yaw,
            stride: gait::stride(self.speed),
            phase: self.phase,
            lean: 0.16 * (self.speed / 5.0).min(1.0),
            recoil: self.flash,
            death: self.fall,
            weapon: self.weapon,
            crouch: self.crouch,
            prone: self.prone,
            ..standing()
        }
    }
}

impl Default for Dday {
    fn default() -> Self {
        Self {
            on: false,
            active: false,
            t: 0.0,
            boats: Vec::with_capacity(32),
            troops: Vec::with_capacity(MAX_TROOPS + MAX_BODIES),
            shells: Vec::with_capacity(16),
            cannons: [Cannon { dir: Vec3::NEG_Z, cool: 3.0, recoil: 0.0, wrecked: false, silent: false, smoke: 0.0 }; GUNS.len()],
            nests: [Nest { reliefs: RELIEFS, empty: 0.0, silent: false }; NESTS.len()],
            next_id: 0,
            next_wave: 0.0,
            mortar: 0.0,
            fleet: 0.0,
            barrage: Vec::with_capacity(16),
            screens: Vec::with_capacity(8),
            news: None,
            secured: false,
            fresh: None,
            noises: Vec::with_capacity(64),
            gunfire: Vec::with_capacity(64),
            blasts: Vec::with_capacity(16),
        }
    }
}

fn on_ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y), p.y)
}

/// Axis of cannon `k`.
fn pivot(k: usize) -> Vec3 {
    // The casemate looks to the sea, at -Z.
    on_ground(GUNS[k]) + Vec3::new(-GUN_PIVOT.x, GUN_PIVOT.y, -GUN_PIVOT.z)
}

/// Landing craft beyond the ends of the beach: they come, stay and go without any fight.
fn extras(t: f32) -> impl Iterator<Item = Boat> {
    (0..18).filter_map(move |k| {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let x = side * (118.0 + (k / 2) as f32 * 29.0 + (k * 7 % 5) as f32 * 3.0);
        let lands = FIRST + (k * 5 % 9) as f32 * 7.0;
        let cycle = STAY + 90.0;
        let turn = ((t - lands + 60.0) / cycle).floor().max(0.0);
        let boat = Boat::new(k as u32, x, lands + turn * cycle);
        (t - boat.lands < 40.0).then_some(boat)
    })
}

impl Dday {
    /// The battle from the beginning, with every German at its post.
    pub fn reset(&mut self, map: MapId, zombies: &mut ZombieManager) {
        let (mut boats, mut troops, mut shells) = (std::mem::take(&mut self.boats), std::mem::take(&mut self.troops), std::mem::take(&mut self.shells));
        boats.clear();
        troops.clear();
        shells.clear();
        *self = Self { boats, troops, shells, on: map == MapId::Normandy, ..Self::default() };
        if !self.on {
            return;
        }
        zombies.hold = true;
        for (k, (p, _)) in NESTS.iter().enumerate() {
            zombies.station(*p - Vec2::Y * 0.4, std::f32::consts::PI, WeaponKind::Mg42, Post::Nest(k as u8));
        }
        for (k, p) in posts().enumerate() {
            let arm = match k % 6 {
                1 => WeaponKind::Mp40,
                4 => WeaponKind::Kar98Scope,
                _ => WeaponKind::Kar98,
            };
            zombies.station(p, std::f32::consts::PI, arm, Post::Trench);
        }
        for (k, p) in GUNS.iter().enumerate() {
            for s in [-1.0f32, 1.0] {
                zombies.station(*p + Vec2::new(s * 1.75, 1.0), std::f32::consts::PI, WeaponKind::Mp40, Post::Crew(k as u8));
            }
            self.cannons[k].cool = 8.0 + 1.7 * k as f32;
        }
        // First wave: two of the six never arrive. In the second, the one next to ours.
        for (k, x) in LANES.into_iter().enumerate() {
            self.launch(x, FIRST + (k * 3 % 5) as f32 * 0.7, [None, Some(24.2), None, None, Some(19.4), None][k]);
        }
        for (k, x) in LANES.into_iter().enumerate() {
            let late = if k == OURS { 0.0 } else { 0.8 + (k * 2 % 5) as f32 * 0.8 };
            self.launch(x, SECOND + late, [None, None, None, Some(48.6), None, None][k]);
        }
        self.next_wave = SECOND + WAVE_GAP;
        self.mortar = 21.0;
        self.fleet = 1.5;
    }

    pub fn start(&mut self) {
        self.active = true;
    }

    /// Where the player's boat opens its ramp.
    pub fn landing() -> Vec2 {
        let x = LANES[OURS];
        Vec2::new(x, waterline(x) - SHALLOW + 1.6)
    }

    /// The tank that came ashore ahead of the player: past the obstacles, by the gap in the wire.
    pub fn tank() -> (Vec2, f32) {
        (Vec2::new(LANES[OURS] + 6.0, SHORE + 58.0), -0.25)
    }

    fn launch(&mut self, x: f32, lands: f32, doom: Option<f32>) {
        self.boats.push(Boat { doom, ..Boat::new(self.next_id, x, lands) });
        self.next_id += 1;
    }

    /// Nests and cannons that still fight.
    pub fn left(&self) -> (usize, usize) {
        (self.nests.iter().filter(|n| !n.silent).count(), self.cannons.iter().filter(|c| !c.silent).count())
    }

    /// Infantry on its feet: number, place and share of the body in sight.
    pub fn exposed(&self) -> impl Iterator<Item = (usize, Vec2, f32)> + '_ {
        self.troops.iter().enumerate().filter(|(_, a)| a.dead.is_none()).map(|(i, a)| (i, a.pos, 1.0 - 0.35 * a.crouch - 0.65 * a.prone))
    }

    /// Boats that the machine guns can already reach.
    pub fn hulls(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.boats.iter().filter(|b| b.incoming(self.t)).map(|b| b.pose(self.t).0).filter(|p| p.z > -190.0).map(|p| Vec2::new(p.x, p.z + 3.0))
    }

    /// Returns true when it falls.
    pub fn hurt(&mut self, k: usize, damage: f32) -> bool {
        let Some(a) = self.troops.get_mut(k).filter(|a| a.dead.is_none()) else { return false };
        a.hp -= damage;
        if a.hp <= 0.0 {
            a.dead = Some(0.0);
        }
        a.hp <= 0.0
    }

    pub fn crowd(&self) -> usize {
        self.troops.len()
    }

    pub fn place(&self, k: usize) -> Vec2 {
        self.troops.get(k).map_or(Vec2::ZERO, |a| a.pos)
    }

    /// An explosion at `at` wrecks the cannons in reach.
    pub fn blast(&mut self, at: Vec3, radius: f32) {
        for k in 0..self.cannons.len() {
            if self.on && !self.cannons[k].wrecked && pivot(k).distance(at) < radius + 1.6 {
                self.cannons[k].wrecked = true;
            }
        }
    }

    /// Four salvos of the fleet around `at`.
    pub fn call_barrage(&mut self, at: Vec2) {
        let mut rng = crate::game::dice::dice();
        for k in 0..12 {
            let off = if k == 5 { Vec2::ZERO } else { Vec2::new(rng.gen_range(-9.0..9.0), rng.gen_range(-6.0..6.0)) };
            self.barrage.push((2.4 + k as f32 * 0.42, on_ground(at + off)));
        }
        for x in [-300.0f32, 60.0, 420.0] {
            self.noises.push((Sfx::Thunder, Vec3::new(x, 8.0, -540.0)));
        }
    }

    /// The living emplacement closest to `p`.
    pub fn nearest_target(&self, p: Vec2) -> Option<Vec2> {
        let nests = NESTS.iter().zip(&self.nests).filter(|(_, n)| !n.silent).map(|(p, _)| p.0);
        let guns = GUNS.iter().zip(&self.cannons).filter(|(_, c)| !c.silent).map(|(p, _)| *p);
        nests.chain(guns).min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
    }

    pub fn smoke_screen(&mut self, at: Vec2, across: Vec2) {
        for k in -1..=1 {
            self.screens.push((at + across * k as f32 * SMOKE_RADIUS * 1.3, SMOKE_TIME, 0.0));
        }
    }

    /// Nobody walks through a boat on the sand.
    pub fn push_out(&self, p: Vec2, radius: f32) -> Vec2 {
        let mut p = p;
        for b in self.boats.iter().filter(|b| (0.0..STAY + 4.0).contains(&(self.t - b.lands)) && b.hit.is_none()) {
            let bow = b.pose(self.t).0.z + BOW;
            if (p.x - b.x).abs() < 1.7 + radius && p.y < bow + radius {
                p.y = bow + radius;
            }
        }
        p
    }

    pub fn update(&mut self, dt: f32, world: &World, zombies: &mut ZombieManager, player: Vec2, effects: &mut Effects, ord: &mut Ordnance) {
        self.noises.clear();
        self.gunfire.clear();
        self.blasts.clear();
        self.fresh = None;
        if !self.on {
            return;
        }
        self.t += dt;
        if let Some((_, age)) = &mut self.news {
            *age += dt;
        }
        self.sail(dt, effects, ord);
        self.march(dt, world, zombies, effects);
        self.fire_cannons(dt, zombies, ord);
        self.relieve(dt, zombies, player);
        self.rain(dt, player, ord);
        self.lay_smoke(dt, ord);

        if !self.secured && self.left() == (0, 0) {
            self.secured = true;
            self.announce(News::Secured);
        }
    }

    fn announce(&mut self, what: News) {
        self.news = Some((what, 0.0));
        self.fresh = Some(what);
    }

    /// Waves, wakes, unloading and wrecks.
    fn sail(&mut self, dt: f32, effects: &mut Effects, ord: &mut Ordnance) {
        let t = self.t;
        let mut rng = crate::game::dice::dice();
        if t > self.next_wave - GONE {
            let at = self.next_wave;
            self.next_wave += WAVE_GAP;
            for x in LANES {
                if rng.gen_bool(0.75) {
                    self.launch(x + rng.gen_range(-1.0..1.0), at + rng.gen_range(0.0..5.0), None);
                }
            }
        }
        self.boats.retain(|b| match b.hit {
            Some(h) => t - h < 26.0,
            None => t - b.lands < GONE,
        });
        let mut alive = self.troops.iter().filter(|a| a.dead.is_none()).count();
        for b in &mut self.boats {
            let (pos, rot) = b.pose(t);
            if let Some(h) = b.hit {
                b.blaze -= dt;
                if b.blaze <= 0.0 && t - h < 17.0 {
                    b.blaze = 0.16;
                    let at = Vec3::new(pos.x, pos.y.max(-1.0) + 1.6, pos.z);
                    ord.blaze(at, 1.5);
                    if rng.gen_bool(0.35) {
                        ord.smoke(at + Vec3::Y, Vec3::new(1.4, 5.5, 0.8), 2.2, 7.0, 0.05);
                    }
                }
                continue;
            }
            // Spray at the bow
            if b.incoming(t) && t < b.lands - 1.0 && rng.gen::<f32>() < dt * 9.0 {
                let s = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
                ord.mist(pos + rot * Vec3::new(s * 1.5, 0.9, BOW - 0.4), Vec3::new(s * 2.4, 2.2, 1.0), 0.45, 0.9);
            }
            let ashore = t - b.lands;
            while b.aboard > 0 && ashore > b.next {
                b.next += 0.40;
                b.aboard -= 1;
                if alive >= MAX_TROOPS {
                    continue;
                }
                alive += 1;
                let side = if b.aboard % 2 == 0 { -0.6 } else { 0.6 };
                let at = Vec2::new(b.x + side, pos.z + BOW + 1.6);
                self.troops.push(recruit(at, b.aboard as usize, &mut rng));
                effects.spawn_spray(Vec3::new(at.x, 0.0, at.y), Vec3::Y * 2.0, 0.3);
            }
        }
    }

    /// The infantry runs from line to line, lies down and shoots back.
    fn march(&mut self, dt: f32, world: &World, zombies: &mut ZombieManager, effects: &mut Effects) {
        let mut rng = crate::game::dice::dice();
        let quiet = self.nests.iter().filter(|n| n.silent).count() as f32;
        let ease = 1.0 - (-8.0 * dt).exp();
        // Keep the two close corners free for the player's squad. Two men from
        // the landing waves can pause a rank farther back, facing the bluff.
        let tank = world.sherman();
        let stops = tank.filter(|h| h.vel.length_squared() < 0.25).and_then(|h| {
            let threat = self.nearest_target(h.xz())?;
            let away = (h.xz() - threat).normalize_or(Vec2::NEG_Y);
            let center = h.xz() + away * 4.5;
            let stops = [center + away.perp() * 0.65, center - away.perp() * 0.65];
            stops.iter().all(|&p| {
                let eye = on_ground(threat) + Vec3::Y * 1.6;
                let ray = on_ground(p) + Vec3::Y - eye;
                h.gap(p) >= 1.2 && h.hit(eye, ray.normalize(), ray.length()).is_some()
                    && world.resolve_circle(p, 0.4).distance_squared(p) < 0.01
            }).then_some(stops)
        });
        let mut taken = [false; 2];
        for k in self.troops.iter().filter(|a| a.dead.is_none()).filter_map(|a| a.tank_slot) {
            taken[k] = true;
        }
        for a in &mut self.troops {
            a.flash = (a.flash - dt * 9.0).max(0.0);
            if let Some(t) = &mut a.dead {
                *t += dt;
                // Their ragdoll begins with the speed that they had.
                if a.fall > 0.0 {
                    a.speed = 0.0;
                }
                a.fall = (a.fall + dt * 2.4).min(1.0);
                continue;
            }
            if a.tank_slot.is_some() && stops.is_none() {
                a.tank_slot = None;
                a.wait = 0.0;
            }
            if let Some(spots) = stops.filter(|_| a.stage == 1 && a.wait <= 0.0 && a.tank_slot.is_none()) {
                if let Some(k) = (0..2).find(|&k| !taken[k] && a.pos.y < spots[k].y && a.pos.distance_squared(spots[k]) < 12.0 * 12.0) {
                    a.tank_slot = Some(k);
                    taken[k] = true;
                }
            }
            let stop = a.tank_slot.zip(stops).map(|(k, spots)| spots[k]);
            let to = stop.unwrap_or(a.goal) - a.pos;
            let mut lying = false;
            let arrival = if stop.is_some() { 0.04 } else { 1.0 };
            if to.length_squared() > arrival && a.wait <= 0.0 {
                let wet = a.pos.y < waterline(a.pos.x);
                a.speed += (if wet { WADING } else { RUN } - a.speed) * ease;
                let step = to.normalize() * a.speed * dt;
                let next = world.resolve_circle(a.pos + step, 0.40);
                let next = if tank.is_some() {
                    world.go_around(next, 0.40, terrain_height(a.pos.x, a.pos.y) + 0.05, step, a.speed * dt)
                } else {
                    next
                };
                // Around whatever blocks the way
                if next.distance(a.pos) < a.speed * dt * 0.35 {
                    a.goal.x += if a.phase.sin() > 0.0 { 3.0 } else { -3.0 } * dt * 4.0;
                }
                a.pos = next;
                a.phase += gait::pace(a.speed) * dt;
                let yaw = to.x.atan2(to.y);
                a.yaw += crate::game::track::wrap(yaw - a.yaw) * ease;
                if stop.is_some_and(|p| next.distance_squared(p) <= arrival) {
                    a.wait = rng.gen_range(3.0..6.0);
                } else if stop.is_none() && to.length_squared() < 2.25 {
                    a.wait = match a.stage {
                        0 => rng.gen_range(1.5..6.0),
                        // The shingle is the last cover before the wire.
                        1 => rng.gen_range(12.0..46.0) / (1.0 + quiet),
                        2 => rng.gen_range(5.0..14.0),
                        _ => f32::INFINITY,
                    };
                }
            } else {
                a.speed = 0.0;
                lying = true;
                a.wait -= dt;
                if a.wait <= 0.0 && a.stage + 1 < LINES.len() {
                    a.tank_slot = None;
                    a.stage += 1;
                    a.goal = Vec2::new((a.pos.x + rng.gen_range(-9.0..9.0f32)).clamp(-128.0, 128.0), LINES[a.stage] + rng.gen_range(-3.0..2.0));
                }
            }
            a.crouch += ((lying && !a.low) as u32 as f32 - a.crouch) * ease;
            a.prone += ((lying && a.low) as u32 as f32 - a.prone) * ease;

            a.cool -= dt;
            if !lying || a.cool > 0.0 {
                continue;
            }
            a.cool = rng.gen_range(1.4..4.2);
            let Some(foe) = zombies.find_nearest_alive(a.pos, 105.0) else { continue };
            let d = zombies.position(foe) - a.pos;
            a.yaw = d.x.atan2(d.y);
            let muzzle = soldier::low_muzzle(on_ground(a.pos), a.yaw, a.weapon, a.crouch, a.prone);
            let to = zombies.aim_point(foe, Zone::Head) - muzzle;
            let mut off = || rng.gen_range(-0.024..0.024f32);
            let dir = (to.normalize_or(Vec3::Z) + Vec3::new(off(), off() * 0.6, off())).normalize();
            let wall = world.trace(muzzle, dir, 130.0);
            if tank.is_some_and(|h| h.hit(muzzle, dir, to.length()).is_some()) {
                continue;
            }
            let reach = wall.map_or(130.0, |w| w.0);
            let hit = zombies.shoot(muzzle, dir, reach, 16.0);
            let end = hit.map_or(muzzle + dir * reach, |h| h.pos);
            effects.spawn_tracer(muzzle, end, hit.is_some());
            if let (None, Some((_, Surface::Ground))) = (hit, wall) {
                effects.spawn_dirt(end);
            }
            a.flash = 1.0;
            self.gunfire.push((a.weapon, muzzle));
        }
        // The oldest bodies make room.
        while self.troops.iter().filter(|a| a.dead.is_some()).count() > MAX_BODIES {
            let Some(old) = (0..self.troops.len()).max_by(|&i, &j| self.troops[i].dead.unwrap_or(-1.0).total_cmp(&self.troops[j].dead.unwrap_or(-1.0))) else { break };
            self.troops.remove(old);
        }
    }

    fn fire_cannons(&mut self, dt: f32, zombies: &ZombieManager, ord: &mut Ordnance) {
        let t = self.t;
        let mut rng = crate::game::dice::dice();
        for k in 0..self.cannons.len() {
            let from = pivot(k);
            let manned = zombies.manned(Post::Crew(k as u8)) > 0;
            let c = &mut self.cannons[k];
            c.recoil = (c.recoil - dt * 1.6).max(0.0);
            if c.wrecked {
                c.smoke -= dt;
                if c.smoke <= 0.0 {
                    c.smoke = 0.5;
                    ord.smoke(from + Vec3::new(0.0, 0.6, -2.5), Vec3::new(0.8, 2.6, -0.6), 0.9, 5.0, 0.07);
                }
            }
            if c.wrecked || !manned {
                if !c.silent {
                    c.silent = true;
                    self.announce(News::Cannon);
                }
                continue;
            }
            // Whoever is doomed comes first, from the cannon in front of it.
            let far = |b: &Boat| b.pose(t).0.distance_squared(from);
            let flight = |b: &Boat| b.pose(t).0.distance(from) / SHELL_SPEED;
            let mine = |b: &Boat| (0..GUNS.len()).all(|o| pivot(o).distance_squared(b.pose(t).0) >= far(b));
            let doomed = self.boats.iter().find(|b| b.hit.is_none() && b.doom.is_some_and(|d| t < d + 2.0 && t > d - 2.2) && mine(b));
            let target = doomed.or_else(|| self.boats.iter().filter(|b| b.incoming(t) && b.doom.is_none() && b.pose(t).0.z > -330.0).min_by(|a, b| far(a).total_cmp(&far(b)))).copied();
            let Some(b) = target else { continue };
            let due = flight(&b);
            let mut at = b.pose(t + due).0 + Vec3::Y * 1.3;
            let sure = doomed.is_some();
            let c = &mut self.cannons[k];
            let aim = (at - from).normalize_or(Vec3::NEG_Z);
            c.dir = c.dir.lerp(aim, 1.0 - (-3.0 * dt).exp()).normalize_or(aim);
            c.cool -= dt;
            let now = match b.doom.filter(|_| sure) {
                Some(d) => t + due >= d && !self.shells.iter().any(|s| s.boat == Some(b.id)),
                // The one in the middle fires in its own shot.
                None if self.active && k == 1 && (SHOTS[3] - 2.0..SHOTS[4]).contains(&t) => [18.7, 20.9].iter().any(|&s| s > t - dt && s <= t),
                None => c.cool <= 0.0,
            };
            if !now {
                continue;
            }
            c.cool = rng.gen_range(4.2..7.0);
            c.recoil = 1.0;
            // The player's own boat always arrives; the rest, most of the times.
            let hits = sure || self.t > END && rng.gen_bool(0.24);
            if !hits {
                at += Vec3::new(rng.gen_range(3.0..8.0) * if rng.gen_bool(0.5) { 1.0 } else { -1.0 }, -1.3, rng.gen_range(-9.0..9.0));
            }
            let muzzle = from + c.dir * GUN_MUZZLE;
            ord.shell(muzzle, (at - muzzle) / due + Vec3::Y * 0.5 * 9.8 * due, due, 2.2, [1.0, 0.62, 0.25]);
            ord.flash(muzzle, 26.0, 1.0);
            for n in 0..6 {
                let side = Vec3::new(rng.gen_range(-3.0..3.0), rng.gen_range(-0.5..2.0), 0.0);
                ord.smoke(muzzle + c.dir * n as f32 * 0.5, c.dir * (12.0 - n as f32 * 1.5) + side, 0.8, 2.2, 0.62);
            }
            self.shells.push(Shell { at, left: due, boat: hits.then_some(b.id) });
            self.noises.push((Sfx::Boom, muzzle));
        }
        let mut i = 0;
        while i < self.shells.len() {
            self.shells[i].left -= dt;
            if self.shells[i].left > 0.0 {
                i += 1;
                continue;
            }
            let s = self.shells.swap_remove(i);
            match self.boats.iter_mut().find(|b| Some(b.id) == s.boat && b.hit.is_none()) {
                Some(b) => {
                    b.hit = Some(t);
                    let at = b.pose(t).0;
                    ord.explosion(at + Vec3::Y * 1.4, 2.1);
                    ord.splash(Vec3::new(at.x + 2.0, 0.0, at.z), 1.6);
                    ord.splash(Vec3::new(at.x - 2.2, 0.0, at.z + 2.0), 1.4);
                }
                None if s.at.z < waterline(s.at.x) => {
                    ord.splash(Vec3::new(s.at.x, 0.0, s.at.z), 2.0);
                    self.noises.push((Sfx::Thunder, s.at));
                }
                None => ord.burst(on_ground(Vec2::new(s.at.x, s.at.z)), 0.8),
            }
        }
    }

    /// Another gunner takes an empty nest, while there are any.
    fn relieve(&mut self, dt: f32, zombies: &mut ZombieManager, player: Vec2) {
        for k in 0..self.nests.len() {
            let post = Post::Nest(k as u8);
            if self.nests[k].silent || zombies.manned(post) > 0 {
                self.nests[k].empty = 0.0;
                continue;
            }
            let n = &mut self.nests[k];
            n.empty += dt;
            let at = NESTS[k].0;
            let taken = !self.active && at.distance(player) < RELIEF_CLEAR * 0.5;
            if n.reliefs == 0 || taken {
                n.silent = true;
                self.announce(News::Nest);
            } else if n.empty > RELIEF_TIME && (self.active || at.distance(player) > RELIEF_CLEAR) {
                n.reliefs -= 1;
                zombies.station(at - Vec2::Y * 0.4, std::f32::consts::PI, WeaponKind::Mg42, post);
            }
        }
    }

    /// Mortars on the beach, and the fleet on the fields behind the bluff.
    fn rain(&mut self, dt: f32, player: Vec2, ord: &mut Ordnance) {
        let mut rng = crate::game::dice::dice();
        if self.t > self.mortar && !self.secured {
            self.mortar = self.t + rng.gen_range(1.1..3.0);
            let at = Vec2::new(rng.gen_range(-105.0..105.0), rng.gen_range(SHORE - 12.0..SHORE + 72.0));
            // It never falls on the player out of nowhere.
            if self.active || at.distance(player) > 9.0 {
                if at.y < waterline(at.x) {
                    ord.splash(Vec3::new(at.x, 0.0, at.y), 1.2);
                    self.noises.push((Sfx::Thunder, Vec3::new(at.x, 0.0, at.y)));
                } else {
                    let pos = on_ground(at);
                    ord.burst(pos, 0.55);
                    for _ in 0..3 {
                        ord.smoke(pos, Vec3::new(rng.gen_range(-2.0..2.0), rng.gen_range(5.0..11.0), rng.gen_range(-2.0..2.0)), 0.9, 2.0, 0.34);
                    }
                }
                self.blasts.push(Blast { pos: on_ground(at), radius: 3.8, damage: 46.0, ours: false });
            }
        }
        if self.t > self.fleet {
            self.fleet = self.t + rng.gen_range(2.2..5.5);
            let ship = [Vec3::new(-300.0, 9.0, -505.0), Vec3::new(60.0, 9.0, -585.0), Vec3::new(420.0, 9.0, -545.0)][rng.gen_range(0..3)];
            ord.flash(ship, 60.0, 1.0);
            for k in 0..3 {
                ord.smoke(ship + Vec3::X * k as f32 * 6.0, Vec3::new(1.0, 1.5, 7.0), 3.2, 5.0, 0.66);
            }
            self.noises.push((Sfx::Thunder, ship));
            let at = Vec2::new(rng.gen_range(-130.0..130.0), rng.gen_range(88.0..150.0));
            if at.distance(player) > 34.0 {
                ord.burst(on_ground(at), 1.1);
            }
        }
        for i in (0..self.barrage.len()).rev() {
            self.barrage[i].0 -= dt;
            if self.barrage[i].0 <= 0.0 {
                let (_, pos) = self.barrage.swap_remove(i);
                ord.burst(pos, 1.3);
                self.blasts.push(Blast { pos, radius: 6.5, damage: 185.0, ours: true });
            }
        }
    }

    fn lay_smoke(&mut self, dt: f32, ord: &mut Ordnance) {
        let mut rng = crate::game::dice::dice();
        self.screens.retain_mut(|(at, left, puff)| {
            *left -= dt;
            *puff -= dt;
            if *puff <= 0.0 && *left > 4.0 {
                *puff = 0.42;
                let off = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * rng.gen_range(0.0..SMOKE_RADIUS * 0.7);
                ord.smoke(on_ground(*at + off) + Vec3::Y * 0.9, Vec3::new(0.5, 0.5, 0.2), 2.6, 7.0, 0.80);
            }
            *left > 0.0
        });
    }

    pub fn haze(&self, out: &mut Vec<Haze>) {
        out.extend(self.screens.iter().map(|&(at, ..)| Haze { at, radius: SMOKE_RADIUS }));
    }

    // ---------------------------------------------------------------- cinematic

    /// Eye and what it looks at.
    pub fn shot(&self) -> (Vec3, Vec3) {
        let t = self.t;
        let v = Vec3::new;
        let k = |a: f32, b: f32| ((t - a) / (b - a)).clamp(0.0, 1.0);
        let boat = |x: f32, lands: f32| Boat::new(0, x, lands).pose(t);
        // Whoever stands behind the helm
        let aboard = |x: f32, lands: f32| {
            let (p, r) = boat(x, lands);
            (p + r * v(0.35, 2.95, -4.2), p + r * v(-0.1, 2.05, 6.0))
        };
        let first = |lane: usize| (LANES[lane], FIRST + (lane * 3 % 5) as f32 * 0.7);
        let [_, own, nest, gun, sunk, ramp, embrasure, beach, second] = SHOTS;
        if t < own {
            // The first wave passes under the camera, with the fleet behind.
            let k = k(0.0, own);
            return (v(-34.0, 11.0 - 3.0 * k, -168.0 + 10.0 * k), v(20.0, 7.0, -330.0));
        }
        if t < nest {
            let (x, lands) = first(3);
            return aboard(x, lands);
        }
        if t < gun {
            // Over the shoulder of the gunner
            let floor = on_ground(NESTS[2].0);
            return (floor + v(0.72, 1.74, 1.15 - 0.25 * k(nest, gun)), floor + v(-4.0, -4.5, -60.0));
        }
        if t < sunk {
            let floor = on_ground(GUNS[1]);
            return (floor + v(-9.5 + 1.5 * k(gun, sunk), 3.0, -10.5), floor + v(1.0, 1.7, -4.0));
        }
        if t < ramp {
            // The doomed boat of lane 1, seen from the water
            let (x, lands) = first(1);
            let p = boat(x, lands.max(24.2)).0;
            let p = if t > 24.2 { Boat { hit: Some(24.2), ..Boat::new(1, x, lands) }.pose(t).0 } else { p };
            let z = Boat::new(1, x, lands).pose(24.2).0.z;
            return (v(x + 15.0, 2.4, z + 15.0 - 3.0 * k(sunk, ramp)), v(x, 1.6 + (p.y - DRAFT) * 0.2, z));
        }
        if t < embrasure {
            // The ramp of lane 2 falls in front of the camera
            let (x, _) = first(2);
            let z = waterline(x) - SHALLOW;
            return (v(x + 5.6 - 1.4 * k(ramp, embrasure), 1.5, z + 13.5 + 2.5 * k(ramp, embrasure)), v(x, 0.9, z + 1.0));
        }
        if t < beach {
            let floor = on_ground(NESTS[2].0);
            return (floor + v(3.2 - 1.2 * k(embrasure, beach), 0.9, -9.5), floor + v(0.0, 1.6, -1.0));
        }
        if t < second {
            // Along the beach
            let k = k(beach, second);
            return (v(-70.0 + 22.0 * k, 4.6, -50.0), v(-14.0 + 10.0 * k, 0.4, -70.0));
        }
        let ours = (LANES[OURS], SECOND);
        if t < OUR_BOAT {
            // Our boat from the side, as the next one blows up
            let (p, _) = boat(ours.0, ours.1);
            return (p + v(-11.0, 3.4, -9.0), p + v(13.0, 1.2, 4.0));
        }
        aboard(ours.0, ours.1)
    }

    pub fn letterbox(&self) -> f32 {
        smooth(0.0, 0.8, self.t) * smooth(END, END - 0.6, self.t)
    }

    /// How black the picture is.
    pub fn fade(&self) -> f32 {
        1.0 - smooth(0.0, 1.6, self.t)
    }

    pub fn caption(&self) -> &'static str {
        match self.t {
            t if t < SHOTS[1] => "6 JUNE 1944  -  NORMANDY",
            t if t < SHOTS[2] => "FIRST WAVE  -  OMAHA BEACH, 06:30",
            t if t < SHOTS[4] => "WIDERSTANDSNEST 62  -  ATLANTIC WALL",
            t if t < SHOTS[5] => "88 MM FIRE ON THE LANDING CRAFT",
            t if t < SHOTS[6] => "RAMPS DOWN",
            t if t < SHOTS[7] => "THE BUNKERS KEEP FIRING",
            t if t < SHOTS[8] => "THE FIRST WAVE IS PINNED DOWN",
            _ => "SECOND WAVE  -  YOUR PLATOON",
        }
    }

    // ---------------------------------------------------------------- picture

    /// Announcement on screen, with its opacity.
    pub fn banner(&self) -> Option<(&'static str, f32)> {
        let (what, age) = self.news?;
        let (text, time) = match what {
            News::Nest => ("NEST SILENCED", 3.5),
            News::Cannon => ("CANNON OUT OF ACTION", 3.5),
            News::Secured => ("OMAHA BEACH IS OURS", 9.0),
        };
        (age < time).then(|| (text, smooth(0.0, 0.25, age) * smooth(time, time - 0.8, age)))
    }

    fn form(&self, i: usize, death: f32, frames: &Frames) -> Form {
        let p = SoldierPose { death, recoil: 0.0, ..self.troops[i].pose() };
        Form::Soldier { bones: soldier::pose(&p, frames.of(p.outfit)), outfit: p.outfit, tint: p.tint, weapon: Some(p.weapon), lost: 0 }
    }

    /// Gives a ragdoll to whoever has just died.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.troops.len() {
            let a = &self.troops[i];
            if a.dead.is_none() {
                self.troops[i].limp = None;
                continue;
            }
            let (mut id, fall, push) = (a.limp, a.fall, Vec3::new(a.yaw.sin(), 0.0, a.yaw.cos()) * a.speed);
            limp.follow(&mut id, fall, push, false, |frames, death| self.form(i, death, frames));
            self.troops[i].limp = id;
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.on {
            return;
        }
        let t = self.t;
        let eye = renderer.camera_pos();
        for b in self.boats.iter().copied().chain(extras(t)) {
            let (pos, rot) = b.pose(t);
            if pos.z < -480.0 {
                continue;
            }
            let hull = Mat4::from_rotation_translation(rot, pos);
            let char = if b.hit.is_some() { 0.35 } else { 1.0 };
            let tint = [char, char, char, 1.0];
            renderer.submit(MeshId::Higgins, InstanceRaw::new(hull, tint), pos + Vec3::Y, 7.0);
            let ramp = hull * Mat4::from_translation(Vec3::new(0.0, DECK, BOW)) * Mat4::from_rotation_x(1.72 * b.ramp(t));
            renderer.submit(MeshId::HigginsRamp, InstanceRaw::new(ramp, tint), pos + Vec3::Z * BOW, 3.5);
            if b.hit.is_some() || b.aboard == 0 {
                continue;
            }
            if pos.distance_squared(eye) > 70.0 * 70.0 {
                if b.aboard == CARGO {
                    renderer.submit(MeshId::BoatLoad, InstanceRaw::new(hull, [1.0; 4]), pos + Vec3::Y, 6.0);
                }
                continue;
            }
            // From the bow back; those in front leave first.
            for k in (CARGO - b.aboard) as usize..CARGO as usize {
                let place = Vec3::new(if k % 2 == 0 { -0.55 } else { 0.55 }, FLOOR, 3.7 - (k / 2) as f32 * 1.25);
                let nod = (t * 1.35 + k as f32).sin();
                soldier::submit_soldier(renderer, &SoldierPose {
                    ground: hull.transform_point3(place),
                    yaw: 0.06 * nod,
                    lean: 0.06 + 0.02 * nod,
                    crouch: 0.32 + 0.05 * nod,
                    weapon: kit(k),
                    ..standing()
                });
            }
        }
        for a in self.troops.iter().filter(|a| a.limp.is_none()) {
            let pose = a.pose();
            let m = soldier::submit_soldier(renderer, &pose);
            if a.flash > 0.4 && a.dead.is_none() {
                let m = soldier::flash_matrix(m, a.weapon, 0.08 + a.flash * 0.18, a.flash * 3.1);
                renderer.submit(MeshId::Particle, InstanceRaw::new(m, [1.0, 0.86, 0.32, 2.3]), pose.ground, 1.6);
            }
        }
        for (k, c) in self.cannons.iter().enumerate() {
            let mut dir = c.dir;
            if c.wrecked {
                dir = (dir - Vec3::Y * 0.22).normalize();
            }
            let at = pivot(k);
            let rot = Quat::from_rotation_y(dir.x.atan2(dir.z)) * Quat::from_rotation_x(-dir.y.asin());
            let shade = if c.wrecked { 0.4 } else { 1.0 };
            let m = Mat4::from_rotation_translation(rot, at - dir * 0.55 * c.recoil * c.recoil);
            renderer.submit(MeshId::Gun88, InstanceRaw::new(m, [shade, shade, shade, 1.0]), at, 6.5);
        }
    }
}

fn kit(k: usize) -> WeaponKind {
    const KIT: [WeaponKind; 6] = [WeaponKind::Garand, WeaponKind::Thompson, WeaponKind::Garand, WeaponKind::Bar, WeaponKind::Garand, WeaponKind::CarbineM1];
    KIT[k % KIT.len()]
}

fn standing() -> SoldierPose {
    SoldierPose {
        ground: Vec3::ZERO, yaw: 0.0, stride: 0.0, phase: 0.0, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0, weapon: WeaponKind::Garand,
        unarmed: None, seated: false, crouch: 0.0, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None, haul: None, outfit: Outfit::Gi, tint: [1.0; 4],
    }
}

fn recruit(at: Vec2, k: usize, rng: &mut impl Rng) -> Trooper {
    let spread = (k as f32 - CARGO as f32 * 0.5) * 1.6;
    Trooper {
        pos: at,
        yaw: 0.0,
        speed: 1.5,
        phase: rng.gen_range(0.0..6.28),
        hp: TROOPER_HP * rng.gen_range(0.6..1.5),
        weapon: kit(k),
        stage: 0,
        tank_slot: None,
        goal: Vec2::new(at.x + spread + rng.gen_range(-2.0..2.0), LINES[0] + rng.gen_range(-6.0..5.0)),
        wait: 0.0,
        cool: rng.gen_range(1.0..4.0),
        flash: 0.0,
        crouch: 0.0,
        prone: 0.0,
        low: rng.gen_bool(0.6),
        fall: 0.0,
        limp: None,
        dead: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 30.0;

    fn battle() -> (World, ZombieManager, Dday, Effects, Ordnance) {
        set_ground_profile(GroundProfile::Normandy);
        let world = World::generate(MapId::Normandy);
        let mut foes = ZombieManager::new();
        foes.set_map(&world);
        let mut d = Dday::default();
        d.reset(MapId::Normandy, &mut foes);
        (world, foes, d, Effects::new(), Ordnance::default())
    }

    #[test]
    fn sherman_shelters_two_squad_corners_and_a_landing_wave_until_it_moves() {
        use crate::game::{allies::AllyManager, cover, squad, vehicles::Vehicles};
        let (mut world, mut foes, mut d, mut fx, _) = battle();
        let (at, yaw) = Dday::tank();
        let mut vehicles = Vehicles::default();
        vehicles.leave(MeshId::MediumTank, at, yaw);
        vehicles.list_hulls(&mut world);
        let threat = d.nearest_target(at).unwrap();
        let eye = on_ground(threat) + Vec3::Y * 1.6;
        let mut platoon = AllyManager::new();
        platoon.spawn_platoon(Dday::landing());
        for x in [-1.0, 1.0] {
            platoon.enlist(1, at + Vec2::new(x, -8.0), 0.0);
        }
        platoon.select_all();
        assert!(squad::man_cover(&mut platoon.allies, &world, at, threat) >= 2);
        let mut positions = [Vec2::ZERO; 2];
        for (i, a) in platoon.allies[10..].iter().enumerate() {
            let s = a.brain.spot.unwrap();
            assert!(s.tank && !s.is_low());
            assert_eq!(cover::shelter(&world, eye, on_ground(s.at), 1.3), 1.0);
            let ray = on_ground(s.peek) + Vec3::Y - eye;
            assert!(world.sherman().unwrap().hit(eye, ray.normalize(), ray.length()).is_none());
            positions[i] = s.at;
        }
        assert!(positions[0].distance(positions[1]) >= 1.3);
        for k in 0..2 {
            let mut a = recruit(at - Vec2::Y * 10.0, k, &mut crate::game::dice::dice());
            a.stage = 1;
            a.goal = at + Vec2::Y * 7.0;
            d.troops.push(a);
        }
        for _ in 0..75 {
            d.march(DT, &world, &mut foes, &mut fx);
        }
        for a in &d.troops {
            assert!(a.tank_slot.is_some() && a.wait > 0.0, "{a:?}");
            let ray = on_ground(a.pos) + Vec3::Y - eye;
            assert!(world.sherman().unwrap().hit(eye, ray.normalize(), ray.length()).is_some());
        }
        world.hulls[0].vel = Vec2::X;
        d.march(DT, &world, &mut foes, &mut fx);
        assert!(d.troops.iter().all(|a| a.tank_slot.is_none()));
        assert_eq!(squad::man_cover(&mut platoon.allies, &world, at, threat), 0);
        world.clear_hulls();
        assert_eq!(cover::shelter(&world, eye, on_ground(positions[0]), 1.3), 0.0);
    }

    #[test]
    fn the_first_wave_loses_two_boats_and_the_second_brings_the_player() {
        let (world, mut foes, mut d, mut fx, mut ord) = battle();
        assert_eq!(d.left(), (6, 3));
        let (mut lost, mut crowd, mut sure) = (0, 0, true);
        while d.t < END {
            let before = d.boats.iter().filter(|b| b.hit.is_some()).count();
            d.update(DT, &world, &mut foes, Vec2::new(0.0, -400.0), &mut fx, &mut ord);
            ord.update(DT);
            lost += d.boats.iter().filter(|b| b.hit.is_some()).count().saturating_sub(before);
            crowd = crowd.max(d.exposed().count());
            sure &= !d.boats.iter().any(|b| b.x == LANES[OURS] && b.hit.is_some());
        }
        assert_eq!(lost, 3);
        assert!(sure, "our lane was hit");
        assert!(crowd >= 35, "{crowd}");
        let ours = d.boats.iter().find(|b| b.x == LANES[OURS] && b.lands == SECOND).expect("our boat");
        assert!(ours.ramp(d.t) > 0.99);
        assert!(world.resolve_circle(Dday::landing(), 0.46).distance(Dday::landing()) < 1e-3);
    }

    #[test]
    fn silencing_every_post_secures_the_beach() {
        let (world, mut foes, mut d, mut fx, mut ord) = battle();
        let mut hits = Vec::new();
        for _ in 0..2400 {
            for p in NESTS.iter().map(|n| n.0).chain(GUNS) {
                foes.blast(on_ground(p), 2.0, 900.0, &world, &mut hits);
            }
            d.update(DT, &world, &mut foes, Vec2::new(0.0, -400.0), &mut fx, &mut ord);
            if d.secured {
                break;
            }
        }
        assert!(d.secured, "{:?}", d.left());
    }

    #[test]
    fn boats_never_jump() {
        let b = Boat::new(0, -16.0, 57.0);
        let mut last = b.pose(0.0).0;
        for k in 1..3600 {
            let p = b.pose(k as f32 / 30.0).0;
            assert!(p.distance(last) < 0.30, "{last} -> {p} at {}", k as f32 / 30.0);
            last = p;
        }
    }
}
