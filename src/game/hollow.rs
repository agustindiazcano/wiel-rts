//! HOLLOW STATION: the mission. The squad is locked in the station with the power off. Turn the
//! generator on, lift the quarantine, take what the company dug up and reach the lift before the
//! station burns itself. What lives in the walls comes closer with every step.

use std::fmt::Write;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use wiel_engine::font::StackText;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use crate::game::allies::Role;
use crate::game::barriers::OpeningState;
use crate::game::ids::{MapId, MeshId};
use crate::game::items::{Item, ItemKind, Pack};
use crate::game::sound::bank::Sfx;
use crate::game::ui;
use crate::game::weapons::WeaponKind;
use crate::game::world::hollow::{self, Gate, CORE, GLOWS, LIFT, POWER_SWITCH, QUARANTINE_SWITCH, ROOMS, SLEEPERS, START, START_YAW, SURVIVORS, VENTS, WATCH, WAYS};
use crate::game::zombie::{Sign, ZombieKind};
use crate::game::Game;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// No power: only the red lamps.
    Dark,
    Powered,
    /// The quarantine is lifted: the way to the dig is open.
    Open,
    /// The core is out of its place and the station counts down.
    Escape,
    Won,
    Lost,
}

/// Seconds to reach the lift.
const COUNTDOWN: f32 = 110.0;
fn lamp_output(lamp: hollow::Lamp, index: usize, stage: Stage, stage_time: f32, time: f32) -> ([f32; 3], f32, f32) {
    use hollow::LampKind::{Emergency, Industrial};

    let phase = index as f32 * 0.73;
    let alarm = stage >= Stage::Escape;
    match lamp.kind {
        Emergency => {
            let breath = 0.22 + 0.12 * (time * 1.15 + phase).sin().max(0.0);
            let dip = if ((time * 3.7 + phase * 2.1).sin() + (time * 11.3 + phase).sin()) > 1.84 { 0.25 } else { 1.0 };
            let pulse = if alarm { 0.34 + 0.42 * (time * 4.1 + phase).sin().max(0.0).powi(2) } else if stage == Stage::Dark { breath * dip } else if stage == Stage::Open { 0.12 } else { 0.07 };
            ([1.0, 0.085, 0.025], pulse, 2.65)
        }
        Industrial => {
            let glow = if stage == Stage::Dark { if lamp.room == WATCH { 0.10 } else { 0.0 } }
                else if alarm { if index % 3 == 0 { 0.22 } else { 0.0 } }
                else if stage == Stage::Open { 0.56 } else { 0.68 * (6.0 * (stage_time - 0.065 * (index % 8) as f32)).clamp(0.0, 1.0) };
            let erratic = lamp.failed || index % 4 == 1;
            let fault = if erratic {
                let spark = (time * 19.1 + phase).sin() + (time * 6.7 + phase).sin();
                if lamp.failed {
                    if spark > 1.54 { 0.28 } else { 0.005 }
                } else if spark > 1.72 {
                    0.15
                } else {
                    1.0
                }
            } else {
                1.0
            };
            let color = if stage == Stage::Open { [0.52, 0.78, 0.96] } else { [0.64, 0.80, 0.96] };
            (color, glow * fault, if lamp.room == hollow::WEST_HALL { 4.2 } else { 4.6 })
        }
    }
}
fn draw_steam(r: &mut Renderer, eye: Vec3, time: f32, stage: Stage, lit: &[bool; ROOMS.len()]) {
    use wiel_engine::types::Sprite;

    if lit[hollow::WEST_HALL] {
        for (i, (vent, flow)) in hollow::SERVICE_OUTLETS.into_iter().enumerate() {
            if eye.distance_squared(vent) > 23.0 * 23.0 {
                continue;
            }
            let cycle = (time * (0.44 + 0.14 * i as f32) + i as f32 * 0.61).fract();
            let pulse = (cycle * 0.9 + 0.1).sin().powi(2);
            let pressure = match stage {
                Stage::Dark => 0.42,
                Stage::Powered => if i == 0 { 1.0 } else { 0.56 },
                Stage::Open => 0.83,
                _ => 1.16,
            };
            for k in 0..6 {
                let age = (time * (0.79 + 0.16 * i as f32) + k as f32 / 6.0).fract();
                let curl = Vec3::new(0.0, (age * 5.0 + i as f32).sin() * 0.11, (age * 5.5 + k as f32).sin() * 0.21) * age;
                let at = vent + flow * (0.09 + age * 1.57) + curl + Vec3::Y * age * age * 0.41;
                let opacity = (1.0 - age).powi(2) * pressure * (0.42 + 0.58 * pulse);
                r.submit_sprite(Sprite {
                    pos: at.to_array(), size: 0.10 + age * 0.50,
                    color: [196, 209, 212, (opacity * 120.0) as u8],
                    turn: k as f32 * 1.68 + i as f32,
                    heat: 0.0, erosion: 0.12 + 0.39 * age,
                });
            }
        }
    }
}

