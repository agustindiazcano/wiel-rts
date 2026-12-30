//! What the editor draws over the map: outlines, feet of the units, the brush and what it will place.
use glam::{Mat4, Quat, Vec2, Vec3};

use super::tools::Tool;
use super::{Brush, Editor, Pick, What};
use crate::game::custom::{Mark, Plot, What as Marked};
use crate::game::ids::MeshId;
use crate::game::models::terrain_height;
use crate::game::world::town::Town;
use crate::game::world::{StaticProp, World};
use wiel_engine::camera::TacticalCamera;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

/// Objects with an outline of their own: with more than these, the first ones.
const OUTLINES: usize = 80;
const CHOSEN: [f32; 4] = [1.0, 0.80, 0.20, 2.8];

/// Circle that lies on the ground, or on the water.
pub fn ring(renderer: &mut Renderer, p: Vec2, r: f32, color: [f32; 4]) {
    let n = ((r * 5.0) as usize).clamp(14, 72);
    let arc = std::f32::consts::TAU / n as f32;
    for k in 0..n {
        let q = p + Vec2::from_angle(k as f32 * arc) * r;
        let at = Vec3::new(q.x, terrain_height(q.x, q.y).max(0.0) + 0.12, q.y);
        let m = Mat4::from_scale_rotation_translation(Vec3::new(0.10 + r * 0.004, 0.10, r * arc * 0.62), Quat::from_rotation_y(-(k as f32) * arc), at);
        renderer.submit(MeshId::Particle, InstanceRaw::new(m, color), at, r * arc);
    }
}

pub(super) fn piece(renderer: &mut Renderer, size: Vec3, rot: Quat, at: Vec3, color: [f32; 4]) {
    renderer.submit(MeshId::Particle, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, rot, at), color), at, size.max_element());
}

impl Editor {
    pub fn render(&self, renderer: &mut Renderer, world: &World, cam: &TacticalCamera, mouse: Vec2, screen: Vec2) {
        let outlined = self.picks.iter().filter_map(|p| if let Pick::Prop(i) = p { world.props.get(*i) } else { None });
        outlined.take(OUTLINES).for_each(|p| self.outline(renderer, p));
        self.render_marks(renderer, world);
        self.presence.render(renderer, cam);
        let Some(at) = self.aim(world, cam, mouse, screen).filter(|_| !super::ui::covers(mouse / screen)) else { return };
        if let Some(t) = self.tool {
            let c = match t {
                Tool::Lake | Tool::River | Tool::Sea => [0.20, 0.62, 1.0, 2.4],
                Tool::Paint(g) | Tool::Road(g) => {
                    let [a, _] = g.tones();
                    [a[0] * 1.5 + 0.1, a[1] * 1.5 + 0.1, a[2] * 1.5 + 0.1, 2.0]
                }
                _ => [1.0, 0.72, 0.15, 2.4],
            };
            ring(renderer, at, if t == Tool::Sea { 3.0 } else { self.radius }, c);
            // The straight stretch that shift+click would draw
            if let (Tool::Road(_), true, Some(from)) = (t, self.straight, self.road_from) {
                let n = (from.distance(at) / 2.0).ceil().clamp(1.0, 200.0) as usize;
                let rot = Quat::from_rotation_y((at.x - from.x).atan2(at.y - from.y));
                for k in 0..n {
                    let p = from.lerp(at, (k as f32 + 0.5) / n as f32);
                    piece(renderer, Vec3::new(0.25, 0.1, 1.2), rot, Vec3::new(p.x, terrain_height(p.x, p.y).max(0.0) + 0.15, p.y), CHOSEN);
                }
            }
        } else if let Some(b) = &self.brush {
            let at = self.snapped(at);
            match b.what {
                What::Kit(kit) => {
                    let mut p = kit.build(at);
                    p.turn(b.turn.unwrap_or(0.0));
                    p.resize(b.scale);
                    renderer.submit(p.mesh, p.instance, p.center, p.radius);
                }
                What::Mark(kind) => {
                    if let (Some(p), Marked::Building(house, tint)) = (Mark::new(kind, at, Brush::facing(b, kind, at)).plot(), kind.what) {
                        let y = terrain_height(p.at.x, p.at.y).max(0.0);
                        Town::sketch(renderer, house, Vec3::new(p.at.x, y, p.at.y), p.turn, tint);
                        return frame(renderer, &p, y, CHOSEN);
                    }
                    ring(renderer, at, kind.reach(), kind.color());
                    nose(renderer, at, Brush::facing(b, kind, at), kind.reach(), kind.color());
                }
            }
        }
    }

    fn outline(&self, renderer: &mut Renderer, p: &StaticProp) {
        let (lo, hi) = self.bounds.get(p.mesh as usize).copied().unwrap_or((Vec3::splat(-0.5), Vec3::splat(0.5)));
        let t = &p.transform;
        let (size, mid) = ((hi - lo) * t.scale, (hi + lo) * 0.5 * t.scale);
        let thick = (p.radius * 0.012).clamp(0.02, 0.12);
        for axis in 0..3 {
            for corner in 0..4 {
                let side = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
                let mut at = Vec3::ZERO;
                at[(axis + 1) % 3] = side(1) * size[(axis + 1) % 3];
                at[(axis + 2) % 3] = side(2) * size[(axis + 2) % 3];
                let mut bar = Vec3::splat(thick);
                bar[axis] = size[axis] + thick;
                let at = t.position + t.rotation * (mid + at);
                renderer.submit(MeshId::Box, InstanceRaw::new(Mat4::from_scale_rotation_translation(bar, t.rotation, at), [1.0, 0.72, 0.15, 2.2]), at, size[axis]);
            }
        }
    }

