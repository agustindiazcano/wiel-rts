//! `World::trace` against the plain way of saying the same, with thousands of rays on each kind of map.

use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use super::*;
use crate::game::barriers::OpeningState;
use crate::game::Game;

/// Every prop asked, without the grid, and the ground looked at from the first meter. The city has a test of its own.
fn slowly(w: &World, origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, Surface)> {
    let mut best = range;
    let mut surface = None;
    let mut wall = |t: Option<f32>, best: &mut f32| {
        if let Some(t) = t.filter(|t| *t < *best) {
            (*best, surface) = (t, Some(Surface::Wall));
        }
    };
    wall(w.city.as_ref().and_then(|c| c.trace(origin, dir, range)), &mut best);
    wall(w.built.trace(origin, dir, best), &mut best);
    wall(w.town.as_ref().and_then(|c| c.trace(origin, dir, best)), &mut best);
    wall(w.barriers.trace(origin, dir, best).map(|h| h.0), &mut best);
    for c in w.props.iter().filter(|p| p.blocks_bullets).filter_map(|p| p.collider.as_ref()) {
        wall(c.enter_ray(origin, dir), &mut best);
    }
    wall(w.trace_loose(origin, dir, false), &mut best);
    wall(w.city.as_ref().and_then(|_| crate::game::models::viaduct::trace(origin, dir, best)), &mut best);
    for c in &w.overhead {
        wall(c.enter_ray(origin, dir), &mut best);
    }
    let mut s = 0.0_f32;
    while s < best {
        s = (s + 1.0).min(best);
        let p = origin + dir * s;
        let under = terrain_height(p.x, p.z) - p.y;
        if under > 0.0 {
            let prev = origin + dir * (s - 1.0).max(0.0);
            let over = (prev.y - terrain_height(prev.x, prev.z)).max(0.0);
            return Some(((s - 1.0).max(0.0) + over / (over + under), Surface::Ground));
        }
    }
    surface.map(|s| (best, s))
}

const MAPS: [MapId; 12] = [
    MapId::EarthOutpost, MapId::AlienHive, MapId::Refinery, MapId::Jungle, MapId::Antarctica, MapId::Fortress, MapId::BigCity, MapId::Town, MapId::SnowTown, MapId::Normandy, MapId::Hollow, MapId::Vault,
];

#[test]
fn a_ray_stops_where_the_plain_way_says() {
    let mut game = Game::new(1280.0, 720.0);
    let mut r = StdRng::seed_from_u64(12);
    for map in MAPS {
        game.switch_map(map);
        let (mut walls, mut ground, mut free) = (0, 0, 0);
        for k in 0..2500 {
            if k % 500 == 0 {
                // Some doors shut and some open
                for o in &mut game.world.barriers.list {
                    o.state = if r.gen_bool(0.5) { OpeningState::Open } else { OpeningState::Closed };
                }
            }
            let w = &game.world;
            let half = w.arena_half_size.min(300.0);
            let at = Vec2::new(r.gen_range(-half..half), r.gen_range(-half..half));
            let from = Vec3::new(at.x, terrain_height(at.x, at.y) + r.gen_range(0.2..if k % 4 == 0 { 30.0 } else { 3.0 }), at.y);
            let way = Vec3::new(r.gen_range(-1.0..1.0), r.gen_range(-0.25..0.12), r.gen_range(-1.0..1.0)).normalize_or(Vec3::X);
            // Straight along an axis too, where the inverse has no end
            let way = if k % 50 == 0 { [Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y][k / 50 % 3] } else { way };
            let range = r.gen_range(1.0..90.0);
            let (got, want) = (w.trace(from, way, range), slowly(w, from, way, range));
            assert_eq!(got, want, "{map:?}: from {from} toward {way}, {range} m");
            match got {
                Some((_, Surface::Wall)) => walls += 1,
                Some(_) => ground += 1,
                None => free += 1,
            }
            // The last 0.6 m before somebody, or 0.12 m between thin walls, hide nobody
            let slack = if matches!(map, MapId::Hollow | MapId::Vault) { 0.12 } else { 0.6 };
            let to = from + way * range;
            let d = (to - from).length().max(0.01);
            let hidden = slowly(w, from, (to - from) / d, d - slack);
            assert_eq!(w.in_sight(from, to), !matches!(hidden, Some((_, Surface::Wall))), "{map:?}");
            assert_eq!(w.seen(from, to), hidden.is_none(), "{map:?}");
        }
        println!("{map:?}: {walls} against something, {ground} on the ground, {free} free");
        assert!(free > 20 && walls + ground > 200, "{map:?}");
    }
}

#[test]
fn no_ground_is_over_its_ceiling() {
    let mut game = Game::new(1280.0, 720.0);
    for map in MapId::ALL {
        game.switch_map(map);
        let half = game.world.arena_half_size.min(400.0) + 90.0;
        let top = terrain_ceiling();
        for i in 0..300 {
            for j in 0..300 {
                let at = (Vec2::new(i as f32, j as f32) / 299.0 * 2.0 - 1.0) * half;
                let h = terrain_height(at.x, at.y);
                assert!(h <= top, "{map:?}: {h} at {at}, over {top}");
            }
        }
    }
}
