//! CHIMERA OUTBREAK (`MapId::Amoeba`): the valley where one plays as the organism that fell with a meteorite.
//! From the south-west to the north-east: a deep clear lake with its crater and its dock; the farm, with an
//! open barn, a corral and a field of corn; cottages and cabins in the forest along dirt lanes; the town, with
//! houses, a market, a hospital, a filling station, a square and the police; and the road of the convoy.
//! The nest is a cavern far under the barn.
//!
//! What is drawn goes by blocks (`blocks.rs`), the glass of the windows is in `glass.rs`, and what drives in
//! is drawn by `vehicles.rs`.

mod blocks;
mod glass;
pub mod vehicles;

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::math::Aabb;

pub use blocks::Valley;
pub use glass::Window;

use super::city::push_raw;
use super::town::{Town, Yard as Street};
use super::{push_prop, Siren, SirenKind, SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::kits::{Spot, Yard};
use crate::game::models::amoeba::{height, lake_dist, road_gap, within, BARN, CORRAL, CROSS_Z, FIELD, IMPACT, LAKE, LAKE_RADIUS, LOTS, MAIN_X, NEST_LIGHTS, NEST_POS, SQUARE};
use crate::game::models::amoeba_farm::{self as farm, SILO};
use crate::game::models::amoeba_ground::DOCK;
use crate::game::models::kits::KitId;
use crate::game::models::town::Kind;

const fn at(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

pub const ARENA: f32 = 170.0;
/// Where the organism begins, in the deep of the lake.
pub const START: Vec2 = at(-88.0, -84.0);
/// The convoy arrives by the north road.
pub const CONVOY_ENTRY: Vec2 = at(MAIN_X, 162.0);
/// The avenue in front of the police station.
pub const TOWN_CENTER: Vec2 = at(MAIN_X, 75.0);
/// The police come from the east by the cross street. The last half of both routes is wide streets of the town,
/// where vehicles can stop, and the two never share the same ground.
pub const POLICE_ROUTE: [Vec2; 3] = [at(148.0, CROSS_Z), at(MAIN_X, CROSS_Z), at(-19.0, CROSS_Z)];
/// The convoy comes down the avenue from the north road.
pub const CONVOY_ROUTE: [Vec2; 3] = [CONVOY_ENTRY, at(MAIN_X, 104.0), at(MAIN_X, 51.0)];

/// Where people start: at the farm, around the town and in front of the police station.
pub const FARMERS: [Vec2; 3] = [at(-31.0, -27.0), at(-55.0, -25.0), at(-7.0, -27.0)];
pub const CIVILIANS: [Vec2; 24] = [
    at(34.2, 62.0), at(34.4, 70.0), at(46.2, 48.0), at(46.0, 82.0), at(56.0, 78.0), at(68.0, 80.0),
    at(70.0, 92.0), at(33.8, 88.0), at(-14.6, 63.0), at(-14.4, 81.0), at(-25.6, 62.0), at(94.4, 63.0),
    at(94.6, 88.0), at(105.6, 63.0), at(24.0, 34.2), at(2.0, 34.4), at(96.0, 34.4), at(60.0, 19.6),
    at(74.0, 98.4), at(1.0, 98.6), at(-68.0, 46.0), at(-50.0, 37.0), at(-90.0, 24.0), at(113.0, -40.0),
];
pub const OFFICERS: [Vec2; 5] = [at(46.4, 56.0), at(46.4, 62.0), at(33.6, 50.0), at(46.0, 100.0), at(52.0, 34.0)];

const PI: f32 = std::f32::consts::PI;
/// Nobody bumps into what is over this height.
const HEAD: f32 = 2.2;
const WEST: f32 = PI * 0.5;

/// Buildings that can be entered: kind, place and quarter turns (0 looks to +Z, 1 to +X, 2 to -Z and 3 to -X).
const BUILDINGS: [(Kind, f32, f32, u8); 34] = [
    // The farmhouse, the cottages by the lane and the cabins of the forest
    (Kind::HouseA, -66.0, -26.0, 1),
    (Kind::Cabin0, -58.0, 53.0, 2),
    (Kind::Cabin1, -56.0, 27.0, 0),
    (Kind::Cabin5, -100.0, 5.0, 0),
    (Kind::Cabin4, -112.0, 31.0, 2),
    (Kind::Cabin1, 104.0, -34.0, 3),
    (Kind::Cabin5, 96.0, -84.0, 1),
    (Kind::Cabin0, 139.0, -66.0, 3),
    // Both sides of the avenue
    (Kind::Market, 21.0, 62.0, 1),
    (Kind::Burger, 24.0, 88.0, 1),
    (Kind::Police, 57.0, 59.0, 3),
    (Kind::Station, 62.0, 11.0, 0),
    (Kind::Canopy, 62.0, 27.0, 0),
    // The street of the hospital
    (Kind::Hospital, 86.0, 62.0, 1),
    (Kind::Flats, 87.0, 87.0, 1),
    (Kind::HouseA, 114.0, 53.0, 3),
    (Kind::HouseB, 114.0, 72.0, 3),
    (Kind::Cabin2, 114.0, 91.0, 3),
    // The street of the west
    (Kind::HouseB, -6.0, 54.0, 3),
    (Kind::HouseA, -6.0, 72.0, 3),
    (Kind::Cabin1, -6.0, 90.0, 3),
    (Kind::HouseA, -34.0, 55.0, 1),
    (Kind::Cabin4, -34.0, 73.0, 1),
    (Kind::HouseB, -34.0, 91.0, 1),
    // South of the town
    (Kind::HouseB, 16.0, 26.0, 0),
    (Kind::HouseA, -6.0, 26.0, 0),
    (Kind::Cabin2, 90.0, 26.0, 0),
    (Kind::HouseA, 112.0, 26.0, 0),
    (Kind::Cabin5, 134.0, 26.0, 0),
    // North of the town
    (Kind::HouseA, 14.0, 118.0, 2),
    (Kind::Cabin2, -8.0, 118.0, 2),
    (Kind::HouseB, 62.0, 118.0, 2),
    (Kind::Cabin0, 84.0, 118.0, 2),
    (Kind::HouseA, 106.0, 118.0, 2),
];

/// Vehicles with doors and glass, parked off both routes.
pub const KITS: [Spot; 3] = [
    Spot { kit: KitId::Ambulance, at: Vec3::new(97.8, 0.0, 74.0), quarter: 0 },
    Spot { kit: KitId::Taxi, at: Vec3::new(-17.4, 0.0, 78.0), quarter: 2 },
    Spot { kit: KitId::Firetruck, at: Vec3::new(20.0, 0.0, 102.0), quarter: 1 },
];

/// Lamps over the streets and at the farm: place and yaw.
const LAMPS: [(f32, f32, f32); 26] = [
    (33.4, 12.0, WEST), (46.6, 33.6, -WEST), (33.4, 50.0, WEST), (46.6, 70.0, -WEST), (33.4, 80.0, WEST), (46.6, 98.0, -WEST), (33.4, 126.0, WEST), (46.6, 146.0, -WEST),
    (-34.0, 46.2, PI), (-10.0, 33.8, 0.0), (6.0, 46.2, PI), (62.0, 46.2, PI), (80.0, 33.8, 0.0), (122.0, 46.2, PI), (-60.0, 34.6, 0.0),
    (-14.2, 62.0, -WEST), (-25.8, 82.0, WEST), (94.2, 78.0, WEST), (105.8, 62.0, -WEST),
    (4.0, 98.2, 0.0), (72.0, 109.8, PI), (116.0, 98.2, 0.0),
    (-23.0, -27.0, -WEST), (-56.0, -17.0, 0.0), (-47.5, -63.5, WEST), (10.0, 1.0, PI),
];

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xA30E_BA26);
    let mut town = Box::new(Town::new());
    let paint = [[1.0, 0.97, 0.88], [0.78, 0.88, 1.0], [0.84, 0.98, 0.86], [0.94, 0.70, 0.60], [0.95, 0.86, 0.68], [0.92, 0.88, 0.98]];
    for (k, &(kind, x, z, turn)) in BUILDINGS.iter().enumerate() {
        let t = if matches!(kind, Kind::HouseA | Kind::HouseB) { paint[(k * 5 + k / 6) % 6] } else { [0.94 + 0.06 * (k as f32 * 1.9).sin(); 3] };
        town.build(kind, (x, z), turn, t);
    }
    town.far = Some([90.0, 140.0]);

    let mut s = Street { props: Vec::with_capacity(1100), sirens: Vec::new() };
    farm(&mut s);
    streets(&mut s);
    lake(&mut s, &mut rng);
    sunk(&mut s);
    forest(&mut s, &town, &mut rng);
    let mut valley = Valley::new(&mut s.props);
    lake_plants(&mut valley, &mut rng);

    // After the blocks: their props never move from their places in the list
    let mut yard = Yard::default();
    for spot in KITS {
        yard.add(spot, |b| solid(&mut s, b));
    }
    valley.glaze(&town);

    let mut world = World::finalize(s.props, ARENA, MapId::Amoeba, [1.0; 4]);
    world.spawn_points = vec![CONVOY_ENTRY, at(MAIN_X - 3.0, 158.0), at(MAIN_X + 3.0, 158.0)];
    for (x, z, _) in LAMPS {
        world.spill_lights.push(SpillLight { pos: Vec3::new(x, 5.4, z), color: [1.0, 0.80, 0.52], radius: 17.0, intensity: 1.7 });
    }
    // The lanterns of the barn and the lights under the roof of the filling station
    for z in [-3.2, 3.2] {
        world.spill_lights.push(SpillLight { pos: Vec3::new(BARN.x, 3.5, BARN.y + z), color: [1.0, 0.72, 0.36], radius: 12.0, intensity: 1.7 });
    }
    world.spill_lights.push(SpillLight { pos: Vec3::new(62.0, 4.0, 27.0), color: [0.92, 0.96, 1.0], radius: 15.0, intensity: 1.8 });
    // The walls over the doors and the windows of the barn stop bullets and nobody's way
    let barn = Vec3::new(BARN.x, 0.0, BARN.y);
    world.overhead = farm::solids().into_iter().filter(|b| b.0.y >= HEAD).map(|(lo, hi)| Aabb { min: barn + lo, max: barn + hi }).collect();
    // The big rooms of the town: their own lamps leave the corners black
    for (x, z) in [(86.0, 57.0), (86.0, 67.0), (21.0, 57.0), (21.0, 67.0), (57.0, 59.0)] {
        world.spill_lights.push(SpillLight { pos: Vec3::new(x, 2.1, z), color: [0.94, 0.96, 0.92], radius: 12.0, intensity: 1.2 });
    }
    for (off, color) in NEST_LIGHTS {
        world.spill_lights.push(SpillLight { pos: NEST_POS + off, color, radius: 11.0, intensity: 2.4 });
    }
    world.sirens.push(Siren { pos: Vec3::new(49.2, 3.9, 59.0), phase: 0.0, kind: SirenKind::Police, rot: Quat::from_rotation_y(-WEST) });
    valley.measure(&world.props);
    world.valley = Some(Box::new(valley));
    world.town = Some(town);
    world.yard = Some(Box::new(yard));
    world
}

