//! Simple versions of a building for the distance, drawn from the building itself: it is looked at
//! from its four sides and from above, and each view becomes a few flat panels with the same
//! outline, colors and lit windows. The two versions match, so changing them does not show.

use glam::Vec3;
use wiel_engine::types::*;

type Rgb = [f32; 3];

/// How much of the building a version keeps.
#[derive(Copy, Clone)]
pub struct Detail {
    /// Size of the smallest feature, in meters.
    cell: f32,
    /// Depth differences that become flat.
    flat: f32,
    max_tris: usize,
    /// Each floor becomes one band of color.
    bands: bool,
}

/// Every window, for buildings a few blocks away; and only the floors, for the skyline.
pub const LEVELS: [Detail; 2] = [
    Detail { cell: 0.42, flat: 1.3, max_tris: 1500, bands: false },
    Detail { cell: 0.9, flat: 2.6, max_tris: 420, bands: true },
];

#[derive(Copy, Clone, Default)]
struct Cell {
    depth: f32,
    color: Rgb,
    mat: u8,
    /// 0 to 1: how much of it shines.
    glow: f32,
    hit: bool,
}

struct View {
    nu: usize,
    nv: usize,
    size: f32,
    origin: (f32, f32),
    cells: Vec<Cell>,
}

/// Normal, right and up of a view.
type Axes = (Vec3, Vec3, Vec3);

const VIEWS: [Axes; 5] = [
    (Vec3::Z, Vec3::X, Vec3::Y),
    (Vec3::X, Vec3::NEG_Z, Vec3::Y),
    (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Z, Vec3::Y),
    (Vec3::Y, Vec3::X, Vec3::NEG_Z),
];

/// Depth image of the mesh, at twice the resolution and then averaged.
fn look(mesh: &MeshData, (n, u, v): Axes, size: f32) -> View {
    let pos = |i: u16| Vec3::from(mesh.vertices[i as usize].position);
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for vert in &mesh.vertices {
        let p = Vec3::from(vert.position);
        lo = (lo.0.min(p.dot(u)), lo.1.min(p.dot(v)));
        hi = (hi.0.max(p.dot(u)), hi.1.max(p.dot(v)));
    }
    let size = size.max((hi.0 - lo.0).max(hi.1 - lo.1) / 400.0);
    let count = |a: f32, z: f32| ((z - a) / size - 1e-3).ceil().max(1.0) as usize;
    let (nu, nv) = (count(lo.0, hi.0), count(lo.1, hi.1));
    let (fu, fv) = (nu * 2, nv * 2);
    let mut fine = vec![Cell { depth: f32::MIN, ..Cell::default() }; fu * fv];
    let half = size * 0.5;
    for t in mesh.indices.chunks_exact(3) {
        let v3 = [&mesh.vertices[t[0] as usize], &mesh.vertices[t[1] as usize], &mesh.vertices[t[2] as usize]];
        let facing: f32 = v3.iter().map(|q| Vec3::new(q.normal[0] as f32, q.normal[1] as f32, q.normal[2] as f32).dot(n)).sum();
        if facing < 3.0 * 127.0 * 0.12 {
            continue;
        }
        let p = [pos(t[0]), pos(t[1]), pos(t[2])].map(|p| ((p.dot(u) - lo.0) / half - 0.5, (p.dot(v) - lo.1) / half - 0.5, p.dot(n)));
        let area = (p[1].0 - p[0].0) * (p[2].1 - p[0].1) - (p[2].0 - p[0].0) * (p[1].1 - p[0].1);
        if area.abs() < 1e-9 {
            continue;
        }
        let range = |a: f32, b: f32, c: f32, n: usize| {
            let (lo, hi) = (a.min(b).min(c).ceil().max(0.0), a.max(b).max(c).floor().min(n as f32 - 1.0));
            lo as usize..if hi < 0.0 { 0 } else { hi as usize + 1 }
        };
        for y in range(p[0].1, p[1].1, p[2].1, fv) {
            for x in range(p[0].0, p[1].0, p[2].0, fu) {
                let (fx, fy) = (x as f32, y as f32);
                let edge = |a: (f32, f32, f32), b: (f32, f32, f32)| ((b.0 - a.0) * (fy - a.1) - (fx - a.0) * (b.1 - a.1)) / area;
                let w = [edge(p[1], p[2]), edge(p[2], p[0]), edge(p[0], p[1])];
                if w.iter().any(|&w| w < -1e-4) {
                    continue;
                }
                let depth = w[0] * p[0].2 + w[1] * p[1].2 + w[2] * p[2].2;
                let cell = &mut fine[y * fu + x];
                if depth > cell.depth {
                    let color = std::array::from_fn(|c| (0..3).map(|k| w[k] * v3[k].color[c] as f32 / 255.0).sum());
                    let mat = v3[0].color[3];
                    *cell = Cell { depth, color, mat, glow: (mat == MAT_GLOW) as u8 as f32, hit: true };
                }
            }
        }
    }
    let mut cells = vec![Cell::default(); nu * nv];
    for y in 0..nv {
        for x in 0..nu {
            let four = [0, 1, fu, fu + 1].map(|o| fine[y * 2 * fu + x * 2 + o]);
            let hits = four.iter().filter(|c| c.hit).count();
            if hits < 2 {
                continue;
            }
            // Colors of what is on top; the rest is behind an edge.
            let top = four.iter().filter(|c| c.hit).map(|c| c.depth).fold(f32::MIN, f32::max);
            let mut sum = Cell { hit: true, ..Cell::default() };
            let mut k = 0.0;
            for c in four.iter().filter(|c| c.hit && c.depth > top - 2.0) {
                sum.depth += c.depth;
                sum.glow += c.glow;
                (0..3).for_each(|i| sum.color[i] += c.color[i]);
                if c.mat != MAT_GLOW || sum.mat == 0 {
                    sum.mat = c.mat;
                }
                k += 1.0;
            }
            sum.depth /= k;
            sum.glow /= k;
            sum.color = sum.color.map(|c| c / k);
            cells[y * nu + x] = sum;
        }
    }
    View { nu, nv, size, origin: lo, cells }
}

