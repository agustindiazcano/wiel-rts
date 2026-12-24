//! Creatures of the planet and the desert, on the rigs of `anim_beast.wgsl`:
//! - 80..=90 insects (scarab, mantis, queen): body, head, six legs, two scythes and abdomen
//! - 96..=98 worm: body, jaws and the soil it comes out of
//! - the tyrant shares the theropod rig and the builder android the humanoid one
//!
//! Pivots are mirrored in the shader. Fronts look to +Z.
use glam::vec3 as v;
use wiel_engine::mesh::flat::*;
use wiel_engine::types::Vertex;

fn hash(i: i32) -> f32 {
    ((i as f32 * 12.9898).sin() * 43758.547).rem_euclid(1.0)
}

struct Insect {
    /// Radii of the thorax and of the abdomen, and where the abdomen is.
    thorax: Vec3,
    abdomen: Vec3,
    abdomen_c: Vec3,
    head_c: Vec3,
    head_r: Vec3,
    leg: f32,
    /// Length of the scythes, 0 without them.
    scythe: f32,
    shell: [f32; 3],
    edge: [f32; 3],
    soft: [f32; 3],
    eye: [f32; 3],
}

/// Hips at (+-0.30, 0.62, 0.42 - 0.40 k); scythes at (+-0.26, 0.86, 0.55); abdomen at (0, 0.70, -0.40); neck at (0, 0.80, 0.62).
fn insect(t: Insect) -> MeshData {
    let mut b = MeshBuilder::new();
    let Insect { shell, edge, soft, .. } = t;
    // Plates: dark on top with lighter rims, soft below
    let plate = move |u: Vec3| {
        let rim = ((u.z * 11.0).sin() * 0.5 + 0.5).powi(4);
        lerp_rgb(lerp_rgb(shell, edge, rim * u.y.max(0.0)), soft, (-u.y * 1.5).clamp(0.0, 1.0))
    };
    b.set_part(80);
    b.ellipsoid(v(0.0, 0.74, 0.10), t.thorax, Quat::from_rotation_x(-0.12), 8, 14, plate);
    for k in 0..4 {
        let z = 0.42 - k as f32 * 0.24;
        for s in [-1.0_f32, 1.0] {
            let base = v(s * t.thorax.x * 0.55, 0.74 + t.thorax.y * 0.78, z);
            b.add_tapered_segment(base, base + v(s * 0.10, 0.20, -0.12), 0.05, 0.0, 5, shell, edge, false, false);
        }
    }

    b.set_part(81);
    b.ellipsoid(t.head_c, t.head_r, Quat::from_rotation_x(0.20), 7, 12, plate);
    for s in [-1.0_f32, 1.0] {
        let e = t.head_c + v(s * t.head_r.x * 0.72, t.head_r.y * 0.36, t.head_r.z * 0.42);
        b.glow_box(e, Vec3::splat(t.head_r.x * 0.30), t.eye);
        b.glow_box(e + v(-s * t.head_r.x * 0.30, t.head_r.y * 0.28, 0.0), Vec3::splat(t.head_r.x * 0.16), t.eye);
        // Mandibles
        let root = t.head_c + v(s * t.head_r.x * 0.55, -t.head_r.y * 0.45, t.head_r.z * 0.70);
        let mid = root + v(s * 0.08, -0.05, 0.16);
        b.add_tapered_segment(root, mid, 0.05, 0.038, 6, shell, edge, true, false);
        b.add_tapered_segment(mid, root + v(-s * 0.06, -0.08, 0.30), 0.038, 0.0, 6, edge, soft, false, false);
        // Antennae
        let a = t.head_c + v(s * 0.06, t.head_r.y * 0.85, t.head_r.z * 0.3);
        b.chain(&[(a, 0.018), (a + v(s * 0.10, 0.24, 0.10), 0.013), (a + v(s * 0.26, 0.30, 0.34), 0.003)], 4, shell, edge);
    }

    for k in 0..6 {
        let (pair, s) = (k / 2, if k % 2 == 0 { -1.0_f32 } else { 1.0 });
        b.set_part(82 + k as i8);
        let z = 0.42 - pair as f32 * 0.40;
        let out = [0.36_f32, 0.0, -0.42][pair];
        let hip = v(s * 0.30, 0.62, z);
        let knee = v(s * (0.62 + 0.10 * t.leg), 0.70 + 0.34 * t.leg, z + out * 0.55);
        let shin = v(s * (0.92 + 0.14 * t.leg), 0.34, z + out);
        let foot = v(s * (1.00 + 0.16 * t.leg), 0.0, z + out * 1.2);
        b.add_tapered_segment(hip, knee, 0.075, 0.060, 10, shell, shell, true, false);
        b.ellipsoid(knee, Vec3::splat(0.072), Quat::IDENTITY, 5, 8, |_| edge);
        b.add_tapered_segment(knee, shin, 0.058, 0.040, 9, shell, edge, false, false);
        b.add_tapered_segment(shin, foot, 0.040, 0.006, 8, edge, shell, false, false);
        b.add_tapered_segment(knee, knee + v(s * 0.06, 0.18, 0.0), 0.035, 0.0, 4, edge, edge, false, false);
    }

    if t.scythe > 0.0 {
        for (part, s) in [(88_i8, -1.0_f32), (89, 1.0)] {
            b.set_part(part);
            let sh = v(s * 0.26, 0.86, 0.55);
            let l = t.scythe;
            let elbow = sh + v(s * 0.16, 0.50 * l, 0.26 * l);
            let wrist = elbow + v(-s * 0.05, 0.10 * l, 0.52 * l);
            b.add_tapered_segment(sh, elbow, 0.085, 0.065, 10, shell, edge, true, false);
            b.ellipsoid(elbow, Vec3::splat(0.078), Quat::IDENTITY, 5, 8, |_| edge);
            b.add_tapered_segment(elbow, wrist, 0.075, 0.055, 10, shell, shell, false, false);
            // Blade that comes down
            b.chain(&[(wrist, 0.060), (wrist + v(-s * 0.02, -0.26 * l, 0.22 * l), 0.048), (wrist + v(-s * 0.05, -0.62 * l, 0.20 * l), 0.0)], 5, edge, soft);
            for i in 0..4 {
                let p = elbow.lerp(wrist, 0.2 + 0.2 * i as f32) - Vec3::Y * 0.05;
                b.add_tapered_segment(p, p + v(0.0, -0.13, 0.04), 0.022, 0.0, 4, edge, soft, false, false);
            }
        }
    }

    b.set_part(90);
    b.ellipsoid(t.abdomen_c, t.abdomen, Quat::from_rotation_x(0.16), 10, 16, move |u| {
        let ring = ((u.z * 16.0).sin() * 0.5 + 0.5).powi(3);
        lerp_rgb(lerp_rgb(shell, soft, ring * 0.55), soft, (-u.y * 1.2).clamp(0.0, 1.0))
    });
    for k in 0..5 {
        for s in [-1.0_f32, 1.0] {
            let z = 0.6 - 0.3 * k as f32;
            let w = (1.0 - z * z).max(0.0).sqrt();
            b.glow_box(t.abdomen_c + t.abdomen * v(s * 0.93 * w, 0.10, z), Vec3::splat(0.035 + 0.02 * t.abdomen.x), t.eye);
        }
    }
    b.finish()
}

