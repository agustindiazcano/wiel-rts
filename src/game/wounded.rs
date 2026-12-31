//! The wounded who are still alive on the ground: they drag themselves to the closest cover, leaving
//! blood behind, until somebody treats them. The player too, who falls like this instead of dying
//! while there is somebody in the squad who can come.
//!
//! What a medic does with the squad is in `allies/rescue.rs`, and the wounded of the enemy, in
//! `zombie/wounded.rs`.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::camera::TacticalCamera;
use wiel_engine::font::StackText;
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;

use crate::game::allies::rescue::Carrier;
use crate::game::allies::{Ally, Vital, BLEED_OUT, REVIVE_AT};
use crate::game::cover::{self, Search};
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::player::{Drive, Player, Stance};
use crate::game::ui;
use crate::game::world::World;
use crate::game::Game;

/// Meters per second of somebody who drags a wounded body.
pub const PACE: f32 = 0.55;
/// How far a wounded goes for cover, how far from whoever shoots, and how far away in the open.
const REACH: f32 = 9.0;
const GAP: f32 = 2.5;
const AWAY: f32 = 5.0;
/// Seconds on the ground before moving, and meters that somebody has the strength for.
const STUNNED: f32 = 1.3;
const STRENGTH: f32 = 14.0;
/// Bled to this share of `BLEED_OUT`, nobody moves any more.
const FAINT: f32 = 0.3;
/// Meters between overlapping blood drag smear segments.
const DRIP: f32 = 0.18;
/// Seconds without getting any closer until it gives up.
const STUCK: f32 = 0.6;

/// Seconds that the player holds on, those in which nothing finishes them off after falling, and the
/// share of the damage that each hit takes from the first ones.
const PLAYER_BLEEDS: f32 = 45.0;
const GRACE: f32 = 1.5;
const DRAIN: f32 = 0.65;
/// A blow like this leaves nobody to treat: the end of a countdown, or the infection.
const FATAL: f32 = 1000.0;
/// Share of what hands give to somebody standing that they give to the player on the ground.
const TENDED: f32 = 0.3;
/// Seconds that `R` is held to give up.
const GIVE_UP: f32 = 1.2;

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y)
}

/// Where somebody who lies at `feet` goes so that `threat` does not see them: behind the closest thing,
/// or just farther away. `None` if they are already out of its sight or there is nowhere to go.
pub fn refuge(feet: Vec3, threat: Vec3, world: &World, nav: &Nav) -> Option<Vec2> {
    let (p, t) = (Vec2::new(feet.x, feet.z), Vec2::new(threat.x, threat.z));
    let lift = feet.y - terrain_height(p.x, p.y);
    if !world.in_sight(threat + Vec3::Y * 1.45, feet + Vec3::Y * 0.35) {
        return None;
    }
    let search = Search { from: p, threat: t, anchor: p, leash: REACH, gap: GAP, low_only: false, advance: 0.0, foe: false };
    let open = |at: Vec2| nav.clear_to(feet, up(at, lift));
    if let Some(s) = cover::find(world, &search, &[], |at| if open(at) { 0.0 } else { f32::INFINITY }).filter(|s| open(s.at)) {
        return Some(s.at);
    }
    let back = (p - t).normalize_or(Vec2::Y);
    [0.0f32, 0.6, -0.6, 1.2, -1.2].into_iter().map(|a| p + Vec2::from_angle(a).rotate(back) * AWAY).find(|&at| open(at) && !nav.is_blocked(at) && world.walkable(at))
}

/// Somebody who drags themselves along the ground.
#[derive(Copy, Clone, Debug, Default)]
pub struct Crawl {
    pub to: Option<Vec2>,
    /// Seconds on the ground, and meters gone since the fall.
    pub lain: f32,
    pub gone: f32,
    /// How much it lies on its belly, from 0 to 1.
    pub turned: f32,
    drip: f32,
    stuck: f32,
}

