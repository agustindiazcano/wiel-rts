//! Jumping over what is in the way: the squad, enemy riflemen and the quick creatures vault low walls
//! and climb over what is taller, when going around would take longer. The player does it by hand, in
//! `player.rs`.

use glam::{Vec2, Vec3};

use crate::game::gait::Breath;
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::world::World;

/// Under this height it is one jump; over it, hands first. Nobody climbs more than the second one,
/// except xenomorphs which can scale taller walls and vehicles.
pub const VAULT: f32 = 1.35;
pub const CLIMB: f32 = 2.4;
pub const XENO_CLIMB: f32 = 3.0;
/// How far ahead somebody notices something to jump over, and the thickest that they cross.
const AHEAD: f32 = 5.0;
const THICK: f32 = 3.4;
const BODY: f32 = 0.42;
/// Lower than this one walks over it, or there is nothing there.
const FLOOR: f32 = 0.35;
/// It has to go on for this long to each side, or it is quicker to go around.
const WIDE: f32 = 1.9;
/// Ground that is lower or higher than this on the other side is no place to land.
const DROP: f32 = 0.9;
/// Seconds that somebody may take to get to where the jump starts.
const PATIENCE: f32 = 2.5;
const COST: f32 = 6.0;

/// A jump, from the run-up to the landing.
#[derive(Copy, Clone, Debug)]
pub struct Leap {
    pub from: Vec3,
    pub to: Vec3,
    /// Height of what is crossed, over the feet at the start.
    top: f32,
    /// Below 0, on the way to `from`; then from 0 to 1.
    t: f32,
    time: f32,
}

fn smooth(a: f32, b: f32, t: f32) -> f32 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn on_ground(p: Vec2) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y), p.y)
}

/// Height of the tallest thing that touches a body at `p`, over the ground.
fn top_at(world: &World, p: Vec2) -> f32 {
    let ground = terrain_height(p.x, p.y);
    let mut top = 0.0f32;
    world.near(p, BODY, |c| {
        if c.intersects_circle_xz(p, BODY) {
            top = top.max(c.max.y - ground);
        }
    });
    if let Some(town) = &world.town {
        town.street(p, BODY, |c| top = top.max(c.max.y - ground));
    }
    top
}

/// What to jump over on the straight way from `pos` to `goal`, both on the ground, if it is worth it.
pub fn plan(world: &World, nav: &Nav, pos: Vec2, goal: Vec2, highest: f32) -> Option<Leap> {
    const STEP: f32 = 0.2;
    let to = goal - pos;
    let far = to.length();
    if far < 1.6 || nav.clear(pos, goal) {
        return None;
    }
    let dir = to / far;
    let reach = far.min(AHEAD);
    let (mut start, mut top) = (None, 0.0f32);
    let mut s = 0.0;
    while s < reach + THICK {
        let p = pos + dir * s;
        let high = top_at(world, p);
        match start {
            None if high > FLOOR => {
                if s > reach {
                    return None;
                }
                start = Some((s - STEP).max(0.0));
                top = high;
            }
            None => {}
            Some(_) if high > FLOOR => top = top.max(high),
            Some(a) => {
                // Clear again: this is the other side.
                let (from, land) = (pos + dir * a, pos + dir * (s + 0.12));
                let mid = pos + dir * ((a + s) * 0.5);
                let side = dir.perp() * WIDE;
                let wide = [mid + side, mid - side].into_iter().all(|q| top_at(world, q) > FLOOR);
                let (g0, g1) = (on_ground(from), on_ground(land));
                let firm = (g0.y - g1.y).abs() < DROP && world.resolve_circle(land, BODY).distance_squared(land) < 0.03;
                let thin = s - a <= THICK;
                if top > highest || !wide || !firm || !thin || land.distance(goal) > far {
                    return None;
                }
                let time = if top <= VAULT { 0.55 + 0.10 * (s - a) } else { 0.75 + 0.30 * top + 0.12 * (s - a) };
                return Some(Leap { from: g0, to: g1, top, t: -PATIENCE, time });
            }
        }
        if top > highest {
            return None;
        }
        s += STEP;
    }
    None
}

