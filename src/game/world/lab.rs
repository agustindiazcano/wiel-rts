//! PHYSICS LAB: a closed yard. The bodies are not props: `game/lab.rs` owns them.
use glam::{Vec2, Vec3};

use super::{push_prop, World};
use crate::game::ids::{MapId, MeshId};

const ARENA: f32 = 44.0;

pub(super) fn generate() -> World {
    let mut props = Vec::with_capacity(16);
    let wall = [0.52, 0.55, 0.60, 1.0];
    for (at, yaw) in [(Vec2::Y, 0.0), (Vec2::NEG_Y, 0.0), (Vec2::X, 1.0), (Vec2::NEG_X, 1.0)] {
        let size = Vec3::new(2.0 * ARENA + 2.0, 2.4, 0.6);
        push_prop(&mut props, MeshId::Box, at * (ARENA + 0.3), yaw * std::f32::consts::FRAC_PI_2, size, wall, None, false);
        if let Some(p) = props.last_mut() {
            p.radius = ARENA + 2.0;
        }
    }
    // Blocks in front of the crates, to see piles against something solid
    for (x, z, w, h) in [(-9.0, 20.0, 3.0, 1.6), (9.0, 14.0, 2.0, 2.4), (-6.0, 31.0, 5.0, 1.0)] {
        let size = Vec3::new(w, h, 2.0);
        push_prop(&mut props, MeshId::Box, Vec2::new(x, z), 0.0, size, [0.60, 0.42, 0.20, 1.0], Some(size), true);
        // Its collider is the whole block, not the slightly smaller one of round props.
        if let Some(c) = props.last_mut().and_then(|p| p.collider.as_mut()) {
            (c.min.x, c.max.x, c.min.z, c.max.z) = (x - w * 0.5, x + w * 0.5, z - 1.0, z + 1.0);
        }
    }
    World::finalize(props, ARENA, MapId::PhysicsLab, [1.0; 4])
}
