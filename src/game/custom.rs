//! Maps made from scratch in the editor: their settings, the units placed on them and their file.
//!
//! ```text
//! made medium hills grass 7       size, shape, ground and seed it was created with
//! name First landing
//! set season winter
//! dial rain 0.6                   a number, see `custom/dials.rs`
//! foe runner 4 2 boss             weight in the waves, first wave, and whether it can be a boss
//! brief Hold the bridge.
//! mark sentinel X Z YAW [hp=150]  a unit, and what it does not share with the others of its kind
//! heights 12 4a10*40 4a22 ...     row 12: heights in 16 bits, with how many times each one comes
//! paint 12 a40b3 ...              row 12: one letter per texture
//! ```
//! The objects are saved like the changes of any other map, see `editor/file.rs`.
//!
//! That is the file to share a map, and how all of them were saved before. In `maps/` each one has a
//! folder now, see `custom/folder.rs`.

pub mod dials;
pub mod folder;
pub mod rules;
pub mod water;

use std::fmt::Write;

use glam::{Vec2, Vec3};

use wiel_engine::lighting::{Lighting, SceneLook, Sky as SkyLook, View};
use wiel_engine::sea::Optics;
use wiel_engine::types::TimeOfDay;

use crate::game::allies::Role;
use crate::game::build::Role as Works;
use crate::game::ids::MapId;
use crate::game::items::ItemKind;
use crate::game::models::catalog::quarter_turn;
use crate::game::models::custom::{Land, DEEPEST, HIGHEST};
use crate::game::models::town::{footprint, Kind as House};
use crate::game::vehicles::VehicleKind;
use crate::game::weapons::WeaponKind;
use crate::game::zombie::ZombieKind;
use dials::Dial;
use rules::{Mix, Rules, FOES};

/// Maps that can be saved.
pub const MOST_MAPS: usize = 999;
/// Longest name of a map and longest text of a mission.
pub const NAME: usize = 24;
pub const BRIEF: usize = 180;

/// List of choices with a label each. The name in the file is the label in lower case with `_`.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($item:ident = $label:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[repr(u8)]
        #[derive(Copy, Clone, Debug, PartialEq, Eq)]
        pub enum $name { $($item),+ }

        #[allow(dead_code)]
        impl $name {
            pub const LABELS: &'static [&'static str] = &[$($label),+];
            pub const ALL: [Self; Self::LABELS.len()] = [$(Self::$item),+];

            pub fn label(self) -> &'static str {
                Self::LABELS[self as usize]
            }

            pub fn next(self, back: bool) -> Self {
                Self::ALL[(self as usize + if back { Self::ALL.len() - 1 } else { 1 }) % Self::ALL.len()]
            }

            pub fn named(name: &str) -> Option<Self> {
                find(Self::LABELS, name).map(|k| Self::ALL[k])
            }
        }
    };
}

/// Place of `name`, written as in the files, among some labels.
fn find(labels: &[&str], name: &str) -> Option<usize> {
    labels.iter().position(|l| l.len() == name.len() && l.bytes().zip(name.bytes()).all(|(a, b)| code(a) == code(b)))
}

fn code(b: u8) -> u8 {
    if b == b' ' { b'_' } else { b.to_ascii_lowercase() }
}

/// Settings renamed after files were saved under their old names.
/// `put_named` and the agent-layer validator both funnel through here.
pub(crate) fn renamed_setting(name: &str) -> &str {
    if find(&["NEW WATER COLOR"], name).is_some() { "water_color" } else { name }
}

/// A label as it is written in the files.
struct Code(&'static str);

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.0.bytes().try_for_each(|b| f.write_char(code(b) as char))
    }
}

choices!(Size { Small = "SMALL", Medium = "MEDIUM", Large = "LARGE", Huge = "HUGE" });
choices!(
    /// Relief of a new map.
    Shape { Flat = "FLAT", Hills = "HILLS", Mountains = "MOUNTAINS", Valley = "RIVER VALLEY", Lakes = "LAKES", Island = "ISLAND", Dunes = "DUNES", Canyon = "CANYON" }
);
choices!(Ground {
    Grass = "GRASS", DryGrass = "DRY GRASS", Forest = "FOREST", Dirt = "DIRT", Mud = "MUD", Sand = "SAND", RedSand = "RED SAND", Gravel = "GRAVEL",
    Rock = "ROCK", Snow = "SNOW", Ice = "ICE", Concrete = "CONCRETE", Asphalt = "ASPHALT", Ash = "ASH", Lava = "LAVA", Alien = "ALIEN",
    EmeraldMembrane = "EMERALD MEMBRANE", GigerBone = "HIVE BONE", CarapaceWave = "CARAPACE WAVE", BiomechTendon = "BIOMECH TENDON",
    BiolumBasalt = "BIOLUM BASALT", CorrodedCrust = "CORRODED CRUST", BronzeRibs = "BRONZE RIBS", ReptileFlesh = "REPTILE FLESH",
    CrimsonViscera = "CRIMSON VISCERA", PaleTissue = "PALE TISSUE",
});

/// First index in `Ground::ALL` belonging to the procedural/Banana Pro texture library.
pub const LIBRARY_GROUND_START: usize = 16;
choices!(Sky { Fair = "FAIR", Overcast = "OVERCAST", Storm = "STORM", Alien = "ALIEN", Space = "SPACE" });
choices!(CloudType { Cumulus = "CUMULUS", Stratus = "STRATUS", Anvil = "ANVIL", Cirrus = "CIRRUS", ValleyMist = "VALLEY MIST" });
choices!(SpaceStorm { Off = "OFF", Nebula = "NEBULA", IonStorm = "ION STORM", SolarFlare = "SOLAR FLARE" });
choices!(Season { Spring = "SPRING", Summer = "SUMMER", Autumn = "AUTUMN", Winter = "WINTER" });
choices!(
    /// Who comes in waves.
    Waves { Off = "OFF", Infected = "INFECTED", Aliens = "ALIENS", Machines = "MACHINES", Dinosaurs = "DINOSAURS", Frozen = "FROZEN", Insects = "INSECTS", Soldiers = "SOLDIERS", Germans = "WEHRMACHT", Mix = "OWN MIX" }
);

pub const TINTS: [(&str, [f32; 3]); 10] = [
    ("NATURAL", [1.0, 1.0, 1.0]),
    ("WARM", [1.18, 0.98, 0.74]),
    ("GOLD", [1.35, 0.95, 0.42]),
    ("ORANGE", [1.45, 0.72, 0.32]),
    ("RED", [1.50, 0.36, 0.28]),
    ("PINK", [1.35, 0.66, 1.00]),
    ("PURPLE", [0.88, 0.52, 1.45]),
    ("BLUE", [0.48, 0.74, 1.55]),
    ("COLD", [0.80, 0.98, 1.24]),
    ("GREEN", [0.58, 1.28, 0.62]),
];
const TINT_NAMES: [&str; TINTS.len()] = {
    let mut names = [""; TINTS.len()];
    let mut k = 0;
    while k < names.len() {
        names[k] = TINTS[k].0;
        k += 1;
    }
    names
};

/// What can be chosen for a map besides its ground.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Set {
    Sky,
    FogColor,
    SunHeight,
    Sun,
    Moon,
    LightColor,
    Season,
    WavePattern,
    WaterLook,
    CloudType,
    SpaceStorm,
    Waves,
    Mode,
    Difficulty,
    Building,
    GlobalWater,
    WaterColor,
}

pub struct Setting {
    pub label: &'static str,
    pub values: &'static [&'static str],
    /// Value of a new map.
    start: u8,
}

