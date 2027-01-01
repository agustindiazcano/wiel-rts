//! WEST HALL service corridor. These finish surfaces follow the authored wall pieces,
//! including the generator opening. The station plan supplies all gameplay geometry.

use glam::{Vec2, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::{Face, text};
use crate::game::world::hollow::{self, LampKind, Piece, Room, WEST_HALL};

pub(super) const START: f32 = 12.0;
const END: f32 = 31.0;
const FRAMES: [f32; 4] = [13.32, 18.45, 24.15, 29.70];
const VOID: Rgb = [0.018, 0.021, 0.022];
const CHASSIS: Rgb = [0.21, 0.23, 0.22];
const EDGE: Rgb = [0.29, 0.30, 0.27];
const PANEL: Rgb = [0.34, 0.37, 0.33];
const CABLE: Rgb = [0.071, 0.079, 0.077];
const HEAT_PIPE: Rgb = [0.27, 0.16, 0.085];
const MARKING: Rgb = [0.44, 0.30, 0.07];

pub(super) fn original_section(r: &Room) -> Room {
    Room { name: r.name, min: r.min, max: Vec2::new(r.max.x, START), style: r.style, h: r.h }
}

pub(super) fn wall(b: &mut MeshBuilder, r: &Room, piece: &Piece) {
    let face = Face::of(piece);
    let len = piece.a.distance(piece.b);
    if len < 0.045 {
        return;
    }
    let finish = b.mark();
    let count = (len / 1.47).round().max(1.0) as usize;
    let pitch = len / count as f32;
    b.mat(MAT_MOLDED);
    face.quad(b, (0.0, len), (0.0, 0.0), (r.h, 0.0), VOID);
    for i in 0..count {
        let start = i as f32 * pitch;
        let a = start + 0.021;
        let z = start + pitch - 0.021;
        let rough = hash2((piece.a.y * 10.0) as i32 + i as i32, (piece.a.x * 4.0) as i32);
        let tone = 0.85 + 0.22 * rough;
        b.mat(MAT_GUNMETAL);
        face.block(b, (a, z), (0.045, 0.41), 0.115, mul_rgb(CHASSIS, tone));
        face.block(b, (a, z), (2.53, 3.36), 0.085, mul_rgb(CHASSIS, tone * 0.88));
        b.mat(MAT_PAINT);
        face.quad(b, (a, z), (0.43, 0.026), (0.52, 0.092), mul_rgb(PANEL, tone * 0.7));
        face.quad(b, (a, z), (0.52, 0.092), (2.41, 0.092), mul_rgb(PANEL, tone));
        face.quad(b, (a, z), (2.41, 0.092), (2.53, 0.032), mul_rgb(EDGE, tone));
        if pitch >= 0.62 {
            b.mat(MAT_ANODIZED);
            face.quad(b, (a + 0.075, z - 0.075), (0.79, 0.095), (2.17, 0.095), mul_rgb(CHASSIS, tone * 0.82));
            face.quad(b, (a + 0.103, z - 0.103), (0.82, 0.098), (2.14, 0.098), mul_rgb(PANEL, tone * 0.91));
            for u in [a + 0.12, z - 0.12] {
                for y in [0.87, 2.09] {
                    let head = face.at(u, y, 0.100);
                    b.cyl(head, face.at(u, y, 0.108), 0.016, 0.016, 6, EDGE);
                }
            }
        }
        // Captive raceway and kick rail, interrupted by each door.
        b.mat(MAT_GUNMETAL);
        face.block(b, (start, start + pitch), (0.17, 0.235), 0.139, EDGE);
        face.block(b, (start, start + pitch), (2.50, 2.58), 0.121, EDGE);
    }
    b.paint(finish, |p, n, tint| {
        let deposits = fbm3(v3(p.x * 3.0, p.y * 1.2, p.z * 4.1), 3);
        let wash = smooth(0.40, 0.68, deposits) * (1.0 - smooth(0.20, 1.1, p.y)) * 0.36;
        let return_streak = smooth(0.56, 0.76, fbm3(v3(p.x * 9.0, p.y * 0.62, p.z * 15.0), 3));
        let edge = 1.0 - 0.20 * (1.0 - smooth(0.05, 0.54, p.y));
        let oxide = if n.y.abs() < 0.25 { return_streak * smooth(2.28, 2.75, p.y) * 0.12 } else { 0.0 };
        mul_rgb(lerp_rgb(tint, [0.16, 0.088, 0.044], oxide), edge * (1.0 - wash))
    });
}

fn steel_box(b: &mut MeshBuilder, x: f32, y: f32, z: f32, dims: Vec3, col: Rgb) {
    b.bx(Vec3::new(x, y, z), dims, col);
}

fn cross_section(b: &mut MeshBuilder, at: f32, width: f32, outer: &[Vec2], inner: &[Vec2], color: Rgb) {
    let p = |v: Vec2, z| Vec3::new(v.x, v.y, z);
    for i in 0..outer.len() - 1 {
        let ends = [outer[i], outer[i + 1], inner[i + 1], inner[i]];
        for side in [-1.0, 1.0] {
            b.quad(ends.map(|v| p(v, at + side * width * 0.5)), mul_rgb(color, 0.93 + side * 0.07), Vec3::Z * side);
        }
        let [a, z] = [inner[i], inner[i + 1]];
        let normal = (a - z).perp().normalize_or_zero();
        b.quad([p(a, at - width * 0.5), p(z, at - width * 0.5), p(z, at + width * 0.5), p(a, at + width * 0.5)],
            mul_rgb(color, 0.65), Vec3::new(normal.x, normal.y, 0.0));
    }
}

pub(super) fn ceiling(b: &mut MeshBuilder, room: &Room) {
    let mid = room.middle().x;
    for i in 0..8 {
        let z = START + (END - START) * (i as f32 + 0.5) / 8.0;
        b.mat(MAT_PAINT);
        steel_box(b, mid, 3.39, z, v3(4.72, 0.065, (END - START) / 8.0 - 0.025), [0.14, 0.16, 0.158]);
        b.mat(MAT_MOLDED);
        steel_box(b, mid, 3.30, z, v3(1.22, 0.052, 2.27), [0.095, 0.109, 0.109]);
    }
    let outer = [(-27.86, 0.02), (-27.86, 2.78), (-27.86, 3.37), (-23.14, 3.37), (-23.14, 2.78), (-23.14, 0.02)].map(|(x, y)| Vec2::new(x, y));
    let inner = [(-27.62, 0.02), (-27.62, 2.78), (-27.05, 3.13), (-23.95, 3.13), (-23.38, 2.78), (-23.38, 0.02)].map(|(x, y)| Vec2::new(x, y));
    for z in FRAMES {
        b.mat(MAT_GUNMETAL);
        cross_section(b, z, 0.26, &outer, &inner, CHASSIS);
        b.mat(MAT_ANODIZED);
        let seam = inner.map(|p| p.lerp(Vec2::new(mid, 1.2), 0.023));
        cross_section(b, z - 0.093, 0.055, &inner, &seam, EDGE);
        for x in [-27.69, -23.31] {
            b.mat(MAT_PAINT);
            steel_box(b, x, 0.22, z, v3(0.27, 0.43, 0.41), CHASSIS);
        }
    }
    // Supply goes over the generator. Return and cable trays occupy the opposite service run.
    b.mat(MAT_GUNMETAL);
    steel_box(b, -23.74, 3.06, 21.50, v3(0.69, 0.36, END - START), CHASSIS);
    b.mat(MAT_ANODIZED);
    for z in [12.2, 15.9, 19.6, 23.3, 27.0, 30.7] {
        steel_box(b, -23.74, 3.06, z, v3(0.74, 0.41, 0.069), EDGE);
    }
    for (x, y, radius, tint) in [(-26.68, 2.99, 0.113, EDGE), (-26.99, 2.91, 0.076, HEAT_PIPE), (-26.45, 3.09, 0.049, CHASSIS)] {
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(x, y, START), v3(x, y, END), radius, radius, 14, tint);
        for z in FRAMES {
            b.cyl(v3(x, y, z - 0.055), v3(x, y, z + 0.055), radius + 0.025, radius + 0.025, 12, EDGE);
            steel_box(b, x, (3.34 + y) * 0.5, z, v3(0.075, 3.34 - y, 0.10), CHASSIS);
        }
    }
    b.mat(MAT_MOLDED);
    for i in 0..5 {
        let x = -25.02 + i as f32 * 0.047;
        b.cyl(v3(x, 3.20 - i as f32 * 0.013, START), v3(x, 3.20 - i as f32 * 0.013, END), 0.021, 0.021, 7, CABLE);
    }
    b.mat(MAT_GUNMETAL);
    for i in 0..16 {
        steel_box(b, -24.92, 3.14, START + 0.45 + i as f32 * 1.18, v3(0.42, 0.038, 0.092), EDGE);
    }
    for (p, dir) in hollow::SERVICE_OUTLETS {
        b.mat(MAT_GUNMETAL);
        let joint = p - dir * 0.24;
        b.cyl(joint + Vec3::Y * 0.25, joint, 0.065, 0.065, 12, EDGE);
        b.cyl(joint, p, 0.065, 0.083, 14, HEAT_PIPE);
        b.mat(MAT_MOLDED);
        b.cyl(p, p + dir * 0.009, 0.052, 0.052, 12, VOID);
        b.mat(MAT_ANODIZED);
        b.cyl(p - dir * 0.057, p - dir * 0.028, 0.094, 0.094, 12, EDGE);
    }
    for lamp in hollow::lamps().filter(|lamp| lamp.room == WEST_HALL && lamp.kind == LampKind::Industrial && lamp.pos.z >= START) {
        let p = lamp.pos;
        b.mat(MAT_GUNMETAL);
        b.bx(p + Vec3::Y * 0.083, v3(0.57, 0.20, 1.48), CHASSIS);
        b.mat(MAT_MOLDED);
        for x in [-0.19, 0.19] {
            b.bx(p + v3(x, -0.014, 0.0), v3(0.11, 0.10, 1.24), VOID);
        }
        b.mat(MAT_ANODIZED);
        for z in [-0.63, 0.63] {
            b.bx(p + v3(0.0, -0.024, z), v3(0.45, 0.091, 0.09), EDGE);
        }
    }
}

