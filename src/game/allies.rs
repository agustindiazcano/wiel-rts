use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

pub mod rescue;

use rescue::{Bed, Carried, Cue, Errand, DOSES, RUSH_SPEED};
use wiel_engine::camera::TacticalCamera;
use crate::game::models::terrain_height;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use crate::game::dodge::Dodge;
use crate::game::engineer::WorkOrder;
use crate::game::gadgets::Task;
use crate::game::gait::{self, Breath};
use crate::game::harm::Harm;
use crate::game::ids::MeshId;
use crate::game::infection;
use crate::game::items::{Item, ItemKind, Pack, BURDENED, CARRY};
use crate::game::soldier::{self, Gender, Hauling, Offhand, Outfit, SoldierPose};
use crate::game::lean;
use crate::game::leap::{self, Leap};
use crate::game::limp::Loose;
use crate::game::ragdoll::Id;
use crate::game::nav::Nav;
use crate::game::pounce::Grip;
use crate::game::thrown::Toss;
use crate::game::wounded::Crawl;
use crate::game::player::Stance;
use crate::game::weapons::{Inventory, WeaponKind};
use crate::game::ballistics::Zone;
use crate::game::squad::follow::Follow;
use crate::game::squad::{self, Brain, Goal, Say, Squad};
use crate::game::world::bigcity::inside::Way;
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

const ALLY_RADIUS: f32 = 0.42;
const ALLY_MAX_HP: f32 = 90.0;
const ALLY_SPAWN_OFFSET: f32 = 3.2;
const ALLY_SHOT_RANGE: f32 = 40.0;
/// Both on the open beach of 1944.
const ALLY_BEACH_RANGE: f32 = 78.0;
/// Share of the weapon's damage: a squad fires many bullets.
const ALLY_DAMAGE: f32 = 0.55;
/// Aim error in radians of the first bullet of a burst, and how much each bullet adds.
const ALLY_AIM_ERROR: f32 = 0.020;
const ALLY_CLIMB: f32 = 0.0045;
/// Wounds only close up to this share of the health, and only out of the fight: medics do the rest.
const REST_HEAL: f32 = 0.45;
const REST_HEAL_PER_SEC: f32 = 1.5;
const REST_AFTER: f32 = 6.0;
/// Seconds a soldier lies wounded before the heart stops.
pub const BLEED_OUT: f32 = 28.0;
pub const CORPSE_TIME: f32 = 12.0;
const MEDIC_RANGE: f32 = 32.0;
/// How far somebody comes from for the player, and what those who are not medics can do.
const LEADER_RANGE: f32 = 80.0;
const MATE_HEAL_PER_SEC: f32 = 12.0;
const MEDIC_REACH: f32 = 1.7;
const MEDIC_HEAL_PER_SEC: f32 = 20.0;
/// Health at which a wounded soldier stands up again.
pub(super) const REVIVE_AT: f32 = 32.0;
/// Next to a player who walks, a little faster than them to keep the place.
const ALLY_STROLL: f32 = gait::WALK * 1.3;
/// Stepping back with the weapon up.
const BACKPEDAL: f32 = 3.0;
/// Farther than this from the player they sprint to catch up.
const CATCH_UP: f32 = 9.0;
/// Whoever follows the player gets up when left this far behind.
pub const LEFT_BEHIND: f32 = 12.0;
/// Seconds without a target after which a half-empty magazine is changed.
const QUIET: f32 = 1.5;
const ALLY_MUZZLE_FLASH_DUR: f32 = 0.075;
/// A hostile this close gets a blow instead of a bullet; it bites from a little nearer.
pub const MELEE_ALARM: f32 = 1.25;
pub const MELEE_REACH: f32 = 1.7;
pub const STRIKE_TIME: f32 = 0.42;
const TOSS_TIME: f32 = 0.8;
/// Height from which somebody of the squad is on a floor or roof of BIG CITY, and how far they
/// shoot from there.
pub const ALLY_ROOF: f32 = 2.0;
pub const ALLY_ROOF_RANGE: f32 = 80.0;
const GOLDEN_ANGLE: f32 = 2.399_963_1;
/// Minimum water depth (m) for allies to transition from wading to swimming.
const SWIM_MIN_DEPTH: f32 = 0.85;
const SWIM_SURFACE_SPEED: f32 = 2.8;
const SWIM_SPRINT_SPEED: f32 = 3.2;
const SWIM_DIVE_SPEED: f32 = 2.5;
const SWIM_VERT_SPEED: f32 = 2.4;
/// Autonomous oxygen safety thresholds: below 30% breath, ascend straight to the surface until >= 85%.
pub const OXYGEN_URGENT_SURFACE: f32 = 0.30;
pub const OXYGEN_SAFE_RESUME: f32 = 0.85;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Rifleman,
    Smg,
    Gunner,
    /// Looks for the wounded and treats them; carries an SMG.
    Medic,
}

impl Role {
    pub const ALL: [Role; 4] = [Role::Rifleman, Role::Smg, Role::Gunner, Role::Medic];

    pub fn weapon(self) -> WeaponKind {
        match self {
            Role::Rifleman => WeaponKind::AssaultRifle,
            Role::Smg | Role::Medic => WeaponKind::Smg,
            Role::Gunner => WeaponKind::M249,
        }
    }

    pub fn cost(self) -> u32 {
        match self {
            Role::Rifleman => 120,
            Role::Smg => 90,
            Role::Gunner => 220,
            Role::Medic => 160,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Vital {
    Up,
    /// Wounded on the ground, with the seconds left to live.
    Down(f32),
    /// The heart stopped, with the seconds left to start it again.
    Arrest(f32),
    /// Seconds until the body is removed.
    Dead(f32),
}

impl Vital {
    pub fn is_dead(self) -> bool {
        matches!(self, Self::Dead(_))
    }
}

/// The player, as the squad sees them.
#[derive(Copy, Clone, Debug)]
pub struct Leader {
    pub pos: Vec2,
    /// Height of the feet.
    pub y: f32,
    /// Share of the health, 0 when dead.
    pub health: f32,
    /// How far the infection has gone.
    pub load: f32,
}

/// Shot emitted by an allied squad soldier for the game loop to trace and resolve.
#[derive(Copy, Clone, Debug)]
pub struct AllyShot {
    pub muzzle: Vec3,
    pub dir: Vec3,
    pub range: f32,
    pub damage: f32,
    pub weapon: WeaponKind,
}

/// How a passenger travels.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Ride {
    Standing,
    Sitting,
    /// Out of sight in a closed cabin.
    Inside,
}

/// How an AI soldier chooses between hip-fire and aiming down sights.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum FirePosture {
    /// Aims when stationary or walking at medium/long range; hip-fires when running or at point-blank.
    #[default]
    Auto,
    /// Prefers slowing to a walk or stopping to aim down sights.
    Aimed,
    /// Fires from the hip without slowing down.
    Hip,
}

impl FirePosture {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Aimed,
            Self::Aimed => Self::Hip,
            Self::Hip => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO AIM",
            Self::Aimed => "AIM",
            Self::Hip => "HIP",
        }
    }
}

/// Rules of engagement for a squad soldier.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Roe {
    #[default]
    Free,
    Return,
    Hold,
}

impl Roe {
    pub fn next(self) -> Self {
        match self {
            Self::Free => Self::Return,
            Self::Return => Self::Hold,
            Self::Hold => Self::Free,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "FREE",
            Self::Return => "RETURN",
            Self::Hold => "HOLD FIRE",
        }
    }
}

/// Friendly AI tactical soldier that escorts the player in formation and lays down rifle fire.
#[derive(Copy, Clone, Debug)]
pub struct Ally {
    pub pos: Vec2,
    pub(super) civilian: Option<super::custom::CivilianModel>,
    /// Where it was a frame ago.
    pub was: Vec2,
    pub yaw: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub walk_phase: f32,
    pub role: Role,
    pub weapon: WeaponKind,
    pub vital: Vital,
    /// 0 standing, 1 on the ground.
    pub(super) fall: f32,
    /// Seconds since the last wound.
    unhurt: f32,
    /// Being treated or treating somebody.
    pub healing: f32,
    /// Bullets left in the current burst.
    burst: u32,
    /// Bullets in the magazine. There is always another one: only the change takes time.
    pub ammo: u32,
    /// Seconds left of the change of magazine.
    pub reload: f32,
    /// Seconds without anybody to shoot at.
    quiet: f32,
    pub stance: Stance,
    /// The pose on its way to `stance`.
    pub crouch: f32,
    pub prone: f32,
    /// World Y elevation of the feet while swimming or diving.
    pub swim_y: f32,
    /// Smoothed 3D swim velocity pitch in radians (`[-1.134, 1.134]`, positive = ascending).
    pub swim_pitch: f32,
    /// Autonomous oxygen safety override: ascends straight to surface when breath < 30% until >= 85%.
    pub urgent_surface: bool,
    /// Flashlight on.
    pub light: bool,
    /// Told to hurry to its order.
    pub run: bool,
    /// Told to go at a walk.
    pub walk: bool,
    pub breath: Breath,
    pub fire_cooldown: f32,
    pub muzzle_timer: f32,
    /// Seconds until it can strike again in close combat, and how far along the last strike is.
    melee_cooldown: f32,
    strike: f32,
    pub hit_flash: f32,
    /// Brief upper-body impact flinch `(pitch_back, shoulder_twist)` decayed exponentially.
    pub hit_flinch: Vec2,
    /// The chimera has taken its body.
    pub taken: bool,
    pub formation_angle: f32,
    pub selected: bool,
    pub order_pos: Option<Vec2>,
    /// Height of the floor where the order leads.
    pub(super) order_y: f32,
    /// Height of the feet over the ground: floors and roofs of TOWN.
    pub lift: f32,
    /// Common goal of the units that got the same order: they share its path.
    pub(super) order_center: Vec2,
    /// How it travels while `seat` is set.
    pub ride: Ride,
    /// Vehicle and seat where it rides. The vehicle moves it.
    pub seat: Option<(u8, u8)>,
    /// Vehicle it is walking to.
    pub boarding: Option<u8>,
    /// Meters walked from the foot of the ramp to the seat, in a ship with a ramp. Below zero, it waits its turn.
    pub aisle: f32,
    /// Walking back to the ramp to get off.
    pub leaving: bool,
    /// Steps of somebody that a vehicle moves, from 0 to 1.
    pub gait: f32,
    /// Behind closed walls: neither sees nor shoots.
    pub stowed: bool,
    /// On the way up or down through a building of BIG CITY, out of sight: where it comes out and
    /// the seconds left.
    pub climbing: Option<(Vec3, f32)>,
    /// Where its feet are when that is not the ground.
    pub stand: Option<Vec3>,
    pub gender: Gender,
    pub outfit: Outfit,
    /// What it carries. `weapon` and `ammo` are ahead of it until `stow`.
    pub kit: Kit,
    /// Carries too much to run.
    pub burdened: bool,
    /// How far the infection has gone, from 0 to 1.
    pub load: f32,
    /// Wounds of the legs, and what is on its body or in its blood.
    pub harm: Harm,
    /// An explosion left nothing of it.
    pub torn: bool,
    /// What it is doing and why.
    pub brain: Brain,
    /// Who has it in their hands while it cannot walk.
    pub carried: Option<Carried>,
    /// Its ragdoll, once dead.
    pub limp: Option<Id>,
    /// Somebody has just let go of it from their shoulder.
    pub loose: Option<Loose>,
    /// Feet of whoever drags it.
    pub pulled: Option<Vec3>,
    /// Going for a wounded, or taking them to safety.
    pub errand: Option<Errand>,
    /// Going to plant something, or for something planted.
    pub task: Option<Task>,
    /// Part of the treatment under way that is done, and seconds until its defibrillator is ready.
    care: f32,
    recharge: f32,
    /// Seconds of adrenaline left.
    pub rush: f32,
    /// Lying out of the line of fire, and seconds that it stays where somebody left it.
    pub safe: bool,
    moved: f32,
    /// Taken aboard a medical vehicle to be looked after.
    pub stretcher: bool,
    /// Jumping over something, and seconds until it looks for the next one.
    pub leap: Option<Leap>,
    leap_look: f32,
    /// Active lateral combat dodge / sidestep and its cooldown.
    pub dodge: Dodge,
    /// Hostile currently pinning this soldier on the ground, and 0..1 pose blend.
    pub pinned_by: Option<usize>,
    pub pinned: f32,
    /// The struggle with whoever threw it down.
    pub grip: Grip,
    /// What a blast or a heavy blow does to it.
    pub thrown: Toss,
    /// How it drags itself while it lies wounded.
    pub crawl: Crawl,
    /// Seconds left in a quick weapon swap, ground scavenge reach, or ammo handoff animation.
    pub swap: f32,
    pub scavenge_anim: f32,
    pub handoff: f32,
    /// Ground stash or dry teammate this soldier is walking to in order to scavenge/share supplies.
    pub scavenge_go: Option<Vec2>,
    /// Hostile currently dragging this wounded soldier away, and whether they are cocooned in a hive.
    pub abducted_by: Option<usize>,
    pub cocooned: bool,
    /// Where it is throwing a grenade, and how far along the move is.
    pub toss: Option<(Vec3, f32)>,
    /// The same with a stun grenade, which leaves the hand by itself.
    pub stun: Option<(Vec3, f32)>,
    /// Which way it looks at the place it was sent to.
    pub watch: Option<Vec2>,
    /// Leaning out of a corner: 1 to the right, -1 to the left.
    pub tilt: f32,
    /// 0 firing from the hip, 1 aiming down the sights (only while standing still or walking).
    pub sights: f32,
    /// Preferred firing posture (auto, aimed, hip).
    pub fire_posture: FirePosture,
    /// Rules of engagement for this soldier.
    pub roe: Roe,
    /// Queued RTS waypoints (up to 4).
    pub waypoints: [Option<Vec2>; 4],
    /// Attack-move mode: slows to aim and engage contacts along the way.
    pub attack_move: bool,
    /// How it moved in the last update.
    vel: Vec2,
    /// A job at a door, a console or something on the ground, and where it has to stand for it.
    pub work: Option<WorkOrder>,
    pub work_at: Vec2,
    /// Where it was posted before the job.
    work_home: Option<Vec2>,
    /// Part of it done, and seconds since it last got on with it.
    pub work_done: f32,
    pub work_time: f32,
}

