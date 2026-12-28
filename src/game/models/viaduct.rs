//! The two highways of BIG CITY, on viaducts over the streets: where their roadway is and how high,
//! and their models. Under them the road at ground level goes on, with its crossings and lights.
//! `l` is the distance across from the middle of a highway and `u` the coordinate along it. Each one
//! has a ramp on its +l side that climbs toward -u, and the one to the beach ends on the ground.

use glam::{Vec2, Vec3};

use super::bigcity::{BLOCK, HALF, HIGHWAY, RING};
use wiel_engine::math::Aabb;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Height of the roadway over the streets, and over the other highway.
pub const DECK: f32 = 6.6;
const OVER: f32 = 6.4;
/// Half width of the deck, its thickness, and its walls.
pub const WIDE: f32 = 8.0;
const THICK: f32 = 1.1;
const RAIL: Vec2 = Vec2::new(0.3, 0.95);
/// Middle of the slow lane and of the fast one.
pub const LANES: [f32; 2] = [5.6, 2.4];
/// Side ramp: where it leaves the ground, the meters it climbs, those beside the deck, and its edge.
pub const FOOT: f32 = 162.0;
const CLIMB: f32 = 100.0;
const MERGE: f32 = 26.0;
const EDGE: f32 = 13.4;
/// Where the one to the beach starts to go down, and where it gets to the ground.
const DOWN: f32 = 866.0;
pub const END: f32 = 922.0;
/// Under this height there are no walls, and nothing to bump into.
const LIP: f32 = 0.4;
/// Up to here a ramp is solid down to the ground: nobody fits under it.
const FILLED: f32 = 3.7;
/// Piers of a block, from its middle, and their size.
const PIER: f32 = 14.9;
const COLUMN: Vec2 = Vec2::new(1.2, 2.4);
/// Middle of the side ramp, and its piers.
const RAMP_MIDDLE: f32 = FOOT - (CLIMB + MERGE) * 0.5;
const RAMP_PIERS: [f32; 3] = [48.0, 72.0, 94.0];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// Along Z, down to the beach.
    Beach,
    /// Along X, over the other one.
    Country,
}

pub const LINES: [Line; 2] = [Line::Beach, Line::Country];

fn street(n: i32) -> f32 {
    n as f32 * BLOCK - HALF
}

/// From 0 to 1 at a steady slope, with both ends rounded.
fn ease(t: f32) -> f32 {
    const ROUND: f32 = 0.15;
    let t = t.clamp(0.0, 1.0);
    let k = 1.0 / (1.0 - ROUND);
    if t < ROUND {
        k * t * t / (2.0 * ROUND)
    } else if t > 1.0 - ROUND {
        1.0 - k * (1.0 - t) * (1.0 - t) / (2.0 * ROUND)
    } else {
        k * (t - ROUND * 0.5)
    }
}

/// Height of a side ramp.
fn climb(u: f32) -> Option<f32> {
    (FOOT - CLIMB - MERGE..=FOOT).contains(&u).then(|| DECK * ease((FOOT - u) / CLIMB))
}

/// Outer edge of a side ramp: it narrows until it is part of the deck.
fn edge(u: f32) -> f32 {
    let t = ((u - (FOOT - CLIMB - MERGE)) / 14.0).clamp(0.0, 1.0);
    WIDE + (EDGE - WIDE) * t
}

/// Where one goes from the ramp to the deck and back: there is no wall between them.
fn open(u: f32) -> bool {
    (FOOT - CLIMB - MERGE..FOOT - CLIMB).contains(&u)
}

/// Place on a highway: across, along and whether it is on the ramp instead of the deck.
#[derive(Copy, Clone, Debug)]
pub struct Place {
    pub line: Line,
    pub l: f32,
    pub u: f32,
    pub y: f32,
    pub ramp: bool,
}

impl Line {
    /// Across and along.
    pub fn local(self, p: Vec2) -> Vec2 {
        match self {
            Line::Beach => Vec2::new(p.x - street(HIGHWAY.0), p.y),
            Line::Country => Vec2::new(street(HIGHWAY.1) - p.y, p.x),
        }
    }

