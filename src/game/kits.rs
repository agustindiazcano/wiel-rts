//! Moves the kits of `models/kits.rs` that a map has in `World::yard`: doors that open and shut, panes of
//! glass that shots and blasts break, lamps and flashing lights.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::{Mat4, Vec2, Vec3};
use wiel_engine::math::Aabb;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::models::kits::{self, Floor, Kit, KitId};
use super::world::World;

/// Meters from which a door can be opened.
const REACH: f32 = 2.6;
/// Seconds that a door takes.
const SWING: f32 = 0.7;

/// A kit on a map, turned by quarters so that its boxes stay aligned.
#[derive(Copy, Clone, Debug)]
pub struct Spot {
    pub kit: KitId,
    pub at: Vec3,
    pub quarter: i32,
}

impl Spot {
    pub fn matrix(&self) -> Mat4 {
        Mat4::from_translation(self.at) * Mat4::from_rotation_y(self.quarter as f32 * FRAC_PI_2)
    }

    fn turned(&self, v: Vec2) -> Vec2 {
        match self.quarter.rem_euclid(4) {
            1 => Vec2::new(v.y, -v.x),
            2 => -v,
            3 => Vec2::new(-v.y, v.x),
            _ => v,
        }
    }

    pub fn boxed(&self, b: &Aabb) -> Aabb {
        let (p, q) = (self.turned(Vec2::new(b.min.x, b.min.z)), self.turned(Vec2::new(b.max.x, b.max.z)));
        let (lo, hi) = (p.min(q), p.max(q));
        Aabb { min: self.at + Vec3::new(lo.x, b.min.y, lo.y), max: self.at + Vec3::new(hi.x, b.max.y, hi.y) }
    }
}

/// What a map knows of its kits: where they are, which props are their doors, and their floors.
#[derive(Default)]
pub struct Yard {
    pub spots: Vec<Spot>,
    /// Kit, part and prop that blocks the way, with its box.
    pub doors: Vec<(usize, usize, usize, Aabb)>,
    pub floors: Vec<Floor>,
}

impl Yard {
    /// Adds the floors of a kit; its solid boxes are given to `solid`, which returns the prop that holds each one.
    pub fn add(&mut self, spot: Spot, mut solid: impl FnMut(Aabb) -> usize) {
        let kit = kits::kit(spot.kit);
        for (part, b) in &kit.solids {
            let b = spot.boxed(b);
            let prop = solid(b);
            if let Some(part) = part {
                self.doors.push((self.spots.len(), *part, prop, b));
            }
        }
        for f in &kit.floors {
            let (p, q, at) = (spot.turned(f.lo), spot.turned(f.hi), Vec2::new(spot.at.x, spot.at.z));
            self.floors.push(Floor { lo: p.min(q) + at, hi: p.max(q) + at, mid: f.mid + spot.at.y, slope: spot.turned(f.slope) });
        }
        self.spots.push(spot);
    }

    /// Highest floor that somebody with the feet at `feet` steps on.
    pub fn floor(&self, p: Vec2, feet: f32) -> f32 {
        self.floors.iter().filter(|f| f.holds(p, 0.0)).map(|f| f.height(p)).filter(|h| *h <= feet + super::world::town::STEP).fold(0.0, f32::max)
    }

    pub fn holds(&self, p: Vec2) -> bool {
        self.floors.iter().any(|f| f.holds(p, 0.45))
    }
}

struct State {
    spot: Spot,
    /// How open each part is, and how open it wants to be.
    open: Vec<f32>,
    want: Vec<bool>,
    broken: Vec<bool>,
}

impl State {
    fn kit(&self) -> &'static Kit {
        kits::kit(self.spot.kit)
    }

    fn part(&self, i: usize) -> Mat4 {
        let p = &self.kit().parts[i];
        let t = self.open[i];
        let eased = t * t * (3.0 - 2.0 * t);
        self.spot.matrix() * Mat4::from_translation(p.pivot) * Mat4::from_axis_angle(p.axis, p.swing * eased) * Mat4::from_rotation_y(p.yaw)
    }

    fn pane(&self, i: usize) -> Mat4 {
        let p = &self.kit().panes[i];
        p.part.map_or_else(|| self.spot.matrix(), |k| self.part(k)) * p.local
    }
}

/// A pane that has just been broken.
pub struct Crash {
    pub at: Vec3,
    /// Two sides of the pane, from its middle.
    pub sides: [Vec3; 2],
}

#[derive(Default)]
pub struct Kits {
    placed: Vec<State>,
    time: f32,
}

