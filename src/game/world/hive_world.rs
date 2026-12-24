//! HIVE WORLD: the decks of the ship in orbit and, under it, the planet that came out of the seed.

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::open::{round_block, scatter, Open};
use super::refinery::Set;
use super::{SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::hive_world::{self, HALF, PLAN};
use crate::game::models::planet::{CELL, HIVE_WALL};
use crate::game::models::refinery::HANGAR;
use crate::game::models::starship::{self, ALTITUDE, BRIDGE, ORIGIN};
use crate::game::models::terrain_height;

const QUARTER: f32 = std::f32::consts::FRAC_PI_2;
/// Half of the square that holds both the planet and, at its northern edge, the ship.
const ARENA: f32 = 800.0;
/// Nobody on the planet walks farther north: over there is the ship.
const NORTH: f32 = -590.0;

/// Where the player starts, between both dropships of the hangar.
pub const START: Vec2 = Vec2::new(ORIGIN.x, ORIGIN.y - 1.0);

/// Closest place to stand on, `margin` meters from any edge.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    if p.y < NORTH - 50.0 {
        starship::footing(p, margin)
    } else {
        p.clamp(Vec2::new(-HALF, NORTH), Vec2::splat(HALF))
    }
}

pub(super) fn generate() -> World {
    let planet = hive_world::world();
    let mut rng = StdRng::seed_from_u64(planet.seed as u64 ^ 0xF10A_A117);
    let mut s = Set::with_capacity(1700);
    let white = [1.0; 3];
    aboard(&mut s);

    // The hive
    for (p, open, seen) in planet.cells() {
        let turn = rng.gen_range(0..4) as f32 * QUARTER;
        if open {
            s.at(MeshId::HiveRoof, p, turn, white, HIVE_WALL + 0.6, 6.2);
        } else if seen {
            s.at(MeshId::HiveBlock, p, turn, white, 2.8, 6.8);
            s.block(p, Vec3::new(CELL, HIVE_WALL + 0.3, CELL));
            // Mounds and towers over the walls, so that from outside it is one mass that grew
            let (roll, size) = (rng.gen::<f32>(), rng.gen_range(0.75..1.35f32));
            let (mesh, size, tall) = if roll < 0.62 { (MeshId::HiveMound, size, 3.0) } else if roll < 0.74 { (MeshId::HiveTower, size * 0.62, 16.0) } else { continue };
            let at = p + Vec2::new(rng.gen_range(-1.5..1.5), rng.gen_range(-1.5..1.5));
            s.put(mesh, Vec3::new(at.x, HIVE_WALL - 0.4, at.y), rng.gen_range(0.0..6.0), white, tall * size * 0.5, tall.max(8.0) * size * 0.7);
            s.stretch(size);
        }
    }
    for (p, out) in planet.mouths {
        s.at(MeshId::HiveMouth, p, if out.x != 0.0 { QUARTER } else { 0.0 }, white, 3.6, 8.5);
    }
    for _ in 0..90 {
        // Eggs in the chambers, against the walls
        let (row, col) = (rng.gen_range(1..PLAN - 1), rng.gen_range(1..PLAN - 1));
        let (left, right) = (planet.plan[row][col - 1] == b'#', planet.plan[row][col + 1] == b'#');
        // Not in a gallery: there they would leave no way through.
        if planet.plan[row][col] == b'.' && left != right {
            let middle = planet.hive + (Vec2::new(col as f32, row as f32) - (PLAN / 2) as f32) * CELL;
            let p = middle + Vec2::new(if left { -2.7 } else { 2.7 }, rng.gen_range(-2.8..2.8));
            s.solid(MeshId::AlienEgg, p, 0.0, white, Vec3::new(1.6, 1.0, 1.6));
        }
    }

    // Its skirt: mounds against the walls that hide the corners
    let open_ground = |p: Vec2| !planet.in_hive(p) && planet.mouths.iter().all(|(m, out)| { let d = p - *m; d.dot(out.perp()).abs() > 8.0 || d.dot(*out) < -4.0 });
    for (p, open, seen) in planet.cells() {
        for step in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            let q = p + step * CELL;
            let border = !open && seen && planet.cells().all(|c| c.0.distance_squared(q) > 1.0 || !c.1 && !c.2);
            if border && open_ground(p + step * 6.0) {
                let (size, side) = (rng.gen_range(0.55..1.0f32), rng.gen_range(-2.0..2.0));
                let at = p + step * 4.2 + step.perp() * side;
                s.put(MeshId::HiveMound, Vec3::new(at.x, -0.5, at.y), rng.gen_range(0.0..6.0), white, 1.5, 6.4);
                s.stretch(size);
                s.block(at + step * 1.0, Vec3::new(4.0 * size + 2.0, 2.6, 4.0 * size + 2.0));
            }
        }
    }

    // Around it, spires, towers and wax
    let door = |p: Vec2| planet.mouths.iter().any(|(m, out)| { let d = p - *m; d.dot(out.perp()).abs() < 13.0 && d.dot(*out) > -4.0 });
    let half = Vec2::splat(CELL * PLAN as f32 * 0.5);
    let ring = |rng: &mut StdRng, near: f32, far: f32| {
        let d = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU));
        // On the outline of a square, like the plan
        planet.hive + d / d.abs().max_element() * (half.x + rng.gen_range(near..far))
    };
    let mut taken = Vec::new();
    for (mesh, count, size, far) in [(MeshId::HiveTower, 16, Vec3::new(5.0, 14.0, 5.0), 34.0), (MeshId::AlienHiveSpire, 30, Vec3::new(2.0, 6.0, 2.0), 16.0), (MeshId::HexComb, 26, Vec3::new(4.8, 2.0, 4.8), 40.0)] {
        for _ in 0..count {
            let p = ring(&mut rng, size.x * 0.5 + 1.5, far);
            let free = taken.iter().all(|(c, r): &(Vec2, f32)| c.distance(p) > r + size.x * 0.5 + 2.4);
            if free && !door(p) && planet.shore(p) > 8.0 && p.abs().max_element() < HALF {
                taken.push((p, size.x * 0.5 + 2.4));
                s.solid(mesh, p, rng.gen_range(0..4) as f32 * QUARTER, white, size);
            }
        }
    }

    // Wilderness
    let sites: Vec<(Vec2, f32)> = planet.sites.iter().map(|s| (s.0, s.1 + 6.0)).chain([(planet.hive, 150.0)]).collect();
    let dry = |p: &Vec2, gap: f32| planet.shore(*p) > gap && p.y > NORTH;
    let (flora, rock) = (planet.palette.flora, planet.palette.rock);
    let shade = |c: [f32; 3], k: f32| c.map(|v| v * k);
    for p in scatter(&mut rng, HALF - 20.0, 9, 26.0, &sites, &mut taken).into_iter().filter(|p| dry(p, 12.0)) {
        let turned = rng.gen::<bool>();
        s.at(MeshId::RibArch, p, if turned { QUARTER } else { 0.0 }, white, 3.6, 9.0);
        for side in [-5.2f32, 5.2] {
            let (at, size) = if turned { (Vec2::new(0.0, side), Vec3::new(11.0, 6.0, 1.2)) } else { (Vec2::new(side, 0.0), Vec3::new(1.2, 6.0, 11.0)) };
            s.block(p + at, size);
        }
    }
    for p in scatter(&mut rng, HALF - 20.0, 22, 15.0, &sites, &mut taken).into_iter().filter(|p| dry(p, 9.0)) {
        s.solid(MeshId::HiveTower, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(5.0, 14.0, 5.0));
    }
    for p in scatter(&mut rng, HALF - 10.0, 34, 16.0, &sites, &mut taken).into_iter().filter(|p| dry(p, 10.0)) {
        // Boulders as large as a house
        let size = rng.gen_range(2.2..4.6f32);
        s.at(MeshId::Boulder, p, rng.gen_range(0.0..6.0), shade(rock, rng.gen_range(0.75..1.0)), 0.9 * size, 2.4 * size);
        s.stretch(size);
        round_block(&mut s, p, 1.35 * size, 1.7 * size);
    }
    for p in scatter(&mut rng, HALF - 8.0, 330, 7.0, &sites, &mut taken).into_iter().filter(|p| dry(p, 4.0)) {
        let size = rng.gen_range(0.8..1.9f32);
        s.at(MeshId::CapTree, p, rng.gen_range(0.0..6.0), shade(flora, rng.gen_range(0.82..1.10)), 3.2 * size, 4.0 * size);
        s.stretch(size);
        s.block(p, Vec3::new(size, 6.0 * size, size));
    }
    for p in scatter(&mut rng, HALF - 8.0, 60, 6.0, &sites, &mut taken).into_iter().filter(|p| dry(p, 4.0)) {
        s.solid(MeshId::HexComb, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(4.8, 2.0, 4.8));
    }
    for p in scatter(&mut rng, HALF - 8.0, 120, 5.0, &sites, &mut taken).into_iter().filter(|p| dry(p, 2.0)) {
        s.solid(MeshId::Crystal, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(2.1, 2.4, 2.1));
    }
    for p in scatter(&mut rng, HALF - 8.0, 130, 5.0, &sites, &mut taken) {
        s.solid(MeshId::Boulder, p, rng.gen_range(0..4) as f32 * QUARTER, rock, Vec3::new(2.7, 1.8, 2.7));
    }
    // Along the banks, what drinks from the river
    for (k, (p, side, half)) in planet.banks(17.0).enumerate() {
        let q = p + side * (half + rng.gen_range(2.5..7.0)) * if k % 2 == 0 { 1.0 } else { -1.0 };
        if q.abs().max_element() < HALF && planet.shore(q) > 1.5 && taken.iter().all(|(c, r)| c.distance(q) > r + 1.5) {
            s.solid(if k % 5 == 0 { MeshId::Crystal } else { MeshId::SporePod }, q, 0.0, shade(flora, 1.0), Vec3::new(1.3, 1.6, 1.3));
        }
    }

    let mut world = World::finalize(s.props, ARENA, MapId::HiveWorld, [1.0; 4]);
    let over = |p: Vec2, y: f32, color, radius, intensity| SpillLight { pos: Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y), color, radius, intensity };
    for mark in hive_world::NESTS.iter().chain(b"M") {
        world.spill_lights.push(over(planet.mark(*mark), 3.4, [1.0, 0.42, 0.14], 15.0, 2.4));
    }
    for (p, _, _) in planet.banks(46.0).filter(|b| b.0.abs().max_element() < HALF) {
        world.spill_lights.push(SpillLight { pos: Vec3::new(p.x, 1.1, p.y), color: planet.palette.glow, radius: 17.0, intensity: 1.1 });
    }
    for z in [-14.0f32, 2.0, 17.0] {
        world.spill_lights.push(SpillLight { pos: Vec3::new(ORIGIN.x, ALTITUDE + HANGAR.1 - 3.5, ORIGIN.y + z), color: [0.85, 0.93, 1.0], radius: 26.0, intensity: 2.2 });
    }
    for (p, room) in starship::rooms() {
        world.spill_lights.push(over(ORIGIN + p, 3.5, room.lamp(), 11.0, 2.0));
    }
    world.spill_lights.push(over(ORIGIN + BRIDGE, 3.5, [0.45, 0.75, 1.0], 15.0, 1.8));
    world.open = Some(Box::new(Open::new(MapId::HiveWorld)));
    world
}

