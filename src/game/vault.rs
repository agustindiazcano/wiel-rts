//! THE VAULT: the mission. An exosuit is dropped under HOLLOW STATION, opens its way with fire and
//! steam, and loses the ground under its feet. Whoever was in it goes on with a pistol, meets the
//! queen in the hall of hands and runs for the dropship before the company burns the place.

use std::fmt::Write;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use crate::game::allies::Role;
use crate::game::barriers::OpeningState;
use crate::game::ids::{MapId, MeshId};
use crate::game::items::{Item, ItemKind, Pack};
use crate::game::sound::bank::Sfx;
use crate::game::weapons::WeaponKind;
use crate::game::world::vault::{self, Gate, BREAK, CACHE, GLOWS, HANDS, JETS, LANDING, LEVER, LIFT, NORTH, PLUGS, PLUG_NAMES, QUEEN, RAMP, ROOMS, SLEEPERS, SPAN, START, STATUE, STEAM, VENTS, WAKE, WAYS};
use crate::game::zombie::ZombieKind;
use crate::game::Game;

mod scenes;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// In the exosuit, to the lift.
    Tunnels,
    /// Going down in it.
    Ride,
    /// The steam does not reach the gate.
    Steam,
    /// The gate is open, and the floor of the span is not what it was.
    Gallery,
    /// The floor gives way. The exosuit stays below.
    Fall,
    /// On foot, with a pistol.
    Grotto,
    /// With the smart gun, toward the hall.
    Armed,
    Queen,
    /// She is dead, and the company has started its count.
    Escape,
    /// The dropship leaves.
    Leave,
    Won,
    Lost,
}

const STAGES: [Stage; 12] = [Stage::Tunnels, Stage::Ride, Stage::Steam, Stage::Gallery, Stage::Fall, Stage::Grotto, Stage::Armed, Stage::Queen, Stage::Escape, Stage::Leave, Stage::Won, Stage::Lost];

/// Most creatures hunting at once, and seconds between two of them, in each stage.
const PRESSURE: [(usize, f32); 9] = [(9, 1.7), (0, 0.0), (12, 1.5), (13, 1.1), (0, 0.0), (2, 9.0), (3, 6.0), (4, 5.0), (9, 1.8)];

const RIDE: f32 = 8.0;
const FALL: f32 = 5.4;
/// The moment of the fall when the water is reached.
const SPLASH: f32 = 1.75;
const COUNTDOWN: f32 = 80.0;
const WORK: f32 = 1.6;
const REACH: f32 = 2.6;
const RADIO: f32 = 7.0;
const GROWTH: f32 = 950.0;
const REWARD: u32 = 3000;
/// For each marine who comes back, and what there is to spend in the shop from the start.
const EACH: u32 = 250;
const FUNDS: u32 = 600;
const SQUAD: [Role; 4] = [Role::Gunner, Role::Rifleman, Role::Smg, Role::Medic];
/// How much tougher this queen is than the ones of the other hives.
const QUEEN_HEALTH: f32 = 2.8;
/// A creature does not come out of a burrow closer than this to the player.
const BERTH: f32 = 8.0;
/// Seconds between two jets of a vent of the bridge, how long each one blows, and what it takes in one.
const JET_EVERY: f32 = 2.6;
const JET_BLOWS: f32 = 0.95;
const JET_BURN: f32 = 42.0;

/// What plays before, between and after the parts that are played.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Scene {
    Drop,
    Fall,
    Leave,
}

pub struct Vault {
    /// On this map.
    pub on: bool,
    /// The camera belongs to a scene.
    scene: Option<(Scene, f32)>,
    pub stage: Stage,
    /// Seconds in this stage.
    t: f32,
    /// Where `R` goes back to after dying.
    check: Stage,
    work: f32,
    /// Something to work at is in reach: E belongs to it.
    pub near: bool,
    /// Health of the growths over the valves.
    growth: [f32; 3],
    count: f32,
    rush: usize,
    rest: f32,
    line: &'static str,
    line_left: f32,
    holes: Vec<Vec2>,
    known: u32,
    lit: [bool; ROOMS.len()],
    /// How far each gate has opened, from 0 to 1.
    slid: [f32; 4],
    /// Where the exosuit was left, if it was before the fall.
    wreck: Option<Vec2>,
    /// The exosuit went down with the floor, and the marines who got to the dropship.
    sank: bool,
    saved: usize,
    puff: f32,
    time: f32,
}

impl Vault {
    pub fn new() -> Self {
        Self {
            on: false, scene: None, stage: Stage::Tunnels, t: 0.0, check: Stage::Tunnels, work: 0.0, near: false, growth: [GROWTH; 3], count: COUNTDOWN, rush: 0, rest: 0.0,
            line: "", line_left: 0.0, holes: Vec::with_capacity(VENTS.len()), known: u32::MAX, lit: [false; ROOMS.len()], slid: [0.0; 4], wreck: None, sank: false, saved: 0, puff: 0.0, time: 0.0,
        }
    }

    pub fn active(&self) -> bool {
        self.scene.is_some()
    }

    fn say(&mut self, line: &'static str) {
        (self.line, self.line_left) = (line, RADIO);
    }

    /// Whether a room has its lights: the ones in sight, or where the scene is.
    fn shows(&self, room: usize) -> bool {
        match self.scene {
            Some((Scene::Drop, _)) => room == 0,
            Some((Scene::Fall, _)) => room == SPAN,
            Some((Scene::Leave, _)) => room >= LANDING - 1,
            None => self.lit[room],
        }
    }

    fn blocked(&self) -> usize {
        self.growth.iter().filter(|g| **g > 0.0).count()
    }

    /// Where the player has to go now, and what for.
    fn goal(&self, me: Vec2) -> Option<(Vec3, &'static str)> {
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        match self.stage {
            Stage::Tunnels => Some((at(LEVER, 1.3), "REACH THE LIFT BEYOND THE CROSSING")),
            Stage::Ride => Some((at(ROOMS[LIFT].middle(), 1.4), "HOLD ON")),
            Stage::Steam => {
                let near = |k: &usize| Vec2::new(PLUGS[*k].0.x, PLUGS[*k].0.z).distance_squared(me);
                (0..3).filter(|&k| self.growth[k] > 0.0).min_by(|a, b| near(a).total_cmp(&near(b))).map(|k| (PLUGS[k].0, "SHOOT WHAT BLOCKS THE STEAM MAINS"))
            }
            Stage::Gallery => Some((at(Vec2::new(40.0, BREAK - 4.0), 1.4), "GO THROUGH THE GATE")),
            Stage::Grotto => Some((at(CACHE, 0.8), "FIND A WEAPON")),
            Stage::Armed => Some((at(Vec2::new(-59.0, 0.0), 1.6), "FOLLOW THE CRACK")),
            Stage::Queen => None,
            Stage::Escape => Some((at(RAMP, 1.6), "GET TO THE DROPSHIP")),
            _ => None,
        }
    }

