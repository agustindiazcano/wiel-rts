//! Glass of the windows of the valley: whole until somebody breaks it, and then teeth of it in the frame until
//! the map starts again. Whoever wants to go in through a window asks for the closest one.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::super::town::Town;
use super::super::World;
use super::blocks::Valley;
use crate::game::ids::MeshId;
use crate::game::kits::Crash;
use crate::game::models::amoeba::BARN;
use crate::game::models::amoeba_farm::{HALF, WINDOWS};

/// A window of the valley. The wall under it goes on being solid: whoever goes in jumps from `outside` to `inside`.
#[derive(Copy, Clone, Debug)]
pub struct Window {
    /// Middle of the hole.
    pub at: Vec3,
    /// Way to the street.
    pub out: Vec2,
    /// Width and height of the hole.
    pub size: Vec2,
    /// Where the feet are at each side: on its floor inside, and on the ground outside.
    pub inside: Vec3,
    pub outside: Vec3,
    pub broken: bool,
}

impl Window {
    fn sides(&self) -> [Vec3; 2] {
        [Vec3::new(self.out.y, 0.0, -self.out.x) * self.size.x * 0.5, Vec3::Y * self.size.y * 0.5]
    }

    /// Meters from `p` to the glass.
    fn gap(&self, p: Vec3) -> f32 {
        let ([u, v], d) = (self.sides(), p - self.at);
        let on = |s: Vec3| s * (d.dot(s) / s.length_squared()).clamp(-1.0, 1.0);
        d.distance(on(u) + on(v))
    }

    /// Where a shot goes through the glass.
    fn pierced(&self, from: Vec3, dir: Vec3, reach: f32) -> Option<Vec3> {
        let n = Vec3::new(self.out.x, 0.0, self.out.y);
        let t = (self.at - from).dot(n) / Some(dir.dot(n)).filter(|k| k.abs() > 1e-4)?;
        let hit = from + dir * t;
        ((0.0..reach).contains(&t) && self.gap(hit) < 0.02).then_some(hit)
    }
}

pub(super) struct Pane {
    pub(super) window: Window,
    place: InstanceRaw,
}

impl Pane {
    fn new(window: Window) -> Self {
        let rot = Quat::from_rotation_y(window.out.x.atan2(window.out.y));
        let m = Mat4::from_scale_rotation_translation(Vec3::new(window.size.x, window.size.y, 1.0), rot, window.at);
        Self { window, place: InstanceRaw::new(m, [1.0; 4]) }
    }

    pub(super) fn render(&self, renderer: &mut Renderer) {
        let mesh = if self.window.broken { MeshId::AmoebaShards } else { MeshId::AmoebaPane };
        renderer.submit(mesh, self.place, self.window.at, self.window.size.length() * 0.5);
    }
}

impl Valley {
    /// Glass for every window of the buildings and of the barn.
    pub(super) fn glaze(&mut self, town: &Town) {
        for p in town.ports.iter().filter(|p| !p.door) {
            let (at, size) = ((p.hole.min + p.hole.max) * 0.5, p.hole.max - p.hole.min);
            let street = Vec2::new(at.x, at.z) + p.out * 1.3;
            self.panes.push(Pane::new(Window {
                at,
                out: p.out,
                size: Vec2::new(if p.out.x.abs() > 0.5 { size.z } else { size.x }, size.y),
                inside: p.post,
                outside: Vec3::new(street.x, 0.0, street.y),
                broken: false,
            }));
        }
        for s in [-1.0f32, 1.0] {
            for (z, sill, w, tall) in WINDOWS {
                let feet = |d: f32| Vec3::new(BARN.x + s * (HALF.x + d), 0.0, BARN.y + z);
                self.panes.push(Pane::new(Window { at: feet(-0.12) + Vec3::Y * (sill + tall * 0.5), out: Vec2::new(s, 0.0), size: Vec2::new(w, tall), inside: feet(-1.2), outside: feet(1.1), broken: false }));
            }
        }
    }

