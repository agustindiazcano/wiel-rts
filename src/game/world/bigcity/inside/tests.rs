use super::*;
use crate::game::nav::Nav;
use crate::game::world::bigcity::START;
use crate::game::world::World;
use crate::game::ids::MapId;

const RADIUS: f32 = 0.42;

fn world() -> World {
    crate::game::models::set_ground_profile(crate::game::models::GroundProfile::BigCity);
    World::generate(MapId::BigCity)
}

/// One building of each model, the closest to the start.
fn samples(city: &City) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut all: Vec<usize> = (0..city.sites.len()).collect();
    all.sort_by(|&a, &b| city.sites[a].door.distance(START).total_cmp(&city.sites[b].door.distance(START)));
    for k in all {
        if !out.iter().any(|&o| city.sites[o].mesh == city.sites[k].mesh) {
            out.push(k);
        }
    }
    out
}

fn street(p: Vec2) -> Vec3 {
    up(p, terrain_height(p.x, p.y))
}

#[test]
fn every_door_can_be_reached_from_the_street() {
    let world = world();
    let mut nav = Nav::new(&world);
    let city = world.city.as_ref().unwrap();
    assert!(city.sites.len() > 200, "{}", city.sites.len());
    let mut worst = 0.0f32;
    for s in &city.sites {
        let away = s.entrance.distance(s.door);
        worst = worst.max(away);
        assert!(away < 6.0, "{:?} at {}: the door is {away} m from the street", s.mesh, s.door);
    }
    assert_eq!(nav.cut_off(city.sites.iter().map(|s| s.entrance), START), 0);
    println!("{} buildings, farthest entrance {worst:.1} m", city.sites.len());
}

#[test]
fn every_roof_can_be_walked_from_its_door_to_its_edges() {
    let world = world();
    let city = world.city.as_ref().unwrap();
    for (k, s) in city.sites.iter().enumerate() {
        let Some(d) = &s.deck else { continue };
        assert!(d.free(d.hatch, 0.45), "{:?}: something stands at the door of the roof", s.mesh);
        let mut posts = Vec::new();
        for side in [s.lo, s.hi, Vec2::new(s.lo.x, s.hi.y), Vec2::new(s.hi.x, s.lo.y)] {
            city.spread(k, side, 6, &mut posts);
        }
        for &post in &posts {
            let mut p = up(d.hatch, d.y);
            let mut steps = 0;
            loop {
                match city.way(p, post, None) {
                    Some(Way::Stay) => break,
                    Some(Way::Toward(dir)) => {
                        let q = world.settle(flat(p) + dir * 0.1, RADIUS, p.y);
                        assert_eq!(world.tread(q, p.y, 0.016), d.y, "{:?}: fell off", s.mesh);
                        p = up(q, d.y);
                    }
                    other => panic!("{:?}: {other:?}", s.mesh),
                }
                steps += 1;
                assert!(steps < 3000, "{:?} site {k}: stuck at {p} on the way to {post}", s.mesh);
            }
        }
    }
}

#[test]
fn an_order_to_a_roof_is_found_under_the_cursor() {
    let world = world();
    let city = world.city.as_ref().unwrap();
    for (k, s) in city.sites.iter().enumerate() {
        let Some(d) = &s.deck else { continue };
        let at = up(d.settle(d.hatch, 0.45), d.y);
        let ray = Ray { origin: at + Vec3::new(3.0, 60.0, 2.0), dir: Vec3::new(-3.0, -60.0, -2.0).normalize() };
        assert_eq!(city.pick_deck(&ray, 900.0).map(|p| p.0), Some(k), "{:?}", s.mesh);
        // The street in front is not a roof.
        let e = street(s.entrance);
        assert!(city.pick_deck(&Ray { origin: e + Vec3::Y * 90.0, dir: Vec3::NEG_Y }, 900.0).is_none());
    }
}

fn open_doors(city: &mut City) {
    city.inside.floors.iter_mut().flat_map(|f| &mut f.doors).for_each(|d| d.open = true);
}