/// Seconds of work at a panel, and how close to stand.
const WORK: f32 = 2.4;
const REACH: f32 = 2.1;
const TITLE: f32 = 9.0;
const RADIO: f32 = 7.5;
/// Gold for getting out, and for each marine that gets out too.
const REWARD: u32 = 2000;
const EACH: u32 = 250;
/// A creature does not come out of a hole closer than this to the player.
const BERTH: f32 = 7.0;

/// Most creatures hunting at once, and seconds between two of them, in each stage.
const PRESSURE: [(usize, f32); 4] = [(0, 0.0), (3, 11.0), (5, 7.0), (13, 1.9)];

pub struct Hollow {
    /// On this map.
    pub on: bool,
    pub stage: Stage,
    /// Seconds in this stage, and since the start.
    t: f32,
    total: f32,
    /// Work done at the panel in reach, from 0 to 1.
    work: f32,
    /// Something to work at is in reach: E belongs to it.
    pub near: bool,
    /// A marine is working at the panel, and the rooms beyond the quarantine have somebody in them.
    pub helped: bool,
    woken: bool,
    /// Seconds left to get out.
    pub count: f32,
    /// Creatures that are still to come out at once.
    rush: usize,
    rest: f32,
    /// Message of the command, and how long it stays.
    line: &'static str,
    line_left: f32,
    /// Holes with a way to the player, and the doors that were open when they were found.
    holes: Vec<Vec2>,
    known: u32,
    /// Rooms that the player can see into.
    lit: [bool; ROOMS.len()],
    /// Marines that got out.
    out: u32,
}

impl Hollow {
    pub fn new() -> Self {
        Self {
            on: false, stage: Stage::Dark, t: 0.0, total: 0.0, work: 0.0, near: false, helped: false, woken: false, count: COUNTDOWN, rush: 0, rest: 0.0,
            line: "", line_left: 0.0, holes: Vec::with_capacity(VENTS.len()), known: u32::MAX, lit: [false; ROOMS.len()], out: 0,
        }
    }

    fn reset(&mut self) {
        let holes = std::mem::take(&mut self.holes);
        *self = Self { holes, ..Self::new() };
    }

    fn say(&mut self, line: &'static str) {
        (self.line, self.line_left) = (line, RADIO);
    }

    /// Where the player has to go now, and what for.
    fn goal(&self) -> Option<(Vec3, &'static str)> {
        let at = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        match self.stage {
            Stage::Dark => Some((at(POWER_SWITCH.0, 1.3), "RESTORE THE POWER AT THE GENERATOR")),
            Stage::Powered => Some((at(QUARANTINE_SWITCH.0, 1.3), "LIFT THE QUARANTINE FROM THE CONTROL ROOM")),
            Stage::Open => Some((at(CORE, 1.4), "GO THROUGH THE AIRLOCK AND TAKE THE CORE")),
            Stage::Escape => Some((at(ROOMS[LIFT].middle(), 1.4), "REACH THE LIFT")),
            Stage::Won | Stage::Lost => None,
        }
    }

    /// What E does at the goal.
    fn job(&self) -> Option<(Vec2, &'static str)> {
        match self.stage {
            Stage::Dark => Some((POWER_SWITCH.0, "HOLD E: START THE GENERATOR")),
            Stage::Powered => Some((QUARANTINE_SWITCH.0, "HOLD E: LIFT THE QUARANTINE")),
            Stage::Open => Some((CORE, "HOLD E: TAKE THE CORE")),
            _ => None,
        }
    }
}

impl Hollow {
    /// The panel of this stage of the mission.
    pub fn console(&self) -> Option<Vec3> {
        self.job().filter(|_| self.on).map(|(p, _)| Vec3::new(p.x, 1.2, p.y))
    }

