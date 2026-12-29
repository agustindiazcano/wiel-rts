//! From distances to triangles, and from many triangles to few.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use glam::{IVec3, Mat3, Vec3};

use super::field::Field;
use super::parallel;
use super::shapes::Mesh;

/// Cells on each side of a block.
const N: i32 = 8;

/// Turns a field into triangles no smaller than `cell`. With `sharp`, edges and corners stay where they are.
pub fn mesh(field: &Field, cell: f32, sharp: bool, reach: f32) -> Mesh {
    let quads = quads(field, cell, sharp, reach);
    let mut m = Mesh { points: quads.0, tris: Vec::with_capacity(quads.1.len() * 2) };
    // Bent faces fold along the diagonal that lies on the surface: across an edge the other one leaves a tooth
    let folds = parallel(quads.1.len(), |i| {
        let p = quads.1[i].map(|k| m.points[k as usize]);
        let (a, b) = ((p[0] + p[2]) * 0.5, (p[1] + p[3]) * 0.5);
        if sharp && a.distance(b) > cell * 0.03 { field.at(a).abs() <= field.at(b).abs() } else { p[0].distance_squared(p[2]) <= p[1].distance_squared(p[3]) }
    });
    for (q, first) in quads.1.into_iter().zip(folds) {
        if first {
            m.tris.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        } else {
            m.tris.extend([[q[0], q[1], q[3]], [q[1], q[2], q[3]]]);
        }
    }
    m
}

