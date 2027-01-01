//! What happens to the bodies of the hostiles: conditions, legs that give way, limbs that an explosion
//! takes, and whoever crawls on without them.

use glam::Vec3;

use super::{BulletHit, ZombieKind, ZombieManager, Zone};
use crate::game::ballistics;
use crate::game::harm::{Harm, Nature, Status};
use crate::game::shock::{NEAR, TEARS};
use rand::Rng;

/// Limbs in `Flesh::lost`: the left ones are on the +X side.
pub const LEFT_LEG: u8 = 1;
pub const RIGHT_LEG: u8 = 2;
pub const LEFT_ARM: u8 = 4;
pub const RIGHT_ARM: u8 = 8;
pub const HEAD: u8 = 16;
pub const LIMBS: [u8; 5] = [LEFT_LEG, RIGHT_LEG, LEFT_ARM, RIGHT_ARM, HEAD];

/// Share of its speed that somebody without legs keeps.
const CRAWL: f32 = 0.34;
/// A blast that takes this share of the health takes a limb, and `TEARS`, everything.
const MAIMS: f32 = 0.30;

/// State of a body beyond its health.
#[derive(Copy, Clone, Debug, Default)]
pub(super) struct Flesh {
    pub harm: Harm,
    pub civilian: Option<crate::game::custom::CivilianModel>,
    pub lost: u8,
    /// Nothing is left of it.
    pub torn: bool,
    /// 0 on its feet, 1 on the ground.
    pub crawl: f32,
    pub hold: super::climb::Hold,
    pub jolt: super::jolt::Jolt,
    /// Its ragdoll while it lives: thrown, on the ground or getting up.
    pub tumble: crate::game::tumble::Tumble,
    /// Out of the fight, but still alive.
    pub wound: Option<super::wounded::Wound>,
    /// Its ragdoll, once dead.
    pub limp: Option<crate::game::ragdoll::Id>,
    /// Somebody has just let go of it from their shoulder.
    pub loose: Option<crate::game::limp::Loose>,
}

/// What an explosion tore off somebody.
#[derive(Copy, Clone, Debug)]
pub struct Torn {
    pub feet: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub kind: ZombieKind,
    pub xeno: bool,
    /// Where it blew up.
    pub from: Vec3,
    /// Limbs that came off, or everything.
    pub limbs: u8,
    pub whole: bool,
}

impl Flesh {
    pub fn pace(&self) -> f32 {
        let s = &self.harm.status;
        let legs = if self.harm.crippled() { CRAWL } else { 1.0 - 0.25 * self.harm.legs.min(1.0) };
        s.pace() * legs * if s.burning() { 1.12 } else { 1.0 }
    }
}

impl ZombieKind {
    /// Goes on without legs. The rest fly, float or have too many of them.
    pub fn crawls(self) -> bool {
        !matches!(self, Self::Worm | Self::Queen | Self::Sac | Self::Heart | Self::Harpy | Self::Lurker | Self::Sentinel | Self::Squid | Self::Walker)
    }

    /// Lies face down when it crawls, instead of only lowering the body.
    fn lies(self) -> bool {
        matches!(self, Self::Shambler | Self::Runner | Self::Brute | Self::Warrior | Self::Android | Self::Juggernaut | Self::Soldier | Self::Amalgam)
    }
}

impl ZombieManager {
    pub fn nature(&self, i: usize) -> Nature {
        match self.kind[i] {
            k if k.is_machine() => Nature::Machine,
            ZombieKind::Soldier => Nature::Human,
            k if k.is_xeno(self.kin(i)) => Nature::Alien,
            k if k.infects(self.kin(i)) => Nature::Dead,
            ZombieKind::Raptor | ZombieKind::Rex | ZombieKind::Squid => Nature::Beast,
            _ => Nature::Alien,
        }
    }

    #[cfg(test)]
    pub fn drop_dead(&mut self, i: usize) {
        self.hurt(i, 1e6);
    }

