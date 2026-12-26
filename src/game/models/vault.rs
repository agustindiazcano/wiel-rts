//! THE VAULT: floors, walls and ceilings of the plan in `world/vault.rs`, the gates that steam moves,
//! the growths that block it and the hands of stone. The exosuit is in `models/exosuit.rs`.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use crate::game::world::vault::{hole, walkway, walls, Piece, Room, Style, BREAK, GATE, GLOWS, GROTTO, HANDS, LANDING, PLUGS, ROOMS, THICK, VENTS, WALK, WAYS};

const RESIN: Rgb = [0.040, 0.046, 0.044];
const DARK: Rgb = [0.018, 0.022, 0.024];
const BRONZE: Rgb = [0.150, 0.112, 0.062];
const TEAL: Rgb = [0.10, 0.52, 0.72];
/// Bottom of the chasms.
const DEEP: f32 = -14.0;
/// Rooms of each mesh of vaults.
const UPPER: [usize; 5] = [0, 1, 5, 7, 8];
const LOWER: [usize; 3] = [9, 10, 12];
const HALLS: [usize; 4] = [2, 3, 4, 6];

fn flat(p: Vec2, y: f32) -> Vec3 {
    v3(p.x, y, p.y)
}

fn stone() -> Rgb {
    srgb(0.36, 0.40, 0.41)
}

fn rock() -> Rgb {
    srgb(0.27, 0.30, 0.28)
}

/// Color and material of what is dug or built along an arch.
fn skin_of(r: &Room) -> (Rgb, u8) {
    match r.style {
        Style::Tube => (srgb(0.25, 0.28, 0.30), MAT_CHITIN),
        _ => (rock(), MAT_ROCK),
    }
}

// ----------------------------------------------------------------------------------- floors

pub fn floor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    for (k, r) in ROOMS.iter().enumerate() {
        match r.style {
            Style::Cave | Style::Open => rough_floor(&mut b, r),
            Style::Tube | Style::Stone => paving(&mut b, r, k as i32),
            Style::Lift => cage_floor(&mut b, r),
            Style::Chasm => {
                let x = walkway(r);
                let from = if k == 8 { BREAK } else { r.min.y };
                walk(&mut b, x, from, r.max.y, k as i32);
            }
        }
    }
    landing_marks(&mut b);
    b.finish_raw()
}

fn rough_floor(b: &mut MeshBuilder, r: &Room) {
    let size = r.max - r.min;
    let n = (size / 0.95).ceil();
    b.mat(MAT_ROCK);
    let rows: Vec<Vec<Vec3>> = (0..=n.y as usize)
        .map(|j| {
            (0..=n.x as usize)
                .map(|i| {
                    let p = r.min + size * Vec2::new(i as f32, j as f32) / n;
                    let edge = (p - r.min).min(r.max - p).min_element();
                    // Level with the next room at the ways
                    let way = WAYS.iter().map(|w| (w.at.distance(p) - w.half - 0.4).max(0.0)).fold(1.0f32, f32::min);
                    let y = (fbm3(flat(p, 0.0) * 0.8, 3) - 0.60) * 0.34 + (0.8 - edge).max(0.0) * 0.6;
                    flat(p, y.min(0.45) * way)
                })
                .collect()
        })
        .collect();
    b.skin(&rows, false, true, mul_rgb(rock(), 0.95));
}

/// Slabs with a groove between them, over something darker.
fn paving(b: &mut MeshBuilder, r: &Room, seed: i32) {
    let size = r.max - r.min;
    let n = (size / 2.0).round();
    let step = size / n;
    b.mat(MAT_PLAIN);
    b.quad([flat(r.min, -0.03), flat(Vec2::new(r.max.x, r.min.y), -0.03), flat(r.max, -0.03), flat(Vec2::new(r.min.x, r.max.y), -0.03)], DARK, Vec3::Y);
    b.mat(MAT_STONE);
    for i in 0..n.x as i32 {
        for j in 0..n.y as i32 {
            let c = r.min + step * (Vec2::new(i as f32, j as f32) + 0.5);
            let (a, z) = (c - step * 0.5 + 0.025, c + step * 0.5 - 0.025);
            b.quad([flat(a, 0.0), flat(Vec2::new(z.x, a.y), 0.0), flat(z, 0.0), flat(Vec2::new(a.x, z.y), 0.0)], mul_rgb(stone(), 0.45 + 0.30 * hash2(i + seed * 31, j + 7)), Vec3::Y);
        }
    }
    if r.style == Style::Tube {
        // A channel of light down the middle, broken here and there
        b.mat(MAT_GLOW);
        let mid = r.middle().x;
        for k in 0..(size.y / 2.0) as i32 {
            if hash2(k, seed + 50) > 0.4 {
                let z = r.min.y + 2.0 * k as f32 + 1.0;
                b.quad([v3(mid - 0.05, 0.012, z - 0.8), v3(mid + 0.05, 0.012, z - 0.8), v3(mid + 0.05, 0.012, z + 0.8), v3(mid - 0.05, 0.012, z + 0.8)], mul_rgb(TEAL, 0.6), Vec3::Y);
            }
        }
    }
}

/// Plate of the lift, with yellow and black around it.
fn cage_floor(b: &mut MeshBuilder, r: &Room) {
    b.mat(MAT_GUNMETAL);
    b.quad([flat(r.min, -0.02), flat(Vec2::new(r.max.x, r.min.y), -0.02), flat(r.max, -0.02), flat(Vec2::new(r.min.x, r.max.y), -0.02)], [0.05, 0.055, 0.06], Vec3::Y);
    for i in 0..25 {
        b.bx(v3(r.min.x + 0.2 + 0.4 * i as f32, 0.0, r.middle().y), v3(0.10, 0.03, 9.2), [0.13, 0.14, 0.15]);
    }
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        for k in 0..20 {
            let x = r.min.x + 0.25 + 0.5 * k as f32;
            let z = r.middle().y + s * 4.45;
            b.quad([v3(x - 0.25, 0.022, z - 0.16), v3(x + 0.25, 0.022, z - 0.16), v3(x + 0.25, 0.022, z + 0.16), v3(x - 0.25, 0.022, z + 0.16)], if k % 2 == 0 { [0.56, 0.33, 0.02] } else { DARK }, Vec3::Y);
        }
    }
}

