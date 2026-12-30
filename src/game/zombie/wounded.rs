//! Enemy soldiers who fall wounded instead of dying: they let go of the rifle, crawl to cover and die in
//! a while, or sooner if somebody finishes them off. For the wave and the missions they already fell.

use glam::Vec3;

use super::{Post, ZombieKind, ZombieManager, HUNTER, ROAMER, STRAY};
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::world::World;
use crate::game::wounded::{refuge, turn_to, Crawl};
use rand::Rng;

/// Chance that a soldier survives the blow that throws it down, unless it takes this much more than
/// the health that was left, as a share of the whole.
const ODDS: f64 = 0.4;
const OVERKILL: f32 = 0.5;
/// Seconds until it bleeds out, and share of the health that has to be taken from it before.
const BLEEDS: f32 = 26.0;
const LEFT: f32 = 0.25;
/// Lying soldiers at once: the rest die.
const MOST: usize = 6;

/// A soldier who no longer fights.
#[derive(Copy, Clone, Debug)]
pub(super) struct Wound {
    pub left: f32,
    pub crawl: Crawl,
}

/// Who is on top of a victim.
#[derive(Copy, Clone, Debug, Default)]
pub struct Load {
    pub on: usize,
    pub kilos: f32,
    /// How hard the hardest one landed.
    pub blow: f32,
    pub by: Option<usize>,
}

impl ZombieManager {
    /// Position and blood type of the foe corpse currently held/dragged by the player.
    pub fn held_drag_info(&self) -> Option<(Vec3, crate::game::effects::BloodKind)> {
        let i = self.held?.index;
        let k = *self.kind.get(i)?;
        Some((self.feet(i), crate::game::effects::BloodKind::of_hostile(k, k.is_xeno(self.kin(i)))))
    }

    /// Alive and in the fight.
    pub(super) fn fights(&self, i: usize) -> bool {
        self.death_timer[i] < 0.0 && self.flesh[i].wound.is_none()
    }

    /// Alive on the ground, out of the fight.
    pub fn is_wounded(&self, i: usize) -> bool {
        self.death_timer[i] < 0.0 && self.flesh[i].wound.is_some()
    }

    /// Whether the blow that takes the last of its health leaves soldier `i` wounded. `hp` is already under zero.
    pub(super) fn survives(&self, i: usize) -> bool {
        self.kind[i] == ZombieKind::Soldier
            && self.post[i] == Post::Free
            && matches!(self.home[i], ROAMER | STRAY)
            && !self.boss[i]
            && self.lift[i].abs() < 0.05 + self.storeys as u32 as f32 * 50.0
            && self.hp[i] > -self.max_hp[i] * OVERKILL
            && self.flesh.iter().filter(|f| f.wound.is_some()).count() < MOST
            && crate::game::dice::dice().gen_bool(ODDS)
    }

    /// Soldier `i` stays on the ground, alive. The counts of the dead are for whoever calls.
    pub(super) fn lay(&mut self, i: usize) {
        self.flesh[i].wound = Some(Wound { left: BLEEDS, crawl: Crawl::default() });
        self.hp[i] = self.max_hp[i] * LEFT;
        (self.reload[i], self.hold_fire[i], self.stagger[i]) = (0.0, 0.0, 0.0);
        let m = &mut self.mind[i];
        (m.nook, m.leap, m.juke, m.sights, m.tilt, m.aware, m.trail) = (None, None, None, 0.0, 0.0, 0.0, 0.0);
    }

    /// Wounded `i` dies: it was already counted.
    pub(super) fn expire(&mut self, i: usize) {
        self.flesh[i].wound = None;
        (self.hp[i], self.death_timer[i]) = (0.0, 0.0);
    }

    /// One frame of a wounded soldier. Returns whether `i` is one.
    pub(super) fn drag_away(&mut self, i: usize, dt: f32, prey: &[super::Prey], world: &World, nav: &Nav) -> bool {
        let Some(mut w) = self.flesh[i].wound else { return false };
        w.left -= dt;
        w.crawl.lain += dt;
        let (pos, feet) = (self.position(i), self.feet(i));
        if w.crawl.wants() && w.left > BLEEDS * 0.3 {
            let near = prey.iter().filter(|p| !p.down).min_by(|a, b| a.pos.distance_squared(pos).total_cmp(&b.pos.distance_squared(pos)));
            w.crawl.to = near.filter(|p| p.pos.distance(pos) < 45.0).and_then(|p| refuge(feet, Vec3::new(p.pos.x, terrain_height(p.pos.x, p.pos.y) + p.height, p.pos.y), world, nav));
            // It looks again in a while.
            w.crawl.lain = 0.0;
        }
        let vel = w.crawl.step(pos);
        (self.vel_x[i], self.vel_z[i]) = vel.into();
        if vel != glam::Vec2::ZERO {
            let next = world.settle(pos + vel * dt, self.radius[i], feet.y);
            self.tread(i, next, feet.y, world, dt);
            (self.pos_x[i], self.pos_z[i]) = next.into();
            self.yaw[i] = turn_to(self.yaw[i], vel, dt);
            self.walk_phase[i] += dt * vel.length() * 5.0;
            if w.crawl.moved(dt, next.distance(pos)) && self.stains.len() < self.stains.capacity() {
                self.stains.push((self.feet(i), vel.normalize_or(glam::Vec2::Y)));
            }
        }
        self.flesh[i].wound = Some(w);
        if w.left <= 0.0 {
            self.expire(i);
        }
        true
    }

