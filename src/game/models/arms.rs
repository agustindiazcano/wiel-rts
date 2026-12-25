//! Shotgun, launchers, knife and what they throw. Same axes as `weapons`: grip at the origin,
//! barrel along +Z. The knife and the hand grenade have the closed hand at the origin.

use glam::Quat;

use super::weapons::*;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

fn olive() -> Rgb {
    srgb(0.30, 0.33, 0.21)
}

/// Pump-action shotgun (muzzle z = 0.72).
pub fn shotgun() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, p) = (steel(), steel_dark(), poly());
    b.loft(&[rz(0.0, 0.042, -0.070, 0.017, 0.030, s).p(3.4), rz(0.0, 0.044, -0.050, 0.021, 0.037, s).p(3.4), rz(0.0, 0.044, 0.150, 0.021, 0.037, s).p(3.4), rz(0.0, 0.046, 0.160, 0.018, 0.032, s).p(3.4)], 16, true, true);
    b.rbox(v3(-0.0205, 0.052, 0.080), v3(0.004, 0.022, 0.074), 0.0015, void());
    b.rbox(v3(-0.0215, 0.052, 0.076), v3(0.003, 0.015, 0.060), 0.0012, steel_bright());
    b.rbox(v3(0.0, 0.006, 0.090), v3(0.022, 0.004, 0.080), 0.0015, void());
    // Barrel with a vented rib, over the magazine tube
    b.cyl(v3(0.0, 0.062, 0.150), v3(0.0, 0.062, 0.716), 0.0135, 0.0125, 16, sd);
    b.rbox(v3(0.0, 0.080, 0.435), v3(0.008, 0.004, 0.540), 0.001, sd);
    for k in 0..12 {
        b.bx(v3(0.0, 0.076, 0.185 + k as f32 * 0.045), v3(0.006, 0.008, 0.012), sd);
    }
    b.cyl(v3(0.0, 0.028, 0.150), v3(0.0, 0.028, 0.590), 0.0125, 0.0125, 14, s);
    b.cyl(v3(0.0, 0.028, 0.586), v3(0.0, 0.028, 0.606), 0.0150, 0.0140, 14, sd);
    b.rbox(v3(0.0, 0.045, 0.560), v3(0.020, 0.050, 0.014), 0.003, sd);
    bore(&mut b, 0.062, 0.720, 0.0135, 0.0095, sd);
    b.cyl(v3(0.0, 0.082, 0.700), v3(0.0, 0.089, 0.700), 0.003, 0.003, 8, srgb(0.85, 0.72, 0.36));
    trigger_guard(&mut b, 0.004, 0.012, 0.078, sd);
    grip(&mut b, 0.006, 0.100, 0.0160, 0.0245, p);
    // Ribbed pump
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.030, 0.215, 0.022, 0.024, p).p(3.0), rz(0.0, 0.030, 0.225, 0.026, 0.028, p).p(3.0), rz(0.0, 0.030, 0.385, 0.026, 0.028, p).p(3.0), rz(0.0, 0.030, 0.395, 0.022, 0.024, p).p(3.0)], 16, true, true);
    for k in 0..8 {
        b.rbox(v3(0.0, 0.026, 0.236 + k as f32 * 0.019), v3(0.0535, 0.040, 0.006), 0.0015, mul_rgb(p, 0.6));
    }
    // Stock with a shell carrier
    b.loft(&[rz(0.0, 0.040, -0.066, 0.018, 0.028, p).p(3.4), rz(0.0, 0.032, -0.140, 0.018, 0.030, p).p(3.4), rz(0.0, 0.016, -0.260, 0.020, 0.054, p).p(3.4), rz(0.0, 0.010, -0.300, 0.020, 0.062, p).p(3.4)], 14, true, true);
    b.rbox(v3(0.0, 0.010, -0.308), v3(0.040, 0.128, 0.018), 0.006, srgb(0.10, 0.10, 0.10));
    for k in 0..5 {
        let z = -0.170 - k as f32 * 0.021;
        b.mat(MAT_PLAIN);
        b.cyl(v3(0.024, 0.010, z), v3(0.024, 0.052, z), 0.0088, 0.0088, 10, srgb(0.62, 0.10, 0.08));
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(0.024, -0.004, z), v3(0.024, 0.011, z), 0.0092, 0.0092, 10, srgb(0.72, 0.56, 0.28));
    }
    b.finish()
}

