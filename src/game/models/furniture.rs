//! Furniture of homes, offices, shops and hospitals, and the goods of the shelves. Cloth and goods
//! are pale: the instance gives them their color.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const STEEL: Rgb = [0.42, 0.43, 0.45];
const DARK: Rgb = [0.030, 0.031, 0.035];
const BLACK: Rgb = [0.012, 0.012, 0.014];

fn oak() -> Rgb {
    srgb(0.57, 0.44, 0.31)
}

fn enamel() -> Rgb {
    srgb(0.90, 0.90, 0.88)
}

fn cotton() -> Rgb {
    srgb(0.88, 0.87, 0.84)
}

/// Fine wood: the one of the engine has the planks of a floor. Each board has its own shade, darker
/// toward the ends.
fn board(b: &mut MeshBuilder, c: Vec3, size: Vec3, col: Rgb) {
    let shade = 0.88 + 0.24 * hash2((c.x * 97.0) as i32 + (c.y * 31.0) as i32, (c.z * 53.0) as i32);
    b.mat(MAT_PLAIN);
    b.rbox(c, size, 0.006, mul_rgb(col, shade));
}

/// Bar that hangs from two posts, in front of a door or a drawer.
fn handle(b: &mut MeshBuilder, c: Vec3, half: Vec3, col: Rgb) {
    b.mat(MAT_GUNMETAL);
    let out = v3(0.0, 0.0, 0.022);
    b.tube(&[c - half, c - half * 0.92 + out, c + half * 0.92 + out, c + half], 0.006, 0.006, 6, col);
}

fn cushion(b: &mut MeshBuilder, c: Vec3, half: Vec3, q: Quat, col: Rgb) {
    b.mat(MAT_CLOTH);
    b.blob(c, half, 5.0, q, 16, col);
}

/// Pillow: thick in the middle and thin at the seams.
fn pillow(b: &mut MeshBuilder, c: Vec3, half: Vec3, q: Quat) {
    b.mat(MAT_CLOTH);
    b.blob(c, half, 3.2, q, 14, cotton());
}

pub fn sofa() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let (col, low) = (cotton(), mul_rgb(cotton(), 0.80));
    b.rbox(v3(0.0, 0.20, -0.01), v3(1.50, 0.20, 0.82), 0.03, low);
    b.rbox(v3(0.0, 0.50, -0.36), v3(1.40, 0.60, 0.17), 0.06, low);
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_CLOTH);
        b.rbox(v3(s * 0.70, 0.37, 0.0), v3(0.20, 0.50, 0.88), 0.07, col);
        cushion(&mut b, v3(s * 0.30, 0.37, 0.07), v3(0.298, 0.095, 0.36), Quat::IDENTITY, col);
        cushion(&mut b, v3(s * 0.30, 0.62, -0.23), v3(0.292, 0.225, 0.095), Quat::from_rotation_x(-0.16), col);
        for z in [-0.36f32, 0.36] {
            b.mat(MAT_PLAIN);
            b.cyl(v3(s * 0.68, 0.0, z), v3(s * 0.68, 0.11, z), 0.018, 0.026, 8, mul_rgb(oak(), 0.4));
        }
    }
    b.finish_grounded()
}

/// Bed with its head at -Z. The blanket falls over the sides.
pub fn bed(w: f32) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = mul_rgb(oak(), 0.75);
    let h = w * 0.5;
    for k in 0..3 {
        board(&mut b, v3(0.0, 0.44 + k as f32 * 0.19, -1.02), v3(w - 0.10, 0.18, 0.030), wood);
    }
    board(&mut b, v3(0.0, 0.26, 1.03), v3(w - 0.10, 0.20, 0.03), wood);
    for s in [-1.0f32, 1.0] {
        board(&mut b, v3(s * (h - 0.03), 0.475, -1.02), v3(0.06, 0.95, 0.06), wood);
        board(&mut b, v3(s * (h - 0.03), 0.20, 1.02), v3(0.06, 0.40, 0.06), wood);
        board(&mut b, v3(s * (h - 0.025), 0.26, 0.0), v3(0.03, 0.16, 2.0), wood);
    }
    b.mat(MAT_CLOTH);
    b.rbox(v3(0.0, 0.38, 0.0), v3(w - 0.17, 0.215, 1.98), 0.06, mul_rgb(cotton(), 0.95));
    // Blanket: a skin over the mattress, with folds that are deeper where it hangs
    let (rows, cols) = (15usize, 13usize);
    let lay = |i: usize, j: usize, up: f32| {
        let (u, v) = (j as f32 / (cols - 1) as f32 * 2.0 - 1.0, i as f32 / (rows - 1) as f32);
        let reach = h + 0.16;
        let x = u * reach;
        let over = (x.abs() - (h - 0.060)).max(0.0);
        let fold = 0.012 * (v * 23.0 + u * 2.0).sin() * (0.3 + over * 9.0) + 0.012 * (fbm3(v3(x * 5.0, 1.0, v * 9.0), 3) - 0.5);
        Vec3::new((x - x.signum() * over).clamp(-h, h) + x.signum() * (over * 0.30).min(0.022) + fold * over.min(0.1) * 4.0, 0.507 - over * 0.95 + fold + up, -0.42 + v * 1.44)
    };
    let sheet: Vec<Vec<Vec3>> = (0..rows).map(|i| (0..cols).map(|j| lay(i, j, 0.0)).collect()).collect();
    let cover = srgb(0.52, 0.60, 0.68);
    b.skin(&sheet, false, true, cover);
    // Turned back at the top
    b.rbox(v3(0.0, 0.512, -0.40), v3(w - 0.11, 0.035, 0.22), 0.016, cotton());
    let n = if w > 1.3 { 2 } else { 1 };
    for k in 0..n {
        let x = (k as f32 - (n - 1) as f32 * 0.5) * 0.72;
        pillow(&mut b, v3(x, 0.555, -0.76), v3(0.32, 0.075, 0.20), Quat::from_rotation_x(0.12));
    }
    b.finish_grounded()
}

fn leg(b: &mut MeshBuilder, x: f32, z: f32, top: f32, thick: f32, col: Rgb) {
    b.mat(MAT_PLAIN);
    b.loft(&[ry(x, 0.0, z, thick * 0.35, thick * 0.35, col).p(5.0), ry(x, top, z, thick * 0.5, thick * 0.5, col).p(5.0)], 8, true, false);
}

pub fn dining_table() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = oak();
    for k in 0..5 {
        board(&mut b, v3(0.0, 0.732, (k as f32 - 2.0) * 0.1795), v3(1.40, 0.036, 0.178), wood);
    }
    for s in [-1.0f32, 1.0] {
        board(&mut b, v3(0.0, 0.665, s * 0.37), v3(1.20, 0.10, 0.022), mul_rgb(wood, 0.85));
        board(&mut b, v3(s * 0.61, 0.665, 0.0), v3(0.022, 0.10, 0.72), mul_rgb(wood, 0.85));
        for z in [-1.0f32, 1.0] {
            leg(&mut b, s * 0.61, z * 0.37, 0.715, 0.075, mul_rgb(wood, 0.85));
        }
    }
    b.finish_grounded()
}

/// Its back is at -Z.
pub fn wood_chair() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = mul_rgb(oak(), 0.85);
    b.rbox(v3(0.0, 0.445, 0.02), v3(0.44, 0.035, 0.44), 0.014, wood);
    for s in [-1.0f32, 1.0] {
        leg(&mut b, s * 0.185, 0.205, 0.43, 0.042, wood);
        // The back legs go on up to the backrest
        b.tube(&[v3(s * 0.185, 0.0, -0.232), v3(s * 0.185, 0.44, -0.175), v3(s * 0.185, 0.89, -0.232)], 0.016, 0.014, 7, wood);
        board(&mut b, v3(s * 0.185, 0.20, 0.0), v3(0.018, 0.026, 0.38), wood);
        board(&mut b, v3(0.0, 0.395, s * 0.185), v3(0.35, 0.055, 0.018), wood);
    }
    for (k, y) in [0.58f32, 0.70, 0.83].into_iter().enumerate() {
        board(&mut b, v3(0.0, y, -0.192 - k as f32 * 0.014), v3(0.36, 0.06 + k as f32 * 0.008, 0.016), wood);
    }
    b.finish_grounded()
}

pub fn swivel_chair() -> MeshData {
    let mut b = MeshBuilder::new(MAT_MOLDED);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + PI * 0.5;
        let d = v3(a.cos(), 0.0, a.sin());
        b.mat(MAT_MOLDED);
        b.tube(&[v3(0.0, 0.12, 0.0), d * 0.15 + Vec3::Y * 0.115, d * 0.31 + Vec3::Y * 0.075], 0.026, 0.017, 6, DARK);
        let side = v3(-d.z, 0.0, d.x) * 0.024;
        let at = d * 0.305 + Vec3::Y * 0.028;
        b.cyl(at - side, at + side, 0.028, 0.028, 8, BLACK);
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.10, 0.0), v3(0.0, 0.42, 0.0), 0.026, 0.020, 10, STEEL);
    b.mat(MAT_MOLDED);
    b.rbox(v3(0.0, 0.425, 0.0), v3(0.30, 0.03, 0.30), 0.01, DARK);
    b.tube(&[v3(0.0, 0.43, -0.10), v3(0.0, 0.45, -0.27), v3(0.0, 0.66, -0.285)], 0.022, 0.018, 7, DARK);
    let cloth = srgb(0.24, 0.25, 0.28);
    cushion(&mut b, v3(0.0, 0.480, 0.02), v3(0.245, 0.045, 0.240), Quat::IDENTITY, cloth);
    cushion(&mut b, v3(0.0, 0.83, -0.255), v3(0.225, 0.265, 0.038), Quat::from_rotation_x(-0.10), cloth);
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_MOLDED);
        b.tube(&[v3(s * 0.16, 0.43, -0.02), v3(s * 0.285, 0.45, -0.02), v3(s * 0.29, 0.66, -0.02)], 0.014, 0.014, 6, DARK);
        b.rbox(v3(s * 0.29, 0.675, 0.02), v3(0.055, 0.028, 0.25), 0.012, DARK);
    }
    b.finish_grounded()
}

