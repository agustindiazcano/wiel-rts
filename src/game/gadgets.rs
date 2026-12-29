//! What a unit plants: charges that a radio sets off, claymores and sentry guns. Everything comes out of
//! a backpack, and whatever has not gone off goes back into one.
//!
//! `,` chooses, `.` plants (or throws the jerry can), BACKSPACE sets off the charges and H picks up. In
//! the command view the selected soldiers do it where the cursor points.

use core::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text, measure_width, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::allies::AllyShot;
use super::ballistics::Zone;
use super::hazards::{share, Stuff};
use super::ids::MeshId;
use super::items::{Gadget, Item, ItemKind};
use super::loot::Side;
use super::models::{gadgets as model, terrain_height};
use super::sound::bank::Sfx;
use super::weapons::WeaponKind;
use super::world::{Surface, World};
use super::zombie::ZombieManager;
use super::Game;

const MOST: usize = 40;
pub const MOST_SENTRIES: usize = 8;
/// How far hands reach to pick something up.
const REACH: f32 = 1.7;
/// Seconds until a claymore works, once planted.
const ARMING: f32 = 1.2;
/// How close somebody has to pass in front of a claymore, how far its steel balls go, the cosine of
/// half their fan and their damage.
const TRIP: f32 = 4.0;
const FAN: (f32, f32) = (13.0, 0.55);
const BALLS: f32 = 260.0;
/// Radius, damage and fireball of a block of C4, and of the charge of the incendiary.
const C4: (f32, f32, f32) = (7.5, 430.0, 1.4);
const BURSTER: (f32, f32, f32) = (4.0, 90.0, 0.7);
/// Health, reach and damage of a sentry gun, and seconds between two of its shots.
const SENTRY_HP: f32 = 260.0;
const SIGHT: f32 = 30.0;
const SHOT: f32 = 11.0;
const PACE: f32 = 0.085;
/// Radians per second that its head turns.
const TURN: f32 = 4.5;
/// Seconds that it takes to stand up.
const UNFOLD: f32 = 0.8;
/// Liters of a jerry can that go on the ground at once, and radius of the stain.
const POUR: u16 = 5;
const POURED: f32 = 1.8;

/// What the player can choose, in the order of the key.
const CARRIED: [ItemKind; 6] = [
    ItemKind::Gadget(Gadget::C4),
    ItemKind::Gadget(Gadget::Fire),
    ItemKind::Gadget(Gadget::Gas),
    ItemKind::Gadget(Gadget::Claymore),
    ItemKind::Gadget(Gadget::Sentry),
    ItemKind::JerryCan,
];

/// An errand of a soldier with one of these things.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Task {
    Deploy(Gadget, Vec2),
    /// Goes for whatever is planted there.
    Pack(Vec2),
}