/// Six-shot 40 mm grenade launcher (muzzle z = 0.42).
pub fn launcher() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, p) = (steel(), steel_dark(), poly());
    b.rbox(v3(0.0, 0.050, -0.010), v3(0.040, 0.086, 0.060), 0.008, s);
    b.rbox(v3(0.0, 0.106, 0.090), v3(0.026, 0.016, 0.250), 0.004, s);
    b.rbox(v3(0.0, 0.050, 0.186), v3(0.044, 0.094, 0.026), 0.007, s);
    // Drum with its chambers
    b.loft(&[rz(0.0, 0.040, 0.022, 0.052, 0.052, sd), rz(0.0, 0.040, 0.028, 0.058, 0.058, sd), rz(0.0, 0.040, 0.162, 0.058, 0.058, sd), rz(0.0, 0.040, 0.168, 0.052, 0.052, sd)], 24, true, true);
    for k in 0..6 {
        let a = (k as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
        let c = v3(a.sin() * 0.034, 0.040 + a.cos() * 0.034, 0.0);
        b.cyl(c + v3(0.0, 0.0, 0.166), c + v3(0.0, 0.0, 0.171), 0.0155, 0.0150, 12, srgb(0.62, 0.52, 0.24));
        let e = v3(a.sin() * 0.0565, 0.040 + a.cos() * 0.0565, 0.095);
        b.rbox_rot(e, v3(0.012, 0.006, 0.100), Quat::from_rotation_z(-a), 0.002, s);
    }
    b.cyl(v3(0.0, 0.060, 0.190), v3(0.0, 0.060, 0.414), 0.0265, 0.0265, 20, sd);
    for z in [0.215f32, 0.400] {
        b.cyl(v3(0.0, 0.060, z), v3(0.0, 0.060, z + 0.012), 0.0295, 0.0295, 20, s);
    }
    bore(&mut b, 0.060, 0.420, 0.0280, 0.0205, sd);
    trigger_guard(&mut b, 0.004, 0.006, 0.022, sd);
    grip(&mut b, 0.008, 0.102, 0.0160, 0.0245, p);
    // Front grip and folding stock
    b.mat(MAT_PLAIN);
    b.loft(&[ry(0.0, 0.036, 0.285, 0.016, 0.020, p).p(2.6), ry(0.0, -0.010, 0.283, 0.016, 0.018, p).p(2.6), ry(0.0, -0.066, 0.276, 0.015, 0.017, p).p(2.6)], 12, true, true);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.072, -0.036), v3(0.0, 0.056, -0.240), 0.0125, 0.0125, 12, sd);
    b.tube(&[v3(0.0, 0.030, -0.036), v3(0.0, 0.000, -0.140), v3(0.0, -0.016, -0.236)], 0.0065, 0.0065, 8, sd);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.020, -0.250), v3(0.040, 0.126, 0.022), 0.007, p);
    rail(&mut b, 0.112, -0.030, 0.200, sd);
    red_dot(&mut b, 0.117, 0.050);
    b.finish()
}

