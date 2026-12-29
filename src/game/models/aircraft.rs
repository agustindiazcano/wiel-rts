//! Aircraft fittings and glazing. Dimensions are in the parent model's local frame.
use glam::{Quat, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::lettering;

pub fn number(b: &mut MeshBuilder, side: f32, p: Vec3, id: &str, size: f32, ink: Rgb) {
    b.mat(MAT_PLAIN);
    lettering::text(b, id, p, -side * Vec3::Z, Vec3::Y, size, ink);
}

/// Convex windscreens lofted above the cockpit sill, with matching frame hoops.
pub fn windshield(b: &mut MeshBuilder, stations: &[(f32, f32, f32, f32)], trim: Rgb) {
    let glass = srgb(0.095, 0.17, 0.205);
    let ring = |(z, y, w, h), pad: f32| rz(0.0, y, z, w + pad, h + pad, glass).p(3.0);
    b.mat(MAT_GUNMETAL);
    for pair in stations.windows(2) {
        b.loft(&[ring(pair[0], 0.0), ring(pair[1], 0.0)], 24, false, false);
    }
    b.mat(MAT_PLAIN);
    for (i, &(z, y, w, h)) in stations.iter().enumerate() {
        if i == 0 || i == 2 || i == stations.len() - 1 {
            let section = |dz| rz(0.0, y, z + dz, w + 0.025, h + 0.024, trim).p(3.0);
            b.loft(&[section(-0.035), section(0.035)], 24, i == 0, i == stations.len() - 1);
        }
    }
    for pair in stations[2..].windows(2) {
        let rail = |(z, y, w, h), x: f32| v3(w * x, y + h * (1.0 - x.abs().powi(3)).cbrt(), z);
        for t in [-0.87, 0.0, 0.87] {
            b.cyl(rail(pair[0], t), rail(pair[1], t), 0.043, 0.04, 6, trim);
        }
    }
}

pub fn hub(b: &mut MeshBuilder, p: Vec3, s: f32, r: f32) {
    let axis = Vec3::X * s;
    let rim = srgb(0.39, 0.4, 0.38);
    b.mat(MAT_GUNMETAL);
    b.cyl(p, p + axis * 0.03, r * 0.62, r * 0.57, 14, rim);
    b.cyl(p + axis * 0.03, p + axis * 0.058, r * 0.28, r * 0.2, 10, srgb(0.21, 0.23, 0.22));
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::TAU / 6.0;
        let off = v3(0.0, a.cos(), a.sin()) * (r * 0.42);
        b.cyl(p + off + axis * 0.027, p + off + axis * 0.038, r * 0.071, r * 0.07, 5, srgb(0.12, 0.12, 0.13));
    }
    b.mat(MAT_PLAIN);
}