/// Door with a frame around a sunk panel.
fn panel_door(b: &mut MeshBuilder, c: Vec3, w: f32, h: f32, col: Rgb) {
    let rail = (w.min(h) * 0.16).min(0.07);
    b.mat(MAT_PLAIN);
    b.bx(c - Vec3::Z * 0.004, v3(w - rail, h - rail, 0.008), mul_rgb(col, 0.90));
    for s in [-1.0f32, 1.0] {
        b.rbox(c + v3(s * (w - rail) * 0.5, 0.0, 0.0), v3(rail, h, 0.020), 0.004, col);
        b.rbox(c + v3(0.0, s * (h - rail) * 0.5, 0.0), v3(w - rail * 2.0, rail, 0.020), 0.004, col);
    }
}

pub fn wardrobe() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = mul_rgb(oak(), 0.80);
    b.rbox(v3(0.0, 0.04, -0.01), v3(0.94, 0.08, 0.52), 0.004, mul_rgb(wood, 0.6));
    b.rbox(v3(0.0, 1.01, -0.012), v3(0.97, 1.88, 0.545), 0.006, mul_rgb(wood, 0.92));
    b.rbox(v3(0.0, 1.975, 0.0), v3(1.0, 0.05, 0.60), 0.012, wood);
    for s in [-1.0f32, 1.0] {
        panel_door(&mut b, v3(s * 0.2425, 1.26, 0.272), 0.475, 1.32, wood);
        panel_door(&mut b, v3(s * 0.2425, 0.33, 0.272), 0.475, 0.48, wood);
        handle(&mut b, v3(s * 0.045, 1.12, 0.277), Vec3::Y * 0.07, STEEL);
        handle(&mut b, v3(s * 0.2425, 0.51, 0.277), Vec3::X * 0.05, STEEL);
    }
    b.finish_grounded()
}

pub fn drawers() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = oak();
    b.rbox(v3(0.0, 0.42, -0.012), v3(0.86, 0.68, 0.40), 0.005, mul_rgb(wood, 0.55));
    b.rbox(v3(0.0, 0.785, 0.0), v3(0.90, 0.03, 0.45), 0.008, wood);
    for s in [-1.0f32, 1.0] {
        board(&mut b, v3(s * 0.428, 0.42, 0.0), v3(0.024, 0.70, 0.41), wood);
        for z in [-0.17f32, 0.17] {
            leg(&mut b, s * 0.38, z, 0.09, 0.045, mul_rgb(wood, 0.7));
        }
    }
    for k in 0..3 {
        let y = 0.195 + k as f32 * 0.225;
        board(&mut b, v3(0.0, y, 0.194), v3(0.82, 0.215, 0.020), wood);
        for s in [-1.0f32, 1.0] {
            handle(&mut b, v3(s * 0.22, y + 0.02, 0.202), Vec3::X * 0.045, STEEL);
        }
    }
    b.finish_grounded()
}

pub fn bookcase() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = mul_rgb(oak(), 0.75);
    for s in [-1.0f32, 1.0] {
        board(&mut b, v3(s * 0.488, 0.95, 0.0), v3(0.024, 1.90, 0.32), wood);
    }
    b.bx(v3(0.0, 0.95, -0.152), v3(0.96, 1.86, 0.012), mul_rgb(wood, 0.6));
    let spines = [srgb(0.45, 0.12, 0.10), srgb(0.14, 0.24, 0.40), srgb(0.18, 0.32, 0.20), srgb(0.72, 0.62, 0.42), srgb(0.30, 0.20, 0.28), srgb(0.80, 0.78, 0.70), srgb(0.16, 0.15, 0.15)];
    for k in 0..6 {
        let y = 0.075 + k as f32 * 0.362;
        board(&mut b, v3(0.0, y.min(1.888), 0.0), v3(0.952, 0.024, 0.312), wood);
        if k == 5 {
            break;
        }
        b.mat(MAT_PLAIN);
        let mut x = -0.465;
        let mut n = 0;
        // Each shelf ends in a gap, and the last book leans on the others
        let end = 0.10 + 0.34 * hash2(k, 5);
        while x < end {
            let (r, q) = (hash2(k * 17 + n, 3), hash2(n, k * 5 + 11));
            let (w, h, d) = (0.022 + r * 0.034, 0.20 + q * 0.09, 0.15 + r * 0.06);
            let col = mul_rgb(spines[(q * 97.0) as usize % spines.len()], 0.7 + 0.6 * r);
            b.bx(v3(x + w * 0.5, y + 0.012 + h * 0.5, 0.08 - d * 0.5), v3(w - 0.002, h, d), col);
            x += w;
            n += 1;
        }
        b.bx_rot(v3(x + 0.045, y + 0.130, 0.0), v3(0.028, 0.235, 0.17), Quat::from_rotation_z(0.26), mul_rgb(spines[k as usize], 1.1));
    }
    b.finish_grounded()
}

/// Tap with a bent spout that starts at `c` and pours toward +Z.
fn tap(b: &mut MeshBuilder, c: Vec3, high: f32, reach: f32) {
    b.mat(MAT_GUNMETAL);
    let chrome = srgb(0.80, 0.81, 0.82);
    b.cyl(c, c + Vec3::Y * 0.03, 0.026, 0.022, 10, chrome);
    let path: Vec<Vec3> = (0..=6)
        .map(|k| {
            let a = k as f32 / 6.0 * PI;
            c + v3(0.0, high - reach * 0.5 + a.sin() * reach * 0.5, reach * 0.5 - a.cos() * reach * 0.5)
        })
        .collect();
    let mut spout = vec![c];
    spout.extend(path);
    b.tube(&spout, 0.012, 0.010, 7, chrome);
    b.tube(&[c + v3(0.03, 0.03, 0.0), c + v3(0.085, 0.055, 0.0)], 0.008, 0.006, 6, chrome);
}

pub fn kitchen_counter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (front, stone) = (enamel(), srgb(0.30, 0.30, 0.31));
    b.rbox(v3(0.0, 0.05, -0.03), v3(1.18, 0.10, 0.50), 0.004, DARK);
    b.rbox(v3(0.0, 0.41, -0.02), v3(1.20, 0.62, 0.56), 0.004, mul_rgb(front, 0.9));
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.59, 0.80, -0.02), v3(0.02, 0.16, 0.56), mul_rgb(front, 0.9));
        panel_door(&mut b, v3(s * 0.30, 0.40, 0.272), 0.585, 0.58, front);
        b.rbox(v3(s * 0.30, 0.79, 0.268), v3(0.585, 0.165, 0.024), 0.005, front);
        handle(&mut b, v3(s * 0.30, 0.80, 0.278), Vec3::X * 0.08, STEEL);
        handle(&mut b, v3(s * 0.06, 0.60, 0.278), Vec3::Y * 0.06, STEEL);
    }
    // The top leaves a hole for the sink, on the right
    b.mat(MAT_PLAIN);
    let (x0, x1, z0, z1) = (0.06f32, 0.52, -0.17, 0.19);
    b.bx(v3((x0 - 0.60) * 0.5, 0.90, 0.0), v3(0.60 + x0, 0.04, 0.62), stone);
    b.bx(v3((x1 + 0.60) * 0.5, 0.90, 0.0), v3(0.60 - x1, 0.04, 0.62), stone);
    b.bx(v3((x0 + x1) * 0.5, 0.90, (z0 - 0.31) * 0.5), v3(x1 - x0, 0.04, z0 + 0.31), stone);
    b.bx(v3((x0 + x1) * 0.5, 0.90, (z1 + 0.31) * 0.5), v3(x1 - x0, 0.04, 0.31 - z1), stone);
    b.mat(MAT_GUNMETAL);
    let chrome = srgb(0.68, 0.69, 0.70);
    let (cx, cz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
    let (hx, hz) = ((x1 - x0) * 0.5, (z1 - z0) * 0.5);
    // Rim and bowl: the profile folds back into the hole
    b.loft(
        &[ry(cx, 0.918, cz, hx + 0.02, hz + 0.02, chrome).p(7.0), ry(cx, 0.926, cz, hx + 0.014, hz + 0.014, chrome).p(7.0), ry(cx, 0.924, cz, hx - 0.01, hz - 0.01, chrome).p(7.0), ry(cx, 0.76, cz, hx - 0.03, hz - 0.03, chrome).p(6.0), ry(cx, 0.745, cz, 0.03, 0.03, mul_rgb(chrome, 0.5)).p(2.0)],
        20,
        false,
        false,
    );
    b.bx(v3(cx, 0.742, cz), v3(0.05, 0.006, 0.05), DARK);
    tap(&mut b, v3(cx, 0.918, -0.225), 0.25, 0.19);
    b.finish_grounded()
}

