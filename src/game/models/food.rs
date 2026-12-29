//! Food and the bandage: what lies on tables and in backpacks, in its real size.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

const TIN: Rgb = [0.52, 0.52, 0.50];

/// Turned shape around Y: (height, radius, color) from the bottom up.
fn turned(b: &mut MeshBuilder, rings: &[(f32, f32, Rgb)], segs: usize, bottom: bool, top: bool) {
    let rings: Vec<_> = rings.iter().map(|&(y, r, c)| ry(0.0, y, 0.0, r, r, c)).collect();
    b.loft(&rings, segs, bottom, top);
}

pub fn tin_can() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    let (red, cream) = (srgb(0.68, 0.16, 0.12), srgb(0.92, 0.86, 0.70));
    turned(&mut b, &[(0.0, 0.0355, TIN), (0.003, 0.0375, TIN), (0.008, 0.0375, TIN), (0.010, 0.0362, TIN)], 16, true, false);
    turned(&mut b, &[(0.100, 0.0362, TIN), (0.102, 0.0375, TIN), (0.107, 0.0375, TIN), (0.110, 0.0360, TIN), (0.110, 0.0335, TIN), (0.106, 0.0330, TIN)], 16, false, true);
    b.mat(MAT_PLAIN);
    turned(&mut b, &[(0.010, 0.0365, red), (0.034, 0.0365, red)], 16, false, false);
    turned(&mut b, &[(0.034, 0.0365, cream), (0.074, 0.0365, cream)], 16, false, false);
    turned(&mut b, &[(0.074, 0.0365, red), (0.100, 0.0365, red)], 16, false, false);
    // Ring to open it
    b.mat(MAT_GUNMETAL);
    let ring: Vec<Vec3> = (0..=8).map(|k| k as f32 / 8.0 * TAU).map(|a| v3(a.cos() * 0.010, 0.109, 0.012 + a.sin() * 0.012)).collect();
    b.tube(&ring, 0.0016, 0.0016, 5, mul_rgb(TIN, 1.2));
    b.finish_grounded()
}

pub fn water_bottle() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let (water, label, cap) = (srgb(0.62, 0.78, 0.86), srgb(0.14, 0.38, 0.68), srgb(0.88, 0.90, 0.92));
    turned(
        &mut b,
        &[
            (0.0, 0.026, water), (0.006, 0.032, water), (0.040, 0.0325, water), (0.046, 0.0305, water), (0.052, 0.0325, water), (0.066, 0.0325, water),
            (0.138, 0.0325, water), (0.144, 0.0305, water), (0.150, 0.0325, water), (0.164, 0.031, water), (0.186, 0.018, water), (0.196, 0.0125, water), (0.204, 0.0125, water),
        ],
        14,
        true,
        false,
    );
    b.mat(MAT_PLAIN);
    turned(&mut b, &[(0.068, 0.0332, label), (0.092, 0.0332, label)], 14, false, false);
    turned(&mut b, &[(0.092, 0.0332, cap), (0.112, 0.0332, cap)], 14, false, false);
    turned(&mut b, &[(0.112, 0.0332, label), (0.136, 0.0332, label)], 14, false, false);
    turned(&mut b, &[(0.201, 0.0155, label), (0.218, 0.0150, label), (0.220, 0.0135, label)], 14, true, true);
    b.finish_grounded()
}

/// Loaf with three cuts across the crust.
pub fn bread() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let (crust, crumb) = (srgb(0.66, 0.40, 0.18), srgb(0.90, 0.76, 0.52));
    let (rows, cols) = (19usize, 14usize);
    let skin: Vec<Vec<Vec3>> = (0..rows)
        .map(|i| {
            let t = i as f32 / (rows - 1) as f32 * 2.0 - 1.0;
            let round = (1.0 - t.abs().powf(3.2)).max(0.0).sqrt();
            (0..cols)
                .map(|j| {
                    let a = j as f32 / cols as f32 * TAU;
                    let up = a.sin();
                    // Flat below, where it lay in the oven
                    let y = if up < 0.0 { up * 0.030 } else { up * 0.062 };
                    let cut = (0..3).map(|k| (-((t - (k as f32 - 1.0) * 0.48 - a.cos() * 0.10) / 0.045).powi(2)).exp()).sum::<f32>() * up.max(0.0);
                    v3(t * 0.13, 0.030 + y * round - cut * 0.009, a.cos() * 0.055 * round)
                })
                .collect()
        })
        .collect();
    let mark = b.mark();
    b.skin(&skin, true, true, crust);
    b.paint(mark, |p, _, c| {
        let t = p.x / 0.13;
        let cut = (0..3).map(|k| (-((t - (k as f32 - 1.0) * 0.48 - p.z / 0.055 * 0.10) / 0.055).powi(2)).exp()).sum::<f32>();
        let toasted = lerp_rgb(mul_rgb(c, 0.75), mul_rgb(c, 1.15), fbm3(p * 60.0, 3));
        if p.y > 0.055 { lerp_rgb(toasted, crumb, (cut * 1.1).min(1.0)) } else { toasted }
    });
    b.finish_grounded()
}

