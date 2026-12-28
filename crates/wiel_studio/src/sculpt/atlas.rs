//! Unfolds a mesh on a square: pieces that look the same way go flat together, and the pieces are packed.

use std::collections::HashMap;

use glam::{Vec2, Vec3};

use super::shapes::Mesh;

pub struct Atlas {
    /// Piece of each triangle
    pub chart: Vec<u32>,
    /// Place of each point in each piece where it is, 0 to 1, v down
    pub uv: HashMap<(u32, u32), Vec2>,
}

impl Atlas {
    pub fn corners(&self, m: &Mesh, t: usize) -> [Vec2; 3] {
        m.tris[t].map(|i| self.uv[&(self.chart[t], i)])
    }
}

/// Triangles that share an edge.
fn neighbors(m: &Mesh, keep: &[bool]) -> Vec<[u32; 3]> {
    let mut edges: HashMap<(u32, u32), Vec<(u32, u8)>> = HashMap::new();
    for (t, tri) in m.tris.iter().enumerate().filter(|t| keep[t.0]) {
        for k in 0..3 {
            let (a, b) = (tri[k], tri[(k + 1) % 3]);
            edges.entry((a.min(b), a.max(b))).or_default().push((t as u32, k as u8));
        }
    }
    let mut out = vec![[u32::MAX; 3]; m.tris.len()];
    for e in edges.values().filter(|e| e.len() == 2) {
        out[e[0].0 as usize][e[0].1 as usize] = e[1].0;
        out[e[1].0 as usize][e[1].1 as usize] = e[0].0;
    }
    out
}

fn charts(m: &Mesh, keep: &[bool]) -> Vec<u32> {
    let near = neighbors(m, keep);
    let normal: Vec<Vec3> = (0..m.tris.len()).map(|t| m.face(t)).collect();
    let unit: Vec<Vec3> = normal.iter().map(|n| n.normalize_or_zero()).collect();
    let mut order: Vec<usize> = (0..m.tris.len()).filter(|&t| keep[t]).collect();
    order.sort_by(|a, b| normal[*b].length_squared().total_cmp(&normal[*a].length_squared()).then(a.cmp(b)));
    let mut chart = vec![u32::MAX; m.tris.len()];
    let mut sums: Vec<(Vec3, usize)> = Vec::new();
    for seed in order {
        if chart[seed] != u32::MAX {
            continue;
        }
        let id = sums.len() as u32;
        let (mut sum, mut count) = (Vec3::ZERO, 0);
        let mut line = std::collections::VecDeque::from([seed]);
        chart[seed] = id;
        while let Some(t) = line.pop_front() {
            sum += normal[t];
            count += 1;
            for &o in near[t].iter().filter(|&&o| o != u32::MAX) {
                let o = o as usize;
                if chart[o] == u32::MAX && unit[o].dot(sum.normalize_or_zero()) > 0.60 && unit[o].dot(unit[seed]) > 0.45 {
                    chart[o] = id;
                    line.push_back(o);
                }
            }
        }
        sums.push((sum, count));
    }
    // Small pieces go with a neighbor that looks almost the same way
    for _ in 0..3 {
        let mut into: HashMap<u32, (f32, u32)> = HashMap::new();
        for t in (0..m.tris.len()).filter(|&t| keep[t]) {
            let c = chart[t];
            if sums[c as usize].1 > 10 {
                continue;
            }
            for &o in near[t].iter().filter(|&&o| o != u32::MAX) {
                let d = chart[o as usize];
                if d != c && sums[d as usize].1 > sums[c as usize].1 {
                    let along = sums[d as usize].0.normalize_or_zero();
                    let e = into.entry(c).or_insert((1.0, d));
                    let worst = unit[t].dot(along);
                    if e.1 == d { e.0 = e.0.min(worst) } else if worst > e.0 { *e = (worst, d) }
                }
            }
        }
        for t in (0..m.tris.len()).filter(|&t| keep[t]) {
            if let Some(&(_, d)) = into.get(&chart[t]) {
                let c = chart[t] as usize;
                // Every triangle has to be seen from the side of the new piece
                if unit[t].dot(sums[d as usize].0.normalize_or_zero()) > 0.35 && !into.contains_key(&d) {
                    chart[t] = d;
                    sums[c].1 -= 1;
                    sums[d as usize].1 += 1;
                }
            }
        }
    }
    chart
}

