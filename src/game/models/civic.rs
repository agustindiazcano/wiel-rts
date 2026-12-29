//! The big public buildings of BIG CITY: police station, hospital and mall. Their insides are in
//! `rooms/civic.rs`. Both take the measures from here, so the windows match on each side of a wall.

use glam::{Mat4, Vec2, Vec3};

use super::downtown::{face, panes, rect, slab, shop, windows, Rows};
use super::lettering::{flag, text};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Measures of a building. The front plane is z = 0 and it goes back from there.
pub struct Plan {
    pub size: Vec3,
    pub floors: u8,
    pub storey: f32,
    /// Windows of each side: front, right, back and left.
    pub cols: [u8; 4],
    /// Width, sill and height of a window.
    pub win: (f32, f32, f32),
    pub door: f32,
    /// Stairwell on the roof, and what else stands there: middle and size.
    pub hut: Vec2,
    pub units: &'static [(f32, f32, f32, f32)],
}

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub static POLICE: Plan = Plan {
    size: v(30.0, 12.4, 18.0), floors: 3, storey: 3.8, cols: [8, 4, 0, 4], win: (1.7, 0.95, 1.6), door: 0.0,
    hut: Vec2::new(-8.0, -11.0), units: &[(6.0, -5.0, 2.6, 1.8), (10.0, -5.0, 2.6, 1.8), (6.0, -13.0, 1.4, 1.4)],
};
pub static HOSPITAL: Plan = Plan {
    size: v(38.0, 16.2, 20.0), floors: 4, storey: 3.8, cols: [10, 4, 10, 4], win: (1.9, 0.90, 1.7), door: -5.7,
    hut: Vec2::new(-13.0, -12.0), units: &[(-6.0, -16.0, 3.0, 2.0), (-1.5, -16.0, 3.0, 2.0), (16.5, -17.5, 2.0, 2.0)],
};
pub static MALL: Plan = Plan {
    size: v(40.0, 11.0, 36.0), floors: 2, storey: 5.0, cols: [9, 0, 0, 0], win: (3.2, 0.60, 2.8), door: 1.75,
    hut: Vec2::new(-13.0, -24.0), units: &[(12.0, -8.0, 3.4, 2.4), (12.0, -14.0, 3.4, 2.4), (12.0, -28.0, 3.4, 2.4), (-6.0, -31.0, 3.4, 2.4)],
};
/// Barracks of the military base. What each one is for is in `rooms/barracks.rs`.
pub static BARRACKS: Plan = Plan {
    size: v(19.0, 4.0, 10.0), floors: 1, storey: 3.4, cols: [6, 2, 6, 2], win: (1.3, 1.0, 1.2), door: 0.0,
    hut: Vec2::new(-6.4, -7.6), units: &[(5.0, -5.0, 1.8, 1.4), (1.5, -7.5, 1.4, 1.2)],
};
/// Glass over the atrium of the mall: it is part of the roof that nobody walks on.
pub const SKYLIGHT: (Vec2, Vec2) = (Vec2::new(-4.5, -23.5), Vec2::new(8.0, -12.5));
/// Middle of the landing place of the hospital, and its radius.
const HELIPAD: (f32, f32, f32) = (6.5, -8.5, 6.2);
/// Size of the stairwell on the roof.
pub const HUT: Vec2 = Vec2::new(2.8, 3.4);
/// Meters at each side of the door without windows: the entrance takes them.
pub const PORTAL: f32 = 2.3;

impl Plan {
    pub const fn top(&self) -> f32 {
        self.floors as f32 * self.storey
    }

    /// Height of the roof somebody walks on.
    pub const fn deck(&self) -> f32 {
        self.top() + 0.2
    }
}