    /// What E does here.
    fn job(&self) -> Option<(Vec2, &'static str)> {
        match self.stage {
            Stage::Tunnels => Some((LEVER, "HOLD E: SEND THE LIFT DOWN")),
            Stage::Grotto => Some((CACHE, "HOLD E: TAKE THE SMART GUN")),
            _ => None,
        }
    }

    /// Whether the jet of the bridge `k` blows now, and for how long it has.
    fn jet(&self, k: usize) -> Option<f32> {
        let t = (self.time / JET_EVERY + JETS[k].1).fract() * JET_EVERY;
        (t < JET_BLOWS).then_some(t)
    }
}

fn supplies(pack: &[ItemKind]) -> Pack {
    let mut p = Pack::default();
    pack.iter().for_each(|k| {
        p.add(Item::new(*k));
    });
    p
}

impl Game {
    /// `opening`: the mission starts from the beginning, and with its scene. Otherwise it goes back to
    /// the last place where it was safe.
    pub(super) fn begin_vault(&mut self, opening: bool) {
        self.take_suit_off();
        self.suit.reset();
        let check = if opening { Stage::Tunnels } else { self.vault.check };
        let holes = std::mem::take(&mut self.vault.holes);
        self.vault = Vault { on: self.world.map_id == MapId::Vault, check, holes, ..Vault::new() };
        if !self.vault.on {
            return;
        }
        (self.zombies.hold, self.zombies.to_spawn) = (true, 0);
        for (door, way) in self.world.barriers.list.iter_mut().zip(vault::gates()) {
            (door.state, door.hp, door.weld) = (vault::shut(way.gate), door.max_hp, 0.0);
        }
        self.vault.slid[0] = 1.0;
        self.nav.rebuild(&self.world);
        self.face_north(START);
        self.player.gold = self.player.gold.max(FUNDS);
        // They came down on ropes before the suit.
        for (k, role) in SQUAD.into_iter().enumerate() {
            self.allies.post(role, START + Vec2::new([-4.6, -2.7, 2.7, 4.6][k], 1.0), NORTH);
        }
        use ItemKind::*;
        let (smart, pistol) = (Mag(WeaponKind::SmartGun), Mag(WeaponKind::Pistol));
        for (x, z, name, pack) in [
            (-64.0, 46.0, "DROWNED PACK", &[pistol, pistol, Bandage, Medkit][..]),
            (-58.0, 13.0, "SURVEY TEAM", &[smart, smart, Medkit, Grenade, Grenade]),
            (-56.8, 6.4, "SURVEY TEAM", &[smart, Bandage, Adrenaline]),
            (-76.0, 1.0, "HALL OF HANDS", &[smart, smart, Medkit]),
            (-47.0, -20.0, "HALL OF HANDS", &[smart, Medkit, Grenade]),
        ] {
            self.loot.push(Vec3::new(x, 0.0, z), name, false, supplies(pack));
        }
        if check >= Stage::Grotto {
            self.vault.stage = Stage::Fall;
            self.advance_vault();
            if check >= Stage::Armed {
                self.advance_vault();
                self.face_north(CACHE + Vec2::new(1.4, 0.0));
            }
            return;
        }
        self.put_suit_on();
        self.wake_vault(0);
        self.vault.say("LT. MORROW: YOU ARE DOWN. THE LIFT IS PAST THE CROSSING. SOMETHING HEARD YOU LAND");
        if opening {
            self.play_scene(Scene::Drop);
        }
    }

    fn face_north(&mut self, at: Vec2) {
        self.player.stand_at(Vec3::new(at.x, 0.0, at.y));
        (self.player.velocity, self.player.yaw) = (Vec2::ZERO, NORTH);
        (self.camera.fps_yaw, self.camera.fps_pitch) = (NORTH, 0.0);
        self.camera.yaw = NORTH + std::f32::consts::PI;
        self.shoulder_off();
    }

    /// The creatures of a part of the mission appear in their rooms.
    fn wake_vault(&mut self, part: u8) {
        for (k, &(x, z, _)) in SLEEPERS.iter().enumerate().filter(|(_, s)| s.2 == part) {
            let kind = match k % 4 {
                1 if part > 0 && part < 3 => ZombieKind::Warrior,
                2 => ZombieKind::Runner,
                _ => ZombieKind::Shambler,
            };
            self.zombies.settle_xeno(Vec2::new(x, z), kind, part);
        }
    }

    fn set_gate(&mut self, gate: Gate, state: OpeningState) {
        for (door, _) in self.world.barriers.list.iter_mut().zip(vault::gates()).filter(|(_, w)| w.gate == gate) {
            door.state = state;
            self.sound.play(Sfx::HitMetal, door.pos + Vec3::Y * 2.0);
            self.sound.play(Sfx::Ignition, door.pos + Vec3::Y * 2.0);
        }
        self.nav.rebuild(&self.world);
    }

    /// Brings whoever of the squad is alive, and not in `room`, around `to`.
    fn bring_squad(&mut self, room: Option<usize>, to: [Vec2; 4]) {
        let mut k = 0;
        for a in self.allies.allies.iter_mut().filter(|a| !a.vital.is_dead()) {
            if room.is_some_and(|r| ROOMS[r].holds(a.pos)) {
                continue;
            }
            // More than four when some were hired
            let at = self.world.resolve_circle(to[k % 4] + Vec2::X * (0.9 * (k / 4) as f32), 0.42);
            a.appear(Vec3::new(at.x, 0.0, at.y));
            a.order_pos = None;
            k += 1;
        }
    }