/// Low armored beetle, in swarms.
pub fn scarab() -> MeshData {
    insect(Insect {
        thorax: v(0.40, 0.25, 0.46),
        abdomen: v(0.50, 0.36, 0.62),
        abdomen_c: v(0.0, 0.78, -0.62),
        head_c: v(0.0, 0.70, 0.74),
        head_r: v(0.21, 0.16, 0.22),
        leg: 0.2,
        scythe: 0.0,
        shell: srgb(0.24, 0.15, 0.10),
        edge: srgb(0.58, 0.34, 0.14),
        soft: srgb(0.62, 0.46, 0.30),
        eye: [1.0, 0.45, 0.06],
    })
}

/// Tall hunter with two scythes.
pub fn mantis() -> MeshData {
    insect(Insect {
        thorax: v(0.27, 0.27, 0.58),
        abdomen: v(0.24, 0.22, 0.72),
        abdomen_c: v(0.0, 0.76, -0.88),
        head_c: v(0.0, 1.02, 0.82),
        head_r: v(0.20, 0.15, 0.24),
        leg: 1.1,
        scythe: 1.0,
        shell: srgb(0.16, 0.24, 0.17),
        edge: srgb(0.46, 0.56, 0.22),
        soft: srgb(0.70, 0.66, 0.44),
        eye: [0.55, 1.0, 0.12],
    })
}

