//! Location-aware ground and outdoor ambience choices.

use glam::{Vec2, Vec3};

use crate::game::custom::Ground;
use crate::game::ids::MapId;
use crate::game::models::{bigcity, carrier, chimera, custom, fortress, jungle, normandy, terrain_height};
use crate::game::Game;

use super::bank::Sfx;

/// Footstep material at a point on the map.
pub(super) fn step(game: &Game, feet: Vec3) -> Sfx {
    let p = Vec2::new(feet.x, feet.z);
    let map = game.world.map_id;
    if map == MapId::HiveWorld && crate::game::voyage::in_space(feet) {
        return Sfx::StepMetal;
    }
    if map == MapId::Custom {
        if game.world.made.as_ref().is_some_and(|m| m.plan.submersion(feet).is_some()) {
            return Sfx::StepWater;
        }
        if let Some(made) = game.world.made.as_deref() {
            let land = &made.land;
            let n = land.size.nodes();
            let half = land.size.side() * 0.5;
            let u = ((p.x + half) / land.size.step()).round().clamp(0.0, (n - 1) as f32) as usize;
            let v = ((p.y + half) / land.size.step()).round().clamp(0.0, (n - 1) as f32) as usize;
            return ground_step(land.paint[v * n + u]);
        }
    }

    if game.world.town.as_ref().is_some_and(|town| town.inside(feet).is_some())
        || game.world.city.as_ref().is_some_and(|city| matches!(city.place_of(feet), crate::game::world::bigcity::inside::Place::Room))
    {
        return Sfx::StepWood;
    }

    match map {
        MapId::Carrier | MapId::Fortress if terrain_height(p.x, p.y) == carrier::DECK_H => Sfx::StepMetal,
        MapId::Normandy => beach(p),
        MapId::WaterLab if terrain_height(p.x, p.y) < 0.0 => Sfx::StepWater,
        MapId::WaterLab if terrain_height(p.x, p.y) < 1.7 => Sfx::StepSand,
        MapId::Jungle | MapId::GraphicsLab if terrain_height(p.x, p.y) < 0.0 => Sfx::StepWater,
        // The sand by the sea, and the water
        MapId::BigCity | MapId::EmptyCity if bigcity::on_sand(p) => if terrain_height(p.x, p.y) < bigcity::WATER_Y { Sfx::StepWater } else { Sfx::StepSand },
        MapId::NeonCity | MapId::AlienHive | MapId::XenomorphPrime | MapId::Refinery | MapId::WallStreet
        | MapId::BigCity | MapId::EmptyCity | MapId::Town | MapId::PhysicsLab
        | MapId::WaterLab | MapId::AnimLab | MapId::ModelLab | MapId::Carrier => Sfx::StepHard,
        // Plates in the station, resin in the dig
        MapId::Hollow if p.y > -20.0 && !(p.x > 14.0 && p.x < 20.0 && p.y < -13.0) => Sfx::StepMetal,
        MapId::Vault => match crate::game::world::vault::room_at(p) {
            Some(crate::game::world::vault::GROTTO) => Sfx::StepWater,
            Some(crate::game::world::vault::LIFT) => Sfx::StepMetal,
            _ => Sfx::StepHard,
        },
        MapId::SnowTown if crate::game::models::relief::is_hole(p.x, p.y) => Sfx::StepWater,
        MapId::SnowTown if crate::game::models::snowtown::lake(p.x, p.y) < 1.0 => Sfx::StepHard,
        MapId::Amoeba if crate::game::models::amoeba::lake_dist(p.x, p.y) < 1.0 => Sfx::StepWater,
        MapId::Antarctica | MapId::SnowTown => Sfx::StepSnow,
        MapId::Desert => Sfx::StepSand,
        _ => Sfx::StepDirt,
    }
}

/// Whether the listener is below the water surface at this map location.
pub(super) fn underwater(game: &Game, listener: Vec3) -> bool {
    let xz = Vec2::new(listener.x, listener.z);
    match game.world.map_id {
        MapId::Carrier => listener.y < 0.0 && terrain_height(xz.x, xz.y) <= 0.0,
        MapId::Fortress => listener.y < 0.0 && xz.length() > fortress::shore(xz.normalize_or_zero()),
        MapId::Normandy => listener.y < 0.0 && xz.y < normandy::waterline(xz.x),
        MapId::Jungle | MapId::GraphicsLab => listener.y < -0.03 && jungle::river(xz.x, xz.y) < 4.5,
        MapId::WaterLab => game.lab.sea().is_some_and(|sea| {
            let surface = sea.surface(xz).x;
            listener.y < surface && terrain_height(xz.x, xz.y) < surface
        }),
        MapId::Devonian => listener.y < 0.0,
        MapId::Chimera => listener.y < 0.0 && chimera::lake(xz) < 0.0,
        MapId::Amoeba => listener.y < 0.0 && !crate::game::models::amoeba::in_nest(listener) && crate::game::models::amoeba::lake_dist(xz.x, xz.y) < 1.0,
        MapId::Custom => game.world.made.as_ref().is_some_and(|m| m.plan.submersion(listener).is_some()),
        _ => false,
    }
}