    /// Goes to the next stage of the mission.
    fn advance_vault(&mut self) {
        let next = match self.vault.stage {
            Stage::Tunnels => {
                self.set_gate(Gate::LiftIn, OpeningState::Locked);
                self.camera.add_shake(0.4, 0.6);
                let c = ROOMS[LIFT].middle();
                self.bring_squad(Some(LIFT), [Vec2::new(-3.6, 3.4), Vec2::new(-1.4, 3.6), Vec2::new(-1.4, -3.6), Vec2::new(1.6, -3.4)].map(|d| c + d));
                // A suit that was left outside stays up there.
                self.suit.parked = self.suit.parked.filter(|s| ROOMS[LIFT].holds(s.0));
                // Whatever was not in the cage stays up there.
                self.zombies.clear_strays();
                self.vault.say("LT. MORROW: GOING DOWN. THE SURVEY TEAM CALLED THAT PLACE THE VAULT. NOBODY ANSWERED SINCE");
                Stage::Ride
            }
            Stage::Ride => {
                self.set_gate(Gate::LiftOut, OpeningState::Open);
                self.wake_vault(1);
                self.vault.rush = 4;
                self.vault.rest = 3.0;
                self.vault.say("LT. MORROW: THAT GATE MOVES WITH STEAM - THE HIVE GREW OVER THREE VALVES. FOLLOW THE PIPES");
                Stage::Steam
            }
            Stage::Steam => {
                self.vault.growth = [0.0; 3];
                self.set_gate(Gate::Steam, OpeningState::Open);
                self.camera.add_shake(0.35, 0.8);
                self.wake_vault(2);
                self.vault.rush = 6;
                self.vault.rest = 1.0;
                self.vault.say("LT. MORROW: PRESSURE IS UP AND THE GATE IS MOVING. SO IS EVERYTHING ELSE DOWN THERE");
                Stage::Gallery
            }
            Stage::Gallery => {
                self.zombies.clear_strays();
                self.vault.wreck = None;
                self.vault.sank = self.suit.on || self.suit.parked.is_some_and(|s| ROOMS[SPAN].holds(s.0));
                self.play_scene(Scene::Fall);
                Stage::Fall
            }
            Stage::Fall => {
                self.take_suit_off();
                self.suit.parked = None;
                self.zombies.clear_strays();
                for k in 0..3 {
                    self.zombies.retire(k, |_| {});
                }
                self.vault.check = Stage::Grotto;
                self.vault.wreck = self.vault.sank.then_some(Vec2::new(-52.5, 47.5));
                self.face_north(WAKE);
                self.bring_squad(None, [Vec2::new(-2.6, 1.2), Vec2::new(2.4, 1.6), Vec2::new(-1.4, 3.2), Vec2::new(1.4, 3.6)].map(|d| WAKE + d));
                self.player.hp = self.player.hp.max(self.player.max_hp * 0.6);
                self.vault.rest = 14.0;
                self.wake_vault(3);
                self.vault.say("CPL. VEGA: WE FELL INTO WATER AND THE SUIT IS GONE. TELL ME THERE IS A WAY OUT");
                Stage::Grotto
            }
            Stage::Grotto => {
                let inv = &mut self.player.inventory;
                inv.unlock_and_equip(WeaponKind::SmartGun);
                inv.stock(WeaponKind::SmartGun, 4);
                self.player.equip_weapon(WeaponKind::SmartGun);
                self.vault.check = Stage::Armed;
                self.vault.rush = 3;
                self.vault.rest = 2.5;
                self.sound.click();
                self.vault.say("LT. MORROW: THERE IS DAYLIGHT NORTH OF YOU - BEYOND A BIG HALL. I WILL MEET YOU THERE");
                Stage::Armed
            }
            Stage::Armed => {
                self.zombies.hatch_xeno(QUEEN, self.player.position, ZombieKind::Queen);
                self.zombies.multiply_health(ZombieKind::Queen, QUEEN_HEALTH);
                self.camera.add_shake(0.5, 1.0);
                self.sound.play(Sfx::BeastDeath, Vec3::new(QUEEN.x, 3.0, QUEEN.y));
                self.vault.rest = 9.0;
                self.vault.say("CPL. VEGA: LIEUTENANT - I FOUND THE QUEEN");
                Stage::Queen
            }
            Stage::Queen => {
                self.set_gate(Gate::Queen, OpeningState::Open);
                (self.vault.count, self.vault.rush, self.vault.rest) = (COUNTDOWN, 5, 2.0);
                self.camera.add_shake(0.5, 1.2);
                self.sound.play(Sfx::Boom, self.player.world_pos() + Vec3::new(0.0, 8.0, -20.0));
                self.vault.say("LT. MORROW: THE COMPANY HAS SET OFF THE REFINERY REACTOR. RUN. MIND THE STEAM ON THE BRIDGE");
                Stage::Escape
            }
            Stage::Escape => {
                self.zombies.clear_strays();
                self.zombies.retire(3, |_| {});
                self.vault.saved = self.allies.allies.iter().filter(|a| a.is_up()).count();
                self.player.gold += REWARD + EACH * self.vault.saved as u32;
                self.vault.check = Stage::Tunnels;
                self.play_scene(Scene::Leave);
                Stage::Leave
            }
            Stage::Leave => Stage::Won,
            end => end,
        };
        (self.vault.stage, self.vault.t, self.vault.work, self.vault.near) = (next, 0.0, 0.0, false);
        self.vault.known = u32::MAX;
    }

    pub(super) fn update_vault(&mut self, dt: f32) {
        if !self.vault.on {
            return;
        }
        self.keep_off_suit();
        let me = self.player.position;
        let v = &mut self.vault;
        v.t += dt;
        v.time += dt;
        v.line_left = (v.line_left - dt).max(0.0);
        for (slid, door) in v.slid.iter_mut().zip(&self.world.barriers.list) {
            let goal = (door.state == OpeningState::Open) as u32 as f32;
            *slid += (goal - *slid).clamp(-dt * 1.1, dt * 0.7);
        }
        // Without hull, the pilot goes on alone.
        if self.suit.on && self.player.alive && self.player.hull <= 0.0 {
            self.lose_suit();
        }
        let free = self.player.alive && !self.camera.is_command() && !self.menu.open && !self.shop.open && !self.bag.open;
        let v = &mut self.vault;
        v.near = v.job().is_some_and(|j| free && j.0.distance(me) < REACH);
        let hand = if self.suit.on { self.suit.hand } else { self.input.is_key_down(KeyCode::KeyE) };
        let way = if v.near && hand { 1.0 } else { -1.0 };
        v.work = (v.work + way * dt / WORK).max(0.0);
        if v.work >= 1.0 {
            self.advance_vault();
        }
        if self.player.alive {
            match self.vault.stage {
                Stage::Ride => {
                    if self.vault.t < RIDE - 0.6 {
                        self.camera.add_shake(0.045, 0.12);
                    }
                    if self.vault.t >= RIDE {
                        self.camera.add_shake(0.45, 0.35);
                        self.advance_vault();
                    }
                }
                Stage::Steam if self.vault.blocked() == 0 => self.advance_vault(),
                Stage::Gallery if ROOMS[SPAN].holds(me) && me.y < BREAK - 2.2 => self.advance_vault(),
                Stage::Armed if ROOMS[HANDS].holds(me) && me.y < 0.5 => self.advance_vault(),
                Stage::Queen if !self.zombies.any_alive(ZombieKind::Queen) => self.advance_vault(),
                Stage::Escape => {
                    self.vault.count -= dt;
                    if rand::thread_rng().gen_bool((dt as f64 * 0.5).min(1.0)) {
                        self.shake_the_vault();
                    }
                    if me.distance(RAMP) < 3.6 {
                        self.advance_vault();
                    } else if self.vault.count <= 0.0 {
                        self.burn_vault();
                    }
                }
                _ => {}
            }
        }
        self.blow_steam(dt);
        self.send_to_vault(dt);
        self.look_around_vault();
    }

    /// The exosuit breaks and its pilot gets out.
    fn lose_suit(&mut self) {
        let at = self.player.world_pos();
        self.take_suit_off();
        self.vault.wreck = Some(self.player.position);
        self.ordnance.explosion(at + Vec3::Y * 1.6, 0.8);
        self.effects.spawn_sparks(at + Vec3::Y * 1.6, Vec2::Y, 30);
        self.sound.play(Sfx::Boom, at);
        self.camera.add_shake(0.8, 0.5);
        // The survey rifle that was strapped to the seat
        self.player.inventory.unlock_and_equip(WeaponKind::AssaultRifle);
        self.player.inventory.stock(WeaponKind::AssaultRifle, 3);
        self.player.equip_weapon(WeaponKind::AssaultRifle);
        self.vault.say("CPL. VEGA: JUNO IS DEAD. I AM NOT. GOING ON WITH THE RIFLE");
    }

