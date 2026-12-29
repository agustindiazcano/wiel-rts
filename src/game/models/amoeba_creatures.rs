//! Procedural 3D creature and nest-cocoon meshes for CHIMERA OUTBREAK (`MapId::Amoeba`).
//!
//! All creatures face `+Z`. Grounded terrestrial/amphibious meshes rest cleanly at `Y = 0`,
//! swimming/flying creatures are centered vertically around `Y = 0`, and `wall_cocoon` is
//! centered vertically around `Y = 0` (`-0.92..+0.93 m`) with its open face toward `+Z` and
//! wall-anchoring resin strands extending toward `-Z`.

use std::f32::consts::PI;

use glam::{Quat, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Swept tapered fin/wing lobe along an arbitrary sequence of cross-section rings.
fn swept_fin(b: &mut MeshBuilder, pts: &[(Vec3, Vec3, Vec3, Rgb)], sides: usize) {
    let rings: Vec<Ring> = pts
        .iter()
        .map(|&(c, u, v, col)| Ring { c, u, v, p: 2.2, col })
        .collect();
    b.loft(&rings, sides, true, true);
}

/// Alien aquatic/amphibious chimera organism (~1.4 m long along `+Z`, grounded around `Y = 0`).
///
/// Features a sleek glossy organic teardrop mantle (`MAT_CHITIN`), lateral gill-fin flanges,
/// an undulating dorsal fin crest, a glowing bioluminescent cyan-lime nucleus and eyespots
/// (`MAT_GLOW`), and 4 splayed organic swim-tendrils trailing behind.
pub fn amoeba() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let deep = srgb(0.06, 0.19, 0.24);
    let mid = srgb(0.11, 0.42, 0.44);
    let flank = srgb(0.18, 0.64, 0.56);
    let belly = srgb(0.30, 0.58, 0.54);
    let ridge = srgb(0.16, 0.78, 0.66);
    let glow_core = [0.22, 1.0, 0.72];
    let glow_eye = [0.48, 1.0, 0.30];

    // Sleek glossy teardrop mantle: z = -0.44 .. +0.62, belly resting just above Y = 0.
    let m_body = b.mark();
    let body_rings = [
        rz(0.0, 0.13, -0.44, 0.045, 0.042, deep),
        rz(0.0, 0.15, -0.30, 0.125, 0.092, deep),
        rz(0.0, 0.17, -0.10, 0.235, 0.148, mid),
        rz(0.0, 0.19, 0.10, 0.295, 0.178, mid),
        rz(0.0, 0.19, 0.26, 0.275, 0.166, mid),
        rz(0.0, 0.17, 0.42, 0.205, 0.126, deep),
        rz(0.0, 0.14, 0.54, 0.108, 0.074, deep),
        rz(0.0, 0.12, 0.62, 0.032, 0.028, deep),
    ];
    b.loft(&body_rings, 12, true, true);
    b.paint(m_body, |p, n, c| {
        let ripple = (p.z * 14.0 + p.x.abs() * 8.0).sin() * 0.5 + 0.5;
        let top = lerp_rgb(deep, flank, smooth(0.10, 0.85, n.y) * 0.55 + ripple * 0.22);
        let side_band = smooth(0.16, 0.29, p.x.abs()) * (1.0 - n.y.abs());
        let tinted = lerp_rgb(lerp_rgb(c, top, 0.75), ridge, side_band * 0.65);
        lerp_rgb(tinted, belly, smooth(-0.15, -0.75, n.y) * 0.75)
    });

    // Lateral undulating mantle flanges widening the aquatic silhouette.
    for s in [-1.0f32, 1.0] {
        let pts = [
            (v3(s * 0.21, 0.15, 0.34), v3(0.0, 0.0, 0.07), v3(0.0, 0.018, 0.0), mid),
            (v3(s * 0.34, 0.14, 0.18), v3(0.0, 0.0, 0.14), v3(0.0, 0.022, 0.0), flank),
            (v3(s * 0.37, 0.12, -0.02), v3(0.0, 0.0, 0.13), v3(0.0, 0.018, 0.0), ridge),
            (v3(s * 0.26, 0.12, -0.22), v3(0.0, 0.0, 0.07), v3(0.0, 0.012, 0.0), mid),
        ];
        swept_fin(&mut b, &pts, 6);
    }

    // Undulating dorsal fin crest running along the spine.
    let fin_stations: [(f32, f32, f32, f32); 7] = [
        (-0.42, 0.18, 0.040, 0.010),
        (-0.28, 0.25, 0.082, 0.013),
        (-0.12, 0.31, 0.112, 0.016),
        (0.04, 0.34, 0.118, 0.017),
        (0.18, 0.34, 0.095, 0.016),
        (0.30, 0.31, 0.062, 0.013),
        (0.40, 0.26, 0.028, 0.009),
    ];
    let m_fin = b.mark();
    let fin_rings: Vec<Ring> = fin_stations
        .iter()
        .enumerate()
        .map(|(k, &(z, cy, hy, hx))| {
            let sway = ((k as f32 * 1.15).sin()) * 0.024;
            rz(sway, cy, z, hx, hy, mid)
        })
        .collect();
    b.loft(&fin_rings, 6, true, true);
    b.paint(m_fin, |p, _, c| lerp_rgb(c, ridge, smooth(0.24, 0.44, p.y)));

    // 4 splayed organic swim-tendrils trailing behind (-Z).
    let tendril_specs: [(f32, f32, f32); 4] = [
        (-1.0, 0.34, -0.74), // outer left
        (-0.38, 0.14, -0.78), // inner left
        (0.38, 0.14, -0.78), // inner right
        (1.0, 0.34, -0.74), // outer right
    ];
    let mut tips = [Vec3::ZERO; 4];
    for (idx, &(side, spread, end_z)) in tendril_specs.iter().enumerate() {
        let sgn = side.signum();
        let outer = side.abs() > 0.6;
        let root_x = if outer { sgn * 0.13 } else { sgn * 0.045 };
        let root_z = if outer { -0.28 } else { -0.36 };
        let path: Vec<(Vec3, f32, Rgb)> = (0..=4)
            .map(|i| {
                let t = i as f32 / 4.0;
                let wave = (t * PI * 1.35 + idx as f32 * 1.1).sin() * 0.045 * t;
                let x = root_x + sgn * spread * t.powf(0.85) + wave;
                let y = 0.13 - 0.045 * t + (t * PI).sin() * 0.04;
                let z = root_z + (end_z - root_z) * t;
                let r = (if outer { 0.042 } else { 0.048 }) * (1.0 - 0.78 * t) + 0.008;
                let col = lerp_rgb(deep, flank, t * 0.85);
                (v3(x, y, z), r, col)
            })
            .collect();
        tips[idx] = path[4].0;
        b.tube_c(&path, 6, true);
    }

    // Glowing bioluminescent cyan-lime nucleus, dorsal nodes, eyespots, and tendril tips.
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 0.31, 0.14), v3(0.115, 0.072, 0.155), 2.0, Quat::IDENTITY, 10, glow_core);
    for s in [-1.0f32, 1.0] {
        // Lateral bioluminescent nodes along the mantle
        b.blob(v3(s * 0.135, 0.255, -0.05), v3(0.046, 0.032, 0.068), 2.0, Quat::from_rotation_y(s * 0.25), 6, glow_core);
        // Primary and secondary forward eyespots
        b.blob(v3(s * 0.115, 0.228, 0.435), v3(0.036, 0.026, 0.042), 2.0, Quat::IDENTITY, 6, glow_eye);
        b.blob(v3(s * 0.165, 0.205, 0.345), v3(0.024, 0.018, 0.028), 2.0, Quat::IDENTITY, 6, glow_eye);
    }
    for tip in tips {
        b.blob(tip, Vec3::splat(0.024), 2.0, Quat::IDENTITY, 6, glow_eye);
    }

    b.finish()
}

