//! Omaha beach: the ground from the sea to the fields over the bluff, landing craft, obstacles,
//! German concrete and the fleet. The sea is at -Z and the Germans at +Z.

use std::f32::consts::PI;
#[cfg(test)]
use std::f32::consts::TAU;
use std::sync::OnceLock;

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

/// Side of the terrain mesh before `stretch` pulls its edges to the horizon.
const SIZE: f32 = 420.0;
/// Up to here the mesh keeps its own scale.
const NEAR: f32 = 150.0;
/// Mean line of the water.
pub const SHORE: f32 = -95.0;
/// Upper bound of `height`.
pub const MAX_HEIGHT: f32 = 24.0;
/// People wade up to this far into the sea.
const WADE: f32 = 12.0;

/// Embrasure of a pillbox: floor at the ground, sill and lintel. A soldier fires over the sill.
pub const PILLBOX: Vec3 = Vec3::new(5.6, 2.75, 4.6);
pub const SILL: f32 = 1.12;
pub const LINTEL: f32 = 1.86;
/// Concrete house of a cannon, open to the sea.
pub const CASEMATE: Vec3 = Vec3::new(9.0, 4.6, 8.5);
/// Axis of the cannon over the floor of its casemate, and its muzzle from there.
pub const GUN_PIVOT: Vec3 = Vec3::new(0.0, 1.75, 0.4);
pub const GUN_MUZZLE: f32 = 6.1;

/// Machine-gun nests: place, and whether it is a pillbox (or a ring of sandbags).
pub const NESTS: [(Vec2, bool); 6] = [
    (Vec2::new(-92.0, 27.0), true),
    (Vec2::new(-57.0, 45.0), false),
    (Vec2::new(-21.0, 26.0), true),
    (Vec2::new(17.0, 44.0), false),
    (Vec2::new(59.0, 26.0), true),
    (Vec2::new(95.0, 43.0), false),
];
/// Coastal cannons on the edge of the bluff.
pub const GUNS: [Vec2; 3] = [Vec2::new(-78.0, 70.0), Vec2::new(-2.0, 73.0), Vec2::new(77.0, 70.0)];

/// Landing craft: half width inside, height of the deck over the keel and where the ramp hinges.
pub const HOLD: f32 = 1.35;
pub const DECK: f32 = 0.42;
pub const BOW: f32 = 5.2;
pub const RAMP: f32 = 2.5;

/// How far the water line moves from `SHORE` at `x`.
fn sway(x: f32) -> f32 {
    3.0 * (x * 0.021).sin() + 1.6 * (x * 0.057 + 1.0).sin()
}

/// Where the sea ends at `x`.
pub fn waterline(x: f32) -> f32 {
    SHORE - sway(x)
}

/// 1 in the middle of the two valleys that lead off the beach.
fn draw(x: f32) -> f32 {
    let bell = |c: f32, w: f32| (-((x - c) / w).powi(2)).exp();
    (bell(-39.0, 9.0) + bell(38.0, 10.0)).min(1.0)
}

fn land(x: f32, z: f32) -> f32 {
    let s = z - SHORE + sway(x);
    if s < 0.0 {
        let d = -s;
        return -(0.045 * d + 0.00035 * d * d).min(16.0);
    }
    let sand = 0.030 * s.min(74.0) + 0.10 * (s * 0.19 + x * 0.013).sin() * smooth(4.0, 20.0, s) * smooth(66.0, 56.0, s);
    // Shingle thrown up by the storms, and the flat behind it
    let bank = 1.45 * smooth(66.0, 71.5, s) - 0.45 * smooth(72.0, 77.0, s);
    let shelf = 0.9 * smooth(76.0, 104.0, s);
    let d = draw(x);
    let foot = 103.0 + 2.5 * (x * 0.09).sin();
    let rise = smooth(foot, foot + 54.0, s) * (1.0 - d) + smooth(foot + 4.0, foot + 104.0, s) * d;
    let gullies = 0.7 * ((x * 0.21 + z * 0.05).sin() + (x * 0.093 - z * 0.12).cos()) * (rise * (1.0 - rise) * 4.0);
    let fields = 0.45 * (x * 0.05).sin() * (z * 0.043).cos() * rise;
    sand + bank + shelf + 16.6 * rise + gullies + fields
}

