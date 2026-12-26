//! WALL STREET: street layout, ground and buildings. Buildings face +Z: the front is the plane
//! z = 0, the body goes back from there, and the base is y = 0.

use glam::{Mat4, Quat, Vec2, Vec3};

use super::lettering::{flag, poster, text};
use super::panes::{PANE, WIDEST};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;

/// Half width of the avenue, which runs along Z.
pub const AVE_HALF: f32 = 12.0;
/// Center and half width of the two cross streets.
pub const CROSS: (f32, f32) = (34.0, 10.0);
pub const NORTH: (f32, f32) = (82.0, 8.0);
/// Center and half width, on both sides, of the streets that join them.
pub const SIDE: (f32, f32) = (64.0, 8.0);
pub const SIDEWALK: f32 = 5.0;
pub const CURB_H: f32 = 0.15;
pub const HALF: f32 = 150.0;
/// Curb of the square in front of the exchange, where the cross street ends.
pub const EXCHANGE_CURB: f32 = -91.0;

/// Raised blocks as (min, max).
pub const BLOCKS: [(Vec2, Vec2); 9] = {
    const fn r(x0: f32, z0: f32, x1: f32, z1: f32) -> (Vec2, Vec2) {
        (Vec2::new(x0, z0), Vec2::new(x1, z1))
    }
    const S: f32 = CROSS.0 - CROSS.1;
    const M0: f32 = CROSS.0 + CROSS.1;
    const M1: f32 = NORTH.0 - NORTH.1;
    const N: f32 = NORTH.0 + NORTH.1;
    const I: f32 = SIDE.0 - SIDE.1;
    const O: f32 = SIDE.0 + SIDE.1;
    [
        r(AVE_HALF, -HALF, HALF, S),
        r(-HALF, -HALF, -AVE_HALF, S),
        r(AVE_HALF, M0, I, M1),
        r(-I, M0, -AVE_HALF, M1),
        r(O, M0, HALF, M1),
        r(-HALF, M0, -O, M1),
        r(AVE_HALF, N, HALF, HALF),
        r(-HALF, N, -AVE_HALF, HALF),
        r(-HALF, S, EXCHANGE_CURB, M0),
    ]
};

pub fn on_block(x: f32, z: f32) -> bool {
    BLOCKS.iter().any(|(a, b)| x > a.x && x < b.x && z > a.y && z < b.y)
}

pub fn height(x: f32, z: f32) -> f32 {
    if on_block(x, z) { CURB_H } else { 0.0 }
}

// ---------------------------------------------------------------------------------- ground

const ASPHALT: Rgb = [0.062, 0.062, 0.064];
const PAVING: Rgb = [0.21, 0.205, 0.19];
const WHITE: Rgb = [0.50, 0.50, 0.47];
const YELLOW: Rgb = [0.52, 0.38, 0.06];

/// Asphalt with patches, cracks, manholes and litter; sidewalks, lane paint and crosswalks.
pub fn ground() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let flat = |b: &mut MeshBuilder, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, c: Rgb| {
        b.quad([v3(x0, y, z0), v3(x0, y, z1), v3(x1, y, z1), v3(x1, y, z0)], c, Vec3::Y);
    };
    let n = 60;
    let step = 2.0 * HALF / n as f32;
    let m = b.mark();
    for i in 0..n {
        for j in 0..n {
            let (x, z) = (-HALF + i as f32 * step, -HALF + j as f32 * step);
            if on_block(x, z) && on_block(x + step, z + step) && on_block(x, z + step) && on_block(x + step, z) {
                continue;
            }
            flat(&mut b, x, z, x + step, z + step, 0.0, ASPHALT);
        }
    }
    b.paint(m, |p, _, c| mul_rgb(c, 0.75 + 0.75 * fbm3(p * 0.09 + Vec3::splat(3.0), 3)));

    for (lo, hi) in BLOCKS {
        let (c, s) = ((lo + hi) * 0.5, hi - lo);
        b.bx(v3(c.x, CURB_H * 0.5, c.y), v3(s.x, CURB_H, s.y), PAVING);
        let y = CURB_H + 0.012;
        // Granite curb and paving joints on the edges that somebody can see
        let (curb, joint) = (mul_rgb(PAVING, 1.25), mul_rgb(PAVING, 0.62));
        let near = 100.0;
        let slabs = |b: &mut MeshBuilder, along_x: bool, edge: f32, inward: f32, from: f32, to: f32| {
            let mut put = |u0: f32, w0: f32, u1: f32, w1: f32, c: Rgb| {
                let (w0, w1) = (edge + inward * w0, edge + inward * w1);
                let (w0, w1) = (w0.min(w1), w0.max(w1));
                if along_x { flat(b, u0, w0, u1, w1, y, c) } else { flat(b, w0, u0, w1, u1, y, c) }
            };
            put(from, 0.0, to, 0.28, curb);
            put(from, 2.6, to, 2.65, joint);
            let mut u = from + 1.7;
            while u < to {
                put(u - 0.025, 0.28, u + 0.025, SIDEWALK, joint);
                // Some slabs were replaced or stained
                let h = hash2(u as i32 * 3 + edge as i32, inward as i32);
                if h < 0.22 {
                    put(u + 0.03, 0.30, (u + 1.65).min(to), 2.58, mul_rgb(PAVING, 0.72 + h));
                } else if h > 0.86 {
                    put(u + 0.03, 2.67, (u + 1.65).min(to), SIDEWALK, mul_rgb(PAVING, h * 1.25));
                }
                u += 1.7;
            }
        };
        let (x0, x1, z0, z1) = (lo.x.max(-near), hi.x.min(near), lo.y.max(-near), hi.y.min(near));
        for (along_x, edge, inward, from, to) in [(true, lo.y, 1.0, x0, x1), (true, hi.y, -1.0, x0, x1), (false, lo.x, 1.0, z0, z1), (false, hi.x, -1.0, z0, z1)] {
            if edge.abs() < near && from < to {
                slabs(&mut b, along_x, edge, inward, from, to);
            }
        }
    }

    // The slab of the outpost, and the worn concrete of the checkpoint
    for (x0, z0, x1, z1) in [(-9.0f32, -2.0f32, 9.0f32, 18.6f32), (-7.0, -88.0, 7.0, -50.0)] {
        let (mut z, d) = (z0, 3.4);
        while z < z1 {
            let mut x = x0;
            while x < x1 {
                let k = 0.62 + 0.35 * hash2(x as i32 + 40, z as i32);
                flat(&mut b, x + 0.03, z + 0.03, (x + 3.0).min(x1) - 0.03, (z + d).min(z1) - 0.03, 0.010, mul_rgb(PAVING, k));
                x += 3.0;
            }
            z += d;
        }
    }

    // Lane paint. `u` runs along the road and `w` across it.
    let y = 0.020;
    let mark = |b: &mut MeshBuilder, along_z: bool, c: f32, u0: f32, w0: f32, u1: f32, w1: f32, col: Rgb| {
        if along_z { flat(b, c + w0, u0, c + w1, u1, y, col) } else { flat(b, u0, c + w0, u1, c + w1, y, col) }
    };
    let roads: [(bool, f32, f32, f32, f32, &[(f32, f32)]); 5] = [
        (true, 0.0, AVE_HALF, -120.0, 120.0, &[CROSS, NORTH]),
        (false, CROSS.0, CROSS.1, EXCHANGE_CURB, 120.0, &[(0.0, AVE_HALF), (SIDE.0, SIDE.1), (-SIDE.0, SIDE.1)]),
        (false, NORTH.0, NORTH.1, -120.0, 120.0, &[(0.0, AVE_HALF), (SIDE.0, SIDE.1), (-SIDE.0, SIDE.1)]),
        (true, SIDE.0, SIDE.1, CROSS.0 + CROSS.1, NORTH.0 - NORTH.1, &[]),
        (true, -SIDE.0, SIDE.1, CROSS.0 + CROSS.1, NORTH.0 - NORTH.1, &[]),
    ];
    for (along_z, c, half, from, to, cuts) in roads {
        let clear = |u: f32| cuts.iter().all(|k| (u - k.0).abs() > k.1 + 5.6);
        let mut u = from;
        while u < to {
            let paved = along_z && c == 0.0 && (u > -4.0 && u < 18.0 || u < -49.0);
            if clear(u) && clear(u + 3.0) && !paved {
                for w in [-0.24f32, 0.10] {
                    mark(&mut b, along_z, c, u, w, u + 3.0, w + 0.14, mul_rgb(YELLOW, 0.7 + 0.5 * hash2(u as i32, w as i32)));
                }
                if (u / 3.0).floor() as i32 % 3 == 0 {
                    for w in [-half * 0.5, half * 0.5] {
                        mark(&mut b, along_z, c, u, w - 0.08, u + 2.6, w + 0.08, mul_rgb(WHITE, 0.6 + 0.5 * hash2(u as i32, 9)));
                    }
                }
            }
            u += 3.0;
        }
        for &(k, h) in cuts {
            for s in [-1.0f32, 1.0] {
                let mut w = -half + 0.7;
                while w < half - 0.7 {
                    let (a, z) = (k + s * (h + 0.8), k + s * (h + 4.4));
                    let wear = 0.55 + 0.55 * hash2((w * 3.0) as i32, (k + s * 7.0 + c) as i32);
                    mark(&mut b, along_z, c, a.min(z), w, a.max(z), w + 0.75, mul_rgb(WHITE, wear));
                    w += 1.55;
                }
                let (a, z) = (k + s * (h + 5.0), k + s * (h + 5.4));
                let lane = if s > 0.0 { (0.3, half - 0.4) } else { (-half + 0.4, -0.3) };
                mark(&mut b, along_z, c, a.min(z), lane.0, a.max(z), lane.1, mul_rgb(WHITE, 0.8));
            }
        }
    }

    // Repairs, oil, manholes, cracks and paper all over the roads
    let mut k = 0;
    let mut placed = 0;
    while placed < 420 && k < 4000 {
        k += 1;
        let p = Vec2::new((hash2(k, 11) - 0.5) * 190.0, (hash2(k, 23) - 0.5) * 190.0);
        if on_block(p.x, p.y) || on_block(p.x + 2.0, p.y + 2.0) || on_block(p.x - 2.0, p.y - 2.0) {
            continue;
        }
        placed += 1;
        let (h, turn) = (hash2(k, 37), hash2(k, 41) * std::f32::consts::TAU);
        let dir = Vec2::from_angle(turn);
        let at = |u: f32, w: f32, y: f32| v3(p.x + dir.x * u - dir.y * w, y, p.y + dir.y * u + dir.x * w);
        match k % 7 {
            0 => {
                let (w, d) = (0.8 + h * 1.3, 0.6 + hash2(k, 5) * 1.2);
                flat(&mut b, p.x - w, p.y - d, p.x + w, p.y + d, 0.014, mul_rgb(ASPHALT, 0.55 + h * 0.9));
            }
            1 | 2 => {
                // Crack
                let mut a = Vec2::ZERO;
                for s in 0..7 {
                    let next = a + Vec2::new(0.45, (hash2(k * 9 + s, 3) - 0.5) * 0.7);
                    let w = 0.035 * (1.0 - s as f32 / 8.0);
                    b.quad([at(a.x, a.y - w, 0.026), at(next.x, next.y - w, 0.026), at(next.x, next.y + w, 0.026), at(a.x, a.y + w, 0.026)], [0.012; 3], Vec3::Y);
                    a = next;
                }
            }
            3 if h < 0.35 => {
                // Manhole
                for s in 0..12 {
                    let q = |i: i32, r: f32, y: f32| v3(p.x + (i as f32 * 0.5236).cos() * r, y, p.y + (i as f32 * 0.5236).sin() * r);
                    b.tri(v3(p.x, 0.030, p.y), q(s, 0.42, 0.030), q(s + 1, 0.42, 0.030), [0.045, 0.043, 0.04], Vec3::Y);
                    b.quad([q(s, 0.42, 0.030), q(s + 1, 0.42, 0.030), q(s + 1, 0.50, 0.030), q(s, 0.50, 0.030)], [0.12, 0.115, 0.11], Vec3::Y);
                }
            }
            4 => {
                // Oil: irregular dark stain
                let q = |s: i32| {
                    let (a, r) = ((s % 9) as f32 * 0.698, 0.5 + 0.8 * hash2(k, 50 + s % 9));
                    at(a.cos() * r, a.sin() * r * 0.7, 0.017)
                };
                for s in 0..9 {
                    b.tri(at(0.0, 0.0, 0.017), q(s), q(s + 1), mul_rgb(ASPHALT, 0.62), Vec3::Y);
                }
            }
            _ => {
                // Litter
                let (w, d) = (0.09 + h * 0.12, 0.07 + h * 0.10);
                b.quad([at(-w, -d, 0.032), at(w, -d, 0.040), at(w, d, 0.034), at(-w, d, 0.050)], mul_rgb([0.42, 0.40, 0.35], 0.5 + h * 0.6), Vec3::Y);
            }
        }
    }
    b.finish_raw()
}