    fn shake_the_vault(&mut self) {
        let mut rng = rand::thread_rng();
        let at = self.player.world_pos() + Vec3::new(rng.gen_range(-9.0..9.0), 0.0, rng.gen_range(-14.0..4.0));
        self.camera.add_shake(0.28, 0.5);
        self.sound.play(Sfx::Thunder, at);
        for _ in 0..3 {
            self.ordnance.smoke(at + Vec3::new(rng.gen_range(-1.5..1.5), 6.0, rng.gen_range(-1.5..1.5)), Vec3::NEG_Y * 3.0, 1.2, 2.0, 0.16);
        }
        self.effects.spawn_dirt(at + Vec3::Y * 0.2);
    }

    fn burn_vault(&mut self) {
        let at = self.player.world_pos();
        for k in 0..5 {
            self.ordnance.explosion(at + Vec3::new((k as f32 * 2.4).cos() * 2.5, 0.6, (k as f32 * 2.4).sin() * 2.5), 1.0);
        }
        self.sound.play(Sfx::Boom, at);
        self.camera.add_shake(1.0, 1.2);
        self.player.take_damage(1.0e6);
        (self.vault.stage, self.vault.t, self.vault.count) = (Stage::Lost, 0.0, 0.0);
    }

    /// Steam out of the valves that are free, of the gate and across the bridge, where it burns.
    fn blow_steam(&mut self, dt: f32) {
        self.vault.puff -= dt;
        let puff = self.vault.puff <= 0.0;
        if puff {
            self.vault.puff = 0.07;
        }
        let me = self.player.world_pos();
        let mut rng = rand::thread_rng();
        if puff && (Stage::Steam..=Stage::Gallery).contains(&self.vault.stage) {
            for k in 0..3 {
                let (p, out) = PLUGS[k];
                let n = Vec3::new(out.x, 0.0, out.y);
                if self.vault.growth[k] <= 0.0 && p.distance_squared(me) < 1600.0 && rng.gen_bool(0.4) {
                    self.ordnance.mist(p + n * 0.6, n * 2.6 + Vec3::Y * 1.2, 0.5, 1.1);
                }
            }
            if self.vault.stage == Stage::Gallery && self.vault.t < 5.0 {
                for s in [-1.0f32, 1.0] {
                    self.ordnance.mist(Vec3::new(40.0 + s * 2.6, 0.3 + 3.4 * rng.gen::<f32>(), -5.4), Vec3::new(s * -1.4, 0.8, 3.6), 0.6, 1.2);
                }
            }
        }
        if self.vault.stage < Stage::Armed || self.vault.stage == Stage::Lost {
            return;
        }
        for (k, &(z, _)) in JETS.iter().enumerate() {
            let Some(t) = self.vault.jet(k) else { continue };
            if (z - me.z).abs() > 45.0 {
                continue;
            }
            // From one side to the other, now from here and now from there
            let side = if k % 2 == 0 { -1.0f32 } else { 1.0 };
            let from = Vec3::new(-59.0 + side * 3.6, 0.9, z);
            if t < dt * 1.5 {
                self.sound.play(Sfx::Ignition, from);
            }
            if puff {
                for y in [0.0f32, 0.7] {
                    self.ordnance.mist(from + Vec3::Y * y, Vec3::new(-side * rng.gen_range(9.0..12.0), 0.5, rng.gen_range(-0.4..0.4)), 0.55, 0.75);
                }
            }
            if self.player.alive && !self.god_mode && (me.z - z).abs() < 0.75 && ROOMS[12].holds(self.player.position) {
                self.player.take_damage(JET_BURN * dt / JET_BLOWS * 2.0);
                self.effects.trigger_damage(0.5);
                self.camera.add_shake(0.10, 0.1);
            }
        }
    }

    /// A bullet, a flame or a blast that reaches a growth. `near`: how close to its middle it passes.
    fn hurt_growth(&mut self, k: usize, damage: f32) {
        if self.vault.stage != Stage::Steam || self.vault.growth[k] <= 0.0 {
            return;
        }
        // Without the cannon it would take all day.
        self.vault.growth[k] -= damage * if self.suit.on { 1.0 } else { 2.5 };
        self.effects.trigger_hit_marker(self.vault.growth[k] <= 0.0, false);
        if self.vault.growth[k] > 0.0 {
            return;
        }
        let (p, out) = PLUGS[k];
        let n = Vec3::new(out.x, 0.0, out.y);
        self.ordnance.explosion(p + n * 0.5, 0.7);
        self.effects.acid_blood = true;
        self.effects.spawn_blood(p + n * 0.8, out, true);
        self.sound.play(Sfx::XenoDeath, p);
        self.sound.play(Sfx::Ignition, p);
        self.vault.rush += 3;
        match self.vault.blocked() {
            2 => self.vault.say("LT. MORROW: ONE VALVE IS FREE. TWO TO GO"),
            1 => self.vault.say("LT. MORROW: TWO VALVES. THE LAST ONE IS WHERE THE PIPE STILL RUNS COLD"),
            _ => {}
        }
    }

    /// Whether a bullet stops at one of the growths.
    pub(super) fn shoot_growth(&mut self, origin: Vec3, dir: Vec3, reach: f32, damage: f32) -> Option<Vec3> {
        if !self.vault.on || self.vault.stage != Stage::Steam {
            return None;
        }
        for k in 0..3 {
            let (p, out) = PLUGS[k];
            let c = p + Vec3::new(out.x, 0.0, out.y) * 0.35;
            let along = (c - origin).dot(dir);
            if self.vault.growth[k] > 0.0 && along > 0.0 && along < reach + 1.0 && (origin + dir * along).distance(c) < 1.25 {
                self.hurt_growth(k, damage);
                return Some(origin + dir * (along - 0.6).max(0.0));
            }
        }
        None
    }

    pub(super) fn burn_growths(&mut self, from: Vec3, dir: Vec3, range: f32, damage: f32) {
        if !self.vault.on {
            return;
        }
        for k in 0..3 {
            let to = PLUGS[k].0 - from;
            let d = to.length();
            if d < range && to.dot(dir) > 0.84 * d && self.world.in_sight(from, PLUGS[k].0) {
                self.hurt_growth(k, damage * 1.6);
            }
        }
    }

    pub(super) fn blast_growths(&mut self, at: Vec3, radius: f32, damage: f32) {
        if !self.vault.on {
            return;
        }
        for k in 0..3 {
            if PLUGS[k].0.distance(at) < radius + 1.0 {
                self.hurt_growth(k, damage * 1.4);
            }
        }
    }

