use super::*;
use crate::game::nav::Nav;
use crate::game::ids::MapId;
use crate::game::squad::Goal;
use crate::game::zombie::ZombieKind;
use crate::game::world::World;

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
    game.order_walk(goal, false, None);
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
    game.order_walk(goal, false, None);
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

/// An infected 5 m away that looks `degrees` away from the player, who stands still: how much it suspects.
fn watched(degrees: f32, seconds: f32, set: impl Fn(&mut Game)) -> f32 {
    let mut game = camp(0);
    game.set_stealth(true);
    game.player.stance = Stance::Standing;
    set(&mut game);
    game.zombies.debug_spawn(1, &game.world, game.player.position);
    let at = game.player.position + Vec2::new(0.0, 5.0);
    let away = at + Vec2::from_angle(degrees.to_radians()).rotate(Vec2::NEG_Y) * 10.0;
    let mut most = 0.0f32;
    for _ in 0..(seconds / 0.02) as usize {
        game.god_mode = true;
        game.zombies.keep_out(|_, _, _| at);
        game.zombies.face(0, away);
        game.step(0.02, 1280.0, 720.0);
        most = most.max(game.zombies.watch(0).0);
    }
    most
}

#[test]
fn the_corner_of_the_eye_notices_later_and_the_back_never() {
    let (front, side, back) = (watched(0.0, 0.6, |_| ()), watched(65.0, 0.6, |_| ()), watched(180.0, 3.0, |_| ()));
    assert!(front > side && side > 0.0, "front {front} side {side}");
    assert_eq!(back, 0.0);
}

#[test]
fn the_player_regulates_what_the_hostiles_see() {
    let sight = |p: u8| watched(0.0, 2.0, move |g| g.menu.threat.senses.sight = p);
    assert!(sight(100) >= 1.0);
    assert_eq!(sight(25), 0.0);
    // A slower reaction needs more time for the same look.
    let slow = watched(0.0, 0.6, |g| g.menu.threat.senses.reaction = 25);
    assert!(slow > 0.0 && slow < watched(0.0, 0.6, |_| ()));
}

#[test]
fn a_shot_at_somebody_who_suspects_nothing_hurts_twice() {
    let hit = |stealth: bool| {
        let mut game = camp(0);
        game.set_stealth(stealth);
        let at = game.player.position + Vec2::new(0.0, 14.0);
        game.zombies.add_soldier(at, at * 2.0);
        game.zombies.face(0, at * 2.0);
        game.step(0.02, 1280.0, 720.0);
        let aim = game.zombies.aim_point(0, crate::game::ballistics::Zone::Torso);
        let from = Vec3::new(aim.x, aim.y, aim.z - 6.0);
        game.zombies.shoot(from, Vec3::Z, 20.0, 10.0).expect("missed");
        let mut left = 0.0;
        game.zombies.for_each_damaged(|_, hp| left = hp);
        (1.0 - left, game.zombies.ambush, game.zombies.watch(0).0)
    };
    let (known, sneak) = (hit(false), hit(true));
    assert!((sneak.0 / known.0 - senses::AMBUSH_SHOT).abs() < 0.05, "{known:?} {sneak:?}");
    assert!(sneak.1 && !known.1 && sneak.2 >= 1.0);
}

#[test]
fn a_wall_muffles_a_noise() {
    let heard = |distance: f32, wall: bool| {
        let mut game = camp(0);
        game.set_stealth(true);
        game.world.props.clear();
        let at = game.player.position + Vec2::new(0.0, distance);
        game.zombies.add_soldier(at, at * 2.0);
        if wall {
            let mid = game.player.position + Vec2::new(0.0, distance * 0.5);
            let mut p = World::generate(MapId::EarthOutpost).props.into_iter().find(|p| p.collider.is_some()).unwrap();
            p.blocks_bullets = true;
            let c = p.collider.as_mut().unwrap();
            (c.min, c.max) = (Vec3::new(mid.x - 12.0, -5.0, mid.y - 0.5), Vec3::new(mid.x + 12.0, 12.0, mid.y + 0.5));
            game.world.props.push(p);
        }
        game.zombies.face(0, at * 2.0);
        game.world.index_colliders();
        let from = game.player.world_pos() + Vec3::Y;
        game.noise(from, 30.0);
        game.step(0.02, 1280.0, 720.0);
        game.zombies.watch(0).0 > 0.0
    };
    assert!(heard(22.0, false) && !heard(22.0, true));
    assert!(heard(12.0, true), "close enough, a wall does not stop it");
}

