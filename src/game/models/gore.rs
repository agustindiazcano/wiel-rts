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

/// Liquid on the ground: a disc of radius 1 with a wavy edge.
pub fn puddle(material: u8) -> MeshData {
    const SIDES: usize = 36;
    let mut b = MeshBuilder::new(material);
    let edge = |k: usize, r: f32| {
        let a = (k % SIDES) as f32 / SIDES as f32 * std::f32::consts::TAU;
        let wave = 0.92 + 0.05 * (a * 3.0 + 0.7).sin() + 0.035 * (a * 7.0).sin();
        v3(a.cos() * r * wave, 0.0, a.sin() * r * wave)
    };
    for k in 0..SIDES {
        b.tri(v3(0.0, 0.0, 0.0), edge(k, 0.6), edge(k + 1, 0.6), [1.0; 3], v3(0.0, 1.0, 0.0));
        b.quad([edge(k, 0.6), edge(k, 1.0), edge(k + 1, 1.0), edge(k + 1, 0.6)], [0.86; 3], v3(0.0, 1.0, 0.0));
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