    pub fn progress(&self) -> f32 {
        self.work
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
    pub(super) fn begin_hollow(&mut self) {
        self.hollow.reset();
        self.hollow.on = self.world.map_id == MapId::Hollow;
        if !self.hollow.on {
            return;
        }
        (self.zombies.hold, self.zombies.to_spawn) = (true, 0);
        self.world.alarm = false;
        for (door, way) in self.world.barriers.list.iter_mut().zip(hollow::doors()) {
            let state = if way.gate == Gate::Hand { OpeningState::Closed } else { OpeningState::Locked };
            (door.state, door.hp, door.weld, door.slid) = (state, door.max_hp, 0.0, 0.0);
        }
        self.nav.rebuild(&self.world);
        self.player.position = START;
        self.player.yaw = START_YAW;
        (self.camera.fps_yaw, self.camera.fps_pitch) = (START_YAW, 0.0);
        self.camera.yaw = START_YAW + std::f32::consts::PI;
        self.over_shoulder();
        for (k, role) in [Role::Rifleman, Role::Smg, Role::Medic].into_iter().enumerate() {
            self.allies.post(role, START + Vec2::new(-2.0 + 2.0 * k as f32, 1.8), START_YAW);
        }
        // One of them can weld doors.
        self.allies.allies[1].kit.inventory.pack.add(Item::new(ItemKind::Welder));
        self.wake_nest(0);
        use ItemKind::*;
        let rifle = Mag(WeaponKind::AssaultRifle);
        for (x, z, name, pack) in [
            (-3.2, 44.0, "WATCH ROOM", &[rifle, rifle, Bandage, Medkit][..]),
            (-20.0, 44.0, "BARRACKS", &[rifle, Bandage, Bandage, Adrenaline]),
            (-13.0, 43.4, "BARRACKS", &[Medkit, Bandage, Grenade, Welder]),
            (17.0, 44.2, "ARMORY", &[Weapon(WeaponKind::Shotgun), Mag(WeaponKind::Shotgun), Mag(WeaponKind::Shotgun), Grenade, Grenade]),
            (12.6, 41.0, "ARMORY", &[Weapon(WeaponKind::M249), Mag(WeaponKind::M249), rifle, rifle]),
            (-8.0, 13.6, "GENERATOR", &[rifle, Bandage]),
            (-20.0, 10.0, "CONTROL ROOM", &[rifle, rifle, Medkit]),
            (6.2, 20.0, "LABORATORY", &[Medkit, Adrenaline, rifle]),
            (10.0, 2.0, "CONTAINMENT", &[rifle, rifle, Grenade]),
            (-2.6, -16.5, "AIRLOCK", &[rifle, rifle, Medkit, Grenade]),
        ] {
            self.loot.push(Vec3::new(x, 0.0, z), name, false, supplies(pack));
        }
        self.hollow.say("COMMAND: THE STATION IS DARK AND WE HAVE NO LIFT. START THE GENERATOR");
        self.hollow.line_left = TITLE + RADIO;
    }

    /// The creatures of a group appear asleep in their rooms.
    fn wake_nest(&mut self, group: u8) {
        for (k, &(x, z, _)) in SLEEPERS.iter().enumerate().filter(|(_, s)| s.2 == group) {
            let kind = match k {
                0..=2 => ZombieKind::Shambler,
                _ if group == 2 && k % 2 == 0 => ZombieKind::Warrior,
                _ if k % 3 == 0 => ZombieKind::Runner,
                _ => ZombieKind::Shambler,
            };
            self.zombies.settle_xeno(Vec2::new(x, z), kind, group);
        }
    }

    fn wake_quarantine(&mut self) {
        if !std::mem::replace(&mut self.hollow.woken, true) {
            self.wake_nest(1);
            self.wake_nest(2);
        }
    }

    /// Whether the lock of a door can be hacked, or why not.
    pub(super) fn door_lock(&self, id: usize) -> Result<(), &'static str> {
        if !self.hollow.on {
            return Ok(());
        }
        match hollow::doors().nth(id).map(|w| w.gate) {
            Some(Gate::Escape) => Err("SEALED BY THE COMMAND - IT CANNOT BE HACKED"),
            _ if self.hollow.stage == Stage::Dark => Err("LOCKED - WITHOUT POWER IT CANNOT BE HACKED"),
            _ => Ok(()),
        }
    }

    /// Whoever opens the quarantine meets what was behind it.
    pub(super) fn lock_hacked(&mut self, id: usize) {
        if self.hollow.on && hollow::doors().nth(id).is_some_and(|w| w.gate == Gate::Quarantine) {
            self.wake_quarantine();
        }
    }

    /// Doors of a gate get `state`.
    fn set_gates(&mut self, gate: Gate, state: OpeningState) {
        for (door, _) in self.world.barriers.list.iter_mut().zip(hollow::doors()).filter(|(d, w)| w.gate == gate && d.state != OpeningState::Broken) {
            // Somebody hacked it before.
            if state == OpeningState::Closed && door.state != OpeningState::Locked {
                continue;
            }
            (door.state, door.weld) = (state, 0.0);
            self.sound.play(Sfx::HitMetal, door.pos + Vec3::Y);
        }
    }