impl Task {
    fn at(self) -> Vec2 {
        match self {
            Self::Deploy(_, at) | Self::Pack(at) => at,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Planted {
    pub kind: Gadget,
    pub at: Vec3,
    rot: Quat,
    /// Where a claymore looks.
    front: Vec2,
    age: f32,
    /// Seconds until it goes off.
    fuse: Option<f32>,
}

#[derive(Copy, Clone, Debug)]
pub struct Sentry {
    pub at: Vec3,
    base: f32,
    pub yaw: f32,
    pitch: f32,
    pub hp: f32,
    pub rounds: u16,
    age: f32,
    cooldown: f32,
    look: f32,
    target: Option<usize>,
    flash: f32,
}

impl Sentry {
    fn hinge(&self) -> Vec3 {
        self.at + Vec3::Y * model::HINGE * (0.45 + 0.55 * (self.age / UNFOLD).min(1.0))
    }

    fn dir(&self) -> Vec3 {
        let (s, c) = self.pitch.sin_cos();
        Vec3::new(self.yaw.sin() * c, s, self.yaw.cos() * c)
    }
}

/// Which of the lists something is in.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Spot {
    Charge(usize),
    Sentry(usize),
}

pub struct Gadgets {
    pub planted: Vec<Planted>,
    pub sentries: Vec<Sentry>,
    chosen: usize,
    /// What went off in this frame.
    gone: Vec<Planted>,
}

impl Default for Gadgets {
    fn default() -> Self {
        Self { planted: Vec::with_capacity(MOST), sentries: Vec::with_capacity(MOST_SENTRIES), chosen: 0, gone: Vec::with_capacity(MOST) }
    }
}

impl Gadgets {
    pub fn reset(&mut self) {
        self.planted.clear();
        self.sentries.clear();
        self.gone.clear();
    }

    /// Puts one down. `rounds` only matters to a sentry. Returns whether there was room for it.
    pub fn plant(&mut self, kind: Gadget, at: Vec3, rot: Quat, yaw: f32, rounds: u16) -> bool {
        if kind == Gadget::Sentry {
            if self.sentries.len() >= MOST_SENTRIES {
                return false;
            }
            self.sentries.push(Sentry { at, base: yaw, yaw, pitch: 0.0, hp: SENTRY_HP, rounds, age: 0.0, cooldown: UNFOLD, look: 0.0, target: None, flash: 0.0 });
            return true;
        }
        if self.planted.len() >= MOST {
            return false;
        }
        self.planted.push(Planted { kind, at, rot, front: Vec2::new(yaw.sin(), yaw.cos()), age: 0.0, fuse: None });
        true
    }

    /// Charges that wait for the radio.
    pub fn waiting(&self) -> usize {
        self.planted.iter().filter(|p| p.kind.is_remote() && p.fuse.is_none()).count()
    }

    /// Sets off every charge with a receiver. Returns how many.
    pub fn trigger(&mut self) -> usize {
        let mut n = 0;
        for p in self.planted.iter_mut().filter(|p| p.kind.is_remote() && p.fuse.is_none()) {
            // Not all of them in the same instant
            p.fuse = Some(0.05 + 0.09 * n as f32);
            n += 1;
        }
        n
    }

    /// An explosion next to them: the charges go off too, and the sentries suffer.
    pub fn jolt(&mut self, at: Vec3, radius: f32, damage: f32) {
        for p in &mut self.planted {
            let d = p.at.distance(at);
            if d < radius * 0.6 {
                let soon = 0.06 + 0.03 * d;
                p.fuse = Some(p.fuse.map_or(soon, |f| f.min(soon)));
            }
        }
        for s in &mut self.sentries {
            s.hp -= damage * 0.4 * share((s.at + Vec3::Y * 0.6).distance(at), radius);
        }
    }

    pub fn hurt(&mut self, k: usize, damage: f32) {
        if let Some(s) = self.sentries.get_mut(k) {
            s.hp -= damage;
        }
    }

    /// The closest one to `at`, within `reach`.
    fn near(&self, at: Vec3, reach: f32) -> Option<Spot> {
        let charges = self.planted.iter().enumerate().filter(|(_, p)| p.fuse.is_none()).map(|(k, p)| (Spot::Charge(k), p.at));
        let sentries = self.sentries.iter().enumerate().map(|(k, s)| (Spot::Sentry(k), s.at));
        charges.chain(sentries).map(|(s, p)| (s, p.distance(at))).filter(|(_, d)| *d < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(s, _)| s)
    }

    /// As it would go into a backpack.
    fn item(&self, spot: Spot) -> Item {
        match spot {
            Spot::Charge(k) => Item::new(ItemKind::Gadget(self.planted[k].kind)),
            Spot::Sentry(k) => Item::with(ItemKind::Gadget(Gadget::Sentry), self.sentries[k].rounds),
        }
    }

    fn take(&mut self, spot: Spot) {
        match spot {
            Spot::Charge(k) => drop(self.planted.swap_remove(k)),
            Spot::Sentry(k) => drop(self.sentries.swap_remove(k)),
        }
    }

    /// Fuses and tripwires. What goes off is left in `gone`.
    fn burn_down(&mut self, dt: f32, zombies: &ZombieManager, world: &World) {
        self.gone.clear();
        for p in &mut self.planted {
            p.age += dt;
            if p.kind == Gadget::Claymore && p.fuse.is_none() && p.age > ARMING {
                let (at, from) = (Vec2::new(p.at.x, p.at.z), p.at + Vec3::Y * 0.25);
                let height = p.at.y - terrain_height(at.x, at.y);
                let ahead = at + p.front * TRIP * 0.55;
                let foe = zombies.find_nearest_alive(ahead, TRIP * 0.55).filter(|&i| {
                    (zombies.position(i) - at).normalize_or_zero().dot(p.front) > FAN.1 && zombies.level_with(i, height) && world.in_sight(from, zombies.aim_point(i, Zone::Torso))
                });
                if foe.is_some() {
                    p.fuse = Some(0.0);
                }
            }
            if let Some(f) = &mut p.fuse {
                *f -= dt;
            }
        }
        let gone = &mut self.gone;
        self.planted.retain(|p| {
            let off = p.fuse.is_some_and(|f| f <= 0.0);
            if off {
                gone.push(*p);
            }
            !off
        });
    }

    fn aim_and_fire(&mut self, dt: f32, quiet: bool, zombies: &ZombieManager, world: &World, shots: &mut Vec<AllyShot>) {
        for (k, s) in self.sentries.iter_mut().enumerate() {
            s.age += dt;
            s.cooldown = (s.cooldown - dt).max(0.0);
            s.flash = (s.flash - dt * 14.0).max(0.0);
            if s.age < UNFOLD || s.rounds == 0 {
                // Without rounds its head hangs down.
                s.pitch += (if s.rounds == 0 { -0.45 } else { 0.0 } - s.pitch) * (3.0 * dt).min(1.0);
                continue;
            }
            let eye = s.hinge();
            s.look -= dt;
            if s.look <= 0.0 || s.target.is_some_and(|t| !zombies.is_alive(t)) {
                s.look = 0.22 + 0.02 * k as f32;
                s.target = zombies.find_in_sight(eye, SIGHT, |p| world.in_sight(eye, p));
            }
            let Some(t) = s.target else {
                // It sweeps the side where it was left looking.
                let to = s.base + (s.age * 0.7 + k as f32).sin() * 0.8;
                s.yaw = turn(s.yaw, to, 0.9 * dt);
                s.pitch -= s.pitch * (3.0 * dt).min(1.0);
                continue;
            };
            let to = zombies.aim_point(t, Zone::Torso) - eye;
            let flat = Vec2::new(to.x, to.z).length().max(0.05);
            s.yaw = turn(s.yaw, to.x.atan2(to.z), TURN * dt);
            let pitch = to.y.atan2(flat).clamp(-0.9, 1.1);
            s.pitch += (pitch - s.pitch).clamp(-TURN * dt, TURN * dt);
            let dir = s.dir();
            if quiet || s.cooldown > 0.0 || dir.dot(to.normalize_or(dir)) < 0.995 {
                continue;
            }
            s.cooldown = PACE;
            s.rounds -= 1;
            s.flash = 1.0;
            shots.push(AllyShot { muzzle: eye + dir * model::MUZZLE, dir, range: SIGHT + 8.0, damage: SHOT, weapon: WeaponKind::M249 });
        }
    }

    pub fn render(&self, renderer: &mut Renderer, world: &World) {
        let white = [1.0; 4];
        for p in self.planted.iter().filter(|p| !world.veiled(p.at)) {
            let mesh = mesh_of(p.kind);
            renderer.submit(mesh, InstanceRaw::new(Mat4::from_rotation_translation(p.rot, p.at), white), p.at, 0.6);
        }
        for s in self.sentries.iter().filter(|s| !world.veiled(s.at)) {
            // Shot to pieces it goes dark.
            let k = 0.45 + 0.55 * (s.hp / SENTRY_HP).clamp(0.0, 1.0);
            let tint = [k, k, k, 1.0];
            let unfold = 0.45 + 0.55 * (s.age / UNFOLD).min(1.0);
            let base = Mat4::from_scale_rotation_translation(Vec3::new(1.0, unfold, 1.0), Quat::from_rotation_y(s.base), s.at);
            renderer.submit(MeshId::SentryBase, InstanceRaw::new(base, tint), s.at + Vec3::Y * 0.5, 1.3);
            let kick = Vec3::NEG_Z * 0.03 * s.flash;
            let head = Mat4::from_translation(s.hinge()) * Mat4::from_rotation_y(s.yaw) * Mat4::from_rotation_x(-s.pitch) * Mat4::from_translation(kick);
            renderer.submit(MeshId::SentryHead, InstanceRaw::new(head, tint), s.at + Vec3::Y * 0.8, 1.3);
            if s.flash > 0.1 {
                let m = head * Mat4::from_translation(Vec3::new(0.0, 0.02, model::MUZZLE + 0.08)) * Mat4::from_scale(Vec3::splat(0.10 + 0.16 * s.flash));
                renderer.submit(MeshId::Particle, InstanceRaw::new(m, [1.0, 0.86, 0.32, 2.4]), s.at + Vec3::Y, 1.6);
            }
        }
    }
}

pub fn mesh_of(kind: Gadget) -> MeshId {
    match kind {
        Gadget::C4 => MeshId::PlasticCharge,
        Gadget::Fire => MeshId::FireCharge,
        Gadget::Gas => MeshId::GasCharge,
        Gadget::Claymore => MeshId::Claymore,
        Gadget::Sentry => MeshId::SentryCase,
    }
}

/// `from` toward `to` by the short side, `most` radians at most.
fn turn(from: f32, to: f32, most: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    from + ((to - from + PI).rem_euclid(TAU) - PI).clamp(-most, most)
}

/// Which way a wall hit from `dir` faces: the walls of the maps are boxes along the axes.
fn face(dir: Vec3, at: Vec3, world: &World) -> Vec3 {
    let mut best = (f32::MAX, -dir);
    world.near(Vec2::new(at.x, at.z), 1.0, |c| {
        for (d, n) in [(at.x - c.min.x, Vec3::NEG_X), (c.max.x - at.x, Vec3::X), (at.z - c.min.z, Vec3::NEG_Z), (c.max.z - at.z, Vec3::Z), (c.max.y - at.y, Vec3::Y)] {
            if n.dot(dir) < 0.0 && d.abs() < best.0.min(0.15) {
                best = (d.abs(), n);
            }
        }
    });
    best.1
}

impl Game {
    pub(super) fn update_gadgets(&mut self, dt: f32) {
        self.gadget_keys();
        self.squad_tasks();
        self.gadgets.burn_down(dt, &self.zombies, &self.world);
        for k in 0..self.gadgets.gone.len() {
            let p = self.gadgets.gone[k];
            self.go_off(p);
        }
        // Unseen they hold their fire, like the squad.
        let quiet = self.tactics.stealth && !self.zombies.alarmed;
        self.gadgets.aim_and_fire(dt, quiet, &self.zombies, &self.world, &mut self.ally_shots_buf);
        let mut k = 0;
        while k < self.gadgets.sentries.len() {
            let s = self.gadgets.sentries[k];
            if s.hp > 0.0 {
                k += 1;
                continue;
            }
            self.gadgets.sentries.swap_remove(k);
            self.ordnance.burst(s.at + Vec3::Y * 0.6, 0.35);
            self.gore.wreck(s.at, s.yaw);
            self.sound.play(Sfx::Boom, s.at);
            self.loot.say(format_args!("A SENTRY GUN WAS DESTROYED"));
        }
    }

    fn go_off(&mut self, p: Planted) {
        let at = p.at + p.rot * Vec3::Y * 0.2;
        let ground = Vec3::new(at.x, terrain_height(at.x, at.z), at.z);
        let blast = |g: &mut Self, (radius, damage, fireball): (f32, f32, f32)| {
            if p.kind == Gadget::C4 {
                g.ordnance.burst(at, fireball);
            } else {
                g.ordnance.explosion(at, fireball);
            }
            g.detonate(at, radius, damage);
            g.hurt_friends(at, radius, damage, 0.8);
        };
        match p.kind {
            Gadget::C4 => blast(self, C4),
            Gadget::Fire => {
                blast(self, BURSTER);
                self.hazards.spill(Stuff::Fire, ground, 4.2);
                for k in 0..4 {
                    let off = Vec2::from_angle(k as f32 * 1.57 + 0.6) * 4.4;
                    let q = Vec3::new(at.x + off.x, terrain_height(at.x + off.x, at.z + off.y), at.z + off.y);
                    if self.world.in_sight(at + Vec3::Y * 0.4, q + Vec3::Y * 0.6) {
                        self.hazards.spill(Stuff::Fire, q, 1.9);
                    }
                }
            }
            Gadget::Gas => {
                self.sound.play(Sfx::Dash, at);
                self.effects.spawn_smoke(at, 1.4);
                self.hazards.spill(Stuff::Toxin, ground, 5.2);
                self.hazards.spill(Stuff::Poison, ground, 2.2);
            }
            Gadget::Claymore => {
                let from = p.at + Vec3::Y * 0.25;
                self.ordnance.burst(from, 0.45);
                self.noise(from, super::senses::EXPLOSION);
                self.sound.play(Sfx::Boom, from);
                self.camera.add_shake(0.35 * (1.0 - (from.distance(self.player.world_pos()) / 25.0).min(1.0)), 0.2);
                for k in -4..=4 {
                    let dir = Vec2::from_angle(k as f32 * 0.21).rotate(p.front);
                    self.effects.spawn_tracer(from, from + Vec3::new(dir.x, 0.05 + 0.02 * (k & 3) as f32, dir.y) * FAN.0, false);
                }
                let world = &self.world;
                self.zombies.fragments(from, p.front, FAN, BALLS, |q| world.in_sight(from, q), &mut self.flame_hits_buf);
                for i in 0..self.flame_hits_buf.len() {
                    let hit = self.flame_hits_buf[i];
                    let bkind = super::effects::BloodKind::of_hostile(hit.kind, hit.xeno);
                    self.effects.spawn_hit_kind(hit.pos, p.front, hit.killed, false, bkind);
                }
                self.reward_hits();
            }
            Gadget::Sentry => {}
        }
    }

    fn gadget_keys(&mut self) {
        let pressed = |k| self.input.is_key_just_pressed(k);
        let (shift, comma) = (self.input.is_key_down(KeyCode::ShiftLeft) || self.input.is_key_down(KeyCode::ShiftRight), pressed(KeyCode::Comma));
        let (next, place, radio, pick) = (comma && shift, comma && !shift, pressed(KeyCode::Backspace), pressed(KeyCode::KeyH));
        if !(next || place || radio || pick) || self.works.active || self.lab.active || self.gear.camera.is_some() {
            return;
        }
        if radio {
            let n = self.gadgets.trigger();
            if n > 0 {
                self.sound.click();
            } else {
                self.loot.say(format_args!("NO CHARGES WAIT FOR THE RADIO"));
            }
        }
        if next {
            self.choose_next();
        }
        if self.camera.is_command() {
            if place || pick {
                self.send_with_gadget(pick);
            }
            return;
        }
        if !self.player.alive || self.player.aboard.is_some() || self.player.hands_full() {
            return;
        }
        if place {
            self.settle_choice();
            let kind = CARRIED[self.gadgets.chosen];
            if let Some(k) = self.player.inventory.pack.find(kind) {
                let done = match kind {
                    ItemKind::Gadget(g) => self.plant_from(Side::Player, k, g),
                    _ => self.throw_can(k),
                };
                if let Err(why) = done {
                    self.loot.say(format_args!("{why}"));
                }
            } else {
                self.loot.say(format_args!("NOTHING TO PLANT: THE SHOP (B) HAS IT"));
            }
        }
        if pick && self.loot.nearest(self.player.world_pos()).is_none() && self.patient_at_hand().is_none() {
            if let Some(spot) = self.gadgets.near(self.player.world_pos(), REACH) {
                self.pack_up(Side::Player, spot);
            }
        }
    }

    /// Whether the player, or the selected soldiers in the command view, carry some of `kind`.
    fn carried(&self, kind: ItemKind) -> u32 {
        if !self.camera.is_command() {
            return self.player.inventory.pack.count(kind);
        }
        self.allies.allies.iter().filter(|a| a.selected && a.is_up()).map(|a| a.kit.inventory.pack.count(kind)).sum()
    }

    fn choose_next(&mut self) {
        let n = CARRIED.len();
        let from = self.gadgets.chosen;
        if let Some(k) = (1..=n).map(|k| (from + k) % n).find(|&k| self.carried(CARRIED[k]) > 0) {
            self.gadgets.chosen = k;
            self.sound.click();
        }
    }

    /// Without any of what is chosen, something that there is.
    fn settle_choice(&mut self) {
        if self.carried(CARRIED[self.gadgets.chosen]) == 0 {
            if let Some(k) = (0..CARRIED.len()).find(|&k| self.carried(CARRIED[k]) > 0) {
                self.gadgets.chosen = k;
            }
        }
    }

    /// Item `k` of `who`, planted in front of them, or on the wall that the player looks at.
    pub(super) fn plant_from(&mut self, who: Side, k: usize, kind: Gadget) -> Result<(), &'static str> {
        let feet = self.feet_of(who).ok_or("NOTHING THERE")?;
        let (yaw, chest) = match who {
            Side::Player => (self.player.yaw, feet + Vec3::Y * 0.8),
            Side::Ally(i) => (self.allies.allies[i].yaw, feet + Vec3::Y * 0.8),
            Side::Stash(_) => return Err("PICK IT UP FIRST"),
        };
        let ahead = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        let mut at = feet + ahead * 0.85;
        if !self.world.in_sight(chest, at + Vec3::Y * 0.8) {
            at = feet;
        }
        at.y = self.world.support(Vec2::new(at.x, at.z), feet.y + 0.6);
        let mut rot = Quat::from_rotation_y(yaw);
        if who == Side::Player && kind.is_remote() && self.camera.is_fps() {
            // Its receiver outwards, on whatever is at arm's length
            let (eye, dir) = (self.player.eye_world_pos(), self.camera.fps_forward());
            if let Some((d, Surface::Wall)) = self.world.trace(eye, dir, 2.2) {
                at = eye + dir * d;
                rot = Quat::from_rotation_arc(Vec3::Y, face(dir, at, &self.world));
            }
        }
        let rounds = self.pack_of(who).and_then(|p| p.items().get(k)).map_or(0, |i| i.count);
        if !self.gadgets.plant(kind, at, rot, yaw, rounds) {
            return Err("TOO MANY OF THEM ALREADY");
        }
        self.take_from(who, k);
        self.sound.play(Sfx::Reload, at);
        Ok(())
    }

    fn take_from(&mut self, who: Side, k: usize) {
        if let Some(pack) = self.pack_mut(who) {
            pack.remove(k);
        }
        self.settle(who);
    }

    /// Throws a jerry can: it opens where it lands.
    fn throw_can(&mut self, k: usize) -> Result<(), &'static str> {
        let liters = self.player.inventory.pack.items()[k].count;
        if liters == 0 {
            return Err("IT IS EMPTY");
        }
        let ahead = self.player.forward_xz();
        let from = self.player.eye_world_pos() + Vec3::new(ahead.x, 0.0, ahead.y) * 0.5;
        let vel = if self.camera.is_fps() { (self.camera.fps_forward() + Vec3::Y * 0.25).normalize() * 9.5 } else { Vec3::new(ahead.x, 0.35, ahead.y).normalize() * 9.5 };
        self.hazards.throw(Stuff::Fuel, from, vel, 1.2 + 1.4 * liters as f32 / ItemKind::JerryCan.full() as f32);
        self.take_from(Side::Player, k);
        self.sound.swing(from);
        Ok(())
    }