pub fn hawk(b: &mut MeshBuilder, hull: Rgb, dark: Rgb) {
    let rubber = srgb(0.085, 0.091, 0.082);
    let alloy = srgb(0.52, 0.53, 0.48);
    let web = srgb(0.33, 0.32, 0.23);
    windshield(
        b,
        &[
            (2.49, 2.42, 1.47, 0.99),
            (2.92, 2.43, 1.525, 0.99),
            (3.95, 2.38, 1.46, 0.90),
            (4.48, 2.23, 1.35, 0.73),
            (5.04, 2.02, 1.13, 0.45),
            (5.28, 1.90, 0.95, 0.15),
        ],
        dark,
    );
    // Radar chin and belly aerial.
    b.blob(v3(0.0, 1.22, 5.92), v3(0.56, 0.43, 0.58), 2.6, Quat::IDENTITY, 14, dark);
    b.cyl(v3(0.0, 0.6, 3.6), v3(0.0, 0.13, 3.28), 0.067, 0.022, 6, rubber);
    for s in [-1.0, 1.0] {
        let p = |x: f32, y, z| v3(s * x, y, z);
        // Door surround, handholds and access step brackets.
        b.bx(p(1.53, 2.15, 2.58), v3(0.08, 2.04, 0.125), dark);
        b.tube(
            &[p(1.51, 2.55, 2.20), p(1.66, 2.46, 2.20), p(1.66, 1.72, 2.20), p(1.51, 1.65, 2.20)],
            0.030,
            0.030,
            6,
            alloy,
        );
        b.bx(p(1.67, 1.89, -2.51), v3(0.065, 0.06, 0.31), rubber);
        for z in [-1.2, 0.92] {
            b.cyl(p(1.45, 0.80, z), p(1.81, 0.51, z), 0.041, 0.04, 6, dark);
        }
        // Side-facing canvas seats on a central tubular frame.
        for z in [-2.40, -1.35, -0.30, 0.75, 1.8] {
            b.bx(p(0.4, 1.41, z), v3(0.62, 0.11, 0.76), web);
            b.bx(p(0.15, 1.87, z), v3(0.09, 0.92, 0.77), web);
            for dz in [-0.27, 0.27] {
                b.bx_rot(p(0.211, 1.95, z + dz), v3(0.027, 0.8, 0.045), Quat::from_rotation_x(dz * 0.52), rubber);
            }
            b.cyl(p(0.42, 0.97, z), p(0.42, 1.42, z), 0.03, 0.03, 5, dark);
        }
        b.cyl(p(0.14, 2.34, -2.94), p(0.14, 2.34, 2.26), 0.042, 0.042, 7, dark);
        // Intake rim and filter bars, exhaust shroud.
        let inlet = p(0.78, 3.66, 1.55);
        b.cyl(inlet - Vec3::Z * 0.065, inlet, 0.42, 0.41, 16, dark);
        b.cyl(inlet, inlet + Vec3::Z * 0.012, 0.347, 0.34, 16, rubber);
        for k in -2..=2 {
            let x = k as f32 * 0.12;
            let d = (0.34_f32.powi(2) - x * x).sqrt();
            b.bx(inlet + v3(x, 0.0, 0.021), v3(0.023, d * 2.0, 0.024), hull);
        }
        b.cyl(p(0.92, 3.62, -2.84), p(1.19, 3.73, -3.48), 0.40, 0.39, 16, dark);
        b.cyl(p(1.22, 1.60, 2.68), p(1.88, 0.45, 2.35), 0.072, 0.065, 8, alloy);
        b.cyl(p(1.22, 0.80, 1.28), p(1.88, 0.45, 2.35), 0.060, 0.044, 8, dark);
        hub(b, p(2.041, 0.42, 2.35), s, 0.42);
        number(b, s, p(1.662, 1.41, -3.10), "42", 0.31, alloy);
        b.tube(&[p(1.19, 1.51, 4.15), p(1.32, 1.55, 4.95), p(1.32, 1.55, 5.42)], 0.032, 0.017, 6, rubber);
        b.cyl(p(0.18, 2.72, -7.45), p(0.06, 0.43, -7.92), 0.037, 0.034, 6, dark);
    }
}

