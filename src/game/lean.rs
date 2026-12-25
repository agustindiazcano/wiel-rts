//! Leaning: out of a corner to look and shoot with most of the body behind the wall, and the player
//! stuck to a wall or to low cover, who comes out only while they aim.

use glam::{Vec2, Vec3};
use wiel_engine::math::Aabb;

use crate::game::world::World;

/// How far to the side the head goes with the body all the way over, and how much of the body shows.
pub const OUT: f32 = 0.42;
pub const SHOWS: f32 = 0.45;
/// How far somebody looks for a wall to stick to.
const REACH: f32 = 1.15;
/// Gap between the body and the wall.
const GAP: f32 = 0.05;
/// Lower than this hides nobody; up to the second one it is shot over.
const LOW: f32 = 0.62;
const OVER: f32 = 1.38;
/// How close to an end of the wall it has to be to come out of it.
const CORNER: f32 = 0.85;

/// The right hand of somebody who looks along `yaw`.
pub fn right_of(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.cos(), yaw.sin())
}

/// How much of a lean of `tilt` (1: right, -1: left) there is room for, from the eyes at `eye`.
pub fn room(world: &World, eye: Vec3, yaw: f32, tilt: f32) -> f32 {
    if tilt.abs() < 0.01 {
        return 0.0;
    }
    let side = right_of(yaw) * tilt.signum();
    let far = OUT + 0.18;
    let free = world.trace(eye, Vec3::new(side.x, 0.0, side.y), far).map_or(far, |h| h.0);
    tilt.clamp(-1.0, 1.0) * ((free - 0.18) / OUT).clamp(0.0, 1.0)
}

/// Every box that somebody with the feet at `feet` can hide behind.
fn walls(world: &World, feet: Vec3, radius: f32, mut f: impl FnMut(&Aabb)) {
    let p = Vec2::new(feet.x, feet.z);
    let mut tall = |c: &Aabb| {
        if c.max.y - feet.y > LOW && c.min.y - feet.y < 0.5 {
            f(c);
        }
    };
    world.shields(p, radius, &mut tall);
    if let Some(town) = &world.town {
        town.bodies(p, radius, feet.y, tall);
    }
}

/// A wall that the player is stuck to.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Hold {
    /// From the wall toward the player.
    pub out: Vec2,
    /// Height of what is behind them, over the feet.
    pub top: f32,
    /// Meters to the end of the wall along `out.perp()`, and the other way. Up to `CORNER`.
    pub ends: [f32; 2],
}

/// Height of the wall behind `feet`, or 0.
fn behind(world: &World, feet: Vec3, out: Vec2, radius: f32) -> f32 {
    let p = Vec2::new(feet.x, feet.z) - out * (radius + GAP + 0.14);
    let mut top = 0.0f32;
    walls(world, feet, radius + 0.6, |c| {
        if p.x >= c.min.x && p.x <= c.max.x && p.y >= c.min.z && p.y <= c.max.z {
            top = top.max(c.max.y - feet.y);
        }
    });
    top
}

impl Hold {
    /// The closest wall to somebody at `feet`, and where they stand against it.
    pub fn find(world: &World, feet: Vec3, radius: f32) -> Option<(Self, Vec2)> {
        let p = Vec2::new(feet.x, feet.z);
        let mut best: Option<(f32, Vec2, Vec2)> = None;
        walls(world, feet, radius + REACH, |c| {
            let (lo, hi) = (Vec2::new(c.min.x, c.min.z), Vec2::new(c.max.x, c.max.z));
            let near = p.clamp(lo, hi);
            let d = p - near;
            // Only straight in front of a side that hides a body
            let (out, wide) = if d.x.abs() > d.y.abs() { (Vec2::new(d.x.signum(), 0.0), hi.y - lo.y) } else { (Vec2::new(0.0, d.y.signum()), hi.x - lo.x) };
            let gap = d.dot(out);
            if gap <= 0.0 || (d - out * gap).length() > 0.3 || wide < 0.4 || best.is_some_and(|b| b.0 <= gap) {
                return;
            }
            best = Some((gap, out, near + out * (radius + GAP)));
        });
        let (_, out, at) = best?;
        let hold = Self { out, top: 0.0, ends: [CORNER; 2] }.at(world, Vec3::new(at.x, feet.y, at.y), radius)?;
        (world.settle(at, radius, feet.y).distance_squared(at) < 0.02).then_some((hold, at))
    }