const fn setting(label: &'static str, values: &'static [&'static str], start: u8) -> Setting {
    Setting { label, values, start }
}

/// In the order of `Set`.
pub const SETTINGS: [Setting; 17] = [
    setting("SKY", Sky::LABELS, 0),
    setting("FOG COLOR", &TINT_NAMES, 0),
    setting("SUN HEIGHT", &["BY THE HOUR", "LOW", "MEDIUM", "HIGH", "OVERHEAD"], 0),
    setting("SUN", &["OFF", "ON"], 1),
    setting("MOON", &["OFF", "ON"], 1),
    setting("LIGHT COLOR", &TINT_NAMES, 0),
    setting("SEASON", Season::LABELS, 1),
    setting("PATTERN", dials::PATTERNS, 0),
    setting("WATER LOOK", dials::LOOKS, 0),
    setting("CLOUD TYPE", CloudType::LABELS, 0),
    setting("SPACE STORM", SpaceStorm::LABELS, 0),
    setting("ENEMY WAVES", Waves::LABELS, 0),
    setting("MODE", &["SURVIVAL", "MISSION"], 0),
    setting("DIFFICULTY", &["EASY", "NORMAL", "HARD"], 1),
    setting("BUILDING", &["OFF", "ON"], 0),
    setting("GLOBAL WATER", &["OFF", "ON"], 1),
    setting("WATER COLOR", &water::Palette::LABELS, 0),
];

const KIND_COUNT: usize = 131;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CivilianModel {
    Man,
    Woman,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CivilianMotion {
    Idle,
    Walk,
    Run,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitOwner {
    #[default]
    Default,
    Player,
    Enemy,
}

impl UnitOwner {
    pub fn is_default(&self) -> bool {
        *self == Self::Default
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "DEFAULT",
            Self::Player => "PLAYER 1",
            Self::Enemy => "ENEMY",
        }
    }

    pub fn next(self, back: bool) -> Self {
        match (self, back) {
            (Self::Default, false) | (Self::Enemy, true) => Self::Player,
            (Self::Player, false) | (Self::Default, true) => Self::Enemy,
            _ => Self::Default,
        }
    }
}

/// Something placed on the map that is not an object.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum What {
    Start,
    Squad(Role),
    Civilian(CivilianModel, CivilianMotion),
    Foe(ZombieKind),
    /// The same creature, of the species of LV-426.
    Xeno(ZombieKind),
    /// Soldier that keeps its post.
    Guard,
    /// Where the waves come from.
    Entry,
    Ride(VehicleKind),
    Blaze(Blaze),
    Lamp([f32; 3]),
    /// Structure that stands from the start.
    Structure(Works),
    /// Thing on the ground to pick up.
    Loose(ItemKind),
    /// Where this enemy keeps coming from, one by one.
    Nest(ZombieKind),
    /// Spot that has to be reached.
    Goal,
    Whirlpool,
    /// Building with its inside, and the color of its walls. The ground gets level under it.
    Building(House, [f32; 3]),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Blaze {
    Fire,
    /// Wreck or building that burns, with its column of smoke.
    Big,
    Smoke,
    Steam,
}

pub struct Kind {
    /// Name in the files: never change it.
    pub name: &'static str,
    pub label: &'static str,
    pub what: What,
}

const fn kind(name: &'static str, label: &'static str, what: What) -> Kind {
    Kind { name, label, what }
}

pub const KINDS: [Kind; KIND_COUNT] = [
    kind("start", "YOU START", What::Start),
    kind("rifleman", "RIFLEMAN", What::Squad(Role::Rifleman)),
    kind("smg", "SMG", What::Squad(Role::Smg)),
    kind("gunner", "GUNNER", What::Squad(Role::Gunner)),
    kind("medic", "MEDIC", What::Squad(Role::Medic)),
    kind("civilian", "MAN IDLE", What::Civilian(CivilianModel::Man, CivilianMotion::Idle)),
    kind("civilian_female", "WOMAN IDLE", What::Civilian(CivilianModel::Woman, CivilianMotion::Idle)),
    kind("civilian_walk", "MAN WALK", What::Civilian(CivilianModel::Man, CivilianMotion::Walk)),
    kind("civilian_female_walk", "WOMAN WALK", What::Civilian(CivilianModel::Woman, CivilianMotion::Walk)),
    kind("civilian_run", "MAN RUN", What::Civilian(CivilianModel::Man, CivilianMotion::Run)),
    kind("civilian_female_run", "WOMAN RUN", What::Civilian(CivilianModel::Woman, CivilianMotion::Run)),
    kind("black_hawk", "BLACK HAWK", What::Ride(VehicleKind::BlackHawk)),
    kind("little_bird", "LITTLE BIRD", What::Ride(VehicleKind::LittleBird)),
    kind("boat", "BOAT", What::Ride(VehicleKind::Boat)),
    kind("jetski", "JET SKI", What::Ride(VehicleKind::JetSki)),
    kind("humvee", "HUMVEE", What::Ride(VehicleKind::Humvee)),
    kind("motorcycle", "MOTORCYCLE", What::Ride(VehicleKind::Motorcycle)),
    kind("rover", "ROVER", What::Ride(VehicleKind::Rover)),
    kind("apc", "APC", What::Ride(VehicleKind::Apc)),
    kind("tank", "BATTLE TANK", What::Ride(VehicleKind::Tank)),
    kind("medium_tank", "MEDIUM TANK", What::Ride(VehicleKind::MediumTank)),
    kind("shambler", "INFECTED", What::Foe(ZombieKind::Shambler)),
    kind("runner", "RUNNER", What::Foe(ZombieKind::Runner)),
    kind("brute", "BRUTE", What::Foe(ZombieKind::Brute)),
    kind("soldier", "SOLDIER", What::Foe(ZombieKind::Soldier)),
    kind("guard", "GUARD", What::Guard),
    kind("raptor", "RAPTOR", What::Foe(ZombieKind::Raptor)),
    kind("rex", "REX", What::Foe(ZombieKind::Rex)),
    kind("squid", "SQUID", What::Foe(ZombieKind::Squid)),
    kind("android", "ANDROID", What::Foe(ZombieKind::Android)),
    kind("juggernaut", "JUGGERNAUT", What::Foe(ZombieKind::Juggernaut)),
    kind("sentinel", "SENTINEL", What::Foe(ZombieKind::Sentinel)),
    kind("walker", "WALKER", What::Foe(ZombieKind::Walker)),
    kind("drone", "XENO DRONE", What::Xeno(ZombieKind::Shambler)),
    kind("warrior", "XENO WARRIOR", What::Xeno(ZombieKind::Warrior)),
    kind("scarab", "SCARAB", What::Foe(ZombieKind::Scarab)),
    kind("mantis", "MANTIS", What::Foe(ZombieKind::Mantis)),
    kind("worm", "WORM", What::Foe(ZombieKind::Worm)),
    kind("tyrant", "TYRANT", What::Foe(ZombieKind::Tyrant)),
    kind("queen", "QUEEN", What::Foe(ZombieKind::Queen)),
    kind("entry", "WAVE ENTRY", What::Entry),
    kind("fire", "FIRE", What::Blaze(Blaze::Fire)),
    kind("big_fire", "BIG FIRE", What::Blaze(Blaze::Big)),
    kind("smoke", "SMOKE", What::Blaze(Blaze::Smoke)),
    kind("steam", "STEAM", What::Blaze(Blaze::Steam)),
    kind("lamp_white", "WHITE LIGHT", What::Lamp([1.0, 0.95, 0.85])),
    kind("lamp_warm", "WARM LIGHT", What::Lamp([1.0, 0.62, 0.28])),
    kind("lamp_red", "RED LIGHT", What::Lamp([1.0, 0.12, 0.08])),
    kind("lamp_green", "GREEN LIGHT", What::Lamp([0.20, 1.0, 0.30])),
    kind("lamp_blue", "BLUE LIGHT", What::Lamp([0.16, 0.42, 1.0])),
    kind("lamp_purple", "PURPLE LIGHT", What::Lamp([0.70, 0.22, 1.0])),
    kind("build_wall", "WALL", What::Structure(Works::Wall)),
    kind("build_fence", "PALISADE", What::Structure(Works::Fence)),
    kind("build_wire", "BARBED WIRE", What::Structure(Works::Wire)),
    kind("build_gate", "GATE", What::Structure(Works::Gate)),
    kind("build_tower", "WATCHTOWER", What::Structure(Works::Tower)),
    kind("build_gun", "GUN TURRET", What::Structure(Works::Gun)),
    kind("build_cannon", "CANNON", What::Structure(Works::Cannon)),
    kind("build_flame", "FLAME TURRET", What::Structure(Works::Flame)),
    kind("build_missile", "MISSILES", What::Structure(Works::Missile)),
    kind("build_floodlight", "FLOODLIGHT", What::Structure(Works::Lamp)),
    kind("build_mine", "MINES", What::Structure(Works::Mine)),
    kind("build_bunker", "BUNKER", What::Structure(Works::Bunker)),
    kind("build_barracks", "BARRACKS", What::Structure(Works::Barracks)),
    kind("build_armory", "ARMORY", What::Structure(Works::Armory)),
    kind("build_infirmary", "INFIRMARY", What::Structure(Works::Infirmary)),
    kind("build_power", "GENERATOR", What::Structure(Works::Power)),
    kind("item_medkit", "MEDKIT", What::Loose(ItemKind::Medkit)),
    kind("item_bandage", "BANDAGE", What::Loose(ItemKind::Bandage)),
    kind("item_adrenaline", "ADRENALINE", What::Loose(ItemKind::Adrenaline)),
    kind("item_defibrillator", "DEFIBRILLAT.", What::Loose(ItemKind::Defibrillator)),
    kind("item_ration", "RATION", What::Loose(ItemKind::Ration)),
    kind("item_grenade", "GRENADE", What::Loose(ItemKind::Grenade)),
    kind("item_smoke", "SMOKE GREN.", What::Loose(ItemKind::Smoke)),
    kind("item_stun", "STUN GREN.", What::Loose(ItemKind::Stun)),
    kind("item_can", "JERRY CAN", What::Loose(ItemKind::JerryCan)),
    kind("item_extinguisher", "EXTINGUISHER", What::Loose(ItemKind::Extinguisher)),
    kind("item_mag", "RIFLE MAG.", What::Loose(ItemKind::Mag(WeaponKind::AssaultRifle))),
    kind("item_rifle", "RIFLE", What::Loose(ItemKind::Weapon(WeaponKind::AssaultRifle))),
    kind("item_shotgun", "SHOTGUN", What::Loose(ItemKind::Weapon(WeaponKind::Shotgun))),
    kind("item_sniper", "SNIPER RIFLE", What::Loose(ItemKind::Weapon(WeaponKind::Sniper))),
    kind("item_m249", "M249", What::Loose(ItemKind::Weapon(WeaponKind::M249))),
    kind("item_launcher", "GREN. LAUNCH", What::Loose(ItemKind::Weapon(WeaponKind::GrenadeLauncher))),
    kind("item_missiles", "MISSILE L.", What::Loose(ItemKind::Weapon(WeaponKind::MissileLauncher))),
    kind("nest_shambler", "INFECTED", What::Nest(ZombieKind::Shambler)),
    kind("nest_runner", "RUNNER", What::Nest(ZombieKind::Runner)),
    kind("nest_brute", "BRUTE", What::Nest(ZombieKind::Brute)),
    kind("nest_soldier", "SOLDIER", What::Nest(ZombieKind::Soldier)),
    kind("nest_raptor", "RAPTOR", What::Nest(ZombieKind::Raptor)),
    kind("nest_squid", "SQUID", What::Nest(ZombieKind::Squid)),
    kind("nest_android", "ANDROID", What::Nest(ZombieKind::Android)),
    kind("nest_sentinel", "SENTINEL", What::Nest(ZombieKind::Sentinel)),
    kind("nest_scarab", "SCARAB", What::Nest(ZombieKind::Scarab)),
    kind("nest_mantis", "MANTIS", What::Nest(ZombieKind::Mantis)),
    kind("nest_worm", "WORM", What::Nest(ZombieKind::Worm)),
    kind("goal", "REACH SPOT", What::Goal),
    kind("whirlpool", "WHIRLPOOL", What::Whirlpool),
    kind("house_cream", "CREAM HOUSE", What::Building(House::HouseA, [1.0, 0.97, 0.86])),
    kind("house_blue", "BLUE HOUSE", What::Building(House::HouseB, [0.70, 0.84, 1.0])),
    kind("house_mint", "MINT HOUSE", What::Building(House::HouseA, [0.76, 0.98, 0.80])),
    kind("house_brick", "BRICK HOUSE", What::Building(House::HouseB, [0.92, 0.58, 0.48])),
    kind("house_sand", "SAND HOUSE", What::Building(House::HouseA, [0.95, 0.82, 0.58])),
    kind("house_lilac", "LILAC HOUSE", What::Building(House::HouseB, [0.88, 0.80, 0.98])),
    kind("cabin_1", "CABIN 1", What::Building(House::Cabin0, [1.0; 3])),
    kind("cabin_2", "CABIN 2", What::Building(House::Cabin1, [1.0; 3])),
    kind("cabin_3", "CABIN 3", What::Building(House::Cabin2, [1.0; 3])),
    kind("cabin_4", "CABIN 4", What::Building(House::Cabin3, [1.0; 3])),
    kind("cabin_5", "CABIN 5", What::Building(House::Cabin4, [1.0; 3])),
    kind("cabin_6", "CABIN 6", What::Building(House::Cabin5, [1.0; 3])),
    kind("lodge_1", "SNOW HOUSE 1", What::Building(House::Lodge0, [1.0; 3])),
    kind("lodge_2", "SNOW HOUSE 2", What::Building(House::Lodge1, [1.0; 3])),
    kind("lodge_3", "SNOW HOUSE 3", What::Building(House::Lodge2, [1.0; 3])),
    kind("lodge_4", "SNOW HOUSE 4", What::Building(House::Lodge3, [1.0; 3])),
    kind("lodge_5", "SNOW HOUSE 5", What::Building(House::Lodge4, [1.0; 3])),
    kind("lodge_6", "SNOW HOUSE 6", What::Building(House::Lodge5, [1.0; 3])),
    kind("lodge_7", "SNOW HOUSE 7", What::Building(House::Lodge6, [1.0; 3])),
    kind("lodge_8", "SNOW HOUSE 8", What::Building(House::Lodge7, [1.0; 3])),
    kind("lodge_9", "SNOW HOUSE 9", What::Building(House::Lodge8, [1.0; 3])),
    kind("lodge_10", "SNOW HOUSE10", What::Building(House::Lodge9, [1.0; 3])),
    kind("flats", "FLATS", What::Building(House::Flats, [1.0; 3])),
    kind("market", "MARKET", What::Building(House::Market, [1.0; 3])),
    kind("police_station", "POLICE", What::Building(House::Police, [1.0; 3])),
    kind("hospital", "HOSPITAL", What::Building(House::Hospital, [1.0; 3])),
    kind("large_hospital", "BIG HOSPITAL", What::Building(House::Mercy, [1.0; 3])),
    kind("burger_bar", "BURGER BAR", What::Building(House::Burger, [1.0; 3])),
    kind("gas_station", "GAS STATION", What::Building(House::Station, [1.0; 3])),
    kind("gas_canopy", "GAS PUMPS", What::Building(House::Canopy, [1.0; 3])),
    kind("shed", "SHED", What::Building(House::Shed, [1.0; 3])),
    kind("barn", "BARN", What::Building(House::Barn, [1.0; 3])),
    kind("church", "CHURCH", What::Building(House::Church, [1.0; 3])),
    kind("factory", "FACTORY", What::Building(House::Factory, [1.0; 3])),
];

impl Kind {
    pub fn can_assign_player(&self) -> bool {
        matches!(self.what, What::Squad(_) | What::Guard | What::Foe(ZombieKind::Soldier) | What::Civilian(..))
    }

    pub fn hostile(&self) -> bool {
        matches!(self.what, What::Foe(_) | What::Xeno(_) | What::Guard | What::Entry | What::Nest(_))
    }

    /// Something of the game stands there; the others are marked with a flag.
    pub fn shows(&self) -> bool {
        !matches!(self.what, What::Entry | What::Nest(_) | What::Goal | What::Blaze(Blaze::Smoke | Blaze::Steam))
    }

    /// Radius of its circle in the editor.
    pub fn reach(&self) -> f32 {
        match self.what {
            What::Ride(VehicleKind::BlackHawk) => 4.5,
            What::Ride(VehicleKind::Motorcycle) => 1.2,
            What::Ride(VehicleKind::JetSki) => 1.5,
            What::Ride(_) => 3.0,
            What::Foe(ZombieKind::Walker | ZombieKind::Queen | ZombieKind::Tyrant | ZombieKind::Rex) => 2.6,
            What::Entry | What::Nest(_) | What::Goal | What::Blaze(Blaze::Big) => 2.0,
            What::Whirlpool => 5.0,
            What::Structure(r) => (r.plan().size.x.max(r.plan().size.z) * 0.5).max(1.0),
            What::Loose(_) => 0.6,
            What::Building(k, _) => {
                let (lo, hi) = footprint(k);
                lo.abs().max(hi).length()
            }
            _ => 0.9,
        }
    }

    pub fn color(&self) -> [f32; 4] {
        match self.what {
            What::Start => [1.0, 1.0, 1.0, 2.2],
            What::Squad(_) | What::Ride(_) => [0.20, 0.75, 1.0, 1.8],
            What::Lamp(c) => [c[0], c[1], c[2], 1.6],
            What::Blaze(_) => [1.0, 0.55, 0.15, 1.8],
            What::Structure(_) | What::Building(..) => [0.55, 0.62, 0.70, 1.8],
            What::Civilian(..) => [0.48, 1.0, 0.73, 1.5],
            What::Loose(_) => [0.40, 1.0, 0.45, 1.8],
            What::Goal => [1.0, 0.85, 0.20, 2.2],
            What::Whirlpool => [0.20, 0.55, 1.0, 1.8],
            _ => [1.0, 0.16, 0.10, 1.8],
        }
    }
}

pub fn kind_named(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name)
}

/// What one unit does not share with the others of its kind.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Gear {
    /// Percentage of the usual health.
    pub health: u16,
    /// Weapon of a soldier of the squad: its number in `WeaponKind::ALL` plus 1, or 0 for the usual one.
    pub gun: u8,
    /// More than what they carry anyway.
    pub mags: u8,
    pub grenades: u8,
    pub medkits: u8,
}