/// Level floors for the nests and the cannons: place, radius and height.
fn floors() -> &'static [(Vec2, f32, f32); 9] {
    static ALL: OnceLock<[(Vec2, f32, f32); 9]> = OnceLock::new();
    ALL.get_or_init(|| {
        std::array::from_fn(|i| {
            let (p, r) = if i < 6 { (NESTS[i].0, 4.0) } else { (GUNS[i - 6], 6.8) };
            (p, r, land(p.x, p.y))
        })
    })
}

fn ground(x: f32, z: f32) -> f32 {
    let mut y = land(x, z);
    if z > 12.0 && z < 92.0 {
        for &(p, r, h) in floors() {
            let d2 = (x - p.x) * (x - p.x) + (z - p.y) * (z - p.y);
            if d2 < (r + 6.0) * (r + 6.0) {
                y += (h - y) * smooth(r + 6.0, r, d2.sqrt());
            }
        }
    }
    y
}

/// Feet of whoever wades reach the bottom; boats and shells far out see the surface.
pub fn height(x: f32, z: f32) -> f32 {
    ground(x, z).max(-0.75)
}

/// Closest point to `p` where somebody can stand, `margin` meters from deep water.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    Vec2::new(p.x, p.y.max(SHORE - sway(p.x) - WADE + margin))
}

/// Pulls the edge of the mesh far out, so that the coast goes on to the horizon.
fn stretch(u: f32) -> f32 {
    let over = (u.abs() - NEAR).max(0.0) / (SIZE * 0.5 - NEAR);
    u + u.signum() * 640.0 * over * over
}

pub fn terrain() -> MeshData {
    let (wet, sand, pebble) = (srgb(0.42, 0.37, 0.29), srgb(0.66, 0.59, 0.45), srgb(0.47, 0.45, 0.42));
    let (grass, dry, dirt) = (srgb(0.27, 0.34, 0.16), srgb(0.47, 0.44, 0.25), srgb(0.40, 0.32, 0.23));
    let soot = srgb(0.13, 0.12, 0.11);
    let mut mesh = grid(
        SIZE,
        MAT_TERRAIN,
        |x, z| ground(stretch(x), stretch(z)),
        |u, y, w, n| {
            let (x, z) = (stretch(u), stretch(w));
            let p = v3(x, y, z);
            let (n1, n2) = (fbm3(p * 0.06 + Vec3::splat(5.0), 4), fbm3(p * 0.45, 3));
            let s = z - SHORE + sway(x);
            let mut c = lerp_rgb(wet, sand, smooth(8.0, 46.0, s + (n2 - 0.5) * 12.0));
            c = lerp_rgb(c, pebble, smooth(64.0, 68.0, s) * smooth(82.0, 75.0, s));
            let green = lerp_rgb(lerp_rgb(grass, dry, smooth(0.40, 0.62, n1)), dirt, smooth(0.60, 0.72, n2) * 0.6);
            c = lerp_rgb(c, green, smooth(80.0, 92.0, s + (n2 - 0.5) * 16.0));
            c = lerp_rgb(c, lerp_rgb(sand, dirt, 0.6), smooth(0.93, 0.86, n.y) * smooth(96.0, 106.0, s) * 0.8);
            // The paths up the valleys
            c = lerp_rgb(c, dirt, smooth(0.80, 0.97, draw(x + (z * 0.09).sin() * 2.0)) * smooth(80.0, 96.0, s) * 0.8);
            // Craters of the bombardment
            for (cx, cz, r) in CRATERS {
                let d = Vec2::new(x - cx, z - cz).length() / r + (n2 - 0.5) * 0.7;
                c = lerp_rgb(c, soot, smooth(1.25, 0.35, d) * 0.80);
            }
            mul_rgb(c, 0.78 + 0.44 * n2)
        },
    );
    for v in &mut mesh.vertices {
        v.position[0] = stretch(v.position[0]);
        v.position[2] = stretch(v.position[2]);
    }
    mesh
}