/// Belongings of a soldier that the player controls or controlled.
#[derive(Copy, Clone, Debug)]
pub struct Kit {
    pub inventory: Inventory,
    /// `None` for the officer the game starts with.
    pub role: Option<Role>,
}

/// Fills up the adrenaline of a medic.
fn stock_doses(pack: &mut Pack) {
    while pack.count(ItemKind::Adrenaline) < DOSES && pack.add(Item::new(ItemKind::Adrenaline)) {}
}

impl Kit {
    pub fn of(role: Role, weapon: WeaponKind) -> Self {
        let mut inventory = Inventory::with(weapon);
        if role == Role::Medic {
            for _ in 0..2 {
                inventory.pack.add(Item::new(ItemKind::Medkit));
            }
            // In 1944 there was nothing like it: only two hands.
            if !weapon.is_1944() {
                inventory.pack.add(Item::new(ItemKind::Defibrillator));
            }
            stock_doses(&mut inventory.pack);
        }
        Self { inventory, role: Some(role) }
    }
}

impl Ally {
    /// Writes the weapon in its hands and the rounds left in it down in the backpack.
    pub fn stow(&mut self) {
        self.kit.inventory.equip(self.weapon);
        self.kit.inventory.load(self.weapon, self.ammo);
    }

    /// Its backpack changed: takes out the best weapon left there and feels the weight.
    pub fn repack(&mut self) {
        let inv = &mut self.kit.inventory;
        if let Some(w) = inv.best_for_squad() {
            inv.active = w;
            if w != self.weapon {
                (self.weapon, self.reload, self.burst) = (w, 0.0, 0);
            }
            self.ammo = inv.active_ammo();
        }
        self.burdened = inv.pack.weight() > CARRY;
    }

    #[inline]
    pub fn forward_xz(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }

    /// World position of the feet.
    pub fn feet(&self) -> Vec3 {
        self.stand.unwrap_or_else(|| Vec3::new(self.pos.x, terrain_height(self.pos.x, self.pos.y) + self.lift, self.pos.y))
    }

    /// Distance to somebody, much longer when there is a floor in between.
    fn apart(&self, pos: Vec2, y: f32) -> f32 {
        self.pos.distance(pos) + if self.lift != 0.0 || y != 0.0 { ((self.feet().y - y).abs() - SAME_FLOOR).max(0.0) * 6.0 } else { 0.0 }
    }

    pub(super) fn may_fire(&self) -> bool {
        match self.roe {
            Roe::Free => true,
            Roe::Return => self.unhurt < 6.0 || self.brain.return_fire > 0.0,
            Roe::Hold => false,
        }
    }

    pub fn is_up(&self) -> bool {
        self.vital == Vital::Up
    }

    /// On its feet and free to fight.
    pub fn ready(&self) -> bool {
        self.is_up() && !self.grip.down() && !self.thrown.off() && self.pinned_by.is_none() && self.seat.is_none() && self.boarding.is_none() && self.climbing.is_none() && self.errand.is_none()
    }

    pub fn velocity(&self) -> Vec2 {
        self.vel
    }

    /// Nobody can see it, touch it or shoot at it.
    /// Goes with the player step by step: no order and no post of its own.
    pub fn tied(&self) -> bool {
        self.order_pos.is_none() && self.brain.post.is_none()
    }

    /// The place it does not go far from, but for the player.
    pub fn anchor(&self) -> Option<Vec2> {
        self.order_pos.or(self.brain.post.map(|p| Vec2::new(p.x, p.z)))
    }

    /// Without an order, over `far` meters from where it belongs: its post, or the player.
    pub fn strays(&self, player: Vec2, far: f32) -> bool {
        self.order_pos.is_none() && self.pos.distance(self.anchor().unwrap_or(player)) > far
    }

    pub fn hidden(&self) -> bool {
        self.torn || self.climbing.is_some() || self.seat.is_some() && self.ride == Ride::Inside
    }

    pub fn new(role: Role, pos: Vec2, yaw: f32, angle: f32) -> Self {
        let max_hp = if role == Role::Gunner { ALLY_MAX_HP * 1.3 } else { ALLY_MAX_HP };
        Self {
            was: pos,
            pos,
            yaw,
            hp: max_hp,
            max_hp,
            walk_phase: angle,
            role,
            weapon: role.weapon(),
            vital: Vital::Up,
            fall: 0.0,
            limp: None,
            loose: None,
            pulled: None,
            unhurt: REST_AFTER,
            healing: 0.0,
            burst: 0,
            ammo: role.weapon().stats().mag,
            reload: 0.0,
            quiet: 0.0,
            load: 0.0,
            harm: Harm::default(),
            torn: false,
            stance: Stance::Standing,
            crouch: 0.0,
            prone: 0.0,
            swim_y: 0.0,
            swim_pitch: 0.0,
            urgent_surface: false,
            light: false,
            run: false,
            walk: false,
            breath: Breath::default(),
            fire_cooldown: 0.2 + 0.1 * angle.sin().abs(),
            muzzle_timer: 0.0,
            melee_cooldown: 0.0,
            strike: 1.0,
            hit_flash: 0.0,
            hit_flinch: Vec2::ZERO,
            taken: false,
            formation_angle: angle,
            selected: false,
            civilian: None,
            order_pos: None,
            order_y: 0.0,
            lift: 0.0,
            order_center: pos,
            ride: Ride::Standing,
            seat: None,
            boarding: None,
            aisle: 0.0,
            leaving: false,
            gait: 0.0,
            stowed: false,
            climbing: None,
            stand: None,
            gender: Gender::Male,
            outfit: Outfit::Marine,
            kit: Kit::of(role, role.weapon()),
            burdened: false,
            brain: Brain::default(),
            carried: None,
            errand: None,
            task: None,
            care: 0.0,
            recharge: 0.0,
            rush: 0.0,
            safe: false,
            moved: 0.0,
            stretcher: false,
            leap: None,
            leap_look: 0.0,
            dodge: Dodge::default(),
            pinned_by: None,
            pinned: 0.0,
            grip: Grip::default(),
            thrown: Toss::default(),
            crawl: Crawl::default(),
            swap: 0.0,
            scavenge_anim: 0.0,
            handoff: 0.0,
            scavenge_go: None,
            abducted_by: None,
            cocooned: false,
            toss: None,
            stun: None,
            watch: None,
            tilt: 0.0,
            sights: 0.0,
            fire_posture: FirePosture::Auto,
            roe: Roe::Free,
            waypoints: [None; 4],
            attack_move: false,
            vel: Vec2::ZERO,
            work: None,
            work_at: Vec2::ZERO,
            work_home: None,
            work_done: 0.0,
            work_time: 0.0,
        }
    }

    pub fn order(&mut self, goal: Vec2, center: Vec2) {
        self.order_pos = Some(goal);
        self.order_center = center;
        // To stay is to stay on this floor; anything else is down on the ground.
        self.order_y = if goal == self.pos { self.lift } else { 0.0 };
        (self.run, self.watch, self.work) = (false, None, None);
        self.waypoints = [None; 4];
        self.attack_move = false;
        self.errand = None;
        self.brain.leave_cover();
        self.brain.place = None;
        self.brain.hold = goal == self.pos;
    }

    /// Sends it to do a job at `at`, with the height over the ground in `y`. Then it goes back to where it was.
    pub fn put_to_work(&mut self, work: WorkOrder, at: Vec3) {
        let home = if self.work.is_some() { self.work_home } else { self.order_pos };
        self.order_up(at);
        (self.work, self.work_at, self.work_home) = (Some(work), Vec2::new(at.x, at.z), home);
        (self.work_done, self.work_time, self.scavenge_go) = (0.0, 0.0, None);
        (self.stance, self.brain.manual, self.walk) = (Stance::Standing, false, false);
    }

    /// Close enough to `at` to work on it.
    pub fn stop_at_work(&mut self, at: Vec2) {
        (self.order_pos, self.watch) = (Some(self.pos), Some((at - self.pos).normalize_or(Vec2::Y)));
        self.work_time = 0.0;
    }

    pub fn end_work(&mut self) {
        if self.work.take().is_some() {
            match self.work_home.take() {
                Some(home) => self.order(home, home),
                None => (self.order_pos, self.watch) = (None, None),
            }
        }
    }

    /// An order to a place on some floor of a building.
    pub fn order_up(&mut self, goal: Vec3) {
        self.order(Vec2::new(goal.x, goal.z), Vec2::new(goal.x, goal.z));
        self.order_y = goal.y;
    }

    /// First aid, also for the wounded on the ground whose heart beats. Returns whether it was any use.
    pub fn heal(&mut self, amount: f32) -> bool {
        if matches!(self.vital, Vital::Dead(_) | Vital::Arrest(_)) || self.hp > self.max_hp - 0.5 && !self.harm.needs_care() {
            return false;
        }
        self.treat(amount / 70.0);
        self.hp = (self.hp + amount).min(self.max_hp);
        if self.hp >= REVIVE_AT {
            self.vital = Vital::Up;
        }
        self.unhurt = 0.0;
        true
    }

    /// Splints for the legs and something for the blood. `share` from 0 to 1.
    pub(super) fn treat(&mut self, share: f32) {
        self.harm.mend(share * 1.6);
        self.harm.status.cure(share);
    }

    /// Nobody will raise it, bury it nor carry it: there is no body.
    pub fn tear(&mut self) {
        self.succumb();
        if self.kit.role.is_none() { return; }
        // Its belongings fall to the ground before it goes off the list.
        self.vital = Vital::Dead(0.2);
        (self.torn, self.load, self.fall) = (true, 0.0, 1.0);
    }

    /// Comes out of a building at `to`.
    pub fn appear(&mut self, to: Vec3) {
        (self.climbing, self.brain.post) = (None, None);
        self.brain.leave_cover();
        (self.pos, self.was) = (Vec2::new(to.x, to.z), Vec2::new(to.x, to.z));
        self.lift = to.y - terrain_height(to.x, to.z);
    }

    /// The infection takes it: nobody can raise it any more.
    pub fn succumb(&mut self) {
        self.vital = if self.kit.role.is_none() {
            self.load = 0.0;
            Vital::Down(BLEED_OUT)
        } else {
            Vital::Dead(CORPSE_TIME)
        };
        (self.hp, self.selected, self.burst) = (0.0, false, 0);
    }

    /// Share of the body that a bullet can reach.
    pub fn exposure(&self) -> f32 {
        (1.0 - 0.35 * self.crouch - 0.65 * self.prone) * (1.0 - (1.0 - lean::SHOWS) * self.tilt.abs())
    }

    /// 0 when not reloading, else progress in (0, 1).
    pub fn reload_progress(&self) -> f32 {
        if self.reload > 0.0 { 1.0 - (self.reload / self.weapon.stats().reload_time).clamp(0.0, 1.0) } else { 0.0 }
    }
}

/// Blue-gray fatigues tell the marines of the squad apart.
pub fn squad_tint(outfit: Outfit) -> [f32; 4] {
    if outfit == Outfit::Marine { [0.72, 0.92, 1.18, 1.0] } else { [1.0; 4] }
}

/// Highest that somebody can be in the middle of a jump.
const CLEARED: f32 = 2.6;
/// Closer in height than this, two soldiers are on the same floor.
const SAME_FLOOR: f32 = 1.6;

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// `p` at `y` over its ground.
fn over(p: Vec2, y: f32) -> Vec3 {
    up(p, terrain_height(p.x, p.y) + y)
}

/// Nobody walks through the player: in first person that is through the camera.
pub fn make_room(p: Vec2, player: Vec2) -> Vec2 {
    const ROOM: f32 = 1.0;
    let away = p - player;
    if away.length_squared() < ROOM * ROOM {
        player + away.normalize_or(Vec2::X) * ROOM
    } else {
        p
    }
}

/// Manages the player's allied tactical squad with zero per-frame heap allocations.
pub struct AllyManager {
    pub allies: Vec<Ally>,
    velocities: Vec<Vec2>,
    /// How each one was moving. If somebody leaves and the rest change places, they notice the jump and start again.
    moves: Vec<crate::game::clip::Moves>,
    sep_buf: Vec<Vec2>,
    /// Blows of the last update: where from and toward where.
    pub strikes: Vec<(Vec3, Vec2)>,
    /// Where somebody began to reload, until it is heard.
    pub reloads: Vec<Vec2>,
    /// Grenades that left a hand in the last update: from where and to where.
    pub throws: Vec<(Vec3, Vec3)>,
    /// Medical vehicles around, and who was just loaded in one.
    pub beds: Vec<Bed>,
    pub loads: Vec<(usize, Bed)>,
    /// What the medics did in the last update, until it is heard.
    pub cues: Vec<(Vec3, Cue)>,
    /// Places that harm, which nobody walks into without an order.
    pub dangers: Vec<(Vec2, f32)>,
    /// The dead soldier that somebody threw, and its speed.
    flying: Option<(usize, Vec3)>,
    /// The one that flies has just hit somebody.
    stopped: bool,
    /// Seconds until somebody looks for wounded to rescue.
    look: f32,
    spawn_counter: u32,
    /// The squad wears and carries what it would in 1944, and sees further over the open beach.
    pub of_1944: bool,
    /// The squad is a S.W.A.T. team.
    pub police: bool,
    /// Its marines are the new ones (`outfit new|old`). They stay off until the author says so.
    pub recruits: bool,
    pub squad: Squad,
    /// Where the wounded left blood, until somebody paints it.
    pub stains: Vec<(Vec3, Vec2)>,
    /// The player lies wounded, and who goes for them.
    pub leader_down: bool,
    pub helper: Option<usize>,
    /// Tactical smoke requests queued by medics before hot rescues.
    pub smoke_requests: Vec<Vec3>,
    pub(super) smoke_cd: f32,
}

