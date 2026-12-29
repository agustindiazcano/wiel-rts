use super::*;
use crate::game::allies::Role;
use crate::game::loot::Side;
use crate::game::ids::MapId;
use crate::game::items::{Item, ItemKind};
use crate::game::zombie::ZombieKind;

fn quiet(map: MapId) -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(map);
    game.skip_cinematic();
    // The squad lands while the cinematic is being skipped.
    while game.cinematic_active() {
        game.step(0.02, 1280.0, 720.0);
    }
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    game
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / 0.05) as usize {
        game.step(0.05, 1280.0, 720.0);
    }
}

#[test]
fn the_load_follows_the_same_curve_whatever_the_step() {
    let bite = bitten(0.0, 11.0);
    let by = |dt: f32| (0..(60.0 / dt).round() as usize).fold(bite, |v, _| grow(v, dt, CLEAR));
    assert!((by(0.01) - by(1.0)).abs() < 1e-3 && by(1.0) > bite);
    // `left` says when it turns.
    let t = left(bite, CLEAR).unwrap();
    assert!((grow(bite, t, CLEAR) - TURN).abs() < 1e-3 && (90.0..180.0).contains(&t), "{t} s");
    // Three bites are faster than one, and a deep one faster than a scratch.
    assert!(left(bitten(bitten(bite, 11.0), 11.0), CLEAR).unwrap() < t && left(bitten(0.0, 22.0), CLEAR).unwrap() < t);
}

#[test]
fn the_body_beats_a_trace_and_a_medkit_in_time_cures() {
    let trace = (0..4000).fold(CLEAR * 0.9, |v, _| grow(v, 0.05, CLEAR));
    assert_eq!((trace, left(CLEAR * 0.9, CLEAR)), (0.0, None));
    assert!(left(0.20 * MEDKIT, CLEAR).is_none(), "early, it cures");
    let late = 0.85 * MEDKIT;
    assert!(left(late, CLEAR).unwrap() > 4.0 * left(0.85, CLEAR).unwrap(), "late, it buys time");
    assert!(pace(0.2) == 1.0 && pace(0.7) < 1.0 && pace(1.0) >= 1.0 - WEAKNESS - 1e-6);
}

#[test]
fn the_bite_of_an_infected_leaves_a_load_and_that_of_a_xenomorph_does_not() {
    for (map, sick) in [(MapId::EarthOutpost, true), (MapId::AlienHive, false)] {
        let mut game = quiet(map);
        game.zombies.settle(game.player.position + Vec2::new(0.0, 1.0), ZombieKind::Shambler, 0);
        for _ in 0..200 {
            game.step(0.02, 1280.0, 720.0);
            if game.player.hp < game.player.max_hp {
                break;
            }
        }
        assert!(game.player.hp < game.player.max_hp, "{map:?}: nobody bit, alive {} at {:?}, player {:?}", game.zombies.alive_count(), (game.zombies.alive_count() > 0).then(|| game.zombies.position(0)), game.player.position);
        assert_eq!(game.player.load > 0.0, sick, "{map:?}");
    }
}

#[test]
fn an_untreated_soldier_turns_and_a_medic_prevents_it() {
    let risen = |medic: bool| {
        let mut game = quiet(MapId::EarthOutpost);
        game.allies.spawn_near(Role::Rifleman, game.player.position, &game.world);
        if medic {
            game.allies.spawn_near(Role::Medic, game.player.position, &game.world);
        }
        game.allies.allies[0].load = 0.60;
        run(&mut game, left(0.60, CLEAR).unwrap() + RISE + 2.0);
        (game.infection.risen, game.allies.count())
    };
    assert_eq!(risen(false), (1, 0));
    assert_eq!(risen(true), (0, 2));
}

#[test]
fn whoever_turns_leaves_no_body_and_is_an_enemy() {
    let mut game = quiet(MapId::EarthOutpost);
    game.allies.spawn_near(Role::Rifleman, game.player.position, &game.world);
    game.allies.allies[0].load = 0.90;
    game.allies.allies[0].succumb();
    let at = game.allies.allies[0].pos;
    run(&mut game, RISE - 1.0);
    assert_eq!((game.zombies.alive_count(), game.allies.allies.len()), (0, 1));
    run(&mut game, 1.5);
    assert_eq!((game.zombies.alive_count(), game.allies.allies.len()), (1, 0));
    assert!(game.zombies.position(0).distance(at) < 4.0);
}

#[test]
fn the_dead_civilians_of_lv2_get_up_once() {
    let mut game = quiet(MapId::Refinery);
    let at = game.civilians.list[3].pos;
    assert!(game.civilians.hurt(3, 1000.0));
    game.infection.claim(at, Body::Civilian);
    game.infection.claim(at, Body::Civilian);
    let dead = game.civilians.tally()[2];
    run(&mut game, RISE * 1.3);
    assert_eq!((game.infection.risen, game.infection.waiting(), game.civilians.tally()[2]), (1, 0, dead));
    assert!(!ZombieKind::Shambler.is_xeno(MapId::Refinery) && game.zombies.kind_of(0) == ZombieKind::Shambler);
}

#[test]
fn a_medkit_works_on_somebody_healthy_but_infected() {
    let mut game = quiet(MapId::EarthOutpost);
    game.player.inventory.pack.add(Item::new(ItemKind::Medkit));
    let k = game.player.inventory.pack.find(ItemKind::Medkit).unwrap();
    assert!(game.use_item(Side::Player, k).is_err(), "not needed");
    game.player.load = 0.20;
    assert!(game.use_item(Side::Player, k).is_ok());
    assert!(left(game.player.load, CLEAR).is_none());
}

#[test]
fn the_player_turns_too_unless_the_infection_is_off() {
    let mut game = quiet(MapId::EarthOutpost);
    game.player.load = 0.90;
    game.menu.threat.infection = false;
    run(&mut game, 0.2);
    assert_eq!((game.player.load, game.player.alive), (0.0, true));
    game.menu.threat.infection = true;
    game.player.load = 0.90;
    run(&mut game, left(0.90, CLEAR).unwrap() + 0.5);
    assert!(!game.player.alive);
    game.restart();
    assert_eq!(game.player.load, 0.0);
}

#[test]
fn on_chimera_the_same_load_recedes_below_the_fever_and_grows_over_it() {
    let after = |load: f32, on: bool| {
        let mut game = quiet(MapId::Chimera);
        game.menu.threat.infection = on;
        game.player.load = load;
        game.player.hp = 1e6;
        run(&mut game, 4.0);
        game.player.load
    };
    assert!(after(0.45, true) < 0.45 && after(0.60, true) > 0.60);
    // Switched off, the spores still harm but they never win on their own.
    let off = after(0.60, false);
    assert!(off < 0.60 && off > 0.0, "{off}");
}

#[test]
fn on_chimera_a_bitten_colonist_rises_once() {
    let mut game = quiet(MapId::Chimera);
    let at = game.civilians.list[8].pos;
    let before = game.zombies.alive_count();
    game.zombies.add(at + Vec2::X * 0.6, at, ZombieKind::Runner);
    for _ in 0..1500 {
        game.step(0.02, 1280.0, 720.0);
        if game.civilians.list[8].dead() {
            break;
        }
    }
    assert!(game.civilians.list[8].dead(), "nobody bit it");
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    run(&mut game, RISE * 1.3);
    assert_eq!(game.zombies.alive_count() + game.zombies.kills, before + 1);
}