impl Crawl {
    /// Has the strength and the need of a place to go.
    pub fn wants(&self) -> bool {
        self.to.is_none() && self.lain > STUNNED && self.gone < STRENGTH
    }

    /// Velocity toward its place, which it forgets when it arrives or can go no farther.
    pub fn step(&mut self, pos: Vec2) -> Vec2 {
        let Some(to) = self.to else { return Vec2::ZERO };
        let way = to - pos;
        if way.length() < 0.25 || self.gone > STRENGTH || self.stuck > STUCK {
            (self.to, self.stuck) = (None, 0.0);
            return Vec2::ZERO;
        }
        way.normalize_or_zero() * PACE
    }

    /// It moved `by` meters in `dt`. Returns whether it leaves a stain.
    pub fn moved(&mut self, dt: f32, by: f32) -> bool {
        self.gone += by;
        self.drip += by;
        self.stuck = if by < PACE * dt * 0.25 { self.stuck + dt } else { 0.0 };
        let stains = self.drip > DRIP;
        if stains {
            self.drip = 0.0;
        }
        stains
    }
}

impl Ally {
    /// Alone, conscious and able to move.
    pub(super) fn may_crawl(&self) -> bool {
        matches!(self.vital, Vital::Down(t) if t > BLEED_OUT * FAINT) && self.treatable() && self.healing <= 0.0 && self.stand.is_none()
    }

    /// One frame on the ground. `waits`: somebody is about to take them. Returns the velocity.
    pub(super) fn lie_wounded(&mut self, dt: f32, waits: bool, world: &World, stains: &mut Vec<(Vec3, Vec2)>) -> Vec2 {
        let belly = matches!(self.vital, Vital::Down(_)) && self.treatable() && self.healing <= 0.0;
        let turn = if belly { 2.6 } else { -1.8 };
        self.crawl.turned = (self.crawl.turned + turn * dt).clamp(0.0, 1.0);
        self.crawl.lain += dt;
        if !self.may_crawl() || waits {
            if !self.may_crawl() {
                self.crawl.to = None;
            }
            return Vec2::ZERO;
        }
        let vel = self.crawl.step(self.pos);
        if vel == Vec2::ZERO {
            return vel;
        }
        let (was, feet) = (self.pos, self.feet().y);
        self.pos = world.settle(self.pos + vel * dt, 0.42, feet);
        if world.town.is_some() || world.city.is_some() {
            self.lift = world.tread(self.pos, feet, dt) - terrain_height(self.pos.x, self.pos.y);
        }
        self.yaw = turn_to(self.yaw, vel, dt);
        self.walk_phase += dt * PACE * 5.0;
        if self.crawl.moved(dt, was.distance(self.pos)) && stains.len() < stains.capacity() {
            let dir = Vec2::new(self.yaw.sin(), self.yaw.cos());
            stains.push((self.feet() - Vec3::new(dir.x, 0.0, dir.y) * 0.45, dir));
        }
        vel
    }
}

/// `yaw` on its way to look along `vel`, as slow as a body that is dragged.
pub fn turn_to(yaw: f32, vel: Vec2, dt: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let turn = (vel.x.atan2(vel.y) - yaw + PI).rem_euclid(TAU) - PI;
    yaw + turn * (2.5 * dt).min(1.0)
}

/// The player on the ground, alive as long as this lasts.
#[derive(Copy, Clone, Debug)]
pub struct Down {
    /// Seconds left to live.
    pub left: f32,
    grace: f32,
    /// Seconds that the hands of somebody are still felt.
    pub tended: f32,
    drip: f32,
}

impl Player {
    /// Neither on their feet nor waiting for help: the battle ended for them.
    pub fn is_dead(&self) -> bool {
        !self.alive && self.down.is_none()
    }

