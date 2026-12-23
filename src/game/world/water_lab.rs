//! WATER LAB: beach and jetty around a deep basin. `game/lab.rs` owns what floats.
use glam::{Quat, Vec2, Vec3};

use super::{push_prop, push_visual, World};
use crate::game::ids::{MapId, MeshId};

const ARENA: f32 = 44.0;

pub(super) fn generate() -> World {
    let mut props = Vec::with_capacity(16);
    for (mesh, y) in [(MeshId::WaterLabSea, 0.0), (MeshId::Seabed, 0.0)] {
        push_visual(&mut props, mesh, Vec3::Y * y, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
        if let Some(p) = props.last_mut() {
            p.radius = 2400.0;
        }
    }
    let crate_box = Some(Vec3::new(1.5, 1.2, 1.5));
    for (x, z, yaw) in [(-8.0, 38.0, 0.2), (-9.8, 38.6, 0.5), (-8.7, 40.4, 1.1), (9.0, 39.0, 0.9)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), yaw, Vec3::ONE, [1.0; 4], crate_box, true);
    }
    for (x, z) in [(6.4, 38.0), (7.4, 37.4), (6.9, 39.0), (-12.0, 37.5)] {
        push_prop(&mut props, MeshId::Barrel, Vec2::new(x, z), x, Vec3::ONE, [1.0; 4], Some(Vec3::ONE), true);
    }
    World::finalize(props, ARENA, MapId::WaterLab, [1.0; 4])
}