/// Scorched places: x, z and radius.
const CRATERS: [(f32, f32, f32); 16] = [
    (-70.0, -58.0, 4.0), (-34.0, -40.0, 5.0), (-8.0, -62.0, 3.6), (22.0, -44.0, 4.6), (49.0, -66.0, 4.2), (81.0, -38.0, 5.2),
    (-88.0, -28.0, 4.4), (-49.0, 0.0, 5.4), (-12.0, 2.0, 4.2), (30.0, 5.0, 5.2), (72.0, 0.0, 4.6), (-102.0, 8.0, 5.0),
    (-25.0, 88.0, 6.0), (35.0, 92.0, 5.6), (100.0, 84.0, 5.0), (4.0, -26.0, 3.8),
];

fn sea_gray(k: f32) -> Rgb {
    mul_rgb(srgb(0.40, 0.45, 0.47), k)
}

/// LCVP "Higgins boat": plywood hull around an open hold, helm at the stern. Keel at y = 0, the
/// waterline at about 0.75, bow to +Z; the ramp is `higgins_ramp`.
pub fn higgins() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (g, d, w) = (sea_gray(1.0), sea_gray(0.72), srgb(0.42, 0.36, 0.27));
    // Bottom with its spoon bow
    b.loft(
        &[
            rz(0.0, 0.42, -5.4, 1.40, 0.30, d).p(3.6),
            rz(0.0, 0.40, -3.0, 1.62, 0.36, d).p(3.6),
            rz(0.0, 0.40, 2.5, 1.62, 0.36, d).p(3.4),
            rz(0.0, 0.46, 4.4, 1.50, 0.30, d).p(3.2),
            rz(0.0, 0.62, 5.3, 1.34, 0.14, d).p(3.2),
        ],
        20,
        true,
        true,
    );
    for s in [-1.0f32, 1.0] {
        // Side: sheer that rises to the bow, with the armor plates and a rub rail
        let x = s * (HOLD + 0.10);
        b.rbox(v3(x + s * 0.06, 1.30, -0.4), v3(0.14, 1.70, 9.9), 0.04, g);
        b.rbox(v3(x + s * 0.02, 1.62, 4.75), v3(0.16, 1.52, 1.0), 0.05, g);
        b.rbox(v3(x + s * 0.15, 2.12, -0.4), v3(0.12, 0.12, 10.0), 0.04, d);
        b.rbox(v3(x + s * 0.15, 0.98, -0.2), v3(0.08, 0.10, 9.4), 0.03, d);
        for k in 0..7 {
            b.rbox(v3(x - s * 0.04, 1.30, -3.6 + k as f32 * 1.25), v3(0.08, 1.62, 0.10), 0.02, mul_rgb(g, 0.85));
        }
        for k in 0..4 {
            b.rbox(v3(x + s * 0.145, 1.56, -3.0 + k as f32 * 2.0), v3(0.02, 0.80, 1.80), 0.008, sea_gray(0.90));
        }
        // Gun tubs at the stern
        b.cyl(v3(s * 0.78, 1.95, -4.55), v3(s * 0.78, 2.45, -4.55), 0.52, 0.52, 16, d);
    }
    // Transom, engine cover, helm and stern deck
    b.rbox(v3(0.0, 1.30, -5.35), v3(3.05, 1.70, 0.16), 0.05, g);
    b.rbox(v3(0.0, 1.92, -4.55), v3(2.80, 0.14, 1.60), 0.04, d);
    b.rbox(v3(0.0, 1.22, -3.30), v3(1.30, 1.10, 1.30), 0.08, g);
    b.rbox(v3(0.95, 1.55, -3.45), v3(0.62, 1.70, 0.50), 0.06, d);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.95, 2.30, -3.78), v3(0.95, 2.36, -3.84), 0.24, 0.24, 16, srgb(0.10, 0.10, 0.10));
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.78, 2.35, -4.55), v3(s * 0.78, 2.70, -4.55), 0.05, 0.05, 8, srgb(0.14, 0.14, 0.14));
        b.rbox(v3(s * 0.78, 2.74, -4.62), v3(0.08, 0.12, 0.46), 0.02, srgb(0.10, 0.10, 0.11));
        b.cyl(v3(s * 0.78, 2.76, -4.85), v3(s * 0.78, 2.80, -5.60), 0.035, 0.030, 10, srgb(0.10, 0.10, 0.11));
    }
    b.cyl(v3(-1.38, 2.0, -5.2), v3(-1.38, 3.7, -5.3), 0.03, 0.02, 6, srgb(0.2, 0.2, 0.2));
    // Planks of the hold
    b.mat(MAT_WOOD);
    for k in 0..9 {
        b.bx(v3(-1.20 + k as f32 * 0.30, DECK, 1.2), v3(0.285, 0.05, 7.9), mul_rgb(w, 0.80 + 0.25 * hash2(k, 7)));
    }
    b.finish()
}

