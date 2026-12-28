//! Magazines, as they are drawn on the ground and in the inventory.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Quat};

use super::weapons::curved_mag;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

fn metal() -> Rgb {
    srgb(0.200, 0.203, 0.214)
}
fn worn() -> Rgb {
    srgb(0.330, 0.333, 0.345)
}
fn bright() -> Rgb {
    srgb(0.52, 0.52, 0.53)
}
fn poly() -> Rgb {
    srgb(0.160, 0.160, 0.168)
}
fn brass() -> Rgb {
    srgb(0.72, 0.56, 0.28)
}
fn void() -> Rgb {
    [0.002, 0.002, 0.002]
}

// ------------------------------------------------------------------------------- magazines

/// A shape lying on the ground: what was drawn standing falls on its right side.
fn lay(b: &mut MeshBuilder, half: f32) {
    b.set_xf(Mat4::from_translation(v3(0.0, half, 0.0)) * Mat4::from_rotation_z(-FRAC_PI_2));
}

/// Round with its case and its bullet along +Z.
fn round(b: &mut MeshBuilder, at: glam::Vec3, r: f32, len: f32, sides: usize) {
    let c = |z: f32, k: f32, col: Rgb| rz(at.x, at.y, at.z + z * len, r * k, r * k, col);
    let copper = srgb(0.62, 0.36, 0.22);
    b.loft(&[c(0.0, 1.0, brass()), c(0.64, 0.96, brass()), c(0.72, 0.68, copper), c(0.88, 0.50, copper), c(1.0, 0.08, copper)], sides, true, true);
}

/// Straight magazine of a handgun.
pub fn mag_pistol() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    lay(&mut b, 0.0125);
    let q = Quat::from_rotation_x(0.22);
    b.rbox_rot(v3(0.0, 0.0, 0.0), v3(0.0220, 0.1080, 0.0330), q, 0.0036, metal());
    b.rbox_rot(q * v3(0.0, -0.0570, 0.0), v3(0.0250, 0.0080, 0.0420), q, 0.0020, poly());
    for k in 0..5 {
        b.bx_rot(q * v3(0.0, -0.0360 + k as f32 * 0.0160, -0.0060), v3(0.0224, 0.0040, 0.0040), q, void());
    }
    round(&mut b, q * v3(0.0, 0.0560, -0.0150), 0.0048, 0.0290, 8);
    b.finish_grounded()
}

fn long_mag(len: f32, w: f32, d: f32, sweep: f32, col: Rgb) -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    lay(&mut b, w * 1.15);
    curved_mag(&mut b, v3(0.0, len * 0.5, 0.0), len, w, d, sweep, col);
    b.rbox(v3(0.0, len * 0.5, 0.0), v3(w * 1.7, 0.0040, d * 1.7), 0.0010, metal());
    round(&mut b, v3(0.0, len * 0.5 + 0.0050, -d * 0.85), w * 0.42, d * 1.75, 8);
    b.finish_grounded()
}

/// Thin curved magazine of a submachine gun.
pub fn mag_smg() -> MeshData {
    long_mag(0.180, 0.0110, 0.0190, 0.26, metal())
}

/// Curved magazine of a rifle.
pub fn mag_rifle() -> MeshData {
    long_mag(0.165, 0.0125, 0.0310, 0.34, poly())
}

/// Box of a machine gun with the end of its belt out.
pub fn mag_belt() -> MeshData {
    let mut b = MeshBuilder::new(MAT_CLOTH);
    let c = srgb(0.40, 0.385, 0.275);
    b.rbox(v3(0.0, 0.0600, 0.0), v3(0.1400, 0.1200, 0.1100), 0.0140, c);
    b.rbox(v3(0.0, 0.1220, 0.0), v3(0.1440, 0.0180, 0.1140), 0.0060, mul_rgb(c, 0.8));
    b.rbox(v3(0.0, 0.0700, 0.0560), v3(0.0200, 0.1000, 0.0040), 0.0012, mul_rgb(c, 0.6));
    b.mat(MAT_GUNMETAL);
    for k in 0..6 {
        let f = k as f32 / 5.0;
        round(&mut b, v3(0.0200 + 0.0560 * f, 0.1360 + 0.0080 * (f * 3.1).sin() - 0.0260 * f * f, -0.0300), 0.0048, 0.0600, 6);
    }
    b.finish_grounded()
}

