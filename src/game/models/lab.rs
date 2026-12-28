//! PHYSICS LAB: marked floor with a ramp, and the bodies of the experiments.

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

use super::lettering;
use crate::game::lab::stations::{self, BUTTON, DESKS, DESK_DEPTH, HALF, STATIONS};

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

/// Ground around the floor, with its roads and the ground of each station, the names over the desks
/// and what their buttons say.
pub fn yard() -> MeshData {
    const TILE: f32 = 10.0;
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let flat = |b: &mut MeshBuilder, lo: Vec3, w: f32, d: f32, c: Rgb| {
        b.quad([lo, lo + v3(0.0, 0.0, d), lo + v3(w, 0.0, d), lo + v3(w, 0.0, 0.0)], c, Vec3::Y);
    };
    let n = (2.0 * HALF / TILE) as usize;
    for k in 0..n * n {
        let (x, z) = ((k % n) as f32 * TILE - HALF, (k / n) as f32 * TILE - HALF);
        let (cx, cz) = (x + TILE * 0.5, z + TILE * 0.5);
        if cx.abs().max(cz.abs()) < SIZE * 0.5 {
            continue;
        }
        let road = cx.abs() < TILE || cz.abs() < TILE || (160.0..180.0).contains(&cx.abs().max(cz.abs()));
        let base = if road { srgb(0.27, 0.28, 0.30) } else { srgb(0.50, 0.52, 0.54) };
        b.mat(MAT_CONCRETE);
        flat(&mut b, v3(x, 0.0, z), TILE, TILE, mul_rgb(base, 0.92 + 0.12 * fbm3(v3(cx * 0.05, 0.0, cz * 0.05), 3)));
    }
    // Edge of each station, painted on the ground
    b.mat(MAT_PLAIN);
    let paint = srgb(0.92, 0.72, 0.22);
    for s in &STATIONS {
        let (lo, size, w) = (s.at - s.half, s.half * 2.0, 0.25);
        // The ramp crosses its own ground: it needs no edge on the slope.
        for (x, z, dx, dz) in [(lo.x, lo.y, size.x, w), (lo.x, lo.y + size.y - w, size.x, w), (lo.x, lo.y, w, size.y), (lo.x + size.x - w, lo.y, w, size.y)] {
            if (0..=8).all(|k| height(x + dx * k as f32 / 8.0, z + dz * k as f32 / 8.0) == 0.0) {
                flat(&mut b, v3(x, 0.03, z), dx, dz, paint);
            }
        }
    }
    for desk in 0..DESKS {
        let (at, tall) = (stations::desk_at(desk), stations::desk_height(desk));
        let front = at.y + DESK_DEPTH * 0.5 + 0.004;
        let name = stations::desk_name(desk);
        // Its name, high enough to see the experiment under it
        let (h, w) = (0.55, name.len() as f32 * 6.0 * 0.55 / 7.0 + 0.6);
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(at.x, 3.35, at.y), v3(w, 1.0, 0.14), 0.03, srgb(0.10, 0.12, 0.15));
        for x in [-1.0f32, 1.0] {
            b.rbox(v3(at.x + x * (w * 0.5 - 0.12).min(1.25), 1.45, at.y - 0.16), v3(0.10, 2.9, 0.10), 0.02, srgb(0.34, 0.36, 0.40));
        }
        b.mat(MAT_GLOW);
        let mut write = |s: &str, x: f32, y: f32, z: f32, h: f32, c: Rgb| lettering::text(&mut b, s, v3(x, y, z), Vec3::X, Vec3::Y, h, c);
        write(name, at.x, 3.35 - h * 0.5, at.y + 0.075, h, srgb(1.0, 0.82, 0.42));
        write(name, at.x, tall - 0.13, front, 0.09, srgb(1.0, 0.82, 0.42));
        for (action, back) in stations::buttons(desk) {
            let label = stations::label(desk, action);
            // Over the button, which would hide it from whoever stands in front.
            // Long names get smaller letters: they never reach the next button.
            let h = (7.0 * 0.60 / (label.len() as f32 * 6.0)).min(0.075);
            if label.len() == 1 {
                // The letters have no signs: two bars
                let y = back.y + BUTTON.y * 0.5 + 0.06;
                let mut bar = |w: f32, h: f32| {
                    let lo = v3(back.x - w * 0.5, y - h * 0.5, front);
                    b.quad([lo, lo + v3(w, 0.0, 0.0), lo + v3(w, h, 0.0), lo + v3(0.0, h, 0.0)], [0.9; 3], Vec3::Z);
                };
                bar(0.09, 0.02);
                if label == "+" {
                    bar(0.02, 0.09);
                }
            } else {
                lettering::text(&mut b, label, v3(back.x, back.y + BUTTON.y * 0.5 + 0.022, front), Vec3::X, Vec3::Y, h, [0.9; 3]);
            }
        }
    }
    b.finish_raw()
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
