//! Who lives in the hives of TERRAFORMATION and HIVE WORLD. Each chamber wakes up when the player gets close and
//! goes back to sleep, with whoever survived, when nobody is around: only what is near exists.

use glam::Vec2;

use crate::game::world::World;
use crate::game::zombie::{ZombieKind, ZombieManager};

/// Distances at which a chamber fills up and empties.
const NEAR: f32 = 58.0;
const FAR: f32 = 96.0;
const KINDS: usize = 4;

struct Nest {
    at: Vec2,
    crew: [(ZombieKind, u8); KINDS],
    awake: bool,
}

#[derive(Default)]
pub struct Nests {
    list: Vec<Nest>,
    /// The queen is dead: no more waves.
    pub cleansed: bool,
}

impl Nests {
    /// `mark`: where the chamber with that letter is, on the maps with a hive.
    pub fn reset(&mut self, mark_at: Option<&dyn Fn(u8) -> Vec2>) {
        self.list.clear();
        self.cleansed = false;
        let Some(mark_at) = mark_at else { return };
        use ZombieKind::{Mantis, Queen, Scarab, Tyrant, Worm};
        let swarm = [(Scarab, 7), (Mantis, 2), (Worm, 0), (Tyrant, 0)];
        let hunters = [(Mantis, 4), (Scarab, 3), (Worm, 1), (Tyrant, 0)];
        let guard = [(Mantis, 3), (Tyrant, 1), (Scarab, 4), (Worm, 0)];
        let pit = [(Worm, 2), (Scarab, 4), (Tyrant, 1), (Mantis, 0)];
        let court = [(Queen, 1), (Tyrant, 2), (Mantis, 3), (Worm, 0)];
        for (mark, crew) in [(b'a', swarm), (b'b', swarm), (b'c', hunters), (b'd', hunters), (b'e', guard), (b'f', pit), (b'g', pit), (b'Q', court)] {
            self.list.push(Nest { at: mark_at(mark), crew, awake: false });
        }
    }

    /// Living creatures of the hive, awake or not.
    pub fn left(&self, zombies: &ZombieManager) -> usize {
        self.list.iter().enumerate().map(|(i, n)| if n.awake { zombies.at_home(i as u8) } else { n.crew.iter().map(|c| c.1 as usize).sum() }).sum()
    }

    /// Returns true in the frame that the queen dies.
    pub fn update(&mut self, player: Vec2, world: &World, zombies: &mut ZombieManager) -> bool {
        for (i, nest) in self.list.iter_mut().enumerate() {
            let d = nest.at.distance(player);
            if !nest.awake && d < NEAR {
                nest.awake = true;
                let mut k = 0;
                for (kind, count) in &mut nest.crew {
                    for _ in 0..std::mem::take(count) {
                        // The first one in the middle, the rest around it
                        let p = nest.at + Vec2::from_angle(k as f32 * 2.4) * 2.4 * (k as f32).sqrt();
                        zombies.settle(world.resolve_circle(p, 1.4), *kind, i as u8);
                        k += 1;
                    }
                }
            } else if nest.awake && d > FAR {
                nest.awake = false;
                zombies.retire(i as u8, |kind| {
                    if let Some(c) = nest.crew.iter_mut().find(|c| c.0 == kind) {
                        c.1 += 1;
                    }
                });
            }
        }
        let court = self.list.last().is_some_and(|n| n.awake) && !zombies.any_alive(ZombieKind::Queen);
        let died = court && !self.cleansed;
        self.cleansed |= died;
        died
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::world::open::hive_mark;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn chambers_keep_their_dead_and_the_queen_ends_it() {
        set_ground_profile(GroundProfile::Planet);
        let world = World::generate(MapId::Terraformation);
        let mut zombies = ZombieManager::new();
        zombies.set_map(&world);
        let mut nests = Nests::default();
        nests.reset(Some(&hive_mark));
        let all = nests.left(&zombies);
        assert_eq!(zombies.alive_count(), 0);
        let (door, away) = (hive_mark(b'a'), Vec2::new(0.0, -300.0));
        assert!(!nests.update(door, &world, &mut zombies));
        let awake = zombies.alive_count();
        assert!(awake >= 9 && zombies.remaining_in_wave() == 0 && nests.left(&zombies) == all);
        zombies.blast(glam::Vec3::new(door.x, 0.5, door.y), 3.0, 1.0e5, &world, &mut Vec::new());
        let left = nests.left(&zombies);
        assert!(left < all);
        nests.update(away, &world, &mut zombies);
        assert_eq!((zombies.alive_count(), nests.left(&zombies)), (0, left));
        assert!(!nests.update(hive_mark(b'Q'), &world, &mut zombies) && zombies.any_alive(ZombieKind::Queen));
        let q = hive_mark(b'Q');
        zombies.blast(glam::Vec3::new(q.x, 0.5, q.y), 12.0, 1.0e6, &world, &mut Vec::new());
        assert!(nests.update(q, &world, &mut zombies) && nests.cleansed);
        assert!(!nests.update(q, &world, &mut zombies));
    }
}
