//! SNOW TOWN (`MapId::SnowTown`): a village under the snow with a frozen lake. Its houses come from seeds
//! (`models/town.rs::lodge`) and have floors, stairs and insides like those of TOWN, drawn only from near.

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::city::push_raw;
use super::town::{Town, Yard as Street};
use super::{push_prop, Burn, Fire, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::kits::{Spot, Yard};
use crate::game::models::kits::KitId;
use crate::game::models::snowtown::{lake, street_gap, CROSS_Z, DEPTH, LAKE};
use crate::game::models::town::LODGES;

pub const ARENA: f32 = 74.0;
pub const START: Vec2 = Vec2::new(0.0, -22.0);
/// Meters from which a house is a single mesh.
pub const WHOLE_FROM: f32 = 70.0;
const PI: f32 = std::f32::consts::PI;

/// Houses: index in `LODGES`, place and quarter turns (0 looks to +Z and 1 to +X).
const HOUSES: [(usize, f32, f32, u8); 16] = [
    // Along the main street
    (0, -16.0, 9.0, 1), (3, -16.0, 28.0, 1), (4, -16.0, 47.0, 1), (9, -16.0, 65.0, 1),
    (6, 16.0, -26.0, 3), (1, 16.0, -45.0, 3), (2, 16.0, -64.0, 3),
    (7, -16.0, -27.0, 1), (8, -16.0, -46.0, 1), (5, -16.0, -64.0, 1),
    // Along the other one
    (1, -36.0, 7.0, 2), (2, -56.0, 7.0, 2), (6, -37.0, -23.0, 0), (0, -57.0, -23.0, 0),
    (4, 38.0, -23.0, 0), (3, 58.0, -23.0, 0),
];

/// What opens and breaks: the ambulance and the fire engine that came first, and a taxi.
pub const KITS: [Spot; 3] = [
    Spot { kit: KitId::Ambulance, at: Vec3::new(8.6, 0.0, 6.0), quarter: 2 },
    Spot { kit: KitId::Firetruck, at: Vec3::new(24.0, 0.0, -5.6), quarter: 3 },
    Spot { kit: KitId::Taxi, at: Vec3::new(-2.2, 0.0, 38.0), quarter: 0 },
];

/// The ends of the streets and the edges of the woods.
const ENTRIES: [Vec2; 8] = [
    Vec2::new(0.0, 71.0), Vec2::new(0.0, -71.0), Vec2::new(71.0, CROSS_Z), Vec2::new(-71.0, CROSS_Z),
    Vec2::new(-42.0, 68.0), Vec2::new(-44.0, -66.0), Vec2::new(46.0, -66.0), Vec2::new(20.0, 69.0),
];

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x5110_2026);
    let mut town = Box::new(Town::new());
    town.whole_from = Some(WHOLE_FROM);
    for (k, &(house, x, z, turn)) in HOUSES.iter().enumerate() {
        let t = 0.86 + 0.14 * (k as f32 * 2.4).sin().abs();
        town.build(LODGES[house], (x, z), turn, [t, t, t]);
    }
    let mut s = Street { props: Vec::with_capacity(320), sirens: Vec::with_capacity(4) };
    let frost = |r: f32, g: f32, b: f32| [r * 0.8 + 0.12, g * 0.8 + 0.13, b * 0.8 + 0.15, 1.0];
    for (mesh, x, z, yaw, color) in [
        (MeshId::Saloon, 2.4, -36.0, 0.05, frost(0.62, 0.08, 0.05)),
        (MeshId::Pickup, -31.0, -10.4, PI * 0.5, frost(0.13, 0.24, 0.22)),
        (MeshId::Saloon, 48.0, -5.8, -PI * 0.5, frost(0.10, 0.22, 0.42)),
        (MeshId::Pickup, -27.5, 27.0, 0.2, frost(0.55, 0.40, 0.12)),
    ] {
        s.vehicle(mesh, x, z, yaw, color);
    }
    let lamp = Some(Vec3::new(0.4, 8.0, 0.4));
    for (x, z, yaw) in [(6.2, 20.0, -PI * 0.5), (-6.2, 38.0, PI * 0.5), (6.2, 54.0, -PI * 0.5), (6.2, -35.0, -PI * 0.5), (-6.2, -54.0, PI * 0.5), (-26.0, -2.4, PI), (-46.0, -13.6, 0.0), (28.0, -13.6, 0.0), (48.0, -2.4, PI)] {
        push_prop(&mut s.props, MeshId::StreetLamp, Vec2::new(x, z), yaw, Vec3::splat(1.1), [1.0; 4], lamp, false);
    }
    for (x, z, yaw) in [(16.5, 23.0, 1.2), (27.0, 9.0, 0.5)] {
        s.put(MeshId::Bench, x, z, yaw, Some(Vec3::new(1.4, 0.8, 1.4)), false);
    }
    // Low cover on the streets
    for (x, z, yaw) in [(-3.0, 1.5, 0.2), (3.4, -17.0, -0.3), (-20.0, -6.0, 1.4), (1.0, 60.0, 0.1)] {
        s.put(MeshId::Sandbag, x, z, yaw, Some(Vec3::new(1.8, 0.95, 1.8)), true);
    }
    for (x, z) in [(20.5, -13.8), (21.6, -14.2), (-8.4, 20.0), (-25.0, 12.5), (7.4, -53.0)] {
        push_prop(&mut s.props, MeshId::Crate, Vec2::new(x, z), x, Vec3::ONE, [0.9, 0.92, 0.95, 1.0], Some(Vec3::splat(1.2)), true);
    }
    let barrel = Vec3::new(0.68, 1.0, 0.68);
    for (x, z) in [(8.0, -37.0), (8.8, -36.4), (-46.0, -1.6), (25.8, -14.6)] {
        push_prop(&mut s.props, MeshId::Barrel, Vec2::new(x, z), 0.0, barrel, [0.60, 0.16, 0.10, 1.0], Some(barrel), true);
    }
    let wreck = Vec2::new(-3.0, -56.0);
    push_prop(&mut s.props, MeshId::BurntCar, wreck, 0.7, Vec3::splat(1.1), [0.85, 0.82, 0.80, 1.0], Some(Vec3::new(2.9, 1.6, 4.3)), true);

    let mut yard = Yard::default();
    for spot in KITS {
        yard.add(spot, |b| push_raw(&mut s.props, MeshId::Box, b.min, Quat::IDENTITY, Vec3::ZERO, [1.0; 4], Some(b), true, 0.0, b.min));
    }
    // It went through the ice some other winter
    let sunk = Vec3::new(LAKE.0.x - 5.0, 0.15 - DEPTH, LAKE.0.y - 5.0);
    push_raw(&mut s.props, MeshId::Saloon, sunk, Quat::from_euler(glam::EulerRot::YXZ, 0.8, 0.12, 0.16), Vec3::splat(1.1), [0.12, 0.22, 0.24, 1.0], None, false, 3.4, sunk);

    // Stones on the shore, pines in the yards and the woods around
    let free = |s: &Street, town: &Town, p: Vec2, room: f32| {
        lake(p.x, p.y) > 1.10 && street_gap(p.x, p.y) > 2.0 && ENTRIES.iter().all(|e| e.distance(p) > 5.0)
            && !town.buildings.iter().any(|b| b.holds(p, room + 1.4))
            && KITS.iter().all(|k| k.at.distance(Vec3::new(p.x, 0.0, p.y)) > 8.0)
            && !s.props.iter().filter_map(|q| q.collider.as_ref()).any(|c| c.intersects_circle_xz(p, room + 1.0))
    };
    let mut planted = 0;
    for k in 0..1400 {
        let p = Vec2::new(rng.gen_range(-72.0..72.0), rng.gen_range(-72.0..72.0f32));
        let (stone, size) = (lake(p.x, p.y) < 1.35, rng.gen_range(0.8..1.6f32));
        if planted >= 74 || !free(&s, &town, p, if stone { 1.2 } else { 2.2 }) {
            continue;
        }
        planted += 1;
        if stone && k % 3 != 0 {
            push_prop(&mut s.props, MeshId::Rock, p, k as f32, Vec3::splat(size), [0.62, 0.68, 0.76, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * size), true);
        } else {
            let t = rng.gen_range(0.9..1.15);
            push_prop(&mut s.props, MeshId::Tree, p, k as f32, Vec3::new(size, size * 1.15, size), [t * 1.05, t * 1.15, t * 1.25, 1.0], Some(Vec3::new(0.7, 5.0, 0.7)), true);
        }
    }
    for _ in 0..230 {
        let p = Vec2::new(rng.gen_range(-106.0..106.0), rng.gen_range(-106.0..106.0f32));
        if p.abs().max_element() > ARENA + 3.0 && street_gap(p.x, p.y) > 4.0 {
            let (w, t) = (rng.gen_range(1.1..2.0), rng.gen_range(0.9..1.15));
            push_prop(&mut s.props, MeshId::Tree, p, w * 9.0, Vec3::new(w, w * 1.2, w), [t * 1.05, t * 1.15, t * 1.25, 1.0], None, false);
        }
    }

    let mut world = World::finalize(s.props, ARENA, MapId::SnowTown, [1.0; 4]);
    world.spawn_points.extend(ENTRIES);
    world.sirens = s.sirens;
    world.fires.push(Fire { burn: Burn::Wreck, ..Fire::new(Vec3::new(wreck.x, 0.55, wreck.y), 1.3) });
    world.town = Some(town);
    world.yard = Some(Box::new(yard));
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;
    use crate::game::world::town::tests::{all_within_reach, windows_open};

    fn scene() -> World {
        set_ground_profile(GroundProfile::SnowTown);
        World::generate(MapId::SnowTown)
    }

    #[test]
    fn everything_can_be_reached_on_foot() {
        let world = scene();
        let nav = Nav::new(&world);
        all_within_reach(&world, nav, START);
    }

    #[test]
    fn windows_let_bullets_through() {
        windows_open(&scene());
    }

    #[test]
    fn houses_stand_apart_off_the_streets_and_the_lake() {
        let world = scene();
        let town = world.town.as_ref().unwrap();
        for (i, b) in town.buildings.iter().enumerate() {
            for q in &town.buildings[..i] {
                assert!(!(b.lo - 1.0).max(q.lo).cmplt((b.hi + 1.0).min(q.hi)).all(), "{} and {}", b.at, q.at);
            }
            for c in [b.lo, b.hi, Vec2::new(b.lo.x, b.hi.y), Vec2::new(b.hi.x, b.lo.y)] {
                assert!(street_gap(c.x, c.y) > 1.0 && lake(c.x, c.y) > 1.05 && c.abs().max_element() < ARENA - 1.0, "{:?} {}", b.kind, b.at);
            }
            for p in world.props.iter().filter_map(|p| p.collider.as_ref()) {
                let over = b.lo.cmplt(Vec2::new(p.max.x, p.max.z)).all() && b.hi.cmpgt(Vec2::new(p.min.x, p.min.z)).all();
                assert!(!over, "{p:?} is in {}", b.at);
            }
        }
    }

    /// The floors of the ambulance work next to buildings that have their own.
    #[test]
    fn the_back_of_the_ambulance_holds_whoever_climbs_in() {
        let world = scene();
        let at = KITS[0].at;
        let inside = Vec2::new(at.x, at.z + 1.5);
        assert!((world.tread(inside, 0.6, 0.016) - 0.87).abs() < 0.02, "{}", world.tread(inside, 0.6, 0.016));
        assert_eq!(world.tread(START, 0.0, 0.016), 0.0);
    }
}
