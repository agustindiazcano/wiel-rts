//! What the organism is made of, on the rigs of `anim_beast.wgsl`:
//! - the amalgam shares the humanoid rig (32..=37) and the sower the one of the squid (16..=27)
//! - 100..=103 harpy: body, the two wings and the tail
//! - 104..=110 lurker: body, jaw, four legs and tail
//! - 112..=114 brood sac and heart: what beats, what holds it to the ground and the tentacles
//!
//! Pivots are mirrored in the shader. Fronts look to +Z.
use glam::vec3 as v;
use std::f32::consts::TAU;
use wiel_engine::mesh::flat::*;

fn hash(i: i32) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0)
}

type Tone = [f32; 3];

fn raw_flesh() -> Tone {
    srgb(0.42, 0.19, 0.18)
}
fn pale() -> Tone {
    srgb(0.60, 0.47, 0.41)
}
fn dark() -> Tone {
    srgb(0.17, 0.08, 0.10)
}
fn bone() -> Tone {
    srgb(0.80, 0.72, 0.58)
}
/// Light of the infection.
const GLOW: Tone = [0.75, 1.0, 0.16];

/// Flesh with darker folds that run along the lump, and sores.
fn folds(a: Tone, b: Tone, n: f32) -> impl Fn(Vec3) -> Tone {
    move |u| {
        let c = lerp_rgb(a, b, ((u.x * n + u.y * n * 0.6).sin() * (u.z * n * 0.8 + 1.0).cos() * 0.5 + 0.5).powi(2));
        let vein = (1.0 - ((u.x * 5.3 + (u.y * 7.0 + n).sin() * 1.2 + u.z * 3.1).sin()).abs() * 2.6).max(0.0);
        lerp_rgb(c, dark(), vein * 0.75)
    }
}

/// A chain whose bends are closed.
fn limb(b: &mut MeshBuilder, pts: &[(Vec3, f32)], sides: usize, from: Tone, to: Tone) {
    b.chain(pts, sides, from, to);
    let n = pts.len() - 1;
    for (k, &(p, r)) in pts.iter().enumerate().take(n) {
        let c = lerp_rgb(from, to, k as f32 / n as f32);
        b.ellipsoid(p, Vec3::splat(r * 1.03), Quat::IDENTITY, 5, sides, |u| lerp_rgb(c, dark(), (-u.y).max(0.0) * 0.3));
    }
}

fn lump(b: &mut MeshBuilder, c: Vec3, r: Vec3, lean: f32, seed: f32) {
    b.ellipsoid(c, r, Quat::from_rotation_z(lean), 11, 17, folds(raw_flesh(), pale(), 4.0 + seed));
}

fn eye(b: &mut MeshBuilder, c: Vec3, size: f32) {
    b.glow_box(c, Vec3::splat(size), GLOW);
}

/// Teeth around a mouth that looks along +Z.
fn teeth(b: &mut MeshBuilder, c: Vec3, r: f32, n: usize, long: f32) {
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        let out = v(a.cos(), a.sin() * 0.8, 0.0);
        b.add_tapered_segment(c + out * r, c + out * r * 0.45 + Vec3::Z * long, r * 0.20, 0.0, 4, bone(), pale(), false, false);
    }
}

