//! Triangles in a tree of boxes: the closest point of a mesh and what a ray hits.

use glam::Vec3;

use super::shapes::Mesh;

struct Cell {
    lo: Vec3,
    hi: Vec3,
    /// First triangle and how many, or the second child (the first one is the next cell) and 0
    at: u32,
    count: u32,
}

pub struct Bvh {
    cells: Vec<Cell>,
    tris: Vec<[u32; 3]>,
    /// Position in the original mesh
    pub order: Vec<u32>,
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
}

pub struct Near {
    pub tri: usize,
    pub at: Vec3,
    /// Weight of each corner
    pub k: [f32; 3],
    pub d2: f32,
}

impl Bvh {
    pub fn new(mesh: &Mesh) -> Self {
        let mids: Vec<Vec3> = mesh.tris.iter().map(|t| t.iter().map(|&i| mesh.points[i as usize]).sum::<Vec3>() / 3.0).collect();
        let mut order: Vec<u32> = (0..mesh.tris.len() as u32).collect();
        let mut out = Self { cells: Vec::new(), tris: Vec::new(), order: Vec::new(), points: mesh.points.clone(), normals: mesh.normals() };
        let n = order.len();
        out.split(&mut order, 0, n, mesh, &mids);
        out.tris = order.iter().map(|&i| mesh.tris[i as usize]).collect();
        out.order = order;
        out
    }

    fn split(&mut self, order: &mut [u32], from: usize, to: usize, mesh: &Mesh, mids: &[Vec3]) {
        let (mut lo, mut hi, mut a, mut b) = (Vec3::MAX, Vec3::MIN, Vec3::MAX, Vec3::MIN);
        for &t in &order[from..to] {
            for &i in &mesh.tris[t as usize] {
                lo = lo.min(mesh.points[i as usize]);
                hi = hi.max(mesh.points[i as usize]);
            }
            a = a.min(mids[t as usize]);
            b = b.max(mids[t as usize]);
        }
        let me = self.cells.len();
        self.cells.push(Cell { lo, hi, at: from as u32, count: (to - from) as u32 });
        if to - from <= 4 {
            return;
        }
        let size = b - a;
        let axis = if size.x > size.y && size.x > size.z { 0 } else if size.y > size.z { 1 } else { 2 };
        let half = (from + to) / 2;
        order[from..to].select_nth_unstable_by((to - from) / 2, |p, q| mids[*p as usize][axis].total_cmp(&mids[*q as usize][axis]));
        self.split(order, from, half, mesh, mids);
        self.cells[me].at = self.cells.len() as u32;
        self.cells[me].count = 0;
        self.split(order, half, to, mesh, mids);
    }

    fn corners(&self, t: usize) -> [Vec3; 3] {
        self.tris[t].map(|i| self.points[i as usize])
    }

