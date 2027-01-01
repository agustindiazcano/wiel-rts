//! Seabed and original animal meshes for the Devonian reef.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};
use wiel_engine::mesh::{builder::*, grid::grid};
use wiel_engine::types::*;

pub const MAX_HEIGHT: f32 = 0.65;

pub fn height(x: f32, z: f32) -> f32 {
    let channel = x - (z * 0.085).sin() * 7.0;
    let trench = (-channel.powi(2) / 105.0).exp() * smooth(13.0, 55.0, z);
    let shelves = (1.0 - (-channel.powi(2) / 94.0).exp()) * 4.6;
    let rim = smooth(55.0, 79.0, x.abs().max(z.abs())) * 7.0;
    let noise = fbm3(Vec3::new(x * 0.085, 1.3, z * 0.085), 3);
    let ripples = (x * 2.7 + z * 0.52 + noise * 6.0).sin() * 0.105;
    let floor = (-9.5 - 10.5 * trench + shelves + rim + (noise - 0.48) * 5.8 + ripples).min(-3.5);
    // Beyond the swim boundary the shelf rises into the sea surface and hides the sky horizon.
    let edge = smooth(76.0, 103.0, x.abs().max(z.abs()));
    (floor + (MAX_HEIGHT - floor) * edge).min(MAX_HEIGHT)
}

pub fn terrain() -> MeshData {
    grid(220.0, MAT_TERRAIN, height, |x, y, z, normal| {
        let p = Vec3::new(x, y, z);
        let sand = srgb(0.77, 0.69, 0.51);
        let silt = srgb(0.38, 0.42, 0.36);
        let limestone = srgb(0.58, 0.55, 0.46);
        let patch = fbm3(p * 0.19, 4);
        let sediment = lerp_rgb(sand, silt, smooth(0.40, 0.72, patch) * 0.8);
        let folded = (y * 5.3 + patch * 4.0).sin() * 0.10 + 0.90;
        let rock = mul_rgb(limestone, folded);
        let ridges = smooth(0.45, 0.9, 1.0 - normal.y + patch * 0.65);
        mul_rgb(
            lerp_rgb(sediment, rock, ridges),
            0.75 + 0.38 * fbm3(p * 0.77, 3),
        )
    })
}

fn armored() -> Rgb {
    srgb(0.38, 0.46, 0.39)
}

pub fn armor() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let shell = armored();
    let rim = srgb(0.52, 0.54, 0.40);
    let seam = srgb(0.13, 0.18, 0.16);
    mesh.loft(
        &[
            rz(0.0, 0.0, -0.90, 0.42, 0.47, seam),
            rz(0.0, 0.05, -0.66, 0.52, 0.58, shell).p(2.8),
            rz(0.0, 0.11, -0.22, 0.65, 0.64, shell).p(3.2),
            rz(0.0, 0.18, 0.24, 0.60, 0.58, shell).p(3.0),
            rz(0.0, 0.22, 0.63, 0.54, 0.44, shell).p(3.0),
            rz(0.0, 0.19, 0.98, 0.43, 0.30, shell).p(3.2),
            rz(0.0, 0.12, 1.24, 0.24, 0.15, rim).p(2.8),
        ],
        32,
        true,
        true,
    );
    mesh.paint(Mark::start(), |p, n, color| {
        let grain = fbm3(p * 21.0, 4);
        let mottled = fbm3(p * 4.4, 4);
        let grooves = (p.z + p.y * 0.39 - p.x.abs() * 0.24 - 0.27)
            .abs()
            .min((p.z + p.y * 0.22 + p.x.abs() * 0.22 + 0.48).abs());
        let plate = lerp_rgb(seam, color, smooth(0.012, 0.044, grooves));
        let shade = 0.73 + 0.36 * smooth(0.22, 0.68, mottled) + grain * 0.27;
        mul_rgb(lerp_rgb(plate, rim, smooth(-0.2, -0.85, n.y) * 0.34), shade)
    });
    for side in [-1.0, 1.0] {
        let eye = Vec3::new(side * 0.492, 0.338, 0.79);
        let dir = Vec3::new(side * 0.91, 0.11, 0.39);
        mesh.cyl(eye - dir * 0.045, eye + dir * 0.032, 0.139, 0.115, 24, seam);
        mesh.mat(MAT_PLAIN);
        mesh.cyl(
            eye,
            eye + dir * 0.052,
            0.096,
            0.082,
            24,
            srgb(0.68, 0.51, 0.24),
        );
        mesh.cyl(
            eye + dir * 0.05,
            eye + dir * 0.069,
            0.049,
            0.039,
            20,
            srgb(0.021, 0.039, 0.036),
        );
        mesh.mat(MAT_CHITIN);
        let bone = srgb(0.72, 0.66, 0.48);
        mesh.loft(
            &[
                rz(side * 0.31, 0.015, 0.77, 0.084, 0.080, bone),
                rz(side * 0.24, -0.08, 1.12, 0.09, 0.095, bone),
                rz(side * 0.18, -0.13, 1.25, 0.032, 0.10, bone),
            ],
            12,
            true,
            true,
        );
    }
    mesh.finish_raw()
}