    /// Feet of the units and effects, and which way they look.
    fn render_marks(&self, renderer: &mut Renderer, world: &World) {
        let Some(made) = &world.made else { return };
        for (k, m) in made.plan.marks.iter().enumerate() {
            let c = if self.picks.contains(&Pick::Mark(k)) { CHOSEN } else { m.kind.color() };
            if let Some(p) = m.plot() {
                frame(renderer, &p, terrain_height(p.at.x, p.at.y), c);
                continue;
            }
            let yaw = if matches!(m.kind.what, Marked::Structure(_)) { m.quarter() as f32 * std::f32::consts::FRAC_PI_2 } else { m.yaw };
            ring(renderer, m.pos, m.kind.reach(), c);
            nose(renderer, m.pos, yaw, m.kind.reach(), c);
            if !m.kind.shows() {
                let (foot, rot) = (Vec3::new(m.pos.x, terrain_height(m.pos.x, m.pos.y).max(0.0) + 0.12, m.pos.y), Quat::from_rotation_y(yaw));
                piece(renderer, Vec3::new(0.12, 3.2, 0.12), rot, foot + Vec3::Y * 1.6, c);
                piece(renderer, Vec3::new(0.06, 0.7, 1.0), rot, foot + Vec3::Y * 2.8 + rot * Vec3::Z * 0.55, c);
            }
        }
    }

    pub fn render_hud(&self, renderer: &mut Renderer, cam: &TacticalCamera, mouse: Vec2, screen: Vec2) {
        use std::fmt::Write;
        self.presence.render_hud(renderer, cam);
        let mouse = mouse / screen;
        if let Some(from) = self.boxed.map(|p| p / screen).filter(|p| p.distance(mouse) > 0.005) {
            let (lo, hi) = (from.min(mouse), from.max(mouse));
            let size = hi - lo;
            renderer.submit_hud_rect(lo.x, lo.y, size.x, size.y, [1.0, 0.78, 0.25, 0.14]);
            for (x, y, w, h) in [(lo.x, lo.y, size.x, 0.002), (lo.x, hi.y - 0.002, size.x, 0.002), (lo.x, lo.y, 0.0012, size.y), (hi.x - 0.0012, lo.y, 0.0012, size.y)] {
                renderer.submit_hud_rect(x, y, w, h, super::ui::AMBER);
            }
        }
        let help = if self.typing.is_some() {
            "WRITE   ENTER: DONE   ESC: LEAVE IT AS IT WAS"
        } else if let Some(t) = self.tool {
            t.hint()
        } else if self.brush.is_some() {
            "CLICK: PLACE   Q/E OR R: TURN   +/-: SIZE   RIGHT CLICK OR ESC: DROP IT"
        } else if !self.picks.is_empty() {
            "DRAG: MOVE   Q/E OR R: TURN   HOLD R + RIGHT DRAG: LOOK AT THE MOUSE   +/-: SIZE   F: VIEW IT   DEL"
        } else {
            "CLICK OR DRAG A BOX: SELECT   SHIFT: ADD   RIGHT DRAG: ORBIT   MIDDLE DRAG OR WASD: MOVE THE VIEW"
        };
        let mut state = wiel_engine::font::StackText::<40>::new();
        if self.tool.is_some() {
            let _ = write!(state, "{:.0} M", self.radius * 2.0);
        } else if self.dirty {
            let _ = write!(state, "UNSAVED");
        }
        super::ui::render(renderer, &self.widgets, mouse, help, state.as_str());
    }
}

/// Lines around the foot of a building, and which way its front looks.
fn frame(renderer: &mut Renderer, p: &Plot, y: f32, c: [f32; 4]) {
    let (mid, size) = ((p.lo + p.hi) * 0.5, p.hi - p.lo + 0.6);
    for side in [-0.5, 0.5] {
        piece(renderer, Vec3::new(size.x, 0.12, 0.16), Quat::IDENTITY, Vec3::new(mid.x, y + 0.12, mid.y + side * size.y), c);
        piece(renderer, Vec3::new(0.16, 0.12, size.y), Quat::IDENTITY, Vec3::new(mid.x + side * size.x, y + 0.12, mid.y), c);
    }
    let out = crate::game::models::catalog::quarter_turn(p.turn, Vec2::Y);
    let at = mid + out * (size * 0.5 * out.abs() + 0.6).length();
    let rot = Quat::from_rotation_y(p.turn as f32 * std::f32::consts::FRAC_PI_2);
    piece(renderer, Vec3::new(0.30, 0.12, 1.4), rot, Vec3::new(at.x, y + 0.12, at.y), c);
}

fn nose(renderer: &mut Renderer, p: Vec2, yaw: f32, reach: f32, c: [f32; 4]) {
    let rot = Quat::from_rotation_y(yaw);
    let foot = Vec3::new(p.x, terrain_height(p.x, p.y).max(0.0) + 0.12, p.y);
    piece(renderer, Vec3::new(0.14, 0.10, 0.9), rot, foot + rot * Vec3::Z * (reach + 0.5), c);
}