/// Ramp of the landing craft, hinged at the origin along X: up it is a wall over +Y, with the
/// outside at +Z.
pub fn higgins_ramp() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, RAMP * 0.5, 0.03), v3(HOLD * 2.0, RAMP, 0.09), 0.03, sea_gray(1.0));
    for k in 0..4 {
        b.rbox(v3(-1.05 + k as f32 * 0.70, RAMP * 0.5, 0.09), v3(0.09, RAMP - 0.15, 0.05), 0.015, sea_gray(0.80));
    }
    b.mat(MAT_WOOD);
    for k in 0..8 {
        b.bx(v3(0.0, 0.20 + k as f32 * 0.30, -0.03), v3(2.40, 0.06, 0.05), srgb(0.36, 0.31, 0.24));
    }
    b.finish()
}

/// Troops packed in a landing craft, seen from afar: helmets and shoulders over the sides.
pub fn boat_load() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    for k in 0..18 {
        let (row, side) = (k / 3, k % 3);
        let j = hash2(k, 11) - 0.5;
        let p = v3((side as f32 - 1.0) * 0.82 + j * 0.16, DECK, 3.8 - row as f32 * 1.05 + (hash2(k, 5) - 0.5) * 0.3);
        let low = 0.10 * hash2(k, 2);
        b.loft(&[ry(p.x, p.y + 0.1, p.z, 0.17, 0.15, srgb(0.30, 0.29, 0.20)), ry(p.x, p.y + 0.95, p.z, 0.20, 0.17, srgb(0.38, 0.35, 0.24)), ry(p.x, p.y + 1.36 - low, p.z, 0.22, 0.15, srgb(0.38, 0.35, 0.24)), ry(p.x, p.y + 1.46 - low, p.z, 0.08, 0.08, srgb(0.55, 0.40, 0.30))], 8, false, true);
        b.blob(p + v3(0.0, 1.58 - low, 0.0), v3(0.10, 0.11, 0.11), 2.0, Quat::IDENTITY, 8, srgb(0.55, 0.40, 0.30));
        b.blob(p + v3(0.0, 1.66 - low, 0.0), v3(0.14, 0.11, 0.16), 2.0, Quat::IDENTITY, 10, srgb(0.29, 0.31, 0.19));
        b.rbox(p + v3(0.0, 1.10 - low, -0.20), v3(0.28, 0.40, 0.14), 0.03, srgb(0.48, 0.44, 0.31));
    }
    b.finish()
}

