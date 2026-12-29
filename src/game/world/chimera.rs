//! CHIMERA: a colony that is just being founded, a lake and, to the south, an excavation.
use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::refinery::Set;
use super::{SirenKind, Siren, SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::chimera::{lake, CAMP, DIG, DROPSHIP, HEART, LANDER, SIZE};
use crate::game::models::terrain_height;

pub const ARENA: f32 = 90.0;
const QUARTER: f32 = std::f32::consts::FRAC_PI_2;
const HALF_TURN: f32 = std::f32::consts::PI;

/// Habitats: middle and heading. Their doors look to the middle of the colony.
const HABITATS: [(Vec2, f32); 4] = [
    (Vec2::new(-22.0, -34.0), HALF_TURN),
    (Vec2::new(24.0, -31.0), HALF_TURN),
    (Vec2::new(-22.0, 5.0), 0.0),
    (Vec2::new(12.0, 5.0), 0.0),
];
/// Where the colonists take shelter.
pub const DOORS: [Vec2; 4] = [Vec2::new(-22.0, -28.8), Vec2::new(24.0, -25.8), Vec2::new(-22.0, -0.2), Vec2::new(12.0, -0.2)];
/// Sacs that feed the organism, around it.
pub const SACS: [Vec2; 5] = [Vec2::new(-27.0, 60.0), Vec2::new(-19.0, 78.0), Vec2::new(5.0, 82.0), Vec2::new(20.0, 70.0), Vec2::new(17.0, 50.0)];

/// Where the waves come from: the pit and the crags. The lake sends its own.
const ENTRIES: [Vec2; 9] = [
    Vec2::new(-84.0, 34.0), Vec2::new(-80.0, 66.0), Vec2::new(-52.0, 84.0), Vec2::new(-30.0, 84.0), Vec2::new(30.0, 84.0),
    Vec2::new(56.0, 80.0), Vec2::new(82.0, 62.0), Vec2::new(-84.0, 4.0), Vec2::new(-70.0, 80.0),
];

pub(super) fn generate() -> World {
    let mut rng = StdRng::seed_from_u64(0xC413_E7A5);
    let mut s = Set::with_capacity(700);
    let white = [1.0; 3];

    s.put(MeshId::ChimeraLake, Vec3::ZERO, 0.0, white, 0.0, 1.0);
    if let Some(p) = s.props.last_mut() {
        p.center = Vec3::new(crate::game::models::chimera::LAKE.x, 0.0, crate::game::models::chimera::LAKE.y);
        p.radius = 38.0;
    }

    // The two ships: their hulls and their engines are obstacles, open under the ramps
    s.block(LANDER + Vec2::new(0.0, -4.0), Vec3::new(17.0, 16.0, 38.0));
    for x in [-11.5f32, 11.5] {
        s.block(LANDER + Vec2::new(x, -2.0), Vec3::new(9.0, 9.0, 24.0));
    }
    s.block(DROPSHIP - Vec2::Y * 0.4, Vec3::new(4.2, 4.5, 11.0));
    for x in [-5.1f32, 5.1] {
        s.block(DROPSHIP + Vec2::new(x, 0.6), Vec3::new(1.9, 4.0, 5.4));
    }

    // Colony
    for (p, yaw) in HABITATS {
        s.solid(MeshId::Habitat, p, yaw, white, Vec3::new(12.0, 4.2, 7.0));
    }
    s.at(MeshId::Dome, Vec2::new(-46.0, -14.0), 0.0, white, 4.0, 11.5);
    for k in -4..=4 {
        let z = k as f32 * 2.2;
        s.block(Vec2::new(-46.0, -14.0 + z), Vec3::new(2.0 * (10.2f32 * 10.2 - z * z).sqrt(), 8.0, 2.2));
    }
    s.solid(MeshId::CommShelter, Vec2::new(16.0, -13.0), 0.0, white, Vec3::new(2.5, 3.0, 5.2));
    let orange = [0.95, 0.55, 0.25];
    for (x, z, yaw, tint, n) in [(-8.0, -36.0, 0.0, orange, 1), (-36.0, -26.0, QUARTER, [0.55, 0.75, 0.90], 2), (28.0, -14.0, QUARTER, orange, 1), (-9.0, 6.0, 0.0, [0.9; 3], 1)] {
        s.container(Vec2::new(x, z), yaw, tint, n);
    }
    for (k, (x, z)) in [(-12.0, -24.0), (10.0, -24.0), (-12.0, -4.0), (6.0, -8.0), (4.0, 22.0), (-12.0, 36.0)].into_iter().enumerate() {
        let p = Vec2::new(x, z);
        s.at(MeshId::StreetLamp, p, if k % 2 == 0 { QUARTER } else { -QUARTER }, white, 3.0, 4.5);
        s.block(p, Vec3::new(0.3, 5.0, 0.3));
    }
    // A thin line of sandbags toward the excavation
    for x in [-15.0f32, -7.0, 3.0, 22.0] {
        s.solid(MeshId::Sandbag, Vec2::new(x, 13.0), 0.0, [0.92, 0.86, 0.90], Vec3::new(2.2, 1.0, 0.8));
    }
    for (x, z) in [(-14.0, -14.0), (-15.6, -13.0), (8.0, -34.0), (19.0, -20.0), (-30.0, -8.0), (5.0, 9.0), (4.5, -22.0)] {
        s.solid(MeshId::Crate, Vec2::new(x, z), if x > 0.0 { QUARTER } else { 0.0 }, [0.95; 3], Vec3::new(1.4, 1.2, 1.4));
    }

    // Excavation: the work of the survey team, abandoned as it was
    for (x, z, yaw) in [(-9.0, -7.0, 0.0), (6.0, -5.0, QUARTER)] {
        s.solid(MeshId::LabStation, DIG + Vec2::new(x, z), yaw, white, Vec3::new(2.4, 1.1, 0.9));
    }
    for (x, z) in [(-12.0, -2.0), (10.0, -9.0), (11.4, -8.0)] {
        s.solid(MeshId::Crate, DIG + Vec2::new(x, z), 0.0, [0.95; 3], Vec3::new(1.4, 1.2, 1.4));
    }
    for (x, yaw) in [(-13.0, QUARTER), (12.0, -QUARTER)] {
        let p = DIG + Vec2::new(x, 1.0);
        s.at(MeshId::StreetLamp, p, yaw, white, 3.0, 4.5);
        s.block(p, Vec3::new(0.3, 5.0, 0.3));
    }
    // What grew around the pit
    for k in 0..15 {
        let a = 0.35 + k as f32 / 14.0 * 5.6 - QUARTER;
        let p = HEART + Vec2::from_angle(a) * rng.gen_range(24.0..29.0);
        if p.y < ARENA - 3.0 && lake(p) > 8.0 && SACS.iter().chain(&ENTRIES).all(|c| c.distance(p) > 5.0) {
            s.solid(MeshId::AlienHiveSpire, p, rng.gen_range(0..4) as f32 * QUARTER, [1.0, 0.72, 0.74], Vec3::new(2.0, 6.0, 2.0));
        }
    }
    for (x, z, yaw) in [(-58.0, 42.0, 0.5), (-66.0, -44.0, 1.3)] {
        s.at(MeshId::RibArch, Vec2::new(x, z), yaw, white, 3.6, 9.0);
    }

    // Wilderness
    let sites = [(DROPSHIP, 22.0), (LANDER, 34.0), (CAMP, 34.0), (HEART, 23.0), (Vec2::new(-46.0, -14.0), 14.0)];
    let mut taken: Vec<Vec2> = Vec::with_capacity(400);
    let mut place = |rng: &mut StdRng, reach: f32, gap: f32| {
        (0..40).find_map(|_| {
            let p = Vec2::new(rng.gen_range(-reach..reach), rng.gen_range(-reach..reach));
            // The way from the colony to the pit stays open.
            let road = p.x.abs() < 9.0 && (0.0..50.0).contains(&p.y);
            let free = !road && lake(p) > 7.0 && sites.iter().all(|(c, r)| c.distance(p) > *r) && SACS.iter().chain(&ENTRIES).all(|c| c.distance(p) > 5.0) && taken.iter().all(|q| q.distance(p) > gap);
            free.then(|| {
                taken.push(p);
                p
            })
        })
    };
    let outside = SIZE * 0.5 - 6.0;
    for _ in 0..70 {
        let Some(p) = place(&mut rng, outside, 6.5) else { continue };
        let (tint, size) = (rng.gen_range(0.85..1.1f32), rng.gen_range(0.8..1.6f32));
        s.at(MeshId::CapTree, p, rng.gen_range(0.0..6.0), [tint, tint * 0.86, tint * 0.98], 3.2 * size, 4.0 * size);
        s.stretch(size);
        s.block(p, Vec3::new(1.0 * size, 6.0 * size, 1.0 * size));
    }
    for _ in 0..34 {
        let Some(p) = place(&mut rng, ARENA, 6.0) else { continue };
        s.solid(MeshId::Boulder, p, rng.gen_range(0..4) as f32 * QUARTER, [0.40, 0.44, 0.56], Vec3::new(2.7, 1.8, 2.7));
    }
    for _ in 0..16 {
        let Some(p) = place(&mut rng, ARENA, 6.0) else { continue };
        s.solid(MeshId::Crystal, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(2.1, 2.4, 2.1));
    }
    for _ in 0..210 {
        let Some(p) = place(&mut rng, outside, 2.2) else { continue };
        let tint = rng.gen_range(0.85..1.12f32);
        s.at(if rng.gen_bool(0.2) { MeshId::SporePod } else { MeshId::Frond }, p, rng.gen_range(0.0..6.0), [tint; 3], 1.0, 2.4);
    }

    let mut world = World::finalize(s.props, ARENA, MapId::Chimera, [1.0; 4]);
    world.spawn_points = ENTRIES.to_vec();
    let light = |p: Vec2, y: f32, color, radius, intensity| SpillLight { pos: Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y), color, radius, intensity };
    let warm = [1.0, 0.84, 0.62];
    world.spill_lights = vec![light(CAMP + Vec2::new(-10.0, -8.0), 5.0, warm, 17.0, 1.8), light(CAMP + Vec2::new(6.0, 2.0), 5.0, warm, 17.0, 1.8), light(DIG - Vec2::Y * 3.0, 5.0, warm, 16.0, 1.6)];
    world.sirens = [Vec2::new(16.0, -13.0), Vec2::new(-9.0, 6.0)]
        .into_iter()
        .enumerate()
        .map(|(k, p)| Siren { pos: Vec3::new(p.x, terrain_height(p.x, p.y) + 3.0, p.y), rot: glam::Quat::IDENTITY, kind: if k == 0 { SirenKind::Red } else { SirenKind::Orange }, phase: k as f32 * 0.5 })
        .collect();
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    /// The entries, the ramps, the doors, the sacs and the excavation are all joined on foot.
    #[test]
    fn everything_that_matters_can_be_reached_on_foot() {
        set_ground_profile(GroundProfile::Chimera);
        let world = World::generate(MapId::Chimera);
        let mut nav = Nav::new(&world);
        let starts = [DROPSHIP + Vec2::Y * 8.6, LANDER + Vec2::Y * 26.0];
        for p in world.spawn_points.iter().copied().chain(DOORS).chain(starts).chain(SACS) {
            assert!(!nav.is_blocked(p), "{p} is taken");
        }
        assert_eq!(nav.cut_off(world.spawn_points.iter().copied().chain(DOORS).chain(starts).chain(SACS), DIG), 0);
        // The straight way to the pit
        assert!(nav.clear(Vec2::new(0.0, -20.0), DIG - Vec2::Y * 4.0));
    }

    #[test]
    fn the_lake_stops_people() {
        set_ground_profile(GroundProfile::Chimera);
        let world = World::generate(MapId::Chimera);
        let mut p = Vec2::new(24.0, 14.0);
        for _ in 0..600 {
            p = world.resolve_circle(p + Vec2::X * 0.1, 0.42);
        }
        assert!(p.x < 34.0 && lake(p) > 0.0, "walked to {p}");
    }
}
