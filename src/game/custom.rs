//! Maps made from scratch in the editor: their settings, the units placed on them and their file.
//!
//! ```text
//! made medium hills grass 7       size, shape, ground and seed it was created with
//! set weather snow
//! mark sentinel X Z YAW
//! heights 12 4a10*40 4a22 ...     row 12: heights in 16 bits, with how many times each one comes
//! paint 12 a40b3 ...              row 12: one letter per texture
//! ```
//! The objects are saved like the changes of any other map, see `editor/file.rs`.

use std::fmt::Write;

use glam::{Vec2, Vec3};

use wiel_engine::lighting::{Lighting, SceneLook, Sky as SkyLook, View};
use wiel_engine::types::TimeOfDay;

use crate::game::allies::Role;
use crate::game::ids::MapId;
use crate::game::models::custom::{Land, DEEPEST, HIGHEST};
use crate::game::vehicles::VehicleKind;
use crate::game::zombie::ZombieKind;

/// Maps that can be saved.
pub const SLOTS: usize = 8;
/// Most units and effects on one map.
pub const MOST_MARKS: usize = 160;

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
});
choices!(Sky { Fair = "FAIR", Overcast = "OVERCAST", Storm = "STORM", Alien = "ALIEN", Space = "SPACE" });
choices!(Clouds { None = "NONE", Few = "FEW", Many = "MANY", Covered = "COVERED" });
choices!(Season { Spring = "SPRING", Summer = "SUMMER", Autumn = "AUTUMN", Winter = "WINTER" });
choices!(Weather { Dry = "DRY", Rain = "RAIN", Snow = "SNOW", Sand = "SANDSTORM", Ash = "ASH", Leaves = "LEAVES" });
choices!(
    /// Who comes in waves.
    Waves { Off = "OFF", Infected = "INFECTED", Aliens = "ALIENS", Machines = "MACHINES", Dinosaurs = "DINOSAURS", Frozen = "FROZEN", Insects = "INSECTS", Soldiers = "SOLDIERS", Germans = "WEHRMACHT" }
);

