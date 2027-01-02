use crate::game::custom::rules::{Rules, FOES};
use glam::{Vec2, Vec3};
use std::cell::Cell;
use crate::game::clip::{self, Moves};

mod instinct;
mod lurk;
mod wounded;
pub use instinct::{Sign, DEPTH};
use instinct::Act;
use lurk::Creep;
use rand::Rng;

use crate::game::models::terrain_height;
use wiel_engine::renderer::Renderer;
use wiel_engine::spatial::SpatialGrid;
use wiel_engine::types::CreatureInstance;
use crate::game::director::{PackPhase, TacticalDirector};
use crate::game::dodge::Dodge;
use crate::game::gait::{self, Breath};
use crate::game::ids::MapId;
use crate::game::content::CreatureId;
use crate::game::cover::{self, Search, Spot};
use crate::game::senses::{self, Noise, Senses, Tuning};
use crate::game::wits::{self, ScheduleId, Wits};
use crate::game::ballistics::{self, Zone};
use crate::game::lean;
use crate::game::leap::{self, Leap};
use crate::game::munitions;
use crate::game::shock::{Level, Shock};
use crate::game::nav::Nav;
use crate::game::pounce::{self, Pounce, Stage as PounceStage};
use crate::game::targeting::Mark;
use crate::game::soldier::{self, Hauling, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::{cell_for, Surface, World};

pub mod bodies;
pub mod climb;
pub mod flesh;
pub mod jolt;
mod stumble;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ZombieKind {
    Shambler,
    Runner,
    Brute,
    Warrior,
    Raptor,
    Rex,
    Squid,
    Android,
    Juggernaut,
    Sentinel,
    Walker,
    /// Human with a rifle: stops and shoots when it sees somebody.
    Soldier,
    /// Armored beetle, in swarms.
    Scarab,
    /// Tall insect with two scythes.
    Mantis,
    /// Comes out of the ground.
    Worm,
    Tyrant,
    Queen,
    /// Several people that the chimera grew into one.
    Amalgam,
    /// Launches spores from afar.
    Sower,
    /// Flies in circles and dives.
    Harpy,
    /// Lives in the water and comes out for whoever walks along the shore.
    Lurker,
    /// Rooted to the ground: it brews what the chimera sends out.
    Sac,
    /// The chimera itself. Nothing hurts it while it has sacs.
    Heart,
    /// Cobra-crested Acid-Spitter Xenomorph: skirmisher that lobs corrosive acid pools from afar.
    Spitter,
}

impl ZombieKind {
    /// Rig drawn by the beast pipeline, if this kind is not a classic zombie / xenomorph.
    pub fn beast(self) -> Option<CreatureId> {
        match self {
            Self::Raptor => Some(CreatureId::Raptor),
            Self::Rex => Some(CreatureId::Rex),
            Self::Squid => Some(CreatureId::Squid),
            Self::Android => Some(CreatureId::Android),
            Self::Juggernaut => Some(CreatureId::Juggernaut),
            Self::Sentinel => Some(CreatureId::Sentinel),
            Self::Walker => Some(CreatureId::Walker),
            Self::Scarab => Some(CreatureId::Scarab),
            Self::Mantis => Some(CreatureId::Mantis),
            Self::Worm => Some(CreatureId::SandWorm),
            Self::Tyrant => Some(CreatureId::Tyrant),
            Self::Queen => Some(CreatureId::HiveQueen),
            Self::Amalgam => Some(CreatureId::Amalgam),
            Self::Sower => Some(CreatureId::Sower),
            Self::Harpy => Some(CreatureId::Harpy),
            Self::Lurker => Some(CreatureId::Lurker),
            Self::Sac => Some(CreatureId::BroodSac),
            Self::Heart => Some(CreatureId::ChimeraHeart),
            _ => None,
        }
    }

    /// Drawn as a xenomorph instead of an infected human on this map.
    pub fn is_xeno(self, map: MapId) -> bool {
        if self == Self::Spitter {
            return true;
        }
        let infected = map == MapId::Refinery && self == Self::Shambler;
        matches!(map, MapId::AlienHive | MapId::XenomorphPrime | MapId::Refinery | MapId::Terraformation | MapId::HiveWorld | MapId::Vault) && !infected && self.beast().is_none()
    }

    /// Its bite spreads the infection.
    pub fn infects(self, map: MapId) -> bool {
        matches!(self, Self::Shambler | Self::Runner | Self::Brute | Self::Warrior | Self::Amalgam) && !self.is_xeno(map)
    }

    /// Machines spark instead of bleeding.
    pub fn is_machine(self) -> bool {
        matches!(self, Self::Android | Self::Juggernaut | Self::Sentinel | Self::Walker)
    }

    /// Large hostiles that shake the camera on death.
    pub fn is_heavy(self) -> bool {
        matches!(self, Self::Brute | Self::Rex | Self::Squid | Self::Juggernaut | Self::Walker | Self::Worm | Self::Tyrant | Self::Queen | Self::Sac | Self::Heart)
    }
}

/// Static per-kind tuning. The same kind can be a different species per map.
struct Profile {
    hp: f32,
    speed: (f32, f32),
    radius: f32,
    damage: f32,
    scale: (f32, f32),
    /// Gait phase advance per metre travelled.
    anim_rate: f32,
    /// Seconds between melee hits.
    cooldown: f32,
    knockback: f32,
    /// Health-bar anchor height above the ground (unscaled).
    head_h: f32,
}

#[rustfmt::skip]
fn profile(map: MapId, kind: ZombieKind) -> Profile {
    use ZombieKind::*;
    let map = if kind.is_xeno(map) { MapId::AlienHive } else { map };
    let (hp, speed, radius, damage, scale, head_h) = match (map, kind) {
        // LV-426 / Xenomorphs: fast, lethal, chitin-armored AvP predators!
        (MapId::AlienHive, Shambler) => (115.0, (5.60, 6.60), 0.48, 16.0, (0.96, 1.08), 1.92),
        (MapId::AlienHive, Warrior) => (195.0, (6.00, 7.00), 0.56, 22.0, (1.14, 1.22), 2.15),
        (MapId::AlienHive, Runner) => (95.0, (8.40, 9.80), 0.46, 15.0, (0.92, 1.04), 1.18),
        (MapId::AlienHive, Brute) => (520.0, (6.10, 7.20), 0.85, 38.0, (1.58, 1.72), 2.75),
        (_, Spitter) => (115.0, (6.00, 7.20), 0.48, 14.0, (0.94, 1.04), 1.88),
        (_, Shambler) => (55.0, (2.25, 2.85), 0.48, 11.0, (0.96, 1.08), 1.88),
        (_, Warrior) => (85.0, (2.85, 3.35), 0.54, 14.0, (1.12, 1.20), 2.08),
        (_, Runner) => (36.0, (4.35, 5.15), 0.42, 8.5, (0.88, 0.98), 1.72),
        (_, Brute) => (175.0, (1.75, 2.20), 0.76, 22.0, (1.38, 1.52), 2.45),
        // Lost Valley: young and grown raptors in the same pack
        (MapId::Jungle, Raptor) => (52.0, (5.4, 6.6), 0.52, 12.0, (0.72, 1.32), 1.65),
        // NEON SQUARE beasts
        (_, Raptor) => (48.0, (5.6, 6.4), 0.50, 12.0, (0.95, 1.10), 1.65),
        (_, Rex) => (420.0, (5.0, 5.8), 1.25, 34.0, (2.20, 2.45), 3.70),
        (_, Squid) => (140.0, (2.0, 2.5), 1.00, 18.0, (1.20, 1.40), 3.10),
        // BLACKSTORM machine evolution
        (_, Android) => (60.0, (2.6, 3.0), 0.46, 12.0, (1.00, 1.06), 1.95),
        (_, Juggernaut) => (230.0, (1.9, 2.3), 0.80, 26.0, (1.32, 1.42), 2.60),
        (_, Sentinel) => (70.0, (5.0, 5.8), 0.60, 14.0, (1.00, 1.10), 2.40),
        (_, Soldier) => (95.0, (3.4, 4.4), 0.42, 6.5, (0.99, 1.01), 1.98),
        (_, Scarab) => (30.0, (4.6, 5.6), 0.62, 8.0, (0.80, 1.05), 1.15),
        (_, Mantis) => (115.0, (4.2, 5.0), 0.80, 19.0, (1.25, 1.42), 1.75),
        (_, Worm) => (330.0, (1.7, 2.1), 1.05, 30.0, (1.35, 1.60), 2.95),
        (_, Tyrant) => (780.0, (5.2, 6.0), 1.50, 42.0, (2.35, 2.55), 1.85),
        (MapId::XenomorphPrime, Queen) => (2600.0, (2.5, 2.9), 2.10, 54.0, (2.25, 2.40), 4.60),
        (_, Queen) => (3400.0, (5.6, 6.4), 2.40, 58.0, (2.85, 2.90), 2.10),
        (_, Amalgam) => (125.0, (2.7, 3.5), 0.62, 18.0, (1.08, 1.32), 2.05),
        (_, Sower) => (165.0, (1.9, 2.3), 0.95, 14.0, (0.95, 1.12), 2.60),
        (_, Harpy) => (52.0, (8.0, 9.6), 0.55, 11.0, (0.90, 1.12), 1.60),
        (_, Lurker) => (145.0, (5.6, 6.6), 0.85, 20.0, (1.00, 1.25), 1.25),
        (_, Sac) => (620.0, (0.1, 0.2), 1.25, 16.0, (0.95, 1.12), 3.20),
        (_, Heart) => (4200.0, (0.1, 0.2), 3.10, 30.0, (1.00, 1.01), 7.10),
        (_, Walker) => (900.0, (1.7, 2.0), 2.40, 45.0, (1.00, 1.10), 4.20),
    };
    let is_xeno = map == MapId::AlienHive;
    let (anim_rate, cooldown, knockback) = match kind {
        Runner if is_xeno => (2.55, 0.48, 1.6),
        Warrior if is_xeno => (2.15, 0.58, 0.9),
        Brute if is_xeno => (1.45, 0.95, 0.5),
        Shambler if is_xeno => (2.05, 0.65, 1.3),
        Spitter => (2.15, 2.40, 1.4),
        Runner => (3.0, 0.65, 5.2),
        Warrior => (2.45, 0.78, 3.0),
        Brute => (1.55, 1.15, 1.8),
        Shambler => (2.15, 0.90, 3.8),
        Raptor => (2.6, 0.60, 4.0),
        Rex => (1.1, 1.40, 0.6),
        Squid => (1.8, 0.95, 1.5),
        Android => (2.3, 0.85, 3.0),
        Juggernaut => (1.7, 1.20, 1.0),
        Sentinel => (1.6, 0.70, 4.5),
        Walker => (0.75, 1.60, 0.2),
        Soldier => (1.9, 0.12, 1.2),
        Scarab => (3.4, 0.55, 5.0),
        Mantis => (2.0, 0.75, 2.4),
        Worm => (1.2, 1.30, 0.3),
        Tyrant => (1.05, 1.20, 0.4),
        Queen => (0.9, 1.45, 0.05),
        Amalgam => (2.2, 0.95, 2.0),
        Sower => (1.9, 1.10, 1.2),
        Harpy => (1.0, 0.80, 3.5),
        Lurker => (1.5, 0.85, 1.6),
        Sac | Heart => (1.0, 1.30, 0.0),
    };
    Profile { hp, speed, radius, damage, scale, anim_rate, cooldown, knockback, head_h }
}

/// Somebody the hostiles hunt.
#[derive(Copy, Clone, Debug)]
pub struct Prey {
    pub pos: Vec2,
    pub radius: f32,
    /// Share of the body that a bullet can reach: 1 standing.
    pub exposure: f32,
    /// How far over the ground its feet are: on a roof, out of reach.
    pub height: f32,
    /// From the feet to the top of the head, in the posture it is in.
    pub tall: f32,
    /// Goes unseen: only whoever sees or hears it hunts it.
    pub stealth: bool,
    /// How much it shows, against somebody standing in daylight, and how far its steps are heard.
    pub shows: f32,
    pub steps: f32,
    /// How far to a side the head goes when it leans out of a corner.
    pub lean: Vec2,
    /// Where it looks. Zero: everywhere.
    pub gaze: Vec2,
    /// Lies wounded: whoever stands comes first.
    pub down: bool,
    /// It has just been thrown down: nobody does it again for a while.
    pub firm: bool,
}

impl Default for Prey {
    fn default() -> Self {
        Self { pos: Vec2::ZERO, radius: 0.42, exposure: 1.0, height: 0.0, tall: 1.75, stealth: false, shows: 1.0, steps: 0.0, lean: Vec2::ZERO, gaze: Vec2::ZERO, down: false, firm: false }
    }
}

#[test]
fn infected_follow_footsteps_and_runners_react_most() {
    let quiet = Prey::default();
    let loud = Prey { steps: 1.0, ..quiet };
    assert!(loud.infected_attraction(ZombieKind::Shambler) > quiet.infected_attraction(ZombieKind::Shambler));
    assert!(loud.infected_attraction(ZombieKind::Runner) > loud.infected_attraction(ZombieKind::Shambler));
}

impl Prey {
    /// Infected react to footsteps instead of reading weapon or aim state.
    /// Keep the bonus short so nearby prey still wins over distant noise.
    fn infected_attraction(&self, kind: ZombieKind) -> f32 {
        let sound = self.steps.clamp(0.0, 1.0);
        match kind {
            ZombieKind::Runner => sound * 5.0,
            ZombieKind::Brute | ZombieKind::Amalgam => sound + self.radius.min(1.5),
            _ => sound * 2.5,
        }
    }

    /// Too big to be knocked down.
    fn heavy(&self) -> bool {
        self.tall > 2.3
    }
}

/// What a hostile knows about those who hide from it, and where a rifleman takes cover.
#[derive(Copy, Clone, Debug, Default)]
struct Mind {
    /// 0 unaware, 1 it has found somebody.
    aware: f32,
    /// Last place where it saw or heard something, and seconds it will go on looking.
    lead: Vec2,
    trail: f32,
    /// How whoever it has in sight moves, in m/s.
    heading: Vec2,
    /// Seconds until it looks again.
    look: f32,
    /// Place a soldier fights from, and seconds left there or until it looks for another.
    nook: Option<Spot>,
    nook_time: f32,
    /// Seconds to stay ducked behind cover between firing bursts.
    peek_cd: f32,
    /// Seconds with a threat in range since it last fired or spat.
    quiet: f32,
    crouch: f32,
    breath: Breath,
    /// Jumping over something, and seconds until it looks for the next one.
    leap: Option<Leap>,
    leap_look: f32,
    /// Prey that a guard sees, and seconds until it looks again.
    seen: Option<u8>,
    glance: f32,
    /// Seconds until a rifleman may throw a grenade.
    toss: f32,
    /// Leaning out of a corner: 1 to the right, -1 to the left.
    tilt: f32,
    /// 0 hip-fire, 1 aiming down sights (when stationary or walking).
    sights: f32,
    /// Suppression pressure from nearby friendly gunfire (0 to 1).
    suppressed: f32,
    /// Active lateral combat dodge / juke and pending threat direction that triggered one.
    dodge: Dodge,
    juke: Option<Vec2>,
    /// Ballistic pounce-and-pin attack state.
    pounce: Pounce,
    /// Temporary concealment spot for agile beasts that break LOS to ambush.
    ambush: Option<(Vec2, f32)>,
    ambush_cd: f32,
    /// Seconds spent holding at range to regroup into a pack before attacking (aliens/tactical only).
    regroup_t: f32,
    /// Corpse index being eaten to heal, and seconds left feeding.
    feed: Option<(usize, f32)>,
    /// Index of a downed ally currently being dragged away (to feed on or cocoon).
    abduct: Option<usize>,
    /// Seconds spent feeding on a dragged wounded marine.
    abduct_eat: f32,
    /// Half-Life 1 style condition bitmask (`wits::COND_*`).
    cond: u32,
    /// Current meso tactical schedule selected by Utility scoring.
    schedule: ScheduleId,
    /// Remaining seconds locked in the current schedule (hysteresis).
    sched_timer: f32,
    /// Remaining seconds committed to flanking flow-field routing.
    flank_commit: f32,
    /// Generalized Dead Space subsurface ambush target & stage
    /// (`0=none, 1=dig, 2=transit, 3=telegraph, 4=dormant floor-lurker waiting for nearby prey`).
    burrow_goal: Vec2,
    burrow_stage: u8,
    /// Cached steering direction for distant AI LOD tiers.
    lod_dir: Vec2,
    /// Stable pack ID (`0..PACKS`), preserved across `swap_remove_zombie`.
    pack_id: u8,
    /// Stable preferred flank side (`-1` left, `+1` right, `0` center), preserved across swaps.
    flank_side: i8,
    /// Cooldown before another near-miss lateral juke can trigger.
    juke_cd: f32,
    /// AvP hit-and-run disengage timer: agile Runners & Stalker dart sideways/out of aim cone
    /// after landing a strike or taking frontal fire instead of trading bullets face-to-face.
    hit_and_run: f32,
    /// Halo-style pack Alpha death shock: brief hesitation/scatter when a nearby Warrior/Queen dies.
    alpha_shock: f32,
    /// Concealed stealth modifier: hidden from radar & visually invisible while motionless in foliage
    /// or crouched behind an interior window until moving, firing, or prey approaches `< 6.5 m`.
    concealed: bool,
    /// Assigned interior building window post (`TOWN` / `SNOW TOWN` / `AMOEBA`) for enemy soldiers.
    window_post: Option<Vec3>,
    /// Active swimming stance for humanoid `ZombieKind::Soldier` (`None` on dry land).
    swim: Option<crate::game::player::Stance>,
    /// Smoothed 3D swim velocity pitch in radians.
    swim_pitch: f32,
    /// Autonomous `<30%` oxygen safety override (ascends straight to surface until `>= 85%`).
    urgent_surface: bool,
}

/// Seconds between two looks of a hostile.
const LOOK: f32 = 0.2;
/// Riflemen at the windows of a map at the same time.
const AT_WINDOWS: usize = 3;
/// Suppression over which a rifleman stays down. One bullet close by is not enough.
const PINNED: f32 = 0.50;
/// Cover from where nobody could fire for this long is left behind.
const USELESS: f32 = 5.0;
/// Distances between which a beast closes in from the side, and open meters it needs ahead.
const FLANK: std::ops::Range<f32> = 6.0..32.0;
const FLANK_ROOM: f32 = 3.0;
/// Searches for cover of all the hostiles in one frame.
const NOOKS: u32 = 8;
/// Looks for something to jump over of all the hostiles in one frame.
const LEAPS: u32 = 4;
/// Distances at which a rifleman throws a grenade, and seconds between two of them.
const TOSS: std::ops::Range<f32> = 9.0..18.5;
const TOSS_REST: f32 = 7.0;
/// How far a guard sees.
const GUARD_SIGHT: f32 = 45.0;
/// How much lower the body of a kneeling soldier is.
const KNEEL: f32 = 0.39;

/// Feet higher than this are out of reach of claws and teeth: the roof of a car, not its hood.
const CLAW_REACH: f32 = 1.3;
/// Meters farther that a hostile goes for somebody it can reach.
const PREFER_REACH: f32 = 15.0;
/// A wounded prey is as good as one this much farther away.
const PREFER_UP: f32 = 14.0;

/// Closer in height than this, two bodies are on the same floor.
const BODY: f32 = 1.6;
/// How far a soldier shoots, and how many of them fight at once.
const RIFLE_RANGE: f32 = 36.0;
const MAX_SOLDIERS: u32 = 32;
/// Chance that a bullet hits somebody next to the muzzle; it falls with the distance.
const RIFLE_LUCK: f32 = 0.20;
const RIFLE_MAG: u32 = 30;
/// Slower than the squad: the moment to advance.
const RIFLE_RELOAD: f32 = 2.2;

/// Where a soldier fights.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Post {
    /// Goes after its prey.
    Free,
    /// Stays in a trench.
    Trench,
    /// Watches a room, and only knows of whoever it sees.
    Guard,
    /// Mans machine gun `k`.
    Nest(u8),
    /// Serves cannon `k`.
    Crew(u8),
}

/// How a soldier shoots with each weapon.
struct Drill {
    range: f32,
    /// Chance that a bullet hits somebody next to the muzzle, and distance at which it would be gone.
    luck: f32,
    falloff: f32,
    damage: f32,
    mag: u32,
    reload: f32,
    /// Seconds between bullets, chance of a pause after each one, and how long it is.
    beat: f32,
    pause: (f32, f32, f32),
}

fn drill(arm: WeaponKind) -> Drill {
    match arm {
        WeaponKind::Mg42 => Drill { range: 195.0, luck: 0.12, falloff: 230.0, damage: 8.0, mag: 120, reload: 4.2, beat: 0.075, pause: (0.055, 0.7, 1.8) },
        WeaponKind::Kar98 => Drill { range: 88.0, luck: 0.30, falloff: 130.0, damage: 17.0, mag: 5, reload: 2.6, beat: 1.9, pause: (0.5, 2.2, 3.6) },
        WeaponKind::Kar98Scope => Drill { range: 140.0, luck: 0.42, falloff: 230.0, damage: 26.0, mag: 5, reload: 3.0, beat: 3.2, pause: (0.5, 3.6, 5.5) },
        WeaponKind::Mp40 => Drill { range: 34.0, luck: 0.16, falloff: 60.0, damage: 6.0, mag: 32, reload: 2.2, beat: 0.12, pause: (0.20, 0.8, 1.9) },
        _ => Drill { range: RIFLE_RANGE, luck: RIFLE_LUCK, falloff: 60.0, damage: 5.5, mag: RIFLE_MAG, reload: RIFLE_RELOAD, beat: 0.12, pause: (0.24, 0.8, 2.0) },
    }
}

/// Smoke that hides whoever is behind it.
#[derive(Copy, Clone, Debug)]
pub struct Haze {
    pub at: Vec2,
    pub radius: f32,
}

/// A bullet fired by a hostile; whoever it hits is in `bites`.
#[derive(Copy, Clone, Debug)]
pub struct EnemyShot {
    pub arm: WeaponKind,
    pub muzzle: Vec3,
    pub end: Vec3,
}

/// A hostile that has just died, and what it held.
#[derive(Copy, Clone, Debug)]
pub struct Fallen {
    pub xeno: bool,
    pub pos: Vec3,
    pub kind: ZombieKind,
    pub arm: WeaponKind,
    pub ammo: u32,
}

/// Something that a condition or a blow took from a hostile.
pub type Hurt = BulletHit;

/// A melee hit on `Prey` number `prey`.
#[derive(Copy, Clone, Debug)]
pub struct Bite {
    pub prey: usize,
    pub damage: f32,
    /// By one of the infected, which leaves something behind.
    pub infected: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct BulletHit {
    pub pos: Vec3,
    pub killed: bool,
    pub kind: ZombieKind,
    pub xeno: bool,
    pub zone: Zone,
}

/// Structure-of-Arrays (SoA) zombie storage for L1/L2 cache locality and SIMD auto-vectorization.
/// Hot physics/steering fields are kept in tightly packed parallel arrays separate from warm
/// gameplay/render attributes. Alive zombies have `death_timer[i] < 0.0` (typically `-1.0`);
/// collapsing corpses have `death_timer[i] >= 0.0` (avoids `Option<f32>` 8-byte padding).
pub struct ZombieManager {
    // Hot physics/steering arrays
    pos_x: Vec<f32>,
    pos_z: Vec<f32>,
    /// Height of the feet over the ground: only TOWN has floors.
    pub(super) lift: Vec<f32>,
    vel_x: Vec<f32>,
    vel_z: Vec<f32>,
    radius: Vec<f32>,
    speed: Vec<f32>,
    yaw: Vec<f32>,
    hp: Vec<f32>,
    max_hp: Vec<f32>,
    death_timer: Vec<f32>,

    // Warm gameplay/render arrays
    kind: Vec<ZombieKind>,
    damage: Vec<f32>,
    scale: Vec<f32>,
    tint_var: Vec<f32>,
    walk_phase: Vec<f32>,
    creature_gait: Vec<super::creature_gait::CreatureGait>,
    hit_flash: Vec<f32>,
    attack_cooldown: Vec<f32>,
    /// Seconds a soldier keeps its position to shoot.
    hold_fire: Vec<f32>,
    /// Seconds it still reels from a push, unable to walk or strike.
    stagger: Vec<f32>,
    /// Bullets in the magazine of a soldier, and seconds left to change it.
    ammo: Vec<u32>,
    reload: Vec<f32>,
    /// Nest that a resident of the hive guards, or `ROAMER`.
    home: Vec<u8>,
    boss: Vec<bool>,
    /// Rules of a map made in the editor.
    pub rules: Option<Rules>,
    /// Bosses that this wave still has to bring, and those killed so far.
    bosses: u32,
    pub bosses_down: u32,
    /// Hostiles strike what was built in their way.
    sieges: bool,
    /// What those of the chimera are doing.
    act: Vec<Act>,
    creep: Vec<Creep>,
    /// A place of rooms and thin walls: they only know what they see and hear, and the aliens use the
    /// ducts and the ceilings (`lurk.rs`).
    pub closed: bool,
    /// Ceilings everywhere: nobody climbs over a wall.
    vaulted: bool,
    /// What they did in the last update that shows.
    pub signs: Vec<Sign>,
    /// The heart has sacs left.
    shielded: bool,
    /// Render history stays with the slot, including after swap-removal.
    previous_creature: Vec<Cell<Option<(f32, CreatureInstance)>>>,
    /// Only the human riflemen need a CPU skeletal palette and foot memory.
    rifle_moves: Vec<Option<Box<Moves>>>,
    /// Of the species of LV-426, whatever the map.
    alien: Vec<bool>,
    /// Wounds, conditions and what it holds on to.
    flesh: Vec<flesh::Flesh>,
    /// What explosions tore apart, until the game shows it.
    pub torn: Vec<flesh::Torn>,
    /// The next one to be born is.
    hatch: bool,

    alive_cached: u32,
    /// Living hostiles that belong to a nest: they do not count for the waves.
    residents: u32,
    /// Large map with construction: waves leave time to build and come from one side.
    open: bool,
    wave_from: f32,
    /// Structures struck in the last update, and how hard.
    pub batter: Vec<(u16, f32)>,

    arm: Vec<WeaponKind>,
    post: Vec<Post>,
    mind: Vec<Mind>,
    /// What was heard since the last update. Only matters to those who look for somebody.
    pub noises: Vec<Noise>,
    /// What the player set for the senses of the hostiles.
    pub tuning: Tuning,
    /// Map darkness (`0.0` bright day .. `1.0` pitch dark) for AvP stealth/ambush weighting.
    pub dark: f32,
    /// Bitmask of prey indices currently reloading (`bit 0` = player, `1..` = allies) for reload-punish surges.
    pub prey_reloading: u32,
    /// Predatory acoustic telegraph `(world_pos, aggressive_shriek)` emitted on pack flanks, reload surges, or Alpha loss.
    pub pack_hiss: Option<(Vec3, bool)>,
    /// Cooldown preventing acoustic spam.
    hiss_cd: f32,
    /// Orders of the stalker, if there is one.
    pub stalk: Stalk,
    /// Fire reached the stalker since this was last read.
    pub scorched: bool,
    /// It died since the last reset.
    slain: bool,
    /// Somebody who suspected nothing was hit since this was last read.
    pub ambush: bool,
    /// Somebody hides from the hostiles in this frame.
    sly: bool,
    /// Somebody who hides has been found.
    pub alarmed: bool,
    /// Last place where everybody knew that the prey was.
    rumor: Vec2,
    clock: f32,
    /// Those who found somebody in this update.
    alarms: Vec<usize>,

    /// Body that the player drags or carries, and the one in the air with its speed.
    pub held: Option<bodies::Held>,
    flying: Option<(usize, Vec3)>,
    /// The one that flies has just hit somebody.
    stopped: bool,
    /// Feet of whoever drags the one that is held.
    hand: Vec3,
    /// Old bodies that stay at once.
    pub keep: usize,

    /// Alive ones with a post: waves do not wait for them.
    guards: u32,
    /// Only the first of the prey are hunted; the rest are shot at when in range.
    pub hunted: usize,
    pub haze: Vec<Haze>,

    pub map_id: MapId,
    pub grid: SpatialGrid,
    /// Middle of the grid: it moves with the player in BIG CITY and stays at 0 elsewhere.
    grid_at: Vec2,
    roams: bool,
    /// The map has buildings with floors.
    storeys: bool,
    /// Set when entries were added or removed outside `update`'s own rebuild.
    grid_stale: bool,
    pub wave: u32,
    pub kills: u32,
    pub spawn_timer: f32,
    pub to_spawn: u32,
    pub total_wave_zombies: u32,
    pub wave_pause: f32,
    /// Waves wait for an event of the map.
    pub hold: bool,
    /// A hostile that struck somebody in the last update.
    pub last_attack: Option<(ZombieKind, Vec2)>,
    /// Bullets fired in the last update.
    pub shots: Vec<EnemyShot>,
    /// Those whose death the last update noticed.
    pub fallen: Vec<Fallen>,
    /// Where a soldier began to reload, until it is heard.
    pub reloads: Vec<Vec2>,
    /// Grenades thrown in the last update, and seconds until anybody may throw the next one.
    pub throws: Vec<(Vec3, Vec3)>,
    /// Pressurized corrosive acid globs spat by Xenomorph Spitters in this update: `(mouth, target)`.
    pub acid_spits: Vec<(Vec3, Vec3)>,
    /// Heavy rubble/boulders hurled by Brutes and Tyrants in this update: `(hand, target)`.
    pub rock_throws: Vec<(Vec3, Vec3)>,
    toss: f32,
    /// Active `(hostile_idx, prey_idx)` pairs where a predator has pinned a victim to the ground.
    pub pins: Vec<(usize, usize)>,
    /// Where the wounded left blood, until somebody paints it.
    pub stains: Vec<(Vec3, Vec2)>,
    /// Macro Pack Tactical Director (attrition reorganization + Dead Space Ambush Director).
    pub director: TacticalDirector,
    /// Round-robin cursor & frame counter for staggered meso AI think budgets and LOD.
    think_cursor: usize,
    frame_tick: u32,
    /// Fixed-size urgent interrupt queue (zero alloc) for units just suppressed or hurt.
    urgent_think: [usize; 8],
    urgent_len: usize,
    /// Batched C17 AVX2 crowd separation buffers (zero per-frame allocs in steady state).
    pub crowd_mode: wiel_engine::physics::crowd::CrowdMode,
    crowd_scratch: wiel_engine::physics::crowd::CrowdScratch,
    crowd_active: Vec<u8>,
    crowd_sep_x: Vec<f32>,
    crowd_sep_z: Vec<f32>,
    crowd_push_x: Vec<f32>,
    crowd_push_z: Vec<f32>,
    crowd_pack: Vec<u32>,
}

/// What the director of the stalker orders.
#[derive(Copy, Clone, Debug, Default)]
pub struct Stalk {
    /// Where it goes while it has nothing better to follow.
    pub goal: Vec2,
    /// On its way out: it hunts nobody.
    pub blind: bool,
    pub heal: bool,
}

/// Mark of the stalker, in place of a nest. The waves do not count it.
const HUNTER: u8 = 253;
const HUNTER_HP: f32 = 1500.0;
/// Slower than a player who sprints, faster than one who runs.
const HUNTER_SPEED: f32 = 5.6;
/// Share of the speeds of `profile` that is left, so that a run stays ahead of what it did before.
const PACE: f32 = 0.76;
/// A rifleman on the way to cover sprints this much faster than it runs.
const HURRY: f32 = 1.55;
const HUNTER_DAMAGE: f32 = 36.0;
/// Seconds to heal completely while it is away.
const HUNTER_HEALS: f32 = 40.0;

/// Those left of a wave of the chimera that the next one does not wait for: its sacs go on brewing.
const STRAGGLERS: u32 = 3;
/// Mark of those who do not live in a nest.
const ROAMER: u8 = u8::MAX;
/// Out of a nest placed in the map editor: it hunts like a roamer, but no wave waits for it.
const STRAY: u8 = 252;
/// How much more a boss has than its kind: size, health and damage.
const BOSS: (f32, f32, f32) = (1.45, 6.0, 1.6);
/// Seconds to build before the first wave of an open map, and between the others.
const FIRST_WAVE: f32 = 80.0;
const NEXT_WAVE: f32 = 45.0;
const MAX_OPEN_WAVE: u32 = 110;
/// Distance at which a resident of the hive notices somebody.
const WAKE: f32 = 26.0;
/// Beyond this a hostile has lost the battle from sight.
const LOST: f32 = 190.0;

/// Picks from a list of (chance, kind) with `roll` in 0..1; what is left goes to `rest`.
fn pick(mut roll: f32, odds: &[(f32, ZombieKind)], rest: ZombieKind) -> ZombieKind {
    for &(chance, kind) in odds {
        if roll < chance {
            return kind;
        }
        roll -= chance;
    }
    rest
}

impl Default for ZombieManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ZombieManager {
    const CORPSE_LIFETIME: f32 = 2.6;
    const INITIAL_CAPACITY: usize = 256;

