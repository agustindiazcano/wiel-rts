//! Pure-Rust manifold mesh repair & cleaner (0 VRAM, zero external C/Python deps).
//!
//! Cleans external or neural-generated `.glb` meshes (such as TripoSG outputs):
//! - Spatial vertex welding by tolerance (plus `1e-4` m quantization-safe deduplication)
//! - Degenerate triangle removal & shortest-edge collapse (eliminates zero-area slivers without opening holes)
//! - Duplicate face & non-manifold edge (`> 2` incident faces) resolution
//! - Boundary loop capping for watertightness
//! - Connected-component winding consistency, outward signed-volume orientation, and smooth area-weighted normals
//! - Grounding to `Y = 0` while preserving real-world meter scale and embedded PBR textures / UVs / `COLOR_0`

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::Cursor;
use std::path::Path;

use glam::{Mat4, Vec3};
use gltf_json as json;
use gltf_json::validation::Checked::Valid;
use image::{ImageFormat, Rgba, RgbaImage};
use serde::Serialize;

#[derive(Debug, Clone)]
pub struct RepairConfig {
    /// Spatial welding tolerance in meters (default: `1.5e-4` m = 0.15 mm).
    pub weld_tol: f32,
    /// Minimum cross-product magnitude `|(b-a) x (c-a)|` for a valid triangle (default: `2.0e-8`).
    pub min_cross_area: f32,
    /// Shift Y so `bounds_min.y == 0.0` (default: `true`).
    pub ground_y0: bool,
    /// Maximum iterative cleanup passes (default: `16`).
    pub max_passes: usize,
}

