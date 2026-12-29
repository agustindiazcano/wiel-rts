//! The four forms of the Alpha. Their legs, arms, jaws and tentacles are apart (`parts.rs`), placed every frame
//! by `amoeba/draw/rig.rs`. The larva is centered on its origin; the others stand on y = 0.

use super::*;

/// Teeth along a curve, pointing down.
pub(super) fn fangs(b: &mut MeshBuilder, spots: &[(Vec3, f32)], col: Rgb) {
    for &(p, h) in spots {
        b.cyl(p, p + v3(-p.x * 0.10, -h, 0.02), h * 0.24, 0.003, 5, col);
    }
}

/// Aquatic larva, 1.1 m: a soft mantle with a big head, feathery gills and wide side fins.
pub fn larva() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let deep = srgb(0.07, 0.22, 0.28);
    let mid = srgb(0.13, 0.46, 0.50);
    let edge = srgb(0.34, 0.80, 0.72);
    let belly = srgb(0.55, 0.78, 0.70);
    let glow = [0.22, 1.0, 0.76];
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 0.02, -0.52, 0.055, 0.050, deep),
            rz(0.0, 0.02, -0.34, 0.120, 0.105, deep),
            rz(0.0, 0.03, -0.12, 0.190, 0.150, mid),
            rz(0.0, 0.03, 0.08, 0.225, 0.175, mid),
            rz(0.0, 0.03, 0.26, 0.285, 0.200, mid),
            rz(0.0, 0.02, 0.42, 0.290, 0.180, mid),
            rz(0.0, 0.00, 0.54, 0.205, 0.120, deep),
            rz(0.0, -0.01, 0.60, 0.085, 0.050, deep),
        ],
        14,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let spots = smooth(0.52, 0.66, fbm3(p * 11.0, 2));
        let top = lerp_rgb(c, deep, smooth(0.2, 0.9, n.y) * 0.7);
        lerp_rgb(lerp_rgb(top, edge, spots * smooth(-0.2, 0.4, n.y) * 0.55), belly, smooth(-0.1, -0.7, n.y))
    });
    for s in [-1.0f32, 1.0] {
        // Wide fins that thin out to a pale edge
        swept_fin(
            &mut b,
            &[
                (v3(s * 0.18, 0.02, 0.10), v3(0.0, 0.0, 0.17), v3(0.0, 0.030, 0.0), mid),
                (v3(s * 0.36, 0.05, 0.02), v3(0.0, 0.0, 0.19), v3(0.0, 0.018, 0.0), mid),
                (v3(s * 0.52, 0.02, -0.12), v3(0.0, 0.0, 0.13), v3(0.0, 0.010, 0.0), edge),
                (v3(s * 0.62, -0.05, -0.26), v3(0.0, 0.0, 0.03), v3(0.0, 0.004, 0.0), edge),
            ],
            8,
        );
        // Feathery gills behind the head
        for k in 0..3 {
            let up = 0.10 + k as f32 * 0.09;
            let root = v3(s * (0.23 - k as f32 * 0.045), 0.10 + k as f32 * 0.045, 0.20);
            let mid_p = root + v3(s * 0.13, up, -0.10);
            let end = root + v3(s * 0.20, up * 1.35, -0.27);
            b.tube_c(&[(root, 0.026, mid), (mid_p, 0.020, edge), (end, 0.006, edge)], 5, true);
            for j in 0..3 {
                let p = root.lerp(mid_p, 0.4 + j as f32 * 0.3);
                b.cyl(p, p + v3(s * 0.02, 0.085, -0.06), 0.009, 0.002, 4, edge);
            }
        }
        // Lips of a wide mouth
        b.tube_c(&[(v3(0.0, -0.035, 0.605), 0.020, deep), (v3(s * 0.13, -0.045, 0.565), 0.022, deep), (v3(s * 0.23, -0.035, 0.46), 0.012, deep)], 5, true);
    }
    // Low fin along the back
    let fin: Vec<Ring> = [(-0.48f32, 0.09f32, 0.05f32), (-0.30, 0.17, 0.09), (-0.08, 0.22, 0.10), (0.10, 0.23, 0.05), (0.20, 0.22, 0.015)]
        .iter()
        .map(|&(z, y, h)| rz(0.0, y, z, 0.010, h, edge))
        .collect();
    b.loft(&fin, 6, true, true);
    b.mat(MAT_GLOW);
    // The nucleus seen through the back, and four eyes
    b.blob(v3(0.0, 0.175, 0.12), v3(0.075, 0.050, 0.120), 2.0, Quat::IDENTITY, 10, glow);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.205, 0.115, 0.44), v3(0.050, 0.046, 0.054), 2.0, Quat::IDENTITY, 8, [0.62, 1.0, 0.36]);
        b.blob(v3(s * 0.105, 0.135, 0.50), Vec3::splat(0.024), 2.0, Quat::IDENTITY, 6, [0.62, 1.0, 0.36]);
        for k in 0..3 {
            b.blob(v3(s * (0.165 - 0.030 * k as f32), 0.105, -0.06 - 0.13 * k as f32), v3(0.018, 0.014, 0.030), 2.0, Quat::IDENTITY, 6, glow);
        }
    }
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.225, 0.125, 0.478), v3(0.020, 0.030, 0.020), 2.0, Quat::IDENTITY, 6, [0.01; 3]);
    }
    b.finish()
}

