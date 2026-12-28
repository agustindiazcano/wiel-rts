//! EFFECTS LAB: a flat ground with a square of each material, and the boards that name what is
//! there. The layout is in `world/effects_lab.rs`.

use glam::{Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

use super::lettering::text;

/// Ground side in meters: one square of the mesh per meter.
const SIZE: f32 = 160.0;
/// Half the side of the square of each explosion.
pub const HALF: f32 = 8.0;
/// Where the snow starts, to +Z.
pub const SNOW: f32 = 26.0;
/// Frozen lake: center and radius.
pub const LAKE: (Vec2, f32) = (Vec2::new(20.0, 44.0), 11.0);

/// What an explosion of the lab is made of.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Bay {
    Fuel,
    Charge,
    Earth,
    Sand,
    Snow,
}

/// Center of each explosion, its color on the board and its name.
pub const BAYS: [(Bay, Vec2, Rgb, &str); 5] = [
    (Bay::Fuel, Vec2::new(-33.0, -14.0), [0.62, 0.10, 0.05], "FUEL"),
    (Bay::Charge, Vec2::new(-11.0, -18.0), [0.20, 0.24, 0.28], "CHARGE"),
    (Bay::Earth, Vec2::new(11.0, -18.0), [0.24, 0.13, 0.06], "EARTH"),
    (Bay::Sand, Vec2::new(33.0, -14.0), [0.58, 0.34, 0.12], "SAND"),
    (Bay::Snow, Vec2::new(-14.0, 44.0), [0.10, 0.26, 0.52], "SNOW"),
];
/// Other boards: place and name.
const NAMES: [(Vec2, Rgb, &str); 2] = [(Vec2::new(20.0, 30.0), [0.08, 0.36, 0.48], "ICE"), (Vec2::new(-46.0, 4.0), [0.62, 0.30, 0.04], "FIRE")];

fn bay_at(x: f32, z: f32) -> Option<Bay> {
    BAYS.iter().find(|b| (x - b.1.x).abs().max((z - b.1.y).abs()) <= HALF).map(|b| b.0)
}

fn on_ice(x: f32, z: f32) -> bool {
    Vec2::new(x, z).distance(LAKE.0) < LAKE.1
}

/// Linear color of what an explosion throws up here (`terrain::ground_soil`).
pub fn soil(x: f32, z: f32) -> Option<[u8; 3]> {
    if z > SNOW {
        return (!on_ice(x, z)).then_some([150, 160, 172]);
    }
    match bay_at(x, z)? {
        Bay::Earth => Some([38, 31, 24]),
        Bay::Sand => Some([88, 62, 44]),
        _ => None,
    }
}

pub fn ground() -> MeshData {
    let (slab, seam) = (srgb(0.50, 0.51, 0.50), srgb(0.40, 0.41, 0.41));
    let (dirt, mud) = (srgb(0.44, 0.35, 0.25), srgb(0.30, 0.23, 0.17));
    let (sand, pale) = (srgb(0.76, 0.58, 0.38), srgb(0.84, 0.70, 0.50));
    let mut mesh = grid(SIZE, MAT_CONCRETE, |_, _| 0.0, |x, _, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.11 + Vec3::splat(4.0), 4);
        let n2 = fbm3(p * 0.6, 3);
        let c = if z > SNOW {
            if on_ice(x, z) {
                let crack = 1.0 - (fbm3(p * 0.22 + Vec3::splat(70.0), 3) - 0.5).abs() * 26.0;
                lerp_rgb(lerp_rgb(srgb(0.44, 0.63, 0.74), srgb(0.24, 0.42, 0.55), n1), srgb(0.86, 0.89, 0.93), crack.clamp(0.0, 1.0) * 0.7)
            } else {
                lerp_rgb(srgb(0.86, 0.89, 0.93), srgb(0.66, 0.76, 0.86), ((n1 - 0.46) * 3.0).clamp(0.0, 0.55))
            }
        } else {
            match bay_at(x, z) {
                Some(Bay::Earth) => lerp_rgb(dirt, mud, n1),
                Some(Bay::Sand) => lerp_rgb(sand, pale, n1),
                _ => lerp_rgb(slab, seam, n1),
            }
        };
        mul_rgb(c, 0.88 + 0.22 * n2)
    });
    // The first vertex of a triangle says its material: the curbs of the world cover the edges
    for v in &mut mesh.vertices {
        let (x, z) = (v.position[0], v.position[2]);
        v.color[3] = match bay_at(x, z) {
            _ if z > SNOW => if on_ice(x, z) { MAT_ICE } else { MAT_SNOW },
            Some(Bay::Earth | Bay::Sand) => MAT_TERRAIN,
            _ => MAT_CONCRETE,
        };
    }
    mesh
}

/// The boards, readable from both sides.
pub fn signs() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    // On the side of the start, and off to a corner so that they do not hide the explosion
    let bays = BAYS.iter().map(|&(_, c, color, name)| (Vec2::new(c.x - HALF + 2.6, c.y - c.y.signum() * (HALF + 1.6)), color, name));
    for (at, color, name) in bays.chain(NAMES) {
        let at = v3(at.x, 0.0, at.y);
        let wide = 0.62 * name.len() as f32 + 0.8;
        for side in [-0.5, 0.5] {
            b.rbox(at + v3(side * (wide - 0.3), 0.8, 0.0), v3(0.10, 1.6, 0.10), 0.02, [0.16, 0.17, 0.17]);
        }
        b.rbox(at + v3(0.0, 1.35, 0.0), v3(wide, 1.1, 0.08), 0.02, color);
        for face in [1.0, -1.0] {
            text(&mut b, name, at + v3(0.0, 1.03, face * 0.05), Vec3::X * face, Vec3::Y, 0.64, [0.92; 3]);
        }
    }
    b.finish_raw()
}
