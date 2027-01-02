//! Numbers of a map made in the editor: hour, light, weather, sea and rules. Each one has a range and
//! a step, so the editor shows all of them as sliders.

use std::fmt::Write;

use glam::Vec2;

use wiel_engine::sea::{Optics, Sea, Wave, Whirlpool, MAX_WAVES, MAX_WHIRLPOOLS};
use wiel_engine::types::TimeOfDay;

/// How a number is written.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Unit {
    Count,
    /// 0 to 1 as a percentage.
    Share,
    Hour,
    Meters,
    Seconds,
    Degrees,
    Times,
    /// `Count` where 0 turns it off.
    OrOff,
}

pub struct Gauge {
    /// Name in the files: never change it.
    pub name: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub step: f32,
    /// Value of a new map.
    pub start: f32,
    pub unit: Unit,
}

macro_rules! dials {
    ($($item:ident = $name:literal $label:literal $min:literal $max:literal $step:literal $start:literal $unit:ident),+ $(,)?) => {
        #[repr(u8)]
        #[derive(Copy, Clone, Debug, PartialEq, Eq)]
        pub enum Dial { $($item),+ }

        impl Dial {
            pub const ALL: &'static [Dial] = &[$(Dial::$item),+];
        }

        /// In the order of `Dial`.
        pub const GAUGES: &[Gauge] = &[$(Gauge { name: $name, label: $label, min: $min, max: $max, step: $step, start: $start, unit: Unit::$unit }),+];
    };
}

dials! {
    Hour = "hour" "TIME OF DAY" 0.0 24.0 0.25 13.0 Hour,
    DayCycle = "day_cycle" "HOURS PER MINUTE" 0.0 12.0 0.25 0.0 OrOff,
    SunHeading = "sun_heading" "SUN HEADING" 0.0 355.0 5.0 45.0 Degrees,
    Halo = "halo" "SUN AND MOON HALO" 0.0 2.0 0.05 0.0 Share,
    LightPower = "light" "LIGHT POWER" 0.1 2.0 0.05 1.0 Share,
    Shade = "shade" "LIGHT IN THE SHADE" 0.2 2.0 0.05 1.0 Share,
    NightLight = "night_light" "NIGHT LIGHT" 0.0 1.0 0.05 0.5 Share,
    Red = "red" "RED" 0.0 1.5 0.05 1.0 Share,
    Green = "green" "GREEN" 0.0 1.5 0.05 1.0 Share,
    Blue = "blue" "BLUE" 0.0 1.5 0.05 1.0 Share,
    Clouds = "cloud_cover" "CLOUDS" 0.0 1.0 0.05 0.15 Share,
    CloudSize = "cloud_size" "CLOUD THICKNESS" 0.2 2.5 0.05 1.0 Times,
    Rain = "rain" "RAIN" 0.0 1.0 0.05 0.0 Share,
    Snow = "snow" "SNOW" 0.0 1.0 0.05 0.0 Share,
    Sand = "sand" "SANDSTORM" 0.0 1.0 0.05 0.0 Share,
    Ash = "ash" "ASH" 0.0 1.0 0.05 0.0 Share,
    Leaves = "leaves" "LEAVES" 0.0 1.0 0.05 0.0 Share,
    Fog = "haze" "FOG" 0.0 1.0 0.05 0.35 Share,
    FogRange = "fog_range" "FOG RANGE" 1.0 500.0 1.0 500.0 Meters,
    Mist = "mist" "MIST ON THE GROUND" 0.0 1.0 0.05 0.0 Share,
    MistSpeed = "mist_speed" "MIST SPEED" 0.0 2.0 0.05 0.35 Times,
    MistHeight = "mist_height" "MIST HEIGHT" 0.5 25.0 0.5 8.0 Meters,
    Wind = "wind_force" "WIND" 0.0 1.0 0.05 0.2 Share,
    WindFrom = "wind_heading" "WIND FROM" 0.0 355.0 5.0 270.0 Degrees,
    Lightning = "bolts" "LIGHTNING" 0.0 1.0 0.05 0.0 Share,
    StormSize = "storm_size" "STORM SIZE" 0.1 2.0 0.05 1.0 Times,
    CloudLightning = "cloud_bolts" "CLOUD LIGHTNING" 0.0 1.0 0.05 0.0 Share,
    SnowCover = "snow_cover" "SNOW ON THE GROUND" 0.0 1.0 0.05 0.0 Share,
    WaterClarity = "water_clarity" "WATER CLARITY" 0.0 1.0 0.05 0.5 Share,
    WaterReflection = "water_reflection" "WATER REFLECTION" 0.0 2.0 0.05 1.0 Times,
    WaterRefraction = "water_refraction" "WATER REFRACTION" 0.0 2.0 0.05 1.0 Times,
    WaterRed = "water_red" "WATER RED" 0.0 1.0 0.05 0.5 Share,
    WaterGreen = "water_green" "WATER GREEN" 0.0 1.0 0.05 0.5 Share,
    WaterBlue = "water_blue" "WATER BLUE" 0.0 1.0 0.05 0.5 Share,
    WaveHeight = "wave_height" "WAVE HEIGHT" 0.0 2.5 0.05 0.1 Meters,
    WaveLength = "wave_length" "WAVE LENGTH" 6.0 60.0 1.0 27.0 Meters,
    WaveSpeed = "wave_speed" "WAVE SPEED" 0.0 3.0 0.1 1.0 Times,
    Crests = "crests" "SHARP CRESTS" 0.0 1.0 0.05 0.0 Share,
    CrestPower = "crest_power" "CREST PRESSURE" 0.5 3.0 0.1 1.0 Times,
    Swell = "swell_heading" "SWELL HEADING" 0.0 355.0 5.0 90.0 Degrees,
    Spread = "swell_spread" "SWELL SPREAD" 0.0 90.0 5.0 25.0 Degrees,
    Chaos = "chaos" "CHAOS" 0.0 1.0 0.05 0.2 Share,
    SeaSeed = "sea_seed" "VARIANT" 0.0 99.0 1.0 1.0 Count,
    WhirlDepth = "whirl_depth" "WHIRLPOOL DEPTH" 0.2 6.0 0.1 2.0 Meters,
    WhirlSize = "whirl_size" "WHIRLPOOL WIDTH" 3.0 40.0 1.0 10.0 Meters,
    FirstWave = "first_wave" "FIRST WAVE" 1.0 200.0 1.0 12.0 Count,
    ExtraWave = "extra_wave" "EXTRA PER WAVE" 0.0 60.0 1.0 14.0 Count,
    SpawnGap = "spawn_gap" "BETWEEN ENEMIES" 0.05 5.0 0.05 0.4 Seconds,
    Break = "break" "BETWEEN WAVES" 1.0 120.0 1.0 3.0 Seconds,
    MostAlive = "most_alive" "MOST AT ONCE" 5.0 400.0 5.0 300.0 Count,
    BossEvery = "boss_every" "BOSS EVERY N WAVES" 0.0 20.0 1.0 0.0 OrOff,
    NestGap = "nest_gap" "NESTS: SPAWN EVERY" 2.0 60.0 1.0 10.0 Seconds,
    FireDamage = "fire_damage" "FIRE DAMAGE" 0.0 60.0 1.0 12.0 Count,
    GoalKills = "goal_kills" "KILL ENEMIES" 0.0 500.0 5.0 0.0 OrOff,
    GoalWave = "goal_wave" "CLEAR WAVE" 0.0 30.0 1.0 0.0 OrOff,
    GoalBosses = "goal_bosses" "KILL BOSSES" 0.0 10.0 1.0 0.0 OrOff,
    GoalSize = "goal_size" "RADIUS OF A SPOT" 2.0 30.0 1.0 5.0 Meters,
}