/// Several people grown into one: hips at (+-0.11, 0.95), knees at 0.52, shoulders at (+-0.27, 1.48), elbows at 1.20.
pub fn amalgam() -> MeshData {
    let mut b = MeshBuilder::new();
    let cloth = srgb(0.30, 0.33, 0.36);
    b.set_part(32);
    b.ellipsoid(v(0.0, 0.98, 0.0), v(0.21, 0.17, 0.17), Quat::IDENTITY, 6, 10, |_| cloth);
    lump(&mut b, v(0.03, 1.28, 0.02), v(0.29, 0.31, 0.22), 0.12, 0.0);
    lump(&mut b, v(0.20, 1.50, -0.05), v(0.25, 0.21, 0.23), -0.5, 1.0);
    lump(&mut b, v(-0.17, 1.45, -0.10), v(0.19, 0.18, 0.20), 0.6, 2.0);
    // Open ribs on one side
    for k in 0..5 {
        let y = 1.10 + k as f32 * 0.085;
        limb(&mut b, &[(v(-0.27, y, -0.02), 0.022), (v(-0.31, y - 0.02, 0.14), 0.020), (v(-0.15, y - 0.05, 0.27), 0.006)], 5, bone(), pale());
    }
    // Somebody else comes out of the back: an arm that still reaches, and a second head on the shoulder
    limb(&mut b, &[(v(0.10, 1.50, -0.18), 0.075), (v(0.24, 1.72, -0.42), 0.055), (v(0.14, 1.98, -0.34), 0.045), (v(0.10, 2.10, -0.24), 0.02)], 7, pale(), raw_flesh());
    for k in 0..4 {
        let a = -0.5 + k as f32 * 0.33;
        b.add_tapered_segment(v(0.10, 2.08, -0.25), v(0.10 + a * 0.16, 2.23, -0.16), 0.016, 0.006, 4, pale(), dark(), false, true);
    }
    b.ellipsoid(v(0.33, 1.70, 0.05), v(0.115, 0.145, 0.125), Quat::from_rotation_z(-0.55), 7, 10, folds(pale(), raw_flesh(), 5.0));
    teeth(&mut b, v(0.35, 1.655, 0.155), 0.048, 6, 0.05);
    eye(&mut b, v(0.31, 1.745, 0.155), 0.030);
    for k in 0..5 {
        let p = v(-0.10 + 0.13 * hash(k) as f32, 1.18 + 0.08 * k as f32, 0.215 - 0.012 * k as f32);
        b.ellipsoid(p, Vec3::splat(0.035 + 0.02 * hash(k + 9)), Quat::IDENTITY, 5, 7, |_| srgb(0.62, 0.60, 0.22));
    }

    b.set_part(33);
    b.add_tapered_segment(v(-0.04, 1.52, 0.02), v(-0.05, 1.66, 0.09), 0.085, 0.07, 8, raw_flesh(), pale(), false, false);
    b.ellipsoid(v(-0.05, 1.74, 0.12), v(0.12, 0.155, 0.135), Quat::from_rotation_x(0.2), 8, 11, folds(pale(), dark(), 3.0));
    // The jaw hangs open down to the chest
    b.ellipsoid(v(-0.05, 1.58, 0.21), v(0.075, 0.10, 0.06), Quat::from_rotation_x(-0.35), 6, 9, |_| dark());
    teeth(&mut b, v(-0.05, 1.61, 0.24), 0.07, 9, 0.05);
    eye(&mut b, v(-0.10, 1.775, 0.235), 0.032);
    eye(&mut b, v(0.0, 1.785, 0.235), 0.026);

    // Left arm: thin and human. Right arm: grown into a club of claws
    b.set_part(34);
    b.add_tapered_segment(v(-0.27, 1.48, 0.0), v(-0.31, 1.20, 0.0), 0.070, 0.052, 8, cloth, cloth, true, false);
    limb(&mut b, &[(v(-0.31, 1.20, 0.0), 0.050), (v(-0.32, 0.92, 0.03), 0.036), (v(-0.31, 0.78, 0.06), 0.03)], 7, pale(), raw_flesh());
    for k in 0..3 {
        let x = -0.34 + k as f32 * 0.03;
        b.add_tapered_segment(v(x, 0.80, 0.07), v(x, 0.62, 0.13), 0.014, 0.0, 4, bone(), dark(), false, false);
    }
    b.set_part(35);
    b.add_tapered_segment(v(0.29, 1.50, 0.0), v(0.37, 1.20, 0.0), 0.13, 0.11, 9, raw_flesh(), pale(), true, false);
    b.ellipsoid(v(0.38, 1.20, 0.0), Vec3::splat(0.135), Quat::IDENTITY, 6, 9, folds(raw_flesh(), dark(), 6.0));
    b.add_tapered_segment(v(0.38, 1.18, 0.0), v(0.41, 0.74, 0.08), 0.115, 0.165, 10, pale(), raw_flesh(), false, true);
    b.ellipsoid(v(0.41, 0.68, 0.09), v(0.19, 0.17, 0.18), Quat::IDENTITY, 7, 10, folds(raw_flesh(), pale(), 5.0));
    for k in 0..4 {
        let x = 0.27 + k as f32 * 0.09;
        limb(&mut b, &[(v(x, 0.60, 0.16), 0.045), (v(x + 0.01, 0.40, 0.29), 0.032), (v(x, 0.20, 0.27), 0.0)], 5, bone(), dark());
    }
    eye(&mut b, v(0.46, 0.80, 0.23), 0.045);

    for (part, s) in [(36_i8, -1.0_f32), (37, 1.0)] {
        b.set_part(part);
        let thick = if s > 0.0 { 1.25 } else { 1.0 };
        b.add_tapered_segment(v(s * 0.11, 0.95, 0.0), v(s * 0.13, 0.52, 0.03), 0.100 * thick, 0.072 * thick, 9, cloth, cloth, true, false);
        b.ellipsoid(v(s * 0.13, 0.52, 0.03), Vec3::splat(0.078 * thick), Quat::IDENTITY, 5, 8, |_| raw_flesh());
        b.add_tapered_segment(v(s * 0.13, 0.50, 0.02), v(s * 0.13, 0.08, -0.01), 0.066 * thick, 0.045 * thick, 8, raw_flesh(), pale(), false, false);
        b.ellipsoid(v(s * 0.13, 0.05, 0.05), v(0.06 * thick, 0.05, 0.14), Quat::IDENTITY, 5, 8, |_| dark());
    }
    b.finish()
}