const TINTS: [(&str, [f32; 3]); 10] = [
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
const SIDES: [&str; 8] = ["NORTH", "NORTHEAST", "EAST", "SOUTHEAST", "SOUTH", "SOUTHWEST", "WEST", "NORTHWEST"];

/// What can be chosen for a map besides its ground.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Set {
    Sky,
    Clouds,
    Fog,
    FogColor,
    Time,
    SunSide,
    SunHeight,
    LightColor,
    LightPower,
    Ambient,
    Weather,
    Force,
    Lightning,
    Wind,
    WindFrom,
    Season,
    WaterWaves,
    Waves,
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
pub const SETTINGS: [Setting; 18] = [
    setting("SKY", Sky::LABELS, 0),
    setting("CLOUDS", Clouds::LABELS, 1),
    setting("FOG", &["CLEAR", "LIGHT", "HAZE", "THICK"], 1),
    setting("FOG COLOR", &TINT_NAMES, 0),
    setting("TIME", &["DAY", "SUNSET", "NIGHT"], 0),
    setting("SUN SIDE", &SIDES, 1),
    setting("SUN HEIGHT", &["AUTO", "LOW", "MEDIUM", "HIGH", "OVERHEAD"], 0),
    setting("LIGHT COLOR", &TINT_NAMES, 0),
    setting("LIGHT POWER", &["25%", "50%", "75%", "100%", "125%", "150%", "200%"], 3),
    setting("SHADOWS", &["DARK", "SOFT", "BRIGHT"], 1),
    setting("WEATHER", Weather::LABELS, 0),
    setting("FORCE", &["LIGHT", "MEDIUM", "HEAVY"], 1),
    setting("LIGHTNING", &["OFF", "RARE", "OFTEN"], 0),
    setting("WIND", &["CALM", "BREEZE", "STRONG", "GALE"], 1),
    setting("WIND FROM", &SIDES, 6),
    setting("SEASON", Season::LABELS, 1),
    setting("WAVES", &["CALM", "LOW", "HIGH"], 1),
    setting("ENEMY WAVES", Waves::LABELS, 0),
];

/// Something placed on the map that is not an object.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum What {
    Start,
    Squad(Role),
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

pub const KINDS: [Kind; 44] = [
    kind("start", "YOU START", What::Start),
    kind("rifleman", "RIFLEMAN", What::Squad(Role::Rifleman)),
    kind("smg", "SMG", What::Squad(Role::Smg)),
    kind("gunner", "GUNNER", What::Squad(Role::Gunner)),
    kind("medic", "MEDIC", What::Squad(Role::Medic)),
    kind("black_hawk", "BLACK HAWK", What::Ride(VehicleKind::BlackHawk)),
    kind("little_bird", "LITTLE BIRD", What::Ride(VehicleKind::LittleBird)),
    kind("boat", "BOAT", What::Ride(VehicleKind::Boat)),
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
];

impl Kind {
    pub fn hostile(&self) -> bool {
        matches!(self.what, What::Foe(_) | What::Xeno(_) | What::Guard | What::Entry)
    }

    /// Something of the game stands there; the others are marked with a flag.
    pub fn shows(&self) -> bool {
        !matches!(self.what, What::Entry | What::Blaze(Blaze::Smoke | Blaze::Steam))
    }

    /// Radius of its circle in the editor.
    pub fn reach(&self) -> f32 {
        match self.what {
            What::Ride(VehicleKind::BlackHawk) => 4.5,
            What::Ride(VehicleKind::Motorcycle) => 1.2,
            What::Ride(_) => 3.0,
            What::Foe(ZombieKind::Walker | ZombieKind::Queen | ZombieKind::Tyrant | ZombieKind::Rex) => 2.6,
            What::Entry | What::Blaze(Blaze::Big) => 2.0,
            _ => 0.9,
        }
    }

    pub fn color(&self) -> [f32; 4] {
        match self.what {
            What::Start => [1.0, 1.0, 1.0, 2.2],
            What::Squad(_) | What::Ride(_) => [0.20, 0.75, 1.0, 1.8],
            What::Lamp(c) => [c[0], c[1], c[2], 1.6],
            What::Blaze(_) => [1.0, 0.55, 0.15, 1.8],
            _ => [1.0, 0.16, 0.10, 1.8],
        }
    }
}

pub fn kind_named(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name)
}

#[derive(Copy, Clone)]
pub struct Mark {
    pub kind: &'static Kind,
    pub pos: Vec2,
    pub yaw: f32,
}

impl PartialEq for Mark {
    fn eq(&self, o: &Self) -> bool {
        self.kind.name == o.kind.name && self.pos == o.pos && self.yaw == o.yaw
    }
}

/// Everything about a map except its ground and its objects.
#[derive(Clone, PartialEq)]
pub struct Plan {
    values: [u8; SETTINGS.len()],
    pub marks: Vec<Mark>,
}

impl Default for Plan {
    fn default() -> Self {
        Self { values: std::array::from_fn(|k| SETTINGS[k].start), marks: Vec::new() }
    }
}

