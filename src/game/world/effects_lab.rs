//! EFFECTS LAB (`MapId::EffectsLab`): the newest effects in one place, to look at them without a
//! fight. Explosions of each kind to -Z, one after the other; a wreck that burns to -X; snow, ice,
//! seracs and rocks with snow on top to +Z. When they go off: `game/effects_lab.rs`.

use glam::{Vec2, Vec3};

use super::refinery::Set;
use super::{push_prop, Burn, Fire, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::antarctica::MODULE;
use crate::game::models::effects_lab::{Bay, BAYS, HALF, LAKE, SNOW};

pub const ARENA: f32 = 64.0;
pub const START: Vec2 = Vec2::new(0.0, 10.0);

pub(super) fn generate() -> World {
    let mut s = Set::with_capacity(120);
    let curb = [0.62, 0.62, 0.58, 1.0];
    // Curbs over the edges of the materials: low enough to walk over them
    let mut edge = |at: Vec2, long: f32, along_x: bool| {
        let size = if along_x { Vec3::new(long, 0.12, 1.3) } else { Vec3::new(1.3, 0.12, long) };
        push_prop(&mut s.props, MeshId::Box, at, 0.0, size, curb, None, false);
        if let Some(p) = s.props.last_mut() {
            p.radius = long;
        }
    };
    for &(bay, c, ..) in &BAYS {
        if bay != Bay::Snow {
            for side in [-1.0, 1.0] {
                edge(c + Vec2::Y * side * (HALF + 0.5), 2.0 * HALF + 2.3, true);
                edge(c + Vec2::X * side * (HALF + 0.5), 2.0 * HALF + 2.3, false);
            }
        }
    }
    edge(Vec2::new(0.0, SNOW + 0.5), 160.0, true);
    s.at(MeshId::EffectsSigns, Vec2::ZERO, 0.0, [1.0; 3], 1.5, 60.0);

    // Something of a known size next to each explosion
    for &(bay, c, ..) in &BAYS {
        let p = c + Vec2::new(HALF - 1.5, HALF - 1.5);
        push_prop(&mut s.props, MeshId::Crate, p, 0.3, Vec3::ONE, [1.0; 4], Some(Vec3::splat(1.2)), true);
        if bay == Bay::Fuel {
            for (x, z) in [(-7.0, 6.6), (-6.1, 7.0), (-7.0, -6.8)] {
                push_prop(&mut s.props, MeshId::Barrel, c + Vec2::new(x, z), 0.0, Vec3::new(0.68, 1.0, 0.68), [0.42, 0.44, 0.42, 1.0], Some(Vec3::new(0.68, 1.0, 0.68)), true);
            }
        }
    }
    let wreck = Vec2::new(-46.0, 10.0);
    push_prop(&mut s.props, MeshId::BurntCar, wreck, 0.6, Vec3::splat(1.1), [0.85, 0.82, 0.80, 1.0], Some(Vec3::new(2.6, 1.6, 4.5)), true);

    // Snow: a module with its roof covered, blades of ice around the lake and rocks
    push_prop(&mut s.props, MeshId::IceModule, Vec2::new(2.0, 54.0), std::f32::consts::PI, Vec3::ONE, [1.0; 4], Some(MODULE), true);
    if let Some(p) = s.props.last_mut() {
        p.radius = 9.0;
    }
    for k in 0..9 {
        let a = 0.2 + k as f32 * 0.42;
        let size = 0.55 + 0.09 * (k * 5 % 7) as f32;
        let p = LAKE.0 + Vec2::from_angle(a) * (LAKE.1 + 3.6 + (k % 3) as f32);
        push_prop(&mut s.props, MeshId::Serac, p, k as f32 * 1.7, Vec3::splat(size), [1.0; 4], Some(Vec3::new(3.0, 5.0, 2.6) * size), true);
        if let Some(p) = s.props.last_mut() {
            p.radius = 5.4 * size;
        }
    }
    for (x, z, size) in [(-34.0, 36.0, 2.2), (-38.0, 41.0, 1.5), (-31.0, 42.0, 1.2), (-36.0, 52.0, 2.6), (4.0, 36.0, 1.1), (44.0, 34.0, 1.9)] {
        push_prop(&mut s.props, MeshId::Rock, Vec2::new(x, z), x, Vec3::splat(size), [0.62, 0.68, 0.76, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * size), true);
    }

    let mut world = World::finalize(s.props, ARENA, MapId::EffectsLab, [1.0; 4]);
    world.fires.push(Fire { burn: Burn::Wreck, ..Fire::new(Vec3::new(wreck.x, 0.55, wreck.y), 1.35) });
    world
}
