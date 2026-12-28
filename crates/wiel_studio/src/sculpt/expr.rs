//! Small formulas written as text, for shapes and paint: `a = hypot(x, z); step(0.1, 0.2, a) * noise(40, 2)`.
//!
//! They read the point (`x y z`), its normal (`nx ny nz`) and the point in the axes of its own part
//! (`lx ly lz`), and in a look with a field, the distance to it (`d`). A name given with `=` can be used after it. A comparison is worth 1 or 0.

use std::collections::HashMap;

use glam::Vec3;

use super::font;

pub const SLOTS: usize = 72;
const FIXED: [&str; 10] = ["x", "y", "z", "nx", "ny", "nz", "lx", "ly", "lz", "d"];
/// Where the distance to the field of a look is
pub const DISTANCE: usize = 9;

/// Smooth functions through points, by name.
pub type Curves = HashMap<String, Curve>;

/// It does not go over its points (monotone cubic).
#[derive(Clone, Debug)]
pub struct Curve {
    x: Vec<f32>,
    y: Vec<f32>,
    m: Vec<f32>,
}

impl Curve {
    pub fn new(knots: &[[f32; 2]]) -> Self {
        let mut k = knots.to_vec();
        k.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let (x, y): (Vec<f32>, Vec<f32>) = k.iter().map(|p| (p[0], p[1])).unzip();
        let d: Vec<f32> = (1..x.len()).map(|i| (y[i] - y[i - 1]) / (x[i] - x[i - 1]).max(1e-6)).collect();
        let mut m = vec![d.first().copied().unwrap_or(0.0)];
        m.extend(d.windows(2).map(|w| if w[0] * w[1] <= 0.0 { 0.0 } else { 2.0 * w[0] * w[1] / (w[0] + w[1]) }));
        m.push(d.last().copied().unwrap_or(0.0));
        Self { x, y, m }
    }

    pub fn at(&self, v: f32) -> f32 {
        let n = self.x.len();
        if n < 2 {
            return self.y.first().copied().unwrap_or(0.0);
        }
        let v = v.clamp(self.x[0], self.x[n - 1]);
        let i = self.x.partition_point(|&k| k <= v).clamp(1, n - 1) - 1;
        let h = self.x[i + 1] - self.x[i];
        let t = (v - self.x[i]) / h.max(1e-6);
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * self.y[i] + (t3 - 2.0 * t2 + t) * h * self.m[i] + (3.0 * t2 - 2.0 * t3) * self.y[i + 1] + (t3 - t2) * h * self.m[i + 1]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Pow,
    Less,
    More,
    And,
    Or,
}

#[derive(Clone, Copy, Debug)]
enum Call {
    Abs,
    Min,
    Max,
    Sin,
    Cos,
    Atan2,
    Sqrt,
    Floor,
    Fract,
    Sign,
    Exp,
    Step,
    Clamp,
    Mix,
    Hypot,
    Line,
    Every,
    Noise,
    NoiseAt,
    Star,
    If,
    Not,
}

#[derive(Clone, Debug)]
enum Node {
    Num(f32),
    Var(usize),
    Bin(Op, Box<(Node, Node)>),
    Call(Call, Vec<Node>),
    Curve(Curve, Box<Node>),
    /// u, v, tall: 1 inside the letters
    Text(Vec<[glam::Vec2; 2]>, f32, Vec<Node>),
}

/// One or more formulas; the last one is the result.
#[derive(Clone, Debug)]
pub struct Program {
    lets: Vec<(usize, Node)>,
    out: Node,
}

/// Names known by a formula. `Look`s share theirs among their layers.
#[derive(Clone, Default)]
pub struct Scope {
    names: Vec<String>,
}

impl Scope {
    fn slot(&self, name: &str) -> Option<usize> {
        FIXED.iter().position(|n| *n == name).or_else(|| self.names.iter().rposition(|n| n == name).map(|i| i + FIXED.len()))
    }