/// Unfolds the triangles of `keep`. `dense` is how large each one wants to be; `margin`, the free pixels
/// around each piece for a square of `size`.
pub fn unfold(m: &Mesh, keep: &[bool], dense: &[f32], size: usize, margin: f32) -> Atlas {
    let chart = charts(m, keep);
    let mut lists: HashMap<u32, Vec<usize>> = HashMap::new();
    for t in (0..m.tris.len()).filter(|&t| keep[t]) {
        lists.entry(chart[t]).or_default().push(t);
    }
    struct Flat {
        id: u32,
        points: Vec<(u32, Vec2)>,
        size: Vec2,
    }
    let mut ids: Vec<_> = lists.keys().copied().collect();
    ids.sort_unstable();
    let mut flats: Vec<Flat> = ids
        .into_iter()
        .map(|id| {
            let list = &lists[&id];
            let n = list.iter().map(|&t| m.face(t)).sum::<Vec3>().normalize_or(Vec3::Y);
            let (u, v) = n.any_orthonormal_pair();
            let scale = dense[list[0]];
            let mut seen = std::collections::BTreeSet::new();
            list.iter().for_each(|&t| seen.extend(m.tris[t]));
            let raw: Vec<(u32, Vec2)> = seen.into_iter().map(|i| (i, Vec2::new(m.points[i as usize].dot(u), m.points[i as usize].dot(v)) * scale)).collect();
            // The turn with the smallest box; it stands on its longest side
            let best = (0..30)
                .map(|k| Vec2::from_angle((k as f32 * 3.0).to_radians()))
                .map(|a| {
                    let (lo, hi) = raw.iter().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(a.rotate(p.1)), h.max(a.rotate(p.1))));
                    (a, lo, hi - lo)
                })
                .min_by(|a, b| (a.2.x * a.2.y).total_cmp(&(b.2.x * b.2.y)))
                .unwrap();
            let tall = best.2.y >= best.2.x;
            let points = raw.iter().map(|&(i, p)| { let q = best.0.rotate(p) - best.1; (i, if tall { q } else { Vec2::new(best.2.y - q.y, q.x) }) }).collect();
            Flat { id, points, size: if tall { best.2 } else { Vec2::new(best.2.y, best.2.x) } }
        })
        .collect();
    flats.sort_by(|a, b| b.size.y.total_cmp(&a.size.y).then(a.id.cmp(&b.id)));
    // The largest scale that fits
    let side = size as f32;
    let place = |scale: f32| -> Option<Vec<Vec2>> {
        let mut sky: Vec<(f32, f32, f32)> = vec![(0.0, side, 0.0)]; // from, wide, height
        let mut out = Vec::with_capacity(flats.len());
        for f in &flats {
            let s = f.size * scale + margin * 2.0;
            let mut best: Option<(f32, f32, usize)> = None;
            for i in 0..sky.len() {
                let x = sky[i].0;
                if x + s.x > side {
                    break;
                }
                let (mut top, mut k) = (0.0f32, i);
                while k < sky.len() && sky[k].0 < x + s.x {
                    top = top.max(sky[k].2);
                    k += 1;
                }
                if top + s.y <= side && best.is_none_or(|b| top < b.0) {
                    best = Some((top, x, i));
                }
            }
            let (y, x, i) = best?;
            out.push(Vec2::new(x, y) + margin);
            let end = x + s.x;
            let mut k = i;
            while k < sky.len() && sky[k].0 + sky[k].1 <= end + 1e-3 {
                k += 1;
            }
            if k < sky.len() && sky[k].0 < end {
                let cut = end - sky[k].0;
                sky[k].0 += cut;
                sky[k].1 -= cut;
            }
            sky.splice(i..k, [(x, s.x, y + s.y)]);
        }
        Some(out)
    };
    let (mut lo, mut hi) = (1.0f32, side * 20.0);
    for _ in 0..26 {
        let mid = (lo * hi).sqrt();
        if place(mid).is_some() { lo = mid } else { hi = mid }
    }
    let at = place(lo).unwrap_or_else(|| vec![Vec2::ZERO; flats.len()]);
    let uv = flats.iter().zip(&at).flat_map(|(f, at)| f.points.iter().map(move |(i, p)| ((f.id, *i), (*at + *p * lo) / side))).collect();
    Atlas { chart, uv }
}

