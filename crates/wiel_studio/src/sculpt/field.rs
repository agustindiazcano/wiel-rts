//! Shapes as distance fields: a function that says how far a point is from a surface, negative inside.
//! They are written in JSON (`{"op": "limb", ...}`), and joined softly like clay or cut like metal.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;

use super::bvh::Bvh;
use super::expr::{self, Curves, Program, Scope};

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
pub enum Radii {
    One(f32),
    Three([f32; 3]),
}

impl Radii {
    pub fn vec(self) -> Vec3 {
        match self {
            Radii::One(r) => Vec3::splat(r),
            Radii::Three(r) => r.into(),
        }
    }
}

fn ones() -> [f32; 3] {
    [1.0; 3]
}

fn one() -> f32 {
    1.0
}

/// A shape, as it is written. Angles are degrees around x, y and z, in that order.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Shape {
    /// Ellipsoid
    Ball { at: [f32; 3], r: Radii },
    /// Capsule with a radius at each end; `flat` stretches it on each axis.
    Limb { a: [f32; 3], b: [f32; 3], ra: f32, rb: f32, #[serde(default = "ones")] flat: [f32; 3] },
    /// Box given by half its size, with round edges.
    Brick { at: [f32; 3], half: [f32; 3], #[serde(default)] round: f32, #[serde(default)] turn: [f32; 3] },
    /// Cylinder
    Rod { a: [f32; 3], b: [f32; 3], r: f32, #[serde(default)] round: f32 },
    /// A flat outline with thickness: `side` is (z, y) along x, `front` (x, y) along z, `top` (x, z) along y.
    Slab { outline: Vec<[f32; 2]>, view: View, from: f32, to: f32, #[serde(default)] round: f32 },
    /// A smooth thread through points.
    Thread { points: Vec<[f32; 3]>, r: f32 },
    /// A formula; `level` turns its value into a distance.
    Formula { expr: String, #[serde(default)] level: bool },
    /// A closed mesh of a file (`.obj`, triangles).
    Mesh { file: String, #[serde(default = "one")] scale: f32, #[serde(default)] at: [f32; 3] },
    /// Soft union
    Join { of: Vec<Shape>, #[serde(default)] k: f32 },
    /// Takes `tools` away from a shape
    Carve { of: Box<Shape>, tools: Vec<Shape>, #[serde(default)] k: f32 },
    /// What several shapes share
    Meet { of: Vec<Shape>, #[serde(default)] k: f32 },
    Grow { of: Box<Shape>, by: f32 },
    /// Its skin, `thick` meters to the inside
    Shell { of: Box<Shape>, thick: f32 },
    /// The same on both sides of x = 0
    Both { of: Box<Shape> },
    Place { of: Box<Shape>, #[serde(default)] at: [f32; 3], #[serde(default)] turn: [f32; 3], #[serde(default = "one")] scale: f32, #[serde(default)] matrix: Option<[f32; 16]> },
    /// Raises the surface by a formula, in meters
    Relief { of: Box<Shape>, expr: String },
    /// Asked once at the points of a grid between two corners, and smoothed between them: for soft shapes
    /// that cost a lot and are used many times
    Cached { of: Box<Shape>, cell: f32, lo: [f32; 3], hi: [f32; 3] },
    /// A shape of `fields`
    Use { name: String },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Side,
    /// Seen from the right side: x grows towards the eye
    Right,
    Front,
    Back,
    Top,
}

impl View {
    /// The two axes of the drawing and the one that comes to the eye.
    pub fn axes(self) -> [Vec3; 3] {
        match self {
            View::Side => [Vec3::Z, Vec3::Y, Vec3::X],
            View::Right => [Vec3::Z, Vec3::Y, Vec3::NEG_X],
            View::Front => [Vec3::X, Vec3::Y, Vec3::Z],
            View::Back => [Vec3::X, Vec3::Y, Vec3::NEG_Z],
            View::Top => [Vec3::X, Vec3::Z, Vec3::Y],
        }
    }
}

enum Node {
    Ball(Vec3, Vec3),
    Limb { a: Vec3, d: Vec3, ra: f32, rb: f32, flat: Vec3, small: f32 },
    Brick { at: Vec3, half: Vec3, round: f32, turn: Option<Mat3> },
    Rod { a: Vec3, dir: Vec3, long: f32, r: f32, round: f32 },
    Slab { line: Vec<Vec2>, axes: [Vec3; 3], mid: f32, half: f32, round: f32 },
    Thread(Vec<Vec3>, f32),
    Formula(Program, bool),
    Mesh(Arc<Bvh>),
    Join(Vec<Field>, f32),
    Carve(Box<Field>, Vec<Field>, f32),
    Meet(Vec<Field>, f32),
    Grow(Box<Field>, f32),
    Shell(Box<Field>, f32),
    Both(Box<Field>),
    Place(Box<Field>, Mat4, f32),
    Relief(Box<Field>, Program),
    Cached(Grid),
    Use(Arc<Field>),
}

struct Grid {
    lo: Vec3,
    cell: f32,
    n: [usize; 3],
    d: Vec<f32>,
}

impl Grid {
    fn new(f: &Field, cell: f32, lo: Vec3, hi: Vec3) -> Self {
        let n = ((hi - lo) / cell).ceil().as_uvec3() + 1;
        let n = [n.x as usize, n.y as usize, n.z as usize];
        let d = super::parallel(n[0] * n[1] * n[2], |i| f.at(lo + Vec3::new((i / (n[1] * n[2])) as f32, (i / n[2] % n[1]) as f32, (i % n[2]) as f32) * cell));
        Self { lo, cell, n, d }
    }

    /// Cubic between the points: its slope is smooth too
    fn at(&self, p: Vec3) -> f32 {
        let last = Vec3::new(self.n[0] as f32 - 1.001, self.n[1] as f32 - 1.001, self.n[2] as f32 - 1.001);
        let q = (p - self.lo) / self.cell;
        let k = q.clamp(Vec3::ZERO, last);
        let far = (q - k).length() * self.cell;
        let (i, t) = (k.floor(), k - k.floor());
        let w = [t.x, t.y, t.z].map(|t| {
            let (t2, t3) = (t * t, t * t * t);
            [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1.0, -1.5 * t3 + 2.0 * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2]
        });
        let at = |a: usize, k: usize| (i[a] as i32 + k as i32 - 1).clamp(0, self.n[a] as i32 - 1) as usize;
        let mut sum = 0.0;
        for x in 0..4 {
            for y in 0..4 {
                let row = (at(0, x) * self.n[1] + at(1, y)) * self.n[2];
                let line: f32 = (0..4).map(|z| self.d[row + at(2, z)] * w[2][z]).sum();
                sum += line * w[0][x] * w[1][y];
            }
        }
        sum + far
    }
}

/// A shape that is ready to be asked.
pub struct Field(Node);

/// Everything that a shape may name.
#[derive(Default)]
pub struct Library {
    pub curves: Curves,
    pub fields: HashMap<String, Arc<Field>>,
    pub folder: std::path::PathBuf,
}

/// Joint of two distances, soft along `k` meters.
fn soft(a: f32, b: f32, k: f32) -> f32 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

pub fn turned(turn: [f32; 3]) -> Mat3 {
    Mat3::from_euler(EulerRot::XYZ, turn[0].to_radians(), turn[1].to_radians(), turn[2].to_radians())
}

/// Smooth line through points (Catmull-Rom).
pub fn curved(points: &[Vec3], steps: usize) -> Vec<Vec3> {
    let n = points.len();
    let mut out = Vec::with_capacity(n * steps);
    for i in 0..n.saturating_sub(1) {
        let [a, b, c, d] = [i.saturating_sub(1), i, i + 1, (i + 2).min(n - 1)].map(|k| points[k]);
        for k in 0..steps {
            let t = k as f32 / steps as f32;
            out.push(0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t));
        }
    }
    out.extend(points.last());
    out
}

impl Field {
    pub fn new(shape: &Shape, lib: &Library) -> Result<Self, String> {
        let v = |a: &[f32; 3]| Vec3::from(*a);
        let sub = |s: &Shape| Field::new(s, lib);
        let boxed = |s: &Shape| Field::new(s, lib).map(Box::new);
        let many = |s: &[Shape]| s.iter().map(sub).collect::<Result<Vec<_>, _>>();
        let program = |e: &str| Program::parse(e, &lib.curves, &mut Scope::default());
        Ok(Field(match shape {
            Shape::Ball { at, r } => Node::Ball(v(at), r.vec()),
            Shape::Limb { a, b, ra, rb, flat } => {
                let s = v(flat);
                Node::Limb { a: v(a) / s, d: v(b) / s - v(a) / s, ra: *ra, rb: *rb, flat: s, small: s.min_element() }
            }
            Shape::Brick { at, half, round, turn } => Node::Brick { at: v(at), half: v(half) - *round, round: *round, turn: (*turn != [0.0; 3]).then(|| turned(*turn).transpose()) },
            Shape::Rod { a, b, r, round } => Node::Rod { a: v(a), dir: (v(b) - v(a)).normalize_or(Vec3::Y), long: v(a).distance(v(b)), r: *r, round: *round },
            Shape::Slab { outline, view, from, to, round } => {
                let axes = view.axes();
                // Distances are measured along the positive side of the axis
                Node::Slab { line: outline.iter().map(|p| Vec2::from(*p)).collect(), axes: [axes[0], axes[1], axes[2].abs()], mid: (from + to) * 0.5, half: (to - from).abs() * 0.5, round: *round }
            }
            Shape::Thread { points, r } => Node::Thread(curved(&points.iter().map(v).collect::<Vec<_>>(), 5), *r),
            Shape::Formula { expr, level } => Node::Formula(program(expr)?, *level),
            Shape::Mesh { file, scale, at } => {
                let mesh = super::shapes::read_obj(&lib.folder.join(file), *scale, v(at))?;
                Node::Mesh(Arc::new(Bvh::new(&mesh)))
            }
            Shape::Join { of, k } => Node::Join(many(of)?, *k),
            Shape::Carve { of, tools, k } => Node::Carve(boxed(of)?, many(tools)?, *k),
            Shape::Meet { of, k } => Node::Meet(many(of)?, *k),
            Shape::Grow { of, by } => Node::Grow(boxed(of)?, *by),
            Shape::Shell { of, thick } => Node::Shell(boxed(of)?, *thick),
            Shape::Both { of } => Node::Both(boxed(of)?),
            Shape::Place { of, at, turn, scale, matrix } => {
                let m = matrix.map_or_else(|| Mat4::from_scale_rotation_translation(Vec3::splat(*scale), Quat::from_mat3(&turned(*turn)), v(at)), |m| Mat4::from_cols_array(&m));
                Node::Place(boxed(of)?, m.inverse(), m.x_axis.truncate().length())
            }
            Shape::Relief { of, expr } => Node::Relief(boxed(of)?, program(expr)?),
            Shape::Cached { of, cell, lo, hi } => Node::Cached(Grid::new(&sub(of)?, *cell, v(lo), v(hi))),
            Shape::Use { name } => Node::Use(lib.fields.get(name).cloned().ok_or(format!("there is no field `{name}` before it"))?),
        }))
    }

    pub fn at(&self, p: Vec3) -> f32 {
        match &self.0 {
            Node::Ball(at, r) => {
                let q = (p - *at) / *r;
                let k = q.length();
                if k < 1e-5 { -r.min_element() } else { k * (k - 1.0) / (q / *r).length() }
            }
            Node::Limb { a, d, ra, rb, flat, small } => {
                let q = p / *flat - *a;
                let k = (q.dot(*d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                ((q - *d * k).length() - (ra + (rb - ra) * k)) * small
            }
            Node::Brick { at, half, round, turn } => {
                let q = p - *at;
                let q = turn.map_or(q, |m| m * q).abs() - *half;
                q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
            }
            Node::Rod { a, dir, long, r, round } => {
                let q = p - *a;
                let along = q.dot(*dir);
                let d = Vec2::new((q - *dir * along).length() - r + round, (along - long * 0.5).abs() - long * 0.5 + round);
                d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - round
            }
            Node::Slab { line, axes, mid, half, round } => {
                let q = Vec2::new(p.dot(axes[0]), p.dot(axes[1]));
                let d = Vec2::new(outline(line, q) + round, (p.dot(axes[2]) - mid).abs() - half + round);
                d.max(Vec2::ZERO).length() + d.max_element().min(0.0) - round
            }
            Node::Thread(points, r) => points.windows(2).fold(f32::MAX, |m, w| m.min(segment(p, w[0], w[1]))).sqrt() - r,
            Node::Formula(f, level) => {
                let ask = |q: Vec3| f.run(&mut expr::slots(q, Vec3::ZERO, q));
                if *level {
                    let g = tetra(&ask, p, 0.002);
                    ask(p) / g.length().max(0.2)
                } else {
                    ask(p)
                }
            }
            Node::Mesh(b) => b.distance(p),
            Node::Join(of, k) => of.iter().fold(f32::MAX, |d, s| if d == f32::MAX { s.at(p) } else { soft(d, s.at(p), *k) }),
            Node::Carve(of, tools, k) => tools.iter().fold(of.at(p), |d, t| -soft(-d, t.at(p), *k)),
            Node::Meet(of, k) => -of.iter().fold(f32::MAX, |d, s| if d == f32::MAX { -s.at(p) } else { soft(d, -s.at(p), *k) }),
            Node::Grow(of, by) => of.at(p) - by,
            Node::Shell(of, thick) => {
                let d = of.at(p);
                d.max(-d - thick)
            }
            Node::Both(of) => of.at(Vec3::new(p.x.abs(), p.y, p.z)),
            Node::Place(of, inv, scale) => of.at(inv.transform_point3(p)) * scale,
            Node::Relief(of, f) => {
                let d = of.at(p);
                // Only what is close to the surface needs its relief
                if d.abs() > 0.06 { d } else { d - f.run(&mut expr::slots(p, Vec3::ZERO, p)) }
            }
            Node::Cached(g) => g.at(p),
            Node::Use(f) => f.at(p),
        }
    }

    /// The way out of the shape, one meter long.
    pub fn normal(&self, p: Vec3, e: f32) -> Vec3 {
        tetra(&|q| self.at(q), p, e).normalize_or(Vec3::Y)
    }
}

/// Slope of a function, from four points around.
pub fn tetra(f: &impl Fn(Vec3) -> f32, p: Vec3, e: f32) -> Vec3 {
    const K: [Vec3; 4] = [Vec3::new(1.0, -1.0, -1.0), Vec3::new(-1.0, -1.0, 1.0), Vec3::new(-1.0, 1.0, -1.0), Vec3::ONE];
    K.iter().map(|k| *k * f(p + *k * e)).sum::<Vec3>() / (4.0 * e)
}

fn segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let (d, q) = (b - a, p - a);
    (q - d * (q.dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)).length_squared()
}

/// Distance to a closed outline, negative inside.
pub fn outline(line: &[Vec2], p: Vec2) -> f32 {
    let (mut near, mut inside) = (f32::MAX, false);
    let mut a = line[line.len() - 1];
    for &b in line {
        let (d, q) = (b - a, p - a);
        near = near.min((q - d * (q.dot(d) / d.length_squared().max(1e-12)).clamp(0.0, 1.0)).length_squared());
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        a = b;
    }
    if inside { -near.sqrt() } else { near.sqrt() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(json: &str) -> Field {
        Field::new(&serde_json::from_str(json).unwrap(), &Library::default()).unwrap()
    }

    #[test]
    fn distances_are_those_of_the_shapes() {
        let near = |json: &str, p: [f32; 3], d: f32| {
            let got = field(json).at(p.into());
            assert!((got - d).abs() < 2e-3, "{json} at {p:?}: {got}, not {d}");
        };
        near(r#"{"op":"ball","at":[0,0,0],"r":1}"#, [2.0, 0.0, 0.0], 1.0);
        near(r#"{"op":"brick","at":[0,0,0],"half":[1,1,1],"round":0.1}"#, [3.0, 0.0, 0.0], 2.0);
        near(r#"{"op":"limb","a":[0,0,0],"b":[0,2,0],"ra":0.5,"rb":0.5}"#, [1.5, 1.0, 0.0], 1.0);
        near(r#"{"op":"rod","a":[0,0,0],"b":[0,2,0],"r":1}"#, [0.0, 3.0, 0.0], 1.0);
        near(r#"{"op":"slab","outline":[[0,0],[2,0],[2,2],[0,2]],"view":"side","from":-1,"to":1}"#, [0.0, 1.0, 3.0], 1.0);
        near(r#"{"op":"formula","expr":"5*(x-1)","level":true}"#, [3.0, 0.0, 0.0], 2.0);
        near(r#"{"op":"carve","of":{"op":"ball","at":[0,0,0],"r":1},"tools":[{"op":"ball","at":[0,0,0],"r":0.5}]}"#, [0.0, 0.0, 0.1], 0.4);
        near(r#"{"op":"place","of":{"op":"ball","at":[0,0,0],"r":1},"at":[5,0,0],"scale":2}"#, [8.0, 0.0, 0.0], 1.0);
        near(r#"{"op":"both","of":{"op":"ball","at":[2,0,0],"r":1}}"#, [-4.0, 0.0, 0.0], 1.0);
    }

    #[test]
    fn a_grid_says_the_same_as_its_shape() {
        let ball = r#"{"op":"ball","at":[0,0.1,0],"r":0.5}"#;
        let (a, b) = (field(ball), field(&format!(r#"{{"op":"cached","of":{ball},"cell":0.04,"lo":[-0.7,-0.7,-0.7],"hi":[0.7,0.8,0.7]}}"#)));
        for i in 0..200 {
            let (s, c) = (i as f32 * 2.4).sin_cos();
            let p = Vec3::new(s * 0.5, c * 0.3, (s * 7.0).cos() * 0.4);
            if p.distance(Vec3::Y * 0.1) > 0.2 {
                assert!((a.at(p) - b.at(p)).abs() < 5e-4 && a.normal(p, 0.002).dot(b.normal(p, 0.002)) > 0.9995, "{p}");
            }
        }
        assert!(b.at(Vec3::X * 3.0) > 2.0);
    }

    #[test]
    fn a_soft_joint_is_larger_than_its_parts() {
        let two = |k: f32| field(&format!(r#"{{"op":"join","k":{k},"of":[{{"op":"ball","at":[-0.5,0,0],"r":0.6}},{{"op":"ball","at":[0.5,0,0],"r":0.6}}]}}"#)).at(Vec3::new(0.0, 0.4, 0.0));
        assert!(two(0.3) < two(0.0));
    }

    #[test]
    fn a_name_has_to_exist() {
        assert!(Field::new(&Shape::Use { name: "nobody".into() }, &Library::default()).is_err());
    }
}
