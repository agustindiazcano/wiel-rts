use super::*;
use crate::game::ids::MapId;
use crate::game::models::{set_ground_profile, GroundProfile};
use crate::game::world::push_prop;

/// A drum on the floor, as the maps put them.
fn put_drum(world: &mut World, at: Vec2, color: [f32; 4]) {
    push_prop(&mut world.props, MeshId::Barrel, at, 0.0, Vec3::new(0.95, 1.35, 0.95), color, Some(Vec3::new(0.95, 1.35, 0.95)), true);
    world.index_colliders();
}

const DT: f32 = 1.0 / 60.0;

fn yard() -> (World, Hazards) {
    set_ground_profile(GroundProfile::Lab);
    (World::generate(MapId::PhysicsLab), Hazards::default())
}

fn run(h: &mut Hazards, world: &mut World, seconds: f32) -> Vec<Event> {
    let mut seen = Vec::new();
    for _ in 0..(seconds / DT) as usize {
        h.update(DT, world);
        seen.extend_from_slice(&h.events);
    }
    seen
}

/// Free floor, away from the ramp and the walls.
const AT: Vec3 = Vec3::new(10.0, 0.0, 34.0);

#[test]
fn fire_runs_over_fuel_and_floats_on_water() {
    let (mut world, mut h) = yard();
    for k in 0..3 {
        h.spill(Stuff::Fuel, AT + Vec3::X * 3.0 * k as f32, 2.0);
    }
    run(&mut h, &mut world, 1.0);
    assert_eq!(h.count(Stuff::Fire), 0, "fuel does not catch fire by itself");
    h.torch(Vec2::new(AT.x, AT.z), 0.5, &world);
    run(&mut h, &mut world, 2.0);
    assert_eq!((h.count(Stuff::Fuel), h.count(Stuff::Fire)), (0, 3), "it runs from one stain to the next");
    for k in 0..3 {
        h.spill(Stuff::Water, AT + Vec3::X * 3.0 * k as f32, 2.6);
    }
    let seen = run(&mut h, &mut world, 1.0);
    assert_eq!(h.count(Stuff::Fire), 3);
    assert!(!seen.iter().any(|e| matches!(e, Event::Steam(_))));
}

#[test]
fn ordinary_fire_needs_enough_water_or_rain() {
    let (mut world, mut h) = yard();
    h.spill(Stuff::Fire, AT, 2.0);
    h.spill(Stuff::Water, AT, 0.5);
    run(&mut h, &mut world, 0.8);
    assert_eq!(h.count(Stuff::Fire), 1);
    h.spill(Stuff::Water, AT, 4.0);
    let seen = run(&mut h, &mut world, 1.0);
    assert_eq!(h.count(Stuff::Fire), 0);
    world.map_id = MapId::Blackstorm;
    h.spill(Stuff::Fire, AT + Vec3::X * 8.0, 0.7);
    h.spill(Stuff::Fire, AT - Vec3::X * 8.0, 2.4);
    run(&mut h, &mut world, 1.2);
    assert_eq!(h.count(Stuff::Fire), 1);
    assert!(seen.iter().any(|e| matches!(e, Event::Steam(_))));
}

#[test]
fn a_cloud_of_toxin_goes_off_next_to_a_fire() {
    let (mut world, mut h) = yard();
    h.spill(Stuff::Toxin, AT, 3.0);
    assert!(run(&mut h, &mut world, 1.0).is_empty());
    h.spill(Stuff::Fire, AT + Vec3::X * 2.0, 1.5);
    let blasts = run(&mut h, &mut world, 2.0).iter().filter(|e| matches!(e, Event::Blast(..))).count();
    assert_eq!((blasts, h.count(Stuff::Toxin)), (1, 0));
}