    fn add(&mut self, name: &str) -> Result<usize, String> {
        if let Some(i) = self.names.iter().position(|n| n == name) {
            return Ok(i + FIXED.len());
        }
        self.names.push(name.to_string());
        let i = self.names.len() - 1 + FIXED.len();
        if i >= SLOTS { Err(format!("too many names, `{name}` does not fit")) } else { Ok(i) }
    }
}

pub type Slots = [f32; SLOTS];

pub fn slots(p: Vec3, n: Vec3, l: Vec3) -> Slots {
    let mut s = [0.0; SLOTS];
    s[..3].copy_from_slice(&p.to_array());
    s[3..6].copy_from_slice(&n.to_array());
    s[6..9].copy_from_slice(&l.to_array());
    s
}

impl Program {
    pub fn parse(text: &str, curves: &Curves, scope: &mut Scope) -> Result<Self, String> {
        let mut lets = Vec::new();
        let mut out = Node::Num(0.0);
        for part in text.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (name, body) = match part.split_once('=') {
                Some((n, b)) if n.trim().chars().all(|c| c.is_alphanumeric() || c == '_') => (Some(n.trim()), b),
                _ => (None, part),
            };
            let mut p = Parser { text: body.as_bytes(), at: 0, curves, scope };
            let node = p.or().map_err(|e| format!("{e} in `{part}`"))?;
            p.space();
            if p.at < p.text.len() {
                return Err(format!("`{}` was not expected in `{part}`", &body[p.at..]));
            }
            match name {
                Some(n) => lets.push((scope.add(n)?, node)),
                None => out = node,
            }
        }
        Ok(Self { lets, out })
    }