#[test]
fn a_closed_door_stops_people_and_bullets_and_stays_as_it_was_left() {
    let mut world = world();
    let k = samples(world.city.as_ref().unwrap()).into_iter().find(|&k| world.city.as_ref().unwrap().sites[k].mesh == MeshId::Tenement).unwrap();
    let (door, out, entrance) = {
        let s = &world.city.as_ref().unwrap().sites[k];
        (s.door, s.out, s.entrance)
    };
    let front = street(door + out * 1.2);
    let within = door - out * 1.6;
    world.city.as_mut().unwrap().visit(street(entrance));
    assert!(flat(stroll(&world, front, within, 200)).distance(within) > 1.0, "through a closed door");
    let city = world.city.as_mut().unwrap();
    let eye = front + Vec3::Y * 1.3;
    let into = up(-out, 0.0);
    assert!(city.trace_room(eye, into, 3.0).is_some());
    assert!(city.use_door(front, out).is_none(), "it is behind");
    assert!(city.use_door(front, -out).is_some());
    assert_eq!(city.door(front, -out).map(|d| d.1), Some(true));
    assert!(city.trace_room(eye, into, 2.5).is_none());
    assert!(flat(stroll(&world, front, within, 200)).distance(within) < 0.3);
    // Two floors up and back: the floor is made again, and the door is still open
    let city = world.city.as_mut().unwrap();
    let (high, low) = (city.lift_to(k, 3).unwrap().to, city.lift_to(k, 0).unwrap().to);
    city.visit(high);
    assert!(city.door(front, -out).is_none());
    city.visit(low);
    assert_eq!(city.door(front, -out).map(|d| d.1), Some(true));
    // Rooms have doors of their own, all of them closed at first
    city.visit(high);
    let rooms = city.inside.floors.iter().flat_map(|f| &f.doors).filter(|d| !d.front);
    assert!(rooms.clone().count() > 6 && rooms.clone().all(|d| !d.open));
}

#[test]
fn a_lift_stops_at_every_floor_and_at_the_roof() {
    let mut world = world();
    let city = world.city.as_mut().unwrap();
    for k in samples(city) {
        if !city.sites[k].shape.has_lift() {
            continue;
        }
        let n = city.stop_count(k);
        let mut last = f32::MIN;
        for i in 0..n {
            let (stop, way) = city.stop(k, i).unwrap();
            assert!(way.to.y > last, "{:?}: stop {i} is under the one before", city.sites[k].mesh);
            last = way.to.y;
            assert_eq!(city.stop_at(k, way.to), i);
            city.visit(way.to);
            city.pass(&way);
            let place = city.place_of(way.to);
            match stop {
                Stop::Floor(_) => assert_eq!(place, Place::Room),
                _ => assert!(matches!(place, Place::Deck(_))),
            }
            city.shut();
        }
        assert!(city.stop(k, n).is_none());
    }
}

/// Walks straight to `goal` as the player does. Returns where it ends.
fn stroll(world: &World, mut p: Vec3, goal: Vec2, most: usize) -> Vec3 {
    for _ in 0..most {
        let to = goal - flat(p);
        if to.length() < 0.12 {
            break;
        }
        let q = world.settle(flat(p) + to.normalize() * 0.08, 0.46, p.y);
        p = up(q, world.tread(q, p.y, 0.016));
    }
    p
}

#[test]
fn an_inside_only_exists_while_the_player_is_there() {
    let mut world = world();
    let k = samples(world.city.as_ref().unwrap()).into_iter().find(|&k| !world.city.as_ref().unwrap().sites[k].is_tower()).unwrap();
    let city = world.city.as_mut().unwrap();
    let e = city.sites[k].entrance;
    let out = city.sites[k].out;
    assert_eq!(city.open_site(), None);
    city.visit(street(e));
    let (open, pieces, floors) = city.open_site().expect("at the door");
    assert!(open == k && pieces > 10 && floors <= 3, "{open} {pieces} {floors}");
    let first: Vec<Piece> = city.inside.floors[0].pieces.clone();
    let room: Vec<_> = city.inside.floors.iter().map(|f| (f.pieces.as_ptr(), f.pieces.capacity())).collect();
    city.visit(street(e + out * 40.0 + Vec2::X * 300.0));
    assert!(city.open_site().map_or(true, |o| o.0 != k));
    // The same again, in the same memory
    for n in 0..60 {
        let s = &city.sites[n * 3 % city.sites.len()];
        let at = street(s.entrance);
        city.visit(at);
    }
    city.shut();
    city.visit(street(e));
    assert_eq!(first, city.inside.floors[0].pieces);
    assert_eq!(room, city.inside.floors.iter().map(|f| (f.pieces.as_ptr(), f.pieces.capacity())).collect::<Vec<_>>());
}