/// Mother of the hive: a crown of horns and a huge egg sac behind.
pub fn queen() -> MeshData {
    let mut m = insect(Insect {
        thorax: v(0.42, 0.34, 0.62),
        abdomen: v(0.68, 0.60, 1.35),
        abdomen_c: v(0.0, 0.86, -1.55),
        head_c: v(0.0, 1.14, 0.92),
        head_r: v(0.25, 0.19, 0.34),
        leg: 1.0,
        scythe: 1.25,
        shell: srgb(0.16, 0.12, 0.20),
        edge: srgb(0.46, 0.22, 0.44),
        soft: srgb(0.74, 0.56, 0.50),
        eye: [1.0, 0.16, 0.30],
    });
    let mut b = MeshBuilder::new();
    let (bone, dark) = (srgb(0.56, 0.38, 0.46), srgb(0.18, 0.13, 0.22));
    b.set_part(81);
    for k in 0..7 {
        let a = (k as f32 - 3.0) * 0.36;
        let root = v(a.sin() * 0.20, 1.24 + 0.08 * a.cos(), 0.74);
        let tip = root + v(a.sin() * 0.62, 0.62 * a.cos() + 0.06, -0.46);
        let mid = root.lerp(tip, 0.5) + v(0.0, 0.06, -0.06);
        b.chain(&[(root, 0.075), (mid, 0.052), (tip, 0.0)], 6, dark, bone);
    }
    // Webbing between the horns
    b.ellipsoid(v(0.0, 1.38, 0.60), v(0.36, 0.30, 0.07), Quat::from_rotation_x(-0.55), 7, 14, move |u| lerp_rgb(dark, bone, u.y.max(0.0) * 0.6));
    append(&mut m, b.finish());
    m
}

fn append(m: &mut MeshData, other: MeshData) {
    let base = m.vertices.len() as u16;
    m.vertices.extend(other.vertices);
    m.indices.extend(other.indices.into_iter().map(|i| i + base));
}

