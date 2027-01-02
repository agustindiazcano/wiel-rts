//! Seabed, coastal Devonian islands, and remodeled prehistoric animals for DEVONIAN REEF.

use std::f32::consts::TAU;

use glam::{Quat, Vec3};
use wiel_engine::mesh::{builder::*, grid::grid};
use wiel_engine::types::*;

pub const MAX_HEIGHT: f32 = 11.5;

pub fn height(x: f32, z: f32) -> f32 {
    let channel = x - (z * 0.085).sin() * 7.0;
    let trench = (-channel.powi(2) / 105.0).exp()
        * smooth(13.0, 55.0, z)
        * (1.0 - smooth(66.0, 95.0, z));
    let shelves = (1.0 - (-channel.powi(2) / 94.0).exp()) * 4.6;
    let rim = smooth(55.0, 79.0, x.abs().max(z.abs())) * 5.2;
    let noise = fbm3(Vec3::new(x * 0.085, 1.3, z * 0.085), 3);
    let ripples = (x * 2.7 + z * 0.52 + noise * 6.0).sin() * 0.09;
    let floor = (-9.5 - 10.5 * trench + shelves + rim + (noise - 0.48) * 5.4 + ripples).min(-3.4);

    // Beyond the reef basin, Devonian limestone islets and sea-stacks rise above the waves
    // with open ocean channels between them so the horizon and sky stay visible.
    let dist = (x * x + z * z).sqrt();
    let ring = smooth(70.0, 96.0, dist);
    let angle = z.atan2(x);
    let island_mask = smooth(
        0.18,
        0.72,
        (angle * 3.0 + 0.65).sin() * 0.55
            + (angle * 5.0 - 1.2).cos() * 0.35
            + (fbm3(Vec3::new(x * 0.045, 2.7, z * 0.045), 3) - 0.42) * 1.15,
    );
    let crag = fbm3(Vec3::new(x * 0.09, 4.1, z * 0.09), 3);
    let peak = (1.8 + 9.2 * crag) * island_mask;
    let coastal = floor + (peak - floor) * ring * island_mask;
    coastal.min(MAX_HEIGHT)
}

pub fn terrain() -> MeshData {
    grid(220.0, MAT_TERRAIN, height, |x, y, z, normal| {
        let p = Vec3::new(x, y, z);
        let patch = fbm3(p * 0.17, 4);
        let micro = 0.84 + 0.28 * fbm3(p * 0.72, 3);

        // Above-water Devonian Old Red Sandstone, coastal limestone & mossy shore
        if y > -0.25 {
            let wet_sand = srgb(0.74, 0.66, 0.48);
            let red_rock = srgb(0.56, 0.38, 0.29);
            let limestone = srgb(0.64, 0.59, 0.49);
            let moss = srgb(0.30, 0.41, 0.24);
            let strata = (y * 3.2 + patch * 2.5).sin() * 0.10 + 0.90;
            let rock = mul_rgb(lerp_rgb(limestone, red_rock, smooth(0.32, 0.72, patch)), strata);
            let top = lerp_rgb(rock, moss, smooth(0.62, 0.92, normal.y) * smooth(0.8, 3.5, y) * 0.65);
            let shore = lerp_rgb(wet_sand, top, smooth(-0.15, 0.75, y));
            return mul_rgb(shore, micro);
        }

        // Underwater carbonate reef sand, warm limestone ledges & deep trench shale
        let sand = srgb(0.84, 0.76, 0.57);
        let shallow_gold = srgb(0.76, 0.71, 0.49);
        let deep_silt = srgb(0.34, 0.43, 0.42);
        let limestone = srgb(0.66, 0.62, 0.51);
        let sediment = lerp_rgb(
            lerp_rgb(sand, shallow_gold, smooth(0.35, 0.75, patch) * 0.55),
            deep_silt,
            smooth(-9.5, -16.5, y) * 0.75,
        );
        let strata = (y * 4.8 + patch * 3.5).sin() * 0.08 + 0.92;
        let rock = mul_rgb(limestone, strata);
        let ledges = smooth(0.38, 0.85, (1.0 - normal.y) * 1.35 + patch * 0.42);
        mul_rgb(lerp_rgb(sediment, rock, ledges), micro)
    })
}

fn armored_dorsal() -> Rgb {
    srgb(0.18, 0.28, 0.31)
}

fn armored_flank() -> Rgb {
    srgb(0.31, 0.37, 0.33)
}