pub fn stove() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let white = enamel();
    b.rbox(v3(0.0, 0.05, -0.02), v3(0.56, 0.10, 0.52), 0.004, DARK);
    b.rbox(v3(0.0, 0.49, -0.015), v3(0.60, 0.80, 0.57), 0.008, white);
    // Oven door with its window, and the drawer under it
    b.rbox(v3(0.0, 0.51, 0.278), v3(0.57, 0.46, 0.030), 0.008, white);
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.49, 0.292), v3(0.42, 0.26, 0.010), 0.004, BLACK);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.185, 0.278), v3(0.57, 0.16, 0.026), 0.008, white);
    handle(&mut b, v3(0.0, 0.695, 0.290), Vec3::X * 0.22, STEEL);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.825, 0.275), v3(0.58, 0.12, 0.030), 0.006, mul_rgb(white, 0.92));
    for k in 0..5 {
        let x = (k as f32 - 2.0) * 0.105;
        b.mat(MAT_MOLDED);
        b.cyl(v3(x, 0.825, 0.288), v3(x, 0.825, 0.310), 0.021, 0.018, 10, DARK);
    }
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.900, 0.0), v3(0.60, 0.022, 0.60), 0.006, DARK);
    for (x, z, r) in [(-0.15f32, 0.14f32, 0.050f32), (0.15, 0.14, 0.036), (-0.15, -0.14, 0.036), (0.15, -0.14, 0.050)] {
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(x, 0.911, z), v3(x, 0.926, z), r, r * 0.8, 12, STEEL);
        // Grate
        for a in [0.0f32, PI * 0.5] {
            b.bx_rot(v3(x, 0.943, z), v3(0.24, 0.012, 0.012), Quat::from_rotation_y(a), BLACK);
        }
        for (i, k) in [(-0.114f32, 0.0f32), (0.114, 0.0), (0.0, -0.114), (0.0, 0.114)] {
            b.bx(v3(x + i, 0.926, z + k), v3(0.012, 0.034, 0.012), BLACK);
        }
    }
    b.finish_grounded()
}

pub fn fridge() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (body, door) = (srgb(0.80, 0.81, 0.82), srgb(0.88, 0.89, 0.89));
    b.rbox(v3(0.0, 0.04, -0.03), v3(0.64, 0.08, 0.56), 0.004, DARK);
    b.rbox(v3(0.0, 0.96, -0.045), v3(0.70, 1.78, 0.60), 0.012, body);
    // Dark gasket between the body and the two doors
    b.bx(v3(0.0, 0.96, 0.262), v3(0.67, 1.74, 0.02), DARK);
    b.rbox(v3(0.0, 0.635, 0.298), v3(0.70, 1.12, 0.055), 0.016, door);
    b.rbox(v3(0.0, 1.528, 0.298), v3(0.70, 0.640, 0.055), 0.016, door);
    handle(&mut b, v3(-0.29, 1.00, 0.322), Vec3::Y * 0.16, STEEL);
    handle(&mut b, v3(-0.29, 1.36, 0.322), Vec3::Y * 0.11, STEEL);
    b.mat(MAT_PLAIN);
    b.bx(v3(0.20, 1.75, 0.327), v3(0.09, 0.018, 0.004), STEEL);
    // Notes with their magnets
    for (x, y, w, c) in [(0.05f32, 1.52f32, 0.11f32, srgb(0.92, 0.86, 0.45)), (0.20, 1.46, 0.09, srgb(0.55, 0.75, 0.85)), (0.08, 1.36, 0.08, cotton())] {
        b.bx(v3(x, y, 0.3265), v3(w, w * 1.1, 0.002), c);
        b.bx(v3(x, y + w * 0.45, 0.330), v3(0.018, 0.018, 0.008), srgb(0.70, 0.12, 0.10));
    }
    b.finish_grounded()
}

pub fn toilet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = enamel();
    // Foot and bowl, longer toward the front, and down into the water
    b.loft(
        &[
            ry(0.0, 0.0, 0.02, 0.115, 0.20, c).p(2.8),
            ry(0.0, 0.04, 0.02, 0.105, 0.19, c).p(2.6),
            ry(0.0, 0.17, 0.04, 0.105, 0.18, c).p(2.3),
            ry(0.0, 0.30, 0.085, 0.165, 0.225, c),
            ry(0.0, 0.385, 0.095, 0.185, 0.240, c),
            ry(0.0, 0.392, 0.095, 0.172, 0.227, c),
            ry(0.0, 0.385, 0.095, 0.130, 0.175, c),
            ry(0.0, 0.26, 0.075, 0.085, 0.115, mul_rgb(c, 0.8)),
            ry(0.0, 0.20, 0.050, 0.004, 0.004, srgb(0.45, 0.55, 0.60)),
        ],
        22,
        true,
        false,
    );
    b.rbox(v3(0.0, 0.30, -0.17), v3(0.24, 0.20, 0.20), 0.04, c);
    // Seat: a ring
    b.mat(MAT_PLAIN);
    let seat = mul_rgb(c, 0.96);
    b.loft(&[ry(0.0, 0.394, 0.095, 0.190, 0.244, seat), ry(0.0, 0.412, 0.095, 0.186, 0.240, seat), ry(0.0, 0.414, 0.095, 0.130, 0.178, seat), ry(0.0, 0.394, 0.095, 0.124, 0.172, seat)], 22, false, false);
    // Lid leaning on the tank
    let q = Quat::from_rotation_x(-0.12);
    b.rbox_rot(v3(0.0, 0.600, -0.128), v3(0.355, 0.385, 0.020), q, 0.009, seat);
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.585, -0.250), v3(0.38, 0.36, 0.175), 0.03, c);
    b.rbox(v3(0.0, 0.780, -0.248), v3(0.40, 0.035, 0.195), 0.014, c);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.795, -0.248), v3(0.0, 0.803, -0.248), 0.024, 0.022, 10, STEEL);
    b.finish_grounded()
}

pub fn washbasin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = enamel();
    b.loft(&[ry(0.0, 0.0, -0.06, 0.10, 0.085, c).p(3.0), ry(0.0, 0.05, -0.06, 0.082, 0.07, c).p(2.6), ry(0.0, 0.50, -0.06, 0.070, 0.062, c), ry(0.0, 0.70, -0.06, 0.095, 0.085, c)], 16, true, true);
    b.loft(
        &[
            ry(0.0, 0.67, -0.04, 0.12, 0.10, c),
            ry(0.0, 0.76, 0.0, 0.235, 0.19, c).p(2.6),
            ry(0.0, 0.84, 0.0, 0.272, 0.227, c).p(3.4),
            ry(0.0, 0.862, 0.0, 0.275, 0.230, c).p(3.4),
            ry(0.0, 0.862, 0.025, 0.215, 0.150, c).p(2.6),
            ry(0.0, 0.78, 0.025, 0.170, 0.115, mul_rgb(c, 0.92)),
            ry(0.0, 0.745, 0.025, 0.020, 0.020, mul_rgb(STEEL, 0.7)),
        ],
        22,
        true,
        true,
    );
    tap(&mut b, v3(0.0, 0.858, -0.185), 0.165, 0.13);
    b.finish_grounded()
}

pub fn television() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = mul_rgb(oak(), 0.55);
    b.rbox(v3(0.0, 0.445, 0.0), v3(1.20, 0.03, 0.40), 0.006, wood);
    b.rbox(v3(0.0, 0.085, 0.0), v3(1.16, 0.03, 0.38), 0.006, wood);
    b.bx(v3(0.0, 0.265, -0.18), v3(1.16, 0.34, 0.012), mul_rgb(wood, 0.6));
    for x in [-0.58f32, -0.19, 0.19, 0.58] {
        b.rbox(v3(x, 0.265, 0.0), v3(0.024, 0.34, 0.37), 0.004, wood);
    }
    for (x, z) in [(-0.52f32, -0.15f32), (0.52, -0.15), (-0.52, 0.15), (0.52, 0.15)] {
        leg(&mut b, x, z, 0.075, 0.04, DARK);
    }
    panel_door(&mut b, v3(0.385, 0.265, 0.175), 0.36, 0.33, wood);
    b.mat(MAT_MOLDED);
    b.rbox(v3(0.0, 0.165, 0.02), v3(0.32, 0.07, 0.24), 0.008, DARK);
    b.rbox(v3(0.0, 0.470, -0.02), v3(0.44, 0.018, 0.20), 0.006, DARK);
    b.rbox(v3(0.0, 0.52, -0.04), v3(0.09, 0.10, 0.03), 0.006, DARK);
    b.rbox(v3(0.0, 0.845, -0.02), v3(1.08, 0.61, 0.035), 0.008, DARK);
    b.rbox(v3(0.0, 0.80, -0.05), v3(0.60, 0.34, 0.05), 0.02, DARK);
    b.mat(MAT_ANODIZED);
    b.bx(v3(0.0, 0.853, -0.002), v3(1.055, 0.575, 0.004), BLACK);
    b.finish_grounded()
}

