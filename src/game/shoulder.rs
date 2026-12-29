//! View over the shoulder of the player, between the first person and the free third person. The engine stays in first person, with its eye behind the soldier:
//! the mouse, the crosshair and the shots are those of first person, and the body is in sight.

use glam::{Vec2, Vec3};

use crate::game::{voyage, Game};
use crate::game::ids::MapId;
use crate::game::world::refinery;

/// Meters to the right of the head, over it and behind it, from the hip and aiming.
const RIGHT: [f32; 2] = [0.52, 0.50];
const OVER: f32 = 0.14;
const BACK: [f32; 2] = [1.95, 1.05];
/// Room that the view keeps from the walls.
const SKIN: f32 = 0.24;
/// Closer than this the back of the soldier covers everything: it looks through their eyes.
const TIGHT: f32 = 0.42;
/// Vertical field of view in degrees while aiming.
const AIM_FOV: f32 = 50.0;
/// Where shots that do not reach anything meet the crosshair.
const FAR: f32 = 45.0;

#[derive(Copy, Clone, Debug, Default)]
pub struct Shoulder {
    pub on: bool,
    back: f32,
    /// It was on before the command view.
    again: bool,
}

impl Game {
    /// Whether somebody at `at` has a roof overhead that the view from above has to take away.
    pub(super) fn roofed(&self, at: Vec3) -> bool {
        let p = Vec2::new(at.x, at.z);
        self.world.map_id == MapId::Refinery && refinery::inside(p)
            || self.world.in_hive(p) && !voyage::in_space(at)
            || self.world.built.inside.is_some()
            || voyage::on_deck(at)
            || matches!(self.world.map_id, MapId::Hollow | MapId::Vault)
    }

    /// The view belongs to somebody on foot, not to a vehicle, a cinematic or the editor.
    fn on_foot(&self) -> bool {
        self.vehicles.driving.is_none() && self.cabin.is_none() && self.player.aboard.is_none() && !self.cinematic_active() && !self.editor.active
    }

    /// C: first person, over the shoulder, and the free third person, on any map.
    pub(super) fn change_view(&mut self) {
        self.shoulder.again = false;
        if self.camera.is_fps() && !self.shoulder.on && self.on_foot() {
            self.shoulder.on = true;
            return;
        }
        let was = std::mem::take(&mut self.shoulder.on);
        self.camera.toggle_mode(self.player.eye_world_pos(), self.player.yaw);
        if was {
            // It keeps looking the same way.
            self.camera.yaw = self.camera.fps_yaw + std::f32::consts::PI;
        }
    }

    /// Puts the view over the shoulder, whatever it was.
    pub(super) fn over_shoulder(&mut self) {
        if !self.camera.is_fps() {
            self.camera.toggle_mode(self.player.eye_world_pos(), self.player.yaw);
        }
        (self.shoulder.on, self.shoulder.again) = (true, false);
    }

    /// Through the eyes, whatever the view was.
    pub(super) fn shoulder_off(&mut self) {
        self.over_shoulder();
        self.shoulder.on = false;
    }

    /// Whoever leaves the command view goes back over the shoulder, if they came from there.
    pub(super) fn settle_view(&mut self) {
        if self.camera.is_command() {
            self.shoulder.again |= std::mem::take(&mut self.shoulder.on);
        } else if self.shoulder.again && self.on_foot() {
            self.over_shoulder();
        } else if !self.camera.is_fps() {
            self.shoulder.on = false;
        }
    }

    /// Distance free from `at` toward `dir`, up to `most`, without touching anything.
    fn free_way(&self, at: Vec3, dir: Vec3, most: f32) -> f32 {
        self.world.trace(at, dir, most + SKIN).map_or(most, |(t, _)| (t - SKIN).clamp(0.0, most))
    }

