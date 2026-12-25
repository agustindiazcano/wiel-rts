//! PROVING STATION (`MapId::StationTest`): compact test map combining all new mechanics:
//! - North Sci-Fi Station wing with 3 weldable & destructible bulkhead doors
//! - South Human Outpost cabin with 2 wooden doors & 4 windows to barricade with planks
//! - Central yard with damaged APC (for Repair Kit / Welder), full loot stashes, 4 interactive
//!   NPCs (persuade, gold, item trade), and mixed-gender starting squad.

use glam::{Vec2, Vec3};

use super::{push_prop, StaticProp, World};
use crate::game::barriers::Opening;
use crate::game::ids::{MapId, MeshId};

pub const ARENA: f32 = 56.0;
pub const START: Vec2 = Vec2::new(0.0, 0.0);

fn wall(props: &mut Vec<StaticProp>, xz: Vec2, size: Vec3, tint: [f32; 4]) {
    push_prop(props, MeshId::Box, xz, 0.0, size, tint, Some(size), true);
}

pub fn generate() -> World {
    let mut props = Vec::with_capacity(64);
    let steel = [0.42, 0.46, 0.52, 1.0];
    let wood = [0.50, 0.36, 0.22, 1.0];

    // --- NORTH WING: SCI-FI STATION (z = 10..22, x = -10..10) ---
    // South wall with main sci-fi door gap at x = 0 (width 2.5 m)
    wall(&mut props, Vec2::new(-5.8, 10.0), Vec3::new(8.8, 3.2, 0.5), steel);
    wall(&mut props, Vec2::new(5.8, 10.0), Vec3::new(8.8, 3.2, 0.5), steel);
    // North solid back wall
    wall(&mut props, Vec2::new(0.0, 22.0), Vec3::new(20.4, 3.2, 0.5), steel);
    // West wall with airlock door gap at z = 16
    wall(&mut props, Vec2::new(-10.0, 12.3), Vec3::new(0.5, 3.2, 4.6), steel);
    wall(&mut props, Vec2::new(-10.0, 19.7), Vec3::new(0.5, 3.2, 4.6), steel);
    // East wall with airlock door gap at z = 16
    wall(&mut props, Vec2::new(10.0, 12.3), Vec3::new(0.5, 3.2, 4.6), steel);
    wall(&mut props, Vec2::new(10.0, 19.7), Vec3::new(0.5, 3.2, 4.6), steel);

    // --- SOUTH WING: HUMAN WOODEN OUTPOST (z = -10..-20, x = -9..9) ---
    // North wall (z = -10): wood door at x = 0, windows at x = -5 and x = +5
    wall(&mut props, Vec2::new(-7.6, -10.0), Vec3::new(3.2, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(-2.5, -10.0), Vec3::new(3.0, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(2.5, -10.0), Vec3::new(3.0, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(7.6, -10.0), Vec3::new(3.2, 2.8, 0.4), wood);
    // Low sills under north windows
    wall(&mut props, Vec2::new(-5.0, -10.0), Vec3::new(2.0, 0.95, 0.4), wood);
    wall(&mut props, Vec2::new(5.0, -10.0), Vec3::new(2.0, 0.95, 0.4), wood);

    // South wall (z = -20): wood door at x = 0, windows at x = -5 and x = +5
    wall(&mut props, Vec2::new(-7.6, -20.0), Vec3::new(3.2, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(-2.5, -20.0), Vec3::new(3.0, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(2.5, -20.0), Vec3::new(3.0, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(7.6, -20.0), Vec3::new(3.2, 2.8, 0.4), wood);
    wall(&mut props, Vec2::new(-5.0, -20.0), Vec3::new(2.0, 0.95, 0.4), wood);
    wall(&mut props, Vec2::new(5.0, -20.0), Vec3::new(2.0, 0.95, 0.4), wood);

    // Side walls of cabin
    wall(&mut props, Vec2::new(-9.0, -15.0), Vec3::new(0.4, 2.8, 10.4), wood);
    wall(&mut props, Vec2::new(9.0, -15.0), Vec3::new(0.4, 2.8, 10.4), wood);

    // Cover sandbags in the central yard
    for x in [-13.0_f32, 13.0] {
        push_prop(&mut props, MeshId::Sandbag, Vec2::new(x, -3.0), 0.0, Vec3::ONE, [1.0; 4], Some(Vec3::new(2.4, 1.0, 1.0)), true);
    }

    let mut world = World::finalize(props, ARENA, MapId::StationTest, [0.76, 0.78, 0.74, 1.0]);
    world.spawn_points = vec![
        Vec2::new(0.0, 38.0),
        Vec2::new(-32.0, 20.0),
        Vec2::new(32.0, 20.0),
        Vec2::new(0.0, -36.0),
        Vec2::new(-30.0, -18.0),
        Vec2::new(30.0, -18.0),
    ];

    // 3 weldable / destructible sci-fi bulkhead doors
    world.barriers.push(Opening::scifi_door(Vec3::new(0.0, 0.0, 10.0), 0.0));
    world.barriers.push(Opening::scifi_door(Vec3::new(-10.0, 0.0, 16.0), std::f32::consts::FRAC_PI_2));
    world.barriers.push(Opening::scifi_door(Vec3::new(10.0, 0.0, 16.0), std::f32::consts::FRAC_PI_2));

    // 2 wooden doors + 4 barricadable windows
    world.barriers.push(Opening::wood_door(Vec3::new(0.0, 0.0, -10.0), 0.0));
    world.barriers.push(Opening::wood_door(Vec3::new(0.0, 0.0, -20.0), 0.0));
    world.barriers.push(Opening::window(Vec3::new(-5.0, 0.0, -10.0), 0.0));
    world.barriers.push(Opening::window(Vec3::new(5.0, 0.0, -10.0), 0.0));
    world.barriers.push(Opening::window(Vec3::new(-5.0, 0.0, -20.0), 0.0));
    world.barriers.push(Opening::window(Vec3::new(5.0, 0.0, -20.0), 0.0));

    world
}
