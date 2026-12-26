//! The people of the bars and discos of BIG CITY. Where each one is comes with the floor
//! (`models/rooms.rs`); here they get their looks, dance to the beat and hide from shots.

use std::f32::consts::{PI, TAU};

use glam::Vec2;
use rand::rngs::StdRng;
use rand::SeedableRng;
use wiel_engine::renderer::Renderer;

use super::crowd::{dress, empty_handed};
use super::models::rooms::{Act, Spot, Venue, SPOTS_MAX};
use super::soldier::{self, Look, SoldierPose};
use super::Game;

/// Seconds that a scare lasts, and how fast it comes.
const SCARE: f32 = 9.0;
const FRIGHT: f32 = 5.0;

struct Guest {
    spot: Spot,
    look: Look,
    /// 0 calm, 1 on the floor with the arms over the head.
    fear: f32,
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
        Self { at: None, guests: Vec::with_capacity(SPOTS_MAX), tempo: Venue::Bar.tempo(), clock: 0.0, scared: 0.0 }
    }
}

impl Company {
    pub fn count(&self) -> usize {
        self.guests.len()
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
                0 => (p.stride, p.tilt, p.unarmed) = (0.30, wave * 0.35, Some(0.30 + 0.12 * wave)),
                // Hands up
                1 => (p.crouch, p.tilt, p.unarmed) = (0.16 * bounce, wave * 0.25, Some(0.92 + 0.08 * (beat * 2.0).sin())),
                // Turning the hips
                2 => (p.crouch, p.yaw, p.unarmed) = (0.10 + 0.10 * bounce, s.yaw + 0.55 * wave, Some(0.42)),
                // Around
                3 => (p.stride, p.yaw, p.unarmed) = (0.26, s.yaw + (beat * 0.25) % TAU, Some(0.62 + 0.25 * wave)),
                // Head and shoulders only
                _ => (p.crouch, p.lean, p.unarmed) = (0.08 * bounce, 0.10 * wave, Some(0.18)),
            },
            Act::Mix => (p.crouch, p.lean, p.unarmed) = (0.07 * bounce, 0.16 + 0.05 * wave, Some(0.38 + 0.08 * wave)),
            Act::Stand => {
                let slow = (self.clock * 0.6 + late * TAU).sin();
                (p.yaw, p.unarmed) = (s.yaw + slow * 0.25, Some(0.16 + 0.10 * slow.max(0.0)));
            }
            Act::Sit => p.seated = true,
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
            soldier::submit_passerby(renderer, &self.pose(g), &g.look);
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
            c.guests.extend(spots.iter().map(|&spot| Guest { spot, look: dress(&mut StdRng::seed_from_u64(spot.seed as u64)), fear: 0.0 }));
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
        }
    }
}
