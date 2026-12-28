//! PHYSICS LAB: a closed yard of stations. The bodies are not props: `game/lab.rs` owns them.
use glam::{Vec2, Vec3};

use super::{push_prop, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::lab::stations::{LANDING, STAIRS, desk_at, desk_height, DESKS, DESK_DEPTH, DESK_WIDTH, HALF};

/// A solid block. Its collider is the whole block, not the slightly smaller one of round props.
fn block(props: &mut Vec<StaticProp>, at: Vec2, size: Vec3, color: [f32; 4]) {
    push_prop(props, MeshId::Box, at, 0.0, size, color, Some(size), true);
    if let Some(c) = props.last_mut().and_then(|p| p.collider.as_mut()) {
        (c.min.x, c.max.x) = (at.x - size.x * 0.5, at.x + size.x * 0.5);
        (c.min.z, c.max.z) = (at.y - size.z * 0.5, at.y + size.z * 0.5);
    }
}

pub(super) fn generate() -> World {
    let mut props = Vec::with_capacity(48);
    let wall = [0.52, 0.55, 0.60, 1.0];
    for (at, yaw) in [(Vec2::Y, 0.0), (Vec2::NEG_Y, 0.0), (Vec2::X, 1.0), (Vec2::NEG_X, 1.0)] {
        let size = Vec3::new(2.0 * HALF + 2.0, 2.4, 0.6);
        push_prop(&mut props, MeshId::Box, at * (HALF + 0.3), yaw * std::f32::consts::FRAC_PI_2, size, wall, None, false);
        if let Some(p) = props.last_mut() {
            p.radius = HALF + 2.0;
        }
    }
    // Blocks in front of the crates, to see piles against something solid
    for (x, z, w, h) in [(-9.0, 20.0, 3.0, 1.6), (9.0, 14.0, 2.0, 2.4), (-6.0, 31.0, 5.0, 1.0)] {
        block(&mut props, Vec2::new(x, z), Vec3::new(w, h, 2.0), [0.60, 0.42, 0.20, 1.0]);
    }
    // RAGDOLLS: stairs up to a landing, and a wall to fly against
    let (first, steps, size) = STAIRS;
    for k in 0..=steps {
        let long = if k < steps { size.x } else { LANDING };
        let x = first.x + k as f32 * size.x + long * 0.5;
        let tint = if k % 2 == 0 { 0.62 } else { 0.54 };
        block(&mut props, Vec2::new(x, first.y), Vec3::new(long, (k + 1).min(steps) as f32 * size.y, size.z), [tint, tint, tint * 1.04, 1.0]);
    }
    block(&mut props, first - Vec2::new(18.0, 0.0), Vec3::new(0.5, 3.0, 12.0), [0.60, 0.42, 0.20, 1.0]);
    for desk in 0..DESKS {
        block(&mut props, desk_at(desk), Vec3::new(DESK_WIDTH, desk_height(desk), DESK_DEPTH), [0.13, 0.15, 0.18, 1.0]);
    }
    World::finalize(props, HALF, MapId::PhysicsLab, [1.0; 4])
}