    pub fn new() -> Self {
        let cap = Self::INITIAL_CAPACITY;
        let mut mgr = Self {
            pos_x: Vec::with_capacity(cap),
            pos_z: Vec::with_capacity(cap),
            lift: Vec::with_capacity(cap),
            vel_x: Vec::with_capacity(cap),
            vel_z: Vec::with_capacity(cap),
            radius: Vec::with_capacity(cap),
            speed: Vec::with_capacity(cap),
            yaw: Vec::with_capacity(cap),
            hp: Vec::with_capacity(cap),
            max_hp: Vec::with_capacity(cap),
            death_timer: Vec::with_capacity(cap),

            kind: Vec::with_capacity(cap),
            damage: Vec::with_capacity(cap),
            scale: Vec::with_capacity(cap),
            tint_var: Vec::with_capacity(cap),
            walk_phase: Vec::with_capacity(cap),
            creature_gait: Vec::with_capacity(cap),
            hit_flash: Vec::with_capacity(cap),
            attack_cooldown: Vec::with_capacity(cap),
            hold_fire: Vec::with_capacity(cap),
            stagger: Vec::with_capacity(cap),
            ammo: Vec::with_capacity(cap),
            reload: Vec::with_capacity(cap),
            home: Vec::with_capacity(cap),
            boss: Vec::with_capacity(cap),
            rules: None,
            bosses: 0,
            bosses_down: 0,
            sieges: false,
            act: Vec::with_capacity(cap),
            creep: Vec::with_capacity(cap),
            closed: false,
            vaulted: false,
            signs: Vec::with_capacity(64),
            shielded: false,
            previous_creature: Vec::with_capacity(cap),
            rifle_moves: Vec::with_capacity(cap),
            alien: Vec::with_capacity(cap),
            flesh: Vec::with_capacity(cap),
            torn: Vec::with_capacity(48),
            hatch: false,
            reloads: Vec::with_capacity(64),
            throws: Vec::with_capacity(8),
            acid_spits: Vec::with_capacity(16),
            rock_throws: Vec::with_capacity(8),
            toss: 5.0,
            pins: Vec::with_capacity(32),
            stains: Vec::with_capacity(16),

            alive_cached: 0,
            residents: 0,
            open: false,
            wave_from: 0.0,
            batter: Vec::with_capacity(64),
            arm: Vec::with_capacity(cap),
            post: Vec::with_capacity(cap),
            mind: Vec::with_capacity(cap),
            noises: Vec::with_capacity(64),
            tuning: Tuning::default(),
            dark: 0.0,
            prey_reloading: 0,
            pack_hiss: None,
            hiss_cd: 0.0,
            stalk: Stalk::default(),
            scorched: false,
            slain: false,
            ambush: false,
            sly: false,
            alarmed: false,
            rumor: Vec2::ZERO,
            clock: 0.0,
            alarms: Vec::with_capacity(32),
            held: None,
            flying: None,
            stopped: false,
            hand: Vec3::ZERO,
            keep: bodies::MOST,

            guards: 0,
            hunted: usize::MAX,
            haze: Vec::with_capacity(16),

            map_id: MapId::EarthOutpost,
            grid: SpatialGrid::new(2.5),
            grid_at: Vec2::ZERO,
            roams: false,
            storeys: false,
            grid_stale: true,
            wave: 0,
            kills: 0,
            spawn_timer: 0.0,
            to_spawn: 0,
            total_wave_zombies: 0,
            wave_pause: 0.0,
            hold: false,
            last_attack: None,
            shots: Vec::with_capacity(32),
            fallen: Vec::with_capacity(32),
            director: TacticalDirector::default(),
            think_cursor: 0,
            frame_tick: 0,
            urgent_think: [0; 8],
            urgent_len: 0,
            crowd_mode: wiel_engine::physics::crowd::CrowdMode::Linear,
            crowd_scratch: wiel_engine::physics::crowd::CrowdScratch::with_capacity(cap),
            crowd_active: Vec::with_capacity(cap),
            crowd_sep_x: Vec::with_capacity(cap),
            crowd_sep_z: Vec::with_capacity(cap),
            crowd_push_x: Vec::with_capacity(cap),
            crowd_push_z: Vec::with_capacity(cap),
            crowd_pack: Vec::with_capacity(cap),
        };
        mgr.start_next_wave();
        mgr
    }

    pub fn set_map(&mut self, world: &World) {
        // The maps made in the editor borrow the hostiles of another one.
        self.map_id = world.made.as_ref().map_or(world.map_id, |m| m.plan.horde());
        self.rules = world.made.as_ref().map(|m| m.plan.rules());
        self.open = world.map_id.is_open();
        self.sieges = self.open || world.made.is_some();
        self.roams = world.city.is_some() || world.wide();
        self.storeys = world.town.is_some();
        self.closed = world.map_id == MapId::Hollow;
        self.vaulted = world.map_id == MapId::Vault;
        self.grid_at = Vec2::ZERO;
        self.grid = SpatialGrid::new(if self.open { 4.0 } else if self.roams { 2.5 } else { cell_for(world.arena_half_size, 2.5) });
        self.reset();
    }

    pub fn reset(&mut self) {
        self.pos_x.clear();
        self.pos_z.clear();
        self.lift.clear();
        self.vel_x.clear();
        self.vel_z.clear();
        self.radius.clear();
        self.speed.clear();
        self.yaw.clear();
        self.hp.clear();
        self.max_hp.clear();
        self.death_timer.clear();

        self.kind.clear();
        self.damage.clear();
        self.scale.clear();
        self.tint_var.clear();
        self.walk_phase.clear();
        self.creature_gait.clear();
        self.previous_creature.clear();
        self.rifle_moves.clear();
        self.hit_flash.clear();
        self.attack_cooldown.clear();
        self.hold_fire.clear();
        self.stagger.clear();
        self.ammo.clear();
        self.reload.clear();
        self.home.clear();
        self.boss.clear();
        (self.bosses, self.bosses_down) = (0, 0);
        self.act.clear();
        self.creep.clear();
        self.signs.clear();
        self.shielded = false;
        self.alien.clear();
        self.flesh.clear();
        self.torn.clear();
        self.residents = 0;
        self.batter.clear();
        self.arm.clear();
        self.post.clear();
        self.mind.clear();
        self.noises.clear();
        (self.sly, self.alarmed, self.ambush) = (false, false, false);
        (self.stalk, self.scorched, self.slain) = (Stalk::default(), false, false);
        self.reloads.clear();
        self.shots.clear();
        self.fallen.clear();
        self.haze.clear();
        self.pins.clear();
        self.director.reset();
        self.think_cursor = 0;
        self.urgent_len = 0;
        (self.held, self.flying) = (None, None);

        self.alive_cached = 0;
        self.guards = 0;
        self.hunted = usize::MAX;

        self.grid.clear();
        self.grid_stale = true;
        self.wave = 0;
        self.kills = 0;
        self.spawn_timer = 0.0;
        self.to_spawn = 0;
        self.total_wave_zombies = 0;
        self.wave_pause = 0.0;
        self.hold = false;
        if self.open {
            self.wave_pause = FIRST_WAVE;
        } else {
            self.start_next_wave();
        }
    }

    /// Seconds until the next wave of an open map, while nobody attacks.
    pub fn countdown(&self) -> Option<f32> {
        (self.open && !self.hold && self.to_spawn == 0 && self.alive_cached == self.residents && self.wave_pause > 0.0).then_some(self.wave_pause)
    }

    /// The player does not want to wait for the next wave.
    pub fn call_wave(&mut self) -> bool {
        let ready = self.countdown().is_some_and(|t| t > 1.0);
        if ready {
            self.wave_pause = 0.5;
        }
        ready
    }

    /// One of those who live in nest `home`.
    pub fn settle(&mut self, pos: Vec2, kind: ZombieKind, home: u8) {
        self.spawn_kind(pos, pos + Vec2::Y, kind, &mut crate::game::dice::dice());
        if let Some(h) = self.home.last_mut() {
            *h = home;
        }
        self.residents += 1;
    }

    /// `settle` for a creature of LV-426 on any map.
    pub fn settle_xeno(&mut self, pos: Vec2, kind: ZombieKind, home: u8) {
        self.hatch = true;
        self.settle(pos, kind, home);
        self.hatch = false;
    }

    /// Turns those that were just placed, in order.
    pub fn turn_residents(&mut self, yaws: &[f32]) {
        for (y, &to) in self.yaw.iter_mut().zip(yaws) {
            *y = to;
        }
    }

    /// Map whose species hostile `i` belongs to.
    #[inline]
    pub fn kin(&self, i: usize) -> MapId {
        if self.alien[i] { MapId::AlienHive } else { self.map_id }
    }

    /// Sends nest `home` to sleep: whoever is alive goes to `out`, and the bodies vanish.
    pub fn retire(&mut self, home: u8, mut out: impl FnMut(ZombieKind)) {
        let mut i = 0;
        while i < self.home.len() {
            if self.home[i] == home {
                if self.fights(i) {
                    out(self.kind[i]);
                }
                self.swap_remove_zombie(i);
            } else {
                i += 1;
            }
        }
        self.grid_stale = true;
    }

    pub fn any_alive(&self, kind: ZombieKind) -> bool {
        (0..self.kind.len()).any(|i| self.kind[i] == kind && self.fights(i))
    }

    /// Share of its health that the first living one of a kind has left, and where it is.
    pub fn health_of(&self, kind: ZombieKind) -> Option<(f32, Vec2)> {
        let i = (0..self.kind.len()).find(|&i| self.kind[i] == kind && self.fights(i))?;
        Some((self.hp[i] / self.max_hp[i].max(1.0), self.position(i)))
    }

    pub fn count_of(&self, kind: ZombieKind) -> usize {
        (0..self.kind.len()).filter(|&i| self.kind[i] == kind && self.fights(i)).count()
    }

    /// Kills everyone of a kind.
    pub fn slay(&mut self, kind: ZombieKind) {
        self.shielded &= kind != ZombieKind::Sac;
        for i in 0..self.kind.len() {
            if self.kind[i] == kind && self.death_timer[i] < 0.0 {
                self.hurt(i, f32::MAX);
            }
        }
    }

    /// Where the living number `n` of a kind is.
    pub fn place_of(&self, kind: ZombieKind, n: usize) -> Option<Vec2> {
        (0..self.kind.len()).filter(|&i| self.kind[i] == kind && self.fights(i)).nth(n).map(|i| self.position(i))
    }

    /// Removes whoever has no nest, and what was left of their wave.
    pub fn clear_wild(&mut self) {
        self.retire(ROAMER, |_| {});
        self.to_spawn = 0;
    }

    /// The living of a kind take `times` as much.
    pub fn multiply_health(&mut self, kind: ZombieKind, times: f32) {
        for i in (0..self.kind.len()).filter(|&i| self.kind[i] == kind && self.death_timer[i] < 0.0) {
            self.hp[i] *= times;
            self.max_hp[i] *= times;
        }
    }

    /// Removes whoever came out of a nest to hunt.
    pub fn clear_strays(&mut self) {
        self.retire(STRAY, |_| {});
    }

    /// The living stalker.
    pub fn hunter(&self) -> Option<usize> {
        self.home.iter().zip(&self.death_timer).position(|(h, d)| *h == HUNTER && *d < 0.0)
    }

    pub fn hunter_fell(&self) -> bool {
        self.slain
    }

    pub fn release_hunter(&mut self, at: Vec2, facing: Vec2) {
        self.settle_xeno(at, ZombieKind::Warrior, HUNTER);
        let i = self.kind.len() - 1;
        (self.hp[i], self.max_hp[i], self.speed[i], self.damage[i], self.scale[i]) = (HUNTER_HP, HUNTER_HP, HUNTER_SPEED, HUNTER_DAMAGE, 1.30);
        self.yaw[i] = (facing - at).x.atan2((facing - at).y);
        self.stalk = Stalk { goal: at, ..Stalk::default() };
    }

    pub fn move_hunter(&mut self, at: Vec2) {
        if let Some(i) = self.hunter() {
            (self.pos_x[i], self.pos_z[i]) = at.into();
            self.grid_stale = true;
        }
    }

    pub fn dismiss_hunter(&mut self) {
        self.retire(HUNTER, |_| {});
    }

    /// Share of the health of hostile `i`.
    pub fn health(&self, i: usize) -> f32 {
        self.hp[i] / self.max_hp[i].max(0.01)
    }

    /// Whether hostile `i` only knows what it sees and hears: all of them in stealth, the stalker always.
    fn seeks(&self, i: usize) -> bool {
        self.sly || self.home[i] == HUNTER
    }

    /// Living residents of nest `home`.
    pub fn at_home(&self, home: u8) -> usize {
        (0..self.home.len()).filter(|&i| self.home[i] == home && self.fights(i)).count()
    }

    /// Barbed wire: slows and cuts whoever is inside a box turned by `yaw`. Returns how many died.
    pub fn snag(&mut self, at: Vec2, half: Vec2, yaw: f32, damage: f32) -> u32 {
        let (sin, cos) = yaw.sin_cos();
        let mut dead = 0;
        for i in 0..self.death_timer.len() {
            let d = self.position(i) - at;
            if self.death_timer[i] >= 0.0 || d.length_squared() > 16.0 {
                continue;
            }
            let local = Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos).abs();
            if local.x < half.x + self.radius[i] * 0.5 && local.y < half.y + self.radius[i] * 0.5 {
                let hold = if self.kind[i].is_heavy() { 0.93 } else { 0.80 };
                self.vel_x[i] *= hold;
                self.vel_z[i] *= hold;
                dead += self.hurt(i, damage) as u32;
            }
        }
        dead
    }

    #[inline]
    fn swap_remove_zombie(&mut self, idx: usize) {
        if self.fights(idx) {
            self.alive_cached = self.alive_cached.saturating_sub(1);
            self.residents -= (self.home[idx] != ROAMER) as u32;
        }
        self.follow_bodies(idx);
        self.home.swap_remove(idx);
        self.boss.swap_remove(idx);
        self.act.swap_remove(idx);
        self.creep.swap_remove(idx);
        self.alien.swap_remove(idx);
        self.flesh.swap_remove(idx);
        self.pos_x.swap_remove(idx);
        self.pos_z.swap_remove(idx);
        self.lift.swap_remove(idx);
        self.vel_x.swap_remove(idx);
        self.vel_z.swap_remove(idx);
        self.radius.swap_remove(idx);
        self.speed.swap_remove(idx);
        self.yaw.swap_remove(idx);
        self.hp.swap_remove(idx);
        self.max_hp.swap_remove(idx);
        self.death_timer.swap_remove(idx);

        self.kind.swap_remove(idx);
        self.damage.swap_remove(idx);
        self.scale.swap_remove(idx);
        self.tint_var.swap_remove(idx);
        self.walk_phase.swap_remove(idx);
        self.creature_gait.swap_remove(idx);
        self.previous_creature.swap_remove(idx);
        self.rifle_moves.swap_remove(idx);
        self.hit_flash.swap_remove(idx);
        self.attack_cooldown.swap_remove(idx);
        self.hold_fire.swap_remove(idx);
        self.stagger.swap_remove(idx);
        self.ammo.swap_remove(idx);
        self.reload.swap_remove(idx);
        self.arm.swap_remove(idx);
        self.post.swap_remove(idx);
        self.mind.swap_remove(idx);
    }

    #[inline]
    pub fn alive_count(&self) -> u32 {
        self.alive_cached
    }

    #[inline]
    pub fn remaining_in_wave(&self) -> u32 {
        self.alive_count().saturating_sub(self.guards + self.residents) + self.to_spawn
    }

    /// Zero-allocation iterator helper invoking `f(head_world_pos, hp_ratio)` for every
    /// alive zombie that has taken damage.
    #[inline]
    #[cfg(test)]
    pub fn burning_at(&self, i: usize) -> bool {
        self.flesh.get(i).is_some_and(|f| f.harm.status.burning())
    }

    #[cfg(test)]
    pub fn for_each_damaged(&self, mut f: impl FnMut(Vec3, f32)) {
        let len = self.death_timer.len();
        for i in 0..len {
            if !self.fights(i) || self.hidden(i) || !self.known(i) {
                continue;
            }
            let max_hp = self.max_hp[i];
            let hp = self.hp[i];
            if hp >= max_hp - 0.1 {
                continue;
            }
            let h = profile(self.kin(i), self.kind[i]).head_h;
            let head_pos = self.feet(i) + Vec3::Y * h;
            let hp_ratio = (hp / max_hp.max(0.001)).clamp(0.0, 1.0);
            f(head_pos, hp_ratio);
        }
    }

    /// Damaged visible hostiles with their slot index and heavy-target flag for ghost-HP bars.
    pub fn for_each_damaged_hud(&self, mut f: impl FnMut(usize, Vec3, f32, bool)) {
        let len = self.death_timer.len();
        for i in 0..len {
            if !self.fights(i) || self.hidden(i) || !self.known(i) {
                continue;
            }
            let max_hp = self.max_hp[i];
            let hp = self.hp[i];
            if hp >= max_hp - 0.1 {
                continue;
            }
            let h = profile(self.kin(i), self.kind[i]).head_h;
            let head_pos = self.feet(i) + Vec3::Y * h;
            let hp_ratio = (hp / max_hp.max(0.001)).clamp(0.0, 1.0);
            f(i, head_pos, hp_ratio, max_hp >= 180.0);
        }
    }

    /// Visible fighting hostiles currently suppressed or pinned by gunfire (`0.42..=1.0`).
    pub fn for_each_suppressed(&self, mut f: impl FnMut(Vec3, f32)) {
        let len = self.death_timer.len();
        for i in 0..len {
            if !self.fights(i) || self.hidden(i) || !self.known(i) {
                continue;
            }
            let sup = self.mind[i].suppressed;
            if sup < 0.42 {
                continue;
            }
            let h = profile(self.kin(i), self.kind[i]).head_h;
            f(self.feet(i) + Vec3::Y * (h + 0.34), sup.clamp(0.0, 1.0));
        }
    }

    fn wave_size(wave: u32) -> u32 {
        match wave {
            0 => 12,
            1 => 12,
            2 => 24,
            3 => 40,
            4 => 65,
            5 => 95,
            6 => 130,
            w => 130 + (w - 6) * 40,
        }
    }

    fn start_next_wave(&mut self) {
        self.wave += 1;
        // Fewer on the open maps, where there are heavier ones among them.
        let count = if let Some(rules) = &self.rules {
            self.bosses = rules.boss_in(self.wave) as u32;
            rules.count(self.wave) + self.bosses
        } else if self.open {
            (6 + self.wave * 8).min(MAX_OPEN_WAVE)
        } else if self.map_id == MapId::Chimera {
            // The biomass that the chimera has absorbed adds more: `chimera.rs`.
            (9 + self.wave * 6).min(66)
        } else {
            Self::wave_size(self.wave)
        };
        self.wave_from = crate::game::dice::dice().gen_range(0.0..std::f32::consts::TAU);
        self.to_spawn = count;
        self.total_wave_zombies = count;
        self.spawn_timer = 0.25;
        self.wave_pause = 0.0;
    }

    /// Debug console: spawns `n` extra hostiles of the current wave mix at the arena edge.
    pub fn debug_spawn(&mut self, n: u32, world: &World, player_pos: Vec2) {
        for _ in 0..n {
            self.spawn_one(world, player_pos);
        }
    }

    /// Puts everybody somewhere, since they appear at random.
    #[cfg(test)]
    pub fn gather(&mut self, at: impl Fn(usize) -> Vec2) {
        for i in 0..self.pos_x.len() {
            (self.pos_x[i], self.pos_z[i]) = at(i).into();
        }
    }

    /// Which of the living is the first one of a kind, by its name in the code.
    pub fn living_of(&self, name: &str) -> Option<usize> {
        let mut living = self.kind.iter().zip(&self.death_timer).filter(|(_, t)| **t < 0.0);
        living.position(|(k, _)| format!("{k:?}").eq_ignore_ascii_case(name))
    }

    /// One that faces `player` and takes many hits, to try them on it.
    pub fn pose_as_target(&mut self, at: Vec2, player: Vec2, kind: ZombieKind, alien: bool) {
        self.hatch = alien;
        if kind == ZombieKind::Soldier { self.add_soldier(at, player) } else { self.add(at, player, kind) }
        self.hatch = false;
        let i = self.kind.len() - 1;
        self.yaw[i] = (player.x - at.x).atan2(player.y - at.y);
        self.hp[i] *= 10.0;
        self.max_hp[i] *= 10.0;
    }

    /// Frame a live hostile in its own forward/right basis, even on sloping terrain.
    pub fn portrait(&self, index: usize) -> Option<(Vec3, Vec3)> {
        let i = self.death_timer.iter().enumerate().filter(|(_, t)| **t < 0.0).nth(index)?.0;
        let (sin, cos) = self.yaw[i].sin_cos();
        let fwd = Vec3::new(sin, 0.0, cos);
        let right = Vec3::new(cos, 0.0, -sin);
        let scale = self.scale[i];
        let runner = self.kind[i].is_xeno(self.kin(i)) && self.kind[i] == ZombieKind::Runner;
        let beast = self.kind[i].beast().is_some();
        let head = profile(self.kin(i), self.kind[i]).head_h;
        let height = if runner { 0.61 } else if beast { head * 0.55 } else { 1.04 };
        let reach = if beast { (head / 1.9).max(1.0) } else { 1.0 };
        let target = self.feet(i) + Vec3::Y * height * scale;
        Some((target + (fwd * 2.05 + right * 1.16 + Vec3::Y * 0.38) * scale * reach, target))
    }

    /// One of the enemies of `custom::rules`, at `pos`.
    fn spawn_foe(&mut self, k: usize, boss: bool, pos: Vec2, player_pos: Vec2) {
        let foe = &FOES[k];
        self.hatch = foe.xeno;
        self.spawn_kind(pos, player_pos, foe.kind, &mut crate::game::dice::dice());
        self.hatch = false;
        if boss {
            let i = self.kind.len() - 1;
            self.boss[i] = true;
            self.scale[i] *= BOSS.0;
            self.radius[i] *= BOSS.0;
            self.max_hp[i] *= BOSS.1;
            self.hp[i] = self.max_hp[i];
            self.damage[i] *= BOSS.2;
        }
    }

    /// One more out of a nest of the map editor.
    pub fn hatch_stray(&mut self, pos: Vec2, player_pos: Vec2, kind: ZombieKind) {
        self.spawn_kind(pos, player_pos, kind, &mut crate::game::dice::dice());
        if let Some(h) = self.home.last_mut() {
            *h = STRAY;
        }
        self.residents += 1;
    }

    /// The same with a creature of LV-426, on any map.
    pub fn hatch_xeno(&mut self, pos: Vec2, player_pos: Vec2, kind: ZombieKind) {
        self.hatch = true;
        self.hatch_stray(pos, player_pos, kind);
        self.hatch = false;
    }

    /// Living hostiles that came out of a nest to hunt.
    pub fn strays(&self) -> usize {
        self.at_home(STRAY)
    }

    /// The last one that was placed has `share` of its health.
    pub fn toughen_last(&mut self, share: f32) {
        if let Some((hp, most)) = self.hp.last_mut().zip(self.max_hp.last_mut()) {
            *most *= share;
            *hp = *most;
        }
    }

    /// Whether nobody of wave `wave` is left.
    pub fn cleared(&self, wave: u32) -> bool {
        self.wave > wave || self.wave == wave && self.to_spawn == 0 && self.alive_cached <= self.guards + self.residents
    }