// ------------------------------------------------------------------------------- facades

/// Moves the origin to the middle of a side of a `w` x `d` building, facing out: front, right, back
/// and left. Returns the length of that side.
pub(super) fn face(b: &mut MeshBuilder, side: usize, w: f32, d: f32) -> f32 {
    let (yaw, at, len) = match side {
        0 => (0.0, Vec3::ZERO, w),
        1 => (FRAC_PI_2, v3(w * 0.5, 0.0, -d * 0.5), d),
        2 => (2.0 * FRAC_PI_2, v3(0.0, 0.0, -d), w),
        _ => (-FRAC_PI_2, v3(-w * 0.5, 0.0, -d * 0.5), d),
    };
    b.set_xf(Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), at));
    len
}

/// Rectangle on a plane that faces +Z.
pub(super) fn rect(b: &mut MeshBuilder, x: [f32; 2], y: [f32; 2], z: f32, c: Rgb) {
    b.quad([v3(x[0], y[0], z), v3(x[1], y[0], z), v3(x[1], y[1], z), v3(x[0], y[1], z)], c, Vec3::Z);
}

/// Box against a wall, without the face that touches it.
pub(super) fn slab(b: &mut MeshBuilder, x: [f32; 2], y: [f32; 2], z: [f32; 2], c: Rgb) {
    rect(b, x, y, z[1], c);
    for (k, n) in [(0, Vec3::NEG_X), (1, Vec3::X)] {
        b.quad([v3(x[k], y[0], z[0]), v3(x[k], y[0], z[1]), v3(x[k], y[1], z[1]), v3(x[k], y[1], z[0])], c, n);
    }
    for (k, n) in [(0, Vec3::NEG_Y), (1, Vec3::Y)] {
        b.quad([v3(x[0], y[k], z[0]), v3(x[0], y[k], z[1]), v3(x[1], y[k], z[1]), v3(x[1], y[k], z[0])], c, n);
    }
}

/// Rows of recessed windows on a wall.
#[derive(Copy, Clone)]
pub(super) struct Rows {
    pub(super) y0: f32,
    pub(super) floor: f32,
    pub(super) rows: usize,
    pub(super) cols: usize,
    /// Window width and height, and height of the sill over the floor.
    pub(super) win: (f32, f32),
    pub(super) sill: f32,
    pub(super) depth: f32,
    pub(super) wall: Rgb,
    pub(super) trim: Rgb,
    pub(super) mat: u8,
    pub(super) lit: f32,
    pub(super) seed: i32,
    /// Stone sill and lintel.
    pub(super) dressed: bool,
}

/// Glass with rooms behind it, as many as fit side by side.
pub(super) fn panes(b: &mut MeshBuilder, x: [f32; 2], y: [f32; 2], z: f32, c: Rgb) {
    let n = ((x[1] - x[0]) / WIDEST).ceil().max(1.0);
    b.part(PANE);
    for k in 0..n as usize {
        let at = |k: usize| x[0] + (x[1] - x[0]) * k as f32 / n;
        rect(b, [at(k), at(k + 1)], y, z, c);
    }
    b.part(0);
}

