//! The wounded: who carries them and where to, how they bleed, and what a medic does with them.
//!
//! Someone who falls bleeds for `BLEED_OUT` seconds, three times slower out of the line of fire. Then
//! the heart stops, and there are `ARREST` seconds left to start it again.

use glam::{Vec2, Vec3};

use super::{squad_tint, up, Ally, AllyManager, Leader, Role, Vital, BLEED_OUT, CORPSE_TIME, REVIVE_AT, SAME_FLOOR};
use crate::game::cover::{self, Search};
use crate::game::infection;
use crate::game::items::{ItemKind, Pack};
use crate::game::limp::{Limp, Loose};
use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::ragdoll::Form;
use crate::game::soldier::{self, Hauling};
use crate::game::squad::Say;
use crate::game::world::World;
use crate::game::wounded::refuge;
use crate::game::zombie::bodies::{trail, ARM, TO_VEST};
use crate::game::zombie::ZombieManager;

/// Kilograms of a soldier with the gear on.
pub const MASS: f32 = 85.0;
/// Seconds without a heartbeat before nothing can be done.
pub const ARREST: f32 = 20.0;

/// The defibrillator: seconds to charge it, and until it can be used again.
const CHARGE: f32 = 2.5;
const RECHARGE: f32 = 8.0;
/// Seconds of chest compressions that do the same, only in trained hands.
const COMPRESSIONS: f32 = 9.0;
/// Health and share of `BLEED_OUT` after the heart starts again.
const PULSE_HP: f32 = 10.0;
const PULSE_TIME: f32 = 0.75;
const JAB: f32 = 1.2;
const DRESSING: f32 = 2.0;
/// Health per second that trained hands give without any of that.
const BY_HAND: f32 = 8.0;
const STANDING: f32 = 20.0;
/// Seconds that adrenaline lasts, and the speed it gives.
pub const RUSH: f32 = 12.0;
pub const RUSH_SPEED: f32 = 1.25;
/// Adrenaline that a medic starts with, and gets back after each wave.
pub const DOSES: u32 = 3;

/// Grenades that a soldier fills up to, one after each wave.
const GRENADES: u32 = 3;

/// Speeds of somebody who drags, and who carries.
const DRAG_SPEED: f32 = 2.4;
const SLING_SPEED: f32 = 3.6;
/// Farther than this, over the shoulder.
const DRAG_REACH: f32 = 12.0;
/// How far somebody goes for a wounded, and with them to a medical vehicle.
const CALL_REACH: f32 = 25.0;
const BED_REACH: f32 = 60.0;
/// Distance to the patient to take hold of them, and to a vehicle to load them.
const TAKE: f32 = 1.3;
pub const LOAD: f32 = 2.6;
/// Seconds between two looks for somebody to rescue, that a rescue may take, and that a wounded who
/// was moved stays in place.
const LOOK: f32 = 0.4;
const PATIENCE: f32 = 30.0;
const SETTLED: f32 = 12.0;
/// The wounded stop crawling when somebody comes this close to take them.
const REACHED: f32 = 3.0;
const THIN: f32 = 0.25;
/// Health per second inside a medical vehicle, and share of it to get off.
const ABOARD: f32 = 6.0;
const FIT: f32 = 0.6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Carrier {
    Player,
    Ally(usize),
}

/// Somebody who does not walk by themselves.
#[derive(Copy, Clone, Debug)]
pub struct Carried {
    pub by: Carrier,
    /// Feet and heading of the carrier, with the body over the shoulder. `None`: dragged.
    pub slung: Option<(Vec3, f32)>,
    /// Too close to the camera to draw it.
    pub unseen: bool,
}

/// Where a wounded is taken.
#[derive(Copy, Clone, Debug)]
pub struct Haven {
    pub at: Vec2,
    /// Entry of `AllyManager::beds`, as it was: the vehicle.
    pub bed: Option<Bed>,
}

/// A medical vehicle that takes one more.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Bed {
    /// Where to stand to load somebody.
    pub door: Vec2,
    pub y: f32,
    /// Place in the list of vehicles. `None`: one that is parked in the street.
    pub vehicle: Option<u8>,
}

