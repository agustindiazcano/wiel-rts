//! Bodies of the four strains and what grows on an infected host. Legs, arms and tentacles go apart, as in `alpha.rs`.

use super::alpha::fangs;
use super::*;

/// Leaper, 1 m: half frog and half raptor, crouched over its hind legs, with a fin on the back.
pub fn leaper() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let dark = srgb(0.05, 0.20, 0.22);
    let teal = srgb(0.13, 0.52, 0.48);
    let pale = srgb(0.70, 0.86, 0.70);
    let fin = srgb(0.86, 0.46, 0.20);
    let bone = srgb(0.86, 0.84, 0.70);
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 0.48, -0.42, 0.075, 0.075, dark),
            rz(0.0, 0.53, -0.26, 0.170, 0.160, teal),
            rz(0.0, 0.58, -0.04, 0.200, 0.195, teal),
            rz(0.0, 0.65, 0.16, 0.185, 0.175, teal),
            rz(0.0, 0.73, 0.30, 0.140, 0.130, teal),
            rz(0.0, 0.80, 0.38, 0.150, 0.115, teal),
            rz(0.0, 0.82, 0.50, 0.200, 0.105, teal).p(2.3),
            rz(0.0, 0.79, 0.64, 0.150, 0.075, teal).p(2.3),
            rz(0.0, 0.76, 0.74, 0.050, 0.030, dark),
        ],
        14,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let spots = smooth(0.52, 0.60, fbm3(p * 13.0, 2)) * smooth(-0.1, 0.4, n.y);
        lerp_rgb(lerp_rgb(c, dark, spots * 0.9), pale, smooth(0.0, -0.65, n.y))
    });
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.17, 0.53, -0.20), v3(0.095, 0.150, 0.175), 2.0, Quat::from_rotation_x(0.5), 9, teal);
        b.blob(v3(s * 0.135, 0.905, 0.50), v3(0.062, 0.066, 0.066), 2.0, Quat::IDENTITY, 8, dark);
        // Ears of skin
        swept_fin(&mut b, &[(v3(s * 0.15, 0.82, 0.40), v3(0.0, 0.07, 0.0), v3(0.0, 0.0, 0.012), dark), (v3(s * 0.28, 0.88, 0.28), v3(0.0, 0.08, 0.0), v3(0.0, 0.0, 0.008), fin), (v3(s * 0.38, 0.97, 0.12), v3(0.0, 0.015, 0.0), v3(0.0, 0.0, 0.004), fin)], 6);
        fangs(&mut b, &[(v3(s * 0.15, 0.755, 0.56), 0.05), (v3(s * 0.115, 0.745, 0.64), 0.08), (v3(s * 0.05, 0.74, 0.71), 0.05)], bone);
    }
    let sail: Vec<Ring> = [(-0.40f32, 0.56f32, 0.03f32), (-0.24, 0.74, 0.12), (-0.06, 0.86, 0.17), (0.10, 0.90, 0.13), (0.24, 0.89, 0.03)].iter().map(|&(z, y, h)| rz(0.0, y, z - h * 0.4, 0.009, h, fin)).collect();
    b.loft(&sail, 7, true, true);
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.155, 0.915, 0.535), v3(0.044, 0.046, 0.040), 2.0, Quat::IDENTITY, 8, [0.70, 1.0, 0.24]);
        for k in 0..3 {
            b.blob(v3(s * 0.185, 0.62 - k as f32 * 0.02, 0.10 - k as f32 * 0.13), v3(0.016, 0.022, 0.026), 2.0, Quat::IDENTITY, 6, [0.24, 1.0, 0.82]);
        }
    }
    b.finish()
}