/// Box that stops people and bullets, without a model.
fn solid(s: &mut Street, b: Aabb) -> usize {
    push_raw(&mut s.props, MeshId::Box, b.min, Quat::IDENTITY, Vec3::ZERO, [1.0; 4], Some(b), true, 0.0, b.min)
}

fn model(s: &mut Street, mesh: MeshId, pos: Vec3, radius: f32, up: f32) {
    push_raw(&mut s.props, mesh, pos, Quat::IDENTITY, Vec3::ONE, [1.0; 4], None, false, radius, pos + Vec3::Y * up);
}

fn farm(s: &mut Street) {
    let barn = Vec3::new(BARN.x, 0.0, BARN.y);
    model(s, MeshId::AmoebaBarn, barn, 13.0, 4.0);
    for (lo, hi) in farm::solids().into_iter().filter(|b| b.0.y < HEAD) {
        solid(s, Aabb { min: barn + lo, max: barn + hi });
    }
    let silo = Vec3::new(BARN.x - 11.0, 0.0, BARN.y + 5.0);
    model(s, MeshId::AmoebaSilo, silo, 7.5, SILO.1 * 0.5);
    let r = SILO.0 * 0.86;
    solid(s, Aabb { min: silo - Vec3::new(r, 0.0, r), max: silo + Vec3::new(r, SILO.1, r) });
    let field = (FIELD.0 + FIELD.1) * 0.5;
    push_raw(&mut s.props, MeshId::AmoebaCorn, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4], None, false, 32.0, Vec3::new(field.x, 1.0, field.y));

    // Corral, with its gate open to the lane
    let brown = [0.52, 0.40, 0.28, 1.0];
    let (lo, hi) = CORRAL;
    let (nx, nz) = (((hi.x - lo.x) / 4.0).round(), ((hi.y - lo.y) / 4.0).round());
    let step = (hi - lo) / Vec2::new(nx, nz);
    for i in 0..nx as i32 {
        for z in [lo.y, hi.y] {
            rail(s, at(lo.x + (i as f32 + 0.5) * step.x, z), 0.0, step.x, brown);
        }
    }
    for i in 0..nz as i32 {
        rail(s, at(hi.x, lo.y + (i as f32 + 0.5) * step.y), WEST, step.y, brown);
        if i != nz as i32 / 2 {
            rail(s, at(lo.x, lo.y + (i as f32 + 0.5) * step.y), WEST, step.y, brown);
        }
    }
    // Fence of the farmhouse
    for i in 0..5 {
        rail(s, at(-55.5, -40.0 + i as f32 * 4.0), WEST, 4.0, [0.9, 0.9, 0.86, 1.0]);
    }
    for (x, z, yaw) in [(-27.0, -34.0, 0.4), (-26.2, -36.4, 1.3), (1.0, -34.0, 0.2), (15.0, -44.0, 1.1), (17.5, -49.0, 0.4)] {
        s.put(MeshId::HayBale, x, z, yaw, Some(Vec3::new(1.5, 1.2, 1.5)), true);
    }
    for (x, z) in [(-28.0, -44.5), (-27.4, -46.0), (-48.5, -70.8), (-71.0, -39.0)] {
        push_prop(&mut s.props, MeshId::Crate, at(x, z), x, Vec3::ONE, [0.92, 0.86, 0.76, 1.0], Some(Vec3::splat(1.2)), true);
    }
    let barrel = Vec3::new(0.68, 1.0, 0.68);
    for (x, z) in [(-44.2, -46.0), (-44.3, -45.0), (54.6, 18.8)] {
        push_prop(&mut s.props, MeshId::Barrel, at(x, z), 0.0, barrel, [0.20, 0.32, 0.42, 1.0], Some(barrel), true);
    }
    // The posts and boards of the dock do not stop anybody, but its boat does
    solid(s, Aabb { min: Vec3::new(DOCK.0 + 3.1, -0.3, DOCK.2 + 1.9), max: Vec3::new(DOCK.0 + 6.9, 0.5, DOCK.2 + 3.3) });
}

