//! Small arms of 1944 for both sides, and what tells their soldiers apart: helmets and webbing.
//! Weapons use the axes of `weapons` (grip at the origin, barrel along +Z, right side = -X) and
//! their muzzles match `WeaponKind::muzzle_local`. Helmets hang from the neck, webbing from the hips.

use glam::Quat;

use super::weapons::*;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

fn walnut() -> Rgb {
    srgb(0.40, 0.24, 0.14)
}

/// Laminated beech of the German stocks.
fn laminate() -> Rgb {
    srgb(0.47, 0.30, 0.17)
}

fn parkerized() -> Rgb {
    srgb(0.27, 0.28, 0.265)
}

fn brass() -> Rgb {
    srgb(0.72, 0.55, 0.26)
}

fn olive() -> Rgb {
    srgb(0.31, 0.33, 0.21)
}

fn canvas() -> Rgb {
    srgb(0.52, 0.48, 0.34)
}

fn leather() -> Rgb {
    srgb(0.13, 0.095, 0.07)
}

/// One-piece rifle stock: butt, wrist and a forearm that ends at `fore`, with its butt plate.
fn stock(b: &mut MeshBuilder, fore: f32, c: Rgb, plate: Rgb) {
    b.mat(MAT_WOOD);
    b.loft(
        &[
            rz(0.0, -0.040, -0.330, 0.0190, 0.060, c).p(3.0),
            rz(0.0, -0.034, -0.270, 0.0195, 0.054, c).p(3.0),
            rz(0.0, -0.020, -0.180, 0.0190, 0.041, c).p(2.8),
            rz(0.0, -0.006, -0.100, 0.0175, 0.028, c).p(2.4),
            rz(0.0, 0.002, -0.050, 0.0170, 0.023, c).p(2.4),
            rz(0.0, 0.014, 0.000, 0.0200, 0.025, c).p(2.8),
            rz(0.0, 0.022, 0.050, 0.0230, 0.027, c).p(3.2),
            rz(0.0, 0.026, 0.180, 0.0230, 0.024, c).p(3.2),
            rz(0.0, 0.031, 0.300, 0.0210, 0.021, c).p(2.6),
            rz(0.0, 0.036, fore - 0.01, 0.0180, 0.018, c).p(2.4),
            rz(0.0, 0.037, fore, 0.0150, 0.015, c).p(2.4),
        ],
        18,
        true,
        true,
    );
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.040, -0.335), v3(0.037, 0.118, 0.012), 0.005, plate);
}

/// Trigger and the bow around it, closer to the stock than on a pistol grip.
fn bow(b: &mut MeshBuilder, z0: f32, z1: f32, c: Rgb) {
    trigger_guard(b, -0.008, z0, z1, c);
}

/// Hooded blade on a ramp: the eye looks over `line`.
fn front_sight(b: &mut MeshBuilder, base: f32, line: f32, z: f32, c: Rgb) {
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, base + 0.004, z), v3(0.012, 0.010, 0.026), 0.002, c);
    b.bx(v3(0.0, (base + line) * 0.5, z), v3(0.0022, line - base, 0.008), c);
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 0.0075, (base + line) * 0.5 + 0.002, z), v3(0.0018, line - base + 0.004, 0.010), Quat::from_rotation_z(-s * 0.22), c);
    }
}

/// Leaf with a notch: two ears and the bar under them, so that the line stays open.
fn notch(b: &mut MeshBuilder, base: f32, line: f32, z: f32, c: Rgb) {
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, base + 0.003, z + 0.018), v3(0.016, 0.008, 0.052), 0.002, c);
    b.bx(v3(0.0, (base + line) * 0.5 - 0.003, z), v3(0.018, (line - base - 0.004).max(0.002), 0.003), c);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.0065, line - 0.003, z), v3(0.005, 0.008, 0.003), c);
    }
}

fn sling(b: &mut MeshBuilder, z0: f32, z1: f32, c: Rgb) {
    b.mat(MAT_CLOTH);
    let m = (z0 + z1) * 0.5;
    b.tube(&[v3(0.0, -0.070, z0), v3(0.004, -0.062, z0 + 0.10), v3(0.006, -0.040, m), v3(0.004, -0.010, z1 - 0.12), v3(0.0, 0.010, z1)], 0.0045, 0.0045, 6, c);
}

/// M1911A1 pistol (muzzle z = 0.17).
pub fn colt() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (parkerized(), steel_dark());
    b.loft(&[rz(0.0, 0.036, -0.052, 0.0110, 0.0125, s).p(4.0), rz(0.0, 0.036, -0.048, 0.0125, 0.0145, s).p(4.0), rz(0.0, 0.036, 0.162, 0.0125, 0.0145, s).p(4.0), rz(0.0, 0.036, 0.166, 0.0110, 0.0125, s).p(4.0)], 16, true, true);
    b.rbox(v3(0.0, 0.016, 0.060), v3(0.022, 0.016, 0.190), 0.003, sd);
    for k in 0..7 {
        for x in [-1.0f32, 1.0] {
            b.bx_rot(v3(x * 0.0125, 0.037, -0.044 + k as f32 * 0.005), v3(0.0012, 0.020, 0.0020), Quat::from_rotation_x(-0.12), mul_rgb(sd, 0.6));
        }
    }
    b.rbox(v3(-0.0120, 0.043, 0.058), v3(0.004, 0.012, 0.046), 0.001, void());
    b.rbox(v3(-0.0125, 0.042, 0.058), v3(0.003, 0.008, 0.040), 0.001, steel_bright());
    // Barrel bushing, recoil plug, hammer and tang
    b.cyl(v3(0.0, 0.035, 0.160), v3(0.0, 0.035, 0.169), 0.0085, 0.0085, 14, s);
    b.cyl(v3(0.0, 0.021, 0.150), v3(0.0, 0.021, 0.163), 0.0060, 0.0060, 12, sd);
    bore(&mut b, 0.035, 0.170, 0.0072, 0.0056, sd);
    b.tube(&[v3(0.0, 0.026, -0.052), v3(0.0, 0.042, -0.062), v3(0.0, 0.050, -0.070)], 0.0045, 0.0035, 8, sd);
    b.tube(&[v3(0.0, 0.010, -0.044), v3(0.0, 0.014, -0.062), v3(0.0, 0.010, -0.074)], 0.0075, 0.0035, 8, s);
    trigger_guard(&mut b, 0.010, 0.016, 0.072, s);
    grip(&mut b, 0.014, 0.112, 0.0145, 0.0265, srgb(0.24, 0.14, 0.085));
    b.mat(MAT_GUNMETAL);
    b.rbox_rot(v3(0.0, -0.103, -0.050), v3(0.026, 0.008, 0.052), Quat::from_rotation_x(0.22), 0.002, sd);
    notch(&mut b, 0.050, 0.062, -0.040, sd);
    b.bx(v3(0.0, 0.055, 0.150), v3(0.003, 0.012, 0.010), sd);
    b.finish()
}

