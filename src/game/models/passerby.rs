//! Body parts of the people of BIG CITY. Same skeleton as `soldier`, but plain clothes in white:
//! each person tints shirt, trousers, skin and hair on its own.

use glam::Quat;

use super::soldier::{BOOT, SHIN};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const WHITE: Rgb = [0.94, 0.94, 0.94];
const DARK: Rgb = [0.10, 0.10, 0.10];

/// Fabric folds.
fn wrinkle(b: &mut MeshBuilder, m: Mark, amp: f32) {
    b.sculpt(m, |p, n| p + n * ((fbm3(v3(p.x * 14.0, p.y * 30.0, p.z * 14.0), 2) - 0.5) * 2.0 * amp));
}

/// T-shirt or sweater. Origin at the hip center, like every torso.
pub fn torso() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, -0.115, -0.002, 0.190, 0.136, WHITE),
            ry(0.0, -0.030, -0.002, 0.184, 0.132, WHITE),
            ry(0.0, 0.060, 0.002, 0.162, 0.120, WHITE),
            ry(0.0, 0.150, 0.006, 0.150, 0.112, WHITE),
            ry(0.0, 0.260, 0.010, 0.168, 0.122, WHITE),
            ry(0.0, 0.370, 0.004, 0.186, 0.120, WHITE),
            ry(0.0, 0.460, -0.006, 0.184, 0.104, WHITE),
            ry(0.0, 0.512, -0.010, 0.128, 0.082, WHITE),
            ry(0.0, 0.550, -0.006, 0.066, 0.066, WHITE),
        ],
        18,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.005);
    b.finish()
}

/// Jacket down to the thighs, open over a light shirt.
pub fn coat() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, -0.250, -0.004, 0.196, 0.165, WHITE),
            ry(0.0, -0.140, -0.004, 0.186, 0.150, WHITE),
            ry(0.0, 0.040, 0.0, 0.168, 0.128, WHITE),
            ry(0.0, 0.150, 0.004, 0.162, 0.122, WHITE),
            ry(0.0, 0.270, 0.008, 0.182, 0.132, WHITE),
            ry(0.0, 0.380, 0.002, 0.200, 0.130, WHITE),
            ry(0.0, 0.465, -0.006, 0.186, 0.110, WHITE),
            ry(0.0, 0.520, -0.012, 0.120, 0.090, WHITE),
            ry(0.0, 0.572, -0.012, 0.078, 0.078, WHITE),
        ],
        18,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.006);
    // Dark opening, narrower toward the waist
    b.paint(m, |p, n, c| if n.z > 0.2 && p.x.abs() < 0.012 + 0.16 * (p.y - 0.18).max(0.0) { mul_rgb(c, 0.30) } else { c });
    b.finish()
}

pub fn hips() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, -0.135, -0.005, 0.105, 0.092, WHITE),
            ry(0.0, -0.065, -0.005, 0.160, 0.116, WHITE),
            ry(0.0, 0.030, 0.0, 0.150, 0.108, WHITE),
        ],
        16,
        true,
        true,
    );
    b.finish()
}