pub fn potted_plant() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let clay = srgb(0.66, 0.38, 0.27);
    b.loft(&[ry(0.0, 0.0, 0.0, 0.125, 0.125, clay), ry(0.0, 0.27, 0.0, 0.175, 0.175, clay), ry(0.0, 0.275, 0.0, 0.195, 0.195, clay), ry(0.0, 0.33, 0.0, 0.198, 0.198, clay), ry(0.0, 0.33, 0.0, 0.172, 0.172, clay), ry(0.0, 0.29, 0.0, 0.165, 0.165, mul_rgb(clay, 0.6))], 16, true, false);
    b.mat(MAT_TERRAIN);
    b.cyl(v3(0.0, 0.25, 0.0), v3(0.0, 0.295, 0.0), 0.168, 0.168, 14, srgb(0.24, 0.17, 0.12));
    // Long arched leaves in three rings, folded along the middle
    for k in 0..21 {
        let ring = k % 3;
        let a = k as f32 * 2.399_963;
        let d = v3(a.cos(), 0.0, a.sin());
        let side = v3(-d.z, 0.0, d.x);
        let high = [0.80f32, 0.62, 0.42][ring] * (0.92 + 0.12 * hash2(k as i32, 7));
        let out = [0.13f32, 0.28, 0.345][ring];
        let spine = |t: f32| d * (0.03 + out * t * t) + Vec3::Y * (0.29 + high * (t * 1.75 - t * t * 0.75) * if ring == 2 { 1.0 - 0.45 * t * t } else { 1.0 });
        let green = mul_rgb(srgb(0.24, 0.46, 0.20), 0.75 + 0.5 * hash2(k as i32, 2));
        let wide = |t: f32| 0.042 * (t * PI * 0.92 + 0.18).sin().max(0.0);
        b.mat(MAT_FOLIAGE);
        let n = 5;
        for i in 0..n {
            let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            let (p0, p1) = (spine(t0), spine(t1));
            for s in [-1.0f32, 1.0] {
                let edge = |p: Vec3, t: f32| p + side * s * wide(t) + Vec3::Y * wide(t) * 0.35;
                let nrm = (Vec3::Y * 0.7 + d * 0.5 - side * s * 0.35).normalize();
                if i + 1 < n {
                    b.blade(p0, edge(p0, t0), edge(p1, t1), nrm, green, mul_rgb(green, 1.15), 0);
                }
                if ring == 0 || i > 0 {
                    b.blade(p0, edge(p1, t1), p1, nrm, green, mul_rgb(green, 1.15), 0);
                }
            }
        }
    }
    b.finish_grounded()
}

/// Whoever sits at it is on the +Z side.
pub fn office_desk() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (top, metal) = (srgb(0.74, 0.62, 0.48), srgb(0.34, 0.35, 0.37));
    b.rbox(v3(0.0, 0.724, 0.0), v3(1.50, 0.032, 0.75), 0.008, top);
    b.bx(v3(0.0, 0.50, -0.30), v3(1.36, 0.38, 0.016), mul_rgb(top, 0.8));
    // Drawers on the right
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.50, 0.365, 0.0), v3(0.40, 0.68, 0.66), 0.008, metal);
    for (y, h) in [(0.62f32, 0.13f32), (0.47, 0.13), (0.215, 0.34)] {
        b.mat(MAT_PLAIN);
        b.rbox(v3(0.50, y, 0.333), v3(0.38, h, 0.016), 0.004, mul_rgb(top, 0.92));
        handle(&mut b, v3(0.50, y + h * 0.22, 0.339), Vec3::X * 0.055, STEEL);
    }
    // Frame of bent tube on the left
    b.mat(MAT_GUNMETAL);
    for z in [-0.31f32, 0.31] {
        b.rbox(v3(-0.70, 0.355, z), v3(0.045, 0.71, 0.045), 0.010, metal);
    }
    b.rbox(v3(-0.70, 0.05, 0.0), v3(0.04, 0.035, 0.58), 0.008, metal);
    b.rbox(v3(-0.70, 0.69, 0.0), v3(0.04, 0.035, 0.58), 0.008, metal);
    b.rbox(v3(-0.20, 0.69, 0.30), v3(0.98, 0.03, 0.03), 0.006, metal);
    b.finish_grounded()
}

/// Monitor, keyboard and mouse. It is seen from +Z.
pub fn computer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_MOLDED);
    b.rbox(v3(-0.03, 0.008, -0.14), v3(0.24, 0.016, 0.20), 0.005, DARK);
    b.rbox(v3(-0.03, 0.12, -0.19), v3(0.05, 0.22, 0.022), 0.006, DARK);
    let q = Quat::from_rotation_x(-0.05);
    b.rbox_rot(v3(-0.03, 0.315, -0.155), v3(0.60, 0.345, 0.026), q, 0.007, DARK);
    b.rbox_rot(v3(-0.03, 0.30, -0.18), v3(0.30, 0.18, 0.04), q, 0.015, DARK);
    let face = |x: f32, y: f32, out: f32| v3(-0.03, 0.315, -0.155) + q * v3(x, y, 0.0132 + out);
    b.mat(MAT_GLOW);
    let mut pane = |x0: f32, x1: f32, y0: f32, y1: f32, out: f32, col: Rgb| b.quad([face(x0, y0, out), face(x1, y0, out), face(x1, y1, out), face(x0, y1, out)], col, q * Vec3::Z);
    pane(-0.288, 0.288, -0.150, 0.160, 0.0, [0.050, 0.085, 0.120]);
    // A window with lines of text
    pane(-0.265, 0.09, -0.125, 0.135, 0.0008, [0.30, 0.33, 0.35]);
    pane(-0.265, 0.09, 0.112, 0.135, 0.0016, [0.04, 0.14, 0.30]);
    for k in 0..8 {
        let y = 0.088 - k as f32 * 0.025;
        pane(-0.250, -0.250 + 0.12 + 0.19 * hash2(k, 4), y, y + 0.008, 0.0016, [0.05, 0.06, 0.07]);
    }
    pane(0.12, 0.265, 0.02, 0.135, 0.0008, [0.06, 0.24, 0.16]);
    b.mat(MAT_MOLDED);
    b.rbox(v3(-0.06, 0.012, 0.155), v3(0.44, 0.022, 0.15), 0.005, DARK);
    let key = srgb(0.34, 0.35, 0.37);
    for r in 0..5 {
        let z = 0.103 + r as f32 * 0.026;
        for k in 0..if r == 4 { 5 } else { 13 } {
            let (w, x) = if r == 4 { ([0.045, 0.045, 0.17, 0.045, 0.045][k as usize], [-0.235, -0.185, -0.073, 0.039, 0.089][k as usize]) } else { (0.026, -0.243 + k as f32 * 0.0305) };
            // Only the tops: nobody sees the sides of a key
            let (y, h) = (0.0265, w * 0.5);
            b.quad([v3(x - h, y, z + 0.0105), v3(x + h, y, z + 0.0105), v3(x + h, y, z - 0.0105), v3(x - h, y, z - 0.0105)], key, Vec3::Y);
        }
    }
    b.blob(v3(0.275, 0.019, 0.165), v3(0.030, 0.017, 0.052), 2.4, Quat::IDENTITY, 12, DARK);
    b.bx(v3(0.275, 0.002, 0.165), v3(0.17, 0.004, 0.19), srgb(0.16, 0.18, 0.24));
    b.finish_grounded()
}

pub fn filing_cabinet() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let grey = srgb(0.56, 0.58, 0.58);
    b.rbox(v3(0.0, 0.66, -0.012), v3(0.46, 1.32, 0.575), 0.006, mul_rgb(grey, 0.85));
    for k in 0..4 {
        let y = 0.185 + k as f32 * 0.317;
        b.mat(MAT_PLAIN);
        b.rbox(v3(0.0, y, 0.280), v3(0.43, 0.305, 0.022), 0.006, grey);
        handle(&mut b, v3(0.0, y + 0.02, 0.288), Vec3::X * 0.06, STEEL);
        b.mat(MAT_PLAIN);
        b.bx(v3(0.0, y + 0.085, 0.292), v3(0.09, 0.040, 0.003), cotton());
        b.mat(MAT_GUNMETAL);
        b.bx(v3(0.17, y + 0.11, 0.293), v3(0.018, 0.018, 0.006), STEEL);
    }
    b.finish_grounded()
}

pub fn locker() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let c = srgb(0.52, 0.60, 0.68);
    b.rbox(v3(0.0, 0.04, -0.01), v3(0.56, 0.08, 0.48), 0.004, DARK);
    b.rbox(v3(0.0, 0.985, -0.012), v3(0.60, 1.83, 0.50), 0.006, mul_rgb(c, 0.8));
    for s in [-1.0f32, 1.0] {
        let x = s * 0.147;
        b.mat(MAT_PLAIN);
        b.rbox(v3(x, 0.985, 0.246), v3(0.285, 1.78, 0.020), 0.005, c);
        for y in [1.62f32, 0.30] {
            for k in 0..5 {
                b.bx(v3(x, y + k as f32 * 0.028, 0.2565), v3(0.15, 0.010, 0.004), mul_rgb(c, 0.25));
            }
        }
        b.mat(MAT_PLAIN);
        b.bx(v3(x, 1.50, 0.258), v3(0.07, 0.035, 0.003), cotton());
        handle(&mut b, v3(x + 0.10, 1.02, 0.252), Vec3::Y * 0.06, STEEL);
    }
    b.finish_grounded()
}