/// Amphibious stalker, 2 m without its tail: a low body like a salamander with a sail on the back and a flat head.
pub fn stalker() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let dark = srgb(0.11, 0.17, 0.10);
    let olive = srgb(0.28, 0.38, 0.17);
    let band = srgb(0.62, 0.60, 0.20);
    let belly = srgb(0.68, 0.62, 0.42);
    let sail = srgb(0.72, 0.34, 0.12);
    let bone = srgb(0.84, 0.78, 0.60);
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 0.46, -0.84, 0.105, 0.105, dark),
            rz(0.0, 0.49, -0.62, 0.185, 0.170, olive),
            rz(0.0, 0.49, -0.34, 0.190, 0.190, olive),
            rz(0.0, 0.50, -0.02, 0.235, 0.215, olive),
            rz(0.0, 0.53, 0.28, 0.270, 0.225, olive),
            rz(0.0, 0.57, 0.50, 0.205, 0.180, olive),
            rz(0.0, 0.61, 0.66, 0.170, 0.145, olive),
        ],
        14,
        true,
        true,
    );
    // Flat head, wide as a shovel
    b.loft(
        &[
            rz(0.0, 0.63, 0.60, 0.165, 0.130, olive),
            rz(0.0, 0.66, 0.76, 0.265, 0.125, olive).p(2.4),
            rz(0.0, 0.65, 0.92, 0.275, 0.100, olive).p(2.5),
            rz(0.0, 0.625, 1.08, 0.205, 0.070, olive).p(2.4),
            rz(0.0, 0.61, 1.18, 0.090, 0.036, dark),
        ],
        14,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let stripe = smooth(0.35, 0.75, (p.z * 13.0 + fbm3(p * 7.0, 2) * 3.0).sin()) * smooth(-0.1, 0.4, n.y);
        let c = lerp_rgb(lerp_rgb(c, dark, smooth(0.45, 0.95, n.y) * 0.75), band, stripe * 0.65);
        lerp_rgb(c, belly, smooth(-0.1, -0.7, n.y))
    });
    // Sail: spines with skin between them
    let spines: [(f32, f32, f32); 8] = [(-0.70, 0.60, 0.10), (-0.52, 0.64, 0.24), (-0.34, 0.66, 0.36), (-0.15, 0.68, 0.44), (0.04, 0.70, 0.45), (0.22, 0.72, 0.36), (0.38, 0.72, 0.22), (0.50, 0.71, 0.08)];
    let skin: Vec<Ring> = spines.iter().map(|&(z, y, h)| rz(0.0, y + h * 0.38, z - h * 0.15, 0.008, h * 0.48, sail)).collect();
    let m = b.mark();
    b.loft(&skin, 8, true, true);
    b.paint(m, |p, _, c| lerp_rgb(dark, c, smooth(0.62, 0.92, p.y)));
    for &(z, y, h) in &spines {
        b.tube_c(&[(v3(0.0, y - 0.04, z), 0.022, dark), (v3(0.0, y + h * 0.55, z - h * 0.16), 0.014, dark), (v3(0.0, y + h * 1.05, z - h * 0.42), 0.004, bone)], 5, true);
    }
    for s in [-1.0f32, 1.0] {
        // Frill of gills on the neck and brow over the eye
        for k in 0..3 {
            let at = v3(s * 0.19, 0.60 - k as f32 * 0.06, 0.60 - k as f32 * 0.05);
            swept_fin(&mut b, &[(at, v3(0.0, 0.05, 0.0), v3(0.0, 0.0, 0.014), sail), (at + v3(s * 0.12, 0.03, -0.09), v3(0.0, 0.04, 0.0), v3(0.0, 0.0, 0.008), sail), (at + v3(s * 0.19, 0.06, -0.21), v3(0.0, 0.012, 0.0), v3(0.0, 0.0, 0.004), band)], 6);
        }
        b.tube_c(&[(v3(s * 0.13, 0.735, 1.00), 0.022, dark), (v3(s * 0.20, 0.775, 0.88), 0.034, dark), (v3(s * 0.23, 0.76, 0.72), 0.014, dark)], 6, true);
        // Shoulders and hips
        b.blob(v3(s * 0.21, 0.52, 0.33), v3(0.115, 0.135, 0.150), 2.0, Quat::IDENTITY, 9, olive);
        b.blob(v3(s * 0.16, 0.50, -0.58), v3(0.115, 0.135, 0.165), 2.0, Quat::IDENTITY, 9, olive);
        fangs(&mut b, &[(v3(s * 0.20, 0.60, 0.96), 0.060), (v3(s * 0.165, 0.595, 1.05), 0.085), (v3(s * 0.10, 0.59, 1.12), 0.055), (v3(s * 0.035, 0.59, 1.155), 0.045)], bone);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        b.blob(v3(s * 0.212, 0.725, 0.90), v3(0.032, 0.030, 0.046), 2.0, Quat::IDENTITY, 8, [1.0, 0.74, 0.16]);
        b.blob(v3(s * 0.115, 0.725, 1.02), Vec3::splat(0.018), 2.0, Quat::IDENTITY, 6, [1.0, 0.74, 0.16]);
        for k in 0..5 {
            let z = 0.24 - k as f32 * 0.22;
            b.blob(v3(s * (0.262 - 0.022 * k as f32), 0.54, z), v3(0.014, 0.020, 0.044), 2.0, Quat::IDENTITY, 6, [0.40, 1.0, 0.42]);
        }
    }
    b.finish()
}