impl Kits {
    pub fn reset(&mut self, world: &World) {
        self.time = 0.0;
        self.placed = world.yard.iter().flat_map(|y| &y.spots).map(|&spot| {
            let k = kits::kit(spot.kit);
            State { spot, open: vec![0.0; k.parts.len()], want: vec![false; k.parts.len()], broken: vec![false; k.panes.len()] }
        }).collect();
    }

    pub fn update(&mut self, dt: f32, world: &mut World) {
        if self.placed.is_empty() {
            return;
        }
        self.time += dt;
        for s in &mut self.placed {
            for (open, want) in s.open.iter_mut().zip(&s.want) {
                let step = dt / SWING;
                *open = if *want { (*open + step).min(1.0) } else { (*open - step).max(0.0) };
            }
        }
        // A door blocks the way only while it is shut.
        let Some(yard) = &world.yard else { return };
        for &(kit, part, prop, shut) in &yard.doors {
            let blocks = self.placed[kit].open[part] < 0.25;
            if blocks != world.props[prop].collider.is_some() {
                world.props[prop].collider = blocks.then_some(shut);
            }
        }
    }

    /// Door in front of whoever is at `eye` and looks along `dir`.
    pub fn door_at(&self, eye: Vec3, dir: Vec3) -> Option<(usize, usize)> {
        let mut best = (0.45f32, None);
        for (k, s) in self.placed.iter().enumerate() {
            for (i, part) in s.kit().parts.iter().enumerate() {
                let to = s.part(i).transform_point3(kits::bounds(part.mesh).0) - eye;
                let d = to.length();
                let score = dir.dot(to / d.max(0.01)) - d * 0.12;
                if d < REACH && score > best.0 {
                    best = (score, Some((k, i)));
                }
            }
        }
        best.1
    }

    /// Opens or shuts it, and says whether it opens.
    pub fn work(&mut self, (kit, part): (usize, usize)) -> bool {
        let want = &mut self.placed[kit].want[part];
        *want = !*want;
        *want
    }

    pub fn is_open(&self, (kit, part): (usize, usize)) -> bool {
        self.placed[kit].want[part]
    }

    pub fn all_doors(&mut self, open: bool) {
        self.placed.iter_mut().for_each(|s| s.want.fill(open));
    }

    pub fn mend(&mut self) {
        self.placed.iter_mut().for_each(|s| s.broken.fill(false));
    }

    /// Panes that a bullet goes through before `reach`: they break.
    pub fn shoot(&mut self, origin: Vec3, dir: Vec3, reach: f32, mut crash: impl FnMut(Crash)) {
        self.break_where(&mut crash, |m, mesh, at, radius| {
            let near = (at - origin).dot(dir).clamp(0.0, reach);
            if (origin + dir * near).distance_squared(at) > radius * radius {
                return None;
            }
            let back = m.inverse();
            let t = kits::hit(mesh, back.transform_point3(origin), back.transform_vector3(dir))?;
            (t < reach).then_some(origin + dir * t)
        });
    }

    pub fn blast(&mut self, at: Vec3, radius: f32, mut crash: impl FnMut(Crash)) {
        self.break_where(&mut crash, |_, _, mid, _| (mid.distance(at) < radius).then_some(mid));
    }

    fn break_where(&mut self, crash: &mut impl FnMut(Crash), test: impl Fn(&Mat4, usize, Vec3, f32) -> Option<Vec3>) {
        for s in &mut self.placed {
            for i in 0..s.broken.len() {
                if s.broken[i] {
                    continue;
                }
                let (m, mesh) = (s.pane(i), s.kit().panes[i].mesh);
                let (mid, radius) = kits::bounds(mesh);
                let at = m.transform_point3(mid);
                if test(&m, mesh, at, radius).is_some() {
                    s.broken[i] = true;
                    // The two longest sides of its box
                    let size = kits::size(mesh);
                    let mut axes = [Vec3::X * size.x, Vec3::Y * size.y, Vec3::Z * size.z];
                    axes.sort_by(|a, b| b.length_squared().total_cmp(&a.length_squared()));
                    crash(Crash { at, sides: [m.transform_vector3(axes[0] * 0.5), m.transform_vector3(axes[1] * 0.5)] });
                }
            }
        }
    }