    /// Goes to the next stage of the mission.
    fn advance_hollow(&mut self) {
        let next = match self.hollow.stage {
            Stage::Dark => {
                self.set_gates(Gate::Power, OpeningState::Closed);
                for (k, at) in SURVIVORS.into_iter().enumerate() {
                    self.allies.post(if k == 0 { Role::Gunner } else { Role::Rifleman }, at, std::f32::consts::PI);
                    self.allies.allies.last_mut().expect("just posted").order_pos = None;
                }
                self.hollow.rush = 6;
                self.hollow.rest = 3.5;
                self.hollow.say("COMMAND: POWER IS UP. TWO OF OURS ARE ALIVE IN THE ARMORY - AND SOMETHING HEARD YOU");
                Stage::Powered
            }
            Stage::Powered => {
                self.set_gates(Gate::Quarantine, OpeningState::Closed);
                self.wake_quarantine();
                self.hollow.rush = 4;
                self.hollow.rest = 2.5;
                self.hollow.say("COMMAND: QUARANTINE LIFTED. THE CORE IS BELOW THE AIRLOCK. IT MUST NOT STAY THERE");
                Stage::Open
            }
            Stage::Open => {
                for gate in [Gate::Hand, Gate::Power, Gate::Quarantine, Gate::Escape] {
                    self.set_gates(gate, OpeningState::Open);
                }
                self.world.alarm = true;
                self.hollow.count = COUNTDOWN;
                self.hollow.rush = 8;
                self.hollow.rest = 1.5;
                self.camera.add_shake(0.5, 0.8);
                self.hollow.say("COMMAND: THE STATION WILL BURN ITSELF. TAKE THE SURVEY TUNNEL AND RUN FOR THE LIFT");
                Stage::Escape
            }
            Stage::Escape => {
                self.world.alarm = false;
                let lift = &ROOMS[LIFT];
                self.hollow.out = self.allies.allies.iter().filter(|a| a.is_up() && lift.holds(a.pos)).count() as u32;
                self.player.gold += REWARD + EACH * self.hollow.out;
                self.set_gates(Gate::Escape, OpeningState::Locked);
                self.sound.click();
                Stage::Won
            }
            end => end,
        };
        (self.hollow.stage, self.hollow.t, self.hollow.work, self.hollow.near) = (next, 0.0, 0.0, false);
        self.sound.play(Sfx::Ignition, self.player.world_pos());
        self.nav.rebuild(&self.world);
    }

    pub(super) fn update_hollow(&mut self, dt: f32) {
        self.world.barriers.slide(dt);
        if !self.hollow.on {
            return;
        }
        let me = self.player.position;
        let h = &mut self.hollow;
        h.t += dt;
        h.total += dt;
        h.line_left = (h.line_left - dt).max(0.0);
        // The panel in reach
        let free = self.player.alive && !self.camera.is_command() && !self.menu.open && !self.shop.open && !self.bag.open;
        let job = h.job().filter(|j| free && j.0.distance(me) < REACH);
        h.near = job.is_some();
        let busy = h.near && self.input.is_key_down(KeyCode::KeyE);
        let helped = std::mem::take(&mut h.helped);
        h.work = if helped && !busy { h.work + dt / WORK * 0.7 } else if busy { h.work + dt / WORK } else { (h.work - dt / WORK).max(0.0) };
        if h.work >= 1.0 {
            self.advance_hollow();
        }
        if self.hollow.stage == Stage::Escape {
            self.hollow.count -= dt;
            if self.player.alive && ROOMS[LIFT].holds(me) && me.x > ROOMS[LIFT].min.x + 1.2 {
                self.advance_hollow();
            } else if self.hollow.count <= 0.0 {
                self.burn_station();
            }
        }
        self.send_creatures(dt);
        self.look_around_station();
        // What moves inside the walls can be heard.
        for k in 0..self.zombies.signs.len() {
            if let Sign::Duct(at) = self.zombies.signs[k] {
                self.sound.play(Sfx::HitMetal, at);
                self.sound.play(Sfx::XenoIdle, at);
            }
        }
    }

    /// The countdown ended with the player inside.
    fn burn_station(&mut self) {
        let at = self.player.world_pos();
        for k in 0..5 {
            self.ordnance.explosion(at + Vec3::new((k as f32 * 2.4).cos() * 2.5, 0.6, (k as f32 * 2.4).sin() * 2.5), 1.0);
        }
        self.sound.play(Sfx::Boom, at);
        self.camera.add_shake(1.0, 1.2);
        self.player.take_damage(1.0e6);
        self.world.alarm = false;
        (self.hollow.stage, self.hollow.t, self.hollow.count) = (Stage::Lost, 0.0, 0.0);
    }