/// Lake trout / carp (~0.75 m long along `+Z`, vertically centered around `Y = 0`).
///
/// Includes a streamlined speckled body, forked caudal tail fin, dorsal and adipose fins,
/// paired pectoral/pelvic fins, anal fin, and contrasting eye dots.
pub fn fish() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let back = srgb(0.16, 0.25, 0.20);
    let flank = srgb(0.46, 0.56, 0.52);
    let stripe = srgb(0.72, 0.42, 0.44);
    let belly = srgb(0.78, 0.80, 0.74);
    let fin_col = srgb(0.34, 0.40, 0.32);
    let fin_tip = srgb(0.56, 0.46, 0.34);

    // Streamlined body: z = -0.24 (tail peduncle) .. +0.36 (snout).
    let m_body = b.mark();
    let body_rings = [
        rz(0.0, 0.0, -0.24, 0.014, 0.032, back),
        rz(0.0, 0.0, -0.15, 0.036, 0.068, flank),
        rz(0.0, 0.004, -0.04, 0.060, 0.104, flank),
        rz(0.0, 0.006, 0.08, 0.070, 0.114, flank),
        rz(0.0, 0.004, 0.19, 0.064, 0.098, flank),
        rz(0.0, 0.0, 0.27, 0.050, 0.072, back),
        rz(0.0, -0.004, 0.33, 0.030, 0.044, back),
        rz(0.0, -0.006, 0.36, 0.012, 0.018, back),
    ];
    b.loft(&body_rings, 12, true, true);
    b.paint(m_body, |p, n, _| {
        let spots = smooth(0.54, 0.72, fbm3(p * 34.0 + v3(3.1, 1.7, 0.0), 2));
        let top_c = lerp_rgb(back, srgb(0.07, 0.10, 0.08), spots * 0.75);
        let lat = (-((p.y - 0.005) / 0.038).powi(2)).exp() * smooth(-0.22, -0.05, p.z) * smooth(0.28, 0.16, p.z);
        let side_c = lerp_rgb(flank, stripe, lat * 0.62);
        let c = lerp_rgb(side_c, top_c, smooth(0.10, 0.72, n.y));
        lerp_rgb(c, belly, smooth(-0.12, -0.72, n.y))
    });

    // Forked caudal tail fin: upper and lower swept lobes extending back to z = -0.39.
    for sy in [-1.0f32, 1.0] {
        let pts = [
            (v3(0.0, sy * 0.014, -0.22), v3(0.011, 0.0, 0.0), v3(0.0, 0.024, 0.0), back),
            (v3(0.0, sy * 0.062, -0.31), v3(0.007, 0.0, 0.0), v3(0.0, 0.032, 0.0), fin_col),
            (v3(0.0, sy * 0.114, -0.39), v3(0.004, 0.0, 0.0), v3(0.0, 0.014, 0.0), fin_tip),
        ];
        swept_fin(&mut b, &pts, 6);
    }

    // Swept dorsal fin on top + small adipose fin near the tail.
    swept_fin(
        &mut b,
        &[
            (v3(0.0, 0.098, 0.02), v3(0.010, 0.0, 0.0), v3(0.0, 0.0, 0.082), back),
            (v3(0.0, 0.154, -0.02), v3(0.006, 0.0, 0.0), v3(0.0, 0.0, 0.066), fin_col),
            (v3(0.0, 0.194, -0.06), v3(0.003, 0.0, 0.0), v3(0.0, 0.0, 0.032), fin_tip),
        ],
        6,
    );
    b.bx_rot(v3(0.0, 0.074, -0.155), v3(0.010, 0.034, 0.044), Quat::from_rotation_x(-0.42), fin_col);

    // Paired pectoral fins + pelvic fins + anal fin.
    for s in [-1.0f32, 1.0] {
        swept_fin(
            &mut b,
            &[
                (v3(s * 0.052, -0.044, 0.145), v3(0.0, 0.0, 0.032), v3(0.0, 0.008, 0.0), fin_col),
                (v3(s * 0.112, -0.068, 0.085), v3(0.0, 0.0, 0.038), v3(0.0, 0.006, 0.0), fin_col),
                (v3(s * 0.162, -0.086, 0.028), v3(0.0, 0.0, 0.016), v3(0.0, 0.003, 0.0), fin_tip),
            ],
            6,
        );
        b.bx_rot(
            v3(s * 0.042, -0.095, -0.01),
            v3(0.052, 0.009, 0.034),
            Quat::from_euler(glam::EulerRot::YXZ, s * -0.45, 0.25, s * -0.55),
            fin_tip,
        );
    }
    b.bx_rot(v3(0.0, -0.072, -0.14), v3(0.010, 0.046, 0.054), Quat::from_rotation_x(0.45), fin_col);

    // Eye dots (bright iris + dark pupil discs).
    b.mat(MAT_PLAIN);
    let iris = srgb(0.84, 0.74, 0.34);
    let pupil = srgb(0.05, 0.05, 0.06);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.040, 0.025, 0.268), v3(s * 0.056, 0.025, 0.268), 0.018, 0.015, 8, iris);
        b.cyl(v3(s * 0.055, 0.025, 0.270), v3(s * 0.061, 0.025, 0.270), 0.011, 0.008, 6, pupil);
    }

    b.finish()
}