    /// Whether a blow of `amount` that leaves no health puts them on the ground instead of killing them.
    pub(super) fn falls_wounded(&mut self, amount: f32) -> bool {
        if !self.help || (self.role.is_some() && (amount >= FATAL || self.aboard.is_some())) {
            return false;
        }
        self.down = Some(Down { left: PLAYER_BLEEDS, grace: GRACE, tended: 0.0, drip: 0.0 });
        (self.stance, self.sights, self.reload_timer, self.offhand, self.dash_timer) = (Stance::Prone, 0.0, 0.0, None, 0.0);
        (self.velocity, self.is_moving, self.is_sprinting, self.muzzle_flash) = (Vec2::ZERO, false, false, 0.0);
        self.grip = Default::default();
        let s = &mut self.harm.status;
        (s.fire, s.poison, s.toxin) = (0.0, 0.0, 0.0);
        true
    }

    /// A hit on the ground. Returns whether it finishes them off.
    pub(super) fn hurt_down(&mut self, amount: f32) -> bool {
        let Some(d) = &mut self.down else { return false };
        if self.role.is_none() && self.help { return false; }
        if amount < FATAL {
            if d.grace > 0.0 {
                return false;
            }
            d.left -= amount * DRAIN;
        } else {
            d.left = 0.0;
        }
        self.hit_flash = 1.0;
        let over = d.left <= 0.0;
        if over {
            self.finish();
        }
        over
    }

    /// Dies on the ground.
    pub fn finish(&mut self) {
        (self.alive, self.down, self.hp) = (false, None, 0.0);
    }

    /// Back on their feet, with somebody's help.
    pub fn stand_again(&mut self, hp: f32) {
        (self.alive, self.down, self.hp) = (true, None, hp.min(self.max_hp));
        (self.stance, self.death_progress, self.harm.legs) = (Stance::Crouched, 0.0, 0.0);
    }

    /// One frame on the ground. Drags itself toward `dir`.
    pub(super) fn drag(&mut self, dt: f32, dir: Vec2, camera: &TacticalCamera, world: &World) {
        let tended = self.down.is_some_and(|d| d.tended > 0.0);
        let goal = if tended { Vec2::ZERO } else { dir.normalize_or_zero() * PACE };
        self.velocity = self.velocity.lerp(goal, 1.0 - (-6.0 * dt).exp());
        self.is_moving = goal != Vec2::ZERO;
        let was = self.position;
        self.travel(dt, self.position + self.velocity * dt, world);
        // Whoever lands is put on their feet.
        self.stance = Stance::Prone;
        if camera.is_fps() {
            self.yaw = camera.fps_yaw;
        } else if self.is_moving {
            self.yaw = turn_to(self.yaw, self.velocity, dt);
        }
        if self.is_moving {
            self.walk_phase += dt * PACE * 5.0;
        }
        if let Some(d) = &mut self.down {
            d.drip += was.distance(self.position);
        }
    }
}

/// What the player asks for while they cannot use their body, and the input that the game does not see.
pub struct Helpless {
    blank: InputState,
    dir: Vec2,
    strokes: u32,
    /// Seconds with `R` down.
    quit: f32,
}

impl Helpless {
    /// The keys reach the body again.
    pub fn rest(&mut self) {
        (self.dir, self.strokes, self.quit) = (Vec2::ZERO, 0, 0.0);
    }
}

impl Default for Helpless {
    fn default() -> Self {
        Self { blank: InputState::new(), dir: Vec2::ZERO, strokes: 0, quit: 0.0 }
    }
}

/// Keys that still work: the menu, the views and the orders to the squad from above.
const PASSES: [KeyCode; 3] = [KeyCode::Escape, KeyCode::KeyV, KeyCode::KeyC];

impl Game {
    /// On the ground, wounded or with somebody on top.
    fn off_feet(&self) -> bool {
        self.player.down.is_some() || self.player.alive && (self.player.grip.down() || self.player.thrown.off())
    }