/// Worm that comes out of the ground: 2.7 m over it, with a round mouth.
pub fn worm() -> MeshData {
    let mut b = MeshBuilder::new();
    let (hide, ring, pale) = (srgb(0.46, 0.28, 0.22), srgb(0.28, 0.16, 0.14), srgb(0.76, 0.54, 0.44));
    b.set_part(96);
    const N: usize = 13;
    let at = |k: usize| {
        let t = k as f32 / N as f32;
        (v(0.0, -0.45 + 2.95 * (t * 1.35).min(1.0).powf(0.9), 0.95 * t * t * t), 0.46 - 0.10 * t + if k % 2 == 0 { 0.035 } else { 0.0 })
    };
    let pts: Vec<(Vec3, f32)> = (0..=N).map(at).collect();
    b.chain(&pts, 14, hide, ring);
    for k in 2..N {
        for s in 0..5 {
            // Bristles around each ring
            let a = s as f32 * 1.2566 + k as f32 * 0.6;
            let (c, r) = pts[k];
            let out = v(a.cos(), 0.15, a.sin());
            b.add_tapered_segment(c + out * r * 0.9, c + out * (r + 0.13), 0.030, 0.0, 4, ring, pale, false, false);
        }
        if k % 3 == 0 {
            for s in [-1.0_f32, 1.0] {
                b.glow_box(pts[k].0 + v(s * pts[k].1, 0.0, 0.0), Vec3::splat(0.07), [1.0, 0.30, 0.08]);
            }
        }
    }
    // Mouth at the top, which looks forward and down
    let (top, r) = pts[N];
    let q = Quat::from_rotation_x(0.95);
    b.ellipsoid(top + q * v(0.0, 0.02, 0.0), v(r * 0.92, 0.10, r * 0.92), q, 5, 14, |_| srgb(0.42, 0.06, 0.06));
    b.set_part(97);
    for k in 0..6 {
        let a = k as f32 * std::f32::consts::TAU / 6.0;
        let out = v(a.cos(), 0.0, a.sin());
        let p = |o: f32, y: f32| top + q * (out * o + v(0.0, y, 0.0));
        b.chain(&[(p(r * 0.86, -0.02), 0.13), (p(r * 1.12, 0.26), 0.095), (p(r * 0.70, 0.55), 0.0)], 6, hide, pale);
        for i in 0..2 {
            let o = r * (0.70 - 0.22 * i as f32);
            b.add_tapered_segment(p(o, 0.05), p(o * 0.55, 0.22), 0.035, 0.0, 4, pale, pale, false, false);
        }
    }
    b.set_part(98);
    for k in 0..11 {
        let a = k as f32 * std::f32::consts::TAU / 11.0;
        let (h, w) = (0.16 + 0.20 * hash(k), 0.22 + 0.16 * hash(k + 40));
        b.ellipsoid(v(a.cos() * 0.66, 0.02, a.sin() * 0.66), v(w, h, w), Quat::from_rotation_y(a), 5, 8, |_| srgb(0.42, 0.28, 0.20));
    }
    b.finish()
}

/// Two-legged giant with blades for arms, on the theropod rig (`beasts.rs`): hips at 0.98, neck at (0, 1.30, 0.72).
pub fn tyrant() -> MeshData {
    let (hide, plate) = (srgb(0.24, 0.20, 0.26), srgb(0.44, 0.35, 0.36));
    let mut m = super::beasts::theropod(super::beasts::Thero {
        body_c: v(0.0, 1.16, 0.18),
        body_r: v(0.40, 0.42, 0.66),
        head_c: v(0.0, 1.46, 1.06),
        head_r: v(0.22, 0.20, 0.40),
        thigh_r: 0.19,
        tail_r: 0.21,
        arm_len: 0.6,
        hide,
        belly: srgb(0.52, 0.38, 0.32),
        stripe: plate,
        eye: [1.0, 0.25, 0.05],
        sickle: true,
    });
    let mut b = MeshBuilder::new();
    let bone = srgb(0.70, 0.62, 0.50);
    // Ridge of plates along the back, and crest
    b.set_part(0);
    for k in 0..7 {
        let z = 0.72 - k as f32 * 0.19;
        for s in [-1.0_f32, 1.0] {
            let root = v(s * 0.12, 1.50 - 0.05 * (k as f32 - 3.0).abs(), z);
            b.add_tapered_segment(root, root + v(s * 0.15, 0.34 - 0.03 * k as f32, -0.14), 0.085, 0.0, 5, plate, bone, false, false);
        }
        b.ellipsoid(v(0.0, 1.50 - 0.04 * (k as f32 - 3.0).abs(), z), v(0.25, 0.08, 0.13), Quat::from_rotation_x(-0.2), 5, 10, |_| plate);
    }
    b.set_part(1);
    for s in [-1.0_f32, 1.0] {
        for k in 0..3 {
            let root = v(s * (0.10 + 0.05 * k as f32), 1.60, 0.92 - 0.08 * k as f32);
            b.chain(&[(root, 0.06), (root + v(s * 0.12, 0.16, -0.22), 0.045), (root + v(s * 0.16, 0.26, -0.52), 0.0)], 5, plate, bone);
        }
    }
    // Scythes: four blades
    b.set_part(6);
    for s in [-1.0_f32, 1.0] {
        for (y, z, l) in [(1.38_f32, 0.52_f32, 1.0_f32), (1.10, 0.62, 0.72)] {
            let sh = v(s * 0.34, y, z);
            let elbow = sh + v(s * 0.26, 0.20, 0.10) * l;
            let wrist = elbow + v(s * 0.02, -0.02, 0.48) * l;
            b.add_tapered_segment(sh, elbow, 0.10 * l, 0.075 * l, 10, hide, plate, true, false);
            b.add_tapered_segment(elbow, wrist, 0.085 * l, 0.06 * l, 10, plate, hide, true, false);
            b.chain(&[(wrist, 0.075 * l), (wrist + v(-s * 0.04, -0.20, 0.36) * l, 0.055 * l), (wrist + v(-s * 0.14, -0.66, 0.52) * l, 0.0)], 5, bone, plate);
        }
    }
    append(&mut m, b.finish());
    m
}

