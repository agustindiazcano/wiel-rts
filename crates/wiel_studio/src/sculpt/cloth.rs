//! Cloth: a garment starts a little larger than the body, falls on it, and its folds come from there.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use super::bvh::Bvh;
use super::expr::{noise, slots, Program};
use super::field::Field;
use super::mesher;
use super::parallel;
use super::shapes::Mesh;

pub struct Garment {
    pub cloth: Field,
    pub body: Field,
    /// How held each point is, 0 to 1
    pub pin: Program,
    /// Where there is no cloth
    pub open: Program,
    /// How much longer it is than the body, on each axis
    pub slack: [Program; 3],
    pub cell: f32,
    pub steps: usize,
    pub bend: f32,
    /// How far it may go out of its first shape
    pub out: f32,
}

fn ask(f: &Program, p: Vec3) -> f32 {
    f.run(&mut slots(p, Vec3::ZERO, p))
}

/// Lets it fall. The result has a point each half `cell`.
pub fn drape(g: &Garment) -> Mesh {
    let (points, quads) = mesher::quads(&g.cloth, g.cell, false, 2.2);
    let quads: Vec<[u32; 4]> = quads.into_iter().filter(|q| ask(&g.open, q.iter().map(|&i| points[i as usize]).sum::<Vec3>() / 4.0) < 0.5).collect();
    let mut net = Mesh { points, tris: Vec::new() };

    // Threads, their diagonals, and points two threads away, which keep the cloth from folding on itself
    let mut threads = BTreeSet::new();
    let mut across: HashMap<(u32, u32), Vec<u32>> = HashMap::new();
    let mut links: Vec<(u32, u32, f32)> = Vec::new();
    for q in &quads {
        for k in 0..4 {
            let (a, b) = (q[k], q[(k + 1) % 4]);
            let e = (a.min(b), a.max(b));
            threads.insert(e);
            across.entry(e).or_default().push(q[(k + 2) % 4]);
        }
        links.extend([(q[0], q[2], 0.35), (q[1], q[3], 0.35)]);
    }
    links.extend(threads.iter().map(|&(a, b)| (a, b, 1.0)));
    let mut far: Vec<_> = across.into_values().filter(|o| o.len() == 2 && o[0] != o[1]).map(|o| (o[0], o[1], g.bend)).collect();
    far.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    links.extend(far);

    let n = net.points.len();
    let free: Vec<f32> = net.points.iter().map(|&p| 1.0 - ask(&g.pin, p).clamp(0.0, 1.0)).collect();
    let long: Vec<f32> = links
        .iter()
        .map(|&(a, b, _)| {
            let (p, q) = (net.points[a as usize], net.points[b as usize]);
            let mid = (p + q) * 0.5;
            ((q - p) * (Vec3::ONE + Vec3::from(g.slack.each_ref().map(|s| ask(s, mid))))).length()
        })
        .collect();
    let mut count = vec![1e-3f32; n];
    for &(a, b, k) in &links {
        count[a as usize] += k;
        count[b as usize] += k;
    }
    // Uneven from the start, so that it does not fold like an accordion
    let mut v: Vec<Vec3> = parallel(n, |i| {
        let p = net.points[i];
        p + g.body.normal(p, 0.004) * ((noise(p * 26.0, 2) * 0.0035 + 0.001) * free[i])
    });
    let mut last = v.clone();
    let mut push = vec![Vec3::ZERO; n];
    for step in 0..g.steps {
        for i in 0..n {
            let now = v[i];
            v[i] = now + ((now - last[i]) * 0.96 - Vec3::Y * 4e-6) * free[i];
            last[i] = now;
        }
        push.fill(Vec3::ZERO);
        for (&(a, b, k), &l) in links.iter().zip(&long) {
            let d = v[b as usize] - v[a as usize];
            let now = d.length().max(1e-6);
            let m = d * ((now - l) / now * 0.5 * k);
            push[a as usize] += m;
            push[b as usize] -= m;
        }
        for i in 0..n {
            v[i] += push[i] / count[i] * (1.7 * free[i]);
        }
        if step % 2 == 0 || step + 4 > g.steps {
            let moved = parallel(n, |i| {
                if free[i] <= 0.0 {
                    return None;
                }
                let mut p = v[i];
                let deep = g.body.at(p) - 0.003;
                if deep < 0.0 {
                    p -= g.body.normal(p, 0.002) * deep;
                }
                let wide = g.cloth.at(p) - g.out;
                if wide > 0.0 {
                    p -= g.cloth.normal(p, 0.002) * (wide * 0.5);
                }
                (p != v[i]).then_some((p, deep < 0.0))
            });
            for (i, m) in moved.into_iter().enumerate() {
                if let Some((p, touch)) = m {
                    v[i] = p;
                    if touch {
                        last[i] = p - (p - last[i]) * 0.3; // it rubs
                    }
                }
            }
        }
    }
    net.points = v;
    for q in &quads {
        let d = |a: usize, b: usize| net.points[q[a] as usize].distance_squared(net.points[q[b] as usize]);
        if d(0, 2) <= d(1, 3) {
            net.tris.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
        } else {
            net.tris.extend([[q[0], q[1], q[3]], [q[1], q[2], q[3]]]);
        }
    }
    // Four triangles from each one, and round again
    split(&net.packed().smoothed(0.5, 2)).smoothed(0.5, 2)
}