pub fn apple() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    let c = srgb(0.80, 0.16, 0.12);
    let shape: Vec<(f32, f32, Rgb)> = (0..=9)
        .map(|k| {
            let a = k as f32 / 9.0 * PI;
            // Wide shoulders, and a hollow at both ends
            let r = a.sin() * 0.040 * (1.0 + 0.10 * -a.cos());
            let y = 0.031 - a.cos() * 0.036 - 0.011 * (1.0 - a.sin()).powi(3) * -a.cos();
            (y, r.max(0.0006), mul_rgb(c, 0.86 + 0.16 * a.sin()))
        })
        .collect();
    turned(&mut b, &shape, 14, false, false);
    b.mat(MAT_BARK);
    b.tube(&[v3(0.0, 0.052, 0.0), v3(0.001, 0.064, 0.001), v3(0.005, 0.074, 0.002)], 0.0016, 0.0022, 5, srgb(0.34, 0.22, 0.12));
    b.finish_grounded()
}

/// Three bananas that hang from one stalk, lying on their side.
pub fn bananas() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let (yellow, tip) = (srgb(0.94, 0.78, 0.20), srgb(0.28, 0.20, 0.10));
    for k in 0..3 {
        let side = k as f32 - 1.0;
        let q = Quat::from_rotation_y(side * 0.24);
        let at = |t: f32| {
            let a = 0.35 + t * 1.75;
            v3(-0.088, 0.0207 + side.abs() * 0.001 + 0.004 * side, -0.020) + q * v3(0.098 * (1.0 - a.cos()) * 1.12, 0.0, 0.080 * a.sin() - 0.045 + side * 0.012)
        };
        let n = 8;
        let path: Vec<Vec3> = (0..=n).map(|i| at(i as f32 / n as f32)).collect();
        let mark = b.mark();
        b.tube_c(&path.iter().enumerate().map(|(i, &p)| {
            let t = i as f32 / n as f32;
            let r = if t < 0.12 { 0.0065 } else { 0.0175 * (1.0 - ((t - 0.55) / 0.62).powi(4)).max(0.12) };
            (p, r, if t > 0.96 || t < 0.05 { tip } else { yellow })
        }).collect::<Vec<_>>(), 7, true);
        b.paint(mark, |p, _, c| mul_rgb(c, if fbm3(p * 140.0, 2) > 0.66 { 0.62 } else { 1.0 }));
    }
    b.finish_grounded()
}

/// Sealed pouch of a field ration, with its label.
pub fn field_ration() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let (bag, dark) = (srgb(0.52, 0.45, 0.32), srgb(0.20, 0.17, 0.12));
    let n = 9usize;
    for up in [1.0f32, -1.0] {
        let rows: Vec<Vec<Vec3>> = (0..n)
            .map(|i| {
                let v = i as f32 / (n - 1) as f32 * 2.0 - 1.0;
                (0..n)
                    .map(|j| {
                        let u = j as f32 / (n - 1) as f32 * 2.0 - 1.0;
                        let full = ((1.0 - u.powi(6)) * (1.0 - v.powi(6))).max(0.0);
                        let crease = 0.0028 * fbm3(v3(u * 4.0, up, v * 4.0), 3) * full;
                        v3(u * 0.090, 0.0245 + up * (0.0225 * full.sqrt() - crease), v * 0.062)
                    })
                    .collect()
            })
            .collect();
        b.skin(&rows, false, up > 0.0, bag);
    }
    // Flat seams at both ends
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.096, 0.0245, 0.0), v3(0.017, 0.0024, 0.124), mul_rgb(bag, 0.85));
    }
    b.bx(v3(-0.005, 0.0468, 0.0), v3(0.090, 0.0020, 0.060), srgb(0.80, 0.76, 0.64));
    for k in 0..3 {
        b.bx(v3(-0.012 + k as f32 * 0.004, 0.0480, -0.017 + k as f32 * 0.016), v3([0.062, 0.050, 0.040][k], 0.0012, [0.010, 0.005, 0.005][k]), dark);
    }
    b.finish_grounded()
}

/// Roll of gauze with its loose end and a pin.
pub fn bandage() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let white = srgb(0.92, 0.90, 0.84);
    let (r, back) = (0.030, -0.016);
    // Round seen from the side, with a spiral on both ends
    b.cyl(v3(-0.040, r, back), v3(0.040, r, back), r, r, 16, white);
    for s in [-1.0f32, 1.0] {
        let turns: Vec<Vec3> = (0..=13).map(|k| k as f32 / 13.0).map(|t| v3(s * 0.0400, r + (t * TAU * 1.7).sin() * (0.005 + t * 0.022), back + (t * TAU * 1.7).cos() * (0.005 + t * 0.022))).collect();
        b.tube(&turns, 0.0011, 0.0011, 3, mul_rgb(white, 0.62));
    }
    let end: Vec<Vec<Vec3>> = [(0.056, 0.016), (0.034, 0.0305), (0.012, 0.038), (0.0018, 0.050), (0.0016, 0.062)].iter().map(|&(y, z)| vec![v3(-0.0395, y, z + back), v3(0.0395, y, z + back)]).collect();
    b.skin(&end, false, false, white);
    b.skin(&end, false, true, white);
    b.mat(MAT_GUNMETAL);
    b.bx(v3(0.0, 0.0605, back), v3(0.024, 0.0018, 0.007), TIN);
    b.finish_grounded()
}