fn armored_belly() -> Rgb {
    srgb(0.74, 0.71, 0.58)
}

fn bone_ivory() -> Rgb {
    srgb(0.88, 0.83, 0.68)
}

/// Cranial and thoracic osteoderm armor shield (shell only, for PBR material split).
pub fn armor_shell_mesh() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let dorsal = armored_dorsal();
    let flank = armored_flank();
    let rim = srgb(0.46, 0.45, 0.36);

    // Sleek, flattened predatory cranial & thoracic shield with flared gill-collar
    // overlapping the trunk shoulder cleanly (no stubby balloon silhouette).
    mesh.loft(
        &[
            rz(0.0, 0.00, -1.00, 0.46, 0.47, dorsal).p(2.4),
            rz(0.0, 0.03, -0.68, 0.58, 0.54, flank).p(2.6),
            rz(0.0, 0.07, -0.20, 0.64, 0.53, flank).p(2.8),
            rz(0.0, 0.11, 0.28, 0.60, 0.46, flank).p(2.9),
            rz(0.0, 0.13, 0.72, 0.52, 0.36, flank).p(2.8),
            rz(0.0, 0.11, 1.08, 0.39, 0.24, rim).p(2.6),
            rz(0.0, 0.06, 1.34, 0.20, 0.11, rim).p(2.2),
        ],
        32,
        true,
        true,
    );

    // Dorsal nuchal armor keel along the crown of the skull
    mesh.loft(
        &[
            rz(0.0, 0.44, -0.78, 0.18, 0.07, dorsal),
            rz(0.0, 0.52, -0.28, 0.22, 0.09, dorsal),
            rz(0.0, 0.50, 0.26, 0.19, 0.08, dorsal),
            rz(0.0, 0.42, 0.74, 0.13, 0.05, dorsal),
            rz(0.0, 0.28, 1.08, 0.06, 0.03, rim),
        ],
        14,
        true,
        true,
    );

    // Flared supraorbital brow ridges & cheek armor plates protecting the eyes
    for side in [-1.0, 1.0] {
        // Heavy predatory brow ridge
        mesh.loft(
            &[
                rz(side * 0.44, 0.28, 0.44, 0.12, 0.07, dorsal),
                rz(side * 0.49, 0.32, 0.72, 0.11, 0.075, dorsal),
                rz(side * 0.41, 0.27, 0.96, 0.08, 0.055, rim),
                rz(side * 0.30, 0.19, 1.14, 0.05, 0.035, rim),
            ],
            12,
            true,
            true,
        );
        // Suborbital cheek armor flange
        mesh.loft(
            &[
                rz(side * 0.56, 0.02, -0.45, 0.12, 0.18, flank),
                rz(side * 0.58, 0.04, 0.05, 0.11, 0.17, flank),
                rz(side * 0.50, 0.06, 0.52, 0.09, 0.13, flank),
                rz(side * 0.37, 0.05, 0.92, 0.06, 0.08, rim),
            ],
            12,
            true,
            true,
        );
    }

    mesh.paint(Mark::start(), |p, n, _| {
        let mottle = fbm3(p * 3.0, 3);
        let seam = srgb(0.08, 0.12, 0.13);
        let grooves = (p.z + p.y * 0.36 - p.x.abs() * 0.22 - 0.18)
            .abs()
            .min((p.z + p.y * 0.20 + p.x.abs() * 0.24 + 0.52).abs());
        let base = lerp_rgb(armored_dorsal(), armored_flank(), smooth(0.25, 0.72, mottle));
        let shaded = lerp_rgb(base, armored_belly(), smooth(0.05, -0.75, n.y) * 0.78);
        lerp_rgb(seam, shaded, smooth(0.014, 0.045, grooves))
    });
    mesh.finish_raw()
}

/// Iconic upper shearing gnathal fang-blades of *Dunkleosteus*.
pub fn armor_fang_mesh() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_PLAIN);
    let ivory = bone_ivory();
    for side in [-1.0, 1.0] {
        // Posterior shearing blade
        mesh.loft(
            &[
                rz(side * 0.38, -0.02, 0.56, 0.055, 0.085, ivory),
                rz(side * 0.33, -0.07, 0.88, 0.052, 0.095, ivory),
                rz(side * 0.23, -0.14, 1.14, 0.046, 0.115, ivory),
                rz(side * 0.15, -0.22, 1.26, 0.024, 0.095, ivory),
                rz(side * 0.13, -0.27, 1.28, 0.008, 0.028, ivory),
            ],
            12,
            true,
            true,
        );
        // Anterior beak-like fang tip
        mesh.loft(
            &[
                rz(side * 0.09, -0.04, 1.20, 0.045, 0.065, ivory),
                rz(side * 0.08, -0.16, 1.29, 0.032, 0.075, ivory),
                rz(side * 0.07, -0.24, 1.31, 0.010, 0.025, ivory),
            ],
            10,
            true,
            true,
        );
    }
    mesh.finish_raw()
}