/// Pond frog (~0.38 m long along `+Z`, grounded at `Y = 0`).
///
/// Squat mottled green body, bulging eyes perched on top of the head, powerful Z-folded
/// hind legs with webbed toes, and sturdy splayed front legs.
pub fn frog() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let green = srgb(0.22, 0.44, 0.16);
    let moss = srgb(0.34, 0.56, 0.20);
    let spot = srgb(0.11, 0.20, 0.09);
    let belly = srgb(0.70, 0.72, 0.46);

    // Squat hunched body: z = -0.155 (rump) .. +0.205 (snout).
    let m_body = b.mark();
    let body_rings = [
        rz(0.0, 0.058, -0.155, 0.048, 0.036, green),
        rz(0.0, 0.078, -0.105, 0.096, 0.062, green),
        rz(0.0, 0.096, -0.025, 0.112, 0.074, moss),
        rz(0.0, 0.106, 0.055, 0.104, 0.068, moss),
        rz(0.0, 0.104, 0.125, 0.088, 0.054, green),
        rz(0.0, 0.094, 0.178, 0.058, 0.036, green),
        rz(0.0, 0.084, 0.208, 0.024, 0.018, green),
    ];
    b.loft(&body_rings, 12, true, true);
    b.paint(m_body, |p, n, c| {
        let mottle = smooth(0.50, 0.68, fbm3(p * 26.0 + v3(4.0, 0.0, 2.0), 3));
        let top = lerp_rgb(lerp_rgb(c, moss, smooth(0.2, 0.85, n.y) * 0.45), spot, mottle * 0.78);
        lerp_rgb(top, belly, smooth(-0.10, -0.68, n.y))
    });

    // Bulging frog eyes perched high on top of the head.
    let iris = srgb(0.86, 0.68, 0.16);
    let pupil = srgb(0.05, 0.05, 0.05);
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_SKIN);
        b.blob(v3(s * 0.052, 0.158, 0.108), v3(0.028, 0.030, 0.030), 2.0, Quat::IDENTITY, 8, moss);
        b.mat(MAT_PLAIN);
        b.blob(v3(s * 0.059, 0.162, 0.120), v3(0.020, 0.021, 0.021), 2.0, Quat::IDENTITY, 6, iris);
        b.cyl(
            v3(s * 0.065, 0.163, 0.126),
            v3(s * 0.077, 0.163, 0.136),
            0.012,
            0.009,
            6,
            pupil,
        );
    }

    // Folded powerful hind legs + webbed feet resting at Y = 0.
    b.mat(MAT_SKIN);
    for s in [-1.0f32, 1.0] {
        let hip = v3(s * 0.062, 0.072, -0.115);
        let knee = v3(s * 0.145, 0.102, -0.015);
        let ankle = v3(s * 0.112, 0.032, -0.155);
        let foot = v3(s * 0.155, 0.012, -0.045);

        // Muscular thigh
        let thigh_dir = (knee - hip).normalize();
        let thigh_q = Quat::from_rotation_arc(Vec3::Z, thigh_dir);
        b.blob(hip.lerp(knee, 0.5), v3(0.042, 0.036, hip.distance(knee) * 0.58), 2.0, thigh_q, 8, green);
        // Folded lower shin
        b.tube_c(&[(knee, 0.032, moss), (knee.lerp(ankle, 0.5), 0.028, green), (ankle, 0.020, spot)], 6, true);
        // Grounded foot & 3 splayed toes
        b.cyl(ankle, foot, 0.017, 0.013, 5, green);
        for k in 0..3 {
            let spread = (k as f32 - 1.0) * 0.030;
            let tip = v3(foot.x + s * 0.032 + spread, 0.008, foot.z + 0.052 - spread.abs() * 0.4);
            b.cyl(foot, tip, 0.010, 0.005, 4, moss);
        }
        // Subtle webbing pad
        b.bx_rot(
            v3(foot.x + s * 0.016, 0.007, foot.z + 0.022),
            v3(0.048, 0.007, 0.046),
            Quat::from_rotation_y(s * 0.35),
            lerp_rgb(green, belly, 0.35),
        );

        // Front legs supporting the chest on Y = 0.
        let sh = v3(s * 0.082, 0.084, 0.068);
        let elbow = v3(s * 0.122, 0.056, 0.095);
        let hand = v3(s * 0.094, 0.012, 0.135);
        b.tube_c(&[(sh, 0.022, green), (elbow, 0.018, moss), (hand, 0.014, green)], 6, true);
        for k in 0..3 {
            let a = (k as f32 - 1.0) * 0.42;
            let tip = hand + v3(s * 0.008 + a * 0.032, -0.004, 0.034);
            b.cyl(hand, tip, 0.008, 0.004, 4, moss);
        }
    }

    b.finish_grounded()
}