fn glass(b: &mut MeshBuilder, x: [f32; 2], y: [f32; 2], z: f32, h: f32, lit: f32) {
    if h < lit {
        b.mat(MAT_GLOW);
        panes(b, x, y, z, lerp_rgb([0.20, 0.125, 0.045], [0.12, 0.13, 0.12], h / lit));
        b.mat(MAT_PLAIN);
        return;
    }
    b.mat(MAT_PLAIN);
    panes(b, x, y, z, mul_rgb([0.040, 0.054, 0.066], 0.6 + h));
    // Blinds at different heights; a few panes are broken
    let g = (h * 7.31).fract();
    if g < 0.45 {
        let drop = 0.25 + 0.6 * (h * 13.7).fract();
        rect(b, x, [y[1] - (y[1] - y[0]) * drop, y[1]], z + 0.012, mul_rgb([0.24, 0.23, 0.20], 0.5 + g));
    } else if g > 0.93 {
        rect(b, [x[0] + 0.1, x[1] - 0.2], [y[0], (y[0] + y[1]) * 0.5], z + 0.012, [0.006; 3]);
    }
}

pub(super) fn windows(b: &mut MeshBuilder, w: f32, g: Rows) {
    let cw = w / g.cols as f32;
    let mid = |c: usize| -w * 0.5 + (c as f32 + 0.5) * cw;
    let (ww, wh) = g.win;
    for r in 0..g.rows {
        let y = g.y0 + r as f32 * g.floor;
        let (s0, s1) = (y + g.sill, y + g.sill + wh);
        let tone = mul_rgb(g.wall, 0.93 + 0.12 * hash2(r as i32, g.seed));
        b.mat(g.mat);
        rect(b, [-w * 0.5, w * 0.5], [y, s0], 0.0, tone);
        rect(b, [-w * 0.5, w * 0.5], [s1, y + g.floor], 0.0, tone);
        for c in 0..=g.cols {
            let a = if c == 0 { -w * 0.5 } else { mid(c - 1) + ww * 0.5 };
            let z = if c == g.cols { w * 0.5 } else { mid(c) - ww * 0.5 };
            rect(b, [a, z], [s0, s1], 0.0, tone);
        }
        for c in 0..g.cols {
            let (a, z) = (mid(c) - ww * 0.5, mid(c) + ww * 0.5);
            let shade = mul_rgb(g.wall, 0.55);
            b.mat(g.mat);
            for (x, n) in [(a, Vec3::X), (z, Vec3::NEG_X)] {
                b.quad([v3(x, s0, 0.0), v3(x, s0, -g.depth), v3(x, s1, -g.depth), v3(x, s1, 0.0)], shade, n);
            }
            for (v, n, k) in [(s0, Vec3::Y, 1.4), (s1, Vec3::NEG_Y, 0.6)] {
                b.quad([v3(a, v, 0.0), v3(z, v, 0.0), v3(z, v, -g.depth), v3(a, v, -g.depth)], mul_rgb(shade, k), n);
            }
            glass(b, [a, z], [s0, s1], -g.depth, hash2(c as i32 * 5 + g.seed, r as i32 * 3 + g.seed * 7), g.lit);
            // Sash: outline and meeting rail
            b.mat(MAT_PAINT);
            let (f, t) = (-g.depth + 0.04, 0.06);
            for x in [[a, a + t], [z - t, z]] {
                rect(b, x, [s0, s1], f, g.trim);
            }
            let half = (s0 + s1) * 0.5;
            for v in [[s0, s0 + t], [half - t * 0.5, half + t * 0.5], [s1 - t, s1]] {
                rect(b, [a, z], v, f, g.trim);
            }
            if g.dressed {
                b.mat(MAT_CONCRETE);
                let stone = [0.27, 0.25, 0.22];
                slab(b, [a - 0.14, z + 0.14], [s0 - 0.16, s0], [0.0, 0.14], stone);
                slab(b, [a - 0.20, z + 0.20], [s1, s1 + 0.30], [0.0, 0.08], stone);
                slab(b, [(a + z) * 0.5 - 0.12, (a + z) * 0.5 + 0.12], [s1, s1 + 0.38], [0.08, 0.13], mul_rgb(stone, 1.1));
            }
        }
    }
}

/// Horizontal moulding along a wall `w` wide, in steps that stick out more and more.
fn cornice(b: &mut MeshBuilder, w: f32, y: f32, out: f32, h: f32, col: Rgb) {
    for (k, (a, z)) in [(0.0f32, 0.35f32), (0.35, 0.7), (0.7, 1.0)].into_iter().enumerate() {
        let d = out * (k as f32 + 1.0) / 3.0;
        slab(b, [-w * 0.5 - d, w * 0.5 + d], [y + h * a, y + h * z], [0.0, d], mul_rgb(col, 0.9 + 0.08 * k as f32));
    }
}

/// Shop between two pillars: bulkhead, panes, door, sign and awning.
pub(super) fn shop(b: &mut MeshBuilder, x: [f32; 2], h: f32, name: &str, paint: Rgb, awning: Option<Rgb>, k: i32) {
    let (a, z) = (x[0], x[1]);
    let sign = [h - 1.05, h - 0.25];
    b.mat(MAT_PLAIN);
    slab(b, [a, z], sign, [-0.3, 0.10], paint);
    slab(b, [a, z], [sign[1], h], [-0.3, 0.16], mul_rgb(paint, 0.7));
    text(b, name, v3((a + z) * 0.5, sign[0] + 0.18, 0.115), Vec3::X, Vec3::Y, 0.46f32.min((z - a) * 1.05 / name.len() as f32), [0.62, 0.58, 0.48]);
    b.quad([v3(a, 0.0, -0.4), v3(a, sign[0], -0.4), v3(a, sign[0], 0.0), v3(a, 0.0, 0.0)], mul_rgb(paint, 0.5), Vec3::X);
    b.quad([v3(z, 0.0, -0.4), v3(z, sign[0], -0.4), v3(z, sign[0], 0.0), v3(z, 0.0, 0.0)], mul_rgb(paint, 0.5), Vec3::NEG_X);
    let door = a + 1.25;
    slab(b, [door, z], [0.0, 0.55], [-0.4, -0.22], mul_rgb(paint, 0.8));
    glass(b, [door, z], [0.55, sign[0]], -0.36, 0.30 + 0.6 * hash2(k, 71), 0.0);
    glass(b, [a, door], [0.0, sign[0]], -0.40, 0.4, 0.0);
    b.mat(MAT_PAINT);
    let panes = ((z - door) / 1.5).ceil() as usize;
    for i in 0..=panes {
        let u = door + (z - door) * i as f32 / panes as f32;
        slab(b, [u - 0.05, u + 0.05], [0.0, sign[0]], [-0.38, -0.28], mul_rgb(paint, 1.2));
    }
    slab(b, [door, z], [2.35, 2.43], [-0.38, -0.28], mul_rgb(paint, 1.2));
    slab(b, [a + 0.95, a + 1.05], [0.95, 1.25], [-0.4, -0.30], [0.35, 0.30, 0.16]);
    // Sale posters on the glass
    if k % 2 == 0 {
        rect(b, [door + 0.4, door + 1.5], [1.0, 1.7], -0.33, srgb(0.62, 0.10, 0.09));
        text(b, "SALE", v3(door + 0.95, 1.24, -0.315), Vec3::X, Vec3::Y, 0.24, [0.7, 0.68, 0.6]);
    }
    if let Some(col) = awning {
        b.mat(MAT_CLOTH);
        let (top, low, out) = (sign[0] + 0.05, sign[0] - 0.62, 1.25);
        let n = ((z - a) / 0.42) as usize;
        for i in 0..n {
            let (u, v) = (a + (z - a) * i as f32 / n as f32, a + (z - a) * (i + 1) as f32 / n as f32);
            let c = mul_rgb(col, if i % 2 == 0 { 1.0 } else { 0.82 });
            b.quad([v3(u, top, 0.12), v3(v, top, 0.12), v3(v, low, out), v3(u, low, out)], c, v3(0.0, 1.0, 0.6));
            b.quad([v3(u, top - 0.03, 0.12), v3(v, top - 0.03, 0.12), v3(v, low - 0.03, out), v3(u, low - 0.03, out)], mul_rgb(c, 0.4), v3(0.0, -1.0, -0.6));
            // Scalloped edge
            let drop = low - 0.24 - 0.06 * (i % 2) as f32;
            b.quad([v3(u, drop, out + 0.005), v3(v, drop, out + 0.005), v3(v, low, out + 0.005), v3(u, low, out + 0.005)], c, Vec3::Z);
        }
    }
}