pub const COUNT: usize = GAUGES.len();

impl Dial {
    pub fn gauge(self) -> &'static Gauge {
        &GAUGES[self as usize]
    }

    /// The closest value that this dial can have.
    pub fn snap(self, v: f32) -> f32 {
        let g = self.gauge();
        let steps = ((v - g.min) / g.step).round();
        // Rounded, so that the files stay short.
        (((g.min + steps * g.step) * 1000.0).round() / 1000.0).clamp(g.min, g.max)
    }

    pub fn show(self, v: f32, out: &mut impl Write) {
        let _ = match self.gauge().unit {
            Unit::OrOff if v <= 0.0 => write!(out, "OFF"),
            Unit::Count | Unit::OrOff => write!(out, "{}", (v * 100.0).round() / 100.0),
            Unit::Share => write!(out, "{:.0}%", v * 100.0),
            Unit::Hour => {
                let minutes = (v * 60.0).round() as u32 % 1440;
                write!(out, "{:02}:{:02}", minutes / 60, minutes % 60)
            }
            Unit::Meters => write!(out, "{} M", (v * 100.0).round() / 100.0),
            Unit::Seconds => write!(out, "{} S", (v * 100.0).round() / 100.0),
            Unit::Degrees => write!(out, "{v:.0} DEG"),
            Unit::Times => write!(out, "X{}", (v * 100.0).round() / 100.0),
        };
    }
}

pub fn named(name: &str) -> Option<Dial> {
    GAUGES.iter().position(|g| g.name == name).map(|k| Dial::ALL[k])
}