    /// Those that hold `prey` down now.
    pub fn load_on(&self, prey: usize) -> Load {
        let mut load = Load::default();
        for &(i, _) in self.pins.iter().filter(|p| p.1 == prey && self.is_pinning(p.0)) {
            let kilos = self.kind[i].weight(self.kind[i].is_xeno(self.kin(i)));
            load.on += 1;
            load.kilos += kilos;
            load.blow = load.blow.max((kilos * self.mind[i].pounce.speed() / 900.0).min(2.0));
            load.by = load.by.or(Some(i));
        }
        load
    }

    /// Hostiles that leap on `prey` or hold it, and how many of them hold it.
    pub(super) fn on_top(&self, prey: usize, but: usize) -> (usize, usize) {
        self.mind.iter().enumerate().filter(|(j, m)| *j != but && m.pounce.active() && m.pounce.target as usize == prey && self.fights(*j)).fold((0, 0), |(all, on), (_, m)| (all + 1, on + m.pounce.is_pinning() as usize))
    }

    /// Whoever holds `prey` lets go and stays where it is.
    pub fn let_go(&mut self, prey: usize) {
        for m in self.mind.iter_mut().filter(|m| m.pounce.active() && m.pounce.target as usize == prey) {
            m.pounce.cancel(crate::game::pounce::COOLDOWN * 0.5);
        }
        self.pins.retain(|p| p.1 != prey);
    }

    /// The victim at `at` throws off everybody on top.
    pub fn throw_off(&mut self, prey: usize, at: glam::Vec2) {
        for k in 0..self.pins.len() {
            let (i, victim) = self.pins[k];
            if victim != prey {
                continue;
            }
            let (k, back) = (self.weight(i), glam::Vec2::new(-self.yaw[i].sin(), -self.yaw[i].cos()));
            let away = (self.position(i) - at).normalize_or(back) * (4.0 + 5.0 * k);
            (self.vel_x[i], self.vel_z[i]) = away.into();
            self.stagger[i] = self.stagger[i].max(0.7 + 0.4 * k);
            self.attack_cooldown[i] = self.attack_cooldown[i].max(1.2);
        }
        self.let_go(prey);
    }

    /// Console and tests: soldier `i` falls wounded.
    pub fn wound_soldier(&mut self, i: usize) -> bool {
        if !self.death_timer.get(i).is_some_and(|d| *d < 0.0) || self.kind[i] != ZombieKind::Soldier || self.home[i] == HUNTER || self.flesh[i].wound.is_some() {
            return false;
        }
        self.count_fallen(i);
        self.lay(i);
        true
    }

    /// Console: the closest of `kind` around `at` leap on whoever they want now.
    pub fn set_on(&mut self, n: usize, at: glam::Vec2, prey: usize) -> usize {
        let mut done = 0;
        for i in 0..self.death_timer.len() {
            if done < n && self.fights(i) && self.kind[i] != ZombieKind::Soldier && !self.mind[i].pounce.is_pinning() {
                let from = self.position(i);
                self.mind[i].pounce.leap_on(from, prey, at);
                done += 1;
            }
        }
        done
    }

    pub fn report_wounded(&self) {
        for i in (0..self.death_timer.len()).filter(|&i| self.is_wounded(i)) {
            let (p, w) = (self.position(i), self.flesh[i].wound.unwrap());
            println!("[console]   enemy {i} wounded at {:.1} {:.1} left={:.0} crawled={:.1} to={:?}", p.x, p.y, w.left, w.crawl.gone, w.crawl.to);
        }
        for i in (0..self.death_timer.len()).filter(|&i| self.mind[i].pounce.active() && self.fights(i)) {
            println!("[console]   {:?} {i} {:?} on prey {}", self.kind[i], self.mind[i].pounce.stage, self.mind[i].pounce.target);
        }
    }
}
