//! The meteorite: from space to the lake.

use super::*;
use crate::game::models::amoeba::LAKE_RADIUS;

impl AmoebaGame {
    /// Returns space-sky planet angular radius while the opening shot is still in orbit.
    pub fn space(&self) -> Option<f32> {
        if !self.active {
            return None;
        }
        let t = self.intro?;
        (t < SPACE_END).then(|| {
            let k = (t / SPACE_END).clamp(0.0, 1.0);
            0.34 + 0.60 * k * k
        })
    }

    pub fn intro_active(&self) -> bool {
        self.active && self.intro.is_some()
    }

    pub fn skip_intro(&mut self) {
        self.intro = None;
        self.impact_done = true;
    }

    pub(super) fn update_intro(
        &mut self,
        t0: f32,
        dt: f32,
        input: &InputState,
        camera: &mut TacticalCamera,
        ordnance: &mut Ordnance,
        sound: &mut Soundscape,
    ) {
        if input.is_key_just_pressed(KeyCode::Space) || input.is_key_just_pressed(KeyCode::Enter) {
            self.skip_intro();
            return;
        }
        let t = t0 + dt;
        if t >= INTRO_END {
            self.skip_intro();
            return;
        }
        self.intro = Some(t);

        if t < SPACE_END {
            // Phase 1: Orbital view tracking the blazing meteorite toward the planet
            let k = t / SPACE_END;
            let rock = Vec3::new(0.0, 1450.0 - k * 28.0, 20.0 + k * 140.0);
            let eye = rock + Vec3::new(11.0 - k * 4.5, 4.5 - k * 1.5, -14.0);
            camera.cinematic = Some((eye, rock + Vec3::new(-3.0, -4.0, 26.0)));
            camera.add_shake(0.04 + 0.08 * k, 0.1);
        } else if t < FALL_END {
            // Track from beside the flight path so the rock never passes overhead.
            let k = (t - SPACE_END) / (FALL_END - SPACE_END);
            let meteor = self.meteor_pos(t);
            let eye = {
                let bank = LAKE + Vec2::new(0.6, -0.8) * LAKE_RADIUS;
                Vec3::new(bank.x, 12.0 + meteor.y * 0.85, bank.y)
            };
            let look = meteor.lerp(Vec3::new(IMPACT.x, 0.0, IMPACT.y), 0.1);
            camera.cinematic = Some((eye, look));
            camera.add_shake(0.05 + 0.18 * k * k, 0.12);
        } else {
            // Phase 3: Crisp water impact splash -> camera glides down to the emerging aquatic creature
            if !self.impact_done {
                self.impact_done = true;
                let hit = Vec3::new(IMPACT.x, 0.2, IMPACT.y);
                ordnance.burst(hit, 2.0);
                sound.play(Sfx::Boom, hit);
                camera.add_shake(0.65, 0.4);
            }
            let k = ((t - FALL_END) / (INTRO_END - FALL_END)).clamp(0.0, 1.0);
            let s = k * k * (3.0 - 2.0 * k);
            let from = {
                let bank = IMPACT + (BARN - IMPACT).normalize() * (LAKE_RADIUS * 0.55);
                Vec3::new(bank.x, 8.5, bank.y)
            };
            let to = Vec3::new(START.x + 4.6, 2.6, START.y - 5.2);
            let eye = from.lerp(to, s);
            let target = Vec3::new(IMPACT.x, 0.2, IMPACT.y).lerp(Vec3::new(START.x, 0.1, START.y), s);
            camera.cinematic = Some((eye, target));
        }
    }

    pub(super) fn meteor_pos(&self, t: f32) -> Vec3 {
        if t < SPACE_END {
            let k = (t / SPACE_END).clamp(0.0, 1.0);
            Vec3::new(0.0, 1450.0 - k * 28.0, 20.0 + k * 140.0)
        } else {
            let k = ((t - SPACE_END) / (FALL_END - SPACE_END)).clamp(0.0, 1.0);
            let start = Vec3::new(IMPACT.x + 115.0, 175.0, IMPACT.y + 85.0);
            let end = Vec3::new(IMPACT.x, -0.5, IMPACT.y);
            start.lerp(end, k * k * 0.4 + k * 0.6)
        }
    }
}