/// Five shotgun shells, two of them standing.
pub fn mag_shells() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let red = srgb(0.58, 0.11, 0.08);
    for (x, z, turn, up) in [(-0.0300f32, 0.0100f32, 0.3f32, false), (0.0, -0.0140, -0.2, false), (0.0300, 0.0120, 1.1, false), (-0.0340, -0.0420, 0.0, true), (0.0260, -0.0440, 0.0, true)] {
        let lie = if up { Quat::from_rotation_x(-FRAC_PI_2) } else { Quat::from_rotation_y(turn) };
        b.set_xf(Mat4::from_rotation_translation(lie, v3(x, if up { 0.0 } else { 0.0112 }, z)));
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(0.0, 0.0, 0.0), v3(0.0, 0.0, 0.0020), 0.0112, 0.0112, 10, brass());
        b.cyl(v3(0.0, 0.0, 0.0020), v3(0.0, 0.0, 0.0180), 0.0102, 0.0102, 10, brass());
        b.mat(MAT_PAINT);
        b.cyl(v3(0.0, 0.0, 0.0180), v3(0.0, 0.0, 0.0640), 0.0100, 0.0098, 10, red);
    }
    b.finish_grounded()
}

/// Three 40 mm grenades.
pub fn mag_grenades() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (olive, gold) = (srgb(0.30, 0.33, 0.21), srgb(0.74, 0.60, 0.20));
    for (x, z, up) in [(-0.0460f32, 0.0f32, true), (0.0020, -0.0160, true), (0.0520, 0.0, false)] {
        let lie = if up { Quat::from_rotation_x(-FRAC_PI_2) } else { Quat::from_rotation_y(0.25) };
        b.set_xf(Mat4::from_rotation_translation(lie, v3(x, if up { 0.0 } else { 0.0200 }, z)));
        let r = |z: f32, r: f32, c: Rgb| rz(0.0, 0.0, z, r, r, c);
        b.loft(&[r(0.0, 0.0205, bright()), r(0.0030, 0.0205, bright()), r(0.0035, 0.0190, bright()), r(0.0450, 0.0190, bright()), r(0.0455, 0.0200, olive), r(0.0700, 0.0198, olive)], 12, true, false);
        b.loft(&[r(0.0700, 0.0198, gold), r(0.0850, 0.0160, gold), r(0.0960, 0.0060, gold)], 12, false, true);
    }
    b.finish_grounded()
}

/// Five loose rounds held by a clip.
pub fn mag_clip() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.0070, -0.0360), v3(0.0660, 0.0120, 0.0100), 0.0014, worn());
    for k in 0..5 {
        round(&mut b, v3(-0.0250 + k as f32 * 0.0125, 0.0070, -0.0370), 0.0057, 0.0780, 8);
    }
    b.finish_grounded()
}

/// Cell of the plasma rifle, with its window lit.
pub fn mag_cell() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ANODIZED);
    b.rbox(v3(0.0, 0.0250, 0.0), v3(0.0500, 0.0500, 0.1100), 0.0070, metal());
    for z in [-0.0480f32, 0.0480] {
        b.rbox(v3(0.0, 0.0250, z), v3(0.0560, 0.0560, 0.0140), 0.0040, worn());
    }
    b.cyl(v3(0.0, 0.0250, 0.0550), v3(0.0, 0.0250, 0.0640), 0.0120, 0.0100, 12, bright());
    b.mat(MAT_GLOW);
    b.rbox(v3(0.0, 0.0505, 0.0), v3(0.0220, 0.0020, 0.0640), 0.0006, srgb(0.20, 0.75, 1.0));
    b.finish_grounded()
}

/// Fuel bottle of the flamethrower, lying.
pub fn mag_tank() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let red = srgb(0.62, 0.20, 0.14);
    let r = |z: f32, r: f32| rz(0.0, 0.0570, z, r, r, red);
    b.loft(&[r(-0.1200, 0.0180), r(-0.1100, 0.0460), r(-0.0920, 0.0570), r(0.0920, 0.0570), r(0.1100, 0.0460), r(0.1200, 0.0180)], 16, true, true);
    b.cyl(v3(0.0, 0.0570, -0.0160), v3(0.0, 0.0570, 0.0160), 0.0578, 0.0578, 16, srgb(0.80, 0.66, 0.18));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 0.0570, 0.1180), v3(0.0, 0.0570, 0.1440), 0.0110, 0.0110, 10, brass());
    b.rbox(v3(0.0, 0.0570, 0.1480), v3(0.0420, 0.0100, 0.0080), 0.0020, metal());
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hands, muzzle flash, tracers and sights are placed by the same numbers in both versions.
    #[test]
    fn magazines_lie_on_the_ground_within_their_budget() {
        for (name, m) in [("pistol", mag_pistol()), ("smg", mag_smg()), ("rifle", mag_rifle()), ("belt", mag_belt()), ("shells", mag_shells()), ("grenades", mag_grenades()), ("clip", mag_clip()), ("cell", mag_cell()), ("tank", mag_tank())] {
            let tris = m.indices.len() / 3;
            println!("{name}: {tris} tris");
            assert!(tris <= 600, "{name} {tris}");
            let low = m.vertices.iter().fold(f32::MAX, |a, v| a.min(v.position[1]));
            assert!(low.abs() < 0.006, "{name} floats or sinks: {low}");
        }
    }
}