pub fn jaw() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let bone = srgb(0.70, 0.67, 0.49);
    mesh.loft(
        &[
            rz(0.0, 0.0, -0.11, 0.30, 0.16, armored()),
            rz(0.0, -0.03, 0.23, 0.41, 0.17, armored()).p(3.7),
            rz(0.0, -0.025, 0.64, 0.34, 0.11, armored()).p(3.2),
            rz(0.0, 0.04, 0.93, 0.16, 0.07, bone),
        ],
        24,
        true,
        true,
    );
    for side in [-1.0, 1.0] {
        mesh.loft(
            &[
                rz(side * 0.30, 0.06, 0.18, 0.09, 0.08, bone),
                rz(side * 0.26, 0.08, 0.62, 0.07, 0.09, bone),
                rz(side * 0.14, 0.09, 0.93, 0.045, 0.066, bone),
            ],
            12,
            true,
            true,
        );
    }
    mesh.finish_raw()
}

fn skin(mesh: &mut MeshBuilder) {
    mesh.paint(Mark::start(), |p, n, col| {
        let stripes = (p.z * 15.0 + p.y * 4.0 + fbm3(p * 3.0, 3) * 12.0).sin();
        let light = srgb(0.62, 0.65, 0.51);
        let speckle = fbm3(p * 35.0, 3);
        let c = lerp_rgb(col, light, smooth(0.1, -0.85, n.y) * 0.69);
        mul_rgb(c, 0.78 + (stripes * 0.5 + 0.5) * 0.20 + speckle * 0.27)
    });
}

pub fn trunk() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let col = srgb(0.27, 0.38, 0.34);
    mesh.loft(
        &[
            rz(0.0, 0.0, 0.23, 0.46, 0.52, col),
            rz(0.0, -0.04, -0.18, 0.43, 0.53, col),
            rz(0.0, -0.045, -0.65, 0.31, 0.44, col),
            rz(0.0, -0.02, -1.05, 0.20, 0.34, col),
            rz(0.0, 0.004, -1.54, 0.12, 0.22, col),
        ],
        24,
        true,
        true,
    );
    mesh.loft(
        &[
            ry(0.0, 0.27, -0.63, 0.10, 0.57, col),
            ry(0.0, 0.54, -0.73, 0.065, 0.43, col),
            ry(0.0, 0.81, -0.99, 0.029, 0.21, col),
            ry(0.0, 0.93, -1.16, 0.009, 0.04, col),
        ],
        12,
        true,
        true,
    );
    skin(&mut mesh);
    mesh.finish_raw()
}

pub fn tail() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let col = srgb(0.32, 0.41, 0.37);
    mesh.loft(
        &[
            rz(0.0, 0.0, 0.16, 0.15, 0.25, col),
            rz(0.0, 0.0, -0.25, 0.10, 0.18, col),
            rz(0.0, 0.03, -0.56, 0.07, 0.16, col),
        ],
        20,
        true,
        true,
    );
    for (sign, height, sweep) in [(1.0, 0.86, 1.32), (-1.0, 0.60, 1.14)] {
        mesh.loft(
            &[
                ry(0.0, 0.0, -0.48, 0.088, 0.38, col),
                ry(0.0, sign * height * 0.42, -0.71, 0.045, 0.30, col),
                ry(0.0, sign * height * 0.78, -sweep * 0.78, 0.022, 0.16, col),
                ry(0.0, sign * height, -sweep, 0.006, 0.042, col),
            ],
            16,
            true,
            true,
        );
    }
    skin(&mut mesh);
    mesh.finish_raw()
}

pub fn fin() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let col = srgb(0.36, 0.42, 0.36);
    mesh.loft(
        &[
            rz(0.0, 0.0, 0.35, 0.11, 0.105, col),
            rz(0.31, 0.0, 0.08, 0.40, 0.071, col),
            rz(0.49, 0.0, -0.25, 0.52, 0.035, col),
            rz(0.63, 0.0, -0.69, 0.49, 0.016, col),
            rz(0.99, 0.0, -0.96, 0.045, 0.006, col),
        ],
        16,
        true,
        true,
    );
    skin(&mut mesh);
    mesh.finish_raw()
}