/// Iron fire escape: a landing per floor joined by steep stairs, and the drop ladder.
fn fire_escape(b: &mut MeshBuilder, x: f32, y0: f32, floor: f32, floors: usize) {
    b.mat(MAT_GUNMETAL);
    let iron: Rgb = [0.030, 0.028, 0.027];
    let (w, d) = (4.6f32, 1.15f32);
    for f in 0..floors {
        let y = y0 + f as f32 * floor;
        // Slatted deck
        for k in 0..7 {
            let z = 0.10 + k as f32 * (d - 0.1) / 7.0;
            b.bx(v3(x, y, z + 0.05), v3(w, 0.035, 0.10), iron);
        }
        for s in [-1.0f32, 1.0] {
            b.bx(v3(x + s * w * 0.5, y - 0.03, d * 0.5), v3(0.06, 0.10, d), iron);
            // Bracket under the deck
            let (p, q) = (v3(x + s * (w * 0.5 - 0.3), y - 0.75, 0.02), v3(x + s * (w * 0.5 - 0.3), y - 0.05, d - 0.1));
            b.bx_rot((p + q) * 0.5, v3(0.05, 0.05, (q - p).length()), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), iron);
            for v in [0.5f32, 0.95] {
                b.bx(v3(x + s * w * 0.5, y + v, d * 0.5), v3(0.035, 0.035, d), iron);
            }
        }
        for v in [0.5f32, 0.95] {
            b.bx(v3(x, y + v, d), v3(w, 0.035, 0.035), iron);
        }
        for k in 0..=14 {
            b.bx(v3(x - w * 0.5 + w * k as f32 / 14.0, y + 0.48, d), v3(0.022, 0.95, 0.022), iron);
        }
        if f + 1 == floors {
            continue;
        }
        let s = if f % 2 == 0 { 1.0 } else { -1.0 };
        let (p, q) = (v3(x - s * 1.6, y + 0.02, 0.62), v3(x + s * 1.3, y + floor, 0.62));
        let turn = Quat::from_rotation_arc(Vec3::X, (q - p).normalize());
        for e in [-0.27f32, 0.27] {
            b.bx_rot((p + q) * 0.5 + Vec3::Z * e, v3((q - p).length(), 0.13, 0.035), turn, iron);
            b.bx_rot((p + q) * 0.5 + v3(0.0, 0.75, e), v3((q - p).length(), 0.03, 0.03), turn, iron);
        }
        for k in 1..11 {
            b.bx(p.lerp(q, k as f32 / 11.0), v3(0.20, 0.025, 0.54), iron);
        }
    }
    // Drop ladder
    for s in [-0.2f32, 0.2] {
        b.bx(v3(x + 1.6 + s, y0 - 0.9, 1.0), v3(0.035, 2.4, 0.035), iron);
    }
    for k in 0..8 {
        b.bx(v3(x + 1.6, y0 - 2.0 + k as f32 * 0.29, 1.0), v3(0.40, 0.025, 0.025), iron);
    }
}

/// Wooden water tank on steel legs.
fn water_tank(b: &mut MeshBuilder, at: Vec3) {
    b.mat(MAT_GUNMETAL);
    let iron: Rgb = [0.05, 0.045, 0.04];
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            b.bx(at + v3(sx * 1.05, 1.2, sz * 1.05), v3(0.13, 2.4, 0.13), iron);
        }
        b.bx_rot(at + v3(0.0, 1.2, sx * 1.05), v3(3.0, 0.07, 0.07), Quat::from_rotation_z(0.8), iron);
        b.bx_rot(at + v3(sx * 1.05, 1.2, 0.0), v3(0.07, 0.07, 3.0), Quat::from_rotation_x(0.8), iron);
    }
    b.bx(at + v3(0.0, 2.45, 0.0), v3(2.9, 0.14, 2.9), iron);
    b.mat(MAT_WOOD);
    let wood = srgb(0.36, 0.28, 0.21);
    b.cyl(at + v3(0.0, 2.5, 0.0), at + v3(0.0, 5.3, 0.0), 1.50, 1.42, 18, wood);
    b.cyl(at + v3(0.0, 5.3, 0.0), at + v3(0.0, 6.4, 0.0), 1.62, 0.05, 18, mul_rgb(wood, 0.65));
    b.mat(MAT_GUNMETAL);
    for y in [2.9f32, 3.7, 4.5, 5.1] {
        b.cyl(at + v3(0.0, y, 0.0), at + v3(0.0, y + 0.05, 0.0), 1.51, 1.50, 18, iron);
    }
}

/// Flat roof with parapet, stairwell, chimneys and fans.
fn roof(b: &mut MeshBuilder, w: f32, d: f32, y: f32, wall: Rgb, mat: u8, seed: i32) {
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_CONCRETE);
    b.quad([v3(-w * 0.5, y, 0.0), v3(w * 0.5, y, 0.0), v3(w * 0.5, y, -d), v3(-w * 0.5, y, -d)], [0.085, 0.082, 0.078], Vec3::Y);
    b.mat(mat);
    for s in 0..4 {
        let len = face(b, s, w, d);
        b.bx(v3(0.0, y + 0.45, -0.17), v3(len, 0.9, 0.34), wall);
    }
    b.set_xf(Mat4::IDENTITY);
    b.bx(v3(w * 0.24, y + 1.3, -d * 0.62), v3(2.8, 2.6, 3.4), mul_rgb(wall, 0.85));
    b.mat(MAT_PAINT);
    b.bx(v3(w * 0.24, y + 1.0, -d * 0.62 + 1.72), v3(0.95, 2.0, 0.06), [0.10, 0.12, 0.12]);
    for k in 0..4 {
        let (x, z) = ((hash2(k, seed) - 0.6) * w * 0.7, -d * (0.2 + 0.6 * hash2(seed, k + 9)));
        b.bx(v3(x, y + 0.45, z), v3(1.5, 0.9, 1.1), [0.26, 0.26, 0.25]);
        b.cyl(v3(x, y + 0.9, z), v3(x, y + 1.02, z), 0.42, 0.42, 10, [0.07; 3]);
    }
    b.mat(MAT_STONE);
    for k in 0..2 {
        b.bx(v3(-w * 0.5 + 1.2 + k as f32 * w * 0.4, y + 1.1, -d + 0.9), v3(1.0, 2.2, 0.8), mul_rgb(wall, 0.8));
    }
}

/// Width, height and depth of the buildings.
pub const TENEMENT: Vec3 = Vec3::new(16.0, 22.4, 14.0);
pub const BROWNSTONE: Vec3 = Vec3::new(14.0, 19.0, 14.0);
pub const MASONRY: Vec3 = Vec3::new(26.0, 36.0, 20.0);
pub const OFFICE: Vec3 = Vec3::new(30.0, 62.0, 20.0);
/// Depth of the back of the lobby of `OFFICE`.
pub const LOBBY_BACK: f32 = 1.25;
pub const AD_BLOCK: Vec3 = Vec3::new(32.0, 25.0, 20.0);
pub const EXCHANGE: Vec3 = Vec3::new(44.0, 27.0, 20.0);
pub const DECO: Vec3 = Vec3::new(34.0, 140.0, 34.0);
pub const TOWER_SLAB: Vec3 = Vec3::new(30.0, 100.0, 26.0);

/// Five floors of red brick over shops, with its fire escape.
pub fn tenement() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let Vec3 { x: w, z: d, .. } = TENEMENT;
    let brick = srgb(0.47, 0.335, 0.295);
    let (g, floor) = (4.6f32, 3.4f32);
    let rows = Rows { y0: g, floor, rows: 5, cols: 6, win: (1.15, 1.95), sill: 0.75, depth: 0.24, wall: brick, trim: [0.16, 0.15, 0.13], mat: MAT_STONE, lit: 0.05, seed: 3, dressed: true };
    face(&mut b, 0, w, d);
    windows(&mut b, w, rows);
    let (green, rust) = (srgb(0.13, 0.33, 0.25), srgb(0.42, 0.20, 0.15));
    for (k, x) in [[-7.7f32, -2.95], [-2.35, 2.35], [2.95, 7.7]].into_iter().enumerate() {
        shop(&mut b, x, g - 0.3, ["LIQUOR", "PAWN SHOP", "DELI"][k], [rust, srgb(0.22, 0.22, 0.24), green][k], [Some(green), None, Some(green)][k], k as i32);
    }
    b.mat(MAT_CONCRETE);
    for x in [-7.85f32, -2.65, 2.65, 7.85] {
        let half = if x.abs() > 7.0 { 0.15 } else { 0.30 };
        slab(&mut b, [x - half, x + half], [0.0, g - 0.3], [-0.4, 0.12], srgb(0.52, 0.33, 0.28));
    }
    cornice(&mut b, w, g - 0.3, 0.30, 0.42, srgb(0.50, 0.42, 0.36));
    let top = g + floor * 5.0;
    b.mat(MAT_PAINT);
    cornice(&mut b, w, top + 0.1, 0.85, 1.0, srgb(0.30, 0.19, 0.16));
    for k in 0..13 {
        let x = -w * 0.5 + 0.4 + k as f32 * (w - 0.8) / 12.0;
        slab(&mut b, [x - 0.12, x + 0.12], [top - 0.35, top + 0.45], [0.0, 0.42], srgb(0.25, 0.16, 0.14));
    }
    fire_escape(&mut b, 0.0, g + 0.55, floor, 5);
    for s in 1..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_STONE);
        rect(&mut b, [-len * 0.5, len * 0.5], [0.0, g], 0.0, mul_rgb(brick, 0.85));
        windows(&mut b, len, Rows { cols: 3, win: (1.0, 1.7), seed: 10 + s as i32, dressed: false, ..rows });
    }
    roof(&mut b, w, d, top, brick, MAT_STONE, 5);
    water_tank(&mut b, v3(-4.2, top, -5.2));
    b.finish_raw()
}

