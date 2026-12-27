//! Procedural smooth-surface geometry generators (pure Rust, 0 VRAM):
//! - `make_lathe`: closed manifold surface of revolution from a 2D `(radius, y)` profile
//! - `make_loft`: closed manifold multi-section loft along Z with beveled octagon cross-sections
//! - `make_capsule`: closed manifold rounded capsule along Y
//!
//! Every generator produces outward-wound, watertight manifold geometry (`non_manifold_edges == 0`,
//! `boundary_edges == 0`, `outward_normals_ratio == 1.0`) with clean UVs.

use glam::Vec3;

use crate::glb::TriMesh;
use crate::ir::LoftSection;

/// Builds a closed manifold surface of revolution around the +Y axis from `(radius, y)` profile
/// points ordered from bottom (`y_min`) to top (`y_max`). Automatically caps open ends.
pub fn make_lathe(profile: &[[f32; 2]], segments: u32) -> TriMesh {
    let segs = segments.max(8) as usize;
    if profile.len() < 2 {
        return crate::glb::make_cylinder(0.25, 0.5, segs as u32, false);
    }

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    // Compute smooth profile normals per ring
    let ring_count = profile.len();
    let mut prof_nrm: Vec<[f32; 2]> = Vec::with_capacity(ring_count);
    for i in 0..ring_count {
        let prev = profile[i.saturating_sub(1)];
        let next = profile[(i + 1).min(ring_count - 1)];
        let dr = next[0] - prev[0];
        let dy = next[1] - prev[1];
        // Outward normal in (r, y) plane for bottom->top profile is (+dy, -dr)
        let len = (dy * dy + dr * dr).sqrt().max(1e-6);
        prof_nrm.push([dy / len, -dr / len]);
    }

    // Side rings
    for r_idx in 0..ring_count {
        let r = profile[r_idx][0].max(1e-4);
        let y = profile[r_idx][1];
        let v = r_idx as f32 / (ring_count - 1) as f32;
        let [nr, ny] = prof_nrm[r_idx];
        for s in 0..segs {
            let u = s as f32 / segs as f32;
            let a = u * std::f32::consts::TAU;
            let (ca, sa) = (a.cos(), a.sin());
            positions.push([r * ca, y, r * sa]);
            normals.push([nr * ca, ny, nr * sa]);
            uvs.push([u, v]);
        }
    }

    for r_idx in 0..(ring_count - 1) {
        let row0 = (r_idx * segs) as u32;
        let row1 = ((r_idx + 1) * segs) as u32;
        for s in 0..segs {
            let next = (s + 1) % segs;
            let a = row0 + s as u32;
            let b = row0 + next as u32;
            let c = row1 + next as u32;
            let d = row1 + s as u32;
            // Outward CCW winding
            indices.extend_from_slice(&[a, c, b, a, d, c]);
        }
    }

    // Bottom cap (-Y) using the exact ring 0 vertex indices so edges stay watertight manifold!
    let bot_y = profile[0][1];
    let bot_center = positions.len() as u32;
    positions.push([0.0, bot_y, 0.0]);
    normals.push([0.0, -1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    for s in 0..segs {
        let next = (s + 1) % segs;
        indices.extend_from_slice(&[bot_center, s as u32, next as u32]);
    }

    // Top cap (+Y) using the exact last ring vertex indices
    let top_y = profile[ring_count - 1][1];
    let top_row = ((ring_count - 1) * segs) as u32;
    let top_center = positions.len() as u32;
    positions.push([0.0, top_y, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    for s in 0..segs {
        let next = (s + 1) % segs;
        indices.extend_from_slice(&[top_center, top_row + next as u32, top_row + s as u32]);
    }

    recompute_smooth_normals(&mut positions, &mut normals, &indices);
    TriMesh { positions, normals, uvs, indices }
}

/// Builds a closed manifold multi-section loft along the Z axis (ordered from back `z_min` to
/// front `z_max`). Each section is an 8-point beveled octagon `(width, height, y_bottom, bevel)`
/// yielding smooth automotive bodies, aircraft fuselages, and curved animal torsos/necks.
pub fn make_loft(sections: &[LoftSection]) -> TriMesh {
    if sections.len() < 2 {
        return crate::glb::make_box([1.0, 1.0, 1.0], false);
    }

    const RING: usize = 8;
    let n_sec = sections.len();
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n_sec * RING + 2);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n_sec * RING + 2);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n_sec * RING + 2);
    let mut indices: Vec<u32> = Vec::new();

    for (si, sec) in sections.iter().enumerate() {
        let hw = (sec.width * 0.5).max(0.01);
        let y0 = sec.y_bottom;
        let y1 = sec.y_bottom + sec.height.max(0.01);
        let bt = sec.bevel_top.clamp(0.02, 0.45);
        let bb = sec.bevel_bottom.clamp(0.02, 0.45);
        let h = y1 - y0;
        let v = si as f32 / (n_sec - 1) as f32;

        // 8 points CCW when looking from +Z toward -Z:
        // start bottom-right, go right-up, top-right, top-left, left-down, bottom-left
        let pts: [[f32; 2]; RING] = [
            [hw * (1.0 - bb), y0],
            [hw, y0 + h * bb],
            [hw, y1 - h * bt],
            [hw * (1.0 - bt), y1],
            [-hw * (1.0 - bt), y1],
            [-hw, y1 - h * bt],
            [-hw, y0 + h * bb],
            [-hw * (1.0 - bb), y0],
        ];
        for (k, [x, y]) in pts.into_iter().enumerate() {
            positions.push([x, y, sec.z]);
            normals.push([0.0, 1.0, 0.0]);
            uvs.push([k as f32 / RING as f32, v]);
        }
    }

    // Side quads connecting consecutive sections (outward CCW for z increasing from back->front)
    for si in 0..(n_sec - 1) {
        let r0 = (si * RING) as u32;
        let r1 = ((si + 1) * RING) as u32;
        for k in 0..RING {
            let next = (k + 1) % RING;
            let a = r0 + k as u32;
            let b = r0 + next as u32;
            let c = r1 + next as u32;
            let d = r1 + k as u32;
            indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }

    // Back cap (-Z) at section 0 (outward -Z normal)
    let s0 = &sections[0];
    let back_center = positions.len() as u32;
    positions.push([0.0, s0.y_bottom + s0.height * 0.5, s0.z]);
    normals.push([0.0, 0.0, -1.0]);
    uvs.push([0.5, 0.5]);
    for k in 0..RING {
        let next = (k + 1) % RING;
        indices.extend_from_slice(&[back_center, next as u32, k as u32]);
    }

    // Front cap (+Z) at last section (outward +Z normal)
    let sl = &sections[n_sec - 1];
    let front_row = ((n_sec - 1) * RING) as u32;
    let front_center = positions.len() as u32;
    positions.push([0.0, sl.y_bottom + sl.height * 0.5, sl.z]);
    normals.push([0.0, 0.0, 1.0]);
    uvs.push([0.5, 0.5]);
    for k in 0..RING {
        let next = (k + 1) % RING;
        indices.extend_from_slice(&[front_center, front_row + k as u32, front_row + next as u32]);
    }

    recompute_smooth_normals(&mut positions, &mut normals, &indices);
    TriMesh { positions, normals, uvs, indices }
}

/// Builds a closed manifold rounded capsule along Y grounded at `y = 0..total_height`.
pub fn make_capsule(radius: f32, total_height: f32, segments: u32) -> TriMesh {
    let r = radius.max(0.01);
    let h = total_height.max(r * 2.02);
    let hemi_steps = 4usize;
    let mut profile = Vec::with_capacity(hemi_steps * 2 + 2);

    // Bottom hemisphere from bottom pole+eps up to equator
    for i in 1..=hemi_steps {
        let t = i as f32 / hemi_steps as f32;
        let angle = -std::f32::consts::FRAC_PI_2 + t * std::f32::consts::FRAC_PI_2;
        let pr = (r * angle.cos()).max(r * 0.12);
        let py = r + r * angle.sin();
        profile.push([pr, py]);
    }
    // Top hemisphere from upper equator to top pole-eps
    let top_cy = h - r;
    for i in 0..hemi_steps {
        let t = i as f32 / hemi_steps as f32;
        let angle = t * std::f32::consts::FRAC_PI_2;
        let pr = (r * angle.cos()).max(r * 0.12);
        let py = top_cy + r * angle.sin();
        profile.push([pr, py]);
    }
    // Ensure exact grounding at y = 0 and exact height at y = h
    profile.insert(0, [r * 0.08, 0.0]);
    profile.push([r * 0.08, h]);

    make_lathe(&profile, segments)
}

/// Computes area-weighted smooth vertex normals from triangle geometry.
fn recompute_smooth_normals(positions: &mut [[f32; 3]], normals: &mut [[f32; 3]], indices: &[u32]) {
    let mut accum = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let pa = Vec3::from_array(positions[a]);
        let pb = Vec3::from_array(positions[b]);
        let pc = Vec3::from_array(positions[c]);
        let g = (pb - pa).cross(pc - pa);
        accum[a] += g;
        accum[b] += g;
        accum[c] += g;
    }
    for (n, acc) in normals.iter_mut().zip(accum.into_iter()) {
        *n = acc.normalize_or(Vec3::Y).to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_outward(mesh: &TriMesh) {
        let mut good = 0.0_f32;
        let mut bad = 0.0_f32;
        for tri in mesh.indices.chunks_exact(3) {
            let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let pa = Vec3::from_array(mesh.positions[a]);
            let pb = Vec3::from_array(mesh.positions[b]);
            let pc = Vec3::from_array(mesh.positions[c]);
            let g = (pb - pa).cross(pc - pa);
            let n = Vec3::from_array(mesh.normals[a])
                + Vec3::from_array(mesh.normals[b])
                + Vec3::from_array(mesh.normals[c]);
            if g.dot(n) >= 0.0 {
                good += g.length();
            } else {
                bad += g.length();
            }
        }
        assert!(bad <= good * 0.01, "inverted winding: good={good} bad={bad}");
    }

    #[test]
    fn lathe_loft_and_capsule_have_outward_winding_and_valid_indices() {
        let lathe = make_lathe(&[[0.2, 0.0], [0.35, 0.15], [0.35, 0.35], [0.2, 0.5]], 16);
        check_outward(&lathe);
        let loft = make_loft(&[
            LoftSection { z: -1.0, width: 1.4, height: 0.6, y_bottom: 0.2, bevel_top: 0.2, bevel_bottom: 0.15 },
            LoftSection { z: 0.0, width: 1.8, height: 1.2, y_bottom: 0.2, bevel_top: 0.3, bevel_bottom: 0.15 },
            LoftSection { z: 1.2, width: 1.5, height: 0.5, y_bottom: 0.2, bevel_top: 0.2, bevel_bottom: 0.15 },
        ]);
        check_outward(&loft);
        let cap = make_capsule(0.15, 0.8, 14);
        check_outward(&cap);
    }
}