/// One point for each cell that the surface crosses, and a face for each edge.
pub fn quads(field: &Field, cell: f32, sharp: bool, reach: f32) -> (Vec<Vec3>, Vec<[u32; 4]>) {
    let block = cell * N as f32;
    // Blocks close to the surface: large cubes first
    let mut side = 1;
    while side as f32 * block < 0.6 {
        side *= 2;
    }
    let half = (reach / (block * side as f32)).ceil() as i32;
    let mut cubes: Vec<IVec3> = (-half..half).flat_map(|x| (-half..half).flat_map(move |y| (-half..half).map(move |z| IVec3::new(x, y, z) * side))).collect();
    loop {
        let size = block * side as f32;
        let near = parallel(cubes.len(), |i| field.at((cubes[i].as_vec3() + side as f32 * 0.5) * block).abs() < size * 1.35);
        cubes = cubes.into_iter().zip(near).filter(|c| c.1).map(|c| c.0).collect();
        if side == 1 {
            break;
        }
        side /= 2;
        cubes = cubes.iter().flat_map(|c| (0..8).map(|k| *c + IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1) * side)).collect();
    }

    type Found = (IVec3, Vec3, [Option<bool>; 3]);
    let blocks: Vec<Vec<Found>> = parallel(cubes.len(), |b| {
        const M: usize = N as usize + 1;
        let base = cubes[b] * N;
        let place = |i: IVec3| i.as_vec3() * cell;
        let mut d = [0.0f32; M * M * M];
        let index = |x: i32, y: i32, z: i32| (x as usize * M + y as usize) * M + z as usize;
        for x in 0..=N {
            for y in 0..=N {
                for z in 0..=N {
                    d[index(x, y, z)] = field.at(place(base + IVec3::new(x, y, z)));
                }
            }
        }
        let mut out = Vec::new();
        for x in 0..N {
            for y in 0..N {
                for z in 0..N {
                    let c = |k: i32| d[index(x + (k & 1), y + ((k >> 1) & 1), z + ((k >> 2) & 1))];
                    let first = c(0) < 0.0;
                    if (1..8).all(|k| (c(k) < 0.0) == first) {
                        continue;
                    }
                    let at = base + IVec3::new(x, y, z);
                    let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                    let mut cuts = [(Vec3::ZERO, Vec3::ZERO); 12];
                    for axis in 0..3 {
                        for k in (0..8).filter(|k| k & (1 << axis) == 0) {
                            let (a, b) = (c(k), c(k | (1 << axis)));
                            if (a < 0.0) == (b < 0.0) {
                                continue;
                            }
                            let p = place(at + IVec3::new(k & 1, (k >> 1) & 1, (k >> 2) & 1));
                            let mut dir = Vec3::ZERO;
                            dir[axis] = cell;
                            // Two steps of the secant
                            let (mut lo, mut hi, mut dl, mut dh) = (0.0, 1.0, a, b);
                            let mut t = a / (a - b);
                            for _ in 0..2 {
                                let m = field.at(p + dir * t);
                                if (m < 0.0) == (dl < 0.0) { (lo, dl) = (t, m) } else { (hi, dh) = (t, m) }
                                t = if dl == dh { (lo + hi) * 0.5 } else { (lo + (hi - lo) * dl / (dl - dh)).clamp(lo, hi) };
                            }
                            let q = p + dir * t;
                            cuts[n as usize] = (q, if sharp { field.normal(q, cell * 0.04) } else { Vec3::ZERO });
                            sum += q;
                            n += 1.0;
                        }
                    }
                    let mid = sum / n;
                    let mut q = mid;
                    if sharp {
                        // The place where the planes of the cuts meet
                        let (mut m, mut v) = (Mat3::from_diagonal(Vec3::splat(0.06)), Vec3::ZERO);
                        for (p, n) in &cuts[..n as usize] {
                            m += Mat3::from_cols(*n * n.x, *n * n.y, *n * n.z);
                            v += *n * n.dot(*p - mid);
                        }
                        let lo = place(at);
                        let free = mid + m.inverse() * v;
                        q = free.clamp(lo - cell * 0.1, lo + cell * 1.1);
                        let out = q.distance(free);
                        // The tip of a sharp edge may cross no side of its own cell: whoever sees it goes there.
                        // If it is somewhere else, back to the surface, or a tooth would be left
                        if out > cell * 0.02 && out < cell && field.at(free).abs() < cell * 0.04 {
                            q = free;
                        } else if out > cell * 0.02 {
                            for _ in 0..3 {
                                q -= field.normal(q, cell * 0.04) * field.at(q).clamp(-cell * 0.5, cell * 0.5);
                            }
                        }
                    }
                    let cross = [1, 2, 4].map(|k| ((c(k) < 0.0) != first).then_some(first));
                    out.push((at, q, cross));
                }
            }
        }
        out
    });

    let mut points = Vec::new();
    let mut index: HashMap<IVec3, u32> = HashMap::new();
    for (at, p, _) in blocks.iter().flatten() {
        index.insert(*at, points.len() as u32);
        points.push(*p);
    }
    let mut faces = Vec::with_capacity(points.len());
    for (at, _, cross) in blocks.iter().flatten() {
        for axis in 0..3 {
            let Some(inside) = cross[axis] else { continue };
            let (mut u, mut v) = (IVec3::ZERO, IVec3::ZERO);
            u[(axis + 1) % 3] = 1;
            v[(axis + 2) % 3] = 1;
            let ring = [*at - u - v, *at - v, *at, *at - u].map(|c| index.get(&c).copied());
            if let [Some(a), Some(b), Some(c), Some(d)] = ring {
                faces.push(if inside { [a, b, c, d] } else { [d, c, b, a] });
            }
        }
    }
    (points, faces)
}

/// Sum of squared distances to planes.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: Vec3, p: Vec3, w: f64) -> Self {
        let (a, b, c) = (n.x as f64, n.y as f64, n.z as f64);
        let d = -(a * p.x as f64 + b * p.y as f64 + c * p.z as f64);
        Self([a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d].map(|v| v * w))
    }

    fn add(&mut self, o: &Self) {
        self.0.iter_mut().zip(o.0).for_each(|(a, b)| *a += b);
    }

    fn at(&self, p: Vec3) -> f64 {
        let q = &self.0;
        let (x, y, z) = (p.x as f64, p.y as f64, p.z as f64);
        q[0] * x * x + 2.0 * (q[1] * x * y + q[2] * x * z + q[3] * x + q[5] * y * z + q[6] * y + q[8] * z) + q[4] * y * y + q[7] * z * z + q[9]
    }

    fn best(&self) -> Option<Vec3> {
        let q = &self.0;
        let m = glam::DMat3::from_cols_array(&[q[0], q[1], q[2], q[1], q[4], q[5], q[2], q[5], q[7]]);
        let size = q[0] + q[4] + q[7];
        (m.determinant().abs() > 1e-4 * size * size * size).then(|| (m.inverse() * -glam::DVec3::new(q[3], q[6], q[8])).as_vec3())
    }
}

struct Try {
    cost: f64,
    a: u32,
    b: u32,
    stamp: u32,
}

