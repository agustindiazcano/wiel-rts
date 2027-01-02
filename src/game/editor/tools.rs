//! Tools for the ground of the maps made in the editor: shape, water, textures and roads.
use glam::Vec2;

use crate::game::custom::Ground;
use crate::game::models::custom::{Land, DEEPEST, LEVEL};
use crate::game::models::terrain_height;

/// Height of the ground at the edge of a lake, and how far its banks may reach.
const SHORE: f32 = 0.5;
const BANK: f32 = 45.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Smooth,
    /// Brings the ground to the height where the stroke began.
    Level,
    Rough,
    Lake,
    River,
    /// Everything from the click to that side of the map.
    Sea,
    /// Lifts the bottom out of the water.
    Dry,
    /// The same for the whole map.
    DryAll,
    WaterUp,
    WaterDown,
    LocalWater,
    SelectLocalWater,
    LocalWaterUp,
    LocalWaterDown,
    LocalWaterColor,
    RemoveLocalWater,
    Paint(Ground),
    /// Even from side to side, with this surface.
    Road(Ground),
    /// The surface of that road goes back to the ground of the map, which comes second.
    NoRoads(Ground, Ground),
}

/// Surfaces of a road.
pub const ROADS: [Ground; 4] = [Ground::Asphalt, Ground::Concrete, Ground::Gravel, Ground::Dirt];