fn rail(s: &mut Street, p: Vec2, yaw: f32, long: f32, color: [f32; 4]) {
    push_prop(&mut s.props, MeshId::Fence, p, yaw, Vec3::new(long / 4.0, 0.95, 1.0), color, Some(Vec3::new(long * 1.12, 1.1, 0.35)), false);
}

fn streets(s: &mut Street) {
    let c = |r: f32, g: f32, b: f32| [r, g, b, 1.0];
    for (mesh, x, z, yaw, color) in [
        (MeshId::Pickup, -50.0, -27.5, 0.3, c(0.46, 0.22, 0.14)),
        // Behind the police station
        (MeshId::PatrolCar, 69.0, 53.0, WEST, [1.0; 4]),
        (MeshId::PatrolCar, 69.0, 57.0, WEST, [1.0; 4]),
        (MeshId::PatrolCar, 69.0, 65.0, WEST, [1.0; 4]),
        // The lot of the market
        (MeshId::Saloon, 6.5, 52.5, WEST, c(0.52, 0.53, 0.52)),
        (MeshId::Hatchback, 6.5, 62.5, -WEST, c(0.62, 0.10, 0.07)),
        (MeshId::Suv, 6.5, 72.5, WEST, c(0.10, 0.22, 0.18)),
        // The filling station and the side streets: nothing on the avenue nor on the cross street
        (MeshId::Saloon, 55.4, 27.0, 0.0, c(0.16, 0.28, 0.44)),
        (MeshId::Pickup, 72.0, 13.0, PI, c(0.22, 0.36, 0.24)),
        (MeshId::Saloon, -22.7, 70.0, 0.0, c(0.40, 0.32, 0.20)),
        (MeshId::PanelVan, -17.3, 90.0, PI, c(0.72, 0.72, 0.70)),
        (MeshId::Hatchback, 102.7, 56.0, PI, c(0.12, 0.20, 0.42)),
        (MeshId::Suv, 118.0, 106.6, WEST, c(0.44, 0.06, 0.06)),
        (MeshId::Saloon, 76.0, 101.4, -WEST, c(0.66, 0.66, 0.62)),
        (MeshId::Pickup, 2.0, 106.6, WEST, c(0.50, 0.34, 0.12)),
        (MeshId::Pickup, 92.0, -25.0, 0.6, c(0.28, 0.30, 0.32)),
        (MeshId::Suv, -92.0, 24.5, WEST, c(0.30, 0.34, 0.24)),
    ] {
        s.vehicle(mesh, x, z, yaw, color);
    }
    for (x, z, yaw) in LAMPS {
        push_prop(&mut s.props, MeshId::StreetLamp, at(x, z), yaw, Vec3::splat(1.05), [1.0; 4], Some(Vec3::new(0.4, 7.5, 0.4)), false);
    }
    // The square: fountain, benches around it and trees at the corners
    let mid = (SQUARE.0 + SQUARE.1) * 0.5;
    push_prop(&mut s.props, MeshId::Fountain, mid, 0.0, Vec3::splat(0.62), [1.0; 4], Some(Vec3::new(5.6, 1.4, 5.6)), false);
    for k in 0..4 {
        let d = Vec2::from_angle(k as f32 * PI * 0.5);
        let p = mid + d * 7.2;
        s.put(MeshId::Bench, p.x, p.y, (-d.x).atan2(-d.y), Some(Vec3::new(1.6, 0.8, 1.0)), false);
        let q = mid + Vec2::from_angle(k as f32 * PI * 0.5 + PI * 0.25) * Vec2::new(16.0, 12.5);
        push_prop(&mut s.props, MeshId::StreetTree, q, k as f32, Vec3::splat(0.85), [1.0; 4], Some(Vec3::new(0.6, 5.0, 0.6)), true);
    }
    for (x, z) in [(46.3, 45.8), (33.7, 98.6), (-14.3, 98.6), (94.3, 46.6)] {
        s.put(MeshId::Hydrant, x, z, 0.0, Some(Vec3::new(0.5, 0.9, 0.5)), false);
    }
    for (x, z, yaw) in [(9.0, 80.5, 0.0), (76.0, 48.0, 0.0), (75.0, 71.0, WEST), (75.6, 8.0, WEST)] {
        s.put(MeshId::Dumpster, x, z, yaw, Some(Vec3::new(2.0, 1.3, 1.2)), true);
    }
    for (x, z, yaw) in [(33.6, 74.0, WEST), (46.3, 76.0, -WEST)] {
        s.put(MeshId::NewsBoxes, x, z, yaw, Some(Vec3::new(1.9, 1.3, 0.5)), false);
    }
    // Trees along the sidewalks
    for (x, z) in [(33.6, 20.0), (46.4, 4.0), (33.6, 112.0), (46.4, 116.0), (46.4, 130.0), (33.6, 140.0), (-25.6, 48.0), (-14.4, 72.0), (105.6, 82.0), (94.4, 98.4), (124.0, 33.8), (28.0, 46.4), (54.0, 110.0)] {
        push_prop(&mut s.props, MeshId::StreetTree, at(x, z), x, Vec3::splat(0.8 + 0.1 * (z * 0.7).sin()), [1.0; 4], Some(Vec3::new(0.6, 5.0, 0.6)), true);
    }
}