    /// Some fuel from the jerry can `k` on the ground in front of `who`.
    pub(super) fn pour_fuel(&mut self, who: Side, k: usize) {
        let Some(feet) = self.feet_of(who) else { return };
        let yaw = match who {
            Side::Ally(i) => self.allies.allies[i].yaw,
            _ => self.player.yaw,
        };
        let at = feet + Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 1.7;
        if let Some(pack) = self.pack_mut(who) {
            let left = &mut pack.item_mut(k).count;
            *left = left.saturating_sub(POUR);
        }
        self.settle(who);
        self.hazards.spill(Stuff::Fuel, Vec3::new(at.x, terrain_height(at.x, at.z), at.z), POURED);
        self.sound.play(Sfx::HitMetal, at);
    }

    fn pack_up(&mut self, who: Side, spot: Spot) {
        let item = self.gadgets.item(spot);
        if let Side::Ally(i) = who {
            self.allies.allies[i].stow();
        }
        if !self.pack_mut(who).is_some_and(|p| p.add(item)) {
            self.loot.say(format_args!("NO ROOM FOR THE {}", item.kind.name()));
            return;
        }
        self.gadgets.take(spot);
        self.settle(who);
        self.loot.say(format_args!("{} PACKED UP", item.kind.name()));
        self.sound.play(Sfx::Reload, self.feet_of(who).unwrap_or_default());
    }