/// Recessed realistic predator eyes (returns `(iris_mesh, pupil_mesh)`).
pub fn armor_eye_mesh() -> (MeshData, MeshData) {
    let mut iris = MeshBuilder::new(MAT_PLAIN);
    let mut pupil = MeshBuilder::new(MAT_PLAIN);
    let amber = srgb(0.90, 0.60, 0.16);
    let black = srgb(0.02, 0.03, 0.04);
    for side in [-1.0, 1.0] {
        let eye = Vec3::new(side * 0.492, 0.190, 0.76);
        let dir = Vec3::new(side * 0.88, 0.03, 0.47).normalize();
        iris.cyl(eye - dir * 0.025, eye + dir * 0.048, 0.084, 0.072, 20, amber);
        pupil.cyl(
            eye + dir * 0.042,
            eye + dir * 0.062,
            0.046,
            0.034,
            18,
            black,
        );
    }
    (iris.finish_raw(), pupil.finish_raw())
}

pub fn armor() -> MeshData {
    let mut mesh = armor_shell_mesh();
    append_raw(&mut mesh, &armor_fang_mesh());
    let (iris, pupil) = armor_eye_mesh();
    append_raw(&mut mesh, &iris);
    append_raw(&mut mesh, &pupil);
    mesh
}

/// Lower jaw bone body (without fangs, for PBR material split).
pub fn jaw_bone_mesh() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let col = armored_flank();
    let belly = armored_belly();
    mesh.loft(
        &[
            rz(0.0, 0.01, -0.18, 0.34, 0.15, col),
            rz(0.0, -0.02, 0.18, 0.44, 0.17, col).p(3.2),
            rz(0.0, -0.03, 0.58, 0.38, 0.14, col).p(3.0),
            rz(0.0, 0.01, 0.90, 0.24, 0.10, belly).p(2.6),
            rz(0.0, 0.05, 1.02, 0.11, 0.06, belly),
        ],
        24,
        true,
        true,
    );
    mesh.paint(Mark::start(), |_, n, c| {
        lerp_rgb(c, belly, smooth(0.1, -0.75, n.y) * 0.72)
    });
    mesh.finish_raw()
}

/// Lower shearing gnathal fang-blades.
pub fn jaw_fang_mesh() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_PLAIN);
    let ivory = bone_ivory();
    for side in [-1.0, 1.0] {
        mesh.loft(
            &[
                rz(side * 0.32, 0.06, 0.18, 0.055, 0.075, ivory),
                rz(side * 0.29, 0.10, 0.56, 0.050, 0.090, ivory),
                rz(side * 0.20, 0.15, 0.86, 0.042, 0.095, ivory),
                rz(side * 0.12, 0.23, 0.98, 0.024, 0.085, ivory),
                rz(side * 0.10, 0.27, 1.00, 0.008, 0.022, ivory),
            ],
            12,
            true,
            true,
        );
    }
    mesh.finish_raw()
}

pub fn jaw() -> MeshData {
    let mut mesh = jaw_bone_mesh();
    append_raw(&mut mesh, &jaw_fang_mesh());
    mesh
}

fn countershade_skin(mesh: &mut MeshBuilder) {
    mesh.paint(Mark::start(), |p, n, _| {
        let dorsal = srgb(0.12, 0.23, 0.29);
        let flank = srgb(0.24, 0.37, 0.40);
        let belly = srgb(0.79, 0.77, 0.66);
        let mottle = fbm3(p * 2.2, 3);
        let stripes = (p.z * 9.5 + p.y * 2.5 + mottle * 4.5).sin() * 0.5 + 0.5;
        let upper = lerp_rgb(dorsal, flank, smooth(0.30, 0.72, mottle) * 0.65);
        let c = lerp_rgb(upper, belly, smooth(0.12, -0.78, n.y) * 0.82);
        let band_dark = 1.0 - stripes * (1.0 - smooth(-0.1, -0.6, n.y)) * 0.22;
        mul_rgb(c, band_dark)
    });
}

