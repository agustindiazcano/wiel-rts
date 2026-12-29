//! Pieces that every creature of CHIMERA OUTBREAK shares: links of tentacles, bones with their muscle,
//! feet, blades and jaws, plus the rings on the water and on the ground.
//!
//! Links are 1 long along +Z and 1 of radius, for the instance to stretch; their color is a pale flesh that the
//! tint of each creature colors.

use super::*;

const FLESH: Rgb = [0.40, 0.36, 0.36];
const PALE: Rgb = [0.72, 0.62, 0.56];
const SHADE: Rgb = [0.17, 0.15, 0.16];
const BONE: Rgb = [0.62, 0.53, 0.38];

/// Link of a tentacle, with rings of muscle and suckers underneath.
pub fn link() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let m = b.mark();
    let rings: Vec<Ring> = (0..=6)
        .map(|k| {
            let z = k as f32 / 6.0;
            let swell = if k % 2 == 1 { 1.08 } else { 0.94 };
            let r = (1.0 - 0.15 * z) * swell;
            rz(0.0, 0.0, z * 1.06 - 0.03, r, r * 0.94, if k % 2 == 1 { FLESH } else { SHADE })
        })
        .collect();
    b.loft(&rings, 8, true, true);
    b.paint(m, |_, n, c| lerp_rgb(c, PALE, smooth(-0.35, -0.95, n.y)));
    for z in [0.28f32, 0.74] {
        b.blob(v3(0.0, -0.90, z), v3(0.36, 0.20, 0.12), 2.0, Quat::IDENTITY, 6, PALE);
    }
    b.finish_raw()
}

/// Last link: ends in a hook.
pub fn tip() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    b.loft(
        &[
            rz(0.0, 0.0, -0.03, 0.96, 0.92, FLESH),
            rz(0.0, 0.05, 0.30, 0.80, 0.74, FLESH),
            rz(0.0, 0.22, 0.62, 0.50, 0.46, SHADE),
            rz(0.0, 0.70, 0.88, 0.24, 0.22, BONE),
            rz(0.0, 1.35, 1.02, 0.05, 0.05, BONE),
        ],
        8,
        true,
        true,
    );
    b.finish_raw()
}

/// Bone with its muscle, and a plate on the outside (+Y).
pub fn limb() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let m = b.mark();
    b.loft(
        &[
            rz(0.0, 0.0, -0.05, 0.62, 0.62, SHADE),
            rz(0.0, 0.03, 0.08, 0.96, 0.98, FLESH),
            rz(0.0, 0.05, 0.30, 1.05, 1.12, FLESH),
            rz(0.0, 0.02, 0.60, 0.74, 0.78, FLESH),
            rz(0.0, 0.0, 0.88, 0.54, 0.54, SHADE),
            rz(0.0, 0.0, 1.04, 0.58, 0.58, FLESH),
        ],
        9,
        true,
        true,
    );
    b.paint(m, |p, n, c| {
        let sinew = ((p.x.atan2(p.y) * 5.0).sin() * 0.5 + 0.5) * smooth(0.1, 0.4, p.z);
        lerp_rgb(lerp_rgb(c, SHADE, sinew * 0.45), PALE, smooth(-0.3, -0.9, n.y) * 0.5)
    });
    b.loft(
        &[
            rz(0.0, 0.95, -0.02, 0.30, 0.16, SHADE),
            rz(0.0, 1.12, 0.22, 0.66, 0.24, SHADE),
            rz(0.0, 0.88, 0.58, 0.46, 0.20, SHADE),
            rz(0.0, 0.66, 0.90, 0.10, 0.06, BONE),
        ],
        7,
        true,
        true,
    );
    b.finish_raw()
}

/// Foot of three toes with claws, 1 long from the heel, on the ground; the ankle is at the origin.
pub fn foot() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    b.blob(v3(0.0, 0.10, 0.02), v3(0.20, 0.16, 0.24), 2.0, Quat::IDENTITY, 8, FLESH);
    for x in [-0.42f32, 0.0, 0.42] {
        let out = v3(x, 0.0, 1.0).normalize();
        let at = |d: f32, y: f32| v3(x * 0.25, y, 0.08) + out * d;
        b.tube_c(&[(at(0.0, 0.12), 0.115, FLESH), (at(0.26, 0.17), 0.100, FLESH), (at(0.46, 0.07), 0.080, SHADE)], 6, true);
        b.tube_c(&[(at(0.42, 0.09), 0.066, BONE), (at(0.62, 0.10), 0.044, BONE), (at(0.76, 0.0), 0.007, BONE)], 5, true);
    }
    b.tube_c(&[(v3(0.0, 0.10, -0.10), 0.080, FLESH), (v3(0.0, 0.08, -0.28), 0.040, BONE), (v3(0.0, 0.0, -0.40), 0.007, BONE)], 5, true);
    b.finish_raw()
}