/// The four walls with their windows, and the roof with its parapet.
fn shell(b: &mut MeshBuilder, p: &Plan, wall: Rgb, trim: Rgb, mat: u8, seed: i32) {
    let Vec3 { x: w, z: d, .. } = p.size;
    let (top, y) = (p.top(), p.deck());
    for s in 0..4 {
        let len = face(b, s, w, d);
        if p.cols[s] == 0 {
            b.mat(mat);
            rect(b, [-len * 0.5, len * 0.5], [0.0, top], 0.0, wall);
        } else {
            windows(b, len, Rows { y0: 0.0, floor: p.storey, rows: p.floors as usize, cols: p.cols[s] as usize, win: (p.win.0, p.win.2), sill: p.win.1, depth: 0.22, wall, trim, mat, lit: 0.30, seed: seed + s as i32, dressed: false });
        }
        b.mat(MAT_CONCRETE);
        slab(b, [-len * 0.5 - 0.08, len * 0.5 + 0.08], [0.0, 0.45], [0.0, 0.08], mul_rgb(trim, 0.6));
        // Parapet: a box, because its back is seen from the roof
        b.mat(mat);
        b.bx(v3(0.0, (top + p.size.y) * 0.5, -0.17), v3(len, p.size.y - top, 0.34), wall);
        b.mat(MAT_CONCRETE);
        slab(b, [-len * 0.5 - 0.1, len * 0.5 + 0.1], [p.size.y - 0.16, p.size.y], [0.0, 0.10], mul_rgb(trim, 0.9));
    }
    b.set_xf(Mat4::IDENTITY);
    b.mat(MAT_CONCRETE);
    b.quad([v3(-w * 0.5, y, 0.0), v3(w * 0.5, y, 0.0), v3(w * 0.5, y, -d), v3(-w * 0.5, y, -d)], [0.13, 0.13, 0.125], Vec3::Y);
    b.bx(v3(p.hut.x, y + 1.25, p.hut.y), v3(HUT.x, 2.5, HUT.y), mul_rgb(wall, 0.9));
    b.mat(MAT_PAINT);
    b.bx(v3(p.hut.x, y + 1.0, p.hut.y + HUT.y * 0.5 + 0.02), v3(0.95, 2.0, 0.06), [0.10, 0.12, 0.12]);
    for &(x, z, sx, sz) in p.units {
        b.bx(v3(x, y + 0.55, z), v3(sx, 1.1, sz), [0.34, 0.35, 0.35]);
        b.cyl(v3(x, y + 1.1, z), v3(x, y + 1.2, z), sz * 0.36, sz * 0.36, 12, [0.07; 3]);
    }
}

/// Wall of the entrance over the windows around the door, with tall panes at each side of it.
fn portal(b: &mut MeshBuilder, x: f32, half: f32, y: f32, z: f32, wall: Rgb, trim: Rgb) {
    b.mat(MAT_PLAIN);
    // Around the door, which is hung in front of this
    slab(b, [x - half, x - 0.95], [0.0, y], [0.0, z], wall);
    slab(b, [x + 0.95, x + half], [0.0, y], [0.0, z], wall);
    slab(b, [x - 0.95, x + 0.95], [2.45, y], [0.0, z], wall);
    rect(b, [x - 0.95, x + 0.95], [0.0, 2.45], 0.004, mul_rgb(wall, 0.4));
    for s in [-1.0f32, 1.0] {
        let (a, c) = (x + s * 1.15, x + s * (half - 0.25));
        panes(b, [a.min(c), a.max(c)], [0.35, 2.55], z + 0.01, [0.05, 0.065, 0.075]);
        for u in [a, (a + c) * 0.5, c] {
            slab(b, [u - 0.04, u + 0.04], [0.30, 2.60], [z, z + 0.05], trim);
        }
    }
}

fn cross(b: &mut MeshBuilder, x: f32, y: f32, z: f32, s: f32, col: Rgb) {
    slab(b, [x - s * 0.5, x + s * 0.5], [y - s * 0.16, y + s * 0.16], [z, z + 0.10], col);
    slab(b, [x - s * 0.16, x + s * 0.16], [y - s * 0.5, y + s * 0.5], [z, z + 0.105], col);
}