/// Luger P08 (muzzle z = 0.19).
pub fn luger() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (srgb(0.20, 0.215, 0.25), steel_dark());
    b.rbox(v3(0.0, 0.026, 0.015), v3(0.024, 0.026, 0.125), 0.003, s);
    b.rbox(v3(0.0, 0.043, 0.030), v3(0.018, 0.012, 0.090), 0.003, s);
    // The toggle: two round knobs behind the barrel
    b.rbox_rot(v3(0.0, 0.046, -0.034), v3(0.015, 0.012, 0.050), Quat::from_rotation_x(0.10), 0.003, sd);
    b.cyl(v3(-0.018, 0.046, -0.018), v3(0.018, 0.046, -0.018), 0.0115, 0.0115, 16, s);
    b.cyl(v3(-0.019, 0.046, -0.018), v3(0.019, 0.046, -0.018), 0.0065, 0.0065, 10, sd);
    b.cyl(v3(0.0, 0.038, 0.070), v3(0.0, 0.038, 0.090), 0.0110, 0.0085, 16, s);
    b.cyl(v3(0.0, 0.038, 0.090), v3(0.0, 0.038, 0.186), 0.0078, 0.0066, 16, s);
    bore(&mut b, 0.038, 0.190, 0.0076, 0.0046, sd);
    b.bx(v3(0.0, 0.051, 0.180), v3(0.003, 0.014, 0.008), sd);
    notch(&mut b, 0.050, 0.060, -0.052, sd);
    trigger_guard(&mut b, 0.012, 0.014, 0.066, s);
    grip(&mut b, 0.016, 0.116, 0.0145, 0.0240, srgb(0.33, 0.20, 0.11));
    b.mat(MAT_WOOD);
    b.cyl(v3(0.0, -0.100, -0.060), v3(0.0, -0.112, -0.063), 0.0110, 0.0110, 12, srgb(0.55, 0.42, 0.28));
    b.finish()
}

/// M1A1 Thompson with a 30-round magazine (muzzle z = 0.50).
pub fn thompson() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (parkerized(), steel_dark(), walnut());
    b.rbox(v3(0.0, 0.050, 0.070), v3(0.036, 0.046, 0.250), 0.006, s);
    b.rbox(v3(0.0, 0.020, 0.040), v3(0.026, 0.026, 0.190), 0.004, sd);
    b.rbox(v3(-0.0185, 0.056, 0.110), v3(0.003, 0.018, 0.060), 0.001, void());
    b.cyl(v3(-0.018, 0.052, 0.060), v3(-0.038, 0.052, 0.060), 0.0055, 0.0065, 10, sd);
    b.cyl(v3(0.0, 0.052, 0.190), v3(0.0, 0.052, 0.490), 0.0110, 0.0092, 16, sd);
    b.cyl(v3(0.0, 0.052, 0.470), v3(0.0, 0.052, 0.494), 0.0125, 0.0125, 16, s);
    bore(&mut b, 0.052, 0.500, 0.0120, 0.0062, sd);
    front_sight(&mut b, 0.062, 0.098, 0.480, sd);
    // Rear sight between its guards
    for x in [-0.0105f32, 0.0105] {
        b.rbox(v3(x, 0.086, -0.034), v3(0.003, 0.030, 0.030), 0.001, sd);
    }
    b.bx(v3(0.0, 0.081, -0.040), v3(0.018, 0.016, 0.003), sd);
    // Stick magazine and the two grips
    b.rbox_rot(v3(0.0, -0.075, 0.152), v3(0.018, 0.190, 0.034), Quat::from_rotation_x(0.0), 0.003, s);
    for k in 0..3 {
        b.bx(v3(0.0, -0.040 - k as f32 * 0.040, 0.152), v3(0.0195, 0.004, 0.026), sd);
    }
    trigger_guard(&mut b, 0.010, 0.012, 0.082, sd);
    grip(&mut b, 0.012, 0.104, 0.0155, 0.0240, w);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.028, 0.210, 0.0200, 0.0200, w).p(2.8), rz(0.0, 0.026, 0.230, 0.0225, 0.0230, w).p(2.8), rz(0.0, 0.028, 0.360, 0.0220, 0.0215, w).p(2.8), rz(0.0, 0.032, 0.385, 0.0170, 0.0160, w).p(2.8)], 16, true, true);
    b.loft(&[rz(0.0, 0.034, -0.050, 0.0160, 0.0220, w).p(3.0), rz(0.0, 0.018, -0.130, 0.0175, 0.0270, w).p(3.0), rz(0.0, -0.016, -0.250, 0.0200, 0.0480, w).p(3.0), rz(0.0, -0.030, -0.315, 0.0200, 0.0580, w).p(3.0)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.031, -0.320), v3(0.038, 0.114, 0.012), 0.004, sd);
    sling(&mut b, -0.24, 0.30, canvas());
    b.finish()
}

/// Straight box magazine and the well around it.
fn box_mag(b: &mut MeshBuilder, z: f32, drop: f32, size: [f32; 2], c: Rgb) {
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -drop * 0.5, z), v3(size[0], drop, size[1]), 0.003, c);
    b.rbox(v3(0.0, -drop, z), v3(size[0] * 1.12, 0.007, size[1] * 1.06), 0.002, mul_rgb(c, 0.7));
}