/// Shoulder-fired missile launcher (muzzle z = 0.56). The tube rests on the shoulder.
pub fn missile_launcher() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (sd, p, o) = (steel_dark(), poly(), olive());
    let y = 0.150;
    let r = |z: f32, r: f32, c: Rgb| rz(0.0, y, z, r, r, c);
    b.loft(
        &[r(-0.520, 0.046, void()), r(-0.560, 0.046, sd), r(-0.560, 0.066, sd), r(-0.520, 0.068, sd), r(-0.490, 0.054, o), r(0.480, 0.054, o), r(0.500, 0.064, sd), r(0.560, 0.064, sd), r(0.560, 0.046, sd), r(0.500, 0.044, void())],
        24,
        true,
        true,
    );
    b.cyl(v3(0.0, y, -0.300), v3(0.0, y, -0.270), 0.0552, 0.0552, 24, srgb(0.80, 0.66, 0.18));
    b.mat(MAT_GUNMETAL);
    for z in [-0.200f32, 0.100, 0.340] {
        b.cyl(v3(0.0, y, z), v3(0.0, y, z + 0.018), 0.0575, 0.0575, 24, sd);
    }
    // Trigger housing, two grips, shoulder pad
    b.rbox(v3(0.0, 0.066, 0.090), v3(0.040, 0.066, 0.250), 0.008, sd);
    trigger_guard(&mut b, 0.034, 0.010, 0.078, sd);
    grip(&mut b, 0.036, 0.130, 0.0160, 0.0245, p);
    b.mat(MAT_PLAIN);
    b.loft(&[ry(0.0, 0.050, 0.190, 0.017, 0.021, p).p(2.6), ry(0.0, 0.000, 0.190, 0.016, 0.018, p).p(2.6), ry(0.0, -0.050, 0.186, 0.015, 0.017, p).p(2.6)], 12, true, true);
    b.rbox(v3(0.0, 0.086, -0.150), v3(0.080, 0.026, 0.120), 0.010, srgb(0.12, 0.12, 0.12));
    // Seeker optic on the left side, and the sight above
    b.mat(MAT_PAINT);
    b.rbox(v3(0.088, 0.170, 0.110), v3(0.062, 0.084, 0.160), 0.010, o);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.088, 0.176, 0.186), v3(0.088, 0.176, 0.204), 0.026, 0.028, 18, sd);
    b.cyl(v3(0.088, 0.176, 0.204), v3(0.088, 0.176, 0.206), 0.022, 0.022, 18, srgb(0.16, 0.22, 0.34));
    b.cyl(v3(0.088, 0.176, 0.036), v3(0.088, 0.176, 0.010), 0.018, 0.020, 14, p);
    rail(&mut b, y + 0.056, -0.010, 0.160, sd);
    red_dot(&mut b, y + 0.061, 0.070);
    b.finish()
}

/// Six-shot magnum revolver (muzzle z = 0.21).
pub fn revolver() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, sb) = (steel(), steel_dark(), steel_bright());
    // Frame: a bridge over the cylinder, the post behind it and the bottom strap
    b.rbox(v3(0.0, 0.061, 0.038), v3(0.018, 0.010, 0.106), 0.002, s);
    b.rbox(v3(0.0, 0.034, -0.012), v3(0.024, 0.056, 0.024), 0.004, s);
    b.rbox(v3(0.0, 0.004, 0.036), v3(0.022, 0.012, 0.104), 0.003, s);
    b.rbox(v3(0.0, 0.032, 0.080), v3(0.022, 0.060, 0.014), 0.003, s);
    // Fluted cylinder with the rims of its rounds
    b.cyl(v3(0.0, 0.033, 0.006), v3(0.0, 0.033, 0.066), 0.0225, 0.0225, 24, sb);
    for k in 0..6 {
        let a = (k as f32 + 0.5) / 6.0 * std::f32::consts::TAU;
        b.rbox_rot(v3(a.sin() * 0.0222, 0.033 + a.cos() * 0.0222, 0.046), v3(0.0075, 0.0030, 0.040), Quat::from_rotation_z(-a), 0.001, sd);
        let a = k as f32 / 6.0 * std::f32::consts::TAU;
        let c = v3(a.sin() * 0.0145, 0.033 + a.cos() * 0.0145, 0.0);
        b.cyl(c + v3(0.0, 0.0, 0.002), c + v3(0.0, 0.0, 0.007), 0.0062, 0.0062, 10, srgb(0.72, 0.56, 0.28));
    }
    // Heavy barrel with a full underlug and a rib
    b.cyl(v3(0.0, 0.048, 0.084), v3(0.0, 0.048, 0.206), 0.0105, 0.0100, 16, s);
    b.loft(&[rz(0.0, 0.030, 0.084, 0.0080, 0.0095, s).p(3.0), rz(0.0, 0.030, 0.190, 0.0080, 0.0095, s).p(3.0), rz(0.0, 0.034, 0.202, 0.0060, 0.0060, s).p(3.0)], 12, true, true);
    b.rbox(v3(0.0, 0.0605, 0.144), v3(0.0080, 0.006, 0.120), 0.001, sd);
    bore(&mut b, 0.048, 0.210, 0.0100, 0.0058, sd);
    // Sights and hammer
    b.rbox(v3(0.0, 0.067, 0.194), v3(0.003, 0.010, 0.016), 0.001, srgb(0.80, 0.22, 0.10));
    for x in [-0.006f32, 0.006] {
        b.rbox(v3(x, 0.069, -0.010), v3(0.006, 0.007, 0.010), 0.001, sd);
    }
    b.rbox_rot(v3(0.0, 0.054, -0.030), v3(0.007, 0.028, 0.010), Quat::from_rotation_x(-0.55), 0.002, sd);
    b.rbox_rot(v3(0.0, 0.064, -0.041), v3(0.009, 0.005, 0.014), Quat::from_rotation_x(-0.25), 0.001, sd);
    trigger_guard(&mut b, 0.000, 0.008, 0.066, s);
    grip(&mut b, 0.012, 0.104, 0.0145, 0.0235, srgb(0.36, 0.19, 0.10));
    b.finish()
}