/// The meteorite, and the rocks of the bed and of the shore.
fn lake(s: &mut Street, rng: &mut StdRng) {
    let stone = Vec3::new(IMPACT.x, height(IMPACT.x, IMPACT.y) + 0.35, IMPACT.y);
    push_raw(&mut s.props, MeshId::Asteroid, stone, Quat::from_rotation_y(0.7), Vec3::splat(1.45), [0.35, 0.32, 0.38, 1.0], None, false, 2.5, stone);
    let mut put = 0;
    for k in 0..700 {
        let p = LAKE + Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * LAKE_RADIUS * 1.2 * rng.gen_range(0.05..1.0f32).sqrt();
        let (l, size, turn) = (lake_dist(p.x, p.y), rng.gen_range(0.5..1.7f32), rng.gen_range(0.0..6.28));
        if put >= 135 || p.distance(IMPACT) < 4.5 || p.distance(START) < 4.0 || road_gap(p.x, p.y) < 2.0 || by_dock(p, 3.0) || (0.86..1.06).contains(&l) {
            continue;
        }
        put += 1;
        let size = if l > 1.0 { size * 0.7 } else { size * 1.25 };
        let mesh = if k % 5 == 0 { MeshId::Boulder } else { MeshId::Rock };
        let scale = if k % 5 == 0 { size * 0.45 } else { size };
        let wet = if l < 1.0 { [0.78, 0.86, 0.76, 1.0] } else { [0.50, 0.51, 0.47, 1.0] };
        let c = Vec3::new(p.x, height(p.x, p.y) - 0.12 * size, p.y);
        // Those of the shore stop whoever walks; one swims over the others
        let half = Vec3::new(0.55, 0.0, 0.55) * size;
        let body = (l > 1.0).then(|| Aabb { min: c - half, max: c + half + Vec3::Y * size * 0.8 });
        push_raw(&mut s.props, mesh, c, Quat::from_rotation_y(turn), Vec3::splat(scale), wet, body, l > 1.0, 1.6 * size, c + Vec3::Y * 0.4 * size);
    }
}