/// Large marsh dragonfly (~0.42 m long along `+Z`, wingspan ~0.52 m, centered around `Y = 0`).
///
/// Segmented head, iridescent thorax, ringed slender abdomen, 6 tucked legs, and
/// 4 outstretched translucent-tinted wings with leading-edge spars.
pub fn insect() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let dark = srgb(0.09, 0.15, 0.16);
    let teal = srgb(0.14, 0.46, 0.42);
    let gold = srgb(0.74, 0.62, 0.22);
    let eye_col = srgb(0.24, 0.68, 0.56);

    // Head & wrap-around compound eyes.
    b.blob(v3(0.0, 0.012, 0.136), v3(0.028, 0.026, 0.026), 2.0, Quat::IDENTITY, 8, dark);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.026, 0.018, 0.146), v3(0.022, 0.026, 0.024), 2.0, Quat::from_rotation_y(s * 0.25), 8, eye_col);
    }
    b.bx(v3(0.0, -0.005, 0.158), v3(0.020, 0.014, 0.018), gold);

    // Muscular iridescent thorax.
    let m_th = b.mark();
    b.blob(v3(0.0, 0.014, 0.068), v3(0.044, 0.042, 0.064), 2.2, Quat::from_rotation_x(-0.18), 10, teal);
    b.paint(m_th, |p, n, c| {
        let stripe = ((p.z * 58.0 + p.y * 30.0).sin() * 0.5 + 0.5).powi(3);
        let top = lerp_rgb(c, gold, stripe * smooth(-0.2, 0.7, n.y) * 0.7);
        lerp_rgb(top, dark, smooth(0.0, -0.7, n.y) * 0.65)
    });

    // Long slender segmented abdomen: z = +0.012 .. -0.248.
    let mut abd = Vec::with_capacity(11);
    for k in 0..=10 {
        let t = k as f32 / 10.0;
        let z = 0.012 - t * 0.260;
        let y = 0.008 - 0.010 * (t * PI).sin();
        let bulge = if k % 2 == 0 { 1.12 } else { 0.88 };
        let r = (0.021 - 0.008 * t) * bulge;
        let col = if k % 2 == 0 { teal } else if k % 4 == 1 { gold } else { dark };
        abd.push((v3(0.0, y, z), r, col));
    }
    b.tube_c(&abd, 8, true);
    // Twin tail claspers (cerci).
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.006, 0.006, -0.244), v3(s * 0.016, 0.004, -0.266), 0.005, 0.002, 4, dark);
    }

    // 6 slender tucked legs beneath the thorax.
    for (pair, z0) in [(0usize, 0.095f32), (1, 0.066), (2, 0.038)] {
        let reach = 0.024 + pair as f32 * 0.012;
        for s in [-1.0f32, 1.0] {
            b.tube(
                &[
                    v3(s * 0.024, -0.016, z0),
                    v3(s * (0.048 + reach * 0.35), -0.044, z0 + 0.016),
                    v3(s * (0.030 + reach * 0.2), -0.066, z0 + 0.042),
                ],
                0.005,
                0.0025,
                4,
                dark,
            );
        }
    }

    // 4 outstretched translucent-tinted wings + dark leading spars.
    let wing_base = srgb(0.74, 0.88, 0.86);
    let wing_edge = srgb(0.50, 0.68, 0.60);
    let wing_tip = srgb(0.84, 0.78, 0.56);

    for &(is_fore, z_root, span, chord, z_sweep, y_base) in &[
        (true, 0.078f32, 0.262f32, 0.046f32, 0.032f32, 0.042f32),
        (false, 0.034f32, 0.238f32, 0.056f32, -0.042f32, 0.034f32),
    ] {
        for s in [-1.0f32, 1.0] {
            b.mat(MAT_PLAIN);
            let m_w = b.mark();
            let stations = [0.0f32, 0.28, 0.62, 0.88, 1.0];
            let rings: Vec<Ring> = stations
                .iter()
                .map(|&t| {
                    let x = s * (0.028 + span * t);
                    let y = y_base + 0.018 * t + (if is_fore { 0.008 } else { -0.004 }) * t * t;
                    let z = z_root + z_sweep * t;
                    let w = chord * (0.45 + 0.75 * (t * PI).sin()) * (1.0 - 0.55 * t * t);
                    let thick = 0.0045 * (1.0 - 0.55 * t);
                    Ring {
                        c: v3(x, y, z),
                        u: Vec3::Z * w.max(0.012),
                        v: Vec3::Y * thick.max(0.002),
                        p: 2.6,
                        col: lerp_rgb(wing_base, wing_tip, t * t * 0.65),
                    }
                })
                .collect();
            b.loft(&rings, 6, true, true);
            b.paint(m_w, |p, _, c| {
                let vein = ((p.x.abs() * 55.0).sin() * (p.z * 65.0).cos()).abs();
                lerp_rgb(c, wing_edge, smooth(0.65, 0.95, vein) * 0.35)
            });

            // Dark chitin leading-edge wing spar.
            b.mat(MAT_CHITIN);
            let lead_z = z_root + chord * 0.45;
            b.cyl(
                v3(s * 0.028, y_base + 0.003, lead_z),
                v3(s * (0.028 + span * 0.92), y_base + 0.018, lead_z + z_sweep * 0.92),
                0.0045,
                0.0025,
                4,
                dark,
            );
        }
    }

    b.finish()
}

