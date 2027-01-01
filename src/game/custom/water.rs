//! Bounded water surfaces in maps made in the editor. Elevations are in world meters.
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::{Plan, Set};
use crate::game::models::custom::{height, DEEPEST, HIGHEST};

pub const MAX_BODIES: usize = 128;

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
}

impl Palette {
    pub const ALL: [Self; 6] = [Self::Clear, Self::Tropical, Self::Atlantic, Self::Turbid, Self::Glacial, Self::Mineral];
    pub const LABELS: [&str; 6] = ["CLEAR", "TROPICAL", "ATLANTIC", "TURBID", "GLACIAL", "MINERAL"];

    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Clear => [0.012, 0.180, 0.220],
            Self::Tropical => [0.008, 0.140, 0.190],
            Self::Atlantic => [0.014, 0.042, 0.052],
            Self::Turbid => [0.025, 0.075, 0.032],
            Self::Glacial => [0.010, 0.065, 0.115],
            Self::Mineral => [0.022, 0.110, 0.085],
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
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub center: [f32; 2],
    pub radius: f32,
    pub level: f32,
    pub palette: Palette,
}

impl Body {
    pub fn valid(self, half: f32) -> bool {
        let center = Vec2::from(self.center);
        center.is_finite() && center.abs().max_element() <= half
            && (1.5..=60.0).contains(&self.radius)
            && (DEEPEST..=HIGHEST + 8.0).contains(&self.level)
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
            .or_else(|| global.then_some(Surface { level: 0.0, palette: Palette::Clear }))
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