/// M1 Garand (muzzle z = 0.76).
pub fn garand() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (parkerized(), steel_dark(), walnut());
    stock(&mut b, 0.400, w, sd);
    // Receiver, open bolt way and the charging handle of the operating rod
    b.loft(&[rz(0.0, 0.050, -0.050, 0.0130, 0.0120, s).p(3.2), rz(0.0, 0.054, -0.030, 0.0190, 0.0180, s).p(3.6), rz(0.0, 0.054, 0.150, 0.0190, 0.0180, s).p(3.6), rz(0.0, 0.056, 0.170, 0.0160, 0.0160, s).p(3.2)], 16, true, true);
    b.rbox(v3(0.0, 0.0705, 0.070), v3(0.020, 0.004, 0.095), 0.001, void());
    b.cyl(v3(0.0, 0.066, 0.030), v3(0.0, 0.066, 0.100), 0.0075, 0.0075, 12, steel_bright());
    b.rbox(v3(-0.0215, 0.060, 0.120), v3(0.006, 0.014, 0.090), 0.002, sd);
    b.tube(&[v3(-0.022, 0.060, 0.080), v3(-0.036, 0.062, 0.076)], 0.0060, 0.0050, 8, sd);
    b.tube(&[v3(-0.021, 0.056, 0.160), v3(-0.019, 0.044, 0.260), v3(-0.010, 0.036, 0.420)], 0.0045, 0.0045, 8, sd);
    // Barrel, upper handguards and the long gas cylinder with its lock screw
    b.cyl(v3(0.0, 0.055, 0.170), v3(0.0, 0.055, 0.752), 0.0105, 0.0085, 16, sd);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.056, 0.176, 0.0180, 0.0160, w).p(2.4), rz(0.0, 0.056, 0.395, 0.0175, 0.0155, w).p(2.4)], 16, true, true);
    b.loft(&[rz(0.0, 0.053, 0.410, 0.0175, 0.0170, w).p(2.4), rz(0.0, 0.053, 0.565, 0.0165, 0.0165, w).p(2.4)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.047, 0.4025), v3(0.040, 0.050, 0.012), 0.003, s);
    b.rbox(v3(0.0, 0.052, 0.571), v3(0.036, 0.038, 0.010), 0.003, s);
    b.cyl(v3(0.0, 0.036, 0.578), v3(0.0, 0.036, 0.716), 0.0100, 0.0100, 14, s);
    b.cyl(v3(0.0, 0.036, 0.716), v3(0.0, 0.036, 0.732), 0.0080, 0.0080, 10, sd);
    b.rbox(v3(0.0, 0.046, 0.690), v3(0.020, 0.030, 0.034), 0.003, s);
    b.tube(&[v3(0.008, 0.028, 0.600), v3(0.012, 0.018, 0.620), v3(0.004, 0.014, 0.640)], 0.0025, 0.0025, 6, sd);
    bore(&mut b, 0.055, 0.760, 0.0088, 0.0050, sd);
    front_sight(&mut b, 0.062, 0.088, 0.700, sd);
    // Aperture between two wings, with the windage knobs
    for x in [-0.0125f32, 0.0125] {
        b.rbox(v3(x, 0.080, -0.030), v3(0.003, 0.026, 0.030), 0.001, s);
        b.cyl(v3(x, 0.072, -0.030), v3(x * 2.0, 0.072, -0.030), 0.0070, 0.0070, 12, sd);
    }
    b.loft(&[rz(0.0, 0.088, -0.034, 0.0065, 0.0065, sd), rz(0.0, 0.088, -0.030, 0.0065, 0.0065, sd), rz(0.0, 0.088, -0.030, 0.0040, 0.0040, sd), rz(0.0, 0.088, -0.034, 0.0040, 0.0040, sd), rz(0.0, 0.088, -0.034, 0.0065, 0.0065, sd)], 14, false, false);
    bow(&mut b, 0.004, 0.074, sd);
    b.rbox(v3(0.0, -0.004, 0.100), v3(0.026, 0.008, 0.070), 0.002, s);
    sling(&mut b, -0.25, 0.40, canvas());
    b.finish()
}

/// M1 carbine (muzzle z = 0.62).
pub fn carbine_m1() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (parkerized(), steel_dark(), walnut());
    stock(&mut b, 0.340, w, sd);
    b.loft(&[rz(0.0, 0.050, -0.045, 0.0120, 0.0110, s).p(3.0), rz(0.0, 0.053, -0.030, 0.0165, 0.0160, s).p(3.4), rz(0.0, 0.053, 0.140, 0.0165, 0.0160, s).p(3.4), rz(0.0, 0.054, 0.155, 0.0140, 0.0140, s).p(3.0)], 16, true, true);
    b.rbox(v3(-0.0145, 0.062, 0.070), v3(0.008, 0.010, 0.070), 0.001, void());
    b.tube(&[v3(-0.018, 0.058, 0.090), v3(-0.032, 0.060, 0.086)], 0.0050, 0.0045, 8, sd);
    b.cyl(v3(0.0, 0.053, 0.155), v3(0.0, 0.053, 0.612), 0.0088, 0.0076, 16, sd);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.054, 0.160, 0.0160, 0.0140, w).p(2.4), rz(0.0, 0.053, 0.345, 0.0150, 0.0130, w).p(2.4)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.045, 0.352), v3(0.036, 0.046, 0.014), 0.003, s);
    bore(&mut b, 0.053, 0.620, 0.0080, 0.0046, sd);
    front_sight(&mut b, 0.060, 0.084, 0.590, sd);
    for x in [-0.009f32, 0.009] {
        b.rbox(v3(x, 0.076, -0.030), v3(0.003, 0.018, 0.022), 0.001, s);
    }
    b.bx(v3(0.0, 0.073, -0.036), v3(0.018, 0.012, 0.003), sd);
    box_mag(&mut b, 0.118, 0.085, [0.019, 0.036], s);
    bow(&mut b, 0.004, 0.066, sd);
    // Pouch with two magazines on the butt
    b.mat(MAT_CLOTH);
    b.rbox(v3(0.0, -0.030, -0.235), v3(0.056, 0.080, 0.062), 0.008, canvas());
    b.rbox(v3(0.0, -0.004, -0.235), v3(0.060, 0.030, 0.066), 0.006, mul_rgb(canvas(), 0.9));
    b.finish()
}

