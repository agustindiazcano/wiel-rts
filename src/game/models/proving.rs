//! PROVING GROUND: marked floor and the boards that name each bay. The layout is in
//! `world/proving.rs`.

use glam::Vec3;

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

use super::lettering::text;

/// Floor side in meters.
const SIZE: f32 = 160.0;
/// Center of each bay, half its side, the color of its border and its name.
pub const BAYS: [((f32, f32), f32, Rgb, &str); 6] = [
    ((-24.0, 28.0), 8.0, [0.75, 0.12, 0.06], "FUEL"),
    ((0.0, 30.0), 7.0, [0.10, 0.28, 0.70], "WATER"),
    ((24.0, 28.0), 8.0, [0.16, 0.50, 0.12], "TOXIC"),
    ((-24.0, -28.0), 8.0, [0.80, 0.58, 0.06], "RADIATION"),
    ((0.0, -30.0), 7.0, [0.55, 0.14, 0.28], "BIOMASS"),
    ((24.0, -28.0), 8.0, [0.62, 0.62, 0.60], "MINEFIELD"),
];

pub fn floor() -> MeshData {
    let (slab, dirt) = (srgb(0.52, 0.52, 0.49), srgb(0.44, 0.38, 0.29));
    grid(SIZE, MAT_CONCRETE, |_, _| 0.0, |x, _, z, _| {
        let far = ((x.abs().max(z.abs()) - 44.0) / 14.0).clamp(0.0, 1.0);
        let mut c = lerp_rgb(slab, dirt, far);
        for &((bx, bz), half, color, _) in &BAYS {
            let d = (x - bx).abs().max((z - bz).abs());
            if (half - 0.6..=half + 0.6).contains(&d) {
                c = lerp_rgb(c, color, 0.7);
            }
        }
        mul_rgb(c, 0.84 + 0.32 * fbm3(Vec3::new(x * 0.22, 0.0, z * 0.22), 3))
    })
}

/// One board per bay, on its side toward the fort and readable from there.
pub fn signs() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for &((x, z), half, color, name) in &BAYS {
        let toward = -z.signum();
        let at = v3(x, 0.0, z + toward * (half + 1.2));
        let wide = 0.62 * name.len() as f32 + 0.8;
        for side in [-0.5, 0.5] {
            b.rbox(at + v3(side * (wide - 0.3), 1.2, 0.0), v3(0.10, 2.4, 0.10), 0.02, [0.16, 0.17, 0.17]);
        }
        b.rbox(at + v3(0.0, 2.1, 0.0), v3(wide, 1.1, 0.08), 0.02, color);
        let ink = if color[0] > 0.7 && color[1] > 0.5 { [0.04; 3] } else { [0.92; 3] };
        for face in [toward, -toward] {
            // The reader's right, for a board that looks along Z.
            text(&mut b, name, at + v3(0.0, 1.78, face * 0.05), Vec3::X * face, Vec3::Y, 0.64, ink);
        }
    }
    b.finish_raw()
}