/// Abductor, 2.2 m: thin and tall, with a hood like a cobra, no mouth to speak of and a cage of ribs on the back.
pub fn abductor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let black = srgb(0.10, 0.07, 0.14);
    let plum = srgb(0.36, 0.14, 0.44);
    let pale = srgb(0.70, 0.52, 0.66);
    let bone = srgb(0.84, 0.78, 0.72);
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 0.92, -0.08, 0.13, 0.12, black),
            ry(0.0, 1.05, -0.08, 0.19, 0.15, plum),
            ry(0.0, 1.26, -0.03, 0.12, 0.11, plum),
            ry(0.0, 1.48, 0.02, 0.21, 0.16, plum),
            ry(0.0, 1.68, 0.03, 0.27, 0.17, plum),
            ry(0.0, 1.82, 0.05, 0.13, 0.11, black),
            ry(0.0, 1.96, 0.14, 0.09, 0.09, black),
        ],
        13,
        true,
        true,
    );
    b.paint(m, |p, n, c| lerp_rgb(lerp_rgb(c, black, smooth(0.1, -0.7, n.z)), pale, smooth(0.45, 0.95, n.z) * (0.35 + 0.35 * (p.y * 38.0).sin())));
    // Hood
    let m = b.mark();
    b.loft(
        &[
            ry(0.0, 1.62, -0.06, 0.14, 0.030, black),
            ry(0.0, 1.82, -0.05, 0.33, 0.040, plum),
            ry(0.0, 2.02, 0.00, 0.40, 0.042, plum),
            ry(0.0, 2.20, 0.07, 0.29, 0.038, plum),
            ry(0.0, 2.32, 0.15, 0.07, 0.022, black),
        ],
        14,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let eye = smooth(0.11, 0.07, (v3(p.x.abs() - 0.25, p.y - 2.0, 0.0)).length());
        lerp_rgb(lerp_rgb(c, black, smooth(0.2, -0.6, n.z)), pale, eye * 0.9)
    });
    // Long head without a mouth, under the hood
    b.loft(
        &[
            rz(0.0, 2.06, 0.06, 0.10, 0.12, black),
            rz(0.0, 2.09, 0.20, 0.135, 0.120, plum),
            rz(0.0, 2.04, 0.36, 0.105, 0.085, plum),
            rz(0.0, 1.96, 0.50, 0.050, 0.045, pale),
            rz(0.0, 1.91, 0.56, 0.015, 0.015, pale),
        ],
        11,
        true,
        true,
    );
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.25, 1.68, 0.03), v3(0.105, 0.095, 0.105), 2.0, Quat::IDENTITY, 8, black);
        b.blob(v3(s * 0.12, 0.97, -0.08), v3(0.105, 0.125, 0.115), 2.0, Quat::IDENTITY, 8, black);
        // Cage on the back, where the prisoner goes
        for k in 0..4 {
            let y = 1.66 - k as f32 * 0.16;
            b.tube_c(&[(v3(s * 0.05, y, -0.12), 0.024, black), (v3(s * 0.27, y + 0.03, -0.30), 0.020, bone), (v3(s * 0.20, y - 0.02, -0.54), 0.013, bone), (v3(s * 0.03, y - 0.05, -0.62), 0.004, bone)], 5, true);
        }
        // Feelers around the snout
        b.tube_c(&[(v3(s * 0.05, 1.95, 0.46), 0.016, pale), (v3(s * 0.09, 1.84, 0.56), 0.011, pale), (v3(s * 0.06, 1.72, 0.54), 0.003, pale)], 5, true);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.108, 2.11, 0.29), v3(0.026, 0.020, 0.052), 2.0, Quat::from_rotation_y(-s * 0.3), 7, [0.95, 0.40, 1.0]);
        b.blob(v3(s * 0.25, 2.0, 0.040), v3(0.034, 0.042, 0.012), 2.0, Quat::IDENTITY, 7, [0.95, 0.40, 1.0]);
    }
    b.finish()
}