    /// Creatures come out of the burrows that have a way to the player.
    fn send_to_vault(&mut self, dt: f32) {
        let Some(&(most, every)) = PRESSURE.get(self.vault.stage as usize) else { return };
        if most == 0 || !self.player.alive {
            return;
        }
        // More prey brings more of them.
        let squad = self.allies.count().min(6);
        let (most, every) = (most + squad as usize, every / (1.0 + 0.2 * squad as f32));
        self.vault.rest -= dt;
        if self.vault.rest > 0.0 {
            return;
        }
        let rush = self.vault.rush > 0;
        if !rush && self.zombies.strays() >= most {
            self.vault.rest = 0.6;
            return;
        }
        self.vault.rest = if rush { 0.4 } else { every };
        let open = self.world.barriers.list.iter().enumerate().fold(0u32, |bits, (k, d)| bits | (d.passable() as u32) << k);
        if self.vault.known != open {
            self.vault.known = open;
            self.vault.holes.clear();
            self.vault.holes.extend(VENTS.iter().map(|v| Vec2::new(v.0, v.1)));
            self.nav.keep_reachable(&mut self.vault.holes, self.player.position);
        }
        let (me, eye) = (self.player.position, self.player.eye_world_pos());
        let mut rng = rand::thread_rng();
        let mut best: Option<(f32, Vec2)> = None;
        for &at in &self.vault.holes {
            let d = at.distance(me);
            // In sight only when there is nowhere else
            let far = if self.world.in_sight(eye, Vec3::new(at.x, 0.9, at.y)) { d + 25.0 } else { d };
            if d < BERTH || best.is_some_and(|b| b.0 < far) || rng.gen_bool(0.35) {
                continue;
            }
            best = Some((far, at));
        }
        let Some((_, at)) = best else { return };
        let roll: f32 = rng.gen();
        let suited = self.suit.on;
        let kind = match self.vault.stage {
            Stage::Steam | Stage::Gallery if suited && roll < 0.16 => ZombieKind::Warrior,
            Stage::Grotto => ZombieKind::Shambler,
            _ if roll < 0.55 => ZombieKind::Runner,
            _ => ZombieKind::Shambler,
        };
        self.zombies.hatch_xeno(at, me, kind);
        self.sound.play(Sfx::XenoIdle, Vec3::new(at.x, 0.8, at.y));
        self.vault.rush = self.vault.rush.saturating_sub(1);
    }

    /// Lights do not go through walls: only the rooms in sight have theirs.
    fn look_around_vault(&mut self) {
        let lit = &mut self.vault.lit;
        *lit = [self.camera.is_command(); ROOMS.len()];
        let Some(here) = vault::room_at(self.player.position) else { return };
        lit[here] = true;
        for _ in 0..2 {
            let before = *lit;
            let mut gate = 0;
            for w in &WAYS {
                let open = w.gate == Gate::Arch || {
                    gate += 1;
                    self.vault.slid[gate - 1] > 0.05
                };
                let out = if w.along_x { Vec2::Y } else { Vec2::X };
                if let (true, Some(a), Some(b)) = (open, vault::room_at(w.at + out), vault::room_at(w.at - out)) {
                    if before[a] || before[b] {
                        (lit[a], lit[b]) = (true, true);
                    }
                }
            }
        }
    }

    /// How much of the sky there is where the view is: at the end of the bridge the storm comes in.
    pub(super) fn vault_sky(&self) -> f32 {
        if !self.vault.on || self.vault.scene.is_some() || self.camera.is_command() {
            return 0.0;
        }
        let z = self.player.position.y;
        if self.player.position.x < -30.0 { crate::game::track::smooth(-72.0, -86.0, z).max(0.0) } else { 0.0 }
    }

