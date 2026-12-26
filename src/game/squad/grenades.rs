//! When a soldier of the squad throws a hand grenade on their own: at several together, or at a
//! rifleman that bullets do not reach. Never close to one of their own.

use glam::Vec2;

use super::{Say, Squad};
use crate::game::allies::{Ally, Leader};
use crate::game::models::terrain_height;
use crate::game::munitions;
use crate::game::player::Stance;
use crate::game::world::World;
use crate::game::zombie::{ZombieKind, ZombieManager};

/// Whoever is this close to a grenade of the enemy gets away from it.
pub(super) const NEAR: f32 = 6.5;
/// Distances at which it is thrown, room it needs around, and how far it spreads.
const RANGE: std::ops::Range<f32> = 9.0..18.5;
const ROOM: f32 = 8.0;
const SPREAD: f32 = 4.0;
/// It goes on rolling for about this much after it lands.
const ROLL: f32 = 1.4;
/// Hostiles without guns that are worth one.
const WORTH: u32 = 4;
/// Seconds that a rifleman out of sight is still worth one.
const MEMORY: f32 = 3.0;
/// Seconds until anybody throws another, and until the same soldier does.
const REST: f32 = 6.0;
const OWN_REST: f32 = 14.0;

impl Squad {
    pub(super) fn consider_grenade(&mut self, i: usize, dt: f32, allies: &mut [Ally], leader: Leader, world: &World, zombies: &ZombieManager) {
        allies[i].brain.toss -= dt;
        let a = &allies[i];
        if self.toss > 0.0 || a.brain.toss > 0.0 || self.holds_fire() || !a.may_fire() || !a.ready() || a.toss.is_some() || a.leap.is_some() || a.brain.flees || a.stance == Stance::Prone {
            return;
        }
        // Whoever has just hidden is still where everybody saw them.
        let hidden = self.threat.filter(|_| self.armed && self.calm < MEMORY).map(|p| glam::Vec3::new(p.x, terrain_height(p.x, p.y), p.y));
        let Some(foe) = a.brain.target.map(|t| zombies.feet(t)).or(hidden) else { return };
        allies[i].brain.toss = 0.4;
        let a = &allies[i];
        let at = Vec2::new(foe.x, foe.z);
        let indoors = |feet| world.indoors(feet) || world.town.as_ref().is_some_and(|w| w.inside(feet).is_some());
        if !RANGE.contains(&at.distance(a.pos)) || a.kit.inventory.grenades() == 0 || indoors(a.feet()) || indoors(foe) || (foe.y - a.feet().y).abs() > 3.0 {
            return;
        }
        let (mut crowd, mut dug_in) = (0, false);
        zombies.for_each_within(at, SPREAD, |h, _| {
            crowd += if zombies.kind_of(h).is_heavy() { WORTH } else { 1 };
            dug_in |= zombies.kind_of(h) == ZombieKind::Soldier && zombies.in_nook(h);
        });
        let clear = |p: Vec2| p.distance(at) > ROOM;
        if crowd < WORTH && !dug_in || !clear(leader.pos) || !allies.iter().all(|o| clear(o.pos)) {
            return;
        }
        let short = (at - a.pos).normalize_or(Vec2::Y) * ROLL;
        let to = foe - glam::Vec3::new(short.x, 0.0, short.y);
        let from = a.feet() + glam::Vec3::Y * 1.6;
        if !munitions::lob_clears(world, from, to) {
            return;
        }
        (self.toss, allies[i].brain.toss) = (REST, OWN_REST);
        allies[i].toss = Some((to, 0.0));
        let role = allies[i].role;
        self.say(role, Say::FragOut);
    }
}
