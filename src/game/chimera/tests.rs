use super::*;
use crate::game::models::chimera::lake;

const DT: f32 = 1.0 / 30.0;

fn game() -> Game {
    let mut g = Game::new(1280.0, 720.0);
    g.switch_map(MapId::Chimera);
    g
}

fn step(g: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        g.update(DT, 1280.0, 720.0);
    }
}

fn landed() -> Game {
    let mut g = game();
    g.pending_skip = true;
    step(&mut g, 0.2);
    assert!(!g.cinematic_active());
    g
}

#[test]
fn the_landing_brings_marines_and_colonists_out_of_the_ships() {
    let mut g = game();
    assert!(g.cinematic_active() && g.allies.count() == 0 && g.civilians.list.len() == 4);
    step(&mut g, 27.0);
    assert!(!g.cinematic_active());
    assert_eq!((g.allies.count(), g.civilians.list.len()), (10, 20));
    assert!(g.player.position.distance(FOOT) < 6.0);
    // Skipping it leaves the same people
    let g = landed();
    assert_eq!((g.allies.count(), g.civilians.list.len()), (10, 20));
}

#[test]
fn nothing_attacks_until_somebody_explores_the_excavation() {
    let mut g = landed();
    step(&mut g, 20.0);
    assert_eq!(g.chimera.stage, Stage::Explore);
    assert_eq!((g.zombies.alive_count(), g.zombies.remaining_in_wave() > 0), (LURKERS as u32, true));
    g.god_mode = true;
    g.player.position = HEART - Vec2::Y * 14.0;
    step(&mut g, 0.2);
    assert!(matches!(g.chimera.stage, Stage::Stir(_)) && g.world.alarm);
    step(&mut g, 8.0);
    assert!(g.chimera.loose() && !g.zombies.hold);
    assert_eq!((g.zombies.count_of(ZombieKind::Heart), g.zombies.count_of(ZombieKind::Sac)), (1, SACS.len()));
    // The survey team is part of it now, and the rest run
    assert!(g.civilians.tally()[2] >= 2, "{:?}", g.civilians.tally());
    assert!(g.chimera.biomass >= 2.0);
}

#[test]
fn spores_turn_colonists_and_soldiers_but_a_medic_cleans_them() {
    let mut g = landed();
    g.zombies.reset();
    g.zombies.hold = true;
    let before = g.zombies.alive_count();
    for _ in 0..60 {
        let at = g.civilians.list[8].pos;
        g.chimera.spread(at, 2.0);
        step(&mut g, 0.1);
        if g.civilians.tally()[2] > 0 {
            break;
        }
    }
    assert!(g.civilians.tally()[2] > 0 && g.zombies.alive_count() > before);

    let mut g = landed();
    let k = g.allies.allies.iter().position(|a| a.role != crate::game::allies::Role::Medic).unwrap();
    g.allies.allies[k].load = 0.999;
    let (at, n) = (g.allies.allies[k].pos, g.allies.count());
    g.chimera.spread(at, 0.6);
    step(&mut g, 0.2);
    // The rest of the squad may be quick with it
    assert_eq!((g.allies.count(), g.zombies.count_of(ZombieKind::Amalgam) as u32 + g.zombies.kills), (n - 1, 1));

    let mut g = landed();
    let medic = g.allies.allies.iter().find(|a| a.role == crate::game::allies::Role::Medic).unwrap().pos;
    g.player.position = medic + Vec2::Y;
    g.player.load = 0.5;
    step(&mut g, 1.0);
    assert!(g.player.load < 0.4, "{}", g.player.load);
}

#[test]
fn the_dead_rise_and_make_it_grow() {
    let mut g = landed();
    g.zombies.reset();
    g.zombies.hold = true;
    g.chimera.stage = Stage::Loose(0.0);
    for _ in 0..5 {
        g.chimera.grow(&g.world);
    }
    for i in 4..9 {
        assert!(g.civilians.hurt(i, 1e6));
    }
    step(&mut g, RISE + 0.5);
    assert_eq!(g.civilians.tally()[2], 5);
    assert!(g.chimera.biomass >= 5.0 && g.chimera.patches.len() == 7);
    assert!(g.zombies.alive_count() + g.zombies.kills >= 6);
}

#[test]
fn killing_the_heart_ends_the_infection() {
    let mut g = landed();
    g.god_mode = true;
    g.player.position = HEART - Vec2::Y * 14.0;
    step(&mut g, 6.0);
    let mut hits = Vec::new();
    g.zombies.blast(on_ground(HEART, 1.0), 60.0, 1e6, &g.world, &mut hits);
    step(&mut g, 0.1);
    assert_eq!(g.zombies.count_of(ZombieKind::Heart), 1, "it was not shielded");
    g.zombies.blast(on_ground(HEART, 1.0), 60.0, 1e6, &g.world, &mut hits);
    step(&mut g, 0.1);
    assert!(matches!(g.chimera.stage, Stage::Won(_)) && g.zombies.hold);
    // And everything starts again
    g.restart_mission();
    assert_eq!((g.chimera.stage, g.chimera.biomass, g.zombies.count_of(ZombieKind::Sac)), (Stage::Explore, 0.0, 0));
}

#[test]
fn the_lists_never_grow_past_their_memory() {
    let mut g = landed();
    g.god_mode = true;
    g.player.position = HEART - Vec2::Y * 14.0;
    let room = |c: &Chimera| [c.spores.capacity(), c.clouds.capacity(), c.bodies.capacity(), c.patches.capacity()];
    let before = room(&g.chimera);
    for _ in 0..40 {
        for k in 0..20 {
            g.chimera.launch(on_ground(HEART, 6.0), on_ground(Vec2::new(k as f32, 0.0), 0.0));
        }
        step(&mut g, 0.5);
    }
    assert_eq!(room(&g.chimera), before);
    assert!(lake(g.player.position) > 0.0);
}

#[test]
fn waves_go_on_while_the_sacs_brew() {
    let mut g = landed();
    g.god_mode = true;
    g.player.position = HEART - Vec2::Y * 14.0;
    step(&mut g, 0.2);
    g.player.position = Vec2::ZERO;
    step(&mut g, 140.0);
    assert!(g.zombies.wave >= 2, "wave {}", g.zombies.wave);
    assert!(g.chimera.grown >= 1 && g.zombies.kills > 10);
}
