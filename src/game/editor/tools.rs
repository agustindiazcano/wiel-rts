//! Tools for the maps made in the editor: ground, water, textures, settings and units. The other
//! maps only have the pages of objects.
use glam::Vec2;

use super::palette::{self, PAGE_COUNT};
use crate::game::custom::{Ground, Set};
use crate::game::models::custom::{Land, DEEPEST, LEVEL};
use crate::game::models::terrain_height;
use crate::game::world::Kit;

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
    WaterUp,
    WaterDown,
    Paint(Ground),
}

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
            Self::WaterUp => "WATER UP",
            Self::WaterDown => "WATER DOWN",
            Self::Paint(g) => g.label(),
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Level => "DRAG: THE GROUND TAKES THE HEIGHT WHERE YOU STARTED",
            Self::Lake => "HOLD TO DIG A LAKE",
            Self::River => "DRAG ALONG THE COURSE OF THE RIVER",
            Self::Sea => "CLICK: SEA FROM THERE TO THE CLOSEST SIDE OF THE MAP",
            Self::Paint(_) => "DRAG TO PAINT   F: PAINT THE WHOLE MAP",
            _ => "HOLD AND DRAG",
        }
    }

    /// Applied to the whole map as soon as it is chosen.
    pub fn at_once(self) -> bool {
        matches!(self, Self::WaterUp | Self::WaterDown)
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
                Self::Sea | Self::WaterUp | Self::WaterDown => (h, g),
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
            Self::Paint(new) => land.alter(land.whole(), |_, h, _| (h, new)),
            _ => {}
        }
    }
}

/// What one button of the bar does.
#[derive(Copy, Clone)]
pub enum Slot {
    Kit(&'static Kit),
    Tool(Tool),
    Set(Set),
    Mark(&'static str),
}

pub struct Page {
    pub group: &'static str,
    pub name: &'static str,
    slots: &'static [Slot],
}

const fn page(group: &'static str, name: &'static str, slots: &'static [Slot]) -> Page {
    Page { group, name, slots }
}

use Slot::{Mark as M, Set as S, Tool as T};

const TOOLS: [Page; 15] = [
    page("TERRAIN", "TERRAIN", &[T(Tool::Raise), T(Tool::Lower), T(Tool::Smooth), T(Tool::Level), T(Tool::Rough)]),
    page("WATER", "WATER", &[T(Tool::Lake), T(Tool::River), T(Tool::Sea), T(Tool::Dry), T(Tool::WaterUp), T(Tool::WaterDown), S(Set::WaterWaves)]),
    page("TEXTURE", "TEXTURE", &[
        T(Tool::Paint(Ground::Grass)), T(Tool::Paint(Ground::DryGrass)), T(Tool::Paint(Ground::Forest)), T(Tool::Paint(Ground::Dirt)),
        T(Tool::Paint(Ground::Mud)), T(Tool::Paint(Ground::Sand)), T(Tool::Paint(Ground::RedSand)), T(Tool::Paint(Ground::Gravel)),
    ]),
    page("TEXTURE", "TEXTURE", &[
        T(Tool::Paint(Ground::Rock)), T(Tool::Paint(Ground::Snow)), T(Tool::Paint(Ground::Ice)), T(Tool::Paint(Ground::Concrete)),
        T(Tool::Paint(Ground::Asphalt)), T(Tool::Paint(Ground::Ash)), T(Tool::Paint(Ground::Lava)), T(Tool::Paint(Ground::Alien)),
    ]),
    page("SKY", "SKY", &[S(Set::Sky), S(Set::Clouds), S(Set::Fog), S(Set::FogColor)]),
    page("LIGHT", "LIGHT", &[S(Set::Time), S(Set::LightColor), S(Set::LightPower), S(Set::SunSide), S(Set::SunHeight), S(Set::Ambient)]),
    page("WEATHER", "WEATHER", &[S(Set::Weather), S(Set::Force), S(Set::Lightning), S(Set::Wind), S(Set::WindFrom), S(Set::Season)]),
    page("UNITS", "YOUR SQUAD", &[M("start"), M("rifleman"), M("smg"), M("gunner"), M("medic")]),
    page("UNITS", "VEHICLES", &[M("black_hawk"), M("little_bird"), M("boat"), M("humvee"), M("motorcycle"), M("rover")]),
    page("UNITS", "ARMOR", &[M("apc"), M("tank"), M("medium_tank")]),
    page("UNITS", "ENEMIES", &[M("shambler"), M("runner"), M("brute"), M("soldier"), M("guard"), M("raptor"), M("rex"), M("squid")]),
    page("UNITS", "MACHINES AND ALIENS", &[M("android"), M("juggernaut"), M("sentinel"), M("walker"), M("drone"), M("warrior"), M("scarab"), M("mantis")]),
    page("UNITS", "GIANTS AND WAVES", &[M("worm"), M("tyrant"), M("queen"), M("entry"), S(Set::Waves)]),
    page("FX", "FIRE AND SMOKE", &[M("fire"), M("big_fire"), M("smoke"), M("steam")]),
    page("FX", "LIGHTS", &[M("lamp_white"), M("lamp_warm"), M("lamp_red"), M("lamp_green"), M("lamp_blue"), M("lamp_purple")]),
];

pub const TABS: [&str; 9] = ["OBJECTS", "TERRAIN", "WATER", "TEXTURE", "SKY", "LIGHT", "WEATHER", "UNITS", "FX"];

/// Pages of the bar. `made`: the map was created in the editor.
pub fn pages(made: bool) -> usize {
    PAGE_COUNT + if made { TOOLS.len() } else { 0 }
}

/// Group and name of page `k`.
pub fn heading(k: usize) -> (&'static str, &'static str) {
    match k.checked_sub(PAGE_COUNT) {
        Some(t) => (TOOLS[t].group, TOOLS[t].name),
        None => (TABS[0], palette::page(k).0),
    }
}

pub fn slot(page: usize, k: usize) -> Option<Slot> {
    match page.checked_sub(PAGE_COUNT) {
        Some(t) => TOOLS[t].slots.get(k).copied(),
        None => palette::page(page).1.get(k).map(Slot::Kit),
    }
}

/// First page of a group.
pub fn first_of(group: &str) -> usize {
    (0..pages(true)).find(|&k| heading(k).0 == group).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::custom::{kind_named, KINDS, SETTINGS};

    #[test]
    fn everything_has_a_button_and_every_button_does_something() {
        let (mut kinds, mut sets, mut grounds) = (0, 0, 0);
        for p in 0..pages(true) {
            assert!(TABS.contains(&heading(p).0) && slot(p, super::super::SLOTS).is_none());
            for s in (0..super::super::SLOTS).filter_map(|k| slot(p, k)) {
                match s {
                    Slot::Mark(name) => {
                        assert!(kind_named(name).is_some(), "{name}");
                        kinds += 1;
                    }
                    Slot::Set(_) => sets += 1,
                    Slot::Tool(Tool::Paint(_)) => grounds += 1,
                    _ => {}
                }
            }
        }
        assert_eq!((kinds, sets, grounds), (KINDS.len(), SETTINGS.len(), Ground::ALL.len()));
        assert!(TABS.iter().all(|t| heading(first_of(t)).0 == *t));
    }
}
