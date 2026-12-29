//! Letters, flags and posters made of flat quads: signs of WALL STREET. All the brands are made up.

use glam::Vec3;

use wiel_engine::mesh::builder::*;

const LETTERS: [[u8; 7]; 26] = [
    [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
    [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
    [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
    [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
    [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
    [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
    [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
    [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
    [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
    [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
    [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
    [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
    [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
    [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
    [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
    [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
    [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
    [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
    [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
    [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
    [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
    [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
    [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
    [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
];

const DIGITS: [[u8; 7]; 10] = [
    [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
    [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
    [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
    [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
    [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
    [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
    [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
    [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
    [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
    [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
];

pub fn glyph(c: u8) -> [u8; 7] {
    match c {
        b'A'..=b'Z' => LETTERS[(c - b'A') as usize],
        b'0'..=b'9' => DIGITS[(c - b'0') as usize],
        b'%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        _ => [0; 7],
    }
}

/// One line of capitals `h` tall, centered over `o`. `r` is the reader's right and `up` the top.
pub fn text(b: &mut MeshBuilder, s: &str, o: Vec3, r: Vec3, up: Vec3, h: f32, col: Rgb) {
    let (px, n) = (h / 7.0, r.cross(up));
    let left = -(s.len() as f32 * 6.0 - 1.0) * 0.5;
    let at = |x: f32, y: f32| o + r * (x * px) + up * (y * px);
    for (k, c) in s.bytes().enumerate() {
        let x0 = left + k as f32 * 6.0;
        for (row, bits) in glyph(c).into_iter().enumerate() {
            let y = 6.0 - row as f32;
            let mut x = 0;
            while x < 5 {
                let run = (x..5).take_while(|i| bits & (0x10 >> i) != 0).count();
                if run > 0 {
                    let (a, z) = (x0 + x as f32, x0 + (x + run) as f32);
                    b.quad([at(a, y), at(z, y), at(z, y + 1.0), at(a, y + 1.0)], col, n);
                }
                x += run.max(1);
            }
        }
    }
}

/// Stars and stripes `w` wide, hanging from its top left corner `o`.
pub fn flag(b: &mut MeshBuilder, o: Vec3, r: Vec3, up: Vec3, w: f32, h: f32) {
    let n = r.cross(up);
    // Two folds, so it does not look like a board
    let at = |u: f32, v: f32, d: f32| o + r * (u * w) - up * (v * h) + n * (d + 0.035 * w * (u * 9.0 + v * 1.5).sin());
    const PLEATS: usize = 10;
    let mut patch = |u: [f32; 2], v: [f32; 2], d: f32, col: Rgb, pleats: usize| {
        for k in 0..pleats {
            let (a, z) = (u[0] + (u[1] - u[0]) * k as f32 / pleats as f32, u[0] + (u[1] - u[0]) * (k + 1) as f32 / pleats as f32);
            b.quad([at(a, v[1], d), at(z, v[1], d), at(z, v[0], d), at(a, v[0], d)], col, n);
        }
    };
    for k in 0..13 {
        let col = if k % 2 == 0 { srgb(0.62, 0.10, 0.13) } else { srgb(0.80, 0.79, 0.75) };
        patch([0.0, 1.0], [k as f32 / 13.0, (k + 1) as f32 / 13.0], 0.0, col, PLEATS);
    }
    patch([0.0, 0.4], [0.0, 7.0 / 13.0], 0.02, srgb(0.13, 0.17, 0.36), 4);
    for i in 0..6 {
        for j in 0..5 {
            let (u, v) = (0.03 + i as f32 * 0.062, 0.04 + j as f32 * 0.10);
            patch([u, u + 0.026], [v, v + 0.045], 0.035, srgb(0.85, 0.85, 0.82), 1);
        }
    }
}

/// Printed ad on a wall that faces +Z: `o` is its bottom left corner.
pub fn poster(b: &mut MeshBuilder, kind: usize, o: Vec3, w: f32, h: f32) {
    let at = |u: f32, v: f32, d: f32| o + v3(u * w, v * h, d);
    let rect = |b: &mut MeshBuilder, u0: f32, v0: f32, u1: f32, v1: f32, d: f32, c: Rgb| b.quad([at(u0, v0, d), at(u1, v0, d), at(u1, v1, d), at(u0, v1, d)], c, Vec3::Z);
    let line = |b: &mut MeshBuilder, s: &str, u: f32, v: f32, k: f32, c: Rgb| {
        // Never wider than the paper
        let size = (k * h).min(0.90 * w * 7.0 / (s.len() as f32 * 6.0));
        text(b, s, at(u, v, 0.03), Vec3::X, Vec3::Y, size, c);
    };
    let (ink, paper, red) = (srgb(0.09, 0.09, 0.10), srgb(0.80, 0.78, 0.72), srgb(0.66, 0.09, 0.09));
    rect(b, -0.02, -0.03, 1.02, 1.03, -0.02, srgb(0.16, 0.16, 0.17));
    match kind % 5 {
        0 => {
            rect(b, 0.0, 0.0, 1.0, 1.0, 0.0, ink);
            line(b, "BLACK", 0.5, 0.66, 0.25, paper);
            line(b, "FRIDAY", 0.5, 0.36, 0.25, paper);
            rect(b, 0.0, 0.06, 1.0, 0.28, 0.015, red);
            line(b, "70% OFF TODAY", 0.5, 0.11, 0.12, paper);
        }
        1 => {
            rect(b, 0.0, 0.0, 1.0, 1.0, 0.0, paper);
            line(b, "ALL YOU NEED", 0.5, 0.74, 0.13, ink);
            line(b, "IS A GOOD", 0.5, 0.54, 0.13, ink);
            line(b, "COFFEE", 0.36, 0.22, 0.20, red);
            // Cup
            rect(b, 0.72, 0.14, 0.92, 0.42, 0.015, srgb(0.45, 0.27, 0.15));
            rect(b, 0.70, 0.40, 0.94, 0.46, 0.02, ink);
        }
        2 => {
            rect(b, 0.0, 0.0, 1.0, 1.0, 0.0, red);
            rect(b, 0.05, 0.12, 0.95, 0.52, 0.015, paper);
            line(b, "GRID", 0.5, 0.60, 0.28, paper);
            line(b, "SPORTS TV", 0.5, 0.24, 0.17, ink);
        }
        3 => {
            // A face looking out of the dark
            rect(b, 0.0, 0.0, 1.0, 1.0, 0.0, srgb(0.17, 0.19, 0.22));
            let skin = srgb(0.52, 0.47, 0.43);
            for k in 0..9 {
                let y = -1.0 + k as f32 * 0.25;
                let half = (1.0f32 - (y * 0.92).powi(2)).max(0.0).sqrt() * 0.17;
                rect(b, 0.27 - half, 0.52 + y * 0.40 - 0.05, 0.27 + half, 0.52 + y * 0.40 + 0.055, 0.015, skin);
            }
            for x in [0.20f32, 0.34] {
                rect(b, x - 0.035, 0.56, x + 0.035, 0.63, 0.03, ink);
            }
            rect(b, 0.21, 0.29, 0.33, 0.33, 0.03, srgb(0.40, 0.12, 0.12));
            line(b, "NIGHT", 0.73, 0.58, 0.14, paper);
            line(b, "SHIFT", 0.73, 0.38, 0.14, paper);
        }
        _ => {
            rect(b, 0.0, 0.0, 1.0, 1.0, 0.0, srgb(0.16, 0.30, 0.48));
            rect(b, 0.0, 0.0, 1.0, 0.30, 0.015, srgb(0.78, 0.60, 0.20));
            line(b, "HUDSON", 0.5, 0.62, 0.22, paper);
            line(b, "MOTORS", 0.5, 0.36, 0.20, paper);
            line(b, "NO MONEY DOWN", 0.5, 0.09, 0.11, ink);
        }
    }
    // Torn corner and grime
    rect(b, 0.88, 0.0, 1.0, 0.09, 0.04, srgb(0.42, 0.41, 0.38));
    rect(b, 0.0, 0.93, 0.07, 1.0, 0.04, srgb(0.40, 0.39, 0.37));
}
