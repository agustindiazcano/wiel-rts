use super::*;
use crate::game::allies::Role;
use crate::game::cover::Holder;
use crate::game::ids::MapId;
use crate::game::squad::Goal;
use crate::game::world::World;

const W: f32 = 1280.0;
const H: f32 = 720.0;

/// A map without waves, in the command view over `at`, with `n` riflemen selected.
fn command(map: MapId, at: Vec2, n: usize) -> Game {
    let mut game = Game::new(W, H);
    game.switch_map(map);
    game.skip_cinematic();
    game.zombies.reset();
    (game.zombies.to_spawn, game.zombies.hold) = (0, true);
    game.allies.reset();
    game.player.position = game.world.resolve_circle(at, 0.5);
    for _ in 0..n {
        game.allies.spawn_near(Role::Rifleman, game.player.position, &game.world);
    }
    game.input.handle_key(winit::keyboard::KeyCode::KeyV, true);
    run(&mut game, 0.02);
    game.input.handle_key(winit::keyboard::KeyCode::KeyV, false);
    run(&mut game, 1.5);
    assert!(game.camera.is_command());
    game.allies.select_all();
    game
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / 0.02).round() as usize {
        game.god_mode = true;
        game.step(0.02, W, H);
    }
}

/// Puts the cursor over a point of the ground, as the mouse does.
fn point(game: &mut Game, at: Vec2) {
    let p = game.camera.world_to_screen01(over(at, 0.0)).expect("out of the screen");
    assert!(p.cmpge(Vec2::ZERO).all() && p.cmple(Vec2::ONE).all(), "{at} is out of the screen");
    game.input.handle_cursor_moved(p.x * W, p.y * H);
}

fn button(game: &mut Game, down: bool) {
    game.input.handle_mouse_button(winit::event::MouseButton::Right, down);
    run(game, 0.02);
}

/// Drags the right button from `goal` towards `face`, and says what the preview showed before letting go.
fn drag(game: &mut Game, goal: Vec2, face: Vec2) -> Vec<Place> {
    point(game, goal);
    button(game, true);
    point(game, goal + face * 5.0);
    run(game, 0.4);
    let shown = game.placing.places().to_vec();
    button(game, false);
    shown
}

fn hidden_from(game: &Game, i: usize, face: Vec2) -> f32 {
    let a = &game.allies.allies[i];
    cover::shelter(&game.world, over(a.pos + face * AHEAD, 1.45), a.feet(), cover::body_height(a.crouch, a.prone))
}

#[test]
fn soldiers_go_where_the_preview_shows_and_look_where_the_drag_says() {
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 4);
    for face in [Vec2::ONE.normalize(), Vec2::X] {
        let goal = if face == Vec2::X { Vec2::new(-4.0, 9.0) } else { Vec2::new(7.5, 7.5) };
        game.allies.select_all();
        let shown = drag(&mut game, goal, face);
        assert_eq!(shown.len(), 5, "the preview is not complete");
        assert!(game.player_order.unwrap().distance(shown[4].at) < 0.05 && shown[4].who.is_none());
        for (i, p) in shown.iter().enumerate() {
            assert!(shown[i + 1..].iter().all(|q| q.at.distance(p.at) > 1.2), "two in one place");
        }
        for p in &shown[..4] {
            let a = &game.allies.allies[p.who.unwrap()];
            assert!(a.order_pos.unwrap().distance(p.at) < 0.05, "shown at {} and sent to {:?}", p.at, a.order_pos);
            assert_eq!(a.brain.place.map(|s| s.at), p.spot.map(|s| s.at));
            assert!(p.toward.dot(face) > 0.99, "looks to {} and not to {face}", p.toward);
        }
        run(&mut game, 9.0);
        assert!(game.player.position.distance(shown[4].at) < 0.6 && game.player.forward_xz().dot(face) > 0.95, "the player is at {}", game.player.position);
        for p in &shown[..4] {
            let who = p.who.unwrap();
            let a = &game.allies.allies[who];
            assert!(a.pos.distance(p.at) < 0.6, "ally {} at {} and not at {}", who, a.pos, p.at);
            assert!(a.forward_xz().dot(face) > 0.95, "ally {} looks to {}", who, a.forward_xz());
            assert!(hidden_from(&game, who, face) >= p.hid - 0.26, "ally {who} hides less than shown");
        }
        if goal.x > 0.0 {
            assert!(shown.iter().any(|p| p.hid >= 0.5), "nobody hides behind the sandbags");
        }
    }
}