    /// Creatures come out of the holes that have a way to the player.
    fn send_creatures(&mut self, dt: f32) {
        let Some(&(most, every)) = PRESSURE.get(self.hollow.stage as usize) else { return };
        if most == 0 || !self.player.alive {
            return;
        }
        self.hollow.rest -= dt;
        if self.hollow.rest > 0.0 {
            return;
        }
        let rush = self.hollow.rush > 0;
        if !rush && self.zombies.strays() >= most {
            self.hollow.rest = 1.0;
            return;
        }
        self.hollow.rest = if rush { 0.45 } else { every };
        let open = self.world.barriers.list.iter().enumerate().fold(0u32, |bits, (k, d)| bits | (d.passable() as u32) << k);
        if self.hollow.known != open {
            self.hollow.known = open;
            self.hollow.holes.clear();
            self.hollow.holes.extend(VENTS.iter().map(|v| Vec2::new(v.0, v.1)));
            self.nav.keep_reachable(&mut self.hollow.holes, self.player.position);
        }
        let (me, eye) = (self.player.position, self.player.eye_world_pos());
        let mut rng = crate::game::dice::dice();
        let mut best: Option<(f32, Vec2)> = None;
        for &at in &self.hollow.holes {
            let d = at.distance(me);
            // In sight only when there is nowhere else, and from farther away
            let d = if self.world.in_sight(eye, Vec3::new(at.x, 0.9, at.y)) { if d < BERTH * 1.4 { 0.0 } else { d + 60.0 } } else { d };
            if d < BERTH || best.is_some_and(|b| b.0 < d) {
                continue;
            }
            // Not always the closest one
            if rng.gen_bool(0.35) {
                continue;
            }
            best = Some((d, at));
        }
        let Some((_, at)) = best else { return };
        let roll: f32 = rng.gen();
        let kind = match self.hollow.stage {
            Stage::Escape if roll < 0.16 => ZombieKind::Warrior,
            Stage::Escape | Stage::Open if roll < 0.55 => ZombieKind::Runner,
            _ if roll < 0.25 => ZombieKind::Runner,
            _ => ZombieKind::Shambler,
        };
        self.zombies.hatch_xeno(at, me, kind);
        // It comes out on the scent of the squad, not knowing where each one is.
        let scent = me + Vec2::new(rng.gen_range(-5.0..5.0), rng.gen_range(-5.0..5.0));
        let lead = if hollow::room_at(scent) == hollow::room_at(me) { self.world.resolve_circle(scent, 0.5) } else { me };
        if let Some(k) = VENTS.iter().position(|v| at.distance_squared(Vec2::new(v.0, v.1)) < 0.01) {
            self.zombies.emerge(k, lead);
        }
        self.sound.play(Sfx::XenoIdle, Vec3::new(at.x, 0.8, at.y));
        self.hollow.rush = self.hollow.rush.saturating_sub(1);
    }

    /// Lights do not go through walls: only the rooms in sight have theirs.
    fn look_around_station(&mut self) {
        let lit = &mut self.hollow.lit;
        if self.camera.is_command() || self.camera.cinematic.is_some() {
            *lit = [true; ROOMS.len()];
            return;
        }
        *lit = [false; ROOMS.len()];
        let Some(here) = hollow::room_at(self.player.position) else { return };
        lit[here] = true;
        for _ in 0..2 {
            let before = *lit;
            let mut door = 0;
            for w in &WAYS {
                let open = w.gate == Gate::Arch || {
                    door += 1;
                    self.world.barriers.list[door - 1].slid > 0.05
                };
                let out = if w.along_x { Vec2::Y } else { Vec2::X };
                if let (true, Some(a), Some(b)) = (open, hollow::room_at(w.at + out), hollow::room_at(w.at - out)) {
                    if before[a] || before[b] {
                        (lit[a], lit[b]) = (true, true);
                    }
                }
            }
        }
    }

