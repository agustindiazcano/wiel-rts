//! Placing soldiers in the command view, as in Men of War: the right button marks the place and, dragged, where they
//! look. While the cursor moves, their silhouettes show where each one would go, in which posture and how much of the
//! body it would hide. What is shown and what is ordered come from the same functions of `squad.rs`.

use std::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::cover::{self, Height, Spot};
use super::ids::MeshId;
use super::models::terrain_height;
use super::player::Stance;
use super::soldier::{self, Outfit, SoldierPose};
use super::squad;
use super::{Game, CLICK_SLOP_PX};

/// Silhouettes shown at once.
const MOST: usize = 16;
/// Searches for cover of the preview in one frame.
const SEARCHES: usize = 2;
/// Meters between the place and the cursor before a drag says where to look.
const TURNS: f32 = 0.8;
/// How far in front of the soldiers the enemy is taken to be.
const AHEAD: f32 = 40.0;
/// Meters that the soldier of the player keeps to the places of the rest.
const ROOM: f32 = 1.3;
/// Less than this share of the body behind something is not worth a number.
const WORTH: f32 = 0.2;

/// Where one soldier would go.
#[derive(Copy, Clone, Debug)]
pub struct Place {
    /// Index of the soldier; `None` is the one of the player.
    pub who: Option<usize>,
    pub at: Vec2,
    pub toward: Vec2,
    pub stance: Stance,
    /// Share of the body that is hidden from that side.
    pub hid: f32,
    pub spot: Option<Spot>,
}

const EMPTY: Place = Place { who: None, at: Vec2::ZERO, toward: Vec2::Y, stance: Stance::Standing, hid: 0.0, spot: None };

/// What a preview was made for.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Asked {
    goal: Vec2,
    face: Option<Vec2>,
    threat: Vec2,
    soldiers: usize,
    lead: bool,
}

impl Asked {
    /// Silhouettes that it takes.
    fn count(&self) -> usize {
        (self.soldiers + usize::from(self.lead)).min(MOST)
    }

    /// Too little has changed to look for places again.
    fn like(&self, o: &Self) -> bool {
        let turned = match (self.face, o.face) {
            (Some(a), Some(b)) => a.dot(b) < 0.997,
            (a, b) => a.is_some() != b.is_some(),
        };
        !turned && (self.soldiers, self.lead) == (o.soldiers, o.lead) && self.goal.distance(o.goal) < 0.15 && self.threat.distance(o.threat) < 2.0
    }
}

/// The order that the right button is drawing, and its preview.
#[derive(Debug)]
pub struct Placing {
    /// Ground under the cursor when the button went down.
    from: Option<Vec2>,
    face: Option<Vec2>,
    shown: [Place; MOST],
    count: usize,
    /// The preview under way: a few searches each frame, and what is shown stays until it is complete.
    next: [Place; MOST],
    done: usize,
    /// No cover is left: the rest stand in the open.
    open: bool,
    asked: Option<Asked>,
    /// Seconds since the last complete preview, so that a new posture or a broken wall is seen too.
    age: f32,
    /// Where the soldier of the player looks once it arrives.
    pub(super) leader: Option<Vec2>,
}

impl Default for Placing {
    fn default() -> Self {
        Self { from: None, face: None, shown: [EMPTY; MOST], count: 0, next: [EMPTY; MOST], done: 0, open: false, asked: None, age: 0.0, leader: None }
    }
}

impl Placing {
    pub fn places(&self) -> &[Place] {
        &self.shown[..self.count]
    }
}

fn over(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y)
}

impl Game {
    /// The right button places soldiers instead of turning the camera.
    pub(super) fn places_soldiers(&self) -> bool {
        self.camera.is_command() && self.allies.selected_count() > 0
    }

    /// The right button went down at the cursor.
    pub(super) fn start_placing(&mut self) {
        (self.placing.from, self.placing.face) = (self.pick_ground().filter(|_| self.places_soldiers()), None);
    }

