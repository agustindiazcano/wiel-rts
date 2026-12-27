//! Boxes of what drives around: vehicles of the game and traffic. They turn and move, so they are
//! not in the grid of the props; the list is made again every frame.

use glam::{Vec2, Vec3};

use super::World;
use wiel_engine::math::Aabb;
use crate::game::ids::MeshId;
use crate::game::vehicles::profile;

/// Room for the ones of a frame.
pub const MOST: usize = 256;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Owner {
    Vehicle(usize),
    Traffic(usize),
}

#[derive(Copy, Clone, Debug)]
pub struct Hull {
    pub owner: Owner,
    pub pos: Vec3,
    pub yaw: f32,
    /// Half width, tail, nose and height.
    pub half: f32,
    pub back: f32,
    pub front: f32,
    pub top: f32,
    pub vel: Vec2,
    /// Model and its scale.
    look: Option<(MeshId, f32)>,
    /// Where it was a frame ago, for whoever stands on it.
    was: (Vec3, f32),
    /// Where the nose points.
    dir: Vec2,
    /// In line for a light: it will move, nobody has to go around it.
    pub queued: bool,
}

impl Hull {
    pub fn new(owner: Owner, pos: Vec3, yaw: f32, (half, back, front): (f32, f32, f32), top: f32, vel: Vec2) -> Self {
        Self { owner, pos, yaw, half, back, front, top, vel, look: None, was: (pos, yaw), dir: Vec2::new(yaw.sin(), yaw.cos()), queued: false }
    }

    pub fn shaped(self, look: (MeshId, f32)) -> Self {
        Self { look: Some(look), ..self }
    }

    pub fn ahead(&self) -> Vec2 {
        self.dir
    }

    pub fn xz(&self) -> Vec2 {
        Vec2::new(self.pos.x, self.pos.z)
    }

    /// `p` seen from the hull: to its left, and ahead.
    pub fn local(&self, p: Vec2) -> Vec2 {
        let (d, a) = (p - self.xz(), self.ahead());
        Vec2::new(d.x * a.y - d.y * a.x, d.dot(a))
    }

    pub(crate) fn at(&self, l: Vec2) -> Vec2 {
        let a = self.ahead();
        self.xz() + Vec2::new(a.y, -a.x) * l.x + a * l.y
    }

    /// Ray in the hull's own axes, using the same armor volume as vehicle shots.
    pub fn hit(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        let turn = glam::Quat::from_rotation_y(-self.yaw);
        let hull = Aabb { min: Vec3::new(-self.half, 0.1, self.back), max: Vec3::new(self.half, self.top, self.front) };
        hull.enter_ray(turn * (origin - self.pos), turn * dir).filter(|&t| t < range)
    }

    /// Distance from `p` to the box, on the ground plane.
    pub fn gap(&self, p: Vec2) -> f32 {
        let d = self.local(p);
        Vec2::new((d.x.abs() - self.half).max(0.0), (d.y - self.front).max(self.back - d.y).max(0.0)).length()
    }

    /// Where the box pushes a circle at `p`.
    pub fn push(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        let d = self.local(p);
        let (half, back, front) = (self.half + radius, self.back - radius, self.front + radius);
        (d.x.abs() < half && d.y > back && d.y < front).then(|| {
            let side = half - d.x.abs();
            self.at(if side < front - d.y && side < d.y - back {
                Vec2::new(half.copysign(d.x), d.y)
            } else {
                Vec2::new(d.x, if front - d.y < d.y - back { front } else { back })
            })
        })
    }

    /// Where somebody at `p` ended because of what the hull moved in the last frame.
    fn carry(&self, p: Vec3) -> Vec3 {
        let turn = self.yaw - self.was.1;
        let d = glam::Quat::from_rotation_y(turn) * (p - self.was.0);
        if self.pos.distance_squared(self.was.0) > 9.0 { p } else { self.pos + d }
    }
}

impl World {
    /// Starts the list of a new frame; `add_hull` follows.
    pub fn clear_hulls(&mut self) {
        std::mem::swap(&mut self.hulls, &mut self.old_hulls);
        self.hulls.clear();
    }

    pub fn add_hull(&mut self, mut hull: Hull) {
        if let Some(old) = self.old_hulls.iter().find(|h| h.owner == hull.owner) {
            hull.was = (old.pos, old.yaw);
        }
        self.hulls.push(hull);
    }

    /// Pushes a circle out of every hull that somebody with the feet at `reach` does not clear.
    pub fn leave_hulls(&self, mut p: Vec2, radius: f32, reach: f32) -> Vec2 {
        for h in self.hulls.iter().filter(|h| h.pos.y + h.top > reach && h.pos.y < reach + 1.5) {
            if let Some(out) = h.push(p, radius) {
                let feet = Vec3::new(p.x, reach, p.y);
                p = if self.on_highway(feet) { self.hold(out, radius, feet) } else { self.resolve_circle_above(out, radius, reach) };
            }
        }
        p
    }