pub fn little(b: &mut MeshBuilder, hull: Rgb, trim: Rgb) {
    let steel = srgb(0.42, 0.43, 0.42);
    for s in [-1.0, 1.0] {
        let p = |x: f32, y, z| v3(s * x, y, z);
        b.tube(
            &[
                p(0.77, 1.61, 0.62),
                p(0.75, 1.40, 1.01),
                p(0.59, 1.19, 1.52),
                p(0.32, 1.16, 1.91),
                p(0.0, 1.21, 2.05),
            ],
            0.023,
            0.023,
            6,
            hull,
        );
        b.tube(
            &[p(0.69, 1.05, 0.50), p(0.81, 1.77, 0.49), p(0.69, 2.11, 0.46), p(0.39, 2.21, 0.42)],
            0.032,
            0.03,
            6,
            hull,
        );
        b.bx(p(0.78, 1.29, 0.02), v3(0.07, 0.40, 0.56), srgb(0.23, 0.24, 0.19));
        b.bx(p(0.79, 1.59, 0.01), v3(0.055, 0.19, 0.30), trim);
        for k in 0..5 {
            b.bx_rot(
                p(0.433, 2.23, -0.60 + k as f32 * 0.09),
                v3(0.034, 0.20, 0.045),
                Quat::from_rotation_x(0.25),
                trim,
            );
        }
        for z in [-0.6, 1.05] {
            b.cyl(p(1.0, 0.07, z - 0.13), p(1.0, 0.07, z + 0.13), 0.06, 0.06, 8, steel);
        }
        b.cyl(p(0.065, 2.43, 0.07), p(0.156, 2.79, 0.16), 0.013, 0.013, 6, steel);
        b.bx(p(0.13, 2.07, -3.84), v3(0.023, 0.22, 0.18), srgb(0.81, 0.65, 0.22));
        number(b, s, p(0.047, 2.58, -4.61), "6", 0.26, steel);
    }
    b.cyl(v3(0.0, 1.62, -1.31), v3(0.0, 1.57, -1.50), 0.25, 0.245, 14, steel);
    b.cyl(v3(0.0, 1.57, -1.5), v3(0.0, 1.57, -1.511), 0.207, 0.205, 14, trim);
    b.cyl(v3(0.0, 1.84, -3.0), v3(0.0, 1.37, -3.37), 0.018, 0.009, 5, trim);
}

pub fn tiltrotor(b: &mut MeshBuilder, top: Rgb) {
    let trim = srgb(0.14, 0.16, 0.17);
    let steel = srgb(0.59, 0.61, 0.60);
    windshield(
        b,
        &[
            (5.18, 2.43, 1.24, 0.71),
            (5.45, 2.44, 1.32, 0.77),
            (6.35, 2.37, 1.26, 0.71),
            (6.95, 2.24, 1.16, 0.55),
            (7.48, 2.03, 0.93, 0.32),
            (7.64, 1.98, 0.69, 0.14),
        ],
        trim,
    );
    // Nose radome, pitots and forward-looking optics.
    b.loft(
        &[
            rz(0.0, 1.54, 7.76, 0.80, 0.60, top),
            rz(0.0, 1.55, 8.33, 0.55, 0.43, top),
            rz(0.0, 1.53, 8.63, 0.17, 0.20, top),
        ],
        18,
        true,
        true,
    );
    b.blob(v3(0.0, 0.83, 7.32), v3(0.28, 0.26, 0.28), 2.0, Quat::IDENTITY, 12, trim);
    b.cyl(v3(0.0, 0.81, 7.52), v3(0.0, 0.81, 7.62), 0.13, 0.118, 10, srgb(0.12, 0.25, 0.29));
    for s in [-1.0, 1.0] {
        let p = |x: f32, y, z| v3(s * x, y, z);
        b.cyl(p(1.11, 1.69, 6.56), p(1.24, 1.74, 7.63), 0.043, 0.015, 6, trim);
        for z in [-3.0, -0.6, 1.8, 3.9] {
            let at = p(1.30, 2.35, z);
            b.cyl(at, at + s * Vec3::X * 0.065, 0.298, 0.28, 16, top);
            b.mat(MAT_GUNMETAL);
            b.cyl(at + s * Vec3::X * 0.065, at + s * Vec3::X * 0.082, 0.225, 0.22, 16, srgb(0.09, 0.16, 0.19));
            b.mat(MAT_PLAIN);
        }
        b.bx(p(1.372, 1.86, 4.75), v3(0.032, 0.055, 0.27), trim);
        b.bx(p(1.368, 2.35, 4.75), v3(0.03, 0.47, 0.58), trim);
        for z in [-2.1, -1.9, -1.7, -1.5, -1.3] {
            b.bx_rot(p(1.347, 1.85, z), v3(0.03, 0.21, 0.08), Quat::from_rotation_x(0.32), trim);
        }
        b.bx(p(1.353, 2.76, 0.45), v3(0.03, 0.052, 7.6), top);
        for z in [-1.62, -0.96] {
            hub(b, p(1.781, 0.36, z), s, 0.36);
        }
        hub(b, p(0.262, 0.30, 6.2), s, 0.30);
        b.cyl(p(0.09, 0.38, 6.18), p(0.33, 0.87, 5.44), 0.042, 0.054, 7, steel);
        b.cyl(p(1.63, 0.38, -1.3), p(1.82, 1.08, -0.42), 0.055, 0.068, 7, steel);
        // Split flap hinges, wing walk and fin cap.
        for x in [2.15, 3.75, 5.28] {
            b.bx(p(x, 3.40, -1.0), v3(0.11, 0.19, 0.83), trim);
            b.bx(p(x, 3.849, 0.12), v3(0.024, 0.022, 1.86), top);
        }
        b.bx(p(3.82, 3.63, 1.32), v3(5.28, 0.117, 0.07), trim);
        b.bx_rot(p(2.75, 4.79, -8.90), v3(0.187, 0.19, 1.55), Quat::from_rotation_x(-0.12), trim);
        number(b, s, p(2.851, 3.85, -8.77), "22", 0.41, trim);
        number(b, s, p(1.355, 1.78, 3.48), "07", 0.30, trim);
        b.bx(p(1.992, 1.08, 0.54), v3(0.047, 0.12, 2.58), top);
    }
}