    /// A hit in the legs of hostile `i`: it wounds, and it never kills whoever can crawl.
    pub(super) fn hurt_legs(&mut self, i: usize, damage: f32) -> bool {
        if self.proof(i) {
            return false;
        }
        if !self.kind[i].crawls() || self.flesh[i].wound.is_some() {
            return self.hurt(i, damage);
        }
        self.hp[i] = self.flesh[i].harm.hit_legs(self.hp[i], self.max_hp[i], damage);
        self.hit_flash[i] = 1.0;
        self.flesh[i].jolt.mark = 0;
        false
    }

    /// An explosion at `from` did `damage` to `i`, at `share` of its radius.
    pub(super) fn rend(&mut self, i: usize, from: Vec3, damage: f32, share: f32, killed: bool) {
        let kind = self.kind[i];
        if matches!(kind, ZombieKind::Sac | ZombieKind::Heart | ZombieKind::Worm) {
            return;
        }
        let part = damage / self.max_hp[i].max(1.0);
        let whole = killed && part > TEARS && share < NEAR;
        let mut limbs = 0;
        if whole {
            if self.flesh[i].wound.is_some() {
                self.expire(i);
            }
            self.flesh[i].torn = true;
        } else if part > MAIMS && kind.crawls() {
            let mut rng = crate::game::dice::dice();
            // It comes from below: the legs go first, and the head only from the dead.
            let first = if rng.gen_bool(0.6) { rng.gen_range(0..2) } else { rng.gen_range(2..4) };
            limbs = LIMBS[first];
            if killed && rng.gen_bool(0.6) {
                limbs |= LIMBS[rng.gen_range(0..5)];
            }
            limbs &= !self.flesh[i].lost;
            self.flesh[i].lost |= limbs;
            if limbs & (LEFT_LEG | RIGHT_LEG) != 0 {
                self.flesh[i].harm.legs = 1.6;
            }
        }
        if (whole || limbs != 0) && self.torn.len() < self.torn.capacity() {
            self.torn.push(Torn { feet: self.feet(i), yaw: self.yaw[i], scale: self.scale[i], kind, xeno: kind.is_xeno(self.kin(i)), from, limbs, whole });
        }
    }

    /// Steel balls from `from` toward `dir`: `fan` is how far they go and the cosine of half their
    /// spread. They tear apart whoever is close.
    pub fn fragments(&mut self, from: Vec3, dir: glam::Vec2, fan: (f32, f32), damage: f32, seen: impl Fn(Vec3) -> bool, hits: &mut Vec<BulletHit>) {
        hits.clear();
        let at = glam::Vec2::new(from.x, from.z);
        for i in 0..self.death_timer.len() {
            let to = self.position(i) - at;
            let d = to.length();
            if self.death_timer[i] >= 0.0 || self.hidden(i) || d > fan.0 + self.radius[i] || to.dot(dir) < fan.1 * d || (self.feet(i).y - from.y).abs() > 2.2 {
                continue;
            }
            let chest = self.aim_point(i, Zone::Torso);
            if !seen(chest) {
                continue;
            }
            let share = d / fan.0;
            let hit = damage * (1.0 - 0.75 * share);
            let killed = self.hurt(i, hit);
            self.rend(i, from, hit, share, killed);
            (self.vel_x[i], self.vel_z[i]) = (self.vel_x[i] + dir.x * 5.0, self.vel_z[i] + dir.y * 5.0);
            let light = 80.0 / self.kilos(i);
            if !killed && share < 0.5 && light > 0.5 && self.can_fly(i) {
                self.knock_down(i, Vec3::new(dir.x, 0.35, dir.y) * (7.0 * light.min(1.2)), 0.0);
            }
            let xeno = self.kind[i].is_xeno(self.kin(i));
            hits.push(BulletHit { pos: chest, killed, kind: self.kind[i], xeno, zone: Zone::Torso });
        }
    }