pub fn trunk() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let col = srgb(0.20, 0.33, 0.36);
    // Tuck forward into the thoracic armor collar for a seamless anatomical overlap
    mesh.loft(
        &[
            rz(0.0, 0.02, 0.36, 0.52, 0.50, col).p(2.5),
            rz(0.0, 0.01, -0.06, 0.49, 0.48, col).p(2.4),
            rz(0.0, -0.02, -0.52, 0.38, 0.41, col).p(2.3),
            rz(0.0, -0.02, -1.04, 0.25, 0.31, col).p(2.2),
            rz(0.0, -0.01, -1.62, 0.14, 0.20, col).p(2.1),
        ],
        28,
        true,
        true,
    );
    // Swept predatory dorsal fin with thick muscular base
    mesh.loft(
        &[
            ry(0.0, 0.26, -0.54, 0.095, 0.56, col),
            ry(0.0, 0.52, -0.72, 0.060, 0.44, col),
            ry(0.0, 0.80, -1.02, 0.028, 0.24, col),
            ry(0.0, 0.96, -1.24, 0.008, 0.045, col),
        ],
        14,
        true,
        true,
    );
    // Paired pelvic fins under the posterior belly
    for side in [-1.0, 1.0] {
        mesh.loft(
            &[
                rz(side * 0.14, -0.32, -0.68, 0.07, 0.06, col),
                rz(side * 0.30, -0.40, -0.88, 0.16, 0.035, col),
                rz(side * 0.40, -0.45, -1.12, 0.13, 0.018, col),
                rz(side * 0.44, -0.48, -1.26, 0.03, 0.007, col),
            ],
            10,
            true,
            true,
        );
    }
    countershade_skin(&mut mesh);
    mesh.finish_raw()
}

pub fn tail() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let col = srgb(0.22, 0.35, 0.38);
    // Muscular caudal peduncle
    mesh.loft(
        &[
            rz(0.0, 0.0, 0.22, 0.16, 0.22, col),
            rz(0.0, 0.0, -0.24, 0.11, 0.17, col),
            rz(0.0, 0.04, -0.60, 0.075, 0.14, col),
        ],
        20,
        true,
        true,
    );
    // Authentic heterocercal placoderm tail: long sweeping upper lobe, shorter lower lobe
    for (sign, height, sweep) in [(1.0, 1.06, 1.62), (-1.0, 0.56, 1.06)] {
        mesh.loft(
            &[
                ry(0.0, 0.02, -0.48, 0.082, 0.38, col),
                ry(0.0, sign * height * 0.40, -0.76, 0.044, 0.30, col),
                ry(0.0, sign * height * 0.76, -sweep * 0.78, 0.020, 0.16, col),
                ry(0.0, sign * height, -sweep, 0.006, 0.042, col),
            ],
            16,
            true,
            true,
        );
    }
    countershade_skin(&mut mesh);
    mesh.finish_raw()
}

pub fn fin() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let col = srgb(0.24, 0.36, 0.38);
    // Swept wing-like hydrodynamic pectoral fin with muscular root
    mesh.loft(
        &[
            rz(0.0, 0.02, 0.36, 0.13, 0.11, col),
            rz(0.26, -0.01, 0.12, 0.34, 0.075, col),
            rz(0.50, -0.05, -0.24, 0.44, 0.040, col),
            rz(0.74, -0.09, -0.66, 0.36, 0.018, col),
            rz(1.06, -0.12, -1.00, 0.05, 0.007, col),
        ],
        16,
        true,
        true,
    );
    countershade_skin(&mut mesh);
    mesh.finish_raw()
}