/// Spitter, 1.5 m: a swollen sac over four short legs, full of blisters, and a snout like a hose.
pub fn spitter() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let moss = srgb(0.20, 0.28, 0.10);
    let green = srgb(0.42, 0.54, 0.18);
    let sick = srgb(0.78, 0.78, 0.40);
    let raw = srgb(0.56, 0.28, 0.26);
    let m = b.mark();
    b.blob(v3(0.0, 0.98, -0.34), v3(0.46, 0.50, 0.58), 2.0, Quat::from_rotation_x(0.35), 18, green);
    b.sculpt(m, |p, n| p + n * (fbm3(p * 5.0, 2) - 0.45) * 0.13);
    b.paint(m, |p, n, c| {
        let veins = smooth(0.50, 0.56, fbm3(p * 8.0 + v3(4.0, 0.0, 0.0), 3));
        lerp_rgb(lerp_rgb(c, sick, smooth(0.2, 0.9, n.y) * 0.65), raw, veins * 0.5)
    });
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 0.62, -0.30, 0.26, 0.20, moss),
            rz(0.0, 0.62, 0.04, 0.31, 0.24, moss),
            rz(0.0, 0.66, 0.32, 0.24, 0.20, moss),
            rz(0.0, 0.74, 0.52, 0.19, 0.17, moss),
            rz(0.0, 0.80, 0.68, 0.155, 0.135, green),
            rz(0.0, 0.82, 0.84, 0.085, 0.080, raw),
            rz(0.0, 0.83, 1.00, 0.070, 0.066, raw),
            rz(0.0, 0.85, 1.08, 0.105, 0.100, raw),
            rz(0.0, 0.855, 1.10, 0.060, 0.056, [0.02, 0.03, 0.01]),
        ],
        12,
        true,
        true,
    );
    b.paint(m, |p, n, c| lerp_rgb(c, sick, smooth(-0.1, -0.7, n.y) * 0.6 * smooth(0.7, 0.5, p.z)));
    // Chimneys on the sac that let the spores out
    for (x, y, z, h) in [(0.0f32, 1.40f32, -0.42f32, 0.24f32), (0.24, 1.30, -0.26, 0.17), (-0.25, 1.28, -0.34, 0.19), (0.10, 1.34, -0.70, 0.17), (-0.12, 1.38, -0.12, 0.14)] {
        let out = v3(x * 1.1, 1.0, (z + 0.34) * 0.8).normalize();
        let p = v3(x, y, z);
        b.tube_c(&[(p - out * 0.06, 0.080, green), (p + out * h * 0.6, 0.052, moss), (p + out * h, 0.066, raw)], 7, true);
    }
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.25, 0.60, 0.20), v3(0.13, 0.15, 0.16), 2.0, Quat::IDENTITY, 8, moss);
        b.blob(v3(s * 0.26, 0.58, -0.36), v3(0.14, 0.16, 0.18), 2.0, Quat::IDENTITY, 8, moss);
    }
    b.mat(MAT_GLOW);
    let pus = [0.62, 1.0, 0.16];
    for (x, y, z, r) in [(0.40f32, 1.06f32, -0.22f32, 0.085f32), (0.36, 0.92, -0.58, 0.070), (0.30, 1.28, -0.50, 0.060), (0.43, 0.84, -0.32, 0.055), (0.20, 1.02, -0.86, 0.065)] {
        for s in [-1.0f32, 1.0] {
            b.blob(v3(s * x, y, z), v3(r, r, r), 2.0, Quat::IDENTITY, 7, pus);
        }
    }
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.125, 0.885, 0.68), Vec3::splat(0.030), 2.0, Quat::IDENTITY, 6, [1.0, 0.86, 0.20]);
        b.blob(v3(s * 0.070, 0.920, 0.72), Vec3::splat(0.020), 2.0, Quat::IDENTITY, 6, [1.0, 0.86, 0.20]);
    }
    b.finish()
}

