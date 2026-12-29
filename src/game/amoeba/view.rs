//! Where the camera is: inside the body under control, behind it, or over the valley (`V`).

use super::*;
use super::avatar::{deep, HEART_ROOM, SURFACE};
use crate::game::models::amoeba::cavern_eye;
use wiel_engine::camera::CameraMode;

/// Height of the Heart over the floor of the nest.
pub(super) const HEART_TALL: f32 = 7.0;
/// Closest and farthest of the view from behind.
const NEAR: f32 = 3.2;
const FAR: f32 = 14.0;
/// What the camera keeps from walls and ground.
const SKIN: f32 = 0.28;
/// Below this distance the body fills the screen, so it is not drawn.
const TOO_CLOSE: f32 = 1.1;
/// Farther than this in one frame it is another place, and nothing is smoothed.
const JUMP: f32 = 4.0;

/// Closest place to `eye` out of the Heart, which stands in the middle of the nest.
fn off_heart(eye: Vec3) -> Vec3 {
    let off = Vec2::new(eye.x - NEST_POS.x, eye.z - NEST_POS.z);
    if eye.y > NEST_POS.y + HEART_TALL || off.length() >= HEART_ROOM {
        return eye;
    }
    let off = off.normalize_or(Vec2::NEG_Y) * HEART_ROOM;
    Vec3::new(NEST_POS.x + off.x, eye.y, NEST_POS.z + off.y)
}

impl AmoebaGame {
    /// The mouse turns the view: the cursor is locked. In the command view, the menus and the end it is free.
    pub fn wants_cursor_lock(&self) -> bool {
        self.active && self.intro.is_none() && !self.rts && !self.menu_open && self.outcome == Outcome::Playing
    }

    /// The body under control is not drawn: the camera is inside it or against its back.
    pub fn body_hidden(&self) -> bool {
        !self.rts && self.intro.is_none() && (self.view == View::First || self.boom < TOO_CLOSE)
    }

    pub fn set_command(&mut self, on: bool) {
        if on && !self.rts {
            let p = self.controlled_world_pos();
            self.rts_focus = Vec2::new(p.x, p.z);
        }
        self.rts = on;
        self.drag_start = None;
        self.fresh_view = true;
    }

    /// Eyes over the feet, and how far behind the camera starts to be comfortable.
    fn eyes(&self) -> (f32, f32) {
        match self.body() {
            Body::Alpha => (0.45 + 0.3 * self.stage as f32, 4.6 + 0.8 * self.stage as f32),
            Body::Unit(i) => match self.units[i].kind {
                UnitKind::Leaper => (0.9, 5.0),
                UnitKind::Abductor => (1.65, 5.4),
                UnitKind::Spitter => (1.5, 5.6),
                UnitKind::Brute => (2.1, 6.8),
            },
            Body::Host(_) => (1.62, 4.4),
        }
    }

    /// Mouse and wheel of the views from the body. Before moving it, so that it goes where one looks in the same frame.
    pub(super) fn turn_view(&mut self, input: &InputState, camera: &mut TacticalCamera) {
        if std::mem::take(&mut self.fresh_look) {
            camera.fps_yaw = self.yaw;
            camera.fps_pitch = -0.28;
        }
        if self.menu_open {
            return;
        }
        let by = if input.raw_mouse_delta.length_squared() > 1e-6 { input.raw_mouse_delta } else { input.mouse_delta };
        camera.fps_look(by.x, by.y);
        if self.view == View::Third {
            camera.fps_pitch = camera.fps_pitch.clamp(-1.2, 0.75);
            if input.scroll_delta.abs() > 0.01 {
                self.reach = (self.reach * 0.9f32.powf(input.scroll_delta)).clamp(0.6, 2.2);
            }
        }
    }