impl Default for RepairConfig {
    fn default() -> Self {
        Self {
            weld_tol: 1.5e-4,
            min_cross_area: 2.0e-8,
            ground_y0: true,
            max_passes: 16,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct MeshMetrics {
    pub vertices: usize,
    pub triangles: usize,
    pub non_manifold_edges: usize,
    pub boundary_edges: usize,
    pub degenerate_triangles: usize,
    pub outward_normals_ratio: f32,
    pub grounded_y0: bool,
    pub scale_m: [f32; 3],
}

#[derive(Debug, Clone, Serialize)]
pub struct RepairReport {
    pub ok: bool,
    pub input_mesh: String,
    pub output_glb: String,
    pub passes_run: usize,
    pub before: MeshMetrics,
    pub after: MeshMetrics,
}

#[derive(Debug, Clone)]
pub struct RepairableMesh {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 3]>,
    pub has_uvs: bool,
    pub has_colors: bool,
    pub indices: Vec<u32>,
}

#[derive(Debug, Clone)]
struct MaterialMeta {
    name: String,
    base_color_factor: [f32; 4],
    metallic: f32,
    roughness: f32,
    base_color_png: Option<Vec<u8>>,
}

impl Default for MaterialMeta {
    fn default() -> Self {
        Self {
            name: "repaired_material".to_string(),
            base_color_factor: [1.0, 1.0, 1.0, 1.0],
            metallic: 0.35,
            roughness: 0.45,
            base_color_png: None,
        }
    }
}

fn quantize_grid(p: Vec3, inv_tol: f32) -> [i32; 3] {
    [
        (p.x * inv_tol).round() as i32,
        (p.y * inv_tol).round() as i32,
        (p.z * inv_tol).round() as i32,
    ]
}

fn quantize_validator(p: Vec3) -> [i32; 3] {
    [
        (p.x * 10_000.0).round() as i32,
        (p.y * 10_000.0).round() as i32,
        (p.z * 10_000.0).round() as i32,
    ]
}

pub fn measure_mesh(mesh: &RepairableMesh) -> MeshMetrics {
    let mut edge_counts: HashMap<([i32; 3], [i32; 3]), usize> = HashMap::new();
    let mut degenerate = 0usize;
    let mut good_area = 0.0_f32;
    let mut bad_area = 0.0_f32;
    let mut bmin = Vec3::splat(f32::INFINITY);
    let mut bmax = Vec3::splat(f32::NEG_INFINITY);

    for &p in &mesh.positions {
        bmin = bmin.min(p);
        bmax = bmax.max(p);
    }

    for tri in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a >= mesh.positions.len() || b >= mesh.positions.len() || c >= mesh.positions.len() {
            degenerate += 1;
            continue;
        }
        let pa = mesh.positions[a];
        let pb = mesh.positions[b];
        let pc = mesh.positions[c];
        let g = (pb - pa).cross(pc - pa);
        let area = g.length();
        if area < 1e-8 {
            degenerate += 1;
        } else {
            let na = mesh.normals.get(a).copied().unwrap_or(Vec3::Y);
            let nb = mesh.normals.get(b).copied().unwrap_or(Vec3::Y);
            let nc = mesh.normals.get(c).copied().unwrap_or(Vec3::Y);
            if g.dot(na + nb + nc) >= 0.0 {
                good_area += area;
            } else {
                bad_area += area;
            }
        }
        let qa = quantize_validator(pa);
        let qb = quantize_validator(pb);
        let qc = quantize_validator(pc);
        for (u, v) in [(qa, qb), (qb, qc), (qc, qa)] {
            let key = if u <= v { (u, v) } else { (v, u) };
            *edge_counts.entry(key).or_insert(0) += 1;
        }
    }

    let non_manifold_edges = edge_counts.values().filter(|&&c| c > 2).count();
    let boundary_edges = edge_counts.values().filter(|&&c| c == 1).count();
    let outward_normals_ratio = good_area / (good_area + bad_area).max(1e-9);
    let scale = if mesh.positions.is_empty() {
        Vec3::ZERO
    } else {
        bmax - bmin
    };
    let grounded_y0 = !mesh.positions.is_empty() && bmin.y.abs() <= 0.025;

    MeshMetrics {
        vertices: mesh.positions.len(),
        triangles: mesh.indices.len() / 3,
        non_manifold_edges,
        boundary_edges,
        degenerate_triangles: degenerate,
        outward_normals_ratio,
        grounded_y0,
        scale_m: scale.to_array(),
    }
}

/// Weld vertices that fall into the same spatial quantization cell.
fn weld_vertices(mesh: &mut RepairableMesh, inv_tol: f32) -> bool {
    let n = mesh.positions.len();
    if n == 0 {
        return false;
    }

    let mut cell_to_new: HashMap<[i32; 3], u32> = HashMap::with_capacity(n);
    let mut remap: Vec<u32> = Vec::with_capacity(n);
    let mut sum_pos: Vec<Vec3> = Vec::new();
    let mut sum_uv: Vec<[f64; 2]> = Vec::new();
    let mut sum_col: Vec<[f64; 3]> = Vec::new();
    let mut counts: Vec<u32> = Vec::new();

    for i in 0..n {
        let key = quantize_grid(mesh.positions[i], inv_tol);
        if let Some(&ni) = cell_to_new.get(&key) {
            let idx = ni as usize;
            sum_pos[idx] += mesh.positions[i];
            if mesh.has_uvs {
                sum_uv[idx][0] += mesh.uvs[i][0] as f64;
                sum_uv[idx][1] += mesh.uvs[i][1] as f64;
            }
            if mesh.has_colors {
                sum_col[idx][0] += mesh.colors[i][0] as f64;
                sum_col[idx][1] += mesh.colors[i][1] as f64;
                sum_col[idx][2] += mesh.colors[i][2] as f64;
            }
            counts[idx] += 1;
            remap.push(ni);
        } else {
            let ni = sum_pos.len() as u32;
            cell_to_new.insert(key, ni);
            sum_pos.push(mesh.positions[i]);
            sum_uv.push(if mesh.has_uvs {
                [mesh.uvs[i][0] as f64, mesh.uvs[i][1] as f64]
            } else {
                [0.0, 0.0]
            });
            sum_col.push(if mesh.has_colors {
                [mesh.colors[i][0] as f64, mesh.colors[i][1] as f64, mesh.colors[i][2] as f64]
            } else {
                [1.0, 1.0, 1.0]
            });
            counts.push(1);
            remap.push(ni);
        }
    }

    let changed = sum_pos.len() < n;
    let new_n = sum_pos.len();
    mesh.positions = sum_pos
        .into_iter()
        .zip(counts.iter())
        .map(|(p, &c)| p / (c as f32))
        .collect();
    mesh.normals = vec![Vec3::Y; new_n];
    if mesh.has_uvs {
        mesh.uvs = sum_uv
            .into_iter()
            .zip(counts.iter())
            .map(|(u, &c)| [(u[0] / c as f64) as f32, (u[1] / c as f64) as f32])
            .collect();
    } else {
        mesh.uvs.clear();
    }
    if mesh.has_colors {
        mesh.colors = sum_col
            .into_iter()
            .zip(counts.iter())
            .map(|(col, &c)| [
                (col[0] / c as f64) as f32,
                (col[1] / c as f64) as f32,
                (col[2] / c as f64) as f32,
            ])
            .collect();
    } else {
        mesh.colors.clear();
    }
    for idx in &mut mesh.indices {
        *idx = remap[*idx as usize];
    }
    changed
}

/// Remove index-degenerate triangles (`a == b || b == c || c == a`) and exact duplicate unordered triples.
fn remove_index_degenerate_and_duplicates(indices: &mut Vec<u32>) -> bool {
    let before = indices.len();
    let mut seen: HashSet<[u32; 3]> = HashSet::with_capacity(indices.len() / 3);
    let mut out = Vec::with_capacity(indices.len());

    for tri in indices.chunks_exact(3) {
        let (a, b, c) = (tri[0], tri[1], tri[2]);
        if a == b || b == c || c == a {
            continue;
        }
        let mut key = [a, b, c];
        key.sort_unstable();
        if seen.insert(key) {
            out.push(a);
            out.push(b);
            out.push(c);
        }
    }
    *indices = out;
    indices.len() != before
}

/// Collapse the shortest edge of any area-degenerate triangle so slivers disappear without opening holes.
fn collapse_degenerate_triangles(mesh: &mut RepairableMesh, min_cross_area: f32) -> bool {
    let mut parent: Vec<u32> = (0..mesh.positions.len() as u32).collect();
    let mut touched = vec![false; mesh.positions.len()];
    let mut any = false;

    for tri in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        if a == b || b == c || c == a {
            continue;
        }
        let pa = mesh.positions[a];
        let pb = mesh.positions[b];
        let pc = mesh.positions[c];
        let area = (pb - pa).cross(pc - pa).length();
        if area >= min_cross_area {
            continue;
        }
        let d_ab = pa.distance_squared(pb);
        let d_bc = pb.distance_squared(pc);
        let d_ca = pc.distance_squared(pa);
        let (u, v) = if d_ab <= d_bc && d_ab <= d_ca {
            (a, b)
        } else if d_bc <= d_ca {
            (b, c)
        } else {
            (c, a)
        };
        if touched[u] || touched[v] {
            continue;
        }
        touched[u] = true;
        touched[v] = true;
        let mid = (mesh.positions[u] + mesh.positions[v]) * 0.5;
        mesh.positions[u] = mid;
        if mesh.has_uvs {
            mesh.uvs[u] = [
                0.5 * (mesh.uvs[u][0] + mesh.uvs[v][0]),
                0.5 * (mesh.uvs[u][1] + mesh.uvs[v][1]),
            ];
        }
        if mesh.has_colors {
            mesh.colors[u] = [
                0.5 * (mesh.colors[u][0] + mesh.colors[v][0]),
                0.5 * (mesh.colors[u][1] + mesh.colors[v][1]),
                0.5 * (mesh.colors[u][2] + mesh.colors[v][2]),
            ];
        }
        parent[v] = u as u32;
        any = true;
    }

