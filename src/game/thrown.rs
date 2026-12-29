//! Soldiers of the squad and the player whom a blast or a heavy blow throws: they fly as ragdolls, land and get
//! up from the pose in which they lie (`tumble.rs`), or stay on the ground if they are wounded.

use glam::{Vec2, Vec3};

use crate::game::allies::{Ally, AllyManager};
use crate::game::limp::{Frames, Limp};
use crate::game::models::terrain_height;
use crate::game::player::Player;
use crate::game::ragdoll::{Form, Id};
use crate::game::shock::{Level, Shock};
use crate::game::soldier::{self, SoldierPose};
use crate::game::tumble::{Lies, Now, Tumble};
use crate::game::world::World;
use crate::game::{Game, Victim};

/// Kilos of a soldier with the gear on.
const KILOS: f32 = 90.0;
/// Seconds on the ground for each m/s of the push, and the most.
const STAY: f32 = 0.22;
const LONGEST: f32 = 2.4;
/// Speed of whoever a giant hits, and damage that such a blow does at least.
const BLOW: f32 = 6.0;
const HARD: f32 = 14.0;
/// Higher than this over the ground they are on something.
const FLOOR: f32 = 0.6;

/// What each one keeps for it.
#[derive(Copy, Clone, Debug, Default)]
pub struct Toss {
    pub tumble: Tumble,
    /// The body of whoever died in the air.
    corpse: Option<Id>,
    /// How low the eyes are because of it, from 0 to 1.
    pub sunk: f32,
}

impl Toss {
    /// Off their feet, or about to be.
    pub fn off(&self) -> bool {
        self.tumble.active() || self.tumble.asked()
    }

    /// The pool of ragdolls draws the body.
    pub fn drawn(&self) -> bool {
        self.tumble.active() || self.corpse.is_some()
    }

    /// The one that the pool draws.
    pub fn body(&self) -> Option<Id> {
        self.tumble.id().or(self.corpse)
    }

    pub fn throw(&mut self, push: Vec3) {
        self.tumble.fall(push, (push.length() * STAY).min(LONGEST));
    }

    pub fn ease(&mut self, dt: f32) {
        let low = self.tumble.active() && !self.tumble.rising();
        self.sunk += (low as u32 as f32 - self.sunk).clamp(-1.6 * dt, 5.0 * dt);
    }
}

fn form(p: SoldierPose, frames: &Frames) -> Form {
    Form::Soldier { bones: soldier::pose(&p, frames.of(p.outfit)), outfit: p.outfit, tint: p.tint, weapon: p.unarmed.is_none().then_some(p.weapon), lost: 0 }
}

/// How far over the ground somebody who lies like that stands.
fn over(lies: &Lies) -> f32 {
    let h = lies.low - terrain_height(lies.hips.x, lies.hips.z);
    if h > FLOOR { h } else { 0.0 }
}

impl Ally {
    /// Out of the walls, where it gets up.
    pub(super) fn find_feet(&mut self, world: &World) {
        if self.thrown.tumble.rising() {
            let feet = self.feet();
            self.pos = world.settle(self.pos, 0.42, feet.y);
            if self.lift > 0.0 {
                self.lift = (world.rest(Vec3::new(self.pos.x, feet.y + 0.35, self.pos.y)) - terrain_height(self.pos.x, self.pos.y)).max(0.0);
            }
        }
    }
}

impl AllyManager {
    /// Follows the body of soldier `i` while it flies or lies thrown. Goes before that of the dead.
    pub(super) fn tumble(&mut self, i: usize, limp: &mut Limp) {
        let a = &self.allies[i];
        let mut t = a.thrown.tumble;
        if !a.thrown.off() {
            return;
        }
        let held = a.torn || a.climbing.is_some() || a.seat.is_some() || a.carried.is_some();
        if a.vital.is_dead() || held {
            let body = if a.vital.is_dead() && !held { t.die(limp) } else { None };
            t.end();
            let a = &mut self.allies[i];
            (a.thrown.tumble, a.limp) = (t, body.or(a.limp));
            return;
        }
        let begins = t.asked();
        let now = t.follow(limp, |frames, k| {
            let mut p = self.standing(i);
            if let Some(k) = k.filter(|_| a.is_up()) {
                p.crouch = 1.0 - k;
            }
            form(p, frames)
        });
        let a = &mut self.allies[i];
        a.thrown.tumble = t;
        match now {
            Now::Down(lies) | Now::GetsUp(lies) => {
                if begins {
                    (a.leap, a.thrown.sunk) = (None, 0.0);
                    a.errand = None;
                    a.brain.leave_cover();
                }
                (a.pos, a.yaw, a.lift, a.stand) = (Vec2::new(lies.hips.x, lies.hips.z), lies.yaw, over(&lies), None);
                // Whoever stays wounded goes on from there.
                (a.fall, a.crawl.turned) = if a.is_up() { (0.0, 0.0) } else { (1.0, 1.0) };
                a.grip = Default::default();
            }
            Now::Done => a.grip.brace(),
            Now::Up | Now::NoRoom | Now::Rising(_) => {}
        }
    }
}

