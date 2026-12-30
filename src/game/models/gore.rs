//! Pieces of a body, and the stains on the ground.

use std::sync::LazyLock;

use glam::Quat;

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// The triangles of a rigged mesh that `keep` chooses, from their number and corners, as a mesh that no rig moves.
pub fn cut(whole: &MeshData, keep: impl Fn(usize, [&Vertex; 3]) -> bool) -> MeshData {
    let mut out = MeshData { vertices: Vec::new(), indices: Vec::new() };
    let mut place = vec![u16::MAX; whole.vertices.len()];
    for (k, t) in whole.indices.chunks_exact(3).enumerate() {
        if !keep(k, std::array::from_fn(|n| &whole.vertices[t[n] as usize])) {
            continue;
        }
        for &i in t {
            let slot = &mut place[i as usize];
            if *slot == u16::MAX {
                *slot = out.vertices.len() as u16;
                let mut v = whole.vertices[i as usize];
                v.normal[3] = 0;
                out.vertices.push(v);
            }
            out.indices.push(*slot);
        }
    }
    out
}

/// Parts of a rigged mesh as a mesh of their own, around the joint `at`.
fn piece(whole: &MeshData, parts: &[i8], at: [f32; 3]) -> MeshData {
    let mut out = cut(whole, |_, t| t.iter().all(|v| parts.contains(&v.normal[3])));
    out.vertices.iter_mut().for_each(|v| v.position = std::array::from_fn(|k| v.position[k] - at[k]));
    out
}

/// Part of an infected, from the same model as the living ones. The left ones are on the +X side.
pub fn dead(parts: &[i8], at: [f32; 3]) -> MeshData {
    static WHOLE: LazyLock<MeshData> = LazyLock::new(|| super::assets::infected().unwrap_or_else(|| super::zombie::build(0)));
    piece(&WHOLE, parts, at)
}

pub fn xeno(parts: &[i8], at: [f32; 3]) -> MeshData {
    piece(&super::creatures::alien(true), parts, at)
}

/// A lump of flesh with a bit of bone. The tint says whose it was.
pub fn meat() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    let m = b.mark();
    b.blob(v3(0.0, 0.0, 0.0), v3(0.13, 0.08, 0.10), 2.2, Quat::from_rotation_y(0.4), 12, [0.92; 3]);
    b.blob(v3(0.07, 0.02, -0.04), v3(0.07, 0.06, 0.08), 2.0, Quat::IDENTITY, 10, [0.80; 3]);
    b.sculpt(m, |p, n| p + n * (fbm3(p * 17.0, 2) - 0.5) * 0.05);
    b.mat(MAT_SKIN);
    b.cyl(v3(-0.16, 0.01, 0.02), v3(0.02, 0.0, 0.0), 0.016, 0.020, 8, [1.0; 3]);
    b.finish()
}

/// A plate with torn cables.
pub fn shrapnel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    b.bx_rot(v3(0.0, 0.0, 0.0), v3(0.26, 0.035, 0.18), Quat::from_rotation_z(0.2), srgb(0.55, 0.57, 0.60));
    b.bx_rot(v3(0.09, 0.03, 0.02), v3(0.12, 0.05, 0.08), Quat::from_rotation_y(0.7), srgb(0.40, 0.42, 0.45));
    b.mat(MAT_PLAIN);
    b.tube(&[v3(-0.10, 0.02, 0.0), v3(-0.18, 0.05, 0.03), v3(-0.24, 0.02, 0.01)], 0.009, 0.007, 6, srgb(0.65, 0.12, 0.08));
    b.tube(&[v3(-0.09, 0.01, 0.05), v3(-0.16, 0.0, 0.09), v3(-0.21, 0.03, 0.12)], 0.009, 0.007, 6, srgb(0.14, 0.14, 0.15));
    b.finish()
}