    pub fn world(self, l: f32, u: f32) -> Vec2 {
        match self {
            Line::Beach => Vec2::new(street(HIGHWAY.0) + l, u),
            Line::Country => Vec2::new(u, street(HIGHWAY.1) - l),
        }
    }

    /// Turn of its models.
    pub fn yaw(self) -> f32 {
        if self == Line::Beach { 0.0 } else { std::f32::consts::FRAC_PI_2 }
    }

    /// Height of the deck.
    pub fn level(self, u: f32) -> Option<f32> {
        let far = HALF + RING as f32 * BLOCK;
        match self {
            Line::Beach => (-far..=END).contains(&u).then(|| DECK * (1.0 - ease((u - DOWN) / (END - DOWN)))),
            Line::Country => (-far..=far).contains(&u).then(|| DECK + OVER * (1.0 - ease(((u - street(HIGHWAY.0)).abs() - 16.0) / 96.0))),
        }
    }

    /// The roadway that holds something at `p` whose lowest point is at `feet`. It may be up to `sunk`
    /// meters under it.
    fn at(self, p: Vec2, feet: f32, sunk: f32) -> Option<Place> {
        let q = self.local(p);
        let (l, u) = (q.x, q.y);
        let holds = |y: &f32| feet > *y - sunk;
        // Whoever has just gone through a wall is still on its side of it.
        let slack = |y: f32| if y > 1.0 { 1.0 } else { 0.0 };
        let ramp = climb(u).filter(holds).filter(|y| l > WIDE && l <= edge(u) + slack(*y)).map(|y| Place { line: self, l, u, y, ramp: true });
        let deck = || self.level(u).filter(holds).filter(|y| l.abs() <= WIDE + slack(*y)).map(|y| Place { line: self, l, u, y, ramp: false });
        ramp.or_else(deck)
    }
}

/// The roadway under something: see `Line::at`. Where one goes over the other, the one on top.
pub fn at(p: Vec2, feet: f32, sunk: f32) -> Option<Place> {
    LINES.into_iter().filter_map(|k| k.at(p, feet, sunk)).max_by(|a, b| a.y.total_cmp(&b.y))
}

impl Place {
    /// `p`, a circle on this roadway, kept between its walls.
    pub fn keep(&self, radius: f32) -> Vec2 {
        if self.y < LIP {
            return self.line.world(self.l, self.u);
        }
        let inner = WIDE - RAIL.x - radius;
        let ramp = |low: f32| (low, (edge(self.u) - RAIL.x - radius).max(inner));
        let (low, high) = if open(self.u) && climb(self.u).is_some() { ramp(-inner) } else if self.ramp { ramp(WIDE + RAIL.x * 0.5 + radius) } else { (-inner, inner) };
        self.line.world(self.l.clamp(low, high.max(low)), self.u)
    }

    /// Where to walk to get from here to `to`, or to the ground when `to` is not on the same one.
    pub fn toward(&self, to: Option<Place>) -> Vec2 {
        const LANE: f32 = (WIDE + EDGE) * 0.5;
        let to = to.filter(|t| t.line == self.line);
        let mouth = FOOT - CLIMB - MERGE * 0.4;
        let (l, u) = match to {
            Some(t) if t.ramp == self.ramp || open(self.u) => (t.l, t.u),
            Some(_) => (if self.ramp { WIDE - 1.0 } else { LANE }, mouth),
            None if self.ramp || open(self.u) => (LANE, FOOT + 2.0),
            // The closest way down
            None if self.line == Line::Beach && END - self.u < (self.u - FOOT).abs() + CLIMB => (self.l, END + 2.0),
            None => (LANE.min(WIDE + 0.5), mouth),
        };
        self.line.world(l, u)
    }

