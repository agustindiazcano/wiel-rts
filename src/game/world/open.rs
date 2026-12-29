//! The two open maps: the desert of RED MESA and the planet of TERRAFORMATION. Props are drawn only
//! as far as their size needs, and the undergrowth exists only around the camera: a ring of chunks
//! that is filled in while it moves, always the same for the same place.

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::built::{turn, Room, RoomKind, MAP};
use super::refinery::Set;
use super::{SpillLight, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::planet::{CELL, COLONY, HIVE, HIVE_WALL, LANDING, REFINERY};
use crate::game::models::works::Style;
use crate::game::models::{desert, ground_tiles, hive_world, planet, terrain_height};
use crate::game::voyage::in_space;

const QUARTER: f32 = std::f32::consts::FRAC_PI_2;
const HALF_TURN: f32 = std::f32::consts::PI;

/// Side of a chunk of undergrowth, chunks per side of the ring and most plants in one.
const CHUNK: f32 = 64.0;
const RING: i32 = 5;
const PLANTS: usize = 56;
/// Chunks that may be filled in during one frame.
const PER_FRAME: usize = 2;
/// How far the ground is drawn.
const GROUND_REACH: f32 = 620.0;

/// Where the player starts.
pub const CAMP: Vec2 = Vec2::new(0.0, 6.0);

struct Chunk {
    key: (i32, i32),
    plants: Vec<(MeshId, InstanceRaw)>,
}

/// Undergrowth around the camera, ring capacity scaled by automatic RAM budget.
pub struct Open {
    map: MapId,
    ring: i32,
    chunks: Vec<Chunk>,
}

impl Open {
    pub(super) fn new(map: MapId) -> Self {
        let ring = wiel_engine::memory::MemoryBudget::default().open_ring_side().max(RING);
        let chunks = (0..ring * ring).map(|_| Chunk { key: (i32::MIN, 0), plants: Vec::with_capacity(PLANTS) }).collect();
        Self { map, ring, chunks }
    }

    /// Fills in the chunks that came into the ring around `eye`, a few per frame.
    pub fn stream(&mut self, eye: Vec3, solid: impl Fn(Vec2) -> bool) {
        let at = |v: f32| (v / CHUNK).floor() as i32;
        let (cx, cz) = (at(eye.x), at(eye.z));
        let mut left = PER_FRAME;
        let ring = self.ring;
        for dz in -RING / 2..=RING / 2 {
            for dx in -RING / 2..=RING / 2 {
                let key = (cx + dx, cz + dz);
                let slot = (key.0.rem_euclid(ring) + key.1.rem_euclid(ring) * ring) as usize;
                if self.chunks[slot].key != key && left > 0 {
                    left -= 1;
                    self.chunks[slot].key = key;
                    grow(self.map, key, &mut self.chunks[slot].plants, &solid);
                }
            }
        }
    }

    /// Something was built at `p`: what grew there goes away.
    pub fn regrow(&mut self, p: Vec2) {
        let key = ((p.x / CHUNK).floor() as i32, (p.y / CHUNK).floor() as i32);
        if let Some(c) = self.chunks.iter_mut().find(|c| c.key == key) {
            c.key.0 = i32::MIN;
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        if in_space(eye) {
            return;
        }
        // From high up the ground is seen as far as there is any.
        ground_tiles::for_each_near(self.map, Vec2::new(eye.x, eye.z), GROUND_REACH + eye.y.max(0.0) * 4.0, |tile| {
            renderer.submit_uncullable(tile, InstanceRaw::new(glam::Mat4::IDENTITY, [1.0; 4]));
        });
        let reach = crate::game::graphics::plant_reach(renderer, [60.0, 105.0]);
        for (mesh, plant) in self.chunks.iter().flat_map(|c| &c.plants) {
            let c = plant.translation();
            let d2 = c.distance_squared(eye);
            if d2 < reach * reach {
                // They shrink at the edge instead of popping.
                let mut inst = *plant;
                inst.scale_local_y(((1.0 - d2.sqrt() / reach) / 0.25).min(1.0));
                renderer.submit_static(*mesh, inst, c, 2.2);
            }
        }
    }
}

/// Plants of one chunk.
fn grow(map: MapId, key: (i32, i32), plants: &mut Vec<(MeshId, InstanceRaw)>, solid: &impl Fn(Vec2) -> bool) {
    plants.clear();
    let mut rng = StdRng::seed_from_u64((key.0 as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (key.1 as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    let half = match map {
        MapId::Desert => desert::HALF,
        MapId::HiveWorld => hive_world::HALF,
        _ => planet::HALF,
    };
    let strange = (map == MapId::HiveWorld).then(hive_world::world);
    for _ in 0..PLANTS {
        let p = (Vec2::new(key.0 as f32, key.1 as f32) + Vec2::new(rng.gen(), rng.gen())) * CHUNK;
        let (turn, size, roll, tint) = (rng.gen_range(0.0..6.28f32), rng.gen_range(0.75..1.5f32), rng.gen::<f32>(), rng.gen_range(0.85..1.12f32));
        // Trodden ground: fewer on the level sites
        let bare = terrain_height(p.x, p.y) < 0.02 && roll > 0.30;
        if bare || p.abs().max_element() > half + 60.0 || map == MapId::Desert && desert::on_road(p.x) || strange.is_some_and(|w| w.shore(p) < 0.6 || w.in_hive(p)) || solid(p) {
            continue;
        }
        let mesh = match map {
            MapId::Desert if roll < 0.82 => MeshId::Sagebrush,
            MapId::Desert => MeshId::Yucca,
            // By the water, bladders full of light
            MapId::HiveWorld if roll > 0.82 || strange.is_some_and(|w| w.shore(p) < 12.0) && roll > 0.45 => MeshId::SporePod,
            _ => MeshId::Frond,
        };
        let at = Vec3::new(p.x, terrain_height(p.x, p.y) - 0.03, p.y);
        let m = glam::Mat4::from_scale_rotation_translation(Vec3::splat(size), Quat::from_rotation_y(turn), at);
        plants.push((mesh, InstanceRaw::new(m, {
            let c = strange.map_or([1.0; 3], |w| w.palette.flora);
            [tint * c[0], tint * c[1], tint * c[2], 1.0]
        })));
    }
}

pub(super) fn generate(map: MapId) -> World {
    let mut world = if map == MapId::Desert { red_mesa() } else { terraformation() };
    world.open = Some(Box::new(Open::new(map)));
    world
}

impl Set {
    /// Changes the size of the last model.
    pub(super) fn stretch(&mut self, size: f32) {
        if let Some(prop) = self.props.last_mut() {
            prop.transform.scale = Vec3::splat(size);
            prop.instance = prop.transform.to_instance(prop.color);
        }
    }
}

/// Room of the map with its back to where nobody comes from.
fn room(at: Vec2, quarter: u8, style: Style, large: bool, kind: RoomKind) -> Room {
    Room { at, quarter, style, large, kind, owner: MAP }
}

/// Random places at more than `gap` meters from each other and from `keep` (middle and radius).
pub(super) fn scatter(rng: &mut StdRng, half: f32, count: usize, gap: f32, keep: &[(Vec2, f32)], taken: &mut Vec<(Vec2, f32)>) -> Vec<Vec2> {
    let mut out = Vec::with_capacity(count);
    for _ in 0..count * 12 {
        if out.len() == count {
            break;
        }
        let p = Vec2::new(rng.gen_range(-half..half), rng.gen_range(-half..half));
        if keep.iter().chain(taken.iter()).all(|(c, r)| c.distance(p) > r + gap) {
            out.push(p);
            taken.push((p, gap));
        }
    }
    out
}

/// Round rock: three boxes that fill its circle without corners that stick out.
pub(super) fn round_block(s: &mut Set, p: Vec2, radius: f32, height: f32) {
    for (x, z) in [(0.95, 0.40), (0.40, 0.95), (0.74, 0.74)] {
        s.block(p, Vec3::new(x * radius * 2.0, height, z * radius * 2.0));
    }
}

fn red_mesa() -> World {
    use desert::{BUTTE_R, HALF, MESA_R, MINE, ROAD_X, STRIP, TOWN};
    let mut rng = StdRng::seed_from_u64(0xA212_0A0A);
    let mut s = Set::with_capacity(760);
    let white = [1.0; 3];

    for k in 0..23 {
        s.at(MeshId::Highway, Vec2::new(ROAD_X, -440.0 + k as f32 * 40.0), 0.0, white, 0.0, 21.0);
    }
    let mut taken = Vec::new();
    for (x, z, turn, scale) in [(-330.0, -20.0, 0.4, 1.0), (-120.0, 330.0, 2.0, 1.0), (250.0, 250.0, 4.1, 1.0), (330.0, -60.0, 1.2, 1.0), (-20.0, -350.0, 5.0, 1.0), (300.0, -350.0, 3.0, 1.0)] {
        let p = Vec2::new(x, z);
        s.at(MeshId::Mesa, p, turn, [scale; 3], 18.0, 64.0);
        round_block(&mut s, p, MESA_R, 34.0);
        taken.push((p, 60.0));
    }
    let sites = [(Vec2::ZERO, 74.0), (TOWN, 76.0), (MINE, 60.0), (STRIP, 86.0)];
    let road = |p: &Vec2| (p.x - ROAD_X).abs() > 24.0;
    for p in scatter(&mut rng, HALF - 40.0, 14, 24.0, &sites, &mut taken).into_iter().filter(road) {
        s.at(MeshId::Butte, p, rng.gen_range(0.0..6.0), white, 16.0, 24.0);
        round_block(&mut s, p, BUTTE_R, 30.0);
    }
    for p in scatter(&mut rng, HALF - 40.0, 5, 20.0, &sites, &mut taken).into_iter().filter(road) {
        s.at(MeshId::RockArch, p, 0.0, white, 6.5, 16.0);
        for x in [-10.0f32, 10.0] {
            s.block(p + Vec2::new(x, 0.0), Vec3::new(5.4, 11.0, 6.0));
        }
    }
    let near = [(Vec2::ZERO, 34.0), (TOWN, 60.0), (MINE, 40.0), (STRIP, 70.0)];
    for p in scatter(&mut rng, HALF - 8.0, 150, 5.0, &near, &mut taken).into_iter().filter(|p| (p.x - ROAD_X).abs() > 9.0) {
        s.solid(MeshId::Boulder, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(2.7, 1.8, 2.7));
    }
    for p in scatter(&mut rng, HALF - 8.0, 230, 4.0, &near, &mut taken).into_iter().filter(|p| (p.x - ROAD_X).abs() > 8.0) {
        let tint = rng.gen_range(0.86..1.10);
        s.at(MeshId::Saguaro, p, rng.gen_range(0.0..6.0), [tint; 3], 2.9, 3.4);
        s.block(p, Vec3::new(0.8, 5.0, 0.8));
    }

    // Ghost town along a street that leaves the highway
    let t = TOWN;
    let mut rooms = Vec::new();
    for (x, z, q, large, kind) in [
        (-14.0, -14.0, 0, false, RoomKind::Home), (0.0, -15.0, 0, true, RoomKind::Home), (18.0, -14.0, 0, false, RoomKind::Infirmary),
        (32.0, -14.0, 0, false, RoomKind::Home), (-10.0, 14.0, 2, true, RoomKind::Armory), (9.0, 13.0, 2, false, RoomKind::Home),
        (23.0, 14.0, 2, true, RoomKind::Quarters), (44.0, 2.0, 3, false, RoomKind::Home),
    ] {
        rooms.push(room(t + Vec2::new(x, z), q, Style::Adobe, large, kind));
    }
    let gas = t + Vec2::new(-22.0, 34.0);
    s.at(MeshId::GasStation, gas, QUARTER, white, 2.4, 7.0);
    for z in [-3.6f32, 3.6] {
        s.block(gas + Vec2::new(0.0, z), Vec3::new(1.2, 4.6, 1.0));
    }
    for (p, mesh, h, r) in [(t + Vec2::new(36.0, 34.0), MeshId::WaterTower, 12.9, 4.6), (Vec2::new(-52.0, -44.0), MeshId::WaterTower, 12.9, 4.6), (t + Vec2::new(52.0, -30.0), MeshId::Windmill, 10.2, 2.4), (MINE + Vec2::new(34.0, 30.0), MeshId::Windmill, 10.2, 2.4)] {
        s.at(mesh, p, 0.0, white, h * 0.5, h * 0.62);
        s.block(p, Vec3::new(r, h, r));
    }
    for (x, z, yaw, mesh, size) in [
        (-2.0, 3.6, QUARTER, MeshId::Pickup, Vec3::new(2.1, 1.6, 5.4)), (12.0, -3.4, -QUARTER, MeshId::Sedan, Vec3::new(2.0, 1.5, 4.7)),
        (-20.0, 28.0, 0.0, MeshId::Sedan, Vec3::new(2.0, 1.5, 4.7)), (30.0, 3.4, QUARTER, MeshId::Bus, Vec3::new(3.0, 3.2, 12.6)),
    ] {
        s.vehicle(mesh, t + Vec2::new(x, z), yaw, [0.92, 0.84, 0.74], size);
    }
    for (x, z) in [(-6.0, -6.5), (7.5, 6.4), (27.0, -6.6), (40.0, 9.0)] {
        s.solid(MeshId::Barrel, t + Vec2::new(x, z), 0.0, [0.9, 0.6, 0.4], Vec3::new(0.7, 1.0, 0.7));
        s.solid(MeshId::Crate, t + Vec2::new(x + 1.6, z), 0.0, [0.95, 0.85, 0.7], Vec3::new(1.4, 1.2, 1.4));
    }

    // Mine: tanks, spoil heaps and the shed of the crew
    let m = MINE;
    rooms.push(room(m + Vec2::new(-6.0, -20.0), 0, Style::Army, true, RoomKind::Quarters));
    rooms.push(room(m + Vec2::new(18.0, -18.0), 0, Style::Army, false, RoomKind::Infirmary));
    for (x, z) in [(-24.0, 6.0), (-24.0, 18.0)] {
        s.solid(MeshId::StorageTank, m + Vec2::new(x, z), 0.0, [1.0, 0.86, 0.72], Vec3::new(9.4, 8.5, 9.4));
    }
    for (x, z, yaw, n) in [(6.0, 14.0, 0.0, 2), (14.0, 18.0, QUARTER, 1), (0.0, 26.0, 0.0, 1)] {
        s.container(m + Vec2::new(x, z), yaw, [0.95, 0.60, 0.36], n);
    }
    s.vehicle(MeshId::CargoTruck, m + Vec2::new(8.0, 2.0), 0.3, [1.0, 0.9, 0.75], Vec3::new(2.6, 3.0, 8.2));

    // Air strip: a pad, fuel and a control tower
    let a = STRIP;
    s.at(MeshId::LandingPad, a, 0.0, white, 0.0, 11.5);
    s.at(MeshId::LandingPad, a + Vec2::new(34.0, 0.0), 0.0, white, 0.0, 11.5);
    s.solid(MeshId::GuardTower, a + Vec2::new(17.0, -20.0), 0.0, white, Vec3::new(3.6, 6.0, 3.6));
    s.solid(MeshId::Habitat, a + Vec2::new(-4.0, -28.0), 0.0, [1.0, 0.92, 0.80], Vec3::new(12.0, 4.2, 7.0));
    s.solid(MeshId::StorageTank, a + Vec2::new(52.0, -20.0), 0.0, white, Vec3::new(9.4, 8.5, 9.4));
    rooms.push(room(a + Vec2::new(34.0, -28.0), 0, Style::Army, true, RoomKind::Armory));
    s.vehicle(MeshId::Humvee, a + Vec2::new(17.0, 14.0), 0.0, [1.0, 0.94, 0.82], Vec3::new(2.4, 2.0, 5.2));

    // Camp: supplies around the place where the squad starts
    for (x, z, yaw, tint) in [(-26.0, -4.0, QUARTER, [0.60, 0.66, 0.46]), (27.0, -6.0, QUARTER, [0.85, 0.72, 0.50])] {
        s.container(Vec2::new(x, z), yaw, tint, 1);
    }
    for (x, z) in [(-8.0, -6.0), (9.0, -5.0), (20.0, 8.0)] {
        s.solid(MeshId::Crate, Vec2::new(x, z), 0.0, [0.95, 0.9, 0.78], Vec3::new(1.4, 1.2, 1.4));
        s.solid(MeshId::Barrel, Vec2::new(x + 1.5, z + 0.4), 0.0, [0.7, 0.75, 0.5], Vec3::new(0.7, 1.0, 0.7));
    }
    s.vehicle(MeshId::Humvee, Vec2::new(-18.0, 10.0), 0.0, [1.0, 0.94, 0.82], Vec3::new(2.4, 2.0, 5.2));
    s.vehicle(MeshId::CargoTruck, Vec2::new(24.0, 14.0), 0.0, [1.0, 0.94, 0.82], Vec3::new(2.6, 3.0, 8.2));

    let mut world = World::finalize(s.props, HALF, MapId::Desert, [1.0; 4]);
    world.built.furnish_map(&rooms);
    world
}

/// Plan of the hive, a cell every 8 m, seen from above with the colony at the top. Letters mark the
/// nests, `Q` the chamber of the queen and `M` the two mouths.
const PLAN: [&[u8; 25]; 25] = [
    b"############M############",
    b"############.############",
    b"#####....###.###.....####",
    b"####......##.##.......###",
    b"####.a.............b..###",
    b"####......##.##.......###",
    b"#####....###.###.....####",
    b"######.#####.#####.######",
    b"######.#####.#####.######",
    b"##.......###.###.......##",
    b"##.......###.###.......##",
    b"##..c.................d.M",
    b"##.......###.###.......##",
    b"##.......###.###.......##",
    b"#####.######.######.#####",
    b"#####.######.######.#####",
    b"###........#.#........###",
    b"##..........e..........##",
    b"##..f................g.##",
    b"##.........#.#.........##",
    b"###.......##.##.......###",
    b"######.####...####.######",
    b"######.###.....###.######",
    b"######......Q......######",
    b"#########################",
];
const MIDDLE: f32 = 12.0;

fn cell_at(row: usize, col: usize) -> Vec2 {
    HIVE + (Vec2::new(col as f32, row as f32) - MIDDLE) * CELL
}

/// Open cell of the hive at `p`, as (row, column).
pub fn hive_cell(p: Vec2) -> Option<(usize, usize)> {
    let c = ((p - HIVE) / CELL + MIDDLE).round();
    if c.cmplt(Vec2::ZERO).any() || c.cmpgt(Vec2::splat(24.0)).any() {
        return None;
    }
    let (row, col) = (c.y as usize, c.x as usize);
    (PLAN[row][col] != b'#').then_some((row, col))
}

/// Middle of the cell marked with `mark`.
pub fn hive_mark(mark: u8) -> Vec2 {
    let spot = (0..25).flat_map(|r| (0..25).map(move |c| (r, c))).find(|&(r, c)| PLAN[r][c] == mark);
    spot.map_or(HIVE, |(r, c)| cell_at(r, c))
}

fn terraformation() -> World {
    let mut rng = StdRng::seed_from_u64(0x7E22_A426);
    let mut s = Set::with_capacity(1500);
    let white = [1.0; 3];

    // The hive: walls that touch a gallery, and the crust around them
    for row in 0..25i32 {
        for col in 0..25i32 {
            let p = cell_at(row as usize, col as usize);
            let turn = rng.gen_range(0..4) as f32 * QUARTER;
            if PLAN[row as usize][col as usize] != b'#' {
                s.at(MeshId::HiveRoof, p, turn, white, HIVE_WALL + 0.6, 6.2);
                continue;
            }
            let open = |r: i32, c: i32| (0..25).contains(&r) && (0..25).contains(&c) && PLAN[r as usize][c as usize] != b'#';
            let skin = (-1..=1).any(|r| (-1..=1).any(|c| open(row + r, col + c)));
            if skin || Vec2::new(col as f32 - MIDDLE, row as f32 - MIDDLE).length() < 11.0 {
                s.at(MeshId::HiveBlock, p, turn, white, 2.8, 6.8);
                s.block(p, Vec3::new(CELL, HIVE_WALL + 0.3, CELL));
            }
        }
    }
    s.at(MeshId::HiveMouth, cell_at(0, 12) - Vec2::new(0.0, 4.0), 0.0, white, 3.6, 8.5);
    s.at(MeshId::HiveMouth, cell_at(11, 24) + Vec2::new(4.0, 0.0), QUARTER, white, 3.6, 8.5);
    for _ in 0..70 {
        // Eggs in the chambers, against the walls
        let (row, col) = (rng.gen_range(1..24usize), rng.gen_range(1..24usize));
        let walls = PLAN[row][col - 1] == b'#' || PLAN[row][col + 1] == b'#';
        if PLAN[row][col] == b'.' && walls && col != 12 {
            let side = if PLAN[row][col - 1] == b'#' { -1.0 } else { 1.0 };
            let p = cell_at(row, col) + Vec2::new(side * 2.7, rng.gen_range(-2.8..2.8));
            s.solid(MeshId::AlienEgg, p, 0.0, white, Vec3::new(1.6, 1.0, 1.6));
        }
    }

    // Big ship: its legs and its hold are one obstacle, open under the ramp
    s.block(LANDING + Vec2::new(0.0, -4.0), Vec3::new(17.0, 16.0, 40.0));
    for x in [-11.5f32, 11.5] {
        s.block(LANDING + Vec2::new(x, -2.0), Vec3::new(9.0, 9.0, 24.0));
    }

    // Colony
    let c = COLONY;
    let mut rooms = Vec::new();
    for (x, z, q, large, kind) in [
        (-16.0, 22.0, 2, true, RoomKind::Lab), (16.0, 22.0, 2, true, RoomKind::Quarters), (-16.0, -4.0, 0, true, RoomKind::Infirmary),
        (16.0, -4.0, 0, false, RoomKind::Lab), (32.0, -4.0, 0, false, RoomKind::Armory), (-36.0, -4.0, 0, false, RoomKind::Quarters),
    ] {
        rooms.push(room(c + Vec2::new(x, z), q, Style::Colony, large, kind));
    }
    for (x, z) in [(-44.0, 30.0), (46.0, 32.0), (0.0, -42.0)] {
        let p = c + Vec2::new(x, z);
        s.at(MeshId::Dome, p, 0.0, white, 4.0, 11.5);
        round_block(&mut s, p, 10.6, 8.0);
    }
    for (x, z, yaw) in [(-32.0, -34.0, 0.0), (32.0, -34.0, 0.0), (52.0, 4.0, QUARTER), (-56.0, 4.0, QUARTER)] {
        s.solid(MeshId::Habitat, c + Vec2::new(x, z), yaw, white, Vec3::new(12.0, 4.2, 7.0));
    }
    s.solid(MeshId::CommShelter, c + Vec2::new(0.0, 30.0), 0.0, white, Vec3::new(2.5, 3.0, 5.2));
    for (x, z, yaw, tint, n) in [(-34.0, 14.0, 0.0, [0.95, 0.55, 0.25], 2), (36.0, 14.0, QUARTER, [0.55, 0.75, 0.9], 1), (-14.0, -24.0, 0.0, [0.9, 0.9, 0.9], 1), (18.0, -26.0, 0.0, [0.95, 0.55, 0.25], 2)] {
        s.container(c + Vec2::new(x, z), yaw, tint, n);
    }
    for k in 0..10 {
        let p = c + Vec2::new(-45.0 + k as f32 * 10.0, if k % 2 == 0 { 6.2 } else { 12.0 });
        s.at(MeshId::StreetLamp, p, if k % 2 == 0 { 0.0 } else { HALF_TURN }, white, 3.0, 4.5);
        s.block(p, Vec3::new(0.3, 5.0, 0.3));
    }

    // Refinery
    let r = REFINERY;
    for (x, z) in [(-36.0, -18.0), (-36.0, -5.0), (-36.0, 8.0), (-22.0, -18.0), (38.0, 26.0), (38.0, 39.0)] {
        s.solid(MeshId::StorageTank, r + Vec2::new(x, z), 0.0, white, Vec3::new(9.4, 8.5, 9.4));
    }
    for (x, z, yaw) in [(6.0, -26.0, 0.0), (16.0, -26.0, 1.2), (26.0, -26.0, 2.4), (6.0, 24.0, 4.0), (-12.0, 30.0, 5.0)] {
        s.at(MeshId::Column, r + Vec2::new(x, z), yaw, white, 11.5, 13.0);
        s.block(r + Vec2::new(x, z), Vec3::new(4.4, 20.0, 4.4));
    }
    for (x, z) in [(52.0, -40.0), (-54.0, 34.0)] {
        s.at(MeshId::Flare, r + Vec2::new(x, z), 0.0, white, 14.0, 16.0);
        s.block(r + Vec2::new(x, z), Vec3::new(1.2, 20.0, 1.2));
    }
    for (x, z, yaw) in [(-18.0, -4.0, 0.0), (-6.0, -4.0, 0.0), (6.0, -4.0, 0.0), (18.0, -4.0, 0.0), (28.0, 8.0, QUARTER), (28.0, 20.0, QUARTER), (-18.0, 12.0, QUARTER)] {
        let p = r + Vec2::new(x, z);
        s.at(MeshId::PipeRack, p, yaw, white, 2.6, 7.2);
        for along in [-5.6f32, 5.6] {
            for side in [-1.25f32, 1.25] {
                s.block(p + if yaw == 0.0 { Vec2::new(along, side) } else { Vec2::new(side, along) }, Vec3::new(0.4, 5.0, 0.4));
            }
        }
    }
    rooms.push(room(r + Vec2::new(0.0, 42.0), 2, Style::Colony, true, RoomKind::Quarters));
    rooms.push(room(r + Vec2::new(40.0, -8.0), 3, Style::Colony, false, RoomKind::Armory));
    for (x, z, yaw, tint, n) in [(-34.0, 24.0, 0.0, [0.95, 0.55, 0.25], 2), (14.0, 10.0, 0.0, [0.55, 0.75, 0.9], 1), (-4.0, 12.0, QUARTER, [0.9; 3], 1)] {
        s.container(r + Vec2::new(x, z), yaw, tint, n);
    }

    // Wilderness
    let mut taken = Vec::new();
    let sites = [(LANDING, 78.0), (COLONY, 74.0), (REFINERY, 72.0), (HIVE, 122.0)];
    for p in scatter(&mut rng, planet::HALF - 8.0, 300, 7.0, &sites, &mut taken) {
        let (tint, size) = (rng.gen_range(0.85..1.12), rng.gen_range(0.8..1.7f32));
        s.at(MeshId::CapTree, p, rng.gen_range(0.0..6.0), [tint; 3], 3.2 * size, 4.0 * size);
        s.stretch(size);
        s.block(p, Vec3::new(1.0 * size, 6.0 * size, 1.0 * size));
    }
    for p in scatter(&mut rng, planet::HALF - 8.0, 130, 6.0, &sites, &mut taken) {
        s.solid(MeshId::Crystal, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(2.1, 2.4, 2.1));
    }
    for p in scatter(&mut rng, planet::HALF - 8.0, 110, 6.0, &sites, &mut taken) {
        s.solid(MeshId::Boulder, p, rng.gen_range(0..4) as f32 * QUARTER, [0.50, 0.52, 0.60], Vec3::new(2.7, 1.8, 2.7));
    }
    for k in 0..26 {
        let p = HIVE + Vec2::from_angle(k as f32 * 0.242 + rng.gen_range(-0.05..0.05)) * rng.gen_range(116.0..134.0);
        if (p.x - HIVE.x).abs() > 12.0 {
            s.solid(MeshId::AlienHiveSpire, p, rng.gen_range(0..4) as f32 * QUARTER, white, Vec3::new(2.0, 6.0, 2.0));
        }
    }

    let mut world = World::finalize(s.props, planet::HALF, MapId::Terraformation, [1.0; 4]);
    world.built.furnish_map(&rooms);
    let light = |p: Vec2, y: f32, color, radius, intensity| SpillLight { pos: Vec3::new(p.x, terrain_height(p.x, p.y) + y, p.y), color, radius, intensity };
    let cold = [0.70, 0.88, 1.0];
    for k in 0..5 {
        world.spill_lights.push(light(c + Vec2::new(-40.0 + k as f32 * 20.0, 9.0), 4.6, cold, 15.0, 1.6));
    }
    for (x, z) in [(-20.0, 4.0), (10.0, 2.0), (4.0, 36.0), (34.0, -2.0)] {
        world.spill_lights.push(light(r + Vec2::new(x, z), 5.0, [1.0, 0.68, 0.36], 16.0, 1.8));
    }
    world.spill_lights.push(light(LANDING + Vec2::new(0.0, 22.0), 5.0, cold, 18.0, 1.8));
    // Embers in the galleries
    for (row, col) in [(1, 12), (4, 6), (4, 12), (4, 19), (8, 12), (11, 4), (11, 12), (11, 21), (15, 12), (18, 5), (17, 12), (18, 20), (23, 9), (23, 15), (22, 12)] {
        world.spill_lights.push(light(cell_at(row, col), 3.4, [1.0, 0.42, 0.14], 14.0, 2.4));
    }
    world
}

/// Around the foot of the ramp of the big ship.
pub fn ramp_foot() -> Vec2 {
    LANDING + turn(Vec2::new(0.0, 27.5), 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    #[test]
    fn every_nest_can_be_reached_from_both_mouths() {
        set_ground_profile(GroundProfile::Planet);
        let world = World::generate(MapId::Terraformation);
        let mut nav = Nav::new(&world);
        let outside = hive_mark(b'M') - Vec2::new(0.0, 14.0);
        assert!(!nav.is_blocked(outside) && !world.in_hive(outside));
        let nests: Vec<Vec2> = b"abcdefgQ".iter().map(|&m| hive_mark(m)).collect();
        for n in &nests {
            assert!(world.in_hive(*n) && !nav.is_blocked(*n), "nest at {n} is inside a wall");
        }
        let sites = [COLONY + Vec2::new(0.0, 9.0), REFINERY + Vec2::new(-6.0, 4.0), ramp_foot(), HIVE + Vec2::new(125.0, -8.0)];
        assert_eq!(nav.cut_off(nests.iter().copied().chain(sites), outside), 0);
    }

    #[test]
    fn a_long_walk_across_the_open_maps_gets_there() {
        for (map, profile, from, goal) in [
            (MapId::Terraformation, GroundProfile::Planet, ramp_foot(), HIVE - Vec2::new(0.0, 112.0)),
            (MapId::Desert, GroundProfile::Desert, CAMP, desert::TOWN + Vec2::new(8.0, 0.0)),
            (MapId::Desert, GroundProfile::Desert, Vec2::new(-400.0, -20.0), CAMP),
        ] {
            set_ground_profile(profile);
            let world = World::generate(map);
            let mut nav = Nav::new(&world);
            let mut p = from;
            for _ in 0..4200 {
                nav.begin_frame();
                p = world.resolve_circle(p + nav.steer(p, goal) * 0.15, 0.42);
            }
            assert!(p.distance(goal) < 2.0, "{map:?} from {from} to {goal}: stuck at {p}");
        }
    }

    #[test]
    fn the_undergrowth_is_the_same_when_one_comes_back() {
        set_ground_profile(GroundProfile::Desert);
        let world = World::generate(MapId::Desert);
        let mut open = Open::new(MapId::Desert);
        let mut visit = |x: f32| {
            for _ in 0..RING * RING {
                open.stream(Vec3::new(x, 2.0, 40.0), |p| world.resolve_circle(p, 0.5) != p);
            }
            let chunk = open.chunks.iter().find(|c| c.key == ((x / CHUNK).floor() as i32, 0)).expect("chunk under the camera");
            chunk.plants.iter().map(|p| p.1.translation()).collect::<Vec<_>>()
        };
        let first = visit(-200.0);
        assert!(first.len() > 10);
        visit(300.0);
        assert_eq!(first, visit(-200.0));
    }
}