/// Organic 3D domed liquid blood pool: asymmetric multi-lobed silhouette, gentle liquid meniscus
/// dome with radially curved normals so specular light and reflections catch across every viewing
/// angle, deep dark pooled core, wet crimson body, darker outer meniscus, and detached satellite
/// droplets around the perimeter.
pub fn puddle(material: u8) -> MeshData {
    const SIDES: usize = 40;
    let mut b = MeshBuilder::new(material);
    let lobe_at = |a: f32| {
        0.84
            + 0.14 * (a * 2.0 + 0.4).sin()
            + 0.11 * (a * 3.0 - 0.8).cos()
            + 0.06 * (a * 5.0 + 1.3).sin()
            + 0.035 * (a * 9.0).cos()
    };
    let ring = |k: usize, r: f32, y: f32| {
        let a = (k % SIDES) as f32 / SIDES as f32 * std::f32::consts::TAU;
        let lobe = lobe_at(a);
        v3(a.cos() * r * lobe, y, a.sin() * r * lobe)
    };
    // Curved meniscus normals + subtle organic ripple so sky & sun glints shimmer across the pool
    let norm = |k: usize, tilt: f32| {
        let a = (k % SIDES) as f32 / SIDES as f32 * std::f32::consts::TAU;
        let rip = 0.065 * (a * 4.0 + 0.5).sin() + 0.045 * (a * 7.0 - 0.9).cos();
        let t = (tilt + rip).max(0.02);
        v3(a.cos() * t, 1.0, a.sin() * t).normalize()
    };
    let c0 = [0.58; 3];
    let c1 = [0.76; 3];
    let c2 = [0.95; 3];
    let c3 = [0.52; 3];
    let center = v3(0.0, 0.012, 0.0);
    let n_up = v3(0.04, 1.0, -0.03).normalize();
    for k in 0..SIDES {
        let n1 = norm(k, 0.06);
        let n2 = norm(k, 0.14);
        let n3 = norm(k, 0.46);
        b.tri(center, ring(k, 0.34, 0.0115), ring(k + 1, 0.34, 0.0115), c0, n_up);
        b.quad([ring(k, 0.34, 0.0115), ring(k, 0.62, 0.0105), ring(k + 1, 0.62, 0.0105), ring(k + 1, 0.34, 0.0115)], c1, n1);
        b.quad([ring(k, 0.62, 0.0105), ring(k, 0.86, 0.0085), ring(k + 1, 0.86, 0.0085), ring(k + 1, 0.62, 0.0105)], c2, n2);
        b.quad([ring(k, 0.86, 0.0085), ring(k, 1.0, 0.001), ring(k + 1, 1.0, 0.001), ring(k + 1, 0.86, 0.0085)], c3, n3);
    }
    // Detached satellite domed droplets around the main pool (classic EBT silhouette)
    const SATS: [(f32, f32, f32, f32); 5] = [
        (0.45, 1.18, 0.13, 0.08),
        (1.62, 1.26, 0.10, 0.065),
        (2.85, 1.14, 0.15, 0.095),
        (4.10, 1.32, 0.09, 0.055),
        (5.38, 1.20, 0.12, 0.075),
    ];
    for &(ang, dist, rx, rz) in &SATS {
        let (ca, sa) = (ang.cos(), ang.sin());
        let cx = ca * dist;
        let cz = sa * dist;
        let pt = |j: usize| {
            let t = (j % 8) as f32 / 8.0 * std::f32::consts::TAU;
            let lx = t.cos() * rx;
            let lz = t.sin() * rz;
            v3(cx + lx * ca - lz * sa, 0.001, cz + lx * sa + lz * ca)
        };
        let sat_n = v3(ca * 0.28, 1.0, sa * 0.28).normalize();
        for j in 0..8 {
            b.tri(v3(cx, 0.008, cz), pt(j), pt(j + 1), [0.85; 3], sat_n);
        }
    }
    b.finish_raw()
}

/// Wet teardrop / ballistic fluid streak oriented along +Z (bulbous leading head, tapered tail).
/// Uses `MAT_RESIN` for glossy wet blood or `MAT_GLOW` for glowing corrosive alien acid.
pub fn blood_drop(material: u8) -> MeshData {
    let mut b = MeshBuilder::new(material);
    let c = [1.0; 3];
    let tail = [0.78; 3];
    b.loft(
        &[
            rz(0.0, 0.0, -0.78, 0.03, 0.03, tail),
            rz(0.0, 0.0, -0.45, 0.14, 0.13, tail),
            rz(0.0, 0.0, -0.10, 0.28, 0.26, c),
            rz(0.0, 0.0, 0.22, 0.36, 0.34, c),
            rz(0.0, 0.0, 0.44, 0.26, 0.25, c),
            rz(0.0, 0.0, 0.56, 0.06, 0.06, c),
        ],
        8,
        true,
        true,
    );
    b.finish()
}