/// Narrow dark stone house with arched hoods over the windows and a stoop.
pub fn brownstone() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let Vec3 { x: w, z: d, .. } = BROWNSTONE;
    let stone = srgb(0.45, 0.40, 0.36);
    let (g, floor) = (4.4f32, 3.5f32);
    let rows = Rows { y0: g, floor, rows: 4, cols: 5, win: (1.2, 2.1), sill: 0.7, depth: 0.30, wall: stone, trim: [0.07, 0.07, 0.07], mat: MAT_CONCRETE, lit: 0.05, seed: 21, dressed: false };
    face(&mut b, 0, w, d);
    windows(&mut b, w, rows);
    let hood = mul_rgb(stone, 1.25);
    b.mat(MAT_CONCRETE);
    for r in 0..4 {
        for c in 0..5 {
            let x = -w * 0.5 + (c as f32 + 0.5) * w / 5.0;
            let y = g + r as f32 * floor + 0.7;
            slab(&mut b, [x - 0.8, x + 0.8], [y - 0.2, y], [0.0, 0.2], hood);
            // Arch of wedges
            for k in 0..7 {
                let a = 0.35 + k as f32 * (std::f32::consts::PI - 0.7) / 6.0;
                b.bx_rot(v3(x + a.cos() * 0.74, y + 2.02 + a.sin() * 0.34, 0.06), v3(0.20, 0.32, 0.22), Quat::from_rotation_z(a - FRAC_PI_2), mul_rgb(hood, 0.92 + 0.12 * (k % 2) as f32));
            }
        }
        slab(&mut b, [-w * 0.5, w * 0.5], [g + r as f32 * floor - 0.12, g + r as f32 * floor + 0.12], [0.0, 0.12], hood);
    }
    shop(&mut b, [-6.6, -0.6], g - 0.2, "BARBER", srgb(0.18, 0.26, 0.38), Some(srgb(0.45, 0.13, 0.12)), 1);
    shop(&mut b, [2.8, 6.6], g - 0.2, "SHOES", srgb(0.30, 0.24, 0.16), None, 4);
    b.mat(MAT_CONCRETE);
    for x in [[-7.0f32, -6.6], [-0.6, -0.1], [2.3, 2.8], [6.6, 7.0]] {
        slab(&mut b, x, [0.0, g], [-0.4, 0.14], stone);
    }
    // Front door over its steps
    rect(&mut b, [-0.1, 2.3], [3.2, g], 0.0, stone);
    b.mat(MAT_WOOD);
    rect(&mut b, [-0.1, 2.3], [0.0, 3.2], -0.35, srgb(0.24, 0.13, 0.09));
    b.mat(MAT_CONCRETE);
    for k in 0..4 {
        b.bx(v3(1.1, 0.09 + k as f32 * 0.18, 0.62 - k as f32 * 0.16), v3(2.3, 0.18, 1.3 - k as f32 * 0.32), hood);
    }
    let top = g + floor * 4.0;
    b.mat(MAT_PAINT);
    cornice(&mut b, w, top, 0.7, 0.9, srgb(0.20, 0.20, 0.20));
    for s in 1..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_CONCRETE);
        rect(&mut b, [-len * 0.5, len * 0.5], [0.0, g], 0.0, mul_rgb(stone, 0.85));
        windows(&mut b, len, Rows { cols: 3, win: (1.0, 1.7), seed: 30 + s as i32, ..rows });
    }
    roof(&mut b, w, d, top, stone, MAT_CONCRETE, 8);
    b.finish_raw()
}

/// Corner block of dark stone, eight floors of paired windows over a bank.
pub fn masonry() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let Vec3 { x: w, z: d, .. } = MASONRY;
    let stone = srgb(0.42, 0.40, 0.40);
    let light = mul_rgb(stone, 1.3);
    let (g, floor) = (5.6f32, 3.6f32);
    for s in 0..4 {
        let len = face(&mut b, s, w, d);
        let bays = (len / 4.9).round() as usize;
        let cw = len / bays as f32;
        windows(&mut b, len, Rows { y0: g, floor, rows: 8, cols: bays * 2, win: (1.25, 2.1), sill: 0.8, depth: 0.34, wall: stone, trim: [0.05; 3], mat: MAT_CONCRETE, lit: 0.06, seed: 40 + s as i32, dressed: false });
        b.mat(MAT_CONCRETE);
        for c in 0..=bays {
            let x = (-len * 0.5 + c as f32 * cw).clamp(-len * 0.5 + 0.35, len * 0.5 - 0.35);
            slab(&mut b, [x - 0.35, x + 0.35], [0.0, g + floor * 8.0], [0.0, 0.26], light);
            // Rough blocks at the foot
            for k in 0..6 {
                slab(&mut b, [x - 0.52, x + 0.52], [0.05 + k as f32 * 0.8, 0.75 + k as f32 * 0.8], [0.0, 0.42], mul_rgb(light, 0.85 + 0.2 * hash2(k, c as i32)));
            }
        }
        for r in 0..8 {
            let y = g + r as f32 * floor;
            slab(&mut b, [-len * 0.5, len * 0.5], [y - 0.14, y + 0.14], [0.0, if r % 3 == 0 { 0.36 } else { 0.12 }], light);
            for c in 0..bays {
                let x = -len * 0.5 + (c as f32 + 0.5) * cw;
                // Panel under each pair
                slab(&mut b, [x - 1.7, x + 1.7], [y + 0.28, y + 0.66], [0.0, 0.08], mul_rgb(stone, 0.8));
            }
        }
        for c in 0..bays {
            let x = -len * 0.5 + (c as f32 + 0.5) * cw;
            let name = ["LIBERTY", "SAVINGS", "BANK", "DRUGS", "TRUST"][c % 5];
            shop(&mut b, [x - cw * 0.5 + 0.5, x + cw * 0.5 - 0.5], g - 0.2, name, srgb(0.44, 0.45, 0.45), None, c as i32 + s as i32);
        }
        b.mat(MAT_PAINT);
        // On the other sides there may be a building in touch: there it stays within the thickness of its walls
        let out = if s == 0 { 1.3 } else { 0.42 };
        slab(&mut b, [-len * 0.5, len * 0.5], [g - 1.75, g - 1.35], [0.0, out], srgb(0.72, 0.72, 0.70));
        slab(&mut b, [-len * 0.5, len * 0.5], [g - 1.62, g - 1.48], [out, out + 0.02], srgb(0.66, 0.14, 0.10));
        b.mat(MAT_CONCRETE);
        cornice(&mut b, len, g + floor * 8.0, 1.0, 1.4, light);
        for k in 0..(len / 1.3) as i32 {
            let x = -len * 0.5 + 0.6 + k as f32 * 1.3;
            slab(&mut b, [x - 0.16, x + 0.16], [g + floor * 8.0 - 0.5, g + floor * 8.0 + 0.4], [0.0, 0.55], stone);
        }
    }
    roof(&mut b, w, d, g + floor * 8.0 + 0.6, stone, MAT_CONCRETE, 12);
    water_tank(&mut b, v3(-6.0, g + floor * 8.0 + 0.6, -9.0));
    b.finish_raw()
}