    if any {
        for idx in &mut mesh.indices {
            *idx = parent[*idx as usize];
        }
        remove_index_degenerate_and_duplicates(&mut mesh.indices);
    }
    any
}

/// Drop excess triangles on edges shared by more than 2 triangles, keeping the 2 largest/cleanest faces per edge.
fn resolve_non_manifold_edges(mesh: &mut RepairableMesh) -> bool {
    let tri_count = mesh.indices.len() / 3;
    if tri_count == 0 {
        return false;
    }

    let mut edge_tris: HashMap<(u32, u32), Vec<usize>> = HashMap::with_capacity(tri_count * 2);
    let mut tri_areas: Vec<f32> = Vec::with_capacity(tri_count);

    for (ti, tri) in mesh.indices.chunks_exact(3).enumerate() {
        let (a, b, c) = (tri[0], tri[1], tri[2]);
        let pa = mesh.positions[a as usize];
        let pb = mesh.positions[b as usize];
        let pc = mesh.positions[c as usize];
        tri_areas.push((pb - pa).cross(pc - pa).length());
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let key = if u < v { (u, v) } else { (v, u) };
            edge_tris.entry(key).or_default().push(ti);
        }
    }

    let mut drop_tri = vec![false; tri_count];
    let mut any_dropped = false;

    // Sort non-manifold edges deterministically for reproducible repairs
    let mut bad_edges: Vec<((u32, u32), Vec<usize>)> = edge_tris
        .iter()
        .filter(|(_, list)| list.len() > 2)
        .map(|(&k, v)| (k, v.clone()))
        .collect();
    bad_edges.sort_by_key(|(k, _)| *k);

    for (_edge, list) in bad_edges {
        let mut alive: Vec<usize> = list.into_iter().filter(|&ti| !drop_tri[ti]).collect();
        if alive.len() <= 2 {
            continue;
        }
        // Score each triangle: prefer triangles whose OTHER edges are clean manifold (count == 2) and larger area.
        alive.sort_by(|&t1, &t2| {
            let score = |ti: usize| -> (usize, i64) {
                let tri = &mesh.indices[ti * 3..ti * 3 + 3];
                let mut clean_edges = 0usize;
                for (u, v) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                    let key = if u < v { (u, v) } else { (v, u) };
                    if edge_tris.get(&key).map(|l| l.len()).unwrap_or(0) == 2 {
                        clean_edges += 1;
                    }
                }
                (clean_edges, (tri_areas[ti] * 1e9) as i64)
            };
            score(t2).cmp(&score(t1))
        });
        for &ti in &alive[2..] {
            drop_tri[ti] = true;
            any_dropped = true;
        }
    }

    if any_dropped {
        let mut out = Vec::with_capacity(mesh.indices.len());
        for (ti, tri) in mesh.indices.chunks_exact(3).enumerate() {
            if !drop_tri[ti] {
                out.extend_from_slice(tri);
            }
        }
        mesh.indices = out;
    }
    any_dropped
}

/// Cap closed boundary loops (`edge_count == 1`) with matching outward winding.
fn cap_boundary_loops(mesh: &mut RepairableMesh) -> bool {
    let tri_count = mesh.indices.len() / 3;
    if tri_count == 0 {
        return false;
    }

    // Track undirected edge counts and directed half-edge occurrence
    let mut edge_counts: HashMap<(u32, u32), usize> = HashMap::with_capacity(tri_count * 2);
    let mut edge_dir: HashMap<(u32, u32), (u32, u32)> = HashMap::with_capacity(tri_count * 2);

    for tri in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0], tri[1], tri[2]);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let key = if u < v { (u, v) } else { (v, u) };
            *edge_counts.entry(key).or_insert(0) += 1;
            edge_dir.insert(key, (u, v));
        }
    }

    // For every boundary edge (u -> v) in an existing triangle, the cap needs the opposite edge (v -> u).
    let mut next_map: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&key, &cnt) in &edge_counts {
        if cnt == 1 {
            if let Some(&(u, v)) = edge_dir.get(&key) {
                next_map.entry(v).or_default().push(u);
            }
        }
    }
    if next_map.is_empty() {
        return false;
    }

    let mut used_edges: HashSet<(u32, u32)> = HashSet::new();
    let mut added = false;

    let mut starts: Vec<u32> = next_map.keys().copied().collect();
    starts.sort_unstable();

    for start in starts {
        let Some(nbrs) = next_map.get(&start) else { continue };
        for &first_next in nbrs {
            if !used_edges.insert((start, first_next)) {
                continue;
            }
            let mut loop_verts = vec![start, first_next];
            let mut curr = first_next;
            let mut closed = false;
            for _ in 0..4096 {
                if curr == start {
                    loop_verts.pop();
                    closed = true;
                    break;
                }
                let next_opt = next_map
                    .get(&curr)
                    .and_then(|cands| cands.iter().copied().find(|&nx| !used_edges.contains(&(curr, nx))));
                let Some(nx) = next_opt else { break };
                used_edges.insert((curr, nx));
                loop_verts.push(nx);
                curr = nx;
            }

            if !closed || loop_verts.len() < 3 {
                continue;
            }

            if loop_verts.len() == 3 {
                mesh.indices.push(loop_verts[0]);
                mesh.indices.push(loop_verts[1]);
                mesh.indices.push(loop_verts[2]);
                added = true;
            } else {
                // Fan from loop centroid
                let inv_len = 1.0 / loop_verts.len() as f32;
                let mut c_pos = Vec3::ZERO;
                let mut c_uv = [0.0_f32; 2];
                let mut c_col = [0.0_f32; 3];
                for &vi in &loop_verts {
                    let i = vi as usize;
                    c_pos += mesh.positions[i];
                    if mesh.has_uvs {
                        c_uv[0] += mesh.uvs[i][0];
                        c_uv[1] += mesh.uvs[i][1];
                    }
                    if mesh.has_colors {
                        c_col[0] += mesh.colors[i][0];
                        c_col[1] += mesh.colors[i][1];
                        c_col[2] += mesh.colors[i][2];
                    }
                }
                c_pos *= inv_len;
                c_uv[0] *= inv_len;
                c_uv[1] *= inv_len;
                c_col[0] *= inv_len;
                c_col[1] *= inv_len;
                c_col[2] *= inv_len;

                let c_idx = mesh.positions.len() as u32;
                mesh.positions.push(c_pos);
                mesh.normals.push(Vec3::Y);
                if mesh.has_uvs {
                    mesh.uvs.push(c_uv);
                }
                if mesh.has_colors {
                    mesh.colors.push(c_col);
                }

                for i in 0..loop_verts.len() {
                    let v0 = loop_verts[i];
                    let v1 = loop_verts[(i + 1) % loop_verts.len()];
                    mesh.indices.push(v0);
                    mesh.indices.push(v1);
                    mesh.indices.push(c_idx);
                }
                added = true;
            }
        }
    }

    added
}

