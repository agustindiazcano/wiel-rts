//! What the smart gun and the combat visor see: the hostile that the gun locks on, and the marks
//! over each one on the screen.

use std::fmt::Write as _;

use glam::{Vec2, Vec3};

use super::Game;
use crate::game::ballistics::Zone;
use crate::game::gear::Goggles;
use crate::game::weapons::WeaponKind;
use crate::game::world::Surface;
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;

/// Marks on the screen at once, the closest ones first.
const MARKS: usize = 48;
/// How far the visor and the gun see.
pub const SIGHT: f32 = 95.0;
/// Half of the angle in which the gun looks for somebody: in first person, and from above.
const CONE: (f32, f32) = (0.62, 1.25);
/// Hostiles whose line of fire is checked each frame.
const TRIES: usize = 4;

const RED: [f32; 4] = [1.0, 0.10, 0.06, 0.95];
const AMBER: [f32; 4] = [1.0, 0.66, 0.14, 0.92];

/// A hostile as the instruments see it.
#[derive(Copy, Clone, Debug)]
pub struct Mark {
    pub index: usize,
    pub feet: Vec3,
    pub height: f32,
    pub half: f32,
    pub range: f32,
    pub health: f32,
}

#[derive(Default)]
pub struct Targeting {
    /// Hostile that the smart gun follows.
    pub lock: Option<usize>,
    marks: Vec<Mark>,
}

impl Targeting {
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.marks.len()
    }
}

/// Rectangle on the screen (corner and size, 0..1) around a body.
fn frame(camera: &wiel_engine::camera::TacticalCamera, m: &Mark, aspect: f32) -> Option<(Vec2, Vec2)> {
    let feet = camera.world_to_screen01(m.feet)?;
    let head = camera.world_to_screen01(m.feet + Vec3::Y * m.height)?;
    let middle = camera.world_to_screen01(m.feet + Vec3::Y * m.height * 0.5)?;
    let side = camera.right_xz().normalize_or(Vec2::X) * m.half;
    let edge = camera.world_to_screen01(m.feet + Vec3::new(side.x, m.height * 0.5, side.y))?;
    let half = Vec2::new((edge.x - middle.x).abs().max(0.006), ((feet.y - head.y).abs() * 0.5).max(0.006 * aspect)) * 1.12;
    let center = Vec2::new(middle.x, (feet.y + head.y) * 0.5);
    let on = center.cmpge(-half).all() && center.cmple(Vec2::ONE + half).all();
    (on && half.max_element() < 0.6).then_some((center - half, half * 2.0))
}

impl Game {
    /// The smart gun is in the hands of the player, ready to fire.
    pub(super) fn smart(&self) -> bool {
        self.player.inventory.active == WeaponKind::SmartGun && self.player.alive && self.vehicles.driving.is_none()
    }

    /// Chooses who the smart gun aims at: the closest one to the crosshair, or to where the cursor
    /// points, that no wall covers. It lets go only for one that is clearly better.
    pub(super) fn update_targeting(&mut self) {
        self.player.lock = None;
        let last = self.targeting.lock.take();
        if !self.smart() || self.gear.camera.is_some() {
            return;
        }
        let fps = self.camera.is_fps();
        let (eye, look, cone) = if fps {
            (self.camera.eye_position(), self.camera.fps_forward(), CONE.0)
        } else {
            let from = self.player.eye_world_pos();
            let ahead = self.player.forward_xz();
            let to = if self.camera.is_command() { Vec3::new(ahead.x, 0.0, ahead.y) } else { self.cursor_aim().map_or(Vec3::new(ahead.x, 0.0, ahead.y), |p| p - from) };
            (from, Vec3::new(to.x, 0.0, to.z).normalize_or(Vec3::Z), CONE.1)
        };
        let reach = self.player.inventory.active_stats().range;
        let mut best = [(f32::INFINITY, 0usize, Vec3::ZERO); TRIES];
        self.zombies.for_each_mark(self.player.position, reach, |m| {
            let at = m.feet + Vec3::Y * m.height * 0.6;
            let to = if fps { at - eye } else { Vec3::new(at.x - eye.x, 0.0, at.z - eye.z) };
            let off = to.normalize_or(look).dot(look).clamp(-1.0, 1.0).acos();
            if off > cone {
                return;
            }
            let score = (off + m.range * 0.006) * if last == Some(m.index) { 0.65 } else { 1.0 };
            if let Some(k) = best.iter().position(|b| score < b.0) {
                best[k..].rotate_right(1);
                best[k] = (score, m.index, at);
            }
        });
        for (score, i, _) in best {
            if !score.is_finite() {
                break;
            }
            let aim = self.zombies.aim_point(i, Zone::Torso);
            let to = aim - eye;
            let d = to.length().max(0.1);
            if !matches!(self.world.trace(eye, to / d, d - 0.5), Some((_, Surface::Wall))) {
                self.targeting.lock = Some(i);
                self.player.lock = Some(aim);
                break;
            }
        }
    }

    /// Lists who gets a mark this frame.
    pub(super) fn list_marks(&mut self) {
        let marks = &mut self.targeting.marks;
        marks.clear();
        let on = matches!(self.gear.on, Goggles::Combat | Goggles::Thermal)
            || self.player.inventory.active == WeaponKind::SmartGun;
        if !on || !self.player.alive {
            return;
        }
        self.zombies.for_each_mark(self.player.position, SIGHT, |m| {
            if marks.len() < MARKS {
                marks.push(m);
            } else if let Some(far) = marks.iter_mut().max_by(|a, b| a.range.total_cmp(&b.range)) {
                if m.range < far.range {
                    *far = m;
                }
            }
        });
    }