#[test]
fn a_hill_hides_and_open_ground_does_not() {
    use crate::game::models::terrain_height;
    // The relief of a map is in force once it is the one being played.
    let mut game = camp(0);
    let (mut hidden, mut open) = (0, 0);
    for map in [MapId::Refinery, MapId::Desert, MapId::Fortress] {
        game.switch_map(map);
        let (world, limit) = (&game.world, game.world.arena_half_size - 2.0);
        for k in 0..600 {
            let a = Vec2::from_angle(k as f32 * 2.4) * (k as f32 / 600.0 * limit);
            let b = (a + Vec2::from_angle(k as f32 * 1.7) * 45.0).clamp(Vec2::splat(-limit), Vec2::splat(limit));
            let (from, to) = (over(a, 1.6), over(b, 1.6));
            let crest = (1..90).map(|s| from.lerp(to, s as f32 / 90.0)).map(|p| terrain_height(p.x, p.z) - p.y).fold(f32::MIN, f32::max);
            if crest > 0.3 {
                assert!(!world.seen(from, to), "{map:?}: through a hill of {crest} m");
                hidden += 1;
            } else if crest < -0.3 {
                assert_eq!(world.seen(from, to), world.in_sight(from, to), "{map:?}");
                open += 1;
            }
        }
    }
    println!("{hidden} behind hills, {open} in the open");
    assert!(hidden >= 10 && open > 100);
}

#[test]
fn unseen_the_player_does_not_shoot_on_their_own_in_the_command_view() {
    let mut game = camp(0);
    game.toggle_command();
    game.set_stealth(true);
    let at = game.player.position + Vec2::new(0.0, 18.0);
    game.zombies.add_soldier(at, at * 2.0);
    let rounds = |g: &Game| g.player.inventory.active_ammo();
    let full = rounds(&game);
    for _ in 0..60 {
        game.god_mode = true;
        game.zombies.keep_out(|_, _, _| at);
        game.zombies.face(0, at * 2.0);
        game.step(0.02, 1280.0, 720.0);
    }
    assert_eq!((rounds(&game), game.zombies.alarmed), (full, false));
    game.set_stealth(false);
    run(&mut game, 1.5);
    assert!(rounds(&game) < full || game.zombies.kills > 0, "in the open it does shoot");
}

#[test]
fn a_beast_closes_in_from_the_side_and_an_infected_comes_straight() {
    let aside = |kind| {
        let mut game = camp(0);
        game.world.props.clear();
        game.world.index_colliders();
        game.nav = Nav::new(&game.world);
        let p = game.player.position;
        game.zombies.add(p + Vec2::Y * 24.0, p, kind);
        let (mut most, mut close) = (0.0f32, f32::MAX);
        for _ in 0..900 {
            game.god_mode = true;
            game.step(0.02, 1280.0, 720.0);
            if game.zombies.alive_count() == 0 {
                break;
            }
            let at = game.zombies.position(0) - game.player.position;
            (most, close) = (most.max(at.x.abs()), close.min(at.length()));
        }
        (most, close)
    };
    let (infected, raptor) = (aside(ZombieKind::Runner), aside(ZombieKind::Raptor));
    assert!(infected.0 < 1.5 && raptor.0 > 4.0, "infected {infected:?}, raptor {raptor:?}");
    assert!(raptor.1 < 3.0, "the raptor never arrived: {raptor:?}");
}

#[test]
fn the_rows_of_the_stealth_hud_keep_apart() {
    let lid = EYE.1 * EYE_OPEN + EYE_LINE * 0.5;
    let rows = [crate::game::infection::BAR, (EYE.0 - lid, 2.0 * lid), LABEL, STATE, GAUGE, COVERED];
    for pair in rows.windows(2) {
        let gap = pair[1].0 - (pair[0].0 + pair[0].1);
        // Four pixels on a screen of 720 lines
        assert!(gap >= 4.0 / 720.0, "{pair:?} are {gap} apart");
    }
}