/// Walkway of stone over a chasm, from `z0` to `z1`.
fn walk(b: &mut MeshBuilder, x: f32, z0: f32, z1: f32, seed: i32) {
    let n = ((z1 - z0) / 2.2).round().max(1.0) as i32;
    let step = (z1 - z0) / n as f32;
    for k in 0..n {
        let z = z0 + step * (k as f32 + 0.5);
        for s in [-1.0f32, 1.0] {
            let h = hash2(k * 2 + s as i32, seed);
            let wide = WALK + 0.25 - 0.25 * h;
            b.mat(MAT_STONE);
            b.bx(v3(x + s * wide * 0.5, -0.55, z), v3(wide - 0.03, 1.1, step - 0.03), mul_rgb(stone(), 0.42 + 0.26 * h));
            // Low edge, that some blocks lost
            if h > 0.25 {
                b.rbox(v3(x + s * (WALK + 0.05), 0.20, z), v3(0.42, 0.46, step - 0.1), 0.05, mul_rgb(stone(), 0.52 + 0.2 * h));
            }
        }
        // Arches that hold it
        if k % 3 == 1 {
            b.mat(MAT_ROCK);
            b.cyl(v3(x, DEEP, z), v3(x, -1.0, z), 1.9, 1.3, 8, mul_rgb(rock(), 0.8));
        }
    }
}

/// The part of BROKEN SPAN that falls, around the origin.
pub fn slab() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let r = &ROOMS[8];
    walk(&mut b, 0.0, r.min.y - BREAK, 0.0, 8);
    b.finish_raw()
}

fn landing_marks(b: &mut MeshBuilder) {
    let r = &ROOMS[LANDING];
    let c = flat(Vec2::new(-59.0, r.middle().y - 3.0), 0.30);
    b.mat(MAT_GLOW);
    for k in 0..10 {
        let q = Quat::from_rotation_y(k as f32 / 10.0 * TAU);
        b.bx_rot(c + q * v3(0.0, 0.0, 9.5), v3(0.6, 0.12, 0.12), q, [0.30, 0.85, 0.45]);
    }
}

// ----------------------------------------------------------------------------------- vaults

/// Point of the vault of a room: `u` goes from one side to the other over the top.
fn arc(r: &Room, u: f32, z: f32) -> Vec3 {
    let a = u * PI;
    let half = (r.max.x - r.min.x) * 0.5 - THICK;
    // Between a box and an arch, so that nobody walks into it
    let e = 0.42;
    let (c, s) = (a.cos(), a.sin().max(0.0));
    let p = v3(r.middle().x - c.signum() * c.abs().powf(e) * half, s.powf(e) * r.h, z);
    let lumps = if r.style == Style::Tube { 0.12 } else { 0.75 };
    let rough = fbm3(p * 0.55 + v3(3.0, 1.0, 7.0), 3) - 0.35;
    p + v3(c, -s, 0.0) * (rough * lumps * (r.h / 5.0).min(1.7)).max(0.0) * (0.3 + s)
}

/// End of a room, on the wall `z` that looks to `look`, with the holes of its ways.
fn end_wall(b: &mut MeshBuilder, r: &Room, z: f32, look: f32) {
    let (col, mat) = skin_of(r);
    b.mat(mat);
    let ways: Vec<_> = WAYS.iter().filter(|w| w.along_x && (w.at.y - z).abs() < 0.01 && w.at.x > r.min.x && w.at.x < r.max.x).collect();
    let cuts = |marks: &[f32], step: f32| -> Vec<f32> {
        let mut out = vec![marks[0]];
        for m in marks.windows(2) {
            let n = ((m[1] - m[0]) / step).ceil().max(1.0) as usize;
            out.extend((1..=n).map(|k| m[0] + (m[1] - m[0]) * k as f32 / n as f32));
        }
        out
    };
    let mut xs = vec![r.min.x];
    let mut ys = vec![if r.style == Style::Chasm { DEEP } else { -0.1 }, 0.0];
    if let Some(w) = ways.first() {
        xs.extend([w.at.x - w.half, w.at.x + w.half]);
        ys.push(w.top);
    }
    xs.push(r.max.x);
    ys.push(r.h + 0.3);
    let (xs, ys) = (cuts(&xs, 0.8), cuts(&ys, 0.8));
    let point = |x: f32, y: f32| -> Vec3 {
        let near = ways.iter().map(|w| ((x - w.at.x).abs() - w.half).max(y - w.top)).fold(3.0f32, f32::min);
        let bump = fbm3(v3(x, y, z) * 0.7, 3) * if r.style == Style::Tube { 0.25 } else { 0.9 };
        v3(x, y, z + look * (THICK + bump * (near * 0.8).clamp(0.0, 1.0)))
    };
    for x in xs.windows(2) {
        for y in ys.windows(2) {
            let c = Vec2::new((x[0] + x[1]) * 0.5, (y[0] + y[1]) * 0.5);
            if ways.iter().any(|w| (c.x - w.at.x).abs() < w.half && c.y > 0.0 && c.y < w.top) {
                continue;
            }
            let tone = 0.75 + 0.45 * hash2((c.x * 3.0) as i32, (c.y * 3.0) as i32);
            b.quad([point(x[0], y[0]), point(x[1], y[0]), point(x[1], y[1]), point(x[0], y[1])], mul_rgb(col, tone), Vec3::Z * look);
        }
    }
    for w in ways {
        let path: Vec<(Vec3, f32, Rgb)> = [(-1.0f32, 0.0f32), (-1.0, 0.5), (-1.0, 0.97), (-0.93, 1.04), (0.0, 1.05), (0.93, 1.04), (1.0, 0.97), (1.0, 0.5), (1.0, 0.0)]
            .into_iter()
            .map(|(x, y)| (w.point() + v3(x * (w.half + 0.14), y * w.top + 0.05, look * 0.30), 0.27, mul_rgb(stone(), 0.62)))
            .collect();
        b.mat(MAT_STONE);
        b.tube_c(&path, 8, true);
    }
}