    /// The selected soldier that has one, and is closest, goes to the cursor and plants it; or, with
    /// `pick`, goes for what is there.
    fn send_with_gadget(&mut self, pick: bool) {
        let Some(goal) = self.pick_ground() else { return };
        let spot = Vec3::new(goal.x, terrain_height(goal.x, goal.y), goal.y);
        let task = if pick {
            let Some(found) = self.gadgets.near(spot, 2.4) else { return };
            let p = match found {
                Spot::Charge(k) => self.gadgets.planted[k].at,
                Spot::Sentry(k) => self.gadgets.sentries[k].at,
            };
            Task::Pack(Vec2::new(p.x, p.z))
        } else {
            self.settle_choice();
            let ItemKind::Gadget(g) = CARRIED[self.gadgets.chosen] else { return };
            Task::Deploy(g, goal)
        };
        self.assign(task);
    }

    /// Gives `task` to the closest of the selected soldiers that can do it.
    pub fn assign(&mut self, task: Task) -> bool {
        let able = |a: &&mut super::allies::Ally| a.selected && a.is_up() && a.seat.is_none() && match task {
            Task::Deploy(g, _) => a.kit.inventory.pack.find(ItemKind::Gadget(g)).is_some(),
            Task::Pack(_) => true,
        };
        let goal = self.world.resolve_circle(task.at(), 0.5);
        let who = self.allies.allies.iter_mut().filter(able).min_by(|a, b| a.pos.distance(goal).total_cmp(&b.pos.distance(goal)));
        let Some(a) = who else {
            self.loot.say(format_args!("NOBODY SELECTED CAN DO THAT"));
            return false;
        };
        a.order(goal, goal);
        a.task = Some(task);
        self.sound.click();
        true
    }