/// Scythe of bone 1 long, that bends down, with its cutting edge underneath.
pub fn blade() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    let m = b.mark();
    let rows: [(f32, f32, f32, f32); 7] = [
        (0.0, 0.0, 0.060, 0.070),
        (0.14, 0.055, 0.058, 0.110),
        (0.34, 0.085, 0.042, 0.115),
        (0.56, 0.065, 0.032, 0.095),
        (0.76, -0.010, 0.022, 0.068),
        (0.92, -0.125, 0.013, 0.036),
        (1.0, -0.225, 0.004, 0.006),
    ];
    let rings: Vec<Ring> = rows.iter().map(|&(z, y, x, h)| rz(0.0, y, z, x, h, SHADE)).collect();
    b.loft(&rings, 8, true, true);
    b.paint(m, |p, n, c| lerp_rgb(c, BONE, (smooth(0.15, 0.55, p.z) + smooth(0.1, -0.8, n.y) * 0.6).min(1.0)));
    for (k, &(z, y)) in [(0.20f32, -0.045f32), (0.34, -0.022), (0.48, -0.020), (0.62, -0.045)].iter().enumerate() {
        let s = 1.0 - k as f32 * 0.14;
        b.cyl(v3(0.0, y + 0.02, z), v3(0.0, y - 0.085 * s, z + 0.035), 0.022 * s, 0.003, 5, BONE);
    }
    b.finish_raw()
}

/// Lower jaw 1 long, hinged at the origin, with teeth that point up.
pub fn jaw() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CHITIN);
    b.loft(
        &[
            rz(0.0, -0.05, -0.08, 0.26, 0.12, SHADE).p(2.6),
            rz(0.0, -0.10, 0.25, 0.34, 0.11, FLESH).p(2.8),
            rz(0.0, -0.10, 0.62, 0.28, 0.09, FLESH).p(2.8),
            rz(0.0, -0.05, 0.96, 0.12, 0.06, SHADE),
        ],
        10,
        true,
        true,
    );
    b.mat(MAT_SKIN);
    b.blob(v3(0.0, 0.01, 0.36), v3(0.17, 0.05, 0.42), 2.0, Quat::from_rotation_x(-0.06), 8, srgb(0.62, 0.20, 0.22));
    b.mat(MAT_CHITIN);
    for s in [-1.0f32, 1.0] {
        for (k, &(x, z)) in [(0.27f32, 0.18f32), (0.27, 0.38), (0.24, 0.57), (0.18, 0.75), (0.08, 0.90)].iter().enumerate() {
            let h = if k == 3 { 0.24 } else { 0.13 + 0.02 * k as f32 };
            b.cyl(v3(s * x, -0.05, z), v3(s * x * 0.92, h, z + 0.05), 0.040, 0.004, 5, BONE);
        }
    }
    b.finish_raw()
}

/// Opened cage of ribs on a stain, 1 long: what is left of a corpse.
pub fn ribs() -> MeshData {
    let mut b = MeshBuilder::new(MAT_SKIN);
    let blood = srgb(0.26, 0.03, 0.03);
    let meat = srgb(0.48, 0.10, 0.09);
    b.blob(v3(0.0, 0.0, 0.0), v3(0.46, 0.018, 0.62), 2.0, Quat::IDENTITY, 12, blood);
    b.blob(v3(0.02, 0.06, -0.04), v3(0.17, 0.08, 0.36), 2.0, Quat::IDENTITY, 8, meat);
    b.mat(MAT_PLAIN);
    b.tube(&[v3(0.0, 0.07, -0.54), v3(0.02, 0.10, -0.2), v3(-0.01, 0.11, 0.2), v3(0.0, 0.07, 0.52)], 0.036, 0.030, 6, BONE);
    for k in 0..5 {
        let z = -0.30 + k as f32 * 0.15;
        let w = 0.25 - (k as f32 - 2.0).abs() * 0.025;
        for s in [-1.0f32, 1.0] {
            b.tube(&[v3(0.0, 0.10, z), v3(s * w * 0.8, 0.13, z + 0.01), v3(s * w, 0.26, z + 0.03), v3(s * w * 0.62, 0.40, z + 0.05)], 0.021, 0.009, 5, BONE);
        }
    }
    b.finish_raw()
}

fn band(b: &mut MeshBuilder, from: f32, to: f32, arc: std::ops::Range<f32>, n: usize) {
    let at = |k: usize, r: f32| {
        let a = arc.start + (arc.end - arc.start) * k as f32 / n as f32;
        v3(a.cos() * r, 0.0, a.sin() * r)
    };
    for k in 0..n {
        b.quad([at(k, from), at(k + 1, from), at(k + 1, to), at(k, to)], [1.0; 3], Vec3::Y);
    }
}

/// Thread of a ripple, 1 of radius: the water inside it is not covered.
pub fn ripple() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    band(&mut b, 0.985, 1.0, 0.0..PI * 2.0, 64);
    b.finish_raw()
}

/// Mark under who is selected: four thick arcs with a tooth each, 1 of radius, that shine by themselves.
pub fn mark() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GLOW);
    for q in 0..4 {
        let a = q as f32 * PI * 0.5;
        band(&mut b, 0.88, 1.0, a + 0.22..a + PI * 0.5 - 0.22, 9);
        let mid = a + PI * 0.25;
        let at = |t: f32, r: f32| v3((mid + t).cos() * r, 0.0, (mid + t).sin() * r);
        b.tri(at(-0.13, 0.88), at(0.13, 0.88), at(0.0, 0.68), [1.0; 3], Vec3::Y);
    }
    b.finish_raw()
}
