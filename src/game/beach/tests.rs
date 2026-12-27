use super::*;
use crate::game::ids::MapId;
use crate::game::models::bigcity::{district, block_at, District, COURT};
use crate::game::models::{set_ground_profile, GroundProfile};
use crate::game::Game;

const DT: f32 = 1.0 / 30.0;

fn beach() -> (World, Beach) {
    set_ground_profile(GroundProfile::BigCity);
    let mut b = Beach::default();
    b.reset(true);
    (World::generate(MapId::BigCity), b)
}

/// Middle of the first game, where there is somebody of every kind.
fn focus(b: &Beach) -> Vec2 {
    b.courts[0].at + Vec2::new(0.0, 20.0)
}

fn run(b: &mut Beach, world: &World, at: Vec2, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        b.update(DT, Vec2::INFINITY, at, None, false, world);
    }
}

/// Nobody is in a tree or in the street, and those who walk or play never touch anything.
#[test]
fn everybody_has_room_at_their_place() {
    let (mut world, mut b) = beach();
    assert!(b.list.len() > 120 && b.list.len() < b.list.capacity(), "{}", b.list.len());
    for t in 0..150 {
        b.list.iter_mut().for_each(|p| p.walked = t as f32);
        b.courts.iter_mut().for_each(|c| c.clock = t as f32 * 0.37);
        for p in &b.list {
            let (at, _) = p.place(&b.courts);
            let (ix, iz) = block_at(at.x, at.y);
            assert!(at.y > INLAND && at.y < OFFSHORE && district(ix, iz.min(30)) == District::Beach, "{:?} at {at}", p.act);
            if matches!(p.act, Act::Lounge(_) | Act::Lifeguard) || at.y > CLEAR {
                continue;
            }
            assert!(world.resolve_circle(at, RADIUS).distance(at) < 1e-3, "{:?} is in something at {at}", p.act);
        }
    }
    // The same with the small things, that only exist around the player
    let at = focus(&b);
    let eye = Vec3::new(at.x, 2.0, at.y);
    let view = crate::game::world::bigcity::View { eye, focus: eye, player: at, push: 0.0, lens: 1.0, frustum: wiel_engine::math::Frustum::from_view_proj(glam::Mat4::IDENTITY), night: false };
    for _ in 0..3000 {
        world.city.as_mut().unwrap().stream(&view);
    }
    b.reset(true);
    let mut near = 0;
    for p in b.list.iter().filter(|p| p.pos.distance(at) < 60.0 && p.pos.y < CLEAR && !matches!(p.act, Act::Lounge(_) | Act::Lifeguard)) {
        near += 1;
        assert!(world.resolve_circle(p.pos, RADIUS).distance(p.pos) < 1e-3, "{:?} is in something at {}", p.act, p.pos);
    }
    assert!(near > 10, "{near}");
}

/// The ball goes over the net, stays in the court and always meets a pair of hands.
#[test]
fn a_game_keeps_the_ball_in_the_air() {
    let mut crossed = 0;
    for k in 0..6000 {
        let t = k as f32 * 0.02;
        let (a, b) = (ball_at(t), ball_at(t + 0.02));
        assert!(a.distance(b) < 0.25, "the ball jumps at {t}: {a} to {b}");
        assert!(a.x.abs() < COURT[0] && a.z.abs() < COURT[1] && a.y >= HIT_Y - 1e-3);
        if a.x * b.x < 0.0 {
            crossed += 1;
            assert!(a.y > COURT[2] + 0.3, "into the net at {t}: {a}");
        }
        let (n, ..) = rally(t);
        let (side, who, at) = hit(n + 1);
        let next = (n + 1) / 2;
        let end = next as f32 * (PASS + OVER) + if (n + 1) % 2 == 1 { PASS } else { 0.0 };
        assert!(player_at(side, who, end - 1e-3).0.distance(at) < 0.02);
    }
    assert!(crossed > 30);
}

#[test]
fn a_shot_empties_the_sand_and_they_come_back() {
    let (world, mut b) = beach();
    let at = focus(&b);
    run(&mut b, &world, at, 6.0);
    assert!(b.courts[0].clock > 4.0, "nobody plays");
    let there: Vec<usize> = b.exposed(at, 25.0).map(|e| e.0).collect();
    assert!(there.len() > 8, "{}", there.len());
    let mean = |b: &Beach| there.iter().map(|&i| b.list[i].pos.distance(at)).sum::<f32>() / there.len() as f32;
    let before = mean(&b);
    b.update(DT, Vec2::INFINITY, at, Some((at, 32.0)), false, &world);
    run(&mut b, &world, at, 6.0);
    assert!(mean(&b) > before + 8.0, "{before} to {}", mean(&b));
    assert!(b.courts[0].clock == 0.0 && b.courts[0].ball.y < 1.0);
    assert!(b.list.iter().all(|p| p.pos.y >= INLAND - 0.5 && p.pos.y <= OFFSHORE + 0.5));
    run(&mut b, &world, at, 60.0);
    for &i in &there {
        let p = &b.list[i];
        assert!(p.pos.distance(p.place(&b.courts).0) < 1.0, "{:?} did not come back: {} for {}", p.act, p.pos, p.home);
        assert!(p.act.rest().is_none() || p.rest == 1.0);
    }
    assert!(b.courts[0].clock > 5.0, "the game did not go on");
}

#[test]
fn at_night_only_a_few_are_left() {
    let (world, mut b) = beach();
    let (day, _) = b.count();
    b.update(DT, Vec2::INFINITY, focus(&b), None, true, &world);
    let (night, _) = b.count();
    assert!(night > 10 && night * 2 < day, "{night} of {day}");
}

/// Creatures on the sand scare and bite them, and the whole game holds with it.
#[test]
fn creatures_hunt_on_the_beach() {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::BigCity);
    game.god_mode = true;
    game.skip_cinematic();
    (0..5).for_each(|_| game.step(DT, 1280.0, 720.0));
    game.allies.allies.clear();
    let at = focus(&game.beach) - Vec2::Y * 8.0;
    game.player.position = at;
    game.step(DT, 1280.0, 720.0);
    assert_eq!(game.beach.count().1, 0);
    let i = game.beach.exposed(at, 25.0).next().unwrap().0;
    game.zombies.rise(game.beach.list[i].pos + Vec2::new(1.0, 0.0), 0.0, false);
    (0..30).for_each(|_| game.step(DT, 1280.0, 720.0));
    assert!(game.beach.count().1 > 0, "nobody is afraid");
    let up = game.beach.count().0;
    assert!(game.beach.hurt(i, 100.0) && !game.beach.hurt(i, 1.0));
    let body = game.beach.list[i].pos;
    assert_eq!(game.beach.count().0, up - 1);
    assert!(game.beach.take_body(body) && !game.beach.take_body(body));
}