fn arched(b: &mut MeshBuilder, k: usize) {
    let r = &ROOMS[k];
    let long = r.max.y - r.min.y;
    let (col, mat) = skin_of(r);
    let (nu, nz) = (if r.h > 6.5 { 44 } else { 28 }, (long / 0.6) as usize);
    let rows: Vec<Vec<Vec3>> = (0..=nz).map(|j| (0..=nu).map(|i| arc(r, i as f32 / nu as f32, r.min.y + long * j as f32 / nz as f32)).collect()).collect();
    b.mat(mat);
    b.skin(&rows, false, false, col);
    end_wall(b, r, r.min.y, 1.0);
    end_wall(b, r, r.max.y, -1.0);
    match r.style {
        Style::Tube => ribs_of_tube(b, r, k as i32),
        Style::Chasm => pit(b, r),
        _ => {
            // Teeth of stone that hang, over nobody's head
            b.mat(MAT_ROCK);
            for i in 0..(long * 0.8) as i32 {
                let (h, g) = (hash2(i, k as i32 + 60), hash2(i + 90, k as i32));
                if r.h < 6.0 || k == 0 && h > 0.3 && h < 0.7 {
                    continue;
                }
                let p = arc(r, 0.25 + 0.5 * h, r.min.y + 1.0 + (long - 2.0) * g);
                let drop = 0.7 + 1.9 * hash2(i, i + 3);
                b.cyl(p + Vec3::Y * 0.4, p - Vec3::Y * drop, 0.16 + 0.12 * drop, 0.02, 6, mul_rgb(col, 1.1));
            }
        }
    }
    strands(b, r, k as i32);
}

fn ribs_of_tube(b: &mut MeshBuilder, r: &Room, seed: i32) {
    let long = r.max.y - r.min.y;
    let n = (long / 2.0).round() as usize;
    let c = v3(r.middle().x, 0.35 * r.h, 0.0);
    for j in 0..n {
        let z = r.min.y + long * (j as f32 + 0.5) / n as f32;
        // A thick rib between two thin ones
        let fat = if j % 3 == 1 { 0.34 } else { 0.17 };
        let path: Vec<(Vec3, f32, Rgb)> = (0..=20)
            .map(|i| {
                let u = i as f32 / 20.0;
                let p = arc(r, u, z);
                let inward = (v3(c.x, c.y, z) - p).normalize();
                (p + inward * 0.06, fat * (1.2 - 0.45 * (u * PI).sin()), mul_rgb(srgb(0.30, 0.33, 0.34), 0.8 + 0.5 * (u * PI).sin()))
            })
            .collect();
        b.mat(MAT_CHITIN);
        b.tube_c(&path, 7, false);
        // Strips of light between the ribs, on both sides
        if j % 3 == 0 && j + 1 < n {
            let z = z + long / n as f32 * 0.5;
            for s in [-1.0f32, 1.0] {
                if hash2(j as i32 + s as i32, seed) < 0.22 {
                    continue;
                }
                let x = r.middle().x + s * ((r.max.x - r.min.x) * 0.5 - THICK - 0.10);
                b.mat(MAT_GUNMETAL);
                b.bx(v3(x, 2.0, z), v3(0.20, 3.2, 0.42), DARK);
                b.mat(MAT_GLOW);
                b.bx(v3(x - s * 0.09, 2.0, z), v3(0.06, 2.8, 0.12), TEAL);
            }
        }
    }
    // Three cables that run along the top
    b.mat(MAT_MOLDED);
    for (k, off) in [-1.3f32, -0.9, 1.1].into_iter().enumerate() {
        let path: Vec<Vec3> = (0..=24).map(|i| { let t = i as f32 / 24.0; v3(r.middle().x + off, r.h - 0.55 - 0.18 * (t * 38.0 + k as f32).sin().abs(), r.min.y + 0.3 + (long - 0.6) * t) }).collect();
        b.tube(&path, 0.07, 0.07, 6, DARK);
    }
}

/// Sides and bottom of a chasm.
fn pit(b: &mut MeshBuilder, r: &Room) {
    let long = r.max.y - r.min.y;
    let nz = (long / 1.2) as usize;
    b.mat(MAT_ROCK);
    for s in [-1.0f32, 1.0] {
        let x = if s < 0.0 { r.min.x + THICK } else { r.max.x - THICK };
        let at = |j: usize, i: usize| {
            let (z, y) = (r.min.y + long * j as f32 / nz as f32, DEEP * i as f32 / 10.0);
            let bump = fbm3(v3(x, y, z) * 0.4, 3) * 1.6 * (i as f32 / 3.0).min(1.0);
            v3(x - s * bump, y, z)
        };
        for j in 0..nz {
            for i in 0..10 {
                b.quad([at(j, i), at(j + 1, i), at(j + 1, i + 1), at(j, i + 1)], mul_rgb(rock(), 0.9 - 0.05 * i as f32), Vec3::X * -s);
            }
        }
    }
    b.mat(MAT_GLOW);
    let bottom = if r.min.x < 0.0 { [0.42, 0.10, 0.02] } else { [0.01, 0.05, 0.03] };
    b.quad([v3(r.min.x, DEEP + 0.4, r.min.y), v3(r.max.x, DEEP + 0.4, r.min.y), v3(r.max.x, DEEP + 0.4, r.max.y), v3(r.min.x, DEEP + 0.4, r.max.y)], bottom, Vec3::Y);
}

