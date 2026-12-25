//! PROVING GROUND: a closed fort with what the squad plants, and a bay around it for each hazard.
//! The infected come from +Z and have to heap up against the wall; aliens come from -Z and climb it.

use glam::{Vec2, Vec3};

use super::refinery::Set;
use super::{push_prop, World};
use crate::game::hazards::Stuff;
use crate::game::ids::{MapId, MeshId};
use crate::game::models::proving::BAYS;

const ARENA: f32 = 58.0;
/// Middle line of the walls of the fort, and how high they are: the player reaches the edge, and one
/// of the infected alone does not.
pub const FORT: Vec2 = Vec2::new(12.0, 10.0);
pub const WALL: f32 = 2.8;
const THICK: f32 = 0.7;
/// Slit to fire through, all along the walls.
const SLIT: (f32, f32) = (1.05, 1.75);
pub const START: Vec2 = Vec2::new(0.0, 2.0);

/// Box standing at any height, with a collider of exactly its size.
fn slab(s: &mut Set, at: Vec3, size: Vec3, color: [f32; 4]) {
    push_prop(&mut s.props, MeshId::Box, Vec2::new(at.x, at.z), 0.0, size, color, Some(size), true);
    let Some(p) = s.props.last_mut() else { return };
    p.transform.position.y = at.y + size.y * 0.5;
    p.instance = super::InstanceRaw::new(p.transform.to_matrix(), color);
    p.center = p.transform.position;
    p.radius = size.length() * 0.5;
    if let Some(c) = &mut p.collider {
        let half = Vec3::new(size.x, 0.0, size.z) * 0.5;
        (c.min, c.max) = (at - half, at + half + Vec3::Y * size.y);
    }
}

fn drum(s: &mut Set, p: Vec2, color: [f32; 4]) {
    let size = Vec3::new(0.68, 1.0, 0.68);
    push_prop(&mut s.props, MeshId::Barrel, p, 0.0, size, color, Some(size), true);
}