/// Going for a wounded, or taking them away.
#[derive(Copy, Clone, Debug)]
pub struct Errand {
    pub patient: usize,
    /// Known once the patient is in their hands.
    pub to: Option<Haven>,
    pub slung: bool,
    left: f32,
}

impl Errand {
    pub(super) fn speed(&self) -> f32 {
        match (self.to, self.slung) {
            (None, _) => crate::game::gait::SPRINT,
            (_, true) => SLING_SPEED,
            (_, false) => DRAG_SPEED,
        }
    }
}

/// What was done to a patient, for whoever hears it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cue {
    Shock,
    Jab,
    Raised,
}

/// What somebody needs, and with what it is given.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Shock,
    Compress,
    Jab,
    Dress(ItemKind),
    ByHand,
    /// Only holds the bleeding.
    Hold,
}

impl Step {
    /// Seconds it takes, if it has an end.
    pub fn time(self) -> Option<f32> {
        match self {
            Step::Shock => Some(CHARGE),
            Step::Compress => Some(COMPRESSIONS),
            Step::Jab => Some(JAB),
            Step::Dress(_) => Some(DRESSING),
            _ => None,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Step::Shock => "DEFIBRILLATOR",
            Step::Compress => "CHEST COMPRESSIONS",
            Step::Jab => "ADRENALINE",
            Step::Dress(k) => k.name(),
            Step::ByHand => "FIRST AID",
            Step::Hold => "PRESSING THE WOUND",
        }
    }
}

/// What to do with `patient` having `pack`. `ready`: the defibrillator is charged up again.
pub fn next_step(patient: &Ally, pack: &Pack, trained: bool, ready: bool) -> Step {
    let has = |k| pack.find(k).is_some();
    match patient.vital {
        Vital::Arrest(_) if has(ItemKind::Defibrillator) && ready => Step::Shock,
        Vital::Arrest(_) if trained && !has(ItemKind::Defibrillator) => Step::Compress,
        Vital::Arrest(_) => Step::Hold,
        Vital::Down(_) if has(ItemKind::Adrenaline) => Step::Jab,
        Vital::Down(_) if !trained && has(ItemKind::Medkit) => Step::Dress(ItemKind::Medkit),
        Vital::Down(_) if !trained && has(ItemKind::Bandage) => Step::Dress(ItemKind::Bandage),
        Vital::Down(_) if !trained => Step::Hold,
        _ => Step::ByHand,
    }
}

impl Ally {
    /// On the ground and alive.
    pub fn wounded(&self) -> bool {
        matches!(self.vital, Vital::Down(_) | Vital::Arrest(_))
    }

    /// Wounded or dead where hands reach them.
    fn liftable(&self) -> bool {
        !self.is_up() && self.fall > 0.8 && self.seat.is_none() && self.carried.is_none() && self.climbing.is_none()
    }

    /// Lies there for whoever wants to treat them.
    pub fn treatable(&self) -> bool {
        self.wounded() && self.seat.is_none() && self.carried.is_none() && !self.cocooned && self.abducted_by.is_none()
    }

    /// Part of the treatment under way that is done.
    pub fn care(&self) -> f32 {
        self.care
    }

    pub(super) fn stand_up(&mut self, hp: f32) {
        self.vital = Vital::Up;
        self.hp = self.hp.max(hp).min(self.max_hp);
        (self.unhurt, self.care) = (0.0, 0.0);
    }

    /// Somebody treats it for `dt` with what there is in `pack`.
    pub fn tend(&mut self, dt: f32, pack: &mut Pack, trained: bool, recharge: &mut f32) -> Option<Cue> {
        let step = next_step(self, pack, trained, *recharge <= 0.0);
        self.healing = 0.25;
        if trained {
            self.load = infection::cared(self.load, dt);
        }
        if let Some(time) = step.time() {
            self.care += dt / time;
            if self.care < 1.0 {
                return None;
            }
            self.care = 0.0;
        }
        let mut spend = |k| {
            if let Some(at) = pack.find(k) {
                pack.remove(at);
            }
        };
        match step {
            Step::Shock | Step::Compress => {
                (self.vital, self.hp) = (Vital::Down(BLEED_OUT * PULSE_TIME), PULSE_HP);
                if step == Step::Shock {
                    *recharge = RECHARGE;
                }
                Some(Cue::Shock)
            }
            Step::Jab => {
                spend(ItemKind::Adrenaline);
                self.jab();
                Some(Cue::Jab)
            }
            Step::Dress(k) => {
                spend(k);
                let (amount, clears) = if k == ItemKind::Medkit { (70.0, infection::MEDKIT) } else { (25.0, infection::BANDAGE) };
                self.load *= clears;
                self.treat(amount / 70.0);
                self.hp = (self.hp + amount).min(self.max_hp);
                self.rise()
            }
            Step::ByHand => {
                let rate = if self.is_up() { STANDING } else { BY_HAND };
                self.treat(dt * 0.16);
                self.hp = (self.hp + rate * dt).min(self.max_hp);
                self.rise()
            }
            Step::Hold => None,
        }
    }

