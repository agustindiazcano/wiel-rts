//! The Devonian shelf, its limestone ledges and colonies of benthic animals.

use glam::{Quat, Vec2, Vec3};
use rand::{rngs::StdRng, Rng, SeedableRng};

use super::{push_visual, World};
use crate::game::{
    ids::{MapId, MeshId},
    models::devonian::height,
};

pub const ARENA: f32 = 67.0;
pub const START: Vec3 = Vec3::new(0.0, -5.5, -18.0);
pub const SITES: [(Vec2, &str); 3] = [
    (Vec2::new(-14.0, -1.0), "CORAL SHELF"),
    (Vec2::new(19.0, 19.0), "CRINOID GARDEN"),
    (Vec2::new(1.0, 47.0), "AMMONOID CHANNEL"),
];

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xDE_70_41_A1);
    let mut props = Vec::with_capacity(370);
    push_visual(
        &mut props,
        MeshId::DevonianSurface,
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
        [1.0; 4],
    );
    props[0].radius = 200.0;
    for (site, coral, count, spread) in [
        (SITES[0].0, true, 82, 13.0),
        (SITES[1].0, false, 44, 12.0),
        (SITES[2].0 + Vec2::new(13.0, 3.0), false, 28, 14.0),
        (Vec2::new(13.0, -10.0), true, 41, 13.0),
        (Vec2::new(-30.0, 24.0), true, 56, 22.0),
    ] {
        for i in 0..count {
            let a = rng.gen_range(0.0..std::f32::consts::TAU);
            let r = rng.gen_range(0.04_f32..1.0).sqrt() * spread;
            let p = site + Vec2::new(a.cos(), a.sin()) * r;
            let h = height(p.x, p.y);
            let is_rock = i % 4 == 0;
            let mesh = if is_rock {
                MeshId::RockSlab
            } else if coral && i % 3 != 0 {
                MeshId::DevonianCoral
            } else {
                MeshId::DevonianSponge
            };
            let size = if is_rock {
                rng.gen_range(0.48..2.35)
            } else {
                rng.gen_range(0.35..1.13)
            };
            let scale = Vec3::new(
                size,
                size * rng.gen_range(0.42..0.86),
                size * rng.gen_range(0.77..1.26),
            );
            let tint = match i % 5 {
                0 => [0.91, 0.80, 0.92, 1.0],
                1 => [0.73, 0.88, 0.79, 1.0],
                _ => [1.0; 4],
            };
            push_visual(
                &mut props,
                mesh,
                Vec3::new(p.x, h - 0.12, p.y),
                Quat::from_rotation_y(a),
                scale,
                tint,
            );
            props.last_mut().unwrap().radius = 2.6 * size;
        }
    }
    for i in 0..83 {
        let x = rng.gen_range(-64.0..64.0);
        let z = rng.gen_range(-59.0..63.0);
        let size = rng.gen_range(0.25..0.92);
        let mesh = if i % 4 == 0 {
            MeshId::DevonianCoral
        } else {
            MeshId::RockPile
        };
        push_visual(
            &mut props,
            mesh,
            Vec3::new(x, height(x, z) - 0.11, z),
            Quat::from_rotation_y(i as f32 * 0.85),
            Vec3::new(size, size * 0.62, size),
            [0.91, 0.94, 0.89, 1.0],
        );
    }
    World::finalize(props, ARENA, MapId::Devonian, [1.0; 4])
}