    /// The keys of the player do not reach the body.
    pub(super) fn helpless(&self) -> bool {
        self.off_feet() && !self.camera.is_command() && !self.cinematic_active() && !self.menu.open && !self.shop.open && !self.bag.open && !self.editor.active
    }

    /// Takes what the player asks for, and leaves the game only the view and a few keys.
    pub(super) fn hide_keys(&mut self, dt: f32) {
        let key = |k| self.input.is_key_down(k);
        let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| plus.into_iter().any(key) as i32 as f32 - minus.into_iter().any(key) as i32 as f32;
        let dir = self.camera.forward_xz() * axis([KeyCode::KeyW, KeyCode::ArrowUp], [KeyCode::KeyS, KeyCode::ArrowDown])
            + self.camera.right_xz() * axis([KeyCode::KeyD, KeyCode::ArrowRight], [KeyCode::KeyA, KeyCode::ArrowLeft]);
        let quits = self.player.role.is_some() && self.player.down.is_some() && key(KeyCode::KeyR);
        let h = &mut self.helpless;
        h.dir = dir.normalize_or_zero();
        h.strokes += self.input.is_key_just_pressed(KeyCode::Space) as u32;
        h.quit = if quits { h.quit + dt } else { 0.0 };
        std::mem::swap(&mut self.input, &mut h.blank);
        let (seen, real) = (&mut self.input, &h.blank);
        (seen.mouse_pos, seen.mouse_delta, seen.raw_mouse_delta) = (real.mouse_pos, real.mouse_delta, real.raw_mouse_delta);
        (seen.right_down, seen.scroll_delta) = (real.right_down, real.scroll_delta);
        for k in PASSES {
            if real.is_key_just_pressed(k) {
                seen.handle_key(k, true);
            }
        }
    }

    pub(super) fn give_keys_back(&mut self) {
        PASSES.into_iter().for_each(|k| self.input.handle_key(k, false));
        (self.input.right_down, self.input.left_down) = (false, false);
        self.input.end_frame();
        std::mem::swap(&mut self.input, &mut self.helpless.blank);
        self.input.end_frame();
    }

    /// Who moves the body while the player cannot.
    pub(super) fn helpless_drive(&self) -> Option<Drive> {
        self.off_feet().then(|| Drive { dir: if self.player.down.is_some() { self.helpless.dir } else { Vec2::ZERO }, ..Drive::default() })
    }

    /// Keep control of the surviving squad even after a fatal scripted hit.
    pub(super) fn retain_command(&mut self) {
        if !self.player.is_dead() { return; }
        let Some(i) = self.allies.allies.iter().position(|a| a.is_up() && a.seat.is_none() && a.climbing.is_none())
            .or_else(|| self.allies.allies.iter().position(|a| a.is_up())) else { return };
        self.vehicles.driving = None;
        self.cabin = None;
        self.player.aboard = None;
        let a = &mut self.allies.allies[i];
        self.player.trade_places(a);
        self.player_order = None;
        self.player_selected = false;
        self.camera.target = self.player.world_pos();
        if !self.camera.is_command() { self.toggle_command(); }
    }