    fn break_where(&mut self, crash: &mut impl FnMut(Crash), test: impl Fn(&Window) -> bool) {
        for w in self.panes.iter_mut().map(|p| &mut p.window).filter(|w| !w.broken) {
            if test(w) {
                w.broken = true;
                crash(Crash { at: w.at, sides: w.sides() });
            }
        }
    }
}

impl World {
    /// Closest window of the valley up to `reach` meters from `p`, among the whole ones or among the broken ones.
    pub fn closest_window(&self, p: Vec3, reach: f32, broken: bool) -> Option<Window> {
        let all = self.valley.as_ref()?.panes.iter().map(|q| (q.window, q.window.gap(p)));
        all.filter(|(w, d)| w.broken == broken && *d < reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(w, _)| w)
    }

    /// Breaks the windows of the valley closer than `radius` to `at`.
    pub fn blast_windows(&mut self, at: Vec3, radius: f32, mut crash: impl FnMut(Crash)) {
        if let Some(v) = &mut self.valley {
            v.break_where(&mut crash, |w| w.gap(at) < radius);
        }
    }

    /// Breaks the windows of the valley that a shot goes through before `reach`.
    pub fn shoot_windows(&mut self, from: Vec3, dir: Vec3, reach: f32, mut crash: impl FnMut(Crash)) {
        if let Some(v) = &mut self.valley {
            v.break_where(&mut crash, |w| w.pierced(from, dir, reach).is_some());
        }
    }

    /// Every window of the valley whole again.
    pub fn mend_windows(&mut self) {
        if let Some(v) = &mut self.valley {
            v.panes.iter_mut().for_each(|p| p.window.broken = false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    fn scene() -> World {
        set_ground_profile(GroundProfile::Amoeba);
        World::generate(MapId::Amoeba)
    }

    #[test]
    fn glass_breaks_once_and_stays_broken() {
        let mut world = scene();
        let by = Vec3::new(BARN.x + HALF.x + 1.0, 1.0, BARN.y + 0.3);
        let w = world.closest_window(by, 3.0, false).unwrap();
        assert!(w.at.distance(by) < 2.0 && w.out == Vec2::X && w.inside.x < w.at.x && w.outside.x > w.at.x);
        assert!(world.closest_window(by, 3.0, true).is_none());
        let mut n = 0;
        world.blast_windows(w.at, 0.5, |c| {
            n += 1;
            assert!(c.at == w.at && c.sides[0].length() > 0.5);
        });
        world.blast_windows(w.at, 0.5, |_| n += 1);
        assert_eq!(n, 1);
        assert_eq!(world.closest_window(by, 3.0, true).unwrap().at, w.at);
        assert!(world.closest_window(by, 3.0, false).map_or(true, |o| o.at != w.at));
        // A shot across the barn, through both walls: what is broken does not count, nor what is too far
        let shot = |world: &mut World, reach: f32| {
            let mut n = 0;
            world.shoot_windows(w.outside + Vec3::Y * w.at.y, Vec3::NEG_X, reach, |_| n += 1);
            n
        };
        assert_eq!(shot(&mut world, 3.0), 0);
        assert_eq!(shot(&mut world, 16.0), 1);
        assert_eq!(shot(&mut world, 16.0), 0);
        world.mend_windows();
        assert_eq!(world.closest_window(by, 3.0, false).unwrap().at, w.at);
    }

    /// Both sides of a window have room for whoever goes through it, and there is nothing in the hole.
    #[test]
    fn windows_lead_inside() {
        let world = scene();
        let panes = &world.valley.as_ref().unwrap().panes;
        assert!(panes.len() > 150, "{}", panes.len());
        for w in panes.iter().map(|p| p.window) {
            let out = Vec3::new(w.out.x, 0.0, w.out.y);
            assert!(world.trace(w.at + out * 0.8, -out, 1.4).is_none(), "{w:?}");
            let p = Vec2::new(w.inside.x, w.inside.z);
            assert!(world.settle(p, 0.3, w.inside.y).distance(p) < 0.3, "{w:?}");
            let p = Vec2::new(w.outside.x, w.outside.z);
            assert!(world.settle(p, 0.3, 0.0).distance(p) < 0.6, "{w:?}");
        }
    }
}