    /// A dose of adrenaline. Returns whether it was any use.
    pub fn jab(&mut self) -> bool {
        match self.vital {
            Vital::Up => {}
            Vital::Down(_) => self.stand_up(REVIVE_AT + 3.0),
            _ => return false,
        }
        self.rush = RUSH;
        true
    }

    fn rise(&mut self) -> Option<Cue> {
        if self.is_up() || self.hp < REVIVE_AT {
            return None;
        }
        self.stand_up(REVIVE_AT);
        Some(Cue::Raised)
    }

    /// The crew of a medical vehicle looks after it. Returns whether it is fit to get off.
    pub fn nurse(&mut self, dt: f32) -> bool {
        self.healing = 0.25;
        self.load = infection::cared(self.load, dt);
        if let Vital::Arrest(_) = self.vital {
            self.care += dt / CHARGE;
            if self.care >= 1.0 {
                (self.vital, self.hp, self.care) = (Vital::Down(BLEED_OUT * PULSE_TIME), PULSE_HP, 0.0);
            }
            return false;
        }
        self.treat(dt * 0.25);
        self.hp = (self.hp + ABOARD * dt).min(self.max_hp);
        self.rise();
        self.is_up() && self.hp >= self.max_hp * FIT
    }

    /// Bleeding, the heart that stops, and the body that is taken away.
    pub(super) fn bleed(&mut self, dt: f32) {
        if self.healing <= 0.0 {
            self.care = 0.0;
        }
        let treated = self.healing > 0.0;
        match &mut self.vital {
            Vital::Up => {}
            // Gradual wounds leave the soldier downed and rescuable instead of dying from a countdown;
            // they only enter Arrest/Dead if attacked/eaten while downed or overcome by infection.
            Vital::Down(_) => {}
            Vital::Arrest(t) => {
                if !treated {
                    *t -= dt;
                }
                if *t <= 0.0 {
                    self.vital = Vital::Dead(CORPSE_TIME);
                }
            }
            Vital::Dead(t) => {
                if self.carried.is_none() {
                    *t -= dt;
                }
            }
        }
    }
}

impl AllyManager {
    /// Entry `i` goes away and the last one takes its place.
    pub(super) fn forget(&mut self, i: usize) {
        self.allies.swap_remove(i);
        self.velocities.swap_remove(i);
        let last = self.allies.len();
        let now = |k: usize| if k == i { None } else if k == last { Some(i) } else { Some(k) };
        for a in &mut self.allies {
            a.errand = a.errand.and_then(|e| now(e.patient).map(|patient| Errand { patient, ..e }));
            if let Some(Carried { by: Carrier::Ally(k), .. }) = a.carried {
                match now(k) {
                    Some(k) => a.carried = a.carried.map(|c| Carried { by: Carrier::Ally(k), ..c }),
                    None => (a.carried, a.stand) = (None, None),
                }
            }
        }
        self.flying = self.flying.and_then(|(k, v)| now(k).map(|k| (k, v)));
        self.helper = self.helper.and_then(now);
    }

    /// Whoever the player carries or drags.
    pub fn in_hands(&self) -> Option<usize> {
        self.allies.iter().position(|a| a.carried.is_some_and(|c| c.by == Carrier::Player))
    }