impl Plan {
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
        let Some(k) = SETTINGS.iter().position(|s| find(&[s.label], name).is_some()) else { return false };
        let Some(v) = find(SETTINGS[k].values, value) else { return false };
        self.values[k] = v as u8;
        true
    }

    pub fn season(&self) -> Season {
        Season::ALL[self.get(Set::Season)]
    }

    pub fn weather(&self) -> Weather {
        Weather::ALL[self.get(Set::Weather)]
    }

    pub fn sky(&self) -> Sky {
        Sky::ALL[self.get(Set::Sky)]
    }

    pub fn waves(&self) -> Waves {
        Waves::ALL[self.get(Set::Waves)]
    }

    pub fn time(&self) -> TimeOfDay {
        [TimeOfDay::Day, TimeOfDay::Sunset, TimeOfDay::Night][self.get(Set::Time)]
    }

    /// How hard it rains, snows or blows, from 0 to 1.
    pub fn force(&self) -> f32 {
        if self.weather() == Weather::Dry { 0.0 } else { [0.3, 0.6, 1.0][self.get(Set::Force)] }
    }

    /// Velocity of the wind over the ground, in m/s.
    pub fn wind(&self) -> Vec3 {
        let speed = [0.4, 3.0, 8.0, 15.0][self.get(Set::Wind)];
        let d = side(self.get(Set::WindFrom));
        Vec3::new(-d.x, 0.0, -d.y) * speed
    }

    /// Height of the waves in meters.
    pub fn swell(&self) -> f32 {
        [0.0, 0.10, 0.45][self.get(Set::WaterWaves)]
    }

    /// Mean seconds between two bolts, if there are any.
    pub fn bolts(&self) -> Option<f32> {
        [None, Some(14.0), Some(4.0)][self.get(Set::Lightning)]
    }

    /// Map whose hostiles come in the waves.
    pub fn horde(&self) -> MapId {
        match self.waves() {
            Waves::Off | Waves::Infected => MapId::EarthOutpost,
            Waves::Aliens => MapId::AlienHive,
            Waves::Machines => MapId::Blackstorm,
            Waves::Dinosaurs => MapId::Jungle,
            Waves::Frozen => MapId::Antarctica,
            Waves::Insects => MapId::Terraformation,
            Waves::Soldiers => MapId::Fortress,
            Waves::Germans => MapId::Normandy,
        }
    }

    /// Light, fog and sky. `flash` is that of the lightning.
    pub fn look(&self, time: TimeOfDay, flash: f32, dry: bool) -> SceneLook {
        let (sky, clouds, weather, force) = (self.sky(), Clouds::ALL[self.get(Set::Clouds)], self.weather(), self.force());
        let mut l = daylight(time);
        // How much of the sky is hidden, and how dark what hides it is.
        let mut cover: f32 = match sky {
            Sky::Overcast => 0.62,
            Sky::Storm => 0.93,
            _ => 0.0,
        };
        cover = cover.max(match weather {
            Weather::Sand => 0.55 + 0.45 * force,
            Weather::Ash => 0.35 + 0.35 * force,
            Weather::Rain | Weather::Snow => 0.25 + 0.40 * force,
            _ => 0.0,
        });
        if clouds == Clouds::Covered {
            cover = cover.max(0.45);
        }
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
        (l.fog_start, l.fog_end) = [(260.0, 1500.0), (90.0, 620.0), (30.0, 260.0), (6.0, 85.0)][self.get(Set::Fog)];
        let near = |l: &mut Lighting, start: f32, end: f32| {
            (l.fog_start, l.fog_end) = (l.fog_start.min(start), l.fog_end.min(end));
        };
        let dim = if night { 0.10 } else if time == TimeOfDay::Sunset { 0.62 } else { 1.0 };
        let veil = |l: &mut Lighting, c: [f32; 3], k: f32| {
            for i in 0..3 {
                l.fog_color[i] += (c[i] * dim - l.fog_color[i]) * k;
            }
        };
        match weather {
            Weather::Sand => {
                near(&mut l, 14.0 - 10.0 * force, 240.0 - 150.0 * force);
                veil(&mut l, [0.56, 0.38, 0.20], 0.55 + 0.45 * force);
                l.sun_color = [l.sun_color[0] * 1.1, l.sun_color[1] * 0.8, l.sun_color[2] * 0.5];
                l.sky_color = [l.sky_color[0] * 1.1, l.sky_color[1] * 0.85, l.sky_color[2] * 0.6];
            }
            Weather::Snow => {
                near(&mut l, 45.0 - 30.0 * force, 420.0 - 230.0 * force);
                veil(&mut l, [0.56, 0.61, 0.69], 0.35 + 0.5 * force);
            }
            Weather::Rain => near(&mut l, 60.0 - 40.0 * force, 420.0 - 260.0 * force),
            Weather::Ash => {
                near(&mut l, 30.0, 300.0 - 160.0 * force);
                veil(&mut l, [0.20, 0.18, 0.17], 0.7);
            }
            Weather::Dry | Weather::Leaves => {}
        }
        let tint = TINTS[self.get(Set::FogColor)].1;
        if self.get(Set::FogColor) > 0 {
            let m = l.fog_color.iter().sum::<f32>() / 3.0;
            l.fog_color = tint.map(|t| (m * t * t).min(1.0));
        }
        if self.get(Set::SunHeight) > 0 || self.get(Set::SunSide) != SETTINGS[Set::SunSide as usize].start as usize {
            let from = side(self.get(Set::SunSide));
            let up = match self.get(Set::SunHeight) {
                0 => l.sun_dir.y,
                k => [0.24, 0.55, 0.80, 0.97][k - 1],
            };
            let flat = (1.0 - up * up).sqrt();
            l.sun_dir = Vec3::new(from.x * flat, up, from.y * flat);
        }
        let (color, power) = (TINTS[self.get(Set::LightColor)].1, [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0][self.get(Set::LightPower)]);
        for i in 0..3 {
            l.sun_color[i] *= color[i] * power;
            l.sky_color[i] *= (0.5 + 0.5 * color[i]) * (0.6 + 0.4 * power);
        }
        l.ambient *= [0.62, 1.0, 1.45][self.get(Set::Ambient)];
        if sky == Sky::Space {
            l.fog_color = [0.0; 3];
            (l.fog_start, l.fog_end) = (4000.0, 5000.0);
        }
        if night || cover > 0.85 {
            l.flashlight = 1.0;
        }
        let lit = l;
        SceneLook {
            lighting: lit.blend(lit, 0.0, flash.clamp(0.0, 1.5)),
            sky: SkyLook { time_of_day: time, alien: sky == Sky::Alien, scorched: cover, space: (sky == Sky::Space).then_some(0.30) },
            clear_water: !dry,
            waves: self.swell(),
            sea: None,
            view: View::Eye,
            scene: MapId::Custom as u32,
        }
    }
}

