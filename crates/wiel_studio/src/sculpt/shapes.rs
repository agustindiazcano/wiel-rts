//! Meshes: the ones that are built piece by piece, and what all of them share.

use std::collections::HashMap;
use std::path::Path;

use glam::{Mat4, Vec2, Vec3};

use super::field::{Field, View};

#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub points: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
}

impl Mesh {
    fn quad(&mut self, q: [u32; 4]) {
        self.tris.push([q[0], q[1], q[2]]);
        self.tris.push([q[0], q[2], q[3]]);
    }

    pub fn join(&mut self, other: &Mesh) {
        let n = self.points.len() as u32;
        self.points.extend(&other.points);
        self.tris.extend(other.tris.iter().map(|t| t.map(|i| i + n)));
    }

    /// Moves it; a mirror turns its faces around, so that they keep looking outside.
    pub fn moved(&self, m: Mat4) -> Mesh {
        let flip = m.determinant() < 0.0;
        Mesh {
            points: self.points.iter().map(|&p| m.transform_point3(p)).collect(),
            tris: self.tris.iter().map(|&[a, b, c]| if flip { [a, c, b] } else { [a, b, c] }).collect(),
        }
    }

    pub fn corners(&self, t: usize) -> [Vec3; 3] {
        self.tris[t].map(|i| self.points[i as usize])
    }

    /// Normal of a face, as long as twice its area.
    pub fn face(&self, t: usize) -> Vec3 {
        let [a, b, c] = self.corners(t);
        (b - a).cross(c - a)
    }

    /// Smooth normals of the points.
    pub fn normals(&self) -> Vec<Vec3> {
        let mut n = vec![Vec3::ZERO; self.points.len()];
        for (t, tri) in self.tris.iter().enumerate() {
            let f = self.face(t);
            tri.iter().for_each(|&i| n[i as usize] += f);
        }
        n.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
    }

    /// Normals of each corner: faces that turn less than `smooth` degrees share theirs.
    pub fn corner_normals(&self, smooth: f32) -> Vec<[Vec3; 3]> {
        let limit = smooth.to_radians().cos();
        let faces: Vec<Vec3> = (0..self.tris.len()).map(|t| self.face(t)).collect();
        let unit: Vec<Vec3> = faces.iter().map(|f| f.normalize_or_zero()).collect();
        let around = self.around();
        (0..self.tris.len())
            .map(|t| {
                self.tris[t].map(|i| {
                    let sum: Vec3 = around[i as usize].iter().map(|&o| o as usize).filter(|&o| unit[o].dot(unit[t]) >= limit).map(|o| faces[o]).sum();
                    sum.normalize_or(unit[t])
                })
            })
            .collect()
    }

    /// The faces of each point.
    pub fn around(&self) -> Vec<Vec<u32>> {
        let mut out = vec![Vec::new(); self.points.len()];
        for (t, tri) in self.tris.iter().enumerate() {
            tri.iter().for_each(|&i| out[i as usize].push(t as u32));
        }
        out
    }

    /// Points in the same place become one; faces without area and lost points go away.
    pub fn welded(&self, size: f32) -> Mesh {
        let mut seen: HashMap<[i32; 3], u32> = HashMap::new();
        let mut out = Mesh::default();
        let new: Vec<u32> = self
            .points
            .iter()
            .map(|p| {
                *seen.entry((*p / size).round().as_ivec3().to_array()).or_insert_with(|| {
                    out.points.push(*p);
                    out.points.len() as u32 - 1
                })
            })
            .collect();
        out.tris = self.tris.iter().map(|t| t.map(|i| new[i as usize])).filter(|[a, b, c]| a != b && b != c && a != c).collect();
        out.packed()
    }

    /// Without the points that nobody uses.
    pub fn packed(&self) -> Mesh {
        let mut new = vec![u32::MAX; self.points.len()];
        let mut points = Vec::new();
        let tris = self
            .tris
            .iter()
            .map(|t| {
                t.map(|i| {
                    let n = &mut new[i as usize];
                    if *n == u32::MAX {
                        *n = points.len() as u32;
                        points.push(self.points[i as usize]);
                    }
                    *n
                })
            })
            .collect();
        Mesh { points, tris }
    }

