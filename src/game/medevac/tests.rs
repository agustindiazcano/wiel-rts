use super::*;
use crate::game::haul::tests::{hold, press, steps, yard};
use crate::game::items::{Item, ItemKind};
use crate::game::vehicles::VehicleKind;

/// The yard of the crate, without it, and with a wounded soldier ahead.
fn ward(role: Role) -> Game {
    let mut game = yard(1.0);
    game.world.props.pop();
    game.world.index_colliders();
    game.nav.rebuild(&game.world);
    game.allies.post(role, Vec2::new(0.0, 1.4), 0.0);
    game.allies.hurt(0, 1e4);
    steps(&mut game, 0.6);
    game
}

#[test]
fn the_player_drags_and_carries_a_wounded_and_never_throws_them() {
    let mut game = ward(Role::Rifleman);
    press(&mut game, KeyCode::KeyE);
    assert_eq!(game.allies.in_hands(), Some(0));
    game.input.handle_key(KeyCode::KeyS, true);
    steps(&mut game, 2.0);
    game.input.handle_key(KeyCode::KeyS, false);
    let d = game.allies.allies[0].pos.distance(game.player.position);
    assert!(game.player.position.y < -3.0 && (1.8..2.2).contains(&d), "{d} m behind");
    hold(&mut game, KeyCode::KeyE, 1.0);
    assert!(game.allies.allies[0].carried.is_some_and(|c| c.slung.is_some()));
    game.input.handle_mouse_button(winit::event::MouseButton::Left, true);
    steps(&mut game, 0.2);
    game.input.handle_mouse_button(winit::event::MouseButton::Left, false);
    assert_eq!(game.allies.in_hands(), Some(0));
    press(&mut game, KeyCode::KeyE);
    assert!(game.allies.in_hands().is_none() && game.allies.allies[0].wounded());
}

#[test]
fn an_aircraft_takes_the_wounded_heals_them_and_lets_them_go() {
    let mut game = ward(Role::Rifleman);
    game.vehicles.park(VehicleKind::BlackHawk, Vec2::new(-14.0, 0.0), 0.0);
    steps(&mut game, 0.6);
    hold(&mut game, KeyCode::KeyE, 1.0);
    let door = game.vehicles.list[0].doors(&game.world);
    game.player.position = if door[0].x > door[1].x { door[0] } else { door[1] } + Vec2::X * 0.6;
    steps(&mut game, 0.6);
    press(&mut game, KeyCode::KeyE);
    assert!(game.allies.allies[0].seat.is_some() && game.player.haul_pace == 1.0, "not loaded");
    steps(&mut game, 12.0);
    let a = &game.allies.allies[0];
    assert!(a.is_up() && a.seat.is_none() && !a.stretcher && a.hp >= a.max_hp * 0.55, "{:?} {} {:?}", a.vital, a.hp, a.seat);
}

#[test]
fn an_ambulance_of_the_street_takes_the_wounded() {
    let mut game = ward(Role::Rifleman);
    crate::game::world::push_prop(&mut game.world.props, crate::game::ids::MeshId::Ambulance, Vec2::new(-6.0, 0.0), 0.0, Vec3::splat(1.1), [1.0; 4], Some(Vec3::new(2.4, 3.0, 6.6)), true);
    game.world.index_colliders();
    game.nav.rebuild(&game.world);
    hold(&mut game, KeyCode::KeyE, 1.0);
    game.player.position = Vec2::new(-3.6, 0.0);
    steps(&mut game, 0.7);
    assert!(game.bed_at_hand().is_some_and(|b| b.vehicle.is_none()), "{:?}", game.allies.beds);
    press(&mut game, KeyCode::KeyE);
    assert!(game.allies.allies[0].seat.is_some() && game.vehicles.list[0].medical());
}

#[test]
fn the_player_starts_a_heart_and_raises_the_wounded() {
    let mut game = ward(Role::Rifleman);
    let give = |g: &mut Game, k| assert!(g.player.inventory.pack.add(Item::new(k)));
    game.allies.allies[0].vital = Vital::Arrest(5.0);
    // With nothing in the backpack it only wins time.
    hold(&mut game, KeyCode::KeyH, 7.0);
    assert!(matches!(game.allies.allies[0].vital, Vital::Arrest(t) if t > 4.0));
    give(&mut game, ItemKind::Defibrillator);
    hold(&mut game, KeyCode::KeyH, 2.7);
    assert!(matches!(game.allies.allies[0].vital, Vital::Down(_)));
    give(&mut game, ItemKind::Adrenaline);
    hold(&mut game, KeyCode::KeyH, 1.3);
    assert!(game.allies.allies[0].is_up());
    let pack = &game.player.inventory.pack;
    assert_eq!((pack.count(ItemKind::Adrenaline), pack.count(ItemKind::Defibrillator)), (0, 1));
}

#[test]
fn a_selected_soldier_is_sent_for_a_wounded() {
    let mut game = ward(Role::Rifleman);
    game.allies.post(Role::Smg, Vec2::new(5.0, 5.0), 0.0);
    game.allies.allies[1].selected = true;
    assert!(!game.order_rescue_at(Vec2::new(9.0, 9.0)));
    assert!(game.order_rescue_at(game.allies.allies[0].pos));
    game.player.position = Vec2::new(-16.0, 0.0);
    steps(&mut game, 3.0);
    assert!(game.allies.allies[0].carried.is_some_and(|c| c.slung.is_some()), "{:?}", game.allies.allies[1].errand);
    steps(&mut game, 8.0);
    assert!(game.allies.allies[0].carried.is_none() && game.allies.allies[0].pos.x < -11.0, "{}", game.allies.allies[0].pos);
}
