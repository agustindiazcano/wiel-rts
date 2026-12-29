use super::*;
use crate::game::ids::MapId;
use crate::game::models::craters::DEEPEST;
use crate::game::zombie::ZombieKind;

const DT: f32 = 1.0 / 60.0;
const FIELD: Vec2 = Vec2::new(30.0, -52.0);

fn snow() -> Game {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::SnowTown);
    game.zombies.to_spawn = 0;
    game.zombies.hold = true;
    game
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        game.step(DT, 1280.0, 720.0);
    }
}

fn ground(p: Vec2) -> f32 {
    terrain_height(p.x, p.y)
}

#[test]
fn explosions_dig_and_a_restart_fills_everything() {
    let mut game = snow();
    let heights: Vec<u32> = game.world.props.iter().map(|p| p.transform.position.y.to_bits()).collect();
    let tree = game.world.props.iter().find(|p| p.mesh == crate::game::ids::MeshId::Tree && ground(p.xz()) == 0.0 && p.xz().abs().max_element() < 70.0).unwrap().xz();
    game.ordnance.burst(Vec3::new(tree.x + 1.0, 0.4, tree.y), 1.5);
    game.ordnance.explosion(Vec3::new(FIELD.x, 0.4, FIELD.y), 2.0);
    // High in the air nothing is dug
    game.ordnance.burst(Vec3::new(-30.0, 9.0, -60.0), 1.0);
    run(&mut game, 0.1);
    assert_eq!(game.soil.ground.craters().len(), 2);
    assert!(ground(FIELD) < -0.4 && ground(FIELD) > -DEEPEST - 0.01, "{}", ground(FIELD));
    assert!(!game.world.settled.is_empty(), "the tree goes down with its ground");
    game.restart();
    assert!(!relief::any() && ground(FIELD) == 0.0);
    let after: Vec<u32> = game.world.props.iter().map(|p| p.transform.position.y.to_bits()).collect();
    let off = heights.iter().zip(&after).filter(|(a, b)| (f32::from_bits(**a) - f32::from_bits(**b)).abs() > 1e-4).count();
    assert_eq!(off, 0);
}

#[test]
fn everybody_walks_down_a_crater_and_out() {
    let mut game = snow();
    game.allies.allies.clear();
    game.dig(FIELD, 3.0);
    let deep = ground(FIELD);
    game.zombies.settle(FIELD + Vec2::X * 9.0, ZombieKind::Shambler, 254);
    game.zombies.multiply_health(ZombieKind::Shambler, 1e5);
    game.player.position = FIELD;
    game.god_mode = true;
    run(&mut game, 0.5);
    assert!((game.player.world_pos().y - ground(game.player.position)).abs() < 0.05, "the player is not on the ground");
    game.zombies.hold = false;
    let mut low = 0.0f32;
    for _ in 0..600 {
        game.step(DT, 1280.0, 720.0);
        low = low.min(game.zombies.feet(0).y);
    }
    assert!(low < deep * 0.4, "it did not go down: {low} of {deep}");
    // Bullets meet the rim
    let (from, to) = (Vec3::new(FIELD.x, deep + 0.3, FIELD.y), Vec3::new(FIELD.x + 12.0, 0.3, FIELD.y));
    assert!(!game.world.seen(from, to), "who lies in a crater is covered");
    assert!(game.world.seen(from + Vec3::Y * 1.6, to + Vec3::Y * 1.2));
}

#[test]
fn no_earth_piles_up_behind_a_cover() {
    let mut game = Game::new(1280.0, 720.0);
    game.switch_map(MapId::EarthOutpost);
    let bags = game.world.props.iter().filter(|p| p.mesh == crate::game::ids::MeshId::Sandbag).find_map(|p| p.collider).unwrap();
    let (lo, hi) = (Vec2::new(bags.min.x, bags.min.z), Vec2::new(bags.max.x, bags.max.z));
    let mid = (lo + hi) * 0.5;
    game.dig(mid + Vec2::X * 3.2, 1.5);
    assert_eq!(game.soil.ground.craters().len(), 1);
    for k in 0..16 {
        let around = mid + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.0) * 4.0;
        let p = around.clamp(lo - 0.5, hi + 0.5);
        assert!(relief::change(p.x, p.y) < 0.03, "{} at {p}", relief::change(p.x, p.y));
    }
}

/// `run`, with the bodies too: the game moves them when it draws.
fn rest(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as usize {
        game.step(DT, 1280.0, 720.0);
        game.update_limp();
    }
}

#[test]
fn a_body_at_rest_falls_with_the_ground_under_it() {
    let mut game = snow();
    game.allies.allies.clear();
    game.god_mode = true;
    game.zombies.settle(FIELD, ZombieKind::Shambler, 254);
    run(&mut game, 0.1);
    assert!(game.zombies.hurt(0, 1e6));
    rest(&mut game, 8.0);
    let k = game.limp.pool.slot(game.zombies.limp_of(0).expect("a ragdoll")).unwrap();
    assert!(!game.limp.pool.is_moving(k), "it lies still");
    let was = game.limp.pool.lies(k).0;
    game.dig(Vec2::new(was.x, was.z), 2.0);
    rest(&mut game, 4.0);
    let hips = game.limp.pool.lies(k).0;
    let floor = terrain_height(hips.x, hips.z);
    assert!(hips.y < was.y - 0.3 && (-0.05..0.6).contains(&(hips.y - floor)), "from {was} to {hips}, over a ground at {floor}");
}