    /// The closest wounded or dead soldier at hand, and how far.
    pub fn fallen_near(&self, feet: Vec3, reach: f32) -> Option<(usize, f32)> {
        let p = Vec2::new(feet.x, feet.z);
        let away = |a: &Ally| {
            // From the feet to the head: they lie on their backs, unless they crawl.
            let (low, high) = if a.crawl.turned > 0.5 { (-0.4, 1.0) } else { (0.0, 1.7) };
            let t = (a.pos - p).dot(a.forward_xz()).clamp(low, high);
            (a.pos - a.forward_xz() * t).distance(p)
        };
        let list = self.allies.iter().enumerate().filter(|(_, a)| a.liftable() && (a.feet().y - feet.y).abs() < 1.2);
        // The dead can wait.
        let score = |c: &(usize, f32)| c.1 + if self.allies[c.0].wounded() { 0.0 } else { 10.0 };
        list.map(|(i, a)| (i, away(a))).filter(|c| c.1 < reach).min_by(|a, b| score(a).total_cmp(&score(b)))
    }

    pub fn hold(&mut self, i: usize, by: Carrier) {
        let a = &mut self.allies[i];
        a.carried = Some(Carried { by, slung: None, unseen: false });
        a.selected = false;
    }

    /// Whoever carries `i` is at `feet`.
    pub fn bring(&mut self, i: usize, feet: Vec3, yaw: f32, slung: bool, unseen: bool, world: &World) {
        let a = &mut self.allies[i];
        let Some(c) = &mut a.carried else { return };
        c.unseen = unseen;
        if slung {
            c.slung = Some((feet, yaw));
            (a.pos, a.yaw, a.stand) = (Vec2::new(feet.x, feet.z), yaw, Some(feet));
            return;
        }
        c.slung = None;
        a.pulled = Some(feet);
        let hand = Vec2::new(feet.x, feet.z);
        let p = world.settle(trail(hand, a.pos, ARM + TO_VEST), THIN, feet.y);
        let back = (p - hand).normalize_or(Vec2::Y);
        (a.pos, a.yaw) = (p, back.x.atan2(back.y));
        a.stand = Some(up(p, world.rest(Vec3::new(p.x, feet.y + 0.3, p.y))));
    }

    /// Lets go of `i`, which leaves the hands at `vel`.
    pub fn release(&mut self, i: usize, vel: Vec3) {
        let a = &mut self.allies[i];
        let Some(c) = a.carried.take() else { return };
        a.moved = SETTLED;
        let floor = a.feet().y - terrain_height(a.pos.x, a.pos.y);
        a.lift = if floor > SAME_FLOOR { floor } else { 0.0 };
        a.stand = None;
        if let Some((feet, yaw)) = c.slung.filter(|_| a.vital.is_dead()) {
            a.loose = Some(Loose { feet, yaw, vel });
        }
        if let (Some((feet, _)), true) = (c.slung, vel != Vec3::ZERO) {
            a.stand = Some(feet + Vec3::Y * 1.2);
            self.flying = Some((i, vel));
        }
    }

    /// The body that somebody threw: where it is and its speed.
    pub fn body_in_flight(&self) -> Option<(Vec3, Vec3)> {
        self.flying.map(|(i, v)| (self.allies[i].feet(), v))
    }

    pub fn stop_body(&mut self) {
        if let Some((_, v)) = &mut self.flying {
            (v.x, v.z) = (v.x * 0.1, v.z * 0.1);
            self.stopped = true;
        }
    }