    /// Where somebody on the ground starts to climb.
    pub fn way_up(&self, from: Vec2) -> Vec2 {
        let side = self.line.world((WIDE + EDGE) * 0.5, FOOT + 1.0);
        let end = self.line.world(0.0, END + 1.0);
        if self.line == Line::Beach && end.distance(from) + (END - self.u).abs() < side.distance(from) + (FOOT - self.u).abs() { end } else { side }
    }

    /// A few steps up from the foot of a ramp.
    pub fn start(&self, foot: Vec2) -> Vec2 {
        let q = self.line.local(foot);
        self.line.world(q.x, q.y - 6.0)
    }

    /// Far enough up to be somewhere else than the street.
    pub fn aloft(&self) -> bool {
        self.y > 0.03
    }
}

/// Distance to the deck, the walls or a ramp, along a ray.
pub fn trace(origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
    const PART: f32 = 8.0;
    let mut best: Option<f32> = None;
    for line in LINES {
        let turn = |p: Vec3, q: Vec2| Vec3::new(q.x, p.y, q.y);
        let o = turn(origin, line.local(Vec2::new(origin.x, origin.z)));
        let e = origin + dir * range;
        let e = turn(e, line.local(Vec2::new(e.x, e.z)));
        if o.x.min(e.x) > EDGE || o.x.max(e.x) < -WIDE || o.y.min(e.y) > DECK + OVER + RAIL.y {
            continue;
        }
        let d = (e - o) / range;
        let (first, last) = ((o.z.min(e.z) / PART).floor() as i32, (o.z.max(e.z) / PART).floor() as i32);
        for k in first..=last {
            let (a, b) = (k as f32 * PART, (k + 1) as f32 * PART);
            // A box that leans with the roadway: straight again once the slope is taken out of the ray
            let mut hit = |y: (f32, f32), x: [f32; 2], h: [f32; 2]| {
                let slope = (y.1 - y.0) / PART;
                // Down to the ground where it is solid
                let h = if h[0] < 0.0 && y.0.min(y.1) < FILLED { [-FILLED, h[1]] } else { h };
                let (o, d) = (Vec3::new(o.x, o.y - y.0 - slope * (o.z - a), o.z), Vec3::new(d.x, d.y - slope * d.z, d.z));
                let part = Aabb { min: Vec3::new(x[0], h[0], a), max: Vec3::new(x[1], h[1], b) };
                if let Some(t) = part.enter_ray(o, d).filter(|&t| t < best.unwrap_or(range)) {
                    best = Some(t);
                }
            };
            let wall = |x: f32| [x - RAIL.x, x];
            if let (Some(y), Some(z)) = (line.level(a), line.level(b)) {
                hit((y, z), [-WIDE, WIDE], [-THICK, 0.0]);
                hit((y, z), wall(-WIDE + RAIL.x), [0.0, RAIL.y]);
                if !open((a + b) * 0.5) {
                    hit((y, z), wall(WIDE), [0.0, RAIL.y]);
                }
            }
            if let (Some(y), Some(z)) = (climb(a), climb(b)) {
                let x = edge(a).min(edge(b));
                hit((y, z), [WIDE, x], [-THICK, 0.0]);
                hit((y, z), wall(x), [0.0, RAIL.y]);
            }
        }
    }
    best
}