/// What a unit has on it after standing in each thing.
#[test]
fn every_stain_leaves_its_own_mark() {
    let (mut world, mut h) = yard();
    for (k, s) in Stuff::ALL.into_iter().enumerate() {
        h.spill(s, Vec3::new(-20.0 + 7.0 * k as f32, 0.0, 34.0), 1.4);
    }
    h.update(DT, &mut world);
    h.pools.iter_mut().for_each(|p| p.age = 5.0);
    let mut stand = |s: Stuff| {
        let k = Stuff::ALL.iter().position(|&o| o == s).unwrap();
        let mut body = Status::default();
        let sick = (0..60).map(|_| h.touch(world.map_id, Vec3::new(-20.0 + 7.0 * k as f32, 0.0, 34.0), &mut body, DT, None)).any(|s| s);
        (body, sick)
    };
    assert!(stand(Stuff::Fuel).0.fuel > 0.5);
    assert!(stand(Stuff::Fire).0.burning());
    assert!(stand(Stuff::Water).0.wet > 0.9);
    assert!(stand(Stuff::Poison).0.poison > 0.4);
    assert!(stand(Stuff::Toxin).0.toxin > 0.5);
    assert!(stand(Stuff::Radiation).0.rads > 0.1);
    assert!(stand(Stuff::Biomass).1);
    let mut far = Status::default();
    h.touch(world.map_id, Vec3::new(0.0, 0.0, 50.0), &mut far, 1.0, None);
    assert!(far.is_clear());
}

/// A shot drum leaks, then burns, then sets off the one next to it.
#[test]
fn drums_of_fuel_go_off_one_after_the_other() {
    let (mut world, mut h) = yard();
    let red = [0.55, 0.12, 0.10, 1.0];
    put_drum(&mut world, Vec2::new(AT.x, AT.z), red);
    put_drum(&mut world, Vec2::new(AT.x + 3.0, AT.z), red);
    h.reset(&world);
    assert_eq!(h.kegs.len(), 2);
    assert!(!h.pierce(AT + Vec3::Z * 9.0, 50.0, &world), "that is no drum");
    assert!(h.pierce(AT + Vec3::Y * 0.6, 20.0, &world));
    assert_eq!((h.count(Stuff::Fuel), h.kegs.len()), (1, 2));
    let mut blasts = 0;
    for _ in 0..(6.0 / DT) as usize {
        h.update(DT, &mut world);
        for k in 0..h.events.len() {
            if let Event::Blast(at, radius, ..) = h.events[k] {
                blasts += 1;
                h.jolt(at, radius, &world);
            }
        }
    }
    assert_eq!((blasts, h.kegs.len()), (2, 0));
    assert!(world.props.iter().rev().take(2).all(|p| p.collider.is_none()), "nothing is left of them");
}

#[test]
fn the_lists_never_grow() {
    let (mut world, mut h) = yard();
    let room = h.pools.capacity();
    for k in 0..400 {
        h.spill(Stuff::Water, Vec3::new((k % 20) as f32 * 3.0 - 30.0, 0.0, (k / 20) as f32 * 3.0 - 30.0), 1.0);
        h.throw(Stuff::Fuel, AT + Vec3::Y * 3.0, Vec3::X, 1.0);
    }
    run(&mut h, &mut world, 0.2);
    assert_eq!(h.pools.len(), MOST);
    assert_eq!(h.pools.capacity(), room);
}

#[test]
fn colors_tell_what_a_drum_holds() {
    assert_eq!(inside([0.55, 0.12, 0.10, 1.0]), Some(Stuff::Fuel));
    assert_eq!(inside([0.80, 0.66, 0.10, 1.0]), Some(Stuff::Radiation));
    assert_eq!(inside([0.16, 0.52, 0.14, 1.0]), Some(Stuff::Poison));
    assert_eq!(inside([0.14, 0.30, 0.62, 1.0]), Some(Stuff::Water));
    assert_eq!(inside([0.5, 0.5, 0.5, 1.0]), None);
}

#[test]
fn deep_water_hurts_but_a_basement_restores_air() {
    let mut hazards = Hazards::default();
    let mut status = Status::default();
    let feet = Vec3::new(0.0, -3.0, -120.0);
    let mut damage = 0.0;
    for _ in 0..200 {
        hazards.touch(MapId::Normandy, feet, &mut status, 0.1, None);
        damage += status.tick(0.1, Nature::Human);
    }
    assert!(damage > 0.0 && status.breath() == 0.0);
    for _ in 0..20 {
        hazards.touch(MapId::Town, feet, &mut status, 0.1, None);
        status.tick(0.1, Nature::Human);
    }
    assert!((status.breath() - 0.5).abs() < 0.001);
}
