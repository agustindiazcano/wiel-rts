use super::*;
use crate::game::ids::MapId;
use glam::Vec3;

fn hunt() -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::EarthOutpost);
    game.skip_cinematic();
    // The squad lands while the cinematic is being skipped.
    while game.cinematic_active() {
        game.step(0.02, 1280.0, 720.0);
    }
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    game.menu.threat.stalker = true;
    game
}

fn step(game: &mut Game) {
    game.god_mode = true;
    game.step(0.02, 1280.0, 720.0);
}

#[test]
fn the_director_never_gives_the_place_of_the_player_away() {
    let world = World::generate(MapId::EarthOutpost);
    let nav = Nav::new(&world);
    let (mut d, player) = (Director::default(), Vec2::new(4.0, -3.0));
    let mut beast = Beast { at: Vec2::new(40.0, 20.0), aware: 0.0, health: 1.0, burnt: false };
    let (mut searches, mut last, mut closest) = (0, Vec2::ZERO, f32::MAX);
    for _ in 0..20_000 {
        let s = d.update(0.05, player, &beast, &world, &nav);
        if d.phase == Phase::Prowl {
            if d.goal != last {
                (searches, last) = (searches + 1, d.goal);
                closest = closest.min(d.goal.distance(player));
            }
        }
        beast.at += (s.goal - beast.at).clamp_length_max(3.0 * 0.05);
    }
    assert!(searches > 20 && closest >= TIGHT * NEVER_ON - 0.01, "{searches} searches, {closest} m");
}

#[test]
fn the_pressure_comes_and_goes() {
    let world = World::generate(MapId::EarthOutpost);
    let nav = Nav::new(&world);
    let mut d = Director::default();
    let mut beast = Beast { at: Vec2::new(40.0, 20.0), aware: 0.0, health: 1.0, burnt: false };
    let (mut visits, mut was) = (0, Phase::Away);
    let mut peak = 0.0f32;
    for _ in 0..24_000 {
        let s = d.update(0.05, Vec2::ZERO, &beast, &world, &nav);
        beast.at += (s.goal - beast.at).clamp_length_max(3.0 * 0.05);
        visits += (d.phase == Phase::Prowl && was != Phase::Prowl) as u32;
        was = d.phase;
        peak = peak.max(d.menace);
    }
    assert!(visits >= 3 && peak >= 1.0, "{visits} visits, peak {peak}");
    // It does not leave somebody it sees, however long it takes.
    d.enter(Phase::Prowl);
    (d.menace, d.fresh, beast.aware, beast.at) = (1.0, 1.0, 1.0, Vec2::X * 5.0);
    (0..400).for_each(|_| {
        d.update(0.05, Vec2::ZERO, &beast, &world, &nav);
    });
    assert_eq!(d.phase, Phase::Prowl);
}

#[test]
fn fire_drives_it_off_for_less_time_each_time() {
    let world = World::generate(MapId::EarthOutpost);
    let nav = Nav::new(&world);
    let mut d = Director::default();
    let mut pauses = Vec::new();
    for _ in 0..6 {
        d.enter(Phase::Prowl);
        d.update(0.02, Vec2::ZERO, &Beast { at: Vec2::X * 6.0, aware: 1.0, health: 1.0, burnt: true }, &world, &nav);
        assert_eq!(d.phase, Phase::Leave);
        pauses.push(d.pause);
    }
    assert!(pauses.windows(2).all(|p| p[1] < p[0] || p[1] == LEAST_FEAR), "{pauses:?}");
}

#[test]
fn it_hunts_by_its_senses_even_outside_stealth() {
    let mut game = hunt();
    step(&mut game);
    let i = game.zombies.hunter().expect("nobody came");
    game.stalker.enter(Phase::Prowl);
    // Behind it and still, the player is not there for it.
    let at = game.player.position + Vec2::new(0.0, 9.0);
    for _ in 0..100 {
        game.zombies.move_hunter(at);
        game.zombies.face(i, at * 2.0 - game.player.position);
        step(&mut game);
        assert!(game.zombies.watch(i).0 < 1.0);
    }
    // Face to face it finds them, and strikes.
    let (mut bitten, mut pounced, mut closest) = (false, false, f32::MAX);
    for k in 0..400 {
        if k < 40 {
            game.zombies.face(i, game.player.position);
        }
        step(&mut game);
        bitten |= !game.bites.is_empty();
        // Only a pounce puts it on top of them.
        pounced |= game.zombies.is_pouncing(i);
        if !pounced {
            closest = closest.min(game.zombies.position(i).distance(game.player.position));
        }
    }
    assert!(bitten && closest > 0.5, "bitten: {bitten}, {closest} m");
}

#[test]
fn waves_do_not_wait_for_it_and_it_comes_only_once() {
    let mut game = hunt();
    step(&mut game);
    assert_eq!((game.zombies.alive_count(), game.zombies.remaining_in_wave()), (1, 0));
    let i = game.zombies.hunter().unwrap();
    let from = game.zombies.feet(i) + Vec3::new(0.0, 1.2, -5.0);
    let mut shots = 0;
    while game.zombies.hunter().is_some() && shots < 200 {
        let i = game.zombies.hunter().unwrap();
        let aim = game.zombies.aim_point(i, crate::game::ballistics::Zone::Torso);
        game.zombies.shoot(from, (aim - from).normalize(), 30.0, 120.0);
        shots += 1;
    }
    assert!((8..60).contains(&shots), "{shots} shots of 120");
    (0..300).for_each(|_| step(&mut game));
    assert!(game.stalker.dead && game.zombies.hunter().is_none());
    game.restart();
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    step(&mut game);
    step(&mut game);
    assert!(!game.stalker.dead && game.zombies.hunter().is_some());
}

#[test]
fn turned_off_it_leaves_the_map() {
    let mut game = hunt();
    step(&mut game);
    assert!(game.zombies.hunter().is_some());
    game.menu.threat.stalker = false;
    step(&mut game);
    assert_eq!((game.zombies.hunter(), game.zombies.alive_count()), (None, 0));
}