impl Default for AllyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl AllyManager {
    pub fn new() -> Self {
        Self {
            allies: Vec::with_capacity(16),
            velocities: Vec::with_capacity(16),
            moves: Vec::with_capacity(16),
            sep_buf: Vec::with_capacity(16),
            strikes: Vec::with_capacity(32),
            reloads: Vec::with_capacity(64),
            throws: Vec::with_capacity(8),
            beds: Vec::with_capacity(32),
            loads: Vec::with_capacity(8),
            cues: Vec::with_capacity(16),
            dangers: Vec::with_capacity(48),
            flying: None,
            stopped: false,
            look: 0.0,
            spawn_counter: 0,
            of_1944: false,
            recruits: false,
            police: false,
            squad: Squad::default(),
            stains: Vec::with_capacity(16),
            leader_down: false,
            helper: None,
            smoke_requests: Vec::with_capacity(4),
            smoke_cd: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.allies.clear();
        self.velocities.clear();
        self.sep_buf.clear();
        self.beds.clear();
        self.loads.clear();
        self.cues.clear();
        self.dangers.clear();
        self.smoke_requests.clear();
        self.smoke_cd = 0.0;
        self.flying = None;
        // How they follow is a choice of the player, not of the battle.
        self.squad = self.squad.renewed();
        self.spawn_counter = 0;
    }

    #[inline]
    pub fn count(&self) -> u32 {
        self.allies.iter().filter(|a| !matches!(a.vital, Vital::Dead(_))).count() as u32
    }

    /// Spawns a friendly tactical soldier at a safe staggered offset around `player_pos`.
    pub fn spawn_near(&mut self, role: Role, player_pos: Vec2, world: &World) {
        let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
        self.spawn_counter = self.spawn_counter.wrapping_add(1);

        let raw_pos = player_pos + Vec2::new(angle.cos(), angle.sin()) * ALLY_SPAWN_OFFSET;
        let pos = world.resolve_circle(raw_pos, ALLY_RADIUS);
        let away = (pos - player_pos).normalize_or(Vec2::new(angle.cos(), angle.sin()));

        let is_female = self.spawn_counter % 2 == 1 && !self.of_1944;
        let mut ally = Ally::new(role, pos, away.x.atan2(away.y), angle);
        if is_female {
            ally.gender = Gender::Female;
            ally.outfit = if self.police {
                Outfit::OfficerF
            } else if role == Role::Medic {
                Outfit::MedicF
            } else {
                Outfit::MarineF
            };
        }
        self.allies.push(ally);
        self.velocities.push(Vec2::ZERO);
        self.refit();
    }

    /// Weapon and uniform of 1944 for the last one, if that is the time of the map.
    fn refit(&mut self) {
        let k = self.spawn_counter;
        if let Some(a) = self.allies.last_mut().filter(|_| self.police) {
            a.outfit = if a.gender == Gender::Female { Outfit::OfficerF } else { Outfit::Officer };
        }
        if let Some(a) = self.allies.last_mut().filter(|_| self.of_1944) {
            a.weapon = match a.role {
                Role::Rifleman if k % 5 == 4 => WeaponKind::Springfield,
                Role::Rifleman => WeaponKind::Garand,
                Role::Smg => WeaponKind::Thompson,
                Role::Gunner => WeaponKind::Bar,
                Role::Medic => WeaponKind::CarbineM1,
            };
            (a.ammo, a.outfit) = (a.weapon.stats().mag, Outfit::Gi);
            a.kit = Kit::of(a.role, a.weapon);
        }
        if self.recruits {
            self.enroll(true);
        }
    }

    /// Changes the marines of the squad for the new ones, or back.
    pub fn enroll(&mut self, new: bool) {
        self.recruits = new;
        for a in &mut self.allies {
            if new && matches!(a.outfit, Outfit::Marine | Outfit::MarineF | Outfit::MedicF) {
                a.outfit = Outfit::recruit(a.gender, a.role, (a.formation_angle * 7.0) as usize);
            } else if !new && a.outfit.is_recruit() {
                a.outfit = match (a.gender, a.role) {
                    (Gender::Male, _) => Outfit::Marine,
                    (_, Role::Medic) => Outfit::MedicF,
                    _ => Outfit::MarineF,
                };
            }
        }
    }

    /// Spawns a platoon of ten in two ranks per side in front of `origin`.
    pub fn spawn_platoon(&mut self, origin: Vec2) {
        for k in 0..10 {
            let side = if k % 2 == 0 { -1.0 } else { 1.0 };
            self.enlist(k, origin + Vec2::new(side * (1.5 + 1.3 * (k / 4) as f32), 2.0 + 1.5 * (k % 4 / 2) as f32), 0.0);
        }
    }

    /// Adds a soldier of `role` at `pos`.
    pub fn post(&mut self, role: Role, pos: Vec2, yaw: f32) {
        let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
        self.spawn_counter = self.spawn_counter.wrapping_add(1);
        self.allies.push(Ally::new(role, pos, yaw, angle));
        self.velocities.push(Vec2::ZERO);
        self.refit();
    }

    /// Adds number `k` of a platoon, with the role that number has.
    pub fn enlist(&mut self, k: usize, pos: Vec2, yaw: f32) {
        use Role::*;
        const ROLES: [Role; 10] = [Gunner, Rifleman, Smg, Rifleman, Medic, Smg, Rifleman, Gunner, Smg, Rifleman];
        let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
        self.spawn_counter = self.spawn_counter.wrapping_add(1);
        self.allies.push(Ally::new(ROLES[k % ROLES.len()], pos, yaw, angle));
        self.velocities.push(Vec2::ZERO);
        self.refit();
    }

    /// Spawns a 4-soldier Colonial Marine squad in a crisp tactical arc in front of the Dropship ramp.
    pub fn spawn_marine_squad(&mut self, origin: Vec2, world: &World) {
        const ARC_OFFSETS: [Vec2; 4] = [
            Vec2::new(-2.4, 2.2),
            Vec2::new(-0.85, 3.1),
            Vec2::new(0.85, 3.1),
            Vec2::new(2.4, 2.2),
        ];

        const ROLES: [Role; 4] = [Role::Gunner, Role::Rifleman, Role::Smg, Role::Medic];
        for (role, offset) in ROLES.into_iter().zip(&ARC_OFFSETS) {
            let pos = world.resolve_circle(origin + *offset, ALLY_RADIUS);
            let facing = offset.normalize_or(Vec2::Y);
            let angle = 0.45 + self.spawn_counter as f32 * GOLDEN_ANGLE;
            self.spawn_counter = self.spawn_counter.wrapping_add(1);

            self.allies.push(Ally::new(role, pos, facing.x.atan2(facing.y), angle));
            self.velocities.push(Vec2::ZERO);
        }
        if self.recruits {
            self.enroll(true);
        }
    }

    #[inline]
    pub fn selected_count(&self) -> u32 {
        let mut c = 0u32;
        for ally in &self.allies {
            if ally.selected {
                c += 1;
            }
        }
        c
    }

    pub fn select_all(&mut self) {
        for ally in &mut self.allies {
            ally.selected = ally.is_up() && ally.seat.is_none();
        }
    }

    pub fn deselect_all(&mut self) {
        for ally in &mut self.allies {
            ally.selected = false;
        }
    }

    /// Selects the closest ally within `radius` meters of `world_xz`.
    /// Returns `true` if at least one ally was selected.
    pub fn select_near_world(&mut self, world_xz: Vec2, radius: f32, additive: bool) -> bool {
        let r2 = radius * radius;
        let mut best_idx: Option<usize> = None;
        let mut best_d2 = r2;

        for (i, ally) in self.allies.iter().enumerate() {
            let d2 = (ally.pos - world_xz).length_squared();
            if d2 <= best_d2 && ally.is_up() && ally.seat.is_none() {
                best_d2 = d2;
                best_idx = Some(i);
            }
        }

        if let Some(idx) = best_idx {
            if !additive {
                self.deselect_all();
            }
            self.allies[idx].selected = true;
            true
        } else {
            false
        }
    }

    /// Box-selects all allies whose torso projects inside the normalized `0..1` screen rectangle.
    /// Returns the number of allies newly inside the rectangle.
    pub fn select_in_screen_rect(
        &mut self,
        world: &World,
        min01: Vec2,
        max01: Vec2,
        camera: &TacticalCamera,
        additive: bool,
    ) -> u32 {
        let lo = Vec2::new(min01.x.min(max01.x), min01.y.min(max01.y));
        let hi = Vec2::new(min01.x.max(max01.x), min01.y.max(max01.y));

        if !additive {
            self.deselect_all();
        }

        let mut count = 0u32;
        for ally in self.allies.iter_mut().filter(|a| a.is_up() && a.seat.is_none()) {
            let torso = ally.feet() + Vec3::Y * 0.9;
            if world.veiled(ally.feet()) {
                continue;
            }
            if let Some(uv) = camera.world_to_screen01(torso) {
                if uv.x >= lo.x && uv.x <= hi.x && uv.y >= lo.y && uv.y <= hi.y {
                    ally.selected = true;
                    count += 1;
                }
            }
        }
        count
    }

    /// Sends each selected soldier to one of `posts`, floors and roofs included.
    pub fn command_posts(&mut self, posts: &[Vec3]) {
        for (a, &post) in self.allies.iter_mut().filter(|a| a.selected).zip(posts) {
            a.order_up(Vec3::new(post.x, post.y - terrain_height(post.x, post.z), post.z));
        }
    }

    /// Selects the soldier closest to a ray, within `radius` of it.
    pub fn select_near_ray(&mut self, world: &World, ray: &wiel_engine::math::Ray, radius: f32, additive: bool) -> bool {
        let away = |a: &Ally| {
            let to = a.feet() + Vec3::Y * 0.9 - ray.origin;
            (to - ray.dir * to.dot(ray.dir)).length()
        };
        let list = self.allies.iter().enumerate().filter(|(_, a)| a.is_up() && a.seat.is_none() && !world.veiled(a.feet())).map(|(i, a)| (i, away(a)));
        let Some((i, _)) = list.filter(|c| c.1 < radius).min_by(|a, b| a.1.total_cmp(&b.1)) else { return false };
        if !additive {
            self.deselect_all();
        }
        self.allies[i].selected = true;
        true
    }

    /// Issues an RTS move-and-hold order to all selected allies with neat formation offsets.
    pub fn command_move_selected(&mut self, target_xz: Vec2) {
        let n = self.selected_count() as usize;
        for (k, ally) in self.allies.iter_mut().filter(|a| a.selected).enumerate() {
            ally.order(squad::formation(target_xz, k, n, None), target_xz);
        }
    }

    /// The same, in rows that look along `face`.
    pub fn command_face_selected(&mut self, world: &World, target_xz: Vec2, face: Vec2) {
        let n = self.selected_count() as usize;
        for (k, ally) in self.allies.iter_mut().filter(|a| a.selected).enumerate() {
            ally.order(squad::formation_place(world, target_xz, k, n, Some(face)), target_xz);
            // Also where it already is: this is a place to go to, not an order to stay.
            (ally.brain.hold, ally.watch) = (false, Some(face));
        }
    }

    /// Queues a waypoint for all selected allies (up to 4 queued waypoints).
    pub fn command_queue_waypoint(&mut self, target_xz: Vec2) {
        let n = self.selected_count() as usize;
        for (k, ally) in self.allies.iter_mut().filter(|a| a.selected).enumerate() {
            let pt = squad::formation(target_xz, k, n, None);
            if ally.order_pos.is_none() {
                ally.order(pt, target_xz);
            } else if let Some(slot) = ally.waypoints.iter_mut().find(|w| w.is_none()) {
                *slot = Some(pt);
            }
        }
    }

    /// Issues an Attack-Move order: selected soldiers advance at a walk, aiming and engaging contacts.
    pub fn command_attack_move_selected(&mut self, target_xz: Vec2) {
        self.command_move_selected(target_xz);
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            ally.attack_move = true;
        }
    }