#[test]
fn a_posture_from_the_player_lasts_on_the_way_to_cover() {
    for stance in [Stance::Prone, Stance::Crouched] {
        let mut game = camp(2);
        game.allies.select_all();
        game.posture_selected(stance);
        game.order_walk(Vec2::new(7.5, 7.5), false, None);
        assert!(game.allies.allies.iter().all(|a| a.brain.posted), "nobody got a place");
        for _ in 0..100 {
            game.step(0.02, 1280.0, 720.0);
            assert!(game.allies.allies.iter().all(|a| a.stance == stance), "somebody left {stance:?}");
        }
        // A second click at once still gets them up to run.
        game.order_walk(Vec2::new(-7.5, 7.5), false, None);
        game.order_walk(Vec2::new(-7.5, 7.5), false, None);
        game.step(0.02, 1280.0, 720.0);
        assert!(game.allies.allies.iter().all(|a| a.stance == Stance::Standing));
    }
}

fn tap(game: &mut Game, key: KeyCode) {
    game.input.handle_key(key, true);
    game.step(0.016, 1280.0, 720.0);
    game.input.handle_key(key, false);
    game.step(0.016, 1280.0, 720.0);
}

#[test]
fn q_and_e_turn_the_command_view_while_driving() {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::Carrier);
    game.skip_cinematic();
    game.drive_vehicle(0);
    tap(&mut game, KeyCode::KeyV);
    assert!(game.camera.is_command() && game.vehicles.driving.is_some());
    for (key, sign) in [(KeyCode::KeyQ, 1.0), (KeyCode::KeyE, -1.0)] {
        let yaw = game.camera.yaw;
        game.input.handle_key(key, true);
        (0..20).for_each(|_| game.step(0.016, 1280.0, 720.0));
        game.input.handle_key(key, false);
        assert!((game.camera.yaw - yaw) * sign > 0.3, "{key:?} turned {}", game.camera.yaw - yaw);
    }
}

#[test]
fn r_turns_a_structure_without_reloading() {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::Desert);
    game.skip_cinematic();
    let weapon = game.player.inventory.active;
    game.player.inventory.load(weapon, 1);
    tap(&mut game, KeyCode::KeyK);
    assert!(game.works.active);
    tap(&mut game, KeyCode::KeyR);
    assert!(!game.player.is_reloading(), "it reloads while it builds");
    tap(&mut game, KeyCode::KeyK);
    tap(&mut game, KeyCode::KeyR);
    assert!(!game.works.active && game.player.is_reloading());
}

#[test]
fn soldiers_called_back_after_holding_take_cover_again() {
    let mut game = camp(5);
    game.allies.select_all();
    game.allies.command_hold_selected();
    game.step(0.02, 1280.0, 720.0);
    assert!(game.allies.allies.iter().all(|a| a.brain.hold));
    game.allies.command_follow_selected();
    let mut covered = 0;
    for t in 0..500 {
        if t % 25 == 0 && game.zombies.alive_count() < 4 {
            game.zombies.add_soldier(game.world.resolve_circle(Vec2::new((t % 7) as f32 * 2.0 - 6.0, -30.0), 0.5), Vec2::ZERO);
        }
        game.allies.allies.iter_mut().for_each(|a| a.hp = a.max_hp);
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        assert!(game.allies.allies.iter().all(|a| !a.brain.hold));
        covered = covered.max(game.allies.allies.iter().filter(|a| a.brain.goal == Goal::Cover).count());
    }
    assert!(covered >= 3, "only {covered} in cover");
}