/// Walking bladder that launches spores: legs from 0.32 to 1.67 m around it and two arms in front, from z = 0.35.
pub fn sower() -> MeshData {
    let mut b = MeshBuilder::new();
    b.set_part(16);
    b.ellipsoid(v(0.0, 0.86, 0.0), v(0.44, 0.34, 0.44), Quat::IDENTITY, 8, 14, folds(dark(), raw_flesh(), 6.0));
    // Half of the person it was hangs in front
    b.ellipsoid(v(0.0, 0.98, 0.42), v(0.17, 0.26, 0.13), Quat::from_rotation_x(0.45), 7, 10, folds(pale(), raw_flesh(), 4.0));
    b.ellipsoid(v(0.02, 1.10, 0.66), v(0.10, 0.13, 0.11), Quat::from_rotation_x(0.6), 7, 10, folds(pale(), dark(), 3.0));
    eye(&mut b, v(-0.03, 1.13, 0.75), 0.026);
    eye(&mut b, v(0.06, 1.13, 0.75), 0.026);
    b.set_part(17);
    let sac = move |u: Vec3| {
        let rib = ((u.z.atan2(u.x) * 7.0).sin() * 0.5 + 0.5).powi(3);
        lerp_rgb(lerp_rgb(srgb(0.46, 0.36, 0.20), raw_flesh(), rib), dark(), (-u.y).max(0.0) * 0.8)
    };
    b.ellipsoid(v(0.0, 1.66, -0.08), v(0.58, 0.68, 0.60), Quat::from_rotation_x(-0.10), 18, 28, sac);
    // Pores it launches from
    for k in 0..9 {
        let a = k as f32 * 2.399;
        let up = 0.95 - 0.09 * k as f32;
        let d = v(a.cos() * (1.0 - up * up).sqrt(), up, a.sin() * (1.0 - up * up).sqrt());
        let at = v(0.0, 1.66, -0.08) + d * v(0.56, 0.66, 0.58);
        limb(&mut b, &[(at - d * 0.05, 0.12), (at + d * 0.10, 0.085), (at + d * 0.17, 0.095)], 8, raw_flesh(), pale());
        b.set_glow(true);
        b.ellipsoid(at + d * 0.16, Vec3::splat(0.066), Quat::IDENTITY, 5, 7, |_| GLOW);
        b.set_glow(false);
    }
    for k in 0..8 {
        b.set_part(18 + k as i8);
        let a = k as f32 * TAU / 8.0 + TAU / 16.0;
        let d = v(a.cos(), 0.0, a.sin());
        let p = |r: f32, y: f32| d * r + Vec3::Y * y;
        limb(&mut b, &[(p(0.30, 0.80), 0.125), (p(0.66, 1.00), 0.095), (p(1.05, 0.72), 0.070), (p(1.38, 0.26), 0.045), (p(1.66, 0.0), 0.012)], 8, dark(), raw_flesh());
    }
    for (part, s) in [(26_i8, -1.0_f32), (27, 1.0)] {
        b.set_part(part);
        limb(&mut b, &[(v(s * 0.26, 1.02, 0.34), 0.075), (v(s * 0.34, 1.16, 0.85), 0.052), (v(s * 0.26, 1.02, 1.35), 0.036), (v(s * 0.18, 0.92, 1.75), 0.010)], 7, raw_flesh(), pale());
    }
    b.finish()
}