pub fn ammonoid() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let shell = srgb(0.72, 0.55, 0.37);
    let brown = srgb(0.30, 0.19, 0.15);
    let rings: Vec<_> = (0..=152)
        .map(|i| {
            let t = i as f32 / 152.0;
            let a = (t - 1.0) * TAU * 2.55 - 0.54;
            let (s, c) = a.sin_cos();
            let radius = 0.61 * (t * 3.5 - 3.5).exp();
            let width = radius * 0.43 * (1.0 + 0.085 * (t * TAU * 58.0).sin());
            let stripe = (t * TAU * 21.0 + (t * 95.0).sin()).sin();
            Ring {
                c: Vec3::new(0.0, c, s) * radius,
                u: Vec3::X * width * 0.81,
                v: Vec3::new(0.0, c, s) * width,
                p: 2.0,
                col: lerp_rgb(shell, brown, smooth(0.25, 0.9, stripe) * 0.58),
            }
        })
        .collect();
    let mouth = rings.last().unwrap().c;
    mesh.loft(&rings, 22, true, true);
    let flesh = srgb(0.48, 0.24, 0.18);
    mesh.cyl(mouth, mouth + Vec3::Z * 0.32, 0.18, 0.13, 16, flesh);
    for i in 0..9 {
        let a = i as f32 * TAU / 9.0;
        let radial = Vec3::new(a.cos(), a.sin(), 0.0);
        mesh.tube(
            &[
                mouth + radial * 0.10 + Vec3::Z * 0.21,
                mouth + radial * 0.22 + Vec3::Z * 0.44,
                mouth + radial * 0.27 + Vec3::Z * 0.65,
                mouth + radial * 0.20 + Vec3::Z * (0.78 + 0.07 * a.cos()),
            ],
            0.045,
            0.006,
            8,
            flesh,
        );
    }
    mesh.finish_raw()
}

pub fn trilobite() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let dark = srgb(0.20, 0.26, 0.23);
    let shell = srgb(0.46, 0.38, 0.28);
    mesh.loft(
        &[
            rz(0.0, 0.14, -0.66, 0.06, 0.05, dark),
            rz(0.0, 0.16, -0.43, 0.29, 0.11, dark),
            rz(0.0, 0.17, 0.03, 0.37, 0.15, dark),
            rz(0.0, 0.17, 0.48, 0.43, 0.15, shell).p(3.0),
            rz(0.0, 0.16, 0.64, 0.32, 0.11, shell),
            rz(0.0, 0.14, 0.73, 0.06, 0.038, shell),
        ],
        20,
        true,
        true,
    );
    for i in 0..11 {
        let z = 0.31 - i as f32 * 0.079;
        let w = 0.39 - 0.21 * (i as f32 / 10.0).powi(2);
        let rib = [
            Vec3::new(-w, 0.13, z - 0.078),
            Vec3::new(-w * 0.56, 0.245, z - 0.025),
            Vec3::new(0.0, 0.32 - i as f32 * 0.008, z),
            Vec3::new(w * 0.56, 0.245, z - 0.025),
            Vec3::new(w, 0.13, z - 0.078),
        ];
        mesh.tube(&rib, 0.028, 0.023, 8, shell);
        for side in [-1.0, 1.0] {
            mesh.tube(
                &[
                    Vec3::new(side * w * 0.68, 0.13, z),
                    Vec3::new(side * w * 1.08, 0.09, z - 0.028),
                    Vec3::new(side * w * 1.19, 0.015, z - 0.075),
                ],
                0.02,
                0.006,
                6,
                dark,
            );
        }
    }
    for side in [-1.0, 1.0] {
        mesh.cyl(
            Vec3::new(side * 0.26, 0.27, 0.51),
            Vec3::new(side * 0.29, 0.33, 0.52),
            0.081,
            0.061,
            12,
            srgb(0.09, 0.12, 0.10),
        );
        mesh.tube(
            &[
                Vec3::new(side * 0.16, 0.12, 0.58),
                Vec3::new(side * 0.26, 0.11, 0.83),
                Vec3::new(side * 0.34, 0.19, 1.02),
            ],
            0.019,
            0.003,
            8,
            shell,
        );
    }
    mesh.finish_grounded()
}