fn concrete(k: f32) -> Rgb {
    mul_rgb(srgb(0.56, 0.54, 0.49), k)
}

/// Rain streaks under the edges and the grain of the boards.
fn weather(b: &mut MeshBuilder, m: Mark, top: f32) {
    b.paint(m, |p, n, c| {
        let streak = fbm3(v3(p.x * 2.6, p.y * 0.25, p.z * 2.6), 3);
        let side = 1.0 - n.y.abs();
        let damp = smooth(0.9, 0.0, p.y) * 0.25 + smooth(top - 1.6, top, p.y) * smooth(0.45, 0.65, streak) * 0.35 * side;
        mul_rgb(c, (0.86 + 0.28 * fbm3(p * 0.9, 3)) * (1.0 - damp))
    });
}

/// Pillbox for a machine gun. The embrasure faces +Z and the room behind it is real.
pub fn pillbox() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (w, h, l) = (PILLBOX.x, PILLBOX.y, PILLBOX.z);
    let m = b.mark();
    let t = 0.75;
    // Sill, lintel, cheeks, sides and back
    b.rbox(v3(0.0, SILL * 0.5 - 0.4, l * 0.5 - t * 0.5), v3(w, SILL + 0.8, t), 0.05, concrete(1.0));
    b.rbox(v3(0.0, (LINTEL + h) * 0.5, l * 0.5 - t * 0.5), v3(w, h - LINTEL, t), 0.05, concrete(1.0));
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * (w * 0.5 - 0.75), h * 0.5, l * 0.5 - t * 0.5), v3(1.5, h, t), 0.05, concrete(0.98));
        b.rbox(v3(s * (w * 0.5 - t * 0.5), h * 0.5 - 0.4, 0.0), v3(t, h + 0.8, l), 0.05, concrete(1.0));
        // Stepped cheeks that keep splinters out
        b.rbox(v3(s * 1.52, (SILL + LINTEL) * 0.5, l * 0.5 - 0.14), v3(0.32, LINTEL - SILL, 0.20), 0.02, concrete(0.90));
    }
    b.rbox(v3(-1.0, h * 0.5 - 0.4, -l * 0.5 + 0.3), v3(w - 2.0, h + 0.8, 0.6), 0.05, concrete(1.0));
    // Roof slab with its eave
    b.rbox(v3(0.0, h + 0.10, 0.05), v3(w + 0.5, 0.62, l + 0.5), 0.10, concrete(0.95));
    b.rbox(v3(0.0, h + 0.52, -0.2), v3(w - 1.0, 0.30, l - 1.0), 0.12, concrete(0.92));
    weather(&mut b, m, h);
    b.bx(v3(0.0, 0.02, 0.0), v3(w - 1.0, 0.06, l - 0.8), concrete(0.5));
    // Turf on the roof
    b.mat(MAT_FOLIAGE);
    b.blob(v3(0.0, h + 0.62, -0.4), v3(w * 0.42, 0.24, l * 0.36), 2.6, Quat::IDENTITY, 14, srgb(0.27, 0.33, 0.16));
    b.finish()
}