/// Winged one, 4.4 m from tip to tip: shoulders at (+-0.20, 1.12, 0.12), second joint 1.05 m out, tail at (0, 1.0, -0.55).
pub fn harpy() -> MeshData {
    let mut b = MeshBuilder::new();
    b.set_part(100);
    b.ellipsoid(v(0.0, 1.02, 0.0), v(0.23, 0.23, 0.58), Quat::from_rotation_x(-0.10), 14, 20, folds(raw_flesh(), dark(), 5.0));
    limb(&mut b, &[(v(0.0, 1.10, 0.45), 0.13), (v(0.0, 1.22, 0.72), 0.095), (v(0.0, 1.20, 0.92), 0.10)], 9, raw_flesh(), pale());
    b.ellipsoid(v(0.0, 1.20, 1.04), v(0.12, 0.13, 0.20), Quat::from_rotation_x(0.15), 7, 11, folds(pale(), raw_flesh(), 4.0));
    // The jaw splits in four
    for (x, y) in [(-1.0f32, 1.0f32), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)] {
        limb(&mut b, &[(v(x * 0.05, 1.19 + y * 0.05, 1.16), 0.045), (v(x * 0.13, 1.18 + y * 0.12, 1.32), 0.032), (v(x * 0.06, 1.17 + y * 0.05, 1.50), 0.0)], 5, raw_flesh(), bone());
    }
    for s in [-1.0f32, 1.0] {
        eye(&mut b, v(s * 0.10, 1.27, 1.09), 0.040);
        eye(&mut b, v(s * 0.115, 1.22, 1.00), 0.028);
        // Legs that were arms, folded under the body
        limb(&mut b, &[(v(s * 0.14, 0.88, -0.10), 0.065), (v(s * 0.20, 0.62, 0.10), 0.045), (v(s * 0.18, 0.46, -0.08), 0.034), (v(s * 0.18, 0.34, 0.04), 0.026)], 6, pale(), raw_flesh());
        for k in 0..3 {
            let x = s * 0.18 + (k as f32 - 1.0) * 0.05;
            b.add_tapered_segment(v(x, 0.35, 0.04), v(x, 0.20, 0.13), 0.018, 0.0, 4, bone(), dark(), false, false);
        }
    }
    for k in 0..6 {
        let z = 0.40 - k as f32 * 0.17;
        b.add_tapered_segment(v(0.0, 1.20, z), v(0.0, 1.38 - 0.015 * k as f32, z - 0.10), 0.045, 0.0, 4, bone(), dark(), false, false);
    }
    for (part, s) in [(101_i8, -1.0_f32), (102, 1.0)] {
        b.set_part(part);
        let (sh, elbow, wrist, tip) = (v(s * 0.20, 1.12, 0.12), v(s * 0.78, 1.26, 0.26), v(s * 1.25, 1.22, 0.36), v(s * 2.20, 1.10, -0.30));
        limb(&mut b, &[(sh, 0.085), (elbow, 0.055), (wrist, 0.045)], 7, raw_flesh(), pale());
        limb(&mut b, &[(wrist, 0.040), (tip.lerp(wrist, 0.45) + Vec3::Y * 0.03, 0.026), (tip, 0.006)], 5, pale(), bone());
        let fingers = [v(s * 1.70, 1.07, -0.72), v(s * 1.10, 1.06, -0.86), v(s * 0.55, 1.05, -0.78)];
        for f in fingers {
            limb(&mut b, &[(wrist, 0.030), (f, 0.005)], 5, pale(), bone());
        }
        // Skin between the fingers, seen from both sides
        let hide = |t: f32| lerp_rgb(srgb(0.46, 0.17, 0.15), srgb(0.24, 0.10, 0.12), t);
        let mut web = |p: Vec3, q: Vec3, r: Vec3, t: f32| {
            let n = (q - p).cross(r - p).normalize_or(Vec3::Y);
            let up = if n.y < 0.0 { -n } else { n };
            b.tri_flat(p, q, r, hide(t), up);
            b.tri_flat(p, q, r, mul_rgb(hide(t), 0.8), -up);
        };
        web(wrist, tip, fingers[0], 0.2);
        web(wrist, fingers[0], fingers[1], 0.5);
        web(wrist, fingers[1], fingers[2], 0.3);
        web(wrist, fingers[2], elbow, 0.6);
        web(elbow, fingers[2], v(s * 0.20, 1.04, -0.45), 0.4);
        web(elbow, v(s * 0.20, 1.04, -0.45), sh, 0.7);
    }
    b.set_part(103);
    limb(&mut b, &[(v(0.0, 1.0, -0.50), 0.13), (v(0.0, 0.98, -1.0), 0.075), (v(0.0, 1.0, -1.6), 0.045), (v(0.0, 1.03, -2.1), 0.02)], 7, raw_flesh(), dark());
    limb(&mut b, &[(v(0.0, 1.03, -2.08), 0.075), (v(0.0, 1.05, -2.22), 0.055), (v(0.0, 1.10, -2.50), 0.0)], 5, bone(), dark());
    b.finish()
}

