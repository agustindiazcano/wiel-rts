use super::*;
use crate::game::ids::MapId;
use crate::game::items::{Item, Pack};
use crate::game::weapons::WeaponKind;
use winit::event::MouseButton;

const DT: f32 = 1.0 / 40.0;

fn station() -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::Hollow);
    game.god_mode = true;
    game.zombies.reset();
    game
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        game.step(DT, 1280.0, 720.0);
        game.input.end_frame();
        game.zombies.reset();
    }
}

fn press(game: &mut Game, key: KeyCode) {
    game.input.handle_key(key, true);
    run(game, DT);
    game.input.handle_key(key, false);
    run(game, DT);
}

fn click(game: &mut Game) {
    game.input.handle_mouse_button(MouseButton::Left, true);
    run(game, DT);
    game.input.handle_mouse_button(MouseButton::Left, false);
    run(game, DT);
}

/// The crosshair of the first person goes to `at`.
fn look_at(game: &mut Game, at: Vec3) {
    (game.shoulder.on, game.player.behind) = (false, false);
    let d = at - game.player.eye_world_pos();
    (game.camera.fps_yaw, game.camera.fps_pitch) = (d.x.atan2(d.z), d.y.atan2(Vec2::new(d.x, d.z).length()));
    run(game, DT * 2.0);
}

/// Soldiers wait behind the player, out of the way of the crosshair.
fn wait_behind(game: &mut Game, back: Vec2) {
    let me = game.player.position;
    for (i, a) in game.allies.allies.iter_mut().enumerate() {
        let at = me + back + back.perp() * (i as f32 - 1.0);
        a.pos = at;
        a.was = at;
        a.order(at, at);
    }
}

/// Turns the wheel until the click asks for `act`.
fn choose(game: &mut Game, act: Act) {
    for _ in 0..MOST {
        if game.pointing.act() == Some(act) {
            return;
        }
        game.input.handle_scroll(-1.0);
        run(game, DT);
    }
    panic!("{act:?} is not offered for {:?}: {:?}", game.pointing.target, game.pointing.acts);
}

/// Points at soldier `i` standing in front of the player, and clicks.
fn select(game: &mut Game, i: usize) {
    let at = game.player.position + Vec2::new(0.0, 2.5);
    (game.allies.allies[i].pos, game.allies.allies[i].was) = (at, at);
    look_at(game, Vec3::new(at.x, 1.1, at.y));
    let there = game.allies.allies[i].pos;
    look_at(game, Vec3::new(there.x, 1.1, there.y));
    assert_eq!(game.pointing.target, Some(Target::Marine(i)));
    click(game);
    assert!(game.allies.allies[i].selected);
}

fn door(game: &Game, sign: &str) -> usize {
    crate::game::world::hollow::doors().position(|w| w.sign == sign).filter(|&k| k < game.world.barriers.list.len()).expect("a door")
}

#[test]
fn a_click_selects_a_marine_and_another_sends_them() {
    let mut game = station();
    // The rest does not get in the way.
    game.allies.allies.truncate(1);
    let ammo = game.player.ammo;
    press(&mut game, KeyCode::KeyJ);
    assert!(game.pointing.on);
    select(&mut game, 0);
    let goal = game.player.position + Vec2::new(-3.5, 3.0);
    look_at(&mut game, Vec3::new(goal.x, 0.0, goal.y));
    choose(&mut game, Act::GoCrouched);
    click(&mut game);
    run(&mut game, 5.0);
    let a = &game.allies.allies[0];
    assert!(a.pos.distance(goal) < 0.9 && a.stance == Stance::Crouched, "at {} for {goal}, {:?}", a.pos, a.stance);
    // X is theirs, and the player did not fire nor kneel.
    press(&mut game, KeyCode::KeyX);
    assert_eq!((game.allies.allies[0].stance, game.player.stance), (Stance::Standing, Stance::Standing));
    press(&mut game, KeyCode::KeyZ);
    assert_eq!(game.allies.allies[0].stance, Stance::Prone);
    assert_eq!(game.player.ammo, ammo);
    // The right button goes back to the weapon.
    game.input.handle_mouse_button(MouseButton::Right, true);
    run(&mut game, 0.1);
    assert!(!game.pointing.on && game.allies.selected_count() == 0);
}

#[test]
fn a_door_is_opened_closed_welded_and_cut() {
    let mut game = station();
    let k = door(&game, "WATCH ROOM");
    let o = game.world.barriers.list[k];
    game.player.position = o.flat() + Vec2::new(-1.5, 4.5);
    wait_behind(&mut game, Vec2::new(0.0, 1.2));
    press(&mut game, KeyCode::KeyJ);
    // Nobody selected: whoever can and is closest goes.
    for (act, end) in [(Act::Open, OpeningState::Open), (Act::Close, OpeningState::Closed), (Act::Weld, OpeningState::Welded), (Act::Unweld, OpeningState::Open), (Act::Weld, OpeningState::Welded)] {
        // The frame, which is there with the door open too
        let at = o.pos + Vec3::new(o.half_w + 0.1, 1.9, 0.0);
        look_at(&mut game, at);
        assert_eq!(game.pointing.target, Some(Target::Door(k)), "{act:?}");
        choose(&mut game, act);
        click(&mut game);
        assert!(game.allies.allies.iter().any(|a| a.work.is_some()), "{act:?}: {}", game.engineer.note.as_str());
        run(&mut game, 14.0);
        assert_eq!(game.world.barriers.list[k].state, end, "{act:?}");
        assert!(game.allies.allies.iter().all(|a| a.work.is_none()), "{act:?}");
    }
}