/// Brute, 2.3 m: shoulders like a wall, a head sunk between them and plates of bone.
pub fn brute() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let black = srgb(0.15, 0.08, 0.08);
    let red = srgb(0.52, 0.17, 0.14);
    let raw = srgb(0.74, 0.34, 0.27);
    let bone = srgb(0.80, 0.71, 0.55);
    let ring = |y: f32, z: f32, rx: f32, d: f32, col: Rgb| ry(0.0, y, z, rx, d, col).p(2.4);
    let m = b.mark();
    b.loft(
        &[
            ring(0.80, -0.22, 0.26, 0.22, black),
            ring(0.98, -0.20, 0.40, 0.32, red),
            ring(1.25, -0.10, 0.42, 0.36, red),
            ring(1.52, 0.02, 0.62, 0.46, red),
            ring(1.82, 0.08, 0.80, 0.50, red),
            ring(2.06, 0.02, 0.66, 0.42, red),
            ring(2.20, -0.06, 0.30, 0.24, black),
        ],
        18,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let fibers = smooth(0.1, 0.9, (p.x * 21.0 + p.y * 9.0).sin()) * smooth(-0.2, 0.6, n.z);
        lerp_rgb(lerp_rgb(c, raw, fibers * 0.6), black, smooth(0.1, -0.7, n.z) * 0.6)
    });
    // Two slabs of chest and the belly
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.31, 1.76, 0.42), v3(0.31, 0.22, 0.15), 2.3, Quat::from_rotation_z(s * 0.12), 12, raw);
        for k in 0..3 {
            b.blob(v3(s * 0.13, 1.42 - k as f32 * 0.16, 0.33 - k as f32 * 0.075), v3(0.115, 0.075, 0.075), 2.3, Quat::IDENTITY, 8, raw);
        }
        // Shoulders, one with a slab of bone and the other with horns
        b.blob(v3(s * 0.80, 1.90, 0.02), v3(0.34, 0.34, 0.36), 2.1, Quat::IDENTITY, 13, red);
        b.blob(v3(s * 0.27, 0.92, -0.18), v3(0.22, 0.26, 0.25), 2.0, Quat::IDENTITY, 9, red);
    }
    b.blob(v3(0.90, 2.04, 0.0), v3(0.33, 0.25, 0.37), 2.7, Quat::from_rotation_z(-0.55), 12, bone);
    for (x, z, h) in [(-0.72f32, 0.20f32, 0.36f32), (-0.92, 0.02, 0.44), (-0.78, -0.20, 0.33), (-0.55, 0.0, 0.28)] {
        let p = v3(x, 2.14 - (x + 0.7).abs() * 0.3, z);
        b.tube_c(&[(p, 0.075, black), (p + v3(-h * 0.35, h * 0.6, 0.0), 0.046, bone), (p + v3(-h * 0.35, h * 1.1, 0.10), 0.005, bone)], 6, true);
    }
    // Spine
    for k in 0..6 {
        let (y, z) = (2.16 - k as f32 * 0.20, -0.36 - (k as f32 * 0.55).sin() * 0.08);
        b.tube_c(&[(v3(0.0, y, z + 0.08), 0.075, black), (v3(0.0, y + 0.06, z - 0.12), 0.040, bone), (v3(0.0, y + 0.16, z - 0.24), 0.005, bone)], 6, true);
    }
    // Small head ahead of the chest
    b.loft(
        &[
            rz(0.0, 2.06, 0.26, 0.19, 0.18, black),
            rz(0.0, 2.09, 0.44, 0.205, 0.175, red).p(2.4),
            rz(0.0, 2.05, 0.60, 0.170, 0.125, red).p(2.6),
            rz(0.0, 2.01, 0.70, 0.105, 0.070, black).p(2.6),
        ],
        12,
        true,
        true,
    );
    b.blob(v3(0.0, 2.22, 0.50), v3(0.20, 0.070, 0.16), 2.5, Quat::from_rotation_x(0.20), 9, bone);
    for s in [-1.0f32, 1.0] {
        fangs(&mut b, &[(v3(s * 0.14, 1.95, 0.56), 0.07), (v3(s * 0.10, 1.95, 0.64), 0.08), (v3(s * 0.04, 1.955, 0.68), 0.06)], bone);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.115, 2.135, 0.615), v3(0.036, 0.022, 0.026), 2.0, Quat::IDENTITY, 7, [1.0, 0.52, 0.10]);
    }
    for (x, y) in [(-0.02f32, 1.60f32), (0.04, 1.46), (-0.05, 1.30)] {
        b.blob(v3(x, y, 0.42 - (1.6 - y) * 0.36), v3(0.030, 0.060, 0.020), 2.0, Quat::IDENTITY, 6, [1.0, 0.30, 0.08]);
    }
    b.finish()
}

/// Fist of a brute, 1 of radius, with bone over the knuckles.
pub fn fist() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let flesh = [0.40, 0.36, 0.36];
    let bone = [0.62, 0.53, 0.38];
    b.blob(v3(0.0, 0.0, 0.0), v3(0.90, 0.95, 1.0), 2.3, Quat::IDENTITY, 11, flesh);
    for x in [-0.55f32, 0.0, 0.55] {
        b.blob(v3(x, 0.30, 0.72), v3(0.30, 0.42, 0.40), 2.2, Quat::IDENTITY, 7, bone);
        b.cyl(v3(x, 0.55, 0.80), v3(x * 1.2, 1.05, 1.25), 0.20, 0.01, 5, bone);
    }
    b.finish_raw()
}