    /// Gives a ragdoll to the dead, which moves when something wakes it, and takes them to where it is. The wounded
    /// keep their pose, for whoever treats them.
    pub fn go_limp(&mut self, limp: &mut Limp) {
        for i in 0..self.allies.len() {
            self.tumble(i, limp);
            let a = &self.allies[i];
            let slung = a.carried.is_some_and(|c| c.slung.is_some());
            if !a.vital.is_dead() || a.hidden() || a.seat.is_some() || slung {
                (self.allies[i].limp, self.allies[i].loose) = (None, None);
                continue;
            }
            let (mut id, loose) = (a.limp, a.loose);
            let vel = self.velocities.get(i).copied().unwrap_or(Vec2::ZERO);
            let push = loose.map_or(Vec3::new(vel.x, 0.0, vel.y), |l| l.vel);
            let body = limp.follow(&mut id, a.fall, push, loose.is_some(), |frames, death| {
                let mut p = self.pose(i, Self::ground_of(a));
                p.death = death * (1.0 - a.crawl.turned);
                p.offhand = None;
                if let Some(l) = loose {
                    (p.ground, p.yaw, p.haul) = (soldier::shoulder_of(l.feet, l.yaw), l.yaw, Some(Hauling::Slung));
                }
                let bones = match self.moves.get(i).filter(|_| loose.is_none()) {
                    Some(moves) => soldier::pose_on(&p, frames.of(p.outfit), &moves.stance(&p)),
                    None => soldier::pose(&p, frames.of(p.outfit)),
                };
                Form::Soldier { bones, outfit: p.outfit, tint: squad_tint(p.outfit), weapon: loose.is_none().then_some(p.weapon), lost: 0 }
            });
            let a = &mut self.allies[i];
            (a.limp, a.loose) = (id, None);
            let Some(k) = body else { continue };
            if let Some(feet) = a.pulled.take().filter(|_| a.carried.is_some()) {
                limp.drag(k, feet);
            }
            if self.flying.is_some_and(|f| f.0 == i) {
                if std::mem::take(&mut self.stopped) {
                    limp.pool.check(k);
                }
                let (_, v) = limp.pool.place(k);
                self.flying = (limp.pool.is_moving(k) && v.length() > 2.0).then_some((i, v));
            }
            if !limp.pool.is_moving(k) {
                continue;
            }
            let lies = limp.lying(k);
            let a = &mut self.allies[i];
            a.pos = lies.feet;
            let over = lies.low - terrain_height(a.pos.x, a.pos.y);
            (a.stand, a.lift) = (None, if over > SAME_FLOOR { over } else { 0.0 });
            if let Some(head) = lies.head {
                // They lie on their backs.
                a.yaw = head + std::f32::consts::PI;
            }
        }
    }

    fn fly_body(&mut self, dt: f32, world: &World) {
        // A ragdoll flies by itself.
        let Some((i, mut v)) = self.flying.filter(|f| self.allies[f.0].limp.is_none()) else { return };
        let a = &mut self.allies[i];
        v.y -= 9.81 * dt;
        let at = a.feet() + v * dt;
        let p = world.settle(Vec2::new(at.x, at.z), THIN, at.y);
        if p.distance_squared(Vec2::new(at.x, at.z)) > 1e-6 {
            (v.x, v.z) = (0.0, 0.0);
        }
        let floor = world.rest(Vec3::new(p.x, at.y + 0.3, p.y));
        (a.pos, a.stand) = (p, Some(up(p, at.y.max(floor))));
        self.flying = (at.y > floor).then_some((i, v));
    }

    /// The best-placed of the selected soldiers takes wounded `i` to safety.
    pub fn order_rescue(&mut self, i: usize) -> bool {
        let at = self.allies[i].pos;
        let free = |a: &Ally| a.selected && a.is_up() && a.seat.is_none() && a.climbing.is_none();
        let near = (0..self.allies.len()).filter(|&k| free(&self.allies[k])).min_by(|&a, &b| self.allies[a].pos.distance_squared(at).total_cmp(&self.allies[b].pos.distance_squared(at)));
        let Some(k) = near.filter(|_| self.allies[i].treatable()) else { return false };
        for a in &mut self.allies {
            a.errand = a.errand.filter(|e| e.patient != i);
        }
        let a = &mut self.allies[k];
        (a.order_pos, a.boarding, a.brain.manual) = (None, None, false);
        a.brain.leave_cover();
        self.send(k, i);
        true
    }

    fn send(&mut self, rescuer: usize, patient: usize) {
        self.allies[rescuer].errand = Some(Errand { patient, to: None, slung: false, left: PATIENCE });
        self.squad.say(self.allies[rescuer].role, Say::OnMyWay);
    }