pub(super) fn wall_fixtures(b: &mut MeshBuilder) {
    for lamp in hollow::lamps().filter(|lamp| lamp.room == WEST_HALL && lamp.kind == LampKind::Emergency && lamp.pos.z >= START) {
        let p = lamp.pos;
        let side = if p.x < -25.5 { 1.0 } else { -1.0 };
        b.mat(MAT_GUNMETAL);
        b.bx(p - Vec3::X * side * 0.08, v3(0.31, 0.24, 0.35), CHASSIS);
        for z in [-0.16, 0.16] {
            b.bx(p + v3(0.025 * side, 0.0, z), v3(0.22, 0.28, 0.044), EDGE);
        }
        b.mat(MAT_MOLDED);
        b.cyl(p + v3(-0.10 * side, 0.1, 0.0), v3(p.x - 0.10 * side, 3.12, p.z), 0.019, 0.019, 7, CABLE);
    }
    // Removable louvers on the supply plenum and the generator control junction.
    for (x, y, z, side) in [(-23.25, 2.72, 26.80, -1.0), (-23.25, 2.69, 17.46, -1.0), (-27.75, 2.69, 21.72, 1.0)] {
        b.mat(MAT_GUNMETAL);
        steel_box(b, x, y, z, v3(0.14, 0.43, 0.89), EDGE);
        b.mat(MAT_MOLDED);
        steel_box(b, x + side * 0.077, y, z, v3(0.022, 0.35, 0.76), VOID);
        b.mat(MAT_ANODIZED);
        for i in 0..5 {
            steel_box(b, x + side * 0.102, y - 0.134 + i as f32 * 0.067, z, v3(0.078, 0.035, 0.74), CHASSIS);
        }
    }
    b.mat(MAT_PAINT);
    steel_box(b, -23.25, 1.48, 23.18, v3(0.19, 0.58, 0.49), CHASSIS);
    b.mat(MAT_MOLDED);
    steel_box(b, -23.36, 1.48, 23.18, v3(0.06, 0.47, 0.38), VOID);
    b.mat(MAT_PAINT);
    text(b, "POWER", v3(-23.397, 1.58, 23.18), Vec3::Z, Vec3::Y, 0.080, EDGE);
    for z in [23.05, 23.18, 23.31] {
        b.mat(MAT_ANODIZED);
        b.cyl(v3(-23.385, 1.43, z), v3(-23.429, 1.43, z), 0.028, 0.026, 7, MARKING);
        b.mat(MAT_MOLDED);
        b.cyl(v3(-23.33, 1.8, z), v3(-23.33, 3.06, z), 0.025, 0.025, 8, CABLE);
    }
}