/// Concrete house of a cannon: side walls that open to the sea at +Z and a thick stepped roof.
pub fn casemate() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let (w, h, l) = (CASEMATE.x, CASEMATE.y, CASEMATE.z);
    let m = b.mark();
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * (w * 0.5 - 0.7), h * 0.5 - 1.0, -0.3), v3(1.4, h + 2.0, l - 0.6), 0.08, concrete(1.0));
        let q = Quat::from_rotation_y(s * 0.42);
        b.rbox_rot(v3(s * (w * 0.5 - 0.55), h * 0.5 - 1.0, l * 0.5 - 0.4), v3(1.3, h + 2.0, 1.9), q, 0.08, concrete(0.97));
    }
    b.rbox(v3(0.0, h * 0.5 - 1.0, -l * 0.5 + 0.5), v3(w, h + 2.0, 1.0), 0.08, concrete(1.0));
    // Parapet under the barrel
    b.rbox(v3(0.0, 0.1, l * 0.5 - 0.7), v3(w - 1.4, 1.3, 0.8), 0.06, concrete(0.95));
    for k in 0..3 {
        b.rbox(v3(0.0, h - 0.55 - k as f32 * 0.32, l * 0.5 - 0.6 - k as f32 * 0.36), v3(w - 1.2, 0.34, 0.5), 0.03, concrete(0.92));
    }
    b.rbox(v3(0.0, h + 0.45, 0.0), v3(w + 0.7, 1.15, l + 0.5), 0.14, concrete(0.96));
    b.rbox(v3(0.0, h + 1.20, -0.5), v3(w - 1.4, 0.50, l - 1.6), 0.14, concrete(0.92));
    weather(&mut b, m, h);
    b.bx(v3(0.0, 0.03, 0.0), v3(w - 1.6, 0.08, l - 1.0), concrete(0.55));
    // Ammunition along the wall
    b.mat(MAT_GUNMETAL);
    for k in 0..8 {
        let c = v3(-2.75, 0.16 + (k / 4) as f32 * 0.20, -2.6 + (k % 4) as f32 * 0.24);
        b.cyl(c, c + v3(0.95, 0.0, 0.0), 0.085, 0.085, 8, srgb(0.62, 0.46, 0.18));
        b.cyl(c + v3(0.95, 0.0, 0.0), c + v3(1.24, 0.0, 0.0), 0.078, 0.010, 8, srgb(0.16, 0.16, 0.15));
    }
    b.finish()
}

/// 88 mm cannon: everything that turns, around `GUN_PIVOT`, barrel along +Z.
pub fn gun_88() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let g = srgb(0.38, 0.38, 0.31);
    let t = srgb(0.30, 0.31, 0.27);
    b.rbox(v3(0.0, -0.02, -0.55), v3(0.62, 0.62, 2.1), 0.08, g);
    b.cyl(v3(0.0, 0.0, 0.4), v3(0.0, 0.0, 2.6), 0.185, 0.155, 16, t);
    b.cyl(v3(0.0, 0.0, 2.6), v3(0.0, 0.0, 5.6), 0.125, 0.090, 16, t);
    // Muzzle brake
    b.loft(&[rz(0.0, 0.0, 5.55, 0.10, 0.10, t), rz(0.0, 0.0, 5.62, 0.17, 0.17, t), rz(0.0, 0.0, 5.80, 0.17, 0.17, t), rz(0.0, 0.0, 5.84, 0.12, 0.12, t), rz(0.0, 0.0, 5.90, 0.16, 0.16, t), rz(0.0, 0.0, 6.06, 0.15, 0.15, t), rz(0.0, 0.0, GUN_MUZZLE, 0.11, 0.11, t)], 16, true, true);
    b.cyl(v3(0.0, 0.0, GUN_MUZZLE), v3(0.0, 0.0, GUN_MUZZLE + 0.01), 0.06, 0.06, 12, [0.002; 3]);
    b.cyl(v3(0.0, 0.32, -0.4), v3(0.0, 0.32, 1.9), 0.09, 0.09, 12, g);
    b.cyl(v3(0.0, -0.30, -0.4), v3(0.0, -0.30, 1.4), 0.10, 0.10, 12, g);
    b.rbox(v3(0.0, 0.0, -1.75), v3(0.46, 0.50, 0.46), 0.05, t);
    // Shield in two leaves
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 0.88, 0.20, 0.75), v3(1.40, 1.60, 0.05), Quat::from_rotation_y(s * 0.30), srgb(0.42, 0.42, 0.33));
        b.cyl(v3(s * 0.45, -0.1, -0.7), v3(s * 0.62, -0.1, -0.7), 0.17, 0.17, 14, t);
    }
    // Pedestal, as deep as the pivot is high
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, -1.70, -0.2), v3(0.0, -0.35, -0.2), 0.62, 0.38, 18, g);
    b.finish()
}