/// Browning automatic rifle, with its bipod folded (muzzle z = 0.84).
pub fn bar() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (parkerized(), steel_dark(), walnut());
    b.rbox(v3(0.0, 0.040, 0.060), v3(0.036, 0.064, 0.250), 0.006, s);
    b.rbox(v3(0.0, 0.010, 0.040), v3(0.028, 0.020, 0.170), 0.004, s);
    b.rbox(v3(-0.0185, 0.056, 0.090), v3(0.003, 0.020, 0.070), 0.001, void());
    b.tube(&[v3(0.018, 0.050, 0.060), v3(0.034, 0.050, 0.056)], 0.0060, 0.0055, 8, sd);
    b.cyl(v3(0.0, 0.058, 0.180), v3(0.0, 0.058, 0.780), 0.0125, 0.0095, 16, sd);
    b.cyl(v3(0.0, 0.058, 0.770), v3(0.0, 0.058, 0.832), 0.0130, 0.0130, 16, sd);
    b.cyl(v3(0.0, 0.028, 0.180), v3(0.0, 0.028, 0.590), 0.0095, 0.0095, 14, s);
    b.rbox(v3(0.0, 0.040, 0.580), v3(0.024, 0.050, 0.030), 0.004, s);
    bore(&mut b, 0.058, 0.840, 0.0130, 0.0056, sd);
    front_sight(&mut b, 0.068, 0.098, 0.745, sd);
    notch(&mut b, 0.072, 0.098, -0.046, sd);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.030, 0.196, 0.0230, 0.0260, w).p(3.0), rz(0.0, 0.028, 0.215, 0.0260, 0.0300, w).p(3.0), rz(0.0, 0.030, 0.390, 0.0250, 0.0280, w).p(3.0), rz(0.0, 0.032, 0.405, 0.0210, 0.0230, w).p(3.0)], 16, true, true);
    b.loft(&[rz(0.0, 0.026, -0.060, 0.0175, 0.0290, w).p(3.0), rz(0.0, 0.004, -0.130, 0.0175, 0.0300, w).p(3.0), rz(0.0, -0.024, -0.260, 0.0195, 0.0500, w).p(3.0), rz(0.0, -0.034, -0.340, 0.0200, 0.0600, w).p(3.0)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.034, -0.346), v3(0.038, 0.118, 0.012), 0.005, sd);
    box_mag(&mut b, 0.140, 0.120, [0.024, 0.066], s);
    trigger_guard(&mut b, 0.004, 0.010, 0.074, sd);
    grip(&mut b, 0.006, 0.092, 0.0155, 0.0240, w);
    // Bipod folded back under the barrel, with its skids
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.050, 0.764), v3(0.0, 0.050, 0.784), 0.0170, 0.0170, 14, s);
    for x in [-1.0f32, 1.0] {
        b.tube(&[v3(x * 0.014, 0.036, 0.774), v3(x * 0.022, 0.012, 0.620), v3(x * 0.026, 0.002, 0.490)], 0.0055, 0.0050, 8, s);
        b.rbox(v3(x * 0.026, 0.000, 0.480), v3(0.014, 0.012, 0.040), 0.003, sd);
    }
    sling(&mut b, -0.26, 0.40, canvas());
    b.finish()
}

/// Winchester 1897 trench gun: slide action, heat shield and bayonet lug (muzzle z = 0.70).
pub fn trench_gun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (steel(), steel_dark(), walnut());
    b.loft(&[rz(0.0, 0.034, -0.060, 0.0150, 0.0240, s).p(3.4), rz(0.0, 0.042, -0.040, 0.0190, 0.0340, s).p(3.6), rz(0.0, 0.042, 0.150, 0.0190, 0.0340, s).p(3.6), rz(0.0, 0.044, 0.160, 0.0170, 0.0300, s).p(3.2)], 16, true, true);
    b.rbox(v3(-0.0190, 0.052, 0.080), v3(0.004, 0.022, 0.072), 0.001, void());
    b.tube(&[v3(0.0, 0.056, -0.056), v3(0.0, 0.074, -0.070)], 0.0050, 0.0040, 8, sd);
    b.cyl(v3(0.0, 0.058, 0.150), v3(0.0, 0.058, 0.694), 0.0130, 0.0122, 16, sd);
    b.cyl(v3(0.0, 0.026, 0.150), v3(0.0, 0.026, 0.560), 0.0120, 0.0120, 14, s);
    // Perforated shield over the barrel
    let shield = |z: f32| rz(0.0, 0.061, z, 0.0190, 0.0190, s);
    b.loft(&[shield(0.260), shield(0.640)], 18, true, true);
    for k in 0..9 {
        for a in [-0.85f32, 0.0, 0.85] {
            let d = v3(a.sin(), a.cos(), 0.0);
            b.cyl(v3(0.0, 0.061, 0.285 + k as f32 * 0.040) + d * 0.0180, v3(0.0, 0.061, 0.285 + k as f32 * 0.040) + d * 0.0196, 0.0062, 0.0062, 8, void());
        }
    }
    b.rbox(v3(0.0, 0.034, 0.655), v3(0.034, 0.070, 0.020), 0.004, s);
    b.rbox(v3(0.0, 0.004, 0.640), v3(0.014, 0.016, 0.050), 0.003, sd);
    bore(&mut b, 0.058, 0.700, 0.0135, 0.0095, sd);
    b.cyl(v3(0.0, 0.080, 0.670), v3(0.0, 0.092, 0.670), 0.0028, 0.0028, 8, brass());
    trigger_guard(&mut b, 0.004, 0.010, 0.074, sd);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.026, 0.205, 0.0200, 0.0200, w).p(2.4), rz(0.0, 0.026, 0.215, 0.0235, 0.0235, w).p(2.4), rz(0.0, 0.026, 0.350, 0.0235, 0.0235, w).p(2.4), rz(0.0, 0.026, 0.360, 0.0200, 0.0200, w).p(2.4)], 16, true, true);
    for k in 0..8 {
        b.rbox(v3(0.0, 0.024, 0.228 + k as f32 * 0.016), v3(0.0480, 0.034, 0.005), 0.001, mul_rgb(w, 0.6));
    }
    b.loft(&[rz(0.0, 0.014, -0.044, 0.0165, 0.0250, w).p(2.6), rz(0.0, -0.004, -0.110, 0.0170, 0.0270, w).p(2.6), rz(0.0, -0.026, -0.240, 0.0195, 0.0480, w).p(3.0), rz(0.0, -0.038, -0.325, 0.0200, 0.0600, w).p(3.0)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, -0.038, -0.330), v3(0.037, 0.118, 0.012), 0.005, sd);
    b.finish()
}

