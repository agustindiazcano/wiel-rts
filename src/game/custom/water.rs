//! Bounded water surfaces in maps made in the editor. Elevations are in world meters.
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{Plan, Set};
use crate::game::models::custom::{height, DEEPEST, HIGHEST};

pub const MAX_BODIES: usize = 128;

#[cfg(feature = "local-water-optics")]
#[derive(Clone)]
pub(in crate::game) struct Shores {
    time: f32,
    entries: [std::cell::Cell<Option<Shore>>; MAX_BODIES],
}

#[cfg(feature = "local-water-optics")]
#[derive(Clone, Copy)]
struct Shore {
    center: [f32; 2],
    radius: f32,
    wetness: wiel_engine::ocean::ShoreWetness,
}

#[cfg(feature = "local-water-optics")]
impl Default for Shores {
    fn default() -> Self {
        Self { time: 0.0, entries: std::array::from_fn(|_| std::cell::Cell::new(None)) }
    }
}

#[cfg(feature = "local-water-optics")]
impl Shores {
    pub(in crate::game) fn advance(&mut self, dt: f32) {
        self.time += dt;
    }

    pub(in crate::game) fn sample(&self, index: usize, body: &Body) -> (f32, f32) {
        let entry = &self.entries[index];
        let mut shore = entry.get().filter(|s| s.center == body.center && s.radius == body.radius)
            .unwrap_or(Shore { center: body.center, radius: body.radius, wetness: Default::default() });
        let sample = shore.wetness.sample(body.level, self.time);
        entry.set(Some(shore));
        sample
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Palette {
    #[default]
    Clear,
    Tropical,
    Atlantic,
    Turbid,
    Glacial,
    Mineral,
    Amazon,
    DarkRiver,
    LightClay,
    Abyssal,
}

impl Palette {
    pub const ALL: [Self; 10] = [
        Self::Clear, Self::Tropical, Self::Atlantic, Self::Turbid, Self::Glacial, Self::Mineral,
        Self::Amazon, Self::DarkRiver, Self::LightClay, Self::Abyssal,
    ];
    pub const LABELS: [&str; 10] = [
        "CLEAR", "TROPICAL", "ATLANTIC", "TURBID", "GLACIAL", "MINERAL",
        "AMAZON", "DARK RIVER", "LIGHT CLAY", "ABYSSAL",
    ];

    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Clear => [0.012, 0.180, 0.220],
            Self::Tropical => [0.008, 0.140, 0.190],
            Self::Atlantic => [0.014, 0.042, 0.052],
            Self::Turbid => [0.025, 0.075, 0.032],
            Self::Glacial => [0.010, 0.065, 0.115],
            Self::Mineral => [0.022, 0.110, 0.085],
            Self::Amazon => [0.068, 0.052, 0.018],
            Self::DarkRiver => [0.016, 0.022, 0.020],
            Self::LightClay => [0.220, 0.175, 0.105],
            Self::Abyssal => [0.002, 0.008, 0.022],
        }
    }

    #[cfg(feature = "local-water-optics")]
    pub fn optics(self) -> wiel_engine::ocean::WaterPalette {
        use wiel_engine::ocean::WaterPalette;
        match self {
            Self::Clear => WaterPalette::CLEAR,
            Self::Tropical => WaterPalette::TROPICAL,
            Self::Atlantic => WaterPalette::ATLANTIC,
            Self::Turbid => WaterPalette::TURBID,
            Self::Glacial => WaterPalette::GLACIAL,
            Self::Mineral => WaterPalette::MINERAL,
            Self::Amazon => WaterPalette::AMAZON,
            Self::DarkRiver => WaterPalette::DARK_RIVER,
            Self::LightClay => WaterPalette::LIGHT_CLAY,
            Self::Abyssal => WaterPalette::ABYSSAL,
        }
    }

    pub fn visibility(self) -> f32 {
        match self {
            Self::Clear => 36.0,
            Self::Tropical => 25.0,
            Self::Atlantic => 15.0,
            Self::Turbid => 5.0,
            Self::Glacial => 21.0,
            Self::Mineral => 9.0,
            Self::Amazon => 4.0,
            Self::DarkRiver => 6.0,
            Self::LightClay => 3.5,
            Self::Abyssal => 12.0,
        }
    }
}

fn default_clarity() -> f32 {
    0.5
}

