//! Meshes of BIG CITY that are made from others: the ground of each kind of block and the distant
//! versions of its buildings. They go after `MeshId` in the list of the renderer.

use std::sync::LazyLock;

use glam::Vec3;
use wiel_engine::mesh::{MeshKind, MeshTraits};
use wiel_engine::types::{MeshData, MeshIndex};

use super::bigcity::{self, Tile, BLOCKS, RING};
use super::viaduct::{self, Part};
use super::{checkpoint, city, civic, downtown, far, props};
use crate::game::ids::MeshId;

/// A model that is seen from far away. `size` is its solid box; `front` says that it goes back from
/// the plane z = 0 instead of standing around the origin.
pub struct Model {
    pub mesh: MeshId,
    pub size: Vec3,
    pub front: bool,
}

const fn m(mesh: MeshId, size: Vec3, front: bool) -> Model {
    Model { mesh, size, front }
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub static MODELS: [Model; 33] = [
    m(MeshId::Tenement, downtown::TENEMENT, true),
    m(MeshId::Brownstone, downtown::BROWNSTONE, true),
    m(MeshId::Masonry, downtown::MASONRY, true),
    m(MeshId::OfficeRibs, downtown::OFFICE, true),
    m(MeshId::AdBlock, downtown::AD_BLOCK, true),
    m(MeshId::Exchange, downtown::EXCHANGE, true),
    m(MeshId::SkylineDeco, downtown::DECO, false),
    m(MeshId::SkylineSlab, downtown::TOWER_SLAB, false),
    m(MeshId::TowerTall, city::TOWER_TALL, false),
    m(MeshId::Podium, bigcity::PODIUM, false),
    m(MeshId::TowerGlass, city::TOWER_GLASS, false),
    m(MeshId::TowerCrane, v(2.6, 72.0, 2.6), false),
    m(MeshId::House, bigcity::HOUSE, true),
    m(MeshId::HouseGable, bigcity::HOUSE, true),
    m(MeshId::CornerShop, bigcity::CORNER, true),
    m(MeshId::Warehouse, bigcity::WAREHOUSE, true),
    m(MeshId::Container, v(6.1, 2.6, 2.44), false),
    m(MeshId::StorageTank, v(11.0, 8.8, 11.0), false),
    m(MeshId::Gantry, v(17.0, 30.0, 13.0), false),
    m(MeshId::CargoShip, v(97.0, 22.0, 16.0), false),
    m(MeshId::GuardTower, v(3.6, 6.0, 3.6), false),
    m(MeshId::StreetTree, v(0.6, 6.5, 0.6), false),
    m(MeshId::Tree, v(0.45, 6.6, 0.45), false),
    m(MeshId::CityBarracks, civic::BARRACKS.size, true),
    m(MeshId::GateWall, checkpoint::WALL, false),
    m(MeshId::CityPolice, civic::POLICE.size, true),
    m(MeshId::CityHospital, civic::HOSPITAL.size, true),
    m(MeshId::CityMall, civic::MALL.size, true),
    m(MeshId::ViaductSpan, Part::Span.size(), false),
    m(MeshId::ViaductJoin, Part::Join.size(), false),
    m(MeshId::ViaductRise, Part::Rise.size(), false),
    m(MeshId::ViaductFoot, Part::Foot.size(), false),
    m(MeshId::ViaductRamp, Part::Ramp.size(), false),
];

/// Position of `mesh` in `MODELS`.
pub fn model(mesh: MeshId) -> usize {
    MODELS.iter().position(|m| m.mesh == mesh).unwrap_or_else(|| panic!("{mesh:?} has no distant version"))
}

/// The towers are plain already: they stay as they are until they are part of the skyline.
pub fn is_plain(model: usize) -> bool {
    matches!(MODELS[model].mesh, MeshId::SkylineDeco | MeshId::SkylineSlab | MeshId::TowerTall | MeshId::TowerGlass)
}

/// Mesh of a model at a level: 0 is the model itself.
pub fn at_level(model: usize, level: u8) -> MeshIndex {
    match level {
        1 if is_plain(model) => MODELS[model].mesh.into(),
        0 => MODELS[model].mesh.into(),
        l => MeshIndex(MeshId::ALL_COUNT + model * 2 + l as usize - 1),
    }
}

static TILES: LazyLock<Vec<Tile>> = LazyLock::new(|| {
    let mut list = Vec::new();
    for iz in -RING..BLOCKS {
        for ix in -RING..BLOCKS + RING {
            let t = Tile::of(ix, iz);
            if !list.contains(&t) {
                list.push(t);
            }
        }
    }
    list
});

/// Position of the ground of a block among the tiles.
pub fn tile(ix: i32, iz: i32) -> usize {
    let t = Tile::of(ix, iz);
    TILES.iter().position(|q| *q == t).expect("every block has its tile")
}

pub fn ground(tile: usize, far: bool) -> MeshIndex {
    MeshIndex(MeshId::ALL_COUNT + MODELS.len() * 2 + tile * 2 + far as usize)
}

pub fn count() -> usize {
    (MODELS.len() + TILES.len()) * 2
}

#[cfg(feature = "cpu-assist")]
mod panels;
#[cfg(feature = "cpu-assist")]
pub use panels::{walls, NORMALS};

pub fn build(k: usize) -> MeshData {
    let (item, second) = (k / 2, k % 2 == 1);
    if item >= MODELS.len() {
        return bigcity::ground(TILES[item - MODELS.len()], second);
    }
    // Their first version is never drawn: only its place is kept.
    let second = second || is_plain(item);
    match MODELS[item].mesh {
        // Leaves and a thin lattice are not walls.
        MeshId::StreetTree => bigcity::street_tree(1 + second as u8),
        MeshId::Tree => props::conifer(1),
        MeshId::ViaductSpan => viaduct::build(Part::Span, 1 + second as u8),
        MeshId::ViaductJoin => viaduct::build(Part::Join, 1 + second as u8),
        MeshId::ViaductRise => viaduct::build(Part::Rise, 1 + second as u8),
        MeshId::ViaductFoot => viaduct::build(Part::Foot, 1 + second as u8),
        MeshId::ViaductRamp => viaduct::build(Part::Ramp, 1 + second as u8),
        // Neither is a sloped roof.
        MeshId::House => bigcity::house_far(0, second),
        MeshId::HouseGable => bigcity::house_far(1, second),
        MeshId::Warehouse => bigcity::warehouse_far(second),
        MeshId::GuardTower => far::simplify(&checkpoint::guard_tower(), far::LEVELS[second as usize]),
        mesh => {
            let data = far::simplify(&super::build(mesh as usize), far::LEVELS[second as usize]);
            #[cfg(feature = "cpu-assist")]
            if matches!(mesh, MeshId::Tenement | MeshId::Brownstone | MeshId::Masonry | MeshId::OfficeRibs
                | MeshId::AdBlock | MeshId::Exchange | MeshId::Podium | MeshId::CornerShop
                | MeshId::SkylineDeco | MeshId::SkylineSlab | MeshId::TowerTall | MeshId::TowerGlass)
            {
                panels::record(k, &data);
            }
            data
        }
    }
}

pub fn traits(k: usize) -> MeshTraits {
    MeshTraits { kind: MeshKind::Full, organic: false, casts_shadow: k < MODELS.len() * 2, water: false, shadow_mesh: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "cpu-assist")]
    fn check_walls(model: usize, level: u8, mesh: &MeshData, traits: MeshTraits) {
        let Some(panels) = walls(model, level) else { return };
        assert_eq!(traits.kind, MeshKind::Full);
        assert!(!traits.water);
        for (wall, normal) in panels.iter().zip(NORMALS) {
            if wall.half == Vec3::ZERO {
                continue;
            }
            let x = Vec3::Y.cross(normal) * wall.half;
            let y = Vec3::Y * wall.half;
            let corners = [-x - y, x - y, x + y, -x + y].map(|p| p + wall.center);
            let mut found = [false; 2];
            for t in mesh.indices.chunks_exact(3) {
                let tri = [0, 1, 2].map(|i| Vec3::from(mesh.vertices[t[i] as usize].position));
                if (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot(normal) <= 0.0 {
                    continue;
                }
                for (i, ids) in [[0, 1, 2], [0, 2, 3]].iter().enumerate() {
                    found[i] |= ids.iter().all(|&j| tri.iter().any(|p| p.distance(corners[j]) < 0.001));
                }
            }
            assert!(found[0] && found[1], "{:?} level {level} face {normal}", MODELS[model].mesh);
        }
    }

    #[test]
    fn distant_versions_are_light_and_keep_the_size() {
        let made = wiel_engine::mesh::build_parallel(MODELS.len() * 2, build);
        for (k, m) in MODELS.iter().enumerate() {
            let bounds = |d: &MeshData| d.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)));
            let full = super::super::build(m.mesh as usize);
            #[cfg(feature = "cpu-assist")]
            check_walls(k, 0, &full, super::super::traits(m.mesh as usize));
            let (lo, hi) = bounds(&full);
            for level in 1..=2 {
                let d = &made[k * 2 + level - 1];
                #[cfg(feature = "cpu-assist")]
                check_walls(k, level as u8, d, traits(k * 2 + level - 1));
                let (a, b) = bounds(d);
                let tris = d.indices.len() / 3;
                println!("{:?} level {level}: {} -> {tris} tris", m.mesh, full.indices.len() / 3);
                assert!(tris > 0 && tris <= [1500, 420][level - 1], "{:?}: {tris}", m.mesh);
                // Masts and poles may go, walls may not
                let slack = if matches!(m.mesh, MeshId::StreetTree | MeshId::Tree) { 1.5 } else { 2.5 };
                let (dx, dz) = ((lo.x - a.x).abs().max((hi.x - b.x).abs()), (lo.z - a.z).abs().max((hi.z - b.z).abs()));
                if !matches!(m.mesh, MeshId::TowerCrane | MeshId::Gantry) {
                    assert!(dx < slack && dz < slack + 1.0, "{:?} level {level}: {a} {b} against {lo} {hi}", m.mesh);
                }
            }
        }
    }

    #[test]
    fn tiles_cover_a_block_and_stay_few() {
        println!("{} tiles", TILES.len());
        assert!(TILES.len() < 110);
        for t in 0..TILES.len() {
            let t0 = t;
            for far in [false, true] {
                let d = build((MODELS.len() + t) * 2 + far as usize);
                println!("{:?} far {far}: {} tris", TILES[t], d.indices.len() / 3);
                let up: f32 = d.indices.chunks_exact(3).map(|t| {
                    let p = [0, 1, 2].map(|k| Vec3::from(d.vertices[t[k] as usize].position));
                    let slope = TILES[t0].floor == bigcity::District::Beach;
                    let paint = p.iter().all(|p| p.y > bigcity::CURB_H + 1e-3) || p.iter().all(|p| (0.005..0.05).contains(&p.y));
                    if slope && !paint || p.iter().all(|p| (p.y - bigcity::CURB_H).abs() < 1e-3 || p.y == 0.0) { (p[1] - p[0]).cross(p[2] - p[0]).y * 0.5 } else { 0.0 }
                }).sum();
                assert!((up - 64.0 * 64.0).abs() < 1.0, "{:?}: {up} m2", TILES[t]);
            }
        }
    }
}