#[test]
fn drones_hold_their_fire_until_somebody_is_found() {
    for stealth in [true, false] {
        let mut game = camp(0);
        game.spawn_drone(crate::game::drones::DroneKind::Gun);
        game.set_stealth(stealth);
        // It looks away from the player.
        game.zombies.add_soldier(Vec2::new(0.0, -18.0), Vec2::new(0.0, -60.0));
        let mut early = false;
        for _ in 0..250 {
            let known = game.zombies.alarmed;
            game.god_mode = true;
            game.step(0.02, 1280.0, 720.0);
            early |= !known && !game.zombies.alarmed && game.ally_shots_buf.iter().next().is_some();
        }
        assert_eq!(early, !stealth, "stealth {stealth}");
    }
}

#[test]
fn a_low_wall_halfway_stops_the_bullets_of_the_enemy_too() {
    let mut game = camp(0);
    let bags = game.world.props.iter().filter(|p| p.mesh == MeshId::Sandbag).filter_map(|p| p.collider);
    let bag = bags.min_by(|a, b| (a.min.x - 15.5).abs().total_cmp(&(b.min.x - 15.5).abs())).unwrap();
    let z = (bag.min.z + bag.max.z) * 0.5;
    let me = Vec2::new(bag.min.x - 2.5, z);
    game.zombies.add_soldier(Vec2::new(bag.max.x + 9.0, z), me);
    let (mut shots, mut through) = (0, 0);
    for _ in 0..4000 {
        (game.player.position, game.player.stance) = (me, Stance::Prone);
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        let hit = !game.bites.is_empty();
        for s in &game.zombies.shots {
            shots += 1;
            let to = s.end - s.muzzle;
            through += (hit && game.world.trace_low(s.muzzle, to.normalize(), to.length() - 1.6).is_some()) as u32;
        }
    }
    assert!(shots > 0, "it never found a clear line");
    assert_eq!(through, 0, "of {shots} shots");
}

#[test]
fn calling_the_squad_back_and_throwing_have_their_own_keys() {
    let mut game = camp(3);
    let had = game.player.inventory.grenades();
    let post = |game: &mut Game| (0..3).for_each(|i| {
        let at = game.allies.allies[i].pos;
        game.allies.allies[i].order(at, at);
    });
    // Nobody selected: everybody comes back.
    post(&mut game);
    tap(&mut game, KeyCode::F3);
    assert!(game.allies.selected_count() == 0 && game.allies.allies.iter().all(|a| a.order_pos.is_none()));
    // Only the selected one
    post(&mut game);
    game.allies.allies[1].selected = true;
    tap(&mut game, KeyCode::F3);
    assert_eq!([0, 1, 2].map(|i| game.allies.allies[i].order_pos.is_some()), [true, false, true]);
    assert_eq!(game.player.inventory.grenades(), had, "the order threw a grenade");
    // With the squad selected, G throws and calls nobody back.
    tap(&mut game, KeyCode::F1);
    tap(&mut game, KeyCode::KeyG);
    assert_eq!(game.player.inventory.grenades(), had - 1);
    assert!(game.allies.selected_count() == 3 && game.allies.allies[0].order_pos.is_some());
}

/// A bare street with a wall of a height across it, 30 m long.
fn fenced(high: f32) -> Game {
    let mut game = camp(0);
    game.world.props.clear();
    crate::game::world::push_prop(&mut game.world.props, crate::game::ids::MeshId::Crate, Vec2::new(0.0, 0.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(30.0, high, 0.8)), true);
    game.world.index_colliders();
    game.nav = Nav::new(&game.world);
    game.player.position = Vec2::new(12.0, -14.0);
    game
}

#[test]
fn soldiers_of_both_sides_jump_a_wall_that_is_long_to_go_around() {
    for high in [1.0, 2.0] {
        let mut game = fenced(high);
        game.allies.spawn_near(Role::Rifleman, Vec2::new(0.0, -8.0), &game.world);
        let (goal, mut top) = (Vec2::new(0.0, 8.0), 0.0f32);
        game.allies.allies[0].order(goal, goal);
        let mut t = 0.0;
        while game.allies.allies[0].pos.distance(goal) > 1.0 {
            run(&mut game, 0.02);
            top = top.max(game.allies.allies[0].lift);
            t += 0.02;
            assert!(t < 12.0, "still at {} after {t} s", game.allies.allies[0].pos);
        }
        assert!(top > high * 0.8 && game.allies.allies[0].lift == 0.0, "{top}");

        // An infected that runs clears the low one only.
        let mut game = fenced(high);
        game.player.position = Vec2::new(0.0, -9.0);
        game.zombies.add(Vec2::new(0.0, 7.0), Vec2::ZERO, ZombieKind::Runner);
        let mut lifted = false;
        for _ in 0..200 {
            game.god_mode = true;
            game.step(0.02, 1280.0, 720.0);
            lifted |= game.zombies.lift.first().is_some_and(|y| *y > 0.5);
        }
        assert_eq!(lifted, high < 1.35);
    }
}