    /// Like `leave_hulls` for somebody on foot who has to get past and has just moved by `moved`:
    /// whoever touches a vehicle walks `step` meters around it instead, by the side where there is
    /// room. Otherwise it waits for them and they for it.
    pub fn go_around(&self, p: Vec2, radius: f32, reach: f32, moved: Vec2, step: f32) -> Vec2 {
        let out = self.leave_hulls(p, radius, reach);
        if out == p {
            return p;
        }
        let Some(h) = self.hulls.iter().find(|h| h.pos.y + h.top > reach && h.pos.y < reach + 1.5 && h.push(p, radius).is_some()) else { return out };
        let (l, middle) = (h.local(p - moved), (h.front + h.back) * 0.5);
        let open = |side: f32| {
            [h.back, middle, h.front].into_iter().all(|l| {
                let way = h.at(Vec2::new(side * (h.half + radius + 0.1), l));
                self.resolve_circle(way, radius).distance_squared(way) < 1e-4
            })
        };
        let near = 1.0f32.copysign(l.x);
        let past = l.x.abs() > h.half + radius - 0.01 && open(near);
        let to = if (l.y > h.front || l.y < h.back) && !past {
            // Across the nose or the tail, until it is past the corner
            let side = if !open(near) && open(-near) { -near } else { near };
            Vec2::new(l.x + side * step, if l.y > middle { h.front + radius } else { h.back - radius })
        } else {
            // Along its side; to the closest end if it is a dead end or they walk straight against it
            let along = moved.dot(h.ahead());
            let to = if along.abs() > 0.2 * moved.length() && open(near) { along } else { l.y - middle };
            Vec2::new(near * (h.half + radius), l.y + step.copysign(to))
        };
        self.resolve_circle(h.at(to), radius)
    }

    /// Hull that holds somebody at `p`, and the height of its roof.
    pub fn hull_roof(&self, p: Vec2, reach: f32) -> Option<(Owner, f32)> {
        let under = self.hulls.iter().filter(|h| h.pos.y + h.top <= reach && h.gap(p) <= 0.0);
        under.map(|h| (h.owner, h.pos.y + h.top)).max_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// How far under the top of its box is the hood or the trunk of the car on which somebody stands.
    pub fn dip(&self, p: Vec2, feet: f32) -> f32 {
        let on = |at: Vec3, yaw: f32, (mesh, scale): (MeshId, f32)| {
            let a = Vec2::new(yaw.sin(), yaw.cos());
            let d = p - Vec2::new(at.x, at.z);
            let near = d.dot(a).abs() < 3.1 && (d.x * a.y - d.y * a.x).abs() < 1.4;
            profile(mesh, scale, d.dot(a)).filter(|_| near).map(|h| feet - at.y - h).filter(|h| (0.0..0.9).contains(h))
        };
        let mut dip = self.hulls.iter().filter_map(|h| on(h.pos, h.yaw, h.look?)).next();
        if dip.is_none() {
            self.for_each_parked(p, 4.0, |c| dip = dip.or(on(c.pos, c.yaw, (c.mesh, c.scale))));
        }
        dip.unwrap_or(0.0)
    }

    /// Follows the hull that carries somebody whose feet are at `p`.
    pub fn carried(&self, owner: Owner, p: Vec3) -> Vec3 {
        self.hulls.iter().find(|h| h.owner == owner).map_or(p, |h| h.carry(p))
    }

    /// Distance to the first car of the traffic that stops a bullet.
    pub fn trace_traffic(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        self.hulls.iter().filter(|h| matches!(h.owner, Owner::Traffic(_))).filter_map(|h| h.hit(origin, dir, range)).min_by(f32::total_cmp)
    }

    /// The live landing tank, including while it is being driven.
    pub fn sherman(&self) -> Option<&Hull> {
        if self.map_id != crate::game::ids::MapId::Normandy {
            return None;
        }
        self.hulls.iter().find(|h| matches!(h.look, Some((MeshId::MediumTank, _))))
    }

    /// Edge that somebody at `p` can climb toward `dir`: where the feet end, on top of something
    /// between `low` and `high` with room to stand.
    pub fn ledge(&self, p: Vec2, dir: Vec2, radius: f32, low: f32, high: f32) -> Option<(Vec3, Option<Owner>)> {
        [0.35f32, 0.6, 0.85].into_iter().find_map(|s| {
            let q = p + dir * (radius + s);
            let roof = self.hull_roof(q, high);
            let top = self.support(q, high).max(roof.map_or(f32::MIN, |r| r.1));
            let room = |q: Vec2| self.leave_hulls(self.resolve_circle_above(q, 0.24, top + 0.05), 0.24, top + 0.05).distance_squared(q) < 0.01;
            (top > low && room(q)).then(|| (Vec3::new(q.x, top, q.y), roof.filter(|r| r.1 >= top).map(|r| r.0)))
        })
    }
}