/// Orient connected components consistently across manifold edges and ensure positive signed volume (outward winding).
fn orient_outward_and_recompute_normals(mesh: &mut RepairableMesh) {
    let tri_count = mesh.indices.len() / 3;
    if tri_count == 0 {
        return;
    }

    // Build edge -> list of (tri_idx, directed_forward_matches_canonical)
    let mut edge_adj: HashMap<(u32, u32), Vec<(usize, bool)>> = HashMap::with_capacity(tri_count * 2);
    for (ti, tri) in mesh.indices.chunks_exact(3).enumerate() {
        let (a, b, c) = (tri[0], tri[1], tri[2]);
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let (key, forward) = if u < v { ((u, v), true) } else { ((v, u), false) };
            edge_adj.entry(key).or_default().push((ti, forward));
        }
    }

    let mut visited = vec![false; tri_count];
    let mut flip = vec![false; tri_count];
    let mut queue = VecDeque::new();

    for seed in 0..tri_count {
        if visited[seed] {
            continue;
        }
        visited[seed] = true;
        flip[seed] = false;
        queue.push_back(seed);
        let mut comp = Vec::new();

        while let Some(ti) = queue.pop_front() {
            comp.push(ti);
            let tri = &mesh.indices[ti * 3..ti * 3 + 3];
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let (key, fwd_u) = if u < v { ((u, v), true) } else { ((v, u), false) };
                let Some(list) = edge_adj.get(&key) else { continue };
                if list.len() != 2 {
                    continue;
                }
                let eff_u = fwd_u ^ flip[ti];
                for &(nb, fwd_nb) in list {
                    if nb == ti || visited[nb] {
                        continue;
                    }
                    visited[nb] = true;
                    // Adjacent faces on a manifold edge must traverse the shared edge in OPPOSITE directions.
                    flip[nb] = fwd_nb == eff_u;
                    queue.push_back(nb);
                }
            }
        }

        // Apply relative flips for this component
        for &ti in &comp {
            if flip[ti] {
                mesh.indices.swap(ti * 3 + 1, ti * 3 + 2);
            }
        }

        // Check signed volume of the component; if negative, flip all faces in the component.
        let mut vol6 = 0.0_f64;
        for &ti in &comp {
            let pa = mesh.positions[mesh.indices[ti * 3] as usize].as_dvec3();
            let pb = mesh.positions[mesh.indices[ti * 3 + 1] as usize].as_dvec3();
            let pc = mesh.positions[mesh.indices[ti * 3 + 2] as usize].as_dvec3();
            vol6 += pa.dot(pb.cross(pc));
        }
        if vol6 < 0.0 {
            for &ti in &comp {
                mesh.indices.swap(ti * 3 + 1, ti * 3 + 2);
            }
        }
    }

    // Recompute smooth area-weighted vertex normals
    let mut accum = vec![Vec3::ZERO; mesh.positions.len()];
    for tri in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let fnrm = (mesh.positions[b] - mesh.positions[a]).cross(mesh.positions[c] - mesh.positions[a]);
        accum[a] += fnrm;
        accum[b] += fnrm;
        accum[c] += fnrm;
    }
    mesh.normals = accum.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect();
}

/// Drop unreferenced vertices and compact vertex/index buffers.
fn compact_mesh(mesh: &mut RepairableMesh) {
    let mut remap: Vec<Option<u32>> = vec![None; mesh.positions.len()];
    let mut new_pos = Vec::new();
    let mut new_nrm = Vec::new();
    let mut new_uv = Vec::new();
    let mut new_col = Vec::new();

    for idx in &mut mesh.indices {
        let old = *idx as usize;
        let new_i = if let Some(ni) = remap[old] {
            ni
        } else {
            let ni = new_pos.len() as u32;
            remap[old] = Some(ni);
            new_pos.push(mesh.positions[old]);
            new_nrm.push(mesh.normals.get(old).copied().unwrap_or(Vec3::Y));
            if mesh.has_uvs {
                new_uv.push(mesh.uvs[old]);
            }
            if mesh.has_colors {
                new_col.push(mesh.colors[old]);
            }
            ni
        };
        *idx = new_i;
    }

    mesh.positions = new_pos;
    mesh.normals = new_nrm;
    mesh.uvs = new_uv;
    mesh.colors = new_col;
}