    pub fn run(&self, s: &mut Slots) -> f32 {
        for (i, n) in &self.lets {
            s[*i] = n.eval(s);
        }
        self.out.eval(s)
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn truth(b: bool) -> f32 {
    if b { 1.0 } else { 0.0 }
}

/// 1 inside a star of five points.
fn star(u: f32, v: f32, size: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let (r, a) = (u.hypot(v), u.atan2(v));
    let fifth = TAU / 5.0;
    let k = ((a / fifth + 0.5).rem_euclid(1.0) - 0.5).abs() * fifth;
    let (valley, wide) = (size * 0.42, PI / 5.0);
    truth(r < size * valley * wide.sin() / (valley * (wide - k).sin() + size * k.sin()))
}

impl Node {
    fn eval(&self, s: &Slots) -> f32 {
        match self {
            Node::Num(v) => *v,
            Node::Var(i) => s[*i],
            Node::Bin(op, ab) => {
                let a = ab.0.eval(s);
                match op {
                    // The right side is not needed when the left one decides
                    Op::Mul | Op::And if a == 0.0 => return 0.0,
                    Op::Or if a != 0.0 => return a,
                    _ => {}
                }
                let b = ab.1.eval(s);
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul | Op::And => a * b,
                    Op::Div => a / b,
                    Op::Mod => a.rem_euclid(b),
                    // A whole power of a negative number exists; the others are 0
                    Op::Pow => if b.fract() == 0.0 { a.powi(b as i32) } else { a.max(0.0).powf(b) },
                    Op::Less => truth(a < b),
                    Op::More => truth(a > b),
                    Op::Or => b,
                }
            }
            Node::Curve(c, x) => c.at(x.eval(s)),
            Node::Text(strokes, half, a) => {
                let tall = a[2].eval(s);
                let p = glam::Vec2::new(a[0].eval(s), a[1].eval(s)) / tall;
                let near = strokes.iter().map(|[a, b]| {
                    let d = *b - *a;
                    let k = ((p - *a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
                    (p - *a - d * k).length()
                });
                let d = near.fold(9.0, f32::min) - half;
                (0.5 - d * tall / 0.0006).clamp(0.0, 1.0)
            }
            Node::Call(c, a) => {
                let v = |i: usize| a[i].eval(s);
                match c {
                    Call::Abs => v(0).abs(),
                    Call::Min => (1..a.len()).fold(v(0), |m, i| m.min(v(i))),
                    Call::Max => (1..a.len()).fold(v(0), |m, i| m.max(v(i))),
                    Call::Sin => v(0).sin(),
                    Call::Cos => v(0).cos(),
                    Call::Atan2 => v(0).atan2(v(1)),
                    Call::Sqrt => v(0).max(0.0).sqrt(),
                    Call::Floor => v(0).floor(),
                    Call::Fract => v(0).rem_euclid(1.0),
                    Call::Sign => if v(0) < 0.0 { -1.0 } else { 1.0 },
                    Call::Exp => v(0).exp(),
                    Call::Step => smooth(v(0), v(1), v(2)),
                    Call::Clamp => v(0).clamp(v(1), v(2)),
                    Call::Mix => {
                        let k = v(2);
                        v(0) * (1.0 - k) + v(1) * k
                    }
                    Call::Hypot => v(0).hypot(v(1)),
                    Call::Line => (1.5 - v(0).abs() / v(1)).clamp(0.0, 1.0),
                    Call::Every => {
                        let p = v(1);
                        ((v(0) / p).rem_euclid(1.0) - 0.5).abs() * p
                    }
                    Call::Noise => noise(Vec3::new(s[0], s[1], s[2]) * v(0), v(1) as u32),
                    Call::NoiseAt => noise(Vec3::new(v(0), v(1), v(2)) * v(3), v(4) as u32),
                    Call::Star => star(v(0), v(1), v(2)),
                    Call::If => if v(0) != 0.0 { v(1) } else { v(2) },
                    Call::Not => truth(v(0) == 0.0),
                }
            }
        }
    }
}

/// A random number, -1 to 1, that belongs to a point of a grid.
fn random(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ (z as u32).wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xFF_FFFF) as f32 / 8_388_608.0 - 1.0
}

/// Value noise, about -1 to 1.
pub fn noise(mut q: Vec3, octaves: u32) -> f32 {
    let (mut out, mut gain) = (0.0, 0.6);
    for _ in 0..octaves.max(1) {
        let f = q.floor();
        let (i, t) = (f.as_ivec3(), q - f);
        let t = t * t * (Vec3::splat(3.0) - 2.0 * t);
        let mut v = 0.0;
        for c in 0..8 {
            let o = [c & 1, (c >> 1) & 1, (c >> 2) & 1];
            let w = (0..3).map(|k| if o[k] == 1 { t[k] } else { 1.0 - t[k] }).product::<f32>();
            v += w * random(i.x + o[0], i.y + o[1], i.z + o[2]);
        }
        out += v * gain;
        gain *= 0.5;
        q = q * 2.03 + 11.7;
    }
    out
}

struct Parser<'a> {
    text: &'a [u8],
    at: usize,
    curves: &'a Curves,
    scope: &'a Scope,
}

impl Parser<'_> {
    fn space(&mut self) {
        while self.text.get(self.at).is_some_and(|c| c.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    fn take(&mut self, s: &str) -> bool {
        self.space();
        let hit = self.text[self.at..].starts_with(s.as_bytes());
        if hit {
            self.at += s.len();
        }
        hit
    }

    fn chain(&mut self, ops: &[(&str, Op)], next: fn(&mut Self) -> Result<Node, String>) -> Result<Node, String> {
        let mut a = next(self)?;
        'more: loop {
            for (s, op) in ops {
                if self.take(s) {
                    a = Node::Bin(*op, Box::new((a, next(self)?)));
                    continue 'more;
                }
            }
            return Ok(a);
        }
    }

    fn or(&mut self) -> Result<Node, String> {
        self.chain(&[("|", Op::Or)], Self::and)
    }

    fn and(&mut self) -> Result<Node, String> {
        self.chain(&[("&", Op::And)], Self::compare)
    }

    fn compare(&mut self) -> Result<Node, String> {
        self.chain(&[("<", Op::Less), (">", Op::More)], Self::sum)
    }

    fn sum(&mut self) -> Result<Node, String> {
        self.chain(&[("+", Op::Add), ("-", Op::Sub)], Self::product)
    }

    fn product(&mut self) -> Result<Node, String> {
        self.chain(&[("*", Op::Mul), ("/", Op::Div), ("%", Op::Mod)], Self::power)
    }

    fn power(&mut self) -> Result<Node, String> {
        if self.take("-") {
            return Ok(Node::Bin(Op::Mul, Box::new((Node::Num(-1.0), self.power()?))));
        }
        if self.take("!") {
            return Ok(Node::Call(Call::Not, vec![self.power()?]));
        }
        let a = self.atom()?;
        Ok(if self.take("^") { Node::Bin(Op::Pow, Box::new((a, self.power()?))) } else { a })
    }

    fn word(&mut self, ok: fn(u8) -> bool) -> String {
        let from = self.at;
        while self.text.get(self.at).is_some_and(|c| ok(*c)) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.text[from..self.at]).into_owned()
    }