/// Office tower of blue-grey ribs and dark bands of glass.
pub fn office() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let Vec3 { x: w, y: h, z: d } = OFFICE;
    let skin = srgb(0.46, 0.50, 0.55);
    let (g, floor) = (6.5f32, 3.7f32);
    let floors = ((h - g) / floor) as usize;
    let top = g + floors as f32 * floor;
    for s in 0..4 {
        let len = face(&mut b, s, w, d);
        let ribs = (len / 1.66).round() as usize;
        let cw = len / ribs as f32;
        for f in 0..floors {
            let y = g + f as f32 * floor;
            b.mat(MAT_CONCRETE);
            slab(&mut b, [-len * 0.5, len * 0.5], [y, y + 1.15], [-0.35, 0.0], mul_rgb(skin, 0.72 + 0.10 * hash2(f as i32, s as i32)));
            // The glass runs in groups of three bays with the same blinds
            for c in 0..ribs / 3 {
                let x = -len * 0.5 + c as f32 * cw * 3.0;
                glass(&mut b, [x, (x + cw * 3.0).min(len * 0.5)], [y + 1.15, y + floor], -0.33, hash2(c as i32 * 7 + s as i32, f as i32 * 5), 0.07);
            }
            b.mat(MAT_PAINT);
            rect(&mut b, [-len * 0.5, len * 0.5], [y + 2.35, y + 2.43], -0.30, mul_rgb(skin, 0.5));
        }
        b.mat(MAT_CONCRETE);
        for c in 0..=ribs {
            let x = -len * 0.5 + c as f32 * cw;
            let (half, out) = if c % 3 == 0 { (0.22, 0.42) } else { (0.10, 0.22) };
            slab(&mut b, [x - half, x + half], [g - 0.4, top + 0.4], [-0.35, out], mul_rgb(skin, if c % 3 == 0 { 1.12 } else { 0.95 }));
        }
        // Lobby: the panes are several, and the plain back is a single one that hides what is behind it
        b.mat(MAT_PLAIN);
        rect(&mut b, [-len * 0.5, len * 0.5], [0.0, g], -LOBBY_BACK, [0.040, 0.054, 0.066]);
        glass(&mut b, [-len * 0.5, len * 0.5], [0.0, g], -1.2, 0.5, 0.0);
        b.mat(MAT_CONCRETE);
        for c in 0..=ribs / 3 {
            let x = (-len * 0.5 + c as f32 * cw * 3.0).clamp(-len * 0.5 + 0.45, len * 0.5 - 0.45);
            b.bx(v3(x, g * 0.5, -0.4), v3(0.9, g, 0.9), mul_rgb(skin, 0.9));
        }
        slab(&mut b, [-len * 0.5, len * 0.5], [g - 0.9, g], [-1.2, 0.5], mul_rgb(skin, 1.15));
        b.mat(MAT_PAINT);
        for y in [1.1f32, 2.6] {
            rect(&mut b, [-len * 0.5, len * 0.5], [y, y + 0.09], -1.15, [0.12, 0.12, 0.13]);
        }
        text(&mut b, "BROAD STREET PLAZA", v3(0.0, g - 0.68, 0.515), Vec3::X, Vec3::Y, 0.46, [0.05; 3]);
        b.mat(MAT_CONCRETE);
        slab(&mut b, [-len * 0.5, len * 0.5], [top, top + 1.3], [-0.35, 0.42], skin);
    }
    b.set_xf(Mat4::IDENTITY);
    b.quad([v3(-w * 0.5, top + 0.9, 0.0), v3(w * 0.5, top + 0.9, 0.0), v3(w * 0.5, top + 0.9, -d), v3(-w * 0.5, top + 0.9, -d)], [0.09; 3], Vec3::Y);
    b.bx(v3(1.0, top + 3.2, -d * 0.5), v3(w * 0.6, 4.8, d * 0.5), mul_rgb(skin, 0.8));
    b.mat(MAT_PAINT);
    for k in 0..12 {
        b.bx(v3(1.0, top + 1.6 + k as f32 * 0.34, -d * 0.25 + 0.03), v3(w * 0.5, 0.12, 0.10), [0.08; 3]);
    }
    for k in 0..4 {
        b.cyl(v3(-10.0 + k as f32 * 2.1, top + 0.9, -4.0), v3(-10.0 + k as f32 * 2.1, top + 2.3, -4.0), 0.85, 0.85, 12, [0.24, 0.25, 0.25]);
    }
    b.cyl(v3(8.0, top, -6.0), v3(8.0, top + 12.0, -6.0), 0.12, 0.04, 6, [0.25, 0.07, 0.05]);
    b.finish_raw()
}

/// Blind grey brick wall to the crossing, with posters up high; windows on the other sides.
pub fn ad_block() -> MeshData {
    let mut b = MeshBuilder::new(MAT_STONE);
    let Vec3 { x: w, y: h, z: d } = AD_BLOCK;
    let brick = srgb(0.40, 0.41, 0.44);
    face(&mut b, 0, w, d);
    // The wall in panels with old repairs and damp
    let (nx, ny) = (16, 12);
    for i in 0..nx {
        for j in 0..ny {
            let (x, y) = (-w * 0.5 + i as f32 * w / nx as f32, j as f32 * h / ny as f32);
            let k = 0.88 + 0.16 * fbm3(v3(i as f32 * 0.7, j as f32 * 0.5, 1.0), 2) + if hash2(i, j) > 0.93 { 0.18 } else { 0.0 };
            rect(&mut b, [x, x + w / nx as f32], [y, y + h / ny as f32], 0.0, mul_rgb(brick, k * (0.78 + 0.22 * (j as f32 / 3.0).min(1.0))));
        }
    }
    b.mat(MAT_PAINT);
    for (k, (x, y)) in [(-14.6f32, 14.2f32), (-4.7, 14.2), (5.2, 14.2), (-9.6, 8.6), (0.3, 8.6)].into_iter().enumerate() {
        poster(&mut b, [0, 3, 2, 1, 4][k], v3(x, y, 0.16), 9.3, 5.0);
        slab(&mut b, [x - 0.1, x + 9.4], [y - 0.5, y - 0.38], [0.0, 0.9], [0.06; 3]);
        for l in 0..3 {
            b.bx(v3(x + 1.6 + l as f32 * 3.0, y - 0.35, 0.85), v3(0.5, 0.12, 0.22), [0.10; 3]);
        }
    }
    b.mat(MAT_CONCRETE);
    slab(&mut b, [-w * 0.5, w * 0.5], [0.0, 0.7], [0.0, 0.14], [0.16, 0.16, 0.155]);
    cornice(&mut b, w, h, 0.4, 0.6, [0.18, 0.18, 0.18]);
    b.mat(MAT_GUNMETAL);
    for x in [-15.2f32, 12.4] {
        b.cyl(v3(x, 0.0, 0.14), v3(x, h, 0.14), 0.09, 0.09, 8, [0.07, 0.065, 0.06]);
    }
    for s in 1..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_STONE);
        rect(&mut b, [-len * 0.5, len * 0.5], [0.0, 4.0], 0.0, mul_rgb(brick, 0.85));
        windows(&mut b, len, Rows { y0: 4.0, floor: 3.5, rows: 6, cols: (len / 3.3) as usize, win: (1.5, 1.9), sill: 0.9, depth: 0.25, wall: brick, trim: [0.10; 3], mat: MAT_STONE, lit: 0.05, seed: 60 + s as i32, dressed: true });
        b.mat(MAT_PAINT);
        // Roller shutters
        for k in 0..(len / 5.0) as i32 {
            let x = -len * 0.5 + 1.0 + k as f32 * 5.0;
            for r in 0..9 {
                slab(&mut b, [x, x + 3.6], [r as f32 * 0.34, r as f32 * 0.34 + 0.30], [0.0, 0.07], [0.17, 0.18, 0.19]);
            }
        }
    }
    roof(&mut b, w, d, h, brick, MAT_STONE, 15);
    water_tank(&mut b, v3(7.0, h, -13.0));
    b.finish_raw()
}

