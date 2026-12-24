//! OMAHA BEACH, 6 June 1944: obstacles on the sand, wire on the shingle, nests and cannons on the
//! bluff, and the fleet on the horizon.
use std::f32::consts::PI;

use glam::{Quat, Vec2, Vec3};

use super::{push_prop, push_visual, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::normandy::{CASEMATE, GUNS, LINTEL, NESTS, PILLBOX, SHORE, SILL};
use crate::game::models::terrain_height;
use wiel_engine::math::Aabb;

pub const ARENA: f32 = 145.0;
const WALK: f32 = 138.0;
/// Lanes of the landing craft: free of obstacles.
pub const LANES: [f32; 6] = [-80.0, -48.0, -16.0, 14.0, 46.0, 78.0];
/// Lane of the player's boat.
pub const OURS: usize = 2;

/// Riflemen in the trenches: on the flat, half way up and on the edge.
pub fn posts() -> impl Iterator<Item = Vec2> {
    [(-74.0f32, 20.0f32), (-39.0, 24.0), (-3.0, 19.0), (38.0, 24.0), (78.0, 20.0), (-75.0, 52.0), (-8.0, 52.0), (36.0, 56.0), (76.0, 52.0)]
        .into_iter()
        .flat_map(|(x, z)| [-1.7f32, 1.7].map(|d| Vec2::new(x + d, z + 1.5)))
}

/// Solid without a model: `half` around `c`.
fn block(props: &mut Vec<StaticProp>, c: Vec3, half: Vec3) {
    push_visual(props, MeshId::Box, c, Quat::IDENTITY, Vec3::ZERO, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.collider = Some(Aabb { min: c - half, max: c + half });
        p.blocks_bullets = true;
    }
}

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(520);
    let y = |x: f32, z: f32| terrain_height(x, z);
    let big = |props: &mut Vec<StaticProp>, mesh, pos: Vec3, yaw: f32, radius: f32| {
        push_visual(props, mesh, pos, Quat::from_rotation_y(yaw), Vec3::ONE, [1.0; 4]);
        if let Some(p) = props.last_mut() {
            p.radius = radius;
        }
    };
    big(&mut props, MeshId::TerrainNormandy, Vec3::ZERO, 0.0, 1300.0);
    big(&mut props, MeshId::Seabed, Vec3::ZERO, 0.0, 2400.0);

    // 1. The fleet: destroyers close in, transports behind, balloons over them
    for (x, z, yaw) in [(-300.0, -520.0, 1.45), (60.0, -600.0, 1.75), (420.0, -560.0, -1.5)] {
        big(&mut props, MeshId::Destroyer, Vec3::new(x, 0.0, z), yaw, 62.0);
    }
    for (x, z, yaw) in [(-560.0, -820.0, 0.3), (-190.0, -900.0, 0.1), (210.0, -860.0, -0.2), (560.0, -930.0, -0.1)] {
        big(&mut props, MeshId::CargoShip, Vec3::new(x, 0.0, z), yaw, 110.0);
    }
    for (k, (x, z)) in [(-300.0f32, -480.0f32), (-170.0, -640.0), (40.0, -540.0), (190.0, -700.0), (410.0, -500.0), (-440.0, -700.0), (-60.0, -760.0), (330.0, -780.0)].into_iter().enumerate() {
        big(&mut props, MeshId::Balloon, Vec3::new(x, 78.0 + (k * 7 % 4) as f32 * 6.0, z), 0.9 + 0.1 * k as f32, 90.0);
    }

    // 2. Obstacles in rows on the sand, with lanes for the boats
    let lane = |x: f32, w: f32| LANES.iter().any(|l| (x - l).abs() < w);
    for (row, z) in [SHORE + 13.0, SHORE + 24.0, SHORE + 36.0, SHORE + 49.0].into_iter().enumerate() {
        for k in 0..42 {
            let x = -124.0 + k as f32 * 6.1 + (row % 2) as f32 * 3.0;
            if lane(x, if row < 2 { 4.6 } else { 2.4 }) {
                continue;
            }
            let (jx, jz) = ((k * 7 % 5) as f32 * 0.5 - 1.0, (k * 11 % 7) as f32 * 0.6 - 1.8);
            let p = Vec2::new(x + jx, z + jz);
            let turn = k as f32 * 0.9 + row as f32;
            match (row, k % 5) {
                (0, 0 | 3) => push_prop(&mut props, MeshId::BelgianGate, p, (k % 3) as f32 * 0.12 - 0.1, Vec3::ONE, [1.0; 4], Some(Vec3::new(3.4, 2.2, 2.2)), false),
                (0 | 1, 1 | 4) => push_prop(&mut props, MeshId::MinedStake, p, (k % 4) as f32 * 0.1 - 0.15, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.7, 1.2, 1.8)), false),
                _ => push_prop(&mut props, MeshId::Hedgehog, p, turn, Vec3::ONE, [1.0; 4], Some(Vec3::new(1.3, 1.3, 1.3)), true),
            }
            if let Some(prop) = props.last_mut() {
                prop.radius = 3.2;
            }
        }
    }

    // 3. Wire behind the shingle, with the gaps that the engineers blew
    for k in 0..34 {
        let x = -126.0 + k as f32 * 7.6;
        let gap = lane(x, 5.4);
        if gap {
            continue;
        }
        let z = SHORE + 82.0 + (k % 3) as f32 * 0.8;
        big(&mut props, MeshId::BarbedWire, Vec3::new(x, y(x, z), z), (k % 5) as f32 * 0.05 - 0.1, 4.2);
    }

    // 4. Nests: concrete with a real embrasure, or a ring of sandbags
    let bags = Vec3::new(2.3, 1.0, 0.82);
    let sand = [1.02, 0.98, 0.86, 1.0];
    for (p, concrete) in NESTS {
        let floor = y(p.x, p.y);
        if concrete {
            big(&mut props, MeshId::Pillbox, Vec3::new(p.x, floor, p.y), PI, 4.6);
            let (w, l) = (PILLBOX.x * 0.5, PILLBOX.z * 0.5);
            let at = |x: f32, y: f32, z: f32| Vec3::new(p.x + x, floor + y, p.y + z);
            // The room stays open for whoever mans the gun: they never leave it.
            block(&mut props, at(0.0, SILL * 0.5, -l + 0.37), Vec3::new(w, SILL * 0.5, 0.37));
            block(&mut props, at(0.0, (LINTEL + PILLBOX.y) * 0.5 + 0.2, 0.0), Vec3::new(w, (PILLBOX.y - LINTEL) * 0.5 + 0.2, l));
            for s in [-1.0f32, 1.0] {
                block(&mut props, at(s * (w - 0.37), PILLBOX.y * 0.5, 0.0), Vec3::new(0.37, PILLBOX.y * 0.5, l));
                block(&mut props, at(s * (w - 0.75), PILLBOX.y * 0.5, -l + 0.37), Vec3::new(0.75, PILLBOX.y * 0.5, 0.37));
            }
            block(&mut props, at(0.0, PILLBOX.y * 0.5, l - 0.3), Vec3::new(w, PILLBOX.y * 0.5, 0.3));
        } else {
            for k in 0..7 {
                let a = PI + (k as f32 - 3.0) * 0.62;
                let d = Vec2::new(a.sin(), a.cos());
                push_prop(&mut props, MeshId::Sandbag, p + d * 2.5, a, Vec3::new(1.0, 1.05, 1.0), sand, Some(bags), true);
            }
            push_prop(&mut props, MeshId::AmmoStack, p + Vec2::new(1.2, 1.6), 0.4, Vec3::ONE, [0.62, 0.62, 0.50, 1.0], None, false);
        }
    }

    // 5. Casemates of the cannons. The battle draws what aims.
    for p in GUNS {
        let floor = y(p.x, p.y);
        big(&mut props, MeshId::Casemate, Vec3::new(p.x, floor, p.y), PI, 8.0);
        let (w, l) = (CASEMATE.x * 0.5, CASEMATE.z * 0.5);
        let at = |x: f32, y: f32, z: f32| Vec3::new(p.x + x, floor + y, p.y + z);
        for s in [-1.0f32, 1.0] {
            block(&mut props, at(s * (w - 0.7), CASEMATE.y * 0.5, 0.0), Vec3::new(0.75, CASEMATE.y * 0.5, l));
        }
        block(&mut props, at(0.0, CASEMATE.y * 0.5, l - 0.5), Vec3::new(w, CASEMATE.y * 0.5, 0.5));
        block(&mut props, at(0.0, 0.38, -l + 0.7), Vec3::new(w, 0.38, 0.4));
        block(&mut props, at(0.0, CASEMATE.y + 0.5, 0.0), Vec3::new(w, 0.55, l));
        // The cannon itself: nobody walks through it
        block(&mut props, at(0.0, 0.9, 0.2), Vec3::new(0.7, 0.9, 1.4));
    }

    // 6. Trenches: bags in front of every pair of riflemen
    let mut last = Vec2::INFINITY;
    for (k, p) in posts().enumerate() {
        if k % 2 == 0 {
            last = p;
            continue;
        }
        let c = (last + p) * 0.5 - Vec2::new(0.0, 1.5);
        for i in -1..=1 {
            push_prop(&mut props, MeshId::Sandbag, c + Vec2::new(i as f32 * 2.15, (i as f32).abs() * 0.4), PI + i as f32 * 0.2, Vec3::new(1.0, 1.02, 1.0), sand, Some(bags), true);
        }
    }

    // 7. Fields over the bluff: a shelled farm, stores and what is left of the hedges
    for (x, z, yaw) in [(-52.0f32, 104.0f32, 0.2f32), (-44.0, 110.0, 1.7), (46.0, 106.0, -0.2), (55.0, 112.0, 1.4)] {
        push_prop(&mut props, MeshId::HouseWall, Vec2::new(x, z), yaw, Vec3::ONE, [1.0, 0.96, 0.88, 1.0], Some(Vec3::new(5.0, 3.0, 0.8)), true);
        if let Some(p) = props.last_mut() {
            p.radius = 5.0;
        }
        push_prop(&mut props, MeshId::RuinWall, Vec2::new(x + 4.0, z - 6.0), yaw + 1.2, Vec3::ONE, [1.0, 0.95, 0.86, 1.0], Some(Vec3::new(4.0, 2.4, 0.72)), true);
        push_visual(&mut props, MeshId::Rubble, Vec3::new(x + 1.0, y(x + 1.0, z - 3.0), z - 3.0), Quat::from_rotation_y(yaw), Vec3::splat(1.3), [1.0, 0.94, 0.84, 1.0]);
    }
    for (x, z) in [(-64.0f32, 84.0f32), (-62.4, 84.6), (12.0, 87.0), (13.6, 86.6), (64.0, 86.0), (-20.0, 90.0)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), x * 0.3, Vec3::ONE, [0.72, 0.74, 0.60, 1.0], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }
    for k in 0..46 {
        let p = Vec2::new(-134.0 + (k * 37 % 268) as f32, 92.0 + (k * 23 % 44) as f32);
        let s = 0.85 + (k * 7 % 5) as f32 * 0.12;
        let trunk = Some(Vec3::new(0.5, 4.0, 0.5));
        let near_farm = (p.x.abs() - 49.0).abs() < 13.0 && p.y < 118.0;
        if near_farm || GUNS.iter().any(|g| g.distance(p) < 12.0) {
            continue;
        }
        let mesh = if k % 3 == 0 { MeshId::DeadTree } else { MeshId::StreetTree };
        push_prop(&mut props, mesh, p, k as f32, Vec3::splat(s), [1.0; 4], trunk, true);
        if let Some(prop) = props.last_mut() {
            prop.center.y = prop.transform.position.y + 3.0 * s;
            prop.radius = 5.5 * s;
        }
    }
    // Trees beyond the reach of the player, up to the horizon
    for k in 0..70 {
        let a = 0.15 + (k * 29 % 70) as f32 / 70.0 * (PI - 0.3);
        let r = 165.0 + (k * 13 % 17) as f32 * 9.0;
        let p = Vec2::new(a.cos() * r * 1.3, a.sin() * r);
        if p.y < 78.0 {
            continue;
        }
        push_visual(&mut props, MeshId::StreetTree, Vec3::new(p.x, y(p.x, p.y), p.y), Quat::from_rotation_y(k as f32), Vec3::splat(1.2), [0.92, 0.96, 0.88, 1.0]);
        if let Some(prop) = props.last_mut() {
            prop.center.y += 3.5;
            prop.radius = 6.5;
        }
    }

    let mut world = World::finalize(props, ARENA, MapId::Normandy, [0.86, 0.90, 0.84, 1.0]);
    world.walk_half = WALK;
    // Reserves come over the edge of the bluff and down the two valleys.
    world.spawn_points = vec![
        Vec2::new(-39.0, 92.0), Vec2::new(38.0, 94.0), Vec2::new(-98.0, 88.0), Vec2::new(99.0, 88.0), Vec2::new(-20.0, 100.0), Vec2::new(18.0, 100.0),
        Vec2::new(-39.0, 66.0), Vec2::new(38.0, 68.0),
    ];
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    #[test]
    fn the_way_from_the_boats_to_the_top_is_open() {
        set_ground_profile(GroundProfile::Normandy);
        let world = World::generate(MapId::Normandy);
        let mut nav = Nav::new(&world);
        let ashore = Vec2::new(LANES[OURS], SHORE + 2.0);
        for from in &world.spawn_points {
            let mut p = world.resolve_circle(*from, 0.75);
            for _ in 0..3200 {
                p = world.resolve_circle(p + nav.steer(p, ashore) * 0.1, 0.42);
            }
            assert!(p.distance(ashore) < 2.0, "from {from}: stuck at {p}");
        }
        for x in LANES {
            for s in 0..12 {
                let p = Vec2::new(x, SHORE + s as f32);
                assert!(world.resolve_circle(p, 1.2).distance(p) < 1e-3, "lane {x} is taken at {p}");
            }
        }
    }

    #[test]
    fn whoever_mans_a_nest_can_shoot_out_of_it() {
        set_ground_profile(GroundProfile::Normandy);
        let world = World::generate(MapId::Normandy);
        for (p, _) in NESTS {
            let from = Vec3::new(p.x, terrain_height(p.x, p.y) + 1.42, p.y - 0.4);
            for x in [-20.0f32, 0.0, 20.0] {
                let to = Vec3::new(p.x * 0.85 + x, 1.6, SHORE + 8.0);
                let d = to - from;
                assert!(world.trace(from, d.normalize(), d.length() - 1.0).is_none(), "{p} toward {to}: {:?}", world.trace(from, d.normalize(), d.length() - 1.0));
            }
        }
    }
}