impl Default for Gear {
    fn default() -> Self {
        Self { health: 100, gun: 0, mags: 0, grenades: 0, medkits: 0 }
    }
}

impl Gear {
    pub const HEALTH: std::ops::RangeInclusive<u16> = 25..=1000;
    pub const MOST: u8 = 9;

    pub fn weapon(&self) -> Option<WeaponKind> {
        WeaponKind::ALL.get((self.gun as usize).checked_sub(1)?).copied()
    }

    /// The next weapon that the squad can fire.
    pub fn turn_gun(&mut self, back: bool) {
        let n = WeaponKind::ALL.len() + 1;
        loop {
            self.gun = ((self.gun as usize + if back { n - 1 } else { 1 }) % n) as u8;
            if self.weapon().is_none_or(|w| w.fires_bullets()) {
                return;
            }
        }
    }
}

/// Place of a building on the map.
#[derive(Copy, Clone, Debug)]
pub struct Plot {
    pub kind: House,
    pub tint: [f32; 3],
    pub at: Vec2,
    pub turn: u8,
    pub lo: Vec2,
    pub hi: Vec2,
}

impl Plot {
    pub fn overlaps(&self, o: &Plot) -> bool {
        self.lo.max(o.lo).cmplt(self.hi.min(o.hi)).all()
    }
}