impl PartialEq for Try {
    fn eq(&self, o: &Self) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Try {}
impl PartialOrd for Try {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Try {
    fn cmp(&self, o: &Self) -> Ordering {
        o.cost.total_cmp(&self.cost).then(o.a.cmp(&self.a)).then(o.b.cmp(&self.b))
    }
}

/// What a simplifier may do with the points of a mesh.
pub struct Rules<'a> {
    /// Triangles that are wanted
    pub faces: usize,
    /// It also stops where the surface would move more than this
    pub error: f32,
    /// Triangles are not removed below this error even if they are more than `faces`
    pub free: f32,
    /// Points only go to the place of another one, and only when this allows it (it is given both, and the
    /// faces around each point)
    pub only: Option<&'a dyn Fn(u32, u32, &[Vec<u32>]) -> bool>,
    /// Points that stay where they are
    pub fixed: Option<&'a [bool]>,
}

/// Fewer triangles for the same surface, by joining the points whose loss is noticed least.
/// Returns the mesh and, for each old point, where it went.
pub fn simplify(mesh: &Mesh, rules: &Rules) -> (Mesh, Vec<u32>) {
    let mut m = mesh.clone();
    let n = m.points.len();
    let mut q = vec![Quadric::default(); n];
    let mut weight = vec![0.0f64; n];
    let mut around = m.around();
    let mut edges: HashMap<(u32, u32), (u32, u32)> = HashMap::new();
    for (t, tri) in m.tris.iter().enumerate() {
        let f = m.face(t);
        let area = f.length() as f64 * 0.5;
        let plane = Quadric::plane(f.normalize_or_zero(), m.points[tri[0] as usize], area);
        for k in 0..3 {
            q[tri[k] as usize].add(&plane);
            weight[tri[k] as usize] += area;
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            let e = edges.entry((a.min(b), a.max(b))).or_insert((0, t as u32));
            e.0 += 1;
        }
    }
    // Open edges are held by planes that stand on them
    for (&(a, b), &(count, t)) in &edges {
        if count == 1 {
            let (p, r) = (m.points[a as usize], m.points[b as usize]);
            let wall = (r - p).cross(m.face(t as usize)).normalize_or_zero();
            let plane = Quadric::plane(wall, p, (r - p).length_squared() as f64 * 4.0);
            q[a as usize].add(&plane);
            q[b as usize].add(&plane);
        }
    }
    let mut stamp = vec![0u32; n];
    let mut went: Vec<u32> = (0..n as u32).collect();
    let mut dead = vec![false; m.tris.len()];
    let held = |i: u32| rules.fixed.is_some_and(|f| f[i as usize]);
    let plan = |m: &Mesh, q: &[Quadric], a: u32, b: u32, only: bool| -> (f64, Vec3) {
        let only = only || held(b);
        let mut s = q[a as usize];
        s.add(&q[b as usize]);
        let (p, r) = (m.points[a as usize], m.points[b as usize]);
        // A little cost for the length keeps the triangles even where everything is flat
        let extra = p.distance_squared(r) as f64 * 1e-9;
        if only {
            return (s.at(r).max(0.0) + extra, r);
        }
        let options = [s.best().filter(|x| x.distance_squared((p + r) * 0.5) < p.distance_squared(r) * 4.0), Some(p), Some(r), Some((p + r) * 0.5)];
        let (cost, at) = options.into_iter().flatten().map(|x| (s.at(x), x)).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
        (cost.max(0.0) + extra, at)
    };
    let only = rules.only.is_some();
    let mut heap = BinaryHeap::with_capacity(edges.len() * 2);
    for &(a, b) in edges.keys() {
        // Who is held is never the one that goes away
        let (a, b) = if held(a) { (b, a) } else { (a, b) };
        if held(a) {
            continue;
        }
        heap.push(Try { cost: plan(&m, &q, a, b, only).0, a, b, stamp: 0 });
        if only {
            heap.push(Try { cost: plan(&m, &q, b, a, only).0, a: b, b: a, stamp: 0 });
        }
    }
    drop(edges);
    let mut left = m.tris.len();
    let ring = |m: &Mesh, around: &[Vec<u32>], a: u32| {
        let mut r: Vec<u32> = around[a as usize].iter().flat_map(|&t| m.tris[t as usize]).filter(|&i| i != a).collect();
        r.sort_unstable();
        r.dedup();
        r
    };
    while let Some(t) = heap.pop() {
        let (a, b) = (t.a, t.b);
        if stamp[a as usize].wrapping_add(stamp[b as usize]) != t.stamp || went[a as usize] != a || went[b as usize] != b {
            continue;
        }
        let off = (t.cost / (weight[a as usize] + weight[b as usize]).max(1e-12)).sqrt() as f32;
        if left <= rules.faces && off > rules.free || off > rules.error {
            // The rest of the heap costs more, but it can be lighter: only the count ends the work
            if left <= rules.faces && (rules.free <= 0.0 || t.cost > 1e-3) {
                break;
            }
            continue;
        }
        let shared: Vec<u32> = around[a as usize].iter().copied().filter(|f| m.tris[*f as usize].contains(&b)).collect();
        let (ra, rb) = (ring(&m, &around, a), ring(&m, &around, b));
        if shared.is_empty() || ra.iter().filter(|i| rb.contains(i)).count() != shared.len() {
            continue;
        }
        if let Some(ok) = rules.only {
            if !ok(a, b, &around) {
                continue;
            }
        }
        let (_, at) = plan(&m, &q, a, b, only);
        // No face may turn around nor become a needle
        let bad = [a, b].iter().any(|&v| {
            around[v as usize].iter().filter(|f| !shared.contains(f)).any(|&f| {
                let tri = m.tris[f as usize];
                let old = m.face(f as usize);
                let [x, y, z] = tri.map(|i| if i == a || i == b { at } else { m.points[i as usize] });
                let new = (y - x).cross(z - x);
                let long = (y - x).length_squared().max((z - y).length_squared()).max((x - z).length_squared());
                new.dot(old) < 0.3 * new.length() * old.length() || new.length() < 0.02 * long
            })
        });
        if bad {
            continue;
        }
        m.points[b as usize] = at;
        went[a as usize] = b;
        let qa = q[a as usize];
        q[b as usize].add(&qa);
        weight[b as usize] += weight[a as usize];
        for f in shared {
            dead[f as usize] = true;
            left -= 1;
            for i in m.tris[f as usize] {
                around[i as usize].retain(|&x| x != f);
            }
        }
        for f in std::mem::take(&mut around[a as usize]) {
            m.tris[f as usize].iter_mut().filter(|i| **i == a).for_each(|i| *i = b);
            around[b as usize].push(f);
        }
        stamp[b as usize] += 1;
        for o in ring(&m, &around, b) {
            let s = stamp[b as usize].wrapping_add(stamp[o as usize]);
            let (o, b) = if held(o) { (b, o) } else { (o, b) };
            if held(o) {
                continue;
            }
            heap.push(Try { cost: plan(&m, &q, o, b, only).0, a: o, b, stamp: s });
            if only {
                heap.push(Try { cost: plan(&m, &q, b, o, only).0, a: b, b: o, stamp: s });
            }
        }
    }
    let mut dead = dead.iter();
    m.tris.retain(|_| !*dead.next().unwrap());
    for i in 0..n {
        let mut to = went[i];
        while went[to as usize] != to {
            to = went[to as usize];
        }
        went[i] = to;
    }
    (m, went)
}

/// `simplify` when only the surface matters. A large mesh is first cut in slices that are made lighter at
/// the same time, with the points between them held.
pub fn fewer(mesh: &Mesh, faces: usize, error: f32) -> Mesh {
    const SLICE: usize = 40_000;
    let slices = mesh.tris.len() / SLICE;
    let whole = |m: &Mesh| simplify(m, &Rules { faces, error, free: 0.0, only: None, fixed: None }).0.packed();
    if slices < 2 || faces > mesh.tris.len() / 8 {
        return whole(mesh);
    }
    let (lo, hi) = mesh.points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    let axis = (0..3).max_by(|a, b| (hi - lo)[*a].total_cmp(&(hi - lo)[*b])).unwrap();
    let mut order: Vec<u32> = (0..mesh.tris.len() as u32).collect();
    order.sort_by(|a, b| { let k = |t: u32| mesh.points[mesh.tris[t as usize][0] as usize][axis]; k(*a).total_cmp(&k(*b)).then(a.cmp(b)) });
    let parts: Vec<&[u32]> = order.chunks(mesh.tris.len().div_ceil(slices)).collect();
    let mut owner = vec![u32::MAX; mesh.points.len()];
    let mut shared = vec![false; mesh.points.len()];
    for (k, part) in parts.iter().enumerate() {
        for &i in part.iter().flat_map(|&t| &mesh.tris[t as usize]) {
            let o = &mut owner[i as usize];
            shared[i as usize] |= *o != u32::MAX && *o != k as u32;
            *o = k as u32;
        }
    }
    let light = parallel(parts.len(), |k| {
        let mut new: HashMap<u32, u32> = HashMap::new();
        let mut old = Vec::new();
        let mut m = Mesh::default();
        for &t in parts[k] {
            m.tris.push(mesh.tris[t as usize].map(|i| {
                *new.entry(i).or_insert_with(|| {
                    old.push(i);
                    m.points.push(mesh.points[i as usize]);
                    old.len() as u32 - 1
                })
            }));
        }
        let fixed: Vec<bool> = old.iter().map(|&i| shared[i as usize]).collect();
        let few = simplify(&m, &Rules { faces: m.tris.len() / 6, error: error * 0.4, free: 0.0, only: None, fixed: Some(&fixed) }).0;
        (few, old, fixed)
    });
    let mut out = Mesh { points: mesh.points.clone(), tris: Vec::new() };
    for (few, old, fixed) in light {
        let place: Vec<u32> = (0..old.len()).map(|i| if fixed[i] { old[i] } else { out.points.push(few.points[i]); out.points.len() as u32 - 1 }).collect();
        out.tris.extend(few.tris.iter().map(|t| t.map(|i| place[i as usize])));
    }
    whole(&out.packed())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(json: &str) -> Field {
        Field::new(&serde_json::from_str(json).unwrap(), &Default::default()).unwrap()
    }

    fn closed(m: &Mesh) -> bool {
        let mut e: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &m.tris {
            for k in 0..3 {
                *e.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
            }
        }
        e.iter().all(|((a, b), n)| *n == 1 && e.get(&(*b, *a)) == Some(&1))
    }

    #[test]
    fn a_ball_is_round_and_closed() {
        let f = field(r#"{"op":"ball","at":[0.3,0.9,-1.2],"r":0.5}"#);
        let m = mesh(&f, 0.04, true, 3.0);
        assert!(closed(&m));
        assert!(m.points.iter().all(|p| f.at(*p).abs() < 0.003));
        assert!((0..m.tris.len()).all(|t| m.face(t).dot(m.corners(t)[0] - Vec3::new(0.3, 0.9, -1.2)) > 0.0));
        let few = fewer(&m, 300, 1.0);
        assert!(few.tris.len() <= 300 && closed(&few), "{}", few.tris.len());
        assert!(few.points.iter().all(|p| f.at(*p).abs() < 0.02));
    }

    #[test]
    fn slices_join_again() {
        let f = field(r#"{"op":"brick","at":[0,0,0],"half":[0.3,0.2,0.9],"round":0.1}"#);
        let m = mesh(&f, 0.009, true, 1.2);
        assert!(m.tris.len() > 80_000, "{}", m.tris.len());
        let few = fewer(&m, 900, 0.01);
        assert!(few.tris.len() <= 900 && closed(&few), "{}", few.tris.len());
        assert!(few.points.iter().all(|p| f.at(*p).abs() < 0.004));
    }

    #[test]
    fn a_box_keeps_its_corners_with_few_triangles() {
        let m = mesh(&field(r#"{"op":"brick","at":[0,0,0],"half":[0.313,0.2,0.41]}"#), 0.05, true, 1.0);
        let few = fewer(&m, 0, 0.001);
        assert!(few.tris.len() <= 40, "{}", few.tris.len());
        for s in [Vec3::ONE, Vec3::new(-1.0, 1.0, -1.0), Vec3::NEG_ONE] {
            let c = Vec3::new(0.313, 0.2, 0.41) * s;
            assert!(few.points.iter().any(|p| p.distance(c) < 0.004), "{c}");
        }
    }

    #[test]
    fn thin_walls_are_not_lost() {
        let m = mesh(&field(r#"{"op":"shell","thick":0.03,"of":{"op":"ball","at":[0,0,0],"r":1}}"#), 0.02, true, 1.5);
        assert!(closed(&m));
        assert!(m.points.iter().filter(|p| p.length() < 0.98).count() > 1000);
    }
}
