use super::*;
use crate::game::allies::Role;
use crate::game::ids::MapId;
use crate::game::items::SENTRY_ROUNDS;
use crate::game::zombie::ZombieKind;

const DT: f32 = 1.0 / 60.0;
const HERE: Vec2 = Vec2::new(24.0, 34.0);

/// The yard of the lab, with nobody else, as a battlefield.
fn yard() -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::PhysicsLab);
    game.lab.active = false;
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    (game.player.position, game.player.yaw) = (HERE, 0.0);
    game
}

fn steps(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        game.step(DT, 1280.0, 720.0);
    }
}

fn press(game: &mut Game, key: KeyCode) {
    game.input.handle_key(key, true);
    game.step(DT, 1280.0, 720.0);
    game.input.handle_key(key, false);
}

fn give(game: &mut Game, kind: ItemKind) {
    assert!(game.player.inventory.pack.add(Item::new(kind)));
}

fn have(game: &Game, g: Gadget) -> u32 {
    game.player.inventory.pack.count(ItemKind::Gadget(g))
}

#[test]
fn c4_waits_for_the_radio_and_leaves_no_body() {
    let mut game = yard();
    give(&mut game, ItemKind::Gadget(Gadget::C4));
    press(&mut game, KeyCode::Comma);
    assert_eq!((game.gadgets.planted.len(), have(&game, Gadget::C4)), (1, 0));
    let at = game.gadgets.planted[0].at;
    game.zombies.settle(Vec2::new(at.x + 1.0, at.z), ZombieKind::Shambler, 0);
    game.player.position = HERE - Vec2::Y * 25.0;
    steps(&mut game, 1.0);
    assert_eq!((game.gadgets.planted.len(), game.zombies.alive_count()), (1, 1), "it does not go off by itself");
    press(&mut game, KeyCode::Backspace);
    steps(&mut game, 0.3);
    assert_eq!((game.gadgets.planted.len(), game.zombies.alive_count()), (0, 0));
    assert!(game.gore.count() > 8, "{} pieces", game.gore.count());
}

#[test]
fn what_is_planted_goes_back_into_the_backpack() {
    let mut game = yard();
    for g in [Gadget::Claymore, Gadget::Sentry] {
        give(&mut game, ItemKind::Gadget(g));
        press(&mut game, KeyCode::Comma);
        assert_eq!(have(&game, g), 0);
        if g == Gadget::Sentry {
            game.gadgets.sentries[0].rounds = 77;
        }
        press(&mut game, KeyCode::KeyH);
        assert_eq!(have(&game, g), 1, "{g:?}");
        let k = game.player.inventory.pack.find(ItemKind::Gadget(g)).unwrap();
        assert_eq!(game.player.inventory.pack.remove(k).count, if g == Gadget::Sentry { 77 } else { 1 });
    }
    assert!(game.gadgets.planted.is_empty() && game.gadgets.sentries.is_empty());
}

#[test]
fn a_claymore_only_cares_about_what_is_in_front() {
    for (side, off) in [(-3.0, false), (3.0, true)] {
        let mut game = yard();
        let at = Vec3::new(HERE.x, 0.0, HERE.y - 20.0);
        game.gadgets.plant(Gadget::Claymore, at, Quat::IDENTITY, 0.0, 0);
        game.player.position = HERE + Vec2::Y * 5.0;
        steps(&mut game, ARMING + 0.1);
        // The player and the squad do not set it off.
        game.player.position = Vec2::new(at.x, at.z + 2.0);
        steps(&mut game, 0.3);
        assert_eq!(game.gadgets.planted.len(), 1);
        game.player.position = HERE + Vec2::Y * 5.0;
        game.zombies.settle(Vec2::new(at.x, at.z + side), ZombieKind::Runner, 0);
        steps(&mut game, 0.1);
        assert_eq!(game.gadgets.planted.is_empty(), off, "from {side}");
        assert_eq!(game.zombies.alive_count() == 0, off);
    }
}

#[test]
fn a_sentry_kills_what_comes_until_it_has_no_rounds() {
    let mut game = yard();
    let at = Vec3::new(HERE.x, 0.0, HERE.y - 20.0);
    game.gadgets.plant(Gadget::Sentry, at, Quat::IDENTITY, 0.0, SENTRY_ROUNDS);
    game.zombies.settle(Vec2::new(at.x + 12.0, at.z), ZombieKind::Shambler, 0);
    steps(&mut game, 5.0);
    assert_eq!(game.zombies.alive_count(), 0);
    assert!((100..SENTRY_ROUNDS).contains(&game.gadgets.sentries[0].rounds), "{} rounds left", game.gadgets.sentries[0].rounds);
    // Without rounds they tear it down.
    game.gadgets.sentries[0].rounds = 0;
    for k in 0..4 {
        game.zombies.settle(Vec2::new(at.x + 2.0 + k as f32, at.z), ZombieKind::Brute, 0);
    }
    steps(&mut game, 25.0);
    assert!(game.gadgets.sentries.is_empty());
}

