//! What an explosion does to a body, from the distance, its power, the weight and what is in between: it takes a step
//! back, flies, or is torn apart. The same for hostiles, the squad and the player.

use glam::Vec3;

use super::world::World;

/// A blast that takes this share of the health of whoever it kills leaves no body, if it is this close.
pub const TEARS: f32 = 0.60;
pub const NEAR: f32 = 0.55;
/// Speed of somebody of `PERSON` kilos in the middle of a blast, by the root of its damage, and the most.
const SPEED: f32 = 0.80;
const FASTEST: f32 = 13.0;
const PERSON: f32 = 80.0;
/// A smaller explosion than this, in meters, has less air to push with.
const FULL: f32 = 4.0;
/// From these speeds on they fly, or take a step back.
const FLIES: f32 = 4.5;
const FELT: f32 = 0.8;
/// Share of the damage that gets to whoever is behind something solid.
const BEHIND: f32 = 0.15;

#[derive(Copy, Clone, Debug)]
pub struct Shock {
    pub at: Vec3,
    /// How far it hurts, and how much in the middle.
    pub radius: f32,
    pub damage: f32,
}

/// Speeds in m/s, away from the blast.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Level {
    Nothing,
    /// A step back, along the ground.
    Pushed(Vec3),
    /// It flies, alive or dead: for `Tumble::fall`.
    Thrown(Vec3),
    /// Nothing is left of it.
    Torn,
}

impl Shock {
    /// How much of it gets to somebody with the feet at `feet`: 1 in the open, 0 behind a wall.
    pub fn open(&self, world: &World, feet: Vec3, tall: f32) -> f32 {
        let from = self.at + Vec3::Y * 0.15;
        // A drum or a crate that blows up does not cover from itself.
        let mut inside = false;
        world.boxes_between(from - 0.02, from + 0.02, |b| inside |= from.cmpge(b.min).all() && from.cmple(b.max).all());
        let slack = if inside { 1.1 } else { 0.08 };
        let seen = [0.18, 0.55, 0.92].into_iter().filter(|h| {
            let body = feet + Vec3::Y * (tall * h);
            let to = from - body;
            let d = to.length();
            if d < slack + 0.05 {
                return true;
            }
            let dir = to / d;
            world.trace(body, dir, d - slack).is_none() && world.trace_low(from, -dir, d).is_none() && world.trace_low(body, dir, d).is_none()
        });
        seen.count() as f32 / 3.0
    }

    /// Damage at `share` of its radius (0 in the middle, 1 at the edge), with what `open` lets by.
    pub fn hurts(&self, share: f32, open: f32) -> f32 {
        self.damage * (1.0 - 0.67 * share) * (BEHIND + (1.0 - BEHIND) * open)
    }

    /// What it does to a body of `weight` kilos whose middle is at `body`. `lost` is the damage that it took over all
    /// its health, and `killed` whether it died of it.
    pub fn level(&self, body: Vec3, share: f32, open: f32, weight: f32, lost: f32, killed: bool) -> Level {
        if killed && lost > TEARS && share < NEAR && open > 0.5 {
            return Level::Torn;
        }
        let speed = SPEED * self.damage.max(0.0).sqrt() * (self.radius / FULL).min(1.0) * (1.0 - share).max(0.0) * open * (PERSON / weight.max(1.0)).powf(0.6);
        let speed = speed.min(FASTEST);
        let way = Vec3::new(body.x - self.at.x, 0.0, body.z - self.at.z).normalize_or(Vec3::Z);
        if speed >= FLIES {
            Level::Thrown(way * speed + Vec3::Y * (speed * 0.45))
        } else if speed >= FELT {
            Level::Pushed(way * speed)
        } else {
            Level::Nothing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRENADE: Shock = Shock { at: Vec3::ZERO, radius: 5.0, damage: 130.0 };

    fn level(share: f32, weight: f32, open: f32, killed: bool) -> Level {
        GRENADE.level(Vec3::new(0.0, 1.0, 3.0), share, open, weight, 0.9, killed)
    }

    #[test]
    fn distance_weight_and_walls_decide_the_level() {
        assert!(matches!(level(0.2, 80.0, 1.0, false), Level::Thrown(v) if v.z > 5.0 && v.y > 2.0));
        assert!(matches!(level(0.7, 80.0, 1.0, false), Level::Pushed(v) if v.y == 0.0 && v.z > 1.0));
        assert_eq!(level(1.0, 80.0, 1.0, false), Level::Nothing);
        assert!(matches!(level(0.2, 380.0, 1.0, false), Level::Pushed(_)));
        assert_eq!(level(0.2, 80.0, 0.0, true), Level::Nothing);
        assert_eq!(level(0.2, 80.0, 1.0, true), Level::Torn);
        assert!(matches!(level(0.6, 60.0, 1.0, true), Level::Pushed(_)));
    }

    #[test]
    fn what_is_in_between_protects() {
        use crate::game::ids::MapId;
        let world = World::generate(MapId::Town);
        // Across a wall of a building: outside and inside of the first one.
        let b = &world.town.as_ref().unwrap().buildings[0];
        let z = b.lo.y;
        // Along the wall, except for its doors and what stands in the street.
        let open = |from: f32, to: f32| -> Vec<f32> {
            let x = |k: usize| b.lo.x + 0.7 + k as f32 * (b.hi.x - b.lo.x - 1.4) / 11.0;
            (0..12).map(|k| Shock { at: Vec3::new(x(k), 0.3, z + from), radius: 5.0, damage: 200.0 }.open(&world, Vec3::new(x(k), 0.0, z + to), 1.8)).collect()
        };
        let (outside, through) = (open(-0.8, -2.3), open(-0.8, 1.0));
        assert!(outside.iter().filter(|o| **o == 1.0).count() >= 6, "nothing is in between: {outside:?}");
        // Of this front, that has windows and a door, five of the twelve places are wall; a window only covers the legs.
        assert!(through.iter().filter(|o| **o == 0.0).count() >= 5, "the wall lets it by: {through:?}");
        assert!(GRENADE.hurts(0.0, 0.0) < 0.2 * GRENADE.hurts(0.0, 1.0));
    }
}
