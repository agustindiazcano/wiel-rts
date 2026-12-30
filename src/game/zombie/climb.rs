//! Hostiles against a wall. Some of the aliens climb it. The infected cannot: when no path is left,
//! or their prey is up there, they press against it, the ones behind step on them, and the heap grows
//! until somebody reaches the edge.
//!
//! Only where the ground is the only floor: TOWN has its own stairs, on BIG CITY nothing is low enough,
//! and on the open maps the walls that the player builds have to be torn down.

use glam::{Vec2, Vec3};

use super::{ZombieKind, ZombieManager, CLAW_REACH};
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::world::World;

/// Highest wall that anybody gets over.
const TOP: f32 = 4.6;
/// Meters per second that an alien climbs, and somebody of a heap.
const SCALE: f32 = 5.6;
const HAUL: f32 = 1.7;
/// Edge that an infected pulls itself over.
const PULL: f32 = 1.25;
/// How high the back of somebody is over their feet, once they are stepped on.
const BACK: f32 = 0.72;
/// Bodies at the wall that it takes to step on them.
const CROWD: u32 = 2;
/// Seconds between two looks at the way over a wall.
const LOOK: f32 = 0.35;
/// Lower than this, a step.
const STEP: f32 = 0.35;
const GRAVITY: f32 = 12.0;

#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Hold {
    /// Height of the edge that it is climbing to, and the way over it.
    pub(super) edge: Option<(f32, Vec2)>,
    /// How long it has pressed against a wall, up to 1.
    pub press: f32,
    pub(super) fall: f32,
    look: f32,
    /// Goes straight over what is in the way.
    bold: bool,
}

/// What the bodies around offer to whoever climbs a heap.
#[derive(Copy, Clone, Debug, Default)]
pub(super) struct Heap {
    /// Highest back under its feet.
    floor: f32,
    /// Highest back that it could step on now.
    step: f32,
    pressed: u32,
}

impl ZombieManager {
    /// Climbs walls, crates, vehicles, and hive spires by itself (Xeno Shambler/Runner/Warrior & Mantis).
    pub(super) fn climber(&self, i: usize) -> bool {
        let kind = self.kind[i];
        let agile = kind == ZombieKind::Mantis
            || kind == ZombieKind::Spitter
            || kind.is_xeno(self.kin(i)) && matches!(kind, ZombieKind::Shambler | ZombieKind::Runner | ZombieKind::Warrior);
        agile && !self.flesh[i].harm.crippled()
    }

    /// Climbs over the others.
    fn heaps(&self, i: usize) -> bool {
        self.kind[i].infects(self.kin(i)) && !self.flesh[i].harm.crippled()
    }

    fn has_walls(&self) -> bool {
        // Over the walls of a closed place there is a ceiling.
        !(self.storeys || self.open || self.roams || self.closed || self.vaulted)
    }

    /// In a heap, or on top of something: the bodies below do not push it away.
    pub(super) fn off_ground(&self, i: usize) -> bool {
        self.flesh[i].hold.press > 0.0 || self.flesh[i].hold.edge.is_some() || self.lift[i] > 0.3 && !self.storeys
    }

    /// Neighbor `j`, at `d` meters, as a step for `i`, which goes toward `dir`.
    pub(super) fn lean_on(&self, i: usize, j: usize, dir: Vec2, d: f32, heap: &mut Heap) {
        let (mine, back) = (self.lift[i], self.lift[j] + BACK * self.scale[j]);
        if back <= mine + 0.18 && d < 0.62 {
            heap.floor = heap.floor.max(back);
        }
        if self.flesh[j].hold.press <= 0.0 || (self.position(j) - self.position(i)).dot(dir) < 0.35 * d {
            return;
        }
        if self.lift[j] <= mine + 0.2 && d < 1.15 {
            heap.pressed += 1;
        }
        if back > mine + 0.3 && back < mine + 1.15 && d < 0.95 {
            heap.step = heap.step.max(back);
        }
    }