/// Head and neck. Origin at the base of the neck, skull center at y = 0.13.
pub fn head() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, -0.040, -0.012, 0.058, 0.060, WHITE),
            ry(0.0, 0.030, -0.008, 0.052, 0.057, WHITE),
            ry(0.0, 0.040, 0.012, 0.050, 0.064, WHITE),
            ry(0.0, 0.052, 0.020, 0.052, 0.072, WHITE),
            ry(0.0, 0.074, 0.014, 0.062, 0.081, WHITE),
            ry(0.0, 0.100, 0.008, 0.068, 0.088, WHITE),
            ry(0.0, 0.128, 0.004, 0.072, 0.091, WHITE),
            ry(0.0, 0.158, 0.000, 0.074, 0.094, WHITE),
            ry(0.0, 0.190, -0.004, 0.071, 0.091, WHITE),
            ry(0.0, 0.225, -0.008, 0.052, 0.068, WHITE),
            ry(0.0, 0.240, -0.008, 0.010, 0.014, WHITE),
        ],
        20,
        true,
        true,
    );
    b.sculpt(m, |p, _| {
        let front = smooth(0.045, 0.085, p.z);
        let eye = (-((p.x.abs() - 0.030) / 0.018).powi(2) - ((p.y - 0.138) / 0.013).powi(2)).exp();
        p - v3(0.0, 0.0, front * 0.010 * eye)
    });
    b.paint(m, |p, _, c| {
        let lips = (-(p.x / 0.024).powi(2) - ((p.y - 0.077) / 0.006).powi(2)).exp() * smooth(0.05, 0.08, p.z);
        lerp_rgb(c, [0.62, 0.36, 0.34], lips * 0.8)
    });
    b.loft(
        &[
            ry(0.0, 0.098, 0.088, 0.010, 0.008, WHITE),
            ry(0.0, 0.104, 0.093, 0.014, 0.015, WHITE),
            ry(0.0, 0.135, 0.087, 0.008, 0.009, WHITE),
            ry(0.0, 0.150, 0.085, 0.007, 0.005, WHITE),
        ],
        8,
        true,
        true,
    );
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.075, 0.122, -0.006), v3(0.009, 0.026, 0.016), 2.2, Quat::from_rotation_y(s * 0.3), 8, mul_rgb(WHITE, 0.92));
        b.mat(MAT_PLAIN);
        b.blob(v3(s * 0.030, 0.139, 0.083), v3(0.011, 0.006, 0.006), 2.0, Quat::from_rotation_y(s * 0.3), 8, DARK);
        b.rbox_rot(v3(s * 0.031, 0.157, 0.088), v3(0.026, 0.005, 0.008), Quat::from_rotation_y(s * 0.32), 0.001, mul_rgb(DARK, 1.6));
        b.mat(MAT_SKIN);
    }
    b.finish()
}

/// Cap of hair over the skull; the forehead stays clear.
fn scalp(b: &mut MeshBuilder) {
    let m = b.mark();
    b.blob(v3(0.0, 0.160, -0.012), v3(0.084, 0.098, 0.102), 2.2, Quat::IDENTITY, 18, WHITE);
    b.sculpt(m, |p, _| {
        // What would cover the face or the neck goes inside the skull
        let line = 0.185 - 0.105 * smooth(0.050, -0.040, p.z);
        let hide = smooth(line + 0.004, line - 0.012, p.y);
        p.lerp(v3(p.x * 0.55, p.y.max(line - 0.03), p.z * 0.55), hide)
    });
}

pub fn hair_short() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    scalp(&mut b);
    b.finish()
}

pub fn hair_long() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    scalp(&mut b);
    b.loft(
        &[
            ry(0.0, -0.060, -0.075, 0.060, 0.022, WHITE),
            ry(0.0, 0.000, -0.076, 0.080, 0.034, WHITE),
            ry(0.0, 0.080, -0.058, 0.088, 0.056, WHITE),
            ry(0.0, 0.160, -0.040, 0.084, 0.066, WHITE),
            ry(0.0, 0.200, -0.035, 0.060, 0.050, WHITE),
        ],
        14,
        true,
        true,
    );
    b.finish()
}

pub fn cap() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, 0.170, -0.004, 0.081, 0.101, WHITE),
            ry(0.0, 0.205, -0.004, 0.080, 0.099, WHITE),
            ry(0.0, 0.240, -0.006, 0.062, 0.078, WHITE),
            ry(0.0, 0.256, -0.008, 0.012, 0.016, WHITE),
        ],
        18,
        true,
        true,
    );
    b.rbox_rot(v3(0.0, 0.178, 0.125), v3(0.120, 0.008, 0.085), Quat::from_rotation_x(0.16), 0.003, WHITE);
    b.finish()
}