    /// With the button held: where the soldiers would look.
    pub(super) fn turn_placing(&mut self) {
        let Some(from) = self.placing.from else { return };
        let dragged = (self.input.mouse_pos - self.right_press_pos).length() >= CLICK_SLOP_PX;
        match self.pick_ground().map(|p| p - from) {
            Some(to) if dragged && to.length() > TURNS => self.placing.face = Some(to.normalize()),
            // Back at the start it is a plain order again. Over the sky it keeps the last side.
            Some(_) => self.placing.face = None,
            None => {}
        }
    }

    /// The button is up: the place and the side that were drawn. The cursor goes back to the place, for whoever asks what is there.
    pub(super) fn end_placing(&mut self) -> Option<(Vec2, Option<Vec2>)> {
        let from = self.placing.from.take()?;
        let face = self.placing.face.take();
        let at = self.camera.world_to_screen01(over(from, 0.0)).map(|p| p * self.screen_size());
        self.input.mouse_pos = at.unwrap_or(self.right_press_pos);
        Some((from, face))
    }

    /// Sends the selected soldiers to `goal`, looking along `face`.
    pub fn place_selected(&mut self, goal: Vec2, face: Vec2) {
        if self.entry.now.as_ref().is_some_and(|e| e.members(&self.allies).any(|i| self.allies.allies[i].selected)) {
            self.entry.now = None;
        }
        self.allies.command_face_selected(&self.world, goal, face);
        self.order_cover(goal, Some(face));
    }

    /// Where the soldier of the player goes with an order to `goal`: there, or the closest place that nobody else got,
    /// behind them first.
    pub(super) fn leader_place(&self, goal: Vec2, back: Vec2, taken: impl Fn(Vec2) -> bool) -> Vec2 {
        const APART: [f32; 3] = [1.6, 2.6, 3.8];
        let turns = [0.0f32, 0.7, -0.7, 1.4, -1.4, 2.2, -2.2, std::f32::consts::PI];
        let around = APART.into_iter().flat_map(|d| turns.map(|t| goal + Vec2::from_angle(t).rotate(back) * d));
        std::iter::once(goal).chain(around).find(|&p| self.world.resolve_circle(p, 0.5).distance_squared(p) < 0.01 && !taken(p)).unwrap_or(goal)
    }

    /// The same, after the order to the soldiers.
    pub(super) fn leader_order(&self, goal: Vec2, face: Option<Vec2>) -> Vec2 {
        let back = goal - self.threat_from(goal, face);
        self.leader_place(goal, back.normalize_or(Vec2::Y), |p| self.allies.allies.iter().any(|a| a.selected && a.order_pos.is_some_and(|o| o.distance(p) < ROOM)))
    }

    /// The enemy that the places at `goal` hide from.
    pub(super) fn threat_from(&self, goal: Vec2, face: Option<Vec2>) -> Vec2 {
        face.map_or_else(|| self.threat_to(goal), |f| goal + f * AHEAD)
    }

    /// Works out what an order at the cursor would do. Once per frame.
    pub(super) fn preview_places(&mut self, dt: f32) {
        let held = self.input.right_down;
        // With the button down for something else, the camera turns.
        let shows = self.places_soldiers() && !self.menu.open && (!held || self.placing.from.is_some());
        let goal = if held { self.placing.from } else { self.pick_ground() };
        let Some(goal) = goal.filter(|_| shows) else {
            (self.placing.count, self.placing.done, self.placing.asked) = (0, 0, None);
            return;
        };
        let face = self.placing.face.filter(|_| held);
        // Like the order itself, which never starts inside a wall
        let goal = self.world.resolve_circle(goal, 0.5);
        let soldiers = self.allies.allies.iter().filter(|a| a.selected).count();
        let ask = Asked { goal, face, threat: self.threat_from(goal, face), soldiers, lead: self.player_selected && self.player.alive };
        let p = &mut self.placing;
        p.age += dt;
        // What was started is finished, or a cursor that never stops would never show anything.
        let complete = p.asked.is_none_or(|a| p.done >= a.count());
        let asked = match p.asked {
            Some(a) if !complete => a,
            Some(a) if a.like(&ask) && p.age < 0.5 => return,
            _ => {
                (p.asked, p.done, p.open, p.age) = (Some(ask), 0, false, 0.0);
                ask
            }
        };
        self.work_out(asked, SEARCHES);
    }