/// Walls and furniture of the ship. The shell is drawn by the voyage.
fn aboard(s: &mut Set) {
    for [x0, z0, x1, z1] in starship::walls() {
        let size = Vec3::new((x1 - x0).abs().max(0.3), 4.2, (z1 - z0).abs().max(0.3));
        s.block(ORIGIN + Vec2::new((x0 + x1) * 0.5, (z0 + z1) * 0.5), size);
    }
    for (mesh, p, quarter, size) in starship::furniture() {
        s.solid(mesh, ORIGIN + p, quarter as f32 * QUARTER, [1.0; 3], size);
    }
    for (p, size) in starship::tables() {
        s.block(ORIGIN + p, size);
    }
    round_block(s, ORIGIN + BRIDGE, starship::CHART, 1.0);
    // Along the walls of the hangar: its own boxes, and more cargo
    for side in [-1.0f32, 1.0] {
        s.block(ORIGIN + Vec2::new(side * (HANGAR.0 - 2.2), HANGAR.2 + 7.2), Vec3::new(1.4, 1.2, 10.4));
        for (z, tint) in [(2.0, [0.95, 0.55, 0.25]), (10.0, [0.55, 0.75, 0.9])] {
            s.container(ORIGIN + Vec2::new(side * 21.4, z), QUARTER, tint, if z < 5.0 { 2 } else { 1 });
        }
        s.solid(MeshId::GunRack, ORIGIN + Vec2::new(side * 9.0, HANGAR.2 + 0.7), 0.0, [1.0; 3], Vec3::new(2.0, 1.8, 0.5));
        s.solid(MeshId::Crate, ORIGIN + Vec2::new(side * 13.0, HANGAR.2 + 1.4), 0.0, [0.9; 3], Vec3::new(1.4, 1.2, 1.4));
        s.solid(MeshId::Barrel, ORIGIN + Vec2::new(side * 14.8, HANGAR.2 + 1.2), 0.0, [1.0, 0.75, 0.45], Vec3::new(0.7, 1.0, 0.7));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    #[test]
    fn everything_can_be_reached_on_foot() {
        set_ground_profile(GroundProfile::HiveWorld);
        let world = World::generate(MapId::HiveWorld);
        let mut nav = Nav::new(&world);
        let planet = hive_world::world();
        // On the planet: the nests, the other landing sites and both mouths, from the middle
        let goals = hive_world::NESTS.iter().map(|&m| planet.mark(m)).chain(planet.sites.iter().map(|s| s.0)).chain(planet.mouths.iter().map(|m| m.0 + m.1 * 6.0));
        assert_eq!(nav.cut_off(goals, Vec2::ZERO), 0);
        for &m in hive_world::NESTS {
            assert!(world.in_hive(planet.mark(m)) && !nav.is_blocked(planet.mark(m)));
        }
        // On the ship: every room and the bridge, from the hangar
        let rooms = starship::rooms().map(|(c, _)| ORIGIN + Vec2::new(c.x - c.x.signum() * 5.0, c.y));
        assert_eq!(nav.cut_off(rooms.into_iter().chain([ORIGIN + BRIDGE + Vec2::Y * 4.0]), START), 0);
        // And nobody walks from one to the other
        assert_eq!(nav.cut_off([Vec2::ZERO].into_iter(), START), 1);
    }
}
