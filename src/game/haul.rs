//! What the player lifts, carries, throws and drags, by weight: crates, drums and bodies.
//!
//! E in first person, or Y in any view. A tap lifts a thing or drags a body by the vest, which leaves
//! a hand for the pistol; holding the key slings the body over a shoulder.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::StackText;
use wiel_engine::renderer::Renderer;

use crate::game::allies::rescue::{self, Carrier};
use crate::game::player::Player;
use crate::game::soldier::Hauling;
use crate::game::sound::bank::Sfx;
use crate::game::world::loose::{Grip, Loose};
use crate::game::zombie::bodies::Held;
use crate::game::Game;

/// Kilograms that two arms lift off the ground.
pub const LIFT: f32 = 45.0;
/// Kilograms that fit over a shoulder, and that can be dragged.
pub const SLING: f32 = 125.0;
pub const DRAG: f32 = 175.0;
/// Seconds with the key down that tell slinging from dragging.
const TAP: f32 = 0.35;
const HEAVE: f32 = 0.80;
/// Reach to a body on the ground.
const STOOP: f32 = 1.5;
/// How far from the body something is within reach.
const REACH: f32 = 1.5;
/// Push of a throw, in newtons per second: a light thing leaves faster than a heavy one.
const IMPULSE: f32 = 230.0;
const THROW: (f32, f32) = (1.2, 16.0);
/// Times that push with a click and with the button down for as long as it helps.
const CHARGE: (f32, f32) = (0.35, 1.85);
/// Seconds with the button down when the throw starts to grow, and when it is whole.
const WIND_UP: (f32, f32) = (0.15, 0.90);
/// Joules of a blow for each point of damage.
const PER_DAMAGE: f32 = 20.0;
/// How far the blow of something against the floor is heard, for each m/s.
const KNOCK: f32 = 2.5;
/// Slower than this, what flies only pushes.
const HARMLESS: f32 = 3.0;
const NOTE: f32 = 1.8;

/// A body at hand, or in the hands.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Body {
    /// Entry of the list of hostiles.
    Foe(usize),
    /// Entry of the squad, alive or dead.
    Friend(usize),
}

#[derive(Default)]
pub struct Haul {
    /// Crate or drum in the hands.
    pub thing: Option<Loose>,
    /// Something left the place that the map gave it, and the paths know.
    pub moved: bool,
    was_down: bool,
    /// Seconds that the key has been down for a body. `None`: this press already did something.
    press: Option<f32>,
    /// The body in the hands is over a shoulder.
    slung: bool,
    /// Seconds that the button has been down for a throw.
    charge: Option<f32>,
    /// Times the usual strength, for the lab. 0 is one.
    pub strength: f32,
    /// The trigger waits until the button goes up: the click that throws does not shoot.
    spent: bool,
    note: &'static str,
    note_left: f32,
}

/// A weight as it is read: only light things need a decimal.
struct Kilos(f32);

impl std::fmt::Display for Kilos {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if self.0 < 10.0 { write!(f, "{:.1} KG", self.0) } else { write!(f, "{:.0} KG", self.0) }
    }
}

impl Haul {
    fn say(&mut self, note: &'static str) {
        (self.note, self.note_left) = (note, NOTE);
    }
}

/// How much of a throw there is after `t` seconds with the button down, from 0 to 1.
fn wound_up(t: f32) -> f32 {
    ((t - WIND_UP.0) / (WIND_UP.1 - WIND_UP.0)).clamp(0.0, 1.0)
}

/// Speed at which something of `mass` leaves the hands, with a throw `charge` from 0 to 1.
fn throw_speed(mass: f32, charge: f32) -> f32 {
    (IMPULSE * (CHARGE.0 + (CHARGE.1 - CHARGE.0) * charge) / mass).clamp(THROW.0, THROW.1)
}

/// Part of the speed left with `mass` in the arms.
fn load_factor(mass: f32) -> f32 {
    1.0 - 0.45 * (mass / LIFT).min(1.0)
}

