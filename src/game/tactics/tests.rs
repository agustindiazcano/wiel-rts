use super::*;
use crate::game::ids::MapId;
use crate::game::squad::Goal;
use crate::game::zombie::ZombieKind;

/// EARTH OUTPOST without waves, with `n` riflemen around the player.
fn camp(n: usize) -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::EarthOutpost);
    game.skip_cinematic();
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    for _ in 0..n {
        game.allies.spawn_near(Role::Rifleman, game.player.position, &game.world);
    }
    game
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / 0.02) as usize {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
    }
}

#[test]
fn the_squad_takes_cover_from_riflemen_and_somebody_keeps_firing() {
    let mut game = camp(5);
    for k in 0..4 {
        game.zombies.add_soldier(game.world.resolve_circle(Vec2::new(-6.0 + 4.0 * k as f32, -30.0), 0.5), Vec2::ZERO);
    }
    let (mut covered, mut crowd, mut most) = (0, 0, 0);
    for t in 0..500 {
        game.god_mode = true;
        // Somebody takes the place of whoever falls: five rifles end with four soldiers in two seconds.
        if t % 25 == 0 && game.zombies.alive_count() < 4 {
            game.zombies.add_soldier(game.world.resolve_circle(Vec2::new((t % 7) as f32 * 2.0 - 6.0, -30.0), 0.5), Vec2::ZERO);
        }
        game.step(0.02, 1280.0, 720.0);
        let goals = || game.allies.allies.iter().filter(|a| a.ready()).map(|a| a.brain.goal);
        covered = covered.max(goals().filter(|g| *g == Goal::Cover).count());
        crowd = crowd.max(goals().filter(|g| matches!(g, Goal::Dash | Goal::Advance)).count());
        most = most.max(game.allies.squad.calls.iter().flatten().count());
        let spots: Vec<Vec2> = game.allies.allies.iter().filter_map(|a| a.brain.spot.map(|s| s.at)).collect();
        for (i, a) in spots.iter().enumerate() {
            assert!(spots[i + 1..].iter().all(|b| a.distance(*b) >= 1.29), "two in one place: {spots:?}");
        }
    }
    if covered < 3 {
        game.report_tactics();
    }
    assert!(covered >= 3, "only {covered} in cover");
    assert!(crowd < 5, "all of them ran at once");
    assert!(most >= 2, "nobody spoke");
    assert!(game.zombies.kills > 0, "nobody was shot");
}

#[test]
fn enemy_riflemen_use_cover_too() {
    let mut game = camp(0);
    for k in 0..5 {
        game.zombies.add_soldier(Vec2::new(-8.0 + 4.0 * k as f32, -24.0), Vec2::ZERO);
    }
    let mut most = 0;
    for _ in 0..1500 {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        most = most.max((0..5).filter(|&i| game.zombies.is_alive(i) && game.zombies.in_nook(i)).count());
    }
    assert!(most >= 2, "only {most}");
}

#[test]
fn the_squad_goes_between_the_player_and_whoever_chases_them() {
    let mut game = camp(4);
    game.zombies.debug_spawn(1, &game.world, game.player.position);
    // Straight at the player, and quick to be on them.
    let from = game.player.position + Vec2::new(0.0, 12.0);
    game.zombies.keep_out(|_, _, _| from);
    for a in &mut game.allies.allies {
        a.fire_cooldown = 2.0;
    }
    let mut guards = 0;
    for _ in 0..90 {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        guards = guards.max(game.allies.allies.iter().filter(|a| a.brain.goal == Goal::Guard).count());
    }
    assert!((1..=2).contains(&guards), "{guards} guards");
    let on_it = game.allies.allies.iter().filter(|a| a.brain.target.is_some()).count();
    assert!(on_it > 0 || game.zombies.alive_count() == 0);
}

#[test]
fn an_order_next_to_sandbags_puts_the_soldiers_behind_them() {
    let mut game = camp(2);
    game.allies.select_all();
    // From the middle to the bags of the corner: they hide from what is beyond.
    let goal = Vec2::new(7.5, 7.5);
    game.order_walk(goal, false);
    assert!(game.allies.allies.iter().all(|a| a.brain.posted), "nobody got a place");
    run(&mut game, 6.0);
    let far = goal + Vec2::ONE.normalize() * 30.0;
    for a in &game.allies.allies {
        let hid = cover::shelter(&game.world, over(far, 1.45), a.feet(), cover::body_height(1.0, 0.0));
        assert!(a.stance != Stance::Standing && a.crouch + a.prone > 0.8 && hid >= 0.5, "{:?} at {} hides {hid}", a.stance, a.pos);
    }
    // The next order takes them out.
    game.allies.select_all();
    game.allies.command_follow_selected();
    run(&mut game, 1.0);
    assert!(game.allies.allies.iter().all(|a| a.brain.spot.is_none() && a.stance == Stance::Standing));
}