/// Slab held over an entrance by two rods.
fn canopy(b: &mut MeshBuilder, x: [f32; 2], y: f32, out: f32, col: Rgb) {
    b.mat(MAT_PLAIN);
    b.bx(v3((x[0] + x[1]) * 0.5, y + 0.16, out * 0.5), v3(x[1] - x[0], 0.32, out), col);
    b.mat(MAT_GLOW);
    b.bx(v3((x[0] + x[1]) * 0.5, y - 0.01, out * 0.55), v3((x[1] - x[0]) * 0.7, 0.03, 0.25), [0.85, 0.84, 0.76]);
    b.mat(MAT_GUNMETAL);
    for u in [x[0] + 0.5, x[1] - 0.5] {
        let (p, q) = (v3(u, y + 0.32, out - 0.4), v3(u, y + 1.6, 0.0));
        b.bx_rot((p + q) * 0.5, v3(0.06, 0.06, (q - p).length()), glam::Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), [0.20, 0.20, 0.21]);
    }
}

pub fn police() -> MeshData {
    let p = &POLICE;
    let mut b = MeshBuilder::new(MAT_STONE);
    let (brick, stone, blue) = (srgb(0.56, 0.42, 0.34), srgb(0.74, 0.72, 0.66), srgb(0.08, 0.17, 0.40));
    shell(&mut b, p, brick, stone, MAT_STONE, 41);
    let w = p.size.x;
    for s in 0..4 {
        let len = face(&mut b, s, w, p.size.z);
        b.mat(MAT_CONCRETE);
        for k in 1..p.floors {
            slab(&mut b, [-len * 0.5 - 0.05, len * 0.5 + 0.05], [k as f32 * p.storey - 0.14, k as f32 * p.storey + 0.14], [0.0, 0.07], stone);
        }
        if s == 2 {
            // The cells are behind this one: small barred openings
            for k in 0..8 {
                let x = -len * 0.5 + 2.0 + k as f32 * 3.7;
                b.mat(MAT_PLAIN);
                rect(&mut b, [x - 0.6, x + 0.6], [2.5, 3.0], 0.02, [0.02, 0.025, 0.03]);
                b.mat(MAT_GUNMETAL);
                for i in 0..6 {
                    let u = x - 0.5 + i as f32 * 0.2;
                    slab(&mut b, [u - 0.02, u + 0.02], [2.5, 3.0], [0.02, 0.06], [0.16, 0.16, 0.17]);
                }
            }
        }
    }
    face(&mut b, 0, w, p.size.z);
    portal(&mut b, p.door, 3.2, 3.55, 0.22, stone, blue);
    canopy(&mut b, [-3.4, 3.4], 3.0, 2.2, blue);
    b.mat(MAT_PLAIN);
    // Name over the door, on a blue band that covers the wall between two rows of windows
    slab(&mut b, [-6.5, 6.5], [6.35, 7.65], [0.0, 0.16], blue);
    text(&mut b, "POLICE", v3(0.0, 6.55, 0.175), Vec3::X, Vec3::Y, 0.92, [0.85, 0.86, 0.88]);
    text(&mut b, "CITY POLICE - CENTRAL STATION", v3(0.0, 3.05, 2.215), Vec3::X, Vec3::Y, 0.20, [0.85, 0.86, 0.88]);
    // The two blue lamps
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        b.bx(v3(s * 2.6, 2.55, 0.42), v3(0.08, 0.08, 0.40), [0.10; 3]);
        b.mat(MAT_GLOW);
        b.cyl(v3(s * 2.6, 2.10, 0.62), v3(s * 2.6, 2.55, 0.62), 0.17, 0.20, 12, [0.10, 0.28, 1.0]);
    }
    b.set_xf(Mat4::IDENTITY);
    // Mast with its flag and the antenna
    b.mat(MAT_GUNMETAL);
    let y = p.deck();
    b.cyl(v3(-13.0, y, -1.0), v3(-13.0, y + 6.5, -1.0), 0.06, 0.04, 8, [0.5, 0.5, 0.5]);
    flag(&mut b, v3(-12.9, y + 4.9, -1.0), Vec3::X, Vec3::Y, 2.3, 1.4);
    b.cyl(v3(12.0, y, -14.0), v3(12.0, y + 9.0, -14.0), 0.10, 0.04, 8, [0.45, 0.10, 0.08]);
    for k in 0..4 {
        b.bx(v3(12.0, y + 4.0 + k as f32 * 1.3, -14.0), v3(1.6 - k as f32 * 0.3, 0.05, 0.05), [0.4; 3]);
    }
    b.finish_raw()
}