    /// Medics fill up on adrenaline.
    pub fn restock(&mut self) {
        for a in self.allies.iter_mut().filter(|a| a.role == Role::Medic && a.is_up()) {
            super::stock_doses(&mut a.kit.inventory.pack);
        }
        for a in self.allies.iter_mut().filter(|a| a.is_up()) {
            a.kit.inventory.add_grenades(1, GRENADES);
            a.stow();
            a.kit.inventory.resupply(2);
            // Also top up primary weapon magazines between waves.
            if let Some(primary) = crate::game::weapons::WeaponKind::ALL
                .into_iter()
                .find(|&w| !w.is_handgun() && w.fires_bullets() && a.kit.inventory.is_owned(w))
            {
                let cur = a.kit.inventory.pack.count(crate::game::items::ItemKind::mag_of(primary));
                if cur < 3 {
                    a.kit.inventory.stock(primary, 3 - cur);
                }
            }
        }
    }

    /// Who goes for the wounded, and how those who already did are getting on.
    pub(super) fn rescues(&mut self, dt: f32, leader: Leader, world: &World, zombies: &ZombieManager, nav: &Nav) {
        self.fly_body(dt, world);
        self.smoke_cd = (self.smoke_cd - dt).max(0.0);
        self.look -= dt;
        if self.look <= 0.0 {
            self.look = LOOK;
            self.watch_wounded(world, zombies);
            self.seek_refuge(world, zombies, nav);
            self.choose_helper(leader, world, zombies);
            self.volunteer(world, zombies);
        }
        for i in 0..self.allies.len() {
            // Nobody carries it any more.
            if let Some(Carrier::Ally(k)) = self.allies[i].carried.map(|c| c.by) {
                if self.allies[k].errand.is_none_or(|e| e.patient != i) {
                    self.release(i, Vec3::ZERO);
                }
            }
            self.advance_errand(i, dt, leader, world, zombies, nav);
        }
    }

    fn advance_errand(&mut self, i: usize, dt: f32, leader: Leader, world: &World, zombies: &ZombieManager, nav: &Nav) {
        let Some(mut e) = self.allies[i].errand else { return };
        let (a, p) = (&self.allies[i], &self.allies[e.patient]);
        e.left -= dt;
        let mine = p.carried.is_some_and(|c| c.by == Carrier::Ally(i));
        let able = a.is_up() && a.seat.is_none() && a.boarding.is_none() && a.climbing.is_none();
        if !able || !p.wounded() || p.seat.is_some() || p.carried.is_some() && !mine || e.left <= 0.0 {
            self.allies[i].errand = None;
            self.allies[e.patient].moved = SETTLED;
            if mine {
                self.release(e.patient, Vec3::ZERO);
            }
            return;
        }
        let (feet, yaw, role) = (a.feet(), a.yaw, a.role);
        match e.to {
            // A medic got there first and is at it.
            None if p.healing > 0.0 && p.safe => {
                self.allies[i].errand = None;
                return;
            }
            // Abort a suicidal run if the killzone heats up or the rescuer is critically hurt under fire.
            None if zombies.danger_at(p.feet(), world) >= 3.2
                || (a.hp < a.max_hp * 0.35 && a.brain.pressure > 0.40) =>
            {
                self.allies[i].errand = None;
                return;
            }
            None if a.apart(p.pos, p.feet().y) < TAKE + 0.2 => {
                let mut to = self.haven(e.patient, leader, world, zombies, nav);
                // Whoever is dragged trails behind: only a little farther are they in the place.
                let beyond = to.at + (to.at - p.pos).normalize_or(Vec2::Y) * (ARM + TO_VEST);
                e.slung = to.at.distance(p.pos) > DRAG_REACH || !nav.clear(to.at, beyond);
                if !e.slung && to.bed.is_none() {
                    to.at = beyond;
                }
                (e.to, e.left) = (Some(to), PATIENCE);
                self.hold(e.patient, Carrier::Ally(i));
                self.squad.say(role, if e.slung { Say::Carrying } else { Say::Dragging });
            }
            None => {}
            Some(to) => {
                self.bring(e.patient, feet, yaw, e.slung, false, world);
                let d = Vec2::new(feet.x, feet.z).distance(to.at);
                if d < if to.bed.is_some() { LOAD } else if e.slung { 0.9 } else { 0.3 } {
                    self.release(e.patient, Vec3::ZERO);
                    if let Some(bed) = to.bed {
                        self.loads.push((e.patient, bed));
                        self.squad.say(role, Say::Aboard);
                    }
                    self.allies[i].errand = None;
                    return;
                }
            }
        }
        self.allies[i].errand = Some(e);
    }