    pub(super) fn update_wounded(&mut self, dt: f32) {
        self.player.help = self.allies.allies.iter().any(|a| a.is_up());
        if self.player.down.is_some() && self.player.aboard.is_some() {
            self.vehicles.driving = None;
            self.cabin = None;
            self.player.aboard = None;
        }
        self.allies.leader_down = self.player.down.is_some();
        for k in 0..self.allies.stains.len() {
            let (at, dir) = self.allies.stains[k];
            self.gore.stain_drag(at, dir, super::effects::BloodKind::Human);
            self.effects.smear(at);
        }
        self.allies.stains.clear();
        for k in 0..self.zombies.stains.len() {
            let (at, dir) = self.zombies.stains[k];
            self.gore.stain_drag(at, dir, super::effects::BloodKind::Human);
            self.effects.smear(at);
        }
        self.zombies.stains.clear();
        let alone = !self.player.help;
        let at = self.player.world_pos();
        let pdir = self.player.forward_xz();
        let Some(d) = &mut self.player.down else {
            return;
        };
        d.grace -= dt;
        d.tended -= dt;
        if self.player.role.is_some() && d.tended <= 0.0 {
            d.left -= dt;
        }
        if d.drip > DRIP {
            d.drip = 0.0;
            self.gore.stain_drag(at, pdir, super::effects::BloodKind::Human);
            self.effects.smear(at);
        }
        if alone || self.player.role.is_some() && (d.left <= 0.0 || self.helpless.quit >= GIVE_UP) {
            self.player.finish();
            self.helpless.quit = 0.0;
            self.allies.leader_down = false;
        }
    }

    /// Hands on the wounded player, with what they give to somebody on their feet.
    pub(super) fn tend_player(&mut self, healed: f32) {
        let Some(d) = self.player.down.as_mut().filter(|_| healed > 0.0) else { return };
        d.tended = 0.3;
        self.player.hp += healed * TENDED;
        if self.player.hp >= REVIVE_AT {
            self.player.stand_again(self.player.hp);
            self.allies.leader_down = false;
        }
    }

    /// Whoever is under others struggles, and gets up when nobody is left on top. Goes after `ZombieManager::update`.
    pub(super) fn update_grips(&mut self, dt: f32) {
        let strokes = std::mem::take(&mut self.helpless.strokes);
        for a in &mut self.allies.allies {
            a.pinned_by = None;
        }
        // Nobody struggles in the command view: they do it like the rest of the squad.
        let strokes = (!self.camera.is_command()).then_some(strokes);
        for k in 0..self.victims.len() {
            let who = self.victims[k];
            let grip = match who {
                super::Victim::Player => &mut self.player.grip,
                super::Victim::Ally(i) => &mut self.allies.allies[i].grip,
                _ => continue,
            };
            let load = self.zombies.load_on(k);
            if load.on > 0 {
                grip.land(load.blow);
            }
            let free = grip.step(dt, load.on, load.kilos, if who == super::Victim::Player { strokes } else { None });
            if let super::Victim::Ally(i) = who {
                self.allies.allies[i].pinned_by = load.by;
                if load.on > 0 {
                    self.allies.squad.say(self.allies.allies[i].role, super::squad::Say::Pinned);
                }
            }
            if free {
                self.zombies.throw_off(k, self.prey[k].pos);
                self.sound.swing(Vec3::new(self.prey[k].pos.x, terrain_height(self.prey[k].pos.x, self.prey[k].pos.y) + self.prey[k].height + 0.6, self.prey[k].pos.y));
            }
        }
        self.player.pinned = self.player.grip.laid;
        // Nobody is on top of who is no longer hunted.
        for a in self.allies.allies.iter_mut().filter(|a| !a.is_up() || a.seat.is_some()) {
            a.grip = Default::default();
        }
    }

    /// The one who comes: how far, and whether they are at it.
    fn helper(&self) -> Option<(bool, f32)> {
        let a = &self.allies.allies[self.allies.helper?.min(self.allies.allies.len().checked_sub(1)?)];
        Some((a.role == super::allies::Role::Medic, a.pos.distance(self.player.position)))
    }