/// What the hive left along the walls.
fn strands(b: &mut MeshBuilder, r: &Room, seed: i32) {
    let long = r.max.y - r.min.y;
    b.mat(MAT_RESIN);
    for i in 0..(long / 1.6) as i32 {
        let (h, g) = (hash2(i, seed + 160), hash2(i + 190, seed));
        let u = 0.05 + 0.9 * h;
        let z = r.min.y + 0.6 + (long - 3.4) * g;
        let path: Vec<Vec3> = (0..=5).map(|j| { let t = j as f32 / 5.0; arc(r, (u + 0.10 * (t * 5.0 + h * 9.0).sin()).clamp(0.03, 0.97), z + t * 2.6) }).collect();
        b.tube(&path, 0.14, 0.05, 5, mul_rgb(RESIN, 1.3));
    }
}

/// Mouth of a burrow: something black in a ring of resin.
fn burrow(b: &mut MeshBuilder, k: usize) {
    let (p, out) = hole(k);
    let r = &ROOMS[VENTS[k].2];
    let d = if out.x != 0.0 { if out.x > 0.0 { p.x - r.min.x } else { r.max.x - p.x } } else if out.y > 0.0 { p.y - r.min.y } else { r.max.y - p.y };
    let c = p - out * (d - THICK);
    let along = out.perp();
    let at = |u: f32, y: f32, o: f32| flat(c + along * u + out * o, y);
    b.mat(MAT_PLAIN);
    for i in 0..14 {
        let (a, z) = (i as f32 / 14.0 * TAU, (i + 1) as f32 / 14.0 * TAU);
        b.tri(at(0.0, 0.95, 0.42), at(a.cos() * 0.95, 0.95 + a.sin() * 0.95, 0.42), at(z.cos() * 0.95, 0.95 + z.sin() * 0.95, 0.42), [0.002; 3], flat(out, 0.0));
    }
    b.mat(MAT_RESIN);
    for (wide, thick) in [(1.0f32, 0.26f32), (1.28, 0.20)] {
        let ring: Vec<(Vec3, f32, Rgb)> = (0..=16)
            .map(|i| {
                let a = i as f32 / 16.0 * TAU;
                let bump = hash2(i % 16 + (p.x * 3.0) as i32, (p.y * 5.0 + wide * 9.0) as i32);
                (at(a.cos() * wide, 0.95 + a.sin() * wide, 0.52 - (wide - 1.0) * 1.2), thick * (0.7 + 0.6 * bump), mul_rgb(RESIN, 0.9 + bump))
            })
            .collect();
        b.tube_c(&ring, 6, false);
    }
}

fn burrows(b: &mut MeshBuilder, rooms: &[usize]) {
    (0..VENTS.len()).filter(|&k| rooms.contains(&VENTS[k].2)).for_each(|k| burrow(b, k));
}

/// Bulbs of the hive, wherever the light is green or red.
fn bulbs(b: &mut MeshBuilder, rooms: &[usize]) {
    for (p, room, c) in GLOWS {
        if !rooms.contains(&room) || c[2] > 0.9 || p.y > 5.0 || p.y < 0.0 {
            continue;
        }
        b.mat(MAT_GLOW);
        for k in 0..3 {
            let a = k as f32 * 2.1;
            b.blob(p + v3(a.cos() * 0.24, -0.35 + 0.26 * k as f32, a.sin() * 0.24), Vec3::splat(0.15 - 0.03 * k as f32), 2.0, Quat::IDENTITY, 8, mul_rgb(c, 0.5));
        }
        b.mat(MAT_RESIN);
        b.tube(&[v3(p.x, 0.0, p.z), p - Vec3::Y * 0.5], 0.34, 0.12, 7, RESIN);
    }
}

pub fn upper() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    UPPER.iter().for_each(|&k| arched(&mut b, k));
    burrows(&mut b, &UPPER);
    bulbs(&mut b, &UPPER);
    // Shaft that the exosuit comes down by
    let c = v3(0.0, ROOMS[0].h - 1.1, 74.0);
    b.mat(MAT_GLOW);
    for k in 0..20 {
        let (a, z) = (k as f32 / 20.0 * TAU, (k + 1) as f32 / 20.0 * TAU);
        b.tri(c, c + v3(a.cos(), 0.0, a.sin()) * 2.9, c + v3(z.cos(), 0.0, z.sin()) * 2.9, [0.16, 0.34, 0.24], -Vec3::Y);
    }
    b.mat(MAT_ROCK);
    let ring: Vec<(Vec3, f32, Rgb)> = (0..=20).map(|k| { let a = k as f32 / 20.0 * TAU; (c + v3(a.cos() * 3.1, 0.0, a.sin() * 3.1), 0.5 + 0.35 * hash2(k % 20, 8), mul_rgb(rock(), 1.1)) }).collect();
    b.tube_c(&ring, 7, false);
    b.finish_raw()
}

pub fn lower() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    LOWER.iter().for_each(|&k| arched(&mut b, k));
    cliffs(&mut b, &ROOMS[LANDING]);
    burrows(&mut b, &[GROTTO, 10, 12, LANDING]);
    bulbs(&mut b, &[GROTTO, 10, 12]);
    // The marines who came before, and their lamp
    b.mat(MAT_PAINT);
    b.rbox(v3(-61.3, 0.25, 10.9), v3(1.3, 0.5, 0.7), 0.05, srgb(0.30, 0.34, 0.24));
    b.finish_raw()
}