#[test]
fn a_grenade_goes_to_a_rifleman_behind_cover_and_never_close_to_a_friend() {
    let throws = |friend: bool| {
        let mut game = fenced(1.0);
        game.allies.spawn_near(Role::Rifleman, Vec2::new(0.0, -13.0), &game.world);
        let at = Vec2::new(0.0, 0.95);
        let post = game.allies.allies[0].pos;
        game.allies.allies[0].order(post, post);
        if friend {
            game.player.position = Vec2::new(0.0, 5.0);
        }
        let mut thrown = 0;
        for t in 0..2400 {
            game.god_mode = true;
            if game.zombies.alive_count() == 0 || game.zombies.position(0).y < 0.6 {
                // Always one behind the wall, also after it jumps over it
                game.zombies.reset();
                (game.zombies.to_spawn, game.zombies.hold) = (0, true);
                game.zombies.add_soldier(at, Vec2::NEG_Y);
            }
            game.zombies.toughen();
            game.step(0.02, 1280.0, 720.0);
            game.allies.allies[0].hp = 90.0;
            thrown += game.allies.throws.len();
            if thrown > 0 || friend && t > 900 {
                break;
            }
        }
        thrown
    };
    assert!(throws(false) > 0, "nobody threw");
    assert_eq!(throws(true), 0);
}

#[test]
fn riflemen_throw_grenades_that_hurt_and_the_squad_gets_away() {
    let mut game = camp(1);
    let at = game.allies.allies[0].pos;
    game.munitions.launch_foe(crate::game::munitions::Round::Hand, Vec3::new(at.x + 1.0, 1.0, at.y), Vec3::ZERO);
    let mut fled = false;
    for _ in 0..100 {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
        fled |= game.allies.allies[0].brain.goal == Goal::Evade;
    }
    assert!(fled && game.allies.allies[0].pos.distance(at) > 3.0);
    // Whoever stays gets hurt.
    let mut game = camp(0);
    let (p, hp) = (game.player.position, game.player.hp);
    game.munitions.launch_foe(crate::game::munitions::Round::Hand, Vec3::new(p.x + 1.5, 1.0, p.y), Vec3::ZERO);
    (0..130).for_each(|_| game.step(0.02, 1280.0, 720.0));
    assert!(game.player.hp < hp - 15.0, "{} of {hp}", game.player.hp);
}

#[test]
fn the_player_sticks_to_a_wall_and_leans_out_of_its_corner_only_to_aim() {
    let mut game = fenced(3.0);
    game.camera.fps_yaw = std::f32::consts::PI;
    if !game.camera.is_fps() {
        game.camera.toggle_mode(game.player.eye_world_pos(), std::f32::consts::PI);
    }
    game.player.position = Vec2::new(12.8, 1.2);
    run(&mut game, 0.1);
    tap(&mut game, KeyCode::ControlLeft);
    run(&mut game, 0.5);
    let hold = game.player.wall.expect("no wall");
    assert_eq!(hold.out, Vec2::Y);
    // A shot is aimed at what is on the other side.
    let sees = |game: &Game| {
        let eye = game.player.eye_world_pos();
        game.world.trace(eye, Vec3::NEG_Z, 8.0).is_none()
    };
    assert!(!sees(&game) && game.player.tilt == 0.0);
    game.input.right_down = true;
    run(&mut game, 0.8);
    assert!(sees(&game), "tilt {} at {}", game.player.tilt, game.player.position);
    let ammo = game.player.ammo;
    game.input.left_down = true;
    run(&mut game, 0.3);
    assert!(game.player.ammo < ammo);
    (game.input.right_down, game.input.left_down) = (false, false);
    run(&mut game, 0.8);
    assert!(!sees(&game) && game.player.wall.is_some() && game.player.tilt.abs() < 0.05, "{:?} {} at {}", game.player.wall, game.player.tilt, game.player.position);
    tap(&mut game, KeyCode::ControlLeft);
    run(&mut game, 0.1);
    assert!(game.player.wall.is_none());
}