#[derive(Copy, Clone)]
pub struct Mark {
    pub kind: &'static Kind,
    pub pos: Vec2,
    pub yaw: f32,
    pub gear: Gear,
    pub owner: UnitOwner,
    /// Number that the layer of the agent knows it by, or 0 if the author placed it.
    pub id: u32,
    /// Number of the author's file, the same for as long as the unit exists. It does not count when comparing.
    pub own: u32,
}

impl Mark {
    pub fn new(kind: &'static Kind, pos: Vec2, yaw: f32) -> Self {
        Self { kind, pos, yaw, gear: Gear::default(), owner: UnitOwner::Default, id: 0, own: 0 }
    }

    pub fn player_owned(&self) -> bool {
        self.owner == UnitOwner::Player || self.owner.is_default() && matches!(self.kind.what, What::Squad(_))
    }

    pub fn enemy_owned(&self) -> bool {
        if self.owner.is_default() {
            matches!(self.kind.what, What::Foe(_) | What::Xeno(_) | What::Guard)
        } else {
            self.owner == UnitOwner::Enemy
        }
    }

    /// Structures only stand in quarter turns.
    pub fn quarter(&self) -> u8 {
        (self.yaw / std::f32::consts::FRAC_PI_2).round().rem_euclid(4.0) as u8
    }

    /// Where it stands, if it is a building.
    pub fn plot(&self) -> Option<Plot> {
        let What::Building(kind, tint) = self.kind.what else { return None };
        // On whole meters, as the cells of the paths
        let (at, turn, (lo, hi)) = (self.pos.round(), self.quarter(), footprint(kind));
        let (a, b) = (at + quarter_turn(turn, lo), at + quarter_turn(turn, hi));
        Some(Plot { kind, tint, at, turn, lo: a.min(b), hi: a.max(b) })
    }
}

impl PartialEq for Mark {
    fn eq(&self, o: &Self) -> bool {
        self.kind.name == o.kind.name && self.pos == o.pos && self.yaw == o.yaw && self.gear == o.gear && self.owner == o.owner && self.id == o.id
    }
}

/// Everything about a map except its ground and its objects.
#[derive(Clone, PartialEq)]
pub struct Plan {
    values: [u8; SETTINGS.len()],
    dials: [f32; dials::COUNT],
    pub mix: Mix,
    /// Letters, digits and spaces that the screen can show.
    pub name: String,
    /// What the player reads when the battle begins.
    pub brief: String,
    pub marks: Vec<Mark>,
    pub water: Vec<water::Body>,
}

impl Default for Plan {
    fn default() -> Self {
        Self {
            values: std::array::from_fn(|k| SETTINGS[k].start),
            dials: std::array::from_fn(|k| dials::GAUGES[k].start),
            mix: rules::new_mix(),
            name: String::new(),
            brief: String::new(),
            marks: Vec::new(),
            water: Vec::new(),
        }
    }
}

impl Plan {
    pub fn dial(&self, d: Dial) -> f32 {
        self.dials[d as usize]
    }

    pub fn set_dial(&mut self, d: Dial, v: f32) {
        self.dials[d as usize] = d.snap(v);
    }

    /// Weather of `dials::PRESETS`.
    pub fn weather_preset(&mut self, k: usize) {
        dials::PRESET_ZERO.iter().for_each(|&d| self.set_dial(d, 0.0));
        dials::PRESETS[k].1.iter().for_each(|&(d, v)| self.set_dial(d, v));
    }

    /// The sky and the weather of a new map, or its rules. What was written and placed stays.
    pub fn restore(&mut self, rules: bool) {
        let new = Self::default();
        for &d in Dial::ALL.iter().filter(|&&d| dials::is_rule(d) == rules) {
            self.dials[d as usize] = new.dials[d as usize];
        }
        for k in (0..SETTINGS.len()).filter(|&k| (k >= Set::Waves as usize) == rules) {
            self.values[k] = new.values[k];
        }
        if rules {
            self.mix = new.mix;
        }
    }

    pub fn rules(&self) -> Rules {
        let (health, damage) = [(0.7, 0.6), (1.0, 1.0), (1.45, 1.5)][self.get(Set::Difficulty)];
        Rules {
            first: self.dial(Dial::FirstWave) as u32,
            extra: self.dial(Dial::ExtraWave) as u32,
            gap: self.dial(Dial::SpawnGap),
            rest: self.dial(Dial::Break),
            most: self.dial(Dial::MostAlive) as u32,
            health,
            damage,
            boss_every: self.dial(Dial::BossEvery) as u32,
            mix: self.mix,
            own_mix: self.waves() == Waves::Mix,
        }
    }

    pub fn mission(&self) -> bool {
        self.get(Set::Mode) == 1
    }

    pub fn building(&self) -> bool {
        self.get(Set::Building) == 1
    }

    /// Shape of the water at second `time`, or `None` if it is still.
    pub fn sea(&self, time: f32) -> Option<wiel_engine::sea::Sea> {
        let style = dials::SeaStyle { pattern: self.get(Set::WavePattern), optics: [Optics::Standard, Optics::Golden, Optics::Sapito][self.get(Set::WaterLook)] };
        let mut whirls = self.marks.iter().filter(|m| m.kind.what == What::Whirlpool).map(|m| m.pos).peekable();
        (self.dial(Dial::WaveHeight) > 0.0 || style.optics != Optics::Standard || whirls.peek().is_some()).then(|| dials::sea(|d| self.dial(d), style, whirls, time))
    }

    /// Live optical and wave configuration for the global sea on custom maps.
    pub fn ocean_config(&self) -> wiel_engine::ocean::OceanConfig {
        let wave_h = self.dial(Dial::WaveHeight);
        let wave_len = self.dial(Dial::WaveLength);
        let wave_spd = self.dial(Dial::WaveSpeed);
        let crests = self.dial(Dial::Crests);
        let chaos = self.dial(Dial::Chaos);
        #[allow(unused_mut)]
        let mut cfg = wiel_engine::ocean::OceanConfig {
            wind_speed: (2.5 + wave_h * 6.5 * wave_spd.max(0.25)).clamp(1.5, 18.0),
            wind_dir: dials::heading(self.dial(Dial::Swell)).to_angle(),
            fetch_km: (18.0 + wave_len * 2.2).clamp(15.0, 150.0),
            water_depth: 18.0,
            choppiness: (0.35 + crests * 0.90).clamp(0.2, 1.35),
            foam_scale: (0.55 + crests * 0.65 + chaos * 0.35).clamp(0.3, 1.6),
            caustic_strength: (0.65 + self.dial(Dial::WaterClarity) * 0.90).clamp(0.2, 1.8),
            ..wiel_engine::ocean::OceanConfig::calm_beach()
        };
        #[cfg(feature = "local-water-optics")]
        {
            cfg.palette = water::Palette::ALL[self.get(Set::WaterColor)]
                .optics()
                .with_rgb_tint([
                    self.dial(Dial::WaterRed),
                    self.dial(Dial::WaterGreen),
                    self.dial(Dial::WaterBlue),
                ])
                .with_controls(
                    self.dial(Dial::WaterClarity),
                    self.dial(Dial::WaterReflection),
                    self.dial(Dial::WaterRefraction),
                );
        }
        cfg
    }