impl Tool {
    pub fn label(self) -> &'static str {
        match self {
            Self::Raise => "RAISE",
            Self::Lower => "LOWER",
            Self::Smooth => "SMOOTH",
            Self::Level => "LEVEL",
            Self::Rough => "ROUGHEN",
            Self::Lake => "LAKE",
            Self::River => "RIVER",
            Self::Sea => "SEA",
            Self::Dry => "DRY LAND",
            Self::DryAll => "FILL LOW GROUND",
            Self::WaterUp => "LOWER ALL GROUND",
            Self::WaterDown => "RAISE ALL GROUND",
            Self::LocalWater => "PLACE LOCAL WATER",
            Self::SelectLocalWater => "SELECT LAKE",
            Self::LocalWaterUp => "RAISE LOCAL WATER",
            Self::LocalWaterDown => "LOWER LOCAL WATER",
            Self::LocalWaterColor => "COLOR LOCAL WATER",
            Self::RemoveLocalWater => "REMOVE LOCAL WATER",
            Self::Paint(g) | Self::Road(g) => g.label(),
            Self::NoRoads(..) => "REMOVE ROADS",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Raise => "HOLD AND DRAG TO RAISE THE GROUND",
            Self::Lower => "HOLD AND DRAG TO LOWER THE GROUND",
            Self::Smooth => "HOLD AND DRAG TO MAKE THE GROUND SOFTER",
            Self::Rough => "HOLD AND DRAG TO MAKE THE GROUND UNEVEN",
            Self::Level => "DRAG: THE GROUND TAKES THE HEIGHT WHERE YOU STARTED",
            Self::Lake => "HOLD TO DIG A LAKE",
            Self::River => "DRAG ALONG THE COURSE OF THE RIVER",
            Self::Sea => "CLICK: SEA FROM THERE TO THE CLOSEST SIDE OF THE MAP",
            Self::Dry => "HOLD AND DRAG TO LIFT THE BOTTOM OUT OF THE WATER",
            Self::DryAll => "RAISE GROUND BELOW THE GLOBAL SEA LEVEL",
            Self::WaterUp => "LOWER THE ENTIRE TERRAIN BY HALF A METER",
            Self::WaterDown => "RAISE THE ENTIRE TERRAIN BY HALF A METER",
            Self::LocalWater => "CLICK A BASIN. THE RADIUS SETS ITS REACH AND THE SURFACE STARTS HALF A METER ABOVE THE CLICKED GROUND",
            Self::SelectLocalWater => "CLICK A LOCAL WATER BODY TO EDIT ITS COLOR, CLARITY, REFLECTION, REFRACTION AND WAVES LIVE",
            Self::LocalWaterUp => "CLICK A BODY OF WATER TO RAISE ITS SURFACE HALF A METER",
            Self::LocalWaterDown => "CLICK A BODY OF WATER TO LOWER ITS SURFACE HALF A METER",
            Self::LocalWaterColor => "CLICK A BODY OF WATER TO APPLY THE SELECTED WATER COLOR",
            Self::RemoveLocalWater => "CLICK A BODY OF WATER TO REMOVE IT",
            Self::Paint(_) => "HOLD AND DRAG TO PAINT",
            Self::Road(_) => "DRAG TO DRAW A ROAD, OR SHIFT+CLICK FOR STRAIGHT STRETCHES",
            Self::NoRoads(..) => "THIS SURFACE GOES BACK TO THE GROUND OF THE MAP",
        }
    }

    /// Applied to the whole map as soon as it is chosen.
    pub fn at_once(self) -> bool {
        matches!(self, Self::WaterUp | Self::WaterDown | Self::DryAll | Self::NoRoads(..))
    }

    pub fn local_water(self) -> bool {
        matches!(self, Self::LocalWater | Self::SelectLocalWater | Self::LocalWaterUp | Self::LocalWaterDown | Self::LocalWaterColor | Self::RemoveLocalWater)
    }

    /// How far from the brush the ground may change.
    pub fn reach(self, radius: f32) -> Option<f32> {
        Some(if matches!(self, Self::Lake | Self::River) { radius + BANK } else { radius })
    }

    /// One stroke of the brush, `radius` meters around `p`. `level` is the height where it began and
    /// `amount` the meters that a full stroke moves the ground.
    pub fn dab(self, land: &mut Land, p: Vec2, radius: f32, amount: f32, level: f32) -> Option<crate::game::models::custom::Area> {
        // Banks reach farther than the brush: they go up from the shore until they meet the ground.
        let digs = matches!(self, Self::Lake | Self::River);
        let area = land.around(p, if digs { radius + BANK } else { radius })?;
        let step = land.size.step();
        // Smoothing reads the heights of before, which are the ones the game still sees.
        let mean = |q: Vec2| {
            let near = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|d| terrain_height(q.x + d.x * step, q.y + d.y * step));
            near.iter().sum::<f32>() * 0.25
        };
        let ease = |k: f32| (k * amount * 0.35).min(1.0);
        land.alter(area, |q, h, g| {
            let far = q.distance(p) / radius;
            if digs && far >= 1.0 {
                let bank = SHORE + (far - 1.0) * radius * 0.6;
                return (h + (bank.min(h) - h) * (amount * 0.6).min(1.0), g);
            }
            if far >= 1.0 {
                return (h, g);
            }
            let k = 1.0 - far * far * (3.0 - 2.0 * far);
            let dig = |bed: f32, flat: f32| {
                let depth = ((1.0 - far) / (1.0 - flat)).min(1.0);
                let goal = SHORE + (bed - SHORE) * depth * depth * (3.0 - 2.0 * depth);
                h + (goal.min(h) - h) * (amount * 0.6).min(1.0)
            };
            match self {
                Self::Raise => (h + amount * k, g),
                Self::Lower => (h - amount * k, g),
                Self::Smooth => (h + (mean(q) - h) * ease(k), g),
                Self::Level => (h + (level - h) * ease(k), g),
                Self::Rough => {
                    let s = (q.x * 1.7 + (q.y * 0.9).sin() * 2.1).sin() * (q.y * 1.9 + (q.x * 1.1).cos() * 1.7).sin();
                    (h + s * amount * k * 0.5, g)
                }
                Self::Lake => (dig(-3.6, 0.45), g),
                Self::River => (dig(-2.2, 0.30), g),
                Self::Dry => (if h < LEVEL { h + (LEVEL - h) * ease(k).max(0.0) } else { h }, g),
                Self::Paint(new) => (h, if far < 0.86 { new } else { g }),
                // Across, it is as high as in the middle; along, it follows the land.
                Self::Road(new) => (h + (terrain_height(p.x, p.y) - h) * if far < 0.7 { 0.5 } else { 0.5 * (1.0 - far) / 0.3 }, if far < 0.80 { new } else { g }),
                _ => (h, g),
            }
        });
        Some(area)
    }

    /// What is done with a click, or by choosing the tool.
    pub fn stamp(self, land: &mut Land, p: Vec2) {
        match self {
            Self::WaterUp | Self::WaterDown => {
                let by = if self == Self::WaterUp { -0.5 } else { 0.5 };
                land.alter(land.whole(), |_, h, g| ((h + by).max(DEEPEST), g));
            }
            Self::Sea => {
                let side = if p.x.abs() > p.y.abs() { Vec2::new(p.x.signum(), 0.0) } else { Vec2::new(0.0, if p.y < 0.0 { -1.0 } else { 1.0 }) };
                let along = Vec2::new(side.y, side.x);
                land.alter(land.whole(), |q, h, g| {
                    let s = q.dot(along);
                    let shore = p.dot(side) + (s * 0.045).sin() * 5.0 + (s * 0.13 + 1.0).sin() * 1.8;
                    let out = q.dot(side) - shore;
                    if out < -14.0 {
                        return (h, g);
                    }
                    // Beach, then the slope of the bottom
                    let bed = if out < 0.0 { -out * 0.09 } else { (-out * 0.14).max(-7.0) };
                    (h.min(bed), if out > -12.0 { Ground::Sand } else { g })
                });
            }
            Self::DryAll => land.alter(land.whole(), |_, h, g| (h.max(LEVEL), g)),
            Self::NoRoads(road, ground) => land.alter(land.whole(), |_, h, g| (h, if g == road { ground } else { g })),
            Self::Paint(new) => land.alter(land.whole(), |_, h, _| (h, new)),
            _ => {}
        }
    }
}