/// Farm guard dog (~0.95 m long along `+Z`, grounded at `Y = 0`).
///
/// Sculpted torso with shepherd coat markings, neck with collar, snout, pointed ears,
/// 4 grounded legs with paws, and an alert raised curved tail.
pub fn dog() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let tan = srgb(0.58, 0.39, 0.21);
    let saddle = srgb(0.16, 0.12, 0.09);
    let cream = srgb(0.76, 0.65, 0.48);
    let dark = srgb(0.08, 0.07, 0.07);
    let collar = srgb(0.58, 0.12, 0.10);

    // Muscular shepherd torso: z = -0.30 (rump) .. +0.27 (chest).
    let m_body = b.mark();
    let body_rings = [
        rz(0.0, 0.46, -0.30, 0.072, 0.078, saddle),
        rz(0.0, 0.47, -0.22, 0.132, 0.138, tan),
        rz(0.0, 0.46, -0.10, 0.122, 0.132, tan),
        rz(0.0, 0.46, 0.04, 0.146, 0.166, tan),
        rz(0.0, 0.47, 0.17, 0.156, 0.174, tan),
        rz(0.0, 0.48, 0.25, 0.118, 0.130, cream),
        rz(0.0, 0.49, 0.29, 0.055, 0.062, cream),
    ];
    b.loft(&body_rings, 12, true, true);
    b.paint(m_body, |p, n, c| {
        let back_mask = smooth(0.18, 0.68, n.y) * smooth(0.22, -0.02, p.z);
        let c = lerp_rgb(c, saddle, back_mask * 0.90);
        let chest_belly = smooth(-0.15, -0.70, n.y) + smooth(0.14, 0.28, p.z) * 0.45;
        lerp_rgb(c, cream, chest_belly.clamp(0.0, 1.0) * 0.72)
    });

    // Neck & leather collar.
    b.tube_c(
        &[
            (v3(0.0, 0.51, 0.21), 0.112, tan),
            (v3(0.0, 0.58, 0.27), 0.098, tan),
            (v3(0.0, 0.65, 0.32), 0.084, tan),
        ],
        8,
        true,
    );
    b.mat(MAT_PLAIN);
    b.cyl(v3(0.0, 0.555, 0.245), v3(0.0, 0.595, 0.282), 0.108, 0.102, 10, collar);
    b.bx(v3(0.0, 0.505, 0.328), v3(0.028, 0.032, 0.012), srgb(0.80, 0.68, 0.28));

    // Head, dark muzzle snout, nose, eyes, and pointed alert ears.
    b.mat(MAT_SKIN);
    b.blob(v3(0.0, 0.685, 0.345), v3(0.090, 0.086, 0.104), 2.1, Quat::IDENTITY, 10, tan);
    b.loft(
        &[
            rz(0.0, 0.660, 0.405, 0.058, 0.052, saddle).p(2.4),
            rz(0.0, 0.654, 0.468, 0.044, 0.040, saddle).p(2.4),
            rz(0.0, 0.650, 0.516, 0.032, 0.028, saddle).p(2.4),
        ],
        8,
        true,
        true,
    );
    // Pointed shepherd ears.
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.056, 0.745, 0.322), v3(s * 0.078, 0.855, 0.342), 0.035, 0.006, 6, saddle);
    }
    b.mat(MAT_PLAIN);
    b.blob(v3(0.0, 0.664, 0.524), v3(0.024, 0.019, 0.018), 2.2, Quat::IDENTITY, 6, dark);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.055, 0.706, 0.418), Vec3::splat(0.018), 2.0, Quat::IDENTITY, 6, dark);
    }

    // 4 legs + grounded paws at Y = 0.
    b.mat(MAT_SKIN);
    for s in [-1.0f32, 1.0] {
        // Front leg
        b.tube_c(
            &[
                (v3(s * 0.105, 0.42, 0.195), 0.054, tan),
                (v3(s * 0.105, 0.26, 0.175), 0.040, tan),
                (v3(s * 0.105, 0.055, 0.198), 0.030, cream),
                (v3(s * 0.105, 0.022, 0.205), 0.028, cream),
            ],
            6,
            true,
        );
        b.blob(v3(s * 0.105, 0.022, 0.222), v3(0.038, 0.022, 0.052), 2.4, Quat::IDENTITY, 6, cream);

        // Muscular hind haunch + angled hock + paw
        b.blob(v3(s * 0.112, 0.41, -0.215), v3(0.056, 0.105, 0.088), 2.0, Quat::from_rotation_x(0.25), 8, tan);
        b.tube_c(
            &[
                (v3(s * 0.110, 0.36, -0.215), 0.052, tan),
                (v3(s * 0.110, 0.20, -0.278), 0.036, tan),
                (v3(s * 0.110, 0.055, -0.238), 0.029, cream),
                (v3(s * 0.110, 0.022, -0.232), 0.027, cream),
            ],
            6,
            true,
        );
        b.blob(v3(s * 0.110, 0.022, -0.212), v3(0.038, 0.022, 0.052), 2.4, Quat::IDENTITY, 6, cream);
    }

    // Alert raised curved tail.
    b.tube_c(
        &[
            (v3(0.0, 0.50, -0.29), 0.040, saddle),
            (v3(0.0, 0.60, -0.38), 0.044, saddle),
            (v3(0.0, 0.71, -0.435), 0.032, tan),
            (v3(0.0, 0.78, -0.415), 0.012, cream),
        ],
        6,
        true,
    );

    b.finish_grounded()
}