/// Unarmed android of the colony: white shells, orange bands and a tool pack.
pub fn builder() -> MeshData {
    let white = srgb(0.84, 0.84, 0.82);
    let mut m = super::beasts::machine_humanoid(super::beasts::Frame {
        chest: v(0.42, 0.34, 0.26),
        limb: 1.35,
        metal: white,
        joint: srgb(0.24, 0.25, 0.27),
        eye: [0.12, 0.70, 1.0],
        armored: false,
    });
    let mut b = MeshBuilder::new();
    let orange = srgb(0.90, 0.42, 0.08);
    b.set_part(32);
    b.add_box_transformed(v(0.0, 1.42, -0.22), v(0.34, 0.42, 0.18), Quat::IDENTITY, orange, 1.1, 0.75);
    b.add_box_transformed(v(0.0, 1.52, 0.02), v(0.46, 0.06, 0.30), Quat::IDENTITY, orange, 1.0, 1.0);
    b.glow_box(v(0.0, 1.66, -0.24), v(0.07, 0.07, 0.07), [1.0, 0.50, 0.05]);
    b.set_part(35);
    // Welding tool on the forearm
    b.add_tapered_segment(v(0.36, 1.10, 0.03), v(0.36, 0.92, 0.22), 0.045, 0.030, 7, orange, srgb(0.3, 0.3, 0.3), true, true);
    b.glow_box(v(0.36, 0.905, 0.235), Vec3::splat(0.035), [0.45, 0.80, 1.0]);
    append(&mut m, b.finish());
    m
}

/// Rounds limbs built from flat sides: neighbours that meet at a blunt angle share their normal,
/// and spikes, blades and boxes keep their edges.
pub fn rounded(mut mesh: MeshData) -> MeshData {
    let key = |v: &Vertex| (v.position.map(|c| (c * 4096.0).round() as i32), v.normal[3]);
    let normal = |v: &Vertex| Vec3::new(v.normal[0] as f32, v.normal[1] as f32, v.normal[2] as f32).normalize_or_zero();
    let mut meet: std::collections::HashMap<_, Vec<Vec3>> = std::collections::HashMap::new();
    for v in &mesh.vertices {
        let (n, all) = (normal(v), meet.entry(key(v)).or_default());
        // Each side counts once, however many triangles it has.
        if !all.iter().any(|o| o.dot(n) > 0.999) {
            all.push(n);
        }
    }
    for v in &mut mesh.vertices {
        let own = normal(v);
        let sum: Vec3 = meet[&key(v)].iter().filter(|o| o.dot(own) > 0.42).sum();
        let n = (sum.normalize_or(own) * 127.0).round();
        (v.normal[0], v.normal[1], v.normal[2]) = (n.x as i8, n.y as i8, n.z as i8);
    }
    mesh
}