/// Both sides are the same; the goods go apart.
pub const SHELF_ROWS: [f32; 4] = [0.15, 0.555, 0.96, 1.365];

pub fn shop_shelf() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (white, metal) = (srgb(0.86, 0.86, 0.84), srgb(0.62, 0.63, 0.64));
    b.rbox(v3(0.0, 0.07, 0.0), v3(1.0, 0.14, 0.78), 0.006, mul_rgb(metal, 0.7));
    b.bx(v3(0.0, 0.94, 0.0), v3(0.99, 1.60, 0.03), white);
    b.rbox(v3(0.0, 1.735, 0.0), v3(1.0, 0.03, 0.06), 0.008, metal);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.485, 0.94, 0.0), v3(0.03, 1.62, 0.055), metal);
        for (k, y) in SHELF_ROWS.into_iter().enumerate() {
            let deep = if k == 0 { 0.36 } else { 0.30 };
            b.mat(MAT_PLAIN);
            b.bx(v3(0.0, y - 0.008, s * (0.015 + deep * 0.5)), v3(0.99, 0.016, deep), white);
            // Strip with the prices
            let z = s * (0.018 + deep);
            b.mat(MAT_PLAIN);
            b.bx(v3(0.0, y - 0.012, z), v3(0.99, 0.034, 0.008), srgb(0.80, 0.18, 0.14));
            for t in 0..4 {
                b.bx(v3(-0.36 + t as f32 * 0.24, y - 0.012, z + s * 0.005), v3(0.06, 0.024, 0.003), srgb(0.95, 0.93, 0.80));
            }
            if k > 0 {
                b.mat(MAT_PLAIN);
                for x in [-0.47f32, 0.47] {
                    b.tri(v3(x, y - 0.016, s * 0.02), v3(x, y - 0.09, s * 0.02), v3(x, y - 0.016, s * 0.22), metal, Vec3::X);
                    b.tri(v3(x, y - 0.016, s * 0.02), v3(x, y - 0.09, s * 0.02), v3(x, y - 0.016, s * 0.22), metal, Vec3::NEG_X);
                }
            }
        }
    }
    b.finish_grounded()
}

fn can(b: &mut MeshBuilder, at: Vec3, label: Rgb) {
    let tin = srgb(0.74, 0.74, 0.73);
    let (r, h) = (0.0375, 0.110);
    b.mat(MAT_PLAIN);
    b.loft(&[ry(at.x, at.y, at.z, r, r, tin), ry(at.x, at.y + 0.012, at.z, r, r, label), ry(at.x, at.y + h - 0.012, at.z, r, r, label), ry(at.x, at.y + h, at.z, r * 0.95, r * 0.95, tin)], 8, false, true);
}

pub fn goods_cans() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    for k in 0..12 {
        let x = (k as f32 - 5.5) * 0.0765;
        for (row, z) in [0.0785f32, 0.0].into_iter().enumerate() {
            // Somebody has taken a few
            let high = if row == 0 { 1 + (hash2(k, 9) > 0.28) as i32 } else { 2 };
            for h in 0..high {
                if row == 1 && h == 0 {
                    continue;
                }
                can(&mut b, v3(x, h as f32 * 0.111, z), mul_rgb(cotton(), 0.92 + 0.12 * hash2(k + h, 3)));
            }
        }
    }
    // Dark behind: the rows that are not worth drawing
    b.bx(v3(0.0, 0.105, -0.075), v3(0.90, 0.21, 0.08), mul_rgb(cotton(), 0.45));
    b.finish_grounded()
}

pub fn goods_boxes() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let inks = [srgb(0.72, 0.28, 0.22), srgb(0.86, 0.70, 0.32), srgb(0.27, 0.42, 0.58), srgb(0.37, 0.52, 0.33), srgb(0.90, 0.88, 0.80)];
    let (mut x, mut k) = (-0.46f32, 0);
    while x < 0.44 {
        let r = hash2(k, 21);
        let mut w = 0.13 + 0.07 * hash2(k, 4);
        if 0.46 - x - w < 0.13 {
            w = 0.46 - x;
        }
        let h = if k == 1 { 0.32 } else { 0.20 + 0.11 * r };
        let (c, z) = (inks[k as usize % 5], (hash2(k, 8) - 0.5) * 0.02);
        let front = 0.090 + z;
        b.rbox(v3(x + w * 0.5, h * 0.5, z), v3(w - 0.006, h, 0.18), 0.004, c);
        // Label, brand band and picture
        let other = inks[(k as usize + 2) % 5];
        b.bx(v3(x + w * 0.5, h * 0.74, front), v3(w * 0.78, h * 0.20, 0.004), cotton());
        b.bx(v3(x + w * 0.5, h * 0.74, front + 0.002), v3(w * 0.60, h * 0.07, 0.003), mul_rgb(c, 0.35));
        b.bx(v3(x + w * 0.5, h * 0.32, front), v3(w * 0.55, h * 0.36, 0.004), other);
        x += w;
        k += 1;
    }
    b.finish_grounded()
}

/// `back`: behind another one, so only the upper half is seen.
fn bottle(b: &mut MeshBuilder, at: Vec3, high: f32, liquid: Rgb, cap: Rgb, back: bool) {
    let r = 0.036;
    let ring = |t: f32, k: f32, c: Rgb| ry(at.x, at.y + high * t, at.z, r * k, r * k, c);
    b.mat(MAT_ANODIZED);
    let body = [ring(0.0, 0.96, liquid), ring(0.60, 1.0, liquid), ring(0.73, 0.78, liquid), ring(0.93, 0.36, liquid)];
    b.loft(if back { &body[1..] } else { &body }, 7, false, false);
    b.mat(MAT_PLAIN);
    if !back {
        b.loft(&[ring(0.24, 1.05, cotton()), ring(0.52, 1.05, cotton())], 7, false, false);
    }
    b.loft(&[ring(0.91, 0.42, cap), ring(1.0, 0.40, cap)], 6, false, true);
}

pub fn goods_bottles() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    for k in 0..12 {
        let x = (k as f32 - 5.5) * 0.0765;
        for z in [0.062f32, -0.020] {
            bottle(&mut b, v3(x, 0.0, z), 0.30 - 0.02 * hash2(k / 3, 6), srgb(0.62, 0.66, 0.66), srgb(0.80, 0.80, 0.78), z < 0.0);
        }
    }
    b.bx(v3(0.0, 0.11, -0.080), v3(0.90, 0.22, 0.04), mul_rgb(cotton(), 0.3));
    b.finish_grounded()
}

/// Lit cabinet with shelves of bottles behind its door frame.
pub fn drinks_fridge() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let body = srgb(0.86, 0.87, 0.88);
    b.rbox(v3(0.0, 0.13, -0.01), v3(1.25, 0.26, 0.73), 0.012, mul_rgb(body, 0.45));
    b.rbox(v3(0.0, 1.88, -0.01), v3(1.25, 0.24, 0.73), 0.012, body);
    b.bx(v3(0.0, 1.01, -0.355), v3(1.25, 1.50, 0.04), body);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.605, 1.01, -0.01), v3(0.04, 1.50, 0.73), body);
    }
    b.mat(MAT_GLOW);
    b.bx(v3(0.0, 1.01, -0.330), v3(1.16, 1.48, 0.006), [0.30, 0.36, 0.40]);
    b.bx(v3(0.0, 1.88, 0.358), v3(1.12, 0.15, 0.006), [0.10, 0.34, 0.60]);
    let liquids = [srgb(0.34, 0.12, 0.08), srgb(0.88, 0.48, 0.10), srgb(0.24, 0.52, 0.20), srgb(0.66, 0.76, 0.80)];
    let caps = [srgb(0.76, 0.12, 0.10), srgb(0.20, 0.45, 0.18), srgb(0.90, 0.80, 0.20), srgb(0.18, 0.36, 0.66)];
    for r in 0..4 {
        let y = 0.275 + r as f32 * 0.375;
        b.mat(MAT_GUNMETAL);
        b.bx(v3(0.0, y, -0.04), v3(1.16, 0.014, 0.56), STEEL);
        for k in 0..13 {
            let kind = ((k + r * 5) / 4 % 4) as usize;
            if hash2(k, r * 3 + 1) > 0.10 {
                bottle(&mut b, v3(-0.53 + k as f32 * 0.0885, y + 0.007, 0.17), 0.29, liquids[kind], caps[kind], false);
            }
        }
    }
    // Frame of the two doors
    b.mat(MAT_ANODIZED);
    for x in [-0.605f32, 0.0, 0.605] {
        b.bx(v3(x, 1.01, 0.358), v3(if x == 0.0 { 0.06 } else { 0.04 }, 1.50, 0.026), DARK);
    }
    for y in [0.275f32, 1.745] {
        b.bx(v3(0.0, y, 0.358), v3(1.25, 0.035, 0.026), DARK);
    }
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        b.bx(v3(s * 0.052, 1.02, 0.373), v3(0.016, 0.34, 0.012), STEEL);
    }
    b.finish_grounded()
}

