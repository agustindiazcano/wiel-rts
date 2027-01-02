//! ANIMATION LAB (`MapId::AnimLab`): bright studio courtyard for testing procedural animations,
//! spring-physics secondary motion (coat tails, whip antenna, ponytail, straps), all 11 human
//! outfits and GPU-rigged creatures side by side.

use glam::{Quat, Vec2, Vec3};

use super::city::push_raw;
use super::{NeonSign, SpillLight, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use wiel_engine::math::Aabb;

pub const ARENA: f32 = 44.0;
pub const START: Vec2 = Vec2::new(0.0, 6.2);
pub const HERO_POS: Vec3 = Vec3::new(0.0, 0.24, 0.0);

fn plinth(props: &mut Vec<StaticProp>, pos: Vec3, size: Vec3, tint: [f32; 4], solid: bool) {
    let half = size * 0.5;
    let center = Vec3::new(pos.x, pos.y + half.y, pos.z);
    let aabb = solid.then_some(Aabb {
        min: Vec3::new(pos.x - half.x, pos.y, pos.z - half.z),
        max: Vec3::new(pos.x + half.x, pos.y + size.y, pos.z + half.z),
    });
    push_raw(props, MeshId::Box, center, Quat::IDENTITY, size, tint, aabb, solid, size.length() * 0.5 + 0.5, center);
}

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(96);
    let mut signs: Vec<NeonSign> = Vec::new();
    let mut spill_lights: Vec<SpillLight> = Vec::new();

    // Perimeter low studio walls
    let wall = [0.24, 0.27, 0.31, 1.0];
    for (at, size) in [
        (Vec3::new(0.0, 0.0, -ARENA - 0.3), Vec3::new(ARENA * 2.0 + 1.2, 2.6, 0.6)),
        (Vec3::new(0.0, 0.0, ARENA + 0.3), Vec3::new(ARENA * 2.0 + 1.2, 2.6, 0.6)),
        (Vec3::new(-ARENA - 0.3, 0.0, 0.0), Vec3::new(0.6, 2.6, ARENA * 2.0 + 1.2)),
        (Vec3::new(ARENA + 0.3, 0.0, 0.0), Vec3::new(0.6, 2.6, ARENA * 2.0 + 1.2)),
    ] {
        plinth(&mut props, at, size, wall, false);
        if let Some(p) = props.last_mut() {
            p.radius = ARENA + 2.0;
        }
    }

    // Center Hero Turntable Stage (0, 0) + 3-point photography studio lighting
    plinth(&mut props, Vec3::new(0.0, 0.0, 0.0), Vec3::new(3.6, 0.24, 3.6), [0.16, 0.19, 0.23, 1.0], false);
    plinth(&mut props, Vec3::new(0.0, 0.0, 0.0), Vec3::new(4.1, 0.10, 4.1), [0.82, 0.56, 0.18, 1.0], false);
    // Studio key, cool cyan rim & warm amber fill around hero turntable
    spill_lights.push(SpillLight { pos: Vec3::new(-2.8, 3.4, 3.2), color: [1.0, 0.96, 0.90], radius: 14.0, intensity: 2.6 });
    spill_lights.push(SpillLight { pos: Vec3::new(3.2, 2.8, -3.2), color: [0.26, 0.78, 1.0], radius: 14.0, intensity: 2.4 });
    spill_lights.push(SpillLight { pos: Vec3::new(-3.0, 2.2, -3.0), color: [1.0, 0.58, 0.22], radius: 12.0, intensity: 1.8 });

    // North Animation Runway: 12 plinths (z = -9.5, x = -16.5..+16.5)
    for k in 0..12 {
        let x = -16.5 + k as f32 * 3.0;
        plinth(&mut props, Vec3::new(x, 0.0, -9.5), Vec3::new(2.1, 0.18, 2.1), [0.22, 0.25, 0.29, 1.0], false);
    }
    // Backdrop wall & neon studio strip behind the North Runway
    plinth(&mut props, Vec3::new(0.0, 0.0, -13.2), Vec3::new(38.0, 4.2, 0.6), [0.14, 0.16, 0.20, 1.0], true);
    for (x, a, b, phase) in [
        (-10.0, [0.10, 0.86, 1.0], [0.25, 0.95, 0.65], 0.0),
        (0.0, [1.0, 0.62, 0.14], [1.0, 0.24, 0.58], 0.33),
        (10.0, [0.32, 0.96, 0.55], [0.12, 0.78, 1.0], 0.66),
    ] {
        let pos = Vec3::new(x, 1.1, -12.82);
        let idx = push_raw(
            &mut props,
            MeshId::Billboard,
            pos,
            Quat::IDENTITY,
            Vec3::new(6.8, 2.4, 1.0),
            [a[0], a[1], a[2], 1.0],
            None,
            false,
            5.0,
            pos + Vec3::Y * 1.2,
        );
        props[idx].dynamic = true;
        signs.push(NeonSign { prop: idx, colors: [a, b], rate: 0.18, phase });
    }
    spill_lights.push(SpillLight { pos: Vec3::new(-10.0, 3.8, -8.5), color: [0.85, 0.94, 1.0], radius: 18.0, intensity: 2.2 });
    spill_lights.push(SpillLight { pos: Vec3::new(10.0, 3.8, -8.5), color: [1.0, 0.90, 0.78], radius: 18.0, intensity: 2.2 });

    // West Wing: 11 Character Outfit pads (x = -15.5, z = -4.5..+15.5)
    for k in 0..11 {
        let z = -4.5 + k as f32 * 2.0;
        plinth(&mut props, Vec3::new(-15.5, 0.0, z), Vec3::new(1.7, 0.14, 1.6), [0.24, 0.27, 0.30, 1.0], false);
    }
    spill_lights.push(SpillLight { pos: Vec3::new(-12.5, 3.5, 5.5), color: [0.95, 0.96, 1.0], radius: 22.0, intensity: 2.4 });

    // East Wing: 12 GPU-Animated Creature pads (2 rows at x = +14.5 & +19.5)
    for k in 0..12 {
        let x = if k < 6 { 14.5 } else { 19.5 };
        let z = -4.0 + (k % 6) as f32 * 3.6;
        plinth(&mut props, Vec3::new(x, 0.0, z), Vec3::new(2.6, 0.14, 2.6), [0.25, 0.23, 0.24, 1.0], false);
    }
    // Straight contact-comparison tracks. The stripe pairs distinguish old/IK lanes
    // with a narrow raised marker outside the footprints (no coplanar surfaces).
    for k in 0..4 {
        let x = 25.0 + k as f32 * 5.0;
        for (off, tint) in [(-1.15, [0.36, 0.14, 0.10, 1.0]), (1.15, [0.12, 0.32, 0.20, 1.0])] {
            plinth(&mut props, Vec3::new(x + off * 1.85, 0.0, 16.0), Vec3::new(0.20, 0.025, if k == 3 { 27.0 } else { 19.0 }), tint, false);
        }
    }
    spill_lights.push(SpillLight { pos: Vec3::new(16.5, 4.2, 5.0), color: [0.92, 1.0, 0.90], radius: 24.0, intensity: 2.4 });

    let mut world = World::finalize(props, ARENA, MapId::AnimLab, [1.0; 4]);
    world.signs = signs;
    world.spill_lights = spill_lights;
    world
}