/// M1A1 bazooka on the shoulder (muzzle z = 0.70).
pub fn bazooka() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (sd, o, w) = (steel_dark(), olive(), walnut());
    let y = 0.140;
    let r = |z: f32, r: f32, c: Rgb| rz(0.0, y, z, r, r, c);
    b.loft(
        &[r(-0.560, 0.030, void()), r(-0.640, 0.031, sd), r(-0.640, 0.040, o), r(-0.620, 0.036, o), r(0.690, 0.036, o), r(0.700, 0.034, sd), r(0.700, 0.030, sd), r(0.620, 0.030, void())],
        24,
        true,
        true,
    );
    // Wire cage at the back, bands and the flash screen
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::TAU / 6.0;
        let d = v3(a.sin(), a.cos(), 0.0);
        b.tube(&[v3(0.0, y, -0.630) + d * 0.038, v3(0.0, y, -0.700) + d * 0.060], 0.0025, 0.0025, 6, sd);
    }
    b.mat(MAT_GUNMETAL);
    for z in [-0.330f32, 0.030, 0.330] {
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.022), 0.0385, 0.0385, 22, sd);
    }
    b.cyl(v3(0.0, y, 0.560), v3(0.0, y, 0.564), 0.0620, 0.0620, 24, sd);
    // Sights on the left: ladder in front, peep behind
    b.bx(v3(0.044, y + 0.040, 0.420), v3(0.003, 0.060, 0.014), sd);
    b.bx(v3(0.044, y + 0.040, 0.060), v3(0.003, 0.050, 0.014), sd);
    b.rbox(v3(0.0, 0.084, 0.020), v3(0.024, 0.044, 0.120), 0.005, sd);
    trigger_guard(&mut b, 0.062, 0.004, 0.066, sd);
    grip(&mut b, 0.066, 0.150, 0.0155, 0.0240, w);
    b.mat(MAT_WOOD);
    b.loft(&[ry(0.0, 0.106, 0.230, 0.0150, 0.0200, w).p(2.6), ry(0.0, 0.040, 0.228, 0.0165, 0.0190, w).p(2.6), ry(0.0, -0.030, 0.224, 0.0150, 0.0170, w).p(2.6)], 14, true, true);
    b.loft(&[ry(0.0, 0.106, -0.190, 0.0190, 0.0700, w).p(3.0), ry(0.0, 0.080, -0.200, 0.0180, 0.0560, w).p(3.0), ry(0.0, 0.020, -0.230, 0.0180, 0.0300, w).p(3.0)], 14, true, true);
    b.finish()
}

/// MG42 with a belt drum and its bipod folded (muzzle z = 0.88).
pub fn mg42() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (srgb(0.24, 0.25, 0.26), steel_dark());
    // Stamped receiver with its ribs, and the feed cover on top
    b.rbox(v3(0.0, 0.046, 0.030), v3(0.044, 0.062, 0.360), 0.008, s);
    for x in [-1.0f32, 1.0] {
        b.rbox(v3(x * 0.0225, 0.040, 0.010), v3(0.004, 0.014, 0.300), 0.002, mul_rgb(s, 0.8));
    }
    b.rbox(v3(0.0, 0.082, 0.120), v3(0.052, 0.018, 0.200), 0.005, s);
    b.rbox(v3(0.0, 0.094, 0.110), v3(0.030, 0.008, 0.140), 0.003, sd);
    b.tube(&[v3(-0.024, 0.040, 0.050), v3(-0.044, 0.036, 0.046)], 0.0070, 0.0060, 8, sd);
    // Square barrel shroud, slots on both sides, and the flared flash booster
    b.rbox(v3(0.0, 0.060, 0.490), v3(0.040, 0.046, 0.560), 0.007, s);
    for k in 0..7 {
        for x in [-1.0f32, 1.0] {
            b.rbox(v3(x * 0.0200, 0.060, 0.270 + k as f32 * 0.072), v3(0.0025, 0.020, 0.046), 0.001, void());
        }
        b.rbox(v3(0.0, 0.0828, 0.270 + k as f32 * 0.072), v3(0.014, 0.0020, 0.040), 0.0008, void());
    }
    b.loft(&[rz(0.0, 0.060, 0.768, 0.0150, 0.0150, sd), rz(0.0, 0.060, 0.800, 0.0160, 0.0160, sd), rz(0.0, 0.060, 0.876, 0.0240, 0.0240, sd)], 18, true, false);
    bore(&mut b, 0.060, 0.880, 0.0240, 0.0130, sd);
    front_sight(&mut b, 0.083, 0.122, 0.730, sd);
    notch(&mut b, 0.092, 0.122, 0.030, sd);
    // Fishtail butt
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.048, -0.148, 0.0190, 0.0260, poly()).p(3.0), rz(0.0, 0.040, -0.200, 0.0160, 0.0230, poly()).p(3.0), rz(0.0, 0.020, -0.290, 0.0190, 0.0500, poly()).p(3.0), rz(0.0, 0.014, -0.340, 0.0210, 0.0660, poly()).p(3.0)], 16, true, true);
    trigger_guard(&mut b, 0.014, 0.008, 0.072, sd);
    grip(&mut b, 0.016, 0.106, 0.0160, 0.0240, poly());
    // Drum on the left with the belt coming out
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.034, 0.010, 0.130), v3(0.130, 0.010, 0.130), 0.0600, 0.0600, 22, srgb(0.30, 0.31, 0.27));
    b.cyl(v3(0.130, 0.010, 0.130), v3(0.134, 0.010, 0.130), 0.0420, 0.0400, 18, sd);
    for k in 0..5 {
        let z = 0.128;
        let x = 0.030 + k as f32 * 0.012;
        b.cyl(v3(x, 0.074 - 0.002 * (k * k) as f32 * 0.4, z - 0.028), v3(x, 0.074 - 0.002 * (k * k) as f32 * 0.4, z + 0.030), 0.0050, 0.0050, 8, brass());
    }
    // Bipod folded back
    for x in [-1.0f32, 1.0] {
        b.tube(&[v3(x * 0.012, 0.034, 0.740), v3(x * 0.024, 0.018, 0.600), v3(x * 0.030, 0.008, 0.470)], 0.0060, 0.0050, 8, sd);
        b.rbox(v3(x * 0.030, 0.006, 0.460), v3(0.018, 0.010, 0.036), 0.003, sd);
    }
    b.finish()
}