/// Black-and-white spotted Holstein farm cow (~1.9 m long along `+Z`, grounded at `Y = 0`).
///
/// Features a heavy spotted barrel torso, udder, thick neck, angular head with pink muzzle,
/// short curved ivory horns, floppy ears, 4 hooved legs, and a hanging tufted tail.
pub fn cow() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let white = srgb(0.88, 0.86, 0.80);
    let black = srgb(0.09, 0.09, 0.10);
    let pink = srgb(0.78, 0.54, 0.54);
    let horn = srgb(0.76, 0.70, 0.56);
    let hoof = srgb(0.14, 0.13, 0.12);

    // Heavy barrel torso: z = -0.78 (rump) .. +0.62 (brisket).
    let m_body = b.mark();
    let body_rings = [
        rz(0.0, 0.98, -0.78, 0.17, 0.17, white).p(2.4),
        rz(0.0, 0.99, -0.64, 0.30, 0.31, white).p(2.4),
        rz(0.0, 0.98, -0.42, 0.36, 0.36, white).p(2.3),
        rz(0.0, 0.96, -0.18, 0.39, 0.38, white).p(2.2),
        rz(0.0, 0.97, 0.06, 0.38, 0.38, white).p(2.2),
        rz(0.0, 1.00, 0.28, 0.35, 0.37, white).p(2.3),
        rz(0.0, 1.02, 0.46, 0.31, 0.35, white).p(2.4),
        rz(0.0, 0.96, 0.58, 0.23, 0.25, white).p(2.4),
        rz(0.0, 0.94, 0.64, 0.12, 0.14, white).p(2.4),
    ];
    b.loft(&body_rings, 14, true, true);
    b.paint(m_body, |p, _, _| {
        // Bold Holstein black-and-white patches across flanks, saddle, and rump.
        let patch_a = fbm3(p * 1.9 + v3(2.3, 0.7, -1.1), 3);
        let saddle = smooth(0.45, 0.53, patch_a);
        let rump_spot = smooth(0.32, 0.22, (p - v3(0.24, 1.05, -0.52)).length());
        let shoulder_spot = smooth(0.38, 0.24, (p - v3(-0.22, 1.04, 0.26)).length());
        let dark_amt = saddle.max(rump_spot).max(shoulder_spot);
        lerp_rgb(white, black, dark_amt)
    });

    // Udder tucked under the rear belly.
    b.blob(v3(0.0, 0.59, -0.34), v3(0.14, 0.105, 0.155), 2.0, Quat::IDENTITY, 8, pink);

    // Thick bovine neck & angular head with pink muzzle.
    b.loft(
        &[
            rz(0.0, 1.03, 0.52, 0.22, 0.25, black).p(2.3),
            rz(0.0, 1.09, 0.66, 0.19, 0.22, black).p(2.3),
            rz(0.0, 1.14, 0.77, 0.16, 0.18, black).p(2.3),
        ],
        10,
        true,
        true,
    );
    let m_head = b.mark();
    b.loft(
        &[
            rz(0.0, 1.18, 0.74, 0.145, 0.155, black).p(2.6),
            rz(0.0, 1.13, 0.87, 0.132, 0.135, black).p(2.6),
            rz(0.0, 1.03, 0.99, 0.112, 0.105, white).p(2.8),
            rz(0.0, 0.96, 1.08, 0.105, 0.088, pink).p(3.0),
        ],
        10,
        true,
        true,
    );
    b.paint(m_head, |p, n, _| {
        let blaze = smooth(0.068, 0.022, p.x.abs()) * smooth(0.15, 0.65, n.y);
        let head_col = lerp_rgb(black, white, blaze);
        lerp_rgb(head_col, pink, smooth(0.97, 1.04, p.z))
    });

    // Short curved ivory horns, floppy ears, and dark eyes.
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_PLAIN);
        b.tube(
            &[v3(s * 0.095, 1.27, 0.78), v3(s * 0.185, 1.31, 0.80), v3(s * 0.225, 1.39, 0.84)],
            0.028,
            0.008,
            5,
            horn,
        );
        b.blob(v3(s * 0.120, 1.14, 0.885), Vec3::splat(0.022), 2.0, Quat::IDENTITY, 6, black);
        b.mat(MAT_SKIN);
        b.blob(
            v3(s * 0.185, 1.20, 0.76),
            v3(0.086, 0.028, 0.044),
            2.2,
            Quat::from_euler(glam::EulerRot::YXZ, s * -0.25, 0.0, s * -0.35),
            6,
            black,
        );
    }

    // 4 sturdy hooved legs grounded cleanly at Y = 0.
    for s in [-1.0f32, 1.0] {
        let front_top = if s > 0.0 { white } else { black };
        let hind_top = if s > 0.0 { black } else { white };
        b.mat(MAT_SKIN);
        // Front leg
        b.tube_c(
            &[
                (v3(s * 0.21, 0.76, 0.43), 0.098, front_top),
                (v3(s * 0.21, 0.44, 0.44), 0.064, white),
                (v3(s * 0.21, 0.08, 0.44), 0.048, white),
            ],
            6,
            true,
        );
        // Hind leg
        b.tube_c(
            &[
                (v3(s * 0.22, 0.82, -0.54), 0.118, hind_top),
                (v3(s * 0.22, 0.46, -0.62), 0.068, white),
                (v3(s * 0.22, 0.08, -0.58), 0.050, white),
            ],
            6,
            true,
        );
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 0.21, 0.085, 0.44), v3(s * 0.21, 0.0, 0.44), 0.052, 0.060, 6, hoof);
        b.cyl(v3(s * 0.22, 0.085, -0.58), v3(s * 0.22, 0.0, -0.58), 0.054, 0.062, 6, hoof);
    }

    // Hanging tail with dark tufted switch.
    b.mat(MAT_SKIN);
    b.tube(
        &[v3(0.0, 1.02, -0.76), v3(0.0, 0.76, -0.84), v3(0.0, 0.44, -0.83), v3(0.0, 0.27, -0.82)],
        0.030,
        0.015,
        5,
        white,
    );
    b.blob(v3(0.0, 0.23, -0.82), v3(0.038, 0.078, 0.038), 2.0, Quat::IDENTITY, 6, black);

    b.finish_grounded()
}