/// Amphibian of 4.5 m. Hips at (+-0.34, 0.46, 0.62 or -0.55), jaw at (0, 0.52, 1.05); the tail starts at z = -0.8.
pub fn lurker() -> MeshData {
    let mut b = MeshBuilder::new();
    let (back, belly) = (srgb(0.13, 0.22, 0.22), srgb(0.52, 0.55, 0.46));
    let shade = move |u: Vec3| {
        let spot = ((u.x * 9.0).sin() * (u.z * 13.0).cos()).max(0.0).powi(2);
        lerp_rgb(lerp_rgb(back, srgb(0.42, 0.20, 0.20), spot * 0.7), belly, (-u.y * 1.6).clamp(0.0, 1.0))
    };
    b.set_part(104);
    b.ellipsoid(v(0.0, 0.50, 0.05), v(0.42, 0.33, 0.98), Quat::IDENTITY, 10, 16, shade);
    b.ellipsoid(v(0.0, 0.60, 1.10), v(0.32, 0.20, 0.46), Quat::from_rotation_x(0.06), 9, 14, shade);
    for s in [-1.0f32, 1.0] {
        eye(&mut b, v(s * 0.22, 0.75, 1.22), 0.055);
        eye(&mut b, v(s * 0.27, 0.70, 1.05), 0.040);
        // Gills like feathers
        for k in 0..3 {
            let root = v(s * 0.30, 0.66 - 0.05 * k as f32, 0.78 - 0.08 * k as f32);
            limb(&mut b, &[(root, 0.035), (root + v(s * 0.22, 0.16, -0.14), 0.024), (root + v(s * 0.40, 0.14, -0.34), 0.0)], 5, srgb(0.62, 0.18, 0.20), pale());
        }
        for k in 0..5 {
            let z = 1.48 - k as f32 * 0.13;
            let x = s * (0.13 + 0.045 * k as f32);
            b.add_tapered_segment(v(x, 0.50, z), v(x, 0.38, z + 0.02), 0.026, 0.0, 4, bone(), pale(), false, false);
        }
    }
    // Fin along the back
    for k in 0..7 {
        let z = 0.70 - k as f32 * 0.23;
        let h = 0.30 - 0.02 * (k as f32 - 2.0).abs();
        b.add_tapered_segment(v(0.0, 0.78, z), v(0.0, 0.80 + h, z - 0.20), 0.050, 0.004, 4, back, srgb(0.50, 0.30, 0.26), false, false);
    }
    b.set_part(105);
    b.ellipsoid(v(0.0, 0.42, 1.14), v(0.27, 0.09, 0.42), Quat::from_rotation_x(0.10), 7, 12, move |u| lerp_rgb(srgb(0.45, 0.12, 0.13), belly, (-u.y).clamp(0.0, 1.0)));
    for s in [-1.0f32, 1.0] {
        for k in 0..4 {
            let z = 1.42 - k as f32 * 0.14;
            b.add_tapered_segment(v(s * (0.14 + 0.03 * k as f32), 0.44, z), v(s * (0.14 + 0.03 * k as f32), 0.56, z + 0.02), 0.024, 0.0, 4, bone(), pale(), false, false);
        }
    }
    for k in 0..4 {
        let (s, front) = (if k % 2 == 0 { -1.0f32 } else { 1.0 }, k < 2);
        b.set_part(106 + k as i8);
        let hip = v(s * 0.34, 0.46, if front { 0.62 } else { -0.55 });
        let ahead = if front { 0.18 } else { -0.16 };
        let (knee, foot) = (hip + v(s * 0.38, 0.12, ahead), hip + v(s * 0.52, -0.42, ahead * 1.9));
        b.add_tapered_segment(hip, knee, 0.13, 0.085, 9, back, back, true, false);
        b.ellipsoid(knee, Vec3::splat(0.092), Quat::IDENTITY, 5, 8, |_| back);
        b.add_tapered_segment(knee, foot, 0.080, 0.050, 8, back, belly, false, false);
        for i in 0..3 {
            let a = (i as f32 - 1.0) * 0.5;
            b.add_tapered_segment(foot, foot + v(s * 0.05 + a * 0.18, -0.03, 0.24), 0.035, 0.0, 4, belly, bone(), false, false);
        }
    }
    b.set_part(110);
    limb(&mut b, &[(v(0.0, 0.50, -0.78), 0.27), (v(0.0, 0.46, -1.35), 0.19), (v(0.0, 0.42, -1.95), 0.12), (v(0.0, 0.42, -2.60), 0.03)], 10, back, back);
    for k in 0..8 {
        let z = -0.95 - k as f32 * 0.22;
        let h = 0.20 + 0.16 * (k as f32 * 0.42).sin();
        b.add_tapered_segment(v(0.0, 0.58 - 0.012 * k as f32, z), v(0.0, 0.58 + h, z - 0.20), 0.045, 0.003, 4, back, srgb(0.50, 0.30, 0.26), false, false);
        b.add_tapered_segment(v(0.0, 0.36, z), v(0.0, 0.36 - h * 0.7, z - 0.18), 0.040, 0.003, 4, back, srgb(0.50, 0.30, 0.26), false, false);
    }
    b.finish()
}

