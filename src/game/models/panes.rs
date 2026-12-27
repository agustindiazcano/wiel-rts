//! Windows with a room behind them. The engine draws the room in the shader (`Vertex::room_part`),
//! so it costs no triangles. A model marks its glass with the part `PANE` while it is built, and
//! `furnish` gives every pane a place in a room of its own. Engines that do not know about rooms
//! draw the same glass flat.

use glam::Vec3;
use wiel_engine::mesh::builder::hash2;
use wiel_engine::types::{MeshData, Vertex, MAT_GLOW};

/// Part of the four vertices of a pane until `furnish` replaces it.
pub const PANE: i8 = -1;
/// Size of a room of the engine, and the widest pane that shows a single one.
const ROOM: (f32, f32) = (4.0, 3.0);
pub const WIDEST: f32 = 5.2;

/// Code of a corner, from the bottom left seen from outside. Same as `Vertex::room_part`.
fn corner(x: f32, y: f32) -> i8 {
    let (column, row) = ((x * 2.0).round().clamp(0.0, 8.0) as i8, (y * 4.0).round().clamp(0.0, 12.0) as i8);
    -(1 + row * 9 + column)
}

/// Where a pane starts and ends in a room of size `most`: its own size if it fits, else all of it.
fn fit(size: f32, most: f32, from: f32) -> (f32, f32) {
    if size >= most { (0.0, most) } else { (from.min(most - size), from.min(most - size) + size) }
}

fn place(quad: &mut [Vertex]) {
    let at = |v: &Vertex| Vec3::from(v.position);
    let n = Vec3::new(quad[0].normal[0] as f32, 0.0, quad[0].normal[2] as f32);
    let right = Vec3::Y.cross(n).normalize_or(Vec3::X);
    let (lo, hi) = quad.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), v| (a.min(at(v)), b.max(at(v))));
    let (left, end) = quad.iter().map(|v| at(v).dot(right)).fold((f32::MAX, f32::MIN), |(a, b), u| (a.min(u), b.max(u)));
    let mid = (lo + hi) * 5.0;
    let h = |k: i32| hash2((mid.x as i32).wrapping_mul(31) + mid.z as i32 + k * 977, mid.y as i32 * 7 + k);
    let x = fit(end - left, ROOM.0, (ROOM.0 - (end - left)).max(0.0) * (0.25 + 0.5 * h(0)));
    let y = fit(hi.y - lo.y, ROOM.1, 0.85);
    let tint = [h(1), h(2), h(3)].map(|k| (k * 3.99) as u8);
    for v in quad {
        let (u, w) = ((at(v).dot(right) - left) / (end - left).max(1e-3), (v.position[1] - lo.y) / (hi.y - lo.y).max(1e-3));
        v.normal[3] = corner(x.0 + (x.1 - x.0) * u, y.0 + (y.1 - y.0) * w);
        // A slightly different color gives each room its own look
        if v.color[3] != MAT_GLOW {
            (0..3).for_each(|c| v.color[c] = v.color[c].saturating_add(tint[c]));
        }
    }
}

/// Gives a room to every pane of a finished mesh.
pub fn furnish(mut mesh: MeshData) -> MeshData {
    let mut k = 0;
    while k + 4 <= mesh.vertices.len() {
        if mesh.vertices[k].normal[3] == PANE {
            debug_assert!(mesh.vertices[k..k + 4].iter().all(|v| v.normal[3] == PANE), "a pane is one quad");
            place(&mut mesh.vertices[k..k + 4]);
            k += 4;
        } else {
            k += 1;
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MeshId;

    #[test]
    fn every_pane_of_the_city_is_upright_and_has_a_room() {
        for id in [MeshId::Tenement, MeshId::Brownstone, MeshId::Masonry, MeshId::OfficeRibs, MeshId::AdBlock, MeshId::SkylineSlab, MeshId::TowerTall, MeshId::TowerGlass, MeshId::Podium, MeshId::House, MeshId::HouseGable, MeshId::CornerShop, MeshId::CityPolice, MeshId::CityHospital, MeshId::CityMall, MeshId::CityBarracks] {
            let mesh = super::super::build(id as usize);
            let panes: Vec<&Vertex> = mesh.vertices.iter().filter(|v| v.normal[3] < 0).collect();
            assert!(panes.len() >= 8 && panes.len() % 4 == 0, "{id:?}: {}", panes.len());
            for q in panes.chunks_exact(4) {
                assert_eq!(q[0].normal[1], 0, "{id:?}: a pane is not upright");
                // Two columns and two rows
                let mut codes: Vec<i8> = q.iter().map(|v| -v.normal[3] - 1).collect();
                codes.sort_unstable();
                codes.dedup();
                assert_eq!(codes.len(), 4, "{id:?}: {codes:?}");
                assert!(codes.iter().all(|c| (0..117).contains(c)));
            }
        }
    }
}
