//! CHIMERA OUTBREAK (`MapId::Amoeba`): Lake Valley map for playing as the alien organism.
//! Layout progresses naturally from SW to NE:
//! 1. Deep clear lake with meteorite crater (aquatic origin & wildlife).
//! 2. Isolated farmhouse + wooden barn + corral beside the lake.
//! 3. Outlying cottages along the rural lane.
//! 4. Small town with enterable buildings, general store, streetlamps and police station.
//! 5. North road where the military convoy enters at high alert.

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::city::push_raw;
use super::town::{Town, Yard as Street};
use super::{push_prop, Siren, SirenKind, SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::amoeba::{height, lake_dist, road_gap, BARN, IMPACT, LAKE, MAIN_X, NEST_POS};
use crate::game::models::town::Kind;

pub const ARENA: f32 = 90.0;
/// Starting position of the aquatic organism in the lake, facing the barn & shore.
pub const START: Vec2 = Vec2::new(-41.0, -40.0);
/// North road arrival point for military convoys.
pub const CONVOY_ENTRY: Vec2 = Vec2::new(MAIN_X, 82.0);
/// Police station plaza in town.
pub const TOWN_CENTER: Vec2 = Vec2::new(MAIN_X, 42.0);
/// Where people start.
pub const FARMERS: [Vec2; 2] = [Vec2::new(-20.5, -20.5), Vec2::new(-27.0, -1.5)];
pub const CIVILIANS: [Vec2; 12] = [
    Vec2::new(-14.0, 26.0),
    Vec2::new(10.0, 25.0),
    Vec2::new(18.0, 20.0),
    Vec2::new(13.0, 35.0),
    Vec2::new(22.0, 37.0),
    Vec2::new(11.0, 44.0),
    Vec2::new(21.0, 46.0),
    Vec2::new(15.0, 52.0),
    Vec2::new(24.0, 12.0),
    Vec2::new(44.0, 22.0),
    Vec2::new(46.0, 34.0),
    Vec2::new(42.0, 12.0),
];
pub const OFFICERS: [Vec2; 3] = [Vec2::new(22.0, 55.0), Vec2::new(16.0, 46.0), Vec2::new(16.0, 28.0)];
const PI: f32 = std::f32::consts::PI;

/// Enterable `Town` buildings: (kind, x, z, quarter-turns: 0=+Z, 1=+X, 2=-Z, 3=-X).
const BUILDINGS: [(Kind, f32, f32, u8); 9] = [
    // 1. Isolated farmhouse near the barn and lake
    (Kind::HouseA, -34.0, -2.0, 1),
    // 2. Outlying cottage along the lane toward town
    (Kind::Lodge0, -18.0, 22.0, 0),
    // 3. Town center buildings (west & east of MAIN_X = 16.0)
    (Kind::HouseB, 0.0, 38.0, 1),
    (Kind::Market, 34.0, 38.0, 3),
    (Kind::Police, 34.0, 58.0, 3),
    (Kind::HouseA, 0.0, 58.0, 1),
    (Kind::HouseB, 34.0, 6.0, 3),
    (Kind::Lodge2, 54.0, 38.0, 2),
    (Kind::Lodge4, 54.0, 6.0, 0),
];

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xA30E_BA26);
    let mut town = Box::new(Town::new());
    for (k, &(kind, x, z, turn)) in BUILDINGS.iter().enumerate() {
        let t = 0.88 + 0.12 * (k as f32 * 1.9).sin().abs();
        town.build(kind, (x, z), turn, [t, t * 0.98, t * 0.96]);
    }

    let mut s = Street { props: Vec::with_capacity(420), sirens: Vec::with_capacity(4) };

    // Underground nest cavern at Y = -16 m (uncullable/far bounding sphere so it renders when below ground)
    push_raw(
        &mut s.props,
        MeshId::AmoebaCavern,
        NEST_POS,
        Quat::IDENTITY,
        Vec3::ONE,
        [1.0; 4],
        None,
        false,
        24.0,
        NEST_POS + Vec3::Y * 2.5,
    );

    // Cracked meteorite resting in the lake impact crater
    let crater_y = height(IMPACT.x, IMPACT.y) + 0.35;
    push_raw(
        &mut s.props,
        MeshId::Asteroid,
        Vec3::new(IMPACT.x, crater_y, IMPACT.y),
        Quat::from_rotation_y(0.7),
        Vec3::splat(1.45),
        [0.35, 0.32, 0.38, 1.0],
        None,
        false,
        2.5,
        Vec3::new(IMPACT.x, crater_y, IMPACT.y),
    );

    // Rustic barn beside the lake: open door on -Z (facing the lake)
    push_raw(
        &mut s.props,
        MeshId::AmoebaBarn,
        Vec3::new(BARN.x, 0.0, BARN.y),
        Quat::IDENTITY,
        Vec3::ONE,
        [1.0; 4],
        None,
        false,
        9.0,
        Vec3::new(BARN.x, 3.0, BARN.y),
    );
    // Barn wall colliders (leaving the wide 3.8 m front doorway open!)
    for (offset, size) in [
        (Vec3::new(-5.24, 1.9, 0.0), Vec3::new(0.4, 3.8, 8.8)),
        (Vec3::new(5.24, 1.9, 0.0), Vec3::new(0.4, 3.8, 8.8)),
        (Vec3::new(0.0, 1.9, 4.24), Vec3::new(10.8, 3.8, 0.4)),
        (Vec3::new(-3.65, 1.9, -4.24), Vec3::new(3.5, 3.8, 0.4)),
        (Vec3::new(3.65, 1.9, -4.24), Vec3::new(3.5, 3.8, 0.4)),
    ] {
        let c = Vec3::new(BARN.x, 0.0, BARN.y) + offset;
        let b = wiel_engine::math::Aabb::from_center_half(c, size * 0.5);
        push_raw(&mut s.props, MeshId::Box, b.min, Quat::IDENTITY, Vec3::ZERO, [1.0; 4], Some(b), true, 0.0, b.min);
    }

    // Wooden farm corral fences east of the barn
    for (x, z, yaw) in [
        (-13.0, -18.0, 0.0), (-9.0, -18.0, 0.0), (-5.0, -18.0, 0.0),
        (-13.0, -9.0, 0.0), (-9.0, -9.0, 0.0), (-5.0, -9.0, 0.0),
        (-3.0, -15.5, PI * 0.5), (-3.0, -11.5, PI * 0.5),
    ] {
        push_prop(&mut s.props, MeshId::Fence, Vec2::new(x, z), yaw, Vec3::new(1.0, 0.85, 1.0), [0.65, 0.52, 0.38, 1.0], Some(Vec3::new(3.6, 1.1, 0.35)), true);
    }

    // Vehicles: farmer pickup near barn, civilian cars and patrol car by police station
    s.vehicle(MeshId::Pickup, -25.0, -2.5, 0.35, [0.46, 0.22, 0.14, 1.0]);
    s.vehicle(MeshId::PoliceCar, 23.0, 56.0, -0.15, [1.0; 4]);
    s.vehicle(MeshId::Saloon, 10.5, 34.0, 0.08, [0.16, 0.28, 0.44, 1.0]);
    s.vehicle(MeshId::Pickup, 42.0, 26.5, PI * 0.5, [0.22, 0.36, 0.24, 1.0]);

    // Streetlamps lighting the farm, lane and town at night
    let lamp_col = Some(Vec3::new(0.4, 7.5, 0.4));
    let lamps = [
        (-22.0, -21.0, 0.0),
        (-25.0, 5.0, PI * 0.5),
        (-8.0, 14.0, 0.0),
        (10.5, 16.0, PI * 0.5),
        (21.5, 29.0, -PI * 0.5),
        (10.5, 44.0, PI * 0.5),
        (21.5, 58.0, -PI * 0.5),
        (42.0, 17.0, 0.0),
    ];
    for (x, z, yaw) in lamps {
        push_prop(&mut s.props, MeshId::StreetLamp, Vec2::new(x, z), yaw, Vec3::splat(1.05), [1.0; 4], lamp_col, false);
    }

    // Crates, barrels & benches around barn and town
    for (x, z) in [(-18.5, -19.5), (-17.2, -19.2), (24.0, 34.0), (24.2, 42.0), (8.0, 51.0)] {
        push_prop(&mut s.props, MeshId::Crate, Vec2::new(x, z), x, Vec3::ONE, [0.92, 0.88, 0.80, 1.0], Some(Vec3::splat(1.2)), true);
    }
    for (x, z, yaw) in [(10.2, 39.5, PI * 0.5), (22.0, 48.0, -PI * 0.5)] {
        s.put(MeshId::Bench, x, z, yaw, Some(Vec3::new(1.4, 0.8, 1.4)), false);
    }

    // Trees, shoreline rocks and reeds
    let free = |s: &Street, town: &Town, p: Vec2, room: f32| {
        lake_dist(p.x, p.y) > 1.08
            && road_gap(p.x, p.y) > 2.4
            && p.distance(BARN) > 9.5
            && p.distance(Vec2::new(-9.0, -13.5)) > 8.0
            && !town.buildings.iter().any(|b| b.holds(p, room + 1.6))
            && !s.props.iter().filter_map(|q| q.collider.as_ref()).any(|c| c.intersects_circle_xz(p, room + 1.0))
    };

    let mut planted = 0;
    for k in 0..1600 {
        let p = Vec2::new(rng.gen_range(-84.0..84.0), rng.gen_range(-84.0..84.0f32));
        let near_lake = lake_dist(p.x, p.y) < 1.38;
        let size = rng.gen_range(0.85..1.55f32);
        if planted >= 95 || !free(&s, &town, p, if near_lake { 1.3 } else { 2.3 }) {
            continue;
        }
        planted += 1;
        if near_lake && k % 3 != 0 {
            push_prop(&mut s.props, MeshId::Rock, p, k as f32, Vec3::splat(size * 0.85), [0.46, 0.48, 0.45, 1.0], Some(Vec3::new(1.3, 1.0, 1.3) * size), true);
        } else {
            let t = rng.gen_range(0.85..1.12);
            push_prop(&mut s.props, MeshId::Tree, p, k as f32, Vec3::new(size, size * 1.15, size), [t * 0.88, t * 1.02, t * 0.84, 1.0], Some(Vec3::new(0.7, 5.0, 0.7)), true);
        }
    }
    // Outer ring forest framing the valley
    for _ in 0..220 {
        let p = Vec2::new(rng.gen_range(-112.0..112.0), rng.gen_range(-112.0..112.0f32));
        if p.abs().max_element() > ARENA + 2.0 && (p.x - MAIN_X).abs() > 7.5 {
            let w = rng.gen_range(1.1..2.0);
            push_prop(&mut s.props, MeshId::Tree, p, w * 7.0, Vec3::new(w, w * 1.2, w), [0.85, 0.96, 0.82, 1.0], None, false);
        }
    }
    // Marsh reeds & ferns around the lake edge
    for k in 0..64 {
        let a = k as f32 / 64.0 * std::f32::consts::TAU + rng.gen_range(-0.04..0.04);
        let r = 22.5 + rng.gen_range(0.0..6.5);
        let p = LAKE + Vec2::from_angle(a) * r;
        let y = height(p.x, p.y).max(-0.2);
        push_raw(&mut s.props, MeshId::Frond, Vec3::new(p.x, y, p.y), Quat::from_rotation_y(a), Vec3::splat(rng.gen_range(0.8..1.4)), [0.42, 0.62, 0.36, 1.0], None, false, 1.5, Vec3::new(p.x, y + 0.5, p.y));
    }

    let mut world = World::finalize(s.props, ARENA, MapId::Amoeba, [1.0; 4]);
    world.spawn_points = vec![CONVOY_ENTRY, Vec2::new(MAIN_X - 8.0, 80.0), Vec2::new(MAIN_X + 8.0, 80.0)];

    // Warm streetlamp spill lights + eerie bioluminescent glow in the underground nest & meteorite
    let warm = [1.0, 0.80, 0.52];
    for (x, z, _) in lamps {
        world.spill_lights.push(SpillLight { pos: Vec3::new(x, 5.2, z), color: warm, radius: 16.0, intensity: 1.7 });
    }
    // Warm barn lantern light inside doorway
    world.spill_lights.push(SpillLight { pos: Vec3::new(BARN.x, 3.1, BARN.y - 2.2), color: [1.0, 0.72, 0.36], radius: 13.0, intensity: 1.8 });
    // Police station beacon (starts off until town alarm rises)
    world.sirens.push(Siren { pos: Vec3::new(25.5, 4.2, 58.0), phase: 0.0, kind: SirenKind::Police, rot: Quat::IDENTITY });
    world.town = Some(town);
    world
}