/// Which of the three skies of the engine belongs to an hour.
pub fn phase(hour: f32) -> TimeOfDay {
    let h = hour.rem_euclid(24.0);
    if !(4.75..20.0).contains(&h) {
        TimeOfDay::Night
    } else if (6.75..17.25).contains(&h) {
        TimeOfDay::Day
    } else {
        TimeOfDay::Sunset
    }
}

/// A direction from degrees over the compass: 0 is north, which is -Z, and 90 east.
pub fn heading(degrees: f32) -> Vec2 {
    let a = degrees.to_radians();
    Vec2::new(a.sin(), -a.cos())
}

/// Settings of the sea that are chosen from a list.
#[derive(Copy, Clone)]
pub struct SeaStyle {
    /// Place in `PATTERNS`.
    pub pattern: usize,
    pub optics: Optics,
}

/// Where the waves come from.
pub const PATTERNS: &[&str] = &["SWELL", "WIND SEA", "GOLDEN", "FIBONACCI", "RANDOM"];
pub const LOOKS: &[&str] = &["STANDARD", "GOLDEN", "SAPITO"];

fn roll(seed: u32, k: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA6B) ^ 0x5BD1_E995;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

/// The sea at second `time`, with up to two whirlpools at `whirls`.
pub fn sea(get: impl Fn(Dial) -> f32, style: SeaStyle, whirls: impl Iterator<Item = Vec2>, time: f32) -> Sea {
    let mut sea = Sea { hooke: get(Dial::Crests), optics: style.optics, ..Default::default() };
    let (seed, chaos) = (get(Dial::SeaSeed) as u32, get(Dial::Chaos));
    let (along, spread) = (heading(get(Dial::Swell)).to_angle(), get(Dial::Spread).to_radians());
    let fibonacci = [1.0f32, 2.0, 3.0, 5.0, 8.0, 13.0, 21.0, 34.0];
    let share: f32 = (0..MAX_WAVES).map(|i| 0.68f32.powi(i as i32)).sum();
    for (i, w) in sea.waves.iter_mut().enumerate() {
        let k = i as u32;
        let side = roll(seed, k) - 0.5;
        let base = match style.pattern {
            0 => along + ((i as f32 * 0.618_034).fract() - 0.5) * 2.0 * spread,
            // Short waves spread wider around the wind.
            1 => along + ((i as f32 * 0.618_034 + 0.3).fract() - 0.5) * 2.0 * spread * (0.5 + 0.25 * i as f32),
            2 => i as f32 * 137.507_77f32.to_radians(),
            3 => fibonacci[i] * 137.507_77f32.to_radians(),
            _ => roll(seed, k + 40) * std::f32::consts::TAU,
        };
        let angle = base + side * chaos * 2.0;
        let length = get(Dial::WaveLength) / 1.33f32.powi(i as i32) * (1.0 + (roll(seed, k + 80) - 0.5) * 0.6 * chaos);
        let number = std::f32::consts::TAU / length;
        // Deep water: long waves travel faster.
        let speed = (9.81 * number).sqrt() * get(Dial::WaveSpeed);
        *w = Wave {
            number: Vec2::from_angle(angle) * number,
            phase: time * speed + roll(seed, k + 120) * std::f32::consts::TAU,
            height: get(Dial::WaveHeight) * 0.68f32.powi(i as i32) / share,
            pressure: get(Dial::CrestPower),
        };
    }
    for (w, at) in sea.whirlpools.iter_mut().zip(whirls.take(MAX_WHIRLPOOLS)) {
        *w = Whirlpool { at, radius: get(Dial::WhirlSize) * 0.5, depth: get(Dial::WhirlDepth), turn: time * 1.6, saturation: 0.0 };
    }
    sea
}