/// For each pixel, its triangle (`u32::MAX`: none). Those at the edge of a piece also take it.
pub fn raster(m: &Mesh, atlas: &Atlas, keep: &[bool], size: usize) -> Vec<(u32, Vec2)> {
    let mut out = vec![(u32::MAX, Vec2::ZERO); size * size];
    let mut full = vec![false; size * size];
    for t in (0..m.tris.len()).filter(|&t| keep[t]) {
        let [a, b, c] = atlas.corners(m, t).map(|p| p * size as f32 - 0.5);
        let area = (b - a).perp_dot(c - a);
        if area.abs() < 1e-9 {
            continue;
        }
        let lo = (a.min(b).min(c) - 1.0).max(Vec2::ZERO).as_uvec2();
        let hi = (a.max(b).max(c) + 2.0).min(Vec2::splat(size as f32)).as_uvec2();
        let slack = -0.9 / area.abs().sqrt().max(1.0);
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let p = Vec2::new(x as f32, y as f32);
                let (v, w) = ((p - a).perp_dot(c - a) / area, (b - a).perp_dot(p - a) / area);
                let u = 1.0 - v - w;
                let i = y as usize * size + x as usize;
                let inside = u >= 0.0 && v >= 0.0 && w >= 0.0;
                if inside || (!full[i] && out[i].0 == u32::MAX && u >= slack && v >= slack && w >= slack) {
                    out[i] = (t as u32, Vec2::new(v, w));
                    full[i] |= inside;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::{field::Field, mesher};

    #[test]
    fn pieces_do_not_lie_over_each_other() {
        let f = Field::new(&serde_json::from_str(r#"{"op":"join","k":0.1,"of":[{"op":"ball","at":[0,0,0],"r":0.5},{"op":"limb","a":[0,0,0],"b":[1,0,0],"ra":0.2,"rb":0.1}]}"#).unwrap(), &Default::default()).unwrap();
        let m = mesher::fewer(&mesher::mesh(&f, 0.05, false, 2.0), 800, 1.0);
        let keep = vec![true; m.tris.len()];
        let a = unfold(&m, &keep, &vec![1.0; m.tris.len()], 512, 3.0);
        // The sum of the areas is that of the pixels that are taken
        let area: f32 = (0..m.tris.len()).map(|t| { let [a, b, c] = a.corners(&m, t); (b - a).perp_dot(c - a).abs() * 0.5 }).sum();
        let mut hits = vec![0u8; 512 * 512];
        for t in 0..m.tris.len() {
            let [p, q, r] = a.corners(&m, t).map(|p| p * 512.0 - 0.5);
            let k = (q - p).perp_dot(r - p);
            for y in 0..512 {
                for x in 0..512 {
                    let s = Vec2::new(x as f32, y as f32);
                    let (v, w) = ((s - p).perp_dot(r - p) / k, (q - p).perp_dot(s - p) / k);
                    if v > 0.001 && w > 0.001 && v + w < 0.999 {
                        hits[y * 512 + x] += 1;
                    }
                }
            }
        }
        assert!(area > 0.33, "only {area} of the square is used");
        assert!(hits.iter().filter(|h| **h > 1).count() < 30);
        assert!(a.uv.values().all(|p| p.min_element() >= 0.0 && p.max_element() <= 1.0));
    }
}