    /// Whether hostile `i` goes straight for `goal`, whatever is in between.
    pub(super) fn goes_over(&mut self, i: usize, goal: Vec2, rise: f32, dt: f32, world: &World, nav: &Nav) -> bool {
        if !self.has_walls() {
            return false;
        }
        if self.lift[i] > 0.3 || self.flesh[i].hold.edge.is_some() {
            return true;
        }
        let climber = self.climber(i);
        if !climber && !self.heaps(i) {
            return false;
        }
        // Do not let straight-line obstacle climbing override active flanking or retreat schedules
        // while far from the target or exposed to gunfire/view cones.
        if climber && !nav.is_shut(self.position(i)) && rise <= CLAW_REACH {
            let sched = self.mind[i].schedule;
            if matches!(sched, crate::game::wits::ScheduleId::FlankCommit | crate::game::wits::ScheduleId::FallBack) {
                self.flesh[i].hold.bold = false;
                return false;
            }
        }
        let pos = self.position(i);
        let mut hold = self.flesh[i].hold;
        hold.look -= dt;
        if hold.look <= 0.0 {
            hold.look = LOOK * (0.8 + 0.4 * self.tint_var[i]);
            let to = goal - pos;
            let d = to.length();
            let hot_lane = nav.tactical.line_threat(pos, goal) >= 24;
            hold.bold = if nav.clear(pos, goal) && rise <= CLAW_REACH {
                false
            } else if climber {
                // Only vault straight over cover when shut in, target is elevated, or close/unwatched;
                // otherwise let `chase()` route around the flank first!
                let may_vault = rise > CLAW_REACH || nav.is_shut(pos) || (d < 10.5 && !hot_lane);
                if may_vault {
                    let eye = self.feet(i) + Vec3::Y * TOP;
                    let way = Vec3::new(to.x, 0.0, to.y) / d.max(0.1);
                    world.trace(eye, way, d.min(18.0)).is_none()
                } else {
                    false
                }
            } else {
                rise > CLAW_REACH && d < 5.0 || nav.is_shut(pos)
            };
        }
        self.flesh[i].hold = hold;
        hold.bold
    }

    /// Moves hostile `i` by `vel`. `goal` is what it is after.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn advance(&mut self, i: usize, pos: Vec2, vel: Vec2, goal: Option<Vec2>, heap: Heap, world: &World, dt: f32) -> Vec2 {
        let (radius, feet) = (self.radius[i], self.feet(i).y);
        let mut hold = self.flesh[i].hold;
        let grounded = self.lift[i] <= 0.02 && hold.edge.is_none();
        // AvP flank-wall climbing: agile climbers scale walls, crates, trucks, and hive rocks
        // along their FLANKING movement vector too—not only when charging dead straight!
        let flanks = self.climber(i) && vel.length_squared() > 0.25;
        let can_climb_flank = self.has_walls() && flanks;
        if self.storeys || (grounded && !hold.bold && !can_climb_flank) {
            if let Some(y) = crate::game::soil::climb_out(pos, pos + vel * dt, feet, dt) {
                self.lift[i] = y - terrain_height(pos.x, pos.y);
                return pos;
            }
            let p = world.settle(pos + vel * dt, radius, feet);
            self.tread(i, p, feet, world, dt);
            self.flesh[i].hold.press = 0.0;
            return p;
        }
        if let Some((edge, way)) = hold.edge {
            if goal.is_some() {
                let mut p = pos;
                let mut y = feet;
                if feet < edge {
                    y = (feet + if self.climber(i) { SCALE } else { HAUL } * dt).min(edge + 0.01);
                } else {
                    // Over the edge, until there is something under its feet.
                    p = world.resolve_circle_above(pos + way * 2.6 * dt, 0.2, feet + STEP);
                    if p.distance(pos) < 0.5 * dt || world.support(p, feet + STEP) > edge - 0.15 {
                        hold.edge = None;
                    }
                }
                hold.fall = 0.0;
                self.flesh[i].hold = hold;
                self.lift[i] = y - terrain_height(p.x, p.y);
                return p;
            }
            hold.edge = None;
        }
        let wish = pos + vel * dt;
        // Up there the body squeezes along the edges.
        let thick = if self.lift[i] > 0.3 { radius.min(0.4) } else { radius };
        let p = world.resolve_circle_above(wish, thick, feet + STEP);
        let mut pressed = false;
        let climb_dir = if flanks {
            Some(vel.normalize_or_zero())
        } else {
            goal.map(|g| (g - pos).normalize_or_zero())
        };
        if let Some(to) = climb_dir {
            let into = (wish - p).normalize_or_zero();
            // Only walls on the side of the prey: after a slash it would climb out of the room it had got into.
            let inward = goal.is_none_or(|g| into.dot(g - pos) > 0.0);
            if (wish - p).length() > 0.25 * vel.length() * dt && into.dot(to) > 0.2 && inward {
                let ahead = pos + into * (radius + 0.35);
                let edge = world.support(ahead, feet + TOP);
                let rise = edge - feet;
                let over = Vec3::new(pos.x, edge + 0.5, pos.y);
                if rise > STEP && world.trace(over, Vec3::new(into.x, 0.0, into.y), radius + 0.8).is_none() {
                    pressed = true;
                    if self.climber(i) || rise < PULL && hold.press > 0.25 {
                        hold.edge = Some((edge, into));
                    }
                }
            }
            // Behind the first row, those who lean on it are part of the heap too.
            pressed |= heap.pressed > 0 && self.heaps(i);
        }
        hold.press = if pressed { (hold.press + dt).min(1.0) } else { (hold.press - 2.0 * dt).max(0.0) };

