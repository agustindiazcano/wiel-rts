use super::*;
use crate::game::squad::follow::Follow;

const STEP: f32 = 0.02;

fn play(scene: Scene, lead: Lead, follow: Follow, seed: u64, seconds: f32) -> Game {
    crate::game::dice::reseed(seed);
    let mut game = Game::new(1280.0, 720.0);
    (game.allies.squad.follow, game.allies.squad.chosen) = (follow, true);
    game.start_drill(scene, lead);
    if std::env::var("DRILL_FREE").is_ok() {
        game.allies.allies.iter_mut().for_each(|a| a.brain.free = true);
    }
    for _ in 0..(seconds / STEP) as usize {
        game.god_mode = true;
        game.step(STEP, 1280.0, 720.0);
    }
    game
}

#[test]
fn every_scene_has_a_fight_and_is_measured() {
    std::thread::scope(|s| {
        for scene in Scene::ALL {
            s.spawn(move || {
                let game = play(scene, Lead::Moves, Follow::Close, 1, 12.0);
                let t = game.drill.tally;
                assert!(t.time > 15.0 && t.covered <= t.time && t.meters.iter().sum::<f32>() > 5.0, "{scene:?}: {t:?}");
                assert!(t.hurt > 0.0 || t.kills > 0, "{scene:?}: nobody shot, {t:?}");
            });
        }
    });
}

/// The numbers of docs/TACTICS.md: `cargo test --profile iter drill::tests::numbers -- --ignored --nocapture`.
/// `DRILL_SEEDS` says how many fights of each kind, `DRILL_FOLLOW` how the squad goes with the player, and `DRILL_FREE` lets it move up.
#[test]
#[ignore]
fn numbers() {
    let seeds: u64 = std::env::var("DRILL_SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
    let follow = std::env::var("DRILL_FOLLOW").ok().and_then(|s| Follow::ALL.into_iter().find(|f| f.name().eq_ignore_ascii_case(&s))).unwrap_or_default();
    let jobs: Vec<_> = Scene::ALL.into_iter().flat_map(|s| Lead::ALL.map(|l| (s, l))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        // Half of a laptop: the rest of the PC goes on working.
        for _ in 0..4 {
            s.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let (job, seed) = (k / seeds as usize, k as u64 % seeds);
                let Some(&(scene, lead)) = jobs.get(job) else { break };
                let t = play(scene, lead, follow, seed + 1, 30.0).drill.tally;
                out.lock().unwrap().push((job, t));
            });
        }
    });
    println!("{}. scene/lead: covered% posted% sees% | meters per soldier and minute: follow advance dash peek evade other | left per fight: hold far calm advance evade other | downs hurt kills, per fight | covered% of the worst and best fight", follow.name());
    let out = out.into_inner().unwrap();
    for (j, (scene, lead)) in jobs.iter().enumerate() {
        let (mut t, mut lo, mut hi) = (Tally::default(), f32::MAX, 0.0f32);
        for (_, o) in out.iter().filter(|o| o.0 == j) {
            let share = 100.0 * o.covered / o.time.max(0.01);
            (lo, hi) = (lo.min(share), hi.max(share));
            t.add(o);
        }
        let (minutes, n) = (t.time / 60.0, seeds as f32);
        println!(
            "{scene:?}/{lead:?}: {:.0} {:.0} {:.0} | {:.1?} | {:.1?} | {:.1} {:.0} {:.1} | {lo:.0}-{hi:.0}",
            100.0 * t.covered / t.time, 100.0 * t.posted / t.time, 100.0 * t.sees / t.time, t.meters.map(|m| m / minutes), t.left.map(|l| l as f32 / n), t.downs as f32 / n, t.hurt / n, t.kills as f32 / n
        );
    }
}

/// How much there is to hide behind around each scene.
#[test]
#[ignore]
fn places() {
    for scene in Scene::ALL {
        let mut game = Game::new(1280.0, 720.0);
        game.start_drill(scene, Lead::Still);
        let (_, at, foes) = scene.place();
        let inside = game.allies.allies.iter().filter(|a| game.world.town.as_ref().is_some_and(|t| t.inside(a.feet()).is_some())).count();
        println!("{scene:?}: {} around the squad, {} around the riflemen, {inside} of the squad inside", covers(&game, at, 13.0), covers(&game, foes, 13.0));
    }
}