    /// Somebody is about to take wounded `i` in hand.
    pub(super) fn is_reached(&self, i: usize) -> bool {
        let p = self.allies[i].pos;
        self.allies.iter().any(|o| o.is_up() && o.pos.distance(p) < REACHED && (o.role == Role::Medic || o.errand.is_some_and(|e| e.patient == i)))
    }

    /// One of the wounded in the line of fire finds somewhere to drag themselves to.
    fn seek_refuge(&mut self, world: &World, zombies: &ZombieManager, nav: &Nav) {
        for a in self.allies.iter_mut().filter(|a| !a.safe && a.may_crawl() && a.crawl.wants()) {
            let Some(t) = self.squad.threat.or_else(|| zombies.find_nearest_alive(a.pos, 60.0).map(|z| zombies.position(z))) else { continue };
            a.crawl.to = refuge(a.feet(), up(t, 0.0), world, nav);
            // Nowhere to go: it looks again in a while.
            a.crawl.lain = 0.0;
            return;
        }
    }

    /// Who goes for the player on the ground: a medic, or the closest one who can,
    /// unless the spot is currently an active lethal swarm. If blocked by ranged fire, a nearby
    /// medic deploys tactical smoke to screen the rescue.
    fn choose_helper(&mut self, leader: Leader, world: &World, zombies: &ZombieManager) {
        if !self.leader_down {
            self.helper = None;
            return;
        }
        let spot = up(leader.pos, leader.y);
        let risk = zombies.danger_at(spot, world);
        if risk >= 3.8 {
            if self.smoke_cd <= 0.0
                && self.smoke_requests.len() < self.smoke_requests.capacity()
                && self.allies.iter().any(|a| a.role == Role::Medic && a.ready() && a.pos.distance(leader.pos) < 24.0)
            {
                self.smoke_requests.push(spot);
                self.smoke_cd = 18.0;
            }
            self.helper = None;
            return;
        }
        let away = |a: &Ally| a.apart(leader.pos, leader.y) + if a.role == Role::Medic { 0.0 } else { 500.0 };
        let free = |a: &Ally| a.ready() && a.stun.is_none();
        self.helper = (0..self.allies.len()).filter(|&k| free(&self.allies[k])).min_by(|&a, &b| away(&self.allies[a]).total_cmp(&away(&self.allies[b])));
    }

    /// Whether each wounded lies out of the line of fire.
    fn watch_wounded(&mut self, world: &World, zombies: &ZombieManager) {
        for a in self.allies.iter_mut().filter(|a| a.wounded()) {
            a.safe = a.seat.is_some() || !zombies.threatens(a.feet(), world);
        }
    }

    /// Whoever is free and close goes for a wounded that lies in the line of fire.
    fn volunteer(&mut self, world: &World, zombies: &ZombieManager) {
        let up = self.allies.iter().filter(|a| a.is_up()).count();
        for i in 0..self.allies.len() {
            let p = &self.allies[i];
            let busy = self.allies.iter().filter(|a| a.errand.is_some()).count();
            if busy >= (up / 3).max(1) || self.squad.holds_fire() {
                return;
            }
            let medic_near = self.allies.iter().any(|a| a.role == Role::Medic && a.is_up() && a.pos.distance(p.pos) < 3.5);
            let has_bed = self.beds.iter().any(|b| b.door.distance(p.pos) < BED_REACH && (b.y - p.feet().y).abs() < 3.0);
            let has_medic = self.allies.iter().any(|a| a.role == Role::Medic && a.is_up() && a.pos.distance(p.pos) >= 3.5 && a.pos.distance(p.pos) < CALL_REACH);
            // Rescue anyone in the line of fire, or anyone safe who can be brought to a medical vehicle or medic.
            let needs_move = !p.safe || has_bed || has_medic;
            if !p.treatable() || !needs_move || p.moved > 0.0 || p.healing > 0.0 || medic_near || self.allies.iter().any(|a| a.errand.is_some_and(|e| e.patient == i)) {
                continue;
            }
            // Evaluate tactical risk: do not suicide into a swarm or crossfire covering the wounded.
            // If a medic is nearby and the spot is too hot, pop tactical smoke to screen the rescue!
            let risk = zombies.danger_at(p.feet(), world);
            if risk >= 2.5 || world.veiled(p.feet()) {
                if risk >= 2.5
                    && self.smoke_cd <= 0.0
                    && self.smoke_requests.len() < self.smoke_requests.capacity()
                    && self.allies.iter().any(|a| a.role == Role::Medic && a.ready() && a.pos.distance(p.pos) < 24.0)
                {
                    self.smoke_requests.push(p.feet());
                    self.smoke_cd = 18.0;
                }
                continue;
            }
            let away = |a: &Ally| a.apart(p.pos, p.feet().y);
            let healthy = |a: &Ally| risk < 1.2 || a.hp >= a.max_hp * 0.35;
            let free = |a: &Ally| a.role != Role::Medic && a.ready() && healthy(a) && a.order_pos.is_none() && away(a) < CALL_REACH;
            let near = (0..self.allies.len()).filter(|&k| free(&self.allies[k])).min_by(|&a, &b| away(&self.allies[a]).total_cmp(&away(&self.allies[b])));
            if let Some(k) = near {
                self.send(k, i);
            }
        }
    }