fn beach(p: Vec2) -> Sfx {
    let inland = p.y - normandy::waterline(p.x);
    if inland < 0.0 { Sfx::StepWater } else if inland < 66.0 { Sfx::StepSand } else { Sfx::StepDirt }
}

fn ground_step(ground: Ground) -> Sfx {
    match ground {
        Ground::Snow | Ground::Ice => Sfx::StepSnow,
        Ground::Sand | Ground::RedSand => Sfx::StepSand,
        Ground::Concrete | Ground::Asphalt | Ground::Rock | Ground::Gravel | Ground::Lava
        | Ground::GigerBone | Ground::CarapaceWave | Ground::BiolumBasalt | Ground::CorrodedCrust => Sfx::StepHard,
        Ground::Alien | Ground::BronzeRibs => Sfx::StepMetal,
        Ground::Grass | Ground::DryGrass | Ground::Forest | Ground::Dirt | Ground::Mud | Ground::Ash
        | Ground::EmeraldMembrane | Ground::BiomechTendon | Ground::ReptileFlesh | Ground::CrimsonViscera | Ground::PaleTissue => Sfx::StepDirt,
    }
}

/// Rain, wind and surf strengths at the listener, each in the range 0..1.
pub(super) fn levels(game: &Game, listener: Vec3) -> [f32; 3] {
    if let Some((wind, storm)) = game.weather_noise() {
        let surf = if custom::wet() && game.world.made.as_ref().is_some_and(|m| m.plan.global_water()) { near_water(listener) * 0.72 } else { 0.0 };
        return [storm, wind, surf];
    }

    let map = game.world.map_id;
    let (rain, wind, surf): (f32, f32, f32) = match map {
        MapId::Blackstorm => ((0.15 + 0.30 * game.storm.storm).clamp(0.0, 1.0), (0.50 + 0.45 * game.storm.storm).clamp(0.0, 1.0), 0.0),
        MapId::Antarctica => (0.0, 0.72, 0.0),
        MapId::SnowTown => (0.0, 0.42, 0.0),
        MapId::Carrier => (0.0, 0.52, 0.78),
        MapId::Fortress => (0.0, 0.58, 0.55),
        MapId::Normandy => (0.0, 0.48, 0.70),
        MapId::Jungle | MapId::GraphicsLab => (0.0, 0.30, 0.18),
        MapId::WaterLab => (0.0, 0.20, 0.25),
        MapId::EarthOutpost | MapId::Refinery | MapId::WallStreet | MapId::BigCity
        | MapId::EmptyCity | MapId::Town | MapId::Desert | MapId::Leo | MapId::ProvingGround => (0.0, 0.20, 0.0),
        MapId::Terraformation | MapId::Chimera => (0.0, 0.12, 0.0),
        MapId::Amoeba => if !crate::game::models::amoeba::in_nest(listener) { (0.0, 0.22, 0.14) } else { (0.0, 0.0, 0.0) },
        _ => (0.0, 0.0, 0.0),
    };

    // The sea is strongest at the exposed edges; soften it well inland or high above deck.
    let surf = surf * match map {
        MapId::Normandy => (1.0 - (listener.z - normandy::waterline(listener.x)).max(0.0) / 85.0).max(0.0),
        MapId::WaterLab => 1.0,
        _ if surf > 0.0 => near_water(listener),
        _ => 0.0,
    };
    [rain.clamp(0.0, 1.0), wind.clamp(0.0, 1.0), surf.clamp(0.0, 1.0)]
}

/// Sample the water surface around the listener so beaches and islands fade into surf.
fn near_water(listener: Vec3) -> f32 {
    let p = Vec2::new(listener.x, listener.z);
    let height_fade = (1.0 - (listener.y - 6.0).max(0.0) / 90.0).clamp(0.0, 1.0);
    if terrain_height(p.x, p.y) <= 0.0 {
        return height_fade;
    }
    let mut wet = 0;
    for offset in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        let q = p + offset * 36.0;
        wet += u8::from(terrain_height(q.x, q.y) <= 0.0);
    }
    wet as f32 * 0.25 * height_fade
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footsteps_follow_the_curved_shore() {
        for x in [-75.0, 0.0, 48.0] {
            let shore = Vec2::new(x, normandy::waterline(x));
            assert_eq!(beach(shore - Vec2::Y), Sfx::StepWater);
            assert_eq!(beach(shore + Vec2::Y), Sfx::StepSand);
            assert_eq!(beach(shore + Vec2::Y * 80.0), Sfx::StepDirt);
        }
    }
}
