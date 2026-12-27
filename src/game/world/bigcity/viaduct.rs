//! The viaducts of the highways in the world: their models and solids, and how whoever is on them
//! stays there. They are not in the solids of the city, which do not know what is over or under
//! somebody: `World::hold` and the floors of `inside` ask `models::viaduct` instead.

use glam::{Vec2, Vec3};

use super::{Lots, Solid, WHITE};
use crate::game::ids::MeshId;
use crate::game::models::bigcity::{middle, sides, Side};
use crate::game::models::terrain_height;
use crate::game::models::viaduct::{self, Line, Part};
use crate::game::world::World;

/// How far under a roadway the feet of who walks up to it can be, and something with wheels already
/// on it: its nose is far from its middle.
pub(super) const STEP: f32 = 0.7;
const REACH: f32 = 2.5;

/// Puts together the viaducts of a block: each one belongs to the block on its -X or -Z side.
pub(super) fn raise(l: &mut Lots, ix: i32, iz: i32) {
    let (c, s) = (middle(ix, iz), sides(ix, iz));
    for (line, side, u) in [(Line::Beach, s[1], c.z), (Line::Country, s[3], c.x)] {
        if side != Side::Highway {
            continue;
        }
        for (part, at, back) in viaduct::parts(line, u).into_iter().flatten() {
            let mesh = match part {
                Part::Span => MeshId::ViaductSpan,
                Part::Join => MeshId::ViaductJoin,
                Part::Rise => MeshId::ViaductRise,
                Part::Foot => MeshId::ViaductFoot,
                Part::Ramp => MeshId::ViaductRamp,
            };
            let p = line.world(0.0, at);
            l.draw(mesh, Vec3::new(p.x, 0.0, p.y), line.yaw() + if back { std::f32::consts::PI } else { 0.0 }, Vec3::ONE, WHITE);
        }
        viaduct::solids(line, u - 32.0, u + 32.0, |aabb, stops_bullets| l.solids.push(Solid { aabb, stops_bullets }));
    }
}

/// Height of the deck over `p`.
pub(super) fn deck(p: Vec2) -> f32 {
    viaduct::at(p, f32::MAX, 0.0).map_or(0.0, |d| d.y)
}

impl World {
    /// The highway that holds something with wheels at `at`, if it is on one.
    fn wheels_on(&self, at: Vec3) -> bool {
        self.city.is_some() && viaduct::at(Vec2::new(at.x, at.z), at.y, STEP).is_some()
    }

    /// `resolve_circle` for a part of something with wheels whose middle is at `from`: on a highway,
    /// its walls stop it and what is under it does not.
    pub fn hold(&self, p: Vec2, radius: f32, from: Vec3) -> Vec2 {
        let reach = if self.wheels_on(from) { REACH } else { STEP };
        match viaduct::at(p, from.y, reach).filter(|_| self.city.is_some()) {
            Some(on) => on.keep(radius),
            None => self.resolve_circle(p, radius),
        }
    }

    /// Height of the road at `p` for something with wheels whose middle is at `from`.
    pub fn road(&self, p: Vec2, from: Vec3) -> f32 {
        let reach = if self.wheels_on(from) { REACH } else { STEP };
        viaduct::at(p, from.y, reach).filter(|_| self.city.is_some()).map_or_else(|| terrain_height(p.x, p.y), |on| on.y)
    }

    /// Somebody at `p` is up on a highway.
    pub fn on_highway(&self, p: Vec3) -> bool {
        self.city.is_some() && viaduct::at(Vec2::new(p.x, p.z), p.y, STEP).is_some_and(|on| on.aloft())
    }
}