    /// Splits the edges longer than `step`, on both faces at once.
    pub fn diced(&self, step: f32) -> Mesh {
        let mut m = self.clone();
        for _ in 0..12 {
            let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
            let mut tris = Vec::with_capacity(m.tris.len() * 2);
            let old = m.tris.len();
            for t in &m.tris {
                let mut cut = [0u32; 3];
                let mut n = 0;
                for k in 0..3 {
                    let (a, b) = (t[k], t[(k + 1) % 3]);
                    cut[k] = u32::MAX;
                    let points = &mut m.points;
                    if points[a as usize].distance(points[b as usize]) > step {
                        cut[k] = *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                            points.push((points[a as usize] + points[b as usize]) * 0.5);
                            points.len() as u32 - 1
                        });
                        n += 1;
                    }
                }
                let none = u32::MAX;
                match n {
                    0 => tris.push(*t),
                    3 => tris.extend([[t[0], cut[0], cut[2]], [t[1], cut[1], cut[0]], [t[2], cut[2], cut[1]], cut]),
                    1 => {
                        let k = cut.iter().position(|&c| c != none).unwrap();
                        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                        tris.extend([[a, cut[k], c], [cut[k], b, c]]);
                    }
                    _ => {
                        let k = cut.iter().position(|&c| c == none).unwrap();
                        let (a, b, c, p, q) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3], cut[(k + 1) % 3], cut[(k + 2) % 3]);
                        tris.extend([[a, b, p], [a, p, q], [q, p, c]]);
                    }
                }
            }
            m.tris = tris;
            if m.tris.len() == old {
                break;
            }
        }
        m
    }

    /// Each point goes to the middle of its neighbors; the ones of an open edge only along it.
    pub fn smoothed(&self, k: f32, times: usize) -> Mesh {
        let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
        for t in &self.tris {
            for i in 0..3 {
                let (a, b) = (t[i], t[(i + 1) % 3]);
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let mut rim = vec![false; self.points.len()];
        for (&(a, b), _) in edges.iter().filter(|e| *e.1 == 1) {
            rim[a as usize] = true;
            rim[b as usize] = true;
        }
        let links: Vec<(u32, u32)> = {
            let mut l: Vec<_> = edges.iter().filter(|(e, n)| **n == 1 || !(rim[e.0 as usize] && rim[e.1 as usize])).map(|e| *e.0).collect();
            l.sort_unstable();
            l
        };
        let mut m = self.clone();
        for _ in 0..times {
            let mut sum = vec![(Vec3::ZERO, 0.0f32); m.points.len()];
            for &(a, b) in &links {
                let one = rim[a as usize] && rim[b as usize];
                for (p, q) in [(a, b), (b, a)] {
                    if !rim[p as usize] || one {
                        sum[p as usize].0 += m.points[q as usize];
                        sum[p as usize].1 += 1.0;
                    }
                }
            }
            for (p, (s, n)) in m.points.iter_mut().zip(sum) {
                if n > 0.0 {
                    *p = p.lerp(s / n, k);
                }
            }
        }
        m
    }
}

/// Box with round edges, centered.
pub fn boxed(size: Vec3, round: f32, segments: usize) -> Mesh {
    let half = size * 0.5;
    let r = round.min(half.min_element() * 0.98).max(0.0);
    let line = |h: f32| -> Vec<f32> {
        if r <= 1e-6 {
            return vec![-h, h];
        }
        let mut one: Vec<f32> = (0..=segments).map(|k| h - r + r * (std::f32::consts::FRAC_PI_4 * k as f32 / segments as f32).tan()).collect();
        let mut all: Vec<f32> = one.iter().rev().map(|v| -v).collect();
        all.append(&mut one);
        all
    };
    let mut m = Mesh::default();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let (lu, lv) = (line(half[u]), line(half[v]));
        for sign in [-1.0f32, 1.0] {
            let first = m.points.len() as u32;
            for a in &lu {
                for b in &lv {
                    let mut q = Vec3::ZERO;
                    q[axis] = half[axis] * sign;
                    q[u] = *a;
                    q[v] = *b;
                    let inner = q.clamp(-(half - r), half - r);
                    m.points.push(inner + (q - inner).normalize_or_zero() * r);
                }
            }
            let n = lv.len() as u32;
            for i in 0..lu.len() as u32 - 1 {
                for j in 0..n - 1 {
                    let [a, b, c, d] = [i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1].map(|k| k + first);
                    m.quad(if sign > 0.0 { [a, b, c, d] } else { [a, d, c, b] });
                }
            }
        }
    }
    m.welded(1e-5)
}