    /// Orders selected allies to focus fire on a specific hostile.
    pub fn command_focus_selected(&mut self, hostile_idx: usize, hostile_pos: Vec2) {
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            ally.brain.focus = Some(hostile_idx);
            ally.brain.focus_at = hostile_pos;
            ally.brain.target = Some(hostile_idx);
            ally.watch = Some((hostile_pos - ally.pos).normalize_or(Vec2::Y));
        }
    }

    /// Cycles firing posture (Auto / Aimed / Hip) for selected allies. Returns the new posture.
    pub fn cycle_fire_posture_selected(&mut self) -> Option<FirePosture> {
        let next = self.allies.iter().find(|a| a.selected)?.fire_posture.next();
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            ally.fire_posture = next;
        }
        Some(next)
    }

    /// Cycles rules of engagement (Free / Return / Hold Fire) for selected allies.
    pub fn cycle_roe_selected(&mut self) -> Option<Roe> {
        let next = self.allies.iter().find(|a| a.selected)?.roe.next();
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            ally.roe = next;
        }
        Some(next)
    }

    /// Selected allies stay where they are.
    /// The selected soldiers get up and run to their order.
    pub fn command_run_selected(&mut self) {
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            (ally.stance, ally.run, ally.walk, ally.brain.manual) = (Stance::Standing, true, false, false);
        }
    }

    pub fn command_stance_selected(&mut self, stance: Stance) {
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            ally.stance = stance;
            // Standing, it goes back to choosing by itself.
            ally.brain.manual = stance != Stance::Standing;
            // From now on it keeps that posture where it is or on its way.
            if ally.order_pos.is_none() && stance != Stance::Standing {
                let at = ally.pos;
                ally.order(at, at);
            }
        }
    }

    pub fn command_hold_selected(&mut self) {
        for ally in self.allies.iter_mut().filter(|a| a.selected) {
            // Whoever is behind something, on the way there or away from it for a grenade, holds that place.
            let (spot, goal, posted) = (ally.brain.spot, ally.brain.goal, ally.brain.posted);
            let at = ally.pos;
            ally.order(at, at);
            if let Some(s) = spot.filter(|_| matches!(goal, Goal::Cover | Goal::Evade) || goal.moves()) {
                (ally.brain.spot, ally.brain.goal, ally.brain.posted) = (Some(s), goal, posted);
                (ally.order_pos, ally.order_center) = (Some(s.at), s.at);
            }
        }
    }

    /// Lets the selected soldiers go up to closer cover on their own, or not. Returns what they do now.
    pub fn toggle_free_selected(&mut self) -> Option<bool> {
        let free = !self.allies.iter().find(|a| a.selected)?.brain.free;
        self.allies.iter_mut().filter(|a| a.selected).for_each(|a| a.brain.free = free);
        Some(free)
    }

    /// The player takes direct control: whoever is selected comes along, the rest hold their ground.
    pub fn split_group(&mut self) {
        for a in self.allies.iter_mut().filter(|a| a.is_up() && a.seat.is_none() && a.boarding.is_none()) {
            if a.selected {
                (a.order_pos, a.work) = (None, None);
                if self.squad.follow == Follow::Close {
                    a.brain.leave_cover();
                }
            } else if a.order_pos.is_none() {
                a.order(a.pos, a.pos);
            }
            a.selected = false;
        }
    }

    /// Middle of the selected soldiers and how many they are.
    pub fn selected_center(&self) -> (Vec2, f32) {
        self.allies.iter().filter(|a| a.selected).fold((Vec2::ZERO, 0.0), |(sum, n), a| (sum + a.pos, n + 1.0))
    }

    /// Clears hold orders for all selected allies so they resume escorting the player.
    pub fn command_follow_selected(&mut self) {
        for ally in &mut self.allies {
            if ally.selected {
                ally.stance = Stance::Standing;
                (ally.order_pos, ally.work) = (None, None);
                ally.attack_move = false;
                (ally.brain.manual, ally.brain.summoned) = (false, true);
                ally.brain.leave_cover();
            }
        }
    }

    /// Damages unit `i`. Returns true when it falls wounded.
    /// Already-downed soldiers stay wounded until finished off by further attacks (e.g., being eaten).
    pub fn hurt(&mut self, i: usize, damage: f32) -> bool {
        let a = &mut self.allies[i];
        match &mut a.vital {
            Vital::Up => {
                let damage = a.kit.inventory.loadout.absorb_damage(damage);
                a.hp = (a.hp - damage).max(0.0);
                a.hit_flash = 1.0;
                a.unhurt = 0.0;
                let twist = if (a.pos.x * 13.7 + a.hp * 3.1).sin() >= 0.0 { 0.32 } else { -0.32 };
                a.hit_flinch = Vec2::new(-0.28, twist);
                if a.hp > 0.0 {
                    return false;
                }
                a.vital = Vital::Down(BLEED_OUT);
                a.crawl = Crawl::default();
                a.selected = false;
                a.burst = 0;
                self.squad.mourn(&self.allies, i);
                true
            }
            Vital::Down(t) => {
                if a.kit.role.is_none() { return false; }
                *t -= damage * 0.65;
                a.hit_flash = 1.0;
                if *t <= 0.0 {
                    a.vital = Vital::Arrest(rescue::ARREST);
                }
                false
            }
            _ => false,
        }
    }

    /// A wound in the legs of unit `i`: it does not kill nor knock out, but it may leave it crawling.
    pub fn hurt_legs(&mut self, i: usize, damage: f32) {
        let a = &mut self.allies[i];
        if a.is_up() {
            a.hp = a.harm.hit_legs(a.hp, a.max_hp, damage);
            (a.hit_flash, a.unhurt) = (1.0, 0.0);
            a.hit_flinch = Vec2::new(-0.18, if a.pos.x.sin() >= 0.0 { 0.22 } else { -0.22 });
        }
    }

    /// Who medic `m` should treat: the wounded on the ground first, then the most hurt.
    /// `None` inside the option means the player.
    fn patient(&self, m: usize, leader: Leader) -> Option<Option<usize>> {
        let medic = &self.allies[m];
        // An ordered medic holds the position and only treats who is close.
        let range = if medic.order_pos.is_some() { MEDIC_RANGE * 0.3 } else { MEDIC_RANGE };
        let mut best: Option<(f32, Option<usize>)> = None;
        let mut consider = |score: f32, who| {
            if best.map_or(true, |b| score < b.0) {
                best = Some((score, who));
            }
        };
        for (i, a) in self.allies.iter().enumerate() {
            let d = medic.apart(a.pos, a.feet().y);
            let health = a.hp / a.max_hp;
            // Another medic closer to the patient takes care of it.
            let taken = self.allies.iter().enumerate().any(|(k, o)| k != m && k != i && o.role == Role::Medic && o.is_up() && o.healing > 0.0 && o.pos.distance(a.pos) < d.min(MEDIC_REACH + 0.3));
            if i == m || d > range || taken {
                continue;
            }
            if a.carried.is_some() || a.seat.is_some() {
                continue;
            }
            match a.vital {
                Vital::Arrest(_) => consider(d * 0.02 - 0.5, Some(i)),
                Vital::Down(_) => consider(d * 0.02, Some(i)),
                Vital::Up if health < 0.8 || a.load > 0.0 || a.harm.needs_care() => consider(1.0 + health.min(1.0 - a.load) + d * 0.02, Some(i)),
                _ => {}
            }
        }
        let d = medic.apart(leader.pos, leader.y);
        if self.leader_down && d < LEADER_RANGE {
            consider(-1.0, None);
        }
        if leader.health > 0.0 && (leader.health < 0.75 || leader.load > 0.0) && d < range {
            consider(0.8 + leader.health.min(1.0 - leader.load) + d * 0.02, None);
        }
        best.map(|b| b.1)
    }

    /// Updates squad formation movement, separation, zombie target acquisition, LOS checks and
    /// medical care, and fills `out_shots` with newly fired shots. Returns the healing given to
    /// the player.
    pub fn update(
        &mut self,
        dt: f32,
        leader: Leader,
        world: &World,
        zombies: &ZombieManager,
        nav: &mut Nav,
        out_shots: &mut Vec<AllyShot>,
    ) -> f32 {
        out_shots.clear();
        self.throws.clear();
        self.strikes.clear();
        let player_pos = leader.pos;
        let mut healed = 0.0;
        let mut i = 0;
        while i < self.allies.len() {
            if matches!(self.allies[i].vital, Vital::Dead(t) if t <= 0.0) {
                self.forget(i);
            } else {
                i += 1;
            }
        }

        let len = self.allies.len();
        if len == 0 {
            self.velocities.clear();
            self.sep_buf.clear();
            return 0.0;
        }

        // Keep parallel scratch buffers aligned with `self.allies` (no alloc in steady state).
        if self.velocities.len() != len {
            self.velocities.resize(len, Vec2::ZERO);
        }
        if self.moves.len() < len {
            self.moves.resize_with(len, Default::default);
        }
        self.sep_buf.clear();
        self.sep_buf.resize(len, Vec2::ZERO);

        self.rescues(dt, leader, world, zombies, nav);
        let beach = self.of_1944.then_some(ALLY_BEACH_RANGE);
        self.squad.plan(dt, &mut self.allies, leader, world, zombies, nav, beach);
        // Only so many change magazines at once, if they can wait.
        let changing = self.allies.iter().filter(|a| a.is_up() && a.reload > 0.0).count();
        let fighting = self.squad.calm < 2.0;
        let quiet = self.squad.holds_fire();

        // Compute soft ally-ally and ally-player separation forces.
        let min_ally_dist = 1.45_f32;
        let min_ally_dist_sq = min_ally_dist * min_ally_dist;
        for i in 0..len {
            let pi = self.allies[i].pos;
            let mut sep = Vec2::ZERO;

            for j in 0..len {
                if i == j || !self.allies[j].is_up() || self.allies[j].seat.is_some() || self.allies[j].climbing.is_some() || (self.allies[i].lift - self.allies[j].lift).abs() > SAME_FLOOR {
                    continue;
                }
                let diff = pi - self.allies[j].pos;
                let d2 = diff.length_squared();
                if d2 < min_ally_dist_sq {
                    if d2 > 1e-5 {
                        let d = d2.sqrt();
                        let strength = (min_ally_dist - d) / min_ally_dist;
                        sep += (diff / d) * (strength * 4.2);
                    } else {
                        let a = i as f32 * GOLDEN_ANGLE;
                        sep += Vec2::new(a.cos(), a.sin()) * 2.0;
                    }
                }
            }

            // Gently avoid crowding right on top of the player.
            let from_player = pi - player_pos;
            let pd2 = from_player.length_squared();
            let min_player_dist = 1.75_f32;
            let beside = !world.has_floors() || (self.allies[i].feet().y - leader.y).abs() < SAME_FLOOR;
            if beside && pd2 < min_player_dist * min_player_dist && pd2 > 1e-5 {
                let d = pd2.sqrt();
                let strength = (min_player_dist - d) / min_player_dist;
                sep += (from_player / d) * (strength * 3.8);
            }

            self.sep_buf[i] = sep;
        }

        let accel = 1.0 - (-7.0 * dt).exp();
        let yaw_blend = (12.0 * dt).min(1.0);
        let mut rng = crate::game::dice::dice();

        for i in 0..len {
            let sep = self.sep_buf[i];
            let patient = if self.allies[i].role == Role::Medic && self.allies[i].is_up() && self.allies[i].seat.is_none() && self.allies[i].errand.is_none() { self.patient(i, leader) } else { None };
            // Without a medic, whoever is closest does what they can.
            let patient = patient.or((self.leader_down && self.helper == Some(i) && self.allies[i].ready()).then_some(None));
            let patient_pos = patient.map(|p| p.map_or(player_pos, |k| self.allies[k].pos));
            let patient_y = patient.map_or(0.0, |p| p.map_or(leader.y, |k| self.allies[k].feet().y));
            let treating = patient_pos.is_some_and(|p| self.allies[i].apart(p, patient_y) < MEDIC_REACH);
            let mut kneels = false;
            if treating {
                match patient {
                    Some(Some(k)) => {
                        // Out of the list for a moment: the medic and the patient are in the same one.
                        let (mut pack, mut recharge) = (std::mem::take(&mut self.allies[i].kit.inventory.pack), self.allies[i].recharge);
                        let p = &mut self.allies[k];
                        kneels = !p.is_up();
                        if let Some(cue) = p.tend(dt, &mut pack, true, &mut recharge) {
                            self.cues.push((p.feet(), cue));
                            self.squad.say(Role::Medic, if cue == Cue::Shock { Say::Shock } else { Say::Raised });
                        }
                        (self.allies[i].kit.inventory.pack, self.allies[i].recharge) = (pack, recharge);
                    }
                    Some(None) => {
                        kneels = self.leader_down;
                        healed += if self.allies[i].role == Role::Medic { MEDIC_HEAL_PER_SEC } else { MATE_HEAL_PER_SEC } * dt;
                    }
                    None => {}
                }
                self.allies[i].healing = 0.25;
            }
            let errand = self.allies[i].errand.map(|e| (e.to.map_or(self.allies[e.patient].pos, |t| t.at), e.to.map_or(self.allies[e.patient].feet().y, |t| t.bed.map_or(self.allies[i].feet().y, |b| b.y)), e.speed()));
            let held = !self.allies[i].is_up() && self.is_reached(i);
            let ally = &mut self.allies[i];
            if ally.role == Role::Medic && ally.is_up() && patient.is_none() {
                // With nobody else to look after
                ally.load = infection::cared(ally.load, dt);
            }
            ally.healing = (ally.healing - dt).max(0.0);
            ally.unhurt += dt;
            let pinned = ally.pinned_by.is_some() || ally.grip.down();
            ally.pinned = if pinned { (ally.pinned + dt * 6.0).min(1.0) } else { (ally.pinned - dt * 4.5).max(0.0) };
            let lying = !ally.is_up();
            ally.fall = if lying { (ally.fall + dt * 2.6).min(1.0) } else { (ally.fall - dt * 1.8).max(0.0) };
            ally.bleed(dt);
            ally.recharge = (ally.recharge - dt).max(0.0);
            ally.rush = (ally.rush - dt).max(0.0);
            ally.moved = (ally.moved - dt).max(0.0);

            ally.stun = ally.stun.map(|(to, t)| (to, t + dt / TOSS_TIME)).filter(|s| s.1 < 1.0);
            if let Some((to, t)) = ally.toss {
                let now = t + dt / TOSS_TIME;
                if t < 0.4 && now >= 0.4 && ally.may_fire() && !quiet {
                    let ahead = ally.forward_xz() * 0.35;
                    self.throws.push((ally.feet() + Vec3::new(ahead.x, 1.55 - 0.40 * ally.crouch, ahead.y), to));
                    ally.kit.inventory.use_grenade(ItemKind::Grenade);
                }
                ally.toss = (now < 1.0 && ally.is_up()).then_some((to, now));
                ally.fire_cooldown = ally.fire_cooldown.max(0.25);
            }

            // Decay timers & apply slow passive regeneration.
            ally.fire_cooldown = (ally.fire_cooldown - dt).max(0.0);
            ally.muzzle_timer = (ally.muzzle_timer - dt).max(0.0);
            ally.melee_cooldown = (ally.melee_cooldown - dt).max(0.0);
            ally.strike = (ally.strike + dt / STRIKE_TIME).min(1.0);
            ally.hit_flash = (ally.hit_flash - dt * 4.5).max(0.0);
            ally.hit_flinch *= (-9.5 * dt).exp();
            ally.swap = (ally.swap - dt).max(0.0);
            ally.scavenge_anim = (ally.scavenge_anim - dt).max(0.0);
            ally.handoff = (ally.handoff - dt).max(0.0);
            // Smart tactical weapon selection (emergency sidearm draw, sniper CQB switch, dry fallback).
            let foe_dist = ally.brain.target.filter(|&t| zombies.is_alive(t)).map_or(f32::INFINITY, |t| zombies.position(t).distance(ally.pos));
            if let Some(next_w) = crate::game::squad::arsenal::choose_weapon(ally, foe_dist) {
                crate::game::squad::arsenal::swap_to(ally, next_w);
            }
            if lying || ally.seat.is_some() || ally.boarding.is_some() || errand.is_some() || patient_pos.is_some() || ally.strays(player_pos, LEFT_BEHIND) && !quiet {
                if !ally.stance.is_swimming() || lying || ally.seat.is_some() {
                    ally.stance = if kneels { Stance::Crouched } else { Stance::Standing };
                }
            }
            if ally.harm.crippled() && !lying && ally.seat.is_none() && !ally.stance.is_swimming() {
                ally.stance = Stance::Prone;
            }
            let ease = 1.0 - (-9.0 * dt).exp();
            ally.crouch += ((ally.stance == Stance::Crouched || ally.scavenge_anim > 0.0) as u32 as f32 - ally.crouch) * ease;
            ally.prone += ((ally.stance == Stance::Prone) as u32 as f32 - ally.prone) * ease;
            if lying || pinned || ally.thrown.off() {
                ally.reload = 0.0;
            } else if ally.reload > 0.0 {
                ally.reload -= dt;
                if ally.reload <= 0.0 {
                    ally.reload = 0.0;
                    ally.stow();
                    if ally.kit.inventory.can_reload() {
                        ally.kit.inventory.reload();
                        ally.ammo = ally.kit.inventory.active_ammo();
                    }
                }
            } else if ally.swap <= 0.0 && (ally.ammo == 0 || ally.quiet > QUIET && ally.ammo * 2 < ally.weapon.stats().mag && !(fighting && changing * 2 >= len.max(2))) {
                ally.stow();
                if ally.kit.inventory.can_reload() {
                    (ally.reload, ally.burst) = (ally.weapon.stats().reload_time, 0);
                    self.reloads.push(ally.pos);
                }
            }
            let mut top_speed = match ally.stance {
                Stance::Standing if ally.burdened => gait::RUN * BURDENED,
                Stance::Standing if ally.breath.can_sprint() => gait::SPRINT,
                Stance::Standing => gait::RUN * ally.breath.legs(),
                Stance::Crouched => gait::CROUCH,
                Stance::Prone => gait::CRAWL,
                Stance::SwimSurface if ally.breath.can_sprint() => SWIM_SPRINT_SPEED,
                Stance::SwimSurface => SWIM_SURFACE_SPEED,
                Stance::SwimDive => SWIM_DIVE_SPEED,
            } * infection::pace(ally.load) * ally.harm.status.pace() * if ally.rush > 0.0 { RUSH_SPEED } else { 1.0 };
            top_speed = errand.map_or(top_speed, |e| top_speed.min(e.2));
            // Decide whether this soldier wants to aim down sights (stationary or walking only) or hip-fire.
            let target_dist = ally.brain.target.map(|t| zombies.position(t).distance(ally.pos));
            // Whoever follows the player does not stay behind to aim when the player runs or pulls ahead.
            let dist_to_player = ally.pos.distance(player_pos);
            let behind = if ally.tied() { dist_to_player > CATCH_UP || !self.squad.leader_strolls() && dist_to_player > 4.5 } else { ally.strays(player_pos, 4.5) };
            let busy_moving = behind || ally.run || ally.brain.flees || (ally.brain.goal.moves() && !ally.brain.supporting) || errand.is_some() || patient_pos.is_some();
            let can_engage = !quiet && ally.may_fire() && !ally.stance.is_swimming();
            let wants_aim = can_engage
                && !busy_moving
                && ally.reload <= 0.0
                && ally.toss.is_none()
                && ally.stun.is_none()
                && ally.strike >= 1.0
                && ally.leap.is_none()
                && ally.weapon.fires_bullets()
                && target_dist.is_some_and(|d| match ally.fire_posture {
                    FirePosture::Hip => false,
                    FirePosture::Aimed => true,
                    FirePosture::Auto => {
                        d > ally.weapon.hip_range()
                            || ally.stance != Stance::Standing
                            || ally.brain.goal == Goal::Cover
                            || ally.walk || ally.attack_move
                    }
                });
            // Aiming is only possible while stationary or walking; slow down to walk when choosing to aim.
            if wants_aim && ally.stance == Stance::Standing {
                top_speed = top_speed.min(gait::WALK);
            }
            if let Some((to, left)) = &mut ally.climbing {
                *left -= dt;
                (self.velocities[i], ally.vel) = (Vec2::ZERO, Vec2::ZERO);
                if *left <= 0.0 {
                    let to = *to;
                    ally.appear(to);
                }
                continue;
            }
            if let Some(out) = world.city.as_ref().and_then(|c| c.put_out(ally.feet())) {
                ally.climbing = Some((out, 1.0));
                continue;
            }
            // What an order without hurry asks for
            let steady = if ally.walk || ally.attack_move { gait::WALK } else { gait::RUN };
            if (lying || ally.seat.is_some()) && ally.leap.take().is_some() && ally.lift < CLEARED {
                ally.lift = 0.0;
            }
            if !lying {
                ally.crawl.turned = (ally.crawl.turned - dt * 1.8).max(0.0);
            }
            if lying || pinned || ally.thrown.off() || ally.seat.is_some() {
                ally.breath.go(dt, 0.0, gait::FULL);
                ally.find_feet(world);
                let vel = if lying && !ally.thrown.off() { ally.lie_wounded(dt, held, world, &mut self.stains) } else { Vec2::ZERO };
                (self.velocities[i], ally.vel) = (vel, vel);
                continue;
            }
            if ally.unhurt > REST_AFTER {
                // A tight bandage and patience
                ally.harm.mend(dt / 70.0);
            }
            if ally.unhurt > REST_AFTER && ally.hp < ally.max_hp * REST_HEAL {
                ally.hp += REST_HEAL_PER_SEC * dt;
            }

            // Through the buildings of BIG CITY, toward the patient, the order or the player
            let apart = world.city.as_ref().filter(|_| !treating).and_then(|c| {
                let (goal, rank) = match (errand.map(|e| e.0).or(patient_pos), ally.order_pos) {
                    (Some(p), _) => (up(p, errand.map_or(patient_y, |e| e.1)), None),
                    (None, Some(p)) => (up(p, ally.order_y), None),
                    (None, None) if ally.brain.post.is_some() => (ally.brain.post.unwrap_or_default(), None),
                    (None, None) => {
                        let around = Vec2::from_angle(ally.formation_angle) * 3.0;
                        (up(player_pos + around * (leader.y > ALLY_ROOF && c.on_deck(up(player_pos, leader.y))) as u32 as f32, leader.y), Some(i))
                    }
                };
                c.way(ally.feet(), goal, rank)
            });
            // Burning panic: a soldier caught on fire sprints erratically until the flames go out!
            let burning_panic = ally.harm.status.burning() && !ally.harm.crippled();
            // Medics go to their patient; the rest hold an RTS order or follow the player in a ring.
            let mut wanted = None;
            let seek_vel = if burning_panic {
                let phase = ally.harm.status.fire * 3.3 + i as f32 * 2.1;
                ally.yaw += phase.sin() * 2.5 * dt;
                let dir = Vec2::new(ally.yaw.sin(), ally.yaw.cos());
                if ally.vel.length() < 0.6 {
                    ally.yaw += 2.1;
                }
                dir * (gait::SPRINT * 1.05)
            } else if let Some(way) = apart {
                match way {
                    Way::Stay => Vec2::ZERO,
                    Way::Toward(dir) => dir * if ally.run || ally.order_pos.is_none() { gait::SPRINT * 0.85 } else { steady },
                    Way::Street(p) => nav.steer(ally.pos, p) * gait::SPRINT,
                    Way::Climb(to, time) => {
                        ally.climbing = Some((to, time));
                        self.velocities[i] = Vec2::ZERO;
                        continue;
                    }
                }
            } else if let Some((goal, y, speed)) = errand {
                nav.steer_to(ally.feet(), up(goal, y)) * (goal.distance(ally.pos) * 4.0).clamp(1.2, speed)
            } else if let Some(goal) = patient_pos {
                if treating { Vec2::ZERO } else { nav.steer_to(ally.feet(), up(goal, patient_y)) * gait::SPRINT }
            } else if ally.brain.supporting && ally.brain.goal != Goal::Cover {
                Vec2::ZERO
            } else if let Some(at) = ally.brain.go {
                // To cover, out of it to shoot, or between the player and whoever chases them.
                let d = at.distance(ally.pos);
                let most = if ally.brain.goal == Goal::Cover { gait::WALK } else if ally.brain.goal == Goal::Evade && !ally.brain.flees { BACKPEDAL } else { gait::SPRINT };
                wanted = Some(at);
                // From a floor of a house, the place that the player chose is down in the street.
                let y = if ally.brain.posted && ally.order_pos.is_some() { ally.order_y } else { ally.lift };
                if d > 0.12 { nav.steer_to(ally.feet(), over(at, y)) * (d * 5.0).min(most) } else { Vec2::ZERO }
            } else if let Some(at) = ally.scavenge_go {
                let d = at.distance(ally.pos);
                wanted = Some(at);
                if d > 1.2 { nav.steer_to(ally.feet(), over(at, ally.lift)) * (d * 4.0).min(gait::RUN) } else { Vec2::ZERO }
            } else if let Some(goal) = ally.order_pos {
                let to_goal = goal - ally.pos;
                // From another floor the way is longer than it looks.
                let goal_dist = to_goal.length().max(if world.town.is_some() { (ally.lift - ally.order_y).abs() * 2.0 } else { 0.0 });
                if goal_dist > 0.35 {
                    let max_speed = if ally.run { gait::SPRINT } else { steady };
                    let desired_speed = (goal_dist * 3.0).min(max_speed);
                    let (feet, y) = (ally.feet(), ally.order_y);
                    wanted = Some(goal);
                    let open_water = (ally.stance.is_swimming() || nav.is_blocked(goal))
                        && world.water_sample(goal).is_some_and(|w| w.swimmable);
                    if open_water {
                        to_goal.normalize_or_zero() * desired_speed
                    } else {
                        let way = if nav.clear_to(feet, over(goal, y)) { goal } else { ally.order_center };
                        nav.steer_to(feet, over(way, y)) * desired_speed
                    }
                } else {
                    Vec2::ZERO
                }
            } else if let Some(post) = ally.brain.post {
                let d = Vec2::new(post.x, post.z).distance(ally.pos).max((ally.feet().y - post.y).abs());
                if d > 0.35 {
                    wanted = Some(Vec2::new(post.x, post.z));
                    nav.steer_to(ally.feet(), post) * (d * 3.0).min(if d > 4.0 { gait::SPRINT } else { gait::RUN })
                } else {
                    Vec2::ZERO
                }
            } else {
                let slot_radius = 3.4 + (i as f32).sqrt() * 0.85;
                let slot_offset =
                    Vec2::new(ally.formation_angle.cos(), ally.formation_angle.sin()) * slot_radius;
                let slot_pos = player_pos + slot_offset;

                let to_slot = slot_pos - ally.pos;
                let slot_dist = to_slot.length();
                let player_dist = ally.apart(player_pos, leader.y);

                let feet = ally.feet();
                let leader_water = world.water_sample(player_pos).is_some_and(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH);
                let slot_water = world.water_sample(slot_pos).is_some_and(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH);
                let open = nav.clear_to(feet, up(slot_pos, leader.y)) || (leader_water && slot_water);
                // A place inside a wall: stay close to the player instead of on top of them.
                if slot_dist > 0.35 && (open || player_dist > 2.4) {
                    let max_speed = if player_dist > CATCH_UP {
                        gait::SPRINT
                    } else if slot_dist < 3.5 && self.squad.leader_strolls() {
                        ALLY_STROLL
                    } else {
                        gait::RUN
                    };
                    let desired_speed = (slot_dist * 2.6).min(max_speed);
                    let way = if open { slot_pos } else { player_pos };
                    wanted = Some(way);
                    // Direct 3D open-ocean steering when swimming or following a player in open water.
                    let open_water = ally.stance.is_swimming() || (leader_water && nav.is_blocked(way));
                    if open_water {
                        (way - ally.pos).normalize_or_zero() * desired_speed
                    } else {
                        nav.steer_to(feet, up(way, leader.y)) * desired_speed
                    }
                } else {
                    Vec2::ZERO
                }
            };

            let seek_vel = skirt(ally.pos, seek_vel, ally.order_pos, &self.dangers);
            // Over what is in the way, when it is shorter than around it
            ally.leap_look -= dt;
            if ally.leap.is_none() && ally.leap_look <= 0.0 && ally.stance == Stance::Standing && ally.lift == 0.0 && !ally.burdened {
                ally.leap_look = 0.35 + 0.02 * (i % 8) as f32;
                let level = ally.order_pos.map(|_| ally.order_y).or(ally.brain.post.map(|p| p.y - terrain_height(p.x, p.z))).unwrap_or(leader.y - terrain_height(player_pos.x, player_pos.y)).abs() < 1.0;
                ally.leap = wanted.filter(|_| level).and_then(|goal| leap::plan(world, nav, ally.pos, goal, leap::CLIMB));
            }
            let mut seek_vel = seek_vel;
            if let Some(mut l) = ally.leap {
                if let Some(at) = l.run_up() {
                    ally.leap = l.approach(dt, ally.pos, &mut ally.breath).then_some(l);
                    let to = at - ally.pos;
                    seek_vel = to.normalize_or_zero() * (to.length() * 8.0).clamp(1.0, gait::RUN);
                } else {
                    let (feet, done) = l.fly(dt);
                    let next = Vec2::new(feet.x, feet.z);
                    ally.vel = (next - ally.pos) / dt.max(1e-3);
                    ally.pos = next;
                    ally.lift = if done { 0.0 } else { feet.y - terrain_height(next.x, next.y) };
                    ally.yaw = lerp_angle(ally.yaw, l.yaw(), yaw_blend);
                    ally.leap = (!done).then_some(l);
                    self.velocities[i] = if done { ally.vel.clamp_length_max(gait::RUN) } else { ally.vel };
                    continue;
                }
            }

            // Lateral combat dodge: trigger on grenade danger, sudden close-range melee flee, or heavy open-ground fire.
            if ally.stance == Stance::Standing && ally.leap.is_none() && ally.lift == 0.0 && !ally.burdened {
                let sign = if (i + (ally.walk_phase as usize)) % 2 == 0 { 1.0 } else { -1.0 };
                if let Some(g) = self.squad.grenade.filter(|g| g.distance_squared(ally.pos) < 5.5 * 5.5) {
                    ally.dodge.trigger(ally.pos, g - ally.pos, sign, -0.35, 5.5, 0.38, 3.2, Some(&mut ally.breath), nav);
                } else if ally.brain.goal == Goal::Evade && ally.brain.flees {
                    if let Some(t) = ally.brain.target.filter(|&t| zombies.is_alive(t)) {
                        let to_foe = zombies.position(t) - ally.pos;
                        ally.dodge.trigger(ally.pos, to_foe, sign, -0.30, 5.2, 0.36, 3.8, Some(&mut ally.breath), nav);
                    }
                } else if !ally.brain.hold && ally.brain.spot.is_none() && ally.brain.pressure > 0.45 && ally.hit_flash > 0.5 {
                    if let Some(threat) = self.squad.threat {
                        ally.dodge.trigger(ally.pos, threat - ally.pos, sign, -0.10, 4.8, 0.34, 4.5, Some(&mut ally.breath), nav);
                    }
                }
            }
            let dodge_vel = ally.dodge.step(dt);

            // Behind cover nobody gets pushed out of it, and whoever has a job squeezes past the others.
            let sep = if ally.brain.hold || ally.brain.supporting { Vec2::ZERO } else if ally.brain.goal == Goal::Cover || (ally.work.is_some() || ally.brain.post.is_some()) && ally.vel.length() < 1.2 { sep * 0.15 } else { sep };
            let (grip, pace) = super::harm::footing(world.map_id, ally.pos, ally.lift, seek_vel);
            let desired_vel = dodge_vel.unwrap_or(seek_vel * pace + sep);
            let blend = if dodge_vel.is_some() { 1.0 - (-22.0 * dt).exp() } else { accel * grip };
            let vel = self.velocities[i].lerp(desired_vel, blend);
            let max_vel = dodge_vel.map_or(top_speed * pace, |v| top_speed.max(v.length()));
            let vel_sq = vel.length_squared();
            let clamped_vel = if vel_sq > max_vel * max_vel {
                vel * (max_vel / vel_sq.sqrt())
            } else {
                vel
            };

            let feet = ally.feet().y;
            let next = ally.pos + clamped_vel * dt;
            let flat = world.town.is_none() && (world.city.is_none() || (feet - leader.y).abs() < SAME_FLOOR);
            let next = if flat || (feet - leader.y).abs() < SAME_FLOOR {
                // In a corridor the player may stand right in the way: around, always by the same side.
                let round = make_room(next, player_pos);
                let ahead = clamped_vel.dot(player_pos - ally.pos) > 0.0;
                if ahead && round != next && ally.order_pos.is_some() {
                    let side = (ally.pos - player_pos).normalize_or(Vec2::X).perp() * 1f32.copysign(ally.formation_angle.sin());
                    make_room(ally.pos + side * clamped_vel.length().max(1.0) * dt, player_pos)
                } else {
                    round
                }
            } else {
                next
            };
            if let Some(y) = super::soil::climb_out(ally.pos, next, feet, dt) {
                ally.lift = y - terrain_height(ally.pos.x, ally.pos.y);
                (self.velocities[i], ally.vel) = (clamped_vel, clamped_vel);
                continue;
            }
            let target_in_water = ally.order_pos.map_or(
                world.water_sample(player_pos).is_some_and(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH),
                |o| world.water_sample(o).is_some_and(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH),
            );
            let cur_water = world.water_sample(ally.pos).filter(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH);
            let next_water = world.water_sample(next).filter(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH);
            let allow_swim = world.map_id != crate::game::ids::MapId::Devonian
                && world.town.is_none()
                && !world.indoors(ally.feet())
                && (ally.stance.is_swimming() || cur_water.is_some() || (target_in_water && next_water.is_some()));
            if allow_swim {
                ally.pos = if cur_water.is_some() || next_water.is_some() {
                    world.clear_of_walls(next, ALLY_RADIUS)
                } else {
                    world.resolve_circle_swimmable(next, ALLY_RADIUS, f32::NEG_INFINITY)
                };
                if let Some(water) = world.water_sample(ally.pos).filter(|w| w.swimmable && w.depth >= SWIM_MIN_DEPTH) {
                    let base = terrain_height(ally.pos.x, ally.pos.y);
                    let surface_feet = (water.surface_y - 1.25).max(water.bed_y);
                    let max_feet = (water.surface_y - 0.75).max(water.bed_y);
                    let floor = (water.bed_y + 0.25).min(max_feet);
                    if !ally.stance.is_swimming() && feet > water.surface_y + 0.35 {
                        // Plunging off an elevated deck (e.g. aircraft carrier) into water under gravity.
                        let drop_y = (feet - 12.0 * dt).max(surface_feet);
                        ally.swim_y = drop_y;
                        ally.lift = drop_y - base;
                        if drop_y <= water.surface_y + 0.10 {
                            ally.stance = Stance::SwimSurface;
                        }
                    } else {
                        let prev_y = if ally.stance.is_swimming() { ally.swim_y } else { feet.clamp(floor, max_feet) };
                        let oxygen_ratio = ally.harm.status.breath();
                        let submerged_before = prev_y < surface_feet - 0.20;
                        // Critical AI rule: below 30% oxygen underwater, immediately override depth to ascend
                        // straight to the surface until breath refills to >= 85%.
                        if ally.urgent_surface {
                            if oxygen_ratio >= OXYGEN_SAFE_RESUME {
                                ally.urgent_surface = false;
                            }
                        } else if submerged_before && oxygen_ratio < OXYGEN_URGENT_SURFACE {
                            ally.urgent_surface = true;
                        }
                        let target_y = if ally.urgent_surface {
                            surface_feet
                        } else if ally.order_pos.is_none()
                            && errand.is_none()
                            && patient_pos.is_none()
                            && leader.y < surface_feet - 0.20
                        {
                            leader.y.clamp(floor, max_feet)
                        } else {
                            surface_feet
                        };
                        let dy = (target_y - prev_y).clamp(-SWIM_VERT_SPEED * dt, SWIM_VERT_SPEED * dt);
                        let new_y = (prev_y + dy).clamp(floor, max_feet);
                        ally.swim_y = new_y;
                        ally.lift = new_y - base;
                        let submerged = new_y < surface_feet - 0.20
                            || (!ally.urgent_surface && target_y < surface_feet - 0.20 && new_y < surface_feet - 0.05);
                        ally.stance = if submerged { Stance::SwimDive } else { Stance::SwimSurface };
                        let vy = (new_y - prev_y) / dt.max(0.001);
                        let target_pitch = if submerged {
                            vy.atan2(clamped_vel.length().max(0.25)).clamp(-1.134, 1.134)
                        } else {
                            0.0
                        };
                        ally.swim_pitch += (target_pitch - ally.swim_pitch) * (1.0 - (-8.0 * dt).exp());
                        let sub_depth = if submerged {
                            (water.surface_y - new_y).max(crate::game::harm::SWIM_DEPTH)
                        } else {
                            0.0
                        };
                        ally.harm.status.submerge(dt, sub_depth);
                    }
                } else {
                    if ally.stance.is_swimming() {
                        ally.stance = Stance::Standing;
                        ally.swim_pitch = 0.0;
                        ally.urgent_surface = false;
                        ally.lift = 0.0;
                    }
                    ally.harm.status.submerge(dt, 0.0);
                }
            } else {
                ally.pos = world.settle(next, ALLY_RADIUS, feet);
                if world.town.is_some() || world.city.is_some() {
                    ally.lift = world.tread(ally.pos, feet, dt) - terrain_height(ally.pos.x, ally.pos.y);
                }
                if ally.stance.is_swimming() {
                    ally.stance = Stance::Standing;
                    ally.swim_pitch = 0.0;
                    ally.urgent_surface = false;
                }
                ally.harm.status.submerge(dt, 0.0);
            }
            self.velocities[i] = clamped_vel;
            ally.vel = clamped_vel;

            let speed = clamped_vel.length();
            ally.breath.go(dt, speed, gait::FULL);
            if ally.stance.is_swimming() {
                ally.walk_phase += dt * (1.8 + speed * 1.35);
            } else if speed > 0.30 {
                ally.walk_phase += dt * speed * gait::cadence(speed);
            }
            // Advance queued waypoints when the current order is reached.
            if let Some(goal) = ally.order_pos {
                if goal.distance(ally.pos) < 0.7 && ally.waypoints[0].is_some() {
                    let next_wp = ally.waypoints[0].unwrap();
                    ally.waypoints.rotate_left(1);
                    ally.waypoints[3] = None;
                    ally.order_pos = Some(next_wp);
                    ally.order_center = next_wp;
                    ally.brain.hold = false;
                    // The cover of this stop does not hold it back, nor the side it looked to.
                    ally.brain.leave_cover();
                    (ally.brain.place, ally.watch) = (None, None);
                }
            }
            // Update hip-fire vs aimed sights: aiming requires stationary or walking speed.
            let steady_pace = speed <= gait::WALK * 1.25;
            let aiming_now = wants_aim && steady_pace;
            ally.sights = ally.weapon.update_sights(ally.sights, aiming_now, dt);

            // The squad gave each one a target. A medic at work only defends against what is on top
            // of them, and whoever goes unseen only against what is about to bump into them.
            let range = if treating { 7.0 } else if quiet { 2.6 } else { f32::INFINITY };
            let out = ally.brain.spot.filter(|s| ally.brain.up && ally.brain.goal == Goal::Cover && !s.is_low() && s.peek.distance_squared(ally.pos) < 0.5 * 0.5);
            let tilt = out.map_or(ally.brain.lean, |s| s.side(ally.yaw));
            ally.tilt += (tilt - ally.tilt) * (1.0 - (-9.0 * dt).exp());
            // Running away it still shoves whoever is on top of it.
            let shoves = |t: usize| ally.melee_cooldown <= 0.0 && zombies.level_with(t, ally.lift) && zombies.gap(t, ally.pos) < MELEE_ALARM;
            let target = ally.brain.target.filter(|&t| errand.is_none() && (!ally.brain.flees || shoves(t))).filter(|&t| zombies.position(t).distance(ally.pos) < range);
            ally.quiet = if target.is_some() { 0.0 } else { ally.quiet + dt };
            if let Some((to, _)) = ally.toss.or(ally.stun) {
                let d = Vec2::new(to.x, to.z) - ally.pos;
                ally.yaw = lerp_angle(ally.yaw, d.x.atan2(d.y), yaw_blend);
            } else if let Some(target) = target {
                let target_pos = zombies.position(target);
                let to_target = target_pos - ally.pos;
                let dist_sq = to_target.length_squared();
                if dist_sq > 1e-4 {
                    let target_yaw = to_target.x.atan2(to_target.y);
                    ally.yaw = gait::track(ally.yaw, target_yaw, ally.sights, dt);

                    // Too close: push it away, then shoot again.
                    if ally.melee_cooldown <= 0.0 && zombies.level_with(target, ally.lift) && zombies.gap(target, ally.pos) < MELEE_ALARM {
                        ally.melee_cooldown = rng.gen_range(1.2..1.8);
                        ally.strike = 0.0;
                        ally.fire_cooldown = ally.fire_cooldown.max(STRIKE_TIME);
                        ally.yaw = target_yaw;
                        self.strikes.push((ally.feet(), to_target.normalize()));
                    }

                    let aligned = gait::lined_up(ally.yaw, target_yaw, speed, ally.sights, wants_aim);
                    let shown = ally.brain.goal != Goal::Cover || ally.brain.up;
                    if shown && can_engage && ally.fire_cooldown <= 0.0 && ally.reload <= 0.0 && ally.ammo > 0 && aligned && ally.weapon.fires_bullets() {
                        let ground = ally.feet();
                        let muzzle = soldier::leaning_muzzle(ground, ally.yaw, ally.weapon, ally.crouch, ally.prone, ally.tilt);
                        let stats = ally.weapon.stats();
                        let hold = ally.weapon.brace(ally.crouch, ally.prone, speed);
                        let (rounds, pause) = ally.weapon.burst();
                        let aim = ally.sights.clamp(0.0, 1.0);
                        let head_chance = if ally.weapon.is_scoped() {
                            0.05 + 0.35 * aim
                        } else if !ally.weapon.is_handgun() && !ally.weapon.is_heavy() {
                            0.04 + 0.22 * aim
                        } else {
                            0.04 + 0.14 * aim
                        };
                        let zone = if rng.gen_bool(head_chance as f64) { Zone::Head } else { Zone::Torso };
                        let toward = |zone| {
                            let to = zombies.aim_point(target, zone) - muzzle;
                            let dist = to.length().max(0.01);
                            (to / dist, dist)
                        };
                        let walled = |(dir, dist): (Vec3, f32)| world.sherman().is_some_and(|h| h.hit(muzzle, dir, dist).is_some())
                            || matches!(world.trace(muzzle, dir, dist - 0.6), Some((_, Surface::Wall))) || world.trace_low(muzzle, dir, dist - 0.6).is_some();
                        let mut line = toward(zone);
                        // Behind an embrasure or a low wall only the head shows.
                        if walled(line) {
                            line = toward(Zone::Head);
                        }
                        let (dir, dist) = line;

                        // Do not fire into walls: from higher up it may be clear.
                        if walled(line) {
                            ally.brain.blocked();
                        } else {
                            if ally.burst == 0 {
                                ally.burst = rng.gen_range(rounds.div_ceil(2)..=rounds + 1);
                            }
                            let fired = rounds.saturating_sub(ally.burst) as f32;
                            // Hip-fire has wider spread (especially on the run); aiming down sights while still or walking tightens it sharply.
                            let hip_mult = 1.85 + (speed / gait::RUN).clamp(0.0, 1.4) * 0.75;
                            let aim_mult = 0.45 + (speed / gait::WALK).clamp(0.0, 1.0) * 0.12;
                            let aim_spread = hip_mult + (aim_mult - hip_mult) * aim;
                            let climb = ALLY_CLIMB * (1.15 - 0.55 * aim);
                            let error = (ALLY_AIM_ERROR * aim_spread + climb * fired.min(6.0)) * hold.spread;
                            // Two uniform samples: most bullets go near the center, a few go wide.
                            let mut off = || (rng.gen_range(-1.0..1.0_f32) + rng.gen_range(-1.0..1.0)) * error;
                            let side = dir.cross(Vec3::Y).normalize_or(Vec3::X);
                            let dir = (dir + side * off() + Vec3::Y * (off() + climb * fired.min(4.0) * 0.5)).normalize();
                            out_shots.push(AllyShot {
                                muzzle,
                                dir,
                                range: stats.range.min(if self.of_1944 { ALLY_BEACH_RANGE + 12.0 } else if ally.lift > ALLY_ROOF { ALLY_ROOF_RANGE + 12.0 } else { ALLY_SHOT_RANGE.max(crate::game::senses::soldier(ally.weapon).sight * 1.3 + 4.0) }),
                                damage: stats.damage * ALLY_DAMAGE * hold.damage * ally.weapon.falloff_damage(dist),
                                weapon: ally.weapon,
                            });

                            ally.ammo -= 1;
                            ally.burst -= 1;
                            ally.fire_cooldown = if ally.burst == 0 { pause * (if ally.brain.supporting { 0.65 } else { 0.82 + 0.18 * aim }) * rng.gen_range(0.7..1.4) } else { stats.fire_interval };
                            ally.muzzle_timer = ALLY_MUZZLE_FLASH_DUR;
                        }
                    }
                }
            } else if let Some(p) = patient_pos.filter(|_| treating) {
                let d = p - ally.pos;
                ally.yaw = lerp_angle(ally.yaw, d.x.atan2(d.y), yaw_blend);
            } else if let Some(w) = ally.watch.filter(|_| ally.order_pos.is_some_and(|p| p.distance_squared(ally.pos) < 1.0)) {
                ally.yaw = lerp_angle(ally.yaw, w.x.atan2(w.y), (9.0 * dt).min(1.0));
            } else if speed > 0.45 {
                let move_yaw = clamped_vel.x.atan2(clamped_vel.y);
                ally.yaw = lerp_angle(ally.yaw, move_yaw, (8.0 * dt).min(1.0));
            } else if let Some(s) = ally.brain.spot.filter(|_| ally.brain.goal == Goal::Cover) {
                ally.yaw = lerp_angle(ally.yaw, s.face.x.atan2(s.face.y), (8.0 * dt).min(1.0));
            } else if let Some(out) = world.town.as_ref().filter(|_| ally.order_pos.is_some()).and_then(|t| t.window_at(ally.feet())) {
                // At a window it watches the street.
                ally.yaw = lerp_angle(ally.yaw, out.x.atan2(out.y), (8.0 * dt).min(1.0));
            } else if speed < 0.3 && ally.quiet > 2.5 && ally.order_pos.is_none() && world.town.is_none() {
                // At rest they look outward, each one to a side.
                let out = ally.pos - player_pos;
                ally.yaw = lerp_angle(ally.yaw, out.x.atan2(out.y), (2.5 * dt).min(1.0));
            }
        }
        healed
    }

    /// Invokes `f(head_world_pos, hp_ratio, vital, selected)` for every damaged, downed, or selected ally (zero allocations).
    #[inline]
    pub fn for_each_bar(&self, mut f: impl FnMut(Vec3, f32, Vital, bool)) {
        for ally in &self.allies {
            if matches!(ally.vital, Vital::Dead(_)) {
                continue;
            }
            let damaged = ally.hp < ally.max_hp - 0.5;
            let downed = !matches!(ally.vital, Vital::Up);
            if damaged || downed || ally.selected {
                let head_pos = ally.feet() + Vec3::Y * (1.92 - 1.3 * ally.fall);
                let ratio = (ally.hp / ally.max_hp.max(0.001)).clamp(0.0, 1.0);
                f(head_pos, ratio, ally.vital, ally.selected);
            }
        }
    }

    /// Soldier `i` with the feet at `ground`.
    fn pose(&self, i: usize, ground: Vec3) -> SoldierPose {
        let flash_col = [1.60, 0.35, 0.25, 1.0];
        let ally = &self.allies[i];
        let vel = self.velocities.get(i).copied().unwrap_or(Vec2::ZERO);
        let stride = if ally.seat.is_some() { ally.gait } else { gait::stride(vel.length()) };
        let recoil = (ally.muzzle_timer / ALLY_MUZZLE_FLASH_DUR).clamp(0.0, 1.0);

        let weapon = ally.weapon;
        let (tuck, hands) = ally.leap.map_or((0.0, false), |l| l.tuck());
        let dodge_tuck = if ally.dodge.active() { (ally.dodge.progress() * std::f32::consts::PI).sin() * 0.38 } else { 0.0 };
        let offhand = ally
            .toss
            .or(ally.stun)
            .map(|t| (Offhand::Throw(MeshId::HandGrenade), t.1))
            .or((ally.strike < 1.0).then_some((Offhand::Knife, ally.strike)))
            .or((ally.swap > 0.0).then_some((Offhand::Swap, 1.0 - ally.swap / crate::game::squad::arsenal::SWAP_TIME)))
            .or((ally.scavenge_anim > 0.0).then_some((Offhand::Reach, 1.0 - ally.scavenge_anim / 0.48)))
            .or((ally.handoff > 0.0).then_some((Offhand::Reach, 1.0 - ally.handoff / 0.42)));
        SoldierPose {
                ground,
                yaw: ally.yaw,
                stride,
                phase: ally.walk_phase,
                move_angle: if ally.seat.is_some() { 0.0 } else { vel.x.atan2(vel.y) - ally.yaw },
                lean: 0.09 * stride + ally.hit_flinch.x,
                recoil: recoil.max(ally.hit_flinch.x.abs() * 1.4),
                reload: ally.reload_progress(),
                death: ally.fall * (1.0 - ally.crawl.turned),
                weapon,
                // Whoever crawls lets go of the weapon.
                unarmed: if ally.crawl.turned > 0.3 { Some(0.0) } else { hands.then_some(0.8) },
                seated: ally.seat.is_some() && ally.ride == Ride::Sitting,
                crouch: ally.crouch.max(tuck).max(dodge_tuck),
                prone: ally.prone.max(ally.crawl.turned),
                sights: ally.sights,
                tilt: (ally.tilt + ally.dodge.bank(ally.yaw) * 0.85 + ally.hit_flinch.y).clamp(-1.0, 1.0),
                offhand,
                haul: match (ally.pinned > 0.05, ally.carried, ally.errand) {
                    (true, _, _) => Some(Hauling::Pinned(ally.pinned)),
                    (_, Some(Carried { slung: Some(_), .. }), _) => Some(Hauling::Slung),
                    (_, _, Some(Errand { to: Some(_), slung, .. })) => Some(if slung { Hauling::Shoulder } else { Hauling::Drag }),
                    _ => None,
                },
                outfit: ally.outfit,
                tint: lerp_col(squad_tint(ally.outfit), flash_col, ally.hit_flash),
        }
    }

    /// Soldier `i` as it stands now.
    pub(super) fn standing(&self, i: usize) -> SoldierPose {
        self.pose(i, Self::ground_of(&self.allies[i]))
    }

    /// A push of `v` m/s along the ground.
    pub(super) fn nudge(&mut self, i: usize, v: Vec3) {
        if let Some(vel) = self.velocities.get_mut(i) {
            *vel += Vec2::new(v.x, v.z);
        }
    }

    /// Renders articulated friendly soldiers with blue-gray fatigues.
    pub(super) fn render(&self, renderer: &mut Renderer, world: &World, workshop: &super::workshop::Workshop, editing: bool) {
        for (i, ally) in self.allies.iter().enumerate() {
            // The dead with a ragdoll are drawn with the others: `Limp`.
            if ally.hidden() || ally.limp.is_some() || ally.thrown.drawn() || ally.carried.is_some_and(|c| c.unseen) {
                continue;
            }
            let ground = Self::ground_of(ally);
            if world.veiled(ground) {
                continue;
            }
            renderer.push_capsule_shadow(ground + Vec3::Y * 0.72, 0.44);
            // Crisp glowing RTS selection ring under selected soldiers
            if ally.selected {
                let ring_mat = Mat4::from_scale_rotation_translation(
                    Vec3::new(0.95, 0.04, 0.95),
                    Quat::IDENTITY,
                    ground + Vec3::new(0.0, 0.04, 0.0),
                );
                submit_part(
                    renderer,
                    MeshId::Cylinder,
                    ring_mat,
                    [0.15, 1.3, 0.35, 1.8],
                    ground,
                );
            }

            if let Some(civilian) = ally.civilian {
                if editing || (ally.is_up() && ally.seat.is_none() && ally.crouch < 0.1 && ally.prone < 0.1
                    && workshop.draw_moving_civilian(renderer, civilian, ground, ally.yaw, ally.velocity().length()))
                {
                    continue;
                }
            }
            let pose = self.pose(i, ground);
            let (weapon, stride) = (pose.weapon, pose.stride);
            // Aboard there is no ground to step on; in water use procedural swim/dive animation.
            let weapon_mat = if ally.stance.is_swimming() {
                soldier::submit_swimming(
                    renderer,
                    &pose,
                    ally.stance,
                    ally.swim_pitch,
                    self.moves.get(i).filter(|_| ally.seat.is_none()),
                )
            } else {
                match self.moves.get(i).filter(|_| ally.seat.is_none()) {
                    Some(moves) => soldier::submit_moving(renderer, &pose, moves),
                    None => soldier::submit_soldier(renderer, &pose),
                }
            };

            if weapon == WeaponKind::Gatling {
                soldier::submit_barrels(renderer, weapon_mat, ally.ammo as f32 * 0.9, false);
            }

            if ally.role == Role::Medic && ally.fall < 0.05 {
                // White kit with a red cross on the back.
                let back = Mat4::from_translation(ground) * Mat4::from_rotation_y(ally.yaw + 0.25) * Mat4::from_translation(Vec3::new(0.0, 1.22 - 0.39 * ally.crouch, -0.27 + 0.10 * stride).lerp(Vec3::new(0.0, 0.44, -0.12), ally.prone)) * Mat4::from_rotation_x(1.46 * ally.prone);
                let kit = |at: Vec3, size: Vec3| back * Mat4::from_translation(at) * Mat4::from_scale(size);
                submit_part(renderer, MeshId::Box, kit(Vec3::ZERO, Vec3::new(0.30, 0.36, 0.13)), [0.92, 0.92, 0.88, 1.0], ground);
                for size in [Vec3::new(0.20, 0.06, 0.02), Vec3::new(0.06, 0.20, 0.02)] {
                    submit_part(renderer, MeshId::Box, kit(Vec3::Z * -0.066, size), [0.85, 0.04, 0.04, 1.0], ground);
                }
            }

            if ally.muzzle_timer > 0.0 {
                soldier::submit_muzzle_flash(renderer, weapon_mat, weapon, pose.recoil, false);
            }
        }
    }
}