#[test]
fn behind_low_cover_the_player_rises_to_shoot_and_ducks_again() {
    let mut game = fenced(1.1);
    if !game.camera.is_fps() {
        game.camera.toggle_mode(game.player.eye_world_pos(), std::f32::consts::PI);
    }
    game.camera.fps_yaw = std::f32::consts::PI;
    game.player.position = Vec2::new(2.0, 1.2);
    run(&mut game, 0.1);
    tap(&mut game, KeyCode::ControlLeft);
    run(&mut game, 0.8);
    assert!(game.player.pose().0 > 0.9);
    game.input.right_down = true;
    run(&mut game, 0.8);
    assert!(game.player.pose().0 < 0.1);
    game.input.right_down = false;
    run(&mut game, 0.8);
    assert!(game.player.pose().0 > 0.9);
}

#[test]
fn the_squad_and_the_riflemen_lean_out_of_corners() {
    // One wall of 5 m between both sides
    let mut game = fenced(3.0);
    game.world.props.clear();
    for z in [-9.0, 9.0] {
        crate::game::world::push_prop(&mut game.world.props, crate::game::ids::MeshId::Crate, Vec2::new(0.0, z), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(3.0, 3.0, 0.6)), true);
    }
    game.world.index_colliders();
    game.nav = Nav::new(&game.world);
    game.player.position = Vec2::new(0.0, -14.0);
    game.allies.spawn_near(Role::Rifleman, Vec2::new(0.4, -11.0), &game.world);
    let (mut ours, mut theirs) = (0.0f32, 0.0f32);
    for _ in 0..1200 {
        game.god_mode = true;
        if game.zombies.alive_count() == 0 || game.zombies.position(0).y < 7.0 {
            // Whoever found no way to the corner at once walks past the only wall: another try
            game.zombies.reset();
            (game.zombies.to_spawn, game.zombies.hold) = (0, true);
            game.zombies.add_soldier(Vec2::new(0.4, 11.0), Vec2::NEG_Y);
        }
        game.zombies.toughen();
        game.step(0.016, 1280.0, 720.0);
        game.allies.allies[0].hp = 90.0;
        ours = ours.max(game.allies.allies[0].tilt.abs());
        theirs = theirs.max(game.zombies.tilt(0).abs());
    }
    assert!(ours > 0.8 && theirs > 0.8, "{ours} {theirs}");
}

/// Five soldiers in cover against riflemen, after `seconds` of fight.
fn dug_in(seconds: f32) -> Game {
    let mut game = camp(5);
    for t in 0..(seconds / 0.02) as usize {
        if t % 25 == 0 && game.zombies.alive_count() < 4 {
            game.zombies.add_soldier(game.world.resolve_circle(Vec2::new((t % 7) as f32 * 2.0 - 6.0, -30.0), 0.5), Vec2::ZERO);
        }
        game.allies.allies.iter_mut().for_each(|a| a.hp = a.max_hp);
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
    }
    game
}

fn in_cover(game: &Game) -> Vec<Option<Vec2>> {
    game.allies.allies.iter().map(|a| a.brain.spot.filter(|_| a.brain.goal == Goal::Cover).map(|s| s.at)).collect()
}

#[test]
fn told_to_hold_they_keep_the_cover_they_have() {
    let mut game = dug_in(8.0);
    let had = in_cover(&game);
    assert!(had.iter().flatten().count() >= 3, "{had:?}");
    game.allies.select_all();
    game.allies.command_hold_selected();
    for _ in 0..300 {
        game.god_mode = true;
        game.allies.allies.iter_mut().for_each(|a| a.hp = a.max_hp);
        game.step(0.02, 1280.0, 720.0);
    }
    let has = in_cover(&game);
    assert!(had.iter().zip(&has).all(|(a, b)| a.is_none() || a == b), "{had:?} {has:?}");
}

