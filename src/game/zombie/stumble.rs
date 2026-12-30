//! Hostiles that a blast or a blow throws: they are ragdolls until they get up (`crate::game::tumble`).

use glam::{Vec2, Vec3};

use super::{Post, ZombieManager};
use crate::game::limp::Limp;
use crate::game::models::remains::Species;
use crate::game::models::terrain_height;
use crate::game::tumble::Now;
use crate::game::world::World;

impl ZombieManager {
    /// Nothing holds `i` where it is: neither its post, nor a wall, nor its own way of moving.
    pub(super) fn can_fly(&self, i: usize) -> bool {
        self.kind[i].crawls() && matches!(self.post[i], Post::Free) && self.cling(i) == 0 && !self.ducted(i) && !self.hidden(i)
    }

    /// Follows the ragdoll of `i`, alive or dead since the last frame. Once per frame, before its `limp`.
    pub(super) fn stumble(&mut self, i: usize, limp: &mut Limp) {
        let mut tumble = self.flesh[i].tumble;
        if !tumble.active() && !tumble.asked() {
            return;
        }
        if self.death_timer[i] >= 0.0 {
            // The same body, with the color of the dead.
            self.flesh[i].limp = tumble.die(limp).filter(|_| !self.flesh[i].torn);
            if let Some(k) = self.flesh[i].limp.and_then(|id| limp.pool.slot(id)) {
                limp.pool.keep(k);
                self.color_body(i, k, limp);
            }
            self.flesh[i].tumble = tumble;
            return;
        }
        if tumble.asked() && !(self.falls_limp(i) && self.can_fly(i)) {
            tumble.end();
        }
        let begins = tumble.asked();
        let now = tumble.follow(limp, |frames, k| self.form(i, None, 0.0, k.map_or(0.0, |k| 1.0 - k), frames));
        self.flesh[i].tumble = tumble;
        match now {
            Now::Down(lies) | Now::GetsUp(lies) => {
                if begins {
                    self.drop_plans(i);
                }
                (self.pos_x[i], self.pos_z[i], self.yaw[i]) = (lies.hips.x, lies.hips.z, lies.yaw);
                (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                self.lift[i] = (lies.low - terrain_height(lies.hips.x, lies.hips.z)).max(0.0);
                if let Some(k) = tumble.id().and_then(|id| limp.pool.slot(id)) {
                    limp.pool.maim(k, self.flesh[i].lost);
                }
            }
            Now::Done => {
                self.flesh[i].jolt.got_up();
                self.stagger[i] = 0.0;
                self.attack_cooldown[i] = self.attack_cooldown[i].max(0.25);
            }
            Now::Up | Now::NoRoom | Now::Rising(_) => {}
        }
    }

    /// Whatever it was doing is over.
    fn drop_plans(&mut self, i: usize) {
        self.clear_abduct(i);
        let m = &mut self.mind[i];
        m.pounce.cancel(super::pounce::COOLDOWN);
        (m.leap, m.nook, m.ambush, m.feed, m.juke) = (None, None, None, None, None);
        (m.crouch, m.tilt, m.sights) = (0.0, 0.0, 0.0);
        self.flesh[i].jolt.down = 0.0;
        self.stagger[i] = 0.0;
        self.walk_phase[i] = 0.0;
    }

    /// While `i` is a ragdoll its body says where it is. When it gets up it stands on something and out of the walls.
    pub(super) fn find_feet(&mut self, i: usize, world: &World) {
        if !self.flesh[i].tumble.rising() {
            return;
        }
        let feet = self.feet(i);
        let p = world.settle(Vec2::new(feet.x, feet.z), self.radius[i], feet.y);
        (self.pos_x[i], self.pos_z[i]) = (p.x, p.y);
        self.lift[i] = if self.storeys { (world.rest(Vec3::new(p.x, feet.y + 0.35, p.y)) - terrain_height(p.x, p.y)).max(0.0) } else { 0.0 };
    }

    /// Throws `i` alive, if it can fly.
    pub fn hurl(&mut self, i: usize, speed: Vec3) -> bool {
        let can = i < self.death_timer.len() && self.death_timer[i] < 0.0 && self.can_fly(i);
        if can {
            self.knock_down(i, speed, 0.0);
        }
        can
    }

    /// A car at `speed` has just hit whoever is in front of `from`: those that live fly, by their weight.
    pub fn ram(&mut self, from: Vec2, y: f32, dir: Vec2, reach: f32, speed: f32) {
        for i in 0..self.death_timer.len() {
            let light = (80.0 / self.kilos(i)).min(1.2);
            let to = self.position(i) - from;
            if self.death_timer[i] >= 0.0 || self.gap(i, from) > reach || to.dot(dir) < 0.3 * to.length() || light < 0.3 || !self.level_at(i, Vec3::new(from.x, y, from.y)) || !self.can_fly(i) || self.is_down(i) {
                continue;
            }
            let v = to.normalize_or(dir).lerp(dir, 0.6).normalize_or(dir) * (speed * 0.9 * light.sqrt()).min(12.0);
            self.knock_down(i, Vec3::new(v.x, 1.5 + 0.12 * speed, v.y), 0.0);
        }
    }

    fn color_body(&self, i: usize, k: usize, limp: &mut Limp) {
        if self.kind[i] != super::ZombieKind::Soldier {
            let creature = Species::of(self.kind[i], self.kind[i].is_xeno(self.kin(i))).is_some();
            let [r, g, b] = if creature { self.coat(i) } else { self.skin(i) };
            limp.pool.tint(k, [r, g, b, 1.0]);
        }
    }
}

#[cfg(test)]
mod tests;