/// Bolt-action sniper rifle with a telescopic sight (muzzle z = 0.86).
pub fn sniper() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd, sb, p) = (steel(), steel_dark(), steel_bright(), poly());
    let stock = srgb(0.34, 0.35, 0.25);
    // Receiver, bolt and its handle on the right side
    b.loft(&[rz(0.0, 0.055, -0.090, 0.016, 0.018, s), rz(0.0, 0.055, -0.080, 0.019, 0.021, s), rz(0.0, 0.055, 0.170, 0.019, 0.021, s), rz(0.0, 0.055, 0.180, 0.016, 0.018, s)], 18, true, true);
    b.rbox(v3(-0.0170, 0.060, 0.075), v3(0.006, 0.018, 0.080), 0.0015, void());
    b.rbox(v3(-0.0185, 0.060, 0.070), v3(0.004, 0.012, 0.066), 0.0015, sb);
    b.cyl(v3(0.0, 0.058, -0.116), v3(0.0, 0.058, -0.086), 0.0125, 0.0140, 14, sb);
    b.tube(&[v3(-0.014, 0.056, -0.062), v3(-0.036, 0.046, -0.064), v3(-0.052, 0.026, -0.068)], 0.0052, 0.0046, 8, sb);
    b.blob(v3(-0.055, 0.022, -0.069), v3(0.0105, 0.0105, 0.0105), 2.0, Quat::IDENTITY, 12, sd);
    // Fluted heavy barrel and muzzle brake
    b.cyl(v3(0.0, 0.055, 0.170), v3(0.0, 0.055, 0.790), 0.0140, 0.0105, 16, sd);
    b.rbox(v3(0.0, 0.055, 0.820), v3(0.036, 0.028, 0.066), 0.005, sd);
    for z in [0.806f32, 0.828] {
        b.rbox(v3(0.0, 0.055, z), v3(0.0372, 0.016, 0.010), 0.001, void());
    }
    bore(&mut b, 0.055, 0.860, 0.0130, 0.0062, sd);
    // Stock: forend, chassis, cheek rest and butt
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.026, -0.070, 0.019, 0.024, stock).p(3.2), rz(0.0, 0.022, 0.060, 0.022, 0.026, stock).p(3.2), rz(0.0, 0.026, 0.200, 0.024, 0.024, stock).p(3.2), rz(0.0, 0.030, 0.430, 0.021, 0.019, stock).p(3.2), rz(0.0, 0.032, 0.445, 0.017, 0.015, stock).p(3.2)], 16, true, true);
    b.loft(&[rz(0.0, 0.034, -0.060, 0.017, 0.022, stock).p(3.2), rz(0.0, 0.030, -0.140, 0.016, 0.022, stock).p(3.2), rz(0.0, 0.016, -0.250, 0.019, 0.050, stock).p(3.2), rz(0.0, 0.010, -0.330, 0.020, 0.062, stock).p(3.2)], 16, true, true);
    b.rbox(v3(0.0, 0.072, -0.235), v3(0.030, 0.026, 0.120), 0.009, mul_rgb(stock, 0.8));
    b.rbox(v3(0.0, 0.010, -0.340), v3(0.040, 0.128, 0.022), 0.007, srgb(0.10, 0.10, 0.10));
    grip(&mut b, 0.006, 0.100, 0.0160, 0.0245, p);
    trigger_guard(&mut b, 0.000, 0.010, 0.070, sd);
    curved_mag(&mut b, v3(0.0, 0.002, 0.105), 0.075, 0.0125, 0.0300, 0.05, sd);
    // Folded bipod under the forend
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.006, 0.415), v3(0.034, 0.014, 0.024), 0.003, sd);
    for x in [-0.015f32, 0.015] {
        b.tube(&[v3(x, 0.002, 0.412), v3(x * 1.1, -0.006, 0.300), v3(x * 1.1, -0.004, 0.250)], 0.0050, 0.0042, 8, sd);
    }
    // Telescopic sight on its rings
    let y = 0.118;
    rail(&mut b, 0.079, -0.060, 0.160, sd);
    for z in [-0.010f32, 0.105] {
        b.rbox(v3(0.0, 0.094, z), v3(0.022, 0.022, 0.018), 0.003, sd);
        b.cyl(v3(0.0, y, z - 0.009), v3(0.0, y, z + 0.009), 0.0185, 0.0185, 20, sd);
    }
    let r = |z: f32, r: f32| rz(0.0, y, z, r, r, p);
    b.loft(&[r(-0.115, 0.0190), r(-0.112, 0.0215), r(-0.065, 0.0215), r(-0.040, 0.0150), r(0.150, 0.0150), r(0.190, 0.0265), r(0.258, 0.0275), r(0.262, 0.0250)], 24, true, true);
    b.cyl(v3(0.0, y, 0.262), v3(0.0, y, 0.2635), 0.0235, 0.0235, 24, srgb(0.16, 0.22, 0.36));
    b.cyl(v3(0.0, y, -0.1165), v3(0.0, y, -0.115), 0.0165, 0.0165, 20, srgb(0.10, 0.14, 0.20));
    b.cyl(v3(0.0, y, 0.048), v3(0.0, y + 0.034, 0.048), 0.0110, 0.0110, 14, sd);
    b.cyl(v3(0.0, y, 0.048), v3(-0.034, y, 0.048), 0.0110, 0.0110, 14, sd);
    b.finish()
}