#[test]
fn a_flanked_soldier_changes_sides_without_leaving_its_order() {
    let mut game = camp(2);
    game.allies.select_all();
    let goal = Vec2::new(7.5, 7.5);
    game.order_walk(goal, false);
    run(&mut game, 5.0);
    let before: Vec<Vec2> = game.allies.allies.iter().map(|a| a.brain.spot.unwrap().at).collect();
    // From the side where nothing protects them
    let mut moved = false;
    for t in 0..1000 {
        if t % 25 == 0 && game.zombies.alive_count() < 4 {
            game.zombies.add_soldier(game.world.resolve_circle(Vec2::new(-14.0 + (t % 3) as f32, -14.0), 0.5), goal);
        }
        for a in &mut game.allies.allies {
            a.hp = 90.0;
        }
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        moved |= game.allies.allies.iter().zip(&before).any(|(a, b)| a.brain.spot.is_none_or(|s| s.at != *b));
        assert!(game.allies.allies.iter().all(|a| a.order_pos.is_some() && a.pos.distance(goal) < 9.0));
    }
    assert!(moved && game.zombies.kills > 0, "shot in the back, they did not turn");
}

#[test]
fn a_posture_from_the_player_is_kept_in_combat() {
    let mut game = camp(1);
    game.allies.select_all();
    game.posture_selected(Stance::Prone);
    game.zombies.add_soldier(Vec2::new(0.0, -26.0), Vec2::ZERO);
    for _ in 0..150 {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        assert!(!game.allies.allies[0].ready() || game.allies.allies[0].stance == Stance::Prone);
    }
}

#[test]
fn unseen_the_player_is_not_hunted_until_somebody_notices() {
    let mut game = camp(0);
    game.set_stealth(true);
    assert_eq!(game.player.stance, Stance::Crouched);
    game.zombies.debug_spawn(1, &game.world, game.player.position);
    let at = game.player.position + Vec2::new(0.0, 24.0);
    game.zombies.keep_out(|_, _, _| at);
    // Beyond what an infected sees, it goes on with its patrol.
    let mut close = f32::MAX;
    for _ in 0..200 {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        close = close.min(game.zombies.position(0).distance(game.player.position));
        assert!(!game.zombies.alarmed || close < 15.0, "found from {close} m");
    }
    // A shot brings it to where it came from.
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.zombies.debug_spawn(1, &game.world, game.player.position);
    game.zombies.keep_out(|_, _, _| at);
    let muzzle = game.player.world_pos();
    game.shot_noise(WeaponKind::Sniper, muzzle);
    run(&mut game, 0.1);
    assert!(game.zombies.watch(0).0 >= 0.45, "it heard nothing");
    let before = game.zombies.position(0).distance(game.player.position);
    run(&mut game, 3.0);
    assert!(game.zombies.position(0).distance(game.player.position) < before - 2.0);
}

#[test]
fn soldiers_see_from_farther_than_the_infected() {
    let noticed = |soldier: bool| {
        let mut game = camp(0);
        game.set_stealth(true);
        game.player.stance = Stance::Standing;
        let at = game.player.position + Vec2::new(0.0, 21.0);
        if soldier { game.zombies.add_soldier(at, game.player.position) } else { game.zombies.debug_spawn(1, &game.world, game.player.position) }
        for _ in 0..150 {
            game.god_mode = true;
            // Still, and looking at the player: only the eyes differ.
            game.zombies.keep_out(|_, _, _| at);
            game.zombies.face(0, game.player.position);
            game.step(0.02, 1280.0, 720.0);
            if game.zombies.watch(0).0 >= 1.0 {
                return true;
            }
        }
        false
    };
    assert!(noticed(true));
    assert!(!noticed(false));
}