/// What sank over the years: trunks, an old car and a skiff's load of drums.
fn sunk(s: &mut Street) {
    for (x, z, yaw, lean, size) in [(-92.0, -91.0, 0.6, 1.48, 0.75), (-108.0, -90.0, 2.3, 1.42, 0.9), (-84.0, -106.0, 4.0, 1.50, 0.8), (-112.0, -108.0, 5.2, 1.45, 0.7), (-76.0, -92.0, 1.4, 1.40, 0.7)] {
        let p = Vec3::new(x, height(x, z) + 0.25, z);
        let rot = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(lean);
        push_raw(&mut s.props, MeshId::DeadTree, p, rot, Vec3::splat(size), [0.95, 0.90, 0.72, 1.0], None, false, 3.7 * size, p + rot * Vec3::Y * 2.7 * size);
    }
    // The car lies on the slope, a little sunk in the silt
    let (x, z) = (-80.0, -79.0);
    let up = Vec3::new(height(x - 1.5, z) - height(x + 1.5, z), 3.0, height(x, z - 1.5) - height(x, z + 1.5)).normalize();
    let car = Vec3::new(x, height(x, z) - 0.16, z);
    push_raw(&mut s.props, MeshId::Saloon, car, Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(0.9), Vec3::splat(1.1), [0.62, 0.42, 0.24, 1.0], None, false, 3.4, car);
    for (x, z, tip) in [(-90.0, -97.0, 1.4), (-91.3, -96.1, 0.3), (-89.2, -95.6, 1.57), (-103.0, -87.5, 1.5)] {
        let p = Vec3::new(x, height(x, z) + 0.30, z);
        push_raw(&mut s.props, MeshId::Barrel, p, Quat::from_euler(glam::EulerRot::YXZ, x, tip, 0.0), Vec3::new(0.68, 1.0, 0.68), [0.72, 0.36, 0.16, 1.0], None, false, 0.9, p);
    }
}