/// Roots that hold something to the ground, from `r` to `reach`.
fn roots(b: &mut MeshBuilder, n: usize, r: f32, reach: f32, thick: f32) {
    b.set_part(113);
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU + 0.35 * hash(k as i32);
        let far = reach * (0.75 + 0.35 * hash(k as i32 + 20));
        let p = |d: f32, turn: f32, y: f32| v((a + turn).cos() * d, y, (a + turn).sin() * d);
        limb(b, &[(p(r * 0.7, 0.0, thick * 2.4), thick * 1.3), (p(r + (far - r) * 0.35, 0.10, thick * 0.9), thick), (p(r + (far - r) * 0.7, -0.06, thick * 0.35), thick * 0.62), (p(far, 0.12, -0.05), 0.02)], 7, dark(), raw_flesh());
    }
}

/// Bladder of 2.6 m where the organism brews what it sends out.
pub fn brood_sac() -> MeshData {
    let mut b = MeshBuilder::new();
    roots(&mut b, 9, 0.9, 2.5, 0.17);
    b.set_part(112);
    let skin = |u: Vec3| {
        let vein = ((u.z.atan2(u.x) * 5.0 + u.y * 4.0).sin() * 0.5 + 0.5).powi(6);
        lerp_rgb(lerp_rgb(srgb(0.48, 0.30, 0.22), srgb(0.56, 0.50, 0.24), (u.y * 0.8).max(0.0)), dark(), vein)
    };
    b.ellipsoid(v(0.0, 1.25, 0.0), v(1.05, 1.35, 1.05), Quat::IDENTITY, 20, 32, skin);
    limb(&mut b, &[(v(0.0, 2.45, 0.0), 0.42), (v(0.05, 2.75, 0.0), 0.30), (v(0.05, 2.95, 0.02), 0.36)], 11, raw_flesh(), pale());
    b.set_glow(true);
    b.ellipsoid(v(0.05, 2.94, 0.02), v(0.27, 0.09, 0.27), Quat::IDENTITY, 5, 10, |_| GLOW);
    // What grows inside shines through
    for k in 0..6 {
        let a = k as f32 * 2.399;
        let y = 0.75 + 0.22 * k as f32;
        let w = (1.0 - ((y - 1.25) / 1.35).powi(2)).sqrt() * 1.05;
        b.ellipsoid(v(a.cos() * w * 0.93, y, a.sin() * w * 0.93), v(0.15, 0.20, 0.15), Quat::IDENTITY, 5, 8, |_| [0.62, 0.85, 0.12]);
    }
    b.set_glow(false);
    b.set_part(114);
    for k in 0..5 {
        let a = k as f32 / 5.0 * TAU + 0.6;
        let d = v(a.cos(), 0.0, a.sin());
        limb(&mut b, &[(d * 0.95 + Vec3::Y * 0.35, 0.12), (d * 1.45 + Vec3::Y * 0.95, 0.085), (d * 1.55 + Vec3::Y * 1.65, 0.055), (d * 1.35 + Vec3::Y * 2.25, 0.0)], 7, raw_flesh(), pale());
    }
    b.finish()
}

