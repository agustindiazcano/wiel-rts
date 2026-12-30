//! How the squad goes with the player: on their heels, from cover to cover when they get away, or not at all.
//! Without an order, a soldier of the last two has a post of its own; the first one has none and keeps its place in
//! the ring around the player.

use glam::{Vec2, Vec3};

use super::{Goal, Squad, CALM};
use crate::game::allies::{Ally, Leader, ALLY_ROOF};
use crate::game::ids::MapId;
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::world::World;

/// The player gets this far before the squad moves.
pub const REACHES: [f32; 3] = [15.0, 20.0, 25.0];
/// How close to the player the new places are looked for.
const NEAR: f32 = 9.0;
/// Nobody goes this far between two frames on foot.
const JUMP: f32 = 2.0;
/// Going up or down counts more than going away: somebody on another floor is out of touch sooner.
const UPWARD: f32 = 2.0;

/// What the soldiers without an order do when the player goes away.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Follow {
    /// Step by step.
    Close,
    /// They stay in their cover, and run to the next one when the player is out of reach.
    #[default]
    Bounds,
    /// They stay.
    Stay,
}

impl Follow {
    pub const ALL: [Self; 3] = [Self::Close, Self::Bounds, Self::Stay];

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Close => "CLOSE",
            Self::Bounds => "BOUNDS",
            Self::Stay => "STAY",
        }
    }
}

fn apart(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length() + (a.y - b.y).abs() * UPWARD
}

/// Feet of somebody at `p`, `y` over the ground.
fn on_ground(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y)
}

impl Squad {
    /// For another battle: nothing of the last one but how they follow.
    pub fn renewed(&self) -> Self {
        Self { follow: self.follow, chosen: self.chosen, reach: self.reach, ..Self::default() }
    }

    /// How the squad follows on `map` until the player says otherwise. The missions of corridors count who is inside a
    /// lift or behind a gate when it closes: there they go together.
    pub fn enter(&mut self, map: MapId) {
        if !self.chosen {
            self.follow = if matches!(map, MapId::Hollow | MapId::Vault) { Follow::Close } else { Follow::default() };
        }
    }

    /// Gives every soldier without an order its post, or takes it away.
    pub(super) fn hold_posts(&mut self, allies: &mut [Ally], leader: Leader, world: &World, nav: &Nav) {
        // Over the roofs and through the lifts of BIG CITY they go together.
        let together = self.follow == Follow::Close || world.city.is_some() && (leader.y > ALLY_ROOF || world.indoors(on_ground(leader.pos, leader.y)));
        let there = Vec3::new(leader.pos.x, leader.y, leader.pos.y);
        for i in 0..allies.len() {
            let a = &mut allies[i];
            let jumped = std::mem::replace(&mut a.brain.seen, a.pos).distance(a.pos) > JUMP;
            if jumped && a.brain.post.take().is_some() {
                // The map put it somewhere else: it belongs there now.
                a.brain.leave_cover();
            }
            if together || a.order_pos.is_some() || !a.ready() {
                (a.brain.post, a.brain.summoned) = (None, false);
                continue;
            }
            let here = on_ground(a.pos, a.lift);
            // The place where it took cover is its post from then on, also when the shooting ends.
            let covered = a.brain.spot.filter(|_| a.brain.goal == Goal::Cover).map(|s| on_ground(s.at, a.lift));
            let post = *a.brain.post.insert(covered.or(a.brain.post).unwrap_or(here));
            let far = self.follow == Follow::Bounds && apart(post, there) > self.reach;
            if (a.brain.summoned || far) && leader.health > 0.0 {
                self.join(i, allies, leader, world, nav);
            }
        }
    }

    /// A new post for soldier `i` next to the player: behind something, if there is any.
    fn join(&mut self, i: usize, allies: &mut [Ally], leader: Leader, world: &World, nav: &Nav) {
        let a = &allies[i];
        let inside = |p: Vec2, y: f32| world.town.as_ref().is_some_and(|t| t.inside(on_ground(p, y)).is_some());
        // Of the leader, over the ground
        let height = leader.y - terrain_height(leader.pos.x, leader.pos.y);
        let level = a.lift == 0.0 && height.abs() < 0.01 && !inside(leader.pos, 0.0);
        let mut post = None;
        if level {
            // Where the enemy is, or what lies ahead
            let fight = self.calm < CALM;
            let ahead = (leader.pos - a.pos).normalize_or(Vec2::Y);
            let threat = self.threat.filter(|_| fight).unwrap_or(leader.pos + ahead * 40.0);
            let spot = self.search(i, allies, threat, leader.pos, NEAR, 0.0, world, nav);
            if spot.is_none() && self.starved {
                // Next frame: the post it had is as good until then.
                self.starved = false;
                return;
            }
            post = spot.map(|s| on_ground(s.at, 0.0));
            if fight {
                allies[i].brain.leave_cover();
                (allies[i].brain.spot, allies[i].brain.goal) = (spot, if spot.is_some() { Goal::Dash } else { Goal::Escort });
                allies[i].brain.since = 0.0;
            }
        }
        let a = &mut allies[i];
        let post = post.unwrap_or_else(|| {
            let ring = leader.pos + Vec2::from_angle(a.formation_angle) * (3.4 + (i as f32).sqrt() * 0.85);
            let free = nav.clear_to(on_ground(leader.pos, height), on_ground(ring, height));
            on_ground(if free { ring } else { leader.pos }, height)
        });
        if !level || self.calm >= CALM {
            a.brain.leave_cover();
        }
        (a.brain.post, a.brain.summoned, a.brain.manual) = (Some(post), false, false);
    }

    /// Soldiers whose cover may be gone look again at once.
    pub(super) fn heed_changes(&mut self, allies: &mut [Ally], world: &World) {
        world.changes.since(&mut self.heeded, |lo, hi| {
            for a in allies.iter_mut() {
                let near = |s: Vec2| s.clamp(lo - 1.5, hi + 1.5) == s;
                if a.brain.spot.is_some_and(|s| near(s.at) || near(s.peek)) {
                    (a.brain.shaken, a.brain.think) = (true, 0.0);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests;