/// Turns a profile around the axis from `a` to `b`: how far along it (1 is `b`), and the radius.
pub fn lathe(profile: &[[f32; 2]], a: Vec3, b: Vec3, sides: usize) -> Mesh {
    let y = (b - a).normalize_or(Vec3::Y);
    let (s, t) = y.any_orthonormal_pair();
    let mut m = Mesh::default();
    for p in profile {
        for k in 0..sides {
            let (sin, cos) = (std::f32::consts::TAU * k as f32 / sides as f32).sin_cos();
            m.points.push(a.lerp(b, p[0]) + (s * cos + t * sin) * p[1]);
        }
    }
    let n = sides as u32;
    for i in 0..profile.len() as u32 - 1 {
        for k in 0..n {
            let j = (k + 1) % n;
            m.quad([i * n + k, i * n + j, (i + 1) * n + j, (i + 1) * n + k]);
        }
    }
    // The faces look away from the axis when the profile goes from `a` to `b`
    if s.cross(t).dot(y) < 0.0 {
        m.tris.iter_mut().for_each(|t| t.swap(1, 2));
    }
    m.welded(1e-6)
}

/// Pipe along a smooth path, closed at its ends.
pub fn tube(path: &[Vec3], r: f32, sides: usize) -> Mesh {
    let mut m = Mesh::default();
    let mut side = (path[1] - path[0]).normalize_or(Vec3::Y).any_orthonormal_vector();
    let n = sides as u32;
    for i in 0..path.len() {
        let along = (path[(i + 1).min(path.len() - 1)] - path[i.max(1) - 1]).normalize_or(Vec3::Y);
        side = (side - along * side.dot(along)).normalize_or(along.any_orthonormal_vector());
        let other = along.cross(side);
        for k in 0..sides {
            let (sin, cos) = (std::f32::consts::TAU * k as f32 / sides as f32).sin_cos();
            m.points.push(path[i] + (side * cos + other * sin) * r);
        }
    }
    for i in 0..path.len() as u32 - 1 {
        for k in 0..n {
            let j = (k + 1) % n;
            m.quad([i * n + k, i * n + j, (i + 1) * n + j, (i + 1) * n + k]);
        }
    }
    let last = (path.len() as u32 - 1) * n;
    for k in 1..n - 1 {
        m.tris.push([0, k + 1, k]);
        m.tris.push([last, last + k, last + k + 1]);
    }
    m
}

/// Triangles of a flat outline (ears), counterclockwise.
pub fn filled(line: &[Vec2]) -> Vec<[u32; 3]> {
    let area: f32 = (0..line.len()).map(|i| line[i].perp_dot(line[(i + 1) % line.len()])).sum();
    let mut left: Vec<u32> = (0..line.len() as u32).collect();
    if area < 0.0 {
        left.reverse();
    }
    let at = |i: u32| line[i as usize];
    let mut out = Vec::new();
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n)
            .filter(|&i| {
                let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]].map(at);
                (b - a).perp_dot(c - a) > 1e-10
                    && left.iter().all(|&o| {
                        let p = at(o);
                        p == a || p == b || p == c || (b - a).perp_dot(p - a) < 0.0 || (c - b).perp_dot(p - b) < 0.0 || (a - c).perp_dot(p - c) < 0.0
                    })
            })
            // The shortest cut gives the best triangles
            .min_by(|&i, &j| {
                let cut = |i: usize| at(left[(i + n - 1) % n]).distance(at(left[(i + 1) % n]));
                cut(i).total_cmp(&cut(j))
            });
        let i = ear.unwrap_or(0);
        out.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// A flat outline with thickness, from `a` to `b` along the axis that comes to the eye.
