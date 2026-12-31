use super::*;
use crate::game::allies::Role;
use crate::game::ids::MapId;
use crate::game::zombie::ZombieKind;

const DT: f32 = 0.02;

/// Open ground without hostiles, the player in the middle and a soldier of each of `roles` around.
fn field(roles: &[Role]) -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::EarthOutpost);
    game.world.props.retain(|p| p.center.length() > 45.0);
    game.world.index_colliders();
    game.nav = Nav::new(&game.world);
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    for (k, &role) in roles.iter().enumerate() {
        game.allies.post(role, Vec2::new(4.0 + 2.0 * k as f32, 4.0), 0.0);
    }
    game.player.position = Vec2::ZERO;
    game.step(DT, 1280.0, 720.0);
    game
}

fn until(game: &mut Game, seconds: f32, mut done: impl FnMut(&mut Game) -> bool) -> bool {
    (0..(seconds / DT) as usize).any(|_| {
        game.step(DT, 1280.0, 720.0);
        game.update_limp();
        done(game)
    })
}

/// A wall 6 m to the west of the origin.
fn wall(game: &mut Game) {
    let mut wall = game.world.props[0].clone();
    wall.center = Vec3::new(-6.0, 0.8, 0.0);
    wall.collider = Some(wiel_engine::math::Aabb::from_center_half(wall.center, Vec3::new(0.4, 0.8, 2.5)));
    game.world.props.push(wall);
    game.world.index_colliders();
    game.nav = Nav::new(&game.world);
}

#[test]
fn a_wounded_soldier_crawls_out_of_sight_and_leaves_blood() {
    let mut game = field(&[Role::Rifleman]);
    wall(&mut game);
    game.allies.allies[0].pos = Vec2::new(-3.0, 0.0);
    game.player.position = Vec2::new(0.0, 40.0);
    game.zombies.add_soldier(Vec2::new(24.0, 0.0), Vec2::ZERO);
    game.zombies.rebuild_grid();
    game.allies.hurt(0, 1e4);
    let gun = Vec3::new(24.0, 1.45, 0.0);
    let hidden = |g: &Game| !g.world.in_sight(gun, g.allies.allies[0].feet() + Vec3::Y * 0.35);
    assert!(!hidden(&game));
    let mut blood = 0;
    let mut fastest = 0.0f32;
    let there = (0..1500).any(|_| {
        // Only the squad moves, so that nobody finishes it off nor goes for it.
        let leader = game.leader();
        game.nav.begin_frame();
        game.allies.update(DT, leader, &game.world, &game.zombies, &mut game.nav, &mut Vec::new());
        blood += std::mem::take(&mut game.allies.stains).len();
        game.allies.stains.reserve(4);
        fastest = fastest.max(game.allies.allies[0].velocity().length());
        hidden(&game)
    });
    assert!(there, "it stays at {} going to {:?}", game.allies.allies[0].pos, game.allies.allies[0].crawl);
    assert!(blood >= 3 && (0.3..0.8).contains(&fastest), "{blood} stains at {fastest} m/s");
}

#[test]
fn whoever_bled_too_much_or_is_treated_stays_where_they_are() {
    let mut game = field(&[Role::Rifleman, Role::Medic]);
    let a = &mut game.allies.allies[0];
    a.vital = Vital::Down(BLEED_OUT * 0.9);
    a.crawl.to = Some(Vec2::new(20.0, 4.0));
    assert!(a.may_crawl());
    a.vital = Vital::Down(BLEED_OUT * 0.2);
    assert!(!a.may_crawl());
    a.vital = Vital::Down(BLEED_OUT * 0.9);
    // The medic is 2 m away and takes over.
    let from = a.pos;
    assert!(until(&mut game, 8.0, |g| g.allies.allies[0].is_up()));
    assert!(game.allies.allies[0].pos.distance(from) < 1.0);
}

