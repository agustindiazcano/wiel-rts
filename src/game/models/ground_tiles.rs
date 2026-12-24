//! Ground of the maps that are too large for one mesh: square tiles in world coordinates, each with
//! the detail of a small map. They go after `city_meshes` in the list of the renderer.

use glam::Vec2;

use wiel_engine::mesh::builder::Rgb;
use wiel_engine::mesh::grid::grid;
use wiel_engine::mesh::{MeshKind, MeshTraits};
use wiel_engine::types::{MeshData, MeshIndex, MAT_ROCK, MAT_TERRAIN};

use super::{city_meshes, desert, hive_world, planet};
use crate::game::ids::{MapId, MeshId};

struct Ground {
    map: MapId,
    /// Tiles per side and side of each one, in meters.
    tiles: usize,
    side: f32,
    mat: u8,
    height: fn(f32, f32) -> f32,
    paint: fn(f32, f32, f32, glam::Vec3) -> Rgb,
}

const GROUNDS: [Ground; 3] = [
    Ground { map: MapId::Desert, tiles: 2, side: 560.0, mat: MAT_TERRAIN, height: desert::height, paint: desert::paint },
    Ground { map: MapId::Terraformation, tiles: 3, side: 520.0, mat: MAT_ROCK, height: planet::height, paint: planet::paint },
    Ground { map: MapId::HiveWorld, tiles: 4, side: 480.0, mat: MAT_ROCK, height: hive_world::height, paint: hive_world::paint },
];

impl Ground {
    fn center(&self, k: usize) -> Vec2 {
        let at = |i: usize| (i as f32 - (self.tiles as f32 - 1.0) * 0.5) * self.side;
        Vec2::new(at(k % self.tiles), at(k / self.tiles))
    }
}

pub fn count() -> usize {
    GROUNDS.iter().map(|g| g.tiles * g.tiles).sum()
}

fn find(mut k: usize) -> (&'static Ground, usize) {
    for g in &GROUNDS {
        if k < g.tiles * g.tiles {
            return (g, k);
        }
        k -= g.tiles * g.tiles;
    }
    unreachable!("ground tile out of range")
}

pub fn build(k: usize) -> MeshData {
    let (g, k) = find(k);
    let c = g.center(k);
    let mut m = grid(g.side, g.mat, |x, z| (g.height)(x + c.x, z + c.y), |x, y, z, n| (g.paint)(x + c.x, y, z + c.y, n));
    for v in &mut m.vertices {
        v.position[0] += c.x;
        v.position[2] += c.y;
    }
    m
}

pub fn traits() -> MeshTraits {
    MeshTraits { kind: MeshKind::Terrain, casts_shadow: false, ..Default::default() }
}

/// Tiles of the ground of `map` closer than `reach` to `eye`.
pub fn for_each_near(map: MapId, eye: Vec2, reach: f32, mut f: impl FnMut(MeshIndex)) {
    let mut first = MeshId::ALL_COUNT + city_meshes::count() + super::town::count();
    for g in &GROUNDS {
        if g.map == map {
            for k in 0..g.tiles * g.tiles {
                let gap = ((eye - g.center(k)).abs() - g.side * 0.5).max(Vec2::ZERO).length();
                if gap < reach {
                    f(MeshIndex(first + k));
                }
            }
        }
        first += g.tiles * g.tiles;
    }
}