    /// Red squares of the smart gun, and the brackets, distances and arrows of the combat visor and thermal goggles.
    pub(super) fn render_targets(&self, r: &mut Renderer) {
        const THERMAL_HOT: [f32; 4] = [1.0, 0.42, 0.12, 0.95];
        let smart = self.smart() && self.gear.camera.is_none();
        let thermal = self.gear.on == Goggles::Thermal;
        let visor = self.gear.on == Goggles::Combat || thermal;
        if !smart && !visor {
            return;
        }
        let mark_color = if thermal { THERMAL_HOT } else { AMBER };
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        let mut text;
        for m in &self.targeting.marks {
            let locked = smart && self.targeting.lock == Some(m.index);
            let Some((at, size)) = frame(&self.camera, m, aspect) else {
                if visor {
                    self.point_at(r, m, aspect);
                }
                continue;
            };
            if smart {
                outline(r, at, size, if locked { 0.0042 } else { 0.0022 }, aspect, if locked { RED } else { [1.0, 0.10, 0.06, 0.62] });
                if locked {
                    // A cross over the one that it follows
                    let c = at + size * 0.5;
                    r.submit_hud_rect(c.x - 0.012 / aspect, c.y - 0.0011, 0.024 / aspect, 0.0022, RED);
                    r.submit_hud_rect(c.x - 0.0011 / aspect, c.y - 0.012, 0.0022 / aspect, 0.024, RED);
                }
            } else {
                corners(r, at, size, 0.0030, aspect, mark_color);
            }
            if visor || locked {
                text = StackText::<16>::new();
                let _ = write!(text, "{:.0}M", m.range);
                draw_text(r, text.as_str(), at.x, at.y + size.y + 0.006, 0.0088 / aspect, 0.0125, if smart { RED } else { mark_color });
            }
            if visor {
                r.submit_hud_rect(at.x, at.y - 0.009, size.x, 0.0040, [0.0, 0.0, 0.0, 0.55]);
                r.submit_hud_rect(at.x, at.y - 0.009, size.x * m.health, 0.0040, if m.health > 0.5 { mark_color } else { RED });
            }
        }
        if visor {
            // Edges of the glass, and how many it sees
            let line = if thermal { [1.0, 0.90, 0.72, 0.55] } else { [0.35, 0.80, 0.95, 0.55] };
            corners(r, Vec2::new(0.022, 0.215), Vec2::new(0.956, 0.69), 0.0030, aspect, line);
            let mut header = StackText::<24>::new();
            let _ = if thermal {
                write!(header, "{} THERMAL CONTACTS", self.targeting.marks.len())
            } else {
                write!(header, "{} CONTACTS", self.targeting.marks.len())
            };
            draw_text_centered(r, header.as_str(), 0.5, 0.174, 0.0062, 0.0155, mark_color);
        }
        if smart {
            let (label, color) = if self.targeting.lock.is_some() { ("TARGET LOCKED", RED) } else { ("SEARCHING", [0.95, 0.80, 0.60, 0.75]) };
            draw_text_centered(r, label, 0.5, 0.655, 0.0062, 0.0155, color);
        }
    }

    /// Arrow at the edge of the screen toward a hostile out of the picture.
    fn point_at(&self, r: &mut Renderer, m: &Mark, aspect: f32) {
        if m.range > 45.0 {
            return;
        }
        let to = Vec2::new(m.feet.x, m.feet.z) - self.player.position;
        let (ahead, right) = (self.camera.forward_xz().normalize_or(Vec2::Y), self.camera.right_xz().normalize_or(Vec2::X));
        let d = Vec2::new(to.dot(right), -to.dot(ahead)).normalize_or(Vec2::Y);
        let k = (0.455 / d.x.abs().max(1e-3)).min(0.32 / d.y.abs().max(1e-3));
        let c = Vec2::new(0.5, 0.55) + d * k;
        let color = [1.0, 0.30, 0.10, 1.0 - m.range / 60.0];
        for n in 0..4 {
            let (p, w) = (c - d * n as f32 * 0.006, 0.005 + n as f32 * 0.005);
            // Wider the farther from the tip, across the way it points
            let size = if d.x.abs() > d.y.abs() { Vec2::new(0.005 / aspect, w) } else { Vec2::new(w / aspect, 0.005) };
            r.submit_hud_rect(p.x - size.x * 0.5, p.y - size.y * 0.5, size.x, size.y, color);
        }
    }
}

fn outline(r: &mut Renderer, at: Vec2, size: Vec2, w: f32, aspect: f32, color: [f32; 4]) {
    let wx = w / aspect;
    r.submit_hud_rect(at.x, at.y, size.x, w, color);
    r.submit_hud_rect(at.x, at.y + size.y - w, size.x, w, color);
    r.submit_hud_rect(at.x, at.y + w, wx, size.y - 2.0 * w, color);
    r.submit_hud_rect(at.x + size.x - wx, at.y + w, wx, size.y - 2.0 * w, color);
}

fn corners(r: &mut Renderer, at: Vec2, size: Vec2, w: f32, aspect: f32, color: [f32; 4]) {
    let (wx, arm) = (w / aspect, (size * 0.28).min(Vec2::new(0.03 / aspect, 0.03)));
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        r.submit_hud_rect(at.x + x * (size.x - arm.x), at.y + y * (size.y - w), arm.x, w, color);
        r.submit_hud_rect(at.x + x * (size.x - wx), at.y + y * (size.y - arm.y), wx, arm.y, color);
    }
}