pub fn prism(line: &[Vec2], view: View, a: f32, b: f32) -> Mesh {
    let [u, v, w] = view.axes();
    let w = w.abs();
    let mut m = Mesh::default();
    let n = line.len() as u32;
    for d in [a.min(b), a.max(b)] {
        m.points.extend(line.iter().map(|p| u * p.x + v * p.y + w * d));
    }
    for [i, j, k] in filled(line) {
        m.tris.push([i, k, j]);
        m.tris.push([i + n, j + n, k + n]);
    }
    let ccw = (0..line.len()).map(|i| line[i].perp_dot(line[(i + 1) % line.len()])).sum::<f32>() > 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        m.quad(if ccw { [i, j, j + n, i + n] } else { [j, i, i + n, j + n] });
    }
    if u.cross(v).dot(w) < 0.0 {
        m.tris.iter_mut().for_each(|t| t.swap(1, 2));
    }
    m
}

/// Outline with its corners rounded.
pub fn rounded(line: &[Vec2], r: f32, steps: usize) -> Vec<Vec2> {
    if r <= 0.0 {
        return line.to_vec();
    }
    let n = line.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (p, a, b) = (line[i], line[(i + n - 1) % n], line[(i + 1) % n]);
        let k = r.min(a.distance(p) * 0.45).min(b.distance(p) * 0.45);
        let (s, e) = (p + (a - p).normalize_or_zero() * k, p + (b - p).normalize_or_zero() * k);
        out.extend((0..=steps).map(|j| j as f32 / steps as f32).map(|t| s.lerp(p, t).lerp(p.lerp(e, t), t)));
    }
    out
}

/// A band `wide` meters wide along a path, as a flat mesh.
pub fn band(path: &[Vec2], wide: f32, closed: bool, step: f32) -> (Vec<Vec2>, Vec<[u32; 3]>) {
    let mut fine = vec![path[0]];
    let ends = if closed { path.len() } else { path.len() - 1 };
    for i in 0..ends {
        let (a, b) = (path[i], path[(i + 1) % path.len()]);
        let n = ((a.distance(b) / step) as usize).max(1);
        fine.extend((1..=n).map(|k| a.lerp(b, k as f32 / n as f32)));
    }
    if closed {
        fine.pop();
    }
    let n = fine.len();
    let mut points = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b) = if closed { (fine[(i + n - 1) % n], fine[(i + 1) % n]) } else { (fine[i.max(1) - 1], fine[(i + 1).min(n - 1)]) };
        // Wider at the corners, so that its sides stay parallel
        let t = (b - a).normalize_or(Vec2::X);
        let one = (fine[i] - a).normalize_or(t);
        let s = t.perp() * wide * 0.5 / t.dot(one).max(0.5);
        points.extend([fine[i] + s, fine[i] - s]);
    }
    let mut tris = Vec::new();
    for i in 0..if closed { n } else { n - 1 } {
        let (a, b) = (i as u32 * 2, ((i + 1) % n) as u32 * 2);
        tris.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
    }
    (points, tris)
}

/// Sticks a flat drawing to a shape, `lift` meters over it: `view` says from where it is thrown.
pub fn project(points: &[Vec2], tris: &[[u32; 3]], view: View, field: &Field, lift: f32, step: f32, from: f32) -> Mesh {
    let [u, v, w] = view.axes();
    let flat = Mesh { points: points.iter().map(|p| Vec3::new(p.x, p.y, 0.0)).collect(), tris: tris.to_vec() }.diced(step);
    let hits: Vec<Option<Vec3>> = super::parallel(flat.points.len(), |i| {
        let q = flat.points[i];
        let mut p = u * q.x + v * q.y + w * from;
        for _ in 0..220 {
            let d = field.at(p);
            if d < 0.0002 {
                let n = field.normal(p, 0.004);
                return Some(p + if n.dot(w) > 0.35 { n * lift } else { w * lift });
            }
            p -= w * (d * 0.8).max(0.0001);
            if p.dot(w) < -from {
                return None;
            }
        }
        None
    });
    let mut m = Mesh { points: hits.iter().map(|h| h.unwrap_or(Vec3::NAN)).collect(), tris: flat.tris };
    m.tris.retain(|t| t.iter().all(|&i| hits[i as usize].is_some()));
    for i in 0..m.tris.len() {
        if m.face(i).dot(w) < 0.0 {
            m.tris[i].swap(1, 2);
        }
    }
    m.packed()
}