#[test]
fn the_player_walks_in_and_climbs_the_stairs_to_the_roof() {
    let mut world = world();
    for k in samples(world.city.as_ref().unwrap()) {
        let s = &world.city.as_ref().unwrap().sites[k];
        if s.is_tower() {
            continue;
        }
        let (mesh, shape, levels) = (s.mesh, s.shape.clone(), s.levels());
        let e = street(s.entrance);
        let at = |w: &World, q: Vec2| w.city.as_ref().unwrap().sites[k].place(q);
        world.city.as_mut().unwrap().visit(e);
        open_doors(world.city.as_mut().unwrap());
        let hall = Vec2::new(shape.door, shape.hi.y - 0.8);
        let p = stroll(&world, e, at(&world, hall), 400);
        assert!(flat(p).distance(at(&world, hall)) < 0.3, "{mesh:?}: could not go in, at {p}");
        assert_eq!(world.city.as_ref().unwrap().place_of(p), Place::Room);
        if shape.has_stairs() {
            let (a, b) = shape.well();
            let x = (a.x + b.x) * 0.5 - 0.05;
            for level in 0..levels - 1 {
                let landing = world.city.as_ref().unwrap().sites[k].stand(shape.lift(), level);
                world.city.as_mut().unwrap().visit(landing);
                let from = world.city.as_ref().unwrap().sites[k].stand(Vec2::new(x, b.y + 0.55), level);
                let p = stroll(&world, from, at(&world, Vec2::new(x, a.y - 0.6)), 900);
                let y = world.city.as_ref().unwrap().sites[k].stand(Vec2::ZERO, level + 1).y;
                assert!((p.y - y).abs() < 0.05, "{mesh:?} floor {level}: ended at {p}, the next floor is at {y}");
                // And down again
                let p = stroll(&world, p, at(&world, Vec2::new(x, b.y + 0.55)), 900);
                assert!((p.y - from.y).abs() < 0.05, "{mesh:?} floor {level}: going down ended at {p}");
            }
        }
        let city = world.city.as_mut().unwrap();
        let door = city.sites[k].stand(shape.roof_door(), levels - 1);
        city.visit(door);
        if city.sites[k].deck.is_some() {
            let out = city.passage(door).unwrap_or_else(|| panic!("{mesh:?}: no way to the roof"));
            assert_eq!(city.place_of(out.to), Place::Deck(k));
            city.visit(out.to);
            assert_eq!(city.open_site(), None, "the inside goes with the player on the roof");
            let back = city.passage(out.to).expect("a way back");
            city.pass(&back);
            assert_eq!(city.place_of(back.to), Place::Room);
        }
        world.city.as_mut().unwrap().shut();
    }
}

#[test]
fn lifts_join_the_lobby_and_the_top_of_a_tower() {
    let mut world = world();
    let city = world.city.as_mut().unwrap();
    let towers: Vec<usize> = (0..city.sites.len()).filter(|&k| city.sites[k].is_tower()).collect();
    assert!(!towers.is_empty());
    for k in towers {
        let podium = city.sites[k].pair.expect("a podium") as usize;
        city.visit(street(city.sites[podium].entrance));
        let lobby = city.lift_to(podium, 0).unwrap();
        city.pass(&lobby);
        assert_eq!(city.place_of(lobby.to), Place::Room);
        let ride = city.passage(lobby.to).unwrap();
        city.pass(&ride);
        assert_eq!((city.open_site().unwrap().0, city.place_of(ride.to)), (k, Place::Room), "{:?}", city.sites[k].mesh);
        let down = city.passage(ride.to).unwrap();
        assert_eq!(down.site, podium);
        city.pass(&down);
        assert!(down.to.distance(lobby.to) < 0.01);
        city.shut();
    }
}