    pub fn get(&self, set: Set) -> usize {
        self.values[set as usize] as usize
    }

    pub fn label(&self, set: Set) -> &'static str {
        SETTINGS[set as usize].values[self.get(set)]
    }

    pub fn put(&mut self, set: Set, value: usize) {
        self.values[set as usize] = value.min(SETTINGS[set as usize].values.len() - 1) as u8;
    }

    pub fn turn(&mut self, set: Set, back: bool) {
        let n = SETTINGS[set as usize].values.len();
        self.put(set, (self.get(set) + if back { n - 1 } else { 1 }) % n);
    }

    /// Changes a setting by the names of the files. `false` if there is no such thing.
    pub fn put_named(&mut self, name: &str, value: &str) -> bool {
        let old = self.dials;
        if dials::from_old(name, value, |d| old[d as usize], |d, v| self.set_dial(d, v)) {
            return true;
        }
        if let Some((d, v)) = dials::named(name).zip(value.parse::<f32>().ok().filter(|v| v.is_finite())) {
            self.set_dial(d, v);
            return true;
        }
        let name = renamed_setting(name);
    let Some(k) = SETTINGS.iter().position(|s| find(&[s.label], name).is_some()) else { return false };
        let Some(v) = find(SETTINGS[k].values, value) else { return false };
        self.values[k] = v as u8;
        true
    }

    /// Value of a setting or a dial, as `put_named` takes it.
    pub fn setting(&self, name: &str) -> Option<String> {
        if let Some(d) = dials::named(name) {
            return Some(self.dial(d).to_string());
        }
        let k = SETTINGS.iter().position(|s| find(&[s.label], name).is_some())?;
        Some(Code(SETTINGS[k].values[self.values[k] as usize]).to_string())
    }

    pub fn season(&self) -> Season {
        Season::ALL[self.get(Set::Season)]
    }

    pub fn sky(&self) -> Sky {
        Sky::ALL[self.get(Set::Sky)]
    }

    pub fn cloud_type(&self) -> CloudType {
        CloudType::ALL[self.get(Set::CloudType)]
    }

    pub fn space_storm(&self) -> SpaceStorm {
        SpaceStorm::ALL[self.get(Set::SpaceStorm)]
    }

    /// Volumetric cloud, 3D moving mist, and space-storm parameters for the engine renderer.
    #[cfg(feature = "local-water-optics")]
    pub fn atmosphere_fx(&self, cloud_flash: [f32; 4]) -> wiel_engine::AtmosphereFx {
        let ctype = self.cloud_type();
        let altitude = match ctype {
            CloudType::Cumulus => 620.0,
            CloudType::Stratus => 520.0,
            CloudType::Anvil => 460.0,
            CloudType::Cirrus => 1450.0,
            CloudType::ValleyMist => 85.0,
        };
        let wind = self.wind();
        let space_storm = if self.sky() == Sky::Space {
            match self.space_storm() {
                SpaceStorm::Off => {
                    let drive = self.dial(Dial::Lightning).max(self.dial(Dial::Wind) * 0.5);
                    if drive > 0.15 { 1.0 + drive * 1.5 } else { 0.0 }
                }
                s => s as u8 as f32,
            }
        } else {
            0.0
        };
        wiel_engine::AtmosphereFx {
            cloud_coverage: self.dial(Dial::Clouds),
            cloud_thickness: self.dial(Dial::CloudSize),
            cloud_altitude: altitude,
            cloud_type: ctype as u32,
            cloud_flash,
            space_storm,
            mist_speed: self.dial(Dial::MistSpeed),
            mist_height: self.dial(Dial::MistHeight),
            wind: [wind.x * 0.12, wind.z * 0.12],
        }
    }

    pub fn waves(&self) -> Waves {
        Waves::ALL[self.get(Set::Waves)]
    }

    pub fn time(&self) -> TimeOfDay {
        dials::phase(self.dial(Dial::Hour))
    }

    /// Velocity of the wind over the ground, in m/s.
    pub fn wind(&self) -> Vec3 {
        let speed = 0.4 + 14.6 * self.dial(Dial::Wind).powf(1.2);
        let d = dials::heading(self.dial(Dial::WindFrom));
        Vec3::new(-d.x, 0.0, -d.y) * speed
    }

    /// Mean seconds between two bolts, if there are any.
    pub fn bolts(&self) -> Option<f32> {
        let k = self.dial(Dial::Lightning);
        (k > 0.0).then(|| 20.0 - 17.5 * k)
    }

    /// How much of the ground is under snow.
    pub fn snow_cover(&self) -> f32 {
        self.dial(Dial::SnowCover).max((self.season() == Season::Winter) as u8 as f32)
    }

    /// Map whose hostiles come in the waves.
    pub fn horde(&self) -> MapId {
        match self.waves() {
            Waves::Off | Waves::Infected | Waves::Mix => MapId::EarthOutpost,
            Waves::Aliens => MapId::AlienHive,
            Waves::Machines => MapId::Blackstorm,
            Waves::Dinosaurs => MapId::Jungle,
            Waves::Frozen => MapId::Antarctica,
            Waves::Insects => MapId::Terraformation,
            Waves::Soldiers => MapId::Fortress,
            Waves::Germans => MapId::Normandy,
        }
    }

    /// Light, fog and sky at `hour`, with the water at second `clock`. `flash` is that of the lightning.
    pub fn look(&self, hour: f32, flash: f32, dry: bool, clock: f32) -> SceneLook {
        let (sky, clouds) = (self.sky(), self.dial(Dial::Clouds));
        let [rain, snow, sand, ash] = [Dial::Rain, Dial::Snow, Dial::Sand, Dial::Ash].map(|d| self.dial(d));
        let time = dials::phase(hour);
        let mut l = daylight(hour);
        // How much of the sky is hidden, and how dark what hides it is.
        let mut cover: f32 = match sky {
            Sky::Overcast => 0.62,
            Sky::Storm => 0.93,
            _ => 0.0,
        };
        let some = |k: f32, base: f32, more: f32| if k > 0.0 { base * (k * 4.0).min(1.0) + more * k } else { 0.0 };
        cover = cover.max(some(sand, 0.55, 0.45)).max(some(ash, 0.35, 0.35)).max(some(rain.max(snow), 0.25, 0.40)).max((clouds - 0.5).max(0.0) * 0.9);
        let night = time == TimeOfDay::Night;
        if sky == Sky::Alien {
            l.sky_color = [0.30, 0.42, 0.40];
            l.fog_color = if night { [0.03, 0.07, 0.07] } else { [0.24, 0.34, 0.32] };
        }
        let gray = |c: [f32; 3], k: f32| {
            let m = c[0] * 0.3 + c[1] * 0.5 + c[2] * 0.2;
            c.map(|v| v + (m - v) * k)
        };
        // Clouds take the color and most of the sun away.
        l.sun_color = gray(l.sun_color, cover).map(|v| v * (1.0 - 0.72 * cover));
        l.sky_color = gray(l.sky_color, cover * 0.7).map(|v| v * (1.0 - if sky == Sky::Storm { 0.5 } else { 0.12 } * cover));
        l.fog_color = gray(l.fog_color, cover * 0.8).map(|v| v * if sky == Sky::Storm { 0.42 } else { 1.0 - 0.15 * cover });
        (l.fog_start, l.fog_end) = reach_of_fog(self.dial(Dial::Fog));
        let near = |l: &mut Lighting, start: f32, end: f32| {
            (l.fog_start, l.fog_end) = (l.fog_start.min(start), l.fog_end.min(end));
        };
        let dim = if night { 0.10 } else if time == TimeOfDay::Sunset { 0.62 } else { 1.0 };
        let veil = |l: &mut Lighting, c: [f32; 3], k: f32| {
            for i in 0..3 {
                l.fog_color[i] += (c[i] * dim - l.fog_color[i]) * k.min(1.0);
            }
        };
        if rain > 0.0 {
            near(&mut l, 60.0 - 40.0 * rain, 420.0 - 260.0 * rain);
        }
        if ash > 0.0 {
            near(&mut l, 30.0, 300.0 - 160.0 * ash);
            veil(&mut l, [0.20, 0.18, 0.17], (ash * 2.0).min(0.7));
        }
        if snow > 0.0 {
            let wind = self.dial(Dial::Wind);
            if snow >= 0.8 && wind >= 0.7 {
                // Blizzard whiteout: drops visibility to 4..25 m with gusting opacity waves.
                let gust = 0.5 + 0.5 * (clock * 0.85).sin();
                let whiteout_end = (25.0 - 19.0 * ((snow - 0.8) / 0.2).clamp(0.0, 1.0) * ((wind - 0.7) / 0.3).clamp(0.0, 1.0) - 3.5 * gust).max(4.0);
                near(&mut l, (whiteout_end * 0.18).max(0.5), whiteout_end);
                veil(&mut l, [0.74, 0.80, 0.88], 0.82 + 0.14 * gust);
            } else {
                near(&mut l, 45.0 - 30.0 * snow, 420.0 - 230.0 * snow);
                veil(&mut l, [0.56, 0.61, 0.69], some(snow, 0.35, 0.5));
            }
        }
        let fog_range = self.dial(Dial::FogRange);
        if fog_range < 499.5 {
            let end = fog_range.max(1.0);
            let start = (end * 0.12).min(end - 0.05).max(0.0);
            near(&mut l, start, end);
        }
        if sand > 0.0 {
            near(&mut l, 14.0 - 10.0 * sand, 240.0 - 150.0 * sand);
            veil(&mut l, [0.56, 0.38, 0.20], some(sand, 0.55, 0.45));
            l.sun_color = [l.sun_color[0] * 1.1, l.sun_color[1] * 0.8, l.sun_color[2] * 0.5];
            l.sky_color = [l.sky_color[0] * 1.1, l.sky_color[1] * 0.85, l.sky_color[2] * 0.6];
        }
        let tint = TINTS[self.get(Set::FogColor)].1;
        if self.get(Set::FogColor) > 0 {
            let m = l.fog_color.iter().sum::<f32>() / 3.0;
            l.fog_color = tint.map(|t| (m * t * t).min(1.0));
        }
        // The sun goes around with the hours, and the moon after it.
        let up = match self.get(Set::SunHeight) {
            0 => l.sun_dir.y,
            k => [0.24, 0.55, 0.80, 0.97][k - 1],
        };
        let since = if night { (hour - 1.0 + 12.0).rem_euclid(24.0) - 12.0 } else { hour - 13.0 };
        let from = dials::heading(self.dial(Dial::SunHeading) + since * 12.0) * (1.0 - up * up).sqrt();
        l.sun_dir = Vec3::new(from.x, up, from.y);
        let shines = self.get(if night { Set::Moon } else { Set::Sun }) == 1;
        let dark = if night { (self.dial(Dial::NightLight) * 2.0).max(0.03) } else { 1.0 };
        let (color, power) = (TINTS[self.get(Set::LightColor)].1, self.dial(Dial::LightPower));
        for (i, own) in [Dial::Red, Dial::Green, Dial::Blue].into_iter().enumerate() {
            let own = self.dial(own);
            l.sun_color[i] *= if shines { color[i] * power * own * dark } else { 0.0 };
            l.sky_color[i] *= (0.5 + 0.5 * color[i]) * (0.6 + 0.4 * power) * (0.4 + 0.6 * own) * dark;
            l.fog_color[i] *= dark.min(1.0);
            l.ground_color[i] *= dark.min(1.0);
        }
        l.ambient *= self.dial(Dial::Shade) * dark.clamp(0.1, 1.4);
        if sky == Sky::Space {
            l.fog_color = [0.0; 3];
            (l.fog_start, l.fog_end) = (4000.0, 5000.0);
        }
        if night || cover > 0.85 {
            l.flashlight = 1.0;
        }
        let lit = l;
        let sea = if dry { None } else { self.sea(clock) };
        SceneLook {
            lighting: lit.blend(lit, 0.0, flash.clamp(0.0, 1.5)),
            sky: SkyLook { time_of_day: time, alien: sky == Sky::Alien, scorched: cover, space: (sky == Sky::Space).then_some(0.30) },
            clear_water: !dry,
            waves: 0.0,
            sea,
            view: View::Eye,
            scene: MapId::Custom as u32,
        }
    }
}