    /// Goes on with the preview for `asked`, with at most `searches` for cover.
    fn work_out(&mut self, asked: Asked, mut searches: usize) {
        let covers = self.can_man_cover(asked.goal);
        let ready = self.allies.allies.iter().filter(|a| a.selected && a.ready()).count();
        let mut p = std::mem::take(&mut self.placing);
        let total = asked.count();
        while p.done < total {
            let k = p.done;
            if k == asked.soldiers {
                // The soldier of the player, the last one
                let back = (asked.goal - asked.threat).normalize_or(Vec2::Y);
                let at = self.leader_place(asked.goal, back, |q| p.next[..k].iter().any(|o| o.at.distance(q) < ROOM));
                let (crouch, prone) = self.player.pose();
                let hid = cover::shelter(&self.world, over(asked.threat, 1.45), over(at, 0.0), cover::body_height(crouch, prone));
                p.next[k] = Place { who: None, at, toward: asked.face.unwrap_or(-back), stance: self.player.stance, hid, spot: None };
                p.done += 1;
                continue;
            }
            let Some((who, a)) = self.allies.allies.iter().enumerate().filter(|(_, a)| a.selected).nth(k) else {
                // Somebody fell meanwhile: from the start in the next frame.
                p.asked = None;
                break;
            };
            let mut spot = None;
            if covers && !p.open && a.ready() {
                if searches == 0 {
                    break;
                }
                searches -= 1;
                let mut taken = [Vec2::INFINITY; MOST];
                let mut n = 0;
                for s in p.next[..k].iter().filter_map(|q| q.spot) {
                    taken[n] = s.at;
                    n += 1;
                }
                spot = squad::order_spot(&self.world, asked.goal, asked.threat, ready, &taken[..n]);
                p.open = spot.is_none();
            }
            let at = spot.map_or_else(|| squad::formation_place(&self.world, asked.goal, k, asked.soldiers, asked.face), |s| s.at);
            let toward = asked.face.or(spot.map(|s| s.face)).unwrap_or_else(|| (asked.threat - at).normalize_or(Vec2::Y));
            let stance = if a.brain.manual { a.stance } else { spot.map_or(Stance::Standing, |s| s.hide()) };
            let tall = match stance {
                Stance::Standing => cover::body_height(0.0, 0.0),
                Stance::Crouched => cover::body_height(1.0, 0.0),
                Stance::Prone | Stance::SwimSurface | Stance::SwimDive => cover::body_height(0.0, 1.0),
            };
            let hid = cover::shelter(&self.world, over(asked.threat, 1.45), over(at, 0.0), tall);
            p.next[k] = Place { who: Some(who), at, toward, stance, hid, spot };
            p.done += 1;
        }
        if p.done >= total {
            (p.shown, p.count) = (p.next, total);
        }
        self.placing = p;
    }