/// Covers the marked cells with rectangles that keep `same` with their first cell.
fn cover(nu: usize, nv: usize, open: &mut [bool], same: impl Fn(usize, usize) -> bool, mut out: impl FnMut([usize; 4])) {
    for y in 0..nv {
        for x in 0..nu {
            let first = y * nu + x;
            if !open[first] {
                continue;
            }
            let fits = |x: usize, y: usize, open: &[bool]| open[y * nu + x] && same(first, y * nu + x);
            let x1 = (x..nu).take_while(|&i| fits(i, y, open)).count() + x;
            let y1 = (y..nv).take_while(|&j| (x..x1).all(|i| fits(i, j, open))).count() + y;
            for j in y..y1 {
                open[j * nu + x..j * nu + x1].fill(false);
            }
            out([x, y, x1, y1]);
        }
    }
}

fn apart(a: Rgb, b: Rgb) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max) / (0.05 + a[0].max(b[0]).max(a[1].max(b[1])))
}

fn attempt(mesh: &MeshData, d: Detail) -> MeshData {
    let mut out = MeshData { vertices: Vec::new(), indices: Vec::new() };
    let least = if d.bands { 10.0 } else { 1.5 };
    for axes in VIEWS {
        let (n, u, v) = axes;
        let view = look(mesh, axes, d.cell);
        let (nu, nv, cells) = (view.nu, view.nv, &view.cells);
        let mut panel = |r: [usize; 4], depth: f32, color: Rgb, mat: u8| {
            let at = |x: usize, y: usize| u * (view.origin.0 + x as f32 * view.size) + v * (view.origin.1 + y as f32 * view.size) + n * depth;
            let base = out.vertices.len() as u16;
            for p in [at(r[0], r[1]), at(r[2], r[1]), at(r[2], r[3]), at(r[0], r[3])] {
                out.vertices.push(Vertex::pack_full(p.to_array(), n.to_array(), color, 0, mat));
            }
            out.indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        };
        let mut open: Vec<bool> = cells.iter().map(|c| c.hit).collect();
        let mut walls = Vec::new();
        cover(nu, nv, &mut open, |a, b| (cells[a].depth - cells[b].depth).abs() < d.flat, |r| walls.push(r));
        for r in walls {
            let area = ((r[2] - r[0]) * (r[3] - r[1])) as f32 * view.size * view.size;
            if area < least {
                continue;
            }
            let list = || (r[1]..r[3]).flat_map(move |y| (r[0]..r[2]).map(move |x| y * nu + x));
            // The most common color is the wall
            let mut bins = std::collections::BTreeMap::<[u8; 4], (usize, Rgb, f32)>::new();
            for c in list().map(|i| &cells[i]).filter(|c| c.glow < 0.5) {
                let key = [(c.color[0].sqrt() * 9.0) as u8, (c.color[1].sqrt() * 9.0) as u8, (c.color[2].sqrt() * 9.0) as u8, c.mat];
                let b = bins.entry(key).or_insert((0, [0.0; 3], 0.0));
                b.0 += 1;
                (0..3).for_each(|i| b.1[i] += c.color[i]);
                b.2 += c.depth;
            }
            let Some((key, bin)) = bins.iter().max_by_key(|(_, b)| b.0) else { continue };
            let (wall, mat) = (bin.1.map(|c| c / bin.0 as f32), key[3]);
            let depth = bin.2 / bin.0 as f32;
            panel(r, depth, wall, mat);
            if d.bands {
                // Average of each row, joined with the next ones while they look alike
                let row = |y: usize| {
                    let mut c = [0.0; 3];
                    for x in r[0]..r[2] {
                        (0..3).for_each(|i| c[i] += cells[y * nu + x].color[i]);
                    }
                    c.map(|c| c / (r[2] - r[0]) as f32)
                };
                let mut y = r[1];
                while y < r[3] {
                    let first = row(y);
                    let mut end = y + 1;
                    while end < r[3] && apart(first, row(end)) < 0.22 {
                        end += 1;
                    }
                    if apart(first, wall) > 0.12 {
                        panel([r[0], y, r[2], end], depth + 0.30, first, mat);
                    }
                    y = end;
                }
                // Lit windows, a few of them on each wall: the skyline shines at night
                let lit: Vec<usize> = list().filter(|&i| cells[i].glow > 0.45 && (i % nu) % 3 == 0 && (i / nu) % 2 == 0).collect();
                for &i in lit.iter().step_by((lit.len() / 26).max(1)) {
                    let (x, y) = (i % nu, i / nu);
                    panel([x, y, (x + 2).min(r[2]), y + 1], depth + 0.55, cells[i].color, MAT_GLOW);
                }
                continue;
            }
            // What differs from the wall goes on top of it
            let mut other: Vec<bool> = vec![false; nu * nv];
            list().for_each(|i| other[i] = cells[i].glow >= 0.5 || apart(cells[i].color, wall) > 0.34);
            let alike = |a: usize, b: usize| (cells[a].glow >= 0.5) == (cells[b].glow >= 0.5) && apart(cells[a].color, cells[b].color) < 0.45;
            cover(nu, nv, &mut other, alike, |r| {
                let inside = || (r[1]..r[3]).flat_map(move |y| (r[0]..r[2]).map(move |x| y * nu + x));
                let count = inside().count();
                if count < 2 {
                    return;
                }
                let mut c = [0.0; 3];
                inside().for_each(|i| (0..3).for_each(|k| c[k] += cells[i].color[k] / count as f32));
                let first = &cells[r[1] * nu + r[0]];
                panel(r, depth + 0.12, c, if first.glow >= 0.5 { MAT_GLOW } else { first.mat });
            });
        }
    }
    out
}

/// Version of `mesh` for the distance, within the triangles of its level and well under its own.
pub fn simplify(mesh: &MeshData, mut d: Detail) -> MeshData {
    d.max_tris = d.max_tris.min(mesh.indices.len() / 3 / 2);
    loop {
        let out = attempt(mesh, d);
        if out.indices.len() / 3 <= d.max_tris || d.cell > 4.0 {
            return out;
        }
        d.cell *= 1.3;
    }
}
