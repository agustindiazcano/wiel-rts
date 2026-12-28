//! Pure-Rust deterministic mesh operations (0 VRAM, zero external dependencies):
//! - `csg_boolean`: BSP-tree Constructive Solid Geometry (`Union`, `Difference`, `Intersection`)
//! - `subdivide_loop`: Charles Loop smooth subdivision preserving closed outward manifold winding
//! - `symmetrize_x`: exact X-axis bilateral mirror

use std::collections::HashMap;

use glam::Vec3;
use serde::{Deserialize, Serialize};
use schemars::JsonSchema;

use crate::glb::TriMesh;

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CsgKind {
    Union,
    Difference,
    Intersection,
}

const EPS: f32 = 1e-4;

#[derive(Clone, Debug)]
struct Poly {
    verts: Vec<Vec3>,
    normal: Vec3,
    w: f32,
}

impl Poly {
    fn from_verts(verts: Vec<Vec3>) -> Option<Self> {
        if verts.len() < 3 {
            return None;
        }
        let n = (verts[1] - verts[0]).cross(verts[2] - verts[0]);
        let len = n.length();
        if len < 1e-7 {
            return None;
        }
        let normal = n / len;
        let w = normal.dot(verts[0]);
        Some(Self { verts, normal, w })
    }

    fn flip(&mut self) {
        self.verts.reverse();
        self.normal = -self.normal;
        self.w = -self.w;
    }
}

struct BspNode {
    normal: Vec3,
    w: f32,
    coplanar: Vec<Poly>,
    front: Option<Box<BspNode>>,
    back: Option<Box<BspNode>>,
}

impl BspNode {
    fn build(polys: Vec<Poly>) -> Option<Box<Self>> {
        let first = polys.first()?;
        let mut node = Box::new(Self {
            normal: first.normal,
            w: first.w,
            coplanar: Vec::new(),
            front: None,
            back: None,
        });
        node.insert(polys);
        Some(node)
    }

    fn insert(&mut self, polys: Vec<Poly>) {
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polys {
            split_poly(self.normal, self.w, p, Some(&mut self.coplanar), &mut front, &mut back);
        }
        if !front.is_empty() {
            if let Some(f) = &mut self.front {
                f.insert(front);
            } else {
                self.front = Self::build(front);
            }
        }
        if !back.is_empty() {
            if let Some(b) = &mut self.back {
                b.insert(back);
            } else {
                self.back = Self::build(back);
            }
        }
    }

    fn invert(&mut self) {
        for p in &mut self.coplanar {
            p.flip();
        }
        self.normal = -self.normal;
        self.w = -self.w;
        if let Some(f) = &mut self.front {
            f.invert();
        }
        if let Some(b) = &mut self.back {
            b.invert();
        }
        std::mem::swap(&mut self.front, &mut self.back);
    }

    fn clip_polygons(&self, polys: Vec<Poly>) -> Vec<Poly> {
        let mut front = Vec::new();
        let mut back = Vec::new();
        for p in polys {
            split_poly(self.normal, self.w, p, None, &mut front, &mut back);
        }
        let mut out = if let Some(f) = &self.front {
            f.clip_polygons(front)
        } else {
            front
        };
        if let Some(b) = &self.back {
            out.extend(b.clip_polygons(back));
        }
        out
    }

    fn clip_to(&mut self, other: &BspNode) {
        self.coplanar = other.clip_polygons(std::mem::take(&mut self.coplanar));
        if let Some(f) = &mut self.front {
            f.clip_to(other);
        }
        if let Some(b) = &mut self.back {
            b.clip_to(other);
        }
    }

    fn all_polygons(&self, out: &mut Vec<Poly>) {
        out.extend(self.coplanar.iter().cloned());
        if let Some(f) = &self.front {
            f.all_polygons(out);
        }
        if let Some(b) = &self.back {
            b.all_polygons(out);
        }
    }
}