/// Rock around an open place, higher the farther up it leans.
fn cliffs(b: &mut MeshBuilder, r: &Room) {
    end_wall(b, r, r.max.y, -1.0);
    b.mat(MAT_ROCK);
    let sides = [(r.min, Vec2::new(r.max.x, r.min.y), Vec2::Y), (r.min, Vec2::new(r.min.x, r.max.y), Vec2::X), (Vec2::new(r.max.x, r.min.y), r.max, Vec2::NEG_X)];
    for (a, z, n) in sides {
        let count = (a.distance(z) / 1.3) as usize;
        let at = |i: usize, j: usize| {
            let p = a.lerp(z, i as f32 / count as f32);
            let top = r.h * (0.75 + 0.6 * fbm3(flat(p, 0.0) * 0.12, 2));
            let y = top * j as f32 / 10.0 - 0.1;
            let bump = fbm3(flat(p, y) * 0.35, 4) * 1.5 * (j as f32 / 3.0).min(1.0);
            // The top goes away, so that no edge is seen against the sky
            flat(p + n * (THICK + bump - 0.09 * y * y / 4.0), y)
        };
        for i in 0..count {
            for j in 0..10 {
                b.quad([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], mul_rgb(rock(), 0.8 + 0.5 * hash2(i as i32, j as i32)), flat(n, 0.4));
            }
        }
    }
}

// ----------------------------------------------------------------------------- halls of stone

/// Place on a wall: `u` along it from its left end, `y` up and `out` toward the room.
struct Face {
    a: Vec2,
    along: Vec2,
    inward: Vec2,
}

impl Face {
    fn of(p: &Piece) -> Self {
        Self { a: p.a + p.inward * THICK, along: (p.b - p.a).normalize(), inward: p.inward }
    }

    fn at(&self, u: f32, y: f32, out: f32) -> Vec3 {
        flat(self.a + self.along * u + self.inward * out, y)
    }

    /// Box that sticks out of the wall, without its back.
    fn block(&self, b: &mut MeshBuilder, (u0, u1): (f32, f32), (y0, y1): (f32, f32), out: f32, col: Rgb) {
        b.quad([self.at(u0, y0, out), self.at(u1, y0, out), self.at(u1, y1, out), self.at(u0, y1, out)], col, flat(self.inward, 0.0));
        for (u, s) in [(u0, -1.0f32), (u1, 1.0)] {
            b.quad([self.at(u, y0, -0.02), self.at(u, y0, out), self.at(u, y1, out), self.at(u, y1, -0.02)], mul_rgb(col, 0.8), flat(self.along * s, 0.0));
        }
        for (y, s) in [(y0, -1.0f32), (y1, 1.0)] {
            b.quad([self.at(u0, y, -0.02), self.at(u1, y, -0.02), self.at(u1, y, out), self.at(u0, y, out)], mul_rgb(col, 0.9), Vec3::Y * s);
        }
    }
}

/// Courses of blocks, with pillars every few meters.
fn stone_wall(b: &mut MeshBuilder, r: &Room, p: &Piece, seed: i32) {
    let len = p.a.distance(p.b);
    if len < 0.05 {
        return;
    }
    let f = Face::of(p);
    b.mat(MAT_PLAIN);
    f.block(b, (0.0, len), (p.from, r.h), 0.0, DARK);
    let course = 1.25f32;
    let rows = ((r.h - p.from) / course).round().max(1.0) as i32;
    let tall = (r.h - p.from) / rows as f32;
    b.mat(MAT_STONE);
    for j in 0..rows {
        let wide = 2.1f32;
        let n = (len / wide).round().max(1.0) as i32;
        let step = len / n as f32;
        let shift = if j % 2 == 1 { step * 0.5 } else { 0.0 };
        for i in 0..=n {
            let (u0, u1) = ((i as f32 * step - shift).max(0.0), ((i + 1) as f32 * step - shift).min(len));
            if u1 - u0 < 0.08 {
                continue;
            }
            let h = hash2(seed * 17 + i, seed + j * 5);
            let y0 = p.from + tall * j as f32;
            f.block(b, (u0 + 0.02, u1 - 0.02), (y0 + 0.02, y0 + tall - 0.02), 0.03 + 0.09 * h, mul_rgb(stone(), 0.50 + 0.42 * h - 0.02 * j as f32));
        }
    }
    if p.from > 0.0 || len < 3.0 {
        return;
    }
    let n = (len / 5.5).round().max(1.0) as i32;
    for k in 0..=n {
        let u = (k as f32 * len / n as f32).clamp(0.45, len - 0.45);
        b.mat(MAT_STONE);
        f.block(b, (u - 0.45, u + 0.45), (0.0, r.h), 0.42, mul_rgb(stone(), 0.62));
        f.block(b, (u - 0.62, u + 0.62), (0.0, 0.7), 0.58, mul_rgb(stone(), 0.52));
        f.block(b, (u - 0.62, u + 0.62), (r.h - 0.9, r.h), 0.75, mul_rgb(stone(), 0.52));
        // Signs of whoever built it
        b.mat(MAT_GLOW);
        let lit = if r.name == "STEAM HALL" || r.name == "HALL OF HANDS" { [0.62, 0.30, 0.08] } else { mul_rgb(TEAL, 0.8) };
        for i in 0..6 {
            let h = hash2(seed + k * 7, i);
            let y = 1.5 + 0.42 * i as f32;
            f.block(b, (u - 0.04 - 0.2 * h, u + 0.04 + 0.2 * (1.0 - h)), (y, y + 0.07), 0.435, lit);
            if h > 0.5 {
                f.block(b, (u - 0.03, u + 0.03), (y, y + 0.42), 0.432, lit);
            }
        }
    }
}