pub fn barracks() -> MeshData {
    let p = &BARRACKS;
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (wall, trim) = (srgb(0.62, 0.62, 0.50), srgb(0.33, 0.38, 0.27));
    shell(&mut b, p, wall, trim, MAT_CONCRETE, 59);
    let w = p.size.x;
    for s in 0..4 {
        let len = face(&mut b, s, w, p.size.z);
        b.mat(MAT_CONCRETE);
        slab(&mut b, [-len * 0.5 - 0.04, len * 0.5 + 0.04], [0.45, 0.88], [0.0, 0.05], trim);
        for s in [-1.0f32, 1.0] {
            let u = s * (len * 0.5 - 0.2);
            slab(&mut b, [u - 0.24, u + 0.24], [0.0, 3.4], [0.0, 0.12], mul_rgb(wall, 0.88));
        }
    }
    face(&mut b, 0, w, p.size.z);
    portal(&mut b, p.door, 2.6, 3.0, 0.22, mul_rgb(wall, 1.08), trim);
    b.mat(MAT_PLAIN);
    // Over the windows of the entrance, and over the name that goes on the door
    b.bx(v3(0.0, 3.35, 0.65), v3(5.6, 0.14, 1.3), trim);
    // Sandbags at both sides of the door
    b.mat(MAT_CLOTH);
    for s in [-1.0f32, 1.0] {
        for (row, n) in [3, 2].into_iter().enumerate() {
            for k in 0..n {
                let x = s * (1.75 + k as f32 * 0.62 + row as f32 * 0.31);
                b.blob(v3(x, 0.14 + row as f32 * 0.25, 0.62), v3(0.34, 0.15, 0.22), 2.6, glam::Quat::IDENTITY, 8, srgb(0.52, 0.46, 0.32));
            }
        }
    }
    b.set_xf(Mat4::IDENTITY);
    // Water tank and antenna
    let y = p.deck();
    b.mat(MAT_PAINT);
    b.cyl(v3(5.0, y + 1.2, -5.0), v3(5.0, y + 2.3, -5.0), 0.62, 0.62, 14, srgb(0.36, 0.42, 0.32));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(1.5, y + 1.1, -7.5), v3(1.5, y + 6.0, -7.5), 0.07, 0.03, 6, srgb(0.30, 0.31, 0.30));
    for k in 0..3 {
        b.bx(v3(1.5, y + 3.2 + k as f32 * 1.1, -7.5), v3(1.4 - k as f32 * 0.3, 0.05, 0.05), srgb(0.30, 0.31, 0.30));
    }
    b.finish_raw()
}