    pub(super) fn render_wounded_hud(&self, r: &mut Renderer) {
        let mut text = StackText::<64>::new();
        if let Some(d) = &self.player.down {
            let _ = match self.helper() {
                Some((medic, _)) if d.tended > 0.0 => write!(text, "{} IS TREATING YOU", if medic { "THE MEDIC" } else { "A TEAMMATE" }),
                Some((medic, away)) => write!(text, "{} IS COMING: {:.0} M", if medic { "THE MEDIC" } else { "A TEAMMATE" }, away),
                None => write!(text, "THE SQUAD IS BUSY: HOLD ON"),
            };
            ui::alert(r, "WOUNDED", text.as_str(), ui::RED);
            let (x, w) = (0.38, 0.24);
            let treated = d.tended > 0.0;
            let share = if treated { self.player.hp / REVIVE_AT } else { d.left / PLAYER_BLEEDS };
            ui::bar(r, [x, 0.312, w, 0.010], share.clamp(0.0, 1.0), if treated { ui::GREEN } else { ui::RED });
            text.clear();
            if self.player.role.is_none() {
                let _ = write!(text, "AWAITING REVIVAL");
            } else {
                let _ = write!(text, "{:.0} S", d.left.max(0.0).ceil());
            }
            ui::center(r, text.as_str(), 0.5, 0.330, 0.022, ui::INK);
            if !self.camera.is_command() {
                ui::keys_centered(r, &[("WASD", "CRAWL"), ("V", "COMMAND THE SQUAD"), if self.player.role.is_none() { ("C", "CONTROL SELECTION") } else { ("HOLD R", "GIVE UP") }], 0.5, 0.372, 0.0150);
                if self.helpless.quit > 0.0 {
                    ui::bar(r, [x, 0.404, w, 0.006], self.helpless.quit / GIVE_UP, ui::AMBER);
                }
            }
        } else if self.player.alive && self.player.grip.on > 0 {
            let _ = match self.player.grip.on {
                1 => write!(text, "HELD DOWN"),
                n => write!(text, "HELD DOWN BY {n}"),
            };
            ui::notice(r, text.as_str(), 0.600, 0.0220, ui::RED);
            ui::bar(r, [0.42, 0.652, 0.16, 0.010], self.player.grip.effort.min(1.0), ui::AMBER);
            if !self.camera.is_command() {
                ui::keys_centered(r, &[("SPACE", "TAP TO BREAK FREE")], 0.5, 0.672, 0.0160);
            }
        }
    }

    /// Console: throws the player down wounded.
    pub fn wound_the_player(&mut self) {
        self.update_wounded(0.0);
        self.player.take_damage(self.player.hp + self.player.max_hp * 4.0);
        self.report_wounded();
    }

    /// Console: `n` enemy soldiers fall wounded.
    pub fn wound_soldiers(&mut self, n: usize) -> usize {
        (0..self.zombies.count_all()).filter(|&i| self.zombies.wound_soldier(i)).take(n).count()
    }

    /// Console: the first `n` hostiles leap on the player, or on soldier `who`.
    pub fn knock_down(&mut self, who: Option<usize>, n: usize) -> usize {
        let who = who.map_or(super::Victim::Player, super::Victim::Ally);
        match self.victims.iter().position(|v| *v == who) {
            Some(k) => self.zombies.set_on(n, self.prey[k].pos, k),
            None => 0,
        }
    }

    pub fn report_wounded(&self) {
        let p = &self.player;
        match &p.down {
            Some(d) => println!("[console] player wounded left={:.1} hp={:.0} tended={} helper={:?} at {:.1} {:.1}", d.left, p.hp, d.tended > 0.0, self.helper(), p.position.x, p.position.y),
            None => println!("[console] player alive={} hp={:.0} held by {} effort={:.2}", p.alive, p.hp, p.grip.on, p.grip.effort),
        }
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| !a.is_up() || a.grip.down()) {
            let by = matches!(a.carried.map(|c| c.by), Some(Carrier::Player));
            println!("[console]   ally {i} {:?} at {:.1} {:.1} safe={} crawled={:.1} to={:?} held by {} effort={:.2} in our hands={by}", a.vital, a.pos.x, a.pos.y, a.safe, a.crawl.gone, a.crawl.to, a.grip.on, a.grip.effort);
        }
        self.zombies.report_wounded();
    }
}

#[cfg(test)]
mod tests;