/// Combat knife: blade along +Z, out of the closed hand.
pub fn knife() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let p = poly();
    b.loft(&[rz(0.0, 0.0, -0.066, 0.010, 0.014, p), rz(0.0, 0.0, -0.058, 0.012, 0.017, p), rz(0.0, 0.0, 0.000, 0.010, 0.014, p), rz(0.0, 0.0, 0.046, 0.012, 0.016, p)], 12, true, true);
    b.mat(MAT_GUNMETAL);
    let (s, edge) = (steel(), steel_bright());
    b.rbox(v3(0.0, 0.0, 0.052), v3(0.014, 0.064, 0.009), 0.002, steel_dark());
    b.loft(&[rz(0.0, 0.0, 0.054, 0.0026, 0.016, s).p(1.4), rz(0.0, 0.0, 0.170, 0.0024, 0.017, edge).p(1.4), rz(0.0, 0.004, 0.215, 0.0018, 0.010, edge).p(1.4), rz(0.0, 0.009, 0.242, 0.0006, 0.001, edge).p(1.4)], 12, true, true);
    b.finish()
}

/// Fragmentation hand grenade.
pub fn grenade() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let o = olive();
    b.blob(v3(0.0, 0.0, 0.0), v3(0.034, 0.034, 0.041), 2.2, Quat::IDENTITY, 18, o);
    b.cyl(v3(0.0, 0.0, -0.006), v3(0.0, 0.0, 0.006), 0.0350, 0.0350, 18, srgb(0.80, 0.66, 0.18));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.0, 0.036), v3(0.0, 0.0, 0.062), 0.012, 0.010, 12, steel_dark());
    b.tube(&[v3(0.0, 0.004, 0.064), v3(0.0, 0.026, 0.058), v3(0.0, 0.040, 0.030), v3(0.0, 0.041, -0.022)], 0.0045, 0.0040, 8, steel());
    b.tube(&[v3(0.010, 0.0, 0.054), v3(0.026, 0.008, 0.054), v3(0.036, 0.0, 0.054), v3(0.026, -0.010, 0.054), v3(0.012, -0.002, 0.054)], 0.0016, 0.0016, 6, steel_bright());
    b.finish()
}

/// Fuse, safety lever along the body and pull ring; `z` = top of the body, `r` = its radius.
fn fuse(b: &mut MeshBuilder, z: f32, r: f32) {
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.0, z - 0.002), v3(0.0, 0.0, z + 0.010), 0.0125, 0.0115, 12, steel_dark());
    b.rbox(v3(0.0, 0.002, z + 0.016), v3(0.016, 0.018, 0.014), 0.0025, steel());
    b.rbox(v3(0.0, 0.5 * r + 0.006, z + 0.0225), v3(0.0130, r + 0.010, 0.0028), 0.001, steel());
    b.rbox_rot(v3(0.0, r + 0.0075, z - 0.022), v3(0.0130, 0.0024, 0.086), Quat::from_rotation_x(-0.03), 0.001, steel());
    let ring: Vec<_> = (0..=14).map(|k| (k as f32 / 14.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| v3(-0.021 + 0.012 * c, -0.004 + 0.003 * s, z + 0.014 + 0.012 * s)).collect();
    b.tube(&ring, 0.0014, 0.0014, 6, steel_bright());
}

