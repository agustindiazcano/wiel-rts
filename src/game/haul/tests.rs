use super::*;
use crate::game::gait;
use crate::game::ids::MeshId;
use crate::game::zombie::ZombieKind;

const DT: f32 = 1.0 / 60.0;

pub(in crate::game) fn steps(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT).round() as usize {
        game.step(DT, 1280.0, 720.0);
    }
}

pub(in crate::game) fn press(game: &mut Game, key: KeyCode) {
    hold(game, key, DT);
}

pub(in crate::game) fn hold(game: &mut Game, key: KeyCode, seconds: f32) {
    game.input.handle_key(key, true);
    steps(game, seconds);
    game.input.handle_key(key, false);
    game.step(DT, 1280.0, 720.0);
}

/// An empty outpost in first person, looking to +Z, with a crate of size `scale` ahead.
pub(in crate::game) fn yard(scale: f32) -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    game.world.props.retain(|p| p.center.length() > 30.0);
    crate::game::world::push_prop(&mut game.world.props, MeshId::Crate, Vec2::new(0.0, 1.8), 0.0, Vec3::splat(scale), [1.0; 4], Some(Vec3::new(1.4, 1.2, 1.4) * scale), true);
    game.world.index_colliders();
    game.nav.rebuild(&game.world);
    game.player.position = Vec2::ZERO;
    game.camera.toggle_mode(game.player.eye_world_pos(), 0.0);
    game.camera.fps_yaw = 0.0;
    game.step(DT, 1280.0, 720.0);
    game.loot.list.clear();
    game
}

fn click(game: &mut Game) {
    game.input.handle_mouse_button(winit::event::MouseButton::Left, true);
    game.step(DT, 1280.0, 720.0);
}

#[test]
fn a_crate_is_lifted_carried_and_set_down() {
    let mut game = yard(1.0);
    let blocked = |g: &Game| g.nav.is_blocked(Vec2::new(0.0, 1.8));
    assert!(blocked(&game));
    press(&mut game, KeyCode::KeyE);
    assert!(game.haul.thing.is_some() && !blocked(&game), "it stayed in the way");
    // It slows down, and there is no running with it.
    game.input.handle_key(KeyCode::KeyW, true);
    game.input.handle_key(KeyCode::ShiftLeft, true);
    steps(&mut game, 1.0);
    let v = game.player.velocity.length();
    assert!(v > 2.0 && v < gait::RUN * 0.85, "{v} m/s");
    game.input.handle_key(KeyCode::KeyW, false);
    game.input.handle_key(KeyCode::ShiftLeft, false);
    steps(&mut game, 0.5);
    press(&mut game, KeyCode::KeyE);
    steps(&mut game, 3.0);
    assert!(game.haul.thing.is_none() && game.player.haul_pace == 1.0);
    let at = game.world.loose[0].pos;
    assert!(game.world.loose[0].is_still() && game.nav.is_blocked(Vec2::new(at.x, at.z)), "{at}");
    assert!(game.player.position.distance(Vec2::new(at.x, at.z)) < 2.2);
    game.restart();
    assert!(game.world.loose.is_empty() && blocked(&game), "a new battle starts with everything in place");
}

#[test]
fn a_heavy_crate_stays_where_it_is() {
    let mut game = yard(1.5);
    game.player.position = Vec2::new(0.0, -0.4);
    press(&mut game, KeyCode::KeyE);
    assert!(game.haul.thing.is_none() && game.haul.note == "TOO HEAVY TO LIFT");
}

#[test]
fn a_click_throws_the_crate_and_not_a_bullet() {
    let mut game = yard(1.0);
    press(&mut game, KeyCode::KeyE);
    game.zombies.settle(Vec2::new(0.0, 6.0), ZombieKind::Shambler, 0);
    let (rounds, hp) = (game.player.ammo, game.zombies.health(0));
    click(&mut game);
    assert!(game.haul.thing.is_none());
    let v = game.world.loose[0].vel.length();
    assert!((6.0..11.5).contains(&v), "{v} m/s");
    // With the button still down nothing is fired either.
    steps(&mut game, 1.5);
    assert_eq!(game.player.ammo, rounds);
    assert!(game.zombies.health(0) < hp - 0.15, "from {hp} to {}", game.zombies.health(0));
}