    pub(super) fn render_vault(&self, r: &mut Renderer) {
        if !self.vault.on {
            return;
        }
        let (v, time) = (&self.vault, self.elapsed);
        self.render_vault_scene(r);
        for (at, room, color) in GLOWS {
            if !v.shows(room) {
                continue;
            }
            let mut power = 2.9 + 0.5 * (time * 1.3 + at.x + at.z).sin();
            let mut color = color;
            if v.stage == Stage::Escape && room != LANDING {
                color = [1.0, 0.26, 0.12];
                power *= 0.6 + 1.1 * (time * 5.0 + at.z * 0.1).sin().max(0.0);
            }
            let reach = match room {
                0 | 11 if at.y > 7.0 => 24.0,
                2 | 4 => 15.0,
                8 | 9 | 13 => 18.0,
                12 => 22.0,
                _ => 10.5,
            };
            r.push_point_light(at, reach, color, power);
        }
        // Gates: two leaves that go into the wall
        for ((way, slid), door) in vault::gates().zip(v.slid).zip(&self.world.barriers.list) {
            let at = Mat4::from_rotation_translation(Quat::from_rotation_y(door.yaw), way.point());
            let k = slid * slid * (3.0 - 2.0 * slid);
            let mid = way.point() + Vec3::Y * way.top * 0.5;
            for side in 0..2 {
                let turn = Mat4::from_rotation_y(side as f32 * std::f32::consts::PI);
                let m = at * turn * Mat4::from_translation(Vec3::X * k * (way.half - 0.12));
                r.submit(MeshId::VaultLeaf, InstanceRaw::new(m, [1.0; 4]), mid, 4.0);
            }
        }
        if v.shows(LIFT) {
            self.render_shaft(r);
        }
        for (k, (p, out)) in PLUGS.into_iter().enumerate() {
            let n = Vec3::new(out.x, 0.0, out.y);
            if v.growth[k] > 0.0 {
                let hurt = 1.0 - v.growth[k] / GROWTH;
                let beat = 1.0 + (0.03 + 0.05 * hurt) * (time * (2.0 + 5.0 * hurt) + k as f32).sin();
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(beat), Quat::from_rotation_y(out.x.atan2(out.y)), p + n * 0.05);
                r.submit(MeshId::VaultPlug, InstanceRaw::new(m, [1.0, 1.0 - 0.4 * hurt, 1.0 - 0.5 * hurt, 1.0]), p, 2.2);
                if v.stage == Stage::Steam {
                    r.push_point_light(p + n * 1.8, 7.5, [1.0, 0.45, 0.12], 2.2);
                }
            }
            // Lamp of each valve over the gate
            let at = Vec3::new(39.0 + k as f32, 4.95, -5.22);
            let c = if v.growth[k] > 0.0 { [1.0, 0.10, 0.04, 2.6] } else { [0.15, 1.0, 0.40, 2.8] };
            r.submit(MeshId::Box, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.42, 0.24, 0.12), Quat::IDENTITY, at), c), at, 0.4);
        }
        if v.stage <= Stage::Gallery {
            let m = Mat4::from_translation(Vec3::new(40.0, 0.0, BREAK));
            r.submit(MeshId::VaultSlab, InstanceRaw::new(m, [1.0; 4]), Vec3::new(40.0, 0.0, BREAK - 7.0), 11.0);
        }
        if let Some(at) = v.wreck {
            let p = Vec3::new(at.x, 0.0, at.y);
            let rot = Quat::from_rotation_y(2.3) * Quat::from_rotation_x(-1.25);
            crate::game::exosuit::draw(r, &crate::game::exosuit::SuitPose { ground: p + Vec3::Y * 0.55, rot, crouch: 0.4, hang: true, pilot: false, barrel: 0.0 });
            r.push_point_light(p + Vec3::Y * 1.4, 6.0, [1.0, 0.55, 0.22], 0.6 + 0.5 * ((time * 11.0).sin() * (time * 3.7).sin()).max(0.0));
        }
        if v.stage == Stage::Grotto {
            // The gun on the case
            let at = Vec3::new(CACHE.x, 0.62, CACHE.y);
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(1.35) * Quat::from_rotation_z(1.45), at);
            r.submit(WeaponKind::SmartGun.mesh(), InstanceRaw::new(m, [1.0; 4]), at, 1.0);
        }
        if v.scene.is_none() && (Stage::Queen..=Stage::Escape).contains(&v.stage) {
            self.render_waiting_ship(r);
        }
    }

    /// Lamps of the shaft, that go up past the cage while it goes down.
    fn render_shaft(&self, r: &mut Renderer) {
        let v = &self.vault;
        let c = ROOMS[LIFT].middle();
        let moving = v.stage == Stage::Ride;
        let ease = if moving { crate::game::track::smooth(0.0, 1.2, v.t) * (1.0 - crate::game::track::smooth(RIDE - 1.4, RIDE - 0.2, v.t)) } else { 0.0 };
        let run = if moving { v.t * 5.0 * ease.max(0.1) } else { 0.0 };
        for s in [-1.0f32, 1.0] {
            for k in 0..3 {
                let y = (k as f32 * 2.4 + run).rem_euclid(7.2) - 0.6;
                let at = Vec3::new(c.x + 2.0 * s, y, c.y + s * 5.55);
                let m = Mat4::from_scale_rotation_translation(Vec3::new(2.6, 0.12, 0.16), Quat::IDENTITY, at);
                r.submit(MeshId::Box, InstanceRaw::new(m, [1.0, 0.46, 0.14, 2.6]), at, 1.4);
                if moving {
                    r.push_point_light(at - Vec3::Z * s * 0.7, 6.0, [1.0, 0.50, 0.20], 1.3);
                }
            }
        }
        r.push_point_light(Vec3::new(c.x, 5.0, c.y), 11.0, [1.0, 0.16, 0.08], 2.4);
        let at = Vec3::new(c.x, 5.7, c.y);
        r.submit(MeshId::Box, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(1.6, 0.12, 0.3), Quat::IDENTITY, at), [1.0, 0.12, 0.05, 2.8]), at, 1.0);
    }

    pub(super) fn render_vault_hud(&self, r: &mut Renderer) {
        let v = &self.vault;
        if !v.on {
            return;
        }
        if v.line_left > 0.0 {
            // Under the goal, away from the arms of the suit and from its dash
            let (a, wide) = (v.line_left.min(1.0), v.line.len() as f32 * 0.0060 + 0.02);
            r.submit_hud_rect(0.5 - wide * 0.5, 0.214, wide, 0.030, [0.02, 0.04, 0.04, 0.62 * a]);
            draw_text_centered(r, v.line, 0.5, 0.221, 0.0060, 0.0160, [0.62, 0.95, 0.72, a]);
        }
        // The eyes open after the fall
        if v.stage == Stage::Grotto && v.t < 2.6 {
            r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, 1.0 - v.t / 2.6]);
        }
        if v.stage == Stage::Lost {
            let a = v.t.min(1.0);
            draw_text_centered(r, "THE VAULT BURNED", 0.5, 0.22, 0.018, 0.045, [1.0, 0.32, 0.20, a]);
            draw_text_centered(r, "THE DROPSHIP LEFT WITHOUT YOU", 0.5, 0.275, 0.0085, 0.021, [0.82, 0.86, 0.88, a]);
            return;
        }
        if let (Stage::Queen, Some((share, _))) = (v.stage, self.zombies.health_of(ZombieKind::Queen)) {
            draw_text_centered(r, "HIVE QUEEN", 0.5, 0.088, 0.0095, 0.0230, [1.0, 0.42, 0.26, 0.96]);
            r.submit_hud_rect(0.298, 0.121, 0.404, 0.018, [0.05, 0.03, 0.03, 0.80]);
            r.submit_hud_rect(0.300, 0.124, 0.400 * share, 0.012, [0.90, 0.20, 0.12, 0.95]);
        }
        let me = self.player.position;
        let Some((at, what)) = v.goal(me) else { return };
        let y = 0.092;
        draw_text_centered(r, what, 0.5, y, 0.0078, 0.0190, [0.95, 0.82, 0.48, 0.96]);
        if v.stage == Stage::Steam {
            for k in 0..3 {
                let free = v.growth[k] <= 0.0;
                let color = if free { [0.40, 1.0, 0.55, 0.92] } else { [1.0, 0.42, 0.26, 0.92] };
                let x = 0.5 + (k as f32 - 1.0) * 0.115;
                draw_text_centered(r, PLUG_NAMES[k], x, y + 0.030, 0.0058, 0.0150, color);
                r.submit_hud_rect(x - 0.045, y + 0.050, 0.090, 0.005, [0.05, 0.05, 0.05, 0.7]);
                r.submit_hud_rect(x - 0.045, y + 0.050, 0.090 * if free { 1.0 } else { v.growth[k] / GROWTH }, 0.005, color);
            }
        }
        if v.stage == Stage::Escape {
            let mut text = StackText::<16>::new();
            let left = v.count.max(0.0);
            let _ = write!(text, "{:.0}:{:02.0}", (left / 60.0).floor(), (left % 60.0).floor());
            let hot = left < 25.0 && (left * 2.0).fract() < 0.5;
            draw_text_centered(r, text.as_str(), 0.5, y + 0.030, 0.0130, 0.0320, if hot { [1.0, 0.95, 0.90, 1.0] } else { [1.0, 0.26, 0.16, 1.0] });
        }
        if !self.player.alive {
            return;
        }
        if let Some(p) = self.camera.world_to_screen01(at).filter(|p| p.cmpge(Vec2::splat(0.03)).all() && p.cmple(Vec2::splat(0.97)).all()) {
            let d = me.distance(Vec2::new(at.x, at.z));
            if d > REACH + 0.6 {
                let mut text = StackText::<16>::new();
                let _ = write!(text, "{:.0} M", d);
                let aspect = (self.screen_w / self.screen_h).max(0.5);
                for s in [-1.0f32, 1.0] {
                    r.submit_hud_rect(p.x + s * 0.0085 - 0.0008, p.y - 0.010, 0.0016, 0.020, [0.95, 0.78, 0.35, 0.8]);
                    r.submit_hud_rect(p.x - 0.0085, p.y + s * 0.010 - 0.0008 * aspect, 0.017, 0.0016 * aspect, [0.95, 0.78, 0.35, 0.8]);
                }
                draw_text(r, text.as_str(), p.x + 0.012, p.y - 0.008, 0.0055, 0.015, [0.95, 0.82, 0.48, 0.85]);
            }
        }
        if let Some((_, hint)) = v.job().filter(|_| v.near) {
            draw_text_centered(r, hint, 0.5, 0.640, 0.0075, 0.019, [0.95, 0.95, 0.88, 0.98]);
            r.submit_hud_rect(0.42, 0.672, 0.16, 0.012, [0.04, 0.05, 0.05, 0.8]);
            r.submit_hud_rect(0.42, 0.672, 0.16 * v.work.min(1.0), 0.012, [0.95, 0.68, 0.22, 0.95]);
        }
    }

    /// Console: goes to a stage of the mission, moves within a scene, or says where it is.
    pub fn vault_command(&mut self, parts: &[&str]) {
        if !self.vault.on {
            println!("[console] not on THE VAULT");
            return;
        }
        match (parts.first().copied(), parts.get(1).and_then(|v| v.parse::<f32>().ok())) {
            (Some("stage"), Some(n)) if n >= 0.0 && (n as usize) < Stage::Lost as usize => {
                self.vault.scene = None;
                self.camera.cinematic = None;
                while (self.vault.stage as usize) < n as usize {
                    // Scenes belong to the stage that was asked for.
                    self.vault.scene = None;
                    self.camera.cinematic = None;
                    self.advance_vault();
                    if self.vault.stage == Stage::Queen && n as usize > Stage::Queen as usize {
                        self.zombies.clear_strays();
                    }
                }
                let at = match STAGES[n as usize] {
                    Stage::Ride => ROOMS[LIFT].middle(),
                    Stage::Steam => ROOMS[STEAM].middle() - Vec2::X * 9.0,
                    Stage::Gallery => Vec2::new(40.0, -2.0),
                    Stage::Armed => CACHE + Vec2::X * 1.4,
                    Stage::Queen => Vec2::new(-59.0, 1.0),
                    Stage::Escape => STATUE - Vec2::Y * 9.0,
                    _ => return,
                };
                self.face_north(at);
            }
            (Some("scene"), Some(t)) => {
                if let Some((_, now)) = &mut self.vault.scene {
                    *now = t;
                }
            }
            (Some("count"), Some(n)) => self.vault.count = n,
            (Some("hull"), Some(n)) => self.player.hull = n,
            _ => {
                let v = &self.vault;
                let room = vault::room_at(self.player.position).map_or("NOWHERE", |k| ROOMS[k].name);
                println!("[console] vault {:?} t={:.1} scene={:?} suit={} hull={:.0} rounds={} fuel={:.0} hunting={} growths={} room={room} hp={:.0} queen={:?}", v.stage, v.t, v.scene, self.suit.on, self.player.hull, self.suit.rounds, self.suit.fuel, self.zombies.strays(), v.blocked(), self.player.hp, self.zombies.health_of(ZombieKind::Queen).map(|q| (q.0 * 100.0).round()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::world::vault::GROTTO;

    const DT: f32 = 0.05;

    fn game() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Vault);
        game
    }

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.step(DT, 1280.0, 720.0);
        }
    }

    fn skip(game: &mut Game) {
        game.skip_cinematic();
        run(game, 0.2);
    }

    /// Goes on foot to `to`. Returns the seconds it takes.
    fn walk(game: &mut Game, to: Vec2, most: f32) -> f32 {
        let mut t = 0.0;
        while game.player.position.distance(to) > 1.5 && t < most && !game.cinematic_active() {
            game.crossing = Some(to);
            game.player.hp = game.player.max_hp;
            game.step(DT, 1280.0, 720.0);
            t += DT;
        }
        game.crossing = None;
        assert!(game.cinematic_active() || game.player.position.distance(to) <= 1.5, "stuck at {} on the way to {to}", game.player.position);
        t
    }

    fn work(game: &mut Game) {
        game.input.handle_key(KeyCode::KeyE, true);
        run(game, WORK + 0.3);
        game.input.handle_key(KeyCode::KeyE, false);
    }

    #[test]
    fn the_whole_mission_can_be_done() {
        let mut game = game();
        assert!(game.cinematic_active() && game.suit.on, "it starts with the drop");
        skip(&mut game);
        assert!(!game.cinematic_active() && game.suited() && game.camera.is_fps());
        game.god_mode = true;
        println!("lift: {:.0} s", walk(&mut game, LEVER - Vec2::Y * 1.2, 60.0));
        work(&mut game);
        assert_eq!(game.vault.stage, Stage::Ride);
        run(&mut game, RIDE + 0.5);
        assert_eq!(game.vault.stage, Stage::Steam);
        for (k, (p, out)) in PLUGS.into_iter().enumerate() {
            println!("{}: {:.0} s", PLUG_NAMES[k], walk(&mut game, Vec2::new(p.x, p.z) + out * 5.5, 60.0));
            let to = p - game.camera.eye_position();
            (game.camera.fps_yaw, game.camera.fps_pitch) = (to.x.atan2(to.z), to.normalize().y.asin());
            // Whatever stands in between takes some of it.
            let mut t = 0.0;
            while game.vault.growth[k] > 0.0 && t < 20.0 {
                game.input.left_down = true;
                game.step(DT, 1280.0, 720.0);
                t += DT;
            }
            game.input.left_down = false;
            assert!(game.vault.growth[k] <= 0.0, "{} is still there", PLUG_NAMES[k]);
        }
        run(&mut game, 0.2);
        assert_eq!(game.vault.stage, Stage::Gallery);
        println!("span: {:.0} s", walk(&mut game, Vec2::new(40.0, BREAK - 5.0), 60.0));
        assert!(game.vault.stage == Stage::Fall && game.cinematic_active());
        run(&mut game, FALL + 0.3);
        assert!(game.vault.stage == Stage::Grotto && !game.suit.on && game.player.hull == 0.0);
        assert!(ROOMS[GROTTO].holds(game.player.position));
        assert_eq!(game.player.inventory.active, WeaponKind::Pistol);
        println!("cache: {:.0} s", walk(&mut game, CACHE + Vec2::X * 1.3, 60.0));
        work(&mut game);
        assert!(game.vault.stage == Stage::Armed && game.player.inventory.active == WeaponKind::SmartGun);
        walk(&mut game, Vec2::new(-59.0, -1.5), 60.0);
        assert!(game.vault.stage == Stage::Queen && game.zombies.any_alive(ZombieKind::Queen));
        game.zombies.clear_strays();
        run(&mut game, 0.2);
        assert_eq!(game.vault.stage, Stage::Escape);
        let t = walk(&mut game, RAMP, COUNTDOWN);
        println!("dropship: {t:.0} s of {COUNTDOWN}");
        assert!(game.vault.stage == Stage::Leave && t < COUNTDOWN * 0.7, "there is no time to spare");
        let gold = game.player.gold;
        assert!(gold >= REWARD);
        skip(&mut game);
        assert_eq!(game.vault.stage, Stage::Won);
    }

    #[test]
    fn the_suit_takes_the_blows_and_its_pilot_goes_on_without_it() {
        let mut game = game();
        skip(&mut game);
        let hp = game.player.hp;
        game.player.take_damage(200.0);
        assert!(game.player.hp == hp && game.player.hull < 800.0);
        // It welds itself while there is gas.
        let hull = game.player.hull;
        game.input.handle_key(KeyCode::KeyR, true);
        run(&mut game, 1.0);
        game.input.handle_key(KeyCode::KeyR, false);
        assert!(game.player.hull > hull + 20.0);
        game.player.take_damage(1.0e5);
        assert!(game.player.alive);
        run(&mut game, 0.1);
        assert!(!game.suit.on && game.vault.wreck.is_some() && game.player.inventory.active == WeaponKind::AssaultRifle);
    }

    #[test]
    fn the_suit_keeps_the_keys_of_the_soldier_away() {
        let mut game = game();
        skip(&mut game);
        for code in [KeyCode::KeyI, KeyCode::KeyV, KeyCode::KeyC, KeyCode::Space] {
            game.input.handle_key(code, true);
            run(&mut game, 0.1);
            game.input.handle_key(code, false);
        }
        assert!(!game.shop.open && !game.bag.open && game.camera.is_fps() && !game.shoulder.on && game.suited());
        let rounds = game.suit.rounds;
        game.input.left_down = true;
        run(&mut game, 1.0);
        game.input.left_down = false;
        assert!(game.suit.rounds < rounds - 5, "the cannon fires");
        // The menu still opens, and what is held is still held when it closes.
        game.input.handle_key(KeyCode::Escape, true);
        run(&mut game, DT);
        assert!(game.menu.open);
        game.input.handle_key(KeyCode::Escape, false);
        game.input.handle_key(KeyCode::Escape, true);
        run(&mut game, DT);
        assert!(!game.menu.open && game.suited());
    }

    fn tap(game: &mut Game, code: KeyCode) {
        game.input.handle_key(code, true);
        run(game, DT);
        game.input.handle_key(code, false);
        run(game, DT);
    }

    #[test]
    fn the_pilot_gets_out_and_in_and_the_suit_stays_as_it_was() {
        let mut game = game();
        skip(&mut game);
        game.player.hull = 500.0;
        let (at, hp) = (game.player.position, game.player.hp);
        tap(&mut game, KeyCode::KeyX);
        assert!(!game.suit.on && game.player.hull == 0.0 && game.player.tall == 0.0 && game.player.position.distance(at) > 0.9);
        assert_eq!(game.player.stance, crate::game::player::Stance::Standing, "the key is only for the suit");
        // On foot the player is hurt again, and away from the suit X is not for it.
        game.player.take_damage(10.0);
        assert!(game.player.hp < hp);
        game.player.position = at + Vec2::new(0.0, 7.0);
        tap(&mut game, KeyCode::KeyX);
        assert!(!game.suit.on);
        game.player.position = at + Vec2::new(0.0, 1.5);
        tap(&mut game, KeyCode::KeyX);
        assert!(game.suit.on && game.player.hull > 300.0 && game.player.hull <= 500.0 && game.suit.parked.is_none());
    }

    #[test]
    fn four_marines_come_along_and_the_shop_opens_in_the_suit() {
        let mut game = game();
        skip(&mut game);
        assert!(game.allies.count() == 4 && game.player.gold >= FUNDS);
        tap(&mut game, KeyCode::KeyB);
        assert!(game.shop.open && game.suit.on);
        tap(&mut game, KeyCode::KeyB);
        assert!(!game.shop.open && game.suited());
        // Nobody is left on the other side of the gate, nor of the fall.
        game.vault_command(&["stage", "1"]);
        assert!(game.allies.allies.iter().all(|a| ROOMS[LIFT].holds(a.pos)));
        game.vault_command(&["stage", "5"]);
        assert!(game.allies.count() == 4 && game.allies.allies.iter().all(|a| ROOMS[GROTTO].holds(a.pos)));
        // They walk with the player to the weapon.
        walk(&mut game, CACHE + Vec2::X * 1.3, 60.0);
        run(&mut game, 4.0);
        let close = game.allies.allies.iter().filter(|a| a.pos.distance(CACHE) < 16.0).count();
        assert!(close >= 3, "{close} followed");
        // A new life starts with four again.
        game.restart();
        assert_eq!(game.allies.count(), 4);
    }

    #[test]
    fn whoever_dies_goes_back_to_the_last_safe_place() {
        let mut game = game();
        game.vault_command(&["stage", "7"]);
        game.player.take_damage(1.0e6);
        game.restart();
        assert!(game.vault.stage == Stage::Armed && !game.suit.on && game.player.alive);
        assert_eq!(game.player.inventory.active, WeaponKind::SmartGun);
        assert!(!game.zombies.any_alive(ZombieKind::Queen));
        // The menu starts everything again.
        game.restart_mission();
        assert!(game.vault.stage == Stage::Tunnels && game.suit.on && game.cinematic_active());
        game.switch_map(MapId::EarthOutpost);
        assert!(!game.vault.on && !game.suit.on && game.player.hull == 0.0);
    }

    #[test]
    fn the_queen_can_be_killed_with_what_there_is() {
        let mut game = game();
        game.vault_command(&["stage", "7"]);
        let (mut t, mut hurt, mut shown) = (0.0, 0.0f32, 0.0);
        while let (Some((share, at)), true) = (game.zombies.health_of(ZombieKind::Queen), t < 150.0) {
            // First whoever is on top of the player: they stand in the way of the bullets. Of her, the body and not the legs.
            let close = game.zombies.find_nearest_alive(game.player.position, 4.0).map(|i| game.zombies.position(i)).filter(|p| *p != at);
            let to = close.map_or(Vec3::new(at.x, 2.6, at.y), |p| Vec3::new(p.x, 0.8, p.y)) - game.camera.eye_position();
            (game.camera.fps_yaw, game.camera.fps_pitch) = (to.x.atan2(to.z), to.normalize().y.asin());
            game.input.left_down = true;
            hurt += game.player.max_hp - game.player.hp;
            game.player.hp = game.player.max_hp;
            game.step(DT, 1280.0, 720.0);
            t += DT;
            if t > shown {
                shown += 5.0;
                println!("queen {:.0} at {at}, {:.0} m, bites {hurt:.0}, {t:.0} s", share * 100.0, at.distance(game.player.position));
            }
        }
        assert!((15.0..90.0).contains(&t), "it took {t} s");
    }

    #[test]
    fn whoever_stays_burns_with_the_vault() {
        let mut game = game();
        game.vault_command(&["stage", "8"]);
        game.vault.count = 0.2;
        run(&mut game, 0.5);
        assert!(game.vault.stage == Stage::Lost && !game.player.alive);
    }

    #[test]
    fn creatures_come_and_reach_the_player() {
        let mut game = game();
        skip(&mut game);
        // With the squad they die on the way.
        run(&mut game, 25.0);
        println!("killed by the squad in 25 s: {}", game.zombies.kills);
        assert!(game.zombies.kills >= 5, "only {}", game.zombies.kills);
        game.allies.reset();
        let hull = game.player.hull;
        run(&mut game, 25.0);
        assert!(game.zombies.strays() > 2, "nobody came");
        assert!(game.player.hull < hull, "nobody bit");
    }
}
