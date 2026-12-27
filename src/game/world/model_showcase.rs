//! MODEL SHOWCASE (`MapId::ModelShowcase`): 48×48 m studio showroom with a central hero
//! turntable, 3-point photography lighting, 8 dedicated bays for hero GLB assets hot-reloaded
//! from `assets/studio/`, and a south comparison bay with the game's procedural models.

use glam::{Quat, Vec2, Vec3};

use super::city::push_raw;
use super::{NeonSign, SpillLight, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use wiel_engine::math::Aabb;

pub const ARENA: f32 = 24.0;
pub const START: Vec2 = Vec2::new(0.0, 7.5);
pub const HERO_POS: Vec3 = Vec3::new(0.0, 0.24, 0.0);
pub const COMPARE_OFFICER_POS: Vec3 = Vec3::new(-9.0, 0.16, 16.0);

fn plinth(props: &mut Vec<StaticProp>, pos: Vec3, size: Vec3, tint: [f32; 4], solid: bool) {
    let half = size * 0.5;
    let center = Vec3::new(pos.x, pos.y + half.y, pos.z);
    let aabb = solid.then_some(Aabb {
        min: Vec3::new(pos.x - half.x, pos.y, pos.z - half.z),
        max: Vec3::new(pos.x + half.x, pos.y + size.y, pos.z + half.z),
    });
    push_raw(
        props,
        MeshId::Box,
        center,
        Quat::IDENTITY,
        size,
        tint,
        aabb,
        solid,
        size.length() * 0.5 + 0.5,
        center,
    );
}

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(96);
    let mut signs: Vec<NeonSign> = Vec::new();
    let mut spill_lights: Vec<SpillLight> = Vec::new();

    // 48×48 m perimeter low studio walls
    let wall = [0.20, 0.23, 0.27, 1.0];
    for (at, size) in [
        (Vec3::new(0.0, 0.0, -ARENA - 0.3), Vec3::new(ARENA * 2.0 + 1.2, 2.8, 0.6)),
        (Vec3::new(0.0, 0.0, ARENA + 0.3), Vec3::new(ARENA * 2.0 + 1.2, 2.8, 0.6)),
        (Vec3::new(-ARENA - 0.3, 0.0, 0.0), Vec3::new(0.6, 2.8, ARENA * 2.0 + 1.2)),
        (Vec3::new(ARENA + 0.3, 0.0, 0.0), Vec3::new(0.6, 2.8, ARENA * 2.0 + 1.2)),
    ] {
        plinth(&mut props, at, size, wall, false);
        if let Some(p) = props.last_mut() {
            p.radius = ARENA + 2.0;
        }
    }

    // Center Hero Turntable (0, 0): 5×5 m dark slate plinth + amber accent rim + 3-point rig
    plinth(&mut props, Vec3::new(0.0, 0.0, 0.0), Vec3::new(5.0, 0.24, 5.0), [0.14, 0.17, 0.21, 1.0], false);
    plinth(&mut props, Vec3::new(0.0, 0.0, 0.0), Vec3::new(5.5, 0.10, 5.5), [0.85, 0.58, 0.18, 1.0], false);
    spill_lights.push(SpillLight {
        pos: Vec3::new(-3.4, 3.8, 3.8),
        color: [1.0, 0.96, 0.90],
        radius: 16.0,
        intensity: 2.8,
    });
    spill_lights.push(SpillLight {
        pos: Vec3::new(3.8, 3.0, -3.6),
        color: [0.28, 0.78, 1.0],
        radius: 16.0,
        intensity: 2.5,
    });
    spill_lights.push(SpillLight {
        pos: Vec3::new(-3.6, 2.4, -3.4),
        color: [1.0, 0.62, 0.26],
        radius: 14.0,
        intensity: 1.9,
    });

    // North Row (z = -9.5): 3 bays for lapd_officer_f, us_sheriff_m, brown_horse
    for x in [-6.0_f32, 0.0, 6.0] {
        plinth(&mut props, Vec3::new(x, 0.0, -9.5), Vec3::new(3.2, 0.18, 3.2), [0.20, 0.23, 0.27, 1.0], false);
    }
    plinth(&mut props, Vec3::new(0.0, 0.0, -13.2), Vec3::new(24.0, 4.0, 0.5), [0.12, 0.15, 0.19, 1.0], true);
    for (x, a, b, phase) in [
        (-6.0, [0.12, 0.84, 1.0], [0.26, 0.94, 0.68], 0.0),
        (0.0, [1.0, 0.66, 0.18], [1.0, 0.34, 0.52], 0.33),
        (6.0, [0.34, 0.92, 0.60], [0.16, 0.76, 1.0], 0.66),
    ] {
        let pos = Vec3::new(x, 1.2, -12.88);
        let idx = push_raw(
            &mut props,
            MeshId::Billboard,
            pos,
            Quat::IDENTITY,
            Vec3::new(5.2, 2.0, 1.0),
            [a[0], a[1], a[2], 1.0],
            None,
            false,
            4.5,
            pos + Vec3::Y,
        );
        props[idx].dynamic = true;
        signs.push(NeonSign { prop: idx, colors: [a, b], rate: 0.16, phase });
    }
    spill_lights.push(SpillLight {
        pos: Vec3::new(0.0, 4.0, -8.5),
        color: [0.92, 0.96, 1.0],
        radius: 18.0,
        intensity: 2.4,
    });

    // East Wing (x = +15.0): lapd_cruiser (6×3.2 m) & uh1_huey (14×6.5 m helipad)
    plinth(&mut props, Vec3::new(15.0, 0.0, -5.0), Vec3::new(3.4, 0.16, 6.2), [0.22, 0.25, 0.29, 1.0], false);
    plinth(&mut props, Vec3::new(15.0, 0.0, 7.5), Vec3::new(6.8, 0.16, 14.2), [0.20, 0.24, 0.26, 1.0], false);
    spill_lights.push(SpillLight {
        pos: Vec3::new(13.5, 5.2, 1.5),
        color: [0.94, 0.97, 1.0],
        radius: 24.0,
        intensity: 2.6,
    });

    // West Wing (x = -12.0): 3 waist-high firearm pedestals (revolver, desert_eagle, shotgun)
    for z in [-4.0_f32, 0.0, 4.0] {
        plinth(&mut props, Vec3::new(-12.0, 0.0, z), Vec3::new(1.2, 1.0, 1.8), [0.19, 0.22, 0.26, 1.0], true);
        plinth(&mut props, Vec3::new(-12.0, 1.0, z), Vec3::new(1.3, 0.05, 1.9), [0.76, 0.54, 0.20, 1.0], false);
    }
    spill_lights.push(SpillLight {
        pos: Vec3::new(-10.5, 3.2, 0.0),
        color: [1.0, 0.94, 0.86],
        radius: 14.0,
        intensity: 2.2,
    });

    // South Comparison Bay (z = +16.0): procedural models side-by-side for A/B comparison
    plinth(&mut props, Vec3::new(0.0, 0.0, 16.0), Vec3::new(26.0, 0.16, 7.2), [0.18, 0.20, 0.24, 1.0], false);
    // Procedural PoliceCar
    let car_pos = Vec3::new(-3.2, 0.16, 16.0);
    push_raw(
        &mut props,
        MeshId::PoliceCar,
        car_pos,
        Quat::from_rotation_y(std::f32::consts::PI),
        Vec3::ONE,
        [1.0; 4],
        None,
        false,
        3.5,
        car_pos + Vec3::Y,
    );
    // Procedural Helicopter
    let heli_pos = Vec3::new(6.8, 0.16, 16.0);
    push_raw(
        &mut props,
        MeshId::Helicopter,
        heli_pos,
        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        Vec3::ONE,
        [1.0; 4],
        None,
        false,
        8.5,
        heli_pos + Vec3::Y * 2.0,
    );
    // Procedural Firearms on small comparison pedestals
    for (x, mesh, scale) in [
        (-12.2, MeshId::WeaponRevolver, 2.4),
        (-10.8, MeshId::WeaponPistolFine, 2.4),
        (-6.2, MeshId::WeaponShotgun, 1.8),
    ] {
        plinth(&mut props, Vec3::new(x, 0.16, 14.0), Vec3::new(0.8, 0.88, 0.8), [0.24, 0.26, 0.30, 1.0], true);
        let wp = Vec3::new(x, 1.12, 14.0);
        push_raw(
            &mut props,
            mesh,
            wp,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::splat(scale),
            [1.0; 4],
            None,
            false,
            1.4,
            wp,
        );
    }
    spill_lights.push(SpillLight {
        pos: Vec3::new(0.0, 4.4, 15.0),
        color: [0.92, 0.95, 1.0],
        radius: 22.0,
        intensity: 2.3,
    });

    let mut world = World::finalize(props, ARENA, MapId::ModelShowcase, [1.0; 4]);
    world.signs = signs;
    world.spill_lights = spill_lights;
    world
}