#[test]
fn a_soldier_sets_up_a_sentry_and_brings_it_back() {
    let mut game = yard();
    game.allies.spawn_near(Role::Rifleman, HERE, &game.world);
    let kind = ItemKind::Gadget(Gadget::Sentry);
    assert!(!game.assign(Task::Deploy(Gadget::Sentry, HERE - Vec2::Y * 8.0)), "nobody is selected");
    game.allies.allies[0].selected = true;
    assert!(!game.assign(Task::Deploy(Gadget::Sentry, HERE - Vec2::Y * 8.0)), "it has none");
    game.allies.allies[0].kit.inventory.pack.add(Item::new(kind));
    let goal = HERE - Vec2::Y * 8.0;
    assert!(game.assign(Task::Deploy(Gadget::Sentry, goal)));
    steps(&mut game, 6.0);
    assert_eq!((game.gadgets.sentries.len(), game.allies.allies[0].kit.inventory.pack.count(kind)), (1, 0));
    assert!(Vec2::new(game.gadgets.sentries[0].at.x, game.gadgets.sentries[0].at.z).distance(goal) < 3.0);
    game.allies.allies[0].selected = true;
    let s = game.gadgets.sentries[0].at;
    assert!(game.assign(Task::Pack(Vec2::new(s.x, s.z))));
    steps(&mut game, 3.0);
    assert_eq!((game.gadgets.sentries.len(), game.allies.allies[0].kit.inventory.pack.count(kind)), (0, 1));
}

#[test]
fn one_charge_sets_off_the_next() {
    let mut game = yard();
    game.player.position = HERE + Vec2::new(0.0, 8.0);
    for k in 0..4 {
        game.gadgets.plant(Gadget::C4, Vec3::new(HERE.x, 0.0, HERE.y - 20.0 - 3.0 * k as f32), Quat::IDENTITY, 0.0, 0);
    }
    game.gadgets.planted[0].fuse = Some(0.0);
    steps(&mut game, 1.5);
    assert!(game.gadgets.planted.is_empty());
}

/// Legs that give way leave the player and the squad crawling, but alive, and medicine gets them up.
#[test]
fn wounded_legs_crawl_until_somebody_mends_them() {
    let mut game = yard();
    game.allies.spawn_near(Role::Rifleman, HERE, &game.world);
    for _ in 0..40 {
        game.player.hurt_legs(20.0);
        game.allies.hurt_legs(0, 20.0);
    }
    steps(&mut game, 1.0);
    assert!(game.player.alive && game.allies.allies[0].is_up());
    assert!(game.player.pose().1 > 0.9 && game.allies.allies[0].prone > 0.9);
    let from = game.player.position;
    game.input.handle_key(KeyCode::ShiftLeft, true);
    game.input.handle_key(KeyCode::KeyW, true);
    steps(&mut game, 1.0);
    game.input.handle_key(KeyCode::ShiftLeft, false);
    game.input.handle_key(KeyCode::KeyW, false);
    let went = game.player.position.distance(from);
    assert!((0.2..1.6).contains(&went), "{went} m in a second");
    game.player.treat(50.0, 1.0);
    game.allies.allies[0].heal(70.0);
    press(&mut game, KeyCode::KeyZ);
    steps(&mut game, 1.0);
    assert!(!game.player.harm.crippled() && game.player.pose().1 < 0.1);
    assert!(!game.allies.allies[0].harm.crippled());
}

/// With bad legs the player still chooses between kneeling and lying, and gets up after some rest.
#[test]
fn the_player_gets_up_from_wounded_legs_without_help() {
    let mut game = yard();
    (0..40).for_each(|_| game.player.hurt_legs(20.0));
    steps(&mut game, 1.0);
    assert!(game.player.pose().1 > 0.9);
    press(&mut game, KeyCode::KeyX);
    steps(&mut game, 1.0);
    assert!(game.player.harm.crippled() && game.player.pose().0 > 0.9, "it kneels");
    press(&mut game, KeyCode::KeyZ);
    steps(&mut game, 1.0);
    assert!(game.player.pose().1 > 0.9, "it lies down");
    press(&mut game, KeyCode::Space);
    steps(&mut game, 1.0);
    assert!(game.player.harm.crippled() && game.player.pose().0 > 0.9, "it kneels again");
    let left = game.player.harm.until_up();
    assert!((1.0..16.0).contains(&left), "{left}");
    steps(&mut game, left + 0.5);
    press(&mut game, KeyCode::KeyX);
    steps(&mut game, 1.0);
    assert!(!game.player.harm.crippled() && game.player.pose().0 < 0.1 && game.player.pose().1 < 0.1);
}

/// A drum next to a soldier leaves nothing of them, but their things stay.
#[test]
fn an_explosion_tears_a_soldier_apart() {
    let mut game = yard();
    game.allies.spawn_near(Role::Rifleman, HERE, &game.world);
    game.player.position = HERE + Vec2::Y * 9.0;
    let feet = game.allies.allies[0].feet();
    // The map scatters its things in the first frame.
    steps(&mut game, 0.05);
    let things = game.loot.list.len();
    let feet = Vec3::new(game.allies.allies[0].pos.x, feet.y, game.allies.allies[0].pos.y);
    game.blow_up(feet, 6.0, 400.0, true);
    assert!(game.allies.allies[0].torn && game.gore.count() > 8);
    steps(&mut game, 0.5);
    assert!(game.allies.allies.is_empty());
    assert_eq!(game.loot.list.len(), things + 1);
}