/// The same with a body: dragging friction takes more than carrying.
fn body_factor(mass: f32, slung: bool) -> f32 {
    if slung { (0.62 * 85.0 / mass).clamp(0.40, 0.75) } else { (0.42 * 85.0 / mass).clamp(0.22, 0.55) }
}

impl Game {
    /// Whether the hands of the player are free to take things.
    fn can_haul(&self) -> bool {
        self.player.alive && !self.suit.on && self.player.aboard.is_none() && self.cabin.is_none() && self.player_climb.is_none() && !self.player.climbing() && !self.lab.wet() && self.gear.camera.is_none()
    }

    fn haul_key(&self) -> bool {
        // The panels of HOLLOW STATION use that key too.
        if self.hollow.near || self.vault.near {
            return false;
        }
        if self.lab.active {
            // Y is the ice of the lab, and E presses the button that is aimed at.
            return self.lab.desks.aimed.is_none() && self.input.is_key_down(KeyCode::KeyE);
        }
        // With the sights up, or against a wall, E leans.
        let e = self.camera.is_fps() && !self.player.leans(&self.input) && self.input.is_key_down(KeyCode::KeyE);
        e || self.input.is_key_down(KeyCode::KeyY)
    }

    /// Where the player looks, on the ground plane.
    pub(super) fn haul_ahead(&self) -> Vec2 {
        if self.camera.is_fps() { self.camera.forward_xz().normalize_or(self.player.forward_xz()) } else { self.player.forward_xz() }
    }

    fn thing_at_hand(&self) -> Option<Grip> {
        self.world.grip(self.player.world_pos(), self.haul_ahead(), self.player.radius + REACH)
    }

    /// The body in the hands of the player.
    fn body_held(&self) -> Option<Body> {
        self.zombies.held.map(|h| Body::Foe(h.index)).or_else(|| self.allies.in_hands().map(Body::Friend))
    }

    fn body_at_hand(&self) -> Option<(Body, f32)> {
        let feet = self.player.world_pos();
        let friend = self.allies.fallen_near(feet, STOOP).map(|(i, d)| (Body::Friend(i), d));
        let foe = self.zombies.body_near(feet, STOOP).map(|(i, d)| (Body::Foe(i), d));
        // The wounded come before the dead.
        friend.filter(|f| self.is_wounded(f.0)).or(match (friend, foe) {
            (Some(a), Some(b)) => Some(if a.1 < b.1 { a } else { b }),
            (a, b) => a.or(b),
        })
    }

    fn is_wounded(&self, b: Body) -> bool {
        matches!(b, Body::Friend(i) if self.allies.allies[i].wounded())
    }

    fn mass_of(&self, b: Body) -> f32 {
        match b {
            Body::Foe(i) => self.zombies.body_mass(i).unwrap_or(f32::INFINITY),
            Body::Friend(_) => rescue::MASS,
        }
    }