/// Organic ribbed resin wall-cocoon shell (~1.1 m wide, ~1.85 m tall, vertically centered at `Y = 0`).
///
/// Opens slightly toward `+Z` so the bound human torso and head inside remain recognizable,
/// while thick crimson/chitin strands and glowing bioluminescent nutrient veins anchor backward
/// (`-Z`) into the underground cavern wall.
pub fn wall_cocoon() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let resin_dark = srgb(0.16, 0.06, 0.09);
    let resin_mid = srgb(0.32, 0.11, 0.14);
    let chitin_hi = srgb(0.48, 0.16, 0.19);
    let vein_glow = [0.22, 0.98, 0.72];

    // Sculpted ribbed resin back-cradle pressed against the cavern wall (-Z).
    let m_back = b.mark();
    b.blob(v3(0.0, 0.0, -0.26), v3(0.46, 0.88, 0.21), 2.3, Quat::IDENTITY, 12, resin_dark);
    b.sculpt(m_back, |p, n| {
        let ribs = (p.y * 22.0).sin() * 0.018 + (p.x * 16.0).cos() * 0.012;
        p + n * ribs
    });
    b.paint(m_back, |p, _, c| {
        let rib_hi = ((p.y * 22.0).sin() * 0.5 + 0.5).powi(2);
        lerp_rgb(c, resin_mid, rib_hi * 0.85)
    });

    // Lower cocoon pouch cradling the victim's legs while leaving the chest/head open.
    b.blob(v3(0.0, -0.62, -0.02), v3(0.38, 0.30, 0.24), 2.4, Quat::from_rotation_x(0.12), 10, resin_mid);

    // Overhanging organic cowl arching slightly above the victim's head.
    b.tube_c(
        &[
            (v3(-0.36, 0.58, -0.14), 0.085, resin_dark),
            (v3(-0.22, 0.82, 0.04), 0.100, resin_mid),
            (v3(0.0, 0.88, 0.10), 0.110, chitin_hi),
            (v3(0.22, 0.82, 0.04), 0.100, resin_mid),
            (v3(0.36, 0.58, -0.14), 0.085, resin_dark),
        ],
        7,
        true,
    );

    // Flanking vertical ribbed chitin side-lips framing the open front window (+Z).
    b.mat(MAT_CHITIN);
    for s in [-1.0f32, 1.0] {
        b.tube_c(
            &[
                (v3(s * 0.26, -0.84, -0.12), 0.075, resin_dark),
                (v3(s * 0.41, -0.44, 0.10), 0.098, resin_mid),
                (v3(s * 0.43, 0.04, 0.15), 0.104, chitin_hi),
                (v3(s * 0.40, 0.48, 0.08), 0.090, resin_mid),
                (v3(s * 0.28, 0.78, -0.10), 0.068, resin_dark),
            ],
            7,
            true,
        );
    }

    // Thick crimson/chitin binding ribs strapping across legs, waist, and shoulders (open across chest/face).
    for &(y, fwd_z, r_mid, tilt) in &[
        (-0.56f32, 0.25f32, 0.056f32, 0.06f32),
        (-0.24f32, 0.24f32, 0.052f32, -0.05f32),
        (0.02f32, 0.23f32, 0.050f32, 0.07f32),
        (0.46f32, 0.18f32, 0.042f32, -0.04f32),
    ] {
        b.tube_c(
            &[
                (v3(-0.42, y - tilt, -0.12), 0.044, resin_dark),
                (v3(-0.24, y - tilt * 0.4, fwd_z * 0.85), r_mid, resin_mid),
                (v3(0.0, y, fwd_z), r_mid * 0.92, chitin_hi),
                (v3(0.24, y + tilt * 0.4, fwd_z * 0.85), r_mid, resin_mid),
                (v3(0.42, y + tilt, -0.12), 0.044, resin_dark),
            ],
            6,
            true,
        );
    }

    // 6 thick crimson/chitin anchor strands rooting back into the cavern wall (-Z).
    for s in [-1.0f32, 1.0] {
        for &(y0, y1, spread) in &[(-0.52f32, -0.70f32, 0.54f32), (0.04, 0.08, 0.56), (0.52, 0.72, 0.52)] {
            b.tube_c(
                &[
                    (v3(s * 0.36, y0, 0.02), 0.064, chitin_hi),
                    (v3(s * (spread * 0.86), (y0 + y1) * 0.5, -0.18), 0.056, resin_mid),
                    (v3(s * spread, y1, -0.40), 0.048, resin_dark),
                    (v3(s * (spread * 0.94), y1, -0.58), 0.036, resin_dark),
                ],
                6,
                true,
            );
        }
    }

    // Bioluminescent nutrient veins snaking along the shell and anchoring into the wall.
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.tube_c(
            &[
                (v3(s * 0.30, -0.68, 0.14), 0.020, vein_glow),
                (v3(s * 0.45, -0.22, 0.16), 0.024, vein_glow),
                (v3(s * 0.44, 0.28, 0.12), 0.022, vein_glow),
                (v3(s * 0.36, 0.64, -0.16), 0.018, vein_glow),
                (v3(s * 0.46, 0.74, -0.48), 0.014, vein_glow),
            ],
            5,
            true,
        );
        b.tube_c(
            &[
                (v3(s * 0.32, -0.14, 0.18), 0.018, vein_glow),
                (v3(s * 0.50, -0.02, -0.06), 0.020, vein_glow),
                (v3(s * 0.54, 0.06, -0.48), 0.014, vein_glow),
            ],
            5,
            true,
        );
        // Nutrient nodules on the lower flanks.
        b.blob(v3(s * 0.38, -0.46, 0.16), v3(0.045, 0.062, 0.042), 2.0, Quat::IDENTITY, 6, vein_glow);
    }

    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(m: &MeshData) -> (Vec3, Vec3) {
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for v in &m.vertices {
            let p = Vec3::from_array(v.position);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        (lo, hi)
    }

    #[test]
    fn amoeba_creatures_budget_winding_and_dimensions() {
        let all: [(&str, MeshData); 7] = [
            ("amoeba", amoeba()),
            ("fish", fish()),
            ("frog", frog()),
            ("insect", insect()),
            ("dog", dog()),
            ("cow", cow()),
            ("wall_cocoon", wall_cocoon()),
        ];

        let mut failures = Vec::new();
        for (name, m) in &all {
            let tris = m.indices.len() / 3;
            let (mut good, mut bad, mut degen) = (0.0f32, 0.0f32, 0usize);
            for t in m.indices.chunks_exact(3) {
                let v: [&Vertex; 3] = [0, 1, 2].map(|k| &m.vertices[t[k] as usize]);
                let p = v.map(|v| Vec3::from_array(v.position));
                let n: Vec3 = v.iter().map(|v| Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32)).sum();
                let g = (p[1] - p[0]).cross(p[2] - p[0]);
                if g.length_squared() < 1e-14 {
                    degen += 1;
                    continue;
                }
                if g.dot(n) > 0.0 {
                    good += g.length();
                } else {
                    bad += g.length();
                }
            }
            let (lo, hi) = bounds(m);
            let ext = hi - lo;
            let bad_ratio = bad / (good + bad).max(1e-9);
            println!("{name:12}: {tris:4} tris, {:4} verts, degen={degen}, bad_ratio={bad_ratio:.4}, size=({:.2}, {:.2}, {:.2}), y=[{:.2}, {:.2}]",
                m.vertices.len(), ext.x, ext.y, ext.z, lo.y, hi.y);
            if m.vertices.is_empty() || m.indices.len() % 3 != 0 {
                failures.push(format!("{name}: malformed mesh"));
            }
            if tris >= 1_500 {
                failures.push(format!("{name}: {tris} tris >= 1,500"));
            }
            if !m.indices.iter().all(|&i| (i as usize) < m.vertices.len()) {
                failures.push(format!("{name}: index out of range"));
            }
            if !m.vertices.iter().all(|v| v.position.iter().all(|c| c.is_finite())) {
                failures.push(format!("{name}: NaN vertex"));
            }
            if degen != 0 {
                failures.push(format!("{name}: {degen} degenerate triangles"));
            }
            if bad > good * 0.02 {
                failures.push(format!("{name}: inverted winding {bad} of {}", good + bad));
            }
        }
        assert!(failures.is_empty(), "mesh checks failed:\n{}", failures.join("\n"));

        // Verify approximate target proportions & grounding
        let (_, am_ext) = { let (lo, hi) = bounds(&all[0].1); (lo, hi - lo) };
        assert!((1.25..=1.55).contains(&am_ext.z), "amoeba length {}", am_ext.z);
        let (_, fish_ext) = { let (lo, hi) = bounds(&all[1].1); (lo, hi - lo) };
        assert!((0.68..=0.82).contains(&fish_ext.z), "fish length {}", fish_ext.z);
        let (frog_lo, frog_hi) = bounds(&all[2].1);
        assert!((0.33..=0.44).contains(&(frog_hi.z - frog_lo.z)));
        assert!(frog_lo.y.abs() < 0.03, "frog not grounded: {}", frog_lo.y);
        let (_, ins_ext) = { let (lo, hi) = bounds(&all[3].1); (lo, hi - lo) };
        assert!((0.38..=0.48).contains(&ins_ext.z), "insect length {}", ins_ext.z);
        let (dog_lo, dog_hi) = bounds(&all[4].1);
        assert!((0.88..=1.05).contains(&(dog_hi.z - dog_lo.z)));
        assert!(dog_lo.y.abs() < 0.02, "dog not grounded: {}", dog_lo.y);
        let (cow_lo, cow_hi) = bounds(&all[5].1);
        assert!((1.80..=2.05).contains(&(cow_hi.z - cow_lo.z)));
        assert!(cow_lo.y.abs() < 0.02, "cow not grounded: {}", cow_lo.y);
        let (coc_lo, coc_hi) = bounds(&all[6].1);
        assert!((0.95..=1.25).contains(&(coc_hi.x - coc_lo.x)));
        assert!((1.75..=1.98).contains(&(coc_hi.y - coc_lo.y)));
    }
}