pub fn read_obj(path: &Path, scale: f32, at: Vec3) -> Result<Mesh, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut m = Mesh::default();
    for l in text.lines() {
        let mut w = l.split_whitespace();
        match w.next() {
            Some("v") => {
                let c: Vec<f32> = w.filter_map(|n| n.parse().ok()).collect();
                m.points.push(Vec3::new(*c.first().unwrap_or(&0.0), *c.get(1).unwrap_or(&0.0), *c.get(2).unwrap_or(&0.0)) * scale + at);
            }
            Some("f") => {
                let i: Vec<u32> = w.filter_map(|n| n.split('/').next()?.parse::<u32>().ok()).map(|i| i.wrapping_sub(1)).collect();
                m.tris.extend((1..i.len().saturating_sub(1)).map(|k| [i[0], i[k], i[k + 1]]));
            }
            _ => {}
        }
    }
    if m.tris.is_empty() || m.tris.iter().flatten().any(|&i| i as usize >= m.points.len()) {
        return Err(format!("{}: it is not a mesh of triangles", path.display()));
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(m: &Mesh) -> f32 {
        (0..m.tris.len()).map(|t| { let [a, b, c] = m.corners(t); a.dot(b.cross(c)) / 6.0 }).sum()
    }

    #[test]
    fn closed_shapes_look_outside_and_have_their_volume() {
        let sharp = boxed(Vec3::new(1.0, 2.0, 3.0), 0.0, 1);
        assert_eq!(sharp.points.len(), 8);
        assert!((volume(&sharp) - 6.0).abs() < 1e-4);
        let round = volume(&boxed(Vec3::new(1.0, 2.0, 3.0), 0.1, 3));
        assert!(round > 5.8 && round < 6.0, "{round}");
        let l: Vec<Vec2> = [[0., 0.], [2., 0.], [2., 1.], [1., 1.], [1., 2.], [0., 2.]].map(Vec2::from).to_vec();
        for view in [View::Side, View::Front, View::Top, View::Back, View::Right] {
            assert!((volume(&prism(&l, view, -0.5, 0.5)) - 3.0).abs() < 1e-4, "{view:?}: {}", volume(&prism(&l, view, -0.5, 0.5)));
        }
        let rod = volume(&lathe(&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]], Vec3::ZERO, Vec3::X * 2.0, 64));
        assert!((rod - 6.27).abs() < 0.03, "{rod}");
        let pipe = volume(&tube(&[Vec3::ZERO, Vec3::X, Vec3::X * 2.0], 1.0, 64));
        assert!((pipe - 6.27).abs() < 0.03, "{pipe}");
    }

    #[test]
    fn dicing_keeps_the_area_and_leaves_no_long_edge() {
        let m = boxed(Vec3::ONE, 0.0, 1);
        let d = m.diced(0.3);
        assert!((volume(&d) - 1.0).abs() < 1e-4);
        assert!(d.tris.iter().all(|t| (0..3).all(|k| d.points[t[k] as usize].distance(d.points[t[(k + 1) % 3] as usize]) <= 0.3001)));
        assert_eq!(d.welded(1e-5).points.len(), d.points.len());
    }

    #[test]
    fn a_mirror_keeps_the_faces_outside() {
        let m = boxed(Vec3::ONE, 0.0, 1).moved(Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
        assert!(volume(&m) > 0.99);
    }

    #[test]
    fn a_drawing_lies_on_the_shape() {
        let ball = Field::new(&serde_json::from_str(r#"{"op":"ball","at":[0,0,0],"r":1}"#).unwrap(), &Default::default()).unwrap();
        let square = [[-0.3, -0.3], [0.3, -0.3], [0.3, 0.3], [-0.3, 0.3]].map(Vec2::from);
        for view in [View::Side, View::Right, View::Front, View::Back, View::Top] {
            let m = project(&square, &filled(&square), view, &ball, 0.01, 0.1, 4.0);
            assert!(m.points.iter().all(|p| (p.length() - 1.01).abs() < 0.002), "{view:?}");
            assert!((0..m.tris.len()).all(|t| m.face(t).dot(m.corners(t)[0]) > 0.0), "{view:?}");
        }
    }
}