    fn squad_tasks(&mut self) {
        for i in 0..self.allies.allies.len() {
            let a = &mut self.allies.allies[i];
            let Some(task) = a.task else { continue };
            let at = task.at();
            // Another order, or a wound, and it forgets this one.
            if !a.is_up() || a.order_pos.is_none_or(|o| o.distance(at) > 2.5) {
                a.task = None;
                continue;
            }
            if a.pos.distance(at) > 1.5 {
                continue;
            }
            a.task = None;
            match task {
                Task::Deploy(g, _) => {
                    // It looks away from the player: that is where they come from.
                    let out = (a.pos - self.player.position).try_normalize().unwrap_or(a.forward_xz());
                    a.yaw = out.x.atan2(out.y);
                    a.stow();
                    if let Some(k) = a.kit.inventory.pack.find(ItemKind::Gadget(g)) {
                        if let Err(why) = self.plant_from(Side::Ally(i), k, g) {
                            self.loot.say(format_args!("{why}"));
                        }
                    }
                }
                Task::Pack(p) => {
                    let feet = Vec3::new(p.x, self.allies.allies[i].feet().y, p.y);
                    if let Some(spot) = self.gadgets.near(feet, REACH) {
                        self.pack_up(Side::Ally(i), spot);
                    }
                }
            }
        }
    }