    fn body_name(&self, b: Body) -> &'static str {
        match b {
            Body::Friend(_) if self.is_wounded(b) => "WOUNDED",
            _ => "BODY",
        }
    }

    /// Takes, sets down and throws. Returns whether the hands are too busy to shoot.
    pub(super) fn update_haul(&mut self, dt: f32, may_throw: bool) -> bool {
        self.haul.note_left -= dt;
        self.haul.spent &= self.input.left_down;
        let treating = self.update_first_aid(dt);
        let down = self.haul_key();
        let was = std::mem::replace(&mut self.haul.was_down, down);
        if self.hollow.near {
            // The key that works at a panel has to come up before it takes something
            self.haul.was_down = self.input.is_key_down(KeyCode::KeyE);
        }
        if !self.can_haul() {
            self.set_down();
            self.haul.press = None;
        } else {
            self.work_key(dt, down, down && !was);
        }
        self.wind_up(dt, may_throw);
        let feet = self.player.world_pos().y;
        (self.player.haul_pace, self.player.haul) = if let Some(t) = &self.haul.thing {
            (load_factor(t.mass), Some(Hauling::Load(self.held_place(t).y + t.half().y - feet)))
        } else if let Some(b) = self.body_held() {
            (body_factor(self.mass_of(b), self.haul.slung), Some(if self.haul.slung { Hauling::Shoulder } else { Hauling::Drag }))
        } else {
            (1.0, None)
        };
        self.fly_loose(dt);
        self.fly_body();
        // The hand that drags leaves the other one for a sidearm.
        let busy = match self.player.haul {
            Some(Hauling::Drag) => !self.player.inventory.active.is_handgun(),
            other => other.is_some(),
        };
        if busy && self.input.left_just_pressed && self.player.haul == Some(Hauling::Drag) {
            self.haul.say("ONLY THE PISTOL FIRES WITH ONE HAND");
        }
        busy || treating || self.haul.spent
    }

    /// A click tosses what the hands hold; with the button down, the throw grows until it goes up.
    fn wind_up(&mut self, dt: f32, may_throw: bool) {
        let ready = may_throw && (self.haul.thing.is_some() || self.haul.slung && self.body_held().is_some_and(|b| !self.is_wounded(b)));
        if !ready {
            self.haul.charge = None;
        } else if self.input.left_just_pressed {
            self.haul.charge = Some(0.0);
        }
        let Some(t) = self.haul.charge else { return };
        if self.input.left_down {
            self.haul.charge = Some(t + dt);
        } else {
            self.haul.charge = None;
            self.throw(wound_up(t));
        }
    }

    fn work_key(&mut self, dt: f32, down: bool, pressed: bool) {
        let held = self.body_held();
        if pressed {
            if self.haul.thing.is_some() {
                return self.set_down();
            }
            let body = self.body_at_hand();
            let thing = self.thing_at_hand();
            let feet = self.player.world_pos();
            let closer = |g: &Grip| body.is_none_or(|b| Vec2::new(g.at.x - feet.x, g.at.z - feet.z).length() - 0.8 < b.1);
            if held.is_none() && !body.is_some_and(|b| self.is_wounded(b.0)) && thing.as_ref().is_some_and(closer) {
                return self.take_thing();
            }
            self.haul.press = (held.is_some() || body.is_some()).then_some(0.0);
        }
        let Some(t) = self.haul.press else { return };
        if down {
            self.haul.press = Some(t + dt);
            if t + dt >= HEAVE {
                self.haul.press = None;
                if !(held.is_some() && self.haul.slung) {
                    self.take_body(true);
                }
            }
        } else {
            self.haul.press = None;
            if t > TAP && !(held.is_some() && self.haul.slung) {
                self.haul.say("HOLD THE KEY TO CARRY IT");
            } else if held.is_some() {
                self.hand_over();
            } else {
                self.take_body(false);
            }
        }
    }

    /// Takes hold of the body at hand, or puts the one it drags over the shoulder.
    fn take_body(&mut self, sling: bool) {
        let Some(b) = self.body_held().or_else(|| self.body_at_hand().map(|b| b.0)) else { return };
        let mass = self.mass_of(b);
        if mass > if sling { SLING } else { DRAG } {
            return self.haul.say(if sling { "TOO HEAVY TO CARRY" } else { "TOO HEAVY TO DRAG" });
        }
        match b {
            Body::Friend(i) => self.allies.hold(i, Carrier::Player),
            Body::Foe(index) => self.zombies.held = Some(Held { index, slung: None, unseen: false }),
        }
        self.haul.slung = sling;
        self.player.reload_timer = 0.0;
        self.sound.play(Sfx::StepDirt, self.player.world_pos());
    }

    /// Keeps the body in the hands with the player, once they have moved.
    pub(super) fn bring_body(&mut self) {
        let Some(b) = self.body_held() else { return };
        let (feet, yaw) = (self.player.world_pos(), self.player.yaw);
        match b {
            Body::Friend(i) => {
                let before = self.allies.allies.get(i).map(|a| a.pos);
                self.allies.bring(i, feet, yaw, self.haul.slung, self.haul.slung && self.through_eyes(), &self.world);
                if !self.haul.slung {
                    if let (Some(was), Some(ally)) = (before, self.allies.allies.get(i)) {
                        let moved = ally.pos - was;
                        if moved.length_squared() > 0.002 {
                            self.gore.stain_drag(ally.feet(), moved, super::effects::BloodKind::Human);
                        }
                    }
                }
            }
            Body::Foe(_) if self.haul.slung => self.zombies.sling_body(feet, yaw, self.through_eyes()),
            Body::Foe(_) => {
                let before = self.zombies.held_drag_info();
                self.zombies.drag_body(feet, &self.world);
                if let (Some((was, _)), Some((now, kind))) = (before, self.zombies.held_drag_info()) {
                    let moved = Vec2::new(now.x - was.x, now.z - was.z);
                    if moved.length_squared() > 0.002 {
                        self.gore.stain_drag(now, moved, kind);
                    }
                }
            }
        }
    }

    fn take_thing(&mut self) {
        let Some(g) = self.thing_at_hand() else { return };
        if g.mass > LIFT {
            return self.haul.say("TOO HEAVY TO LIFT");
        }
        if self.world.is_loaded(&g) {
            return self.haul.say("SOMETHING RESTS ON IT");
        }
        let Some(thing) = self.world.lift(&g) else { return };
        let half = thing.reach();
        self.touch_ground(Vec2::new(g.at.x, g.at.z) - half, Vec2::new(g.at.x, g.at.z) + half);
        self.sound.play(Sfx::StepHard, g.at);
        (self.haul.thing, self.haul.moved) = (Some(thing), true);
        self.player.reload_timer = 0.0;
    }

    /// The paths and the cached shadows of a place where something came or went.
    fn touch_ground(&mut self, lo: Vec2, hi: Vec2) {
        self.nav.touch(&self.world, lo, hi);
        self.world.changes.note(lo, hi);
        self.world_changed = true;
    }

    /// Bottom of what the player holds: in front, at the height of the view, and never inside a wall.
    pub(super) fn held_place(&self, t: &Loose) -> Vec3 {
        let (eye, feet) = (self.player.eye_world_pos(), self.player.world_pos());
        let ahead = self.haul_ahead();
        let ahead = Vec3::new(ahead.x, 0.0, ahead.y);
        let far = self.player.radius + t.reach() + 0.12;
        let pitch = if self.camera.is_fps() { self.camera.fps_forward().y } else { 0.0 };
        let middle = (eye.y - 0.62 + pitch * far * 0.8).max(feet.y + t.half().y + 0.08);
        let from = Vec3::new(feet.x, middle, feet.z);
        let room = self.world.trace(from, ahead, far + t.reach()).map_or(far, |(d, _)| (d - t.reach()).clamp(0.1, far));
        from + ahead * room - Vec3::Y * t.half().y
    }

    /// Sets down what the hands hold.
    pub(super) fn set_down(&mut self) {
        if self.body_held().is_some() {
            return self.leave_body(Vec3::ZERO);
        }
        let Some(mut t) = self.haul.thing.take() else { return };
        (t.pos, t.yaw) = (self.held_place(&t), self.player.yaw);
        let v = self.player.velocity * 0.5;
        t.launch(Vec3::new(v.x, 0.0, v.y));
        self.world.release(t);
    }

    /// Loads a wounded in the medical vehicle at hand, or lays them down.
    fn hand_over(&mut self) {
        if let (Some(b @ Body::Friend(i)), Some(bed)) = (self.body_held(), self.bed_at_hand()) {
            if self.is_wounded(b) && self.load_wounded(i, bed) {
                self.haul.slung = false;
                self.cheer_load();
                return;
            }
        }
        self.set_down();
    }

    /// Lets go of a body, which leaves the shoulder at `vel`.
    fn leave_body(&mut self, vel: Vec3) {
        self.haul.slung = false;
        match self.body_held() {
            Some(Body::Foe(_)) => self.zombies.release_body(vel),
            Some(Body::Friend(i)) => self.allies.release(i, vel),
            None => {}
        }
    }

    fn throw(&mut self, charge: f32) {
        let strength = if self.haul.strength > 0.0 { self.haul.strength } else { 1.0 };
        if let Some(b) = self.body_held() {
            let v = self.player.velocity;
            self.leave_body(self.throw_dir() * throw_speed(self.mass_of(b) / strength, charge) + Vec3::new(v.x, 0.0, v.y));
            self.haul.spent = true;
            self.sound.swing(self.player.eye_world_pos());
            return;
        }
        let Some(mut t) = self.haul.thing.take() else { return };
        (t.pos, t.yaw) = (self.held_place(&t), self.player.yaw);
        let speed = throw_speed(t.mass / strength, charge);
        let v = self.player.velocity;
        t.launch(self.throw_dir() * speed + Vec3::new(v.x, 0.0, v.y));
        self.world.release(t);
        self.haul.spent = true;
        self.sound.swing(self.player.eye_world_pos());
        self.camera.add_shake(0.10 * charge, 0.08);
    }

    /// The throw of somebody who held the button for some `seconds`, for the console.
    pub(super) fn throw_now(&mut self, seconds: f32) {
        if self.haul.thing.is_some() || self.haul.slung {
            self.throw(wound_up(seconds));
        }
    }

    fn throw_dir(&self) -> Vec3 {
        if self.camera.is_fps() {
            return (self.camera.fps_forward() + Vec3::Y * 0.18).normalize();
        }
        let a = self.player.forward_xz();
        Vec3::new(a.x, 0.32, a.y).normalize()
    }

    /// What was let go falls, sounds and hits whoever is in the way.
    fn fly_loose(&mut self, dt: f32) {
        if self.world.loose.iter().all(Loose::is_still) {
            return;
        }
        let (sound, nav) = (&mut self.sound, &mut self.nav);
        let mut stopped = [(Vec2::ZERO, Vec2::ZERO); 4];
        let mut n = 0;
        let mut loudest: Option<(Vec3, f32)> = None;
        self.world.tumble(
            dt,
            |k| {
                if k.speed > 1.6 {
                    if loudest.is_none_or(|l| k.speed > l.1) {
                        loudest = Some((k.at, k.speed));
                    }
                    sound.play(if k.wood { Sfx::HitWood } else { Sfx::HitMetal }, k.at);
                }
            },
            |lo, hi| {
                stopped[n % 4] = (lo, hi);
                n += 1;
            },
        );
        for (lo, hi) in &stopped[..n.min(4)] {
            nav.touch(&self.world, *lo, *hi);
            self.world.changes.note(*lo, *hi);
        }
        self.world_changed |= n > 0;
        if let Some((at, speed)) = loudest {
            // A can thrown to a corner takes a sentry there.
            self.noise(at, (KNOCK * speed).min(25.0));
        }
        for i in 0..self.world.loose.len() {
            let l = &self.world.loose[i];
            let v = Vec2::new(l.vel.x, l.vel.z);
            if !l.armed || v.length() < HARMLESS {
                continue;
            }
            let (at, reach, mass) = (l.pos, l.reach(), l.mass * l.hardness());
            let p = Vec2::new(at.x, at.z);
            let struck = self.zombies.find_nearest_alive(p, reach + 3.0).is_some_and(|z| self.zombies.gap(z, p) < reach + 0.1 && self.zombies.level_with(z, at.y));
            if struck {
                self.crush(at, v, reach, mass);
                let l = &mut self.world.loose[i];
                l.vel = Vec3::new(l.vel.x * -0.15, l.vel.y, l.vel.z * -0.15);
                l.armed = false;
            }
        }
    }

    /// The body in the air knocks down whoever it meets.
    fn fly_body(&mut self) {
        let friend = self.allies.body_in_flight().map(|(at, v)| (at, v, rescue::MASS));
        let Some((at, vel, mass)) = self.zombies.body_in_flight().or(friend) else { return };
        let (v, p) = (Vec2::new(vel.x, vel.z), Vec2::new(at.x, at.z));
        if v.length() < 2.0 || !self.zombies.find_nearest_alive(p, 3.5).is_some_and(|z| self.zombies.gap(z, p) < 0.8 && self.zombies.level_with(z, at.y)) {
            return;
        }
        self.crush(at, v, 0.8, mass);
        self.zombies.stop_body();
        self.allies.stop_body();
    }

    /// Something of `mass` that goes at `v` hits whoever it meets, as hard as its energy says.
    pub(super) fn crush(&mut self, at: Vec3, v: Vec2, reach: f32, mass: f32) {
        let dir = v.normalize_or(Vec2::Y);
        let from = at - Vec3::new(dir.x, 0.0, dir.y) * reach;
        let damage = 0.5 * mass * v.length_squared() / PER_DAMAGE * self.player.damage_multiplier();
        self.strike(from, dir, reach * 2.0 + 0.2, damage);
    }

    pub(super) fn render_haul(&self, renderer: &mut Renderer) {
        if let Some(t) = &self.haul.thing {
            let mut held = t.clone();
            (held.pos, held.yaw) = (self.held_place(t), self.player.yaw);
            held.submit(renderer);
        }
    }

    pub(super) fn render_haul_hud(&self, renderer: &mut Renderer) {
        if let Some(t) = self.haul.charge {
            crate::game::ui::bar(renderer, [0.44, 0.672, 0.12, 0.012], wound_up(t), [1.0, 0.72, 0.30, 0.96]);
        }
        let mut line = |text: &str, y: f32, color: [f32; 4]| {
            crate::game::ui::notice(renderer, text, y, 0.0175, color);
        };
        if self.haul.note_left > 0.0 {
            line(self.haul.note, 0.655, [0.98, 0.66, 0.36, 0.96]);
        }
        if !self.can_haul() {
            return;
        }
        let key = if self.camera.is_fps() || self.lab.active { "E" } else { "Y" };
        let mut text = StackText::<80>::new();
        if let Some(t) = &self.haul.thing {
            let _ = write!(text, "CLICK: TOSS   HOLD: THROW THE {}   {key}: SET IT DOWN   {}", t.name(), Kilos(t.mass));
        } else if let Some(b) = self.body_held().filter(|b| self.is_wounded(*b)) {
            let _ = match (self.bed_at_hand(), self.haul.slung) {
                (Some(_), _) => write!(text, "{key}: LOAD THE {} IN THE VEHICLE", self.body_name(b)),
                (_, true) => write!(text, "{key}: LAY THE WOUNDED DOWN"),
                _ => write!(text, "{key}: LET GO   HOLD {key}: CARRY"),
            };
        } else if self.body_held().is_some() {
            let _ = if self.haul.slung { write!(text, "CLICK: TOSS   HOLD: THROW THE BODY   {key}: SET IT DOWN") } else { write!(text, "{key}: LET GO   HOLD {key}: CARRY") };
        } else if !self.camera.is_command() {
            let thing = self.thing_at_hand();
            let body = self.body_at_hand().map(|b| b.0);
            let _ = match (thing, body) {
                (_, Some(b)) => {
                    let (name, mass) = (self.body_name(b), self.mass_of(b));
                    if mass > DRAG { write!(text, "{name}: {mass:.0} KG   TOO HEAVY") } else if mass > SLING { write!(text, "{key}: DRAG THE {name}   {mass:.0} KG") } else { write!(text, "{key}: DRAG THE {name}   HOLD: CARRY   {mass:.0} KG") }
                }
                (Some(g), _) if g.mass > LIFT => write!(text, "{}: {:.0} KG   TOO HEAVY", g.name, g.mass),
                (Some(g), _) => write!(text, "{key}: LIFT THE {}   {}", g.name, Kilos(g.mass)),
                _ => Ok(()),
            };
        }
        if !text.as_str().is_empty() {
            line(text.as_str(), 0.695, [0.70, 0.90, 1.0, 0.96]);
        }
    }
}

impl Player {
    /// The hands have something else to do than to use a weapon or a grenade.
    pub fn hands_full(&self) -> bool {
        matches!(self.haul, Some(Hauling::Load(_) | Hauling::Shoulder))
    }
}

#[cfg(test)]
pub(super) mod tests;