/// Smoke grenade: a can with its emission holes at both ends and a band of color.
pub fn smoke_grenade() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (body, band) = (srgb(0.36, 0.40, 0.34), srgb(0.78, 0.80, 0.76));
    let r = |z: f32, r: f32, c: Rgb| rz(0.0, 0.0, z, r, r, c);
    b.loft(&[r(-0.070, 0.0270, body), r(-0.069, 0.0300, body), r(-0.066, 0.0300, body), r(-0.064, 0.0285, body), r(0.040, 0.0285, body), r(0.042, 0.0300, body), r(0.046, 0.0300, body), r(0.048, 0.0260, body)], 20, true, true);
    b.cyl(v3(0.0, 0.0, 0.006), v3(0.0, 0.0, 0.022), 0.0291, 0.0291, 20, band);
    for k in 0..4 {
        let q = Quat::from_rotation_z((k as f32 + 0.5) * std::f32::consts::FRAC_PI_2);
        b.cyl(q * v3(0.0, 0.0185, 0.0475), q * v3(0.0, 0.0185, 0.0488), 0.0032, 0.0032, 8, void());
    }
    b.cyl(v3(0.0, 0.0, -0.0708), v3(0.0, 0.0, -0.0690), 0.0060, 0.0060, 10, void());
    fuse(&mut b, 0.048, 0.0285);
    b.finish()
}

/// Stun grenade: a perforated steel tube between two hexagonal caps.
pub fn stun_grenade() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (s, sd) = (steel(), steel_dark());
    b.cyl(v3(0.0, 0.0, -0.058), v3(0.0, 0.0, 0.040), 0.0170, 0.0170, 18, mul_rgb(sd, 0.6));
    b.cyl(v3(0.0, 0.0, -0.058), v3(0.0, 0.0, 0.040), 0.0212, 0.0212, 18, sd);
    for z in [-0.0600, 0.0420] {
        b.cyl(v3(0.0, 0.0, z - 0.008), v3(0.0, 0.0, z + 0.008), 0.0262, 0.0262, 6, s);
    }
    for k in 0..6 {
        for row in 0..3 {
            let a = (k as f32 + 0.5 * (row % 2) as f32) * std::f32::consts::TAU / 6.0;
            let out = v3(a.cos(), a.sin(), 0.0);
            let at = out * 0.0208 + v3(0.0, 0.0, -0.036 + row as f32 * 0.027);
            b.cyl(at, at + out * 0.0008, 0.0062, 0.0062, 10, void());
        }
    }
    fuse(&mut b, 0.050, 0.0212);
    b.finish()
}

/// Missile in flight, nose at +Z.
pub fn missile() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (o, sd) = (olive(), steel_dark());
    let r = |z: f32, r: f32, c: Rgb| rz(0.0, 0.0, z, r, r, c);
    b.loft(&[r(-0.28, 0.030, sd), r(-0.26, 0.036, o), r(0.16, 0.036, o), r(0.24, 0.026, sd), r(0.29, 0.004, sd)], 16, true, true);
    b.cyl(v3(0.0, 0.0, 0.080), v3(0.0, 0.0, 0.110), 0.0372, 0.0372, 16, srgb(0.80, 0.66, 0.18));
    b.mat(MAT_GUNMETAL);
    for k in 0..4 {
        let q = Quat::from_rotation_z((k as f32 + 0.5) * std::f32::consts::FRAC_PI_2);
        b.rbox_rot(q * v3(0.0, 0.066, -0.215), v3(0.005, 0.070, 0.090), q, 0.0015, sd);
        b.rbox_rot(q * v3(0.0, 0.050, 0.030), v3(0.004, 0.036, 0.050), q, 0.0015, sd);
    }
    b.mat(MAT_GLOW);
    b.cyl(v3(0.0, 0.0, -0.281), v3(0.0, 0.0, -0.300), 0.026, 0.012, 12, [1.0, 0.55, 0.18]);
    b.finish()
}
