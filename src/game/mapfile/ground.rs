//! Changes that an agent makes to the ground. Each one keeps how much it moved every node and what
//! texture was under it, so it can be taken back later without touching what the author sculpted
//! before or after.
use std::fmt::Write;

use glam::{Vec2, Vec3};
use wiel_engine::mesh::builder::fbm3;

use super::schema::{Entity, Op};
use crate::game::custom::Ground;
use crate::game::models::custom::{Area, Land, DEEPEST, HIGHEST};

/// Heights are kept in steps of the saved files, so that putting and taking them back loses nothing.
const UNIT: f32 = (HIGHEST - DEEPEST) / 65535.0;
const NONE: u8 = u8::MAX;
/// Usual meters of slope at the edge.
const FEATHER: f32 = 4.0;

/// What one change did, node by node, in the order of `Land::alter`.
#[derive(Clone, PartialEq, Debug)]
pub struct Cells {
    pub area: Area,
    lift: Vec<i32>,
    /// Texture that it puts, or `NONE`.
    over: Vec<u8>,
    under: Vec<u8>,
}

/// `points` with a soft bend through each one, in stretches of a couple of meters (Catmull-Rom).
pub fn bent(points: &[[f32; 2]], closed: bool) -> Vec<[f32; 2]> {
    let n = points.len();
    if n < 3 {
        return points.to_vec();
    }
    let at = |k: isize| Vec2::from(if closed { points[k.rem_euclid(n as isize) as usize] } else { points[k.clamp(0, n as isize - 1) as usize] });
    let mut out = Vec::new();
    for k in 0..if closed { n } else { n - 1 } as isize {
        let (a, b, c, d) = (at(k - 1), at(k), at(k + 1), at(k + 2));
        let steps = (b.distance(c) / 2.0).ceil().clamp(1.0, 40.0) as usize;
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            let p = b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t) + (b * 3.0 - a - c * 3.0 + d) * (t * t * t);
            out.push((p * 0.5).to_array());
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

/// `e` with its curves already drawn.
pub fn drawn(e: &Entity) -> Entity {
    let mut e = e.clone();
    if e.curve {
        e.path = e.path.map(|p| bent(&p, false));
        e.polygon = e.polygon.map(|p| bent(&p, true));
    }
    e
}

/// Meters from `p` to the edge of the zone: positive inside.
pub fn depth(e: &Entity, p: Vec2) -> f32 {
    if let Some(poly) = &e.polygon {
        let (mut inside, mut near) = (false, f32::MAX);
        for (k, &b) in poly.iter().enumerate() {
            let (a, b) = (Vec2::from(poly[(k + poly.len() - 1) % poly.len()]), Vec2::from(b));
            inside ^= (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
            near = near.min(to_segment(p, a, b));
        }
        return if inside { near } else { -near };
    }
    if let Some(path) = &e.path {
        let near = path.windows(2).map(|w| to_segment(p, w[0].into(), w[1].into())).fold(f32::MAX, f32::min);
        return e.width.unwrap_or(0.0) * 0.5 - near;
    }
    let [x, _, z] = e.pos.unwrap_or_default();
    e.radius.unwrap_or(0.0) - p.distance(Vec2::new(x, z))
}

fn to_segment(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-9)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

/// Corners of the box around the zone.
pub fn bounds(e: &Entity) -> (Vec2, Vec2) {
    let spread = |points: &[[f32; 2]], by: f32| {
        let (lo, hi) = points.iter().map(|&p| Vec2::from(p)).fold((Vec2::MAX, Vec2::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        (lo - by, hi + by)
    };
    match (&e.polygon, &e.path) {
        (Some(p), _) => spread(p, 0.0),
        (_, Some(p)) => spread(p, e.width.unwrap_or(0.0) * 0.5),
        _ => {
            let [x, _, z] = e.pos.unwrap_or_default();
            spread(&[[x, z]], e.radius.unwrap_or(0.0))
        }
    }
}

impl Cells {
    /// Of a change that is not on the ground yet, or fell off the map.
    pub const EMPTY: Self = Self { area: Area { x0: 0, z0: 0, x1: 0, z1: 0 }, lift: Vec::new(), over: Vec::new(), under: Vec::new() };

    /// What `e` does to `land` as it is now, without doing it. `None` if it is off the map.
    pub fn bake(e: &Entity, land: &Land) -> Option<Self> {
        let e = &drawn(e);
        let ragged = e.ragged.unwrap_or(0.0);
        let (lo, hi) = bounds(e);
        let (lo, hi) = (lo - ragged, hi + ragged);
        let area = land.within(lo, hi)?;
        let (op, texture) = (e.op?, e.surface.as_deref().and_then(Ground::named));
        let (goal, feather) = (e.height.unwrap_or(0.0), e.feather.unwrap_or(FEATHER).max(0.01));
        let mut cells = Self { area, lift: Vec::new(), over: Vec::new(), under: Vec::new() };
        for z in area.z0..=area.z1 {
            for x in area.x0..=area.x1 {
                let i = z * land.size.nodes() + x;
                let (p, h) = (land.spot(i), land.heights[i]);
                let noise = |scale: f32, layer: f32| fbm3(Vec3::new(p.x * scale, layer, p.y * scale), 4) * 2.0 - 1.0;
                let mut d = depth(e, p);
                if ragged > 0.0 {
                    d += (noise(0.13, 4.5) * 2.2).clamp(-1.0, 1.0) * ragged;
                }
                let goal = goal + e.rough.map_or(0.0, |r| noise(0.09, 23.5) * 1.8 * r);
                let t = (d / feather).clamp(0.0, 1.0);
                let k = t * t * (3.0 - 2.0 * t);
                let to = match op {
                    Op::Surface => h,
                    Op::Raise => h + goal * k,
                    Op::Lower => h - goal * k,
                    Op::Level => h + (goal - h) * k,
                    Op::Lake => h.min(h + (-goal - h) * k),
                };
                cells.lift.push(((to.clamp(DEEPEST, HIGHEST) - h) / UNIT).round() as i32);
                cells.over.push(texture.filter(|_| d >= 0.0).map_or(NONE, |g| g as u8));
                cells.under.push(NONE);
            }
        }
        Some(cells)
    }

    /// Puts the change on the ground.
    pub fn wind(&mut self, land: &mut Land) {
        if self.lift.is_empty() {
            return;
        }
        let mut k = 0;
        land.alter(self.area, |_, h, g| {
            let n = k;
            k += 1;
            self.under[n] = g as u8;
            let texture = Ground::ALL.get(self.over[n] as usize).copied().unwrap_or(g);
            (h + self.lift[n] as f32 * UNIT, texture)
        });
    }

    /// Takes the change back. Where the author painted over it, the paint of the author stays for good.
    pub fn unwind(&mut self, land: &mut Land) {
        if self.lift.is_empty() {
            return;
        }
        let mut k = 0;
        land.alter(self.area, |_, h, g| {
            let n = k;
            k += 1;
            let mut texture = g;
            if self.over[n] != NONE {
                if g as u8 == self.over[n] {
                    texture = Ground::ALL.get(self.under[n] as usize).copied().unwrap_or(g);
                } else {
                    self.over[n] = NONE;
                }
            }
            (h - self.lift[n] as f32 * UNIT, texture)
        });
    }

    /// `ID MARK X0 Z0 X1 Z1 LIFTS TEXTURES`, with how many times each value comes.
    pub fn write(&self, e: &Entity, out: &mut String) {
        let a = self.area;
        let _ = write!(out, "{} {:x} {} {} {} {} ", e.id, mark_of(e), a.x0, a.z0, a.x1, a.z1);
        runs(out, &self.lift);
        out.push(' ');
        runs(out, &self.over);
        out.push('\n');
    }

    /// Finds `e` in what `write` left. `None` if it is not there, changed since, or makes no sense.
    pub fn read(e: &Entity, text: &str, land: &Land) -> Option<Self> {
        let line = text.lines().find(|l| l.split(' ').next() == Some(&e.id))?;
        let words: Vec<&str> = line.split(' ').collect();
        let &[_, mark, x0, z0, x1, z1, lift, over] = &words[..] else { return None };
        if mark != format!("{:x}", mark_of(e)) {
            return None;
        }
        let n = |w: &str| w.parse::<usize>().ok().filter(|&v| v < land.size.nodes());
        let area = Area { x0: n(x0)?, z0: n(z0)?, x1: n(x1)?, z1: n(z1)? };
        let count = (area.x1 + 1).checked_sub(area.x0)? * (area.z1 + 1).checked_sub(area.z0)?;
        Some(Self { area, lift: unrun(lift, count)?, over: unrun(over, count)?, under: vec![NONE; count] })
    }
}

/// Changes when the zone or what it does changes.
fn mark_of(e: &Entity) -> u64 {
    let text = format!("{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}", e.op, e.surface, e.polygon, e.path, e.width, e.pos, e.radius, e.height, e.feather);
    // Written apart, so that the marks of older files stay good.
    let text = if e.curve || e.ragged.is_some() || e.rough.is_some() { format!("{text}{}{:?}{:?}", e.curve, e.ragged, e.rough) } else { text };
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn runs<T: PartialEq + std::fmt::Display>(out: &mut String, values: &[T]) {
    for (k, run) in values.chunk_by(|a, b| a == b).enumerate() {
        let _ = write!(out, "{}{}*{}", if k > 0 { "," } else { "" }, run[0], run.len());
    }
}

fn unrun<T: std::str::FromStr + Clone>(text: &str, count: usize) -> Option<Vec<T>> {
    let mut all = Vec::with_capacity(count);
    for run in text.split(',') {
        let (v, n) = run.split_once('*')?;
        let n = n.parse::<usize>().ok().filter(|n| all.len() + n <= count)?;
        all.resize(all.len() + n, v.parse().ok()?);
    }
    (all.len() == count).then_some(all)
}