impl Player {
    /// The same for the player.
    pub(super) fn tumble(&mut self, limp: &mut Limp) {
        if self.thrown.corpse.is_some() {
            let mut id = self.thrown.corpse;
            limp.follow(&mut id, 1.0, Vec3::ZERO, false, |frames, _| form(self.pose_now(0.0), frames));
            self.thrown.corpse = id;
            return;
        }
        if !self.thrown.off() {
            return;
        }
        let mut t = self.thrown.tumble;
        if self.torn || self.aboard.is_some() || self.is_dead() {
            self.thrown.corpse = if self.is_dead() && !self.torn { t.die(limp) } else { None };
            t.end();
            self.thrown.tumble = t;
            return;
        }
        let now = t.follow(limp, |frames, k| {
            let mut p = self.pose_now(0.0);
            (p.haul, p.sights) = (None, 0.0);
            if let Some(k) = k.filter(|_| self.alive) {
                (p.crouch, p.prone) = (1.0 - k, 0.0);
            }
            form(p, frames)
        });
        self.thrown.tumble = t;
        match now {
            Now::Down(lies) | Now::GetsUp(lies) => {
                self.land();
                (self.position, self.yaw, self.height) = (Vec2::new(lies.hips.x, lies.hips.z), lies.yaw, over(&lies));
                self.grip = Default::default();
            }
            Now::Done => self.grip.brace(),
            Now::Up | Now::NoRoom | Now::Rising(_) => {}
        }
    }

    /// One frame in the air, on the ground or getting up. Returns whether that is how they are.
    pub(super) fn is_tossed(&mut self, dt: f32, world: &World) -> bool {
        self.thrown.ease(dt);
        if !self.thrown.off() {
            return false;
        }
        (self.velocity, self.is_moving, self.is_sprinting, self.sights, self.reload_timer) = (Vec2::ZERO, false, false, 0.0, 0.0);
        if self.thrown.tumble.rising() {
            let feet = self.world_pos();
            self.position = world.settle(self.position, self.radius, feet.y);
            if self.height > 0.0 {
                self.height = (world.rest(Vec3::new(self.position.x, feet.y + 0.35, self.position.y)) - terrain_height(self.position.x, self.position.y)).max(0.0);
            }
        }
        true
    }
}

impl Game {
    /// The part of `shock` that gets to a soldier with the feet at `feet`, whom it hits at `d` meters: how open they are
    /// to it and what it does to them.
    pub(super) fn feel_shock(&self, shock: &Shock, feet: Vec3, d: f32, low: bool) -> (f32, Level) {
        let open = shock.open(&self.world, feet, if low { 0.6 } else { 1.8 });
        (open, shock.level(feet + Vec3::Y * 0.9, (d / shock.radius).clamp(0.0, 1.0), open, KILOS, 0.0, false))
    }

    /// What a giant does to whoever it hits, besides the damage.
    pub(super) fn feel_blow(&mut self, who: Victim, damage: f32) {
        let Some((kind, from)) = self.zombies.last_attack.filter(|(k, _)| k.is_heavy()) else { return };
        if damage < HARD {
            return;
        }
        let away = |p: Vec2| {
            let d = (p - from).normalize_or(Vec2::Y);
            let v = BLOW * if matches!(kind, crate::game::zombie::ZombieKind::Brute) { 1.0 } else { 1.3 };
            Vec3::new(d.x * v, v * 0.4, d.y * v)
        };
        match who {
            Victim::Player if self.player.hull <= 0.0 && self.player.aboard.is_none() && !self.player.grip.firm() && self.player.alive => self.player.thrown.throw(away(self.player.position)),
            Victim::Ally(k) => {
                let a = &mut self.allies.allies[k];
                if a.is_up() && a.seat.is_none() && !a.grip.firm() && a.pos.distance(from) < 9.0 {
                    a.thrown.throw(away(a.pos));
                }
            }
            _ => {}
        }
    }
}