/// Solid boxes under the stretch of a highway from `from` to `to`, and whether they stop bullets: its
/// piers, and the ramps where nobody fits under them. The box of a ramp is as high as its upper end,
/// so it is only for who walks into it: `trace` knows its shape.
pub fn solids(line: Line, from: f32, to: f32, mut f: impl FnMut(Aabb, bool)) {
    const STEP: f32 = 0.5;
    let mut put = |l: [f32; 2], u: [f32; 2], top: f32, stops: bool| {
        let (a, b) = (line.world(l[0], u[0]), line.world(l[1], u[1]));
        f(Aabb { min: Vec3::new(a.x.min(b.x), 0.0, a.y.min(b.y)), max: Vec3::new(a.x.max(b.x), top, a.y.max(b.y)) }, stops);
    };
    let mut pier = |l: f32, u: f32, y: Option<f32>| {
        if let Some(y) = y.filter(|y| *y >= FILLED) {
            put([l - COLUMN.x * 0.5, l + COLUMN.x * 0.5], [u - COLUMN.y * 0.5, u + COLUMN.y * 0.5], y - THICK, true);
        }
    };
    let middle = (from + to) * 0.5;
    for u in [middle - PIER, middle + PIER] {
        pier(0.0, u, line.level(u));
    }
    for u in RAMP_PIERS.into_iter().filter(|u| (from..to).contains(u)) {
        pier((WIDE + EDGE) * 0.5, u, climb(u));
    }
    // Where the roadway is low, in one piece
    let low = |level: &dyn Fn(f32) -> Option<f32>| {
        let steps = (0..=((to - from) / STEP) as i32).map(|k| from + k as f32 * STEP);
        let mut within = steps.filter(|u| level(*u).is_some_and(|y| (LIP..FILLED).contains(&y)));
        let first = within.next()?;
        Some([first, within.last()?])
    };
    if let Some(u) = low(&|u| line.level(u)) {
        put([-WIDE, WIDE], u, FILLED, false);
    }
    if let Some(u) = low(&climb) {
        put([WIDE, EDGE], u, FILLED, false);
    }
}

// ---------------------------------------------------------------------------------- models

/// Each model runs along +Z, with the origin on the ground at the middle of its stretch.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// A level block.
    Span,
    /// The same, open toward the side ramp.
    Join,
    /// Two blocks that climb over the other highway.
    Rise,
    /// The last block, down to the ground.
    Foot,
    Ramp,
}

impl Part {
    pub const fn size(self) -> Vec3 {
        match self {
            Part::Span | Part::Join | Part::Foot => Vec3::new(WIDE * 2.0, DECK + RAIL.y, BLOCK),
            Part::Rise => Vec3::new(WIDE * 2.0, DECK + OVER + RAIL.y, BLOCK * 2.0),
            Part::Ramp => Vec3::new(EDGE * 2.0, DECK + RAIL.y, CLIMB + MERGE),
        }
    }
}

/// What stands on the block of a highway whose middle is at `u`: model, place along it, and whether it is turned around.
pub fn parts(line: Line, u: f32) -> [Option<(Part, f32, bool)>; 2] {
    let n = ((u + HALF) / BLOCK).floor() as i32;
    let joint = (u - BLOCK * 0.5..u + BLOCK * 0.5).contains(&(FOOT - CLIMB));
    match line {
        _ if joint => [Some((Part::Join, u, false)), Some((Part::Ramp, RAMP_MIDDLE, false))],
        Line::Beach if u > DOWN => [Some((Part::Foot, u, false)), None],
        Line::Country if n == HIGHWAY.0 - 2 => [Some((Part::Rise, u + BLOCK * 0.5, false)), None],
        Line::Country if n == HIGHWAY.0 => [Some((Part::Rise, u + BLOCK * 0.5, true)), None],
        Line::Country if n == HIGHWAY.0 - 1 || n == HIGHWAY.0 + 1 => [None, None],
        _ => [Some((Part::Span, u, false)), None],
    }
}

const ASPHALT: Rgb = [0.070, 0.070, 0.072];
const CONCRETE: Rgb = [0.25, 0.245, 0.23];
const WHITE: Rgb = [0.46, 0.46, 0.43];
const YELLOW: Rgb = [0.52, 0.38, 0.06];

/// A roadway from edge to edge, by its height and its two edges along `u`.
struct Strip<'a> {
    level: &'a dyn Fn(f32) -> f32,
    left: &'a dyn Fn(f32) -> f32,
    right: &'a dyn Fn(f32) -> f32,
    /// Walls at the left and at the right.
    rails: &'a dyn Fn(f32) -> [bool; 2],
}