fn by_dock(p: Vec2, more: f32) -> bool {
    p.x > DOCK.0 - more && p.x < DOCK.1 + more && (p.y - DOCK.2).abs() < DOCK.3 + 2.5 + more
}

/// Weeds that end 1 m under the surface, and reeds around the shore.
fn lake_plants(v: &mut Valley, rng: &mut StdRng) {
    for i in 0..2200 {
        let p = LAKE + Vec2::new(rng.gen_range(-1.0..1.0), rng.gen_range(-1.0..1.0f32)) * LAKE_RADIUS * 1.15;
        let (y, turn, k) = (height(p.x, p.y), rng.gen_range(0.0..6.28), rng.gen_range(0.6..1.25f32));
        // In patches, off the crater and where one begins
        let patch = (p.x * 0.17 + 1.0).sin() * (p.y * 0.15).cos();
        if v.plants.len() < 460 && y < -1.8 && p.distance(IMPACT) > 4.5 && p.distance(START) > 2.5 {
            // Tall weeds in the patches, and low tufts anywhere else
            let (tall, wide) = if patch > 0.05 { ((-y - 0.9).min(4.6 * k), 1.5 * k) } else { (0.75 * k, 1.9 * k) };
            if patch <= 0.05 && i % 3 != 0 {
                continue;
            }
            v.plant(MeshId::AmoebaKelp, Vec3::new(p.x, y - 0.05, p.y), turn, Vec3::new(wide, tall, wide), [1.0, 1.0 - 0.25 * (k - 0.6), 1.0, 1.0]);
        }
    }
    for i in 0..230 {
        let a = i as f32 / 230.0 * std::f32::consts::TAU;
        let (l, k, t) = (rng.gen_range(0.955..1.16f32), rng.gen_range(0.8..1.3f32), rng.gen_range(0.85..1.1));
        let d = Vec2::from_angle(a);
        let p = LAKE + d * LAKE_RADIUS * l / lake_dist(LAKE.x + d.x * LAKE_RADIUS, LAKE.y + d.y * LAKE_RADIUS);
        if (a * 4.0).sin() + (a * 7.0).cos() * 0.6 > -0.35 && !by_dock(p, 1.5) && road_gap(p.x, p.y) > 1.0 {
            v.plant(MeshId::AmoebaReeds, Vec3::new(p.x, height(p.x, p.y) - 0.05, p.y), a * 3.0, Vec3::splat(k), [t, t, t * 0.92, 1.0]);
        }
    }
}

