//! HOSPITAL SIEGE: the end of an avenue at night. MERCY HOSPITAL stands alone in the middle, the
//! police close every street around it, and the houses of the city are behind them. The hospital is
//! a building of `town.rs`, so it is walked, seen and shot through floor by floor.

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::math::Aabb;

use super::city::{push_block, push_raw};
use super::town::{Town, Yard};
use super::wallstreet::{far, row};
use super::{push_prop, SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::checkpoint::BARRIER_LEN;
use crate::game::models::town::{Kind, STOREY};

pub const ARENA: f32 = 56.0;
const PI: f32 = std::f32::consts::PI;
const FRAC_PI_2: f32 = PI * 0.5;
const WHITE: [f32; 4] = [1.0; 4];
/// Middle of the hospital, which looks to +Z.
pub const HOSPITAL: Vec2 = Vec2::new(0.0, -4.0);
/// Paved over the slabs: the square in front of the hospital and its yards.
pub const LOTS: [((f32, f32), (f32, f32)); 3] = [((-31.0, 7.5), (-10.0, 20.0)), ((12.0, 7.5), (31.0, 20.0)), ((-16.0, -20.5), (16.0, -15.5))];
/// Edges of the blocks around: the avenue, the side streets and the streets in front and behind.
const AVENUE: f32 = 10.0;
const NEAR: f32 = 33.0;
const OUTER: f32 = 51.0;
const SOUTH: f32 = 39.0;
const BLOCK: f32 = 21.0;

/// Where the vehicles of the convoy stop, and how they look: the truck of the team first.
pub const PARKED: [(Vec2, f32); 3] = [(Vec2::new(1.6, 29.6), PI + 0.10), (Vec2::new(9.6, 27.2), 2.25), (Vec2::new(-6.8, 33.6), PI + 0.55)];
/// Half size and height of the armored truck and of a cruiser.
const TRUCK: Vec3 = Vec3::new(1.12, 2.7, 3.2);
const CRUISER: Vec3 = Vec3::new(1.05, 1.5, 2.6);

/// Gunmen: place in the hospital, floor and where they look.
const GUNMEN: [(f32, f32, u8, f32); 17] = [
    // Ground floor: lobby, first aid, office, corridor, back rooms
    (-6.2, -4.0, 0, 0.8),
    (1.0, 6.6, 0, -0.6),
    (7.6, 8.4, 0, -FRAC_PI_2),
    (15.6, 8.6, 0, PI),
    (15.8, -0.2, 0, -FRAC_PI_2),
    (-13.2, 0.0, 0, FRAC_PI_2),
    (-2.0, -8.0, 0, 0.0),
    (6.6, -8.6, 0, -0.4),
    (15.2, -8.6, 0, -FRAC_PI_2),
    // Floor above: stairs, corridor, wards, office and theater
    (-9.2, -8.8, 1, -FRAC_PI_2),
    (15.6, -0.2, 1, -FRAC_PI_2),
    (2.4, 8.6, 1, -2.4),
    (-6.2, -8.8, 1, 0.6),
    (5.0, 8.8, 1, 2.6),
    (15.8, 8.6, 1, -2.4),
    (5.0, -8.8, 1, 0.5),
    (15.6, -6.0, 1, -FRAC_PI_2),
];

/// Feet and heading of every gunman.
pub fn gunmen() -> impl Iterator<Item = (Vec3, f32)> {
    GUNMEN.into_iter().map(|(x, z, k, yaw)| (Vec3::new(HOSPITAL.x + x, k as f32 * STOREY, HOSPITAL.y + z), yaw))
}

fn city(s: &mut Yard, rng: &mut StdRng) {
    use MeshId::{Brownstone, Masonry, OfficeRibs, SkylineDeco, SkylineSlab, Tenement};
    let props = &mut s.props;
    let (east, west) = (Vec2::X, Vec2::NEG_X);
    // The avenue of the arrival
    row(props, rng, Vec2::new(AVENUE, SOUTH), Vec2::Y, -FRAC_PI_2, &[Masonry, Tenement, Brownstone, OfficeRibs, Tenement, Masonry]);
    row(props, rng, Vec2::new(-AVENUE, SOUTH), Vec2::Y, FRAC_PI_2, &[Tenement, Brownstone, OfficeRibs, Tenement, Masonry, Brownstone]);
    for (dir, e) in [(east, 1.0f32), (west, -1.0)] {
        // Beyond the side streets, looking at the hospital from both sides
        row(props, rng, Vec2::new(e * OUTER, if e > 0.0 { -BLOCK } else { BLOCK }), Vec2::Y * e, -e * FRAC_PI_2, &[Masonry, Tenement]);
        row(props, rng, Vec2::new(e * (OUTER + 21.0), BLOCK), dir, 0.0, &[Tenement, OfficeRibs]);
        row(props, rng, Vec2::new(e * (OUTER + 21.0), -BLOCK), dir, PI, &[Brownstone, OfficeRibs]);
        // The streets in front and behind go on
        row(props, rng, Vec2::new(e * OUTER, SOUTH), dir, PI, &[Masonry, Tenement, Brownstone, OfficeRibs]);
        row(props, rng, Vec2::new(e * OUTER, -SOUTH), dir, 0.0, &[Tenement, OfficeRibs, Masonry]);
        // And the side streets to the south and to the north
        row(props, rng, Vec2::new(e * OUTER, if e > 0.0 { SOUTH + 21.0 } else { SOUTH + 21.0 + 60.0 }), Vec2::Y * e, -e * FRAC_PI_2, &[Tenement, Brownstone, OfficeRibs]);
    }
    // Behind the hospital
    row(props, rng, Vec2::new(-NEAR, -SOUTH), east, 0.0, &[Brownstone, Tenement, OfficeRibs]);
    for (a, b) in [
        ((AVENUE, SOUTH), (NEAR, 150.0)), ((-NEAR, SOUTH), (-AVENUE, 150.0)),
        ((OUTER, SOUTH), (150.0, 150.0)), ((-150.0, SOUTH), (-OUTER, 150.0)),
        ((OUTER, -BLOCK), (150.0, BLOCK)), ((-150.0, -BLOCK), (-OUTER, BLOCK)),
        ((OUTER, -150.0), (150.0, -SOUTH)), ((-150.0, -150.0), (-OUTER, -SOUTH)),
        ((-NEAR, -150.0), (NEAR, -SOUTH)),
    ] {
        push_block(props, Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
    }
    let cold = |k: f32| [0.85 * k, 0.95 * k, 1.12 * k, 1.0];
    for (mesh, x, z, h, k) in [
        (SkylineDeco, 8.0, -150.0, 1.0, 0.9), (SkylineSlab, -40.0, -120.0, 1.1, 0.8), (SkylineSlab, 46.0, -130.0, 0.95, 0.75),
        (SkylineSlab, 120.0, -70.0, 1.0, 0.8), (SkylineDeco, 160.0, 20.0, 0.9, 0.85), (SkylineSlab, -125.0, -60.0, 1.15, 0.75),
        (SkylineSlab, -150.0, 25.0, 0.95, 0.8), (SkylineSlab, 60.0, 190.0, 1.1, 0.8), (SkylineDeco, -40.0, 210.0, 1.0, 0.85),
    ] {
        far(props, mesh, Vec2::new(x, z), Vec3::new(1.0, h, 1.0), 0.0, cold(k));
    }
}

/// Box of something that is drawn elsewhere.
fn unseen(s: &mut Yard, aabb: Aabb) {
    let p = Vec3::new((aabb.min.x + aabb.max.x) * 0.5, 0.0, (aabb.min.z + aabb.max.z) * 0.5);
    push_raw(&mut s.props, MeshId::Box, p, Quat::IDENTITY, Vec3::ZERO, [0.0; 4], Some(aabb), true, 0.0, Vec3::ZERO);
}

/// The police line: cruisers across the streets, barriers around the square and more help behind.
fn cordon(s: &mut Yard) {
    use MeshId::{Ambulance, FireTruck, JerseyBarrier, PoliceCruiser, StripedBarrier};
    let barrier = Some(Vec3::new(BARRIER_LEN, 0.95, 0.62));
    // In front, with a way through in the middle
    for (k, x) in [-24.5f32, -21.2, -17.9, -10.6, -7.3, 7.3, 10.6, 17.9, 21.2, 24.5].into_iter().enumerate() {
        s.put(StripedBarrier, x, 22.6 + 0.12 * (k % 2) as f32, 0.03 * (k as f32 - 4.5), barrier, false);
    }
    // Along the sides and behind
    for e in [-1.0f32, 1.0] {
        for z in [-14.0f32, -10.6, 2.0, 5.4, 15.0] {
            s.put(StripedBarrier, e * 32.0, z, FRAC_PI_2, barrier, false);
        }
        for x in [6.0f32, 9.4, 20.0, 23.4] {
            s.put(StripedBarrier, e * x, -22.4, 0.0, barrier, false);
        }
        // Nobody gets in from the rest of the city
        for k in 0..4 {
            let u = (k as f32 - 1.5) * 3.15;
            s.put(JerseyBarrier, e * 53.0, 30.0 + u, FRAC_PI_2, barrier, false);
            s.put(JerseyBarrier, e * 53.0, -30.0 + u, FRAC_PI_2, barrier, false);
            s.put(JerseyBarrier, e * 42.0 + u, 53.0, 0.0, barrier, false);
            s.put(JerseyBarrier, e * 42.0 + u, -53.0, 0.0, barrier, false);
        }
    }
    let red = [0.42, 0.06, 0.05, 1.0];
    for (mesh, x, z, yaw, color) in [
        (PoliceCruiser, -14.2, 25.6, 1.25, WHITE),
        (PoliceCruiser, 15.0, 25.8, -1.15, WHITE),
        (PoliceCruiser, -27.6, 26.6, 0.75, WHITE),
        (PoliceCruiser, 28.0, 26.4, -0.85, WHITE),
        (PoliceCruiser, -38.6, 4.5, 0.35, WHITE),
        (PoliceCruiser, 38.6, -4.0, PI + 0.3, WHITE),
        (PoliceCruiser, -12.0, -26.6, 1.9, WHITE),
        (PoliceCruiser, 13.0, -26.4, -1.8, WHITE),
        (PoliceCruiser, -46.0, 30.0, 0.2, WHITE),
        (PoliceCruiser, 46.4, 29.0, -0.25, WHITE),
        (Ambulance, 21.5, 33.0, -FRAC_PI_2 - 0.08, WHITE),
        (Ambulance, -20.5, 33.2, FRAC_PI_2 + 0.10, WHITE),
        (FireTruck, -36.0, 33.4, FRAC_PI_2, WHITE),
        // Of those who were in the hospital when it happened
        (MeshId::Saloon, -27.0, 14.0, 0.0, [0.52, 0.53, 0.52, 1.0]),
        (MeshId::Suv, -23.4, 13.6, PI, [0.07, 0.10, 0.26, 1.0]),
        (MeshId::Hatchback, -16.2, 14.2, 0.0, red),
        (MeshId::Pickup, 18.0, 13.8, PI, [0.13, 0.24, 0.22, 1.0]),
        (MeshId::Saloon, 25.4, 14.2, 0.0, [0.30, 0.31, 0.33, 1.0]),
        (Ambulance, 9.6, 11.6, FRAC_PI_2 + 0.05, WHITE),
    ] {
        s.vehicle(mesh, x, z, yaw, color);
    }
    // The convoy draws itself: here are only its boxes
    for (k, (p, yaw)) in PARKED.into_iter().enumerate() {
        let half = if k == 0 { TRUCK } else { CRUISER };
        let (sin, cos) = (yaw.sin().abs(), yaw.cos().abs());
        let e = Vec2::new(half.x * cos + half.z * sin, half.x * sin + half.z * cos) * 0.92;
        let aabb = Aabb { min: Vec3::new(p.x - e.x, 0.0, p.y - e.y), max: Vec3::new(p.x + e.x, half.y, p.y + e.y) };
        unseen(s, aabb);
    }
    // Columns of the canopy
    for x in [-5.7f32, 1.7] {
        let c = Vec3::new(HOSPITAL.x + x, 0.0, HOSPITAL.y + 13.64);
        unseen(s, Aabb { min: c - Vec3::new(0.14, 0.0, 0.14), max: c + Vec3::new(0.14, 2.78, 0.14) });
    }
}

fn street(s: &mut Yard, rng: &mut StdRng) {
    let mut lamp = |x: f32, z: f32, yaw: f32| push_prop(&mut s.props, MeshId::StreetLamp, Vec2::new(x, z), yaw, Vec3::splat(1.1), WHITE, Some(Vec3::new(0.4, 8.0, 0.4)), false);
    for e in [-1.0f32, 1.0] {
        for x in [13.0f32, 31.0] {
            lamp(e * x, 36.8, 0.0);
            lamp(e * x, -23.2, PI);
        }
        for z in [48.0f32, 66.0, 84.0, 102.0] {
            lamp(e * 7.8, z, -e * FRAC_PI_2);
        }
        lamp(e * 35.2, 10.0, e * FRAC_PI_2);
        lamp(e * 35.2, -12.0, e * FRAC_PI_2);
    }
    for (x, z, yaw) in [(-9.5, 9.4, 0.0), (-13.5, 9.4, 0.0), (22.0, -9.0, -FRAC_PI_2), (-22.0, -6.0, FRAC_PI_2)] {
        s.put(MeshId::Bench, x, z, yaw, Some(Vec3::new(1.8, 0.8, 0.6)), false);
    }
    for (x, z, yaw) in [(9.0, -18.0, 0.0), (12.2, -18.0, 0.0), (-20.4, -13.0, FRAC_PI_2)] {
        s.put(MeshId::Dumpster, x, z, yaw, Some(Vec3::new(2.0, 1.3, 1.2)), true);
    }
    // Something to come closer behind: planters along the way in
    for (x, z) in [(-6.4f32, 14.6f32), (3.4, 14.6), (-6.4, 18.4), (3.4, 18.4)] {
        push_prop(&mut s.props, MeshId::Box, Vec2::new(x, z), 0.0, Vec3::new(1.9, 0.95, 0.9), [0.34, 0.33, 0.31, 1.0], Some(Vec3::new(1.9, 0.95, 0.9)), true);
        for d in [-0.5f32, 0.5] {
            push_prop(&mut s.props, MeshId::Fern, Vec2::new(x + d, z), rng.gen_range(0.0..6.28), Vec3::splat(0.55), WHITE, None, false);
            if let Some(p) = s.props.last_mut() {
                let up = Vec3::Y * 0.92;
                p.transform.position += up;
                p.center += up;
                p.instance = wiel_engine::types::InstanceRaw::new(glam::Mat4::from_scale_rotation_translation(p.transform.scale, p.transform.rotation, p.transform.position), p.color);
            }
        }
    }
    for (x, z) in [(-24.0f32, -3.0f32), (-24.5, -14.0), (24.0, -2.0), (24.6, -14.5), (-28.0, 2.5), (28.4, 3.0), (-29.5, 21.2), (29.6, 21.0)] {
        push_prop(&mut s.props, MeshId::StreetTree, Vec2::new(x, z), rng.gen_range(0.0..6.28), Vec3::splat(rng.gen_range(0.8..1.0)), WHITE, Some(Vec3::new(0.6, 5.0, 0.6)), true);
    }
}

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0x51E6_2026);
    let mut town = Box::new(Town::new());
    town.build(Kind::Mercy, (HOSPITAL.x, HOSPITAL.y), 0, [1.0; 3]);
    let mut s = Yard { props: Vec::with_capacity(260), sirens: Vec::with_capacity(16) };
    city(&mut s, &mut rng);
    cordon(&mut s);
    street(&mut s, &mut rng);
    let mut world = World::finalize(s.props, ARENA, MapId::Siege, WHITE);
    // Where whoever comes from outside would come in: every street of the square
    world.spawn_points.extend([Vec2::new(-49.0, 27.0), Vec2::new(49.0, 33.0), Vec2::new(-49.0, -30.0), Vec2::new(49.0, -30.0)]);
    world.sirens = s.sirens;
    // Floodlights of the police on the front of the hospital
    for x in [-12.0f32, 9.0] {
        world.spill_lights.push(SpillLight { pos: Vec3::new(x, 4.5, 14.0), radius: 19.0, color: [0.92, 0.96, 1.0], intensity: 1.5 });
    }
    world.town = Some(town);
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    fn scene() -> (World, Nav) {
        set_ground_profile(GroundProfile::Town);
        let world = World::generate(MapId::Siege);
        let nav = Nav::new(&world);
        (world, nav)
    }

    #[test]
    fn every_room_window_and_gunman_can_be_reached_from_the_convoy() {
        let (world, mut nav) = scene();
        let town = world.town.as_ref().unwrap();
        let free: Vec<_> = gunmen().map(|g| nav.is_free_at(g.0)).collect();
        let reach = nav.floors.as_mut().unwrap().reach(Vec3::new(-0.5, 0.0, 24.5));
        let mut lost = Vec::new();
        for p in &town.ports {
            if !reach(p.post) {
                lost.push(format!("floor {} port at {}", p.storey, p.post));
            }
        }
        for (k, (g, _)) in gunmen().enumerate() {
            let there = world.settle(Vec2::new(g.x, g.z), 0.38, g.y);
            if !free[k] || !reach(g) || there.distance(Vec2::new(g.x, g.z)) > 0.02 {
                lost.push(format!("gunman {k} at {g}, pushed to {there}"));
            }
        }
        for e in &world.spawn_points {
            if !reach(Vec3::new(e.x, 0.0, e.y)) {
                lost.push(format!("entry {e}"));
            }
        }
        assert!(lost.is_empty(), "{}", lost.join("\n"));
    }

    #[test]
    fn the_hospital_has_three_ways_in_and_nothing_stands_in_it() {
        let (world, _) = scene();
        let town = world.town.as_ref().unwrap();
        let b = &town.buildings[0];
        assert_eq!(town.ports.iter().filter(|p| p.door).count(), 3);
        for p in world.props.iter().filter_map(|p| p.collider.as_ref()) {
            let over = b.lo.cmplt(Vec2::new(p.max.x, p.max.z)).all() && b.hi.cmpgt(Vec2::new(p.min.x, p.min.z)).all();
            assert!(!over, "{p:?} is in the hospital");
        }
        for w in town.ports.iter().filter(|p| !p.door) {
            let eye = w.post + Vec3::Y * 1.45;
            assert!(town.trace(eye, Vec3::new(w.out.x, 0.0, w.out.y), 1.6).is_none(), "{} does not open", w.post);
            assert!(town.trace(eye, Vec3::NEG_Y, 1.4).is_none(), "furniture at {}", w.post);
        }
    }

    #[test]
    fn nobody_inside_sees_the_team_behind_the_police_line() {
        let (world, nav) = scene();
        let seen = |g: Vec3| [-5.0f32, -3.5, -2.0, -0.5].iter().any(|&x| [23.4f32, 25.0, 26.5].iter().any(|&z| world.in_sight(g + Vec3::Y * 1.45, Vec3::new(x, 1.2, z))));
        let mut open = Vec::new();
        for (k, (g, _)) in gunmen().enumerate().filter(|g| seen(g.1.0)) {
            // Where they would be hidden
            let near = (0..400).map(|i| g + Vec3::new((i % 20) as f32 * 0.4 - 4.0, 0.0, (i / 20) as f32 * 0.4 - 4.0));
            let near = near.filter(|&p| nav.is_free_at(p) && nav.clear_to(g, p) && !seen(p) && world.settle(Vec2::new(p.x, p.z), 0.38, p.y).distance(Vec2::new(p.x, p.z)) < 0.01);
            let best = near.min_by(|a, b| a.distance(g).total_cmp(&b.distance(g))).map(|p| p - Vec3::new(HOSPITAL.x, 0.0, HOSPITAL.y));
            open.push(format!("gunman {k} at {} is seen; hidden at {best:?}", g - Vec3::new(HOSPITAL.x, 0.0, HOSPITAL.y)));
        }
        assert!(open.is_empty(), "{}", open.join("\n"));
    }
}