pub fn gearbox(b: &mut MeshBuilder, hull: Rgb, dark: Rgb) {
    let black = srgb(0.06, 0.07, 0.08);
    b.mat(MAT_PLAIN);
    for (y, w, d) in [(-1.42, 0.607, 0.689), (-0.87, 0.63, 0.72), (0.35, 0.672, 0.768)] {
        b.loft(
            &[ry(0.0, y, 0.0, w, d, dark).p(2.8), ry(0.0, y + 0.046, 0.0, w, d, dark).p(2.8)],
            20,
            false,
            false,
        );
    }
    for s in [-1.0, 1.0] {
        b.cyl(v3(0.55 * s, 0.0, 0.0), v3(0.7 * s, 0.0, 0.0), 0.33, 0.30, 16, dark);
        b.cyl(v3(0.7 * s, 0.0, 0.0), v3(0.73 * s, 0.0, 0.0), 0.21, 0.21, 16, hull);
        for k in 0..6 {
            b.bx_rot(
                v3(0.626 * s, -0.72 + 0.106 * k as f32, 0.0),
                v3(0.052, 0.05, 0.57),
                Quat::from_rotation_z(0.35 * s),
                black,
            );
        }
        b.bx(v3(0.26 * s, 1.24, 0.755), v3(0.05, 0.75, 0.06), dark);
    }
    b.bx(v3(0.0, 1.20, 0.754), v3(0.5, 0.58, 0.023), black);
    for k in -2..=2 {
        b.bx(v3(0.0, 1.21 + k as f32 * 0.106, 0.775), v3(0.51, 0.025, 0.035), dark);
    }
    b.cyl(v3(0.0, -1.89, 0.0), v3(0.0, -2.18, 0.0), 0.395, 0.347, 18, dark);
    b.cyl(v3(0.0, -2.18, 0.0), v3(0.0, -2.20, 0.0), 0.30, 0.294, 18, black);
}

#[test]
fn aircraft_geometry() {
    use super::{dropship, jets, vehicles::*};
    for mesh in [
        helicopter(),
        rotor(),
        little_bird(),
        little_rotor(),
        osprey(),
        nacelle(),
        prop_rotor(),
        jets::body(),
        dropship::canopy(),
        dropship::build(),
    ] {
        assert!(mesh.vertices.iter().all(|v| v.position.iter().all(|x| x.is_finite())));
        assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
        assert!((1..=24000).contains(&(mesh.indices.len() / 3)));
    }
}