/// Direction of a side of the map: north is -Z, as in the compass.
fn side(k: usize) -> Vec2 {
    let a = k as f32 * std::f32::consts::FRAC_PI_4;
    Vec2::new(a.sin(), -a.cos())
}

fn daylight(time: TimeOfDay) -> Lighting {
    let base = Lighting {
        sun_dir: Vec3::new(0.52, 0.72, -0.46).normalize(),
        sun_color: [1.18, 1.06, 0.88],
        ambient: 0.50,
        sky_color: [0.50, 0.62, 0.80],
        ground_color: [0.22, 0.20, 0.15],
        fog_color: [0.60, 0.69, 0.79],
        fog_start: 0.0,
        fog_end: 0.0,
        flashlight: 0.0,
    };
    match time {
        TimeOfDay::Day => base,
        TimeOfDay::Sunset => Lighting { sun_dir: Vec3::new(0.68, 0.27, -0.68).normalize(), sun_color: [1.38, 0.72, 0.38], ambient: 0.36, sky_color: [0.52, 0.38, 0.48], ground_color: [0.18, 0.12, 0.10], fog_color: [0.60, 0.38, 0.30], flashlight: 0.45, ..base },
        TimeOfDay::Night => Lighting { sun_dir: Vec3::new(0.50, 0.70, -0.51).normalize(), sun_color: [0.23, 0.33, 0.55], ambient: 0.22, sky_color: [0.10, 0.15, 0.26], ground_color: [0.03, 0.04, 0.06], fog_color: [0.040, 0.058, 0.10], flashlight: 1.0, ..base },
    }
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
}