/// Chimera predator, 1.9 m at the hump: a heavy chest over long arms, plates on the back with light between them and a head like a wedge.
pub fn predator() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let black = srgb(0.10, 0.06, 0.07);
    let red = srgb(0.40, 0.08, 0.09);
    let raw = srgb(0.62, 0.20, 0.17);
    let bone = srgb(0.86, 0.78, 0.62);
    let ember = [1.0, 0.24, 0.10];
    let ring = |y: f32, z: f32, rx: f32, ry_: f32, turn: f32, col: Rgb| rz(0.0, y, z, rx, ry_, col).tilt(Quat::from_rotation_x(turn));
    let m = b.mark();
    b.loft(
        &[
            ring(0.88, -0.92, 0.15, 0.16, 0.2, black),
            ring(0.96, -0.72, 0.27, 0.27, 0.1, red),
            ring(1.03, -0.42, 0.25, 0.27, -0.1, red),
            ring(1.16, -0.08, 0.35, 0.36, -0.2, red),
            ring(1.28, 0.26, 0.47, 0.44, -0.1, red),
            ring(1.32, 0.52, 0.40, 0.38, 0.1, red),
            ring(1.34, 0.74, 0.25, 0.27, 0.2, black),
            ring(1.35, 0.92, 0.20, 0.21, 0.2, black),
        ],
        16,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let sinew = smooth(0.2, 0.9, (p.x.atan2(p.y - 1.1) * 9.0 + p.z * 5.0).sin());
        let c = lerp_rgb(c, raw, sinew * 0.55 * (1.0 - smooth(0.3, 0.8, n.y)));
        lerp_rgb(c, black, smooth(0.25, 0.85, n.y) * 0.9)
    });
    // Ribs that show on the flanks
    for s in [-1.0f32, 1.0] {
        for k in 0..5 {
            let z = 0.34 - k as f32 * 0.155;
            let w = 0.455 - k as f32 * 0.036;
            let y = 1.24 - k as f32 * 0.040;
            b.tube_c(&[(v3(s * w * 0.80, y + 0.24, z - 0.04), 0.016, bone), (v3(s * (w + 0.02), y + 0.02, z), 0.026, bone), (v3(s * w * 0.72, y - 0.27, z + 0.07), 0.012, bone)], 5, true);
        }
        b.blob(v3(s * 0.42, 1.36, 0.36), v3(0.21, 0.24, 0.25), 2.0, Quat::IDENTITY, 10, red);
        b.blob(v3(s * 0.23, 0.96, -0.70), v3(0.17, 0.22, 0.25), 2.0, Quat::IDENTITY, 10, red);
    }
    // Plates one over the other, with spines, from the neck to the hips
    for (k, &(y, z, w)) in [(1.66f32, 0.44f32, 0.36f32), (1.67, 0.20, 0.40), (1.55, -0.06, 0.35), (1.38, -0.32, 0.29), (1.26, -0.56, 0.25), (1.13, -0.78, 0.19)].iter().enumerate() {
        let q = Quat::from_rotation_x(0.34 - k as f32 * 0.02);
        b.blob(v3(0.0, y - 0.04, z), v3(w, 0.075, 0.18), 2.3, q, 10, black);
        let h = 0.30 - (k as f32 - 1.5).abs() * 0.05;
        b.tube_c(&[(v3(0.0, y, z), 0.055, black), (v3(0.0, y + h * 0.7, z - h * 0.45), 0.032, black), (v3(0.0, y + h, z - h * 1.1), 0.004, bone)], 6, true);
    }
    // Head: long wedge, crest swept back, cheeks
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 1.38, 0.84, 0.20, 0.17, black),
            rz(0.0, 1.45, 1.00, 0.235, 0.165, red).p(2.3),
            rz(0.0, 1.42, 1.22, 0.190, 0.125, red).p(2.4),
            rz(0.0, 1.35, 1.46, 0.130, 0.085, black).p(2.5),
            rz(0.0, 1.30, 1.62, 0.060, 0.045, black),
        ],
        12,
        true,
        true,
    );
    b.paint(m, |_, n, c| lerp_rgb(c, black, smooth(0.0, 0.7, n.y) * 0.85));
    for s in [-1.0f32, 1.0] {
        b.tube_c(&[(v3(s * 0.13, 1.54, 1.02), 0.060, black), (v3(s * 0.25, 1.70, 0.78), 0.046, black), (v3(s * 0.30, 1.90, 0.46), 0.006, bone)], 6, true);
        b.tube_c(&[(v3(s * 0.20, 1.44, 0.98), 0.045, black), (v3(s * 0.37, 1.47, 0.80), 0.032, black), (v3(s * 0.48, 1.56, 0.56), 0.005, bone)], 6, true);
        fangs(&mut b, &[(v3(s * 0.175, 1.31, 1.20), 0.09), (v3(s * 0.15, 1.29, 1.32), 0.11), (v3(s * 0.12, 1.28, 1.43), 0.17), (v3(s * 0.075, 1.27, 1.53), 0.11), (v3(s * 0.025, 1.27, 1.59), 0.08)], bone);
    }
    b.mat(MAT_GLOW);
    for s in [-1.0f32, 1.0] {
        for (x, y, z, r) in [(0.180f32, 1.500f32, 1.13f32, 0.034f32), (0.150, 1.485, 1.25, 0.025), (0.205, 1.440, 1.17, 0.018)] {
            b.blob(v3(s * x, y, z), v3(r, r * 0.7, r * 1.5), 2.0, Quat::from_rotation_x(0.3), 7, ember);
        }
        // Light between the plates
        for (y, z, w) in [(1.60f32, 0.32f32, 0.30f32), (1.58, 0.07, 0.31), (1.43, -0.19, 0.26), (1.29, -0.44, 0.22)] {
            b.blob(v3(s * w, y - 0.09, z), v3(0.045, 0.040, 0.020), 2.0, Quat::IDENTITY, 6, ember);
        }
    }
    b.finish()
}