#[test]
fn direct_control_leaves_the_hero_revivable() {
    let mut game = field(&[Role::Rifleman, Role::Medic, Role::Gunner, Role::Rifleman]);
    game.player.take_damage(5000.0);
    game.toggle_command();
    game.player_selected = false;
    for a in &mut game.allies.allies[..3] { a.selected = true; }
    for a in &mut game.allies.allies[..2] { a.outfit = crate::game::soldier::Outfit::Marine; }
    game.allies.allies[2].outfit = crate::game::soldier::Outfit::Officer;
    game.input.handle_key(KeyCode::KeyC, true);
    game.step(DT, 1280.0, 720.0);
    assert!(game.camera.is_fps() && game.player.alive);
    assert_eq!(game.player.role, Some(Role::Gunner));
    assert_eq!(game.allies.allies.iter().filter(|a| a.is_up() && a.order_pos.is_none()).count(), 2);
    assert!(game.allies.allies[3].order_pos.is_some());
    let hero = &mut game.allies.allies[2];
    assert!(hero.kit.role.is_none() && !hero.is_up());
    assert!(hero.jab() && hero.is_up());
}

#[test]
fn loss_of_a_controlled_soldier_transfers_command_to_a_survivor() {
    let mut game = field(&[Role::Gunner, Role::Medic]);
    game.player.trade_places(&mut game.allies.allies[0]);
    game.player.finish();
    game.step(DT, 1280.0, 720.0);
    assert!(game.player.alive && game.camera.is_command());
    assert!(game.allies.allies.iter().any(|a| a.vital.is_dead()));
}

#[test]
fn alone_the_player_dies_as_always() {
    let mut game = field(&[]);
    assert!(game.player.take_damage(500.0));
    assert!(game.player.is_dead() && !game.player.alive);
}

#[test]
fn with_a_squad_the_player_falls_wounded_and_a_medic_raises_them() {
    let mut game = field(&[Role::Rifleman, Role::Medic]);
    assert!(game.player.take_damage(500.0));
    assert!(!game.player.alive && !game.player.is_dead());
    // What finishes them off is not the same burst.
    game.player.take_damage(300.0);
    assert!(!game.player.is_dead());
    assert!(until(&mut game, 14.0, |g| g.player.alive), "nobody came");
    assert!(game.player.hp >= REVIVE_AT - 1.0 && game.player.down.is_none());
}

#[test]
fn without_a_medic_a_companion_does_it_slower() {
    let time = |role| {
        let mut game = field(&[role]);
        game.player.take_damage(500.0);
        let mut n = 0;
        assert!(until(&mut game, 30.0, |g| { n += 1; g.player.alive }), "{role:?} did not help");
        n
    };
    assert!(time(Role::Medic) < time(Role::Rifleman));
}

#[test]
fn hero_remains_revivable_until_the_squad_is_lost() {
    let fallen = || {
        let mut game = field(&[Role::Rifleman]);
        // Up on their feet, but too far to arrive soon
        game.allies.allies[0].pos = Vec2::new(70.0, 0.0);
        game.player.take_damage(500.0);
        game
    };
    let mut game = fallen();
    until(&mut game, GRACE + 0.1, |_| false);
    assert!(!game.player.is_dead() && !game.player.take_damage(10.0));
    assert!(!game.player.take_damage(90.0) && game.player.down.is_some());

    let mut game = fallen();
    game.player.down.as_mut().unwrap().left = 0.05;
    until(&mut game, 0.2, |_| false);
    assert!(game.player.down.is_some());

    let mut game = fallen();
    game.allies.hurt(0, 1e4);
    until(&mut game, 0.1, |_| false);
    assert!(game.player.is_dead());

    // Even a fatal hit leaves the hero revivable.
    let mut game = field(&[Role::Rifleman]);
    game.player.take_damage(1.0e6);
    assert!(game.player.down.is_some());
}