#[test]
fn whoever_runs_from_a_grenade_goes_back_to_the_same_cover() {
    let mut game = dug_in(8.0);
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    let had = in_cover(&game);
    let k = had.iter().position(|s| s.is_some()).expect("somebody in cover");
    game.allies.allies[k].brain.goal = Goal::Evade;
    game.allies.allies[k].selected = true;
    game.allies.command_hold_selected();
    for _ in 0..200 {
        game.god_mode = true;
        game.step(0.02, 1280.0, 720.0);
    }
    assert_eq!(in_cover(&game)[k], had[k]);
}

#[test]
fn a_lull_does_not_take_them_out_of_their_cover_and_the_end_does() {
    let mut game = dug_in(8.0);
    let had = in_cover(&game);
    assert!(had.iter().flatten().count() >= 3, "{had:?}");
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    for (seconds, covered) in [(10.0, true), (13.0, false)] {
        for _ in 0..(seconds / 0.02) as usize {
            game.god_mode = true;
            game.step(0.02, 1280.0, 720.0);
        }
        let has = in_cover(&game);
        assert!(had.iter().zip(&has).filter(|(a, _)| a.is_some()).all(|(a, b)| if covered { a == b } else { b.is_none() }), "{had:?} {has:?}");
    }
}

#[test]
fn self_preservation_only_acts_when_uncovered_and_not_dashing_to_cover() {
    let mut game = dug_in(6.0);
    let k = game.allies.allies.iter().position(|a| a.brain.spot.is_some()).expect("somebody with cover");
    let spot = game.allies.allies[k].brain.spot.unwrap();
    // Pull the soldier 5 m back from its cover and make it badly hurt under heavy fire, still dashing to that spot.
    let back = game.world.resolve_circle(spot.at + Vec2::new(0.0, 5.0), 0.5);
    let a = &mut game.allies.allies[k];
    let post = a.brain.post;
    a.pos = back;
    a.brain = crate::game::squad::Brain::default();
    a.brain.goal = Goal::Dash;
    a.brain.spot = Some(spot);
    a.brain.post = post;
    a.brain.pressure = 0.6;
    // Ensure high danger around the soldier with several riflemen in view.
    for x in [-6.0, -3.0, 0.0, 3.0, 6.0] {
        game.zombies.add_soldier(game.world.resolve_circle(Vec2::new(x, -18.0), 0.5), Vec2::ZERO);
    }
    for _ in 0..60 {
        game.god_mode = true;
        for (idx, ally) in game.allies.allies.iter_mut().enumerate() {
            if idx == k {
                ally.hp = ally.max_hp * 0.30;
                ally.brain.pressure = 0.6;
            } else {
                ally.hp = ally.max_hp;
            }
        }
        game.step(0.02, 1280.0, 720.0);
        let b = &game.allies.allies[k].brain;
        assert_eq!(b.spot.map(|s| s.at), Some(spot.at), "rule 1b interrupted a dash to cover (goal={:?})", b.goal);
        assert!(matches!(b.goal, Goal::Dash | Goal::Cover), "unexpected goal {:?} while dashing to cover", b.goal);
    }

    // Without a spot, a badly hurt soldier under fire still reacts via self-preservation.
    let a = &mut game.allies.allies[k];
    a.brain.leave_cover();
    a.brain.goal = Goal::Escort;
    a.hp = a.max_hp * 0.30;
    a.brain.pressure = 0.6;
    let mut reacted = false;
    for _ in 0..40 {
        game.god_mode = true;
        game.allies.allies[k].hp = game.allies.allies[k].max_hp * 0.30;
        game.allies.allies[k].brain.pressure = 0.6;
        game.step(0.02, 1280.0, 720.0);
        let b = &game.allies.allies[k].brain;
        if b.spot.is_some() || matches!(b.goal, Goal::Dash | Goal::Cover | Goal::Evade) {
            reacted = true;
            break;
        }
    }
    assert!(reacted, "uncovered hurt soldier did not seek cover or fall back");
}
