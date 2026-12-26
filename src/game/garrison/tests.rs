use super::*;
use crate::game::ids::MapId;
use crate::game::models::{set_ground_profile, GroundProfile};
use crate::game::Game;

const DT: f32 = 1.0 / 30.0;

fn base() -> (World, Garrison) {
    set_ground_profile(GroundProfile::BigCity);
    let mut g = Garrison::default();
    g.reset(true);
    (World::generate(MapId::BigCity), g)
}

/// Nobody stands in a wall, and the drill and the patrols never touch one either.
#[test]
fn everybody_has_room_all_along_their_way() {
    let (world, mut g) = base();
    assert!(g.list.len() > 40 && g.list.len() <= g.list.capacity(), "{}", g.list.len());
    let (lo, hi) = grounds();
    for t in 0..700 {
        g.walked = [t as f32 * 0.5; GROUPS];
        for (i, s) in g.list.iter().enumerate() {
            let p = s.place(0.0, &g.walked).0;
            assert!(world.resolve_circle(p, RADIUS).distance(p) < 1e-3, "{i} {:?} is in something at {p}", s.duty);
            assert!(p.cmpgt(lo).all() && p.cmplt(hi).all(), "{i} {:?} is out of the base at {p}", s.duty);
        }
    }
    for (i, a) in g.list.iter().enumerate() {
        assert!(g.list[..i].iter().all(|b| b.pos.distance(a.pos) > 0.9), "two soldiers at {}", a.pos);
    }
}

#[test]
fn they_keep_their_rounds_and_stop_at_a_noise() {
    let (world, mut g) = base();
    let (zombies, mut shots) = (ZombieManager::new(), Vec::new());
    let focus = (grounds().0 + grounds().1) * 0.5;
    let from: Vec<Vec2> = g.list.iter().map(|t| t.pos).collect();
    for _ in 0..300 {
        g.update(DT, Vec2::INFINITY, focus, None, &zombies, &world, &mut shots);
    }
    for (t, from) in g.list.iter().zip(&from) {
        let still = matches!(t.duty, Duty::Post(_) | Duty::Talk | Duty::Repair);
        assert!(if still { t.pos.distance(*from) < 0.1 } else { t.pos.distance(*from) > 5.0 }, "{:?} went from {from} to {}", t.duty, t.pos);
        assert!(t.place(g.clock, &g.walked).0.distance(t.pos) < 0.5, "{:?} is left behind", t.duty);
    }
    // A shot stops the platoon, and then it goes on
    let platoon = g.list.iter().position(|t| t.duty == Duty::Drill).unwrap();
    let at = g.list[platoon].pos;
    g.update(DT, Vec2::INFINITY, focus, Some((at + 10.0, 60.0)), &zombies, &world, &mut shots);
    for _ in 0..60 {
        g.update(DT, Vec2::INFINITY, focus, None, &zombies, &world, &mut shots);
    }
    assert!(g.list[platoon].pos.distance(at) < 0.2);
    for _ in 0..300 {
        g.update(DT, Vec2::INFINITY, focus, None, &zombies, &world, &mut shots);
    }
    assert!(g.list[platoon].pos.distance(at) > 2.0);
    assert!(shots.is_empty());
}

/// Creatures in the base are shot at, and the whole game holds with it.
#[test]
fn creatures_that_come_into_the_base_are_shot() {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::BigCity);
    game.god_mode = true;
    game.skip_cinematic();
    (0..5).for_each(|_| game.step(DT, 1280.0, 720.0));
    assert!(!game.cinematic_active());
    game.allies.allies.clear();
    let (lo, hi) = grounds();
    // A crossing of two lanes, where a patrol goes by
    let at = lo + (hi - lo) * 0.25;
    game.player.position = at;
    game.step(DT, 1280.0, 720.0);
    for k in 0..4 {
        game.zombies.rise(at + Vec2::new(k as f32 * 1.5, 14.0), 0.0, false);
    }
    let before = game.zombies.alive_count();
    assert!(before >= 4);
    for _ in 0..(12.0 / DT) as usize {
        game.step(DT, 1280.0, 720.0);
    }
    println!("{before} creatures, {} left", game.zombies.alive_count());
    assert!(game.zombies.alive_count() < before);
}