    /// Puts the eye of the first person in its place: in the head, or behind the shoulder.
    pub(super) fn place_eye(&mut self, dt: f32) {
        let head = self.player.eye_world_pos();
        let behind = self.shoulder.on && self.camera.is_fps() && self.on_foot() && !self.player.scoped() && !self.player.peers();
        if !behind {
            self.player.behind = false;
            self.shoulder.back = 0.0;
            return self.camera.set_fps_eye(head);
        }
        let k = self.player.sights;
        let mix = |v: [f32; 2]| v[0] + (v[1] - v[0]) * k;
        let (ahead, right) = (self.camera.fps_forward(), self.camera.fps_right());
        let out = self.free_way(head, right, mix(RIGHT));
        // Against a wall on that side it goes up instead, to see over the head.
        let up = self.free_way(head, Vec3::Y, OVER + 0.5 * (mix(RIGHT) - out));
        let pivot = head + right * out + Vec3::Y * up;
        let room = self.free_way(pivot, -ahead, mix(BACK));
        // In at once, so that it never goes through a wall, and out little by little.
        let last = if self.player.behind { self.shoulder.back } else { room };
        self.shoulder.back = room.min(last + (room - last) * (1.0 - (-7.0 * dt).exp()));
        self.player.behind = self.shoulder.back > if self.player.behind { TIGHT } else { TIGHT + 0.2 };
        self.camera.set_fps_eye(if self.player.behind { pivot - ahead * self.shoulder.back } else { head });
    }

    /// Vertical field of view with the sights up, in degrees.
    pub(super) fn aiming_fov(&self) -> f32 {
        if self.player.behind { AIM_FOV } else { self.player.sight_fov() }
    }

    /// The view is through the eyes of the player: their own body is not in sight.
    pub(super) fn through_eyes(&self) -> bool {
        self.camera.is_fps() && !self.player.behind
    }
}

/// Where the ray of the crosshair starts: beside the soldier, so that it does not hit what is
/// between them and the view.
pub fn sight_line(eye: Vec3, ahead: Vec3, head: Vec3) -> Vec3 {
    eye + ahead * ((head - eye).dot(ahead) + 0.35).max(0.0)
}

/// Direction from `muzzle` to what the crosshair covers.
pub fn converge(world: &crate::game::world::World, muzzle: Vec3, from: Vec3, ahead: Vec3) -> Vec3 {
    let reach = world.trace(from, ahead, FAR).map_or(FAR, |h| h.0).max(2.5);
    (from + ahead * reach - muzzle).normalize_or(ahead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::MouseButton;

    fn step(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / 0.02) as usize {
            game.step(0.02, 1280.0, 720.0);
        }
    }

    #[test]
    fn c_goes_through_the_three_views_on_any_map() {
        for map in [MapId::EarthOutpost, MapId::Hollow] {
            let mut game = Game::new(1280.0, 720.0);
            game.switch_map(map);
            game.god_mode = true;
            step(&mut game, 0.1);
            let view = |g: &Game| (g.camera.is_fps(), g.shoulder.on);
            while view(&game) != (true, false) {
                game.change_view();
            }
            for next in [(true, true), (false, false), (true, false), (true, true)] {
                game.change_view();
                step(&mut game, 0.2);
                assert_eq!((view(&game), game.player.behind), (next, next == (true, true)), "{map:?}");
            }
            // The command view gives it back.
            game.toggle_command();
            step(&mut game, 0.1);
            game.toggle_command();
            step(&mut game, 0.1);
            assert_eq!(view(&game), (true, true), "{map:?}");
        }
    }

    #[test]
    fn the_wheel_brings_the_eye_to_the_sights() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Hollow);
        game.god_mode = true;
        game.input.handle_mouse_button(MouseButton::Right, true);
        step(&mut game, 1.0);
        let wide = game.aiming_fov();
        assert!(game.player.behind);
        game.input.handle_scroll(1.0);
        step(&mut game, 0.6);
        assert!(!game.player.behind, "it looks through the sights");
        let one = game.aiming_fov();
        for _ in 0..4 {
            game.input.end_frame();
            game.input.handle_scroll(1.0);
            step(&mut game, 0.2);
        }
        let close = game.aiming_fov();
        assert!(close < one && one < wide && close > 20.0, "{wide} {one} {close}");
        // Lowering the weapon goes back to the shoulder.
        game.input.handle_mouse_button(MouseButton::Right, false);
        step(&mut game, 1.0);
        assert!(game.player.behind && game.player.peer_to == 0.0);
    }
}
