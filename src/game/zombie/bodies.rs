//! What is left of the hostiles: how long it stays, what it weighs, and how somebody drags it,
//! slings it over a shoulder or throws it.

use glam::{Vec2, Vec3};

use super::{ZombieKind, ZombieManager};
use crate::game::limp::{Limp, Loose};
use crate::game::models::remains::Species;
use crate::game::models::terrain_height;
use crate::game::ragdoll::{Form, form::{Beast, Corpse}};
use crate::game::soldier::{self, Hauling};
use crate::game::world::World;

/// Seconds that a body small enough to be moved stays (long enough for zombies and aliens to feed on it),
/// and how many of them at most in PHOTOREAL and in TOASTER.
pub const LINGER: f32 = 55.0;
pub const MOST: usize = 36;
#[cfg(test)]
pub const FEW: usize = 12;
/// From the feet to where the hands take hold, and from the hands to who pulls.
pub const TO_VEST: f32 = 1.45;
pub const ARM: f32 = 0.55;
const GRAVITY: f32 = 9.81;
/// What the fall of a hostile without a ragdoll takes.
const FALL: f32 = 0.45;
/// Radius of a body against the walls.
const THIN: f32 = 0.25;

/// The body that the player holds. Its index follows the entries that change places.
#[derive(Copy, Clone, Debug)]
pub struct Held {
    pub index: usize,
    /// Feet and heading of the carrier, with the body over the shoulder. `None`: it drags it.
    pub slung: Option<(Vec3, f32)>,
    /// Too close to the camera to draw it.
    pub unseen: bool,
}

/// Follows what pulls from `hand`: the feet stay `len` meters behind, wherever they were.
pub fn trail(hand: Vec2, feet: Vec2, len: f32) -> Vec2 {
    hand + (feet - hand).normalize_or(Vec2::Y) * len
}

impl ZombieManager {
    /// Kilograms of hostile `i`, if hands can move it at all.
    pub fn body_mass(&self, i: usize) -> Option<f32> {
        let xeno = self.kind[i].is_xeno(self.kin(i));
        let mass = match self.kind[i] {
            ZombieKind::Shambler => if xeno { 85.0 } else { 72.0 },
            ZombieKind::Runner => 62.0,
            ZombieKind::Soldier => 88.0,
            ZombieKind::Warrior => 115.0,
            ZombieKind::Brute => if xeno { 210.0 } else { 150.0 },
            ZombieKind::Android => 130.0,
            _ => return None,
        };
        Some(mass)
    }

    /// People fall on their backs and creatures on their faces: which way the head points.
    fn head_ahead(&self, i: usize) -> f32 {
        if self.kind[i] == ZombieKind::Soldier { -1.0 } else { 1.0 }
    }

    /// Whether somebody lying at `at` is in the line of fire, or about to be stepped on.
    pub fn threatens(&self, at: Vec3, world: &World) -> bool {
        const CLOSE: f32 = 14.0;
        const SEEN: f32 = 45.0;
        let (p, mut looks) = (Vec2::new(at.x, at.z), 8);
        for i in 0..self.death_timer.len() {
            let d = self.position(i).distance(p);
            if !self.fights(i) || d > SEEN {
                continue;
            }
            if d < CLOSE {
                return true;
            }
            if looks > 0 {
                looks -= 1;
                let (eye, low) = (self.feet(i) + Vec3::Y * 1.5, at + Vec3::Y * 0.4);
                let to = low - eye;
                let d = to.length();
                if world.trace(eye, to / d, d - 0.3).is_none() && world.trace_low(eye, to / d, d - 0.3).is_none() {
                    return true;
                }
            }
        }
        false
    }