    /// The same wall from another place along it, or nothing where it ends.
    pub fn at(self, world: &World, feet: Vec3, radius: f32) -> Option<Self> {
        let top = behind(world, feet, self.out, radius);
        if top <= LOW {
            return None;
        }
        let along = self.out.perp();
        let mut ends = [CORNER; 2];
        for (end, side) in ends.iter_mut().zip([1.0, -1.0]) {
            let mut s = 0.05;
            while s < CORNER {
                let q = feet + Vec3::new(along.x, 0.0, along.y) * side * s;
                if behind(world, q, self.out, radius) < top.min(OVER + 0.2) {
                    *end = s;
                    break;
                }
                s += 0.05;
            }
        }
        Some(Self { top, ends, ..self })
    }

    pub fn is_low(&self) -> bool {
        self.top <= OVER
    }

    /// The way along the wall to the end where somebody who aims toward `ahead` comes out.
    pub fn corner(&self, ahead: Vec2) -> Option<(Vec2, f32)> {
        let along = self.out.perp();
        // Aiming along the wall it is the end in front; straight through it, the closest one.
        let cost = |k: usize| self.ends[k] - 0.5 * ahead.dot(along) * if k == 0 { 1.0 } else { -1.0 };
        let k = (cost(1) < cost(0)) as usize;
        let k = if self.ends[k] < CORNER { k } else { 1 - k };
        (self.ends[k] < CORNER).then(|| (if k == 0 { along } else { -along }, self.ends[k]))
    }

    /// Aiming away from the wall there is nothing to come out of.
    pub fn faces(&self, ahead: Vec2) -> bool {
        ahead.dot(self.out) < 0.35
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::{MapId, MeshId};
    use crate::game::models::{set_ground_profile, terrain_height, GroundProfile};
    use crate::game::world::push_prop;

    fn wall(high: f32) -> World {
        set_ground_profile(GroundProfile::WallStreet);
        let mut world = World::generate(MapId::WallStreet);
        world.props.clear();
        push_prop(&mut world.props, MeshId::Crate, Vec2::new(0.0, 0.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(8.0, high, 0.6)), true);
        world.index_colliders();
        world
    }

    fn on(x: f32, z: f32) -> Vec3 {
        Vec3::new(x, terrain_height(x, z), z)
    }

    #[test]
    fn a_wall_is_found_with_its_ends_and_not_from_afar() {
        let world = wall(3.0);
        assert!(Hold::find(&world, on(0.0, 3.0), 0.42).is_none());
        let (h, at) = Hold::find(&world, on(0.0, 1.2), 0.42).unwrap();
        assert_eq!(h.out, Vec2::Y);
        assert!(!h.is_low() && (at.y - 0.734).abs() < 0.02, "{at}");
        assert!(h.corner(Vec2::NEG_Y).is_none(), "in the middle there is no corner");
        // Next to the end: the box is a little shorter than what is drawn
        let (h, _) = Hold::find(&world, on(3.22, 1.2), 0.42).unwrap();
        let (way, far) = h.corner(Vec2::NEG_Y).unwrap();
        assert!(way.x > 0.9 && (0.2..0.45).contains(&far), "{way} {far}");
        assert!(h.faces(Vec2::NEG_Y) && !h.faces(Vec2::Y));
        assert!(Hold::find(&wall(1.0), on(0.0, 1.2), 0.42).unwrap().0.is_low());
        assert!(Hold::find(&wall(0.4), on(0.0, 1.2), 0.42).is_none());
    }

    #[test]
    fn there_is_no_room_to_lean_into_a_wall() {
        let world = wall(3.0);
        let eye = on(0.0, 0.55) + Vec3::Y * 1.5;
        // It looks along +X, so the wall is on the left: the right hand is at +Z.
        let yaw = std::f32::consts::FRAC_PI_2;
        assert!(right_of(yaw).y > 0.99);
        assert!(room(&world, eye, yaw, 1.0) > 0.99);
        assert!(room(&world, eye, yaw, -1.0).abs() < 0.4);
    }
}