/// Puts a strip between `u[0]` and `u[1]`, seen from `middle`.
fn lay(b: &mut MeshBuilder, s: &Strip, u: [f32; 2], middle: f32, step: f32, far: bool) {
    let n = ((u[1] - u[0]) / step).ceil() as i32;
    for k in 0..n {
        let at = |k: i32| u[0] + (u[1] - u[0]) * k as f32 / n as f32;
        let (a, c) = (at(k), at(k + 1));
        let (ya, yc) = ((s.level)(a), (s.level)(c));
        // A stripe between two points of the section: across and up from the roadway
        let stripe = |b: &mut MeshBuilder, p: (f32, f32), q: (f32, f32), color: Rgb, n: Vec3| {
            // `p.0` and `q.0`: meters from the left edge, or from the right one if negative
            let x = |v: f32, u: f32| if v.is_sign_negative() { (s.right)(u) + v } else { (s.left)(u) + v };
            let y = |h: f32, y: f32| if h == f32::NEG_INFINITY { 0.0 } else { y + h };
            b.quad([v3(x(p.0, a), y(p.1, ya), a - middle), v3(x(p.0, c), y(p.1, yc), c - middle), v3(x(q.0, c), y(q.1, yc), c - middle), v3(x(q.0, a), y(q.1, ya), a - middle)], color, n);
        };
        let tone = if far { 1.0 } else { 0.86 + 0.28 * hash2(k, (middle * 0.1) as i32) };
        b.mat(MAT_CONCRETE);
        stripe(b, (0.0, 0.0), (-0.0, 0.0), mul_rgb(ASPHALT, tone), Vec3::Y);
        let side = mul_rgb(CONCRETE, 0.9);
        if ya.min(yc) < FILLED {
            stripe(b, (0.0, 0.0), (0.0, f32::NEG_INFINITY), side, Vec3::NEG_X);
            stripe(b, (-0.0, 0.0), (-0.0, f32::NEG_INFINITY), side, Vec3::X);
            if ya.max(yc) >= FILLED {
                // Where it stops being solid
                let (u, y) = if ya > yc { (a, ya) } else { (c, yc) };
                let (l, r) = ((s.left)(u), (s.right)(u));
                let n = if ya > yc { Vec3::NEG_Z } else { Vec3::Z };
                b.quad([v3(l, 0.0, u - middle), v3(r, 0.0, u - middle), v3(r, y - 0.4, u - middle), v3(l, y - 0.4, u - middle)], side, n);
            }
        } else {
            stripe(b, (0.0, 0.0), (0.0, -0.4), side, Vec3::NEG_X);
            stripe(b, (-0.0, 0.0), (-0.0, -0.4), side, Vec3::X);
            stripe(b, (0.0, -0.4), (1.6, -THICK), mul_rgb(CONCRETE, 0.62), Vec3::new(-0.5, -1.0, 0.0));
            stripe(b, (-0.0, -0.4), (-1.6, -THICK), mul_rgb(CONCRETE, 0.62), Vec3::new(0.5, -1.0, 0.0));
            stripe(b, (1.6, -THICK), (-1.6, -THICK), mul_rgb(CONCRETE, 0.50), Vec3::NEG_Y);
        }
        let [left, right] = (s.rails)((a + c) * 0.5);
        if ya.max(yc) < LIP {
            continue;
        }
        let w = RAIL.x;
        for (on, v, out) in [(left, 0.0f32, Vec3::NEG_X), (right, -0.0, Vec3::X)] {
            if on {
                let inner = if v.is_sign_negative() { -w } else { w };
                stripe(b, (v, 0.0), (v, RAIL.y), CONCRETE, out);
                stripe(b, (inner, 0.0), (inner, RAIL.y), CONCRETE, -out);
                stripe(b, (v, RAIL.y), (inner, RAIL.y), mul_rgb(CONCRETE, 1.15), Vec3::Y);
            }
        }
    }
}