    /// Tactical danger score around `at`: counts close hostiles and visible armed enemies covering
    /// the spot. Used by rescuers and squad AI to avoid suiciding into a killzone.
    /// Roughly: >= 2.5 is a hot killzone (2+ armed enemies with LOS, or 3+ close hostiles, or 1 right on top).
    pub fn danger_at(&self, at: Vec3, world: &World) -> f32 {
        const ON_TOP: f32 = 4.5;
        const CLOSE: f32 = 12.0;
        const ARMED_CLOSE: f32 = 16.0;
        const SEEN: f32 = 38.0;
        let (p, mut looks, mut risk) = (Vec2::new(at.x, at.z), 10usize, 0.0f32);
        // Active tactical smoke covering `at` blinds ranged fire and cuts rescue risk dramatically.
        let in_smoke = self.haze.iter().any(|h| h.at.distance_squared(p) < h.radius * h.radius);
        for i in 0..self.death_timer.len() {
            if !self.fights(i) {
                continue;
            }
            let zpos = self.position(i);
            let d = zpos.distance(p);
            if d > SEEN {
                continue;
            }
            let armed = self.kind[i] == ZombieKind::Soldier;
            if d < ON_TOP {
                risk += 3.0;
            } else {
                // Check if smoke blankets the target or sits along the line of fire
                let smoked = in_smoke
                    || self.haze.iter().any(|h| {
                        let ab = p - zpos;
                        let len2 = ab.length_squared().max(1e-4);
                        let t = ((h.at - zpos).dot(ab) / len2).clamp(0.0, 1.0);
                        (zpos + ab * t).distance_squared(h.at) < h.radius * h.radius
                    });
                let smoke_mult = if smoked { 0.25 } else { 1.0 };
                if armed && d < ARMED_CLOSE {
                    risk += 1.6 * smoke_mult;
                } else if d < CLOSE {
                    risk += 1.15 * if smoked { 0.45 } else { 1.0 };
                } else if looks > 0 {
                    looks -= 1;
                    let (eye, target) = (self.feet(i) + Vec3::Y * 1.5, at + Vec3::Y * 0.9);
                    if world.in_sight(eye, target) {
                        if armed {
                            risk += 1.35 * smoke_mult;
                        } else if d < 22.0 {
                            risk += 0.70 * smoke_mult;
                        }
                    }
                }
            }
            if risk >= 6.0 {
                break;
            }
        }
        risk
    }