#[test]
fn walls_and_floors_stop_bullets_and_windows_do_not() {
    let mut world = world();
    let k = samples(world.city.as_ref().unwrap()).into_iter().find(|&k| world.city.as_ref().unwrap().sites[k].mesh == MeshId::Tenement).unwrap();
    let city = world.city.as_mut().unwrap();
    let ride = city.lift_to(k, 2).unwrap();
    city.pass(&ride);
    let s = &city.sites[k];
    let eye = ride.to + Vec3::Y * 1.4;
    assert!(city.trace(eye, Vec3::NEG_Y, 20.0).is_some_and(|t| (t - 1.4).abs() < 0.1));
    assert!(city.trace(eye, Vec3::Y, 20.0).is_some_and(|t| t < 2.0));
    // Through the middle of a window of the front, from right behind it
    let (w, cols) = (s.shape.outer.1.x - s.shape.outer.0.x, 6.0);
    let u = s.shape.outer.0.x + w * 3.5 / cols;
    let at = s.stand(Vec2::new(u, s.shape.hi.y - 0.2), 2) + Vec3::Y * 1.5;
    let out = up(s.out, 0.0);
    assert!(city.trace(at, out, 6.0).is_none(), "the window is walled");
    assert!(city.trace(at - Vec3::Y * 1.2, out, 6.0).is_some(), "no wall under the window");
    // From the street the facade stops everything.
    assert!(city.trace(at + out * 5.0, -out, 6.0).is_some());
}

fn find(world: &World, mesh: MeshId) -> usize {
    world.city.as_ref().unwrap().sites.iter().position(|s| s.mesh == mesh).unwrap_or_else(|| panic!("no {mesh:?}"))
}

#[test]
fn the_moving_stairs_of_the_mall_go_up_and_down() {
    let mut world = world();
    let k = find(&world, MeshId::CityMall);
    let stop = world.city.as_ref().unwrap().lift_to(k, 0).unwrap();
    world.city.as_mut().unwrap().pass(&stop);
    let city = world.city.as_ref().unwrap();
    let (low, high) = (city.sites[k].stand(Vec2::ZERO, 0).y, city.sites[k].stand(Vec2::ZERO, 1).y);
    for x in [0.95f32, 2.55] {
        let (a, b) = (city.sites[k].stand(Vec2::new(x, -13.2), 0), city.sites[k].stand(Vec2::new(x, -24.6), 1));
        let p = stroll(&world, a, flat(b), 400);
        assert!(p.distance(b) < 0.3, "going up at {x} ended at {p}, not at {b}");
        let p = stroll(&world, b, flat(a), 400);
        assert!(p.distance(a) < 0.3, "going down at {x} ended at {p}, not at {a}");
    }
    // Over the hole there is no floor, and nobody bumps the head on it either
    let hole = city.sites[k].place(Vec2::new(-1.0, -20.0));
    assert_eq!(city.floor(hole, high), Some(low));
    assert!(city.ceiling(hole, low).unwrap() > high);
    // The rail holds whoever walks into it
    let edge = city.sites[k].stand(Vec2::new(-6.0, -20.0), 1);
    let p = stroll(&world, edge, hole, 100);
    assert!((p.y - high).abs() < 0.01 && flat(p).distance(hole) > 3.0, "through the rail: {p}");
    // A shot goes from one floor to the other
    assert!(city.trace_walls(up(hole, high + 1.4), Vec3::NEG_Y, 12.0).is_some_and(|t| t > 5.0));
}

#[test]
fn public_buildings_look_to_the_same_street_and_every_floor_has_people() {
    let mut world = world();
    for (mesh, levels) in [(MeshId::CityPolice, 3), (MeshId::CityHospital, 4), (MeshId::CityMall, 2)] {
        let k = find(&world, mesh);
        let city = world.city.as_mut().unwrap();
        assert_eq!((city.sites[k].levels(), city.sites[k].out), (levels, Vec2::NEG_Y));
        assert!(city.sites[k].door.distance(START) < 160.0, "{mesh:?} is far");
        for floor in 0..levels {
            let way = city.lift_to(k, floor).unwrap();
            city.pass(&way);
            let (_, people, venue) = city.company(way.to.y).unwrap();
            assert!(people.count() >= 8 && venue.is_none());
        }
        city.shut();
    }
}
