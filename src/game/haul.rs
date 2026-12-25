//! What the player lifts, carries, throws and drags: crates and drums, by weight.
//!
//! E in first person, or Y in any view. The hands are busy meanwhile: nobody shoots with a crate in them.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text_centered, measure_width, StackText};
use wiel_engine::renderer::Renderer;

use crate::game::player::Player;
use crate::game::soldier::Hauling;
use crate::game::sound::bank::Sfx;
use crate::game::world::loose::{Grip, Loose};
use crate::game::Game;

/// Kilograms that two arms lift off the ground.
pub const LIFT: f32 = 45.0;
/// How far from the body something is within reach.
const REACH: f32 = 1.5;
/// Push of a throw, in newtons per second: a light thing leaves faster than a heavy one.
const IMPULSE: f32 = 230.0;
const THROW: (f32, f32) = (2.5, 11.0);
/// Joules of a blow for each point of damage.
const PER_DAMAGE: f32 = 20.0;
/// Slower than this, what flies only pushes.
const HARMLESS: f32 = 3.0;
const NOTE: f32 = 1.8;

#[derive(Default)]
pub struct Haul {
    /// Crate or drum in the hands.
    pub thing: Option<Loose>,
    /// Something left the place that the map gave it, and the paths know.
    pub moved: bool,
    was_down: bool,
    /// The trigger waits until the button goes up: the click that throws does not shoot.
    spent: bool,
    note: &'static str,
    note_left: f32,
}

impl Haul {
    fn say(&mut self, note: &'static str) {
        (self.note, self.note_left) = (note, NOTE);
    }
}

/// Speed at which something of `mass` leaves the hands.
fn throw_speed(mass: f32) -> f32 {
    (IMPULSE / mass).clamp(THROW.0, THROW.1)
}

/// Part of the speed left with `mass` in the arms.
fn load_factor(mass: f32) -> f32 {
    1.0 - 0.45 * (mass / LIFT).min(1.0)
}

impl Game {
    /// Whether the hands of the player are free to take things.
    fn can_haul(&self) -> bool {
        self.player.alive && self.player.aboard.is_none() && self.cabin.is_none() && self.player_climb.is_none() && !self.player.climbing() && !self.lab.active && self.gear.camera.is_none()
    }

    fn haul_key(&self) -> bool {
        let e = self.camera.is_fps() && !self.player.scoped() && self.input.is_key_down(KeyCode::KeyE);
        e || self.input.is_key_down(KeyCode::KeyY)
    }

    /// Where the player looks, on the ground plane.
    fn haul_ahead(&self) -> Vec2 {
        if self.camera.is_fps() { self.camera.forward_xz().normalize_or(self.player.forward_xz()) } else { self.player.forward_xz() }
    }

    fn thing_at_hand(&self) -> Option<Grip> {
        self.world.grip(self.player.world_pos(), self.haul_ahead(), self.player.radius + REACH)
    }

    /// Takes, sets down and throws. Returns whether the hands are too busy to shoot.
    pub(super) fn update_haul(&mut self, dt: f32, may_throw: bool) -> bool {
        self.haul.note_left -= dt;
        self.haul.spent &= self.input.left_down;
        let down = self.haul_key();
        let was = std::mem::replace(&mut self.haul.was_down, down);
        let pressed = down && !was;
        if !self.can_haul() {
            self.set_down();
        } else if pressed {
            if self.haul.thing.is_some() {
                self.set_down();
            } else {
                self.take_thing();
            }
        } else if may_throw && self.input.left_just_pressed && self.haul.thing.is_some() {
            self.throw();
        }
        let feet = self.player.world_pos().y;
        (self.player.load, self.player.haul) = match &self.haul.thing {
            Some(t) => (load_factor(t.mass), Some(Hauling::Load(self.held_place(t).y + t.half().y - feet))),
            None => (1.0, None),
        };
        self.fly_loose(dt);
        self.haul.thing.is_some() || self.haul.spent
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
        self.world_changed = true;
    }

    /// Bottom of what the player holds: in front, at the height of the view, and never inside a wall.
    fn held_place(&self, t: &Loose) -> Vec3 {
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
        let Some(mut t) = self.haul.thing.take() else { return };
        (t.pos, t.yaw) = (self.held_place(&t), self.player.yaw);
        let v = self.player.velocity * 0.5;
        t.launch(Vec3::new(v.x, 0.0, v.y));
        self.world.release(t);
    }

    fn throw(&mut self) {
        let Some(mut t) = self.haul.thing.take() else { return };
        (t.pos, t.yaw) = (self.held_place(&t), self.player.yaw);
        let speed = throw_speed(t.mass);
        let v = self.player.velocity;
        t.launch(self.throw_dir() * speed + Vec3::new(v.x, 0.0, v.y));
        self.world.release(t);
        self.haul.spent = true;
        self.sound.swing(self.player.eye_world_pos());
        self.camera.add_shake(0.10, 0.08);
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
        self.world.tumble(
            dt,
            |k| {
                if k.speed > 1.6 {
                    sound.play(if k.wood { Sfx::HitWall } else { Sfx::HitMetal }, k.at);
                }
            },
            |lo, hi| {
                stopped[n % 4] = (lo, hi);
                n += 1;
            },
        );
        for (lo, hi) in &stopped[..n.min(4)] {
            nav.touch(&self.world, *lo, *hi);
        }
        self.world_changed |= n > 0;
        for i in 0..self.world.loose.len() {
            let l = &self.world.loose[i];
            let v = Vec2::new(l.vel.x, l.vel.z);
            if !l.armed || v.length() < HARMLESS {
                continue;
            }
            let (at, reach, mass) = (l.pos, l.reach(), l.mass);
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
        let mut line = |text: &str, y: f32, color: [f32; 4]| {
            let w = measure_width(text, 0.0072) + 0.03;
            renderer.submit_hud_rect(0.5 - w * 0.5, y, w, 0.034, [0.03, 0.05, 0.05, 0.62]);
            draw_text_centered(renderer, text, 0.5, y + 0.0085, 0.0072, 0.018, color);
        };
        if self.haul.note_left > 0.0 {
            line(self.haul.note, 0.655, [0.98, 0.66, 0.36, 0.96]);
        }
        if !self.can_haul() {
            return;
        }
        let key = if self.camera.is_fps() { "E" } else { "Y" };
        let mut text = StackText::<80>::new();
        if let Some(t) = &self.haul.thing {
            let _ = write!(text, "CLICK: THROW THE {}   {key}: SET IT DOWN   {:.0} KG", t.name(), t.mass);
        } else if let Some(g) = self.thing_at_hand().filter(|_| !self.camera.is_command()) {
            let _ = if g.mass > LIFT { write!(text, "{}: {:.0} KG, TOO HEAVY", g.name, g.mass) } else { write!(text, "{key}: LIFT THE {}   {:.0} KG", g.name, g.mass) };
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
mod tests;