/// The belt runs along Z and whoever works at it stands on the -X side.
pub fn checkout() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (body, metal) = (cotton(), srgb(0.66, 0.67, 0.68));
    b.rbox(v3(0.0, 0.05, 0.0), v3(0.70, 0.10, 2.10), 0.005, DARK);
    b.rbox(v3(0.04, 0.44, 0.0), v3(0.70, 0.70, 2.16), 0.020, body);
    b.mat(MAT_MOLDED);
    b.rbox(v3(0.395, 0.45, 0.0), v3(0.02, 0.14, 2.18), 0.008, DARK);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.02, 0.815, 0.0), v3(0.76, 0.05, 2.20), 0.012, metal);
    b.mat(MAT_MOLDED);
    b.rbox(v3(0.05, 0.842, 0.42), v3(0.50, 0.014, 1.26), 0.005, DARK);
    // Scanner and the tray for the bags
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.05, 0.842, -0.42), v3(0.40, 0.010, 0.30), 0.003, BLACK);
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(0.05 + s * 0.29, 0.87, -0.85), v3(0.012, 0.06, 0.46), metal);
    }
    // Till
    b.mat(MAT_MOLDED);
    b.rbox(v3(-0.27, 0.895, -0.30), v3(0.26, 0.11, 0.36), 0.010, DARK);
    let q = Quat::from_rotation_y(-PI * 0.5);
    b.rbox(v3(-0.22, 1.02, -0.30), v3(0.03, 0.16, 0.04), 0.006, DARK);
    b.rbox_rot(v3(-0.24, 1.18, -0.30), v3(0.34, 0.23, 0.030), q * Quat::from_rotation_x(-0.15), 0.008, DARK);
    b.mat(MAT_GLOW);
    b.bx_rot(v3(-0.2565, 1.182, -0.30), v3(0.31, 0.20, 0.004), q * Quat::from_rotation_x(-0.15), [0.08, 0.20, 0.28]);
    b.mat(MAT_MOLDED);
    b.rbox_rot(v3(0.29, 0.93, -0.18), v3(0.085, 0.16, 0.03), Quat::from_rotation_y(0.7) * Quat::from_rotation_x(-0.7), 0.008, DARK);
    b.cyl(v3(0.28, 0.84, -0.20), v3(0.28, 0.92, -0.20), 0.012, 0.012, 7, DARK);
    // Lamp with the number of the lane
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.32, 0.84, 0.98), v3(-0.32, 1.18, 0.98), 0.012, 0.012, 7, metal);
    b.mat(MAT_GLOW);
    b.bx(v3(-0.32, 1.235, 0.98), v3(0.14, 0.13, 0.05), [0.30, 0.62, 0.22]);
    b.finish_grounded()
}

/// Slope of the top of the fruit stand, from the front to the back.
const SLOPE: f32 = 0.20;

/// Wooden tray on legs that leans toward +X. The fruit goes apart, so each one has its color.
pub fn fruit_stand() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let wood = oak();
    let q = Quat::from_rotation_z(-SLOPE);
    for x in [-0.36f32, 0.36] {
        for z in [-0.58f32, 0.58] {
            let top = 0.66 - x * SLOPE;
            b.rbox(v3(x, top * 0.5, z), v3(0.06, top, 0.06), 0.008, mul_rgb(wood, 0.75));
        }
        board(&mut b, v3(x, 0.24, 0.0), v3(0.025, 0.08, 1.12), mul_rgb(wood, 0.75));
    }
    let c = v3(0.0, 0.66, 0.0);
    for k in 0..6 {
        b.rbox_rot(c + q * v3((k as f32 - 2.5) * 0.147, 0.0, 0.0), v3(0.138, 0.020, 1.24), q, 0.004, mul_rgb(wood, 0.85 + 0.25 * hash2(k, 6)));
    }
    for s in [-1.0f32, 1.0] {
        b.rbox_rot(c + q * v3(s * 0.44, 0.055, 0.0), v3(0.022, 0.15, 1.26), q, 0.005, wood);
        b.rbox_rot(c + q * v3(0.0, 0.055, s * 0.638), v3(0.90, 0.15, 0.022), q, 0.005, wood);
    }
    b.finish_grounded()
}

// Closed, analytically shaded apple meridian, sampled at curvature-selected knots.
// Static decorative asset only; no shared renderer or placement code.
fn apple_mesh(mesh: &mut MeshData, p: Vec3, k: i32, col: Rgb, upper: bool) {
    let b = 0.30 + 0.06 * hash2(k, 44);
    let mx = ((1.0f32 / (b * 10.0)).powf(1.0 / 9.0) * 0.9)
        .max((1.0f32 / (0.2 * 8.0)).powf(1.0 / 7.0) * 0.875);
    let sy = 0.047 * 0.98 / mx;
    let sx = 0.052 / (1.0f32 + 0.045 * 0.045).sqrt();
    let tilt = Quat::from_rotation_z(hash2(k, 2) - 0.5);
    let phase = TAU * hash2(k, 45);
    let base = mesh.vertices.len();
    let ns = if upper { [6usize, 8, 7] } else { [6usize, 6, 6] };
    let offsets = [1usize, 1+ns[0], 1+ns[0]+ns[1]];
    let top = base+1+ns.iter().sum::<usize>();
    assert!(top+9<=u16::MAX as usize);
    let mut point = |lat: f32, ang: f32, pole: bool| {
        let (s, c) = lat.sin_cos();
        let (a, d) = ang.sin_cos();
        let (coef, pow) = if s >= 0.0 { (b, 10.0f32) } else { (0.20, 8.0f32) };
        let r = if pole { 0.0 } else { sx * c * (1.0 + 0.045 * s) };
        let y = sy * (s - s.signum() * coef * s.abs().powf(pow));
        let dr = sx * (-s * (1.0 + 0.045 * s) + 0.045 * c * c);
        let dy = sy * c * (1.0 - coef * pow * s.abs().powf(pow - 1.0));
        let n = if pole { Vec3::Y * s.signum() } else { v3(dy * d, -dr, dy * a).normalize() };
        mesh.vertices.push(Vertex::pack_full((p + tilt * v3(r * d, y, r * a)).to_array(), (tilt * n).to_array(), col, 0, MAT_PLAIN));
    };
    point(-PI / 2.0, 0.0, true);
    for (row, lat) in [-39.078f32, 9.004, 47.710].into_iter().enumerate() {
        for j in 0..ns[row] { point(lat.to_radians(), phase + TAU * j as f32 / ns[row] as f32, false); }
    }
    point(PI / 2.0, 0.0, true);
    let idx = |row: usize, j: usize| (base + offsets[row] + j % ns[row]) as u16;
    for j in 0..ns[0] { mesh.indices.extend_from_slice(&[base as u16, idx(0,j), idx(0,j+1)]); }
    for row in 0..2 {
        let (na, nb) = (ns[row], ns[row+1]);
        let (mut i, mut j) = (0usize, 0usize);
        while i<na || j<nb {
            if i<na && (j==nb || (i+1)*nb <= (j+1)*na) {
                mesh.indices.extend_from_slice(&[idx(row,i),idx(row+1,j),idx(row,i+1)]); i+=1;
            } else {
                mesh.indices.extend_from_slice(&[idx(row,i),idx(row+1,j),idx(row+1,j+1)]); j+=1;
            }
        }
    }
    for j in 0..ns[2] {mesh.indices.extend_from_slice(&[idx(2,j),top as u16,idx(2,j+1)]);}
    // Small cap stem on the upper group, within the old fruit footprint.
    // Lower group uses 36 triangles; upper group uses 42 + 12 =54.
    if upper {
        let st=mesh.vertices.len() as u16;
        let y0 = sy*(1.0-b)-0.0003;
        let y1 = 0.046;
        let lean = (hash2(k,53)-0.5)*0.004;
        let stem_col=mul_rgb(col,0.47);
        for row in 0..2 { for j in 0..3 {
            let a=phase+TAU*j as f32/3.0;
            let rad=if row==0{0.0025}else{0.0018};
            let pt = v3(rad*a.cos()+row as f32*lean, if row==0{y0}else{y1},rad*a.sin());
            let n=v3(a.cos(),0.,a.sin());
            mesh.vertices.push(Vertex::pack_full((p+tilt*pt).to_array(),(tilt*n).to_array(),stem_col,0,MAT_PLAIN));
        }}
        for row in 0..2 {
            let pt=v3(row as f32*lean,if row==0{y0}else{y1},0.);
            let n=Vec3::Y*(if row==0{-1.}else{1.});
            mesh.vertices.push(Vertex::pack_full((p+tilt*pt).to_array(),(tilt*n).to_array(),stem_col,0,MAT_PLAIN));
        }
        for j in 0..3 {
            let k=(j+1)%3;let (a,b,c,d)=(st+j,st+j+3,st+k+3,st+k);
            mesh.indices.extend_from_slice(&[a,b,c,a,c,d,st+6,a,d,b,st+7,c]);
        }
    }
    // Preserve each original sampled fruit AABB, rather than expanding its
    // presentation envelope. Scale about the unchanged centre, never enlarge.
    let mut old_lo=Vec3::splat(f32::MAX);let mut old_hi=Vec3::splat(f32::MIN);
    for row in 0..=3 {
        let phi=-PI/2.+PI*row as f32/3.;
        let (v,c)=phi.sin_cos();
        let r=0.052*c.max(0.).max(1e-3);
        for j in 0..7 {
            let a=(j as f32+0.5)*TAU/7.;
            let v0=tilt*v3(r*a.cos(),0.047*v,r*a.sin());
            old_lo=old_lo.min(v0);old_hi=old_hi.max(v0);
        }
    }
    let mut new_lo=Vec3::splat(f32::MAX);let mut new_hi=Vec3::splat(f32::MIN);
    for v in &mesh.vertices[base..] {let q=Vec3::from(v.position)-p;new_lo=new_lo.min(q);new_hi=new_hi.max(q);}
    let scale=(old_hi/new_hi).min(old_lo/new_lo).min(Vec3::ONE);
    for v in &mut mesh.vertices[base..] {
        let local=Vec3::from(v.position)-p;
        // Anchor the underside on the old lower AABB so the decorative
        // fruit does not acquire an artificial gap above its support. The
        // original centre and upper envelope remain unchanged.
        let sy=if local.y<0.0 {old_lo.y/new_lo.y}else{(old_hi.y/new_hi.y).min(1.0)};
        let scale=v3(scale.x,sy,scale.z);
        v.position=(p+local*scale).to_array();
        let n=v3(v.normal[0] as f32,v.normal[1] as f32,v.normal[2] as f32);
        let n=(n/scale).normalize_or(Vec3::Y);
        v.normal[0]=(127.*n.x).round() as i8;v.normal[1]=(127.*n.y).round() as i8;v.normal[2]=(127.*n.z).round() as i8;
    }

}