    pub(super) fn update_camera(&mut self, dt: f32, camera: &mut TacticalCamera, world: &World) {
        let fresh = std::mem::take(&mut self.fresh_view);
        camera.sights = 0.0;
        if self.rts {
            self.look_from_above(dt, fresh, camera);
            return;
        }
        let at = self.controlled_world_pos();
        let (tall, back) = self.eyes();
        let nest = self.layer == Layer::Nest;
        // Steps and floors do not shake the view; another place is there at once.
        let want = at + Vec3::Y * tall;
        self.focus = if fresh || self.focus.distance(want) > JUMP {
            want
        } else {
            Vec3::new(want.x, self.focus.y + (want.y - self.focus.y) * (1.0 - (-16.0 * dt).exp()), want.z)
        };
        let mut focus = self.focus;
        let wet = !nest && deep(Vec2::new(at.x, at.z));
        // The eyes never stay halfway in the surface of the lake.
        if wet && (-0.18..0.2).contains(&focus.y) {
            focus.y = 0.2;
        }
        let dir = camera.fps_forward();
        if self.view == View::First {
            camera.cinematic = None;
            camera.mode = CameraMode::FirstPerson;
            self.boom = 0.0;
            camera.set_fps_eye(focus);
            return;
        }
        camera.mode = CameraMode::Tactical3rd;
        let long = (back * self.reach).clamp(NEAR, FAR);
        let long = if nest { long.min(7.5) } else { long };
        let free = self.free_way(focus, -dir, long, nest, wet, world);
        // In at once, so that no wall gets in between; out little by little.
        self.boom = if fresh || free < self.boom { free } else { self.boom + (free - self.boom) * (1.0 - (-6.0 * dt).exp()) };
        let mut eye = focus - dir * self.boom;
        if nest {
            eye = cavern_eye(eye);
        }
        camera.cinematic = Some((eye, focus + dir * 0.5));
    }

    /// Meters that the camera can go back from `from` without going through anything.
    fn free_way(&self, from: Vec3, back: Vec3, long: f32, nest: bool, wet: bool, world: &World) -> f32 {
        if nest {
            // The Heart is the only thing in there that gets in between.
            let q = |s: f32| from + back * s;
            let inside = |q: Vec3| Vec2::new(q.x - NEST_POS.x, q.z - NEST_POS.z).length() < HEART_ROOM && q.y < NEST_POS.y + HEART_TALL;
            let first = (1..=16).map(|k| long * k as f32 / 16.0).find(|&s| inside(q(s)));
            return first.map_or(long, |s| (s - long / 16.0).max(0.0));
        }
        let mut t = world.trace(from, back, long + SKIN).map_or(long, |(t, _)| (t - SKIN).max(0.0));
        // A bullet may pass through a window. Keep the orbit on the actor's side.
        let room = |p| world.town.as_ref().and_then(|town| town.inside(p)).map(|(i, _)| i);
        let origin_room = room(from);
        const STEPS: usize = 12;
        for k in 1..=STEPS {
            let s = long * k as f32 / STEPS as f32;
            if s >= t {
                break;
            }
            let q = from + back * s;
            let ground = amoeba_height(q.x, q.z) + SKIN;
            // A diver is seen from inside the water, and who is on top of it from outside.
            let through = wet && if from.y < SURFACE { q.y > SURFACE } else { q.y < 0.15 };
            if q.y < ground || through || room(q) != origin_room {
                t = long * (k - 1) as f32 / STEPS as f32;
                break;
            }
        }
        t
    }

    fn look_from_above(&mut self, dt: f32, fresh: bool, camera: &mut TacticalCamera) {
        camera.mode = CameraMode::Tactical3rd;
        let nest = self.layer == Layer::Nest;
        let turn = Quat::from_rotation_y(self.rts_yaw);
        let (target, eye) = if nest {
            // Under the ceiling of the cavern.
            let target = Vec3::new(self.rts_focus.x, NEST_POS.y + 0.5, self.rts_focus.y);
            let far = self.rts_zoom.clamp(7.5, 10.2);
            (target, cavern_eye(target + turn * Vec3::new(0.0, far * 0.68, -far * 0.76)))
        } else {
            let target = Vec3::new(self.rts_focus.x, amoeba_height(self.rts_focus.x, self.rts_focus.y).max(0.0), self.rts_focus.y);
            let far = self.rts_zoom;
            (target, target + turn * Vec3::new(0.0, far * 0.92, -far * 0.58))
        };
        let ease = 1.0 - (-14.0 * dt).exp();
        camera.cinematic = Some(match self.above.filter(|_| !fresh) {
            Some((e, t)) if e.distance(eye) < 40.0 => (e.lerp(eye, ease), t.lerp(target, ease)),
            _ => (eye, target),
        });
        if let Some((eye, _)) = camera.cinematic.as_mut().filter(|_| nest) {
            *eye = off_heart(*eye);
        }
        self.above = camera.cinematic;
    }
}