/// What replaces the head of a mutated host: four petals of flesh open around a throat with teeth. The neck is at the origin.
pub fn maw() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let raw = srgb(0.62, 0.17, 0.18);
    let skin = srgb(0.52, 0.34, 0.30);
    let bone = srgb(0.88, 0.80, 0.62);
    b.loft(&[ry(0.0, -0.06, 0.0, 0.075, 0.080, skin), ry(0.0, 0.05, 0.01, 0.095, 0.100, raw), ry(0.0, 0.14, 0.04, 0.125, 0.125, raw)], 10, true, true);
    for k in 0..4 {
        let a = k as f32 * PI * 0.5 + PI * 0.25;
        let out = v3(a.cos(), 0.0, a.sin());
        let side = v3(-a.sin(), 0.0, a.cos());
        let at = |r: f32, y: f32| out * r + v3(0.0, y, 0.05);
        let m = b.mark();
        b.loft(
            &[
                Ring { c: at(0.07, 0.12), u: side * 0.095, v: v3(0.0, 0.035, 0.0) + out * 0.02, p: 2.2, col: raw },
                Ring { c: at(0.19, 0.24), u: side * 0.125, v: v3(0.0, 0.020, 0.0) - out * 0.028, p: 2.2, col: raw },
                Ring { c: at(0.28, 0.38), u: side * 0.085, v: v3(0.0, 0.010, 0.0) - out * 0.026, p: 2.2, col: raw },
                Ring { c: at(0.36, 0.50), u: side * 0.014, v: -out * 0.010, p: 2.0, col: skin },
            ],
            8,
            true,
            true,
        );
        b.paint(m, |_, n, c| lerp_rgb(c, skin, smooth(0.0, 0.6, n.dot(out))));
        for (r, y) in [(0.16f32, 0.25f32), (0.21, 0.33), (0.26, 0.41)] {
            for s in [-1.0f32, 1.0] {
                let p = at(r, y) + side * s * 0.055;
                b.cyl(p, p - out * 0.075 + v3(0.0, 0.035, 0.0), 0.013, 0.002, 4, bone);
            }
        }
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.19, 0.05), v3(0.060, 0.045, 0.060), 2.0, Quat::IDENTITY, 8, [0.80, 1.0, 0.24]);
    b.finish()
}

/// Lump that breaks out of the back and one shoulder of a mutated host. The waist is at the origin.
pub fn growth() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let raw = srgb(0.54, 0.13, 0.15);
    let dark = srgb(0.20, 0.06, 0.09);
    let bone = srgb(0.86, 0.78, 0.60);
    let m = b.mark();
    b.blob(v3(-0.03, 0.42, -0.17), v3(0.23, 0.27, 0.17), 2.0, Quat::from_rotation_z(0.2), 12, raw);
    b.blob(v3(-0.25, 0.53, -0.02), v3(0.17, 0.16, 0.16), 2.0, Quat::IDENTITY, 11, raw);
    b.sculpt(m, |p, n| p + n * (fbm3(p * 12.0, 2) - 0.45) * 0.07);
    b.paint(m, |p, _, c| lerp_rgb(c, dark, smooth(0.42, 0.58, fbm3(p * 9.0, 2))));
    for (x, y, h) in [(0.03f32, 0.62f32, 0.24f32), (-0.05, 0.48, 0.28), (0.02, 0.32, 0.22), (-0.03, 0.18, 0.15)] {
        let p = v3(x, y, -0.27);
        b.tube_c(&[(p, 0.034, dark), (p + v3(0.0, h * 0.35, -h * 0.55), 0.020, bone), (p + v3(0.0, h * 0.95, -h * 0.80), 0.003, bone)], 5, true);
    }
    // The ribs come through the clothes
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let y = 0.40 - k as f32 * 0.075;
            b.tube_c(&[(v3(s * 0.17, y, 0.05), 0.013, bone), (v3(s * 0.15, y + 0.01, 0.17), 0.016, bone), (v3(s * 0.045, y + 0.05, 0.22), 0.003, bone)], 4, true);
        }
    }
    b.mat(MAT_GLOW);
    for (x, y, z, r) in [(-0.30f32, 0.62f32, 0.08f32, 0.038f32), (-0.36, 0.52, 0.05, 0.028), (0.13, 0.50, -0.27, 0.036), (-0.18, 0.36, -0.30, 0.042), (0.10, 0.28, -0.28, 0.028)] {
        b.blob(v3(x, y, z), Vec3::splat(r), 2.0, Quat::IDENTITY, 6, [0.72, 1.0, 0.20]);
    }
    b.finish()
}