pub fn hospital() -> MeshData {
    let p = &HOSPITAL;
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (white, teal, red) = (srgb(0.88, 0.89, 0.88), srgb(0.16, 0.45, 0.48), srgb(0.80, 0.08, 0.08));
    shell(&mut b, p, white, srgb(0.55, 0.64, 0.66), MAT_CONCRETE, 77);
    let (w, d) = (p.size.x, p.size.z);
    for s in 0..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_PLAIN);
        for k in 1..=p.floors {
            slab(&mut b, [-len * 0.5 - 0.05, len * 0.5 + 0.05], [k as f32 * p.storey - 0.42, k as f32 * p.storey - 0.12], [0.0, 0.06], teal);
        }
    }
    face(&mut b, 0, w, d);
    portal(&mut b, p.door, 3.6, 3.35, 0.22, srgb(0.70, 0.78, 0.79), teal);
    canopy(&mut b, [p.door - 4.2, p.door + 4.2], 2.95, 3.6, red);
    b.mat(MAT_PLAIN);
    text(&mut b, "EMERGENCY", v3(p.door, 2.98, 3.615), Vec3::X, Vec3::Y, 0.25, [0.92, 0.92, 0.90]);
    // Name along the parapet, and the crosses
    slab(&mut b, [-4.0, 15.5], [p.top() - 0.55, p.top() + 1.0], [0.0, 0.24], srgb(0.93, 0.93, 0.92));
    text(&mut b, "CITY HOSPITAL", v3(6.8, p.top() - 0.25, 0.255), Vec3::X, Vec3::Y, 0.96, red);
    cross(&mut b, -2.4, p.top() + 0.2, 0.24, 1.2, red);
    for s in [1, 3] {
        face(&mut b, s, w, d);
        b.mat(MAT_PLAIN);
        slab(&mut b, [-1.5, 1.5], [7.2, 10.2], [0.0, 0.14], srgb(0.93, 0.93, 0.92));
        cross(&mut b, 0.0, 8.7, 0.14, 2.2, red);
    }
    b.set_xf(Mat4::IDENTITY);
    // Landing place for the helicopters, painted on the roof
    let (cx, cz, r) = HELIPAD;
    let y = p.deck();
    let at = |a: f32, r: f32, up: f32| v3(cx + a.sin() * r, y + up, cz + a.cos() * r);
    b.mat(MAT_PAINT);
    let step = std::f32::consts::TAU / 32.0;
    for k in 0..32 {
        let (a, c) = (k as f32 * step, (k + 1) as f32 * step);
        b.tri(at(0.0, 0.0, 0.02), at(a, r, 0.02), at(c, r, 0.02), [0.10, 0.16, 0.15], Vec3::Y);
        b.quad([at(a, r - 0.5, 0.035), at(a, r - 0.15, 0.035), at(c, r - 0.15, 0.035), at(c, r - 0.5, 0.035)], [0.62, 0.62, 0.58], Vec3::Y);
    }
    for (x, z, sx, sz) in [(-1.3f32, 0.0f32, 0.55f32, 4.0f32), (1.3, 0.0, 0.55, 4.0), (0.0, 0.0, 2.1, 0.55)] {
        b.bx(v3(cx + x, y + 0.03, cz + z), v3(sx, 0.03, sz), [0.70, 0.70, 0.66]);
    }
    b.finish_raw()
}