/// Belgian gate: a steel fence with braces, facing the sea at -Z.
pub fn belgian_gate() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let r = srgb(0.36, 0.21, 0.13);
    for k in 0..6 {
        let x = -1.5 + k as f32 * 0.6;
        b.bx(v3(x, 1.10, 0.0), v3(0.11, 2.30, 0.09), mul_rgb(r, 0.85 + 0.3 * hash2(k, 3)));
    }
    for y in [0.15f32, 1.15, 2.20] {
        b.bx(v3(0.0, y, 0.05), v3(3.20, 0.12, 0.09), r);
    }
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 1.3, 2.10, 0.08), v3(s * 1.3, 0.10, 2.10)], 0.055, 0.055, 6, mul_rgb(r, 0.9));
        b.bx(v3(s * 1.3, 0.08, 1.05), v3(0.11, 0.11, 2.10), r);
    }
    b.finish()
}

/// Slanted log with a mine on its tip, toward the sea at -Z.
pub fn mined_stake() -> MeshData {
    let mut b = MeshBuilder::new(MAT_BARK);
    let c = srgb(0.30, 0.23, 0.17);
    b.tube(&[v3(0.0, -0.30, 1.50), v3(0.02, 0.85, 0.10), v3(0.0, 1.75, -1.15)], 0.13, 0.10, 9, c);
    b.tube(&[v3(-0.55, -0.20, -0.30), v3(0.0, 1.10, -0.25)], 0.085, 0.075, 8, mul_rgb(c, 0.9));
    b.tube(&[v3(0.55, -0.20, -0.30), v3(0.0, 1.10, -0.25)], 0.085, 0.075, 8, mul_rgb(c, 0.9));
    b.mat(MAT_PAINT);
    let q = Quat::from_rotation_x(-0.62);
    b.cyl(v3(0.0, 1.80, -1.20) - q * Vec3::Y * 0.02, v3(0.0, 1.80, -1.20) + q * Vec3::Y * 0.10, 0.17, 0.15, 16, srgb(0.17, 0.18, 0.15));
    b.finish()
}

/// Destroyer of the bombardment force, bow to +Z, waterline at y = 0.
pub fn destroyer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (g, d) = (srgb(0.36, 0.40, 0.44), srgb(0.24, 0.27, 0.30));
    b.loft(
        &[
            rz(0.0, 0.6, -52.0, 3.4, 3.2, g).p(3.0),
            rz(0.0, 0.4, -34.0, 5.2, 3.6, g).p(3.0),
            rz(0.0, 0.6, 0.0, 5.7, 3.9, g).p(3.0),
            rz(0.0, 1.4, 28.0, 4.4, 4.6, g).p(2.6),
            rz(0.0, 2.3, 46.0, 2.0, 5.2, g).p(2.2),
            rz(0.0, 3.2, 55.0, 0.3, 4.6, g),
        ],
        20,
        true,
        true,
    );
    // Bridge, funnels, turrets, mast
    b.rbox(v3(0.0, 6.4, 13.0), v3(7.0, 5.2, 11.0), 0.5, g);
    b.rbox(v3(0.0, 10.2, 13.5), v3(5.4, 3.0, 6.0), 0.4, mul_rgb(g, 1.05));
    b.bx(v3(0.0, 10.7, 16.55), v3(4.8, 0.8, 0.1), srgb(0.05, 0.06, 0.07));
    b.rbox(v3(0.0, 5.4, -14.0), v3(6.0, 3.0, 26.0), 0.4, d);
    for z in [-1.0f32, -14.0] {
        b.loft(&[ry(0.0, 6.0, z, 1.7, 2.4, g), ry(0.0, 13.5, z - 0.8, 1.5, 2.1, g), ry(0.0, 14.4, z - 0.9, 1.5, 2.1, d)], 14, false, true);
    }
    b.mat(MAT_GUNMETAL);
    for (z, y, s) in [(36.0f32, 6.2f32, 1.0f32), (27.0, 8.6, 1.0), (-31.0, 6.6, -1.0), (-41.0, 5.0, -1.0)] {
        b.rbox(v3(0.0, y, z), v3(3.6, 2.4, 4.4), 0.4, d);
        for x in [-0.6f32, 0.6] {
            b.cyl(v3(x, y + 0.3, z + s * 2.0), v3(x, y + 1.0, z + s * 7.0), 0.18, 0.13, 8, d);
        }
    }
    b.cyl(v3(0.0, 11.0, 9.0), v3(0.0, 24.0, 8.0), 0.30, 0.14, 8, d);
    b.bx(v3(0.0, 20.0, 8.3), v3(5.0, 0.16, 0.16), d);
    b.rbox(v3(0.0, 22.5, 8.2), v3(2.2, 1.0, 0.3), 0.08, d);
    b.finish()
}