pub fn ammonoid() -> MeshData {
    let mut mesh = MeshBuilder::new(MAT_PLAIN);
    let shell = srgb(0.86, 0.66, 0.42);
    let copper = srgb(0.42, 0.22, 0.14);
    let rings: Vec<_> = (0..=152)
        .map(|i| {
            let t = i as f32 / 152.0;
            let a = (t - 1.0) * TAU * 2.55 - 0.54;
            let (s, c) = a.sin_cos();
            let radius = 0.62 * (t * 3.5 - 3.5).exp();
            let width = radius * 0.43 * (1.0 + 0.085 * (t * TAU * 58.0).sin());
            let stripe = (t * TAU * 21.0 + (t * 95.0).sin()).sin();
            Ring {
                c: Vec3::new(0.0, c, s) * radius,
                u: Vec3::X * width * 0.81,
                v: Vec3::new(0.0, c, s) * width,
                p: 2.0,
                col: lerp_rgb(shell, copper, smooth(0.25, 0.9, stripe) * 0.56),
            }
        })
        .collect();
    let mouth = rings.last().unwrap().c;
    mesh.loft(&rings, 22, true, true);
    mesh.mat(MAT_SKIN);
    let flesh = srgb(0.72, 0.28, 0.22);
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
    let mut mesh = MeshBuilder::new(MAT_STONE);
    let dark = srgb(0.22, 0.29, 0.27);
    let shell = srgb(0.58, 0.46, 0.31);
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
    mesh.mat(MAT_PLAIN);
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
            srgb(0.08, 0.11, 0.10),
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
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let stem = srgb(0.56, 0.35, 0.19);
    let gold = srgb(0.92, 0.66, 0.30);
    let crown = Vec3::new(0.14, 1.24, 0.03);
    mesh.tube(
        &[
            Vec3::ZERO,
            Vec3::new(-0.025, 0.38, 0.04),
            Vec3::new(0.01, 0.74, 0.05),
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
            crown + dir * (t * 0.78) + Vec3::Y * (t * (1.42 - t) * 1.12) + side * (t * t * 0.12)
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
    // Clean warm terracotta & rose-apricot Devonian tabulate/rugose coral colony
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let base = srgb(0.62, 0.30, 0.24);
    let tip = srgb(0.95, 0.64, 0.44);
    let polyp = srgb(0.84, 0.36, 0.32);
    for i in 0..47 {
        let a = i as f32 * 2.399_963;
        let r = (i as f32 / 47.0).sqrt();
        let root = Vec3::new(a.cos(), 0.0, a.sin()) * r;
        let length = 0.34 + (1.0 - r * 0.60) * (0.48 + hash2(i, 11) * 0.72);
        let end = root * 1.18 + Vec3::Y * length;
        let width = 0.076 + hash2(i, 47) * 0.065;
        mesh.tube_c(
            &[
                (root * 0.80, width * 1.25, base),
                (root + Vec3::Y * length * 0.48, width, lerp_rgb(base, polyp, 0.5)),
                (end - Vec3::Y * 0.035, width * 0.90, tip),
                (end, width * 0.84, tip),
            ],
            10,
            false,
        );
        mesh.cyl(
            end - Vec3::Y * 0.018,
            end - Vec3::Y * 0.012,
            width * 0.68,
            width * 0.68,
            10,
            mul_rgb(polyp, 0.72),
        );
    }
    mesh.finish_raw()
}

pub fn sponge() -> MeshData {
    // Vibrant golden-amber & plum-throated Devonian barrel/tube sponges
    let mut mesh = MeshBuilder::new(MAT_SKIN);
    let base = srgb(0.46, 0.24, 0.28);
    let gold = srgb(0.92, 0.64, 0.26);
    let rim = srgb(0.98, 0.82, 0.46);
    for (x, z, h, width) in [
        (0.0, 0.0, 1.56, 0.38),
        (-0.44, 0.20, 0.98, 0.29),
        (0.38, 0.30, 1.20, 0.31),
        (0.38, -0.36, 0.74, 0.24),
    ] {
        mesh.loft(
            &[
                ry(x, 0.0, z, width * 0.46, width * 0.46, base),
                ry(x, h * 0.44, z, width * 0.78, width * 0.74, gold),
                ry(x, h * 0.86, z, width, width * 0.85, gold).tilt(Quat::from_rotation_z(x * 0.58)),
                ry(x, h, z, width * 0.86, width * 0.74, rim).tilt(Quat::from_rotation_z(x * 0.58)),
                ry(x, h - 0.075, z, width * 0.58, width * 0.52, base)
                    .tilt(Quat::from_rotation_z(x * 0.58)),
                ry(x, h - 0.24, z, width * 0.50, width * 0.46, base),
            ],
            24,
            true,
            true,
        );
    }
    mesh.paint(Mark::start(), |p, _, col| {
        mul_rgb(col, 0.74 + smooth(0.24, 0.76, fbm3(p * 18.0, 3)) * 0.38)
    });
    mesh.finish_raw()
}

/// Underside water surface viewed from below (top-facing ocean surface uses `MeshId::WaterLabSea`).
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

fn append_raw(dst: &mut MeshData, src: &MeshData) {
    let base = dst.vertices.len() as u16;
    dst.vertices.extend_from_slice(&src.vertices);
    dst.indices.extend(src.indices.iter().map(|&i| i + base));
}