/// The organism: 7 m of everything that it has absorbed, with a mouth to the colony.
pub fn heart() -> MeshData {
    let mut b = MeshBuilder::new();
    roots(&mut b, 14, 2.6, 6.6, 0.42);
    b.set_part(112);
    let shell = folds(raw_flesh(), dark(), 7.0);
    b.ellipsoid(v(0.0, 2.3, 0.0), v(2.7, 2.6, 2.5), Quat::IDENTITY, 26, 40, shell);
    for (k, (c, r)) in [
        (v(1.5, 3.9, -0.4), v(1.5, 1.5, 1.4)), (v(-1.4, 3.6, 0.2), v(1.4, 1.7, 1.3)), (v(0.2, 5.2, -0.5), v(1.5, 1.6, 1.4)), (v(-2.2, 1.6, -0.8), v(1.2, 1.3, 1.2)), (v(2.3, 1.7, 0.6), v(1.1, 1.4, 1.1)),
    ].into_iter().enumerate() {
        b.ellipsoid(c, r, Quat::from_rotation_y(k as f32), 16, 24, folds(raw_flesh(), pale(), 4.0 + k as f32));
    }
    // Mouth
    let q = Quat::from_rotation_x(0.12);
    b.ellipsoid(v(0.0, 2.2, -2.15), v(1.15, 1.35, 0.62), q, 9, 16, |_| srgb(0.16, 0.03, 0.05));
    for k in 0..16 {
        let a = k as f32 / 16.0 * TAU;
        let out = v(a.cos() * 1.12, a.sin() * 1.32, 0.0);
        let at = v(0.0, 2.2, -2.45) + out;
        b.add_tapered_segment(at, at - out * 0.42 - Vec3::Z * 0.52, 0.14, 0.0, 5, bone(), pale(), false, false);
    }
    b.set_glow(true);
    b.ellipsoid(v(0.0, 2.2, -2.62), v(0.42, 0.55, 0.20), Quat::IDENTITY, 7, 10, |_| [1.0, 0.36, 0.10]);
    for k in 0..15 {
        // Eyes and sores all over
        let a = k as f32 * 2.399;
        let y = 1.2 + 3.6 * hash(k + 3);
        let w = if y > 3.4 { 2.3 } else { 2.75 } * (1.0 - ((y - 2.4) / 4.2).powi(2)).max(0.1).sqrt();
        b.ellipsoid(v(a.cos() * w, y, a.sin() * w * 0.94), Vec3::splat(0.15 + 0.13 * hash(k + 50)), Quat::IDENTITY, 5, 8, |_| GLOW);
    }
    b.set_glow(false);
    // The people that it keeps: heads and arms that come out of the mass
    for k in 0..7 {
        let a = 0.5 + k as f32 * 0.83;
        let d = v(a.cos(), 0.0, a.sin());
        let at = d * 2.55 + Vec3::Y * (1.1 + 1.5 * hash(k + 70));
        b.ellipsoid(at + d * 0.28, v(0.17, 0.22, 0.18), Quat::from_rotation_y(-a), 6, 9, folds(pale(), dark(), 3.0));
        limb(&mut b, &[(at + Vec3::Y * -0.30, 0.10), (at + d * 0.55 - Vec3::Y * 0.12, 0.07), (at + d * 0.80 + Vec3::Y * 0.22, 0.05), (at + d * 0.90 + Vec3::Y * 0.42, 0.015)], 6, pale(), raw_flesh());
    }
    b.set_part(114);
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU + 0.25;
        let d = v(a.cos(), 0.0, a.sin());
        let h = 0.8 + 0.4 * hash(k + 90);
        limb(&mut b, &[(d * 2.2 + Vec3::Y * 0.8, 0.36), (d * 3.5 + Vec3::Y * 2.3 * h, 0.27), (d * 4.2 + Vec3::Y * 4.2 * h, 0.19), (d * 3.9 + Vec3::Y * 6.0 * h, 0.10), (d * 3.2 + Vec3::Y * 7.0 * h, 0.0)], 9, raw_flesh(), pale());
    }
    b.finish()
}

