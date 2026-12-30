//! XENOMORPH PRIME:
//! - Orbital Sulaco launch bay high above (for "The Drop Ship - Aliens" cinematic)
//! - Forward LZ Alpha at -Z (LandingPad, UD-4L Dropship, M577 APC, pulsing LZ beacons)
//! - Hadley's Hope Colony Operations Complex in the center ("The Marines Make Entry - Aliens"):
//!   enterable industrial Operations/Medlab hall with auto-hiding roof, lab consoles, colonists'
//!   last-stand barricades, blinking emergency beacons, habitats, atmosphere processor columns,
//!   pipe racks, storage tanks, and creeping xenomorph resin
//! - Colossal Xenomorph Hive Citadel to the north (+Z) with Rib Arches, Hive Towers, Hive Mouth,
//!   Ovomorph egg hatcheries, Facehuggers, and the Xenomorph Queen.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::game::ids::{MapId, MeshId};
use crate::game::models::refinery::{HALL, HALL_H, WALL, WALLS};
use crate::game::models::terrain_height;
use crate::game::models::xenoprime::{COLONY_HALL, HIVE_CENTER, LZ_PAD};
use crate::game::world::{Burn, Fire, Siren, SirenKind, SpillLight, StaticProp, World};
use wiel_engine::math::{Aabb, Transform};
use wiel_engine::types::InstanceRaw;

/// Orbital Sulaco launch bay position (used during the opening dropship sequence).
pub const HANGAR_AT: Vec3 = Vec3::new(0.0, 1200.0, -520.0);
/// Forward LZ pad center (dropship nose faces -Z, rear ramp opens toward +Z / the Colony Complex).
pub const PAD: Vec2 = LZ_PAD;
pub const PAD_YAW: f32 = PI;
/// Where the rear ramp meets the ground when landed.
pub const RAMP: Vec2 = Vec2::new(LZ_PAD.x, LZ_PAD.y + 8.2);
/// Where the armored APC deploys beside the dropship ramp, pointed toward the Colony Complex gate.
pub const APC_AT: Vec2 = Vec2::new(LZ_PAD.x + 9.2, LZ_PAD.y + 9.4);

const ARENA: f32 = 68.0;