    /// The closest point of the mesh; nothing farther than `reach`.
    pub fn nearest(&self, p: Vec3, reach: f32) -> Option<Near> {
        let mut best = Near { tri: usize::MAX, at: p, k: [0.0; 3], d2: reach * reach };
        if self.cells.is_empty() {
            return None;
        }
        let far = |c: &Cell| (c.lo - p).max(p - c.hi).max(Vec3::ZERO).length_squared();
        let mut stack = [0u32; 64];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let i = stack[n] as usize;
            let c = &self.cells[i];
            if far(c) >= best.d2 {
                continue;
            }
            if c.count > 0 {
                for t in c.at as usize..(c.at + c.count) as usize {
                    let (at, k) = closest(p, self.corners(t));
                    let d2 = at.distance_squared(p);
                    if d2 < best.d2 {
                        best = Near { tri: t, at, k, d2 };
                    }
                }
            } else {
                let (a, b) = (i as u32 + 1, c.at);
                let (a, b) = if far(&self.cells[a as usize]) < far(&self.cells[b as usize]) { (b, a) } else { (a, b) };
                stack[n] = a;
                stack[n + 1] = b;
                n += 2;
            }
        }
        (best.tri != usize::MAX).then_some(best)
    }

    pub fn normal_at(&self, near: &Near) -> Vec3 {
        let t = self.tris[near.tri];
        (0..3).map(|i| self.normals[t[i] as usize] * near.k[i]).sum::<Vec3>().normalize_or(Vec3::Y)
    }

    /// `f` of the corners, mixed as the closest point says.
    pub fn mixed(&self, near: &Near, f: &[f32]) -> f32 {
        let t = self.tris[near.tri];
        (0..3).map(|i| f[t[i] as usize] * near.k[i]).sum()
    }

    /// Distance to a mesh, negative behind it.
    pub fn distance(&self, p: Vec3) -> f32 {
        self.nearest(p, 1e6).map_or(1e6, |n| {
            let d = n.d2.sqrt();
            if (p - n.at).dot(self.normal_at(&n)) < 0.0 { -d } else { d }
        })
    }

    /// How far a ray goes before it hits something, up to `reach`.
    pub fn ray(&self, from: Vec3, dir: Vec3, reach: f32) -> Option<f32> {
        if self.cells.is_empty() {
            return None;
        }
        // A ray along a side of a box would divide zero by zero
        let safe = |v: f32| if v.abs() < 1e-9 { 1e9 } else { 1.0 / v };
        let inv = Vec3::new(safe(dir.x), safe(dir.y), safe(dir.z));
        let mut best = reach;
        let mut stack = [0u32; 64];
        let mut n = 1;
        while n > 0 {
            n -= 1;
            let i = stack[n] as usize;
            let c = &self.cells[i];
            let (a, b) = ((c.lo - from) * inv, (c.hi - from) * inv);
            if a.min(b).max_element().max(0.0) > a.max(b).min_element().min(best) {
                continue;
            }
            if c.count > 0 {
                for t in c.at as usize..(c.at + c.count) as usize {
                    let [a, b, c] = self.corners(t);
                    let (e, f) = (b - a, c - a);
                    let p = dir.cross(f);
                    let det = e.dot(p);
                    if det.abs() < 1e-12 {
                        continue;
                    }
                    let s = from - a;
                    let u = s.dot(p) / det;
                    let q = s.cross(e);
                    let (v, d) = (dir.dot(q) / det, f.dot(q) / det);
                    if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && d > 0.0 && d < best {
                        best = d;
                    }
                }
            } else {
                stack[n] = c.at;
                stack[n + 1] = i as u32 + 1;
                n += 2;
            }
        }
        (best < reach).then_some(best)
    }

    /// How much of the sky a point sees, up to `reach` meters: 1 in the open.
    pub fn open(&self, p: Vec3, n: Vec3, reach: f32, count: usize) -> f32 {
        let (s, t) = n.any_orthonormal_pair();
        let from = p + n * 0.0015;
        let seen: f32 = (0..count)
            .map(|i| {
                // Rays of a spiral, more of them close to the normal
                let u = (i as f32 + 0.5) / count as f32;
                let (r, a) = (u.sqrt(), i as f32 * 2.399_963);
                let d = s * (r * a.cos()) + t * (r * a.sin()) + n * (1.0 - u).max(0.0).sqrt();
                self.ray(from, d, reach).map_or(1.0, |d| 0.8 * d / reach)
            })
            .sum();
        seen / count as f32
    }
}

/// The point of a triangle closest to `p`, and the weight of its corners.
fn closest(p: Vec3, [a, b, c]: [Vec3; 3]) -> (Vec3, [f32; 3]) {
    let (ab, ac, ap) = (b - a, c - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, [1.0, 0.0, 0.0]);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, [0.0, 1.0, 0.0]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return (a + ab * v, [1.0 - v, v, 0.0]);
    }
    let cp = p - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, [0.0, 0.0, 1.0]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return (a + ac * w, [1.0 - w, 0.0, w]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * w, [0.0, 1.0 - w, w]);
    }
    let k = 1.0 / (va + vb + vc);
    let (v, w) = (vb * k, vc * k);
    (a + ab * v + ac * w, [1.0 - v - w, v, w])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::shapes;

    #[test]
    fn a_ball_is_found_from_everywhere() {
        let ball = shapes::lathe(&(0..=24).map(|i| (i as f32 / 24.0 * std::f32::consts::PI).sin_cos()).map(|(r, y)| [-y, r]).collect::<Vec<_>>(), Vec3::ZERO, Vec3::Y, 48);
        let b = Bvh::new(&ball);
        for d in [Vec3::X, Vec3::NEG_Y, Vec3::new(0.6, 0.0, -0.8)] {
            assert!((b.distance(d * 3.0) - 2.0).abs() < 0.02, "{}", b.distance(d * 3.0));
            assert!((b.distance(d * 0.5) + 0.5).abs() < 0.02, "{}", b.distance(d * 0.5));
            assert!((b.ray(d * 4.0, -d, 10.0).unwrap() - 3.0).abs() < 0.02);
            assert!(b.ray(d * 4.0, d, 10.0).is_none());
        }
        assert!(b.open(Vec3::Y * 1.001, Vec3::Y, 1.0, 64) > 0.98);
        assert!(b.open(Vec3::Y * 0.9, Vec3::NEG_Y, 3.0, 64) < 0.6);
    }
}