#[test]
fn the_right_button_only_turns_the_view_with_nobody_selected() {
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 2);
    let turned = |game: &mut Game| {
        let before = game.camera.yaw;
        point(game, Vec2::new(3.0, 3.0));
        button(game, true);
        for _ in 0..10 {
            game.input.mouse_delta = Vec2::new(12.0, 0.0);
            run(game, 0.02);
        }
        button(game, false);
        (game.camera.yaw - before).abs()
    };
    assert!(turned(&mut game) < 1e-3, "it turned with soldiers selected");
    game.allies.deselect_all();
    assert!(turned(&mut game) > 0.5, "it did not turn with nobody selected");
    game.allies.select_all();
    game.input.handle_mouse_button(winit::event::MouseButton::Middle, true);
    let before = game.camera.yaw;
    for _ in 0..10 {
        game.input.mouse_delta = Vec2::new(12.0, 0.0);
        run(&mut game, 0.02);
    }
    assert!((game.camera.yaw - before).abs() > 0.5, "the middle button did not turn it");
}

#[test]
fn a_click_without_dragging_is_the_order_of_before() {
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 3);
    let goal = Vec2::new(-4.0, 6.0);
    point(&mut game, goal);
    button(&mut game, true);
    button(&mut game, false);
    for a in &game.allies.allies {
        assert!(a.watch.is_none() && a.order_pos.unwrap().distance(goal) < 5.0);
    }
}

#[test]
fn whoever_is_taken_away_from_the_chosen_place_goes_back() {
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 2);
    let face = Vec2::ONE.normalize();
    drag(&mut game, Vec2::new(7.5, 7.5), face);
    let places: Vec<Vec2> = game.allies.allies.iter().map(|a| a.brain.place.expect("no cover").at).collect();
    run(&mut game, 6.0);
    // As an advance by bounds or something that bites leaves them
    for a in &mut game.allies.allies {
        a.brain.leave_cover();
        a.pos = game.world.resolve_circle(a.pos - face * 4.0, 0.5);
    }
    run(&mut game, 5.0);
    for (a, at) in game.allies.allies.iter().zip(places) {
        assert!(a.brain.posted && a.brain.goal == Goal::Cover && a.pos.distance(at) < 0.6, "{:?} at {} and not at {at}", a.brain.goal, a.pos);
    }
    // Called back, the place is forgotten.
    game.allies.select_all();
    game.allies.command_follow_selected();
    run(&mut game, 1.0);
    assert!(game.allies.allies.iter().all(|a| a.brain.place.is_none() && !a.brain.posted));
}

#[test]
fn a_stop_behind_cover_does_not_end_the_route() {
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 1);
    drag(&mut game, Vec2::new(7.5, 7.5), Vec2::ONE.normalize());
    assert!(game.allies.allies[0].brain.place.is_some());
    let last = game.world.resolve_circle(Vec2::new(-4.0, 6.0), 0.5);
    game.allies.command_queue_waypoint(last);
    run(&mut game, 14.0);
    assert!(game.allies.allies[0].pos.distance(last) < 1.0, "it stayed at {}", game.allies.allies[0].pos);
}