impl Made {
    pub fn new(slot: usize, recipe: Recipe) -> Self {
        let mut plan = Plan::default();
        match recipe.ground {
            Ground::Snow | Ground::Ice => plan.put(Set::Season, Season::Winter as usize),
            Ground::Alien => plan.put(Set::Sky, Sky::Alien as usize),
            _ => {}
        }
        Self { slot, recipe, plan, land: Land::new(recipe.size, recipe.shape, recipe.ground, recipe.seed) }
    }

    /// Where the player starts.
    pub fn start(&self) -> (Vec2, f32) {
        self.plan.marks.iter().find(|m| m.kind.what == What::Start).map_or((Vec2::ZERO, 0.0), |m| (m.pos, m.yaw))
    }

    pub fn write(&self, out: &mut String) {
        let r = &self.recipe;
        let _ = writeln!(out, "made {} {} {} {}", Code(r.size.label()), Code(r.shape.label()), Code(r.ground.label()), r.seed);
        for (s, &v) in SETTINGS.iter().zip(&self.plan.values) {
            let _ = writeln!(out, "set {} {}", Code(s.label), Code(s.values[v as usize]));
        }
        for m in &self.plan.marks {
            let _ = writeln!(out, "mark {} {} {} {}", m.kind.name, m.pos.x, m.pos.y, m.yaw);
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
        let mut made = Self { slot, recipe, plan: Plan::default(), land: Land::blank(recipe.size, recipe.ground) };
        let nodes = recipe.size.nodes();
        let (mut bad, mut rows) = (0, 0);
        for line in text.lines().map(str::trim) {
            let words: Vec<&str> = line.split_whitespace().collect();
            let row = || words.get(1).and_then(|w| w.parse::<usize>().ok()).filter(|&z| z < nodes);
            let fine = match words.first().copied() {
                Some("set") => words.len() == 3 && made.plan.put_named(words[1], words[2]),
                Some("mark") => mark_of(&words).filter(|_| made.plan.marks.len() < MOST_MARKS).map(|m| made.plan.marks.push(m)).is_some(),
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

/// Whether a line of a file is read by `Made::read` and not by `editor/file.rs`.
pub fn owns(word: &str) -> bool {
    matches!(word, "made" | "set" | "mark" | "heights" | "paint")
}

fn mark_of(words: &[&str]) -> Option<Mark> {
    let &[_, name, x, z, yaw] = words else { return None };
    let number = |w: &str| w.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() < 5000.0);
    Some(Mark { kind: kind_named(name)?, pos: Vec2::new(number(x)?, number(z)?), yaw: number(yaw)? })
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
    fn a_made_map_reads_back_the_same() {
        let recipe = Recipe { size: Size::Small, shape: Shape::Valley, ground: Ground::DryGrass, seed: 9 };
        let mut made = Made::new(3, recipe);
        made.plan.put(Set::Weather, Weather::Sand as usize);
        made.plan.put(Set::FogColor, 4);
        for k in &KINDS {
            made.plan.marks.push(Mark { kind: k, pos: Vec2::new(3.25, -7.5), yaw: 0.5 });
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
        let mut plan = Plan::default();
        for (k, s) in SETTINGS.iter().enumerate() {
            for v in 0..s.values.len() {
                plan.values[k] = v as u8;
                for time in [TimeOfDay::Day, TimeOfDay::Sunset, TimeOfDay::Night] {
                    let l = plan.look(time, 0.0, false).lighting;
                    assert!(l.fog_start < l.fog_end && l.fog_start >= 0.0 && l.sun_dir.is_normalized() && l.sun_dir.y > 0.2, "{} {}", s.label, s.values[v]);
                    assert!(l.fog_color.iter().chain(&l.sun_color).chain(&l.sky_color).all(|c| (0.0..=5.0).contains(c)));
                }
            }
        }
    }
}