/// Neoclassical exchange: steps, six fluted columns, pediment with figures and a giant flag.
pub fn exchange() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let Vec3 { x: w, z: d, .. } = EXCHANGE;
    let stone = srgb(0.74, 0.70, 0.62);
    let dark = mul_rgb(stone, 0.55);
    let (base, col_h) = (4.4f32, 13.0f32);
    let top = base + col_h;
    let porch = 30.0f32;
    b.bx(v3(0.0, top * 0.5 + 2.0, -d * 0.5 - 1.4), v3(w, top + 4.0, d - 2.8), dark);
    // Base with doors, steps in front
    b.bx(v3(0.0, base * 0.5, -1.2), v3(porch, base, 3.6), stone);
    for k in 0..7 {
        b.bx(v3(0.0, 0.1 + k as f32 * 0.2, 1.9 - k as f32 * 0.17), v3(porch + 2.0 - k as f32 * 0.1, 0.2, 2.4), mul_rgb(stone, 0.80 + 0.03 * k as f32));
    }
    for k in 0..7 {
        let x = -12.6 + k as f32 * 4.2;
        b.mat(MAT_PAINT);
        slab(&mut b, [x - 0.95, x + 0.95], [1.2, 3.7], [0.60, 0.64], [0.05, 0.045, 0.03]);
        b.mat(MAT_CONCRETE);
        slab(&mut b, [x - 1.25, x + 1.25], [3.7, 4.1], [0.60, 0.80], mul_rgb(stone, 1.1));
    }
    slab(&mut b, [-porch * 0.5 - 0.2, porch * 0.5 + 0.2], [base - 0.3, base], [0.6, 0.95], mul_rgb(stone, 1.1));
    // Glass wall behind the columns
    for k in 0..5 {
        let x = -10.0 + k as f32 * 5.0;
        b.mat(MAT_PLAIN);
        rect(&mut b, [x - 1.9, x + 1.9], [base, top - 0.8], -2.75, [0.035, 0.045, 0.05]);
        b.mat(MAT_PAINT);
        for i in 0..=4 {
            let u = x - 1.9 + i as f32 * 0.95;
            slab(&mut b, [u - 0.05, u + 0.05], [base, top - 0.8], [-2.75, -2.6], [0.10, 0.09, 0.06]);
        }
        for j in 0..6 {
            let y = base + j as f32 * 2.4;
            slab(&mut b, [x - 1.9, x + 1.9], [y, y + 0.09], [-2.75, -2.62], [0.10, 0.09, 0.06]);
        }
    }
    b.mat(MAT_CONCRETE);
    for k in 0..6 {
        let c = v3(-12.5 + k as f32 * 5.0, base, -0.75);
        b.bx(c + v3(0.0, 0.2, 0.0), v3(2.1, 0.4, 2.1), stone);
        b.cyl(c + v3(0.0, 0.4, 0.0), c + v3(0.0, 0.75, 0.0), 0.98, 0.86, 20, stone);
        let m = b.mark();
        let shaft: Vec<_> = (0..=5).map(|i| {
            let t = i as f32 / 5.0;
            (c + v3(0.0, 0.75 + t * (col_h - 2.5), 0.0), 0.80 - 0.12 * t * t, stone)
        }).collect();
        b.tube_c(&shaft, 48, false);
        // Flutes
        b.sculpt(m, |p, _| {
            let (dx, dz) = (p.x - c.x, p.z - c.z);
            let a = dz.atan2(dx);
            let k = 1.0 - 0.055 * (0.5 + 0.5 * (a * 24.0).cos());
            v3(c.x + dx * k, p.y, c.z + dz * k)
        });
        // Leafy capital
        for (r, (y, n)) in [(col_h - 1.70, 10), (col_h - 1.15, 10)].into_iter().enumerate() {
            for i in 0..n {
                let a = (i as f32 + r as f32 * 0.5) * std::f32::consts::TAU / n as f32;
                b.blob(c + v3(a.cos() * 0.74, y, a.sin() * 0.74), v3(0.22, 0.36, 0.22), 2.0, Quat::from_rotation_y(-a) * Quat::from_rotation_z(-0.35), 6, mul_rgb(stone, 1.05));
            }
        }
        b.cyl(c + v3(0.0, col_h - 1.9, 0.0), c + v3(0.0, col_h - 0.4, 0.0), 0.68, 0.95, 16, mul_rgb(stone, 0.7));
        b.bx(c + v3(0.0, col_h - 0.2, 0.0), v3(2.2, 0.4, 2.2), stone);
    }
    // Entablature and pediment
    b.bx(v3(0.0, top + 0.9, -1.2), v3(porch, 1.8, 3.2), stone);
    text(&mut b, "NEW YORK EXCHANGE", v3(0.0, top + 0.42, 0.42), Vec3::X, Vec3::Y, 1.0, [0.10, 0.09, 0.07]);
    for k in 0..36 {
        let x = -porch * 0.5 + 0.4 + k as f32 * (porch - 0.8) / 35.0;
        b.bx(v3(x, top + 1.95, 0.55), v3(0.42, 0.34, 0.5), stone);
    }
    b.bx(v3(0.0, top + 2.3, -0.9), v3(porch + 1.8, 0.4, 4.4), mul_rgb(stone, 1.1));
    let (y0, y1, hw) = (top + 2.5, top + 7.4, porch * 0.5 + 0.8);
    b.tri(v3(-hw, y0, -0.1), v3(hw, y0, -0.1), v3(0.0, y1, -0.1), mul_rgb(stone, 0.72), Vec3::Z);
    for s in [-1.0f32, 1.0] {
        let (p, q) = (v3(s * hw, y0 + 0.2, 0.3), v3(0.0, y1 + 0.2, 0.3));
        b.bx_rot((p + q) * 0.5, v3((q - p).length() + 0.5, 0.55, 1.5), Quat::from_rotation_arc(Vec3::X, if s < 0.0 { q - p } else { p - q }.normalize()), mul_rgb(stone, 1.1));
        b.quad([v3(s * hw, y0, 0.3), v3(0.0, y1, 0.3), v3(0.0, y1, -d), v3(s * hw, y0, -d)], srgb(0.38, 0.46, 0.42), v3(s, 1.0, 0.0));
    }
    // Figures: taller in the middle
    for k in -5i32..=5 {
        let x = k as f32 * 2.1;
        let s = 1.0 - k.abs() as f32 * 0.135;
        let c = v3(x, y0 + 0.1, 0.12);
        b.blob(c + v3(0.0, 1.35 * s, 0.0), v3(0.42, 1.3, 0.34) * s, 2.6, Quat::from_rotation_z(k as f32 * 0.06), 10, stone);
        b.blob(c + v3(0.0, 2.9 * s, 0.05), v3(0.26, 0.32, 0.26) * s, 2.0, Quat::IDENTITY, 10, stone);
        b.tube(&[c + v3(0.0, 2.3 * s, 0.1), c + v3(0.7 * s, 2.0 * s, 0.25), c + v3(1.1 * s, 2.5 * s, 0.2)], 0.14 * s, 0.09 * s, 6, stone);
    }
    // Wings with pilasters and tall windows
    for s in [-1.0f32, 1.0] {
        let x0 = s * (porch * 0.5 + 3.5);
        for k in 0..2 {
            let x = x0 + s * (k as f32 * 3.4 - 1.7);
            slab(&mut b, [x - 0.4, x + 0.4], [0.0, top + 2.5], [-1.4, -1.0], stone);
        }
        for j in 0..3 {
            let y = 1.2 + j as f32 * 5.6;
            glass(&mut b, [x0 - 0.95, x0 + 0.95], [y, y + 3.9], -1.37, 0.4, 0.0);
            b.mat(MAT_CONCRETE);
            slab(&mut b, [x0 - 1.25, x0 + 1.25], [y + 3.9, y + 4.3], [-1.4, -0.95], mul_rgb(stone, 1.1));
        }
        slab(&mut b, [x0 - 3.6, x0 + 3.6], [top + 2.6, top + 4.0], [-1.4, -0.7], stone);
    }
    b.mat(MAT_CLOTH);
    flag(&mut b, v3(-7.0, top - 0.5, 0.35), Vec3::X, Vec3::Y, 14.0, 7.4);
    b.finish_raw()
}