#[test]
fn in_a_town_the_places_are_out_in_the_street() {
    let mut game = command(MapId::Town, Vec2::new(-13.0, 38.0), 4);
    let mut covered = 0;
    for face in [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X] {
        game.allies.select_all();
        // Next to one of the cars
        let from = Vec2::new(-13.0, 38.0);
        let s = cover::Search { from, threat: from + face * AHEAD, anchor: from, leash: 13.0, gap: 6.0, low_only: false, advance: 0.0, foe: false };
        let goal = cover::find(&game.world, &s, &[], |_| 0.0).expect("no cars").at;
        for p in drag(&mut game, goal, face) {
            assert!(game.world.town.as_ref().unwrap().inside(over(p.at, 0.0)).is_none(), "{} is inside a house", p.at);
            covered += usize::from(p.spot.is_some());
        }
    }
    assert!(covered >= 4, "only {covered} places behind the cars");
}

#[test]
fn the_preview_looks_for_few_places_in_each_frame() {
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 8);
    point(&mut game, Vec2::new(7.5, 7.5));
    game.placing = Placing::default();
    let mut before = 0;
    for _ in 0..12 {
        game.preview_places(0.02);
        let found = game.placing.next[..game.placing.done].iter().filter(|p| p.spot.is_some()).count();
        assert!(found <= before + SEARCHES, "{found} places after {before}");
        before = found;
    }
    assert_eq!(game.placing.places().len(), 9);
}

#[test]
fn a_place_knows_its_height_its_side_and_what_holds_it() {
    let mut world = World::generate(MapId::EarthOutpost);
    let (goal, threat) = (Vec2::new(7.5, 7.5), Vec2::new(30.0, 30.0));
    let s = squad::order_spot(&world, goal, threat, 2, &[]).unwrap();
    assert!(s.stands(&world) && s.face.dot((threat - s.at).normalize()) > 0.3);
    let Holder::Solid(own) = s.holder else { panic!("no tank here") };
    for (top, height, stance) in [(0.7, Height::Low, Stance::Prone), (1.1, Height::Medium, Stance::Crouched), (2.5, Height::High, Stance::Crouched)] {
        let s = Spot { top, ..s };
        assert_eq!((s.height(), s.hide()), (height, stance));
    }
    // Without the box, nothing holds it.
    world.props.iter_mut().filter(|p| p.collider == Some(own)).for_each(|p| p.collider = None);
    assert!(!s.stands(&world));
}

#[test]
fn everybody_gets_to_the_place_that_was_shown() {
    let mut stuck = String::new();
    for corner in [Vec2::new(8.5, 8.5), Vec2::new(-8.5, 8.5), Vec2::new(8.5, -8.5), Vec2::new(-8.5, -8.5)] {
        for face in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y, corner.normalize(), -corner.normalize()] {
            let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 4);
            game.place_selected(corner, face);
            run(&mut game, 10.0);
            for a in &game.allies.allies {
                let Some(s) = a.brain.place.filter(|s| s.at.distance(a.pos) > 0.6) else { continue };
                stuck += &format!("\n{corner} {face}: at {} for {} ({:?})", a.pos, s.at, a.brain.goal);
            }
        }
    }
    assert!(stuck.is_empty(), "{stuck}");
}

#[test]
fn the_preview_asks_for_no_memory() {
    use crate::alloc_meter::{enter, tally, Phase};
    let mut game = command(MapId::EarthOutpost, Vec2::ZERO, 8);
    enter(Phase::Update);
    let before = tally()[Phase::Update as usize].count;
    for k in 0..200 {
        // Always somewhere else, so that every frame looks for places.
        let goal = Vec2::new(7.5, 7.5) + Vec2::from_angle(k as f32 * 0.4) * 2.0;
        let ask = Asked { goal, face: Some(Vec2::X), threat: goal + Vec2::X * AHEAD, soldiers: 8, lead: true };
        (game.placing.asked, game.placing.done, game.placing.open) = (Some(ask), 0, false);
        game.work_out(ask, MOST);
        assert_eq!(game.placing.places().len(), 9);
    }
    let asked = tally()[Phase::Update as usize].count - before;
    enter(Phase::Outside);
    assert_eq!(asked, 0);
}