    pub fn render(&self, renderer: &mut Renderer, eye: Vec3) {
        for s in &self.placed {
            let (kit, m) = (s.kit(), s.spot.matrix());
            let put = |renderer: &mut Renderer, mesh: usize, m: Mat4, fixed: bool, tint: [f32; 4]| {
                let (mid, radius) = kits::bounds(mesh);
                let (inst, at) = (InstanceRaw::new(m, tint), m.transform_point3(mid));
                if fixed { renderer.submit_static(kits::index(mesh), inst, at, radius) } else { renderer.submit(kits::index(mesh), inst, at, radius) }
            };
            const PLAIN: [f32; 4] = [1.0; 4];
            kit.bodies.iter().for_each(|&b| put(renderer, b, m, true, PLAIN));
            kit.pieces.iter().for_each(|(b, local)| put(renderer, *b, m * *local, true, PLAIN));
            for (i, p) in kit.parts.iter().enumerate() {
                put(renderer, p.mesh, s.part(i), false, PLAIN);
            }
            for &(w, at) in &kit.wheels {
                put(renderer, w, m * Mat4::from_translation(at) * Mat4::from_rotation_y(if at.x > 0.0 { 0.0 } else { PI }), true, PLAIN);
            }
            for (i, p) in kit.panes.iter().enumerate().filter(|(i, _)| !s.broken[*i]) {
                put(renderer, p.mesh, s.pane(i), false, PLAIN);
            }
            let beat = (self.time * 1.7).fract() * 2.0;
            let lit = (beat.fract() * 6.0) as u32 % 2 == 0;
            for (i, f) in kit.flashes.iter().enumerate() {
                let on = lit && beat as usize % 2 == i % 2;
                let k = if on { 1.7 } else { 0.12 };
                put(renderer, f.mesh, m, false, [k, k, k, 1.0]);
                if on {
                    renderer.push_point_light(m.transform_point3(f.at), 9.0, f.color, 2.6);
                }
            }
            for l in &kit.lamps {
                let at = m.transform_point3(l.at);
                if at.distance_squared(eye) < 22.0 * 22.0 {
                    renderer.push_point_light(at, l.radius, l.color, 1.5);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    #[test]
    fn doors_let_people_through_and_glass_breaks_once() {
        let mut world = World::generate(MapId::ModelLab);
        let mut kits = Kits::default();
        kits.reset(&world);
        let shut = |w: &World| w.yard.as_ref().unwrap().doors.iter().filter(|d| w.props[d.2].collider.is_some()).count();
        let doors = shut(&world);
        assert!(doors >= 20, "{doors}");
        kits.all_doors(true);
        kits.update(1.0, &mut world);
        assert_eq!(shut(&world), 0);
        kits.all_doors(false);
        kits.update(1.0, &mut world);
        assert_eq!(shut(&world), doors);
        // Through the windshield of the taxi, from its front
        let taxi = kits.placed.iter().position(|s| s.spot.kit == KitId::Taxi).unwrap();
        let m = kits.placed[taxi].spot.matrix();
        let (from, dir) = (m.transform_point3(Vec3::new(0.2, 1.15, 5.0)), m.transform_vector3(Vec3::NEG_Z));
        let mut n = 0;
        kits.shoot(from, dir, 9.0, |_| n += 1);
        assert!(n >= 2, "{n} panes");
        kits.shoot(from, dir, 9.0, |_| n += 100);
        assert!(n < 100);
        kits.mend();
        assert!(kits.placed.iter().all(|s| !s.broken.contains(&true)));
    }

    /// From the street to the bedroom, with every door open.
    #[test]
    fn the_house_can_be_walked() {
        let mut world = World::generate(MapId::ModelLab);
        let mut kits = Kits::default();
        kits.reset(&world);
        kits.all_doors(true);
        kits.update(1.0, &mut world);
        let m = kits.placed.iter().find(|s| s.spot.kit == KitId::House).unwrap().spot.matrix();
        let to = |x: f32, z: f32| { let p = m.transform_point3(Vec3::new(x, 0.0, z)); Vec2::new(p.x, p.z) };
        let (mut p, mut feet) = (to(2.05, 9.0), 0.0);
        for (x, z, y) in [(2.05, 6.0, 0.58), (2.05, 3.9, 0.6), (2.7, 3.2, 0.6), (3.0, 4.0, 0.6), (4.35, 3.95, 0.6), (4.35, -0.95, 3.5), (3.0, -0.95, 3.5), (1.6, 1.6, 3.5), (-0.2, 1.6, 3.5)] {
            for _ in 0..400 {
                p = world.settle(p + (to(x, z) - p).clamp_length_max(0.05), 0.32, feet);
                feet = world.rest(Vec3::new(p.x, feet, p.y));
            }
            assert!(p.distance(to(x, z)) < 0.2 && (feet - y).abs() < 0.08, "stuck on the way to {x}, {z}: {:?}, feet {feet}", m.inverse().transform_point3(Vec3::new(p.x, 0.0, p.y)));
        }
    }
}
