//! What the bite of an infected leaves behind. Each bite puts in a dose; the load of the host grows on
//! its own from there, until the host turns. Whoever dies with it in the blood gets up again.
//!
//! The load `v` is the share of the body that the infection has taken. It grows with what is already
//! infected and with what is left to infect, `dv/dt = GROWTH * v * (1 - v)`, and below `CLEAR` the body
//! wins on its own. More bites, or a deeper one, only mean starting further along the same curve.

use glam::{Vec2, Vec3};
use std::fmt::Write as _;
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;

use super::allies::Vital;
use super::models::terrain_height;
use super::sound::bank::Sfx;
use super::Game;

/// Load that a bite leaves per point of damage: deep wounds carry more.
const DOSE: f32 = 0.005;
/// Per second. One bite of a common infected takes about two minutes.
const GROWTH: f32 = 0.045;
const CLEAR: f32 = 0.01;
/// The host turns.
pub const TURN: f32 = 0.95;
/// Fever starts here, and at the end it takes this share of the speed.
const FEVER: f32 = 0.40;
const WEAKNESS: f32 = 0.35;
/// What is left of the load after using these, and what a medic removes per second.
pub const MEDKIT: f32 = 0.04;
pub const BANDAGE: f32 = 0.60;
const CARE: f32 = 0.50;
/// Seconds on the ground before a body gets up.
pub const RISE: f32 = 6.0;
/// Bodies waiting to get up at once.
const RISERS: usize = 32;

/// The load after `dt` seconds: the exact solution, so that the step does not matter.
pub fn grow(v: f32, dt: f32) -> f32 {
    if v <= 0.0 {
        0.0
    } else if v < CLEAR {
        let left = v * (-GROWTH * dt).exp();
        if left < CLEAR * 0.2 { 0.0 } else { left }
    } else {
        let e = (GROWTH * dt).exp();
        (v * e / (1.0 + v * (e - 1.0))).min(1.0)
    }
}

/// Seconds until a host with load `v` turns, if nobody treats it.
pub fn left(v: f32) -> Option<f32> {
    (v >= CLEAR).then(|| if v >= TURN { 0.0 } else { (TURN * (1.0 - v) / (v * (1.0 - TURN))).ln() / GROWTH })
}

pub fn bitten(v: f32, damage: f32) -> f32 {
    (v + damage * DOSE).min(1.0)
}

/// In the hands of a medic or in an infirmary.
pub fn cared(v: f32, dt: f32) -> f32 {
    v * (-CARE * dt).exp()
}

/// Share of the speed that is left to somebody with load `v`.
pub fn pace(v: f32) -> f32 {
    1.0 - WEAKNESS * ((v - FEVER) / (TURN - FEVER)).clamp(0.0, 1.0)
}

/// Whose body it is that will get up.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Body {
    Civilian,
    Passerby,
    Hand,
}

#[derive(Copy, Clone, Debug)]
struct Riser {
    at: Vec2,
    body: Body,
    left: f32,
}

#[derive(Debug)]
pub struct Infection {
    risers: Vec<Riser>,
    /// Bodies that got up since the last reset.
    pub risen: u32,
}

impl Default for Infection {
    fn default() -> Self {
        Self { risers: Vec::with_capacity(RISERS), risen: 0 }
    }
}

impl Infection {
    pub fn reset(&mut self) {
        self.risers.clear();
        self.risen = 0;
    }

    /// Somebody that an infected killed at `at`.
    pub fn claim(&mut self, at: Vec2, body: Body) {
        if self.risers.len() < RISERS {
            // Not all of them at once
            let left = RISE * (0.8 + 0.4 * (at.x * 7.31 + at.y * 3.17).sin().abs());
            self.risers.push(Riser { at, body, left });
        }
    }

    pub fn waiting(&self) -> usize {
        self.risers.len()
    }
}