/// Telescopic sight on two rings, over a bolt action.
fn scope(b: &mut MeshBuilder, y: f32, z: f32, c: Rgb) {
    b.mat(MAT_GUNMETAL);
    for dz in [-0.040f32, 0.060] {
        b.rbox(v3(0.0, y - 0.020, z + dz), v3(0.014, 0.030, 0.016), 0.003, c);
        b.cyl(v3(0.0, y, z + dz - 0.008), v3(0.0, y, z + dz + 0.008), 0.0155, 0.0155, 18, c);
    }
    let r = |dz: f32, r: f32| rz(0.0, y, z + dz, r, r, mul_rgb(c, 0.8));
    b.loft(&[r(-0.125, 0.0150), r(-0.122, 0.0170), r(-0.085, 0.0170), r(-0.070, 0.0125), r(0.110, 0.0125), r(0.130, 0.0185), r(0.170, 0.0190), r(0.173, 0.0170)], 20, true, true);
    b.cyl(v3(0.0, y, z + 0.173), v3(0.0, y, z + 0.1742), 0.0155, 0.0155, 20, srgb(0.16, 0.22, 0.36));
    b.cyl(v3(0.0, y, z - 0.1262), v3(0.0, y, z - 0.125), 0.0130, 0.0130, 18, srgb(0.10, 0.14, 0.20));
    b.cyl(v3(0.0, y, z + 0.010), v3(0.0, y + 0.026, z + 0.010), 0.0085, 0.0085, 12, c);
    b.cyl(v3(0.0, y, z + 0.010), v3(-0.026, y, z + 0.010), 0.0085, 0.0085, 12, c);
}

/// Bolt with a turned-down handle on the right.
fn bolt(b: &mut MeshBuilder, y: f32, z0: f32, z1: f32, knob: f32) {
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, y, z0), v3(0.0, y, z1), 0.0085, 0.0085, 14, steel_bright());
    b.cyl(v3(0.0, y, z0 - 0.026), v3(0.0, y, z0), 0.0070, 0.0095, 14, steel());
    let root = z0 + 0.022;
    b.tube(&[v3(-0.008, y, root), v3(-0.026, y - 0.012, root - 0.002), v3(-0.040, y - 0.034, root - 0.006)], 0.0045, 0.0040, 8, steel_bright());
    b.blob(v3(-0.043, y - 0.040, root - 0.007), glam::Vec3::splat(knob), 2.0, Quat::IDENTITY, 12, steel_bright());
}

/// Springfield M1903A4 sniper rifle (muzzle z = 0.80).
pub fn springfield() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (parkerized(), steel_dark(), walnut());
    stock(&mut b, 0.600, w, sd);
    b.loft(&[rz(0.0, 0.050, -0.040, 0.0130, 0.0120, s).p(3.0), rz(0.0, 0.052, -0.020, 0.0165, 0.0160, s).p(3.0), rz(0.0, 0.052, 0.160, 0.0165, 0.0160, s).p(3.0), rz(0.0, 0.053, 0.175, 0.0140, 0.0140, s)], 16, true, true);
    bolt(&mut b, 0.060, -0.050, 0.130, 0.0092);
    b.cyl(v3(0.0, 0.055, 0.170), v3(0.0, 0.055, 0.792), 0.0115, 0.0080, 16, sd);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.053, 0.182, 0.0170, 0.0150, w).p(2.4), rz(0.0, 0.052, 0.590, 0.0150, 0.0140, w).p(2.4)], 16, true, true);
    b.mat(MAT_GUNMETAL);
    for z in [0.440f32, 0.596] {
        b.rbox(v3(0.0, 0.045, z), v3(0.040, 0.050, 0.014), 0.004, s);
    }
    bore(&mut b, 0.055, 0.800, 0.0086, 0.0046, sd);
    scope(&mut b, 0.108, 0.060, sd);
    bow(&mut b, 0.004, 0.072, sd);
    b.rbox(v3(0.0, -0.004, 0.110), v3(0.024, 0.008, 0.090), 0.002, s);
    sling(&mut b, -0.25, 0.44, leather());
    b.finish()
}

/// Mauser Karabiner 98k, with or without a telescopic sight (muzzle z = 0.76).
pub fn kar98(scoped: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, w) = (srgb(0.23, 0.24, 0.26), steel_dark(), laminate());
    stock(&mut b, 0.560, w, sd);
    b.loft(&[rz(0.0, 0.050, -0.040, 0.0130, 0.0120, s).p(3.0), rz(0.0, 0.052, -0.020, 0.0160, 0.0155, s).p(3.0), rz(0.0, 0.052, 0.150, 0.0160, 0.0155, s).p(3.0), rz(0.0, 0.053, 0.165, 0.0140, 0.0140, s)], 16, true, true);
    bolt(&mut b, 0.060, -0.050, 0.120, 0.0098);
    b.cyl(v3(0.0, 0.055, 0.160), v3(0.0, 0.055, 0.752), 0.0115, 0.0078, 16, sd);
    b.mat(MAT_WOOD);
    b.loft(&[rz(0.0, 0.053, 0.215, 0.0165, 0.0145, w).p(2.4), rz(0.0, 0.052, 0.480, 0.0150, 0.0135, w).p(2.4)], 16, true, true);
    // Disc through the butt, the slot of the sling and the two bands
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(-0.0205, -0.030, -0.235), v3(0.0205, -0.030, -0.235), 0.0130, 0.0130, 16, s);
    b.rbox(v3(0.0, 0.045, 0.400), v3(0.038, 0.048, 0.016), 0.004, s);
    b.rbox(v3(0.0, 0.045, 0.552), v3(0.036, 0.046, 0.022), 0.004, s);
    b.cyl(v3(0.0, 0.034, 0.560), v3(0.0, 0.034, 0.640), 0.0045, 0.0040, 10, steel_bright());
    bore(&mut b, 0.055, 0.760, 0.0084, 0.0048, sd);
    // Hooded front sight
    front_sight(&mut b, 0.061, 0.082, 0.735, sd);
    b.loft(&[rz(0.0, 0.078, 0.722, 0.0095, 0.0110, sd), rz(0.0, 0.078, 0.748, 0.0095, 0.0110, sd), rz(0.0, 0.078, 0.748, 0.0080, 0.0095, sd), rz(0.0, 0.078, 0.722, 0.0080, 0.0095, sd), rz(0.0, 0.078, 0.722, 0.0095, 0.0110, sd)], 14, false, false);
    if scoped {
        scope(&mut b, 0.108, 0.060, sd);
    } else {
        notch(&mut b, 0.066, 0.082, 0.186, sd);
    }
    bow(&mut b, 0.004, 0.072, sd);
    b.rbox(v3(0.0, -0.004, 0.110), v3(0.024, 0.008, 0.090), 0.002, s);
    sling(&mut b, -0.23, 0.40, leather());
    b.finish()
}