/// Cuts every edge at its middle.
fn split(m: &Mesh) -> Mesh {
    let mut out = Mesh { points: m.points.clone(), tris: Vec::with_capacity(m.tris.len() * 4) };
    let mut middle: HashMap<(u32, u32), u32> = HashMap::new();
    for t in &m.tris {
        let c = [0, 1, 2].map(|k| {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *middle.entry((a.min(b), a.max(b))).or_insert_with(|| {
                out.points.push((m.points[a as usize] + m.points[b as usize]) * 0.5);
                out.points.len() as u32 - 1
            })
        });
        out.tris.extend([[t[0], c[0], c[2]], [t[1], c[1], c[0]], [t[2], c[2], c[1]], c]);
    }
    out
}

/// The open edges of a garment are folded inside, so that nobody sees the back of the cloth.
pub fn hemmed(m: &Mesh, wide: f32) -> Mesh {
    let normals = m.normals();
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for t in &m.tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            *edges.entry((a, b)).or_default() += 1;
        }
    }
    let mut open: Vec<(u32, u32)> = edges.keys().copied().filter(|(a, b)| !edges.contains_key(&(*b, *a))).collect();
    open.sort_unstable();
    let mut out = m.clone();
    let mut inner: HashMap<u32, u32> = HashMap::new();
    for (a, b) in open {
        let [c, d] = [a, b].map(|i| {
            *inner.entry(i).or_insert_with(|| {
                out.points.push(m.points[i as usize] - normals[i as usize] * wide);
                out.points.len() as u32 - 1
            })
        });
        out.tris.extend([[b, a, c], [b, c, d]]);
    }
    out
}

/// A dense mesh to take points, normals and the shade of its folds from.
pub struct Fine {
    pub tree: Bvh,
    /// 1 where the surface is even, less at the bottom of the folds
    pub depth: Vec<f32>,
}

impl Fine {
    /// `fold` is how deep a fold is, in meters, `strength` how much darker its bottom is.
    pub fn new(m: &Mesh, fold: f32, strength: f32, soft: usize) -> Self {
        let tree = Bvh::new(m);
        let even = m.smoothed(1.0, soft);
        let depth = m.points.iter().zip(&even.points).zip(&tree.normals).map(|((p, s), n)| (1.0 + ((*p - *s).dot(*n) / fold).clamp(-1.0, 0.35) * strength).clamp(0.2, 1.3)).collect();
        Self { tree, depth }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sculpt::expr::{Curves, Scope};

    #[test]
    fn a_loose_sleeve_folds_but_does_not_enter_the_arm() {
        let field = |r: f32| Field::new(&serde_json::from_str(&format!(r#"{{"op":"limb","a":[-0.3,1,0],"b":[0.3,1,0],"ra":{r},"rb":{r}}}"#)).unwrap(), &Default::default()).unwrap();
        let say = |t: &str| Program::parse(t, &Curves::new(), &mut Scope::default()).unwrap();
        let g = Garment { cloth: field(0.07), body: field(0.05), pin: say("abs(x) > 0.27"), open: say("abs(x) > 0.29"), slack: [say("0.2"), say("0.05"), say("0.05")], cell: 0.014, steps: 120, bend: 0.1, out: 0.012 };
        let m = drape(&g);
        let arm = field(0.05);
        let d: Vec<f32> = m.points.iter().filter(|p| p.x.abs() < 0.22).map(|p| arm.at(*p)).collect();
        assert!(d.iter().all(|d| *d > -0.002), "{:?}", d.iter().fold(9.0f32, |a, b| a.min(*b)));
        let (lo, hi) = d.iter().fold((9.0f32, 0.0f32), |(a, b), d| (a.min(*d), b.max(*d)));
        assert!(hi - lo > 0.012, "it has no folds: {lo} to {hi}");
        let hem = hemmed(&m, 0.01);
        assert!(hem.tris.len() > m.tris.len());
    }
}