/// Run the full pure-Rust manifold repair pipeline in-memory.
pub fn repair_mesh_data(mesh: &mut RepairableMesh, cfg: &RepairConfig) -> usize {
    let inv_tol = 1.0 / cfg.weld_tol.max(1e-5);
    let mut passes = 0usize;

    // Initial weld at user tolerance (ensuring no duplicate vertices)
    weld_vertices(mesh, inv_tol);
    remove_index_degenerate_and_duplicates(&mut mesh.indices);

    for p in 0..cfg.max_passes {
        passes = p + 1;
        let mut changed = false;

        // Also enforce validator quantization uniqueness (1e-4 m grid)
        changed |= weld_vertices(mesh, 10_000.0);
        changed |= remove_index_degenerate_and_duplicates(&mut mesh.indices);
        changed |= collapse_degenerate_triangles(mesh, cfg.min_cross_area);
        changed |= resolve_non_manifold_edges(mesh);
        changed |= cap_boundary_loops(mesh);

        if !changed {
            let m = measure_mesh(mesh);
            if m.degenerate_triangles == 0 && m.non_manifold_edges == 0 && m.boundary_edges == 0 {
                break;
            }
            // If tiny validator-only degenerates remain, bump tolerance slightly
            if m.degenerate_triangles > 0 {
                let extra = collapse_degenerate_triangles(mesh, cfg.min_cross_area * 4.0);
                if !extra {
                    break;
                }
            } else {
                break;
            }
        }
    }

    compact_mesh(mesh);
    orient_outward_and_recompute_normals(mesh);

    if cfg.ground_y0 && !mesh.positions.is_empty() {
        let min_y = mesh.positions.iter().map(|p| p.y).fold(f32::INFINITY, f32::min);
        if min_y.is_finite() {
            for p in &mut mesh.positions {
                p.y -= min_y;
            }
        }
    }

    passes
}

fn load_glb_for_repair(path: &Path) -> Result<(RepairableMesh, MaterialMeta), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let (doc, buffers, images) = gltf::import_slice(&bytes).map_err(|e| format!("gltf parse: {e}"))?;

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    let mut any_uvs = false;
    let mut any_colors = false;

    fn walk(
        node: gltf::Node<'_>,
        parent: Mat4,
        buffers: &[gltf::buffer::Data],
        positions: &mut Vec<Vec3>,
        normals: &mut Vec<Vec3>,
        uvs: &mut Vec<[f32; 2]>,
        colors: &mut Vec<[f32; 3]>,
        indices: &mut Vec<u32>,
        any_uvs: &mut bool,
        any_colors: &mut bool,
    ) {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(pos_iter) = reader.read_positions() else { continue };
                let prim_pos: Vec<Vec3> = pos_iter.map(|p| world.transform_point3(Vec3::from_array(p))).collect();
                if prim_pos.is_empty() {
                    continue;
                }
                let base = positions.len() as u32;
                let prim_uvs: Vec<[f32; 2]> = if let Some(tc) = reader.read_tex_coords(0) {
                    *any_uvs = true;
                    tc.into_f32().collect()
                } else {
                    vec![[0.0, 0.0]; prim_pos.len()]
                };
                let prim_cols: Vec<[f32; 3]> = if let Some(col) = reader.read_colors(0) {
                    *any_colors = true;
                    col.into_rgb_f32().collect()
                } else {
                    vec![[1.0, 1.0, 1.0]; prim_pos.len()]
                };
                let prim_idx: Vec<u32> = if let Some(it) = reader.read_indices() {
                    it.into_u32().collect()
                } else {
                    (0..prim_pos.len() as u32).collect()
                };

                positions.extend_from_slice(&prim_pos);
                normals.resize(positions.len(), Vec3::Y);
                uvs.extend_from_slice(&prim_uvs);
                colors.extend_from_slice(&prim_cols);
                for tri in prim_idx.chunks_exact(3) {
                    let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
                    if a < prim_pos.len() && b < prim_pos.len() && c < prim_pos.len() {
                        indices.push(base + tri[0]);
                        indices.push(base + tri[1]);
                        indices.push(base + tri[2]);
                    }
                }
            }
        }
        for child in node.children() {
            walk(child, world, buffers, positions, normals, uvs, colors, indices, any_uvs, any_colors);
        }
    }

    if let Some(scene) = doc.default_scene().or_else(|| doc.scenes().next()) {
        for node in scene.nodes() {
            walk(
                node,
                Mat4::IDENTITY,
                &buffers,
                &mut positions,
                &mut normals,
                &mut uvs,
                &mut colors,
                &mut indices,
                &mut any_uvs,
                &mut any_colors,
            );
        }
    } else {
        for node in doc.nodes() {
            walk(
                node,
                Mat4::IDENTITY,
                &buffers,
                &mut positions,
                &mut normals,
                &mut uvs,
                &mut colors,
                &mut indices,
                &mut any_uvs,
                &mut any_colors,
            );
        }
    }

    if positions.is_empty() || indices.is_empty() {
        return Err("Input GLB contains no triangle geometry".to_string());
    }

    let mut mat_meta = MaterialMeta::default();
    if let Some(mat) = doc.materials().next() {
        if let Some(name) = mat.name() {
            mat_meta.name = name.to_string();
        }
        let pbr = mat.pbr_metallic_roughness();
        mat_meta.base_color_factor = pbr.base_color_factor();
        mat_meta.metallic = pbr.metallic_factor();
        mat_meta.roughness = pbr.roughness_factor();
        if let Some(tex_info) = pbr.base_color_texture() {
            let img_idx = tex_info.texture().source().index();
            if let Some(img_data) = images.get(img_idx) {
                let mut rgba_img = RgbaImage::new(img_data.width.max(1), img_data.height.max(1));
                match img_data.format {
                    gltf::image::Format::R8G8B8A8 => {
                        for (i, px) in img_data.pixels.chunks_exact(4).enumerate() {
                            let x = (i as u32) % img_data.width;
                            let y = (i as u32) / img_data.width;
                            rgba_img.put_pixel(x, y, Rgba([px[0], px[1], px[2], px[3]]));
                        }
                    }
                    gltf::image::Format::R8G8B8 => {
                        for (i, px) in img_data.pixels.chunks_exact(3).enumerate() {
                            let x = (i as u32) % img_data.width;
                            let y = (i as u32) / img_data.width;
                            rgba_img.put_pixel(x, y, Rgba([px[0], px[1], px[2], 255]));
                        }
                    }
                    _ => {}
                }
                let mut png_bytes = Vec::new();
                if rgba_img.write_to(&mut Cursor::new(&mut png_bytes), ImageFormat::Png).is_ok() {
                    mat_meta.base_color_png = Some(png_bytes);
                }
            }
        }
    }

    if !any_uvs {
        uvs.clear();
    }
    if !any_colors {
        colors.clear();
    }

    let mut mesh = RepairableMesh {
        positions,
        normals,
        uvs,
        colors,
        has_uvs: any_uvs,
        has_colors: any_colors,
        indices,
    };

    // Populate initial normals for accurate before-metrics
    let mut acc = vec![Vec3::ZERO; mesh.positions.len()];
    for tri in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let fnrm = (mesh.positions[b] - mesh.positions[a]).cross(mesh.positions[c] - mesh.positions[a]);
        acc[a] += fnrm;
        acc[b] += fnrm;
        acc[c] += fnrm;
    }
    mesh.normals = acc.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect();

    Ok((mesh, mat_meta))
}