    /// Conditions of everybody for `dt`: `touch` says what the place of each one does to it. Whoever
    /// gets hurt goes to `hits`.
    pub fn suffer(&mut self, dt: f32, hits: &mut Vec<BulletHit>, mut touch: impl FnMut(Vec3, &mut Status)) {
        hits.clear();
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] >= 0.0 || self.hidden(i) {
                continue;
            }
            let feet = self.feet(i);
            let status = &mut self.flesh[i].harm.status;
            touch(feet, status);
            if status.is_clear() {
                continue;
            }
            let burning = status.burning();
            let nature = self.nature(i);
            let damage = self.flesh[i].harm.status.tick(dt, nature);
            self.scorched |= burning && self.home[i] == super::HUNTER;
            if damage > 0.0 {
                let killed = self.hurt(i, damage);
                // Burning is no reason to blink all the time.
                self.hit_flash[i] = self.hit_flash[i].min(0.45);
                let xeno = self.kind[i].is_xeno(self.kin(i));
                hits.push(BulletHit { pos: self.aim_point(i, Zone::Torso), killed, kind: self.kind[i], xeno, zone: Zone::Torso });
            }
        }
    }

    pub fn for_each_status(&mut self, mut f: impl FnMut(Vec3, &mut Status)) {
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 && !self.hidden(i) {
                let feet = self.feet(i);
                f(feet, &mut self.flesh[i].harm.status);
            }
        }
    }

    pub(super) fn lie_down(&mut self, i: usize, dt: f32) {
        let f = &mut self.flesh[i];
        f.jolt.tick(dt);
        let fell = f.jolt.down > 0.0;
        let to = (fell || f.wound.is_some() || f.harm.crippled()) as u32 as f32;
        f.crawl += (to - f.crawl).clamp(-3.0 * dt, if fell { 5.5 } else { 3.0 } * dt);
    }

    /// Volumes of a body that crawls.
    pub(super) fn lying(&self, i: usize, body: ballistics::Body) -> ballistics::Body {
        if self.flesh[i].crawl < 0.5 { body } else { body.lying(self.kind[i].lies() && !(self.kind[i] == ZombieKind::Runner && self.kind[i].is_xeno(self.kin(i)))) }
    }

    /// Third animation parameter: how dead it is, and over it, by twos, how much it crawls (three
    /// bits) and the limbs it lost (five). Under zero, a pose of combat (see `render`) in 0..-4, and
    /// the same over it, by eights. Whoever crawls takes no pose.
    pub(super) fn state(&self, i: usize, pose: f32) -> f32 {
        let f = &self.flesh[i];
        let crawl = (f.crawl * 7.0).round() as u32;
        // The shader takes the scale of a dead one from here: exactly 2 would be the next state.
        let state = (crawl + 8 * f.lost as u32 + self.cling(i)) as f32;
        if pose < 0.0 && crawl == 0 {
            return pose - 8.0 * state;
        }
        pose.clamp(0.0, 0.999) + 2.0 * state
    }

    pub fn report_harm(&self) {
        let mut n = [0usize; 9];
        for (i, f) in self.flesh.iter().enumerate().filter(|(i, _)| self.death_timer[*i] < 0.0) {
            let s = &f.harm.status;
            for (k, on) in [s.wet > 0.05, s.fuel > 0.05, s.burning(), s.poison > 0.05, s.toxin > 0.05, s.rads > 0.05, f.harm.crippled(), self.lift[i] > 0.3, self.is_down(i)].into_iter().enumerate() {
                n[k] += on as usize;
            }
        }
        println!("[console]   hostiles alive={} wet={} fuel={} burning={} poison={} toxin={} rads={} crawling={} lifted={} down={}", self.alive_count(), n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8]);
    }

    /// Takes the legs from every living hostile up to `reach` from `p`.
    pub fn cripple_around(&mut self, p: glam::Vec2, reach: f32) {
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 && self.kind[i].crawls() && self.position(i).distance(p) < reach {
                self.flesh[i].harm.legs = 1.6;
            }
        }
    }
}