/// Line painted along a roadway, `x` meters across, from `u[0]` to `u[1]`.
fn paint(b: &mut MeshBuilder, level: &dyn Fn(f32) -> f32, x: &dyn Fn(f32) -> f32, u: [f32; 2], middle: f32, dashes: bool, step: f32, c: Rgb) {
    let n = ((u[1] - u[0]) / step).round() as i32;
    for k in (0..n).filter(|k| !dashes || k % 3 == 0) {
        let (a, e) = (u[0] + k as f32 * step, u[0] + (k + 1) as f32 * step);
        let at = |x: f32, u: f32| v3(x, level(u) + 0.02, u - middle);
        b.quad([at(x(a) - 0.08, a), at(x(e) - 0.08, e), at(x(e) + 0.08, e), at(x(a) + 0.08, a)], c, Vec3::Y);
    }
}

/// Pier under a roadway at height `y`, with the beam that carries it.
fn pier(b: &mut MeshBuilder, l: f32, z: f32, y: f32, half: f32) {
    let top = y - THICK;
    b.bx(v3(l, (top - 0.9) * 0.5, z), v3(COLUMN.x, top - 0.9, COLUMN.y), mul_rgb(CONCRETE, 0.85));
    b.bx(v3(l, top - 0.45, z), v3(half * 2.0, 0.92, COLUMN.y * 0.8), mul_rgb(CONCRETE, 0.95));
}