/// Dense in the east, the south and the west; loose around the farm and among the houses.
fn forest(s: &mut Street, town: &Town, rng: &mut StdRng) {
    let dense = |p: Vec2| p.abs().max_element() > 146.0 || p.x > 70.0 && p.y < 2.0 || p.x < -44.0 && p.y > -4.0 || p.y < -112.0 && p.x > -40.0;
    let free = |s: &[super::StaticProp], p: Vec2, room: f32| {
        lake_dist(p.x, p.y) > 1.14
            && road_gap(p.x, p.y) > 2.2
            && p.distance(BARN) > 17.0
            && !by_dock(p, 3.0)
            && !within(CORRAL, p, 2.0)
            && !within(FIELD, p, 2.0)
            && !within(SQUARE, p, 1.0)
            && !LOTS.iter().any(|&l| within(l, p, 1.0))
            && !(p.x > -26.0 && p.x < 107.0 && p.y > 33.0 && p.y < 112.0 && road_gap(p.x, p.y) < 3.6)
            && !town.buildings.iter().any(|b| b.holds(p, room + 1.8))
            && !KITS.iter().any(|k| at(k.at.x, k.at.z).distance(p) < 7.0)
            && CIVILIANS.iter().chain(&FARMERS).chain(&OFFICERS).all(|q| q.distance(p) > 2.0)
            && !s.iter().filter_map(|q| q.collider.as_ref()).any(|c| c.intersects_circle_xz(p, room + 1.2))
    };
    let (mut thick, mut loose) = (0, 0);
    for k in 0..5200 {
        let p = at(rng.gen_range(-172.0..172.0), rng.gen_range(-172.0..172.0f32));
        let (size, t, stone) = (rng.gen_range(0.9..1.6f32), rng.gen_range(0.85..1.12f32), rng.gen_bool(0.12));
        let (count, most, room) = if dense(p) { (&mut thick, 520, 1.7) } else { (&mut loose, 64, 2.3) };
        if *count >= most || !free(&s.props, p, room) {
            continue;
        }
        *count += 1;
        if stone {
            push_prop(&mut s.props, MeshId::Rock, p, k as f32, Vec3::splat(size), [0.46, 0.48, 0.45, 1.0], Some(Vec3::new(1.5, 1.1, 1.5) * size), true);
        } else {
            push_prop(&mut s.props, MeshId::Tree, p, k as f32, Vec3::new(size, size * 1.18, size), [t * 0.88, t * 1.02, t * 0.84, 1.0], Some(Vec3::new(0.7, 5.0, 0.7)), true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::amoeba::{in_nest, LAKE_DEPTH};
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;
    use crate::game::world::town::tests::{all_within_reach, windows_open};

    fn scene() -> World {
        set_ground_profile(GroundProfile::Amoeba);
        World::generate(MapId::Amoeba)
    }

    #[test]
    fn the_bed_of_the_lake_has_things_to_see() {
        let world = scene();
        let deep = |p: Vec3| p.y < -1.8 && lake_dist(p.x, p.z) < 1.0;
        let sunk = world.props.iter().filter(|p| deep(p.center)).count();
        let weeds = world.valley.as_ref().unwrap().plants.iter().filter(|p| p.mesh == MeshId::AmoebaKelp).count();
        assert!(sunk >= 60 && weeds >= 300, "{sunk} things and {weeds} weeds");
    }

    #[test]
    fn the_car_at_the_pumps_does_not_touch_their_island() {
        let world = scene();
        // The island starts at x = 56.85
        let car = world.props.iter().find(|p| p.mesh == MeshId::Saloon && p.center.distance(Vec3::new(55.4, p.center.y, 27.0)) < 1.0).unwrap();
        assert!(car.collider.unwrap().max.x < 56.85);
    }

    #[test]
    fn everything_in_the_valley_can_be_reached_on_foot() {
        let world = scene();
        let town = world.town.as_ref().unwrap();
        all_within_reach(&world, Nav::new(&world), TOWN_CENTER);
        let mut nav = Nav::new(&world);
        let reach = nav.floors.as_mut().unwrap().reach(Vec3::new(TOWN_CENTER.x, 0.0, TOWN_CENTER.y));
        let ways = POLICE_ROUTE.iter().chain(&CONVOY_ROUTE).chain(&FARMERS).chain(&CIVILIANS).chain(&OFFICERS);
        for p in ways.chain(&[BARN, at(-3.0, -43.0), at(-49.0, -67.0)]) {
            assert!(reach(Vec3::new(p.x, 0.0, p.y)), "{p}");
            assert!(!town.buildings.iter().any(|b| b.holds(*p, 0.3)), "{p} is in a wall");
        }
    }

    #[test]
    fn buildings_stand_apart_off_the_roads_and_the_props() {
        let world = scene();
        windows_open(&world);
        let town = world.town.as_ref().unwrap();
        for (i, b) in town.buildings.iter().enumerate() {
            for q in &town.buildings[..i] {
                assert!(!(b.lo - 1.0).max(q.lo).cmplt((b.hi + 1.0).min(q.hi)).all(), "{:?} {} and {:?} {}", b.kind, b.at, q.kind, q.at);
            }
            for k in 0..64 {
                let u = at((k % 8) as f32, (k / 8) as f32) / 7.0;
                let c = b.lo + (b.hi - b.lo) * u;
                assert!(road_gap(c.x, c.y) > 1.0 && lake_dist(c.x, c.y) > 1.3 && c.abs().max_element() < ARENA - 1.0, "{:?} {}: {}", b.kind, b.at, road_gap(c.x, c.y));
            }
            for p in world.props.iter().filter_map(|p| p.collider.as_ref()) {
                let over = b.lo.cmplt(at(p.max.x, p.max.z)).all() && b.hi.cmpgt(at(p.min.x, p.min.z)).all();
                assert!(!over || b.storeys == 0, "{p:?} is in {:?} {}", b.kind, b.at);
            }
        }
    }

    /// Trucks go along both routes, and stop anywhere on them, without touching anything.
    #[test]
    fn the_routes_are_wide_and_clear() {
        let world = scene();
        for route in [&POLICE_ROUTE[..], &CONVOY_ROUTE[..]] {
            for w in route.windows(2) {
                let n = w[0].distance(w[1]).ceil();
                for i in 0..=n as i32 {
                    let p = w[0].lerp(w[1], i as f32 / n);
                    assert!(road_gap(p.x, p.y) <= -4.0 && height(p.x, p.y) == 0.0, "{p} is off the road");
                    assert!(world.resolve_circle(p, 4.0).distance(p) < 0.01, "something in the way at {p}");
                }
            }
        }
        // The convoy stops before the street of the police
        assert!(CONVOY_ROUTE.iter().all(|p| p.y > CROSS_Z + 10.0) && POLICE_ROUTE.iter().all(|p| p.y == CROSS_Z));
    }

    #[test]
    fn the_nest_is_under_the_deepest_water() {
        assert!(!in_nest(Vec3::new(LAKE.x, height(IMPACT.x, IMPACT.y), LAKE.y)));
        assert!(NEST_POS.y < -LAKE_DEPTH * 2.5 && lake_dist(NEST_POS.x, NEST_POS.z) > 1.3);
    }
}
