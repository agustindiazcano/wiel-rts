//! REDLINE RIDGE world generation:
//! - Rolling highland hills split by a shallow fordable creek
//! - West Hill Enemy Garrison with enterable multi-storey buildings (`Town`) and fortifications
//! - Central Overlook Hill cabin with crossfire over both flanks
//! - East & North-East Ridge infested with 3 Alien Hive clusters, eggs, spires, and bio-lights

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::town::Town;
use super::{push_prop, SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::redline::{self, HIVES, PADS};
use crate::game::models::town::{Kind, STOREY};
use crate::game::terrain_height;

pub const ARENA: f32 = 68.0;
const WHITE: [f32; 4] = [1.0; 4];
const PI: f32 = std::f32::consts::PI;

/// Player spawn on the southern LZ ridge overlooking the creek.
pub const PLAYER_SPAWN: Vec2 = Vec2::new(-1.5, 42.0);

/// Enemy garrison soldiers: (world x, world z, floor index inside building or 0 on ground, yaw).
const GARRISON: [(f32, f32, u8, f32); 12] = [
    // Inside West Hill Garrison HQ (Flats at -24, -14): ground & upper floor
    (-24.8, -12.6, 0, 0.15),
    (-21.2, -14.4, 0, 0.40),
    (-26.2, -15.4, 0, -0.35),
    (-23.5, -12.4, 1, 0.10),
    (-20.8, -14.2, 1, 0.55),
    (-26.0, -14.8, 1, -0.20),
    // Inside & beside West Flank Guardhouse (HouseCream at -38, -2)
    (-37.6, -1.6, 0, 0.35),
    (-39.2, -3.2, 0, 0.85),
    // Outdoor sandbag perimeter overlooking the creek ford
    (-16.5, -3.5, 0, 0.45),
    (-28.5, 1.5, 0, 0.10),
    // Central Overlook Cabin (+4, -18) forward scouts
    (4.2, -17.6, 0, -0.15),
    (2.4, -11.5, 0, 0.05),
];

/// World 3D feet position and yaw of each garrison enemy soldier.
pub fn garrison_soldiers() -> impl Iterator<Item = (Vec3, f32)> {
    GARRISON.into_iter().map(|(x, z, floor, yaw)| {
        let base = if floor > 0 {
            PADS[0].3 + floor as f32 * STOREY
        } else {
            terrain_height(x, z)
        };
        (Vec3::new(x, base, z), yaw)
    })
}

/// World 2D centers of the 3 destructible Alien Hive clusters.
pub fn hive_centers() -> [Vec2; 3] {
    [
        Vec2::new(HIVES[0].0, HIVES[0].1),
        Vec2::new(HIVES[1].0, HIVES[1].1),
        Vec2::new(HIVES[2].0, HIVES[2].1),
    ]
}

fn near_pad(x: f32, z: f32, extra: f32) -> bool {
    PADS.iter().any(|&(px, pz, rad, _)| (x - px).powi(2) + (z - pz).powi(2) < (rad + extra).powi(2))
}

fn near_hive(x: f32, z: f32, rad: f32) -> bool {
    HIVES.iter().any(|&(hx, hz)| (x - hx).powi(2) + (z - hz).powi(2) < rad * rad)
}

fn place_prop(props: &mut Vec<super::StaticProp>, mesh: MeshId, x: f32, z: f32, yaw: f32, scale: Vec3, box_size: Option<Vec3>, color: [f32; 4]) {
    push_prop(props, mesh, Vec2::new(x, z), yaw, scale, color, box_size, true);
}

pub fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x52ED_114E);
    let mut props = Vec::with_capacity(320);
    let mut town = Box::new(Town::new());

    // 1. Enterable hilltop buildings (West Garrison HQ, Guardhouse, Central Overlook Cabin)
    town.build_on(Kind::Flats, (PADS[0].0, PADS[0].1), 0, [0.84, 0.80, 0.74], PADS[0].3);
    town.build_on(Kind::HouseA, (PADS[1].0, PADS[1].1), 0, [0.88, 0.82, 0.72], PADS[1].3);
    town.build_on(Kind::Cabin1, (PADS[2].0, PADS[2].1), 0, [0.76, 0.64, 0.50], PADS[2].3);

    // 2. South LZ cover & military staging point
    for &(x, z, yaw) in &[
        (-5.5, 36.5, 0.12),
        (-1.5, 35.8, 0.0),
        (2.5, 36.5, -0.14),
        (-8.5, 40.5, 0.55),
        (6.0, 40.0, -0.45),
    ] {
        place_prop(&mut props, MeshId::Sandbag, x, z, yaw, Vec3::ONE, Some(Vec3::new(2.6, 1.1, 0.9)), WHITE);
    }
    place_prop(&mut props, MeshId::Crate, -6.5, 43.0, 0.25, Vec3::splat(1.0), Some(Vec3::splat(1.3)), WHITE);
    place_prop(&mut props, MeshId::Crate, 5.2, 43.5, -0.4, Vec3::splat(1.1), Some(Vec3::splat(1.4)), WHITE);
    place_prop(&mut props, MeshId::Humvee, -12.5, 44.5, 0.35, Vec3::splat(1.05), Some(Vec3::new(2.3, 2.2, 5.0)), WHITE);

    // 3. West Garrison Hill fortifications, barriers, vehicles & floodlights
    for &(x, z, yaw) in &[
        (-15.5, -4.8, 0.45),
        (-18.2, -1.8, 0.20),
        (-28.5, 0.2, 0.08),
        (-31.8, 0.6, -0.10),
        (-14.5, -12.5, 1.35),
        (2.2, -10.2, 0.05),
        (6.2, -11.0, -0.25),
    ] {
        place_prop(&mut props, MeshId::Sandbag, x, z, yaw, Vec3::ONE, Some(Vec3::new(2.6, 1.1, 0.9)), WHITE);
    }
    for &(x, z, yaw) in &[(-20.5, 2.2, 0.18), (-24.5, 2.6, 0.05), (-13.0, -7.8, 1.25)] {
        place_prop(&mut props, MeshId::JerseyBarrier, x, z, yaw, Vec3::ONE, Some(Vec3::new(2.8, 1.1, 0.8)), WHITE);
    }
    for &(x, z) in &[(-17.0, -8.5), (-32.0, -7.5), (8.2, -15.5)] {
        place_prop(&mut props, MeshId::Barrel, x, z, 0.0, Vec3::ONE, Some(Vec3::new(0.76, 1.1, 0.76)), [0.85, 0.22, 0.16, 1.0]);
    }
    place_prop(&mut props, MeshId::Humvee, -31.5, -14.5, 0.55, Vec3::splat(1.05), Some(Vec3::new(2.3, 2.2, 5.0)), WHITE);

    // Warm garrison spill lights
    let mut lights = Vec::new();
    for &(lx, lz) in &[(-18.0, -5.5), (-32.5, -2.0), (5.5, -13.0), (-2.0, 38.0)] {
        let ly = terrain_height(lx, lz) + 4.8;
        lights.push(SpillLight {
            pos: Vec3::new(lx, ly, lz),
            radius: 18.0,
            color: [1.0, 0.84, 0.58],
            intensity: 1.5,
        });
    }

    // 4. Three Alien Hive Clusters on the Eastern / North-Eastern Ridge
    for (idx, &(hx, hz)) in HIVES.iter().enumerate() {
        let base_yaw = idx as f32 * 2.1 + 0.4;
        // Central bio-mound & towering alien spires
        place_prop(&mut props, MeshId::HiveMound, hx, hz, base_yaw, Vec3::splat(1.25), None, WHITE);
        for k in 0..3 {
            let a = base_yaw + k as f32 * (PI * 2.0 / 3.0);
            let r = 3.2 + (k as f32 * 0.5);
            let sx = hx + a.cos() * r;
            let sz = hz + a.sin() * r;
            let sc = 0.85 + 0.25 * (k as f32 % 2.0);
            place_prop(&mut props, MeshId::AlienHiveSpire, sx, sz, a, Vec3::splat(sc), Some(Vec3::new(1.9 * sc, 5.6 * sc, 1.9 * sc)), WHITE);
        }
        // Hive arch framing the approach
        let arch_a = base_yaw + 0.9;
        place_prop(
            &mut props,
            MeshId::HiveArch,
            hx + arch_a.cos() * 5.2,
            hz + arch_a.sin() * 5.2,
            arch_a + PI * 0.5,
            Vec3::splat(0.95),
            None,
            WHITE,
        );
        // Organic tendrils & pulsing egg clusters
        for k in 0..6 {
            let a = base_yaw + k as f32 * 1.05 + 0.2;
            let r = 2.0 + (k % 3) as f32 * 1.4;
            place_prop(&mut props, MeshId::AlienEgg, hx + a.cos() * r, hz + a.sin() * r, a, Vec3::splat(0.9 + 0.2 * (k % 2) as f32), None, WHITE);
        }
        place_prop(&mut props, MeshId::HiveTendrils, hx + 1.8, hz - 1.5, base_yaw, Vec3::splat(1.3), None, WHITE);
        place_prop(&mut props, MeshId::HiveTendrils, hx - 2.2, hz + 1.4, base_yaw + 1.7, Vec3::splat(1.15), None, WHITE);

        // Eerie pulsing bioluminescent hive glow
        let hy = terrain_height(hx, hz) + 2.4;
        lights.push(SpillLight {
            pos: Vec3::new(hx, hy, hz),
            radius: 17.5,
            color: [0.36, 0.96, 0.42],
            intensity: 1.9,
        });
    }

    // 5. Highland trees, boulders, ferns & grass patches (avoiding creek, pads, LZ, and hive cores)
    for _ in 0..78 {
        let x = rng.gen_range(-62.0..62.0);
        let z = rng.gen_range(-58.0..58.0);
        if redline::river_dist(x, z) < 7.5
            || near_pad(x, z, 3.8)
            || near_hive(x, z, 7.2)
            || (x - PLAYER_SPAWN.x).powi(2) + (z - PLAYER_SPAWN.y).powi(2) < 11.0 * 11.0
            || (x + 1.5).abs() < 4.5 && z > -6.0 && z < 38.0
        {
            continue;
        }
        let sc = rng.gen_range(0.82..1.32);
        let yaw = rng.gen_range(0.0..std::f32::consts::TAU);
        place_prop(&mut props, MeshId::Tree, x, z, yaw, Vec3::splat(sc), Some(Vec3::new(0.84 * sc, 5.6 * sc, 0.84 * sc)), WHITE);
    }

    for _ in 0..55 {
        let x = rng.gen_range(-62.0..62.0);
        let z = rng.gen_range(-56.0..56.0);
        if near_pad(x, z, 2.5) || (x - PLAYER_SPAWN.x).powi(2) + (z - PLAYER_SPAWN.y).powi(2) < 8.5 * 8.5 {
            continue;
        }
        let yaw = rng.gen_range(0.0..std::f32::consts::TAU);
        let near_creek = redline::river_dist(x, z) < 8.0 && redline::river_dist(x, z) > 2.8;
        let sc = if near_creek { rng.gen_range(0.65..1.25) } else { rng.gen_range(0.8..1.6) };
        let solid = if sc > 1.05 { Some(Vec3::new(1.6 * sc, 1.3 * sc, 1.6 * sc)) } else { None };
        place_prop(&mut props, MeshId::Rock, x, z, yaw, Vec3::splat(sc), solid, [0.76, 0.75, 0.72, 1.0]);
    }

    for _ in 0..95 {
        let x = rng.gen_range(-60.0..60.0);
        let z = rng.gen_range(-54.0..54.0);
        if redline::river_dist(x, z) < 5.2 || near_pad(x, z, 1.6) {
            continue;
        }
        let yaw = rng.gen_range(0.0..std::f32::consts::TAU);
        let mesh = if rng.gen_bool(0.65) { MeshId::GrassPatch } else { MeshId::Fern };
        let sc = rng.gen_range(0.85..1.35);
        place_prop(&mut props, mesh, x, z, yaw, Vec3::splat(sc), None, WHITE);
    }

    let mut world = World::finalize(props, ARENA, MapId::Redline, WHITE);
    world.town = Some(town);
    world.spill_lights = lights;
    world
}