    /// Silhouettes where the selected soldiers would go, and a mark with the kind of cover of each one.
    pub(super) fn render_places(&self, renderer: &mut Renderer) {
        if self.menu.open || self.hide_hud || !self.camera.is_command() {
            return;
        }
        for p in self.placing.places() {
            let weapon = match p.who {
                Some(i) => match self.allies.allies.get(i) {
                    Some(a) => a.weapon,
                    None => continue,
                },
                None => self.player.inventory.active,
            };
            // Amber only hides whoever lies down, green is shot over from the knees, and blue is a wall to lean out of.
            let color = match p.spot.map(|s| s.height()) {
                Some(Height::Low) => [1.35, 0.85, 0.20, 1.9],
                Some(Height::Medium) => [0.25, 1.35, 0.45, 1.9],
                Some(Height::High) => [0.25, 0.75, 1.5, 1.9],
                None => [0.75, 0.80, 0.85, 1.7],
            };
            let (at, turn) = (over(p.at, 0.05), Quat::from_rotation_y(p.toward.x.atan2(p.toward.y)));
            for (mesh, off, size) in [(MeshId::Cylinder, Vec3::ZERO, Vec3::new(0.55, 0.03, 0.55)), (MeshId::Box, Vec3::Z * 0.52, Vec3::new(0.95, 0.05, 0.10))] {
                let q = at + turn * off;
                renderer.submit(mesh, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, turn, q), color), q, 1.0);
            }
            soldier::submit_silhouette(renderer, &SoldierPose {
                ground: over(p.at, 0.0),
                yaw: p.toward.x.atan2(p.toward.y),
                stride: 0.0,
                phase: 0.0,
                move_angle: 0.0,
                lean: 0.0,
                recoil: 0.0,
                reload: 0.0,
                death: 0.0,
                weapon,
                unarmed: None,
                seated: false,
                crouch: f32::from(p.stance == Stance::Crouched),
                prone: f32::from(p.stance == Stance::Prone),
                sights: 0.0,
                tilt: 0.0,
                offhand: None,
                haul: None,
                outfit: Outfit::Marine,
                // Under the shine of the marks: a crowd of them must not dazzle.
                tint: [color[0] * 0.55, color[1] * 0.55, color[2] * 0.55, 1.45],
            });
        }
        // While it is drawn, an arrow from the place to where they look
        if let (Some(from), Some(face)) = (self.placing.from, self.placing.face) {
            let (turn, color) = (face.x.atan2(face.y), [0.30, 1.40, 0.50, 1.9]);
            let mut bar = |at: Vec2, yaw: f32, long: f32| {
                let q = over(at, 0.09);
                let m = Mat4::from_scale_rotation_translation(Vec3::new(0.10, 0.03, long), Quat::from_rotation_y(yaw), q);
                renderer.submit(MeshId::Box, InstanceRaw::new(m, color), q, long);
            };
            (0..4).for_each(|k| bar(from + face * (1.4 + 0.75 * k as f32), turn, 0.5));
            let tip = from + face * 4.4;
            for side in [-1.0f32, 1.0] {
                let yaw = turn + side * 2.5;
                bar(tip + Vec2::new(yaw.sin(), yaw.cos()) * 0.35, yaw, 0.7);
            }
        }
    }

    /// How much each silhouette hides, over its head.
    pub(super) fn render_places_hud(&self, renderer: &mut Renderer) {
        if !self.camera.is_command() {
            return;
        }
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        for p in self.placing.places().iter().filter(|p| p.hid > WORTH) {
            let up = match p.stance {
                Stance::Standing => 2.1,
                Stance::Crouched => 1.6,
                Stance::Prone | Stance::SwimSurface | Stance::SwimDive => 0.9,
            };
            let Some(at) = self.camera.world_to_screen01(over(p.at, up)) else { continue };
            let mut text = StackText::<8>::new();
            let _ = write!(text, "{:.0}%", p.hid * 100.0);
            let color = if p.hid >= 0.7 { [0.45, 1.0, 0.60, 0.95] } else { [1.0, 0.82, 0.35, 0.95] };
            draw_text_centered(renderer, text.as_str(), at.x, at.y, 0.0165 * 0.72 / aspect, 0.0165, color);
        }
    }

    /// Sandbox: what the preview shows.
    pub fn report_places(&self) {
        println!("[console] places {} face={:?}", self.placing.count, self.placing.face);
        for p in self.placing.places() {
            println!("[console]   {:?} to {:.1} {:.1} {:?} cover={} hid={:.0}%", p.who, p.at.x, p.at.y, p.stance, p.spot.map_or("no", |s| s.height().name()), p.hid * 100.0);
        }
    }
}

#[cfg(test)]
mod tests;