/// MP40 with its stock open (muzzle z = 0.48).
pub fn mp40() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, bakelite) = (srgb(0.22, 0.23, 0.25), steel_dark(), srgb(0.20, 0.11, 0.075));
    b.cyl(v3(0.0, 0.056, -0.070), v3(0.0, 0.056, 0.200), 0.0190, 0.0190, 20, s);
    b.cyl(v3(0.0, 0.056, -0.082), v3(0.0, 0.056, -0.070), 0.0150, 0.0205, 20, sd);
    for z in [0.020f32, 0.110] {
        b.cyl(v3(0.0, 0.056, z), v3(0.0, 0.056, z + 0.006), 0.0200, 0.0200, 20, sd);
    }
    b.rbox(v3(0.018, 0.064, 0.080), v3(0.004, 0.007, 0.130), 0.001, void());
    b.tube(&[v3(0.018, 0.064, 0.050), v3(0.036, 0.066, 0.050)], 0.0050, 0.0045, 8, sd);
    b.rbox(v3(-0.0185, 0.060, 0.130), v3(0.004, 0.018, 0.050), 0.001, void());
    // Barrel with the hook that rests on the edge of a hatch
    b.cyl(v3(0.0, 0.056, 0.200), v3(0.0, 0.056, 0.226), 0.0165, 0.0125, 18, sd);
    b.cyl(v3(0.0, 0.056, 0.226), v3(0.0, 0.056, 0.472), 0.0090, 0.0085, 16, sd);
    b.rbox(v3(0.0, 0.038, 0.350), v3(0.012, 0.018, 0.220), 0.003, bakelite);
    b.rbox(v3(0.0, 0.026, 0.448), v3(0.010, 0.022, 0.014), 0.002, sd);
    bore(&mut b, 0.056, 0.480, 0.0110, 0.0048, sd);
    front_sight(&mut b, 0.064, 0.094, 0.455, sd);
    notch(&mut b, 0.074, 0.094, -0.020, sd);
    // Lower body, magazine well and the long straight magazine
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.026, 0.040), v3(0.030, 0.034, 0.250), 0.007, bakelite);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.016, 0.176), v3(0.030, 0.062, 0.042), 0.004, s);
    b.rbox(v3(0.0, -0.095, 0.176), v3(0.020, 0.200, 0.030), 0.003, sd);
    for x in [-1.0f32, 1.0] {
        b.rbox(v3(x * 0.0103, -0.100, 0.176), v3(0.0015, 0.170, 0.010), 0.0005, s);
    }
    trigger_guard(&mut b, 0.012, 0.010, 0.078, sd);
    grip(&mut b, 0.014, 0.108, 0.0150, 0.0235, bakelite);
    // Skeleton stock
    b.mat(MAT_GUNMETAL);
    for x in [-1.0f32, 1.0] {
        b.tube(&[v3(x * 0.020, 0.020, -0.058), v3(x * 0.019, 0.012, -0.180), v3(x * 0.016, 0.002, -0.300)], 0.0045, 0.0045, 8, sd);
    }
    b.rbox_rot(v3(0.0, -0.022, -0.306), v3(0.042, 0.100, 0.008), Quat::from_rotation_x(-0.08), 0.003, sd);
    b.finish()
}

/// Shell of a helmet around the skull: `prof` has the height and the share of the width, front
/// and back lips are pulled down by `drop`.
fn dome(b: &mut MeshBuilder, prof: &[(f32, f32)], half: [f32; 2], c: Rgb, shape: impl Fn(glam::Vec3) -> glam::Vec3) {
    let m = b.mark();
    let rings: Vec<Ring> = prof.iter().map(|&(y, s)| ry(0.0, y, 0.004, half[0] * s, half[1] * s, c)).collect();
    b.loft(&rings, 30, false, true);
    b.sculpt(m, |p, _| shape(p));
}

/// American M1 helmet with its net, over the head of the marine.
pub fn helmet_m1() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let c = olive();
    let prof = [(0.150f32, 0.93f32), (0.139, 0.98), (0.139, 1.045), (0.146, 1.050), (0.170, 1.0), (0.215, 0.965), (0.255, 0.87), (0.285, 0.70), (0.304, 0.45), (0.312, 0.20), (0.313, 0.03)];
    dome(&mut b, &prof, [0.132, 0.158], c, |p| {
        let low = smooth(0.200, 0.140, p.y);
        // Short visor in front, straight sides
        v3(p.x, p.y + low * smooth(0.05, 0.14, p.z) * 0.012, p.z + low * smooth(0.06, 0.15, p.z) * 0.016)
    });
    // Net: diagonal cords a little over the shell
    let cord = mul_rgb(c, 0.60);
    for k in 0..14 {
        for s in [-1.0f32, 1.0] {
            let a0 = k as f32 * std::f32::consts::TAU / 14.0;
            let path: Vec<glam::Vec3> = (0..6)
                .map(|i| {
                    let (y, w) = [(0.160f32, 1.025f32), (0.200, 0.992), (0.240, 0.925), (0.272, 0.80), (0.296, 0.58), (0.310, 0.30)][i];
                    let a = a0 + s * i as f32 * 0.13;
                    v3(a.sin() * 0.132 * w * 1.008, y + 0.002, 0.004 + a.cos() * 0.158 * w * 1.008)
                })
                .collect();
            b.tube(&path, 0.0016, 0.0016, 4, cord);
        }
    }
    // Chin strap buckled over the rim at the back
    b.tube(&[v3(-0.128, 0.150, -0.030), v3(-0.080, 0.170, -0.140), v3(0.0, 0.176, -0.160), v3(0.080, 0.170, -0.140), v3(0.128, 0.150, -0.030)], 0.0050, 0.0050, 6, canvas());
    b.finish()
}