    pub(super) fn render_hollow(&self, r: &mut Renderer) {
        use hollow::{LampKind, WEST_HALL};
        use wiel_engine::lights::SpotLight;
        use wiel_engine::types::Sprite;

        if !self.hollow.on {
            return;
        }
        let (h, time) = (&self.hollow, self.elapsed);
        let eye = r.camera_pos();
        let advanced = r.is_advanced();
        for (k, lamp) in hollow::lamps().enumerate() {
            let (at, room) = (lamp.pos, lamp.room);
            if eye.distance_squared(at) > 48.0 * 48.0 {
                continue;
            }
            let red = lamp.kind == LampKind::Emergency;
            let west = room == WEST_HALL;
            let (color, power, radius) = lamp_output(lamp, k, h.stage, h.t, time);
            let slim = if red { 0.32 } else { 1.05 };
            let runs_x = ROOMS[room].max.x - ROOMS[room].min.x > ROOMS[room].max.y - ROOMS[room].min.y;
            let size = if runs_x || west && red { Vec3::new(slim, 0.065, 0.23) } else { Vec3::new(0.23, 0.065, slim) };
            if !self.world.roof_hidden || west && red {
                let glass = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, at);
                let brightness = (power * if red { 2.3 } else { 0.90 }).clamp(0.0, 1.0);
                let tint = [color[0] * (0.10 + brightness), color[1] * (0.10 + brightness), color[2] * (0.10 + brightness), 1.0 + 2.6 * brightness];
                r.submit(MeshId::Box, InstanceRaw::new(glass, tint), at, 0.65);
                if power > 0.02 && h.lit[room] && eye.distance_squared(at) < 22.0 * 22.0 {
                    let halo = at + if red && west { Vec3::new((at.x + 25.5).signum() * -0.045, -0.035, 0.0) } else { Vec3::NEG_Y * 0.065 };
                    r.submit_sprite(Sprite {
                        pos: halo.to_array(),
                        size: if red { 0.31 } else { 0.42 },
                        color: [(color[0] * 255.0) as u8, (color[1] * 255.0) as u8, (color[2] * 255.0) as u8, (28.0 * brightness) as u8],
                        turn: 0.0, heat: -0.65, erosion: 0.05,
                    });
                }
            }
            if !h.lit[room] || power < 0.02 {
                continue;
            }
            let origin = at - Vec3::Y * 0.15;
            if red && advanced {
                let inward = if west { -(at.x + 25.5).signum() } else { 0.0 };
                r.push_spotlight(SpotLight {
                    pos: origin, dir: Vec3::new(inward * 0.74, -1.0, 0.18),
                    range: radius, inner_cos: 0.81, outer_cos: 0.43, color, intensity: power * 1.4, volumetric: 0.0,
                });
            } else if advanced {
                r.push_spotlight(SpotLight {
                    pos: origin, dir: Vec3::new(if west { (at.x + 25.5) * -0.5 } else { 0.0 }, -1.0, 0.08),
                    range: radius, inner_cos: 0.80, outer_cos: 0.44, color, intensity: power,
                    volumetric: if west && (at.z - 16.0).abs() < 0.1 { 0.63 } else { 0.0 },
                });
                // The small diffuse component represents bounce inside the fixture recess.
                r.push_point_light(origin, 2.55, color, power * 0.17);
            } else {
                r.push_point_light(origin, radius, color, power * if red { 1.0 } else { 0.72 });
            }
        }
        for (at, color) in GLOWS {
            let taken = at.x == CORE.x && at.z == CORE.y && h.stage >= Stage::Escape;
            let room = hollow::room_at(Vec2::new(at.x, at.z));
            if !taken && room.is_some_and(|room| h.lit[room]) {
                r.push_point_light(at, 5.8, color, 0.85 + 0.16 * (time * 1.3 + at.x).sin());
            }
        }
        if !self.camera.is_command() && !self.world.roof_hidden {
            draw_steam(r, eye, time, h.stage, &h.lit);
        }
        if h.stage < Stage::Escape {
            let at = Vec3::new(CORE.x, 1.42 + 0.04 * (time * 1.4).sin(), CORE.y);
            let m = Mat4::from_rotation_translation(Quat::from_rotation_y(time * 0.5), at);
            r.submit(MeshId::HollowCore, InstanceRaw::new(m, [1.0; 4]), at, 0.6);
        }
    }

    pub(super) fn render_hollow_hud(&self, r: &mut Renderer) {
        let h = &self.hollow;
        if !h.on {
            return;
        }
        // The title over a screen that opens from black
        if h.total < TITLE && h.stage == Stage::Dark {
            let k = (1.0 - h.total / 2.5).clamp(0.0, 1.0);
            r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, k]);
            let a = (h.total / 1.2).min((TITLE - h.total) / 1.5).clamp(0.0, 1.0);
            ui::mission_title(r, "HOLLOW STATION", "LV-2 - SUBLEVEL 3 - XENOBIOLOGY", Some("39 HOURS SINCE THE LAST CALL"), ui::CYAN, a);
        }
        if h.line_left > 0.0 && h.total > 2.0 {
            let a = h.line_left.min(1.0);
            ui::notice(r, h.line, if self.camera.is_command() { 0.790 } else { 0.845 }, 0.0160, ui::fade(ui::GREEN, a));
        }
        match h.stage {
            Stage::Won => {
                let mut text = StackText::<96>::new();
                let _ = write!(text, "THE CORE IS OUT - {} MARINES WITH YOU - {:.0} S LEFT", h.out, h.count);
                ui::alert(r, "THE LIFT IS GOING UP", text.as_str(), ui::fade(ui::GREEN, h.t.min(1.0)));
                return;
            }
            Stage::Lost => {
                ui::alert(r, "THE STATION BURNED", "NOBODY REACHED THE LIFT", ui::fade(ui::RED, h.t.min(1.0)));
                return;
            }
            _ => {}
        }
        let Some((at, what)) = h.goal() else { return };
        // Under the name of the command view
        let y = if self.camera.is_command() { 0.114 } else { 0.086 };
        ui::notice(r, what, y, 0.0175, ui::AMBER);
        if h.stage == Stage::Escape {
            let mut text = StackText::<16>::new();
            let left = h.count.max(0.0);
            let _ = write!(text, "{:.0}:{:02.0}", (left / 60.0).floor(), (left % 60.0).floor());
            let hot = left < 30.0 && (left * 2.0).fract() < 0.5;
            ui::center(r, text.as_str(), 0.5, y + 0.042, 0.0320, if hot { ui::INK } else { ui::RED });
        }
        if !self.player.alive {
            return;
        }
        // Mark over the place, with its distance
        if let Some(p) = self.camera.world_to_screen01(at).filter(|p| p.cmpge(Vec2::splat(0.03)).all() && p.cmple(Vec2::splat(0.97)).all()) {
            let d = self.player.position.distance(Vec2::new(at.x, at.z));
            if d > REACH + 0.6 {
                let mut text = StackText::<16>::new();
                let _ = write!(text, "{:.0} M", d);
                ui::waypoint(r, p, text.as_str(), ui::AMBER);
            }
        }
        if let Some((_, hint)) = h.job().filter(|_| h.near) {
            ui::notice(r, hint, 0.632, 0.0175, ui::INK);
            ui::bar(r, [0.42, 0.674, 0.16, 0.009], h.work, ui::AMBER);
        }
    }

    /// Console: goes to a stage of the mission, or says where it is.
    pub fn hollow_command(&mut self, parts: &[&str]) {
        if !self.hollow.on {
            println!("[console] not on HOLLOW STATION");
            return;
        }
        match (parts.first().copied(), parts.get(1).and_then(|v| v.parse::<u8>().ok())) {
            (Some("stage"), Some(n)) if n < Stage::Lost as u8 => {
                while (self.hollow.stage as u8) < n {
                    self.advance_hollow();
                }
            }
            (Some("doors"), _) => {
                for d in &mut self.world.barriers.list {
                    d.state = OpeningState::Open;
                }
                self.nav.rebuild(&self.world);
            }
            (Some(how @ ("wall" | "ceiling")), _) => {
                let f = self.camera.fps_forward();
                let ahead = Vec2::new(f.x, f.z).normalize_or(Vec2::Y);
                let far = parts.get(1).and_then(|p| p.parse().ok()).unwrap_or(4.0);
                self.zombies.pose_clinging(self.player.position + ahead * far, ahead, how == "wall");
            }
            (Some("count"), Some(n)) => self.hollow.count = n as f32,
            _ => {
                let h = &self.hollow;
                let room = hollow::room_at(self.player.position).map_or("NOWHERE", |k| ROOMS[k].name);
                println!("[console] hollow {:?} t={:.1} count={:.0} hunting={} holes={} room={room} squad={}", h.stage, h.t, h.count, self.zombies.strays(), h.holes.len(), self.allies.count());
                self.zombies.report_lurkers();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Hollow);
        game
    }

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / 0.05) as usize {
            game.step(0.05, 1280.0, 720.0);
        }
    }

    /// Stands at a panel and holds E until the work is done.
    fn work_at(game: &mut Game, at: Vec2) {
        game.player.position = at;
        game.player.hp = game.player.max_hp;
        // Nobody works a panel with a creature on top, nor alone against two of them: this is about the stages.
        game.player.grip.brace();
        game.god_mode = true;
        game.input.handle_key(KeyCode::KeyE, true);
        run(game, WORK + 0.3);
        game.input.handle_key(KeyCode::KeyE, false);
        run(game, 0.1);
        game.god_mode = false;
    }

    fn state(game: &Game, sign: &str) -> OpeningState {
        let k = hollow::doors().position(|w| w.sign == sign).unwrap();
        game.world.barriers.list[k].state
    }

    #[test]
    fn the_mission_goes_from_the_dark_to_the_lift() {
        let mut game = game();
        run(&mut game, 0.5);
        assert!(game.shoulder.on && game.camera.is_fps(), "there is no view from above");
        assert_eq!((game.hollow.stage, game.allies.count(), state(&game, "ARMORY")), (Stage::Dark, 3, OpeningState::Locked));
        work_at(&mut game, POWER_SWITCH.0 - Vec2::Y * 1.3);
        assert_eq!((game.hollow.stage, game.allies.count(), state(&game, "ARMORY")), (Stage::Powered, 5, OpeningState::Closed));
        assert_eq!(state(&game, "AIRLOCK"), OpeningState::Locked);
        work_at(&mut game, QUARANTINE_SWITCH.0 + Vec2::Y * 1.3);
        assert_eq!((game.hollow.stage, state(&game, "AIRLOCK"), state(&game, "LIFT")), (Stage::Open, OpeningState::Closed, OpeningState::Locked));
        work_at(&mut game, CORE + Vec2::Y * 1.7);
        assert_eq!((game.hollow.stage, state(&game, "LIFT")), (Stage::Escape, OpeningState::Open));
        assert!(game.world.alarm);
        let gold = game.player.gold;
        game.player.position = ROOMS[LIFT].middle();
        run(&mut game, 0.2);
        assert_eq!(game.hollow.stage, Stage::Won);
        assert!(game.player.gold >= gold + REWARD && !game.world.alarm);
        // Everything starts again
        game.restart();
        assert_eq!((game.hollow.stage, game.allies.count(), state(&game, "LIFT")), (Stage::Dark, 3, OpeningState::Locked));
    }

    /// The key that finishes the work at a panel does not go on to pick up who died next to it.
    #[test]
    fn the_key_of_a_panel_does_not_take_a_body() {
        let mut game = game();
        let at = POWER_SWITCH.0 - Vec2::Y * 1.3;
        game.zombies.settle(at + Vec2::X * 0.4, ZombieKind::Shambler, 0);
        game.god_mode = true;
        game.player.position = at;
        run(&mut game, 0.1);
        let k = game.zombies.find_nearest_alive(at, 2.0).unwrap();
        game.zombies.drop_dead(k);
        run(&mut game, 0.8);
        assert!(game.zombies.body_near(game.player.world_pos(), 1.2).is_some(), "the body is not there");
        game.input.handle_key(KeyCode::KeyE, true);
        run(&mut game, WORK + 1.5);
        assert_eq!((game.hollow.stage, game.player.haul.is_none()), (Stage::Powered, true), "it took the body");
        game.input.handle_key(KeyCode::KeyE, false);
        run(&mut game, 0.1);
        assert!(game.player.haul.is_none());
        // Pressed again, it does
        game.input.handle_key(KeyCode::KeyE, true);
        run(&mut game, 1.0);
        assert!(game.player.haul.is_some());
    }

    /// Goes on foot to `to`, opening the doors on the way with E. Returns the seconds it takes.
    fn walk(game: &mut Game, to: Vec2, most: f32) -> f32 {
        let mut t = 0.0;
        while game.player.position.distance(to) > 1.5 && t < most {
            let me = game.player.position;
            let shut = game.world.barriers.list.iter().any(|d| d.state == OpeningState::Closed && Vec2::new(d.pos.x, d.pos.z).distance(me) < 1.6);
            game.crossing = Some(to);
            game.input.handle_key(KeyCode::KeyE, shut);
            game.player.hp = game.player.max_hp;
            game.step(0.05, 1280.0, 720.0);
            game.input.end_frame();
            t += 0.05;
        }
        game.crossing = None;
        game.input.handle_key(KeyCode::KeyE, false);
        assert!(game.player.position.distance(to) <= 1.5, "stuck at {} on the way to {to}", game.player.position);
        t
    }

    #[test]
    fn the_whole_mission_can_be_done_on_foot() {
        let mut game = game();
        game.god_mode = true;
        // Nobody finds a way through a shut door: it goes from one to the next.
        let v = Vec2::new;
        for (way, next) in [
            (&[v(0.0, 36.0), v(-25.5, 21.5), v(-23.0, 21.5), POWER_SWITCH.0][..], Stage::Powered),
            (&[v(-23.0, 21.5), v(-25.5, 2.0), v(-23.0, 2.0), QUARANTINE_SWITCH.0], Stage::Open),
            (&[v(-23.0, 2.0), v(-25.5, -4.0), v(-25.5, -8.0), v(0.0, -10.5), v(0.0, -13.0), v(0.0, -20.0), CORE], Stage::Escape),
        ] {
            let t: f32 = way.iter().map(|&at| walk(&mut game, at, 60.0)).sum();
            println!("{next:?}: {t:.0} s on foot");
            // Nobody works a panel with a creature on top.
            game.player.grip.brace();
            game.input.handle_key(KeyCode::KeyE, true);
            run(&mut game, WORK + 0.3);
            game.input.handle_key(KeyCode::KeyE, false);
            assert_eq!(game.hollow.stage, next);
        }
        let t = walk(&mut game, ROOMS[LIFT].middle(), COUNTDOWN);
        println!("lift: {t:.0} s of {COUNTDOWN}");
        assert!(game.hollow.stage == Stage::Won && t < COUNTDOWN * 0.7, "there is no time to spare");
    }

    /// Wherever the soldier stands and looks, the view is inside the station and not in a wall.
    #[test]
    fn the_view_over_the_shoulder_stays_inside() {
        let mut game = game();
        game.god_mode = true;
        run(&mut game, 0.5);
        for (k, r) in ROOMS.iter().enumerate() {
            for i in 0..24 {
                let (a, b) = (i as f32 * 0.7, (i % 5) as f32 / 4.0);
                let p = r.min + Vec2::splat(0.8) + (r.max - r.min - Vec2::splat(1.6)) * Vec2::new((i % 7) as f32 / 6.0, b);
                // Nobody stands inside the furniture.
                if game.world.resolve_circle(p, 0.42).distance(p) > 0.01 {
                    continue;
                }
                game.player.position = p;
                (game.camera.fps_yaw, game.camera.fps_pitch) = (a, (i as f32).sin() * 1.1);
                game.place_eye(0.05);
                let (head, eye) = (game.player.eye_world_pos(), game.camera.eye_position());
                assert!(eye.y > 0.1 && eye.y < r.h, "room {k}: eye at {eye}");
                assert!(eye.distance(head) < 2.6 && game.world.trace(eye, Vec3::Y, 0.05).is_none(), "room {k}: {eye} is inside something, seen from {head}");
            }
        }
    }

    #[test]
    fn whoever_stays_burns_with_the_station() {
        let mut game = game();
        game.hollow_command(&["stage", "3"]);
        game.player.position = START;
        game.hollow.count = 0.2;
        run(&mut game, 0.5);
        assert!(game.hollow.stage == Stage::Lost && !game.player.alive);
    }

    #[test]
    fn creatures_hunt_only_with_the_power_on() {
        let mut game = game();
        run(&mut game, 6.0);
        assert_eq!(game.zombies.strays(), 0);
        game.hollow_command(&["stage", "1"]);
        game.player.position = Vec2::new(-20.0, 20.0);
        for _ in 0..240 {
            game.player.hp = game.player.max_hp;
            game.step(0.05, 1280.0, 720.0);
        }
        assert!(game.zombies.strays() + game.zombies.kills as usize > 2, "nobody came");
    }
}