fn split_poly(
    pn: Vec3,
    pw: f32,
    poly: Poly,
    coplanar_out: Option<&mut Vec<Poly>>,
    front: &mut Vec<Poly>,
    back: &mut Vec<Poly>,
) {
    const COPLANAR: u8 = 0;
    const FRONT: u8 = 1;
    const BACK: u8 = 2;
    const SPANNING: u8 = 3;

    let mut poly_type = COPLANAR;
    let mut types = Vec::with_capacity(poly.verts.len());
    for &v in &poly.verts {
        let t = pn.dot(v) - pw;
        let vt = if t < -EPS {
            BACK
        } else if t > EPS {
            FRONT
        } else {
            COPLANAR
        };
        poly_type |= vt;
        types.push(vt);
    }

    match poly_type {
        COPLANAR => {
            if let Some(co) = coplanar_out {
                co.push(poly);
            } else if pn.dot(poly.normal) > 0.0 {
                front.push(poly);
            } else {
                back.push(poly);
            }
        }
        FRONT => front.push(poly),
        BACK => back.push(poly),
        SPANNING | _ => {
            let mut f = Vec::new();
            let mut b = Vec::new();
            let n = poly.verts.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let (ti, tj) = (types[i], types[j]);
                let (vi, vj) = (poly.verts[i], poly.verts[j]);
                if ti != BACK {
                    f.push(vi);
                }
                if ti != FRONT {
                    b.push(vi);
                }
                if (ti | tj) == SPANNING {
                    let denom = pn.dot(vj - vi);
                    if denom.abs() > 1e-7 {
                        let t = ((pw - pn.dot(vi)) / denom).clamp(0.0, 1.0);
                        let mid = vi.lerp(vj, t);
                        f.push(mid);
                        b.push(mid);
                    }
                }
            }
            if let Some(fp) = Poly::from_verts(f) {
                front.push(fp);
            }
            if let Some(bp) = Poly::from_verts(b) {
                back.push(bp);
            }
        }
    }
}

fn mesh_to_polys(m: &TriMesh) -> Vec<Poly> {
    let mut out = Vec::with_capacity(m.indices.len() / 3);
    for tri in m.indices.chunks_exact(3) {
        let a = Vec3::from_array(m.positions[tri[0] as usize]);
        let b = Vec3::from_array(m.positions[tri[1] as usize]);
        let c = Vec3::from_array(m.positions[tri[2] as usize]);
        if let Some(p) = Poly::from_verts(vec![a, b, c]) {
            out.push(p);
        }
    }
    out
}

fn polys_to_mesh(polys: &[Poly]) -> TriMesh {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for p in polys {
        if p.verts.len() < 3 {
            continue;
        }
        let n = p.normal;
        let an = n.abs();
        let base = positions.len() as u32;
        for &v in &p.verts {
            positions.push(v.to_array());
            normals.push(n.to_array());
            let uv = if an.y >= an.x && an.y >= an.z {
                [v.x, v.z]
            } else if an.x >= an.z {
                [v.z, v.y]
            } else {
                [v.x, v.y]
            };
            uvs.push(uv);
        }
        for i in 1..(p.verts.len() - 1) {
            indices.push(base);
            indices.push(base + i as u32);
            indices.push(base + i as u32 + 1);
        }
    }

    TriMesh { positions, normals, uvs, indices }
}

/// Performs exact BSP-tree CSG boolean (`Union`, `Difference`, `Intersection`) on two closed `TriMesh`es.
pub fn csg_boolean(a: &TriMesh, b: &TriMesh, op: CsgKind) -> TriMesh {
    let Some(mut na) = BspNode::build(mesh_to_polys(a)) else {
        return b.clone();
    };
    let Some(mut nb) = BspNode::build(mesh_to_polys(b)) else {
        return a.clone();
    };

    match op {
        CsgKind::Union => {
            na.clip_to(&nb);
            nb.clip_to(&na);
            nb.invert();
            nb.clip_to(&na);
            nb.invert();
            let mut b_polys = Vec::new();
            nb.all_polygons(&mut b_polys);
            na.insert(b_polys);
        }
        CsgKind::Difference => {
            na.invert();
            na.clip_to(&nb);
            nb.clip_to(&na);
            nb.invert();
            nb.clip_to(&na);
            nb.invert();
            let mut b_polys = Vec::new();
            nb.all_polygons(&mut b_polys);
            na.insert(b_polys);
            na.invert();
        }
        CsgKind::Intersection => {
            na.invert();
            nb.clip_to(&na);
            nb.invert();
            na.clip_to(&nb);
            nb.clip_to(&na);
            let mut b_polys = Vec::new();
            nb.all_polygons(&mut b_polys);
            na.insert(b_polys);
            na.invert();
        }
    }

    let mut out = Vec::new();
    na.all_polygons(&mut out);
    polys_to_mesh(&out)
}