/// Meters where the fog begins and where it hides everything.
fn reach_of_fog(k: f32) -> (f32, f32) {
    const STEPS: [(f32, f32, f32); 4] = [(0.0, 260.0, 1500.0), (0.35, 90.0, 620.0), (0.65, 30.0, 260.0), (1.0, 6.0, 85.0)];
    let i = STEPS.iter().skip(1).take(2).filter(|s| k > s.0).count();
    let (a, b) = (STEPS[i], STEPS[i + 1]);
    let t = ((k - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
}

/// Clear light at an hour: night, sunrise, day and sunset, with what is in between.
fn daylight(hour: f32) -> Lighting {
    let day = Lighting {
        sun_dir: Vec3::Y,
        sun_color: [1.18, 1.06, 0.88],
        ambient: 0.50,
        sky_color: [0.50, 0.62, 0.80],
        ground_color: [0.22, 0.20, 0.15],
        fog_color: [0.60, 0.69, 0.79],
        fog_start: 0.0,
        fog_end: 1.0,
        flashlight: 0.0,
    };
    let low = Lighting { sun_color: [1.38, 0.72, 0.38], ambient: 0.36, sky_color: [0.52, 0.38, 0.48], ground_color: [0.18, 0.12, 0.10], fog_color: [0.60, 0.38, 0.30], flashlight: 0.45, ..day };
    let night = Lighting { sun_color: [0.23, 0.33, 0.55], ambient: 0.22, sky_color: [0.10, 0.15, 0.26], ground_color: [0.03, 0.04, 0.06], fog_color: [0.040, 0.058, 0.10], flashlight: 1.0, ..day };
    let h = hour.rem_euclid(24.0);
    let keys = [(0.0, night), (4.5, night), (6.0, low), (8.0, day), (16.0, day), (18.25, low), (20.0, night), (24.0, night)];
    let i = keys.iter().skip(1).take(keys.len() - 2).filter(|k| h > k.0).count();
    let ((a, from), (b, to)) = (keys[i], keys[i + 1]);
    let mut l = from.blend(to, ((h - a) / (b - a)).clamp(0.0, 1.0), 0.0);
    // Never at the level of the ground: shadows would have no end.
    let arc = if dials::phase(h) == TimeOfDay::Night { ((h + 4.0).rem_euclid(24.0) / 8.75).clamp(0.0, 1.0) } else { ((h - 4.75) / 15.25).clamp(0.0, 1.0) };
    l.sun_dir.y = 0.24 + 0.50 * (arc * std::f32::consts::PI).sin().powf(0.8);
    l
}

/// How a map was created.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Recipe {
    pub size: Size,
    pub shape: Shape,
    pub ground: Ground,
    pub seed: u32,
}

impl Default for Recipe {
    fn default() -> Self {
        Self { size: Size::Medium, shape: Shape::Hills, ground: Ground::Grass, seed: 1 }
    }
}

/// A map made in the editor.
#[derive(Clone)]
pub struct Made {
    pub slot: usize,
    pub recipe: Recipe,
    pub plan: Plan,
    pub land: Land,
    #[cfg(feature = "local-water-optics")]
    pub(super) shores: water::Shores,
}

impl Made {
    pub fn new(slot: usize, recipe: Recipe) -> Self {
        let mut plan = Plan::default();
        match recipe.ground {
            Ground::Snow | Ground::Ice => plan.put(Set::Season, Season::Winter as usize),
            Ground::Alien
            | Ground::EmeraldMembrane
            | Ground::GigerBone
            | Ground::CarapaceWave
            | Ground::BiomechTendon
            | Ground::BiolumBasalt
            | Ground::CorrodedCrust
            | Ground::BronzeRibs
            | Ground::ReptileFlesh
            | Ground::CrimsonViscera
            | Ground::PaleTissue => plan.put(Set::Sky, Sky::Alien as usize),
            _ => {}
        }
        Self {
            slot, recipe, plan, land: Land::new(recipe.size, recipe.shape, recipe.ground, recipe.seed),
            #[cfg(feature = "local-water-optics")]
            shores: Default::default(),
        }
    }

    /// Where the player starts.
    pub fn start(&self) -> (Vec2, f32) {
        self.plan.marks.iter().find(|m| m.kind.what == What::Start).map_or((Vec2::ZERO, 0.0), |m| (m.pos, m.yaw))
    }

    pub fn write(&self, out: &mut String) {
        let r = &self.recipe;
        let _ = writeln!(out, "made {} {} {} {}", Code(r.size.label()), Code(r.shape.label()), Code(r.ground.label()), r.seed);
        if !self.plan.name.is_empty() {
            let _ = writeln!(out, "name {}", self.plan.name);
        }
        for (s, &v) in SETTINGS.iter().zip(&self.plan.values) {
            let _ = writeln!(out, "set {} {}", Code(s.label), Code(s.values[v as usize]));
        }
        for (g, v) in dials::GAUGES.iter().zip(&self.plan.dials) {
            let _ = writeln!(out, "dial {} {v}", g.name);
        }
        for (f, p) in FOES.iter().zip(&self.plan.mix) {
            let _ = writeln!(out, "foe {} {} {}{}", f.name, p.weight, p.from, if p.boss { " boss" } else { "" });
        }
        if !self.plan.brief.is_empty() {
            let _ = writeln!(out, "brief {}", self.plan.brief);
        }
        for m in &self.plan.marks {
            let _ = write!(out, "mark {} {} {} {}", m.kind.name, m.pos.x, m.pos.y, m.yaw);
            match m.owner {
                UnitOwner::Player => out.push_str(" owner=player"),
                UnitOwner::Enemy => out.push_str(" owner=enemy"),
                UnitOwner::Default => {}
            }
            let (g, usual) = (m.gear, Gear::default());
            for (key, v, was) in [("hp", g.health, usual.health), ("gun", g.gun as u16, 0), ("mags", g.mags as u16, 0), ("grenades", g.grenades as u16, 0), ("medkits", g.medkits as u16, 0)] {
                if v != was {
                    let _ = write!(out, " {key}={v}");
                }
            }
            out.push('\n');
        }
        let nodes = self.land.size.nodes();
        for (z, (heights, paint)) in self.land.heights.chunks(nodes).zip(self.land.paint.chunks(nodes)).enumerate() {
            let _ = write!(out, "heights {z}");
            for (h, n) in runs(heights.iter().map(|&h| pack(h))) {
                let _ = if n > 1 { write!(out, " {h:x}*{n}") } else { write!(out, " {h:x}") };
            }
            let _ = write!(out, "\npaint {z} ");
            for (g, n) in runs(paint.iter().map(|&g| g as u8)) {
                let _ = write!(out, "{}{n}", (b'a' + g) as char);
            }
            out.push('\n');
        }
    }

    /// Reads a map and how many of its lines made no sense. `None` if it is not one of these maps.
    pub fn read(slot: usize, text: &str) -> Option<(Self, usize)> {
        let recipe = recipe_of(text)?;
        let mut made = Self { slot, recipe, plan: Plan { name: name_of(text), ..Plan::default() }, land: Land::blank(recipe.size, recipe.ground),
            #[cfg(feature = "local-water-optics")]
            shores: Default::default(),
        };
        let nodes = recipe.size.nodes();
        let (mut bad, mut rows) = (0, 0);
        for line in text.lines().map(str::trim) {
            let words: Vec<&str> = line.split_whitespace().collect();
            let row = || words.get(1).and_then(|w| w.parse::<usize>().ok()).filter(|&z| z < nodes);
            let fine = match words.first().copied() {
                Some("set") => words.len() == 3 && made.plan.put_named(words[1], words[2]),
                Some("dial") => words.len() == 3 && dials::named(words[1]).zip(words[2].parse::<f32>().ok().filter(|v| v.is_finite())).map(|(d, v)| made.plan.set_dial(d, v)).is_some(),
                Some("foe") => part_of(&words).map(|(k, p)| made.plan.mix[k] = p).is_some(),
                Some("brief") => {
                    made.plan.brief = plain(&line[5..], BRIEF);
                    true
                }
                Some("mark") => mark_of(&words).map(|m| made.plan.marks.push(m)).is_some(),
                Some("heights") => row().is_some_and(|z| {
                    rows += 1;
                    unroll(&mut made.land.heights[z * nodes..(z + 1) * nodes], words[2..].iter().map(|w| {
                        let (h, n) = w.split_once('*').unwrap_or((w, "1"));
                        Some((unpack(u16::from_str_radix(h, 16).ok()?), n.parse().ok()?))
                    }))
                }),
                Some("paint") => row().is_some_and(|z| {
                    unroll(&mut made.land.paint[z * nodes..(z + 1) * nodes], paints(words.get(2).unwrap_or(&"")))
                }),
                _ => true,
            };
            bad += !fine as usize;
        }
        if rows == 0 {
            made.land = Land::new(recipe.size, recipe.shape, recipe.ground, recipe.seed);
        }
        Some((made, bad))
    }
}

/// What a file says about how its map was created: enough for the list of maps.
pub fn recipe_of(text: &str) -> Option<Recipe> {
    let line = text.lines().take(40).find_map(|l| l.trim().strip_prefix("made "))?;
    let mut w = line.split_whitespace();
    Some(Recipe { size: Size::named(w.next()?)?, shape: Shape::named(w.next()?)?, ground: Ground::named(w.next()?)?, seed: w.next()?.parse().ok()? })
}

/// Name in a file, or nothing.
pub fn name_of(text: &str) -> String {
    text.lines().take(40).find_map(|l| l.trim().strip_prefix("name ")).map_or(String::new(), |n| plain(n, NAME))
}

/// Only what the letters of the screen can show, up to `most` of them.
pub fn plain(text: &str, most: usize) -> String {
    let shown = |c: &char| c.is_ascii_alphanumeric() || " -.:!()/%+&".contains(*c);
    text.trim().chars().filter(shown).map(|c| c.to_ascii_uppercase()).take(most).collect()
}

fn part_of(words: &[&str]) -> Option<(usize, rules::Part)> {
    let (k, boss) = (rules::foe_named(words.get(1)?)?, words.get(4) == Some(&"boss"));
    let number = |i: usize, most: u8| words.get(i)?.parse::<u8>().ok().filter(|v| *v <= most);
    Some((k, rules::Part { weight: number(2, rules::MOST_WEIGHT)?, from: number(3, rules::LAST_FROM)?.max(1), boss }))
}

/// Whether a line of a file is read by `Made::read` and not by `editor/file.rs`.
pub fn owns(word: &str) -> bool {
    matches!(word, "made" | "name" | "set" | "dial" | "foe" | "brief" | "mark" | "heights" | "paint")
}

fn mark_of(words: &[&str]) -> Option<Mark> {
    let &[_, name, x, z, yaw, ref rest @ ..] = words else { return None };
    let number = |w: &str| w.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() < 5000.0);
    let mut mark = Mark::new(kind_named(name)?, Vec2::new(number(x)?, number(z)?), number(yaw)?);
    for word in rest {
        let (key, v) = word.split_once('=')?;
        if key == "owner" {
            mark.owner = match v {
                "player" if mark.kind.can_assign_player() => UnitOwner::Player,
                "enemy" if mark.kind.can_assign_player() => UnitOwner::Enemy,
                _ => return None,
            };
            continue;
        }
        let v: u16 = v.parse().ok()?;
        let few = v.min(Gear::MOST as u16) as u8;
        let g = &mut mark.gear;
        match key {
            "hp" => g.health = v.clamp(*Gear::HEALTH.start(), *Gear::HEALTH.end()),
            "gun" => g.gun = if v as usize <= WeaponKind::ALL.len() { v as u8 } else { 0 },
            "mags" => g.mags = few,
            "grenades" => g.grenades = few,
            "medkits" => g.medkits = few,
            _ => return None,
        }
    }
    Some(mark)
}