/// Settings that older files have as a list of names, with the dials that took their place.
pub fn from_old(name: &str, value: &str, get: impl Fn(Dial) -> f32, mut put: impl FnMut(Dial, f32)) -> bool {
    let pick = |names: &[&str], values: &[f32]| names.iter().position(|n| *n == value).map(|k| values[k]);
    let sides = ["north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];
    let turns = [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0];
    let falls = [Dial::Rain, Dial::Snow, Dial::Sand, Dial::Ash, Dial::Leaves];
    let (dial, value) = match name {
        "clouds" => (Dial::Clouds, pick(&["none", "few", "many", "covered"], &[0.0, 0.15, 0.5, 1.0])),
        "fog" => (Dial::Fog, pick(&["clear", "light", "haze", "thick"], &[0.0, 0.35, 0.65, 1.0])),
        "time" => (Dial::Hour, pick(&["day", "sunset", "night"], &[13.0, 18.25, 0.0])),
        "sun_side" => (Dial::SunHeading, pick(&sides, &turns)),
        "wind_from" => (Dial::WindFrom, pick(&sides, &turns)),
        "light_power" => (Dial::LightPower, value.strip_suffix('%').and_then(|v| v.parse::<f32>().ok()).map(|v| v / 100.0)),
        "shadows" => (Dial::Shade, pick(&["dark", "soft", "bright"], &[0.6, 1.0, 1.45])),
        "lightning" => (Dial::Lightning, pick(&["off", "rare", "often"], &[0.0, 0.3, 0.85])),
        "wind" => (Dial::Wind, pick(&["calm", "breeze", "strong", "gale"], &[0.0, 0.2, 0.55, 1.0])),
        "waves" => (Dial::WaveHeight, pick(&["calm", "low", "high"], &[0.0, 0.1, 0.45])),
        "weather" => {
            let Some(k) = ["dry", "rain", "snow", "sandstorm", "ash", "leaves"].iter().position(|n| *n == value) else { return false };
            for (i, d) in falls.into_iter().enumerate() {
                put(d, if i + 1 == k { 0.6 } else { 0.0 });
            }
            return true;
        }
        "force" => {
            let Some(force) = pick(&["light", "medium", "heavy"], &[0.3, 0.6, 1.0]) else { return false };
            for d in falls {
                if get(d) > 0.0 {
                    put(d, force);
                }
            }
            return true;
        }
        _ => return false,
    };
    value.map(|v| put(dial, v)).is_some()
}

/// Weather with a name: these dials, and the other falling things at zero.
pub const PRESETS: [(&str, &[(Dial, f32)]); 6] = [
    ("CLEAR", &[(Dial::Clouds, 0.15), (Dial::Fog, 0.2), (Dial::Wind, 0.2), (Dial::Lightning, 0.0)]),
    ("STORM", &[(Dial::Rain, 0.85), (Dial::Clouds, 0.85), (Dial::Fog, 0.45), (Dial::Wind, 0.6), (Dial::Lightning, 0.8)]),
    ("BLIZZARD", &[(Dial::Snow, 1.0), (Dial::SnowCover, 0.9), (Dial::Clouds, 0.8), (Dial::Fog, 0.65), (Dial::Wind, 0.8), (Dial::Lightning, 0.0)]),
    ("SANDSTORM", &[(Dial::Sand, 1.0), (Dial::Clouds, 0.3), (Dial::Fog, 0.5), (Dial::Wind, 0.9), (Dial::Lightning, 0.0)]),
    ("FOG", &[(Dial::Clouds, 0.4), (Dial::Fog, 0.95), (Dial::Mist, 0.7), (Dial::Wind, 0.05), (Dial::Lightning, 0.0)]),
    ("ASHFALL", &[(Dial::Ash, 0.8), (Dial::Clouds, 0.7), (Dial::Fog, 0.55), (Dial::Wind, 0.3), (Dial::Lightning, 0.0)]),
];
/// What a preset starts from.
pub const PRESET_ZERO: [Dial; 7] = [Dial::Rain, Dial::Snow, Dial::Sand, Dial::Ash, Dial::Leaves, Dial::Mist, Dial::SnowCover];
/// Everything about the sky, the light, the weather and the sea comes before the rules.
pub fn is_rule(d: Dial) -> bool {
    d as u8 >= Dial::FirstWave as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dials_are_sane() {
        for (k, g) in GAUGES.iter().enumerate() {
            let d = Dial::ALL[k];
            assert!(d as usize == k && named(g.name) == Some(d) && g.label.len() <= 20, "{}", g.name);
            assert!(g.min < g.max && (d.snap(g.start) - g.start).abs() < 1e-4, "{}", g.name);
            assert!(d.snap(1e9) == g.max && d.snap(-1e9) == g.min);
        }
        assert!(PRESETS.iter().flat_map(|p| p.1).all(|&(d, v)| !is_rule(d) && d.snap(v) == v));
    }

    #[test]
    fn the_sea_is_as_high_as_its_dial() {
        for pattern in 0..PATTERNS.len() {
            let style = SeaStyle { pattern, optics: Optics::Standard };
            let get = |d: Dial| if d == Dial::WaveHeight { 1.5 } else { d.gauge().start };
            let s = sea(get, style, std::iter::once(Vec2::ONE), 3.0);
            assert!((s.waves.iter().map(|w| w.height).sum::<f32>() - 1.5).abs() < 1e-3);
            assert!(s.surface(Vec2::new(3.0, 5.0)).is_finite() && s.whirlpools[0].depth > 0.0 && s.whirlpools[1].depth == 0.0);
        }
    }
}