#[test]
fn unseen_the_squad_holds_its_fire_and_shoots_once_found() {
    let mut game = camp(3);
    game.set_stealth(true);
    let at = Vec2::new(0.0, -22.0);
    // Its back to them
    game.zombies.add_soldier(at, at * 2.0);
    for _ in 0..50 {
        game.zombies.keep_out(|_, _, _| at);
        game.zombies.face(0, at * 2.0);
        game.step(0.02, 1280.0, 720.0);
        assert!(game.zombies.is_alive(0) && !game.zombies.alarmed);
    }
    assert!(game.allies.allies.iter().all(|a| a.ammo == a.weapon.stats().mag && a.stance == Stance::Crouched));
    game.player.stance = Stance::Standing;
    for _ in 0..250 {
        game.god_mode = true;
        if game.zombies.alive_count() > 0 {
            game.zombies.face(0, Vec2::ZERO);
        }
        game.step(0.02, 1280.0, 720.0);
    }
    assert!(game.allies.allies.iter().any(|a| a.ammo < a.weapon.stats().mag || a.reload > 0.0) || game.zombies.kills > 0);
}

#[test]
fn sandbags_stop_bullets_of_both_sides_and_lower_the_risk_of_whoever_kneels() {
    let hits = |stance: Stance| {
        let mut game = camp(0);
        // Behind the bags of the ring at 16 m, with the soldiers outside.
        let bags = game.world.props.iter().filter(|p| p.mesh == MeshId::Sandbag).filter_map(|p| p.collider).min_by(|a, b| (a.min.x - 15.0).hypot(a.min.z).total_cmp(&(b.min.x - 15.0).hypot(b.min.z))).unwrap();
        let mid = (bags.min.z + bags.max.z) * 0.5;
        game.player.position = Vec2::new(bags.min.x - 0.5, mid);
        game.player.stance = stance;
        let mut bites = 0;
        for k in 0..6 {
            game.zombies.station(Vec2::new(bags.max.x + 13.0, mid - 1.5 + 0.6 * k as f32), -std::f32::consts::FRAC_PI_2, WeaponKind::AssaultRifle, crate::game::zombie::Post::Trench);
        }
        for _ in 0..6000 {
            game.god_mode = true;
            game.step(0.02, 1280.0, 720.0);
            bites += game.bites.len();
        }
        (bites, game.tactics.sheltered)
    };
    // One battle leaves the ratio at 0.36 with a deviation of 0.06: three of them keep luck out of it.
    let battles = |stance: Stance| (0..3).map(|_| hits(stance)).fold((0, 0.0), |sum, h| (sum.0 + h.0, h.1));
    let (stood, kneeling) = (battles(Stance::Standing), battles(Stance::Crouched));
    assert!(kneeling.1 >= 0.5 && kneeling.1 > stood.1, "{kneeling:?} {stood:?}");
    assert!(stood.0 > 120 && (kneeling.0 as f32) < stood.0 as f32 * 0.55, "standing {} kneeling {}", stood.0, kneeling.0);
}

#[test]
fn low_and_still_is_more_precise_above_all_with_a_scope_or_a_belt() {
    for w in WeaponKind::ALL {
        let (stand, kneel, lie, crawl) = (w.brace(0.0, 0.0, 0.0), w.brace(1.0, 0.0, 0.0), w.brace(0.0, 1.0, 0.0), w.brace(0.0, 1.0, 1.3));
        assert_eq!((stand.spread, stand.damage), (1.0, 1.0));
        assert!(kneel.spread < 0.71 && lie.spread < kneel.spread && crawl.spread >= lie.spread && lie.damage >= kneel.damage && crawl.damage == 1.0, "{w:?}");
    }
    let lie = |w: WeaponKind| w.brace(0.0, 1.0, 0.0);
    for w in [WeaponKind::Sniper, WeaponKind::M249] {
        assert!(lie(w).spread < lie(WeaponKind::AssaultRifle).spread && lie(w).damage > lie(WeaponKind::AssaultRifle).damage);
    }
}

#[test]
fn the_infected_are_still_a_wave_in_the_open() {
    let mut game = camp(0);
    game.zombies.debug_spawn(12, &game.world, game.player.position);
    run(&mut game, 22.0);
    let near = (0..12).filter(|&i| game.zombies.is_alive(i) && game.zombies.kind_of(i) != ZombieKind::Soldier && game.zombies.position(i).distance(game.player.position) < 12.0).count();
    assert!(near >= 8, "{near}");
}