fn pack(h: f32) -> u16 {
    ((h - DEEPEST) / (HIGHEST - DEEPEST) * 65535.0).round().clamp(0.0, 65535.0) as u16
}

fn unpack(v: u16) -> f32 {
    DEEPEST + v as f32 / 65535.0 * (HIGHEST - DEEPEST)
}

/// Equal values in a row, with how many there are.
fn runs<T: PartialEq + Copy>(values: impl Iterator<Item = T>) -> impl Iterator<Item = (T, usize)> {
    let mut values = values.peekable();
    std::iter::from_fn(move || {
        let v = values.next()?;
        let mut n = 1;
        while values.next_if_eq(&v).is_some() {
            n += 1;
        }
        Some((v, n))
    })
}

/// `a40b3` -> 40 of the first texture and 3 of the second.
fn paints(word: &str) -> impl Iterator<Item = Option<(Ground, usize)>> + '_ {
    let mut rest = if word.is_ascii() { word } else { "!" };
    std::iter::from_fn(move || {
        let letter = *rest.as_bytes().first()?;
        let end = rest[1.min(rest.len())..].find(|c: char| !c.is_ascii_digit()).map_or(rest.len(), |e| e + 1);
        let n = rest.get(1..end).and_then(|n| n.parse().ok());
        rest = rest.get(end..).unwrap_or("");
        Some(Ground::ALL.get(letter.wrapping_sub(b'a') as usize).copied().zip(n))
    })
}