/// Keeps `vel` out of the places that harm: around them, or the shortest way out.
/// Whoever was told to go into one goes.
fn skirt(pos: Vec2, mut vel: Vec2, order: Option<Vec2>, dangers: &[(Vec2, f32)]) -> Vec2 {
    const MARGIN: f32 = 0.8;
    for &(c, r) in dangers {
        let (off, reach) = (pos - c, r + MARGIN);
        let d = off.length();
        if d > reach + 0.6 || order.is_some_and(|o| o.distance(c) < r) {
            continue;
        }
        let out = off.try_normalize().unwrap_or(Vec2::X);
        if d < reach {
            vel += out * gait::SPRINT * (1.0 - 0.7 * d / reach);
        }
        let inward = -vel.dot(out);
        if inward > 0.0 {
            // Along the edge, by the side it was already going to
            let side = out.perp();
            let way = if vel.dot(side) < 0.0 { -side } else { side };
            vel += out * inward + way * inward;
        }
    }
    vel
}

#[inline]
fn submit_part(renderer: &mut Renderer, mesh: MeshId, model: Mat4, color: [f32; 4], center: Vec3) {
    renderer.submit(
        mesh,
        InstanceRaw::new(model, color),
        center,
        1.35,
    );
}

#[inline]
fn angle_diff(a: f32, b: f32) -> f32 {
    let mut diff = b - a;
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    diff
}

