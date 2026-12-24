use super::*;
use std::sync::OnceLock;

/// Largest uninterrupted wall facing each street. Store the actual panels rather
/// than assuming that the distant mesh encloses its collision box.
#[derive(Clone, Copy, Default)]
pub struct Wall {
    pub center: Vec3,
    pub half: Vec3,
}

pub const NORMALS: [Vec3; 4] = [Vec3::Z, Vec3::X, Vec3::NEG_Z, Vec3::NEG_X];
static WALLS: [OnceLock<[Wall; 4]>; MODELS.len() * 2] = [const { OnceLock::new() }; MODELS.len() * 2];

// The office lobby has a continuous back behind the columns and the panes. Gable::build
// draws one continuous rectangle per side up to the eaves.
fn front_walls(size: Vec3, height: f32, recess: f32) -> [Wall; 4] {
    let half = size.with_y(height) * 0.5;
    let center = Vec3::new(0.0, half.y, -half.z);
    NORMALS.map(|n| Wall {
        center: center + n * (half - Vec3::splat(recess)),
        half: half * (Vec3::ONE - n.abs()),
    })
}

pub fn walls(model: usize, level: u8) -> Option<&'static [Wall; 4]> {
    static LOBBY: LazyLock<[Wall; 4]> = LazyLock::new(|| front_walls(downtown::OFFICE, 6.5, downtown::LOBBY_BACK));
    static HOUSE: LazyLock<[Wall; 4]> = LazyLock::new(|| front_walls(bigcity::HOUSE, 5.7, 0.0));
    static WAREHOUSE: LazyLock<[Wall; 4]> = LazyLock::new(|| front_walls(bigcity::WAREHOUSE, 8.2, 0.0));
    match (MODELS[model].mesh, level) {
        (MeshId::OfficeRibs, 0) => return Some(&LOBBY),
        (MeshId::House | MeshId::HouseGable, 1 | 2) => return Some(&HOUSE),
        (MeshId::Warehouse, 1 | 2) => return Some(&WAREHOUSE),
        _ => {}
    }
    let index = at_level(model, level).0.checked_sub(MeshId::ALL_COUNT)?;
    WALLS.get(index)?.get()
}

// far::simplify writes four vertices per rectangular panel, in winding order.
// These derived meshes use MeshKind::Full, so the engine leaves the panels intact.
fn street_walls(mesh: &MeshData) -> [Wall; 4] {
    let mut walls = [Wall::default(); 4];
    let mut areas = [0.0; 4];
    for quad in mesh.vertices.chunks_exact(4) {
        let [a, b, c, d] = [0, 1, 2, 3].map(|i| Vec3::from(quad[i].position));
        let area = (b - a).cross(d - a);
        for (i, n) in NORMALS.iter().enumerate() {
            let size = area.dot(*n);
            if size > areas[i] {
                walls[i] = Wall { center: (a + c) * 0.5, half: (a - c).abs() * 0.5 };
                areas[i] = size;
            }
        }
    }
    walls
}

pub(super) fn record(k: usize, mesh: &MeshData) {
    WALLS[k].get_or_init(|| street_walls(mesh));
}