#[test]
fn the_hero_crawls_and_cannot_forfeit_the_squad() {
    let mut game = field(&[Role::Rifleman]);
    game.allies.allies[0].pos = Vec2::new(70.0, 0.0);
    game.player.take_damage(500.0);
    let from = game.player.position;
    game.input.handle_key(KeyCode::KeyW, true);
    until(&mut game, 2.0, |_| false);
    game.input.handle_key(KeyCode::KeyW, false);
    let gone = game.player.position.distance(from);
    assert!((0.5..1.3).contains(&gone), "{gone} m");
    let kills = game.zombies.kills;
    game.input.handle_key(KeyCode::KeyR, true);
    until(&mut game, 0.6, |_| false);
    assert!(!game.player.is_dead(), "a tap is not enough");
    // The same press does not start the battle again.
    until(&mut game, 1.5, |_| false);
    assert!(game.player.down.is_some() && game.zombies.kills == kills);
    game.input.handle_key(KeyCode::KeyR, false);
    until(&mut game, 0.1, |_| false);
    game.input.handle_key(KeyCode::KeyR, true);
    until(&mut game, 0.1, |_| false);
    assert!(game.player.down.is_some());
}

#[test]
fn a_wounded_enemy_does_not_hold_the_wave() {
    let mut game = field(&[]);
    game.god_mode = true;
    game.zombies.hold = false;
    let wave = game.zombies.wave;
    game.zombies.add_soldier(Vec2::new(30.0, 0.0), Vec2::ZERO);
    assert_eq!(game.zombies.alive_count(), 1);
    assert!(game.zombies.wound_soldier(0));
    assert_eq!((game.zombies.alive_count(), game.zombies.kills), (0, 1));
    assert!(game.zombies.is_wounded(0) && !game.zombies.is_alive(0));
    assert!(until(&mut game, 6.0, |g| g.zombies.wave > wave), "the wave waits for it");
}

#[test]
fn a_wounded_enemy_is_finished_off_once_or_bleeds_out() {
    let mut game = field(&[]);
    game.god_mode = true;
    for x in [30.0, 34.0] {
        game.zombies.add_soldier(Vec2::new(x, 0.0), Vec2::ZERO);
    }
    assert!((0..2).all(|i| game.zombies.wound_soldier(i)));
    // It counts and pays only once.
    assert!(!game.zombies.hurt(0, 500.0));
    assert!(!game.zombies.is_wounded(0) && game.zombies.kills == 2);
    assert!(until(&mut game, 30.0, |g| !g.zombies.is_wounded(1)), "it lives on");
    assert_eq!((game.zombies.kills, game.zombies.alive_count()), (2, 0));
}

fn runners(game: &mut Game, n: usize) {
    for k in 0..n {
        let at = Vec2::from_angle(k as f32 * 2.0) * 6.0;
        game.zombies.settle(at, ZombieKind::Runner, 255);
    }
    game.zombies.toughen();
    game.step(DT, 1280.0, 720.0);
}

#[test]
fn whoever_is_thrown_down_gets_up_by_struggling() {
    let time = |tapping: bool| {
        let mut game = field(&[]);
        game.player.hp = 1e5;
        game.player.max_hp = 1e5;
        runners(&mut game, 1);
        assert_eq!(game.knock_down(None, 1), 1);
        assert!(until(&mut game, 3.0, |g| g.player.grip.on > 0), "it never landed");
        let mut n = 0;
        assert!(until(&mut game, 12.0, |g| {
            n += 1;
            g.input.handle_key(KeyCode::Space, tapping && n % 10 < 5);
            g.player.grip.on == 0
        }), "never free");
        assert!(until(&mut game, 3.0, |g| !g.player.grip.down()));
        n
    };
    let (idle, busy) = (time(false), time(true));
    assert!(busy < idle, "{busy} against {idle}");
}