impl Leap {
    /// Still running up to it: where to go.
    pub fn run_up(&self) -> Option<Vec2> {
        (self.t < 0.0).then(|| Vec2::new(self.from.x, self.from.z))
    }

    /// A moment of the run-up. False when it takes too long: something else is in the way.
    pub fn approach(&mut self, dt: f32, pos: Vec2, breath: &mut Breath) -> bool {
        let there = pos.distance_squared(Vec2::new(self.from.x, self.from.z)) < 0.2 * 0.2;
        if there {
            // Tired, it goes around.
            if !breath.pay(COST) {
                return false;
            }
            (self.t, self.from) = (0.0, on_ground(pos));
            return true;
        }
        self.t += dt;
        self.t < 0.0
    }

    /// A moment in the air. Returns where the feet are, and whether it has landed.
    pub fn fly(&mut self, dt: f32) -> (Vec3, bool) {
        self.t = (self.t + dt / self.time).min(1.0);
        let t = self.t;
        let flat = self.from.lerp(self.to, smooth(0.18, 0.94, t));
        let base = self.from.y;
        let up = self.top + 0.04;
        // Up before the body crosses, and down after it
        let y = if t < 0.62 { base + up * smooth(0.0, 0.36, t) } else { (base + up) + (self.to.y - base - up) * ((t - 0.62) / 0.38).powi(2) };
        (Vec3::new(flat.x, y, flat.z), t >= 1.0)
    }

    pub fn yaw(&self) -> f32 {
        (self.to.x - self.from.x).atan2(self.to.z - self.from.z)
    }

    /// How folded the body is over the obstacle, and whether the hands are on it.
    pub fn tuck(&self) -> (f32, bool) {
        if self.t < 0.0 {
            return (0.0, false);
        }
        ((self.t * std::f32::consts::PI).sin() * 0.75, self.top > VAULT && self.t < 0.5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::{MapId, MeshId};
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::world::push_prop;

    /// A street with one long wall of a height across it.
    fn walled(high: f32, long: f32) -> (World, Nav) {
        set_ground_profile(GroundProfile::WallStreet);
        let mut world = World::generate(MapId::WallStreet);
        world.props.clear();
        push_prop(&mut world.props, MeshId::Crate, Vec2::new(0.0, 0.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(long, high, 0.8)), true);
        world.index_colliders();
        let nav = Nav::new(&world);
        (world, nav)
    }

    #[test]
    fn low_walls_are_jumped_and_tall_or_short_ones_are_not() {
        let (from, goal) = (Vec2::new(0.0, -3.0), Vec2::new(0.0, 6.0));
        for (high, long, jumps) in [(1.0, 14.0, true), (2.2, 14.0, true), (3.4, 14.0, false), (1.0, 2.0, false)] {
            let (world, nav) = walled(high, long);
            let leap = plan(&world, &nav, from, goal, CLIMB);
            assert_eq!(leap.is_some(), jumps, "{high} m tall, {long} m long: {leap:?}");
            let Some(mut leap) = leap else { continue };
            let wall = world.props[0].collider.unwrap();
            let mut breath = Breath::default();
            assert!(leap.approach(0.016, Vec2::new(leap.from.x, leap.from.z), &mut breath));
            let mut frames = 0;
            loop {
                let (p, done) = leap.fly(0.016);
                // Never through it
                assert!(!(p.z > wall.min.z && p.z < wall.max.z) || p.y > wall.max.y - 0.02, "{high}: {p}");
                frames += 1;
                if done {
                    assert!(p.z > wall.max.z + 0.4 && (p.y - terrain_height(p.x, p.z)).abs() < 0.01);
                    break;
                }
            }
            assert!((25..130).contains(&frames), "{frames} frames");
        }
    }
}