    /// What is chosen, how many there are, and what H would pick up.
    pub(super) fn render_gadget_hud(&self, renderer: &mut Renderer) {
        if !self.player.alive || self.player.aboard.is_some() {
            return;
        }
        let command = self.camera.is_command();
        let mut line = |y: f32, text: &str, color: [f32; 4]| {
            let w = measure_width(text, 0.0064) + 0.022;
            crate::game::ui::plate(renderer, [0.985 - w, y, w, 0.030], 0.9);
            draw_text(renderer, text, 0.985 - w + 0.011, y + 0.0070, 0.0064, 0.0165, color);
        };
        let kind = CARRIED[self.gadgets.chosen];
        let have = self.carried(kind);
        let mut text = StackText::<96>::new();
        if have > 0 {
            let verb = match (kind, command) {
                (ItemKind::JerryCan, true) => "",
                (ItemKind::JerryCan, _) => "   COMMA: THROW",
                (_, true) => "   COMMA: SEND TO THE CURSOR",
                _ => "   COMMA: PLANT",
            };
            let _ = write!(text, "{} X{have}{verb}   SHIFT+COMMA: NEXT", kind.name());
            line(0.660, text.as_str(), [0.92, 0.90, 0.74, 0.95]);
        }
        let waiting = self.gadgets.waiting();
        if waiting > 0 {
            text = StackText::<96>::new();
            let _ = write!(text, "BACKSPACE: SET OFF {waiting} CHARGE{}", if waiting > 1 { "S" } else { "" });
            line(0.695, text.as_str(), [1.0, 0.52, 0.36, 0.97]);
        }
        if command || self.loot.nearest(self.player.world_pos()).is_some() {
            return;
        }
        if let Some(spot) = self.gadgets.near(self.player.world_pos(), REACH) {
            text = StackText::<96>::new();
            let item = self.gadgets.item(spot);
            let _ = match spot {
                Spot::Sentry(k) => write!(text, "H: PACK UP THE {}   {} ROUNDS   {:.0}%", item.kind.name(), item.count, self.gadgets.sentries[k].hp / SENTRY_HP * 100.0),
                _ => write!(text, "H: PICK UP THE {}", item.kind.name()),
            };
            line(0.625, text.as_str(), [0.62, 1.0, 0.70, 0.96]);
        }
    }

    /// Sandbox: an explosion that spares nobody, of fuel or of a plain charge.
    pub fn blow_up(&mut self, at: Vec3, radius: f32, damage: f32, fuel: bool) {
        if fuel {
            self.ordnance.explosion(at, radius / 6.0);
        } else {
            self.ordnance.burst(at, radius / 6.0);
        }
        self.detonate(at, radius, damage);
        self.hurt_friends(at, radius, damage, 1.0);
    }

    pub fn report_gadgets(&self) {
        println!("[console] gadgets planted={} waiting={} sentries={}", self.gadgets.planted.len(), self.gadgets.waiting(), self.gadgets.sentries.len());
        for s in &self.gadgets.sentries {
            println!("[console]   sentry at ({:.1},{:.1}) hp={:.0} rounds={} target={:?}", s.at.x, s.at.z, s.hp, s.rounds, s.target);
        }
    }
}

#[cfg(test)]
#[path = "gadgets/tests.rs"]
mod tests;
