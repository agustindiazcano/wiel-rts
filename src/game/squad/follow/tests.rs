use super::*;
use crate::game::allies::Role;
use crate::game::Game;

const START: Vec2 = Vec2::new(0.0, 12.0);

/// Four riflemen on the main street of TOWN, with nobody else.
fn street(follow: Follow) -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::Town);
    game.skip_cinematic();
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    game.player.position = START;
    for _ in 0..4 {
        game.allies.spawn_near(Role::Rifleman, START, &game.world);
    }
    game.allies.squad.follow = follow;
    rest(&mut game, 1.0);
    game
}

fn rest(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / 0.02) as usize {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
    }
}

/// The player goes to `to` at a run.
fn go(game: &mut Game, to: Vec2) {
    while game.player.position.distance(to) > 0.2 {
        let step = (to - game.player.position).clamp_length_max(0.1);
        game.player.position += step;
        rest(game, 0.02);
    }
}

fn places(game: &Game) -> Vec<Vec2> {
    game.allies.allies.iter().map(|a| a.pos).collect()
}

fn moved(game: &Game, from: &[Vec2]) -> f32 {
    places(game).iter().zip(from).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max)
}

#[test]
fn by_bounds_nobody_moves_until_the_player_is_out_of_reach() {
    let mut game = street(Follow::Bounds);
    let from = places(&game);
    go(&mut game, START + Vec2::Y * 12.0);
    rest(&mut game, 2.0);
    assert!(moved(&game, &from) < 0.6, "{} m", moved(&game, &from));
    go(&mut game, START + Vec2::Y * 45.0);
    rest(&mut game, 6.0);
    let far = game.allies.allies.iter().map(|a| a.pos.distance(game.player.position)).fold(0.0, f32::max);
    assert!(far <= game.allies.squad.reach + 1.0, "somebody is {far} m away");
}

#[test]
fn close_they_come_along_and_told_to_stay_they_do_until_called() {
    let mut game = street(Follow::Close);
    let from = places(&game);
    go(&mut game, START + Vec2::Y * 12.0);
    rest(&mut game, 2.0);
    assert!(moved(&game, &from) > 8.0);

    let mut game = street(Follow::Stay);
    let from = places(&game);
    go(&mut game, START + Vec2::Y * 45.0);
    rest(&mut game, 2.0);
    assert!(moved(&game, &from) < 0.6, "{} m", moved(&game, &from));
    game.allies.select_all();
    game.allies.command_follow_selected();
    rest(&mut game, 9.0);
    let far = game.allies.allies.iter().map(|a| a.pos.distance(game.player.position)).fold(0.0, f32::max);
    assert!(far < 14.0, "somebody is {far} m away");
    let from = places(&game);
    go(&mut game, START + Vec2::Y * 25.0);
    assert!(moved(&game, &from) < 1.5, "they were called once, and went on for {} m", moved(&game, &from));
}

#[test]
fn whoever_the_map_takes_somewhere_else_does_not_walk_back() {
    let mut game = street(Follow::Bounds);
    let to = START + Vec2::Y * 10.0;
    for (k, a) in game.allies.allies.iter_mut().enumerate() {
        a.pos = to + Vec2::X * (k as f32 * 1.2 - 1.8);
    }
    rest(&mut game, 0.02);
    let from = places(&game);
    rest(&mut game, 2.0);
    assert!(moved(&game, &from) < 0.6, "{} m", moved(&game, &from));
}

#[test]
fn a_new_battle_keeps_the_way_of_following() {
    let mut game = street(Follow::Stay);
    game.allies.squad.reach = 15.0;
    game.allies.reset();
    assert_eq!((game.allies.squad.follow, game.allies.squad.reach), (Follow::Stay, 15.0));
}

#[test]
fn in_the_missions_of_corridors_they_go_together_unless_the_player_chose() {
    let mut squad = Squad::default();
    squad.enter(MapId::Vault);
    assert_eq!(squad.follow, Follow::Close);
    squad.enter(MapId::Town);
    assert_eq!(squad.follow, Follow::Bounds);
    (squad.follow, squad.chosen) = (Follow::Stay, true);
    squad.enter(MapId::Hollow);
    assert_eq!(squad.renewed().follow, Follow::Stay);
}

#[test]
fn a_change_of_the_map_makes_only_those_next_to_it_look_again() {
    let mut game = street(Follow::Bounds);
    let spot = |at| crate::game::cover::Spot { at, peek: at, top: 1.0, face: Vec2::Y, holder: crate::game::cover::Holder::Vehicle { owner: crate::game::world::hull::Owner::Vehicle(0), tank: true } };
    for (k, a) in game.allies.allies.iter_mut().enumerate() {
        a.brain.spot = Some(spot(Vec2::new(k as f32 * 20.0, 0.0)));
        a.brain.think = 1.0;
    }
    game.world.changes.note(Vec2::new(19.0, -1.0), Vec2::new(21.0, 1.0));
    let (squad, list) = (&mut game.allies.squad, &mut game.allies.allies);
    squad.heeded = 0;
    squad.heed_changes(list, &game.world);
    let shaken: Vec<bool> = list.iter().map(|a| a.brain.shaken).collect();
    assert_eq!(shaken, [false, true, false, false]);
}

#[test]
fn the_key_changes_the_way_and_with_shift_the_distance() {
    use winit::keyboard::KeyCode;
    let mut game = street(Follow::Close);
    let mut press = |shift: bool| {
        game.input.handle_key(KeyCode::ShiftLeft, shift);
        game.input.handle_key(KeyCode::F4, true);
        rest(&mut game, 0.02);
        game.input.handle_key(KeyCode::F4, false);
        game.input.handle_key(KeyCode::ShiftLeft, false);
        rest(&mut game, 0.02);
        (game.allies.squad.follow, game.allies.squad.reach)
    };
    assert_eq!(press(false), (Follow::Bounds, 20.0));
    assert_eq!(press(true), (Follow::Bounds, 25.0));
    assert_eq!(press(true), (Follow::Bounds, 15.0));
    assert_eq!(press(false).0, Follow::Stay);
    assert_eq!(press(false).0, Follow::Close);
}