fn qpos(p: [f32; 3]) -> [i32; 3] {
    [(p[0] * 10_000.0).round() as i32, (p[1] * 10_000.0).round() as i32, (p[2] * 10_000.0).round() as i32]
}

/// Performs `levels` iterations of Charles Loop smooth subdivision on a closed triangle mesh,
/// welding coincident vertices first so hard-edged boxes/frustums subdivide cleanly into smooth
/// closed manifold surfaces.
pub fn subdivide_loop(mesh: &TriMesh, levels: u32) -> TriMesh {
    if levels == 0 || mesh.indices.len() < 3 {
        return mesh.clone();
    }
    // Weld coincident vertices by quantized position
    let mut pos_map: HashMap<[i32; 3], u32> = HashMap::new();
    let mut verts: Vec<Vec3> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut tris: Vec<[u32; 3]> = Vec::with_capacity(mesh.indices.len() / 3);

    let mut weld = |idx: u32| -> u32 {
        let p = mesh.positions[idx as usize];
        let key = qpos(p);
        if let Some(&id) = pos_map.get(&key) {
            id
        } else {
            let id = verts.len() as u32;
            pos_map.insert(key, id);
            verts.push(Vec3::from_array(p));
            uvs.push(mesh.uvs.get(idx as usize).copied().unwrap_or([0.0, 0.0]));
            id
        }
    };

    for t in mesh.indices.chunks_exact(3) {
        let (a, b, c) = (weld(t[0]), weld(t[1]), weld(t[2]));
        if a != b && b != c && c != a {
            tris.push([a, b, c]);
        }
    }

    for _ in 0..levels.min(3) {
        // Build edge -> opposite vertices map and vertex -> neighbors map
        let mut edge_opp: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
        let mut neighbors: Vec<Vec<u32>> = vec![Vec::new(); verts.len()];
        for &[a, b, c] in &tris {
            for (u, v, opp) in [(a, b, c), (b, c, a), (c, a, b)] {
                let key = if u < v { (u, v) } else { (v, u) };
                edge_opp.entry(key).or_default().push(opp);
                if !neighbors[u as usize].contains(&v) {
                    neighbors[u as usize].push(v);
                }
                if !neighbors[v as usize].contains(&u) {
                    neighbors[v as usize].push(u);
                }
            }
        }

        // Update even (original) vertices using Loop weights
        let mut new_verts: Vec<Vec3> = Vec::with_capacity(verts.len() + edge_opp.len());
        let mut new_uvs: Vec<[f32; 2]> = Vec::with_capacity(verts.len() + edge_opp.len());
        for (i, &v) in verts.iter().enumerate() {
            let nb = &neighbors[i];
            let n = nb.len();
            if n < 3 {
                new_verts.push(v);
            } else {
                let beta = if n == 3 {
                    3.0 / 16.0
                } else {
                    3.0 / (8.0 * n as f32)
                };
                let sum: Vec3 = nb.iter().map(|&j| verts[j as usize]).sum();
                new_verts.push(v * (1.0 - n as f32 * beta) + sum * beta);
            }
            new_uvs.push(uvs[i]);
        }

        // Create odd (edge midpoint) vertices
        let mut edge_mid: HashMap<(u32, u32), u32> = HashMap::with_capacity(edge_opp.len());
        for (&(u, v), opps) in &edge_opp {
            let pos = if opps.len() == 2 {
                (verts[u as usize] + verts[v as usize]) * 0.375
                    + (verts[opps[0] as usize] + verts[opps[1] as usize]) * 0.125
            } else {
                (verts[u as usize] + verts[v as usize]) * 0.5
            };
            let uv = [
                (uvs[u as usize][0] + uvs[v as usize][0]) * 0.5,
                (uvs[u as usize][1] + uvs[v as usize][1]) * 0.5,
            ];
            let id = new_verts.len() as u32;
            new_verts.push(pos);
            new_uvs.push(uv);
            edge_mid.insert((u, v), id);
        }

        let mut new_tris = Vec::with_capacity(tris.len() * 4);
        let mid = |u: u32, v: u32| -> u32 {
            let key = if u < v { (u, v) } else { (v, u) };
            edge_mid[&key]
        };
        for &[a, b, c] in &tris {
            let ab = mid(a, b);
            let bc = mid(b, c);
            let ca = mid(c, a);
            new_tris.push([a, ab, ca]);
            new_tris.push([ab, b, bc]);
            new_tris.push([ca, bc, c]);
            new_tris.push([ab, bc, ca]);
        }

        verts = new_verts;
        uvs = new_uvs;
        tris = new_tris;
    }

    let mut positions: Vec<[f32; 3]> = verts.iter().map(|v| v.to_array()).collect();
    let mut normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    let mut indices = Vec::with_capacity(tris.len() * 3);
    for [a, b, c] in tris {
        indices.push(a);
        indices.push(b);
        indices.push(c);
    }

    // Recompute smooth area-weighted normals
    let mut accum = vec![Vec3::ZERO; positions.len()];
    for tri in indices.chunks_exact(3) {
        let (a, b, c) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
        let g = (verts[b] - verts[a]).cross(verts[c] - verts[a]);
        accum[a] += g;
        accum[b] += g;
        accum[c] += g;
    }
    for (n, acc) in normals.iter_mut().zip(accum.into_iter()) {
        *n = acc.normalize_or(Vec3::Y).to_array();
    }
    let _ = &mut positions;

    TriMesh { positions, normals, uvs, indices }
}