fn default_one() -> f32 {
    1.0
}

fn default_rgb() -> [f32; 3] {
    [0.5; 3]
}

fn is_default_clarity(v: &f32) -> bool {
    (*v - 0.5).abs() < 1e-4
}

fn is_default_one(v: &f32) -> bool {
    (*v - 1.0).abs() < 1e-4
}

fn is_default_rgb(v: &[f32; 3]) -> bool {
    v.iter().all(|&c| (c - 0.5).abs() < 1e-4)
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub center: [f32; 2],
    pub radius: f32,
    pub level: f32,
    pub palette: Palette,
    #[serde(default = "default_clarity", skip_serializing_if = "is_default_clarity")]
    pub clarity: f32,
    #[serde(default = "default_one", skip_serializing_if = "is_default_one")]
    pub reflection: f32,
    #[serde(default = "default_one", skip_serializing_if = "is_default_one")]
    pub refraction: f32,
    #[serde(default = "default_one", skip_serializing_if = "is_default_one")]
    pub waves: f32,
    #[serde(default = "default_rgb", skip_serializing_if = "is_default_rgb")]
    pub rgb: [f32; 3],
}

impl Body {
    pub fn new(center: [f32; 2], radius: f32, level: f32, palette: Palette) -> Self {
        Self { center, radius, level, palette, clarity: 0.5, reflection: 1.0, refraction: 1.0, waves: 1.0, rgb: [0.5; 3] }
    }

    /// Surface color reflecting both the selected palette and any free RGB slider override.
    pub fn color(self) -> [f32; 3] {
        let base = self.palette.color();
        let dev = self.rgb.into_iter().map(|c| (c - 0.5).abs()).fold(0.0f32, f32::max);
        if dev < 1e-3 {
            return base;
        }
        let blend = (dev * 2.0).clamp(0.0, 1.0);
        let lin = self.rgb.map(|c| c.clamp(0.0, 1.0).powf(2.2) * 0.28);
        std::array::from_fn(|k| base[k] + (lin[k] - base[k]) * blend)
    }

    #[cfg(feature = "local-water-optics")]
    pub fn optics(self) -> wiel_engine::ocean::WaterPalette {
        self.palette.optics().with_rgb_tint(self.rgb).with_controls(self.clarity, self.reflection, self.refraction)
    }

    pub fn valid(self, half: f32) -> bool {
        let center = Vec2::from(self.center);
        center.is_finite() && center.abs().max_element() <= half
            && (1.5..=60.0).contains(&self.radius)
            && (DEEPEST..=HIGHEST + 8.0).contains(&self.level)
            && self.clarity.is_finite() && (0.0..=1.0).contains(&self.clarity)
            && self.reflection.is_finite() && (0.0..=2.0).contains(&self.reflection)
            && self.refraction.is_finite() && (0.0..=2.0).contains(&self.refraction)
            && self.waves.is_finite() && (0.0..=2.5).contains(&self.waves)
            && self.rgb.iter().all(|c| c.is_finite() && (0.0..=1.0).contains(c))
    }

    pub fn covers(self, p: Vec2) -> bool {
        p.distance_squared(Vec2::from(self.center)) <= self.radius * self.radius
    }
}

#[derive(Clone, Copy)]
pub struct Surface {
    pub level: f32,
    pub palette: Palette,
}

impl Plan {
    pub fn global_water(&self) -> bool {
        self.get(Set::GlobalWater) != 0
    }

    pub fn water_at(&self, p: Vec2, bed: f32) -> Option<Surface> {
        let global = self.global_water() && bed < 0.0;
        self.water.iter()
            .filter(|b| b.level > bed && (!global || b.level >= 0.0) && b.covers(p))
            .max_by(|a, b| a.level.total_cmp(&b.level))
            .map(|b| Surface { level: b.level, palette: b.palette })
            .or_else(|| global.then_some(Surface { level: 0.0, palette: Palette::ALL[self.get(Set::WaterColor)] }))
    }

    pub fn submersion(&self, at: Vec3) -> Option<(Surface, f32)> {
        let bed = height(at.x, at.z);
        if at.y < bed - 0.10 {
            return None;
        }
        let surface = self.water_at(Vec2::new(at.x, at.z), bed)?;
        let depth = surface.level - at.y;
        (depth > 0.0).then_some((surface, depth))
    }
}