/// Patch of 3 m of living tissue that covers the ground.
pub fn creep() -> MeshData {
    use wiel_engine::mesh::builder::{self, fbm3, smooth, v3};
    use wiel_engine::types::{MAT_GLOW, MAT_SKIN};
    let mut b = builder::MeshBuilder::new(MAT_SKIN);
    const SIDES: usize = 22;
    let radius = |a: f32| 1.45 + 0.28 * (a * 3.0 + 0.4).sin() + 0.17 * (a * 7.0).sin();
    let rows: Vec<Vec<Vec3>> = [(1.0f32, -0.10f32), (0.86, 0.03), (0.60, 0.09), (0.32, 0.13), (0.02, 0.15)]
        .map(|(t, y)| (0..SIDES).map(|k| {
            let a = k as f32 / SIDES as f32 * TAU;
            let bump = 0.05 * (a * 5.0 + t * 9.0).sin() * (1.0 - t);
            v3(a.cos() * radius(a) * t, y + bump, a.sin() * radius(a) * t)
        }).collect())
        .to_vec();
    let m = b.mark();
    b.skin(&rows, true, true, raw_flesh());
    b.paint(m, |p, _, c| lerp_rgb(lerp_rgb(c, dark(), smooth(0.35, 0.65, fbm3(p * 1.7, 3))), pale(), smooth(0.62, 0.76, fbm3(p * 2.6 + Vec3::splat(9.0), 3)) * 0.7));
    for k in 0..7 {
        let a = k as f32 * 2.399;
        let (r, s) = (0.25 + 0.14 * k as f32, 0.07 + 0.06 * hash(k + 5));
        b.mat(if k % 3 == 0 { MAT_GLOW } else { MAT_SKIN });
        b.blob(v3(a.cos() * r, 0.10, a.sin() * r), v3(s, s * 1.2, s), 2.0, Quat::IDENTITY, 8, if k % 3 == 0 { [0.55, 0.75, 0.10] } else { srgb(0.62, 0.52, 0.26) });
    }
    b.finish_raw()
}