/// Far tower in setbacks under a green pyramid, lit by the low sun.
pub fn deco() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let stone = srgb(0.80, 0.66, 0.48);
    let tiers = [(34.0f32, 0.0f32, 52.0f32), (27.0, 52.0, 84.0), (20.0, 84.0, 108.0), (14.0, 108.0, 120.0)];
    for (w, y0, y1) in tiers {
        for s in 0..4 {
            face(&mut b, s, w, w);
            b.set_xf(Mat4::from_rotation_y(s as f32 * FRAC_PI_2) * Mat4::from_translation(v3(0.0, 0.0, w * 0.5)));
            rect(&mut b, [-w * 0.5, w * 0.5], [y0, y1], 0.0, stone);
            let cols = (w / 2.3) as usize;
            let cw = w / cols as f32;
            for c in 0..cols {
                let x = -w * 0.5 + (c as f32 + 0.5) * cw;
                // Columns of windows broken by the floors
                let floors = ((y1 - y0 - 2.0) / 7.0) as usize;
                for f in 0..floors {
                    let y = y0 + 1.5 + f as f32 * 7.0;
                    rect(&mut b, [x - cw * 0.24, x + cw * 0.24], [y, y + 5.9], 0.06, mul_rgb(srgb(0.36, 0.29, 0.24), 0.7 + 0.6 * hash2(c as i32 + s as i32 * 9, f as i32)));
                }
            }
            for c in 0..=cols / 4 {
                let x = (-w * 0.5 + c as f32 * cw * 4.0).min(w * 0.5 - 0.5);
                slab(&mut b, [x - 0.4, x + 0.6], [y0, y1 + 1.2], [0.0, 0.6], mul_rgb(stone, 1.12));
            }
        }
        b.set_xf(Mat4::IDENTITY);
        b.quad([v3(-w * 0.5, y1, -w * 0.5), v3(w * 0.5, y1, -w * 0.5), v3(w * 0.5, y1, w * 0.5), v3(-w * 0.5, y1, w * 0.5)], mul_rgb(stone, 0.6), Vec3::Y);
    }
    let copper = srgb(0.36, 0.56, 0.44);
    let tip = v3(0.0, 137.0, 0.0);
    for s in 0..4 {
        let q = Quat::from_rotation_y(s as f32 * FRAC_PI_2);
        b.tri(q * v3(-7.4, 120.0, 7.4), q * v3(7.4, 120.0, 7.4), tip, copper, q * v3(0.0, 0.4, 1.0));
        b.bx(q * v3(0.0, 124.0, 5.0), v3(1.8, 3.0, 1.8), mul_rgb(copper, 0.7));
    }
    b.cyl(tip - Vec3::Y, v3(0.0, DECO.y + 8.0, 0.0), 0.45, 0.05, 6, [0.4, 0.34, 0.2]);
    b.finish_raw()
}

/// Far flat-topped tower.
pub fn tower_slab() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let Vec3 { x: w, y: h, z: d } = TOWER_SLAB;
    let stone = [0.42; 3];
    for s in 0..4 {
        let (yaw, len, out) = if s % 2 == 0 { (s as f32, w, d * 0.5) } else { (s as f32, d, w * 0.5) };
        b.set_xf(Mat4::from_rotation_y(yaw * FRAC_PI_2) * Mat4::from_translation(v3(0.0, 0.0, out)));
        rect(&mut b, [-len * 0.5, len * 0.5], [0.0, h], 0.0, stone);
        let floors = (h / 4.0) as usize - 1;
        for f in 0..floors {
            for c in 0..5 {
                let x = -len * 0.5 + 0.5 + c as f32 * (len - 1.0) / 5.0;
                let y = 2.0 + f as f32 * 4.0;
                panes(&mut b, [x + 0.15, x + (len - 1.0) / 5.0 - 0.15], [y, y + 2.5], 0.05, mul_rgb([0.085, 0.10, 0.12], 0.6 + hash2(c * 3 + s, f as i32)));
            }
        }
        for c in 0..=5 {
            let x = -len * 0.5 + 0.5 + c as f32 * (len - 1.0) / 5.0;
            slab(&mut b, [x - 0.3, x + 0.3], [0.0, h + 1.0], [0.0, 0.5], mul_rgb(stone, 1.15));
        }
    }
    b.set_xf(Mat4::IDENTITY);
    b.quad([v3(-w * 0.5, h, -d * 0.5), v3(w * 0.5, h, -d * 0.5), v3(w * 0.5, h, d * 0.5), v3(-w * 0.5, h, d * 0.5)], [0.16; 3], Vec3::Y);
    b.bx(v3(2.0, h + 2.5, 0.0), v3(w * 0.5, 5.0, d * 0.5), [0.26; 3]);
    b.finish_raw()
}

/// Orange tower crane, 70 m to the cab.
pub fn crane() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let orange = srgb(0.80, 0.42, 0.12);
    let bar = |b: &mut MeshBuilder, p: Vec3, q: Vec3, t: f32| {
        b.bx_rot((p + q) * 0.5, v3(t, t, (q - p).length()), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), orange);
    };
    let h = 70.0f32;
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            bar(&mut b, v3(sx, 0.0, sz), v3(sx, h, sz), 0.30);
        }
        for k in 0..20 {
            let (y, s) = (k as f32 * 3.5, if k % 2 == 0 { 1.0 } else { -1.0 });
            bar(&mut b, v3(sx, y, -s), v3(sx, y + 3.5, s), 0.16);
            bar(&mut b, v3(-s, y, sx), v3(s, y + 3.5, sx), 0.16);
        }
    }
    // Jib, counterweight, mast head and ties
    let (tip, tail) = (52.0f32, -17.0f32);
    for x in [-0.8f32, 0.8] {
        bar(&mut b, v3(x, h + 1.0, tail), v3(x, h + 1.0, tip), 0.26);
    }
    bar(&mut b, v3(0.0, h + 2.7, 0.0), v3(0.0, h + 2.3, tip), 0.26);
    for k in 0..17 {
        let z = k as f32 * 3.0;
        for x in [-0.8f32, 0.8] {
            bar(&mut b, v3(x, h + 1.0, z), v3(0.0, h + 2.6, z + 1.5), 0.13);
            bar(&mut b, v3(0.0, h + 2.6, z + 1.5), v3(x, h + 1.0, z + 3.0), 0.13);
        }
    }
    let head = v3(0.0, h + 10.0, 0.0);
    for x in [-1.0f32, 1.0] {
        bar(&mut b, v3(x, h + 1.0, 0.0), head, 0.28);
    }
    bar(&mut b, head, v3(0.0, h + 2.4, 34.0), 0.12);
    bar(&mut b, head, v3(0.0, h + 1.0, tail + 1.0), 0.12);
    b.bx(v3(0.0, h - 0.6, tail + 2.0), v3(2.6, 3.4, 3.6), [0.22, 0.22, 0.21]);
    b.bx(v3(1.8, h + 0.4, 1.6), v3(1.6, 2.2, 2.2), [0.55, 0.55, 0.52]);
    b.cyl(v3(0.0, h + 1.0, 30.0), v3(0.0, h - 26.0, 30.0), 0.06, 0.06, 4, [0.05; 3]);
    b.finish_raw()
}

/// Two ads on a steel frame, for the roofs.
pub fn roof_billboard() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    poster(&mut b, 1, v3(-7.0, 2.2, 0.0), 6.8, 5.4);
    poster(&mut b, 2, v3(0.2, 2.2, 0.0), 6.8, 5.4);
    b.quad([v3(-7.2, 2.0, -0.05), v3(7.2, 2.0, -0.05), v3(7.2, 7.8, -0.05), v3(-7.2, 7.8, -0.05)], [0.08; 3], Vec3::NEG_Z);
    b.mat(MAT_GUNMETAL);
    let iron = [0.045, 0.04, 0.038];
    for k in 0..6 {
        let x = -6.6 + k as f32 * 2.64;
        b.bx(v3(x, 3.9, -0.16), v3(0.16, 7.8, 0.16), iron);
        let (p, q) = (v3(x, 0.0, -2.6), v3(x, 6.6, -0.2));
        b.bx_rot((p + q) * 0.5, v3(0.12, 0.12, (q - p).length()), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), iron);
        b.bx(v3(x, 0.1, -1.35), v3(0.12, 0.12, 2.6), iron);
        b.bx(v3(x, 1.75, 0.5), v3(0.07, 0.07, 1.1), iron);
        b.bx(v3(x, 1.95, 1.0), v3(0.5, 0.16, 0.24), [0.12; 3]);
    }
    b.bx(v3(0.0, 1.7, 0.45), v3(14.2, 0.05, 0.9), iron);
    b.finish_raw()
}
