//! The people inside the buildings of BIG CITY: bars, discos, police station, hospital and mall. Where each one is comes with the floor
//! (`models/rooms.rs`); here they get their looks, dance to the beat and hide from shots.

use std::f32::consts::{PI, TAU};

use glam::Vec2;
use rand::rngs::StdRng;
use rand::SeedableRng;
use wiel_engine::renderer::Renderer;

use super::crowd::{dress, empty_handed};
use super::models::rooms::{Act, Role, Spot, Venue, SPOTS_MAX};
use super::soldier::{self, Hair, Look, SoldierPose};
use super::Game;
use super::gait;

/// Seconds that a scare lasts, and how fast it comes.
const SCARE: f32 = 9.0;
const FRIGHT: f32 = 5.0;
/// Meters per second of whoever walks around, and seconds they stop at each end.
const PACE: f32 = 1.15;
const REST: f32 = 2.5;

/// Clothes of whoever works, or is kept, in a building.
fn clothes(role: Role, seed: u32) -> Look {
    let look = dress(&mut StdRng::seed_from_u64(seed as u64));
    let c = |r: f32, g: f32, b: f32| [r, g, b, 1.0];
    let teal = c(0.06, 0.30, 0.32);
    let gown = c(0.42, 0.56, 0.60);
    match role {
        Role::Guest => look,
        Role::Officer => Look { shirt: c(0.05, 0.09, 0.22), trousers: c(0.025, 0.035, 0.08), cut: if seed % 3 == 0 { look.cut } else { Hair::Cap }, coat: false, sleeves: seed % 2 == 0, ..look },
        Role::Inmate => Look { shirt: c(0.78, 0.26, 0.03), trousers: c(0.74, 0.24, 0.03), coat: false, sleeves: false, cut: if look.cut == Hair::Cap { Hair::Short } else { look.cut }, ..look },
        Role::Doctor => Look { shirt: c(0.80, 0.82, 0.82), trousers: teal, coat: true, sleeves: true, cut: if look.cut == Hair::Cap { Hair::Short } else { look.cut }, ..look },
        Role::Nurse => Look { shirt: teal, trousers: teal, coat: false, sleeves: false, cut: if look.cut == Hair::Cap { Hair::Long } else { look.cut }, ..look },
        Role::Soldier => {
            // Some of them without the jacket
            let green = c(0.115, 0.125, 0.065);
            let shirt = if seed % 3 == 0 { c(0.30, 0.25, 0.15) } else { green };
            Look { shirt, trousers: green, coat: false, sleeves: seed % 3 != 0, cut: if seed % 4 == 1 { Hair::Cap } else if look.cut == Hair::Long { Hair::Long } else { Hair::Short }, ..look }
        }
        Role::Cook => Look { shirt: c(0.78, 0.78, 0.75), trousers: c(0.10, 0.11, 0.07), coat: false, sleeves: true, cut: Hair::Short, ..look },
        Role::Patient => Look { shirt: gown, trousers: gown, coat: false, sleeves: false, cut: if look.cut == Hair::Cap { Hair::None } else { look.cut }, ..look },
    }
}

struct Guest {
    moves: crate::game::clip::Moves,
    spot: Spot,
    look: Look,
    /// 0 calm, 1 on the floor with the arms over the head.
    fear: f32,
    /// Seconds of its walk so far.
    walked: f32,
}

pub struct Company {
    /// Building and floor of these people.
    at: Option<(usize, usize)>,
    guests: Vec<Guest>,
    tempo: f32,
    clock: f32,
    scared: f32,
}

impl Default for Company {
    fn default() -> Self {
        Self { at: None, guests: Vec::with_capacity(SPOTS_MAX * 3), tempo: Venue::Bar.tempo(), clock: 0.0, scared: 0.0 }
    }
}

impl Company {
    pub fn count(&self) -> usize {
        self.guests.len()
    }

    #[cfg(test)]
    pub fn dancing(&self) -> usize {
        self.guests.iter().filter(|g| matches!(g.spot.act, Act::Dance | Act::Mix)).count()
    }

    /// How scared the most scared one is.
    #[cfg(test)]
    pub fn fear(&self) -> f32 {
        self.guests.iter().fold(0.0, |a, g| a.max(g.fear))
    }

