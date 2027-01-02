//! The Devonian shelf, its limestone ledges, coastal islets and colonies of benthic animals.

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

fn slope_normal(x: f32, z: f32) -> Vec3 {
    Vec3::new(
        height(x - 0.6, z) - height(x + 0.6, z),
        1.2,
        height(x, z - 0.6) - height(x, z + 0.6),
    )
    .normalize()
}

/// Minimum seabed height across a prop's footprint so slabs never float on steep ridges.
fn grounded_y(x: f32, z: f32, radius: f32) -> f32 {
    let mut low = height(x, z);
    for (dx, dz) in [(radius, 0.0), (-radius, 0.0), (0.0, radius), (0.0, -radius)] {
        low = low.min(height(x + dx, z + dz));
    }
    low
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xDE_70_41_A1);
    let mut props = Vec::with_capacity(480);

    // Underside of the ocean surface (visible when the camera is underwater, y < 0).
    push_visual(
        &mut props,
        MeshId::DevonianSurface,
        Vec3::new(0.0, -0.01, 0.0),
        Quat::IDENTITY,
        Vec3::ONE,
        [1.0; 4],
    );
    props[0].radius = 220.0;

    // Top-facing sunlit ocean surface (visible when the camera rises above the water, y >= 0).
    push_visual(
        &mut props,
        MeshId::WaterLabSea,
        Vec3::new(0.0, 0.01, 0.0),
        Quat::IDENTITY,
        Vec3::ONE,
        [1.0; 4],
    );
    props[1].radius = 900.0;

    for (site, coral, count, spread) in [
        (SITES[0].0, true, 88, 14.0),
        (SITES[1].0, false, 48, 12.5),
        (SITES[2].0 + Vec2::new(13.0, 3.0), false, 30, 14.0),
        (Vec2::new(13.0, -10.0), true, 44, 13.5),
        (Vec2::new(-30.0, 24.0), true, 60, 22.0),
    ] {
        for i in 0..count {
            let a = rng.gen_range(0.0..std::f32::consts::TAU);
            let r = rng.gen_range(0.04_f32..1.0).sqrt() * spread;
            let p = site + Vec2::new(a.cos(), a.sin()) * r;
            let is_rock = i % 5 == 0;
            let mesh = if is_rock {
                MeshId::RockPile
            } else if coral && i % 3 != 0 {
                MeshId::DevonianCoral
            } else {
                MeshId::DevonianSponge
            };
            let size = if is_rock {
                rng.gen_range(0.55..1.95)
            } else {
                rng.gen_range(0.45..1.32)
            };
            let scale = Vec3::new(
                size,
                size * rng.gen_range(0.48..0.95),
                size * rng.gen_range(0.80..1.25),
            );
            // Rich Devonian reef tints: warm terracotta, rose-coral, golden-amber, sea-plum
            let tint = if is_rock {
                [0.86, 0.82, 0.72, 1.0]
            } else {
                match i % 6 {
                    0 => [1.08, 0.86, 0.82, 1.0],
                    1 => [1.06, 0.94, 0.74, 1.0],
                    2 => [0.96, 0.78, 0.94, 1.0],
                    3 => [1.04, 0.76, 0.68, 1.0],
                    4 => [0.84, 0.98, 0.86, 1.0],
                    _ => [1.0, 0.96, 0.90, 1.0],
                }
            };
            let base_y = grounded_y(p.x, p.y, size * 0.65) - if is_rock { 0.28 * scale.y } else { 0.14 };
            let nrm = slope_normal(p.x, p.y);
            let tilt = if is_rock {
                Quat::from_rotation_arc(Vec3::Y, nrm)
            } else {
                Quat::IDENTITY.slerp(Quat::from_rotation_arc(Vec3::Y, nrm), 0.35)
            };
            push_visual(
                &mut props,
                mesh,
                Vec3::new(p.x, base_y, p.y),
                tilt * Quat::from_rotation_y(a),
                scale,
                tint,
            );
            props.last_mut().unwrap().radius = 2.6 * size;
        }
    }

    for i in 0..76 {
        let x = rng.gen_range(-64.0..64.0);
        let z = rng.gen_range(-59.0..63.0);
        let size = rng.gen_range(0.32..1.05);
        let mesh = if i % 3 == 0 {
            MeshId::DevonianCoral
        } else {
            MeshId::RockPile
        };
        let y = grounded_y(x, z, size * 0.6) - 0.18;
        let tilt = Quat::from_rotation_arc(Vec3::Y, slope_normal(x, z));
        push_visual(
            &mut props,
            mesh,
            Vec3::new(x, y, z),
            tilt * Quat::from_rotation_y(i as f32 * 0.85),
            Vec3::new(size, size * 0.68, size),
            if i % 3 == 0 {
                [1.04, 0.88, 0.80, 1.0]
            } else {
                [0.86, 0.84, 0.75, 1.0]
            },
        );
    }

    // Above-water Devonian coastal flora & craggy boulders on the outer limestone islets.
    for i in 0..90 {
        let a = rng.gen_range(0.0..std::f32::consts::TAU);
        let r = rng.gen_range(76.0..104.0);
        let x = a.cos() * r;
        let z = a.sin() * r;
        let y = height(x, z);
        if y < 0.85 {
            continue;
        }
        let size = rng.gen_range(0.9..2.4);
        let mesh = if i % 3 == 0 {
            MeshId::Fern
        } else {
            MeshId::RockPile
        };
        let tint = if i % 3 == 0 {
            [0.56, 0.72, 0.38, 1.0]
        } else {
            [0.72, 0.56, 0.44, 1.0]
        };
        push_visual(
            &mut props,
            mesh,
            Vec3::new(x, y - 0.15, z),
            Quat::from_rotation_y(a + i as f32),
            Vec3::new(size, size * rng.gen_range(0.75..1.35), size),
            tint,
        );
        props.last_mut().unwrap().radius = 3.2 * size;
    }

    World::finalize(props, ARENA, MapId::Devonian, [1.0; 4])
}