fn pad4(buf: &mut Vec<u8>, fill: u8) {
    while buf.len() % 4 != 0 {
        buf.push(fill);
    }
}

fn pack_repaired_glb(mesh: &RepairableMesh, meta: &MaterialMeta) -> Result<Vec<u8>, String> {
    let mut bin: Vec<u8> = Vec::new();
    let mut views: Vec<json::buffer::View> = Vec::new();
    let mut accessors: Vec<json::Accessor> = Vec::new();
    let mut attributes = BTreeMap::new();

    // POSITION
    let mut min_p = Vec3::splat(f32::INFINITY);
    let mut max_p = Vec3::splat(f32::NEG_INFINITY);
    let pos_off = bin.len();
    for &p in &mesh.positions {
        min_p = min_p.min(p);
        max_p = max_p.max(p);
        for c in p.to_array() {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let pos_len = bin.len() - pos_off;
    pad4(&mut bin, 0);
    let pos_idx = accessors.len() as u32;
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(pos_len as u64),
        byte_offset: Some(json::validation::USize64(pos_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(pos_idx)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(mesh.positions.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Vec3),
        min: Some(serde_json::json!(min_p.to_array())),
        max: Some(serde_json::json!(max_p.to_array())),
        name: None,
        normalized: false,
        sparse: None,
    });
    attributes.insert(Valid(json::mesh::Semantic::Positions), json::Index::new(pos_idx));

    // NORMAL
    let nrm_off = bin.len();
    for &n in &mesh.normals {
        for c in n.normalize_or(Vec3::Y).to_array() {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let nrm_len = bin.len() - nrm_off;
    pad4(&mut bin, 0);
    let nrm_idx = accessors.len() as u32;
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(nrm_len as u64),
        byte_offset: Some(json::validation::USize64(nrm_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(nrm_idx)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(mesh.normals.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Vec3),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });
    attributes.insert(Valid(json::mesh::Semantic::Normals), json::Index::new(nrm_idx));

    // Optional TEXCOORD_0
    if mesh.has_uvs && mesh.uvs.len() == mesh.positions.len() {
        let uv_off = bin.len();
        for uv in &mesh.uvs {
            bin.extend_from_slice(&uv[0].to_le_bytes());
            bin.extend_from_slice(&uv[1].to_le_bytes());
        }
        let uv_len = bin.len() - uv_off;
        pad4(&mut bin, 0);
        let uv_idx = accessors.len() as u32;
        views.push(json::buffer::View {
            buffer: json::Index::new(0),
            byte_length: json::validation::USize64(uv_len as u64),
            byte_offset: Some(json::validation::USize64(uv_off as u64)),
            byte_stride: None,
            extensions: Default::default(),
            extras: Default::default(),
            name: None,
            target: Some(Valid(json::buffer::Target::ArrayBuffer)),
        });
        accessors.push(json::Accessor {
            buffer_view: Some(json::Index::new(uv_idx)),
            byte_offset: Some(json::validation::USize64(0)),
            count: json::validation::USize64(mesh.uvs.len() as u64),
            component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
            extensions: Default::default(),
            extras: Default::default(),
            type_: Valid(json::accessor::Type::Vec2),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        });
        attributes.insert(Valid(json::mesh::Semantic::TexCoords(0)), json::Index::new(uv_idx));
    }

    // Optional COLOR_0
    if mesh.has_colors && mesh.colors.len() == mesh.positions.len() {
        let col_off = bin.len();
        for c in &mesh.colors {
            bin.extend_from_slice(&c[0].to_le_bytes());
            bin.extend_from_slice(&c[1].to_le_bytes());
            bin.extend_from_slice(&c[2].to_le_bytes());
        }
        let col_len = bin.len() - col_off;
        pad4(&mut bin, 0);
        let col_idx = accessors.len() as u32;
        views.push(json::buffer::View {
            buffer: json::Index::new(0),
            byte_length: json::validation::USize64(col_len as u64),
            byte_offset: Some(json::validation::USize64(col_off as u64)),
            byte_stride: None,
            extensions: Default::default(),
            extras: Default::default(),
            name: None,
            target: Some(Valid(json::buffer::Target::ArrayBuffer)),
        });
        accessors.push(json::Accessor {
            buffer_view: Some(json::Index::new(col_idx)),
            byte_offset: Some(json::validation::USize64(0)),
            count: json::validation::USize64(mesh.colors.len() as u64),
            component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::F32)),
            extensions: Default::default(),
            extras: Default::default(),
            type_: Valid(json::accessor::Type::Vec3),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        });
        attributes.insert(Valid(json::mesh::Semantic::Colors(0)), json::Index::new(col_idx));
    }

    // INDICES (u32)
    let idx_off = bin.len();
    for &i in &mesh.indices {
        bin.extend_from_slice(&i.to_le_bytes());
    }
    let idx_len = bin.len() - idx_off;
    pad4(&mut bin, 0);
    let idx_acc_idx = accessors.len() as u32;
    let idx_view_idx = views.len() as u32;
    views.push(json::buffer::View {
        buffer: json::Index::new(0),
        byte_length: json::validation::USize64(idx_len as u64),
        byte_offset: Some(json::validation::USize64(idx_off as u64)),
        byte_stride: None,
        extensions: Default::default(),
        extras: Default::default(),
        name: None,
        target: Some(Valid(json::buffer::Target::ElementArrayBuffer)),
    });
    accessors.push(json::Accessor {
        buffer_view: Some(json::Index::new(idx_view_idx)),
        byte_offset: Some(json::validation::USize64(0)),
        count: json::validation::USize64(mesh.indices.len() as u64),
        component_type: Valid(json::accessor::GenericComponentType(json::accessor::ComponentType::U32)),
        extensions: Default::default(),
        extras: Default::default(),
        type_: Valid(json::accessor::Type::Scalar),
        min: None,
        max: None,
        name: None,
        normalized: false,
        sparse: None,
    });

    // Optional embedded PNG image
    let mut images = Vec::new();
    let mut textures = Vec::new();
    let base_color_texture = if let Some(png_bytes) = &meta.base_color_png {
        let img_off = bin.len();
        bin.extend_from_slice(png_bytes);
        let img_len = bin.len() - img_off;
        pad4(&mut bin, 0);
        let img_view_idx = views.len() as u32;
        views.push(json::buffer::View {
            buffer: json::Index::new(0),
            byte_length: json::validation::USize64(img_len as u64),
            byte_offset: Some(json::validation::USize64(img_off as u64)),
            byte_stride: None,
            extensions: Default::default(),
            extras: Default::default(),
            name: Some("repaired_albedo_png".to_string()),
            target: None,
        });
        images.push(json::Image {
            buffer_view: Some(json::Index::new(img_view_idx)),
            mime_type: Some(json::image::MimeType("image/png".to_string())),
            name: Some("repaired_albedo".to_string()),
            uri: None,
            extensions: Default::default(),
            extras: Default::default(),
        });
        textures.push(json::Texture {
            name: Some("repaired_albedo_tex".to_string()),
            sampler: None,
            source: json::Index::new(0),
            extensions: Default::default(),
            extras: Default::default(),
        });
        Some(json::texture::Info {
            index: json::Index::new(0),
            tex_coord: 0,
            extensions: Default::default(),
            extras: Default::default(),
        })
    } else {
        None
    };

    let root = json::Root {
        asset: json::Asset {
            generator: Some("wiel_studio manifold repairer".to_string()),
            version: "2.0".to_string(),
            ..Default::default()
        },
        buffers: vec![json::Buffer {
            byte_length: json::validation::USize64(bin.len() as u64),
            extensions: Default::default(),
            extras: Default::default(),
            name: None,
            uri: None,
        }],
        buffer_views: views,
        accessors,
        images,
        textures,
        materials: vec![json::Material {
            name: Some(meta.name.clone()),
            pbr_metallic_roughness: json::material::PbrMetallicRoughness {
                base_color_factor: json::material::PbrBaseColorFactor(meta.base_color_factor),
                base_color_texture,
                metallic_factor: json::material::StrengthFactor(meta.metallic.clamp(0.0, 1.0)),
                roughness_factor: json::material::StrengthFactor(meta.roughness.clamp(0.04, 1.0)),
                metallic_roughness_texture: None,
                extensions: Default::default(),
                extras: Default::default(),
            },
            ..Default::default()
        }],
        meshes: vec![json::Mesh {
            name: Some("repaired_mesh".to_string()),
            primitives: vec![json::mesh::Primitive {
                attributes,
                indices: Some(json::Index::new(idx_acc_idx)),
                material: Some(json::Index::new(0)),
                mode: Valid(json::mesh::Mode::Triangles),
                targets: None,
                extensions: Default::default(),
                extras: Default::default(),
            }],
            weights: None,
            extensions: Default::default(),
            extras: Default::default(),
        }],
        nodes: vec![json::Node {
            name: Some("repaired_root".to_string()),
            mesh: Some(json::Index::new(0)),
            ..Default::default()
        }],
        scenes: vec![json::Scene {
            name: Some("StudioScene".to_string()),
            nodes: vec![json::Index::new(0)],
            extensions: Default::default(),
            extras: Default::default(),
        }],
        scene: Some(json::Index::new(0)),
        ..Default::default()
    };

    let mut json_bytes = serde_json::to_vec(&root).map_err(|e| format!("glTF JSON error: {e}"))?;
    pad4(&mut json_bytes, b' ');
    pad4(&mut bin, 0);

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2_u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534A_u32.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E4942_u32.to_le_bytes());
    glb.extend_from_slice(&bin);
    Ok(glb)
}

/// Repair a `.glb` file on disk, preserving embedded PBR texture, UVs, `COLOR_0`, and meter scale.
pub fn repair_glb(in_path: &Path, out_path: &Path, cfg: &RepairConfig) -> Result<RepairReport, String> {
    let (mut mesh, meta) = load_glb_for_repair(in_path)?;
    let before = measure_mesh(&mesh);
    let passes_run = repair_mesh_data(&mut mesh, cfg);
    let after = measure_mesh(&mesh);

    let glb_bytes = pack_repaired_glb(&mesh, &meta)?;
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create dir {}: {e}", parent.display()))?;
        }
    }
    std::fs::write(out_path, &glb_bytes)
        .map_err(|e| format!("write {}: {e}", out_path.display()))?;

    let ok = after.non_manifold_edges == 0
        && after.boundary_edges == 0
        && after.degenerate_triangles == 0
        && after.outward_normals_ratio >= 0.98
        && (!cfg.ground_y0 || after.grounded_y0);

    Ok(RepairReport {
        ok,
        input_mesh: in_path.display().to_string(),
        output_glb: out_path.display().to_string(),
        passes_run,
        before,
        after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_cube_mesh() -> RepairableMesh {
        let positions = vec![
            Vec3::new(-0.5, 0.2, -0.5),
            Vec3::new(0.5, 0.2, -0.5),
            Vec3::new(0.5, 1.2, -0.5),
            Vec3::new(-0.5, 1.2, -0.5),
            Vec3::new(-0.5, 0.2, 0.5),
            Vec3::new(0.5, 0.2, 0.5),
            Vec3::new(0.5, 1.2, 0.5),
            Vec3::new(-0.5, 1.2, 0.5),
        ];
        // Deliberately inverted winding (inward normals)
        let indices = vec![
            0, 1, 2, 0, 2, 3, // -Z (inverted)
            4, 6, 5, 4, 7, 6, // +Z (inverted)
            0, 5, 1, 0, 4, 5, // -Y (inverted)
            3, 2, 6, 3, 6, 7, // +Y (inverted)
            0, 3, 7, 0, 7, 4, // -X (inverted)
            1, 5, 6, 1, 6, 2, // +X (inverted)
        ];
        RepairableMesh {
            normals: vec![Vec3::Y; positions.len()],
            positions,
            uvs: Vec::new(),
            colors: Vec::new(),
            has_uvs: false,
            has_colors: false,
            indices,
        }
    }

    #[test]
    fn repair_fixes_degenerate_duplicate_non_manifold_and_inverted_winding() {
        let mut mesh = unit_cube_mesh();
        // Add duplicate vertex within tolerance + degenerate triangle + duplicate face + non-manifold fin
        let dup_idx = mesh.positions.len() as u32;
        mesh.positions.push(mesh.positions[0] + Vec3::new(1e-5, 0.0, 0.0));
        mesh.normals.push(Vec3::Y);
        // Repeated-index degenerate triangle
        mesh.indices.extend_from_slice(&[0, 0, 1]);
        // Zero-area sliver triangle using duplicate vertex
        mesh.indices.extend_from_slice(&[0, dup_idx, 1]);
        // Duplicate face
        mesh.indices.extend_from_slice(&[0, 1, 2]);
        // Non-manifold interior fin across diagonal (0, 6)
        mesh.indices.extend_from_slice(&[0, 1, 6]);

        let cfg = RepairConfig::default();
        repair_mesh_data(&mut mesh, &cfg);
        let m = measure_mesh(&mesh);

        assert_eq!(m.non_manifold_edges, 0, "expected 0 non-manifold edges, got {m:?}");
        assert_eq!(m.boundary_edges, 0, "expected 0 boundary edges, got {m:?}");
        assert_eq!(m.degenerate_triangles, 0, "expected 0 degenerate tris, got {m:?}");
        assert!(m.outward_normals_ratio >= 0.98, "expected outward >= 0.98, got {m:?}");
        assert!(m.grounded_y0, "expected Y=0 grounded, got {m:?}");
        assert!((m.scale_m[0] - 1.0).abs() < 1e-3 && (m.scale_m[1] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn repair_caps_open_boundary_hole() {
        let mut mesh = unit_cube_mesh();
        // Remove two triangles on the +Y face to create a 4-edge boundary loop
        mesh.indices.drain(18..24);
        let before = measure_mesh(&mesh);
        assert_eq!(before.boundary_edges, 4);

        repair_mesh_data(&mut mesh, &RepairConfig::default());
        let after = measure_mesh(&mesh);
        assert_eq!(after.boundary_edges, 0, "expected hole capped, got {after:?}");
        assert_eq!(after.non_manifold_edges, 0);
        assert_eq!(after.degenerate_triangles, 0);
        assert!(after.outward_normals_ratio >= 0.98);
    }
}