fn stone_room(b: &mut MeshBuilder, k: usize) {
    let r = &ROOMS[k];
    for (i, p) in walls(r).iter().enumerate() {
        if r.style == Style::Lift {
            cage(b, r, p);
        } else {
            stone_wall(b, r, p, (k * 16 + i) as i32);
        }
    }
    // Sides of the holes, half of them for each room
    for w in WAYS.iter() {
        let out = if w.along_x { Vec2::Y } else { Vec2::X };
        for n in [out, -out] {
            if !r.holds(w.at + n) {
                continue;
            }
            let along = out.perp();
            let at = |u: f32, y: f32, o: f32| flat(w.at + along * u + n * o, y);
            b.mat(MAT_STONE);
            for s in [-1.0f32, 1.0] {
                b.quad([at(s * w.half, 0.0, -THICK), at(s * w.half, 0.0, THICK + 0.1), at(s * w.half, w.top, THICK + 0.1), at(s * w.half, w.top, -THICK)], mul_rgb(stone(), 0.5), flat(along * -s, 0.0));
                b.bx(at(s * (w.half + 0.22), w.top * 0.5, THICK + 0.12), (flat(along.abs(), 0.0) * 0.44 + flat(n.abs(), 0.0) * 0.40) + Vec3::Y * w.top, mul_rgb(BRONZE, 1.0));
            }
            b.quad([at(-w.half, w.top, -THICK), at(w.half, w.top, -THICK), at(w.half, w.top, THICK + 0.1), at(-w.half, w.top, THICK + 0.1)], mul_rgb(stone(), 0.4), -Vec3::Y);
            b.bx(at(0.0, w.top + 0.24, THICK + 0.14), (flat(along.abs(), 0.0) * (w.half * 2.0 + 0.9) + flat(n.abs(), 0.0) * 0.46) + Vec3::Y * 0.48, mul_rgb(BRONZE, 1.2));
        }
    }
}

/// Side of the lift: bars on the two that see the shaft, plates on the two with gates.
fn cage(b: &mut MeshBuilder, r: &Room, p: &Piece) {
    let len = p.a.distance(p.b);
    let f = Face::of(p);
    let steel = [0.16, 0.10, 0.07];
    b.mat(MAT_GUNMETAL);
    if p.inward.x.abs() > 0.5 {
        f.block(b, (0.0, len), (p.from, r.h), 0.05, mul_rgb(steel, 0.8));
        return;
    }
    let n = (len / 0.5) as i32;
    for k in 0..=n {
        let u = len * k as f32 / n as f32;
        let c = f.at(u, r.h * 0.5, 0.08);
        b.bx(c, v3(if k % 5 == 0 { 0.16 } else { 0.05 }, r.h, 0.08), steel);
    }
    for y in [0.1f32, 1.1, 3.2, r.h - 0.15] {
        b.bx(f.at(len * 0.5, y, 0.10), v3(len, 0.14, 0.12), mul_rgb(steel, 1.3));
    }
    // The shaft behind the bars
    b.mat(MAT_ROCK);
    let shaft = |u: f32, y: f32| f.at(u, y, -1.3 + 0.5 * fbm3(v3(u, y, p.a.y), 3));
    for i in 0..10 {
        for j in 0..6 {
            let (u0, u1, y0, y1) = (i as f32 * len / 10.0, (i + 1) as f32 * len / 10.0, j as f32 * r.h / 6.0, (j + 1) as f32 * r.h / 6.0);
            b.quad([shaft(u0, y0), shaft(u1, y0), shaft(u1, y1), shaft(u0, y1)], mul_rgb(rock(), 0.7), flat(p.inward, 0.0));
        }
    }
}

pub fn halls() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    HALLS.iter().for_each(|&k| stone_room(&mut b, k));
    burrows(&mut b, &HALLS);
    bulbs(&mut b, &HALLS);
    b.finish_raw()
}

pub fn hall_of_hands() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    stone_room(&mut b, HANDS);
    burrows(&mut b, &[HANDS]);
    bulbs(&mut b, &[HANDS]);
    // The nest of the queen, against the wall of the gate
    b.mat(MAT_RESIN);
    let r = &ROOMS[HANDS];
    for k in 0..26 {
        let (h, g) = (hash2(k, 4), hash2(k, 9));
        let x = r.min.x + 1.5 + (r.max.x - r.min.x - 3.0) * h;
        if (x + 59.0).abs() < 4.5 {
            continue;
        }
        let z = r.min.y + THICK;
        b.tube(&[v3(x, 0.0, z + 1.6 + g), v3(x + 0.5, 2.0 + g, z + 0.7), v3(x + 1.6 * (g - 0.5), 5.0 + 5.0 * g, z + 0.4), v3(x, 9.0 + 6.0 * g, z + 0.5)], 0.42, 0.08, 7, mul_rgb(RESIN, 1.0 + g));
    }
    b.finish_raw()
}