/// Fills a row with its runs. `false` if they are not exactly a row.
fn unroll<T: Copy>(row: &mut [T], runs: impl Iterator<Item = Option<(T, usize)>>) -> bool {
    let mut at = 0usize;
    for run in runs {
        let Some((v, n)) = run else { return false };
        let Some(part) = row.get_mut(at..at.saturating_add(n)) else { return false };
        part.fill(v);
        at += n;
    }
    at == row.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_unit_roster_round_trips() {
        let text = format!("made small flat sand 1\n{}", "mark rex 1 2 3\n".repeat(2500));
        let (made, bad) = Made::read(0, &text).unwrap();
        assert_eq!((made.plan.marks.len(), bad), (2500, 0));
        let mut saved = String::new();
        made.write(&mut saved);
        assert_eq!(Made::read(0, &saved).unwrap().0.plan.marks.len(), 2500);
    }

    #[test]
    fn a_made_map_reads_back_the_same() {
        let recipe = Recipe { size: Size::Small, shape: Shape::Valley, ground: Ground::DryGrass, seed: 9 };
        let mut made = Made::new(3, recipe);
        made.plan.set_dial(Dial::Sand, 0.6);
        made.plan.name = "FIRST LANDING".into();
        made.plan.brief = "HOLD THE BRIDGE.".into();
        made.plan.mix[3] = rules::Part { weight: 7, from: 4, boss: true };
        made.plan.put(Set::FogColor, 4);
        for k in &KINDS {
            made.plan.marks.push(Mark { gear: Gear { health: 150, gun: 5, grenades: 2, ..Gear::default() }, ..Mark::new(k, Vec2::new(3.25, -7.5), 0.5) });
        }
        let area = made.land.around(Vec2::new(9.0, 9.0), 6.0).unwrap();
        made.land.alter(area, |_, h, _| (h - 4.0, Ground::Lava));
        let mut text = String::new();
        made.write(&mut text);
        let (back, bad) = Made::read(3, &text).unwrap();
        assert_eq!((bad, back.recipe), (0, recipe));
        assert!(back.plan == made.plan && back.land.paint == made.land.paint);
        assert!(back.land.heights.iter().zip(&made.land.heights).all(|(a, b)| (a - b).abs() < 2e-3));
        // What was read is written the same: saving again and again does not wear the ground down.
        let mut again = String::new();
        back.write(&mut again);
        assert!(again == text);
    }

    /// Maps saved before the dials keep their look.
    #[test]
    fn older_files_turn_their_lists_into_dials() {
        let (made, bad) = Made::read(0, "made small flat sand 1\nset weather snow\nset force heavy\nset time night\nset wind_from north\nset light_power 75%\nset waves high\nmark rex 1 2 3").unwrap();
        let d = |d| made.plan.dial(d);
        assert_eq!((bad, d(Dial::Snow), d(Dial::Rain), d(Dial::Hour), d(Dial::WindFrom), d(Dial::LightPower)), (0, 1.0, 0.0, 0.0, 0.0, 0.75));
        assert!(made.plan.time() == TimeOfDay::Night && d(Dial::WaveHeight) == 0.45 && made.plan.marks[0].gear == Gear::default());
    }

    #[test]
    fn broken_files_do_not_stop_the_game() {
        assert!(Made::read(0, "").is_none() && Made::read(0, "made enormous hills grass 1").is_none());
        let text = "made small flat sand 1\nset weather soup\nset sky storm\nmark ghost 1 2 3\nmark rex nan 2 3\nheights 900 0\nheights 1 0*3\nheights 2 zz\npaint 3 a9999999999999999999999\npaint 4 é4\npaint 5 a\npaint 6";
        let (made, bad) = Made::read(0, text).unwrap();
        assert_eq!(bad, 10);
        assert_eq!(made.plan.sky(), Sky::Storm);
        assert!(made.land.heights.iter().all(|h| h.is_finite()));
    }

    #[test]
    fn settings_have_names_of_their_own_and_the_light_stays_sane() {
        for (k, s) in SETTINGS.iter().enumerate() {
            assert!((s.start as usize) < s.values.len() && s.label.len() <= 12);
            assert_eq!(SETTINGS.iter().position(|o| o.label == s.label), Some(k));
        }
        for (k, a) in KINDS.iter().enumerate() {
            assert!(a.label.len() <= 12 && std::ptr::eq(kind_named(a.name).unwrap(), &KINDS[k]) || kind_named(a.name).unwrap().label == a.label);
        }
        let sane = |plan: &Plan, hour: f32, what: &str| {
            let l = plan.look(hour, 0.0, false, 1.0).lighting;
            assert!(l.fog_start < l.fog_end && l.fog_start >= 0.0 && l.sun_dir.is_normalized() && l.sun_dir.y > 0.2, "{what} at {hour}");
            assert!(l.fog_color.iter().chain(&l.sun_color).chain(&l.sky_color).all(|c| (0.0..=6.0).contains(c)), "{what} at {hour}");
        };
        for &d in Dial::ALL {
            for end in [d.gauge().min, d.gauge().max] {
                let mut plan = Plan::default();
                plan.set_dial(d, end);
                (0..96).for_each(|q| sane(&plan, q as f32 * 0.25, d.gauge().name));
            }
        }
        let mut plan = Plan::default();
        for (k, s) in SETTINGS.iter().enumerate() {
            for v in 0..s.values.len() {
                plan.values[k] = v as u8;
                (0..96).for_each(|q| sane(&plan, q as f32 * 0.25, s.values[v]));
            }
        }
    }

    #[test]
    fn old_water_color_key_still_loads() {
        // `NEW WATER COLOR` was shortened to `WATER COLOR` (12-char UI limit);
        // files saved under the old key must keep their water color.
        let mut plan = Plan::default();
        assert!(plan.put_named("new_water_color", "glacial"));
        assert_eq!(plan.get(Set::WaterColor), water::Palette::Glacial as usize);
        assert!(plan.put_named("WATER COLOR", "turbid"));
        assert_eq!(plan.get(Set::WaterColor), water::Palette::Turbid as usize);
        assert!(plan.put_named("water_color", "amazon"));
        assert_eq!(plan.get(Set::WaterColor), water::Palette::Amazon as usize);
        assert!(plan.put_named("water_color", "dark_river"));
        assert_eq!(plan.get(Set::WaterColor), water::Palette::DarkRiver as usize);
        assert!(plan.put_named("water_color", "light_clay"));
        assert_eq!(plan.get(Set::WaterColor), water::Palette::LightClay as usize);
        assert!(plan.put_named("water_color", "abyssal"));
        assert_eq!(plan.get(Set::WaterColor), water::Palette::Abyssal as usize);
        assert!(!plan.put_named("water_colour", "tropical"));
    }

    #[test]
    fn water_rgb_dials_and_body_backwards_compatibility() {
        let mut made = Made::new(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 });
        assert_eq!(made.plan.dial(Dial::WaterRed), 0.5);
        assert_eq!(made.plan.dial(Dial::WaterGreen), 0.5);
        assert_eq!(made.plan.dial(Dial::WaterBlue), 0.5);
        made.plan.set_dial(Dial::WaterRed, 0.9);
        made.plan.set_dial(Dial::WaterGreen, 0.2);
        made.plan.set_dial(Dial::WaterBlue, 0.1);
        let mut text = String::new();
        made.write(&mut text);
        let (reloaded, bad) = Made::read(0, &text).unwrap();
        assert_eq!(bad, 0);
        assert_eq!(reloaded.plan.dial(Dial::WaterRed), 0.9);
        assert_eq!(reloaded.plan.dial(Dial::WaterGreen), 0.2);
        assert_eq!(reloaded.plan.dial(Dial::WaterBlue), 0.1);
        // Legacy water body JSON without `rgb` or optical fields must still parse cleanly.
        let legacy: water::Body = serde_json::from_str(r#"{"center":[1.0,2.0],"radius":8.0,"level":5.0,"palette":"glacial"}"#).unwrap();
        assert_eq!(legacy.rgb, [0.5; 3]);
        assert!(legacy.valid(120.0));
    }
}