#[test]
fn a_marine_works_the_console_and_hacks_a_lock() {
    let mut game = station();
    let armory = door(&game, "ARMORY");
    assert!(game.door_lock(armory).is_err(), "there is no power");
    let at = game.hollow.console().expect("the generator");
    game.player.position = Vec2::new(at.x, at.z) + Vec2::new(0.0, -6.0);
    game.allies.allies[0].pos = game.player.position + Vec2::new(1.0, 1.0);
    press(&mut game, KeyCode::KeyJ);
    look_at(&mut game, at);
    assert_eq!(game.pointing.target, Some(Target::Console(at)));
    click(&mut game);
    run(&mut game, 12.0);
    assert!(game.hollow.console().is_some_and(|p| p != at), "the generator did not start");
    // One of the locks that the quarantine keeps
    let k = door(&game, "EAST HALL");
    let o = game.world.barriers.list[k];
    assert_eq!(o.state, OpeningState::Locked);
    game.player.position = o.flat() + Vec2::new(0.0, -3.0);
    game.allies.allies.truncate(3);
    wait_behind(&mut game, Vec2::new(0.0, -1.2));
    look_at(&mut game, o.pos + Vec3::Y * 1.4);
    choose(&mut game, Act::Hack);
    click(&mut game);
    run(&mut game, 14.0);
    assert_eq!(game.world.barriers.list[k].state, OpeningState::Open);
    // What the command seals stays shut.
    let lift = door(&game, "LIFT");
    assert!(game.door_lock(lift).is_err());
}

#[test]
fn a_marine_takes_the_weapon_or_the_ammo_it_is_told_to() {
    let mut game = station();
    let at = game.player.position + Vec2::new(-2.5, 3.0);
    game.loot.list.clear();
    game.allies.allies.truncate(1);
    let mut pack = Pack::default();
    for kind in [ItemKind::Weapon(WeaponKind::Shotgun), ItemKind::Mag(WeaponKind::Shotgun), ItemKind::Mag(WeaponKind::Shotgun), ItemKind::Mag(WeaponKind::AssaultRifle), ItemKind::Medkit] {
        assert!(pack.add(Item::new(kind)));
    }
    game.loot.push(Vec3::new(at.x, 0.0, at.y), "ON THE GROUND", false, pack);
    wait_behind(&mut game, Vec2::new(1.2, 0.0));
    press(&mut game, KeyCode::KeyJ);
    let mags = |g: &Game, w| g.allies.allies[0].kit.inventory.pack.count(ItemKind::Mag(w));
    let rifle = mags(&game, WeaponKind::AssaultRifle);
    look_at(&mut game, Vec3::new(at.x, 0.1, at.y));
    choose(&mut game, Act::TakeAmmo);
    click(&mut game);
    run(&mut game, 5.0);
    assert_eq!((mags(&game, WeaponKind::AssaultRifle), mags(&game, WeaponKind::Shotgun)), (rifle + 1, 0));
    look_at(&mut game, Vec3::new(at.x, 0.1, at.y));
    choose(&mut game, Act::TakeWeapon);
    click(&mut game);
    run(&mut game, 5.0);
    assert_eq!(game.allies.allies[0].weapon, WeaponKind::Shotgun);
    assert_eq!(mags(&game, WeaponKind::Shotgun), 2);
    // The medkit stays there: nobody asked for it.
    assert_eq!(game.loot.list.len(), 1);
}

#[test]
fn short_of_ammo_they_take_what_they_see_by_themselves() {
    let mut game = station();
    game.loot.list.clear();
    game.allies.allies.truncate(1);
    let mag = ItemKind::Mag(WeaponKind::AssaultRifle);
    let bag = |game: &mut Game, at: Vec2| {
        let mut pack = Pack::default();
        pack.add(Item::new(mag));
        game.loot.push(Vec3::new(at.x, 0.0, at.y), "ON THE GROUND", false, pack)
    };
    let me = game.player.position;
    let near = bag(&mut game, me + Vec2::new(-3.6, 2.0));
    // On the other side of the wall of the watch room
    let hidden = bag(&mut game, Vec2::new(3.5, 34.8));
    run(&mut game, 4.0);
    assert!(game.loot.get(near).is_some(), "it had enough");
    let pack = &mut game.allies.allies[0].kit.inventory.pack;
    while pack.count(mag) > 1 {
        let k = pack.find(mag).unwrap();
        pack.remove(k);
    }
    run(&mut game, 6.0);
    assert!(game.loot.get(near).is_none(), "it did not take the magazine");
    let pack = &mut game.allies.allies[0].kit.inventory.pack;
    while let Some(k) = pack.find(mag) {
        pack.remove(k);
    }
    run(&mut game, 4.0);
    assert!(game.loot.get(hidden).is_some(), "it took it through the wall");
}