// Same fixed offline AO policy as MeshBuilder::finish_grounded, restricted to
// this packed static decorative mesh; no change to engine or runtime.
fn fruit_bake_contact(mesh: &mut MeshData) {
    const N: usize = 64;
    const RAYS: usize = 22;
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for v in &mesh.vertices {
        let p = Vec3::from(v.position);
        lo = lo.min(p); hi = hi.max(p);
    }
    let cell = (hi-lo).max_element().max(1e-3) / (N as f32 - 6.0);
    let org = lo - Vec3::splat(cell * 3.0);
    let mut grid = vec![false; N*N*N];
    let at = |p: Vec3| -> Option<usize> {
        let g = (p-org)/cell;
        if g.min_element() < 0.0 || g.max_element() >= N as f32 { return None; }
        Some(g.x as usize + N*(g.y as usize+N*g.z as usize))
    };
    for t in mesh.indices.chunks_exact(3) {
        let [a,b,c] = [0,1,2].map(|k| Vec3::from(mesh.vertices[t[k] as usize].position));
        let (ab,ac)=(b-a,c-a);
        let steps=((ab.length().max(ac.length()).max((c-b).length())/(cell*0.7)).ceil() as usize).clamp(1,96);
        for i in 0..=steps { for j in 0..=(steps-i) {
            if let Some(k)=at(a+ab*(i as f32/steps as f32)+ac*(j as f32/steps as f32)){grid[k]=true;}
        }}
    }
    let dirs:Vec<Vec3>=(0..RAYS).map(|r| {let y=1.0-2.0*(r as f32+0.5)/RAYS as f32; let phi=r as f32*2.399_963; let s=(1.0-y*y).sqrt(); v3(phi.cos()*s,y,phi.sin()*s)}).collect();
    for v in &mut mesh.vertices {
        let pos=Vec3::from(v.position);
        let n=v3(v.normal[0] as f32,v.normal[1] as f32,v.normal[2] as f32).normalize_or(Vec3::Y);
        let start=pos+n*cell*1.9;
        let (mut occ,mut total)=(0.0,0.0);
        for &d in &dirs { let w=d.dot(n); if w<0.12 {continue;} total+=w;
            for k in 0..11 {
                let p=start+d*cell*(k as f32*1.35);
                if p.y<lo.y || at(p).is_some_and(|i| grid[i]) {occ+=w*(1.0-k as f32/11.0);break;}
            }
        }
        let scale=1.0-0.85*(occ/total.max(1e-3));
        for c in &mut v.color[..3] {*c=(*c as f32*scale).round() as u8;}
    }
}

/// Fruit heaped on the slope of the stand: set it down at y = 0.60 of the stand.
pub fn fruit_pile() -> MeshData {
    let mut mesh = MeshData {vertices:Vec::new(), indices:Vec::new()};
    let q = Quat::from_rotation_z(-SLOPE);
    let mut one = |p: Vec3, k: i32, upper:bool| {
        apple_mesh(&mut mesh,p,k,mul_rgb(cotton(),0.82+0.26*hash2(k,31)),upper);
    };
    let mut k = 0;
    for i in 0..7 {
        for j in 0..10 {
            // A second layer in the gaps, in the middle of the heap
            for up in 0..2 {
                let half = up as f32 * 0.057;
                if up == 1 && (!(1..5).contains(&i) || !(1..8).contains(&j)) || up == 0 && (2..5).contains(&i) && (2..8).contains(&j) {
                    continue;
                }
                let jitter = 0.008 * (hash2(k, 5) - 0.5);
                let p = q * v3((i as f32 - 3.0) * 0.115 + half + jitter, 0.0, (j as f32 - 4.5) * 0.118 + half - jitter);
                one(p + Vec3::Y * (0.118 + up as f32 * 0.062), k, up==1);
                k += 1;
            }
        }
    }
    fruit_bake_contact(&mut mesh);
    mesh
}

#[cfg(test)]
mod fruit_geometry_tests {
    use super::*;
    use std::collections::BTreeMap;
    #[test]
    fn fruit_components_are_closed_and_finite() {
        for k in 0..80 {
            for upper in [false,true] {
                let mut mesh=MeshData{vertices:Vec::new(),indices:Vec::new()};
                apple_mesh(&mut mesh,Vec3::ZERO,k,[0.4,0.4,0.4],upper);
                assert_eq!(mesh.indices.len()/3,if upper{54}else{36});
                let mut edges=BTreeMap::new();
                let mut volume=0f64;
                for f in mesh.indices.chunks_exact(3) {
                    assert!(f.iter().all(|&i|(i as usize)<mesh.vertices.len()));
                    let [a,b,c]=[0,1,2].map(|i|Vec3::from(mesh.vertices[f[i] as usize].position));
                    assert!(a.is_finite()&&b.is_finite()&&c.is_finite());
                    assert!((b-a).cross(c-a).length_squared()>1e-16);
                    volume+=a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3()))/6.;
                    for (u,v) in [(f[0],f[1]),(f[1],f[2]),(f[2],f[0])] {
                        *edges.entry((u.min(v),u.max(v))).or_insert(0usize)+=1;
                    }
                }
                assert!(volume>0. && edges.values().all(|&n|n==2));
                for v in &mesh.vertices {
                    let n=v3(v.normal[0] as f32,v.normal[1] as f32,v.normal[2] as f32)/127.;
                    assert!((0.985..=1.015).contains(&n.length()));
                    assert_eq!(v.color[3],MAT_PLAIN);
                }
            }
        }
    }
    #[test]
    fn fruit_pile_catalogue_and_reproducibility() {
        let a=fruit_pile();let b=fruit_pile();
        assert_eq!(a.indices.len()/3,3384);
        assert!(a.indices.len()/3<=3400);
        assert_eq!(a.vertices.len(),1908);
        assert_eq!(a.indices,b.indices);
        for (v,w) in a.vertices.iter().zip(b.vertices.iter()) {
            assert_eq!(v.position,w.position);
            assert_eq!(v.normal,w.normal);
            assert_eq!(v.color,w.color);
            let p=Vec3::from(v.position);
            assert!(p.is_finite()&&p.x.abs()<=0.40&&p.z.abs()<=0.58&&p.y>=0.0&&p.y<=0.27);
        }
    }
}

/// Bench of a restaurant; its back is at -Z.
pub fn booth() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (red, cream) = (srgb(0.66, 0.12, 0.09), srgb(0.92, 0.78, 0.42));
    b.rbox(v3(0.0, 0.05, -0.02), v3(1.12, 0.10, 0.48), 0.004, DARK);
    b.rbox(v3(0.0, 0.23, 0.0), v3(1.20, 0.28, 0.54), 0.012, mul_rgb(red, 0.6));
    b.rbox(v3(0.0, 0.52, -0.255), v3(1.20, 0.90, 0.09), 0.02, mul_rgb(red, 0.6));
    b.mat(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.425, 0.025), v3(1.18, 0.12, 0.54), 0.045, red);
    // Padded back in upright rolls
    for k in 0..6 {
        let x = (k as f32 - 2.5) * 0.195;
        b.rbox(v3(x, 0.72, -0.185), v3(0.193, 0.44, 0.085), 0.035, if k % 2 == 0 { cream } else { mul_rgb(cream, 0.94) });
    }
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.980, -0.245), v3(1.20, 0.04, 0.11), 0.014, STEEL);
    b.finish_grounded()
}