impl Game {
    /// After the bites: loads grow, hosts turn and bodies get up.
    pub(super) fn update_infection(&mut self, dt: f32) {
        if !self.menu.threat.infection {
            self.infection.risers.clear();
            self.player.load = 0.0;
            self.allies.allies.iter_mut().for_each(|a| a.load = 0.0);
            return;
        }
        if self.player.alive {
            self.player.load = if self.god_mode { 0.0 } else { grow(self.player.load, dt) };
            if self.player.load >= TURN {
                self.player.take_damage(f32::INFINITY);
                self.sound.play(Sfx::ZombieDeath, self.player.eye_world_pos());
                self.camera.add_shake(0.85, 0.22);
            }
        }
        for i in 0..self.allies.allies.len() {
            let a = &mut self.allies.allies[i];
            if a.load <= 0.0 {
                continue;
            }
            match a.vital {
                Vital::Dead(t) if t <= super::allies::CORPSE_TIME - RISE => {
                    let (at, lift) = (a.pos, a.lift);
                    // The body goes: the one that gets up takes its place.
                    (a.vital, a.load) = (Vital::Dead(0.0), 0.0);
                    self.raise(at, lift, true);
                }
                Vital::Dead(_) => {}
                _ => {
                    a.load = grow(a.load, dt);
                    // On board of a vehicle it holds on until it gets off.
                    if a.load >= TURN && a.seat.is_none() && a.climbing.is_none() {
                        a.succumb();
                        let at = a.feet() + Vec3::Y * 1.1;
                        self.sound.play(Sfx::Hurt, at);
                    }
                }
            }
        }
        let mut k = 0;
        while k < self.infection.risers.len() {
            self.infection.risers[k].left -= dt;
            if self.infection.risers[k].left > 0.0 {
                k += 1;
                continue;
            }
            let r = self.infection.risers.swap_remove(k);
            // Without its body, because it was left behind or cleared away, nobody gets up.
            let there = match r.body {
                Body::Civilian => self.civilians.take_body(r.at),
                Body::Passerby => self.crowd.take_body(r.at),
                Body::Hand => self.crew.take_body(r.at),
            };
            if there {
                self.raise(r.at, 0.0, false);
            }
        }
    }

    fn raise(&mut self, at: Vec2, lift: f32, trained: bool) {
        self.zombies.rise(at, lift, trained);
        self.infection.risen += 1;
        let p = Vec3::new(at.x, terrain_height(at.x, at.y) + lift + 0.6, at.y);
        self.effects.spawn_human_blood(p, Vec2::Y, false);
        self.sound.play(Sfx::ZombieIdle, p);
    }

    pub(super) fn render_infection_hud(&self, renderer: &mut Renderer) {
        let v = self.player.load;
        if v <= 0.0 {
            return;
        }
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        let (h, w) = (0.0155, 0.0155 * 0.72 / aspect);
        let sick = v >= FEVER;
        let color = if sick { [1.0, 0.42, 0.16, 0.96] } else { [0.78, 0.92, 0.30, 0.94] };
        let mut text = StackText::<64>::new();
        let _ = match left(v) {
            _ if !self.player.alive => write!(text, "THE INFECTION TOOK YOU"),
            Some(s) => write!(text, "{} {:.0}%   {:.0} S   USE A MEDKIT", if sick { "FEVER" } else { "INFECTED" }, v * 100.0, s),
            None => write!(text, "INFECTION RECEDING"),
        };
        draw_text_centered(renderer, text.as_str(), 0.5, 0.735, w, h, color);
        let bar = 0.12;
        renderer.submit_hud_rect(0.5 - bar * 0.5, 0.762, bar, 0.005, [0.04, 0.05, 0.05, 0.7]);
        renderer.submit_hud_rect(0.5 - bar * 0.5, 0.762, bar * v.min(1.0), 0.005, color);
        // Feverish edges of the view
        let edge = (v - FEVER).max(0.0) * 0.45;
        if edge > 0.0 {
            for k in 0..4 {
                let (d, tint) = (0.012 * (k + 1) as f32, [0.30, 0.42, 0.06, edge * 0.30]);
                renderer.submit_hud_rect(0.0, 0.0, d, 1.0, tint);
                renderer.submit_hud_rect(1.0 - d, 0.0, d, 1.0, tint);
            }
        }
    }

    pub fn report_infection(&self) {
        println!("[console] infection {} player={:.2} waiting={} risen={}", if self.menu.threat.infection { "on" } else { "off" }, self.player.load, self.infection.waiting(), self.infection.risen);
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| a.load > 0.0) {
            println!("[console]   ally {i} load={:.2} {:?}", a.load, a.vital);
        }
    }
}

#[cfg(test)]
#[path = "infection/tests.rs"]
mod tests;
