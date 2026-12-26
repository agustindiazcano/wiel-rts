//! Keeping away from what only bites: whoever fights with a gun gives ground while they shoot, and
//! runs for it when it gets too close. Against riflemen that would be useless: there it is cover.

use glam::{Vec2, Vec3};

use crate::game::nav::Nav;
use crate::game::weapons::WeaponKind;
use crate::game::zombie::{ZombieKind, ZombieManager};

/// Whoever retreats goes on until there are this many meters more than the ones that worried them.
const EASE: f32 = 2.5;
/// Closer than this they turn around and run instead of stepping back.
const BREAK: f32 = 3.2;
/// How far each step back is looked at.
const STEP: f32 = 4.0;
/// Ways out that are tried, all around.
const WAYS: usize = 16;

/// Creatures that close in on somebody.
#[derive(Copy, Clone, Debug)]
pub struct Biters {
    pub nearest: f32,
    /// Away from all of them, the closest counting most.
    pub away: Vec2,
}

impl Biters {
    /// Those within `reach` meters of `feet`, if any.
    pub fn around(zombies: &ZombieManager, feet: Vec3, lift: f32, reach: f32) -> Option<Self> {
        let at = Vec2::new(feet.x, feet.z);
        let (mut nearest, mut away) = (f32::INFINITY, Vec2::ZERO);
        zombies.for_each_within(at, reach, |i, _| {
            if zombies.kind_of(i) == ZombieKind::Soldier || !zombies.level_with(i, lift) || !zombies.known(i) {
                return;
            }
            // From its skin: the big ones reach farther.
            let d = zombies.gap(i, at).max(0.2);
            nearest = nearest.min(d);
            away += (at - zombies.position(i)).normalize_or(Vec2::Y) / (d * d);
        });
        nearest.is_finite().then(|| Self { nearest, away: away.normalize_or(Vec2::Y) })
    }
}

/// Distance that a soldier with this weapon wants to a creature.
pub fn comfort(w: WeaponKind) -> f32 {
    if w.is_heavy() || w.is_scoped() {
        9.0
    } else if w.is_handgun() || w.stats().pellets > 1 || w.stats().is_flame {
        5.0
    } else {
        7.5
    }
}

/// Whether to give ground now. `retreating`: it already was.
pub fn wants(b: &Biters, comfort: f32, retreating: bool) -> bool {
    b.nearest < comfort + if retreating { EASE } else { 0.0 }
}

/// Whether to turn and run. `running`: it already was.
pub fn breaks(b: &Biters, running: bool) -> bool {
    b.nearest < BREAK + if running { 1.8 } else { 0.0 }
}

/// Where to step back to, within `leash` of `anchor`. `None`: cornered.
pub fn way_out(b: &Biters, feet: Vec3, anchor: Vec2, leash: f32, nav: &Nav) -> Option<Vec2> {
    let at = Vec2::new(feet.x, feet.z);
    let strayed = at.distance(anchor);
    let mut best: Option<(f32, Vec2)> = None;
    for k in 0..WAYS {
        // Straight back first, then more and more to the sides.
        let turn = (k as f32 / 2.0).ceil() * if k % 2 == 0 { 1.0 } else { -1.0 } * std::f32::consts::TAU / WAYS as f32;
        let dir = Vec2::from_angle(turn).rotate(b.away);
        let gain = dir.dot(b.away);
        let to = at + dir * STEP;
        let far = to.distance(anchor);
        // Sideways at most: never through them. Beyond the leash, only on the way back to it.
        if gain < -0.05 || far > leash && far > strayed - 0.5 {
            continue;
        }
        let score = gain - 0.6 * (far / leash).powi(2);
        if best.is_some_and(|b| b.0 >= score) || !nav.is_free_at(Vec3::new(to.x, feet.y, to.y)) || !nav.clear_to(feet, Vec3::new(to.x, feet.y, to.y)) {
            continue;
        }
        best = Some((score, to));
    }
    best.map(|b| b.1)
}