/// `far`: 0 for the model itself, 1 and 2 for the simple versions.
pub fn build(part: Part, far: u8) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let plain = far > 0;
    let steps = |flat: bool| match (flat, far) {
        (true, 0) => 8.0,
        (true, _) => 32.0,
        (false, 0) => 4.0,
        (false, 1) => 8.0,
        (false, _) => 16.0,
    };
    if part == Part::Ramp {
        let level = |u: f32| climb(u).unwrap_or(0.0);
        let u = [FOOT - CLIMB - MERGE, FOOT];
        // Close to the deck, the wall of the deck is enough
        let strip = Strip { level: &level, left: &|_| WIDE, right: &edge, rails: &|u| [level(u) < DECK - 1.0, true] };
        lay(&mut b, &strip, u, RAMP_MIDDLE, 2.0 * if plain { 4.0 } else { 1.0 }, plain);
        for u in RAMP_PIERS {
            pier(&mut b, (WIDE + EDGE) * 0.5, u - RAMP_MIDDLE, level(u), 1.6);
        }
        if !plain {
            paint(&mut b, &level, &|u| edge(u) - 0.55, u, RAMP_MIDDLE, false, 2.0, WHITE);
            paint(&mut b, &level, &|_| WIDE + 0.45, [FOOT - CLIMB, FOOT], RAMP_MIDDLE, false, 2.0, WHITE);
        }
        return b.finish_raw();
    }
    let (line, middle, half) = match part {
        Part::Rise => (Line::Country, street(HIGHWAY.0) - BLOCK, BLOCK),
        Part::Foot => (Line::Beach, street(29) + BLOCK * 0.5, BLOCK * 0.5),
        Part::Join => (Line::Beach, street(16) + BLOCK * 0.5, BLOCK * 0.5),
        _ => (Line::Beach, street(10) + BLOCK * 0.5, BLOCK * 0.5),
    };
    let u = [middle - half, if part == Part::Foot { END } else { middle + half }];
    let level = |u: f32| line.level(u).unwrap_or(0.0);
    let flat = matches!(part, Part::Span | Part::Join);
    // The way out starts and ends at 2 m; from far away nobody sees the difference
    let step = if part == Part::Join { if far > 1 { 4.0 } else { 2.0 } } else { steps(flat) };
    let strip = Strip { level: &level, left: &|_| -WIDE, right: &|_| WIDE, rails: &|u| [true, part != Part::Join || !open(u)] };
    lay(&mut b, &strip, u, middle, step, plain);
    let blocks = if part == Part::Rise { vec![middle - BLOCK * 0.5, middle + BLOCK * 0.5] } else { vec![middle] };
    for m in blocks {
        for u in [m - PIER, m + PIER] {
            if level(u) >= FILLED {
                pier(&mut b, 0.0, u - middle, level(u), 6.0);
            }
        }
    }
    if !plain {
        for s in [-1.0f32, 1.0] {
            paint(&mut b, &level, &|_| s * 0.16, u, middle, false, 4.0, YELLOW);
            paint(&mut b, &level, &|_| s * 4.0, u, middle, true, 4.0, WHITE);
            paint(&mut b, &level, &|_| s * 7.35, u, middle, part == Part::Join && s > 0.0, 4.0, WHITE);
        }
    }
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_roadway_has_no_steps_and_leaves_room_under_it() {
        for line in LINES {
            let mut u = -HALF;
            while let Some(y) = line.level(u + 0.5).filter(|_| u < HALF) {
                assert!((y - line.level(u).unwrap()).abs() < 0.09, "{line:?} at {u}");
                u += 0.5;
            }
        }
        for k in 0..252 {
            let u = FOOT - k as f32 * 0.5;
            assert!((climb(u).unwrap() - climb((u - 0.5).max(FOOT - CLIMB - MERGE)).unwrap()).abs() < 0.05);
        }
        assert_eq!((Line::Beach.level(END), climb(FOOT)), (Some(0.0), Some(0.0)));
        // The other one goes under it, with its walls and its tallest trucks
        let under = Line::Beach.level(street(HIGHWAY.1)).unwrap();
        for s in [-WIDE, 0.0, WIDE] {
            assert!(Line::Country.level(street(HIGHWAY.0) + s).unwrap() - THICK - under > 5.0);
        }
    }

    /// What is drawn covers all the roadway that carries somebody, once.
    #[test]
    fn every_stretch_has_its_model() {
        for line in LINES {
            let mut ramps = 0;
            let mut covered = 0.0;
            for n in 0..if line == Line::Beach { 30 } else { 31 } {
                for (part, at, _) in parts(line, street(n) + BLOCK * 0.5).into_iter().flatten() {
                    if part == Part::Ramp {
                        ramps += 1;
                        assert_eq!((at - part.size().z * 0.5, at + part.size().z * 0.5), (FOOT - CLIMB - MERGE, FOOT));
                    } else {
                        assert_eq!(at - part.size().z * 0.5, -HALF + covered, "{line:?} {part:?}");
                        covered += part.size().z;
                        let opens = open(FOOT - CLIMB - 1.0) && (at - FOOT + CLIMB).abs() < BLOCK * 0.5;
                        assert_eq!(part == Part::Join, opens);
                    }
                }
            }
            assert_eq!(ramps, 1, "{line:?}");
            assert_eq!(covered, if line == Line::Beach { 30.0 } else { 31.0 } * BLOCK);
        }
    }

    #[test]
    fn whoever_is_on_a_highway_stays_between_its_walls() {
        for line in LINES {
            for (l, u, most) in [(7.9, 300.0, 7.3), (-9.0, 300.0, 7.3), (12.0, 55.0, 13.0), (13.5, 90.0, 13.0)] {
                let y = if l > WIDE { climb(u) } else { line.level(u) }.unwrap();
                let p = at(line.world(l, u), y, 0.7).unwrap();
                assert!(line.local(p.keep(0.4)).x.abs() <= most, "{line:?} {l} {u}");
            }
            // And whoever walks under it is on the street
            assert!(at(line.world(3.0, 300.0), 0.0, 0.7).is_none());
        }
    }

    #[test]
    fn a_shot_stops_at_the_deck_from_both_sides() {
        let p = Line::Beach.world(3.0, 300.0);
        let up = trace(Vec3::new(p.x, 1.0, p.y), Vec3::Y, 50.0).unwrap();
        assert!((up - (DECK - THICK - 1.0)).abs() < 1e-3, "{up}");
        let down = trace(Vec3::new(p.x, DECK + 2.0, p.y), Vec3::NEG_Y, 50.0).unwrap();
        assert!((down - 2.0).abs() < 1e-3, "{down}");
        let across = trace(Vec3::new(p.x - 30.0, 1.5, p.y), Vec3::X, 60.0);
        assert!(across.is_none(), "{across:?}");
    }
}