    fn spawn_one(&mut self, world: &World, player_pos: Vec2) {
        let mut rng = crate::game::dice::dice();
        let mut pos = if self.map_id == MapId::Refinery {
            // The first wave comes out of the containers; later ones also over the crater rim.
            let n = if self.wave == 1 { crate::game::world::refinery::BREACHES } else { world.spawn_points.len() };
            world.spawn_points[rng.gen_range(0..n)] + Vec2::new(rng.gen_range(-0.7..0.7), rng.gen_range(-0.7..0.7))
        } else if self.open {
            self.far_spot(world, player_pos, &mut rng)
        } else if world.city.is_some() {
            // A couple of blocks away, wherever the player is, on the nearest street
            let away = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * rng.gen_range(45.0..70.0);
            crate::game::world::bigcity::to_street(player_pos + away) + Vec2::new(rng.gen_range(-2.0..2.0), rng.gen_range(-2.0..2.0))
        } else if world.spawn_points.is_empty() {
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            let dist = world.arena_half_size * rng.gen_range(0.77..0.93);
            Vec2::new(angle.cos() * dist, angle.sin() * dist)
        } else {
            // Prefer entry points away from the player (on big maps, at walking distance), jittered across the street width.
            let n = world.spawn_points.len();
            let mut best = world.spawn_points[rng.gen_range(0..n)];
            let big = world.arena_half_size > 60.0;
            let score = |p: Vec2| {
                let d = p.distance(player_pos);
                if big { -(d - 56.0).abs() } else { d }
            };
            // On PROVING GROUND each side sends its own kind: both, wherever the player is.
            for _ in 0..if world.made.is_some() { 48 } else if big { 5 } else if self.map_id == MapId::ProvingGround { 0 } else { 2 } {
                let cand = world.spawn_points[rng.gen_range(0..n)];
                if score(cand) > score(best) {
                    best = cand;
                }
            }
            let lateral = Vec2::new(best.y, best.x).normalize_or(Vec2::X);
            best + lateral * rng.gen_range(-6.0..6.0) - best.normalize_or(Vec2::Y) * rng.gen_range(0.0..4.0)
        };

        // Make sure we never pop directly on top of the player if they camp the edge.
        if world.spawn_points.is_empty() && (pos - player_pos).length() < 20.0 {
            let away = (pos - player_pos).normalize_or(Vec2::X);
            pos = player_pos + away * 32.0;
        }
        pos = world.resolve_circle(pos, 0.75);
        if let Some(rules) = self.rules.filter(|r| r.own_mix || self.bosses > 0) {
            let boss = self.bosses > 0;
            self.bosses -= boss as u32;
            let k = if boss { rules.boss(rng.gen()) } else { rules.pick(self.wave, rng.gen()) };
            return self.spawn_foe(k, boss, pos, player_pos);
        }

        let kind = match self.map_id {
            // The dead of the ghost town, raiders with rifles, and what lives under the sand.
            MapId::Desert => {
                let w = self.wave as f32;
                let raider = if self.wave >= 3 { (0.10 + 0.02 * w).min(0.24) } else { 0.0 };
                let worm = if self.wave >= 4 { (0.02 + 0.006 * w).min(0.07) } else { 0.0 };
                let brute = if self.wave >= 3 { (0.03 + 0.015 * w).min(0.14) } else { 0.0 };
                let scarab = if self.wave >= 2 { 0.20 } else { 0.0 };
                pick(rng.gen(), &[(raider, ZombieKind::Soldier), (worm, ZombieKind::Worm), (brute, ZombieKind::Brute), (scarab, ZombieKind::Scarab), (0.24, ZombieKind::Runner)], ZombieKind::Shambler)
            }
            MapId::Terraformation | MapId::HiveWorld => {
                let w = self.wave as f32;
                let tyrant = if self.wave >= 5 { (0.012 * (w - 3.0)).min(0.06) } else { 0.0 };
                let worm = if self.wave >= 4 { (0.02 + 0.006 * w).min(0.07) } else { 0.0 };
                let brute = if self.wave >= 3 { (0.03 + 0.01 * w).min(0.10) } else { 0.0 };
                let mantis = if self.wave >= 2 { (0.06 + 0.025 * w).min(0.22) } else { 0.0 };
                pick(rng.gen(), &[(tyrant, ZombieKind::Tyrant), (worm, ZombieKind::Worm), (brute, ZombieKind::Brute), (mantis, ZombieKind::Mantis), (0.30, ZombieKind::Scarab), (0.12, ZombieKind::Warrior), (0.12, ZombieKind::Runner)], ZombieKind::Shambler)
            }
            MapId::AlienHive | MapId::XenomorphPrime => match self.wave {
                // Immediately showcase Drones, Warriors, 4-legged Runners, and Acid Spitters on Wave 1!
                1 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.30 {
                        ZombieKind::Shambler
                    } else if roll < 0.56 {
                        ZombieKind::Warrior
                    } else if roll < 0.82 {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Spitter
                    }
                }
                // Introduce giant Praetorians by Wave 2.
                2 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.14 {
                        ZombieKind::Brute
                    } else if roll < 0.36 {
                        ZombieKind::Warrior
                    } else if roll < 0.62 {
                        ZombieKind::Runner
                    } else if roll < 0.80 {
                        ZombieKind::Spitter
                    } else {
                        ZombieKind::Shambler
                    }
                }
                _ => {
                    let brute_chance = (0.14 + (self.wave as f32 - 2.0) * 0.025).min(0.24);
                    let warrior_chance = 0.24;
                    let runner_chance = (0.26 + (self.wave as f32 - 2.0) * 0.015).min(0.32);
                    let spitter_chance = 0.18;
                    let roll: f32 = rng.gen();
                    if roll < brute_chance {
                        ZombieKind::Brute
                    } else if roll < brute_chance + warrior_chance {
                        ZombieKind::Warrior
                    } else if roll < brute_chance + warrior_chance + runner_chance {
                        ZombieKind::Runner
                    } else if roll < brute_chance + warrior_chance + runner_chance + spitter_chance {
                        ZombieKind::Spitter
                    } else {
                        ZombieKind::Shambler
                    }
                }
            },
            MapId::Blackstorm => {
                // The machines evolve: humanoids, war frames, hunter-seekers, siege walkers.
                let w = self.wave as f32;
                let (walker, sentinel, jugg) = match self.wave {
                    1 => (0.0, 0.0, 0.0),
                    2 => (0.0, 0.0, 0.25),
                    3 => (0.0, 0.45, 0.25),
                    4 => (0.08, 0.55, 0.25),
                    _ => ((0.12 + (w - 5.0) * 0.02).min(0.18), 0.58, 0.22),
                };
                let roll: f32 = rng.gen();
                if roll < walker {
                    ZombieKind::Walker
                } else if roll < walker + sentinel {
                    ZombieKind::Sentinel
                } else if roll < walker + sentinel + jugg {
                    ZombieKind::Juggernaut
                } else {
                    ZombieKind::Android
                }
            }
            MapId::NeonCity => {
                // Zombies first, then raptor packs, land squids and finally the rex.
                let w = self.wave as f32;
                let rex = if self.wave >= 4 { (0.06 + (w - 4.0) * 0.02).min(0.14) } else { 0.0 };
                let squid = if self.wave >= 3 { (0.12 + (w - 3.0) * 0.02).min(0.2) } else { 0.0 };
                let raptor = if self.wave >= 2 { (0.22 + (w - 2.0) * 0.02).min(0.3) } else { 0.0 };
                let runner = 0.28;
                let roll: f32 = rng.gen();
                if roll < rex {
                    ZombieKind::Rex
                } else if roll < rex + squid {
                    ZombieKind::Squid
                } else if roll < rex + squid + raptor {
                    ZombieKind::Raptor
                } else if roll < rex + squid + raptor + runner {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            // Contaminated staff first, then what grew in the containers.
            MapId::Refinery => {
                let w = self.wave as f32;
                let brute = if self.wave >= 3 { (0.06 + 0.02 * w).min(0.18) } else { 0.0 };
                let (warrior, runner) = ((0.08 + 0.06 * w).min(0.30), (0.12 + 0.05 * w).min(0.30));
                let roll: f32 = rng.gen();
                if roll < brute {
                    ZombieKind::Brute
                } else if roll < brute + warrior {
                    ZombieKind::Warrior
                } else if roll < brute + warrior + runner {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            // Raptor packs, then the rex.
            MapId::Jungle => {
                let rex = match self.wave {
                    1 => 0.0,
                    w => (0.03 + 0.025 * (w as f32 - 1.0)).min(0.14),
                };
                if rng.gen::<f32>() < rex { ZombieKind::Rex } else { ZombieKind::Raptor }
            }
            // The frozen crew, then the thing they dug up.
            MapId::Antarctica => {
                let w = self.wave as f32;
                let squid = if self.wave >= 2 { (0.05 + 0.025 * w).min(0.18) } else { 0.0 };
                let brute = if self.wave >= 3 { (0.04 + 0.02 * w).min(0.16) } else { 0.0 };
                let runner = (0.12 + 0.06 * w).min(0.38);
                let roll: f32 = rng.gen();
                if roll < squid {
                    ZombieKind::Squid
                } else if roll < squid + brute {
                    ZombieKind::Brute
                } else if roll < squid + brute + runner {
                    ZombieKind::Runner
                } else {
                    ZombieKind::Shambler
                }
            }
            // Infected neighbors, aliens that leap and, later, soldiers.
            MapId::Amoeba | MapId::Devonian => ZombieKind::Shambler,
            MapId::SnowTown => {
                let w = self.wave as f32;
                let alien = if self.wave >= 2 { (0.08 + 0.03 * w).min(0.26) } else { 0.0 };
                self.hatch = rng.gen::<f32>() < alien;
                if self.hatch {
                    pick(rng.gen(), &[(0.25, ZombieKind::Warrior)], ZombieKind::Runner)
                } else {
                    let soldier = if self.wave >= 3 { (0.06 + 0.02 * w).min(0.20) } else { 0.0 };
                    pick(rng.gen(), &[(soldier, ZombieKind::Soldier), ((0.03 * w).min(0.14), ZombieKind::Brute), ((0.10 * w).min(0.32), ZombieKind::Runner)], ZombieKind::Shambler)
                }
            }
            MapId::Fortress | MapId::Normandy | MapId::Siege => ZombieKind::Soldier,
            MapId::Hollow | MapId::Vault => {
                self.hatch = true;
                ZombieKind::Runner
            }
            // Infected from one side, aliens from the other.
            MapId::Leo => ZombieKind::Soldier,
            MapId::ProvingGround => {
                let w = self.wave as f32;
                self.hatch = pos.y < 0.0;
                if self.hatch {
                    pick(rng.gen(), &[((0.05 * w).min(0.25), ZombieKind::Warrior), (0.45, ZombieKind::Runner)], ZombieKind::Shambler)
                } else {
                    pick(rng.gen(), &[((0.03 * w).min(0.14), ZombieKind::Brute), ((0.10 * w).min(0.35), ZombieKind::Runner)], ZombieKind::Shambler)
                }
            }
            // Infected people first, then what the chimera makes with them.
            MapId::Chimera => {
                let w = self.wave as f32;
                let worm = if self.wave >= 2 { (0.02 + 0.012 * w).min(0.08) } else { 0.0 };
                let sower = (0.04 + 0.02 * w).min(0.13);
                let harpy = (0.06 + 0.04 * w).min(0.22);
                pick(rng.gen(), &[(worm, ZombieKind::Worm), (sower, ZombieKind::Sower), (harpy, ZombieKind::Harpy), (0.28, ZombieKind::Amalgam), (0.18, ZombieKind::Runner)], ZombieKind::Shambler)
            }
            MapId::EarthOutpost | MapId::StationTest | MapId::WallStreet | MapId::BigCity | MapId::EmptyCity | MapId::Town | MapId::Carrier | MapId::PhysicsLab | MapId::WaterLab | MapId::GraphicsLab | MapId::EffectsLab | MapId::AnimLab | MapId::ModelLab | MapId::ModelShowcase | MapId::TextureLab | MapId::AirfieldRange | MapId::Custom => match self.wave {
                1 => ZombieKind::Shambler,
                2 => {
                    if rng.gen_bool(0.28) {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
                3 => {
                    let roll: f32 = rng.gen();
                    if roll < 0.12 {
                        ZombieKind::Brute
                    } else if roll < 0.42 {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
                _ => {
                    let brute_chance = (0.12 + (self.wave as f32 - 3.0) * 0.025).min(0.22);
                    let runner_chance = (0.30 + (self.wave as f32 - 3.0) * 0.02).min(0.38);
                    let roll: f32 = rng.gen();
                    if roll < brute_chance {
                        ZombieKind::Brute
                    } else if roll < brute_chance + runner_chance {
                        ZombieKind::Runner
                    } else {
                        ZombieKind::Shambler
                    }
                }
            },
        };

        self.spawn_kind(pos, player_pos, kind, &mut rng);
        self.hatch = false;
    }

    /// Sandbox lineup on the open approach to the player. Use the normal instance path.
    pub fn lineup(&mut self, player: Vec2) {
        use rand::{SeedableRng, rngs::StdRng};
        let mut rng = StdRng::seed_from_u64(426);
        let kinds: &[ZombieKind] = match self.map_id {
            MapId::NeonCity => &[ZombieKind::Shambler, ZombieKind::Raptor, ZombieKind::Squid, ZombieKind::Rex],
            MapId::Blackstorm => &[ZombieKind::Android, ZombieKind::Juggernaut, ZombieKind::Sentinel, ZombieKind::Walker],
            MapId::Jungle => &[ZombieKind::Raptor, ZombieKind::Raptor, ZombieKind::Raptor, ZombieKind::Rex],
            MapId::Antarctica => &[ZombieKind::Shambler, ZombieKind::Runner, ZombieKind::Brute, ZombieKind::Squid],
            MapId::Fortress | MapId::Normandy => &[ZombieKind::Soldier; 4],
            MapId::Desert => &[ZombieKind::Shambler, ZombieKind::Scarab, ZombieKind::Worm, ZombieKind::Soldier],
            MapId::Terraformation | MapId::HiveWorld => &[ZombieKind::Scarab, ZombieKind::Mantis, ZombieKind::Worm, ZombieKind::Tyrant, ZombieKind::Queen],
            MapId::Chimera => &[ZombieKind::Amalgam, ZombieKind::Sower, ZombieKind::Harpy, ZombieKind::Lurker, ZombieKind::Sac, ZombieKind::Heart],
            _ => &[ZombieKind::Shambler, ZombieKind::Runner, ZombieKind::Brute, ZombieKind::Warrior],
        };
        let spacing = match self.map_id {
            MapId::NeonCity => 5.0,
            MapId::Jungle => 4.5,
            MapId::Antarctica => 4.0,
            MapId::Chimera => 5.0,
            MapId::Blackstorm => 6.0,
            MapId::Terraformation | MapId::HiveWorld => 5.5,
            _ => 3.0,
        };
        for (i, &kind) in kinds.iter().enumerate() {
            let pos = player + Vec2::new((i as f32 - 1.5) * spacing, 6.0);
            self.spawn_kind(pos, player, kind, &mut rng);
        }
    }

    /// Free ground out of sight, on the side that this wave comes from.
    fn far_spot(&self, world: &World, player: Vec2, rng: &mut impl Rng) -> Vec2 {
        let limit = world.arena_half_size - 6.0;
        let mut pos = player;
        for k in 0..10 {
            let turn = self.wave_from + rng.gen_range(-0.55..0.55) + k as f32 * 0.35;
            pos = (player + Vec2::from_angle(turn) * rng.gen_range(62.0..104.0)).clamp(Vec2::splat(-limit), Vec2::splat(limit));
            if pos.distance(player) > 45.0 && world.resolve_circle(pos, 1.6).distance_squared(pos) < 1e-4 && !world.in_hive(pos) {
                break;
            }
        }
        pos
    }

    fn spawn_kind(&mut self, pos: Vec2, player_pos: Vec2, kind: ZombieKind, rng: &mut impl Rng) {
        let (tough, fierce) = self.rules.map_or((1.0, 1.0), |r| (r.health, r.damage));
        let hp_scale = (1.0 + (self.wave.saturating_sub(1) as f32) * 0.08) * tough;
        let pr = profile(if self.hatch { MapId::AlienHive } else { self.map_id }, kind);
        let (hp, speed, radius, damage, scale) = (
            pr.hp * hp_scale,
            rng.gen_range(pr.speed.0..pr.speed.1) * if kind == ZombieKind::Soldier { 1.0 } else { PACE },
            pr.radius,
            pr.damage * fierce,
            rng.gen_range(pr.scale.0..pr.scale.1),
        );

        let to_player = (player_pos - pos).normalize_or(Vec2::Y);
        self.pos_x.push(pos.x);
        self.pos_z.push(pos.y);
        self.lift.push(self.first_lift(kind, pos, scale));
        self.vel_x.push(0.0);
        self.vel_z.push(0.0);
        self.radius.push(radius);
        self.speed.push(speed);
        self.yaw.push(to_player.x.atan2(to_player.y));
        self.hp.push(hp);
        self.max_hp.push(hp);
        self.death_timer.push(-1.0);

        self.kind.push(kind);
        self.damage.push(damage);
        self.scale.push(scale);
        self.tint_var.push(rng.gen_range(0.86..1.14));
        let initial_phase = rng.gen_range(0.0..std::f32::consts::TAU);
        self.walk_phase.push(initial_phase);
        self.creature_gait.push(super::creature_gait::CreatureGait::new(pos, initial_phase));
        self.previous_creature.push(Cell::new(None));
        self.rifle_moves.push((kind == ZombieKind::Soldier).then(|| Box::new(Moves::default())));
        self.hit_flash.push(0.0);
        self.attack_cooldown.push(rng.gen_range(0.0..0.3));
        self.hold_fire.push(0.0);
        self.stagger.push(0.0);
        let arm = if self.map_id != MapId::Normandy {
            WeaponKind::AssaultRifle
        } else if rng.gen_bool(0.62) {
            WeaponKind::Kar98
        } else {
            WeaponKind::Mp40
        };
        // Not all of them run out at once.
        let mag = drill(arm).mag;
        self.ammo.push(rng.gen_range(mag.div_ceil(3)..=mag));
        self.reload.push(0.0);
        self.home.push(ROAMER);
        self.boss.push(false);
        self.act.push(Act::default());
        self.creep.push(Creep::default());
        self.alien.push(self.hatch);
        self.flesh.push(flesh::Flesh::default());
        self.arm.push(arm);
        self.post.push(Post::Free);
        // Out of step, so that they do not all look in the same frame; seek cover immediately on contact.
        let pack_id = (self.mind.len() % crate::game::director::PACKS) as u8;
        let flank_side = match self.mind.len() % 5 {
            0 => 0,
            1 | 3 => -1,
            _ => 1,
        };
        self.mind.push(Mind {
            look: rng.gen_range(0.0..LOOK),
            nook_time: 0.0,
            leap_look: rng.gen_range(0.0..0.6),
            toss: rng.gen_range(6.0..18.0),
            pack_id,
            flank_side,
            ..Mind::default()
        });

        self.alive_cached += 1;
        self.grid_stale = true;
    }

    /// A rifleman that fights on its own.
    pub fn add_soldier(&mut self, pos: Vec2, facing: Vec2) {
        self.spawn_kind(pos, facing, ZombieKind::Soldier, &mut crate::game::dice::dice());
    }

    /// A body gets up as one of the infected. Whoever was `trained` runs.
    pub fn rise(&mut self, at: Vec2, lift: f32, trained: bool) {
        let kind = if trained && ZombieKind::Runner.infects(self.map_id) { ZombieKind::Runner } else { ZombieKind::Shambler };
        self.spawn_kind(at, at + Vec2::Y, kind, &mut crate::game::dice::dice());
        let i = self.kind.len() - 1;
        (self.lift[i], self.stagger[i]) = (if self.storeys { lift } else { 0.0 }, 1.1);
    }

    /// Puts a soldier at its post.
    pub fn station(&mut self, pos: Vec2, yaw: f32, arm: WeaponKind, post: Post) {
        let mut rng = crate::game::dice::dice();
        self.spawn_kind(pos, pos + Vec2::new(yaw.sin(), yaw.cos()), ZombieKind::Soldier, &mut rng);
        let i = self.kind.len() - 1;
        (self.arm[i], self.post[i], self.ammo[i]) = (arm, post, drill(arm).mag);
        self.attack_cooldown[i] = rng.gen_range(0.0..1.6);
        self.guards += 1;
    }

    pub(super) fn set_last_civilian(&mut self, civilian: Option<super::custom::CivilianModel>) {
        if let Some(flesh) = self.flesh.last_mut() {
            flesh.civilian = civilian;
        }
    }

    /// Puts a soldier in a room with the feet at `at`.
    pub fn guard(&mut self, at: Vec3, yaw: f32, arm: WeaponKind) {
        self.station(Vec2::new(at.x, at.z), yaw, arm, Post::Guard);
        let i = self.kind.len() - 1;
        self.lift[i] = at.y;
        self.mind[i].heading = Vec2::new(yaw.sin(), yaw.cos());
    }

    /// The closest prey that guard `i` sees. It takes a moment to raise the gun.
    fn watch_room(&mut self, i: usize, dt: f32, prey: &[Prey], world: &World) -> Option<usize> {
        self.mind[i].glance -= dt;
        if self.mind[i].glance <= 0.0 {
            self.mind[i].glance = 0.15;
            let feet = self.feet(i);
            let eye = feet + Vec3::Y * 1.45;
            let mut best = (GUARD_SIGHT, None);
            for (k, p) in prey.iter().enumerate() {
                let at = Vec3::new(p.pos.x, terrain_height(p.pos.x, p.pos.y) + p.height, p.pos.y);
                let d = at.distance(feet);
                if d < best.0 && (world.in_sight(eye, at + Vec3::Y * p.tall * 0.7) || p.lean != Vec2::ZERO && world.in_sight(eye, at + Vec3::new(p.lean.x, p.tall * 0.88, p.lean.y))) {
                    best = (d, Some(k as u8));
                }
            }
            if best.1.is_some() && self.mind[i].seen.is_none() {
                self.attack_cooldown[i] = self.attack_cooldown[i].max(crate::game::dice::dice().gen_range(0.35..0.8));
            }
            self.mind[i].seen = best.1;
        }
        self.mind[i].seen.map(|k| k as usize).filter(|k| *k < prey.len())
    }

    /// How many live soldiers have `post`.
    pub fn manned(&self, post: Post) -> usize {
        (0..self.post.len()).filter(|&i| self.post[i] == post && self.death_timer[i] < 0.0).count()
    }

    /// Smoke between `a` and `b`.
    pub fn hazy(&self, a: Vec2, b: Vec2) -> bool {
        self.haze.iter().any(|h| {
            let d = b - a;
            let t = ((h.at - a).dot(d) / d.length_squared().max(1e-3)).clamp(0.0, 1.0);
            (a + d * t).distance_squared(h.at) < h.radius * h.radius
        })
    }

    /// Choreography before control passes to the player on Leo Ridge.
    pub(super) fn convoy(&mut self, t: f32) {
        for (i, (end, cue, hit)) in super::leo::ACTION.into_iter().enumerate() {
            if i >= self.slot_count() { break; }
            let running = (cue..cue + 2.).contains(&t);
            self.pos_x[i] = end - 2.3 * (cue + 2. - t).clamp(0., 2.);
            self.pos_z[i] = super::leo::ROAD - 1.7;
            self.vel_x[i] = if running { 2.3 } else { 0. };
            self.yaw[i] = if running { std::f32::consts::FRAC_PI_2 } else { std::f32::consts::PI };
            self.walk_phase[i] = gait::pace(2.3) * (t - cue).clamp(0., 2.);
            if t >= hit {
                if self.death_timer[i] < 0. { self.hurt(i, 500.); }
                self.death_timer[i] = (t - hit).min(0.6);
                self.hit_flash[i] = 0.;
            }
        }
        self.rebuild_grid();
    }

    /// Indexes the alive zombies at their current positions.
    pub(super) fn rebuild_grid(&mut self) {
        self.grid.clear();
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 && !self.hidden(i) {
                self.grid.insert(i, Vec2::new(self.pos_x[i], self.pos_z[i]) - self.grid_at);
            }
        }
        self.grid.finalize();
        self.grid_stale = false;
        self.guards = (0..self.post.len()).filter(|&i| self.post[i] != Post::Free && self.death_timer[i] < 0.0).count() as u32;
    }

    /// Updates spawning, SpatialGrid rebuild, steering + separation, collision resolution,
    /// and corpse collapse timers. Each hostile hunts the closest of `prey`; hits go to `bites`.
    pub fn update(
        &mut self,
        dt: f32,
        player_pos: Vec2,
        prey: &[Prey],
        world: &World,
        nav: &mut Nav,
        bites: &mut Vec<Bite>,
    ) {
        self.last_attack = None;
        self.pack_hiss = None;
        self.hiss_cd = (self.hiss_cd - dt).max(0.0);
        self.throws.clear();
        self.acid_spits.clear();
        self.rock_throws.clear();
        self.pins.clear();
        self.toss -= dt;
        self.shots.clear();
        self.fallen.clear();
        self.batter.clear();
        self.signs.clear();
        bites.clear();
        self.shielded = self.shielded && self.any_alive(ZombieKind::Sac);
        // Wave spawning cadence scales up so huge hordes flood in smoothly.
        if self.hold {
            // Nothing comes yet.
        } else if self.to_spawn > 0 {
            self.spawn_timer -= dt;
            let spawn_interval = (0.55 / (1.0 + (self.wave as f32 - 1.0) * 0.65)).max(0.055);
            let (spawn_interval, most) = self.rules.map_or((spawn_interval, u32::MAX), |r| (r.gap, r.most));
            let max_per_frame = 4;
            let mut spawned = 0;
            while self.spawn_timer <= 0.0 && self.to_spawn > 0 && spawned < max_per_frame {
                if matches!(self.map_id, MapId::Fortress | MapId::Normandy) && self.alive_cached - self.guards.min(self.alive_cached) >= MAX_SOLDIERS {
                    self.spawn_timer = 0.5;
                    break;
                }
                if self.alive_cached >= most {
                    self.spawn_timer = 0.3;
                    break;
                }
                self.spawn_one(world, player_pos);
                self.to_spawn -= 1;
                self.spawn_timer += spawn_interval;
                spawned += 1;
            }
        } else if self.alive_count() <= self.guards + self.residents + if self.map_id == MapId::Chimera { STRAGGLERS } else { 0 } && !prey.is_empty() {
            if self.wave_pause <= 0.0 {
                self.wave_pause = if let Some(rules) = &self.rules { rules.rest } else if self.open { NEXT_WAVE } else if self.map_id == MapId::Chimera { 9.0 } else { 2.6 };
            } else {
                self.wave_pause -= dt;
                if self.wave_pause <= 0.0 {
                    self.start_next_wave();
                }
            }
        }

        // The grid from the end of the previous tick stays valid unless zombies were added since.
        // Zombies killed since then are skipped by their `death_timer`.
        if self.roams && self.grid_at.distance_squared(player_pos) > 16.0 * 16.0 {
            self.grid_at = player_pos;
            self.grid_stale = true;
        }
        if self.grid_stale {
            self.rebuild_grid();
        }
        let len = self.death_timer.len();
        self.clock += dt;
        self.frame_tick = self.frame_tick.wrapping_add(1);
        let reorgs_before = self.director.reorganizations;
        self.director.begin_frame();
        self.director.update_walkable(dt, self.clock, player_pos, &nav.tactical, |p| !nav.is_blocked(p));
        if self.director.reorganizations > reorgs_before && self.hiss_cd <= 0.0 {
            // AvP acoustic telegraph: eerie hiss from the newly assigned flank rally when a pack adapts.
            if let Some(p) = self.director.packs.iter().find(|p| p.phase == PackPhase::Stalled) {
                let r = p.rally;
                self.pack_hiss = Some((Vec3::new(r.x, terrain_height(r.x, r.y) + 1.2, r.y), false));
                self.hiss_cd = 2.8;
            }
        }
        self.watch_over(dt, prey, world);
        self.perceive(dt, player_pos, prey, world);
        let (mut nooks, mut leaps) = (NOOKS, LEAPS);
        let think_start = if len > 0 { self.think_cursor % len } else { 0 };
        const THINK_BUDGET: usize = 16;
        if len > 0 {
            self.think_cursor = (think_start + THINK_BUDGET) % len;
        }
        let urgent_count = self.urgent_len;
        let urgent_buf = self.urgent_think;
        self.urgent_len = 0;

        // Batched C17 AVX2 crowd separation + soft dispersion + pack count (1 call per tick).
        // It knows nothing of heaps: while somebody is off the ground, each one looks at its neighbors.
        let piles = (0..len).any(|i| self.fights(i) && self.off_ground(i));
        if len > 0 && !piles {
            if self.crowd_active.len() < len {
                self.crowd_active.resize(len, 0);
                self.crowd_sep_x.resize(len, 0.0);
                self.crowd_sep_z.resize(len, 0.0);
                self.crowd_push_x.resize(len, 0.0);
                self.crowd_push_z.resize(len, 0.0);
                self.crowd_pack.resize(len, 0);
            }
            for idx in 0..len {
                self.crowd_active[idx] = u8::from(self.fights(idx));
            }
            let c_params = wiel_engine::physics::crowd::CrowdParams {
                mode: self.crowd_mode,
                crowd_radius: 2.6,
                pack_radius: 5.0,
                height_limit: BODY,
                stiffness: 4.5,
            };
            let mut c_out = wiel_engine::physics::crowd::CrowdOut {
                sep_x: &mut self.crowd_sep_x[..len],
                sep_z: &mut self.crowd_sep_z[..len],
                crowd_x: &mut self.crowd_push_x[..len],
                crowd_z: &mut self.crowd_push_z[..len],
                pack_near: &mut self.crowd_pack[..len],
            };
            #[cfg(test)]
            let _job = crate::game::PHYSICS_JOB.lock().unwrap();
            wiel_engine::physics::crowd::crowd_sep_parallel(
                crate::game::workers(),
                &c_params,
                &self.pos_x[..len],
                &self.pos_z[..len],
                &self.lift[..len],
                &self.radius[..len],
                &self.crowd_active[..len],
                &mut c_out,
                &mut self.crowd_scratch,
            );
        }

        // Compute steering & separation forces over tightly packed SoA slices.
        let blend = 1.0 - (-8.0 * dt).exp();
        let yaw_blend = (10.0 * dt).min(1.0);
        for i in 0..len {
            let death_t = self.death_timer[i];
            if death_t >= 0.0 {
                if death_t == 0.0 {
                    let pos = self.position(i);
                    nav.tactical.stamp_death(pos, 55);
                    self.director.record_death(pos, self.clock, self.mind[i].pack_id as usize);
                    // Halo-style pack Alpha loss: killing a Warrior/Queen/Tyrant briefly disrupts nearby xenos.
                    if matches!(self.kind[i], ZombieKind::Warrior | ZombieKind::Queen | ZombieKind::Tyrant)
                        && self.kind[i].is_xeno(self.kin(i))
                    {
                        let mut startled = [0usize; 12];
                        let mut ns = 0usize;
                        self.grid.for_each_in_radius(pos - self.grid_at, 14.0, |j| {
                            if j != i && j < len && ns < startled.len() && self.death_timer[j] < 0.0
                                && self.kind[j].is_xeno(self.kin(j)) && !self.kind[j].is_heavy()
                            {
                                startled[ns] = j;
                                ns += 1;
                            }
                        });
                        for &j in &startled[..ns] {
                            self.mind[j].alpha_shock = 1.15;
                            self.mind[j].juke = Some((pos - self.position(j)).normalize_or(Vec2::Y));
                        }
                        if ns > 0 && self.hiss_cd <= 0.0 {
                            self.pack_hiss = Some((self.feet(i) + Vec3::Y * 1.2, false));
                            self.hiss_cd = 2.2;
                        }
                    }
                    if self.mind[i].burrow_stage > 0 {
                        self.mind[i].burrow_stage = 0;
                        self.director.release_ambush();
                    }
                    self.fallen.push(Fallen { pos: self.feet(i), kind: self.kind[i], xeno: self.kind[i].is_xeno(self.kin(i)), arm: self.arm[i], ammo: self.ammo[i] });
                }
                // In somebody's hands it does not decay.
                let most = if self.held.is_some_and(|h| h.index == i) { 1.0 } else { f32::MAX };
                self.death_timer[i] = (death_t + dt).min(most);
                self.hit_flash[i] = (self.hit_flash[i] - dt * 5.0).max(0.0);
                if self.flesh[i].torn {
                    self.death_timer[i] = f32::INFINITY;
                    continue;
                }
                if self.flesh[i].limp.is_none() && !self.flesh[i].tumble.active() {
                    self.drop_body(i, dt);
                    self.topple(i, world, dt);
                }
                continue;
            }

            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let pos = Vec2::new(px, pz);
            let radius = self.radius[i];
            let speed = self.speed[i] * self.flesh[i].pace();
            let kind = self.kind[i];
            let damage = self.damage[i];
            self.lie_down(i, dt);

            self.hit_flash[i] = (self.hit_flash[i] - dt * 5.5).max(0.0);
            self.attack_cooldown[i] = (self.attack_cooldown[i] - dt).max(0.0);

            if self.flesh[i].tumble.active() {
                self.find_feet(i, world);
                continue;
            }
            if self.drag_away(i, dt, prey, world, nav) {
                continue;
            }
            let bites_before = bites.len();
            if self.instinct(i, dt, prey, world, bites) {
                if bites.len() > bites_before {
                    self.director.record_hit(self.mind[i].pack_id as usize, self.clock);
                }
                continue;
            }
            if self.creep(i, dt, prey, world, nav) {
                continue;
            }
            // Abducting creatures are steered by `CocoonManager::update`.
            if self.mind[i].abduct.is_some() && self.stagger[i] <= 0.0 {
                continue;
            }

            // Generalized Dead Space / AvP subsurface burrow ambush (dig -> transit -> telegraph -> erupt)
            // AND dormant floor-lurker sleepers (`burrow_stage == 4`) waiting hidden in the floor until prey nears!
            if self.mind[i].burrow_stage > 0 {
                if self.step_burrow_ambush(i, dt, prey, world) {
                    continue;
                }
            }

            // Burning panic: organic hostiles (soldiers, zombies, aliens) caught on fire run erratically
            // until the flames burn out (or they hit water), unable to aim or attack calmly.
            if self.flesh[i].harm.status.burning() && !kind.is_machine() && !self.boss[i] && self.stagger[i] <= 0.0 && !self.flesh[i].harm.crippled() {
                let phase = self.flesh[i].harm.status.fire * 3.1 + i as f32 * 1.9;
                let turn = phase.sin() * 2.4 * dt;
                self.yaw[i] += turn;
                let dir = Vec2::new(self.yaw[i].sin(), self.yaw[i].cos());
                let spd = (self.speed[i] * 1.38).max(4.4);
                let feet = self.feet(i);
                let next = world.settle(pos + dir * spd * dt, self.radius[i], feet.y);
                let moved = next.distance(pos);
                if moved < spd * dt * 0.25 {
                    // Bounce off walls/obstacles while panicking
                    self.yaw[i] += 2.15;
                }
                self.tread(i, next, feet.y, world, dt);
                (self.pos_x[i], self.pos_z[i]) = next.into();
                (self.vel_x[i], self.vel_z[i]) = ((next - pos) / dt.max(1e-3)).into();
                self.walk_phase[i] += dt * spd * 2.8;
                continue;
            }

            // Decay suppression for non-soldiers too (soldiers decay it inside their fire block).
            if kind != ZombieKind::Soldier {
                self.mind[i].suppressed = (self.mind[i].suppressed - dt * 0.28).max(0.0);
            }
            self.mind[i].sched_timer = (self.mind[i].sched_timer - dt).max(0.0);
            self.mind[i].flank_commit = (self.mind[i].flank_commit - dt).max(0.0);
            self.mind[i].juke_cd = (self.mind[i].juke_cd - dt).max(0.0);
            self.mind[i].hit_and_run = (self.mind[i].hit_and_run - dt).max(0.0);
            self.mind[i].alpha_shock = (self.mind[i].alpha_shock - dt).max(0.0);

            // Decay pounce and ambush cooldowns.
            self.mind[i].pounce.cooldown = (self.mind[i].pounce.cooldown - dt).max(0.0);
            if self.mind[i].ambush_cd > 0.0 {
                self.mind[i].ambush_cd = (self.mind[i].ambush_cd - dt).max(0.0);
            }

            // Active pounce-and-pin stages (Coil -> Fly -> Pin).
            if self.mind[i].pounce.active() {
                let k = self.mind[i].pounce.target as usize;
                // The list of prey changes when somebody falls: the same place may be somebody far away.
                let reach = match self.mind[i].pounce.stage {
                    PounceStage::Pin => pounce::HOLD,
                    PounceStage::Coil => pounce::SIGHT,
                    _ => f32::MAX,
                };
                let valid = self.stagger[i] <= 0.0 && prey.get(k).is_some_and(|p| p.pos.distance(pos) <= reach && !p.down && !p.heavy());
                if !valid {
                    self.mind[i].pounce.cancel(pounce::COOLDOWN * 0.5);
                    if self.lift[i] > 0.0 {
                        self.lift[i] = 0.0;
                    }
                } else {
                    let p = &prey[k];
                    match self.mind[i].pounce.stage {
                        PounceStage::Coil => {
                            (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                            let to = (p.pos - pos).normalize_or(Vec2::Y);
                            self.yaw[i] = lerp_angle(self.yaw[i], to.x.atan2(to.y), (18.0 * dt).min(1.0));
                            self.mind[i].pounce.step_coil(dt, pos, p.pos);
                            continue;
                        }
                        PounceStage::Fly => {
                            let (feet, landed) = self.mind[i].pounce.step_fly(dt);
                            (self.vel_x[i], self.vel_z[i]) = ((feet.x - px) / dt.max(1e-3), (feet.z - pz) / dt.max(1e-3));
                            (self.pos_x[i], self.pos_z[i]) = (feet.x, feet.z);
                            self.lift[i] = if landed { 0.0 } else { (feet.y - terrain_height(feet.x, feet.z)).max(0.0) };
                            self.yaw[i] = lerp_angle(self.yaw[i], self.mind[i].pounce.yaw(), (16.0 * dt).min(1.0));
                            if landed {
                                let on = self.on_top(k, i).1;
                                if on < pounce::MOST && (on > 0 || !p.firm) && p.pos.distance(Vec2::new(feet.x, feet.z)) <= pounce::CATCH && p.height < 1.2 {
                                    self.mind[i].pounce.latch();
                                    bites.push(Bite { prey: k, damage: damage * 0.65, infected: kind.infects(self.kin(i)) });
                                    self.last_attack = Some((kind, Vec2::new(feet.x, feet.z)));
                                    self.pins.push((i, k));
                                } else {
                                    self.mind[i].pounce.cancel(pounce::COOLDOWN * 0.7);
                                }
                            }
                            continue;
                        }
                        PounceStage::Pin => {
                            // Stay latched on top of the victim and maul until killed or shoved off.
                            let to = p.pos - pos;
                            // Those who came later get hold of it from farther away.
                            let rank = self.pins.iter().filter(|h| h.1 == k).count();
                            let target_at = p.pos - Vec2::new(self.yaw[i].sin(), self.yaw[i].cos()) * (0.25 + 0.35 * rank as f32);
                            let next = pos.lerp(target_at, (14.0 * dt).min(1.0));
                            (self.pos_x[i], self.pos_z[i]) = (next.x, next.y);
                            (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                            self.lift[i] = p.height;
                            if to.length_squared() > 1e-4 {
                                self.yaw[i] = lerp_angle(self.yaw[i], to.x.atan2(to.y), yaw_blend);
                            }
                            self.walk_phase[i] += dt * 11.0;
                            self.pins.push((i, k));
                            if self.mind[i].pounce.step_pin(dt) {
                                bites.push(Bite { prey: k, damage: damage * 0.72, infected: kind.infects(self.kin(i)) });
                                self.last_attack = Some((kind, next));
                            }
                            continue;
                        }
                        PounceStage::Ready => {}
                    }
                }
            }

            if let Some(mut l) = self.mind[i].leap.filter(|l| l.run_up().is_none()) {
                let (feet, done) = l.fly(dt);
                (self.vel_x[i], self.vel_z[i]) = ((feet.x - px) / dt.max(1e-3), (feet.z - pz) / dt.max(1e-3));
                (self.pos_x[i], self.pos_z[i]) = (feet.x, feet.z);
                self.lift[i] = if done { 0.0 } else { feet.y - terrain_height(feet.x, feet.z) };
                self.yaw[i] = lerp_angle(self.yaw[i], l.yaw(), yaw_blend);
                self.mind[i].leap = (!done).then_some(l);
                continue;
            }

            if self.stagger[i] > 0.0 {
                self.stagger[i] -= dt;
                let vel = Vec2::new(self.vel_x[i], self.vel_z[i]) * (-4.0 * dt).exp();
                let mut at = pos;
                if self.post[i] == Post::Free {
                    at = self.advance(i, pos, vel, None, climb::Heap::default(), world, dt);
                }
                (self.vel_x[i], self.vel_z[i]) = (vel.x, vel.y);
                (self.pos_x[i], self.pos_z[i]) = (at.x, at.y);
                continue;
            }

            // O(1) spatial grid neighbor query for crowd separation (with distance AI LOD)
            let player_dist2 = pos.distance_squared(player_pos);
            let lod: u8 = if player_dist2 > 80.0 * 80.0 {
                2
            } else if player_dist2 > 35.0 * 35.0 {
                1
            } else {
                0
            };
            let sep_radius = if lod == 0 && self.wits(i) != Wits::Drone { 2.6_f32.max(radius * 2.35) } else { radius * 2.35 };
            let mut sep_x = 0.0_f32;
            let mut sep_z = 0.0_f32;
            let mut crowd_x = 0.0_f32;
            let mut crowd_z = 0.0_f32;
            let mut heap = climb::Heap::default();
            let (off, heading) = (self.off_ground(i) || self.flesh[i].hold.press > 0.0, Vec2::new(self.yaw[i].sin(), self.yaw[i].cos()));
            if !off && !piles {
                if lod == 0 || (lod == 1 && (i + self.frame_tick as usize) % 2 == 0) {
                    sep_x = self.crowd_sep_x[i];
                    sep_z = self.crowd_sep_z[i];
                    crowd_x = self.crowd_push_x[i];
                    crowd_z = self.crowd_push_z[i];
                }
            } else if lod == 0 || (lod == 1 && (i + self.frame_tick as usize) % 2 == 0) {
                self.grid.for_each_in_radius(pos - self.grid_at, sep_radius, |j| {
                    if j == i || j >= len || !self.fights(j) {
                        return;
                    }
                    let dx = px - self.pos_x[j];
                    let dz = pz - self.pos_z[j];
                    let piled = off || self.off_ground(j);
                    if piled {
                        self.lean_on(i, j, heading, dx.hypot(dz), &mut heap);
                    }
                    if (self.lift[i] - self.lift[j]).abs() > if piled { 0.45 } else { BODY } {
                        return;
                    }
                    let min_dist = radius + self.radius[j];
                    let dist_sq = dx * dx + dz * dz;
                    if dist_sq > 1e-6 && dist_sq < min_dist * min_dist {
                        let dist = dist_sq.sqrt();
                        let factor = ((min_dist - dist) / min_dist) * (4.5 / dist);
                        sep_x += dx * factor;
                        sep_z += dz * factor;
                    } else if dist_sq <= 1e-6 {
                        let angle = i as f32;
                        sep_x += angle.cos() * 0.5;
                        sep_z += angle.sin() * 0.5;
                    } else if dist_sq < 2.6 * 2.6 {
                        let inv_d = 1.0 / dist_sq.sqrt();
                        crowd_x += dx * inv_d;
                        crowd_z += dz * inv_d;
                    }
                });
            }
            let crowd_push = Vec2::new(crowd_x, crowd_z);

            let (mut target, mut best) = (None, f32::INFINITY);
            let post = self.post[i];
            let nest = matches!(post, Post::Nest(_));
            let mind = self.mind[i];
            let hunter = self.home[i] == HUNTER;
            if hunter && self.stalk.heal {
                self.hp[i] = (self.hp[i] + self.max_hp[i] * dt / HUNTER_HEALS).min(self.max_hp[i]);
            }
            let infected = kind.infects(self.kin(i)) && !hunter;
            for (k, p) in prey.iter().enumerate() {
                if (p.stealth || hunter) && (hunter && self.stalk.blind || !(mind.aware >= 1.0 && p.pos.distance_squared(mind.lead) < 36.0)) {
                    continue;
                }
                // Whoever is on another floor is farther than it looks.
                let rise = p.height - self.lift[i];
                let floors = if self.storeys { (rise.abs() - BODY).max(0.0) * 6.0 } else { 0.0 };
                let claw_reach = if kind.is_xeno(self.kin(i)) || kind == ZombieKind::Raptor { 2.5 } else { CLAW_REACH };
                let away = !self.storeys && rise > claw_reach && kind != ZombieKind::Soldier;
                // An embrasure only looks to the sea.
                let to = p.pos - pos;
                let hidden = nest && -to.y < 0.55 * to.x.abs();
                // Smart flankers spread across nearby squad targets, and predators smell reloading or back-turned prey!
                let spread = if prey.len() > 1 && self.wits(i) != Wits::Drone && self.mind[i].flank_side != 0 {
                    if (k + self.mind[i].pack_id as usize) % prey.len() == 0 { -3.5 } else { 0.0 }
                } else {
                    0.0
                };
                let prey_reloading = k < 32 && (self.prey_reloading & (1u32 << k)) != 0;
                let back_turned = to.length_squared() > 4.0 && (-to.normalize_or_zero()).dot(p.gaze.normalize_or(Vec2::Y)) < -0.25;
                let vuln_bias = if infected {
                    -p.infected_attraction(kind)
                } else if self.wits(i) != Wits::Drone {
                    (if prey_reloading { -5.5 } else { 0.0 }) + (if back_turned { -3.0 } else { 0.0 })
                } else {
                    0.0
                };
                let d = to.length().hypot(floors) + spread + vuln_bias + if away { PREFER_REACH } else { 0.0 } + if p.down { PREFER_UP } else { 0.0 };
                if d < best && !hidden {
                    (target, best) = (Some(k), d);
                }
            }
            if post == Post::Guard {
                target = self.watch_room(i, dt, prey, world);
            }
            let resident = self.home[i] != ROAMER && self.home[i] != STRAY;
            // At home they wait until somebody gets close or shoots them.
            if resident && !hunter && best > WAKE && self.hp[i] >= self.max_hp[i] {
                target = None;
            }
            // Whoever was left behind on a large map catches up.
            if self.open && !resident && best > LOST && target.is_some() {
                let at = self.far_spot(world, player_pos, &mut crate::game::dice::dice());
                (self.pos_x[i], self.pos_z[i]) = (at.x, at.y);
                continue;
            }
            let target_pos = target.map_or(pos, |k| prey[k].pos);
            let dist_to_target = target_pos.distance(pos);
            let dir_to_target = (target_pos - pos).normalize_or(Vec2::Y);

            let mut aiming = false;
            if kind == ZombieKind::Soldier {
                self.hold_fire[i] = (self.hold_fire[i] - dt).max(0.0);
                if self.reload[i] > 0.0 {
                    self.reload[i] -= dt;
                    if self.reload[i] <= 0.0 {
                        (self.reload[i], self.ammo[i]) = (0.0, drill(self.arm[i]).mag);
                    }
                } else if self.ammo[i] == 0 {
                    self.reload[i] = drill(self.arm[i]).reload;
                    self.reloads.push(pos);
                }
                let arm = self.arm[i];
                let pace = Vec2::new(self.vel_x[i], self.vel_z[i]).length();
                let m = &mut self.mind[i];
                m.suppressed = (m.suppressed - dt * 0.22).max(0.0);
                let sheltered = m.nook.is_some_and(|n| n.at.distance_squared(pos) < 0.55 || n.peek.distance_squared(pos) < 0.55);
                let running_to_cover = m.nook.is_some() && !sheltered;
                // Duck when pinned down, reloading, or resting between bursts behind cover!
                let hidden = sheltered && (m.suppressed > PINNED || self.reload[i] > 0.0 || m.peek_cd > 0.0
                    || m.nook.is_some_and(|n| !n.is_low() && n.peek.distance_squared(n.at) > 0.01 && m.tilt.abs() < 0.45));
                let contact = target.is_some() && self.reload[i] <= 0.0 && dist_to_target < drill(arm).range;
                let deliberate = dist_to_target > arm.hip_range() && m.suppressed <= PINNED;
                let raise = contact && deliberate && !running_to_cover && pace <= gait::WALK * 1.25 && self.attack_cooldown[i] <= 0.55;
                m.sights = arm.update_sights(m.sights, raise, dt);
                let acquire = contact && self.attack_cooldown[i] <= 0.0;
                let bearing = dir_to_target.x.atan2(dir_to_target.y);
                if let Some(k) = target.filter(|_| acquire && !hidden && !running_to_cover && gait::lined_up(self.yaw[i], bearing, pace, m.sights, deliberate)) {
                    self.shoot_rifle(i, pos, k, target_pos, &prey[k], world, bites);
                }
                if let Some(k) = target {
                    self.consider_grenade(i, dt, target_pos, &prey[k], world);
                    // Punish reloading targets: drop hold_fire stop and advance!
                    if k < 32 && (self.prey_reloading & (1u32 << k)) != 0 {
                        self.hold_fire[i] = self.hold_fire[i].min(0.15);
                    }
                }
                // Never freeze in the open (`aiming = true`) while sprinting to cover, reloading, or suppressed without cover!
                aiming = !running_to_cover && (sheltered && (acquire || self.hold_fire[i] > 0.0 || self.reload[i] > 0.0)
                    || (!sheltered && self.mind[i].nook.is_none() && self.mind[i].suppressed <= PINNED && (acquire || self.hold_fire[i] > 0.0) && self.reload[i] <= 0.0));
            }
            if kind == ZombieKind::Sower {
                aiming = self.sow(i, dt, target.map(|_| target_pos));
            }
            // Xenomorph Spitter ranged acid glob skirmisher: lobs corrosive pools at 6.5..28 m and kites if rushed!
            let mut spitter_kite = false;
            if kind == ZombieKind::Spitter && post == Post::Free {
                self.hold_fire[i] = (self.hold_fire[i] - dt).max(0.0);
                if let Some(k) = target {
                    if dist_to_target < 8.5 {
                        spitter_kite = true;
                    }
                    if (6.5..28.0).contains(&dist_to_target) && self.attack_cooldown[i] <= 0.0 {
                        let mouth = self.feet(i) + Vec3::Y * (1.52 * self.scale[i]);
                        let aim_t = up_from(target_pos, prey[k].height + 0.65);
                        if world.in_sight(mouth, aim_t) {
                            self.acid_spits.push((mouth, aim_t));
                            self.mind[i].quiet = 0.0;
                            self.attack_cooldown[i] = 2.35 + 0.85 * self.tint_var[i];
                            self.hold_fire[i] = 0.44;
                            self.director.record_hit(self.mind[i].pack_id as usize, self.clock);
                        }
                    }
                }
                aiming = self.hold_fire[i] > 0.0;
            }
            // Heavy Brutes & Tyrants hurl rubble/boulders at distant targets (10..26 m)!
            if matches!(kind, ZombieKind::Brute | ZombieKind::Tyrant) && post == Post::Free {
                self.hold_fire[i] = (self.hold_fire[i] - dt).max(0.0);
                self.mind[i].toss = (self.mind[i].toss - dt).max(0.0);
                if let Some(k) = target {
                    if (10.5..26.0).contains(&dist_to_target) && self.mind[i].toss <= 0.0 && self.hold_fire[i] <= 0.0 {
                        let hand = self.feet(i) + Vec3::Y * (1.95 * self.scale[i]);
                        let aim_t = up_from(target_pos, prey[k].height + 0.55);
                        if world.in_sight(hand, aim_t) {
                            self.rock_throws.push((hand, aim_t));
                            self.mind[i].toss = 5.5 + 2.5 * self.tint_var[i];
                            self.hold_fire[i] = 0.42;
                            self.director.record_hit(self.mind[i].pack_id as usize, self.clock);
                        }
                    }
                }
                if self.hold_fire[i] > 0.0 {
                    aiming = true;
                }
            }
            // Between bursts the infantry, tactical machines (Android/Sentinel), and Spitters take cover
            // (or enter nearby buildings & garrison windows on TOWN / SNOW TOWN / AMOEBA!).
            if spitter_kite {
                self.mind[i].nook = None;
            }
            let takes_cover = (matches!(kind, ZombieKind::Soldier | ZombieKind::Android | ZombieKind::Sentinel)
                || (kind == ZombieKind::Spitter && !spitter_kite))
                && post == Post::Free;
            let mut window_move: Option<Vec3> = None;
            if kind == ZombieKind::Soldier && post == Post::Free && self.storeys {
                if let Some(town) = &world.town {
                    // Release window if threat got too close or moved behind the building's firing arc.
                    if let Some(win) = self.mind[i].window_post {
                        let win_xz = Vec2::new(win.x, win.z);
                        let invalid = target.is_none()
                            || dist_to_target < 4.5
                            || town.window_at(win).is_none_or(|out| out.dot((target_pos - win_xz).normalize_or_zero()) < 0.05);
                        if invalid {
                            self.mind[i].window_post = None;
                        }
                    }
                    // Enter a nearby building and claim an open window facing the player!
                    if self.mind[i].window_post.is_none() && self.mind[i].nook_time <= 0.0 && nooks > 0 {
                        if let Some(tpos) = target.map(|_| target_pos).filter(|t| (7.0..55.0).contains(&t.distance(pos))) {
                            nooks -= 1;
                            let mut taken_w = [Vec3::splat(f32::INFINITY); 8];
                            let mut nw = 0usize;
                            for (j, m) in self.mind.iter().enumerate() {
                                if j != i && nw < taken_w.len() {
                                    if let Some(wp) = m.window_post {
                                        taken_w[nw] = wp;
                                        nw += 1;
                                    }
                                }
                            }
                            // From there it has to reach its target, without falling back; the rest hold the street.
                            let reach = (drill(self.arm[i]).range * 0.9).min(tpos.distance(pos) + 4.0);
                            if let Some(win) = town.best_window(pos, tpos, 26.0, reach, &taken_w[..nw]).filter(|_| nw < AT_WINDOWS) {
                                self.mind[i].window_post = Some(win);
                                self.mind[i].nook = None;
                                self.mind[i].nook_time = 8.0;
                            } else {
                                self.mind[i].nook_time = 2.0;
                            }
                        }
                    }
                    if let Some(win) = self.mind[i].window_post {
                        let d_win = self.feet(i).distance(win);
                        if d_win > 1.05 {
                            // Sprint inside the building & up the stairs to the window!
                            window_move = Some(win);
                            aiming = false;
                        } else {
                            // At the window: duck & conceal between bursts, when suppressed, or reloading!
                            let hide = self.reload[i] > 0.0 || self.mind[i].suppressed > PINNED || self.attack_cooldown[i] > 0.35;
                            self.mind[i].crouch += (hide as u32 as f32 - self.mind[i].crouch) * (1.0 - (-9.0 * dt).exp());
                            window_move = Some(win);
                        }
                    }
                }
            }
            let shelter = if takes_cover && self.mind[i].window_post.is_none() {
                self.take_nook(i, dt, target.map(|_| target_pos), world, nav, &mut nooks)
            } else {
                None
            };
            if shelter.is_some_and(|at| at.distance_squared(pos) > 0.12) {
                aiming = false;
            } else if shelter.is_some() {
                aiming = true;
            }

            if post != Post::Free {
                (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                let face = if target.is_some() && dist_to_target < drill(self.arm[i]).range { dir_to_target } else if post == Post::Guard { mind.heading } else { Vec2::NEG_Y };
                if post == Post::Guard {
                    // Duck behind cover when suppressed, reloading, or between bursts instead of standing upright!
                    let low = self.reload[i] > 0.0 || self.mind[i].suppressed > 0.25
                        || (target.is_some() && (self.attack_cooldown[i] > 0.45 || self.tint_var[i] < 0.9));
                    let m = &mut self.mind[i];
                    m.crouch += (low as u32 as f32 - m.crouch) * (1.0 - (-9.0 * dt).exp());
                }
                self.yaw[i] = gait::track(self.yaw[i], face.x.atan2(face.y), self.mind[i].sights, dt);
                continue;
            }

            // It stops in front of whoever it strikes, not inside them.
            let on_it = hunter && target.is_some_and(|k| dist_to_target < radius + prey[k].radius + 0.1);
            if on_it {
                (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
            }
            // Predator pounce initiation: agile aliens/beasts coil and leap to pin marines.
            // Do not cancel retreats/regroups; during FlankCommit only pounce from close range or outside the target's front cone.
            let pack_idx_pre = (self.mind[i].pack_id as usize) % crate::game::director::PACKS;
            let pack_phase_pre = self.director.packs[pack_idx_pre].phase;
            let allow_pounce = !matches!(self.mind[i].schedule, ScheduleId::FallBack | ScheduleId::SubsurfaceAmbush)
                && !matches!(pack_phase_pre, PackPhase::Stalled | PackPhase::Regroup)
                && (self.mind[i].schedule != ScheduleId::FlankCommit
                    || dist_to_target < 7.5
                    || target.is_some_and(|k| {
                        let to_me = (pos - prey[k].pos).normalize_or_zero();
                        to_me.dot(prey[k].gaze.normalize_or(Vec2::Y)) < 0.64 // Outside ±50° front cone
                    }));
            // Allow elevated drop-pounces from walls, crates, vehicles, and hive rocks (AvP high-ground ambush!).
            let perched_drop = self.lift[i] > 0.7 && self.flesh[i].hold.edge.is_none() && self.climber(i);
            if allow_pounce && (self.lift[i] == 0.0 || perched_drop) && self.mind[i].leap.is_none() && self.mind[i].ambush.is_none()
                && self.mind[i].pounce.cooldown <= 0.0 && !self.flesh[i].harm.crippled()
            {
                let odds = pounce::odds(kind, kind.is_xeno(self.kin(i)), kind.infects(self.kin(i)), hunter);
                if let Some(k) = target.filter(|&k| odds > 0.0 && prey[k].height < 1.2 && !prey[k].heavy() && !prey[k].down && pounce::RANGE.contains(&dist_to_target)) {
                    let (after, on) = self.on_top(k, i);
                    let odds = if after >= pounce::MOST || prey[k].firm && on == 0 { 0.0 } else if after > 0 { odds * pounce::JOINING } else { odds };
                    if odds >= 1.0 || odds > 0.0 && crate::game::dice::dice().gen_bool(odds as f64) {
                        if self.mind[i].pounce.start(pos, k, target_pos, nav) {
                            continue;
                        }
                    } else {
                        self.mind[i].pounce.cooldown = pounce::RETHINK;
                    }
                }
            }

            // AvP / Dead Space reload-punish & blind-side surge: when a target within 18 m is reloading
            // or has its back turned, agile predators surge aggressively and cancel cover hesitation!
            let target_vuln = target.is_some_and(|k| {
                let reloading = k < 32 && (self.prey_reloading & (1u32 << k)) != 0;
                let back_turned = dist_to_target > 2.5 && ((pos - prey[k].pos) / dist_to_target).dot(prey[k].gaze.normalize_or(Vec2::Y)) < -0.25;
                (reloading || back_turned) && dist_to_target < 18.0
            });
            let predator_surge = target_vuln && (self.is_agile(i) || hunter) && self.mind[i].hit_and_run <= 0.0;
            if predator_surge {
                // Cancel waiting behind cover and ready pounce sooner to punish the opening!
                self.mind[i].ambush = None;
                self.mind[i].pounce.cooldown = (self.mind[i].pounce.cooldown - dt * 2.5).max(0.0);
                if dist_to_target < 13.0 && self.hiss_cd <= 0.0 && kind.is_xeno(self.kin(i)) {
                    self.pack_hiss = Some((self.feet(i) + Vec3::Y * 1.1, true));
                    self.hiss_cd = 2.4;
                }
            }

            // Dormant floor-lurker sleeper: out-of-sight agile aliens sometimes hunker flat/submerged
            // in the floor/resin/ground (`burrow_stage = 4`, invisible on radar) to ambush passersby!
            if !predator_surge && self.mind[i].burrow_stage == 0 && self.mind[i].ambush_cd <= 0.0
                && self.can_burrow_ambush(i) && !hunter && self.lift[i] == 0.0
                && target.is_some() && (12.0..26.0).contains(&dist_to_target)
                && nav.tactical.sight_at(pos) == 0 && (i + self.frame_tick as usize) % 24 == 0
                && world.ambush_spot(pos)
            {
                self.mind[i].burrow_stage = 4;
                self.mind[i].sched_timer = 18.0;
                self.mind[i].ambush_cd = 14.0;
                self.mind[i].concealed = true;
                self.lift[i] = -1.65 * self.scale[i];
                (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                continue;
            }

            // Cover-hopping & Stalk-Wait-Strike: agile aliens actively chain cover-to-cover hops
            // behind the back side of rocks, cars, walls, and hive spires while closing from 9..30 m.
            let dark_stalk = self.dark > 0.25 && (kind.is_xeno(self.kin(i)) || hunter);
            if !predator_surge && self.mind[i].ambush.is_none() && self.mind[i].ambush_cd <= 0.0
                && nooks > 0 && self.lift[i] == 0.0 && !self.storeys
                && self.is_agile(i) && self.wits(i) != Wits::Drone && kind != ZombieKind::Spitter
                && target.is_some() && (9.0..30.0).contains(&dist_to_target)
                && (self.hp[i] < self.max_hp[i] * 0.85 || nav.tactical.sight_at(pos) >= 32 || self.mind[i].suppressed > 0.20 || dark_stalk)
            {
                self.mind[i].ambush_cd = if dark_stalk { 3.2 } else { 4.0 };
                nooks -= 1;
                let s = Search { from: pos, threat: target_pos, anchor: pos, leash: 11.0, gap: 5.5, low_only: false, advance: 0.0, foe: true };
                if let Some(spot) = cover::find_hide(world, &s, &[], |at| {
                    if nav.is_blocked(at) {
                        f32::INFINITY
                    } else {
                        (if nav.clear(pos, at) { 0.0 } else { 2.0 }) + nav.tactical.lethal_at(at) as f32 * 0.06
                    }
                }) {
                    let jitter = ((self.tint_var[i] - 0.86) / 0.28).clamp(0.0, 1.0);
                    self.mind[i].ambush = Some((spot.at, 0.7 + 0.7 * jitter));
                }
            }
            // Only the special runner breaks a pursuit to set up a short ambush.
            if kind == ZombieKind::Runner && kind.infects(self.kin(i)) && self.mind[i].ambush.is_none() && self.mind[i].ambush_cd <= 0.0
                && nooks > 0 && self.lift[i] == 0.0 && !self.storeys
                && target.is_some() && (8.0..28.0).contains(&dist_to_target)
                && (self.mind[i].suppressed > 0.30 || nav.tactical.lethal_at(pos) >= 45)
            {
                self.mind[i].ambush_cd = 5.5;
                nooks -= 1;
                let s = Search { from: pos, threat: target_pos, anchor: pos, leash: 9.0, gap: 5.0, low_only: false, advance: 0.0, foe: true };
                if let Some(spot) = cover::find_hide(world, &s, &[], |at| {
                    if nav.is_blocked(at) {
                        f32::INFINITY
                    } else {
                        (if nav.clear(pos, at) { 0.0 } else { 2.0 }) + nav.tactical.lethal_at(at) as f32 * 0.06
                    }
                }) {
                    let jitter = ((self.tint_var[i] - 0.86) / 0.28).clamp(0.0, 1.0);
                    self.mind[i].ambush = Some((spot.at, 0.8 + 0.5 * jitter));
                }
            }
            let mut ambush_vel = None;
            if let Some((spot, left)) = self.mind[i].ambush {
                let d = spot.distance(pos);
                let left = if d <= 0.65 { left - dt } else { left - dt * 0.35 };
                if left <= 0.0 || target.is_some() && dist_to_target < 5.5 {
                    self.mind[i].ambush = None;
                } else {
                    self.mind[i].ambush = Some((spot, left));
                    if d > 0.35 {
                        let way = if nav.clear(pos, spot) { (spot - pos) / d } else { nav.steer(pos, spot) };
                        let mult = if self.wits(i) == Wits::Drone { 1.15 } else { 1.28 };
                        ambush_vel = Some(way * (speed * mult));
                    } else {
                        self.mind[i].crouch = (self.mind[i].crouch + dt * 8.0).min(1.0);
                        ambush_vel = Some(Vec2::ZERO);
                    }
                }
            } else if !takes_cover {
                self.mind[i].crouch = (self.mind[i].crouch - dt * 4.0).max(0.0);
            }

            // Corpse feasting: wounded organic zombies and aliens eat nearby fresh corpses to heal.
            // Throttled 1-in-8 frames per unit to avoid O(N^2) corpse scans in large hordes.
            let can_feed = !kind.is_machine() && kind != ZombieKind::Soldier && !matches!(kind, ZombieKind::Sac | ZombieKind::Heart | ZombieKind::Queen) && self.lift[i] == 0.0;
            let mut feed_vel = None;
            if can_feed && self.mind[i].abduct.is_none() && (target.is_none() || dist_to_target > 5.2) {
                if self.mind[i].feed.is_none() && self.hp[i] < self.max_hp[i] * 0.78 && (i + self.frame_tick as usize) % 8 == 0 {
                    let mut best_body: Option<(usize, f32)> = None;
                    for c in 0..len {
                        let dt_c = self.death_timer[c];
                        if dt_c < 0.45 || dt_c > 45.0 || self.kind[c].is_machine() {
                            continue;
                        }
                        let d = pos.distance(Vec2::new(self.pos_x[c], self.pos_z[c]));
                        if d < 6.5 && best_body.is_none_or(|b| d < b.1) {
                            best_body = Some((c, d));
                        }
                    }
                    if let Some((c, _)) = best_body {
                        self.mind[i].feed = Some((c, 2.6));
                    }
                }
                if let Some((c, left)) = self.mind[i].feed {
                    if c >= len || self.death_timer[c] < 0.45 || self.hp[i] >= self.max_hp[i] * 0.96 || left <= 0.0 {
                        self.mind[i].feed = None;
                    } else {
                        let body_pos = Vec2::new(self.pos_x[c], self.pos_z[c]);
                        let d = pos.distance(body_pos);
                        if d > 1.15 {
                            feed_vel = Some((body_pos - pos).normalize_or_zero() * (speed * 0.95));
                        } else {
                            // Eating the corpse: crouch/maul and heal!
                            self.mind[i].feed = Some((c, left - dt));
                            self.hp[i] = (self.hp[i] + self.max_hp[i] * 0.14 * dt).min(self.max_hp[i]);
                            self.death_timer[c] += dt * 10.0;
                            self.walk_phase[i] += dt * 8.0;
                            feed_vel = Some(Vec2::ZERO);
                        }
                    }
                }
            } else {
                self.mind[i].feed = None;
            }

            // Pack regrouping: social predators wait to form a group
            // instead of suiciding alone when outnumbered; zombies (Wits::Drone) stay dumb and rush in.
            let mut regroup_vel = None;
            let my_wits = self.wits(i);
            let smart_pack = my_wits == Wits::Beast
                && !matches!(kind, ZombieKind::Queen | ZombieKind::Tyrant | ZombieKind::Rex | ZombieKind::Walker)
                && !hunter
                && self.alive_cached >= 4;
            if smart_pack && shelter.is_none() && feed_vel.is_none() && ambush_vel.is_none() && self.mind[i].abduct.is_none() && target.is_some()
                && (15.0..32.0).contains(&dist_to_target) && self.mind[i].regroup_t < 2.5
            {
                let mut pack_near = 0u32;
                let mut rally = Vec2::ZERO;
                self.grid.for_each_in_radius(pos - self.grid_at, 14.0, |j| {
                    if j != i && j < len && self.fights(j) && self.wits(j) == my_wits {
                        pack_near += 1;
                        rally += Vec2::new(self.pos_x[j], self.pos_z[j]);
                    }
                });
                if pack_near < 2 {
                    self.mind[i].regroup_t += dt;
                    // Circle at safe standoff distance or drift toward the nearest arriving packmate.
                    let side = dir_to_target.perp() * if i % 2 == 0 { 1.0 } else { -1.0 };
                    let hold_dir = if pack_near == 1 {
                        (rally - pos).normalize_or(side)
                    } else if dist_to_target < 19.0 {
                        (-dir_to_target * 0.6 + side * 0.8).normalize_or(side)
                    } else {
                        side
                    };
                    regroup_vel = Some(hold_dir * (speed * 0.65));
                } else {
                    self.mind[i].regroup_t = 8.0; // Pack formed: commit to coordinated attack!
                }
            } else if target.is_none() || dist_to_target > 36.0 {
                self.mind[i].regroup_t = 0.0;
            }

            // Half-Life 1 Condition Bitmask + Utility-Scored Schedules + Pack Director (staggered think budget)
            let in_think_slice = len <= THINK_BUDGET
                || (i >= think_start && i < think_start + THINK_BUDGET)
                || (think_start + THINK_BUDGET > len && i < (think_start + THINK_BUDGET) % len)
                || urgent_buf[..urgent_count].contains(&i);
            let pack_idx = (self.mind[i].pack_id as usize) % crate::game::director::PACKS;
            let pack_state = self.director.packs[pack_idx];
            if post == Post::Free && target.is_some() && in_think_slice && lod < 2 {
                let mut cond = 0u32;
                let threat_here = nav.tactical.lethal_at(pos);
                let sight_here = nav.tactical.sight_at(pos);
                if self.mind[i].suppressed > 0.24 {
                    cond |= wits::COND_UNDER_FIRE;
                }
                if threat_here >= 45 {
                    cond |= wits::COND_IN_KILLZONE;
                }
                if sight_here >= 24 && dist_to_target > 7.0 {
                    cond |= wits::COND_EXPOSED_GAZE;
                }
                if self.hp[i] < self.max_hp[i] * 0.65 {
                    cond |= wits::COND_WOUNDED;
                }
                if dist_to_target < 6.0 {
                    cond |= wits::COND_CLOSE_COMBAT;
                }
                if !hunter && self.director.ally_died_near(pos, self.clock, 8.0, 5.0) {
                    cond |= wits::COND_ALLY_DIED_NEAR;
                }
                if !hunter && matches!(pack_state.phase, PackPhase::Stalled | PackPhase::Regroup) {
                    cond |= wits::COND_PACK_REGROUP;
                }
                // Check if a wall too tough for this creature blocks the way ahead.
                let ahead_cell = pos + dir_to_target * 2.2;
                let wcost = nav.wall_cost_at(ahead_cell);
                let my_bp = wits::breach_power(kind, kind.is_xeno(self.kin(i)));
                if wcost > crate::game::nav::WALL_OPEN && wcost < crate::game::nav::WALL_SOLID && wcost > my_bp {
                    cond |= wits::COND_WALL_AHEAD;
                }
                // Eligible burrowers/vent-stalkers can launch a Dead Space / AvP surprise ambush behind the player
                // on BOTH soft natural ground AND station/vault/refinery/city vents & grates!
                let can_dig = self.can_burrow_ambush(i) && dist_to_target > 10.0 && self.lift[i] == 0.0 && world.ambush_spot(pos);
                if can_dig {
                    cond |= wits::COND_CAN_BURROW;
                }
                self.mind[i].cond = cond;

                let cur = self.mind[i].schedule;
                if self.mind[i].sched_timer <= 0.0 || (cond & cur.interrupt_mask()) != 0 {
                    let bias = ((self.tint_var[i] - 0.86) * 3.5).clamp(0.0, 1.0);
                    let mut next = wits::choose_schedule(my_wits, cond, bias);
                    if next == ScheduleId::SubsurfaceAmbush {
                        let k = target.unwrap();
                        let prey_gaze = prey[k].gaze;
                        if let Some(exit) = self.director.try_claim_ambush(self.clock, target_pos, prey_gaze, &nav.tactical, |cand| world.ambush_spot(cand)) {
                            self.mind[i].burrow_goal = exit;
                            self.mind[i].burrow_stage = 1; // Digging in
                            self.mind[i].sched_timer = 0.45;
                        } else {
                            next = ScheduleId::FlankCommit;
                        }
                    }
                    self.mind[i].schedule = next;
                    self.mind[i].sched_timer = match next {
                        ScheduleId::PauseAndAssess => 0.35 + 0.28 * bias,
                        ScheduleId::FlankCommit => {
                            self.mind[i].flank_commit = 3.2 + 1.4 * bias;
                            2.4 + bias
                        }
                        ScheduleId::FallBack => 2.0 + bias,
                        ScheduleId::WaitForBreach => 2.0,
                        ScheduleId::SubsurfaceAmbush => 0.45,
                        ScheduleId::Advance => 0.6,
                    };
                }
            }

            // Claim Half-Life 2 style attack/flank slot so packs split into left/right pincers instead of conga-lining.
            let slot = if let Some(k) = target {
                if post == Post::Free && !self.storeys {
                    let prefer = if pack_state.phase == PackPhase::Adapted && !kind.is_heavy() {
                        if pack_state.flank_sign >= 0.0 { 1 } else { -1 }
                    } else {
                        self.mind[i].flank_side
                    };
                    self.director.claim_slot(k, kind.is_heavy(), prefer, my_wits)
                } else {
                    crate::game::director::AttackSlot::Frontal
                }
            } else {
                crate::game::director::AttackSlot::Frontal
            };

            // AvP / DOOM Eternal Crosshair-Feint: when an agile predator is squarely inside the
            // player's narrow crosshair cone (±20°) at 6.5..22 m, proactively juke sideways before
            // the player even pulls the trigger!
            if lod == 0 && self.mind[i].juke_cd <= 0.0 && (self.is_agile(i) || hunter)
                && (6.5..22.0).contains(&dist_to_target) && self.lift[i] == 0.0
                && target.is_some_and(|k| {
                    let to_me = (pos - prey[k].pos) / dist_to_target.max(0.1);
                    to_me.dot(prey[k].gaze.normalize_or(Vec2::Y)) > 0.94
                })
            {
                self.mind[i].juke = Some(target_pos);
                self.mind[i].juke_cd = 2.6;
            }

            // Execute active Meso Schedule overrides & AvP Hit-and-Run / Alpha-Shock / Baiting before default chase.
            let mut schedule_vel: Option<Vec2> = None;
            // Killzone 2 / STALKER Soldier synergy: flanking soldiers without cover keep moving instead of freezing in hold_fire.
            if kind == ZombieKind::Soldier && shelter.is_none() && window_move.is_none() && slot != crate::game::director::AttackSlot::Frontal && self.reload[i] <= 0.0 {
                aiming = false;
            }
            if post == Post::Free && target.is_some() && feed_vel.is_none() && ambush_vel.is_none() && shelter.is_none() && window_move.is_none() && !aiming {
                // Attention-Split Baiting (AvP2 / F.E.A.R.): a Frontal-slot Beast spotted at 13..24 m
                // while packmates are flanking/ambushing prowls sideways & crouches to hold player gaze!
                let bait_hold = !predator_surge
                    && my_wits == Wits::Beast
                    && !kind.is_heavy()
                    && slot == crate::game::director::AttackSlot::Frontal
                    && (13.0..24.0).contains(&dist_to_target)
                    && target.is_some_and(|k| {
                        self.director.has_active_flankers(k)
                            && ((pos - prey[k].pos) / dist_to_target.max(0.1)).dot(prey[k].gaze.normalize_or(Vec2::Y)) > 0.72
                    });
                if self.mind[i].hit_and_run > 0.0 {
                    // AvP Runner / Stalker disengage: dart laterally & back out of the player's aim cone!
                    let side = dir_to_target.perp() * if self.mind[i].flank_side < 0 { -1.0 } else { 1.0 };
                    let peel = (-dir_to_target * 0.55 + side * 0.85).normalize_or(side);
                    let steered = nav.steer(pos, pos + peel * 7.0);
                    schedule_vel = Some(steered * (speed * 1.22));
                } else if self.mind[i].alpha_shock > 0.0 {
                    // Halo-style brief scatter when the pack's Warrior/Queen Alpha is killed.
                    let side = dir_to_target.perp() * if self.mind[i].flank_side < 0 { -1.0 } else { 1.0 };
                    let scatter = (-dir_to_target * 0.4 + side * 0.9).normalize_or(side);
                    self.mind[i].crouch = (self.mind[i].crouch + dt * 4.0).min(0.65);
                    schedule_vel = Some(if nav.clear(pos, pos + scatter * 2.0) { scatter * (speed * 0.78) } else { Vec2::ZERO });
                } else if bait_hold {
                    // Prowl laterally in a low predatory crouch to keep the player's attention forward while flankers close.
                    let side = dir_to_target.perp() * if (self.clock * 0.7 + i as f32).sin() >= 0.0 { 1.0 } else { -1.0 };
                    self.mind[i].crouch = (self.mind[i].crouch + dt * 4.0).min(0.75);
                    schedule_vel = Some(if nav.clear(pos, pos + side * 2.0) { side * (speed * 0.45) } else { Vec2::ZERO });
                } else {
                match self.mind[i].schedule {
                    ScheduleId::PauseAndAssess if self.mind[i].sched_timer > 0.0 => {
                        // Quick tactical crouch & lateral sidestep out of the fire lane instead of freezing dead still.
                        self.mind[i].crouch = (self.mind[i].crouch + dt * 5.0).min(0.75);
                        let away = nav.tactical.retreat_dir(pos);
                        let side = dir_to_target.perp() * if self.mind[i].flank_side < 0 { -1.0 } else { 1.0 };
                        let evade_dir = if away.length_squared() > 0.04 { (away * 0.65 + side * 0.55).normalize_or(side) } else { side };
                        schedule_vel = Some(if nav.clear(pos, pos + evade_dir * 2.0) { evade_dir * (speed * 0.62) } else { Vec2::ZERO });
                    }
                    ScheduleId::FallBack if self.mind[i].sched_timer > 0.0 || (!hunter && matches!(pack_state.phase, PackPhase::Stalled | PackPhase::Regroup)) => {
                        if !hunter && pack_state.phase == PackPhase::Regroup {
                            let to_rally = pack_state.rally - pos;
                            let d_r = to_rally.length();
                            schedule_vel = Some(if d_r > 2.5 {
                                nav.steer(pos, pack_state.rally) * (speed * 1.08)
                            } else {
                                self.mind[i].crouch = (self.mind[i].crouch + dt * 4.0).min(0.7);
                                Vec2::ZERO
                            });
                        } else {
                            let away = nav.tactical.retreat_dir(pos);
                            let side = dir_to_target.perp() * if self.mind[i].flank_side < 0 { -1.0 } else { 1.0 };
                            let dir = if away.length_squared() > 0.01 { (away + side * 0.35).normalize_or(away) } else { (-dir_to_target * 0.7 + side * 0.7).normalize_or(side) };
                            let pull_goal = pos + dir * 8.0;
                            let steered = nav.steer(pos, pull_goal);
                            schedule_vel = Some(steered * (speed * 1.12));
                        }
                    }
                    ScheduleId::WaitForBreach if self.mind[i].sched_timer > 0.0 => {
                        // Hold back slightly while a Brute/heavy smashes through the concrete wall.
                        let away = if dist_to_target < 9.0 { -dir_to_target * 0.25 } else { Vec2::ZERO };
                        self.mind[i].crouch = (self.mind[i].crouch + dt * 4.0).min(0.6);
                        schedule_vel = Some(away * speed);
                    }
                    _ => {}
                }
                }
            }

            let soldier_evade = (kind == ZombieKind::Soldier && post == Post::Free && target.is_some() && dist_to_target < 5.5) || spitter_kite;
            if soldier_evade {
                aiming = false;
            }
            let mut seek_vel = if let Some(fv) = feed_vel {
                fv
            } else if let Some(av) = ambush_vel {
                av
            } else if soldier_evade {
                // Close-range rush: abandon cover and evade/backpedal away from the threat.
                let away = (pos - target_pos).normalize_or(Vec2::Y);
                let mut best_dir = away;
                if !nav.clear(pos, pos + away * 3.0) {
                    let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                    for turn in [sign * 0.75, -sign * 0.75, sign * 1.35, -sign * 1.35] {
                        let cand = Vec2::from_angle(turn).rotate(away);
                        if nav.clear(pos, pos + cand * 3.0) {
                            best_dir = cand;
                            break;
                        }
                    }
                }
                let pace = if dist_to_target < 3.2 && self.mind[i].breath.can_sprint() { speed * HURRY } else { speed * 0.85 };
                best_dir * pace
            // Enter building & garrison window on TOWN / SNOW TOWN / AMOEBA!
            } else if let Some(win) = window_move {
                if self.feet(i).distance(win) <= 1.05 {
                    Vec2::ZERO
                } else {
                    let most = if self.mind[i].breath.can_sprint() { speed * HURRY } else { speed };
                    nav.steer_to(self.feet(i), win) * most
                }
            // Sprint smoothly to cover using `nav.steer` so soldiers & spitters cleanly round building corners & cars!
            } else if let Some(at) = shelter {
                let d_at = at.distance(pos);
                if d_at < 0.18 {
                    Vec2::ZERO
                } else {
                    let most = if d_at > 1.2 && self.mind[i].breath.can_sprint() { speed * HURRY } else { speed };
                    let way = if nav.clear(pos, at) { (at - pos) / d_at } else { nav.steer(pos, at) };
                    way * most.min(d_at * 6.0)
                }
            } else if let Some(sv) = schedule_vel {
                sv
            } else if let Some(rv) = regroup_vel {
                rv
            } else if aiming || on_it {
                Vec2::ZERO
            } else if target.is_none() && hunter {
                self.prowl(i, pos, nav) * speed
            } else if target.is_none() && self.sly && (!resident || self.closed && mind.trail > 0.0) {
                self.search(i, pos, nav) * speed
            } else if self.hunted < prey.len() {
                // Down the beach, toward the closest of those worth a path
                let goal = prey[..self.hunted].iter().filter(|p| !p.stealth).map(|p| p.pos).min_by(|a, b| a.distance_squared(pos).total_cmp(&b.distance_squared(pos)));
                goal.map_or(Vec2::ZERO, |g| nav.hunt(pos, g) * speed)
            } else if target.is_some_and(|k| self.goes_over(i, target_pos, prey[k].height - self.lift[i], dt, world, nav)) {
                dir_to_target * speed
            } else if target.is_some() {
                let flank_boost = if predator_surge {
                    1.22
                } else if self.mind[i].schedule == ScheduleId::FlankCommit && self.mind[i].sched_timer > 0.0 {
                    1.12
                } else {
                    1.0
                };
                if lod == 2 && (i + self.frame_tick as usize) % 6 != 0 && self.mind[i].lod_dir.length_squared() > 0.01 {
                    self.mind[i].lod_dir * speed
                } else {
                    let mut dir = self.chase(i, Vec3::new(target_pos.x, target.map_or(0.0, |k| prey[k].height), target_pos.y), slot, nav);
                    if lod == 0 && !self.storeys && my_wits != Wits::Drone && !kind.is_heavy() && dist_to_target > 3.5 {
                        let side = if slot.flank_side() != 0 { slot.flank_side() } else { self.mind[i].flank_side };
                        dir = crate::game::steering::context_steer(
                            pos,
                            dir,
                            dir_to_target,
                            dist_to_target,
                            side,
                            crowd_push,
                            &nav.tactical,
                            |p| nav.is_blocked(p),
                        );
                    }
                    self.mind[i].lod_dir = dir;
                    dir * (speed * flank_boost)
                }
            } else {
                // Slow dramatic milling when nobody is left
                let wander = (self.walk_phase[i] * 0.25).sin();
                Vec2::new(wander.cos(), wander.sin()) * (speed * 0.28)
            };

            // Heavy meat-shielding: only for Frontal-slot units not committed to a flank (so flanking Runners don't collapse back into a conga line!).
            if !aiming && ambush_vel.is_none() && !kind.is_heavy() && target.is_some()
                && slot == crate::game::director::AttackSlot::Frontal
                && self.mind[i].schedule != ScheduleId::FlankCommit
                && (7.0..34.0).contains(&dist_to_target)
                && matches!(kind, ZombieKind::Runner | ZombieKind::Sower | ZombieKind::Scarab | ZombieKind::Soldier)
                && shelter.is_none()
            {
                let mut shield: Option<(f32, Vec2)> = None;
                self.grid.for_each_in_radius(pos - self.grid_at, 7.5, |j| {
                    if j == i || j >= len || self.death_timer[j] >= 0.0 || !self.kind[j].is_heavy() {
                        return;
                    }
                    let hp = Vec2::new(self.pos_x[j], self.pos_z[j]);
                    let to_h = hp - pos;
                    let hd = to_h.length();
                    // Heavy must be ahead of us along the threat axis.
                    if hd > 0.5 && to_h.dot(dir_to_target) / hd > 0.55 {
                        let slot = hp - dir_to_target * (self.radius[j] + radius + 1.0);
                        let sd = slot.distance(pos);
                        if shield.is_none_or(|s| sd < s.0) {
                            shield = Some((sd, slot));
                        }
                    }
                });
                if let Some((sd, slot)) = shield {
                    let pull = (slot - pos).normalize_or_zero() * speed.min(sd * 4.0);
                    seek_vel = seek_vel.lerp(pull, 0.65);
                }
            }

            let seek_vel = self.jump(i, dt, shelter.or(target.map(|_| target_pos)).filter(|_| !aiming && !on_it), target.map_or(0.0, |k| prey[k].height), seek_vel, world, nav, &mut leaps);
            // Trigger pending lateral juke/dodge (from taking fire or close rush).
            if let Some(from_threat) = self.mind[i].juke.take() {
                if self.lift[i] == 0.0 && self.mind[i].leap.is_none() {
                    let sign = if (i as f32 + self.clock * 3.0) as usize % 2 == 0 { 1.0 } else { -1.0 };
                    if kind == ZombieKind::Soldier {
                        let mut breath = self.mind[i].breath;
                        if self.mind[i].dodge.trigger(pos, from_threat, sign, -0.25, 4.8, 0.34, 4.0, Some(&mut breath), nav) {
                            self.mind[i].breath = breath;
                        }
                    } else if self.is_agile(i) {
                        self.mind[i].dodge.trigger(pos, from_threat, sign, 0.25, (speed * 1.65).clamp(6.8, 10.5), 0.32, 2.8, None, nav);
                    }
                }
            }
            if soldier_evade && dist_to_target < 3.6 && self.lift[i] == 0.0 {
                let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
                let mut breath = self.mind[i].breath;
                if self.mind[i].dodge.trigger(pos, dir_to_target, sign, -0.35, 5.1, 0.35, 4.2, Some(&mut breath), nav) {
                    self.mind[i].breath = breath;
                }
            }
            let dodge_vel = self.mind[i].dodge.step(dt);
            let desired_vel = dodge_vel.unwrap_or(seek_vel + Vec2::new(sep_x, sep_z) * (speed * 0.55));
            let cur_vel = Vec2::new(self.vel_x[i], self.vel_z[i]);
            // Brake slightly on sharp turns, accelerate sharply during dodges or close predator lunges.
            let turn_factor = if dodge_vel.is_none() && cur_vel.length_squared() > 0.5 && desired_vel.length_squared() > 0.5 {
                let align = cur_vel.normalize().dot(desired_vel.normalize()).max(0.0);
                0.76 + 0.24 * align
            } else {
                1.0
            };
            let burst = if dodge_vel.is_none() && target.is_some() && self.is_agile(i) && dist_to_target < 12.0 && dist_to_target > 2.0 {
                1.16
            } else {
                1.0
            };
            // Whoever is as big as a car bites from where it is, instead of walking over its prey.
            let closing = desired_vel.dot(dir_to_target);
            let desired_vel = if radius > 1.4 && target.is_some() && dist_to_target < radius * 0.9 && closing > 0.0 { desired_vel - dir_to_target * closing } else { desired_vel };
            let (grip, pace) = if dodge_vel.is_some() || off || kind == ZombieKind::Squid {
                (1.0, 1.0)
            } else {
                super::harm::footing(world.map_id, pos, self.lift[i], desired_vel)
            };
            let eff_blend = if dodge_vel.is_some() { 1.0 - (-20.0 * dt).exp() } else { blend * grip };
            let vel = cur_vel.lerp(desired_vel * (turn_factor * burst * pace), eff_blend);
            let base_max = speed * pace * if kind == ZombieKind::Soldier { HURRY } else if self.is_agile(i) { 1.60 } else { 1.35 };
            let max_speed = dodge_vel.map_or(base_max, |v| base_max.max(v.length()));
            let vel_len_sq = vel.length_squared();
            let clamped_vel = if vel_len_sq > max_speed * max_speed {
                vel * (max_speed / vel_len_sq.sqrt())
            } else {
                vel
            };

            let new_pos = if kind == ZombieKind::Soldier
                && world.map_id != MapId::Devonian
                && !self.storeys
                && (self.mind[i].swim.is_some()
                    || world
                        .water_sample(pos + clamped_vel * dt)
                        .is_some_and(|w| w.swimmable && w.depth < 12.0))
            {
                let p = world.resolve_circle_swimmable(pos + clamped_vel * dt, radius, f32::NEG_INFINITY);
                if let Some(water) = world.water_sample(p).filter(|w| w.swimmable && w.depth >= 0.85) {
                    let base = terrain_height(p.x, p.y);
                    let feet_y = base + self.lift[i];
                    let surface_feet = (water.surface_y - 1.25).max(water.bed_y);
                    let max_feet = (water.surface_y - 0.75).max(water.bed_y);
                    let floor = (water.bed_y + 0.25).min(max_feet);
                    let prev_y = if self.mind[i].swim.is_some() { feet_y } else { feet_y.clamp(floor, max_feet) };
                    let oxygen = self.flesh[i].harm.status.breath();
                    let submerged_before = prev_y < surface_feet - 0.20;
                    if self.mind[i].urgent_surface {
                        if oxygen >= crate::game::allies::OXYGEN_SAFE_RESUME {
                            self.mind[i].urgent_surface = false;
                        }
                    } else if submerged_before && oxygen < crate::game::allies::OXYGEN_URGENT_SURFACE {
                        self.mind[i].urgent_surface = true;
                    }
                    let dy = (surface_feet - prev_y).clamp(-2.4 * dt, 2.4 * dt);
                    let new_y = (prev_y + dy).clamp(floor, max_feet);
                    self.lift[i] = new_y - base;
                    let submerged = new_y < surface_feet - 0.20;
                    self.mind[i].swim = Some(if submerged {
                        crate::game::player::Stance::SwimDive
                    } else {
                        crate::game::player::Stance::SwimSurface
                    });
                    let vy = (new_y - prev_y) / dt.max(0.001);
                    let target_pitch = if submerged {
                        vy.atan2(clamped_vel.length().max(0.25)).clamp(-1.134, 1.134)
                    } else {
                        0.0
                    };
                    self.mind[i].swim_pitch += (target_pitch - self.mind[i].swim_pitch) * (1.0 - (-8.0 * dt).exp());
                    let sub_depth = if submerged {
                        (water.surface_y - new_y).max(crate::game::harm::SWIM_DEPTH)
                    } else {
                        0.0
                    };
                    self.flesh[i].harm.status.submerge(dt, sub_depth);
                } else {
                    if self.mind[i].swim.take().is_some() {
                        self.mind[i].swim_pitch = 0.0;
                        self.mind[i].urgent_surface = false;
                        self.lift[i] = 0.0;
                    }
                    self.flesh[i].harm.status.submerge(dt, 0.0);
                }
                p
            } else {
                if self.mind[i].swim.take().is_some() {
                    self.mind[i].swim_pitch = 0.0;
                    self.mind[i].urgent_surface = false;
                }
                self.advance(i, pos, clamped_vel, target.map(|_| target_pos), heap, world, dt)
            };
            self.vel_x[i] = clamped_vel.x;
            self.vel_z[i] = clamped_vel.y;
            self.pos_x[i] = new_pos.x;
            self.pos_z[i] = new_pos.y;

            let move_speed = clamped_vel.length();
            // Concealed stealth modifier: motionless enemies in bushes/foliage or crouched behind
            // building windows vanish from the motion tracker and visually blend until they move,
            // shoot, take damage, or prey walks within 6.5 m!
            let revealed = dist_to_target < 6.5 || self.hit_flash[i] > 0.1 || self.hold_fire[i] > 0.9 || move_speed > 0.45;
            if revealed {
                self.mind[i].concealed = false;
            } else if (i + self.frame_tick as usize) % 6 == 0 {
                let in_win = kind == ZombieKind::Soldier && self.mind[i].window_post.is_some() && self.mind[i].crouch > 0.45;
                self.mind[i].concealed = in_win || world.in_foliage(new_pos);
            }
            let pr = profile(self.kin(i), kind);
            let anim_rate = if kind == ZombieKind::Soldier {
                self.mind[i].breath.go(dt, move_speed, gait::FULL);
                gait::cadence(move_speed)
            } else {
                pr.anim_rate
            };
            self.walk_phase[i] += dt * move_speed.max(0.5) * anim_rate;

            let face_dir = if target.is_none() && (self.sly || hunter) {
                // Looks where it goes, and around when it stops
                if move_speed > 0.25 { clamped_vel / move_speed } else { Vec2::from_angle(self.clock * 0.7 + i as f32 * 2.4) }
            } else if dist_to_target < 5.0 || aiming {
                dir_to_target
            } else if move_speed > 0.25 {
                clamped_vel / move_speed
            } else {
                dir_to_target
            };
            let target_yaw = face_dir.x.atan2(face_dir.y);
            self.yaw[i] = if kind == ZombieKind::Soldier {
                gait::track(self.yaw[i], target_yaw, self.mind[i].sights, dt)
            } else {
                lerp_angle(self.yaw[i], target_yaw, yaw_blend)
            };

            // Stopped by something that was built: it goes for it.
            if self.sieges && self.attack_cooldown[i] <= 0.0 && target.is_some() && !aiming && dist_to_target > radius + 1.2 {
                let gone = (new_pos - pos).dot(dir_to_target);
                if gone < speed * dt * 0.45 {
                    if let Some(owner) = world.built.owner_near(new_pos, radius + 0.45) {
                        self.batter.push((owner, damage));
                        self.attack_cooldown[i] = pr.cooldown;
                        self.last_attack = Some((kind, new_pos));
                    }
                }
            }

            // Melee attack check (climbing aliens and raptors can reach higher onto vehicle roofs/crates)
            let claw_reach = if kind.is_xeno(self.kin(i)) || kind == ZombieKind::Raptor { 2.5 } else { CLAW_REACH };
            if let Some(k) = target.filter(|&k| kind != ZombieKind::Soldier && prey[k].height - self.lift[i] <= claw_reach && self.level_with(i, prey[k].height) && dist_to_target <= radius + prey[k].radius + 0.42 && self.attack_cooldown[i] <= 0.0
                && (!self.closed || world.in_sight(self.feet(i) + Vec3::Y * 1.1, up_from(prey[k].pos, prey[k].height + 1.1)))) {
                bites.push(Bite { prey: k, damage, infected: kind.infects(self.kin(i)) });
                self.director.record_hit(self.mind[i].pack_id as usize, self.clock);
                // AvP hit-and-run: agile Xeno Runners, Raptors, Mantises & Stalker slash and peel off out of aim cone!
                if !prey[k].down && (hunter || matches!(kind, ZombieKind::Raptor | ZombieKind::Mantis) || (kind == ZombieKind::Runner && kind.is_xeno(self.kin(i)))) {
                    self.mind[i].hit_and_run = 1.45 + 0.55 * self.tint_var[i];
                    self.mind[i].flank_side = -self.mind[i].flank_side.max(-1);
                    if self.mind[i].flank_side == 0 {
                        self.mind[i].flank_side = if i % 2 == 0 { 1 } else { -1 };
                    }
                }
                self.attack_cooldown[i] = pr.cooldown;
                self.last_attack = Some((kind, new_pos));
            }
        }

        self.fly_body(dt, world);
        // Sample resolved positions, not the velocity requested before navigation/collision.
        // This is deliberately after the early-continue-heavy enemy update loop.
        for i in 0..self.kind.len() {
            use super::creature_gait::GaitKind;
            let kind = self.kind[i];
            let gait = match kind {
                ZombieKind::Rex => GaitKind::Rex,
                ZombieKind::Raptor => GaitKind::Raptor,
                ZombieKind::Runner if kind.is_xeno(self.kin(i)) => GaitKind::Runner,
                _ if kind.is_xeno(self.kin(i)) => GaitKind::Alien,
                _ => continue,
            };
            let pos = self.position(i);
            let grounded = self.death_timer[i] < 0.0 && !self.off_ground(i)
                && self.cling(i) == 0 && !self.flesh[i].tumble.active()
                && self.flesh[i].crawl < 0.05 && self.flesh[i].lost == 0
                && matches!(self.mind[i].pounce.stage, PounceStage::Ready);
            self.creature_gait[i].tick(pos, self.scale[i], dt, gait, grounded, self.yaw[i]);
        }
        // O(1) each, via swap_remove
        self.clear_bodies();

        // Re-sync grid after movement & removals so bullet raycasts right after update stay exact.
        self.rebuild_grid();
    }

    /// Fast, nimble creatures that weave, burst-sprint and juke laterally under fire.
    fn is_agile(&self, i: usize) -> bool {
        let kind = self.kind[i];
        !self.flesh[i].harm.crippled() && (kind.is_xeno(self.kin(i)) && kind != ZombieKind::Brute
            || matches!(kind, ZombieKind::Runner | ZombieKind::Raptor | ZombieKind::Mantis | ZombieKind::Scarab))
    }

    /// Whether this kind jumps/climbs over walls and vehicles, and how high.
    fn spring(&self, i: usize) -> f32 {
        let kind = self.kind[i];
        if kind.is_xeno(self.kin(i)) && kind != ZombieKind::Brute {
            return leap::XENO_CLIMB;
        }
        match kind {
            ZombieKind::Soldier | ZombieKind::Mantis => leap::CLIMB,
            ZombieKind::Runner | ZombieKind::Raptor => leap::VAULT,
            _ => 0.0,
        }
    }

    /// The way of hostile `i`, by the run-up of a jump when that is shorter than going around.
    #[allow(clippy::too_many_arguments)]
    fn jump(&mut self, i: usize, dt: f32, goal: Option<Vec2>, height: f32, way: Vec2, world: &World, nav: &Nav, budget: &mut u32) -> Vec2 {
        let spring = self.spring(i);
        if spring == 0.0 || self.lift[i] != 0.0 || self.off_ground(i) || self.flesh[i].harm.crippled() {
            return way;
        }
        let pos = self.position(i);
        let mut m = self.mind[i];
        m.leap_look -= dt;
        if m.leap.is_none() && m.leap_look <= 0.0 && *budget > 0 && height.abs() < 1.0 {
            if let Some(goal) = goal {
                *budget -= 1;
                m.leap_look = 0.5;
                m.leap = leap::plan(world, nav, pos, goal, spring);
            }
        }
        let mut way = way;
        if let Some(mut l) = m.leap {
            if let Some(at) = l.run_up() {
                m.leap = l.approach(dt, pos, &mut m.breath).then_some(l);
                let to = at - pos;
                way = to.normalize_or_zero() * (to.length() * 8.0).clamp(0.8, self.speed[i]);
            }
        }
        self.mind[i] = m;
        way
    }

    /// Soldier `i` throws a grenade at somebody behind cover, now and then.
    fn consider_grenade(&mut self, i: usize, dt: f32, target: Vec2, prey: &Prey, world: &World) {
        self.mind[i].toss -= dt;
        let pos = self.position(i);
        if self.toss > 0.0 || self.mind[i].toss > 0.0 || !TOSS.contains(&pos.distance(target)) || self.map_id == MapId::Normandy {
            return;
        }
        self.mind[i].toss = 1.5;
        if self.lift[i] != 0.0 || prey.height > 0.5 || prey.stealth {
            return;
        }
        let (feet, at) = (self.feet(i), up_from(target, prey.height));
        // Flush covered OR statically camping players with grenades!
        let camp_flush = self.director.camp_pressure > 0.35;
        let min_shelter = if camp_flush { 0.15 } else { 0.4 };
        if cover::shelter(world, feet + Vec3::Y * 1.45, at, prey.tall) < min_shelter {
            return;
        }
        // Not next to one of their own
        let mut near = false;
        self.grid.for_each_in_radius(target - self.grid_at, 6.5, |j| near |= j < self.kind.len() && self.fights(j) && self.kind[j] == ZombieKind::Soldier);
        let from = feet + Vec3::Y * 1.6;
        if near || !munitions::lob_clears(world, from, at) {
            return;
        }
        self.throws.push((from, at));
        self.toss = if camp_flush { TOSS_REST * 0.65 } else { TOSS_REST };
        self.mind[i].toss = if camp_flush { 12.0 } else { 20.0 };
        (self.hold_fire[i], self.attack_cooldown[i]) = (1.0, 1.2);
    }

    /// Everybody in sight of `center` reels for up to `seconds`.
    pub fn stun(&mut self, center: Vec3, radius: f32, seconds: f32, world: &World) {
        for i in 0..self.death_timer.len() {
            let d = self.feet(i).distance(center);
            if self.death_timer[i] >= 0.0 || d > radius || self.kind[i].is_heavy() || !world.seen(center + Vec3::Y * 0.3, self.feet(i) + Vec3::Y * 1.2) {
                continue;
            }
            self.stagger[i] = self.stagger[i].max(seconds * (1.0 - 0.5 * d / radius));
            self.hold_fire[i] = 0.0;
        }
    }

    /// Soldier `i` fires at prey `k` if no wall is in between.
    #[allow(clippy::too_many_arguments)]
    fn shoot_rifle(&mut self, i: usize, pos: Vec2, k: usize, target: Vec2, prey: &Prey, world: &World, bites: &mut Vec<Bite>) {
        let mut rng = crate::game::dice::dice();
        let on_ground = |p: Vec2| Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
        let d = target - pos;
        let arm = self.arm[i];
        let how = drill(arm);
        let muzzle = soldier::leaning_muzzle(self.feet(i), d.x.atan2(d.y), arm, self.mind[i].crouch * (1.0 - self.flesh[i].crawl), self.flesh[i].crawl, self.mind[i].tilt);
        let mut exposure = prey.exposure;
        let feet = on_ground(target) + Vec3::Y * prey.height;
        // What stands next to the prey takes the bullets for the part of the body it hides.
        let mut hid = cover::shelter(world, muzzle, feet, prey.tall);
        let walled = |at: Vec3| {
            let to = at - muzzle;
            let range = to.length().max(0.1);
            // A low wall next to the prey is already in `hid`.
            world.hulls.iter().any(|h| h.vel.length_squared() < 0.25 && h.hit(muzzle, to / range, range).is_some())
                || matches!(world.trace(muzzle, to / range, range - 0.6), Some((_, Surface::Wall))) || world.trace_low(muzzle, to / range, (range - cover::HUG).max(0.0)).is_some()
        };
        let mut chest = feet + Vec3::Y * (0.2 + exposure);
        let mut closed = walled(chest);
        if closed && hid < 1.0 {
            // Over the wall only the head shows.
            chest = feet + Vec3::Y * prey.tall * 0.94;
            closed = walled(chest);
        }
        if prey.lean != Vec2::ZERO && (closed || hid >= 1.0) {
            // Around a corner, the part that comes out.
            let head = feet + Vec3::new(prey.lean.x, prey.tall * 0.88, prey.lean.y);
            if !walled(head) {
                (chest, closed, hid) = (head, false, 0.0);
                exposure *= lean::SHOWS;
            }
        }
        let to = chest - muzzle;
        let range = to.length().max(0.1);
        if closed {
            self.hold_fire[i] = 0.0;
            self.attack_cooldown[i] = 0.35;
            if self.mind[i].nook.is_some_and(|n| n.is_low() || n.peek.distance_squared(n.at) < 0.01) {
                self.mind[i].nook_time -= 2.5;
            }
            return;
        }
        let blind = if self.hazy(pos, target) { 0.12 } else { 1.0 };
        let aim = self.mind[i].sights;
        let aim_mult = 0.62 + 0.53 * aim;
        let suppress_mult = 1.0 - 0.55 * self.mind[i].suppressed;
        let hit = rng.gen::<f32>() < how.luck * aim_mult * suppress_mult * exposure * (1.0 - 0.95 * hid) * blind * (1.0 - range / how.falloff).max(0.1);
        let end = if hit {
            bites.push(Bite { prey: k, damage: how.damage, infected: false });
            self.director.record_hit(self.mind[i].pack_id as usize, self.clock);
            chest
        } else {
            let wide = 2.3 * (range / RIFLE_RANGE).clamp(1.0, 1.8);
            let mut off = || rng.gen_range(-wide..wide);
            muzzle + (to + Vec3::new(off(), off() * 0.7 + 0.3, off())) * if range > 60.0 { 1.08 } else { 1.5 }
        };
        self.ammo[i] = self.ammo[i].saturating_sub(1);
        self.shots.push(EnemyShot { arm, muzzle, end });
        self.mind[i].quiet = 0.0;
        self.hold_fire[i] = 1.6;
        // Short bursts
        self.attack_cooldown[i] = if rng.gen::<f32>() < how.pause.0 { rng.gen_range(how.pause.1..how.pause.2) } else { how.beat };
    }

    /// The first living hostile that a ray reaches within `range`: index, zone and distance.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(usize, Zone, f32)> {
        /// Reach of the largest body around its feet.
        const REACH: f32 = 3.6;
        const STEP: f32 = 3.0;
        let len = self.death_timer.len();
        let mut best: Option<(usize, Zone, f32)> = None;
        let mut s = 0.0;
        while s <= range + STEP {
            if best.is_some_and(|b| b.2 < s - REACH) {
                break;
            }
            let p = origin + dir * s;
            self.grid.for_each_in_radius(Vec2::new(p.x, p.z) - self.grid_at, REACH, |i| {
                if i >= len || self.death_timer[i] >= 0.0 {
                    return;
                }
                if let Some((zone, t)) = self.met(i, origin, dir) {
                    if t <= range && best.map_or(true, |b| t < b.2) {
                        best = Some((i, zone, t));
                    }
                }
            });
            s += STEP;
        }
        best
    }

    /// Where a ray meets hostile `i`.
    fn met(&self, i: usize, origin: Vec3, dir: Vec3) -> Option<(Zone, f32)> {
        if self.flesh[i].tumble.active() {
            return self.flesh[i].tumble.trace(origin, dir);
        }
        let (body, ground) = self.volumes(i);
        ballistics::hit(&body, ground, self.yaw[i], self.scale[i], origin, dir)
    }

    fn volumes(&self, i: usize) -> (ballistics::Body, Vec3) {
        let side = lean::right_of(self.yaw[i]) * self.mind[i].tilt * lean::OUT * 0.6;
        (self.lying(i, ballistics::body(self.kin(i), self.kind[i])), self.feet(i) + Vec3::new(side.x, -KNEEL * self.mind[i].crouch * (1.0 - self.flesh[i].crawl), side.y))
    }

    /// Senses of hostile `i`, as the player set them.
    fn senses(&self, i: usize) -> Senses {
        self.tuning.apply(if self.home[i] == HUNTER { senses::STALKER } else { senses::hostile(self.kin(i), self.kind[i], self.arm[i]) })
    }

    pub fn wits(&self, i: usize) -> Wits {
        if self.home[i] == HUNTER { Wits::Hunter } else { Wits::of(self.kind[i], self.kind[i].is_xeno(self.kin(i))) }
    }

    /// Way of hostile `i` toward a prey at `goal`: routes via dual-pincer threat-weighted flow fields
    /// (`prey_flank` left / `prey_flank_r` right / `prey_breach`) guided by Half-Life 2 attack slots
    /// and Pack Director Anvil+Hammer orders, with open-ground serpentine weaving for agile beasts.
    fn chase(&self, i: usize, goal: Vec3, slot: crate::game::director::AttackSlot, nav: &mut Nav) -> Vec2 {
        let pos = self.position(i);
        let goal2 = Vec2::new(goal.x, goal.z);
        let wits = self.wits(i);
        let pack_idx = (self.mind[i].pack_id as usize) % crate::game::director::PACKS;
        let pack = self.director.packs[pack_idx];
        let flank_side = if slot.flank_side() != 0 {
            slot.flank_side()
        } else if pack.phase == PackPhase::Adapted && !self.kind[i].is_heavy() {
            if pack.flank_sign >= 0.0 { 1 } else { -1 }
        } else {
            self.mind[i].flank_side
        };
        let committed_flank = self.mind[i].flank_commit > 0.0 || self.mind[i].schedule == ScheduleId::FlankCommit;
        // Committed flankers, non-frontal slots, and fast infected Runners route around heavy fire lanes.
        let fast_runner = self.kind[i] == ZombieKind::Runner;
        let use_flank = !self.storeys
            && (committed_flank
                || flank_side != 0
                || fast_runner
                || wits != Wits::Drone);
        let eff_courage = if committed_flank || flank_side != 0 {
            wits.courage().min(14)
        } else if fast_runner && wits == Wits::Drone {
            50
        } else {
            wits.courage()
        };

        let way = if self.storeys {
            nav.hunt_to(self.feet(i), goal)
        } else if nav.has_breachable() && (self.kind[i].is_heavy() || nav.is_shut(pos)) {
            let bp = wits::breach_power(self.kind[i], self.kind[i].is_xeno(self.kin(i)));
            nav.hunt_breach(pos, goal2, bp).0
        } else if use_flank {
            nav.hunt_flank_side(pos, goal2, eff_courage, flank_side)
        } else {
            nav.hunt_to(self.feet(i), goal)
        };
        if self.storeys {
            return way;
        }
        let to = goal2 - pos;
        let d = to.length();
        let agile = self.is_agile(i);
        let base_angle = wits.flank();
        // Open-ground pincer curve + active serpentine weaving (no longer aborted by a 0.96 early return!).
        if base_angle > 0.0 && FLANK.contains(&d) && !self.kind[i].is_heavy() {
            let lane = if flank_side != 0 {
                flank_side as f32 * if committed_flank { 1.25 } else { 1.05 }
            } else {
                0.0
            };
            let freq = 2.4 + (self.tint_var[i] - 0.86) * 2.8;
            let wave = (self.clock * freq + i as f32 * 1.9).sin();
            let weave = if agile && (self.mind[i].suppressed > 0.15 || self.hp[i] < self.max_hp[i]) { 0.34 } else { 0.16 };
            let angle = (lane * base_angle + weave * wave) * ((d - FLANK.start) / 6.0).min(1.0);
            // If `way` is already strongly curving around a wall/killzone, blend only the weave so we stay on the path.
            let apply = if way.dot(to) < 0.85 * d { weave * wave * 0.6 } else { angle };
            let side = Vec2::from_angle(apply).rotate(way);
            return if nav.clear(pos, pos + side * FLANK_ROOM) { side } else { way };
        }
        // Infected spill around a blocked front rank instead of pushing it forward.
        if self.wits(i) == Wits::Drone && matches!(self.kind[i], ZombieKind::Shambler | ZombieKind::Runner)
            && (2.2..10.0).contains(&d)
        {
            let mut blocked = false;
            self.grid.for_each_in_radius(pos - self.grid_at, 2.0, |j| {
                if j != i && !blocked && self.death_timer[j] < 0.0 {
                    let delta = self.position(j) - pos;
                    blocked = (0.1..1.9).contains(&delta.dot(way)) && delta.dot(way.perp()).abs() < 0.72;
                }
            });
            if blocked {
                let side = Vec2::from_angle(if i % 2 == 0 { 0.85 } else { -0.85 }).rotate(way);
                if nav.clear(pos, pos + side * 1.8) {
                    return side;
                }
            }
        }
        if agile && (4.5..24.0).contains(&d) && (self.hp[i] < self.max_hp[i] || self.kind[i] == ZombieKind::Scarab || self.mind[i].suppressed > 0.15) {
            // Fast infected runners weave laterally once under fire.
            let freq = 2.6 + (self.tint_var[i] - 0.86) * 3.0;
            let wave = (self.clock * freq + i as f32 * 1.9).sin();
            let side = Vec2::from_angle(wave * 0.42).rotate(way);
            return if nav.clear(pos, pos + side * FLANK_ROOM) { side } else { way };
        }
        if self.kind[i] == ZombieKind::Soldier && (8.0..34.0).contains(&d) {
            // Enemy riflemen angle slightly when advancing in the open.
            let flank_sign = if self.mind[i].flank_side < 0 { -1.0 } else { 1.0 };
            let wave = (self.clock * 1.2 + i as f32 * 2.1).sin();
            let side = Vec2::from_angle(flank_sign * 0.28 + wave * 0.14).rotate(way);
            return if nav.clear(pos, pos + side * 2.6) { side } else { way };
        }
        way
    }

    /// Looks and listens for those who hide. Everybody else is known to all, as in any wave.
    fn perceive(&mut self, dt: f32, player: Vec2, prey: &[Prey], world: &World) {
        self.sly = prey.iter().any(|p| p.stealth);
        self.alarmed = false;
        if !self.sly {
            self.rumor = player;
            if self.hunter().is_none() {
                self.noises.clear();
                return;
            }
        }
        if self.closed {
            self.rumor = player;
        }
        self.alarms.clear();
        for i in 0..self.death_timer.len() {
            if !self.fights(i) || !self.seeks(i) || self.ducted(i) {
                continue;
            }
            let hunter = self.home[i] == HUNTER;
            if hunter && self.stalk.blind {
                (self.mind[i].aware, self.mind[i].trail) = (0.0, 0.0);
                continue;
            }
            let pos = self.position(i);
            let s = self.senses(i);
            let mut m = self.mind[i];
            let was = m.aware;
            let eye = self.feet(i) + Vec3::Y * if self.hangs(i) { 0.35 } else { 1.5 * self.scale[i].min(1.6) - KNEEL * m.crouch };
            for n in &self.noises {
                let reach = n.reach * s.hearing;
                let d2 = n.at.distance_squared(pos);
                // The wall only matters in the outer part of the reach, and to whoever was not warned yet.
                let near = d2 < (reach * senses::MUFFLED).powi(2);
                if m.aware < 1.0 && d2 < reach * reach && (near || m.aware < 0.45 && world.in_sight(eye, up_from(n.at, 1.4))) {
                    // Between walls the way there is longer, and whoever is close goes for it.
                    (m.lead, m.trail, m.aware) = (n.at, s.memory + if self.closed { d2.sqrt() * 0.4 } else { 0.0 }, m.aware.max(if self.closed { 0.75 } else { 0.5 }));
                }
            }
            m.trail = (m.trail - dt).max(0.0);
            m.look -= dt;
            if m.look <= 0.0 {
                m.look += LOOK;
                let ahead = Vec2::new(self.yaw[i].sin(), self.yaw[i].cos());
                let mut gain = 0.0f32;
                for p in prey.iter().filter(|p| p.stealth || hunter) {
                    let to = p.pos - pos;
                    let d = to.length();
                    // Once it has found somebody it no longer loses them for a detail.
                    let glance = senses::glance(&s, ahead, to, d);
                    let range = s.sight * glance * p.shows * if m.aware >= 1.0 { 1.35 } else { 1.0 };
                    let feet = up_from(p.pos, p.height);
                    if d < senses::TOUCH && self.level_with(i, p.height) && (!self.closed || world.in_sight(eye, feet + Vec3::Y * 1.0)) {
                        gain = 1.0;
                    } else if d < range && !self.hazy(pos, p.pos) {
                        let open = 1.0 - cover::shelter(world, eye, feet, p.tall);
                        if open <= 0.0 || d > range * (0.4 + 0.6 * open) || !(world.seen(eye, feet + Vec3::Y * p.tall * 0.94) || world.seen(eye, feet + Vec3::Y * p.tall * 0.5)) {
                            continue;
                        }
                        // From three seconds at the limit to a third of a second face to face.
                        gain = gain.max(self.tuning.pace() * LOOK / (0.3 + 2.7 * (d / range).powi(2)));
                    } else if d < p.steps * s.hearing && (d < p.steps * s.hearing * senses::MUFFLED || world.in_sight(eye, feet + Vec3::Y * 0.6)) {
                        if m.aware < 1.0 {
                            (m.lead, m.trail, m.aware) = (p.pos, s.memory, (m.aware + 0.12).min(0.9));
                        }
                        continue;
                    } else {
                        continue;
                    }
                    m.heading = if was >= 1.0 { (p.pos - m.lead) / LOOK } else { Vec2::ZERO };
                    (m.lead, m.trail) = (p.pos, s.memory);
                }
                m.aware = if gain > 0.0 { (m.aware + gain).min(1.0) } else if m.aware >= 1.0 {
                    // Out of sight: it goes to where it saw them last, or to where they were going.
                    let gone = wits::foresee(m.lead, m.heading, self.wits(i).foresight());
                    if world.settle(gone, self.radius[i], self.feet(i).y).distance_squared(gone) < 0.01 {
                        m.lead = gone;
                    }
                    0.8
                } else {
                    (m.aware - LOOK * if m.trail > 0.0 { 0.04 } else { 0.25 }).max(0.0)
                };
            }
            self.alarmed |= self.sly && m.aware >= 1.0;
            self.mind[i] = m;
            if m.aware >= 1.0 && was < 0.8 && !hunter {
                self.alarms.push(i);
            }
        }
        // Whoever finds somebody tells the others: the cleverer, the farther (O(1) spatial grid).
        let len = self.mind.len();
        for k in 0..self.alarms.len() {
            let i = self.alarms[k];
            let (at, lead) = (self.position(i), self.mind[i].lead);
            let wits = self.wits(i);
            let reach = wits.call();
            let mut alerted = [0usize; 32];
            let mut na = 0usize;
            self.grid.for_each_in_radius(at - self.grid_at, reach, |j| {
                if j < len && na < alerted.len() && self.death_timer[j] < 0.0 && self.wits(j) == wits && self.mind[j].aware < 0.7 {
                    alerted[na] = j;
                    na += 1;
                }
            });
            for &j in &alerted[..na] {
                let memory = self.senses(j).memory;
                let m = &mut self.mind[j];
                (m.lead, m.trail, m.aware) = (lead, memory, 0.7);
            }
        }
        self.noises.clear();
    }

    /// Way of a hostile that hunts nobody: to the last thing it noticed, or on patrol around the
    /// last place where the prey was known to be. As a share of its speed.
    fn search(&self, i: usize, pos: Vec2, nav: &mut Nav) -> Vec2 {
        let m = &self.mind[i];
        if m.trail > 0.0 {
            let goal = wits::sweep(m.lead, self.senses(i).memory - m.trail, self.wits(i).sweep(), i as f32 * 2.4);
            return if pos.distance_squared(goal) > 4.0 { nav.hunt(pos, goal) * if m.aware >= 0.7 { 0.85 } else { 0.5 } } else { Vec2::ZERO };
        }
        let beat = (self.clock / 11.0 + i as f32 * 0.37).floor();
        let h = (i as f32 * 12.9898 + beat * 78.233).sin() * 43758.547;
        let h = h - h.floor();
        let goal = self.rumor + Vec2::from_angle(h * std::f32::consts::TAU * 7.0) * (8.0 + 22.0 * h);
        if goal.distance_squared(pos) > 4.0 { (goal - pos).normalize_or_zero() * 0.32 } else { Vec2::ZERO }
    }

    /// Way of the stalker while it sees nobody: to what it noticed, around that place, or to where
    /// the director sends it. As a share of its speed.
    fn prowl(&self, i: usize, pos: Vec2, nav: &mut Nav) -> Vec2 {
        let m = &self.mind[i];
        let (goal, pace) = if self.stalk.blind {
            (self.stalk.goal, 0.90)
        } else if m.trail > 0.0 {
            // Straight to the place, and then along a widening turn around it
            let goal = wits::sweep(m.lead, self.senses(i).memory - m.trail, Wits::Hunter.sweep(), m.lead.x);
            (goal, if m.aware >= 0.7 { 0.75 } else { 0.45 })
        } else {
            (self.stalk.goal, 0.40)
        };
        if goal.distance_squared(pos) < 1.5 {
            return Vec2::ZERO;
        }
        let from = self.feet(i);
        nav.steer_to(from, up_from(goal, 0.0)) * pace
    }

    /// Last places that somebody is going to look at, for the field of paths. They come apart.
    pub fn leads(&self, out: &mut [Vec2]) -> usize {
        let mut n = 0;
        for (m, _) in self.mind.iter().zip(&self.death_timer).filter(|(m, d)| m.trail > 0.0 && **d < 0.0) {
            if n == out.len() {
                break;
            }
            if !out[..n].iter().any(|p| p.distance_squared(m.lead) < 9.0) {
                out[n] = m.lead;
                n += 1;
            }
        }
        n
    }

    /// Killzone 2 / EQS Dynamic Tactical Position cover for enemy soldiers, tactical machines, and spitters:
    /// uses building corners, parked cars, rubble, crates, and sandbags; routes around obstacles;
    /// falls back to `cover::find_hide` within 22 m so units never stand exposed; avoids bullet/corpse killzones;
    /// ducks rhythmically between bursts, when pinned down, or while reloading; leans out of corners;
    /// and bounds cover-to-cover on flank slots.
    fn take_nook(&mut self, i: usize, dt: f32, target: Option<Vec2>, world: &World, nav: &Nav, budget: &mut u32) -> Option<Vec2> {
        const NEAR: f32 = 18.0;
        let pos = self.position(i);
        let mut m = self.mind[i];
        m.nook_time -= dt;
        m.peek_cd = (m.peek_cd - dt).max(0.0);
        let is_spitter = self.kind[i] == ZombieKind::Spitter;
        let (min_d, range) = if is_spitter { (8.5, 28.0) } else { (5.5, drill(self.arm[i]).range) };
        let threat = target.filter(|t| (min_d..range).contains(&t.distance(pos)));
        let there = m.nook.is_some_and(|n| n.at.distance_squared(pos) < 0.55 || n.peek.distance_squared(pos) < 0.55);
        let flanked = there && m.nook.zip(threat).is_some_and(|(n, t)| {
            // Check shelter at the cover spot `n.at`, not while stepping out to `n.peek` to fire.
            let eye = Vec3::new(t.x, terrain_height(t.x, t.y) + 1.45, t.y);
            let spot_feet = Vec3::new(n.at.x, terrain_height(n.at.x, n.at.y) + self.lift[i], n.at.y);
            cover::shelter(world, eye, spot_feet, cover::body_height(1.0, 0.0)) < 0.25
        });
        // Reloading or suppressed in the open: search for cover immediately!
        if m.nook.is_none() && (self.reload[i] > 0.0 || m.suppressed > PINNED) {
            m.nook_time = m.nook_time.min(0.0);
        }
        m.quiet = if threat.is_some() { m.quiet + dt } else { 0.0 };
        // After cover that was useless it goes forward until it can fire, or until it is pinned down.
        let wants = m.quiet < USELESS || self.reload[i] > 0.0 || m.suppressed > PINNED;
        if threat.is_none() || flanked {
            if m.nook.take().is_some() {
                // Flanked: search for fresh cover right away on this same frame!
                m.nook_time = 0.0;
            }
        }
        let cost = |at: Vec2| {
            // Whoever hugs a wall stands on one of its blocked cells: that is fine with a clear way there.
            let way = if nav.clear(pos, at) { 0.0 } else if nav.is_blocked(at) { f32::INFINITY } else { 2.5 };
            way + nav.tactical.lethal_at(at) as f32 * 0.08
        };
        if let Some(threat) = threat.filter(|_| wants && m.nook.is_none() && m.nook_time <= 0.0 && *budget > 0 && self.lift[i] <= 0.1) {
            *budget -= 1;
            let s = Search { from: pos, threat, anchor: pos, leash: NEAR, gap: 6.0, low_only: false, advance: 0.0, foe: true };
            let mut others = [Vec2::INFINITY; 8];
            let near = self.mind.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, m)| m.nook).filter(|n| n.at.distance_squared(pos) < 256.0);
            others.iter_mut().zip(near).for_each(|(o, n)| *o = n.at);
            // Killzone 2 / EQS scoring: allow rounding corners/cars (`!is_blocked`) and penalize lethal killzones!
            // Fall back to `cover::find_hide` within 22 m so soldiers still take cover behind cars/walls/rocks.
            m.nook = cover::find(world, &s, &others, &cost).or_else(|| {
                let hide = Search { leash: 22.0, ..s };
                cover::find_hide(world, &hide, &others, &cost)
            });
            m.nook_time = if m.nook.is_some() { 6.0 + 4.0 * self.tint_var[i] } else { 0.8 };
        } else if m.nook.is_some() && !flanked && !wants {
            // Nothing to shoot at from there.
            m.nook = None;
            m.nook_time = 0.0;
        } else if m.nook.is_some() && m.nook_time <= 0.0 && !flanked {
            // Hold good cover instead of walking into the open; flank-slot soldiers bound cover-to-cover
            // (`advance: 4.5`) when unsuppressed, while frontal soldiers only upgrade pure-hide spots to firing cover.
            let pure_hide = m.nook.is_some_and(|n| !n.is_low() && n.peek.distance_squared(n.at) < 0.01);
            if m.suppressed < 0.25 && (m.flank_side != 0 || pure_hide) && *budget > 0 && self.lift[i] <= 0.1 {
                let adv = if m.flank_side != 0 && !pure_hide { 4.5 } else { 0.0 };
                let min_bound = if adv > 0.0 { 13.0 } else { min_d };
                if let Some(t) = threat.filter(|t| t.distance(pos) > min_bound) {
                    *budget -= 1;
                    let s = Search { from: pos, threat: t, anchor: pos, leash: NEAR, gap: 6.5, low_only: false, advance: adv, foe: true };
                    let mut others = [Vec2::INFINITY; 8];
                    let near = self.mind.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, m)| m.nook).filter(|n| n.at.distance_squared(pos) < 256.0);
                    others.iter_mut().zip(near).for_each(|(o, n)| *o = n.at);
                    if let Some(better) = cover::find(world, &s, &others, &cost) {
                        m.nook = Some(better);
                    }
                }
            }
            m.nook_time = 5.0 + 4.0 * self.tint_var[i];
        }
        let there = m.nook.is_some_and(|n| n.at.distance_squared(pos) < 0.55 || n.peek.distance_squared(pos) < 0.55);
        let cd_limit = if is_spitter { 0.45 } else { 0.35 };
        let must_duck = self.reload[i] > 0.0 || m.suppressed > PINNED || self.attack_cooldown[i] > cd_limit;
        if there && self.attack_cooldown[i] > cd_limit && m.peek_cd <= 0.0 {
            let jitter = ((self.tint_var[i] - 0.86) / 0.28).clamp(0.0, 1.0);
            // Not longer than the pause itself, or it would stay down through the next burst.
            m.peek_cd = (0.65 + 0.50 * jitter).min(self.attack_cooldown[i]);
        }
        let peeking = there && !must_duck && m.peek_cd <= 0.0;
        // Behind cover: crouch fully (`1.0`) and untilt (`0.0`) whenever not actively peeking to fire.
        // Without cover: kneel under fire or while reloading at range; never crouch-walk while sprinting to cover.
        let down = if there {
            !peeking || m.nook.is_some_and(|n| n.fire() == crate::game::player::Stance::Crouched)
        } else {
            m.nook.is_none() && (self.reload[i] > 0.0 || m.suppressed > PINNED) && threat.is_some_and(|t| t.distance(pos) > 10.0)
        };
        let out = m.nook.filter(|n| peeking && !n.is_low() && n.peek.distance_squared(n.at) > 0.01);
        let down = down && out.is_none();
        m.tilt += (out.map_or(0.0, |n| n.side(self.yaw[i])) - m.tilt) * (1.0 - (-8.0 * dt).exp());
        m.crouch += (down as u32 as f32 - m.crouch) * (1.0 - (-9.0 * dt).exp());
        self.mind[i] = m;
        m.nook.map(|n| if out.is_some() { n.peek } else { n.at })
    }

    /// Suppresses all living hostiles near a bullet path from `muzzle` to `end` using `SpatialGrid`
    /// (O(path_len) instead of O(N)) and queues smart hostiles for an urgent tactical rethink.
    pub fn suppress_near(&mut self, muzzle: Vec3, end: Vec3, strength: f32) {
        let (a, b) = (Vec2::new(muzzle.x, muzzle.z), Vec2::new(end.x, end.z));
        let d = b - a;
        let len_m = d.length().min(60.0);
        let d_len2 = d.length_squared().max(1e-3);
        let count = self.death_timer.len();
        let steps = ((len_m / 3.5).ceil() as usize).clamp(1, 18);
        let inv = 1.0 / steps as f32;
        let mut hits = [0usize; 24];
        let mut nh = 0usize;
        for s in 0..=steps {
            let probe = a + d * (s as f32 * inv);
            self.grid.for_each_in_radius(probe - self.grid_at, 3.0, |i| {
                if i >= count || self.death_timer[i] >= 0.0 || nh >= hits.len() {
                    return;
                }
                let p = Vec2::new(self.pos_x[i], self.pos_z[i]);
                let t = ((p - a).dot(d) / d_len2).clamp(0.0, 1.0);
                if (a + d * t).distance_squared(p) < 2.6 * 2.6 && !hits[..nh].contains(&i) {
                    hits[nh] = i;
                    nh += 1;
                }
            });
        }
        for &i in &hits[..nh] {
            let was = self.mind[i].suppressed;
            self.mind[i].suppressed = (was + strength).min(1.0);
            if was < 0.22 && self.mind[i].suppressed >= 0.22 && self.urgent_len < self.urgent_think.len() {
                self.urgent_think[self.urgent_len] = i;
                self.urgent_len += 1;
            }
            // Near-miss reactive dodge: agile predators & soldiers juke sideways when bullets whip past!
            if self.mind[i].juke_cd <= 0.0 && (self.is_agile(i) || self.kind[i] == ZombieKind::Soldier) {
                self.mind[i].juke = Some(a);
                self.mind[i].juke_cd = 2.2;
            }
        }
    }

    /// True if hostile `i` can perform a Dead Space / AvP surprise burrow or vent/grate ambush behind the player.
    fn can_burrow_ambush(&self, i: usize) -> bool {
        let kind = self.kind[i];
        matches!(kind, ZombieKind::Worm | ZombieKind::Scarab | ZombieKind::Lurker | ZombieKind::Mantis)
            || (kind.is_xeno(self.kin(i)) && matches!(kind, ZombieKind::Shambler | ZombieKind::Runner | ZombieKind::Warrior))
    }

    /// Steps a generalized Dead Space / AvP surprise ambush (burrow on soft ground, vent/grate on stations & cities):
    /// stage 1 = slip in (0.45 s), stage 2 = hidden transit, stage 3 = 0.80 s telegraph (`Sign::Burst` / `Sign::Duct` + hiss),
    /// stage 4 = dormant floor-lurker sleeper (hidden & radar-invisible until prey walks within 9.0 m!).
    fn step_burrow_ambush(&mut self, i: usize, dt: f32, prey: &[Prey], world: &World) -> bool {
        let deep = -3.0 * self.scale[i];
        let pos = self.position(i);
        let is_vent = !world.soft_ground(pos);
        match self.mind[i].burrow_stage {
            4 => {
                // Dormant floor/resin sleeper: invisible on motion tracker & submerged until prey gets close!
                self.lift[i] = -1.65 * self.scale[i];
                (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                self.mind[i].concealed = true;
                self.mind[i].sched_timer -= dt;
                let near_prey = prey.iter().any(|p| p.pos.distance_squared(pos) < 9.0 * 9.0);
                if near_prey || self.mind[i].suppressed > 0.15 || self.hit_flash[i] > 0.0 || self.mind[i].sched_timer <= 0.0 {
                    self.mind[i].burrow_stage = 3;
                    self.mind[i].sched_timer = 0.50; // Snappy surprise eruption telegraph!
                    self.mind[i].concealed = false;
                    let at = Vec3::new(pos.x, terrain_height(pos.x, pos.y), pos.y);
                    self.signs.push(if is_vent { Sign::Duct(at) } else { Sign::Burst(at) });
                    if self.hiss_cd <= 0.0 {
                        self.pack_hiss = Some((at + Vec3::Y * 1.1, true));
                        self.hiss_cd = 1.4;
                    }
                }
                true
            }
            1 => {
                // Slipping into soft ground or a floor/wall vent grate
                self.lift[i] = (self.lift[i] - 7.5 * dt).max(deep);
                (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
                if self.lift[i] <= deep * 0.9 {
                    self.mind[i].burrow_stage = 2;
                    let at = Vec3::new(pos.x, terrain_height(pos.x, pos.y), pos.y);
                    self.signs.push(if is_vent { Sign::Duct(at) } else { Sign::Furrow(at) });
                }
                true
            }
            2 => {
                // Hidden transit toward the Director's blind-spot exit behind the player
                self.lift[i] = deep;
                self.stagger[i] = 0.0;
                let goal = self.mind[i].burrow_goal;
                let to = goal - pos;
                let d = to.length();
                if d <= 1.2 {
                    self.mind[i].burrow_stage = 3;
                    self.mind[i].sched_timer = 0.80; // Mandatory fair audio/visual telegraph before eruption
                    let at = Vec3::new(pos.x, terrain_height(pos.x, pos.y), pos.y);
                    self.signs.push(if is_vent { Sign::Duct(at) } else { Sign::Burst(at) });
                    if self.hiss_cd <= 0.0 {
                        self.pack_hiss = Some((at + Vec3::Y * 1.1, true));
                        self.hiss_cd = 1.6;
                    }
                } else {
                    let step_v = to / d * 8.0;
                    let next = (pos + step_v * dt).clamp(Vec2::splat(-world.arena_half_size + 2.0), Vec2::splat(world.arena_half_size - 2.0));
                    (self.pos_x[i], self.pos_z[i]) = (next.x, next.y);
                    (self.vel_x[i], self.vel_z[i]) = (step_v.x, step_v.y);
                    self.yaw[i] = step_v.x.atan2(step_v.y);
                    if !is_vent && (self.clock * 6.0) as i32 != ((self.clock - dt) * 6.0) as i32 {
                        self.signs.push(Sign::Furrow(Vec3::new(next.x, terrain_height(next.x, next.y), next.y)));
                    }
                }
                true
            }
            3 => {
                // Telegraphing eruption (0.80 s): dirt fountain or clanking vent steam gives a fair reaction window
                self.mind[i].sched_timer -= dt;
                self.lift[i] = (self.lift[i] + 3.8 * dt).min(0.0);
                if self.mind[i].sched_timer <= 0.0 {
                    self.lift[i] = 0.0;
                    self.mind[i].burrow_stage = 0;
                    self.mind[i].schedule = ScheduleId::Advance;
                    self.director.release_ambush();
                    let at = Vec3::new(pos.x, terrain_height(pos.x, pos.y), pos.y);
                    self.signs.push(if is_vent { Sign::Duct(at) } else { Sign::Burst(at) });
                }
                true
            }
            _ => false,
        }
    }

    #[cfg(test)]
    pub fn face(&mut self, i: usize, at: Vec2) {
        let d = at - self.position(i);
        self.yaw[i] = d.x.atan2(d.y);
    }

    pub fn kind_of(&self, i: usize) -> ZombieKind {
        self.kind[i]
    }

    /// Hostiles on the map, the dead included.
    pub fn count_all(&self) -> usize {
        self.death_timer.len()
    }

    /// Sandbox snapshot only. A body sphere in the frustum can still be occluded.
    pub fn bench_population(&self, camera: &wiel_engine::camera::TacticalCamera) -> (usize, usize) {
        let view = camera.frustum();
        let mut active = 0;
        let mut inside = 0;
        for i in 0..self.count_all() {
            if self.fights(i) {
                active += 1;
                let (x, z) = (self.pos_x[i], self.pos_z[i]);
                let center = Vec3::new(x, terrain_height(x, z) + self.lift[i] + self.scale[i], z);
                inside += usize::from(view.contains_sphere(center, self.scale[i]));
            }
        }
        (active, inside)
    }

    pub fn is_alive(&self, i: usize) -> bool {
        i < self.death_timer.len() && self.fights(i)
    }

    /// True while hostile `i` has a marine or the player pinned on the ground.
    pub fn is_pinning(&self, i: usize) -> bool {
        self.is_alive(i) && self.mind.get(i).is_some_and(|m| m.pounce.is_pinning())
    }

    #[cfg(test)]
    pub fn is_pouncing(&self, i: usize) -> bool {
        self.mind[i].pounce.active()
    }

    /// True while hostile `i` is dragging away a wounded marine.
    pub fn is_abducting(&self, i: usize) -> bool {
        self.is_alive(i) && self.mind.get(i).is_some_and(|m| m.abduct.is_some())
    }

    pub fn slot_count(&self) -> usize {
        self.death_timer.len()
    }

    pub fn is_xeno_at(&self, i: usize) -> bool {
        self.kind.get(i).is_some_and(|k| k.is_xeno(self.kin(i)))
    }

    /// Whether hostile `i` is alive, unstaggered, and able to drag a wounded marine.
    pub fn can_abduct(&self, i: usize) -> bool {
        if !self.is_alive(i) || self.stagger[i] > 0.0 || self.lift[i] != 0.0 || self.mind[i].pounce.active() {
            return false;
        }
        let k = self.kind[i];
        if k.is_machine() || k == ZombieKind::Soldier {
            return false;
        }
        matches!(k, ZombieKind::Shambler | ZombieKind::Warrior | ZombieKind::Brute | ZombieKind::Raptor | ZombieKind::Mantis)
    }

    pub fn abduct_target(&self, i: usize) -> Option<usize> {
        self.mind.get(i).and_then(|m| m.abduct)
    }

    pub fn start_abduct(&mut self, i: usize, ally: usize) {
        if let Some(m) = self.mind.get_mut(i) {
            m.abduct = Some(ally);
            m.abduct_eat = 0.0;
            m.feed = None;
        }
    }

    pub fn clear_abduct(&mut self, i: usize) {
        if let Some(m) = self.mind.get_mut(i) {
            m.abduct = None;
            m.abduct_eat = 0.0;
        }
    }

    /// Moves an abducting creature toward `goal` at `speed`, updating facing and gait.
    pub fn steer_abductor(&mut self, i: usize, goal: Vec2, speed: f32, dt: f32, world: &World) {
        let pos = self.position(i);
        let dir = (goal - pos).normalize_or_zero();
        let vel = dir * speed;
        let next = world.settle(pos + vel * dt, self.radius[i], self.feet(i).y);
        (self.pos_x[i], self.pos_z[i]) = (next.x, next.y);
        (self.vel_x[i], self.vel_z[i]) = (vel.x, vel.y);
        if dir.length_squared() > 0.01 {
            self.yaw[i] = lerp_angle(self.yaw[i], dir.x.atan2(dir.y), (10.0 * dt).min(1.0));
        }
        self.walk_phase[i] += dt * speed * 2.1;
        self.mind[i].abduct_eat = 0.0;
    }

    /// Feeds on a dragged wounded marine, healing the creature.
    pub fn feed_on_abducted(&mut self, i: usize, dt: f32, heal: f32) {
        (self.vel_x[i], self.vel_z[i]) = (0.0, 0.0);
        self.hp[i] = (self.hp[i] + heal).min(self.max_hp[i]);
        self.mind[i].abduct_eat += dt;
        self.walk_phase[i] += dt * 9.0;
    }

    /// Spawns a freshly hatched Xenomorph from an alien cocoon egg.
    pub fn hatch_cocoon_xeno(&mut self, pos: Vec2, facing: Vec2, kind: ZombieKind) {
        self.spawn_kind(pos, facing, kind, &mut crate::game::dice::dice());
    }

    pub fn velocity(&self, i: usize) -> Vec2 {
        Vec2::new(self.vel_x[i], self.vel_z[i])
    }

    /// Living hostiles up to `range` from `p`.
    pub fn for_each_within(&self, p: Vec2, range: f32, mut f: impl FnMut(usize, f32)) {
        let len = self.death_timer.len();
        self.grid.for_each_in_radius(p - self.grid_at, range, |i| {
            if i < len && self.fights(i) {
                let d = self.position(i).distance(p);
                if d < range {
                    f(i, d);
                }
            }
        });
    }

    #[cfg(test)]
    pub fn toughen(&mut self) {
        self.hp.fill(1e6);
    }

    pub fn add(&mut self, pos: Vec2, facing: Vec2, kind: ZombieKind) {
        self.spawn_kind(pos, facing, kind, &mut crate::game::dice::dice());
    }

    /// Hostile `i` had somebody in sight at `at`, on the way along `heading`, until now.
    #[cfg(test)]
    pub fn lose(&mut self, i: usize, at: Vec2, heading: Vec2) {
        let trail = self.senses(i).memory;
        self.mind[i] = Mind { aware: 1.0, lead: at, heading, trail, ..self.mind[i] };
    }

    #[cfg(test)]
    pub fn searching(&self, i: usize) -> bool {
        self.mind[i].trail > 0.0
    }

    /// How close hostile `i` is to finding whoever hides, where it looks, and its senses.
    pub fn watch(&self, i: usize) -> (f32, Vec2, senses::Senses) {
        (self.mind[i].aware, Vec2::new(self.yaw[i].sin(), self.yaw[i].cos()), self.senses(i))
    }

    /// The highest awareness among those who look for somebody around `p`.
    pub fn suspicion(&self, p: Vec2, range: f32) -> f32 {
        let mut most = 0.0f32;
        if self.sly {
            self.for_each_within(p, range, |i, _| most = most.max(self.mind[i].aware));
        }
        most
    }

    /// Whether hostile `i` fights from behind something.
    pub fn in_nook(&self, i: usize) -> bool {
        self.mind[i].nook.is_some_and(|n| n.at.distance_squared(self.position(i)) < 0.3 || n.peek.distance_squared(self.position(i)) < 0.3)
    }

    #[cfg(test)]
    pub fn tilt(&self, i: usize) -> f32 {
        self.mind.get(i).map_or(0.0, |m| m.tilt)
    }

    /// World position of the feet of hostile `i`.
    #[inline]
    pub fn feet(&self, i: usize) -> Vec3 {
        let (x, z) = (self.pos_x[i], self.pos_z[i]);
        Vec3::new(x, terrain_height(x, z) + self.lift[i], z)
    }

    /// Whether hostile `i` is on the floor where somebody has the feet at `y`.
    pub fn level_with(&self, i: usize, y: f32) -> bool {
        // Where nobody else is on floors, somebody on a roof is still out of reach.
        if self.storeys { (self.lift[i] - y).abs() < BODY } else { y - self.lift[i] < 2.0 * BODY && (self.lift[i] <= 0.0 || self.lift[i] - y < 2.0 * BODY) }
    }

    /// `level_with` for a place in the world.
    pub fn level_at(&self, i: usize, p: Vec3) -> bool {
        self.level_with(i, p.y - terrain_height(p.x, p.z))
    }

    /// Steps on whatever holds hostile `i` at `p`.
    #[inline]
    fn tread(&mut self, i: usize, p: Vec2, feet: f32, world: &World, dt: f32) {
        if self.storeys {
            self.lift[i] = world.tread(p, feet, dt) - terrain_height(p.x, p.y);
        }
    }

    /// Where to aim to hit a zone of hostile `i`.
    pub fn aim_point(&self, i: usize, zone: Zone) -> Vec3 {
        if self.flesh[i].tumble.active() {
            return self.flesh[i].tumble.aim(zone);
        }
        let (body, ground) = self.volumes(i);
        ballistics::aim_point(&body, ground, self.yaw[i], self.scale[i], zone)
    }

    /// Fires a bullet along `dir`: damage depends on the zone it reaches.
    pub fn shoot(&mut self, origin: Vec3, dir: Vec3, range: f32, damage: f32) -> Option<BulletHit> {
        let (i, zone, t) = self.trace(origin, dir, range)?;
        let kind = self.kind[i];
        let kb = profile(self.kin(i), kind).knockback;
        self.vel_x[i] += dir.x * kb;
        self.vel_z[i] += dir.z * kb;
        let bonus = self.surprise(i, senses::AMBUSH_SHOT);
        let raw = damage;
        let damage = damage * zone.damage() * bonus;
        let killed = if zone == Zone::Legs { self.hurt_legs(i, damage) } else { self.hurt(i, damage) };
        if !killed {
            self.rouse(i, Vec2::new(origin.x, origin.z));
            self.feel(i, zone, origin + dir * t, dir, raw);
        }
        let xeno = kind.is_xeno(self.kin(i));
        Some(BulletHit { pos: origin + dir * t, killed, kind, xeno, zone })
    }

    /// Extra damage of a hit on hostile `i` if it suspects nothing.
    fn surprise(&mut self, i: usize, bonus: f32) -> f32 {
        let caught = self.sly && self.mind[i].aware < senses::SUSPECT;
        self.ambush |= caught;
        if caught { bonus } else { 1.0 }
    }

    /// Hostile `i` was hurt and knows that it came from `from`.
    fn rouse(&mut self, i: usize, from: Vec2) {
        if self.seeks(i) {
            let memory = self.senses(i).memory;
            let m = &mut self.mind[i];
            (m.lead, m.trail, m.aware) = (from, memory, 1.0);
        }
        // Surviving a hit triggers a reactive lateral dodge for agile creatures and open-ground riflemen,
        // and can prompt wounded agile beasts to briefly break LOS behind cover to ambush.
        let pos = self.position(i);
        let d2 = from.distance_squared(pos);
        if d2 > 3.5 * 3.5 && d2 < 32.0 * 32.0 && (self.is_agile(i) || self.kind[i] == ZombieKind::Soldier && self.mind[i].nook.is_none()) {
            self.mind[i].juke = Some((from - pos).normalize_or(Vec2::Y));
        }
        if self.kind[i] == ZombieKind::Soldier && self.mind[i].nook.is_none() {
            self.mind[i].nook_time = 0.0;
        }
        if d2 > 9.0 * 9.0 && self.wits(i) == Wits::Beast && self.is_agile(i)
            && self.hp[i] < self.max_hp[i] * 0.78 && self.mind[i].ambush.is_none() && self.mind[i].ambush_cd <= 0.0
        {
            self.mind[i].ambush_cd = -1.0;
        }
        // Stalker & wounded Xeno Runners immediately peel off laterally when shot from the front.
        if d2 > 4.0 * 4.0 && d2 < 24.0 * 24.0 && self.mind[i].hit_and_run <= 0.0
            && (self.home[i] == HUNTER || (self.kind[i] == ZombieKind::Runner && self.kind[i].is_xeno(self.kin(i)) && self.hp[i] < self.max_hp[i] * 0.65))
        {
            self.mind[i].hit_and_run = 1.25;
        }
    }

    /// Returns true if the damage killed hostile `i`.
    pub(in crate::game) fn hurt(&mut self, i: usize, damage: f32) -> bool {
        if self.proof(i) {
            return false;
        }
        // Shooting a leaping predator mid-air knocks it out of its pounce!
        if self.mind[i].pounce.is_flying() {
            self.mind[i].pounce.cancel(pounce::COOLDOWN * 0.6);
            self.stagger[i] = self.stagger[i].max(0.55);
            self.lift[i] = 0.0;
        }
        self.hp[i] -= damage;
        self.hit_flash[i] = 1.0;
        self.flesh[i].jolt.mark = 0;
        let killed = self.hp[i] <= 0.0;
        if killed && self.flesh[i].wound.is_some() {
            self.expire(i);
            return false;
        }
        if killed {
            self.mind[i].pounce.cancel(pounce::COOLDOWN);
            self.mind[i].abduct = None;
            self.mind[i].abduct_eat = 0.0;
            self.count_fallen(i);
            if self.survives(i) {
                self.lay(i);
            } else {
                (self.hp[i], self.death_timer[i]) = (0.0, 0.0);
            }
        }
        killed
    }

    /// Hostile `i` is out of the fight: nobody waits for it any more.
    fn count_fallen(&mut self, i: usize) {
        self.alive_cached = self.alive_cached.saturating_sub(1);
        self.residents -= (self.home[i] != ROAMER) as u32;
        self.slain |= self.home[i] == HUNTER;
        self.bosses_down += self.boss[i] as u32;
        self.kills += 1;
    }

    /// Explosion at `center`: full damage in the middle, a third at the edge, and little behind something solid. Those
    /// that live take a step back or fly: `Shock::level`.
    pub fn blast(&mut self, center: Vec3, radius: f32, damage: f32, world: &World, out_hits: &mut Vec<BulletHit>) {
        out_hits.clear();
        let c = Vec2::new(center.x, center.z);
        for i in 0..self.death_timer.len() {
            let mut d = self.position(i).distance(c) - self.radius[i];
            if self.storeys {
                // The floors in between take most of it.
                let rise = (self.feet(i).y + 0.9 - center.y).abs() - 0.9;
                d += 2.0 * rise.max(0.0);
            } else if self.lift[i] > BODY {
                d = d.max(0.0).hypot((self.feet(i).y + 0.9 - center.y).abs());
            }
            if self.death_timer[i] >= 0.0 || d > radius {
                continue;
            }
            // Explosives force burrowed ambushers out of the ground stunned!
            if self.mind[i].burrow_stage > 0 {
                self.mind[i].burrow_stage = 0;
                self.mind[i].schedule = ScheduleId::Advance;
                self.lift[i] = 0.0;
                self.stagger[i] = self.stagger[i].max(1.6);
                self.director.release_ambush();
                let p = self.position(i);
                self.signs.push(Sign::Burst(Vec3::new(p.x, terrain_height(p.x, p.y), p.y)));
            } else if self.hidden(i) {
                continue;
            }
            let shock = Shock { at: center, radius, damage };
            // Bunkers count apart, and nothing hides the giants.
            let nest = matches!(self.post[i], Post::Nest(_));
            let kilos = self.kilos(i);
            let open = if nest || kilos > 1000.0 { 1.0 } else { shock.open(world, self.feet(i), if self.is_down(i) { 0.6 } else { 1.8 * self.scale[i] }) };
            let push = (self.position(i) - c).normalize_or(Vec2::Y) * profile(self.kin(i), self.kind[i]).knockback * 1.6 * open;
            self.vel_x[i] += push.x;
            self.vel_z[i] += push.y;
            self.stagger[i] = self.stagger[i].max(0.45 * self.weight(i) * open);
            let cover = if nest && d > 2.6 { 0.35 } else { 1.0 };
            let share = (d / radius).clamp(0.0, 1.0);
            let hit = shock.hurts(share, open) * cover;
            let killed = self.hurt(i, hit);
            if open > 0.5 {
                self.rend(i, center, hit, share, killed);
            }
            if !killed && !self.kind[i].is_machine() && open > 0.35 && share < 0.90 {
                self.flesh[i].harm.status.ignite();
            }
            if !killed && self.can_fly(i) {
                if let Level::Thrown(v) = shock.level(self.feet(i) + Vec3::Y, share, open, kilos, hit / self.max_hp[i].max(1.0), false) {
                    self.knock_down(i, v, 0.0);
                }
            }
            let xeno = self.kind[i].is_xeno(self.kin(i));
            out_hits.push(BulletHit { pos: self.aim_point(i, Zone::Torso), killed, kind: self.kind[i], xeno, zone: Zone::Torso });
        }
    }

    /// How easily hostile `i` is thrown back: 1 for a common infected, near 0 for the giants.
    fn weight(&self, i: usize) -> f32 {
        (profile(self.kin(i), self.kind[i]).knockback / 3.8).clamp(0.08, 1.15)
    }

    /// A flash at `at`: whoever is within `radius` and sees it stays still for up to `seconds`, and
    /// loses whoever it was after. The big ones shake it off sooner and machines do not notice it.
    /// Returns how many it stopped.
    pub fn daze(&mut self, at: Vec3, radius: f32, seconds: f32, world: &World) -> usize {
        let mut hit = 0;
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] >= 0.0 || self.kind[i].is_machine() || self.hidden(i) {
                continue;
            }
            let eyes = self.aim_point(i, Zone::Head);
            let d = eyes.distance(at);
            if d > radius || !world.seen(at, eyes) {
                continue;
            }
            let time = seconds * (1.0 - 0.5 * d / radius) * (0.35 + 0.65 * self.weight(i).min(1.0));
            self.stagger[i] = self.stagger[i].max(time);
            (self.mind[i].aware, self.mind[i].trail) = (0.0, 0.0);
            self.hold_fire[i] = 0.0;
            hit += 1;
        }
        hit
    }

    /// Moves whoever is alive out of something solid that is not part of the map. `push` gets the
    /// position, the radius and the velocity.
    pub fn keep_out(&mut self, push: impl Fn(Vec2, f32, Vec2) -> Vec2) {
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] < 0.0 && self.post[i] == Post::Free {
                let p = push(self.position(i), self.radius[i], Vec2::new(self.vel_x[i], self.vel_z[i]));
                (self.pos_x[i], self.pos_z[i]) = (p.x, p.y);
            }
        }
    }

    /// Space between `p` and the body of hostile `i`.
    pub fn gap(&self, i: usize, p: Vec2) -> f32 {
        self.position(i).distance(p) - self.radius[i]
    }

    /// Close combat at `from` toward `dir`: hurts whoever is within `reach` and throws them back.
    pub fn shove(&mut self, from: Vec2, y: f32, dir: Vec2, reach: f32, damage: f32, out_hits: &mut Vec<BulletHit>) {
        const SPEED: f32 = 10.0;
        out_hits.clear();
        for i in 0..self.death_timer.len() {
            if self.death_timer[i] >= 0.0 || self.gap(i, from) > reach || !self.level_at(i, Vec3::new(from.x, y, from.y)) || self.hidden(i) {
                continue;
            }
            let away = (self.position(i) - from).normalize_or(dir);
            if away.dot(dir) < 0.3 {
                continue;
            }
            let k = self.weight(i);
            if self.mind[i].pounce.active() {
                self.mind[i].pounce.cancel(pounce::COOLDOWN * 0.65);
            }
            self.mind[i].abduct = None;
            self.mind[i].abduct_eat = 0.0;
            (self.vel_x[i], self.vel_z[i]) = (away.x * SPEED * k, away.y * SPEED * k);
            self.stagger[i] = 0.9 * k;
            self.attack_cooldown[i] = self.attack_cooldown[i].max(0.5);
            let bonus = self.surprise(i, senses::AMBUSH_BLOW);
            let killed = self.hurt(i, damage * bonus);
            if !killed {
                self.rouse(i, from);
            }
            let xeno = self.kind[i].is_xeno(self.kin(i));
            out_hits.push(BulletHit { pos: self.aim_point(i, Zone::Torso), killed, kind: self.kind[i], xeno, zone: Zone::Torso });
        }
    }

    /// AoE cone damage (used by Flamethrower) hitting all alive zombies inside `(range, cos_half_angle)`.
    /// Appends every hit to `out_hits` (caller clears or reuses `out_hits`).
    pub fn damage_in_cone(
        &mut self,
        origin: Vec2,
        y: f32,
        dir_xz: Vec2,
        range: f32,
        cos_half_angle: f32,
        damage: f32,
        out_hits: &mut Vec<BulletHit>,
    ) {
        out_hits.clear();
        let fwd = dir_xz.normalize_or(Vec2::Y);
        let center = origin + fwd * (range * 0.5);
        let len = self.death_timer.len();
        let range_sq = range * range;
        self.grid.for_each_in_radius(center - self.grid_at, range * 0.65 + 1.5, |idx| {
            if idx >= len || self.death_timer[idx] >= 0.0 || self.storeys && (self.lift[idx] - y).abs() > BODY || self.lift[idx] > y + 4.0 || self.shielded && self.kind[idx] == ZombieKind::Heart {
                return;
            }
            let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
            let to_z = z_pos - origin;
            let dist_sq = to_z.length_squared();
            if dist_sq > range_sq || dist_sq < 1e-5 {
                return;
            }
            let to_dir = to_z / dist_sq.sqrt();
            if to_dir.dot(fwd) < cos_half_angle {
                return;
            }
            let kind = self.kind[idx];
            self.hp[idx] -= damage;
            self.flesh[idx].harm.status.ignite();
            self.scorched |= self.home[idx] == HUNTER;
            self.hit_flash[idx] = 0.85;
            self.vel_x[idx] += fwd.x * 1.4;
            self.vel_z[idx] += fwd.y * 1.4;

            let over = self.hp[idx] <= 0.0;
            if over {
                (self.hp[idx], self.death_timer[idx]) = (0.0, 0.0);
            }
            // A wounded one was already counted.
            let killed = over && self.flesh[idx].wound.take().is_none();
            if killed {
                self.alive_cached = self.alive_cached.saturating_sub(1);
                self.residents -= (self.home[idx] != ROAMER) as u32;
                self.slain |= self.home[idx] == HUNTER;
                self.bosses_down += self.boss[idx] as u32;
                self.kills += 1;
            } else if self.sly {
                let m = &mut self.mind[idx];
                (m.lead, m.trail, m.aware) = (origin, 6.0, 1.0);
            }
            let xeno = kind.is_xeno(if self.alien[idx] { MapId::AlienHive } else { self.map_id });
            out_hits.push(BulletHit {
                pos: Vec3::new(z_pos.x, terrain_height(z_pos.x, z_pos.y) + self.lift[idx] + 1.05, z_pos.y),
                killed,
                kind,
                xeno,
                zone: Zone::Torso,
            });
        });
    }

    /// Piercing W40k-style Melta Gun superheated thermal fusion beam.
    /// Targets within `half_range` (Melta Range) take 2.0x catastrophic thermal damage and vaporize on kill.
    pub fn melta_beam(
        &mut self,
        origin: Vec3,
        dir: Vec3,
        reach: f32,
        half_range: f32,
        damage: f32,
        out_hits: &mut Vec<BulletHit>,
    ) -> bool {
        out_hits.clear();
        let fwd = dir.normalize_or(Vec3::Z);
        let fwd_xz = Vec2::new(fwd.x, fwd.z).normalize_or(Vec2::Y);
        let mut any_melta_range = false;
        let len = self.death_timer.len();
        for i in 0..len {
            if self.death_timer[i] >= 0.0 || self.hidden(i) {
                continue;
            }
            let center = self.aim_point(i, Zone::Torso);
            let to = center - origin;
            let along = to.dot(fwd);
            if along < -0.3 || along > reach + self.radius[i] {
                continue;
            }
            let perp_sq = (to - fwd * along.max(0.0)).length_squared();
            let beam_r = 0.72 + self.radius[i];
            if perp_sq > beam_r * beam_r {
                continue;
            }
            let close = along <= half_range;
            any_melta_range |= close;
            let hit_dmg = if close { damage * 2.0 } else { damage };
            self.flesh[i].harm.status.ignite();
            self.scorched |= self.home[i] == HUNTER;
            let push = fwd_xz * profile(self.kin(i), self.kind[i]).knockback * if close { 2.2 } else { 1.4 };
            self.vel_x[i] += push.x;
            self.vel_z[i] += push.y;
            let killed = self.hurt(i, hit_dmg);
            if killed {
                // Catastrophic thermal vaporization / dismemberment
                self.rend(i, origin, hit_dmg * 1.4, if close { 0.15 } else { 0.35 }, true);
            }
            let xeno = self.kind[i].is_xeno(self.kin(i));
            out_hits.push(BulletHit { pos: center, killed, kind: self.kind[i], xeno, zone: Zone::Torso });
        }
        any_melta_range
    }

    /// Skyrim/Fallout-style wounded bleeding trails: hurt zombies/aliens drip blood/yellow-green acid
    /// onto the terrain as they move, and damaged robots crackle with electric sparks & leak dark oil.
    pub fn bleed_trails(&mut self, dt: f32, effects: &mut crate::game::effects::Effects, gore: &mut crate::game::gore::Gore) {
        if dt <= 0.0 {
            return;
        }
        let mut rng = crate::game::dice::dice();
        let len = self.death_timer.len();
        let mut emitted = 0usize;
        for i in 0..len {
            if emitted >= 6 {
                break;
            }
            if self.death_timer[i] >= 0.0 || self.hidden(i) {
                continue;
            }
            let ratio = self.hp[i] / self.max_hp[i].max(1.0);
            if ratio >= 0.72 {
                continue;
            }
            // More severe wounds bleed/spark more frequently (0.6..2.4 drips/sec per injured unit).
            let rate = (1.0 - ratio) * 2.6;
            if !rng.gen_bool((rate * dt).clamp(0.0, 0.35) as f64) {
                continue;
            }
            let feet = self.feet(i);
            let xeno = self.kind[i].is_xeno(self.kin(i));
            let bkind = crate::game::effects::BloodKind::of_hostile(self.kind[i], xeno);
            effects.spawn_bleed_drip(feet + Vec3::Y * 0.45, bkind);
            if ratio < 0.40 && rng.gen_bool(0.35) {
                gore.stain_kind(feet, rng.gen_range(0.28..0.48) * self.scale[i], bkind);
            }
            emitted += 1;
        }
    }

    /// The first living hostile within `range` of `pos`, searching from a random entry (`pick` 0..1).
    pub fn near(&self, pick: f32, pos: Vec2, range: f32) -> Option<(ZombieKind, Vec2)> {
        let len = self.death_timer.len();
        let start = (pick * len as f32) as usize;
        (0..len).map(|k| (start + k) % len).find_map(|i| {
            let p = Vec2::new(self.pos_x[i], self.pos_z[i]);
            (self.fights(i) && !self.hidden(i) && p.distance_squared(pos) < range * range).then_some((self.kind[i], p))
        })
    }

    /// Position of every living hostile and whether it moves.
    /// Concealed (still in bushes/windows) and dormant/submerged ambushers do NOT appear on the motion tracker!
    pub fn for_each_alive(&self, mut f: impl FnMut(Vec2, bool)) {
        for i in 0..self.death_timer.len() {
            if self.fights(i) {
                if self.mind[i].concealed || self.ducted(i) || matches!(self.mind[i].burrow_stage, 2 | 4) {
                    continue;
                }
                let speed = Vec2::new(self.vel_x[i], self.vel_z[i]).length_squared();
                f(self.position(i), speed > 0.09);
            }
        }
    }

    /// Living hostiles within `range` of `p`, with the size of their bodies.
    pub fn for_each_mark(&self, p: Vec2, range: f32, mut f: impl FnMut(Mark)) {
        for i in 0..self.death_timer.len() {
            let at = self.position(i);
            let d2 = at.distance_squared(p);
            if !self.fights(i) || d2 > range * range || self.hidden(i) || !self.known(i)
                || self.mind[i].concealed || matches!(self.mind[i].burrow_stage, 2 | 4)
            {
                continue;
            }
            let feet = self.feet(i);
            let height = profile(self.kin(i), self.kind[i]).head_h * self.scale[i] * 0.98;
            f(Mark { index: i, feet, height, half: self.radius[i] * 1.15, range: d2.sqrt(), health: (self.hp[i] / self.max_hp[i].max(0.01)).clamp(0.0, 1.0) });
        }
    }

    pub fn nth_alive(&self, n: usize) -> Option<usize> {
        (0..self.death_timer.len()).filter(|&i| self.fights(i)).nth(n)
    }

    pub fn position(&self, i: usize) -> Vec2 {
        Vec2::new(self.pos_x[i], self.pos_z[i])
    }

    /// Finds the closest living hostile within `max_range` of `pos` (zero allocations).
    pub fn find_nearest_alive(&self, pos: Vec2, max_range: f32) -> Option<usize> {
        let len = self.death_timer.len();
        let mut best_dist_sq = max_range * max_range;
        let mut best = None;
        self.grid.for_each_in_radius(pos - self.grid_at, max_range, |idx| {
            if idx >= len || !self.fights(idx) {
                return;
            }
            let z_pos = Vec2::new(self.pos_x[idx], self.pos_z[idx]);
            let d2 = (z_pos - pos).length_squared();
            if d2 < best_dist_sq {
                best_dist_sq = d2;
                best = Some(idx);
            }
        });
        best
    }

    /// The closest living hostile that somebody with the eyes at `eye` sees. `seen` says whether
    /// nothing is in the way of a point; only the closest few are tried.
    pub fn find_in_sight(&self, eye: Vec3, max_range: f32, seen: impl Fn(Vec3) -> bool) -> Option<usize> {
        const TRIED: usize = 6;
        let mut near = [(max_range * max_range, usize::MAX); TRIED];
        let len = self.death_timer.len();
        self.grid.for_each_in_radius(Vec2::new(eye.x, eye.z) - self.grid_at, max_range, |i| {
            if i >= len || !self.fights(i) {
                return;
            }
            let d = self.feet(i).distance_squared(eye);
            if d < near[TRIED - 1].0 {
                let at = near.partition_point(|n| n.0 <= d);
                near.copy_within(at..TRIED - 1, at + 1);
                near[at] = (d, i);
            }
        });
        near.iter().map(|n| n.1).filter(|&i| i != usize::MAX).find(|&i| seen(self.aim_point(i, Zone::Torso)))
    }

    /// Hostile soldier `i` with the feet at `ground`.
    fn soldier_pose(&self, i: usize, ground: Vec3) -> SoldierPose {
        let death_timer = self.death_timer[i];
        let death_t = if death_timer >= 0.0 { (death_timer / 0.45).clamp(0.0, 1.0) } else { 0.0 };
        let status = &self.flesh[i].harm.status;
        let vel = Vec2::new(self.vel_x[i], self.vel_z[i]);
        let stride = if death_timer >= 0.0 { 0.0 } else { gait::stride(vel.length()) };
        let hurt = self.hit_flash[i];
        let crawl = self.flesh[i].crawl;
        let shade = 1.0 - 0.30 * status.wet.max(status.fuel);
        SoldierPose {
            ground,
            yaw: self.yaw[i],
            stride,
            phase: self.walk_phase[i],
            move_angle: vel.x.atan2(vel.y) - self.yaw[i],
            lean: 0.09 * stride,
            recoil: ((self.hold_fire[i] - 1.44) / 0.16).clamp(0.0, 1.0).powi(2),
            reload: if self.reload[i] > 0.0 { 1.0 - self.reload[i] / drill(self.arm[i]).reload } else { 0.0 },
            // Whoever dies face down stays like that.
            death: death_t * (1.0 - crawl),
            weapon: self.arm[i],
            unarmed: self.is_wounded(i).then_some(0.0),
            seated: false, crouch: self.mind[i].crouch.max(self.mind[i].leap.map_or(0.0, |l| l.tuck().0)) * (1.0 - death_t) * (1.0 - crawl), prone: crawl, sights: self.mind[i].sights * (1.0 - death_t), tilt: (self.mind[i].tilt + self.mind[i].dodge.bank(self.yaw[i]) * 0.85).clamp(-1.0, 1.0) * (1.0 - crawl), offhand: None,
            haul: None,
            outfit: if self.map_id == MapId::Normandy { Outfit::Wehrmacht } else { Outfit::Garrison },
            tint: [shade + 0.6 * hurt, shade - 0.6 * hurt, shade - 0.7 * hurt, 1.0],
        }
    }

    /// Color of infected `i`, linear.
    fn skin(&self, i: usize) -> [f32; 3] {
        let status = &self.flesh[i].harm.status;
        // Wet skin is darker, and the burned one stays black.
        let fade = if self.death_timer[i] >= 0.0 { 0.68 } else { 1.0 } * (1.0 - 0.30 * status.wet.max(status.fuel)) * if status.burning() { 0.55 } else { 1.0 };
        let base = match self.kind[i] {
            ZombieKind::Warrior => [0.62_f32, 0.70, 0.80],
            ZombieKind::Runner => [0.95, 0.66, 0.58],
            ZombieKind::Brute => [0.66, 0.54, 0.66],
            ZombieKind::Shambler => [0.80, 0.86, 0.70],
            _ => [0.80; 3],
        };
        // Frost on the crew of the station
        let frost = if matches!(self.map_id, MapId::Antarctica | MapId::SnowTown) { 0.55 } else { 0.0 };
        let mul = self.tint_var[i] * fade;
        std::array::from_fn(|k| ((base[k] + ([0.72, 0.88, 1.0][k] - base[k]) * frost) * mul).clamp(0.0, 1.0))
    }

    /// Color of alien, beast or machine `i`, linear.
    fn coat(&self, i: usize) -> [f32; 3] {
        let status = &self.flesh[i].harm.status;
        let fade = if self.death_timer[i] >= 0.0 { 0.68 } else { 1.0 } * (1.0 - 0.30 * status.wet.max(status.fuel)) * if status.burning() { 0.55 } else { 1.0 };
        let base = match self.kind[i] {
            // Drone: glossy pitch-black
            ZombieKind::Shambler => [0.071_f32, 0.086, 0.102],
            ZombieKind::Warrior => [0.094, 0.110, 0.141],
            // Four-legged runner
            ZombieKind::Runner => [0.149, 0.118, 0.102],
            // Praetorian royal guard
            ZombieKind::Brute => [0.110, 0.078, 0.165],
            ZombieKind::Raptor => [0.98, 0.94, 0.86],
            ZombieKind::Rex => [0.92, 0.94, 0.88],
            ZombieKind::Android | ZombieKind::Juggernaut => [0.95, 0.96, 1.0],
            ZombieKind::Sentinel | ZombieKind::Walker => [0.90, 0.92, 0.96],
            ZombieKind::Scarab | ZombieKind::Mantis | ZombieKind::Worm | ZombieKind::Tyrant | ZombieKind::Queen => [0.98; 3],
            ZombieKind::Lurker | ZombieKind::Sac | ZombieKind::Heart => [0.98; 3],
            _ => [0.96, 0.90, 0.94],
        };
        base.map(|c| (c * self.tint_var[i] * fade).clamp(0.0, 1.0))
    }

    fn forget_pose(&self, i: usize) {
        self.previous_creature[i].set(None);
        if let Some(moves) = self.rifle_moves[i].as_deref() {
            moves.reset();
        }
    }

    pub(super) fn render(&self, renderer: &mut Renderer, world: &World, workshop: &super::workshop::Workshop, editing: bool) {
        let len = self.death_timer.len();
        for i in 0..len {
            // Whoever has a ragdoll is drawn with the others: `Limp`.
            // Concealed (still in bushes/foliage/windows > 6.5 m) and dormant floor-lurkers are hidden!
            if self.flesh[i].torn || self.ducted(i) || self.flesh[i].limp.is_some() || self.flesh[i].tumble.active()
                || (self.death_timer[i] < 0.0 && (self.mind[i].concealed || matches!(self.mind[i].burrow_stage, 2 | 4)))
            {
                self.forget_pose(i);
                continue;
            }
            let px = self.pos_x[i];
            let pz = self.pos_z[i];
            let base_y = terrain_height(px, pz) + self.lift[i];
            if world.veiled(Vec3::new(px, base_y, pz)) {
                self.forget_pose(i);
                continue;
            }
            let held = self.held.filter(|h| h.index == i);
            let slung = held.and_then(|h| h.slung);
            if slung.is_some() && held.is_some_and(|h| h.unseen) {
                self.forget_pose(i);
                continue;
            }
            // Over a shoulder, a creature is drawn away from its place.
            let Vec3 { x: px, y: base_y, z: pz } = slung.filter(|_| self.kind[i] != ZombieKind::Soldier).map_or(Vec3::new(px, base_y, pz), |(feet, yaw)| self.plank(i, feet, yaw));
            let scale = self.scale[i];
            let death_timer = self.death_timer[i];
            let death_t = if death_timer >= 0.0 {
                (death_timer / 0.45).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // While alive, negative `anim_params.z` encodes combat action poses for creature shaders:
            // [-1..-0.1] pounce fly, [-2..-1.1] pinning maul, [-3..-2.1] coil/climb/ambush crouch, [-4..-3.1] dodge bank.
            let anim_z = if death_timer >= 0.0 {
                death_t
            } else {
                let m = &self.mind[i];
                match m.pounce.stage {
                    PounceStage::Fly => -0.55 - 0.40 * (m.pounce.t * std::f32::consts::PI).sin(),
                    PounceStage::Pin => -1.50 - 0.40 * (self.walk_phase[i] * 1.4).sin(),
                    PounceStage::Coil => -2.60,
                    PounceStage::Ready if m.feed.is_some() || m.abduct_eat > 0.0 => -1.50 - 0.38 * (self.walk_phase[i] * 1.2).sin(),
                    PounceStage::Ready if self.kind[i] == ZombieKind::Spitter && self.hold_fire[i] > 0.0 => {
                        -2.78 - 0.24 * (self.hold_fire[i] / 0.44).clamp(0.0, 1.0)
                    }
                    PounceStage::Ready if m.leap.is_some() || m.ambush.is_some() || m.crouch > 0.35 => -2.45,
                    PounceStage::Ready if m.dodge.active() => -3.50,
                    // A hair under zero: the marks of who clings only go with a pose.
                    PounceStage::Ready if self.cling(i) != 0 => -0.008,
                    PounceStage::Ready if self.sneaks(i) => -2.45,
                    PounceStage::Ready => 0.0,
                }
            };

            let state = self.state(i, anim_z);
            let flash = self.flash_bits(i);
            let cull_center = Vec3::new(px, base_y + 0.9 * scale, pz);
            let cull_radius = 1.45 * scale;

            if self.kind[i] == ZombieKind::Soldier {
                if let Some(civilian) = self.flesh[i].civilian {
                    if editing || (death_timer < 0.0 && slung.is_none() && self.flesh[i].crawl < 0.1
                        && self.flesh[i].lost == 0 && self.mind[i].crouch < 0.1
                        && workshop.draw_moving_civilian(renderer, civilian, Vec3::new(px, base_y, pz), self.yaw[i], self.velocity(i).length()))
                    {
                        continue;
                    }
                }
                let mut pose = self.soldier_pose(i, Vec3::new(px, base_y, pz));
                if let Some((feet, yaw)) = slung {
                    (pose.ground, pose.haul) = (soldier::shoulder_of(feet, yaw), Some(Hauling::Slung));
                }
                let blow = if death_timer < 0.0 { (self.flesh[i].jolt.mark, jolt::swing(self.hit_flash[i]) * (1.0 - self.flesh[i].crawl)) } else { (0, 0.0) };
                if let Some(swim_stance) = self.mind[i].swim.filter(|_| death_timer < 0.0 && slung.is_none()) {
                    soldier::submit_swimming(
                        renderer,
                        &pose,
                        swim_stance,
                        self.mind[i].swim_pitch,
                        self.rifle_moves[i].as_deref().filter(|_| self.flesh[i].lost == 0),
                    );
                } else if let Some(moves) = self.rifle_moves[i].as_deref().filter(|_| self.flesh[i].lost == 0 && self.mind[i].leap.is_none()) {
                    soldier::submit_maimed_moving(renderer, &pose, 0, blow, moves);
                } else {
                    if let Some(moves) = self.rifle_moves[i].as_deref() {
                        moves.reset();
                    }
                    soldier::submit_maimed(renderer, &pose, self.flesh[i].lost, blow);
                }
            } else if let Some(beast) = self.kind[i].beast() {
                let [r, g, b] = self.coat(i).map(|c| (c * 255.0).round() as u8);
                let reach = match self.kind[i] {
                    ZombieKind::Walker => 3.6,
                    ZombieKind::Sentinel => 2.6,
                    ZombieKind::Rex => 2.8,
                    ZombieKind::Squid | ZombieKind::Tyrant => 2.2,
                    ZombieKind::Worm | ZombieKind::Queen | ZombieKind::Lurker | ZombieKind::Sac => 2.6,
                    ZombieKind::Heart => 6.4,
                    _ => 2.0,
                };
                let inst = CreatureInstance {
                    pos_scale: [px, base_y, pz, scale],
                    anim_params: if state == 0.0 && matches!(beast, CreatureId::Rex | CreatureId::Raptor) {
                        [self.yaw[i], self.creature_gait[i].packed(), self.creature_gait[i].dynamics()]
                    } else { [self.yaw[i], self.walk_phase[i], state] },
                    color: [r, g, b, flash],
                };
                let prev_inst = creature_previous(&self.previous_creature[i], clip::now(), inst, matches!(beast, CreatureId::Rex | CreatureId::Raptor));
                let creature = if self.map_id == MapId::XenomorphPrime && beast == CreatureId::HiveQueen {
                    CreatureId::XenoPrimeQueen
                } else {
                    beast
                };
                renderer.submit_creature_moving(creature, inst, prev_inst, cull_center, cull_radius * reach);
            } else if self.kind[i].is_xeno(self.kin(i)) {
                let kind = self.kind[i];
                let [r, g, b] = self.coat(i).map(|c| (c * 255.0).round() as u8);

                // CRITICAL: negative scale triggers 4-legged quadruped sprint posture in anim_xeno.wgsl!
                let packed_scale = if kind == ZombieKind::Runner || self.cling(i) != 0 {
                    -scale
                } else {
                    scale
                };
                let inst = CreatureInstance {
                    pos_scale: [px, base_y, pz, packed_scale],
                    anim_params: if state == 0.0 {
                        [self.yaw[i], self.creature_gait[i].packed(), self.creature_gait[i].dynamics()]
                    } else { [self.yaw[i], self.walk_phase[i], state] },
                    color: [r, g, b, flash],
                };
                let prev_inst = creature_previous(&self.previous_creature[i], clip::now(), inst, true);
                let xeno_id = if kind == ZombieKind::Spitter {
                    CreatureId::XenoSpitter
                } else if self.map_id == MapId::XenomorphPrime {
                    if kind == ZombieKind::Shambler { CreatureId::XenoPrimeDrone } else { CreatureId::XenoPrimeWarrior }
                } else {
                    CreatureId::Xenomorph
                };
                renderer.submit_creature_moving(xeno_id, inst, prev_inst, cull_center, cull_radius);
            } else {
                let [r, g, b] = self.skin(i).map(|c| (c * 255.0).round() as u8);
                let inst = CreatureInstance {
                    pos_scale: [px, base_y, pz, scale],
                    anim_params: [self.yaw[i], self.walk_phase[i], state],
                    color: [r, g, b, flash],
                };
                let prev_inst = creature_previous(&self.previous_creature[i], clip::now(), inst, false);
                renderer.submit_creature_moving(CreatureId::Infected, inst, prev_inst, cull_center, cull_radius);
            }
        }
    }
}

/// Previous rendered pose, not an estimate from velocity. All GPU rigs use different phase
/// rates and action poses; the exact sample also preserves turns and vertical motion.
fn creature_previous(history: &Cell<Option<(f32, CreatureInstance)>>, time: f32, current: CreatureInstance, supports_packed_gait: bool) -> CreatureInstance {
    let Some((then, previous)) = history.replace(Some((time, current))) else { return current };
    let dt = time - then;
    let position = |i: CreatureInstance| Vec3::from_slice(&i.pos_scale[..3]);
    // A packed state contains topology bits (lost limbs, crawl and cling). Do not reproject
    // vertices from an incompatible configuration across that discontinuity.
    let flags = |i: CreatureInstance| {
        let z = i.anim_params[2];
        if z < 0.0 { (-z / 8.0).floor() } else { (z / 2.0).floor() }
    };
    // In the packed locomotion branch z is visual dynamics, not topology.
    // Match the supported rig shader's phase predicate before interpreting z.
    let gait = |i: CreatureInstance| supports_packed_gait && i.anim_params[1] <= -1.0;
    let topology_changed = gait(current) != gait(previous)
        || (!gait(current) && flags(current) != flags(previous));
    if dt <= 0.0 || dt >= 0.25 || position(current).distance_squared(position(previous)) > 9.0
        || current.pos_scale[3].signum() != previous.pos_scale[3].signum() || topology_changed {
        return current;
    }
    previous
}

#[inline]
/// A point `y` meters over the ground.
fn up_from(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y)
}

fn lerp_angle(a: f32, b: f32, t: f32) -> f32 {
    let mut diff = b - a;
    while diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    while diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    a + diff * t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creature_history_uses_exact_pose_and_resets_at_discontinuities() {
        let history = Cell::new(None);
        let a = CreatureInstance { pos_scale: [0.0, 1.0, 2.0, 1.0], anim_params: [0.1, 2.4, -0.6], color: [1, 2, 3, 4] };
        let b = CreatureInstance { pos_scale: [0.2, 1.4, 2.1, 1.0], anim_params: [1.2, 2.7, -1.4], ..a };
        assert_eq!(creature_previous(&history, 1.0, a, false).anim_params, a.anim_params);
        let previous = creature_previous(&history, 1.016, b, false);
        assert_eq!(previous.anim_params, a.anim_params);
        assert_eq!(previous.pos_scale, a.pos_scale);
        assert_eq!(creature_previous(&history, 2.0, b, false).anim_params, b.anim_params);
        let teleported = CreatureInstance { pos_scale: [20.0, 0.0, 0.0, 1.0], ..b };
        assert_eq!(creature_previous(&history, 2.016, teleported, false).pos_scale, teleported.pos_scale);
        let changed = CreatureInstance { anim_params: [1.2, 2.8, 16.0], ..teleported };
        assert_eq!(creature_previous(&history, 2.032, changed, false).anim_params, changed.anim_params);
    }

    #[test]
    fn creature_history_preserves_packed_dynamics_and_resets_branch_transitions() {
        let history = Cell::new(None);
        let a = CreatureInstance { pos_scale: [0.0, 1.0, 2.0, 1.0],
            anim_params: [0.1, -12.25, f32::from_bits(0x47df7777)], color: [1, 2, 3, 4] };
        let b = CreatureInstance { pos_scale: [0.2, 1.4, 2.1, 1.0],
            anim_params: [1.2, -12.50, f32::from_bits(0x481f7777)], ..a };
        // Changing the packed cue changes the numeric topology flag in the old
        // implementation. Retain the exact rendered sample for eligible rigs.
        creature_previous(&history, 1.0, a, true);
        let previous = creature_previous(&history, 1.016, b, true);
        assert_eq!(previous.anim_params, a.anim_params);
        assert_eq!(previous.pos_scale, a.pos_scale);

        let action = CreatureInstance { anim_params: [1.2, 2.8, -0.6], ..b };
        assert_eq!(creature_previous(&history, 1.032, action, true).anim_params, action.anim_params);
        assert_eq!(creature_previous(&history, 1.048, b, true).anim_params, b.anim_params);
        let quad = CreatureInstance { pos_scale: [0.2, 1.4, 2.1, -1.0], ..b };
        assert_eq!(creature_previous(&history, 1.064, quad, true).pos_scale, quad.pos_scale);

        // Unsupported rigs still use legacy flags even when phase is negative.
        let legacy_history = Cell::new(None);
        creature_previous(&legacy_history, 1.0, a, false);
        assert_eq!(creature_previous(&legacy_history, 1.016, b, false).anim_params, b.anim_params);
    }

    #[test]
    fn animation_history_follows_the_unit_after_swap_remove_and_reset() {
        let mut z = ZombieManager::new();
        z.settle(Vec2::ZERO, ZombieKind::Shambler, 0);
        z.settle(Vec2::Y, ZombieKind::Soldier, 0);
        z.settle(Vec2::X, ZombieKind::Rex, 0);
        let sample = CreatureInstance { pos_scale: [1.0, 0.0, 0.0, 1.0], anim_params: [0.2, 7.0, 0.0], color: [1; 4] };
        z.previous_creature[2].set(Some((1.0, sample)));
        assert!(z.rifle_moves[1].is_some());
        z.swap_remove_zombie(0);
        assert_eq!(z.kind[0], ZombieKind::Rex);
        assert_eq!(z.previous_creature[0].get().unwrap().1.anim_params, sample.anim_params);
        assert!(z.rifle_moves[0].is_none() && z.rifle_moves[1].is_some());
        z.swap_remove_zombie(0);
        assert_eq!(z.kind[0], ZombieKind::Soldier);
        assert!(z.rifle_moves[0].is_some() && z.previous_creature[0].get().is_none());
        z.reset();
        assert!(z.rifle_moves.is_empty() && z.previous_creature.is_empty() && z.creature_gait.is_empty());
    }

    /// Every alive zombie is found once at its position, and no index is out of range.
    fn assert_grid_matches(mgr: &ZombieManager) {
        let mut seen = vec![0u32; mgr.death_timer.len()];
        mgr.grid.for_each_in_radius(Vec2::ZERO, 200.0, |i| seen[i] += 1);
        for (i, &n) in seen.iter().enumerate() {
            assert_eq!(n, u32::from(mgr.death_timer[i] < 0.0), "zombie {i}");
            if n == 1 {
                let pos = Vec2::new(mgr.pos_x[i], mgr.pos_z[i]);
                let mut found = false;
                mgr.grid.for_each_in_radius(pos, 0.0, |j| found |= j == i);
                assert!(found, "zombie {i} not in its cell");
            }
        }
    }

    #[test]
    fn a_resident_that_burns_is_no_longer_counted_as_one() {
        let mut z = ZombieManager::new();
        z.reset();
        z.settle(Vec2::Y * 3.0, ZombieKind::Shambler, 0);
        z.rebuild_grid();
        z.damage_in_cone(Vec2::ZERO, 0.0, Vec2::Y, 10.0, 0.5, 1e4, &mut Vec::new());
        assert_eq!((z.alive_count(), z.residents), (0, 0));
    }

    #[test]
    fn a_predator_lets_go_when_its_victim_leaves_the_list() {
        let world = World::generate(MapId::EarthOutpost);
        let (mut nav, mut bites) = (Nav::new(&world), Vec::new());
        let at = |pos| Prey { pos, radius: 0.5, exposure: 1.0, height: 0.0, ..Prey::default() };
        let (near, far) = (at(Vec2::ZERO), at(Vec2::new(0.0, -30.0)));
        let mut mgr = ZombieManager::new();
        mgr.to_spawn = 0;
        mgr.settle(Vec2::Y * 7.0, ZombieKind::Raptor, 0);
        mgr.mind[0].pounce.start(Vec2::Y * 7.0, 0, near.pos, &nav);
        for _ in 0..90 {
            mgr.update(0.016, near.pos, &[near, far], &world, &mut nav, &mut bites);
        }
        assert!(mgr.is_pinning(0) && mgr.pins == [(0, 0)]);
        // The victim falls: the first of the list is now somebody 30 m away.
        let was = mgr.position(0);
        for _ in 0..10 {
            mgr.update(0.016, near.pos, &[far], &world, &mut nav, &mut bites);
        }
        assert!(!mgr.is_pinning(0) && mgr.pins.is_empty());
        assert!(mgr.position(0).distance(was) < 3.0, "slid {} m", mgr.position(0).distance(was));
    }

    #[test]
    fn grid_follows_spawns_kills_and_removals() {
        let world = World::generate(MapId::EarthOutpost);
        let player = Vec2::ZERO;
        let (mut nav, mut bites) = (Nav::new(&world), Vec::new());
        let prey = [Prey { pos: player, radius: 0.5, exposure: 1.0, height: 0.0, ..Prey::default() }];
        let mut mgr = ZombieManager::new();
        mgr.to_spawn = 0;
        mgr.debug_spawn(60, &world, player);
        assert!(mgr.grid_stale);
        mgr.update(0.016, player, &prey, &world, &mut nav, &mut bites);
        assert!(!mgr.grid_stale);
        assert_grid_matches(&mgr);

        let mut hits = Vec::new();
        mgr.damage_in_cone(player, 0.0, Vec2::Y, 100.0, 0.0, 1e6, &mut hits);
        assert!(!hits.is_empty() && mgr.alive_count() > 0);

        // Run until the dead are swap-removed.
        for _ in 0..(bodies::LINGER / 0.016) as usize + 200 {
            mgr.update(0.016, player, &prey, &world, &mut nav, &mut bites);
            assert_grid_matches(&mgr);
        }
        assert_eq!(mgr.death_timer.len() as u32, mgr.alive_count());

        mgr.reset();
        mgr.to_spawn = 0;
        mgr.update(0.016, player, &prey, &world, &mut nav, &mut bites);
        assert_grid_matches(&mgr);
    }

    #[test]
    fn claws_do_not_reach_a_roof() {
        let world = World::generate(MapId::EarthOutpost);
        let (mut nav, mut bites) = (Nav::new(&world), Vec::new());
        let mut mgr = ZombieManager::new();
        mgr.to_spawn = 0;
        mgr.debug_spawn(1, &world, Vec2::ZERO);
        (mgr.pos_x[0], mgr.pos_z[0]) = (0.0, 0.9);
        mgr.hp[0] = 1000.0;
        // On the hood of a car they still bite; on its roof they do not, whatever the time.
        for (height, reached) in [(1.67, false), (3.0, false), (1.1, true), (0.0, true)] {
            let prey = [Prey { pos: Vec2::ZERO, radius: 0.5, exposure: 1.0, height, ..Prey::default() }];
            let mut hits = 0;
            for _ in 0..240 {
                mgr.update(1.0 / 60.0, Vec2::ZERO, &prey, &world, &mut nav, &mut bites);
                hits += bites.len();
            }
            assert_eq!(hits > 0, reached, "{hits} bites at {height} m");
        }
        // It leaves whoever it cannot reach for somebody on the ground close by.
        let prey = [Prey { pos: Vec2::ZERO, radius: 0.5, exposure: 1.0, height: 1.67, ..Prey::default() }, Prey { pos: Vec2::new(0.0, 6.0), radius: 0.4, exposure: 1.0, height: 0.0, ..Prey::default() }];
        let mut who = Vec::new();
        for _ in 0..600 {
            mgr.update(1.0 / 60.0, Vec2::ZERO, &prey, &world, &mut nav, &mut bites);
            who.extend(bites.iter().map(|b| b.prey));
        }
        assert!(!who.is_empty() && who.iter().all(|&k| k == 1));
    }

    #[test]
    fn a_blow_throws_back_and_leaves_them_reeling() {
        let world = World::generate(MapId::EarthOutpost);
        let player = Vec2::ZERO;
        let (mut nav, mut bites, mut hits) = (Nav::new(&world), Vec::new(), Vec::new());
        let prey = [Prey { pos: player, radius: 0.5, exposure: 1.0, height: 0.0, ..Prey::default() }];
        let mut mgr = ZombieManager::new();
        mgr.to_spawn = 0;
        mgr.debug_spawn(1, &world, player);
        (mgr.pos_x[0], mgr.pos_z[0]) = (0.0, 1.2);
        mgr.hp[0] = 1000.0;
        mgr.shove(player, 0.0, Vec2::NEG_Y, 1.7, 10.0, &mut hits);
        assert!(hits.is_empty(), "hit behind the back");
        mgr.shove(player, 0.0, Vec2::Y, 1.7, 10.0, &mut hits);
        assert!(hits.len() == 1 && !hits[0].killed);
        for _ in 0..30 {
            mgr.update(1.0 / 60.0, player, &prey, &world, &mut nav, &mut bites);
            assert!(bites.is_empty(), "bites while reeling");
        }
        let far = mgr.position(0).y;
        assert!(far > 2.2, "pushed to {far}");
        for _ in 0..120 {
            mgr.update(1.0 / 60.0, player, &prey, &world, &mut nav, &mut bites);
        }
        assert!(mgr.position(0).y < far, "never comes back");
    }

    /// Cost of a horde: `cargo test --release crowd_cost -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn crowd_cost() {
        let world = World::generate(MapId::EarthOutpost);
        for n in [500, 2000, 5000] {
            let (mut nav, mut bites) = (Nav::new(&world), Vec::new());
            let prey = [Prey { radius: 0.5, ..Prey::default() }];
            let mut mgr = ZombieManager::new();
            mgr.hold = true;
            for k in 0..n {
                let at = Vec2::from_angle(k as f32 * 2.399_963) * (4.0 + (k as f32).sqrt() * 0.75);
                mgr.add(at, Vec2::ZERO, if k % 7 == 0 { ZombieKind::Runner } else { ZombieKind::Shambler });
            }
            let mut ms: Vec<f64> = (0..180)
                .map(|_| {
                    let t = std::time::Instant::now();
                    nav.update_prey(1.0 / 60.0, std::iter::once(Vec3::ZERO));
                    mgr.update(1.0 / 60.0, Vec2::ZERO, &prey, &world, &mut nav, &mut bites);
                    t.elapsed().as_secs_f64() * 1e3
                })
                .collect();
            let grid = std::time::Instant::now();
            (0..100).for_each(|_| mgr.rebuild_grid());
            let grid = grid.elapsed().as_secs_f64() * 10.0;
            ms.sort_by(f64::total_cmp);
            println!("{n} hostiles: update mean {:.3} ms p99 {:.3}, of which the grid {grid:.4} ms", ms.iter().sum::<f64>() / 180.0, ms[178]);
        }
    }

    /// Stage 5 profiling of all C-kernel candidates at 500 and 2,000 enemies plus particles,
    /// building fire (48 fires) and vehicle rollover (16 vehicles).
    #[test]
    #[ignore]
    fn stage5_profile() {
        use crate::game::effects::{BloodKind, Effects};
        use crate::game::ids::MeshId;
        use crate::game::models::{set_ground_profile, GroundProfile};
        use crate::game::vehicles::{Controls, Vehicles};
        use crate::game::allies::AllyManager;

        // 1. 500 & 2,000 enemies: full update vs C17 crowd_sep vs grid rebuild (3 rounds, median).
        let world = World::generate(MapId::EarthOutpost);
        for n in [500usize, 2000] {
            let mut medians = Vec::new();
            let mut sep_medians = Vec::new();
            for _ in 0..3 {
                let (mut nav, mut bites) = (Nav::new(&world), Vec::new());
                let prey = [Prey { radius: 0.5, ..Prey::default() }];
                let mut mgr = ZombieManager::new();
                mgr.hold = true;
                for k in 0..n {
                    let at = Vec2::from_angle(k as f32 * 2.399_963) * (4.0 + (k as f32).sqrt() * 0.75);
                    mgr.add(at, Vec2::ZERO, if k % 7 == 0 { ZombieKind::Runner } else { ZombieKind::Shambler });
                }
                let mut ms: Vec<f64> = (0..120)
                    .map(|_| {
                        let t = std::time::Instant::now();
                        nav.update_prey(1.0 / 60.0, std::iter::once(Vec3::ZERO));
                        mgr.update(1.0 / 60.0, Vec2::ZERO, &prey, &world, &mut nav, &mut bites);
                        t.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();
                ms.sort_by(f64::total_cmp);
                medians.push(ms[ms.len() / 2]);

                // Measure C17 crowd_sep alone for the same population.
                let len = mgr.pos_x.len();
                let mut sep_ms: Vec<f64> = (0..60)
                    .map(|_| {
                        let t = std::time::Instant::now();
                        let c_params = wiel_engine::physics::crowd::CrowdParams {
                            mode: mgr.crowd_mode,
                            crowd_radius: 2.6,
                            pack_radius: 5.0,
                            height_limit: BODY,
                            stiffness: 4.5,
                        };
                        let mut c_out = wiel_engine::physics::crowd::CrowdOut {
                            sep_x: &mut mgr.crowd_sep_x[..len],
                            sep_z: &mut mgr.crowd_sep_z[..len],
                            crowd_x: &mut mgr.crowd_push_x[..len],
                            crowd_z: &mut mgr.crowd_push_z[..len],
                            pack_near: &mut mgr.crowd_pack[..len],
                        };
                        wiel_engine::physics::crowd::crowd_sep(
                            &c_params,
                            &mgr.pos_x[..len],
                            &mgr.pos_z[..len],
                            &mgr.lift[..len],
                            &mgr.radius[..len],
                            &mgr.crowd_active[..len],
                            &mut c_out,
                            &mut mgr.crowd_scratch,
                        );
                        t.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();
                sep_ms.sort_by(f64::total_cmp);
                sep_medians.push(sep_ms[sep_ms.len() / 2]);
            }
            medians.sort_by(f64::total_cmp);
            sep_medians.sort_by(f64::total_cmp);
            println!(
                "[stage5] {n} enemies: total median={:.3} ms (runs: {:.3}/{:.3}/{:.3}), C17 crowd_sep={:.3} ms",
                medians[1], medians[0], medians[1], medians[2], sep_medians[1]
            );
        }

        // 2. Effects::update (full particle/fluid/flame pool).
        let mut fx = Effects::new();
        for k in 0..40 {
            let p = Vec3::new((k % 8) as f32 * 2.0, 1.0, (k / 8) as f32 * 2.0);
            fx.spawn_explosion(p);
            fx.spawn_blood_kind(p, Vec2::X, true, false, BloodKind::Zombie);
        }
        let mut fx_ms: Vec<f64> = (0..180)
            .map(|_| {
                let t = std::time::Instant::now();
                fx.update(1.0 / 60.0);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        fx_ms.sort_by(f64::total_cmp);
        println!("[stage5] Effects::update (full pools): median={:.4} ms p99={:.4} ms", fx_ms[90], fx_ms[178]);

        // 3. Town::update_fires at the 48-fire cap (5 Hz tick).
        set_ground_profile(GroundProfile::SnowTown);
        let mut snow = World::generate(MapId::SnowTown);
        let town = snow.town.as_mut().unwrap();
        for i in 0..town.buildings.len() {
            town.ignite_building(i);
        }
        for _ in 0..30 {
            town.update_fires(0.2, Vec3::new(3.0, 0.0, 1.0), 0.0);
        }
        let active_fires = town.fire_count();
        let mut fire_ms: Vec<f64> = (0..60)
            .map(|_| {
                let t = std::time::Instant::now();
                town.update_fires(0.2, Vec3::new(3.0, 0.0, 1.0), 0.0);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        fire_ms.sort_by(f64::total_cmp);
        println!(
            "[stage5] Town::update_fires ({active_fires} fires, 5 Hz tick): median={:.4} ms/tick ({:.4} ms/frame @60Hz)",
            fire_ms[30],
            fire_ms[30] / 12.0
        );

        // 4. Vehicles::update + crash + rollover with 16 vehicles.
        set_ground_profile(GroundProfile::Lab);
        let mut lab = World::generate(MapId::PhysicsLab);
        lab.props.clear();
        lab.index_colliders();
        let mut cars = Vehicles::default();
        for k in 0..16 {
            let a = k as f32 * std::f32::consts::TAU / 16.0;
            let at = Vec2::from_angle(a) * 14.0;
            cars.leave(if k % 4 == 0 { MeshId::Tank } else { MeshId::Saloon }, at, a + std::f32::consts::PI);
        }
        cars.blast(Vec3::ZERO, 20.0, 260.0);
        let (mut squad, mut fx2) = (AllyManager::new(), Effects::new());
        let mut veh_ms: Vec<f64> = (0..180)
            .map(|_| {
                let t = std::time::Instant::now();
                cars.update(1.0 / 60.0, Controls::default(), &lab, &mut squad, &mut fx2);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        veh_ms.sort_by(f64::total_cmp);
        println!("[stage5] Vehicles::update (16 rolling/colliding): median={:.4} ms p99={:.4} ms", veh_ms[90], veh_ms[178]);
    }
}