    /// The best place for wounded `i`: a medical vehicle, behind cover, or just farther away.
    fn haven(&self, i: usize, leader: Leader, world: &World, zombies: &ZombieManager, nav: &Nav) -> Haven {
        let (p, y) = (self.allies[i].pos, self.allies[i].feet().y);
        let threat = self.squad.threat.or_else(|| zombies.find_nearest_alive(p, 60.0).map(|z| zombies.position(z)));
        let clear = |b: &&Bed| b.door.distance(p) < BED_REACH && (b.y - y).abs() < 3.0 && threat.is_none_or(|t| t.distance(b.door) > 10.0);
        if let Some(b) = self.beds.iter().filter(clear).min_by(|a, b| a.door.distance_squared(p).total_cmp(&b.door.distance_squared(p))) {
            return Haven { at: b.door, bed: Some(*b) };
        }
        let near = |at: Vec2| Haven { at, bed: None };
        let medic_pos = self
            .allies
            .iter()
            .enumerate()
            .filter(|(k, a)| *k != i && a.role == Role::Medic && a.is_up() && threat.is_none_or(|t| t.distance(a.pos) > 8.0))
            .map(|(_, a)| a.pos)
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
        let Some(threat) = threat else {
            // Nobody around: to a medic, or to the player.
            let to = medic_pos.unwrap_or(leader.pos);
            return near(world.resolve_circle(to + (p - to).normalize_or(Vec2::X) * 1.5, 0.45));
        };
        // If already safe and a medic is nearby, bring the wounded right to the medic.
        if self.allies[i].safe {
            if let Some(m) = medic_pos {
                return near(world.resolve_circle(m + (p - m).normalize_or(Vec2::X) * 1.4, 0.45));
            }
        }
        let search = Search { from: p, threat, anchor: p, leash: 16.0, gap: 9.0, low_only: false, advance: 0.0, foe: false };
        if let Some(s) = cover::find(world, &search, &[], |at| if nav.clear(p, at) { 0.0 } else { 6.0 }) {
            // The end of a wall is a place to shoot from: farther in, away from the corner.
            let inner = s.at + (s.at - s.peek).normalize_or_zero() * 1.2;
            return near(if nav.clear(s.at, inner) { inner } else { s.at });
        }
        let back = (p - threat).normalize_or(Vec2::Y);
        let out = [15.0f32, 10.0, 6.0].into_iter().flat_map(|d| [0.0f32, 0.6, -0.6].map(|t| p + Vec2::from_angle(t).rotate(back) * d));
        let free = |at: &Vec2| !nav.is_blocked(*at) && world.walkable(*at) && at.abs().max_element() < world.arena_half_size - 2.0;
        near(out.into_iter().find(free).unwrap_or(leader.pos))
    }

    /// Where a soldier over a shoulder is drawn from.
    pub(super) fn ground_of(a: &Ally) -> Vec3 {
        a.carried.and_then(|c| c.slung).map_or(a.feet(), |(feet, yaw)| soldier::shoulder_of(feet, yaw))
    }
}

#[cfg(test)]
mod tests;