/// Apex, 3.3 m with its crown: a tower of a body over a skirt of legs, a mouth that opens down the chest and a crown of horns.
pub fn apex() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let black = srgb(0.09, 0.06, 0.13);
    let violet = srgb(0.30, 0.14, 0.40);
    let raw = srgb(0.62, 0.16, 0.30);
    let bone = srgb(0.88, 0.82, 0.70);
    let fire = [1.0, 0.42, 0.08];
    let m = b.mark();
    // Abdomen behind, over the legs
    b.loft(
        &[
            rz(0.0, 1.05, -1.30, 0.10, 0.10, black),
            rz(0.0, 1.12, -1.10, 0.36, 0.32, violet),
            rz(0.0, 1.14, -0.74, 0.56, 0.46, violet),
            rz(0.0, 1.10, -0.34, 0.52, 0.42, violet),
            rz(0.0, 1.04, 0.05, 0.50, 0.34, violet),
            rz(0.0, 0.98, 0.34, 0.30, 0.20, black),
        ],
        16,
        true,
        true,
    );
    // Trunk that rises and leans ahead
    b.loft(
        &[
            ry(0.0, 0.95, 0.00, 0.44, 0.40, violet),
            ry(0.0, 1.35, 0.06, 0.38, 0.32, violet),
            ry(0.0, 1.70, 0.12, 0.47, 0.36, violet),
            ry(0.0, 2.05, 0.16, 0.62, 0.42, violet),
            ry(0.0, 2.32, 0.16, 0.58, 0.38, violet),
            ry(0.0, 2.52, 0.20, 0.30, 0.26, black),
            ry(0.0, 2.68, 0.26, 0.20, 0.20, black),
        ],
        16,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let vein = smooth(0.55, 0.62, fbm3(p * 5.5, 3));
        let c = lerp_rgb(c, black, smooth(0.0, 0.8, n.y.max(-n.z)) * 0.8);
        lerp_rgb(c, raw, vein * 0.35)
    });
    // Mouth down the chest: flesh with light at the bottom, and teeth like ribs that close on it
    b.mat(MAT_SKIN);
    b.blob(v3(0.0, 1.72, 0.44), v3(0.19, 0.52, 0.075), 2.0, Quat::from_rotation_x(0.12), 12, raw);
    b.mat(MAT_CHITIN);
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            let y = 2.12 - k as f32 * 0.135;
            let w = 0.30 - (k as f32 - 2.5).abs() * 0.030;
            b.tube_c(&[(v3(s * (w + 0.09), y + 0.03, 0.40), 0.034, black), (v3(s * w * 0.92, y, 0.57), 0.027, bone), (v3(s * 0.055, y - 0.07, 0.60), 0.005, bone)], 5, true);
        }
        // Shoulder armor with three spikes
        b.blob(v3(s * 0.62, 2.27, 0.10), v3(0.30, 0.22, 0.32), 2.2, Quat::from_rotation_z(-s * 0.45), 12, black);
        for (k, z) in [0.26f32, 0.05, -0.17].into_iter().enumerate() {
            let root = v3(s * 0.70, 2.40, z);
            let h = 0.42 - 0.07 * k as f32;
            b.tube_c(&[(root, 0.062, black), (root + v3(s * h * 0.45, h * 0.62, -0.05), 0.036, black), (root + v3(s * h * 0.55, h * 1.15, -0.16), 0.004, bone)], 6, true);
        }
    }
    // Head: a narrow skull under a shield of horns
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 2.80, 0.10, 0.17, 0.17, black),
            rz(0.0, 2.86, 0.30, 0.205, 0.180, violet),
            rz(0.0, 2.80, 0.52, 0.165, 0.135, violet).p(2.3),
            rz(0.0, 2.70, 0.74, 0.095, 0.075, black),
            rz(0.0, 2.65, 0.84, 0.035, 0.030, black),
        ],
        12,
        true,
        true,
    );
    b.paint(m, |_, n, c| lerp_rgb(c, black, smooth(0.1, 0.8, n.y) * 0.7));
    b.blob(v3(0.0, 2.98, 0.10), v3(0.36, 0.20, 0.075), 2.2, Quat::from_rotation_x(-0.55), 12, black);
    for k in 0..7 {
        let a = (k as f32 - 3.0) * 0.40;
        let long = 0.62 - (k as f32 - 3.0).abs() * 0.045;
        let root = v3(a.sin() * 0.28, 2.98 + a.cos() * 0.13, 0.04);
        let out = v3(a.sin(), a.cos() * 0.95, -0.42);
        b.tube_c(&[(root, 0.055, black), (root + out * long * 0.55, 0.036, black), (root + out * long + v3(0.0, 0.05, 0.12), 0.004, bone)], 6, true);
    }
    for s in [-1.0f32, 1.0] {
        fangs(&mut b, &[(v3(s * 0.12, 2.66, 0.58), 0.13), (v3(s * 0.09, 2.63, 0.68), 0.17), (v3(s * 0.04, 2.62, 0.78), 0.12)], bone);
    }
    // Plates down the abdomen
    for (y, z, w) in [(1.52f32, -0.44f32, 0.40f32), (1.56, -0.74, 0.42), (1.42, -1.02, 0.30)] {
        b.blob(v3(0.0, y, z), v3(w, 0.09, 0.20), 2.3, Quat::from_rotation_x((z + 0.62) * 0.7), 10, black);
    }
    b.mat(MAT_GLOW);
    b.blob(v3(0.0, 1.74, 0.505), v3(0.070, 0.36, 0.030), 2.0, Quat::from_rotation_x(0.12), 10, fire);
    for s in [-1.0f32, 1.0] {
        for (x, y, z, r) in [(0.150f32, 2.885f32, 0.48f32, 0.036f32), (0.118, 2.835, 0.60, 0.026), (0.185, 2.835, 0.42, 0.022)] {
            b.blob(v3(s * x, y, z), v3(r, r * 0.65, r * 1.5), 2.0, Quat::from_rotation_x(0.35), 7, fire);
        }
        for (y, z) in [(1.34f32, -0.52f32), (1.30, -0.76), (1.24, -0.98)] {
            b.blob(v3(s * 0.46, y, z), v3(0.040, 0.075, 0.055), 2.0, Quat::IDENTITY, 7, fire);
        }
    }
    b.finish()
}