    fn atom(&mut self) -> Result<Node, String> {
        if self.take("(") {
            let a = self.or()?;
            return if self.take(")") { Ok(a) } else { Err("a `)` is missing".into()) };
        }
        self.space();
        let c = *self.text.get(self.at).ok_or("it ends too soon")?;
        if c.is_ascii_digit() || c == b'.' {
            let mut w = self.word(|c| c.is_ascii_digit() || c == b'.');
            if self.text.get(self.at) == Some(&b'e') {
                self.at += 1;
                w.push('e');
                if self.text.get(self.at) == Some(&b'-') {
                    self.at += 1;
                    w.push('-');
                }
                w += &self.word(|c| c.is_ascii_digit());
            }
            return w.parse().map(Node::Num).map_err(|_| format!("`{w}` is not a number"));
        }
        let name = self.word(|c| c.is_ascii_alphanumeric() || c == b'_');
        if name.is_empty() {
            return Err(format!("`{}` was not expected", c as char));
        }
        if !self.take("(") {
            return self.scope.slot(&name).map(Node::Var).ok_or(format!("nobody knows `{name}`"));
        }
        let mut words = None;
        if name == "text" && self.take("\"") {
            words = Some(self.word(|c| c != b'"'));
            self.at += 1;
            self.take(",");
        }
        let mut args = Vec::new();
        while !self.take(")") {
            args.push(self.or()?);
            if !self.take(",") && self.text.get(self.at) != Some(&b')') {
                return Err(format!("a `)` is missing after `{name}`"));
            }
        }
        if let Some(w) = words {
            return if args.len() == 3 { Ok(Node::Text(font::strokes(&w), font::WEIGHT * 0.5, args)) } else { Err("text needs u, v and tall".into()) };
        }
        if let Some(c) = self.curves.get(&name) {
            return Ok(Node::Curve(c.clone(), Box::new(args.pop().ok_or(format!("`{name}` needs a value"))?)));
        }
        let (call, n) = match name.as_str() {
            "abs" => (Call::Abs, 1),
            "min" => (Call::Min, args.len().max(2)),
            "max" => (Call::Max, args.len().max(2)),
            "sin" => (Call::Sin, 1),
            "cos" => (Call::Cos, 1),
            "atan2" => (Call::Atan2, 2),
            "sqrt" => (Call::Sqrt, 1),
            "floor" => (Call::Floor, 1),
            "fract" => (Call::Fract, 1),
            "sign" => (Call::Sign, 1),
            "exp" => (Call::Exp, 1),
            "step" => (Call::Step, 3),
            "clamp" => (Call::Clamp, 3),
            "mix" => (Call::Mix, 3),
            "hypot" => (Call::Hypot, 2),
            "line" => (Call::Line, 2),
            "every" => (Call::Every, 2),
            "noise" => (Call::Noise, 2),
            "noise_at" => (Call::NoiseAt, 5),
            "star" => (Call::Star, 3),
            "if" => (Call::If, 3),
            _ => return Err(format!("nobody knows `{name}()`")),
        };
        if args.len() == n { Ok(Node::Call(call, args)) } else { Err(format!("`{name}` takes {n} values, not {}", args.len())) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(text: &str) -> f32 {
        let curves = Curves::from([("ramp".to_string(), Curve::new(&[[0.0, 1.0], [2.0, 5.0]]))]);
        Program::parse(text, &curves, &mut Scope::default()).unwrap().run(&mut slots(Vec3::new(1.0, 2.0, 3.0), Vec3::Y, Vec3::ZERO))
    }

    #[test]
    fn powers_of_negative_numbers() {
        let run = |t: &str| Program::parse(t, &Curves::new(), &mut Scope::default()).unwrap().run(&mut slots(Vec3::new(-2.0, 0.0, 0.0), Vec3::Y, Vec3::ZERO));
        assert_eq!(run("x^2"), 4.0);
        assert_eq!(run("x^3"), -8.0);
        assert_eq!(run("x^0.5"), 0.0);
        assert_eq!(run("0 - (x + 1)^2"), -1.0);
    }

    #[test]
    fn formulas_follow_the_usual_order() {
        assert_eq!(run("1 + 2 * 3 - 4 / 2"), 5.0);
        assert_eq!(run("-x + (y - z) * 2"), -3.0);
        assert_eq!(run("-2 ^ 2"), -4.0);
        assert_eq!(run("a = x + 1; b = a * a; b - 1"), 3.0);
        assert_eq!(run("(x < 2) & (y > 5) | (z > 2)"), 1.0);
        assert_eq!(run("if(!(x > 5), 1.5e1, 2)"), 15.0);
        assert!((run("ramp(1)") - 3.0).abs() < 1e-5);
        assert_eq!(run("min(4, 3, 9)"), 3.0);
    }

    #[test]
    fn mistakes_are_told() {
        let parse = |t: &str| Program::parse(t, &Curves::new(), &mut Scope::default());
        for bad in ["1 +", "foo", "foo(1)", "min(1)", "(1", "1 2", "sin(1, 2)"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn letters_are_inside_and_the_rest_is_not() {
        assert!(run("text(\"I\", 0, 0, 0.1)") > 0.9);
        assert_eq!(run("text(\"I\", 0.09, 0, 0.1)"), 0.0);
    }
}