/// German M42 helmet: flared skirt over ears and neck.
pub fn helmet_stahl() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let c = srgb(0.27, 0.295, 0.26);
    let prof = [(0.122f32, 0.96f32), (0.112, 1.03), (0.112, 1.115), (0.122, 1.110), (0.152, 1.035), (0.176, 0.995), (0.215, 0.970), (0.255, 0.875), (0.286, 0.70), (0.304, 0.45), (0.312, 0.20), (0.313, 0.03)];
    dome(&mut b, &prof, [0.131, 0.158], c, |p| {
        let low = smooth(0.185, 0.115, p.y);
        let front = smooth(0.030, 0.105, p.z);
        // Cut away over the brow, longer at the nape
        v3(p.x, p.y + low * front * 0.050 - low * smooth(0.0, -0.12, p.z) * 0.012, p.z + low * front * 0.010)
    });
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.126, 0.212, 0.020), v3(s * 0.136, 0.212, 0.020), 0.0060, 0.0050, 10, mul_rgb(c, 0.7));
    }
    b.mat(MAT_CLOTH);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 0.112, 0.120, 0.030), v3(s * 0.082, 0.060, 0.056), v3(s * 0.040, 0.018, 0.070), v3(0.0, 0.010, 0.078)], 0.0050, 0.0050, 6, leather());
    }
    b.finish()
}

/// Webbing of the assault troops: cartridge belt, haversack with an entrenching tool, canteen and
/// the life belt around the waist.
pub fn kit_gi() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let (c, o) = (canvas(), olive());
    for k in 0..10 {
        let a = -2.35 + k as f32 * 0.522;
        let q = Quat::from_rotation_y(a);
        b.rbox_rot(v3(a.sin() * 0.178, 0.060, 0.012 + a.cos() * 0.138), v3(0.074, 0.082, 0.040), q, 0.009, mul_rgb(c, 0.92 + 0.12 * hash2(k, 4)));
    }
    // Haversack, bedroll and shovel on the back
    b.rbox(v3(0.0, 0.330, -0.215), v3(0.270, 0.330, 0.120), 0.030, c);
    b.rbox(v3(0.0, 0.430, -0.285), v3(0.210, 0.110, 0.040), 0.012, mul_rgb(c, 0.86));
    b.cyl(v3(-0.165, 0.520, -0.215), v3(0.165, 0.520, -0.215), 0.062, 0.062, 14, o);
    b.mat(MAT_WOOD);
    b.cyl(v3(0.060, 0.470, -0.290), v3(0.060, 0.140, -0.290), 0.013, 0.013, 8, walnut());
    b.mat(MAT_CLOTH);
    b.rbox(v3(0.060, 0.150, -0.292), v3(0.130, 0.170, 0.026), 0.012, o);
    // Canteen on the right hip, first aid pouch on the left
    b.blob(v3(-0.205, 0.000, -0.060), v3(0.040, 0.085, 0.066), 2.8, Quat::IDENTITY, 14, mul_rgb(c, 0.8));
    b.rbox(v3(0.200, 0.010, -0.050), v3(0.050, 0.080, 0.090), 0.010, c);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 0.095, 0.100, 0.150), v3(s * 0.108, 0.300, 0.172), v3(s * 0.105, 0.440, 0.120), v3(s * 0.100, 0.485, 0.0), v3(s * 0.090, 0.450, -0.140)], 0.0120, 0.0120, 6, c);
    }
    b.finish()
}

/// German field gear: Y-straps, ammunition pouches, gas mask tin, bread bag and mess tin.
pub fn kit_wehrmacht() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let l = leather();
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::TAU / 12.0;
        b.rbox_rot(v3(a.sin() * 0.176, 0.062, 0.010 + a.cos() * 0.138), v3(0.098, 0.044, 0.012), Quat::from_rotation_y(a), 0.003, l);
    }
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let a = s * (0.36 + k as f32 * 0.30);
            b.rbox_rot(v3(a.sin() * 0.190, 0.055, 0.016 + a.cos() * 0.156), v3(0.050, 0.078, 0.038), Quat::from_rotation_y(a), 0.006, l);
        }
        b.tube(&[v3(s * 0.090, 0.080, 0.160), v3(s * 0.110, 0.300, 0.172), v3(s * 0.108, 0.440, 0.120), v3(s * 0.095, 0.485, 0.0), v3(s * 0.050, 0.400, -0.150), v3(0.0, 0.280, -0.170), v3(0.0, 0.080, -0.150)], 0.0100, 0.0100, 6, l);
    }
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.062, 0.158), v3(0.052, 0.042, 0.008), 0.003, srgb(0.50, 0.50, 0.46));
    b.mat(MAT_PAINT);
    b.cyl(v3(0.150, 0.050, -0.165), v3(-0.080, 0.120, -0.205), 0.052, 0.052, 16, srgb(0.27, 0.295, 0.26));
    b.mat(MAT_CLOTH);
    b.rbox(v3(-0.165, -0.010, -0.090), v3(0.075, 0.160, 0.150), 0.016, srgb(0.36, 0.36, 0.27));
    b.mat(MAT_PAINT);
    b.blob(v3(-0.205, 0.020, -0.120), v3(0.034, 0.072, 0.052), 3.0, Quat::IDENTITY, 14, srgb(0.20, 0.21, 0.19));
    b.finish()
}