        let ground = terrain_height(p.x, p.y);
        let mut floor = world.support(p, feet + STEP);
        if self.heaps(i) {
            floor = floor.max(ground + heap.floor);
            if heap.pressed >= CROWD && heap.step > 0.0 {
                // A foot on the back of the one in front
                let y = (feet + HAUL * dt).min(ground + heap.step + 0.02);
                hold.fall = 0.0;
                self.flesh[i].hold = hold;
                self.lift[i] = y.max(floor) - ground;
                return p;
            }
        }
        hold.fall = if feet > floor + 0.02 { hold.fall + GRAVITY * dt } else { 0.0 };
        let y = if feet < floor { (feet + 3.0 * dt).min(floor) } else { (feet - hold.fall * dt).max(floor) };
        self.flesh[i].hold = hold;
        self.lift[i] = (y - ground).max(0.0);
        p
    }

    /// A body that died up there comes down.
    pub(super) fn topple(&mut self, i: usize, world: &World, dt: f32) {
        if self.lift[i] <= 0.0 || !(self.has_walls() || self.closed) || self.kind[i].beast().is_some_and(|_| self.kind[i] != ZombieKind::Mantis) || self.is_moved(i) {
            return;
        }
        let feet = self.feet(i).y;
        let p = world.resolve_circle_above(self.position(i), 0.2, feet + STEP);
        let ground = terrain_height(p.x, p.y);
        let floor = world.support(p, feet + STEP);
        let hold = &mut self.flesh[i].hold;
        hold.fall += GRAVITY * dt;
        let y = (feet - hold.fall * dt).max(floor);
        if y <= floor {
            hold.fall = 0.0;
        }
        (self.pos_x[i], self.pos_z[i], self.lift[i]) = (p.x, p.y, y - ground);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::zombie::{Bite, Prey};
    use crate::game::ids::{MapId, MeshId};
    use crate::game::world::StaticProp;

    const DT: f32 = 1.0 / 60.0;

    /// A square of walls of `height` around the origin, with nothing else on the map.
    fn fort(height: f32) -> World {
        let mut world = World::generate(MapId::PhysicsLab);
        crate::game::models::set_ground_profile(crate::game::models::GroundProfile::Lab);
        let model: StaticProp = world.props[0].clone();
        world.props.clear();
        for (x, z, w, d) in [(0.0, 6.0, 12.6, 0.6), (0.0, -6.0, 12.6, 0.6), (6.0, 0.0, 0.6, 12.6), (-6.0, 0.0, 0.6, 12.6)] {
            let mut p = model.clone();
            p.mesh = MeshId::Box;
            p.collider = Some(wiel_engine::math::Aabb { min: Vec3::new(x - w * 0.5, 0.0, z - d * 0.5), max: Vec3::new(x + w * 0.5, height, z + d * 0.5) });
            p.blocks_bullets = true;
            world.props.push(p);
        }
        world.index_colliders();
        world
    }

    /// Runs `n` hostiles of a kind against the fort for a while. Returns how many got in, and the
    /// highest that somebody stood outside.
    fn storm(height: f32, n: usize, xeno: bool, seconds: f32) -> (usize, f32) {
        let world = fort(height);
        let mut nav = Nav::new(&world);
        let mut mgr = ZombieManager::new();
        mgr.set_map(&world);
        (mgr.to_spawn, mgr.hold) = (0, true);
        for k in 0..n {
            let at = Vec2::new((k % 6) as f32 * 0.8 - 2.0, 9.0 + (k / 6) as f32);
            if xeno { mgr.settle_xeno(at, ZombieKind::Runner, 0) } else { mgr.settle(at, ZombieKind::Shambler, 0) }
        }
        let prey = [Prey::default()];
        let (mut bites, mut high): (Vec<Bite>, f32) = (Vec::new(), 0.0);
        for _ in 0..(seconds / DT) as usize {
            nav.begin_frame();
            nav.update_prey(DT, std::iter::once(Vec3::ZERO));
            mgr.update(DT, Vec2::ZERO, &prey, &world, &mut nav, &mut bites);
            for i in 0..n {
                if mgr.position(i).y > 6.3 {
                    high = high.max(mgr.lift[i]);
                }
            }
        }
        let inside = (0..n).filter(|&i| mgr.position(i).abs().max_element() < 5.7 && mgr.lift[i] < 0.1).count();
        (inside, high)
    }

    #[test]
    fn aliens_climb_a_wall_alone() {
        let (inside, _) = storm(3.2, 3, true, 8.0);
        assert_eq!(inside, 3);
        // But not any wall
        assert_eq!(storm(7.0, 3, true, 8.0).0, 0);
    }

    #[test]
    fn the_infected_need_a_heap() {
        let (few, _) = storm(3.2, 3, false, 25.0);
        assert_eq!(few, 0, "three cannot make a heap high enough");
        let (many, high) = storm(3.2, 36, false, 40.0);
        assert!(many >= 4, "only {many} got in, the heap reached {high}");
        assert!(high > 1.4);
    }
}