/// Shoulder -> elbow along -Y.
pub fn upper_arm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.056, 0.0, 0.026, 0.030, WHITE),
            ry(0.0, 0.040, 0.0, 0.050, 0.054, WHITE),
            ry(0.0, 0.000, 0.0, 0.060, 0.063, WHITE),
            ry(0.0, -0.100, 0.0, 0.054, 0.057, WHITE),
            ry(0.0, -0.220, 0.0, 0.048, 0.050, WHITE),
            ry(0.0, -0.300, 0.0, 0.044, 0.046, WHITE),
            ry(0.0, -0.322, 0.0, 0.024, 0.026, WHITE),
        ],
        12,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.004);
    b.finish()
}

/// Elbow -> wrist along -Y: a sleeve, or skin.
pub fn forearm() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, 0.026, 0.0, 0.026, 0.028, WHITE),
            ry(0.0, 0.006, 0.0, 0.043, 0.045, WHITE),
            ry(0.0, -0.070, 0.0, 0.043, 0.045, WHITE),
            ry(0.0, -0.160, 0.0, 0.035, 0.036, WHITE),
            ry(0.0, -0.232, 0.0, 0.031, 0.030, WHITE),
        ],
        12,
        true,
        true,
    );
    b.finish()
}

/// Hand half closed, on the axis of the forearm. Palm to +Z; serves either side.
pub fn hand() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    b.loft(&[ry(0.0, -0.215, 0.0, 0.026, 0.024, WHITE), ry(0.0, -0.262, 0.0, 0.030, 0.020, WHITE)], 10, true, true);
    b.blob(v3(0.0, -0.296, 0.0), v3(0.039, 0.046, 0.018), 2.6, Quat::IDENTITY, 10, WHITE);
    for k in 0..4 {
        let x = -0.029 + k as f32 * 0.0193;
        b.tube(&[v3(x, -0.325, 0.0), v3(x, -0.358, 0.010), v3(x, -0.372, 0.030)], 0.0098, 0.0080, 6, WHITE);
    }
    b.finish()
}

/// Hip -> knee along -Y.
pub fn thigh() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.040, 0.0, 0.036, 0.042, WHITE),
            ry(0.0, 0.015, 0.0, 0.070, 0.082, WHITE),
            ry(0.0, -0.050, 0.0, 0.083, 0.094, WHITE),
            ry(0.0, -0.170, 0.003, 0.075, 0.082, WHITE),
            ry(0.0, -0.320, 0.004, 0.064, 0.068, WHITE),
            ry(0.0, -0.420, 0.003, 0.060, 0.063, WHITE),
            ry(0.0, -0.450, 0.002, 0.036, 0.038, WHITE),
        ],
        14,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.005);
    b.finish()
}

/// Knee -> ankle along -Y, and a dark shoe with its sole at y = -(SHIN + BOOT).
pub fn shin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.030, 0.0, 0.036, 0.038, WHITE),
            ry(0.0, 0.006, 0.0, 0.060, 0.063, WHITE),
            ry(0.0, -0.110, -0.006, 0.058, 0.065, WHITE),
            ry(0.0, -0.260, -0.004, 0.053, 0.058, WHITE),
            ry(0.0, -0.400, 0.002, 0.055, 0.064, WHITE),
            ry(0.0, -0.428, 0.006, 0.055, 0.066, WHITE),
        ],
        14,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.004);
    b.mat(MAT_PLAIN);
    let g = -(SHIN + BOOT);
    b.loft(
        &[
            ry(0.0, -0.405, 0.004, 0.036, 0.044, DARK),
            ry(0.0, -0.440, 0.030, 0.043, 0.088, DARK),
            ry(0.0, -0.468, 0.046, 0.047, 0.114, DARK).p(2.4),
            ry(0.0, g, 0.048, 0.049, 0.118, DARK).p(2.5),
        ],
        14,
        true,
        true,
    );
    b.finish()
}

