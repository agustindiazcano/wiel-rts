//! Where the agent is: a drone with its name that flies to what it works on, and the view from it. It is
//! a second camera over the same map, and the one of the author never moves.
use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::camera::TacticalCamera;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::scene::piece;
use crate::game::ids::MeshId;
use crate::game::models::terrain_height;
use crate::game::ui;

/// Seconds that what it changed stays marked, and until the drone goes to sleep.
const MARKED: f32 = 6.0;
const AWAKE: f32 = 45.0;
const CYAN: [f32; 4] = [0.30, 0.85, 1.0, 2.4];

#[derive(Default)]
pub struct Presence {
    /// Where the drone is and what it looks at, and where both are going.
    eye: Vec3,
    look: Vec3,
    goal: Option<(Vec3, Vec3)>,
    zone: Option<(Vec2, Vec2)>,
    says: String,
    /// Seconds since it last did something.
    idle: f32,
    time: f32,
    /// The window shows what the drone sees.
    pub follow: bool,
    /// It is not drawn in its own view.
    pub hidden: bool,
}

impl Presence {
    /// Whether the agent did anything on this map.
    pub fn is_here(&self) -> bool {
        self.goal.is_some()
    }

    pub fn view(&self) -> (Vec3, Vec3) {
        (self.eye, self.look)
    }

    /// Flies to see `lo` to `hi`. `mark`: draws its edge on the ground.
    pub fn go(&mut self, lo: Vec2, hi: Vec2, mark: bool) {
        let mid = (lo + hi) * 0.5;
        let wide = (hi - lo).max_element().clamp(10.0, 160.0);
        let look = Vec3::new(mid.x, terrain_height(mid.x, mid.y).max(0.0), mid.y);
        let mut eye = look + Vec3::new(wide * 0.22, wide * 0.55 + 4.0, wide * 0.70 + 6.0);
        eye.y = eye.y.max(terrain_height(eye.x, eye.z) + 4.0);
        if self.goal.is_none() {
            (self.eye, self.look) = (eye + Vec3::Y * 20.0, look);
        }
        (self.goal, self.idle) = (Some((eye, look)), 0.0);
        self.zone = mark.then_some((lo, hi)).or(self.zone);
    }

    /// The letters of the screen are capitals.
    pub fn say(&mut self, text: &str) {
        self.says = text.chars().map(|c| c.to_ascii_uppercase()).filter(|c| c.is_ascii_alphanumeric() || " :-()/.%<>+!&".contains(*c)).take(70).collect();
        self.idle = 0.0;
    }

    pub fn tick(&mut self, dt: f32) {
        let Some((eye, look)) = self.goal else { return };
        self.idle += dt;
        self.time += dt;
        let k = 1.0 - (-dt * 2.2).exp();
        self.eye += (eye - self.eye) * k;
        self.look += (look - self.look) * k;
        // Not through a hill on the way.
        self.eye.y = self.eye.y.max(terrain_height(self.eye.x, self.eye.z) + 2.0);
        if self.idle > AWAKE {
            self.says.clear();
        }
    }

    fn body(&self) -> Vec3 {
        self.eye + Vec3::Y * (self.time * 1.7).sin() * 0.25
    }

    pub(super) fn render(&self, r: &mut Renderer, cam: &TacticalCamera) {
        if self.goal.is_none() || self.hidden {
            return;
        }
        let at = self.body();
        let ahead = self.look - at;
        // Large enough to be found from any height.
        let size = (at.distance(cam.eye_position()) * 0.028).clamp(1.0, 5.0);
        let rot = Quat::from_rotation_y(ahead.x.atan2(ahead.z)) * Quat::from_rotation_x(0.25);
        r.submit(MeshId::DroneGun, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::splat(size), rot, at), [0.75, 0.95, 1.0, 1.0]), at, size);
        let left = 1.0 - self.idle / MARKED;
        if left <= 0.0 {
            return;
        }
        let beam = Vec3::new(0.05, 0.05, ahead.length());
        piece(r, beam, Quat::from_rotation_arc(Vec3::Z, ahead.normalize_or(Vec3::NEG_Y)), at + ahead * 0.5, CYAN);
        let Some((lo, hi)) = self.zone else { return };
        let (lo, hi) = (lo - 1.0, hi + 1.0);
        let wide = 0.10 + 0.25 * left;
        for (a, b) in [(lo, Vec2::new(hi.x, lo.y)), (Vec2::new(hi.x, lo.y), hi), (hi, Vec2::new(lo.x, hi.y)), (Vec2::new(lo.x, hi.y), lo)] {
            let n = (a.distance(b) / 3.0).ceil().clamp(1.0, 60.0) as usize;
            let rot = Quat::from_rotation_y((b.x - a.x).atan2(b.y - a.y));
            for k in 0..n {
                let p = a.lerp(b, (k as f32 + 0.5) / n as f32);
                piece(r, Vec3::new(wide, 0.1, a.distance(b) / n as f32 * 0.7), rot, Vec3::new(p.x, terrain_height(p.x, p.y).max(0.0) + 0.2, p.y), CYAN);
            }
        }
    }

    pub(super) fn render_hud(&self, r: &mut Renderer, cam: &TacticalCamera) {
        if self.goal.is_none() {
            return;
        }
        let color = [CYAN[0], CYAN[1], CYAN[2], 1.0];
        let name = if self.says.is_empty() { "AI" } else { &self.says };
        if self.follow {
            let label = if self.says.is_empty() { "VIEW OF THE AI   MOVE THE VIEW TO GO BACK TO YOURS" } else { name };
            return ui::center(r, label, super::ui::PANEL * 0.5, 0.90, 0.020, color);
        }
        if let Some(p) = cam.world_to_screen01(self.body()).filter(|p| p.x > 0.0 && p.x < super::ui::PANEL - 0.02 && p.y > 0.05 && p.y < 0.96) {
            ui::text_in(r, name, p.x + 0.012, p.y - 0.018, super::ui::PANEL - p.x - 0.02, 0.018, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_flies_to_the_work_and_stops_there() {
        let mut p = Presence::default();
        p.tick(1.0);
        assert!(!p.is_here());
        p.go(Vec2::new(10.0, 10.0), Vec2::new(30.0, 20.0), true);
        p.say("a wood, \u{f1}and a road!");
        assert_eq!(p.says, "A WOOD AND A ROAD!");
        for _ in 0..600 {
            p.tick(1.0 / 60.0);
        }
        let (eye, look) = p.view();
        assert!(Vec2::new(look.x, look.z).distance(Vec2::new(20.0, 15.0)) < 0.1 && eye.y > look.y + 5.0);
    }
}