#[inline]
fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    a + angle_diff(a, b) * t
}

#[inline]
fn lerp_col(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    #[test]
    fn medic_revives_the_wounded_and_heals_the_player() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        let mut squad = AllyManager::new();
        squad.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
        squad.spawn_near(Role::Medic, Vec2::ZERO, &world);
        squad.allies[0].pos = Vec2::new(9.0, 2.0);
        assert!(!squad.hurt(0, 50.0) && squad.hurt(0, 50.0) && !squad.hurt(0, 50.0));
        let leader = |health| Leader { pos: Vec2::ZERO, y: 0.0, health, load: 0.0 };
        let mut shots = Vec::new();
        for _ in 0..400 {
            squad.update(0.016, leader(1.0), &world, &zombies, &mut nav, &mut shots);
        }
        assert!(squad.allies[0].is_up() && squad.allies[0].hp > REVIVE_AT);
        let healed: f32 = (0..600).map(|_| squad.update(0.016, leader(0.3), &world, &zombies, &mut nav, &mut shots)).sum();
        assert!(healed > 10.0, "{healed}");
    }

    #[test]
    fn the_new_marines_come_and_go_with_their_gender() {
        let world = World::generate(MapId::EarthOutpost);
        let mut squad = AllyManager::new();
        squad.spawn_marine_squad(Vec2::ZERO, &world);
        let looks = |s: &AllyManager| s.allies.iter().map(|a| (a.gender, a.outfit)).collect::<Vec<_>>();
        let before = looks(&squad);
        assert!(before.iter().all(|(_, o)| !o.is_recruit()));
        squad.enroll(true);
        for role in [Role::Rifleman, Role::Smg, Role::Gunner, Role::Medic] {
            squad.spawn_near(role, Vec2::ZERO, &world);
        }
        assert!(looks(&squad).iter().all(|(g, o)| o.is_recruit() && o.gender() == *g));
        squad.enroll(false);
        assert_eq!(looks(&squad)[..4], before);
        assert!(looks(&squad).iter().all(|(_, o)| !o.is_recruit()));
    }

    #[test]
    fn wounded_soldier_stays_down_until_rescued_or_finished_off() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        let mut squad = AllyManager::new();
        squad.spawn_near(Role::Gunner, Vec2::ZERO, &world);
        assert!(squad.hurt(0, 500.0));
        // Stays wounded (rescuable) instead of dying from a countdown timer alone.
        for _ in 0..400 {
            squad.update(0.05, Leader { pos: Vec2::ZERO, y: 0.0, health: 1.0, load: 0.0 }, &world, &zombies, &mut nav, &mut Vec::new());
        }
        assert!(matches!(squad.allies[0].vital, Vital::Down(_)));
        // Further lethal trauma while downed sends them to Arrest -> Dead.
        squad.hurt(0, 100.0);
        assert!(matches!(squad.allies[0].vital, Vital::Arrest(_)));
        for _ in 0..((rescue::ARREST + CORPSE_TIME + 1.0) / 0.05) as usize {
            squad.update(0.05, Leader { pos: Vec2::ZERO, y: 0.0, health: 1.0, load: 0.0 }, &world, &zombies, &mut nav, &mut Vec::new());
        }
        assert_eq!(squad.count(), 0);
        assert!(squad.allies.is_empty());
    }

    #[test]
    fn ai_soldier_aims_when_still_or_walking_and_hip_fires_when_running() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        zombies.add(Vec2::new(0.0, 20.0), Vec2::ZERO, crate::game::zombie::ZombieKind::Shambler);
        zombies.update(0.016, Vec2::ZERO, &[], &world, &mut nav, &mut Vec::new());
        let mut squad = AllyManager::new();
        squad.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
        squad.allies[0].pos = Vec2::ZERO;
        squad.allies[0].yaw = 0.0;
        squad.allies[0].order(Vec2::new(8.0, 0.0), Vec2::new(8.0, 0.0));
        let leader = Leader { pos: Vec2::new(-5.0, 0.0), y: 0.0, health: 1.0, load: 0.0 };
        let mut shots = Vec::new();
        // Walking / engaging at medium range: soldier raises sights and stays at or below walk speed.
        for _ in 0..40 {
            squad.update(0.025, leader, &world, &zombies, &mut nav, &mut shots);
        }
        assert!(squad.allies[0].sights > 0.7, "expected ADS while walking at medium range, got {}", squad.allies[0].sights);
        assert!(squad.allies[0].velocity().length() <= gait::WALK * 1.15, "aiming speed too fast: {}", squad.allies[0].velocity().length());

        // Forced run order drops sights back to hip-fire.
        squad.allies[0].selected = true;
        squad.command_move_selected(Vec2::new(25.0, 0.0));
        squad.command_run_selected();
        for _ in 0..25 {
            squad.update(0.025, leader, &world, &zombies, &mut nav, &mut shots);
        }
        assert!(squad.allies[0].sights < 0.15, "expected hip-fire while running, got {}", squad.allies[0].sights);
    }

    #[test]
    fn fire_orders_control_shots_and_return_fire_expires() {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.clear();
        world.index_colliders();
        let mut nav = Nav::new(&world);
        let mut enemies = ZombieManager::new();
        enemies.add_soldier(Vec2::Y * 22.0, Vec2::ZERO);
        enemies.rebuild_grid();
        let mut squad = AllyManager::new();
        squad.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
        squad.allies[0].pos = Vec2::ZERO;
        squad.allies[0].yaw = 0.0;
        squad.select_all();
        squad.command_hold_selected();
        let leader = Leader { pos: -Vec2::X * 5.0, y: 0.0, health: 1.0, load: 0.0 };
        let mut tick = |squad: &mut AllyManager, frames| {
            let mut shots = Vec::new();
            let mut total = 0;
            for _ in 0..frames {
                squad.update(0.02, leader, &world, &enemies, &mut nav, &mut shots);
                total += shots.len();
            }
            total
        };
        assert_eq!(squad.cycle_roe_selected(), Some(Roe::Return));
        assert_eq!(tick(&mut squad, 80), 0);
        squad.squad.feel(&mut squad.allies, Vec3::Z * 22.0, Vec3::ZERO);
        assert!(tick(&mut squad, 80) > 0);
        tick(&mut squad, 140);
        assert_eq!(tick(&mut squad, 80), 0);
        assert_eq!(squad.cycle_roe_selected(), Some(Roe::Hold));
        squad.squad.feel(&mut squad.allies, Vec3::Z * 22.0, Vec3::ZERO);
        assert_eq!(tick(&mut squad, 80), 0);
        assert!(squad.allies[0].pos.length() < 0.1);
    }

    #[test]
    fn incoming_fire_diverts_an_advance_without_losing_the_destination() {
        let world = World::generate(MapId::EarthOutpost);
        let nav = Nav::new(&world);
        let mut enemies = ZombieManager::new();
        enemies.add_soldier(Vec2::splat(21.0), Vec2::ZERO);
        enemies.rebuild_grid();
        let mut squad = AllyManager::new();
        let pos = Vec2::splat(5.0);
        squad.spawn_near(Role::Rifleman, pos, &world);
        squad.allies[0].pos = pos;
        squad.select_all();
        let goal = Vec2::new(-16.0, 5.0);
        squad.command_move_selected(goal);
        for _ in 0..7 {
            squad.squad.feel(&mut squad.allies, Vec3::new(21.0, 1.0, 21.0), Vec3::new(5.0, 1.0, 5.0));
        }
        let leader = Leader { pos: Vec2::ZERO, y: 0.0, health: 1.0, load: 0.0 };
        squad.squad.plan(0.02, &mut squad.allies, leader, &world, &enemies, &nav, None);
        let a = &squad.allies[0];
        assert!(a.brain.spot.is_some_and(|s| s.at.distance(pos) <= 8.0), "{:?}", a.brain);
        assert_eq!(a.order_pos, Some(goal));
    }

    #[test]
    fn advancing_pairs_take_turns_covering_each_other() {
        let mut world = World::generate(MapId::EarthOutpost);
        world.props.clear();
        world.index_colliders();
        let mut nav = Nav::new(&world);
        let mut enemies = ZombieManager::new();
        enemies.add_soldier(Vec2::Y * 28.0, Vec2::ZERO);
        enemies.rebuild_grid();
        let mut squad = AllyManager::new();
        for x in [-1.0, 1.0] {
            squad.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
            let a = squad.allies.last_mut().unwrap();
            a.pos = Vec2::X * x;
            a.yaw = 0.0;
        }
        squad.select_all();
        squad.command_attack_move_selected(Vec2::Y * 18.0);
        let leader = Leader { pos: -Vec2::X * 5.0, y: 0.0, health: 1.0, load: 0.0 };
        let mut shots = Vec::new();
        for i in 0..210 {
            squad.update(0.02, leader, &world, &enemies, &mut nav, &mut shots);
            if i == 85 || i == 209 {
                let covering = usize::from(i == 209);
                let a = &squad.allies[covering];
                assert!(a.brain.supporting && a.velocity().length() < 0.2, "frame {i}: {:?}", a.brain);
                assert!(squad.allies[1 - covering].velocity().length() > 0.5);
            }
        }
    }

    #[test]
    fn aimed_shots_are_tighter_than_hip_fire_shots() {
        let world = World::generate(MapId::EarthOutpost);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        zombies.add(Vec2::new(0.0, 22.0), Vec2::ZERO, crate::game::zombie::ZombieKind::Brute);
        zombies.update(0.016, Vec2::ZERO, &[], &world, &mut nav, &mut Vec::new());
        let leader = Leader { pos: Vec2::new(-8.0, 0.0), y: 0.0, health: 1.0, load: 0.0 };
        let mut measure = |posture: FirePosture| {
            let mut squad = AllyManager::new();
            squad.spawn_near(Role::Rifleman, Vec2::ZERO, &world);
            squad.allies[0].pos = Vec2::ZERO;
            squad.allies[0].yaw = 0.0;
            squad.allies[0].fire_posture = posture;
            squad.allies[0].order(Vec2::ZERO, Vec2::ZERO);
            let mut shots = Vec::new();
            let mut errs = Vec::new();
            for _ in 0..250 {
                squad.allies[0].ammo = 30;
                squad.update(0.02, leader, &world, &zombies, &mut nav, &mut shots);
                for s in &shots {
                    // Whoever aims goes for the head more often: that is not a mistake.
                    let off = |zone| s.dir.normalize().dot((zombies.aim_point(0, zone) - s.muzzle).normalize()).clamp(-1.0, 1.0).acos();
                    errs.push(off(Zone::Torso).min(off(Zone::Head)));
                }
            }
            assert!(!errs.is_empty(), "no shots fired for {posture:?}");
            errs.iter().sum::<f32>() / errs.len() as f32
        };
        let aimed = measure(FirePosture::Aimed);
        let hip = measure(FirePosture::Hip);
        assert!(aimed < hip * 0.75, "expected aimed error ({aimed:.4}) << hip error ({hip:.4})");
    }

    #[test]
    fn ally_swims_and_dives_following_player_in_open_ocean() {
        crate::game::models::set_ground_profile(crate::game::models::GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        let mut squad = AllyManager::new();
        // Place ally in open ocean (beyond coastal nav grid) following a swimming player.
        squad.post(Role::Rifleman, Vec2::new(-85.0, 40.0), 0.0);
        squad.allies[0].lift = -1.25 - terrain_height(-85.0, 40.0);
        let mut shots = Vec::new();
        // Player swimming at surface in open ocean at (-95, 40).
        let surface_leader = Leader { pos: Vec2::new(-95.0, 40.0), y: -1.25, health: 1.0, load: 0.0 };
        for _ in 0..90 {
            squad.update(0.02, surface_leader, &world, &zombies, &mut nav, &mut shots);
        }
        let a = &squad.allies[0];
        assert_eq!(a.stance, Stance::SwimSurface, "expected SwimSurface following surface player");
        assert!(a.pos.x < -88.0, "expected ally to steer through open ocean toward player, got {}", a.pos);

        // Player dives to y = -5.0: ally should transition into SwimDive and descend to match depth.
        let diving_leader = Leader { pos: Vec2::new(-95.0, 40.0), y: -5.0, health: 1.0, load: 0.0 };
        for _ in 0..120 {
            squad.update(0.02, diving_leader, &world, &zombies, &mut nav, &mut shots);
        }
        let a = &squad.allies[0];
        assert_eq!(a.stance, Stance::SwimDive, "expected SwimDive when following diving player");
        assert!(a.swim_y < -3.5, "expected ally to dive toward player depth -5.0, got {}", a.swim_y);
    }

    #[test]
    fn ally_urgent_surface_overrides_dive_below_30_percent_oxygen_until_85_percent() {
        crate::game::models::set_ground_profile(crate::game::models::GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let mut nav = Nav::new(&world);
        let mut zombies = ZombieManager::new();
        zombies.to_spawn = 0;
        let mut squad = AllyManager::new();
        squad.post(Role::Rifleman, Vec2::new(-90.0, 40.0), 0.0);
        // Start submerged at y = -5.0 with 25% oxygen remaining (< 30% threshold).
        {
            let a = &mut squad.allies[0];
            a.stance = Stance::SwimDive;
            a.swim_y = -5.0;
            a.lift = -5.0 - terrain_height(-90.0, 40.0);
            a.harm.status.oxygen_spent = 0.75; // 25% breath left
        }
        let diving_leader = Leader { pos: Vec2::new(-90.0, 40.0), y: -5.0, health: 1.0, load: 0.0 };
        let mut shots = Vec::new();
        // Tick 1: should immediately trigger urgent_surface and start ascending despite player staying deep.
        squad.update(0.02, diving_leader, &world, &zombies, &mut nav, &mut shots);
        assert!(squad.allies[0].urgent_surface, "expected urgent_surface to trigger below 30% oxygen");
        assert!(squad.allies[0].swim_y > -5.0, "expected ally to ascend toward surface");

        // Advance until ally reaches the surface (~1.6 s to climb 3.75 m at 2.4 m/s).
        for _ in 0..100 {
            squad.update(0.02, diving_leader, &world, &zombies, &mut nav, &mut shots);
        }
        assert_eq!(squad.allies[0].stance, Stance::SwimSurface, "expected ally to reach surface");
        assert!(squad.allies[0].urgent_surface, "expected urgent_surface to hold while oxygen < 85%");

        // Keep refilling at surface until urgent_surface clears (at >= 85% breath).
        let mut cleared = false;
        for _ in 0..200 {
            squad.update(0.02, diving_leader, &world, &zombies, &mut nav, &mut shots);
            if !squad.allies[0].urgent_surface {
                assert!(
                    squad.allies[0].harm.status.breath() >= OXYGEN_SAFE_RESUME - 0.01,
                    "urgent_surface cleared too early at breath={}",
                    squad.allies[0].harm.status.breath()
                );
                cleared = true;
                break;
            }
        }
        assert!(cleared, "expected urgent_surface to clear once breath refilled to >= 85%");
        // Now ally should smoothly resume diving back toward the player!
        for _ in 0..60 {
            squad.update(0.02, diving_leader, &world, &zombies, &mut nav, &mut shots);
        }
        assert_eq!(squad.allies[0].stance, Stance::SwimDive, "expected ally to resume diving after breath recovery");
    }
}