pub fn ceiling() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    for &k in HALLS.iter().chain([&HANDS]) {
        let r = &ROOMS[k];
        let size = r.max - r.min;
        let cage = r.style == Style::Lift;
        b.mat(if cage { MAT_GUNMETAL } else { MAT_STONE });
        let n = (size / 3.2).round().max(Vec2::ONE);
        let step = size / n;
        for i in 0..n.x as i32 {
            for j in 0..n.y as i32 {
                let c = r.min + step * (Vec2::new(i as f32, j as f32) + 0.5);
                let deep = 0.25 + 0.3 * hash2(i + 5 * k as i32, j);
                // Coffers: a frame, and a panel deeper inside
                let (a, z) = (c - step * 0.5, c + step * 0.5);
                b.quad([flat(a, r.h + deep * 0.4), flat(Vec2::new(z.x, a.y), r.h + deep * 0.4), flat(z, r.h + deep * 0.4), flat(Vec2::new(a.x, z.y), r.h + deep * 0.4)], mul_rgb(stone(), 0.18 + 0.2 * deep), -Vec3::Y);
            }
        }
        for i in 0..=n.x as i32 {
            b.bx(v3(r.min.x + step.x * i as f32, r.h - 0.08, r.middle().y), v3(0.55, 0.5, size.y), mul_rgb(stone(), 0.36));
        }
        for j in 0..=n.y as i32 {
            b.bx(v3(r.middle().x, r.h - 0.02, r.min.y + step.y * j as f32), v3(size.x, 0.4, 0.55), mul_rgb(stone(), 0.32));
        }
    }
    b.finish_raw()
}

/// Column of the hall of hands, on its base.
pub fn column() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let col = mul_rgb(stone(), 0.75);
    b.rbox(v3(0.0, 0.4, 0.0), v3(2.7, 0.8, 2.7), 0.08, mul_rgb(col, 0.8));
    b.cyl(v3(0.0, 0.8, 0.0), v3(0.0, 15.0, 0.0), 1.02, 0.86, 16, col);
    for k in 0..8 {
        let q = Quat::from_rotation_y(k as f32 / 8.0 * TAU);
        b.tube(&[q * v3(0.0, 0.8, 1.0), q * v3(0.0, 7.0, 0.98), q * v3(0.0, 13.5, 0.88), q * v3(0.0, 15.0, 1.25)], 0.16, 0.13, 6, mul_rgb(col, 1.15));
    }
    b.rbox(v3(0.0, 15.5, 0.0), v3(2.9, 1.0, 2.9), 0.1, mul_rgb(col, 0.8));
    b.mat(MAT_GLOW);
    for y in [2.4f32, 2.6, 5.2] {
        for k in 0..8 {
            let q = Quat::from_rotation_y((k as f32 + 0.5) / 8.0 * TAU);
            b.bx_rot(q * v3(0.0, y, 0.99), v3(0.36, 0.06, 0.05), q, [0.62, 0.30, 0.08]);
        }
    }
    b.finish_raw()
}

/// Two hands of stone that hold a light: whoever built this had long fingers.
pub fn hands() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let col = mul_rgb(stone(), 0.9);
    b.rbox(v3(0.0, 0.35, 0.0), v3(7.4, 0.7, 5.0), 0.12, mul_rgb(col, 0.6));
    b.rbox(v3(0.0, 0.95, 0.0), v3(6.6, 0.5, 4.2), 0.10, mul_rgb(col, 0.7));
    for s in [-1.0f32, 1.0] {
        // Wrist and palm, that lean out
        b.tube_c(&[(v3(s * 1.5, 0.9, 0.0), 1.05, mul_rgb(col, 0.8)), (v3(s * 1.7, 2.0, 0.0), 0.80, col), (v3(s * 1.95, 3.2, 0.0), 0.92, col)], 14, true);
        let q = Quat::from_rotation_z(-s * 0.22);
        b.blob(v3(s * 2.15, 4.4, 0.0), v3(0.62, 1.55, 1.55), 2.4, q, 22, col);
        for k in 0..4 {
            let z = -1.20 + 0.80 * k as f32;
            let tall = [0.86f32, 1.0, 1.04, 0.88][k];
            let up = |x: f32, y: f32| v3(s * x, 4.4 + (y - 4.4) * tall, z * (1.0 + 0.06 * (y - 4.4)));
            b.tube_c(&[(up(2.30, 5.3), 0.42, col), (up(2.62, 6.6), 0.36, col), (up(2.55, 7.0), 0.39, mul_rgb(col, 1.1)), (up(2.10, 8.3), 0.30, col), (up(1.85, 8.6), 0.32, mul_rgb(col, 1.1)), (up(1.05, 9.3), 0.16, col)], 9, true);
        }
        b.tube_c(&[(v3(s * 1.9, 3.7, 1.3), 0.44, col), (v3(s * 1.6, 4.8, 2.1), 0.36, col), (v3(s * 1.0, 5.9, 1.9), 0.20, col)], 9, true);
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 6.3, 0.0), Vec3::splat(0.62), 2.0, Quat::IDENTITY, 18, [1.0, 0.52, 0.16]);
    b.mat(MAT_CHITIN);
    for k in 0..5 {
        let q = Quat::from_rotation_y(k as f32 / 5.0 * TAU) * Quat::from_rotation_x(0.6);
        let ring: Vec<(Vec3, f32, Rgb)> = (0..=8).map(|i| { let a = (i as f32 / 8.0 - 0.5) * 2.4; (v3(0.0, 6.3, 0.0) + q * v3(0.0, a.sin() * 0.95, a.cos() * 0.95), 0.05, BRONZE) }).collect();
        b.tube_c(&ring, 6, true);
    }
    b.finish_raw()
}