/// Griddle of a restaurant, with its knobs and the splash guard.
pub fn grill() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let steel = srgb(0.70, 0.71, 0.72);
    for x in [-0.64f32, 0.64] {
        for z in [-0.30f32, 0.30] {
            b.cyl(v3(x, 0.0, z), v3(x, 0.14, z), 0.020, 0.024, 8, STEEL);
        }
    }
    b.rbox(v3(0.0, 0.50, -0.01), v3(1.40, 0.74, 0.70), 0.010, steel);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.35, 0.42, 0.345), v3(0.66, 0.52, 0.022), 0.006, mul_rgb(steel, 1.08));
        handle(&mut b, v3(s * 0.08, 0.50, 0.352), Vec3::Y * 0.10, STEEL);
    }
    for k in 0..6 {
        let x = (k as f32 - 2.5) * 0.21;
        b.mat(MAT_MOLDED);
        b.cyl(v3(x, 0.775, 0.340), v3(x, 0.775, 0.374), 0.026, 0.022, 10, DARK);
    }
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.885, 0.0), v3(1.40, 0.035, 0.74), 0.008, steel);
    b.rbox(v3(-0.14, 0.908, 0.01), v3(1.06, 0.022, 0.60), 0.005, srgb(0.20, 0.19, 0.18));
    b.bx(v3(0.0, 0.97, -0.355), v3(1.38, 0.15, 0.014), steel);
    b.bx(v3(-0.690, 0.935, -0.02), v3(0.012, 0.08, 0.66), steel);
    // Patties on the heat, and a spatula
    b.mat(MAT_SKIN);
    for k in 0..8 {
        let (x, z) = (-0.52 + (k % 4) as f32 * 0.17, -0.10 + (k / 4) as f32 * 0.19);
        b.cyl(v3(x, 0.919, z), v3(x, 0.937, z), 0.054, 0.050, 11, mul_rgb(srgb(0.36, 0.20, 0.13), 0.8 + 0.4 * hash2(k, 1)));
    }
    b.mat(MAT_GUNMETAL);
    b.bx(v3(0.22, 0.925, 0.10), v3(0.09, 0.004, 0.11), STEEL);
    b.tube(&[v3(0.22, 0.927, 0.15), v3(0.24, 0.955, 0.24), v3(0.27, 0.965, 0.34)], 0.007, 0.009, 6, DARK);
    b.finish_grounded()
}

/// Bed on wheels with its head raised at -Z.
pub fn hospital_bed() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (white, metal, blue) = (enamel(), srgb(0.70, 0.71, 0.72), srgb(0.50, 0.68, 0.74));
    for x in [-0.36f32, 0.36] {
        for z in [-0.80f32, 0.80] {
            b.mat(MAT_MOLDED);
            b.cyl(v3(x - 0.018, 0.062, z), v3(x + 0.018, 0.062, z), 0.062, 0.062, 12, DARK);
            b.mat(MAT_GUNMETAL);
            b.bx(v3(x, 0.15, z), v3(0.05, 0.08, 0.05), metal);
        }
        b.rbox(v3(x, 0.205, 0.0), v3(0.045, 0.05, 1.70), 0.010, metal);
        // Scissors that lift it
        b.tube(&[v3(x, 0.22, -0.55), v3(x, 0.44, 0.30)], 0.018, 0.018, 6, metal);
        b.tube(&[v3(x * 0.88, 0.22, 0.55), v3(x * 0.88, 0.44, -0.30)], 0.018, 0.018, 6, metal);
    }
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.46, 0.0), v3(0.84, 0.05, 1.96), 0.012, white);
    let q = Quat::from_rotation_x(0.42);
    b.mat(MAT_CLOTH);
    b.rbox(v3(0.0, 0.550, 0.32), v3(0.80, 0.13, 1.30), 0.035, cotton());
    b.rbox_rot(v3(0.0, 0.675, -0.63), v3(0.80, 0.13, 0.74), q, 0.035, cotton());
    pillow(&mut b, v3(0.0, 0.830, -0.78), v3(0.28, 0.065, 0.17), q);
    // Sheet over the lower half
    b.rbox(v3(0.0, 0.585, 0.44), v3(0.835, 0.11, 1.06), 0.040, blue);
    b.rbox(v3(0.0, 0.640, -0.05), v3(0.82, 0.020, 0.16), 0.008, cotton());
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.76, -1.03), v3(0.90, 0.56, 0.035), 0.016, white);
    b.rbox(v3(0.0, 0.64, 1.03), v3(0.90, 0.42, 0.035), 0.016, white);
    b.rbox(v3(0.0, 0.78, -1.012), v3(0.66, 0.30, 0.010), 0.004, blue);
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_GUNMETAL);
        let x = s * 0.455;
        b.tube(&[v3(x, 0.50, -0.50), v3(x, 0.80, -0.48), v3(x, 0.83, -0.44), v3(x, 0.83, 0.34), v3(x, 0.80, 0.38), v3(x, 0.50, 0.40)], 0.014, 0.014, 6, metal);
        b.tube(&[v3(x, 0.67, -0.485), v3(x, 0.67, 0.385)], 0.008, 0.008, 5, metal);
        for k in 0..3 {
            let z = -0.27 + k as f32 * 0.22;
            b.cyl(v3(x, 0.50, z), v3(x, 0.83, z), 0.008, 0.008, 5, metal);
        }
        // Posts of the head, for the drip
        b.cyl(v3(s * 0.40, 0.42, -1.03), v3(s * 0.40, 1.05, -1.03), 0.014, 0.014, 7, metal);
    }
    b.finish_grounded()
}

pub fn drip_stand() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let metal = srgb(0.74, 0.75, 0.76);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU;
        let d = v3(a.sin(), 0.0, a.cos() - 0.09);
        b.mat(MAT_GUNMETAL);
        b.tube(&[v3(0.0, 0.10, 0.0), d * 0.235 + Vec3::Y * 0.065], 0.013, 0.011, 6, metal);
        b.mat(MAT_MOLDED);
        b.blob(d * 0.232 + Vec3::Y * 0.028, Vec3::splat(0.028), 2.0, Quat::IDENTITY, 6, DARK);
    }
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.08, 0.0), v3(0.0, 1.10, 0.0), 0.014, 0.014, 8, metal);
    b.cyl(v3(0.0, 1.08, 0.0), v3(0.0, 1.86, 0.0), 0.009, 0.009, 8, metal);
    b.tube(&[v3(-0.13, 1.90, 0.0), v3(-0.13, 1.855, 0.0), v3(0.0, 1.875, 0.0), v3(0.13, 1.855, 0.0), v3(0.13, 1.90, 0.0)], 0.006, 0.006, 5, metal);
    // Bag, drip chamber and the line to the pump
    b.mat(MAT_ANODIZED);
    b.blob(v3(0.13, 1.68, 0.0), v3(0.065, 0.125, 0.026), 3.6, Quat::IDENTITY, 12, srgb(0.78, 0.86, 0.88));
    b.mat(MAT_PLAIN);
    b.bx(v3(0.13, 1.69, 0.025), v3(0.075, 0.09, 0.004), cotton());
    b.tube(&[v3(0.13, 1.56, 0.0), v3(0.13, 1.45, 0.0), v3(0.09, 1.25, 0.05), v3(0.02, 1.16, 0.06)], 0.005, 0.004, 5, srgb(0.80, 0.84, 0.86));
    b.mat(MAT_MOLDED);
    b.rbox(v3(0.0, 1.06, 0.055), v3(0.17, 0.20, 0.10), 0.014, srgb(0.80, 0.81, 0.80));
    b.mat(MAT_GLOW);
    b.bx(v3(-0.015, 1.105, 0.106), v3(0.10, 0.055, 0.004), [0.05, 0.42, 0.24]);
    b.finish_grounded()
}

/// Cardboard boxes strapped to a pallet.
pub fn pallet_load() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let pine = srgb(0.70, 0.56, 0.38);
    for x in [-0.55f32, 0.0, 0.55] {
        for z in [-0.42f32, 0.0, 0.42] {
            b.bx(v3(x, 0.061, z), v3(0.10, 0.078, 0.14), mul_rgb(pine, 0.75));
        }
        board(&mut b, v3(x, 0.011, 0.0), v3(0.10, 0.022, 1.0), pine);
    }
    for k in 0..7 {
        board(&mut b, v3(0.0, 0.122, (k as f32 - 3.0) * 0.1475), v3(1.20, 0.022, 0.110), pine);
    }
    let card = srgb(0.66, 0.50, 0.33);
    for layer in 0..3 {
        let y = 0.133 + layer as f32 * 0.339;
        for k in 0..4 {
            let (sx, sz) = ((k % 2) as f32 * 2.0 - 1.0, (k / 2) as f32 * 2.0 - 1.0);
            let id = layer * 4 + k;
            let shake = (hash2(id, 12) - 0.5) * 0.012;
            let c = v3(sx * 0.294 + shake, y + 0.168, sz * 0.243 - shake);
            let col = mul_rgb(card, 0.86 + 0.24 * hash2(id, 3));
            b.mat(MAT_PLAIN);
            b.rbox(c, v3(0.582, 0.336, 0.480), 0.007, col);
            // Tape over the flaps, and a label
            b.bx(c + v3(0.0, 0.0, sz * 0.2405), v3(0.05, 0.337, 0.003), srgb(0.74, 0.62, 0.42));
            b.bx(c + v3(sx * 0.2915, 0.05, 0.10), v3(0.003, 0.09, 0.13), cotton());
            if layer == 2 {
                b.bx(c + v3(0.0, 0.1685, 0.0), v3(0.583, 0.003, 0.05), srgb(0.74, 0.62, 0.42));
            }
        }
    }
    b.mat(MAT_MOLDED);
    for x in [-0.32f32, 0.32] {
        b.bx(v3(x, 1.150, 0.0), v3(0.018, 0.003, 0.985), DARK);
        for s in [-1.0f32, 1.0] {
            b.bx(v3(x, 0.64, s * 0.4925), v3(0.018, 1.02, 0.003), DARK);
        }
    }
    b.finish_grounded()
}