pub fn mall() -> MeshData {
    let p = &MALL;
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (sand, dark, gold) = (srgb(0.80, 0.76, 0.69), srgb(0.16, 0.17, 0.20), srgb(0.95, 0.68, 0.16));
    shell(&mut b, p, sand, dark, MAT_CONCRETE, 23);
    let (w, d) = (p.size.x, p.size.z);
    face(&mut b, 0, w, d);
    // Shop windows on the street, in front of the wall
    let paints = [srgb(0.50, 0.12, 0.24), srgb(0.12, 0.30, 0.42), srgb(0.18, 0.34, 0.22), srgb(0.30, 0.22, 0.42)];
    b.set_xf(Mat4::from_translation(v3(0.0, 0.0, 0.42)));
    for (k, (x, name)) in [([-19.7f32, -12.3], "DENIM"), ([-11.9, -4.2], "VELVET"), ([7.7, 13.5], "PIXEL"), ([13.9, 19.7], "SOUND LAB")].into_iter().enumerate() {
        shop(&mut b, x, 4.4, name, paints[k], Some(paints[k]), k as i32 * 2 + 1);
    }
    b.mat(MAT_CONCRETE);
    for x in [-19.85f32, -12.1, -4.05, 7.55, 13.7, 19.85] {
        slab(&mut b, [x - 0.18, x + 0.18], [0.0, 4.6], [-0.42, 0.10], dark);
    }
    face(&mut b, 0, w, d);
    b.mat(MAT_PLAIN);
    slab(&mut b, [-20.0, 20.0], [4.55, 5.05], [0.0, 0.55], dark);
    // The entrance: two storeys of glass between two pillars
    let (x, half) = (p.door, 5.4);
    portal(&mut b, x, half, 3.6, 0.30, srgb(0.86, 0.84, 0.80), dark);
    b.mat(MAT_PLAIN);
    slab(&mut b, [x - half, x + half], [3.6, 9.4], [0.0, 0.62], mul_rgb(sand, 1.1));
    panes(&mut b, [x - half + 0.6, x + half - 0.6], [5.2, 8.0], 0.63, [0.06, 0.08, 0.095]);
    for k in 0..=6 {
        let u = x - half + 0.6 + (half * 2.0 - 1.2) * k as f32 / 6.0;
        slab(&mut b, [u - 0.05, u + 0.05], [5.1, 8.1], [0.62, 0.70], dark);
    }
    for s in [-1.0f32, 1.0] {
        slab(&mut b, [x + s * half - 0.45, x + s * half + 0.45], [0.0, 10.4], [0.0, 0.85], gold);
    }
    slab(&mut b, [x - half + 0.45, x + half - 0.45], [3.65, 4.85], [0.62, 0.80], dark);
    b.mat(MAT_GLOW);
    text(&mut b, "GRAND MALL", v3(x, 3.88, 0.82), Vec3::X, Vec3::Y, 0.78, [1.0, 0.72, 0.22]);
    canopy(&mut b, [x - 2.6, x + 2.6], 2.75, 2.0, dark);
    // Blank walls with pillars and tall posters
    for s in 1..4 {
        let len = face(&mut b, s, w, d);
        b.mat(MAT_CONCRETE);
        let n = (len / 6.0) as i32;
        for k in 0..=n {
            let u = -len * 0.5 + len * k as f32 / n as f32;
            slab(&mut b, [u - 0.35, u + 0.35], [0.45, p.top()], [0.0, 0.16], mul_rgb(sand, 0.82));
        }
        b.mat(MAT_PLAIN);
        for (k, name) in ["CINEMA", "FOOD COURT", "SALE 50%"].into_iter().enumerate() {
            let u = (k as f32 - 1.0) * len / n as f32 * 2.0;
            let u = u + len / n as f32 * if n % 2 == 1 { 0.0 } else { 0.5 };
            slab(&mut b, [u - 2.2, u + 2.2], [4.6, 8.6], [0.0, 0.10], paints[(k + s) % 4]);
            text(&mut b, name, v3(u, 6.2, 0.115), Vec3::X, Vec3::Y, (4.0 * 1.05 / name.len() as f32).min(0.7), [0.90, 0.86, 0.74]);
        }
    }
    b.set_xf(Mat4::IDENTITY);
    // Glass over the atrium, in a frame
    let (lo, hi, y) = (SKYLIGHT.0, SKYLIGHT.1, p.deck());
    b.mat(MAT_PAINT);
    let (c, s) = ((lo + hi) * 0.5, hi - lo);
    b.bx(v3(c.x, y + 0.35, c.y), v3(s.x, 0.7, s.y), dark);
    b.mat(MAT_GLOW);
    for i in 0..5 {
        for j in 0..4 {
            let q = lo + s * Vec2::new((i as f32 + 0.5) / 5.0, (j as f32 + 0.5) / 4.0);
            b.bx(v3(q.x, y + 0.72, q.y), v3(s.x / 5.0 - 0.2, 0.06, s.y / 4.0 - 0.2), [0.16, 0.22, 0.25]);
        }
    }
    b.finish_raw()
}
