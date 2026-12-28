//! MODEL LAB (`MapId::ModelLab`): a yard for the models that Blender and Wiel 3D Studio make by scripts, each one next
//! to the photograph's idea or to the model of the game that it copies. `game/model_lab.rs` moves them.

use glam::{Quat, Vec2, Vec3};

use super::city::push_raw;
use super::{SpillLight, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::kits::{Spot, Yard};
use crate::game::models::kits::KitId;
use wiel_engine::math::Aabb;

pub const ARENA: f32 = 52.0;
pub const START: Vec2 = Vec2::new(0.0, 5.4);
/// Where each one stands: the marine of the game, the ones of Blender and of the studio, and the police officers of both.
pub const MARINES: [Vec3; 5] = [Vec3::new(-5.4, 0.20, 0.0), Vec3::new(-2.7, 0.20, 0.0), Vec3::new(0.0, 0.20, 0.0), Vec3::new(2.7, 0.20, 0.0), Vec3::new(5.4, 0.20, 0.0)];
/// The tyrannosaurus and the alien.
pub const BEASTS: [Vec3; 2] = [Vec3::new(-16.0, 0.30, -16.0), Vec3::new(14.0, 0.30, -16.0)];
/// What opens and breaks: vehicles behind the player, and the house beyond them.
pub const KITS: [Spot; 6] = [
    Spot { kit: KitId::Taxi, at: Vec3::new(-11.0, 0.0, 17.0), quarter: 2 },
    Spot { kit: KitId::Ambulance, at: Vec3::new(0.0, 0.0, 18.0), quarter: 2 },
    Spot { kit: KitId::Firetruck, at: Vec3::new(11.0, 0.0, 19.0), quarter: 2 },
    Spot { kit: KitId::House, at: Vec3::new(0.0, 0.0, 42.0), quarter: 2 },
    Spot { kit: KitId::StudioTaxi, at: Vec3::new(-15.8, 0.0, 17.0), quarter: 2 },
    Spot { kit: KitId::StudioAmbulance, at: Vec3::new(-5.6, 0.0, 18.0), quarter: 2 },
];
pub const GOLEM: Vec3 = Vec3::new(0.0, 0.30, -16.0);
pub const RIFLE: Vec3 = Vec3::new(8.0, 1.75, -5.0);
pub const HUMAN: Vec3 = Vec3::new(-8.0, 0.70, -5.0);
/// The replica of the car, and the one of the game.
pub const CARS: [Vec3; 2] = [Vec3::new(12.5, 0.12, 7.0), Vec3::new(-12.5, 0.12, 7.0)];

fn block(props: &mut Vec<StaticProp>, at: Vec3, size: Vec3, tint: [f32; 4], solid: bool) {
    let half = size * 0.5;
    let center = at + Vec3::Y * half.y;
    let aabb = solid.then_some(Aabb { min: at - Vec3::new(half.x, 0.0, half.z), max: at + Vec3::new(half.x, size.y, half.z) });
    push_raw(props, MeshId::Box, center, Quat::IDENTITY, size, tint, aabb, solid, size.length() * 0.5 + 0.5, center);
}

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(32);
    let (wall, dark, brass) = ([0.36, 0.33, 0.29, 1.0], [0.17, 0.165, 0.16, 1.0], [0.62, 0.42, 0.16, 1.0]);
    for (at, size) in [
        (Vec3::new(0.0, 0.0, -ARENA - 0.3), Vec3::new(ARENA * 2.0 + 1.2, 2.6, 0.6)),
        (Vec3::new(0.0, 0.0, ARENA + 0.3), Vec3::new(ARENA * 2.0 + 1.2, 2.6, 0.6)),
        (Vec3::new(-ARENA - 0.3, 0.0, 0.0), Vec3::new(0.6, 2.6, ARENA * 2.0 + 1.2)),
        (Vec3::new(ARENA + 0.3, 0.0, 0.0), Vec3::new(0.6, 2.6, ARENA * 2.0 + 1.2)),
    ] {
        block(&mut props, at, size, wall, false);
    }
    // Two steps under each piece: a dark one and a brass one that sticks out.
    let mut stand = |at: Vec3, wide: Vec2, tall: f32, solid: bool| {
        let ground = Vec3::new(at.x, 0.0, at.z);
        block(&mut props, ground, Vec3::new(wide.x, tall, wide.y), dark, solid);
        block(&mut props, ground, Vec3::new(wide.x + 0.24, tall * 0.4, wide.y + 0.24), brass, false);
    };
    for at in MARINES {
        stand(at, Vec2::new(2.3, 2.3), at.y, false);
    }
    stand(GOLEM, Vec2::new(8.4, 8.4), GOLEM.y, false);
    for (at, wide) in BEASTS.into_iter().zip([9.6, 4.6]) {
        stand(at, Vec2::splat(wide), at.y, false);
    }
    stand(RIFLE, Vec2::new(1.1, 1.1), 0.90, true);
    stand(HUMAN, Vec2::new(1.3, 1.3), HUMAN.y, true);
    for at in CARS {
        stand(at, Vec2::new(4.6, 7.2), at.y, false);
    }
    push_raw(&mut props, MeshId::LabHuman, HUMAN, Quat::from_rotation_y(0.55), Vec3::ONE, [1.0; 4], None, false, 1.3, HUMAN + Vec3::Y);
    push_raw(&mut props, MeshId::LabSigns, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4], None, false, 22.0, Vec3::ZERO);

    // Boxes that nobody sees: walls and doors of the kits.
    let mut yard = Yard::default();
    for spot in KITS {
        yard.add(spot, |b| push_raw(&mut props, MeshId::Box, b.min, Quat::IDENTITY, Vec3::ZERO, [1.0; 4], Some(b), true, 0.0, b.min));
    }
    let mut world = World::finalize(props, ARENA, MapId::ModelLab, [1.0; 4]);
    world.yard = Some(Box::new(yard));
    world.spill_lights = [
        (Vec3::new(0.0, 3.6, 3.4), [1.0, 0.95, 0.88], 13.0, 1.6),
        (Vec3::new(-6.0, 3.2, -2.6), [1.0, 0.92, 0.80], 9.0, 1.8),
        (Vec3::new(6.0, 3.2, -2.6), [1.0, 0.92, 0.80], 9.0, 1.8),
        (Vec3::new(-6.0, 6.0, -9.5), [1.0, 0.72, 0.42], 20.0, 1.8),
        (Vec3::new(6.0, 6.0, -9.5), [0.50, 0.72, 1.0], 20.0, 1.6),
    ]
    .map(|(pos, color, radius, intensity)| SpillLight { pos, color, radius, intensity })
    .into();
    world
}