/// Mirrors a mesh across the X=0 plane (`x -> -x`, flipping triangle winding to preserve outward normals).
#[allow(dead_code)]
pub fn symmetrize_x(mesh: &TriMesh) -> TriMesh {
    let mut positions = mesh.positions.clone();
    let mut normals = mesh.normals.clone();
    let mut uvs = mesh.uvs.clone();
    let mut indices = mesh.indices.clone();

    let offset = positions.len() as u32;
    for &p in &mesh.positions {
        positions.push([-p[0], p[1], p[2]]);
    }
    for &n in &mesh.normals {
        normals.push([-n[0], n[1], n[2]]);
    }
    uvs.extend_from_slice(&mesh.uvs);
    for tri in mesh.indices.chunks_exact(3) {
        // Reversed winding for mirrored side
        indices.push(offset + tri[0]);
        indices.push(offset + tri[2]);
        indices.push(offset + tri[1]);
    }

    TriMesh { positions, normals, uvs, indices }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::make_box;

    #[test]
    fn csg_difference_carves_cavity_out_of_box() {
        let outer = make_box([2.0, 2.0, 2.0], true);
        let cutter = make_box([1.0, 1.0, 3.0], true);
        let carved = csg_boolean(&outer, &cutter, CsgKind::Difference);
        assert!(carved.indices.len() > outer.indices.len(), "CSG difference should produce carved geometry");
        assert!(carved.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn loop_subdivision_quadruples_triangles_and_smooths_box() {
        let b = make_box([1.0, 1.0, 1.0], true);
        let sub = subdivide_loop(&b, 2);
        assert_eq!(sub.indices.len() / 3, 12 * 16);
        // Smooth subdivided unit cube vertices pull inward toward a sphere
        let max_r = sub
            .positions
            .iter()
            .map(|p| Vec3::from_array(*p).length())
            .fold(0.0_f32, f32::max);
        assert!(max_r < 0.85, "expected smooth corner pull-in, got max_r={max_r}");
    }
}
