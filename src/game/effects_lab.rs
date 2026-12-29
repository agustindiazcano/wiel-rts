//! EFFECTS LAB: sets off its explosions one after the other, without hurting anybody.

use glam::Vec3;

use super::models::effects_lab::{Bay, BAYS};
use super::ordnance::Ordnance;
use super::ui;
use wiel_engine::renderer::Renderer;

/// Seconds between two explosions: each bay has time to clear before its turn comes again.
const PAUSE: f32 = 2.4;

#[derive(Default)]
pub struct EffectsLab {
    pub active: bool,
    /// Only the one that is asked for goes off.
    pub by_hand: bool,
    wait: f32,
    turn: usize,
}

impl EffectsLab {
    pub fn reset(&mut self, active: bool) {
        *self = Self { active, wait: 1.0, ..Self::default() };
    }

    /// Where something goes off in this step, if it does.
    pub fn update(&mut self, dt: f32) -> Option<usize> {
        if !self.active || self.by_hand {
            return None;
        }
        self.wait -= dt;
        if self.wait > 0.0 {
            return None;
        }
        self.wait = PAUSE;
        let bay = self.turn;
        self.turn = (bay + 1) % BAYS.len();
        Some(bay)
    }

    pub fn blow(bay: usize, ordnance: &mut Ordnance) -> Vec3 {
        let (kind, at, ..) = BAYS[bay % BAYS.len()];
        let at = Vec3::new(at.x, 0.4, at.y);
        if kind == Bay::Fuel {
            ordnance.explosion(at, 1.0);
        } else {
            ordnance.burst(at, 1.0);
        }
        at
    }

    pub fn render_hud(&self, renderer: &mut Renderer) {
        let rect = [0.24, 0.855, 0.52, 0.075];
        ui::panel(renderer, rect);
        ui::text_in(renderer, if self.by_hand { "EXPLOSIONS: ONLY YOURS" } else { "EXPLOSIONS: ONE AFTER THE OTHER" }, rect[0] + 0.016, rect[1] + 0.012, rect[2] - 0.032, 0.0165, ui::AMBER);
        ui::text_in(renderer, "O: NEXT ONE   U: STOP OR GO ON   G: GRENADE   SNOW AND ICE ARE BEHIND THE START", rect[0] + 0.016, rect[1] + 0.045, rect[2] - 0.032, 0.0124, ui::DIM);
    }

    /// Sets off the next one now.
    pub fn next(&mut self) -> usize {
        let bay = self.turn;
        (self.turn, self.wait) = ((bay + 1) % BAYS.len(), PAUSE);
        bay
    }
}

#[cfg(test)]
mod tests {
    use super::super::ids::MapId;
    use super::super::models::ground_soil;
    use super::super::Game;
    use super::*;

    /// Every square throws up what its board says, and nobody comes to disturb.
    #[test]
    fn every_bay_goes_off_over_its_own_ground() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::EffectsLab);
        for (kind, at, _, name) in BAYS {
            assert_eq!(ground_soil(at.x, at.y).is_some(), matches!(kind, Bay::Earth | Bay::Sand | Bay::Snow), "{name}");
        }
        let start = game.player.position;
        assert!(game.world.resolve_circle(start, 0.4).distance(start) < 0.05);
        let mut heard = 0;
        for _ in 0..(BAYS.len() as f32 * PAUSE * 60.0) as usize {
            game.step(1.0 / 60.0, 1280.0, 720.0);
            heard += (game.effects_lab.wait == PAUSE) as usize;
        }
        assert_eq!(heard, BAYS.len());
        assert!(game.player.alive && MapId::ALL.contains(&MapId::EffectsLab) && game.zombies.hold);
    }
}