pub fn crinoid() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_CHITIN);
    let stem = srgb(0.49, 0.30, 0.16);
    let gold = srgb(0.82, 0.55, 0.27);
    let crown = Vec3::new(0.14, 1.18, 0.03);
    mesh.tube(
        &[
            Vec3::ZERO,
            Vec3::new(-0.025, 0.36, 0.04),
            Vec3::new(0.01, 0.71, 0.05),
            crown,
        ],
        0.062,
        0.045,
        10,
        stem,
    );
    mesh.cyl(
        crown - Vec3::Y * 0.10,
        crown + Vec3::Y * 0.08,
        0.085,
        0.14,
        12,
        gold,
    );
    for arm in 0..10 {
        let a = arm as f32 * TAU / 10.0;
        let dir = Vec3::new(a.cos(), 0.0, a.sin());
        let side = Vec3::Y.cross(dir);
        let curve = |t: f32| {
            crown + dir * (t * 0.75) + Vec3::Y * (t * (1.40 - t) * 1.08) + side * (t * t * 0.12)
        };
        let path = std::array::from_fn::<_, 8, _>(|i| curve(i as f32 / 7.0));
        mesh.tube(&path, 0.041, 0.006, 8, gold);
        for pair in 1..=10 {
            let t = pair as f32 / 11.0;
            let start = curve(t);
            for sign in [-1.0, 1.0] {
                let branch = side * sign * (0.05 + (1.0 - t) * 0.13);
                mesh.tube(
                    &[
                        start,
                        start + branch * 0.68 + Vec3::Y * 0.065,
                        start + branch + Vec3::Y * 0.12 + dir * 0.056,
                    ],
                    0.012,
                    0.002,
                    5,
                    gold,
                );
            }
        }
    }
    mesh.finish_raw()
}

pub fn coral() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_ROCK);
    let base = srgb(0.46, 0.32, 0.27);
    let tip = srgb(0.81, 0.60, 0.45);
    for i in 0..47 {
        let a = i as f32 * 2.399_963;
        let r = (i as f32 / 47.0).sqrt();
        let root = Vec3::new(a.cos(), 0.0, a.sin()) * r;
        let length = 0.28 + (1.0 - r * 0.64) * (0.40 + hash2(i, 11) * 0.63);
        let end = root * 1.14 + Vec3::Y * length;
        let width = 0.072 + hash2(i, 47) * 0.063;
        mesh.tube_c(
            &[
                (root * 0.81, width * 1.23, base),
                (root + Vec3::Y * length * 0.48, width, base),
                (end - Vec3::Y * 0.035, width * 0.87, tip),
                (end, width * 0.82, tip),
            ],
            10,
            false,
        );
        mesh.cyl(
            end - Vec3::Y * 0.018,
            end - Vec3::Y * 0.013,
            width * 0.67,
            width * 0.67,
            10,
            mul_rgb(base, 0.64),
        );
    }
    mesh.finish_raw()
}

pub fn sponge() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_ROCK);
    let base = srgb(0.34, 0.24, 0.16);
    let gold = srgb(0.79, 0.54, 0.26);
    for (x, z, h, width) in [
        (0.0, 0.0, 1.43, 0.36),
        (-0.43, 0.19, 0.89, 0.28),
        (0.37, 0.29, 1.10, 0.30),
        (0.37, -0.36, 0.67, 0.23),
    ] {
        mesh.loft(
            &[
                ry(x, 0.0, z, width * 0.43, width * 0.43, base),
                ry(x, h * 0.44, z, width * 0.76, width * 0.72, gold),
                ry(x, h * 0.86, z, width, width * 0.83, gold).tilt(Quat::from_rotation_z(x * 0.64)),
                ry(x, h, z, width * 0.84, width * 0.71, gold).tilt(Quat::from_rotation_z(x * 0.64)),
                ry(x, h - 0.075, z, width * 0.57, width * 0.52, base)
                    .tilt(Quat::from_rotation_z(x * 0.64)),
                ry(x, h - 0.23, z, width * 0.49, width * 0.46, base),
            ],
            24,
            true,
            true,
        );
    }
    mesh.paint(Mark::start(), |p, _, col| {
        mul_rgb(col, 0.50 + smooth(0.24, 0.74, fbm3(p * 39.0, 3)) * 0.85)
    });
    mesh.finish_raw()
}

/// The camera is below the surface, so its triangles face into the water.
pub fn surface() -> MeshData {
    let mut mesh = super::water_lab::surface();
    for vertex in &mut mesh.vertices {
        vertex.normal[1] = -vertex.normal[1];
    }
    for tri in mesh.indices.chunks_exact_mut(3) {
        tri.swap(1, 2);
    }
    mesh
}