/// Half of a gate, from the middle toward +X. It is drawn twice, and hides inside the wall.
pub fn leaf() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (w, h) = GATE;
    b.bx(v3(w * 0.5, h * 0.5, 0.0), v3(w - 0.02, h, 0.24), mul_rgb(BRONZE, 0.9));
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_STONE);
        for k in 0..4 {
            let y = 0.12 + 0.95 * k as f32;
            b.rbox(v3(w * 0.52, y + 0.42, s * 0.13), v3(w * 0.84, 0.82, 0.08), 0.03, mul_rgb(stone(), 0.55 + 0.1 * (k % 2) as f32));
        }
        // Half a wheel at the joint of the leaves
        b.mat(MAT_GUNMETAL);
        let arc: Vec<(Vec3, f32, Rgb)> = (0..=10).map(|k| { let a = (k as f32 / 10.0 - 0.5) * PI; (v3(a.cos() * 0.82 + 0.03, 1.95 + a.sin() * 0.82, s * 0.15), 0.045, mul_rgb(BRONZE, 1.8)) }).collect();
        b.tube_c(&arc, 6, true);
        for k in 0..3 {
            let a = (k as f32 - 1.0) * 0.9;
            b.cyl(v3(0.05, 1.95, s * 0.15), v3(a.cos() * 0.80, 1.95 + a.sin() * 0.80, s * 0.15), 0.035, 0.035, 5, mul_rgb(BRONZE, 1.5));
        }
    }
    b.finish_raw()
}

/// Growth over a valve. Its back is at the origin, and it looks to +Z.
pub fn plug() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    b.blob(v3(0.0, 0.0, 0.25), v3(1.05, 1.15, 0.62), 2.0, Quat::IDENTITY, 20, mul_rgb(RESIN, 1.5));
    b.mat(MAT_RESIN);
    for k in 0..13 {
        let (a, h) = (k as f32 * 2.4, hash2(k, 5));
        let (c, s) = (a.cos(), a.sin());
        b.tube(&[v3(c * 0.4, s * 0.4, 0.72), v3(c * 1.0, s * 1.05, 0.50), v3(c * (1.5 + h * 0.5), s * (1.5 + h * 0.6), 0.05)], 0.17, 0.05, 6, mul_rgb(RESIN, 1.0 + h));
    }
    b.mat(MAT_GLOW);
    for k in 0..9 {
        let (a, h) = (k as f32 * 2.4 + 0.7, hash2(k, 15));
        b.blob(v3(a.cos() * 0.62 * h.sqrt() * 1.2, a.sin() * 0.7 * h.sqrt() * 1.2, 0.74 - 0.12 * h), Vec3::splat(0.10 + 0.09 * h), 2.0, Quat::IDENTITY, 8, [0.90, 0.34, 0.06]);
    }
    b.finish_raw()
}

/// Steam mains, from the three valves to the gate of the hall.
pub fn pipes() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let [p, q, s] = PLUGS.map(|p| p.0);
    let runs: [&[Vec3]; 3] = [
        &[v3(53.3, 0.0, p.z), v3(53.3, 8.2, p.z), v3(53.3, 8.2, -5.2), v3(43.0, 8.2, -5.2), v3(43.0, 5.0, -5.2)],
        &[v3(q.x, 0.0, 61.3), v3(q.x, 6.1, 61.3), v3(q.x, 6.1, 25.0), v3(q.x, 8.8, 24.0), v3(q.x, 8.8, -5.1), v3(q.x, 5.0, -5.1)],
        &[v3(77.3, 0.0, s.z), v3(77.3, 6.8, s.z), v3(51.0, 6.8, s.z), v3(51.0, 7.4, -5.0), v3(37.0, 7.4, -5.0), v3(37.0, 5.0, -5.0)],
    ];
    for run in runs {
        for w in run.windows(2) {
            b.cyl(w[0], w[1], 0.34, 0.34, 10, BRONZE);
            let d = w[0].distance(w[1]);
            for k in 1..(d / 3.0) as i32 {
                let c = w[0].lerp(w[1], k as f32 * 3.0 / d);
                let n = (w[1] - w[0]) / d;
                b.cyl(c - n * 0.12, c + n * 0.12, 0.44, 0.44, 10, mul_rgb(BRONZE, 1.6));
            }
        }
        for &c in &run[1..run.len() - 1] {
            b.blob(c, Vec3::splat(0.46), 2.0, Quat::IDENTITY, 10, mul_rgb(BRONZE, 1.3));
        }
    }
    // The valves that the growths hide
    for (p, out) in PLUGS {
        let n = flat(out, 0.0);
        let turn = Quat::from_rotation_y(out.x.atan2(out.y));
        let c = p - n * 0.15;
        let ring: Vec<(Vec3, f32, Rgb)> = (0..=18).map(|k| { let a = k as f32 / 18.0 * TAU; (c + n * 0.42 + turn * v3(a.cos() * 0.72, a.sin() * 0.72, 0.0), 0.07, mul_rgb([0.42, 0.06, 0.03], 1.0)) }).collect();
        b.mat(MAT_PAINT);
        b.tube_c(&ring, 6, false);
        for k in 0..3 {
            let a = k as f32 / 3.0 * PI;
            let d = turn * v3(a.cos() * 0.72, a.sin() * 0.72, 0.0);
            b.cyl(c + n * 0.42 - d, c + n * 0.42 + d, 0.045, 0.045, 6, [0.42, 0.06, 0.03]);
        }
        b.mat(MAT_GUNMETAL);
        b.cyl(c - n * 0.2, c + n * 0.5, 0.20, 0.16, 8, mul_rgb(BRONZE, 1.4));
    }
    b.finish_raw()
}

/// Water of the grotto, that barely covers the boots.
pub fn water() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WATER);
    let r = &ROOMS[GROTTO];
    let (lo, n) = (r.min + THICK, (r.max - r.min - THICK * 2.0) / 2.0);
    for i in 0..n.x as i32 {
        for j in 0..n.y as i32 {
            let step = (r.max - r.min - THICK * 2.0) / n.floor();
            let a = lo + step * Vec2::new(i as f32, j as f32);
            let z = a + step;
            b.quad([flat(a, 0.09), flat(Vec2::new(z.x, a.y), 0.09), flat(z, 0.09), flat(Vec2::new(a.x, z.y), 0.09)], srgb(0.06, 0.17, 0.16), Vec3::Y);
        }
    }
    b.finish_raw()
}