#[test]
fn a_dead_attacker_lets_go_and_a_heavy_suit_does_not_fall() {
    let mut game = field(&[]);
    game.player.hp = 1e5;
    runners(&mut game, 1);
    game.knock_down(None, 1);
    assert!(until(&mut game, 3.0, |g| g.player.grip.on > 0));
    game.zombies.drop_dead(0);
    assert!(until(&mut game, 0.1, |g| g.player.grip.on == 0));

    let mut game = field(&[]);
    game.put_suit_on();
    runners(&mut game, 1);
    game.knock_down(None, 1);
    assert!(!until(&mut game, 3.0, |g| g.player.grip.down()));
}

/// Steps that the player spends under a hostile without struggling, with `mates` companions some 6 m away. Until it lands
/// they neither shoot nor move: a bullet stops a leap in the air.
fn held(mates: usize) -> usize {
    let mut game = field(&[Role::Rifleman; 3][..mates]);
    (game.player.hp, game.player.max_hp) = (1e5, 1e5);
    let places: Vec<Vec2> = game.allies.allies.iter().map(|a| a.pos).collect();
    let wait = |game: &mut Game| {
        for (a, &at) in game.allies.allies.iter_mut().zip(&places) {
            (a.ammo, a.reload, a.pos) = (0, 1.0, at);
        }
    };
    game.zombies.settle(Vec2::new(0.0, -6.0), ZombieKind::Runner, 255);
    wait(&mut game);
    game.step(DT, 1280.0, 720.0);
    assert_eq!(game.knock_down(None, 1), 1);
    assert!(until(&mut game, 3.0, |g| { wait(g); g.player.grip.on > 0 }), "it never landed");
    game.allies.allies.iter_mut().for_each(|a| (a.ammo, a.reload) = (30, 0.0));
    let mut n = 0;
    assert!(until(&mut game, 12.0, |g| { n += 1; g.player.grip.on == 0 }), "never free");
    n
}

#[test]
fn companions_free_whoever_is_under_a_hostile_sooner() {
    let (alone, helped) = (held(0), held(3));
    assert!(helped * 4 < alone * 3, "{helped} steps with companions, {alone} without");
}

#[test]
fn a_blast_throws_the_player_and_the_squad_and_they_get_up() {
    let mut game = field(&[Role::Rifleman]);
    let (me, mate) = (game.player.position, game.allies.allies[0].pos);
    for i in [0, 1] {
        let at = if i == 0 { me } else { mate } + Vec2::new(-1.2, 0.0);
        game.player.hp = 100.0;
        game.hurt_friends(up(at, 0.3), 5.0, 90.0, 0.5);
    }
    assert!(game.player.thrown.off() && game.allies.allies[0].thrown.off());
    assert!(until(&mut game, 1.0, |g| g.player.thrown.drawn() && !g.allies.allies[0].ready()));
    let mut n = 0;
    assert!(until(&mut game, 7.0, |g| { n += 1; !g.player.thrown.off() && !g.allies.allies[0].thrown.off() }), "they stay on the ground");
    assert!((1.0..5.5).contains(&(n as f32 * DT)), "{} s", n as f32 * DT);
    assert!(game.player.alive && game.player.position.distance(me) > 0.5 && game.allies.allies[0].pos.distance(mate) > 0.5);
    assert!(until(&mut game, 2.0, |g| g.allies.allies[0].ready()));
}

#[test]
fn whoever_falls_wounded_in_the_air_crawls_afterwards() {
    let mut game = field(&[Role::Rifleman]);
    game.allies.allies[0].pos = Vec2::new(40.0, 0.0);
    game.player.hp = 12.0;
    game.hurt_friends(Vec3::new(-2.0, 0.3, 0.0), 5.0, 90.0, 0.2);
    assert!(game.player.down.is_some() && game.player.thrown.off());
    until(&mut game, 6.0, |g| !g.player.thrown.off());
    let from = game.player.position;
    game.input.handle_key(KeyCode::KeyW, true);
    until(&mut game, 1.0, |_| false);
    assert!(game.player.position.distance(from) > 0.2);
}