/// Trunk of somebody without a shirt.
pub fn bare_torso() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    b.loft(
        &[
            ry(0.0, -0.115, -0.002, 0.160, 0.116, WHITE),
            ry(0.0, -0.030, -0.002, 0.158, 0.114, WHITE),
            ry(0.0, 0.060, 0.002, 0.146, 0.106, WHITE),
            ry(0.0, 0.150, 0.006, 0.142, 0.102, WHITE),
            ry(0.0, 0.260, 0.010, 0.160, 0.112, WHITE),
            ry(0.0, 0.370, 0.004, 0.178, 0.113, WHITE),
            ry(0.0, 0.460, -0.006, 0.176, 0.096, WHITE),
            ry(0.0, 0.512, -0.010, 0.118, 0.074, WHITE),
            ry(0.0, 0.560, -0.006, 0.058, 0.060, WHITE),
        ],
        18,
        true,
        true,
    );
    b.finish()
}

/// One-piece swimsuit over `bare_torso`, with its straps.
pub fn swimsuit() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    b.loft(
        &[
            ry(0.0, -0.118, -0.002, 0.166, 0.122, WHITE),
            ry(0.0, -0.030, -0.002, 0.164, 0.120, WHITE),
            ry(0.0, 0.060, 0.002, 0.152, 0.112, WHITE),
            ry(0.0, 0.150, 0.006, 0.148, 0.110, WHITE),
            ry(0.0, 0.260, 0.012, 0.166, 0.124, WHITE),
            ry(0.0, 0.350, 0.008, 0.181, 0.122, WHITE),
        ],
        18,
        true,
        true,
    );
    for s in [-1.0f32, 1.0] {
        let x = s * 0.098;
        b.tube(&[v3(x, 0.330, 0.112), v3(x, 0.430, 0.096), v3(x, 0.500, 0.040), v3(x, 0.506, -0.040), v3(x, 0.440, -0.094), v3(x, 0.330, -0.104)], 0.013, 0.013, 6, WHITE);
    }
    b.finish()
}

/// Leg of a pair of shorts, over a thigh.
pub fn shorts() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.046, 0.0, 0.040, 0.046, WHITE),
            ry(0.0, 0.020, 0.0, 0.078, 0.089, WHITE),
            ry(0.0, -0.050, 0.0, 0.092, 0.103, WHITE),
            ry(0.0, -0.170, 0.003, 0.091, 0.099, WHITE),
            ry(0.0, -0.285, 0.004, 0.092, 0.099, WHITE),
        ],
        14,
        true,
        true,
    );
    wrinkle(&mut b, m, 0.005);
    b.finish()
}

/// `shin` without trousers nor shoe: the sole is at the same height.
pub fn bare_shin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    b.loft(
        &[
            ry(0.0, 0.030, 0.0, 0.034, 0.036, WHITE),
            ry(0.0, 0.006, 0.0, 0.056, 0.058, WHITE),
            ry(0.0, -0.110, -0.010, 0.052, 0.060, WHITE),
            ry(0.0, -0.260, -0.006, 0.040, 0.044, WHITE),
            ry(0.0, -0.390, 0.0, 0.032, 0.037, WHITE),
            ry(0.0, -0.430, 0.004, 0.034, 0.042, WHITE),
        ],
        14,
        true,
        true,
    );
    let g = -(SHIN + BOOT);
    b.loft(
        &[
            ry(0.0, -0.405, 0.000, 0.030, 0.036, WHITE),
            ry(0.0, -0.440, 0.026, 0.037, 0.072, WHITE),
            ry(0.0, -0.470, 0.044, 0.042, 0.106, WHITE).p(2.3),
            ry(0.0, g, 0.046, 0.044, 0.110, WHITE).p(2.4),
        ],
        14,
        true,
        true,
    );
    b.finish()
}