fn deck(b: &mut MeshBuilder, x0: f32, x1: f32, z0: f32, z1: f32, y: f32, tint: Rgb) {
    b.quad([v3(x0, y, z0), v3(x0, y, z1), v3(x1, y, z1), v3(x1, y, z0)], tint, Vec3::Y);
}

pub(super) fn floor(b: &mut MeshBuilder) {
    b.mat(MAT_MOLDED);
    deck(b, -28.0, -23.0, START, END, -0.026, VOID);
    for i in 0..13 {
        let a = START + i as f32 * (END - START) / 13.0 + 0.013;
        let z = a + (END - START) / 13.0 - 0.026;
        b.mat(MAT_GUNMETAL);
        let tint = mul_rgb(CHASSIS, 0.79 + 0.19 * hash2(i, 4));
        deck(b, -27.97, -26.18, a, z, 0.002, tint);
        deck(b, -24.82, -23.03, a, z, 0.002, mul_rgb(tint, 0.94));
    }
    b.mat(MAT_ANODIZED);
    for x in [-26.21, -24.79] {
        steel_box(b, x, 0.004, 21.5, v3(0.085, 0.036, END - START), EDGE);
    }
    for i in 0..190 {
        let z = START + 0.055 + i as f32 * 0.10;
        steel_box(b, -25.5, -0.001, z, v3(1.31, 0.034, 0.021), mul_rgb(EDGE, 0.68));
    }
    for x in [-25.97, -25.5, -25.03] {
        steel_box(b, x, 0.003, 21.5, v3(0.024, 0.031, END - START), CHASSIS);
    }
    // Condensate follows the long floor seams below the two service outlets.
    for (outlet, dir) in hollow::SERVICE_OUTLETS {
        let center = Vec2::new(outlet.x + 0.56 * dir.x, outlet.z + 0.70 * dir.z);
        for (offset, radius) in [(Vec2::ZERO, Vec2::new(0.37, 1.13)), (Vec2::new(-0.22 * dir.x, -0.9), Vec2::new(0.23, 0.52))] {
            damp_patch(b, center + offset, radius);
        }
    }
    b.mat(MAT_PAINT);
    for x in [-26.29, -24.71] {
        for i in 0..6 {
            let z = 12.5 + i as f32 * 3.17;
            deck(b, x - 0.025, x + 0.025, z, z + 2.30, 0.005, MARKING);
        }
    }
}

/// A shallow wet film over the deck. Its smooth material reflects the local lighting.
fn damp_patch(b: &mut MeshBuilder, center: Vec2, radius: Vec2) {
    b.mat(MAT_ANODIZED);
    let mark = b.mark();
    let pin = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / 14.0;
        let rim = 0.85 + 0.15 * (angle * 5.0 + center.y).cos();
        let p = center + radius * Vec2::new(angle.cos(), angle.sin()) * rim;
        v3(p.x, 0.008, p.y)
    };
    for i in 0..14 {
        b.tri(v3(center.x, 0.008, center.y), pin(i), pin(i + 1), CHASSIS, Vec3::Y);
    }
    b.paint(mark, |p, _, _| {
        let r = ((Vec2::new(p.x, p.z) - center) / radius).length();
        lerp_rgb([0.075, 0.093, 0.103], mul_rgb(CHASSIS, 0.78), smooth(0.09, 0.9, r))
    });
}