    fn pose(&self, g: &Guest) -> SoldierPose {
        let s = &g.spot;
        // Half a turn per beat: the feet land on it. Nobody is exactly on time.
        let late = (s.seed % 97) as f32 / 97.0;
        let beat = (self.clock * self.tempo - late * 0.10) * PI;
        let (wave, bounce) = (beat.sin(), beat.sin().abs());
        let calm = 1.0 - g.fear;
        let mut p = SoldierPose { ground: s.at, phase: beat, ..empty_handed(s.yaw, 0.0) };
        match s.act {
            Act::Dance => match s.seed % 5 {
                // From side to side
                0 => (p.stride, p.tilt, p.unarmed) = (0.18, wave * 0.35, Some(0.30 + 0.12 * wave)),
                // Hands up
                1 => (p.crouch, p.tilt, p.unarmed) = (0.16 * bounce, wave * 0.25, Some(0.92 + 0.08 * (beat * 2.0).sin())),
                // Turning the hips
                2 => (p.crouch, p.yaw, p.unarmed) = (0.10 + 0.10 * bounce, s.yaw + 0.55 * wave, Some(0.42)),
                // Around
                3 => (p.stride, p.yaw, p.unarmed) = (0.18, s.yaw + (beat * 0.25) % TAU, Some(0.62 + 0.25 * wave)),
                // Head and shoulders only
                _ => (p.crouch, p.lean, p.unarmed) = (0.08 * bounce, 0.10 * wave, Some(0.18)),
            },
            Act::Mix => (p.crouch, p.lean, p.unarmed) = (0.07 * bounce, 0.16 + 0.05 * wave, Some(0.38 + 0.08 * wave)),
            Act::Stand => {
                let slow = (self.clock * 0.6 + late * TAU).sin();
                (p.yaw, p.unarmed) = (s.yaw + slow * 0.25, Some(0.16 + 0.10 * slow.max(0.0)));
            }
            Act::Sit => p.seated = true,
            // On the back, with the feet at the spot
            Act::Lie => (p.death, p.unarmed) = (1.0, Some(0.0)),
            Act::Walk => {
                // There, a stop, back and another stop
                let go = s.span / PACE;
                let t = (g.walked + late * 40.0) % ((go + REST) * 2.0);
                let (t, back) = if t < go + REST { (t, false) } else { (t - go - REST, true) };
                let k = (t / go).min(1.0);
                let along = s.span * if back { 1.0 - k } else { k };
                p.ground += glam::Vec3::new(s.yaw.sin(), 0.0, s.yaw.cos()) * along;
                // Turns around slowly while it waits
                let turned = ((t - go) / REST).clamp(0.0, 1.0);
                p.yaw = s.yaw + PI * (back as u32 as f32 + turned);
                (p.stride, p.unarmed) = (if k < 1.0 { gait::of_height(PACE, g.look.height).0 } else { 0.0 }, Some(0.0));
                p.phase = g.walked * gait::of_height(PACE, g.look.height).1;
            }
        }
        if s.act == Act::Lie {
            return p;
        }
        // Whoever is afraid crouches where they are
        p.stride *= calm;
        p.tilt *= calm;
        p.crouch = p.crouch * calm + 0.95 * g.fear;
        p.lean = p.lean * calm + 0.30 * g.fear;
        p.unarmed = p.unarmed.map(|u| u * calm + g.fear);
        p
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for g in &self.guests {
            soldier::submit_passerby_moving(renderer, &self.pose(g), &g.look, &g.moves);
        }
    }
}

impl Game {
    pub(super) fn update_company(&mut self, dt: f32) {
        let c = &mut self.company;
        let noise = self.crowd.noise.take();
        let feet = self.player.world_pos();
        let here = self.world.city.as_ref().filter(|_| self.crowd.on).and_then(|city| Some((city.company(feet.y)?, city.clock())));
        let Some(((at, spots, venue), clock)) = here else {
            c.at = None;
            c.guests.clear();
            return;
        };
        if c.at != Some(at) {
            (c.at, c.scared) = (Some(at), 0.0);
            c.guests.clear();
            c.guests.extend(spots.map(|&spot| Guest { moves: Default::default(), spot, look: clothes(spot.role, spot.seed), fear: 0.0, walked: 0.0 }));
        }
        c.clock = clock;
        c.tempo = venue.unwrap_or(Venue::Bar).tempo();
        c.scared = (c.scared - dt).max(0.0);
        if let (Some((from, reach)), Some(g)) = (noise, c.guests.first()) {
            // A shot in the street is not heard over the music
            if Vec2::new(g.spot.at.x, g.spot.at.z).distance(from) < reach.min(22.0) {
                c.scared = SCARE;
            }
        }
        let to = (c.scared > 0.0) as u32 as f32;
        for g in &mut c.guests {
            g.fear += (to - g.fear) * (FRIGHT * dt).min(1.0);
            g.walked += dt * (1.0 - to);
        }
    }
}