pub(super) fn generate() -> World {
    let mut s = Set::with_capacity(220);
    let (wall, trim) = ([0.50, 0.52, 0.50, 1.0], [0.40, 0.42, 0.40, 1.0]);

    // Fort
    for side in [-1.0, 1.0] {
        for along_x in [true, false] {
            let (half, off) = if along_x { (FORT.x + THICK * 0.5, FORT.y) } else { (FORT.y - THICK * 0.5, FORT.x) };
            let at = |t: f32, y: f32| if along_x { Vec3::new(t, y, side * off) } else { Vec3::new(side * off, y, t) };
            let size = |long: f32, tall: f32| if along_x { Vec3::new(long, tall, THICK) } else { Vec3::new(THICK, tall, long) };
            slab(&mut s, at(0.0, 0.0), size(2.0 * half, SLIT.0), wall);
            slab(&mut s, at(0.0, SLIT.1), size(2.0 * half, WALL - SLIT.1), wall);
            let posts = 5;
            for k in 0..=posts {
                let t = -half + 0.5 + (2.0 * half - 1.0) * k as f32 / posts as f32;
                slab(&mut s, at(t, SLIT.0), size(1.0, SLIT.1 - SLIT.0), trim);
            }
        }
    }
    // Platforms to fire over the wall, toward each side
    for z in [-1.0, 1.0] {
        slab(&mut s, Vec3::new(0.0, 0.0, z * 7.6), Vec3::new(7.0, 1.35, 2.2), trim);
    }
    for (x, z) in [(-9.6, 6.8), (9.6, 6.8), (-9.6, -6.8), (9.6, -6.8)] {
        push_prop(&mut s.props, MeshId::Crate, Vec2::new(x, z), 0.2 * x, Vec3::ONE, [1.0; 4], Some(Vec3::splat(1.2)), true);
    }

    // Fence of the yard
    for (at, yaw) in [(Vec2::Y, 0.0), (Vec2::NEG_Y, 0.0), (Vec2::X, 1.0), (Vec2::NEG_X, 1.0)] {
        let size = Vec3::new(2.0 * ARENA + 2.0, 2.6, 0.6);
        push_prop(&mut s.props, MeshId::Box, at * (ARENA + 1.3), yaw * std::f32::consts::FRAC_PI_2, size, [0.42, 0.44, 0.42, 1.0], None, false);
        if let Some(p) = s.props.last_mut() {
            p.radius = ARENA + 3.0;
        }
    }
    s.at(MeshId::ProvingSigns, Vec2::ZERO, 0.0, [1.0; 3], 1.5, 48.0);

    // Drums: what is inside goes by their color (`hazards::inside`).
    let (red, blue, green, yellow) = ([0.78, 0.16, 0.10, 1.0], [0.14, 0.32, 0.80, 1.0], [0.20, 0.62, 0.16, 1.0], [0.92, 0.72, 0.12, 1.0]);
    let bay = |k: usize| Vec2::from(BAYS[k].0);
    let around = [(-5.0, -4.0), (-4.2, -3.4), (-4.9, 3.6), (4.4, -4.2), (5.0, 3.4), (4.2, 4.1), (0.6, -0.4), (-0.3, 0.5), (0.5, 0.5)];
    for (k, color, n) in [(0, red, 9), (1, blue, 5), (2, green, 6), (3, yellow, 6), (5, red, 2)] {
        for &(x, z) in &around[..n] {
            drum(&mut s, bay(k) + Vec2::new(x, z), color);
        }
    }
    // Fuel close to where a heap grows
    for (x, z) in [(-8.0, 14.5), (8.0, 14.5), (-8.0, -14.5), (8.0, -14.5)] {
        drum(&mut s, Vec2::new(x, z), red);
    }
    // Something to go around
    for (x, z, yaw, tint) in [(-38.0, 6.0, 1.0, [0.85, 0.34, 0.24]), (38.0, -6.0, 1.0, [0.30, 0.50, 0.80]), (-12.5, 42.0, 0.0, [0.42, 0.62, 0.42]), (12.5, -42.0, 0.0, [0.90, 0.72, 0.42])] {
        s.container(Vec2::new(x, z), yaw * std::f32::consts::FRAC_PI_2, tint, 1);
    }

    let mut world = World::finalize(s.props, ARENA, MapId::ProvingGround, [1.0; 4]);
    for (k, stuff, spots) in [
        (0, Stuff::Fuel, &[(-3.0, 0.0, 2.6), (2.4, 2.4, 2.2)][..]),
        (1, Stuff::Water, &[(-2.5, 1.0, 3.4), (2.6, -1.0, 3.2)][..]),
        (2, Stuff::Poison, &[(-2.4, 0.6, 3.0), (2.8, -0.8, 2.6)][..]),
        (3, Stuff::Radiation, &[(-2.0, 1.4, 2.8), (2.6, -1.4, 2.8)][..]),
        (4, Stuff::Biomass, &[(-2.4, -0.8, 3.0), (2.6, 1.0, 2.8)][..]),
    ] {
        for &(x, z, radius) in spots {
            world.stains.push((stuff, bay(k) + Vec2::new(x, z), radius));
        }
    }
    for x in [-30.0, -10.0, 10.0, 30.0] {
        world.spawn_points.extend([Vec2::new(x, 52.0), Vec2::new(x, -52.0)]);
    }
    world
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::items::{Gadget, ItemKind};
    use crate::game::zombie::ZombieKind;
    use crate::game::Game;
    use winit::keyboard::KeyCode;

    const DT: f32 = 1.0 / 60.0;

    fn quiet() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::ProvingGround);
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game
    }

    #[test]
    fn the_squad_starts_inside_with_something_of_each() {
        let game = quiet();
        assert!(game.hazards.count(Stuff::Poison) == 2 && game.hazards.count(Stuff::Fuel) == 2);
        for g in Gadget::ALL {
            let kind = ItemKind::Gadget(g);
            let n = game.player.inventory.pack.count(kind) + game.allies.allies.iter().map(|a| a.kit.inventory.pack.count(kind)).sum::<u32>();
            let lying: u32 = game.loot.list.iter().map(|s| s.pack.count(kind)).sum();
            assert!(n + lying >= 2, "{g:?}: {n} carried and {lying} on the ground");
        }
        for a in &game.allies.allies {
            assert!(a.pos.x.abs() < FORT.x && a.pos.y.abs() < FORT.y);
            assert!(game.world.resolve_circle(a.pos, 0.4).distance(a.pos) < 0.05, "{} is inside something", a.pos);
        }
    }

    /// Bullets go through the slit; bodies do not.
    #[test]
    fn the_wall_has_a_slit_and_no_door() {
        let game = quiet();
        let eye = Vec3::new(0.0, 1.45, FORT.y - 1.0);
        assert!(game.world.trace(eye, Vec3::Z, 6.0).is_none());
        assert!(game.world.trace(eye - Vec3::Y, Vec3::Z, 6.0).is_some());
        assert!(!game.nav.clear(START, Vec2::new(0.0, 20.0)));
    }

    /// Out over the wall, and back in.
    #[test]
    fn the_player_gets_over_the_wall() {
        let mut game = quiet();
        game.allies.reset();
        for (from, yaw, out) in [(Vec2::new(5.5, FORT.y - 0.9), 0.0, true), (Vec2::new(5.5, FORT.y + 0.9), std::f32::consts::PI, false)] {
            (game.player.position, game.player.yaw) = (from, yaw);
            // On the screen, up is -Z.
            let key = if out { KeyCode::KeyS } else { KeyCode::KeyW };
            game.input.handle_key(KeyCode::Space, true);
            game.input.handle_key(key, true);
            for _ in 0..420 {
                game.step(DT, 1280.0, 720.0);
                if (game.player.position.y - FORT.y).abs() > 1.5 {
                    break;
                }
            }
            game.input.handle_key(KeyCode::Space, false);
            game.input.handle_key(key, false);
            let z = game.player.position.y;
            assert_eq!(z > FORT.y, out, "z {z}, feet {}", game.player.world_pos().y);
        }
    }

    #[test]
    fn infected_come_from_one_side_and_aliens_from_the_other() {
        let mut game = quiet();
        game.god_mode = true;
        game.allies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (40, false);
        let mut seen = (0, 0);
        for _ in 0..(12.0 / DT) as usize {
            game.step(DT, 1280.0, 720.0);
        }
        for i in 0..game.zombies.alive_count() as usize {
            let (kind, z) = (game.zombies.kind_of(i), game.zombies.position(i).y);
            if kind.is_xeno(game.zombies.kin(i)) {
                seen.0 += 1;
                assert!(z < FORT.y + 1.0, "an alien at z {z}");
            } else {
                seen.1 += 1;
                assert!(kind != ZombieKind::Warrior && z > -FORT.y - 1.0);
            }
        }
        assert!(seen.0 > 3 && seen.1 > 3, "{seen:?}");
    }
}
