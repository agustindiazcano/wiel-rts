//! PHYSICS LAB: marked floor with a ramp, and the bodies of the experiments.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

/// Floor side in meters. The grid lines of the floor fall on its vertices.
const SIZE: f32 = 160.0;
/// Where the ramp starts to go down, towards +X.
pub const RAMP_TOP: f32 = -36.0;
const RAMP_LENGTH: f32 = 20.0;
/// Side to side, with one more meter of slope at each edge.
const RAMP_Z: (f32, f32) = (-3.0, 13.0);
pub const MAX_HEIGHT: f32 = 5.0;

pub fn height(x: f32, z: f32) -> f32 {
    let along = ((RAMP_TOP + RAMP_LENGTH - x) / RAMP_LENGTH).clamp(0.0, 1.0);
    // Steep sides, but not walls: nothing stands on them.
    let side = (z - RAMP_Z.0).min(RAMP_Z.1 - z).min(x + 44.0);
    MAX_HEIGHT * along * (side / 4.0 + 1.0).clamp(0.0, 1.0)
}

pub fn floor() -> MeshData {
    let slab = srgb(0.50, 0.52, 0.54);
    let line = srgb(0.74, 0.76, 0.76);
    let ramp = srgb(0.62, 0.50, 0.30);
    grid(SIZE, MAT_CONCRETE, height, |x, y, z, _| {
        // One line every 5 m
        let on = |v: f32| (v.round() as i32).rem_euclid(5) == 0;
        let base = if y > 0.01 { ramp } else { slab };
        let c = if on(x) || on(z) { lerp_rgb(base, line, 0.65) } else { base };
        mul_rgb(c, 0.90 + 0.20 * fbm3(Vec3::new(x * 0.3, 0.0, z * 0.3), 3))
    })
}

/// Unit ball with two dark bands, so that its turning shows.
pub fn ball() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let m = b.mark();
    b.blob(Vec3::ZERO, Vec3::ONE, 2.0, Quat::IDENTITY, 24, [0.90; 3]);
    b.paint(m, |p, _, c| if p.x.abs() < 0.17 || p.z.abs() < 0.17 { [0.16, 0.17, 0.19] } else { c });
    b.finish_raw()
}

/// Crate of 1 m, centered.
pub fn crate_box() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    b.rbox(Vec3::ZERO, Vec3::splat(0.94), 0.02, srgb(0.62, 0.47, 0.30));
    let frame = srgb(0.46, 0.33, 0.20);
    for a in [-0.44, 0.44] {
        for c in [-0.44, 0.44] {
            b.rbox(v3(0.0, a, c), v3(1.0, 0.12, 0.12), 0.015, frame);
            b.rbox(v3(a, 0.0, c), v3(0.12, 1.0, 0.12), 0.015, frame);
            b.rbox(v3(a, c, 0.0), v3(0.12, 0.12, 1.0), 0.015, frame);
        }
    }
    b.finish_raw()
}

/// Thin hoop of radius 1 around Y.
pub fn hoop() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let at = |k: usize| {
        let a = k as f32 / 64.0 * std::f32::consts::TAU;
        v3(a.cos(), 0.0, a.sin())
    };
    let path: Vec<Vec3> = (0..=64).map(at).collect();
    b.tube(&path, 0.006, 0.006, 6, [1.0; 3]);
    b.finish_raw()
}