/// Barrage balloon, nose to +Z, with the cable that holds it.
pub fn balloon() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let s = srgb(0.62, 0.64, 0.66);
    let rings: Vec<Ring> = (0..=12)
        .map(|k| {
            let t = k as f32 / 12.0;
            let r = (t * PI).sin().max(0.02).powf(0.62) * (1.0 - 0.22 * (1.0 - t));
            rz(0.0, 0.0, -9.0 + 18.0 * t, 3.6 * r, 3.6 * r, s)
        })
        .collect();
    b.loft(&rings, 20, true, true);
    for a in [PI, PI * 0.33, -PI * 0.33] {
        let q = Quat::from_rotation_z(a);
        b.blob(q * v3(0.0, 3.4, -7.2), if a == PI { v3(0.9, 2.6, 3.0) } else { v3(0.9, 2.4, 2.8) }, 2.0, q, 12, mul_rgb(s, 0.92));
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, -3.2, 1.0), v3(3.0, -80.0, 4.0), 0.05, 0.05, 5, srgb(0.2, 0.2, 0.2));
    b.finish()
}

/// Point on a circle, for whoever stands around something.
#[cfg(test)]
pub fn around(k: usize, n: usize, r: f32) -> Vec2 {
    Vec2::from_angle(k as f32 / n as f32 * TAU) * r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_beach_rises_from_the_sea_to_the_guns() {
        for x in (-130..=130).step_by(5).map(|x| x as f32) {
            assert!(ground(x, SHORE - 10.0) < -0.1 && ground(x, SHORE + 12.0) > 0.0, "shore at {x}");
            assert!(ground(x, 120.0) > 17.0 && ground(x, 120.0) < MAX_HEIGHT);
            for z in -108..=140 {
                let q = footing(Vec2::new(x, z as f32), 0.3);
                assert!(ground(q.x, q.y) > -0.85, "too deep at {q}");
                assert!(height(x, z as f32) <= MAX_HEIGHT);
            }
        }
    }

    #[test]
    fn nests_and_guns_stand_on_level_ground_and_see_the_water() {
        let sites = NESTS.iter().map(|n| (n.0, 2.4)).chain(GUNS.iter().map(|&g| (g, 4.2)));
        for (p, r) in sites {
            let y = ground(p.x, p.y);
            for k in 0..12 {
                let q = p + around(k, 12, r);
                assert!((ground(q.x, q.y) - y).abs() < 0.05, "{p}: slope");
            }
            // From the eyes to a man in the surf
            let (from, to) = (v3(p.x, y + 1.45, p.y - r - 0.6), v3(p.x * 0.8, 1.2, SHORE + 6.0));
            for k in 1..200 {
                let s = from.lerp(to, k as f32 / 200.0);
                assert!(s.y > ground(s.x, s.z), "{p} is blind at {s}");
            }
        }
    }
}