#[test]
fn a_light_thing_flies_faster_and_weighs_less_on_the_legs() {
    assert!(throw_speed(21.0) > throw_speed(28.0) && throw_speed(28.0) > throw_speed(44.0));
    assert!(load_factor(21.0) > load_factor(44.0) && load_factor(44.0) > 0.5);
}

/// `yard` without the crate and with a dead hostile of `kind` ahead.
fn morgue(kind: ZombieKind) -> Game {
    let mut game = yard(1.0);
    game.world.props.pop();
    game.world.index_colliders();
    game.nav.rebuild(&game.world);
    game.zombies.settle(Vec2::new(0.0, 1.2), kind, 0);
    let feet = game.zombies.feet(0);
    game.zombies.blast(feet, 2.0, 1e6, &mut Vec::new());
    steps(&mut game, 0.6);
    game
}

#[test]
fn a_tap_drags_a_body_and_holding_the_key_slings_it() {
    let mut game = morgue(ZombieKind::Shambler);
    press(&mut game, KeyCode::KeyE);
    assert!(game.zombies.held.is_some() && !game.haul.slung);
    let dragging = game.player.haul_pace;
    game.input.handle_key(KeyCode::KeyS, true);
    steps(&mut game, 2.0);
    game.input.handle_key(KeyCode::KeyS, false);
    let d = game.zombies.position(0).distance(game.player.position);
    assert!(game.player.position.y < -3.0 && (d - 2.0).abs() < 0.1, "at {}, body {d} m away", game.player.position);
    hold(&mut game, KeyCode::KeyE, 1.0);
    assert!(game.haul.slung && game.zombies.held.is_some_and(|h| h.slung.is_some()));
    assert!(game.player.haul_pace > dragging, "carrying is faster than dragging");
    assert_eq!(game.zombies.position(0), game.player.position);
    // It stays there for as long as it is carried.
    steps(&mut game, 30.0);
    assert!(game.zombies.held.is_some());
    press(&mut game, KeyCode::KeyE);
    steps(&mut game, 1.0);
    assert!(game.zombies.held.is_none() && game.player.haul_pace == 1.0);
}

#[test]
fn a_body_is_thrown_at_whoever_comes() {
    let mut game = morgue(ZombieKind::Shambler);
    hold(&mut game, KeyCode::KeyE, 1.0);
    game.zombies.settle(Vec2::new(0.0, 2.6), ZombieKind::Shambler, 0);
    let live = game.zombies.nth_alive(0).unwrap();
    let hp = game.zombies.health(live);
    let rounds = game.player.ammo;
    click(&mut game);
    steps(&mut game, 1.0);
    assert!(game.zombies.held.is_none() && game.player.ammo == rounds);
    let live = game.zombies.nth_alive(0).unwrap();
    assert!(game.zombies.health(live) < hp, "it was not hit");
}

#[test]
fn only_what_the_back_bears_is_carried() {
    let mut game = morgue(ZombieKind::Brute);
    hold(&mut game, KeyCode::KeyE, 1.0);
    assert!(game.zombies.held.is_none() && game.haul.note == "TOO HEAVY TO CARRY");
    press(&mut game, KeyCode::KeyE);
    assert!(game.zombies.held.is_some(), "it can still be dragged");
}

#[test]
fn a_pistol_fires_while_dragging_and_a_rifle_does_not() {
    for (weapon, fires) in [(crate::game::weapons::WeaponKind::Pistol, true), (crate::game::weapons::WeaponKind::AssaultRifle, false)] {
        let mut game = morgue(ZombieKind::Runner);
        game.player.inventory.unlock_and_equip(weapon);
        game.player.equip_weapon(weapon);
        press(&mut game, KeyCode::KeyE);
        steps(&mut game, 0.5);
        let rounds = game.player.ammo;
        click(&mut game);
        assert_eq!(game.player.ammo < rounds, fires, "{weapon:?}");
    }
}