    /// The closest body to `feet` that hands could move.
    pub fn body_near(&self, feet: Vec3, reach: f32) -> Option<(usize, f32)> {
        let p = Vec2::new(feet.x, feet.z);
        let mut best = None;
        let mut close = reach;
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.45 || self.flying.is_some_and(|f| f.0 == i) || (self.feet(i).y - feet.y).abs() > 1.2 || self.body_mass(i).is_none() {
                continue;
            }
            let a = self.position(i);
            let along = Vec2::new(self.yaw[i].sin(), self.yaw[i].cos()) * self.head_ahead(i);
            let t = (p - a).dot(along).clamp(0.0, 1.7);
            let d = (a + along * t).distance(p);
            if d < close {
                (best, close) = (Some((i, d)), d);
            }
        }
        best
    }

    /// In the hands of somebody, or thrown by them.
    pub(super) fn is_moved(&self, i: usize) -> bool {
        self.held.is_some_and(|h| h.index == i) || self.flying.is_some_and(|f| f.0 == i)
    }

    /// Whoever pulls it is at `hand`.
    pub fn drag_body(&mut self, hand: Vec3, world: &World) {
        let Some(Held { index: i, .. }) = self.held else { return };
        self.hand = hand;
        let at = Vec2::new(hand.x, hand.z);
        let feet = world.settle(trail(at, self.position(i), ARM + TO_VEST), THIN, hand.y);
        let head = (at - feet).normalize_or(Vec2::Y) * self.head_ahead(i);
        (self.pos_x[i], self.pos_z[i], self.yaw[i]) = (feet.x, feet.y, head.x.atan2(head.y));
        self.lift[i] = world.rest(Vec3::new(feet.x, hand.y + 0.3, feet.y)) - terrain_height(feet.x, feet.y);
        if let Some(h) = &mut self.held {
            h.slung = None;
        }
    }

    /// Whoever carries it stands at `feet`.
    pub fn sling_body(&mut self, feet: Vec3, yaw: f32, unseen: bool) {
        let Some(h) = &mut self.held else { return };
        (h.slung, h.unseen) = (Some((feet, yaw)), unseen);
        let i = h.index;
        (self.pos_x[i], self.pos_z[i], self.yaw[i]) = (feet.x, feet.z, yaw);
        self.lift[i] = feet.y - terrain_height(feet.x, feet.z);
    }

    /// Lets go of the body, which leaves the hands at `vel`.
    pub fn release_body(&mut self, vel: Vec3) {
        let Some(h) = self.held.take() else { return };
        if let Some((feet, yaw)) = h.slung {
            self.flesh[h.index].loose = Some(Loose { feet, yaw, vel });
            self.flying = Some((h.index, vel));
            self.lift[h.index] = feet.y + 1.2 - terrain_height(feet.x, feet.z);
        }
    }

    /// The body in the air: where it is, its speed and its weight.
    pub fn body_in_flight(&self) -> Option<(Vec3, Vec3, f32)> {
        self.flying.map(|(i, v)| (self.feet(i), v, self.body_mass(i).unwrap_or(80.0)))
    }

    /// It hit somebody.
    pub fn stop_body(&mut self) {
        if let Some((_, v)) = &mut self.flying {
            (v.x, v.z) = (v.x * 0.1, v.z * 0.1);
            self.stopped = true;
        }
    }

    #[cfg(test)]
    pub fn limp_of(&self, i: usize) -> Option<crate::game::ragdoll::Id> {
        self.flesh[i].limp
    }

    #[cfg(test)]
    pub fn limp_count(&self) -> usize {
        self.flesh.iter().filter(|f| f.limp.is_some()).count()
    }

    /// Hostiles with two legs, or a body that can be thought of as such: the giants, and those that fly or have no
    /// legs, fall in their own way.
    pub(super) fn falls_limp(&self, i: usize) -> bool {
        use ZombieKind::*;
        let alien = self.kind[i].is_xeno(self.kin(i));
        // Up a wall or on a ceiling, or inside a duct, its shader draws it.
        !self.ducted(i) && (matches!(self.kind[i], Shambler | Runner | Warrior | Brute | Soldier) || Species::of(self.kind[i], alien).is_some())
    }

    /// What falls when `i` does: from where it stands, or from the shoulder that it leaves.
    /// `bent` is how crouched it is because it is getting up.
    pub(super) fn form(&self, i: usize, from: Option<Loose>, death: f32, bent: f32, frames: &crate::game::limp::Frames) -> Form {
        let (feet, yaw) = from.map_or((self.feet(i), self.yaw[i]), |l| (l.feet, l.yaw));
        let flesh = &self.flesh[i];
        if self.kind[i] == ZombieKind::Soldier {
            let mut p = self.soldier_pose(i, feet);
            p.crouch = p.crouch.max(bent);
            (p.stride, p.death, p.reload, p.recoil) = (0.0, death * (1.0 - flesh.crawl), 0.0, 0.0);
            // Without the flash of the hit, which would stay.
            let shade = 1.0 - 0.30 * flesh.harm.status.wet.max(flesh.harm.status.fuel);
            p.tint = [shade, shade, shade, 1.0];
            if from.is_some() {
                (p.ground, p.yaw, p.haul) = (soldier::shoulder_of(feet, yaw), yaw, Some(Hauling::Slung));
            }
            let weapon = from.is_none().then_some(self.arm[i]);
            return Form::Soldier { bones: soldier::pose(&p, frames.of(p.outfit)), outfit: p.outfit, tint: p.tint, weapon, lost: flesh.lost };
        }
        let feet = if from.is_some() { self.plank(i, feet, yaw) } else { feet };
        let alien = self.kind[i].is_xeno(self.kin(i));
        if let Some(species) = Species::of(self.kind[i], alien) {
            let [r, g, b] = self.coat(i);
            let quad = alien && self.kind[i] == ZombieKind::Runner;
            return Form::creature(&Beast { species, feet, yaw, size: self.scale[i], bent: bent.max(flesh.crawl), quad, lost: flesh.lost, tint: [r, g, b, 1.0] });
        }
        let (crawl, flat) = if from.is_some() { (0.0, 1.0) } else { (flesh.crawl.max(bent * 0.8), death * (1.0 - flesh.crawl)) };
        let [r, g, b] = self.skin(i);
        Form::infected(&Corpse { feet, yaw, size: self.scale[i], crawl, flat, lost: flesh.lost, tint: [r, g, b, 1.0] })
    }

    /// Gives a ragdoll to the hostiles that have just died or been thrown, and takes each one to where its body is.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.death_timer.len() {
            self.stumble(i, limp);
            if self.death_timer[i] < 0.0 || self.flesh[i].torn || !self.falls_limp(i) {
                self.flesh[i].limp = None;
                continue;
            }
            let held = self.held.filter(|h| h.index == i);
            if held.is_some_and(|h| h.slung.is_some()) {
                // Over a shoulder it is drawn by who carries it.
                self.flesh[i].limp = None;
                continue;
            }
            let loose = self.flesh[i].loose.take();
            let push = loose.map_or(Vec3::new(self.vel_x[i], 0.0, self.vel_z[i]), |l| l.vel);
            let mut id = self.flesh[i].limp;
            // Off a wall, it has to get to the ground first.
            let fallen = if self.flesh[i].hold.fall > 0.0 { 0.9 } else { (self.death_timer[i] / FALL).min(1.0) };
            let body = limp.follow(&mut id, fallen, push, loose.is_some(), |frames, death| self.form(i, loose, death, 0.0, frames));
            self.flesh[i].limp = id;
            let Some(k) = body else { continue };
            limp.pool.maim(k, self.flesh[i].lost);
            if held.is_some() {
                limp.drag(k, self.hand);
            }
            if self.flying.is_some_and(|f| f.0 == i) {
                if std::mem::take(&mut self.stopped) {
                    limp.pool.check(k);
                }
                let (_, v) = limp.pool.place(k);
                // On the ground it hurts nobody.
                self.flying = (limp.pool.is_moving(k) && v.length() > 2.0).then_some((i, v));
            }
            if !limp.pool.is_moving(k) {
                continue;
            }
            let lies = limp.lying(k);
            (self.pos_x[i], self.pos_z[i]) = (lies.feet.x, lies.feet.y);
            self.lift[i] = (lies.low - terrain_height(lies.feet.x, lies.feet.y)).max(0.0);
            if let Some(head) = lies.head {
                self.yaw[i] = if self.head_ahead(i) > 0.0 { head } else { head + std::f32::consts::PI };
            }
        }
    }

    pub(super) fn fly_body(&mut self, dt: f32, world: &World) {
        // A ragdoll flies by itself.
        let Some((i, mut v)) = self.flying.filter(|f| self.flesh[f.0].limp.is_none()) else { return };
        v.y -= GRAVITY * dt;
        let at = self.feet(i) + v * dt;
        let wish = Vec2::new(at.x, at.z);
        let p = world.settle(wish, THIN, at.y);
        if p.distance_squared(wish) > 1e-6 {
            (v.x, v.z) = (0.0, 0.0);
        }
        let ground = terrain_height(p.x, p.y);
        let floor = world.rest(Vec3::new(p.x, at.y + 0.3, p.y));
        (self.pos_x[i], self.pos_z[i], self.lift[i]) = (p.x, p.y, at.y.max(floor) - ground);
        self.flying = (at.y > floor).then_some((i, v));
    }

    /// Removes the bodies whose time is over. The one in the hands of somebody stays.
    pub(super) fn clear_bodies(&mut self) {
        let mut old = 0;
        let mut i = 0;
        while i < self.death_timer.len() {
            let t = self.death_timer[i];
            if t < Self::CORPSE_LIFETIME || self.held.is_some_and(|h| h.index == i) {
                i += 1;
                continue;
            }
            if t >= LINGER || (self.body_mass(i).is_none() && self.flesh[i].limp.is_none()) {
                self.swap_remove_zombie(i);
                continue;
            }
            old += 1;
            i += 1;
        }
        while old > self.keep {
            let free = |i: &usize| self.death_timer[*i] >= Self::CORPSE_LIFETIME && self.held.is_none_or(|h| h.index != *i);
            let Some(first) = (0..self.death_timer.len()).filter(free).max_by(|&a, &b| self.death_timer[a].total_cmp(&self.death_timer[b])) else { break };
            self.swap_remove_zombie(first);
            old -= 1;
        }
    }

    /// The last entry is about to take the place of `idx`.
    pub(super) fn follow_bodies(&mut self, idx: usize) {
        let last = self.death_timer.len() - 1;
        let now = |i: usize| if i == idx { None } else if i == last { Some(idx) } else { Some(i) };
        self.held = self.held.and_then(|h| now(h.index).map(|index| Held { index, ..h }));
        self.flying = self.flying.and_then(|(i, v)| now(i).map(|i| (i, v)));
    }

    /// Where a body over a shoulder is drawn, stiff as a plank: only people bend.
    pub(super) fn plank(&self, i: usize, feet: Vec3, yaw: f32) -> Vec3 {
        let back = Vec3::new(yaw.sin(), 0.0, yaw.cos()) * -0.95 * self.scale[i];
        soldier::shoulder_of(feet, yaw) + back
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::nav::Nav;

    const DT: f32 = 1.0 / 60.0;

    fn field(n: usize) -> (World, Nav, ZombieManager) {
        let world = World::generate(MapId::EarthOutpost);
        let nav = Nav::new(&world);
        let mut mgr = ZombieManager::new();
        mgr.reset();
        (mgr.to_spawn, mgr.hold) = (0, true);
        for k in 0..n {
            mgr.settle(Vec2::new(k as f32 * 0.7 - n as f32 * 0.35, 6.0), ZombieKind::Shambler, 0);
        }
        (world, nav, mgr)
    }

    fn run(mgr: &mut ZombieManager, world: &World, nav: &mut Nav, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            mgr.update(DT, Vec2::ZERO, &[], world, nav, &mut Vec::new());
        }
    }

    #[test]
    fn bodies_stay_a_while_and_only_so_many() {
        let (world, mut nav, mut mgr) = field(40);
        for i in 0..40 {
            mgr.hurt(i, 1e6);
        }
        run(&mut mgr, &world, &mut nav, 1.0);
        assert_eq!(mgr.death_timer.len(), 40);
        run(&mut mgr, &world, &mut nav, 3.0);
        assert_eq!(mgr.death_timer.len(), MOST);
        mgr.keep = FEW;
        run(&mut mgr, &world, &mut nav, 0.1);
        assert_eq!(mgr.death_timer.len(), FEW);
        run(&mut mgr, &world, &mut nav, LINGER);
        assert_eq!(mgr.death_timer.len(), 0);
    }

    #[test]
    fn the_one_in_the_hands_stays_and_keeps_its_place_in_the_list() {
        let (world, mut nav, mut mgr) = field(6);
        for i in 0..6 {
            mgr.hurt(i, 1e6);
        }
        mgr.scale[5] = 1.234;
        mgr.held = Some(Held { index: 5, slung: None, unseen: false });
        run(&mut mgr, &world, &mut nav, LINGER + 2.0);
        assert_eq!((mgr.death_timer.len(), mgr.held.map(|h| h.index)), (1, Some(0)));
        assert_eq!(mgr.scale[0], 1.234);
    }

    #[test]
    fn a_dragged_body_follows_by_the_shoulders() {
        for soldier in [false, true] {
            let (world, mut nav, mut mgr) = field(1);
            if soldier {
                mgr.kind[0] = ZombieKind::Soldier;
            }
            mgr.hurt(0, 1e6);
            run(&mut mgr, &world, &mut nav, 0.5);
            let (i, _) = mgr.body_near(mgr.feet(0), 1.0).unwrap();
            mgr.held = Some(Held { index: i, slung: None, unseen: false });
            for k in 0..200 {
                let x = k as f32 * 0.03;
                mgr.drag_body(Vec3::new(x, terrain_height(x, 4.0), 4.0), &world);
            }
            let hand = Vec2::new(5.97, 4.0);
            let along = Vec2::new(mgr.yaw[0].sin(), mgr.yaw[0].cos()) * mgr.head_ahead(0);
            let vest = mgr.position(0) + along * TO_VEST;
            assert!((vest.distance(hand) - ARM).abs() < 0.05, "vest at {vest}, hand at {hand}");
            assert!(mgr.position(0).x < hand.x - 1.5, "it does not trail behind");
        }
    }

    #[test]
    fn a_thrown_body_comes_down() {
        let (world, mut nav, mut mgr) = field(1);
        mgr.hurt(0, 1e6);
        run(&mut mgr, &world, &mut nav, 0.5);
        mgr.held = Some(Held { index: 0, slung: None, unseen: false });
        mgr.sling_body(Vec3::new(0.0, terrain_height(0.0, 0.0), 0.0), 0.0, false);
        mgr.release_body(Vec3::new(0.0, 1.0, 3.0));
        assert!(mgr.body_in_flight().is_some());
        run(&mut mgr, &world, &mut nav, 2.0);
        let p = mgr.position(0);
        assert!(mgr.body_in_flight().is_none() && p.y > 1.0 && mgr.lift[0].abs() < 0.01, "{p}");
    }
}