/// Whether `p` is inside the Colony Operations Hall.
pub fn inside_colony(p: Vec2) -> bool {
    let d = (p - COLONY_HALL).abs();
    d.x < HALL.0 && d.y < HALL.1
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x9E40_A11E_1986);
    let mut props = Vec::with_capacity(520);

    let push_ground = |props: &mut Vec<StaticProp>, mesh: MeshId, p: Vec2, yaw: f32, scale: Vec3, color: [f32; 4], solid: Option<Vec3>, blocks: bool| {
        let y = terrain_height(p.x, p.y);
        let pos = Vec3::new(p.x, y, p.y);
        let rot = Quat::from_rotation_y(yaw);
        let model = Mat4::from_scale_rotation_translation(scale, rot, pos);
        let collider = solid.map(|s| {
            let hx = (s.x * yaw.cos().abs() + s.z * yaw.sin().abs()) * 0.5;
            let hz = (s.x * yaw.sin().abs() + s.z * yaw.cos().abs()) * 0.5;
            Aabb { min: Vec3::new(pos.x - hx, y, pos.z - hz), max: Vec3::new(pos.x + hx, y + s.y, pos.z + hz) }
        });
        let radius = solid.map_or(scale.max_element() * 3.0, |s| s.length() * 0.65).max(1.5);
        let center = pos + Vec3::Y * (solid.map_or(scale.y, |s| s.y * 0.5));
        props.push(StaticProp {
            mesh,
            transform: Transform { position: pos, rotation: rot, scale },
            color,
            instance: InstanceRaw::new(model, color),
            center,
            radius,
            collider,
            footprint: solid,
            blocks_bullets: blocks,
            dynamic: false,
        });
    };

    let push_wall_block = |props: &mut Vec<StaticProp>, p: Vec2, size: Vec3| {
        let y = terrain_height(p.x, p.y);
        let half = Vec3::new(size.x * 0.5, 0.0, size.z * 0.5);
        let c = Vec3::new(p.x, y, p.y);
        props.push(StaticProp {
            mesh: MeshId::Box,
            transform: Transform { position: c, rotation: Quat::IDENTITY, scale: Vec3::ZERO },
            color: [1.0; 4],
            instance: InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::ZERO, Quat::IDENTITY, c), [1.0; 4]),
            center: c,
            radius: 0.0,
            collider: Some(Aabb { min: c - half, max: c + half + Vec3::Y * size.y }),
            footprint: Some(size),
            blocks_bullets: true,
            dynamic: false,
        });
    };

    // 1. Orbital Sulaco launch hangar (high above, used during the drop bay sequence).
    {
        let model = Mat4::from_translation(HANGAR_AT);
        props.push(StaticProp {
            mesh: MeshId::Hangar,
            transform: Transform { position: HANGAR_AT, rotation: Quat::IDENTITY, scale: Vec3::ONE },
            color: [0.85, 0.90, 0.96, 1.0],
            instance: InstanceRaw::new(model, [0.85, 0.90, 0.96, 1.0]),
            center: HANGAR_AT + Vec3::new(0.0, 7.0, 0.0),
            radius: 42.0,
            collider: None,
            footprint: None,
            blocks_bullets: false,
            dynamic: false,
        });
    }

    // 2. Forward LZ Alpha: LandingPad + Dropship collider (visual ship rendered by `XenoDrop`).
    push_ground(&mut props, MeshId::LandingPad, PAD, 0.0, Vec3::ONE, [0.86, 0.90, 0.92, 1.0], None, false);
    {
        let base_y = terrain_height(PAD.x, PAD.y);
        let pos = Vec3::new(PAD.x, base_y, PAD.y);
        let rotation = Quat::from_rotation_y(PAD_YAW);
        let model = Mat4::from_rotation_translation(rotation, pos);
        let collider = Aabb {
            min: Vec3::new(pos.x - 5.6, base_y, pos.z - 7.6),
            max: Vec3::new(pos.x + 5.6, base_y + 4.6, pos.z + 4.6),
        };
        props.push(StaticProp {
            mesh: MeshId::Dropship,
            transform: Transform { position: pos, rotation, scale: Vec3::ONE },
            color: [0.76, 0.82, 0.84, 1.0],
            instance: InstanceRaw::new(model, [0.76, 0.82, 0.84, 1.0]),
            center: pos + Vec3::new(0.0, 2.5, -1.3),
            radius: 9.5,
            collider: Some(collider),
            footprint: None,
            blocks_bullets: true,
            dynamic: false,
        });
    }
    // LZ perimeter beacons & tactical drop crates.
    for (off, yaw) in [
        (Vec2::new(-6.4, 8.2), 0.25_f32),
        (Vec2::new(-7.2, 6.4), -0.30),
        (Vec2::new(-4.8, 13.0), 0.12),
    ] {
        push_ground(&mut props, MeshId::Crate, PAD + off, yaw, Vec3::ONE, [0.60, 0.68, 0.66, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }
    for off in [Vec2::new(-10.2, -5.0), Vec2::new(10.2, -5.0), Vec2::new(-10.2, 8.0), Vec2::new(10.2, 8.0)] {
        push_ground(&mut props, MeshId::Beacon, PAD + off, 0.0, Vec3::splat(0.95), [0.85, 0.90, 0.92, 1.0], Some(Vec3::new(0.7, 2.2, 0.7)), false);
    }

    // 3. HADLEY'S HOPE COLONY OPERATIONS COMPLEX ("The Marines Make Entry - Aliens")
    //    Enterable 40x28m industrial hall facing south (-Z) toward LZ Alpha, with auto-hiding roof!
    let h = COLONY_HALL;
    push_ground(&mut props, MeshId::HallBase, h, 0.0, Vec3::ONE, [0.84, 0.88, 0.92, 1.0], None, false);
    let roof_idx = props.len();
    push_ground(&mut props, MeshId::HallTop, h, 0.0, Vec3::ONE, [0.80, 0.85, 0.90, 1.0], None, false);
    // Exact perimeter wall colliders (leaves the 7.2m south main entry gate & 3.6m east breach door open!).
    for [x0, z0, x1, z1] in WALLS {
        push_wall_block(
            &mut props,
            h + Vec2::new(x0 + x1, z0 + z1) * 0.5,
            Vec3::new((x1 - x0).max(WALL), HALL_H, (z1 - z0).max(WALL)),
        );
    }
    // Inside Operations & Medlab: specimen consoles, emergency cargo stacks, and colonists' last-stand barricades!
    for &(x, z, yaw) in &[
        (-13.5f32, -5.5f32, 0.0f32),
        (-9.5, -5.5, 0.0),
        (-13.5, 1.5, 0.0),
        (12.5, -6.0, PI),
        (12.5, 2.0, PI),
        (-4.5, 8.8, 0.0),
        (4.5, 8.8, 0.0),
    ] {
        push_ground(&mut props, MeshId::LabStation, h + Vec2::new(x, z), yaw, Vec3::ONE, [0.82, 0.92, 0.96, 1.0], Some(Vec3::new(2.4, 1.1, 0.9)), true);
    }
    for &(x, z, yaw, tint) in &[
        (-15.5f32, -10.5f32, 0.0f32, [0.34f32, 0.48, 0.62, 1.0]),
        (15.5, -10.5, 0.0, [0.58, 0.42, 0.28, 1.0]),
        (-16.0, 9.5, 0.0, [0.38, 0.52, 0.46, 1.0]),
        (15.5, 9.5, 0.0, [0.52, 0.34, 0.30, 1.0]),
        (-7.8, 3.0, 0.25, [0.46, 0.50, 0.54, 1.0]),
        (8.0, -1.5, -0.20, [0.42, 0.48, 0.52, 1.0]),
    ] {
        push_ground(&mut props, MeshId::Container, h + Vec2::new(x, z), yaw, Vec3::ONE, tint, Some(Vec3::new(6.1, 2.6, 2.44)), true);
    }
    // Overturned tactical barricades inside the Operations corridor (just like the Marines sweeping Hadley's Hope!).
    for &(x, z, yaw) in &[
        (-4.5f32, -8.5f32, 0.28f32),
        (4.8, -8.0, -0.22),
        (-3.2, 2.5, 0.15),
        (3.6, 3.8, -0.18),
    ] {
        push_ground(&mut props, MeshId::Sandbag, h + Vec2::new(x, z), yaw, Vec3::ONE, [0.72, 0.74, 0.70, 1.0], Some(Vec3::new(2.3, 1.0, 0.82)), false);
        push_ground(&mut props, MeshId::Crate, h + Vec2::new(x + 2.0 * x.signum(), z + 0.8), yaw, Vec3::ONE, [0.68, 0.72, 0.68, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }
    // Creeping Xenomorph resin, Ovomorph eggs & Facehuggers already infesting the far rear corners of Operations!
    for &(x, z, yaw) in &[(-11.0f32, 11.2f32, 0.2f32), (10.5, 11.4, -0.25), (0.0, 12.2, 0.0)] {
        push_ground(&mut props, MeshId::ResinWall, h + Vec2::new(x, z), yaw, Vec3::new(0.95, 1.0, 1.0), [0.42, 0.54, 0.56, 1.0], Some(Vec3::new(3.8, 2.4, 0.72)), true);
    }
    for &(x, z) in &[(-8.5f32, 10.0f32), (-7.0, 11.2), (8.2, 10.2), (6.8, 11.5), (1.8, 10.8), (-1.6, 11.0)] {
        push_ground(&mut props, MeshId::XenoPrimeEgg, h + Vec2::new(x, z), rng.gen_range(0.0..TAU), Vec3::splat(0.95), [0.95, 0.98, 0.94, 1.0], Some(Vec3::new(0.8, 1.0, 0.8)), false);
    }
    push_ground(&mut props, MeshId::XenoPrimeFacehugger, h + Vec2::new(-5.8, 9.5), 0.7, Vec3::ONE, [1.0, 0.98, 0.92, 1.0], None, false);
    push_ground(&mut props, MeshId::XenoPrimeFacehugger, h + Vec2::new(5.6, 9.2), -1.1, Vec3::ONE, [1.0, 0.98, 0.92, 1.0], None, false);

    // 4. Exterior Colony Courtyard & Atmosphere Processor Infrastructure flanking Operations!
    // Colony crew habitats flanking the courtyard between LZ Alpha and Operations.
    for &(x, z, yaw) in &[(-28.0f32, -24.0f32, PI), (28.0, -22.0, PI), (-30.0, -10.0, FRAC_PI_2)] {
        push_ground(&mut props, MeshId::Habitat, Vec2::new(x, z), yaw, Vec3::ONE, [0.84, 0.88, 0.92, 1.0], Some(Vec3::new(12.0, 4.2, 7.0)), true);
    }
    // Towering Atmosphere Processor Columns & Storage Tanks framing the industrial skyline!
    for &(x, z, yaw) in &[(-34.0f32, 6.0f32, 0.0f32), (-38.0, 18.0, 1.6), (34.0, 4.0, 0.8), (38.0, 16.0, 2.4)] {
        push_ground(&mut props, MeshId::Column, Vec2::new(x, z), yaw, Vec3::ONE, [0.82, 0.88, 0.92, 1.0], Some(Vec3::new(4.4, 20.0, 4.4)), true);
    }
    for &(x, z) in &[(-36.0f32, -36.0f32), (36.0, -34.0), (36.0, -8.0)] {
        push_ground(&mut props, MeshId::StorageTank, Vec2::new(x, z), 0.0, Vec3::ONE, [0.84, 0.88, 0.90, 1.0], Some(Vec3::new(9.4, 8.5, 9.4)), true);
    }
    // Industrial flares burning against the storm sky + overhead pipe racks across the access yard.
    for &(x, z) in &[(44.0f32, -24.0f32), (-44.0, 24.0)] {
        push_ground(&mut props, MeshId::Flare, Vec2::new(x, z), 0.0, Vec3::ONE, [0.90, 0.92, 0.94, 1.0], Some(Vec3::new(1.2, 20.0, 1.2)), true);
    }
    for &(x, z, yaw) in &[(-16.0f32, -16.0f32, 0.0f32), (16.0, -16.0, 0.0), (26.0, 16.0, FRAC_PI_2), (-26.0, 16.0, FRAC_PI_2)] {
        push_ground(&mut props, MeshId::PipeRack, Vec2::new(x, z), yaw, Vec3::ONE, [0.86, 0.90, 0.92, 1.0], None, false);
    }
    // Courtyard barriers & floodlight posts framing the Marine entry path to the Operations main gate!
    for &(x, z, yaw) in &[(-7.5f32, -12.0f32, 0.15f32), (7.5, -12.0, -0.15), (-11.5, -16.5, 0.4), (12.0, -17.0, -0.35)] {
        push_ground(&mut props, MeshId::Barrier, Vec2::new(x, z), yaw, Vec3::splat(1.15), [0.88, 0.90, 0.92, 1.0], Some(Vec3::new(2.8, 1.2, 0.8)), false);
    }
    for &(x, z) in &[(-6.2f32, -10.0f32), (6.2, -10.0), (-14.0, -24.0), (14.0, -24.0)] {
        push_ground(&mut props, MeshId::StreetLamp, Vec2::new(x, z), 0.0, Vec3::splat(1.25), [0.85, 0.90, 0.95, 1.0], Some(Vec3::new(0.45, 8.5, 0.45)), false);
    }

    // 5. COLOSSAL XENOMORPH HIVE CITADEL (+Z behind Operations): Rib-Arch avenue, Hive Mouth & Monoliths!
    for z in [30.0f32, 43.0] {
        let s = if z > 38.0 { 1.35 } else { 1.15 };
        push_ground(&mut props, MeshId::RibArch, Vec2::new(0.0, z), 0.0, Vec3::splat(s), [0.52, 0.64, 0.64, 1.0], None, false);
        for side in [-1.0f32, 1.0] {
            push_ground(&mut props, MeshId::AlienHiveSpire, Vec2::new(side * 6.8 * s, z), side * 0.4, Vec3::new(0.95, 1.25, 0.95), [0.46, 0.58, 0.60, 1.0], Some(Vec3::new(1.8, 7.5, 1.8)), true);
        }
    }
    push_ground(&mut props, MeshId::HiveMouth, HIVE_CENTER, 0.0, Vec3::splat(1.38), [0.50, 0.60, 0.62, 1.0], None, false);

    for &(x, z, s) in &[
        (-16.0f32, 54.0f32, 1.28f32),
        (16.0, 54.0, 1.30),
        (-28.0, 44.0, 1.15),
        (28.0, 44.0, 1.18),
        (-38.0, 32.0, 1.08),
        (38.0, 32.0, 1.10),
        (-10.0, 68.0, 1.50),
        (10.0, 68.0, 1.48),
        (0.0, 76.0, 1.78),
    ] {
        push_ground(
            &mut props,
            MeshId::HiveTower,
            Vec2::new(x, z),
            rng.gen_range(0..4) as f32 * FRAC_PI_2,
            Vec3::splat(s),
            [0.44, 0.56, 0.58, 1.0],
            Some(Vec3::new(4.8 * s, 14.0 * s, 4.8 * s)),
            true,
        );
    }

    for &(x, z, yaw) in &[(-24.0f32, 34.0f32, 0.6f32), (24.0, 34.0, -0.6), (-30.0, 24.0, 1.1), (30.0, 24.0, -1.1)] {
        push_ground(&mut props, MeshId::HexComb, Vec2::new(x, z), yaw, Vec3::splat(1.15), [0.46, 0.56, 0.56, 1.0], Some(Vec3::new(4.6, 2.2, 4.6)), true);
    }

    // Ovomorph Egg Hatcheries & Facehugger Nests across the Hive Citadel floor!
    let hatcheries = [
        Vec2::new(-14.0, 32.0),
        Vec2::new(14.5, 33.0),
        Vec2::new(-7.0, 46.0),
        Vec2::new(7.5, 46.5),
        Vec2::new(0.0, 38.0),
        Vec2::new(-24.0, 24.0),
        Vec2::new(25.0, 23.0),
    ];
    for center in hatcheries {
        let count = rng.gen_range(5..=7);
        for k in 0..count {
            let off = Vec2::new(rng.gen_range(-3.0..3.0), rng.gen_range(-3.0..3.0));
            let s = rng.gen_range(0.88..1.20);
            push_ground(
                &mut props,
                MeshId::XenoPrimeEgg,
                center + off,
                rng.gen_range(0.0..TAU),
                Vec3::splat(s),
                [0.95, 0.98, 0.94, 1.0],
                Some(Vec3::new(0.85 * s, 1.05 * s, 0.85 * s)),
                false,
            );
            if k % 3 == 0 {
                let fo = off + Vec2::new(rng.gen_range(-1.2..1.2), rng.gen_range(-1.2..1.2));
                push_ground(&mut props, MeshId::XenoPrimeFacehugger, center + fo, rng.gen_range(0.0..TAU), Vec3::splat(rng.gen_range(0.95..1.18)), [1.0, 0.98, 0.92, 1.0], None, false);
            }
        }
    }

    // Dense outer cathedral ring of giant hive spires framing the alien horizon.
    for i in 0..56 {
        let angle = (i as f32 / 56.0) * TAU + rng.gen_range(-0.04..0.04);
        let dist = rng.gen_range(58.0..70.0);
        let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
        if p.y < -42.0 && p.x.abs() < 28.0 {
            continue;
        }
        let s = rng.gen_range(1.2..2.1);
        let sy = rng.gen_range(1.3..2.5);
        let inside = p.x.abs() < ARENA + 1.5 && p.y.abs() < ARENA + 1.5;
        let collider = inside.then_some(Vec3::new(1.9 * s, 7.5 * sy, 1.9 * s));
        push_ground(&mut props, MeshId::AlienHiveSpire, p, rng.gen_range(0.0..TAU), Vec3::new(s, sy, s), [0.36, 0.48, 0.52, 1.0], collider, collider.is_some());
    }
    for _ in 0..64 {
        let angle = rng.gen_range(0.0..TAU);
        let dist = rng.gen_range(72.0..108.0);
        let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
        if p.y < -52.0 && p.x.abs() < 34.0 {
            continue;
        }
        let s = rng.gen_range(1.8..3.4);
        let sy = rng.gen_range(1.8..3.6);
        push_ground(&mut props, MeshId::AlienHiveSpire, p, rng.gen_range(0.0..TAU), Vec3::new(s, sy, s), [0.28, 0.40, 0.44, 1.0], None, false);
    }

    let mut world = World::finalize(props, ARENA, MapId::XenomorphPrime, [1.0; 4]);
    world.roof = Some(roof_idx);
    world.spawn_points = vec![
        Vec2::new(0.0, 54.0),
        Vec2::new(-22.0, 48.0),
        Vec2::new(22.0, 48.0),
        Vec2::new(-44.0, 22.0),
        Vec2::new(44.0, 22.0),
        Vec2::new(24.0, 6.0), // outside the Operations east breach door!
    ];

    // Atmospheric lighting: cold blue-white colony floodlights, red breach emergency lamps & emerald hive glow!
    let lamp = |p: Vec2, up: f32, color: [f32; 3], radius: f32, intensity: f32| SpillLight {
        pos: Vec3::new(p.x, terrain_height(p.x, p.y) + up, p.y),
        color,
        radius,
        intensity,
    };
    world.spill_lights.extend([
        // Inside Hadley's Hope Colony Operations Hall
        lamp(h + Vec2::new(-10.0, -4.0), 5.2, [0.58, 0.84, 1.0], 20.0, 2.8),
        lamp(h + Vec2::new(10.0, -4.0), 5.2, [0.58, 0.84, 1.0], 20.0, 2.8),
        lamp(h + Vec2::new(0.0, 6.0), 5.2, [0.95, 0.24, 0.16], 18.0, 2.6), // emergency breach glow!
        lamp(h + Vec2::new(0.0, -13.5), 4.6, [0.80, 0.92, 1.0], 20.0, 3.2), // main entry gate floodlight!
        // Courtyard & LZ Alpha lights
        lamp(RAMP + Vec2::new(0.0, 2.0), 3.6, [0.82, 0.94, 1.0], 22.0, 3.0),
        lamp(PAD + Vec2::new(-10.2, 8.0), 2.4, [1.0, 0.42, 0.14], 14.0, 2.2),
        lamp(PAD + Vec2::new(10.2, 8.0), 2.4, [1.0, 0.42, 0.14], 14.0, 2.2),
        // Hive Citadel bioluminescence
        lamp(HIVE_CENTER, 5.5, [0.16, 0.92, 0.62], 32.0, 4.4),
        lamp(Vec2::new(0.0, 38.0), 3.6, [0.14, 0.78, 0.58], 24.0, 2.8),
    ]);

    // Pulsing emergency beacons at LZ Alpha and the Colony Operations main entry gate!
    for (k, p) in [
        PAD + Vec2::new(-10.2, -5.0),
        PAD + Vec2::new(10.2, -5.0),
        PAD + Vec2::new(-10.2, 8.0),
        PAD + Vec2::new(10.2, 8.0),
        h + Vec2::new(-4.8, -14.2),
        h + Vec2::new(4.8, -14.2),
        h + Vec2::new(20.4, 2.6),
    ]
    .into_iter()
    .enumerate()
    {
        world.sirens.push(Siren {
            pos: Vec3::new(p.x, terrain_height(p.x, p.y) + if k < 4 { 2.1 } else { 3.6 }, p.y),
            rot: Quat::IDENTITY,
            kind: if k < 2 { SirenKind::Orange } else { SirenKind::Red },
            phase: k as f32 * 1.1,
        });
    }
    world.alarm = true;

    // Industrial processor steam & eerie alien hive mist rising across the courtyard & hive!
    for &(x, z, size) in &[
        (-12.0f32, -14.0f32, 0.9f32),
        (12.0, -14.0, 0.9),
        (22.0, 6.0, 1.0),
        (-22.0, 12.0, 1.0),
        (0.0, 34.0, 1.3),
        (0.0, 48.0, 1.4),
        (-16.0, 40.0, 1.1),
        (16.0, 40.0, 1.1),
    ] {
        let at = Vec3::new(x, terrain_height(x, z) + 0.25, z);
        world.fires.push(Fire { burn: Burn::Steam, ..Fire::new(at, size) });
    }

    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn xenomorph_prime_lz_colony_and_hive_are_clear() {
        set_ground_profile(GroundProfile::XenoPrime);
        let w = World::generate(MapId::XenomorphPrime);
        assert!(w.props.len() > 160);
        assert!(w.roof.is_some());
        // Ramp foot, APC staging, and Colony Operations front entry gate must be clear!
        assert!(w.resolve_circle(RAMP, 0.45).distance(RAMP) < 1.2);
        assert!(w.resolve_circle(APC_AT, 1.5).distance(APC_AT) < 2.2);
        let gate = COLONY_HALL + Vec2::new(0.0, -HALL.1);
        assert!(w.resolve_circle(gate, 0.5).distance(gate) < 0.5);
        assert!(w.props.iter().any(|p| p.mesh == MeshId::XenoPrimeEgg));
        assert!(w.props.iter().any(|p| p.mesh == MeshId::XenoPrimeFacehugger));
    }
}
