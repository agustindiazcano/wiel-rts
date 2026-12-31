//! The same buildings cut in panels of two or three meters, for those that something has damaged. Each panel is a
//! box with a material and a health; walls and floors hold each other up, and whatever hangs from one goes with it.
//! It all comes from the pieces of the plan, in the axes of the building, so what is drawn from here looks like the
//! mesh that it replaces.

use std::sync::{LazyLock, OnceLock};

use glam::{Mat4, Quat, Vec3};

use super::*;
use crate::game::struts::{self, Struts};

/// No panel: what stands on the ground.
pub const NOBODY: u16 = u16::MAX;
/// Longest side of a wall panel, of a floor slab panel, and where a tall wall is cut so that a low one is left.
const TILE: f32 = 2.6;
const FLOOR_TILE: f32 = 1.55;
const LOW: f32 = 1.0;
/// The mesh of a floor has its corners darkened. Panels are flat, so they take the average.
const SHADE: f32 = 0.80;
/// Closer than this, two boxes touch.
const TOUCH: f32 = 0.07;
/// How far from what stands on the ground a part can hang, in panels, when it was closer than that.
const HANG: u8 = 1;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stuff {
    Wood,
    Brick,
    Concrete,
    Metal,
    /// Furniture and goods.
    Soft,
}

impl Stuff {
    fn hp(self) -> f32 {
        match self {
            Self::Wood => 115.0,
            Self::Brick => 160.0,
            Self::Concrete => 300.0,
            Self::Metal => 260.0,
            Self::Soft => 60.0,
        }
    }

    /// Kilos per cubic meter, hollow as it is.
    pub fn density(self) -> f32 {
        match self {
            Self::Wood => 260.0,
            Self::Brick => 900.0,
            Self::Concrete => 1100.0,
            Self::Metal => 700.0,
            Self::Soft => 120.0,
        }
    }

    /// Whether fire can ignite and consume this material. Brick, concrete and metal act as firebreaks.
    pub fn flammable(self) -> bool {
        matches!(self, Self::Wood | Self::Soft)
    }

    /// Approximate seconds a single panel of this material burns before giving way.
    pub fn burn_seconds(self) -> f32 {
        match self {
            Self::Wood => 28.0,
            Self::Soft => 15.0,
            _ => 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The solid box of a model, or a model without one.
    Hidden,
    Block,
    /// Half of a gable: it goes up along Z.
    Wedge,
}

#[derive(Copy, Clone, Debug)]
pub struct Panel {
    /// Its solid box.
    pub lo: Vec3,
    pub hi: Vec3,
    pub shape: Shape,
    /// From the unit box or wedge to its place.
    pub at: Mat4,
    pub col: Rgb,
    pub mat: u8,
    pub storey: u8,
    pub stuff: Stuff,
    pub hp: f32,
    pub solid: Solid,
    /// Part of the outer wall or the roof: it has the paint of the building.
    pub outer: bool,
    /// Wall, floor, roof or flight of stairs: the building stands on these.
    pub beam: bool,
    /// What it hangs from or stands on.
    pub host: u16,
    /// Everything that breaks with it, for a flight of stairs; otherwise its own box.
    pub span: (Vec3, Vec3),
}

impl Panel {
    pub fn middle(&self) -> Vec3 {
        (self.lo + self.hi) * 0.5
    }

    /// Flat and wide: a floor or a slab of the roof.
    pub fn is_slab(&self) -> bool {
        let d = self.hi - self.lo;
        d.y < 0.25 && d.x > 0.3 && d.z > 0.3
    }

    pub fn volume(&self) -> f32 {
        self.at.determinant().abs() * if self.shape == Shape::Wedge { 0.5 } else { 1.0 }
    }
}

pub struct Panels {
    /// By floors.
    pub list: Vec<Panel>,
    /// First panel of each floor and the one after the last.
    pub floors: [(u32, u32); 5],
    /// What each model of the plan goes with.
    pub models: Vec<u16>,
    /// First step of each flight.
    pub flights: Vec<u16>,
    /// Signs: floor, what it hangs from and mesh.
    pub signs: Vec<(u8, u16, usize)>,
    /// What holds what.
    pub struts: Struts,
    /// CSR adjacency list of structural neighbors for splintered-edge queries.
    adj_first: Vec<u32>,
    adj_to: Vec<u16>,
}

impl Panels {
    pub fn neighbors(&self, i: usize) -> &[u16] {
        let a = self.adj_first[i] as usize;
        let b = self.adj_first[i + 1] as usize;
        &self.adj_to[a..b]
    }
}

static CUT: [OnceLock<Panels>; KINDS.len()] = [const { OnceLock::new() }; KINDS.len()];

/// The panels of a kind of building. They are cut the first time.
pub fn panels(kind: Kind) -> &'static Panels {
    CUT[kind as usize].get_or_init(|| cut(kind))
}

fn block(lo: Vec3, hi: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation((hi - lo).max(Vec3::splat(0.002)), Quat::IDENTITY, (lo + hi) * 0.5)
}

/// Length that two boxes share along each axis, negative if they are apart.
fn shared(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> Vec3 {
    a.1.min(b.1) - a.0.max(b.0)
}

fn cut(kind: Kind) -> Panels {
    let plan = plan(kind);
    let mut list: Vec<Panel> = Vec::new();
    let mut floors = [(0, 0); 5];
    let mut flights = Vec::new();
    let mut models = vec![NOBODY; plan.models.len()];
    let wooden = plan.wall.1 == MAT_WOOD || plan.gable > 0.0;
    for k in 0..5u8 {
        floors[k as usize].0 = list.len() as u32;
        let first = list.len();
        for p in plan.pieces.iter().filter(|p| p.storey == k && p.part != Part::Pane && p.part != Part::Slope) {
            divide(p, wooden, &mut list);
        }
        if plan.gable > 0.0 && k == plan.storeys {
            pitched(plan, k, &mut list);
        }
        // A flight breaks whole
        if let Some(head) = (first..list.len()).find(|&i| list[i].solid == Solid::Step) {
            let steps = || first..list.len();
            let (lo, hi) = steps().filter(|&i| list[i].solid == Solid::Step).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), i| (lo.min(list[i].lo), hi.max(list[i].hi)));
            for i in steps() {
                if list[i].solid == Solid::Step && i != head {
                    list[i].host = head as u16;
                }
            }
            (list[head].span, list[head].beam) = ((lo, hi), true);
            list[head].hp = Stuff::Brick.hp() * 1.6;
            flights.push(head as u16);
        }
        // Models: with their solid box, on what holds one, or alone
        for (n, (_, m)) in plan.models.iter().enumerate().filter(|(_, m)| m.0 == k) {
            let (lo, hi) = m.bounds();
            let (mid, foot) = ((lo + hi) * 0.5, m.at.y);
            let around = |q: &Panel| q.shape == Shape::Hidden && mid.x > q.lo.x - 0.05 && mid.x < q.hi.x + 0.05 && mid.z > q.lo.z - 0.05 && mid.z < q.hi.z + 0.05 && foot > q.lo.y - 0.05 && foot < q.hi.y + 0.1;
            models[n] = match (first..list.len()).find(|&i| around(&list[i])) {
                Some(i) => i as u16,
                None => {
                    list.push(Panel { lo, hi, shape: Shape::Hidden, at: block(lo, hi), col: m.tint, mat: MAT_PLAIN, storey: k, stuff: Stuff::Soft, hp: Stuff::Soft.hp(), solid: Solid::No, outer: false, beam: false, host: NOBODY, span: (lo, hi) });
                    (list.len() - 1) as u16
                }
            };
        }
        floors[k as usize].1 = list.len() as u32;
    }
    let mut p = Panels { list, floors, models, flights, signs: Vec::new(), struts: Struts::default(), adj_first: Vec::new(), adj_to: Vec::new() };
    hang(&mut p, plan);
    let (s, adj_first, adj_to) = struts(&p.list);
    (p.struts, p.adj_first, p.adj_to) = (s, adj_first, adj_to);
    p
}

/// Cuts a piece of the plan in tiles.
fn divide(p: &Piece, wooden: bool, out: &mut Vec<Panel>) {
    let size = p.hi - p.lo;
    let solid = p.solid == Solid::Body;
    let inside = p.part == Part::Inside;
    let paving = p.storey == 0 && inside && !solid && p.hi.y < 0.1;
    let slab = solid && size.y < 0.25 && size.y > 0.1 && size.x.min(size.z) > 0.3;
    let partition = inside && size.x.min(size.z) < IN * 2.0 + 0.01 && size.y > 0.2 && p.mat == MAT_PLAIN;
    let beam = solid && (p.part == Part::Shell && size.y > 0.1 || inside && (slab || partition));
    let stuff = match p.mat {
        _ if p.part == Part::Hidden || inside && solid && !beam && size.y > 0.1 => Stuff::Soft,
        MAT_WOOD | MAT_CLOTH => Stuff::Wood,
        MAT_PLAIN if slab => if wooden { Stuff::Wood } else { Stuff::Concrete },
        MAT_CONCRETE => Stuff::Concrete,
        MAT_GUNMETAL | MAT_PAINT => Stuff::Metal,
        _ => Stuff::Brick,
    };
    let tile = if slab { FLOOR_TILE } else { TILE };
    let count = |d: f32| if paving || p.part == Part::Hidden || p.solid == Solid::Step { 1 } else { (d / tile).ceil().max(1.0) as usize };
    let (nx, nz) = (count(size.x), count(size.z));
    let tall = size.x.min(size.z) < 0.45 && size.y > 2.0 && p.solid != Solid::Step && p.part != Part::Hidden;
    let cuts = if tall { [p.lo.y, p.lo.y + LOW, p.hi.y] } else { [p.lo.y, p.hi.y, p.hi.y] };
    for band in 0..1 + tall as usize {
        for i in 0..nx * nz {
            let (x, z) = ((i % nx) as f32, (i / nx) as f32);
            let step = v3(size.x / nx as f32, 0.0, size.z / nz as f32);
            let lo = v3(p.lo.x + x * step.x, cuts[band], p.lo.z + z * step.z);
            let hi = v3(lo.x + step.x, cuts[band + 1], lo.z + step.z);
            let share = if partition && !slab { 0.55 } else if slab { 1.15 } else { 1.0 };
            // A low wall gives less to push on
            let share = share * if tall && band == 0 { 1.5 } else { 1.0 };
            let hp = if paving { f32::INFINITY } else { stuff.hp() * share * ((hi - lo).max_element() / 1.6).clamp(0.6, 1.0) };
            out.push(Panel { lo, hi, shape: if p.part == Part::Hidden { Shape::Hidden } else { Shape::Block }, at: block(lo, hi), col: mul_rgb(p.col, SHADE), mat: p.mat, storey: p.storey, stuff, hp, solid: p.solid, outer: p.part == Part::Shell, beam, host: NOBODY, span: (lo, hi) });
        }
    }
}

/// Gables, boards and snow of a sloped roof, as `slopes` draws them.
fn pitched(plan: &Plan, k: u8, out: &mut Vec<Panel>) {
    let (y, h) = (plan.storeys as f32 * STOREY, plan.gable);
    let (x, z) = (plan.half.x + OUT, plan.half.y + OUT);
    let (wall, mat) = plan.wall;
    let mut put = |shape: Shape, at: Mat4, solid: Option<(Vec3, Vec3)>, col: Rgb, mat: u8, stuff: Stuff, beam: bool| {
        let corner = |i: u32| at.transform_point3(v3((i & 1) as f32 - 0.5, (i >> 1 & 1) as f32 - 0.5, (i >> 2) as f32 - 0.5));
        let (lo, hi) = solid.unwrap_or_else(|| (0..8).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), i| (lo.min(corner(i)), hi.max(corner(i)))));
        out.push(Panel { lo, hi, shape, at, col: mul_rgb(col, SHADE), mat, storey: k, stuff, hp: stuff.hp(), solid: if beam { Solid::Body } else { Solid::No }, outer: true, beam, host: NOBODY, span: (lo, hi) });
    };
    let stuff = if mat == MAT_WOOD { Stuff::Wood } else { Stuff::Brick };
    for s in [-1.0f32, 1.0] {
        let (x0, x1) = ((s * x).min(s * (x - 0.2)), (s * x).max(s * (x - 0.2)));
        for e in [-1.0f32, 1.0] {
            // From the eave to the middle, and from the middle to the ridge
            let turn = Quat::from_rotation_y(if e > 0.0 { std::f32::consts::PI } else { 0.0 });
            let mut part = |shape: Shape, (z0, z1): (f32, f32), (y0, y1): (f32, f32)| {
                let (a, b) = ((e * z0).min(e * z1), (e * z0).max(e * z1));
                let (lo, hi) = (v3(x0, y + y0, a), v3(x1, y + y1, b));
                let at = Mat4::from_scale_rotation_translation(hi - lo, turn, (lo + hi) * 0.5);
                let top = if shape == Shape::Wedge { v3(hi.x, lo.y + (hi.y - lo.y) * 0.6, hi.z) } else { hi };
                put(shape, at, Some((lo, top)), wall, mat, stuff, true);
            };
            part(Shape::Wedge, (z, z * 0.5), (0.0, h * 0.5));
            let m = ((z * 0.5) / TILE).ceil().max(1.0) as usize;
            for j in 0..m {
                part(Shape::Block, (z * 0.5 * (j + 1) as f32 / m as f32, z * 0.5 * j as f32 / m as f32), (0.0, h * 0.5));
            }
            part(Shape::Wedge, (z * 0.5, 0.0), (h * 0.5, h));
        }
    }
    let (reach, wide) = ((z * z + h * h).sqrt() + 0.65, 2.0 * x + 1.0);
    let (n, rows) = ((wide / TILE).ceil() as usize, (reach / TILE).ceil().max(3.0) as usize);
    for s in [-1.0f32, 1.0] {
        let tilt = Quat::from_rotation_x(s * (h / z).atan());
        let (down, up) = (tilt * v3(0.0, 0.0, s), tilt * Vec3::Y);
        for i in 0..n * rows {
            let along = v3((i / rows) as f32 + 0.5 - n as f32 * 0.5, 0.0, 0.0) * (wide / n as f32);
            let mid = v3(0.0, y + h, 0.0) + along + down * reach * ((i % rows) as f32 + 0.5) / rows as f32;
            let side = v3(wide / n as f32, 1.0, reach / rows as f32);
            put(Shape::Block, Mat4::from_scale_rotation_translation(v3(side.x, 0.14, side.z), tilt, mid + up * 0.06), None, OAK, MAT_WOOD, Stuff::Wood, true);
            put(Shape::Block, Mat4::from_scale_rotation_translation(v3(side.x, 0.26, side.z), tilt, mid + up * 0.25), None, SNOW, MAT_SNOW, Stuff::Wood, false);
        }
    }
}

/// Gives what holds nothing somebody to hang from: of those that it touches, the closest to its middle.
fn hang(p: &mut Panels, plan: &Plan) {
    let n = p.list.len();
    let mut hung: Vec<bool> = p.list.iter().map(|q| q.beam || q.host != NOBODY).collect();
    // Furniture stands on the floor that is under it, and the rest touches a wall
    for pass in 0..3 {
        let before = hung.clone();
        for i in 0..n {
            let q = p.list[i];
            if hung[i] || q.hp.is_infinite() {
                continue;
            }
            let standing = q.shape == Shape::Hidden || q.stuff == Stuff::Soft;
            let on_floor = v3(q.middle().x, q.lo.y, q.middle().z);
            let near = p.floors[q.storey as usize];
            let score = |j: usize| {
                let r = &p.list[j];
                if j == i || !before[j] || pass == 0 && !r.beam {
                    return 0.0;
                }
                if standing {
                    let over = on_floor.x >= r.lo.x && on_floor.x <= r.hi.x && on_floor.z >= r.lo.z && on_floor.z <= r.hi.z && (on_floor.y - r.hi.y).abs() < 0.1;
                    return over as u8 as f32;
                }
                let o = shared(r.span, (q.lo - TOUCH, q.hi + TOUCH));
                // So a sill goes with the wall under it, and not with the one at its end
                let mid = q.middle();
                if o.min_element() <= 0.0 { 0.0 } else { 1.0 / (0.01 + mid.clamp(r.span.0, r.span.1).distance(mid)) + 0.01 * o.x * o.y * o.z }
            };
            // The slab over a lamp belongs to the same floor as the lamp does.
            let best = (near.0 as usize..near.1 as usize).map(|j| (score(j), j)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)));
            if let Some((s, j)) = best.filter(|b| b.0 > 0.0) {
                debug_assert!(s > 0.0);
                p.list[i].host = j as u16;
                hung[i] = true;
            }
        }
    }
    for (slot, &(kind, word)) in SIGNS.iter().enumerate().filter(|(_, s)| std::ptr::eq(super::plan(s.0), plan)) {
        let w = &super::plan(kind).words[word];
        let (from, to) = p.floors[w.storey as usize];
        let place = w.at + Vec3::Y * w.h * 0.5;
        let far = |j: &usize| (place.clamp(p.list[*j].lo, p.list[*j].hi)).distance(place);
        let host = (from as usize..to as usize).filter(|&j| p.list[j].beam).min_by(|a, b| far(a).total_cmp(&far(b)));
        p.signs.push((w.storey, host.map_or(NOBODY, |h| h as u16), first_sign() + slot));
    }
}

/// Who holds whom: resting on something costs nothing, and hanging from the side of something costs one.
fn struts(list: &[Panel]) -> (Struts, Vec<u32>, Vec<u16>) {
    let mut edges: Vec<(u16, u16, u8)> = Vec::new();
    for i in 0..list.len() {
        for j in 0..i {
            let (a, b) = (&list[i], &list[j]);
            if !a.beam || !b.beam || a.storey.abs_diff(b.storey) > 1 {
                continue;
            }
            let o = shared(a.span, b.span);
            if o.min_element() < -TOUCH || (0..3).filter(|&k| o[k] > 0.1).count() < 2 {
                continue;
            }
            let (i, j) = (i as u16, j as u16);
            let tilted = |p: &Panel| p.at.x_axis.y.abs() + p.at.y_axis.z.abs() > 0.01;
            if o.y <= o.x.min(o.z) && !(tilted(a) && tilted(b)) {
                let (under, over) = if a.span.0.y + a.span.1.y < b.span.0.y + b.span.1.y { (i, j) } else { (j, i) };
                edges.push((under, over, 0));
                edges.push((over, under, 1));
            } else {
                let bears = |wall: &Panel, slab: &Panel| (!wall.is_slab() && slab.is_slab()) as u8;
                edges.push((i, j, 1 - bears(a, b)));
                edges.push((j, i, 1 - bears(b, a)));
            }
        }
    }
    let feet: Vec<u8> = list.iter().map(|p| if !p.beam { struts::GONE } else if p.span.0.y < 0.25 { struts::ROOTED } else { struts::THERE }).collect();
    let mut s = Struts::new(list.len(), &edges);
    // Whatever stands without help in the plan is held; how far it may hang comes from there
    let mut depth = vec![0; list.len()];
    s.limit.fill(struts::NEVER - 1);
    s.hold_rust(&feet, &mut depth);
    for (i, d) in depth.iter().enumerate() {
        s.limit[i] = if *d == struts::NEVER { struts::NEVER } else { (d + 1).max(HANG) };
    }
    s.feet = feet.iter().zip(&s.limit).map(|(f, l)| if *f != struts::GONE && *l == struts::NEVER { struts::ROOTED } else { *f }).collect();
    let mut adj_first = vec![0u32; list.len() + 1];
    for &(from, _, _) in &edges {
        adj_first[from as usize + 1] += 1;
    }
    for i in 0..list.len() {
        adj_first[i + 1] += adj_first[i];
    }
    let mut adj_to = vec![0u16; edges.len()];
    let mut cursor = adj_first.clone();
    for &(from, to, _) in &edges {
        let k = &mut cursor[from as usize];
        adj_to[*k as usize] = to;
        *k += 1;
    }
    (s, adj_first, adj_to)
}

// ---------------------------------------------------------------------------------- meshes

/// Materials of the panels of all buildings.
static MATS: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let mut list: Vec<u8> = KINDS.iter().flat_map(|k| plan(*k).pieces.iter().map(|p| p.mat)).chain([MAT_SNOW, MAT_WOOD, MAT_STONE, MAT_CONCRETE, MAT_PLAIN, MAT_GUNMETAL]).collect();
    list.sort_unstable();
    list.dedup();
    list
});

/// Signs of the buildings, one mesh each.
static SIGNS: LazyLock<Vec<(Kind, usize)>> = LazyLock::new(|| KINDS.iter().flat_map(|&k| (0..plan(k).words.len()).map(move |w| (k, w))).collect());

/// Shapes for each material: box, wedge and two broken pieces.
const SHAPES: usize = 4;
/// Patches of a heap: broken wall and broken boards.
pub const HEAPS: usize = 4;

fn first_sign() -> usize {
    MATS.len() * SHAPES + HEAPS
}

pub(super) fn count() -> usize {
    first_sign() + SIGNS.len()
}

/// Position among the meshes of the town of the box or the wedge of a material.
pub fn mesh(shape: Shape, mat: u8) -> usize {
    let k = MATS.iter().position(|m| *m == mat).unwrap_or(0);
    MESHES.len() + k * SHAPES + (shape == Shape::Wedge) as usize
}

/// The same for a broken piece, one of two.
pub fn chunk(mat: u8, n: usize) -> usize {
    mesh(Shape::Block, mat) + 2 + n % 2
}

/// The same for a patch of rubble: one meter around the origin and up to y = 1.
pub fn heap(wooden: bool, n: usize) -> usize {
    MESHES.len() + MATS.len() * SHAPES + wooden as usize * 2 + n % 2
}

/// The same for a sign of `Panels::signs`.
pub fn sign(slot: usize) -> usize {
    MESHES.len() + slot
}

pub(super) fn build(k: usize) -> MeshData {
    let first_heap = MATS.len() * SHAPES;
    if k >= first_sign() {
        let (kind, word) = SIGNS[k - first_sign()];
        let w = &plan(kind).words[word];
        let mut b = MeshBuilder::new(if w.glow { MAT_GLOW } else { MAT_PLAIN });
        text(&mut b, w.s, w.at, w.right, Vec3::Y, w.h, w.col);
        return b.finish_raw();
    }
    if k >= first_heap {
        return rubble(k - first_heap);
    }
    let mut b = MeshBuilder::new(MATS[k / SHAPES]);
    match k % SHAPES {
        0 => b.bx(Vec3::ZERO, Vec3::ONE, NONE),
        1 => {
            let p = |x: f32, i: usize| [v3(x, -0.5, -0.5), v3(x, -0.5, 0.5), v3(x, 0.5, 0.5)][i];
            for x in [-0.5f32, 0.5] {
                b.tri(p(x, 0), p(x, 1), p(x, 2), NONE, Vec3::X * x);
            }
            for (i, j, hint) in [(0, 1, Vec3::NEG_Y), (1, 2, Vec3::Z), (0, 2, v3(0.0, 1.0, -1.0))] {
                b.quad([p(-0.5, i), p(0.5, i), p(0.5, j), p(-0.5, j)], NONE, hint);
            }
        }
        n => shard(&mut b, Vec3::ZERO, Vec3::ONE, Quat::IDENTITY, n as i32, NONE),
    }
    b.finish_raw()
}

/// A box with its corners bitten off.
fn shard(b: &mut MeshBuilder, at: Vec3, size: Vec3, turn: Quat, seed: i32, col: Rgb) {
    let c = [0, 1, 2, 3, 4, 5, 6, 7].map(|i: i32| {
        let r = |k: i32| 0.30 + 0.20 * hash2(seed * 31 + i, k * 17 + seed);
        let s = |bit: i32| if i >> bit & 1 == 1 { 1.0 } else { -1.0 };
        at + turn * (v3(s(0) * r(1), s(1) * r(2), s(2) * r(3)) * size)
    });
    for (f, hint) in [([0, 2, 6, 4], Vec3::NEG_X), ([1, 3, 7, 5], Vec3::X), ([0, 1, 5, 4], Vec3::NEG_Y), ([2, 3, 7, 6], Vec3::Y), ([0, 1, 3, 2], Vec3::NEG_Z), ([4, 5, 7, 6], Vec3::Z)] {
        let shade = 0.85 + 0.15 * hash2(seed * 7 + f[1] as i32, f[2] as i32);
        b.tri(c[f[0]], c[f[1]], c[f[2]], mul_rgb(col, shade), turn * hint);
        b.tri(c[f[0]], c[f[2]], c[f[3]], mul_rgb(col, shade), turn * hint);
    }
}

/// Patch of rubble: earth and dust below, and broken things on top.
fn rubble(k: usize) -> MeshData {
    let (wooden, seed) = (k >= 2, k as i32 * 71 + 9);
    let mut b = MeshBuilder::new(MAT_CONCRETE);
    let dust: Rgb = if wooden { [0.20, 0.17, 0.14] } else { [0.30, 0.29, 0.27] };
    let r = |i: i32, n: i32| hash2(seed + i * 13, n * 29 + seed);
    // The bed: wider than its cell, so that it joins the next ones
    let n = 6;
    let at = |i: i32, j: i32| {
        let (u, w) = (i as f32 / n as f32 * 2.0 - 1.0, j as f32 / n as f32 * 2.0 - 1.0);
        let edge = u.abs().max(w.abs());
        v3(u * 0.78, 0.95 - 0.42 * smooth(0.45, 1.0, edge) + 0.10 * hash2(seed + i, j * 3) - if edge > 0.99 { 0.5 } else { 0.0 }, w * 0.78)
    };
    for i in 0..n {
        for j in 0..n {
            let shade = 0.75 + 0.5 * hash2(i * 5 + seed, j * 11);
            b.quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], mul_rgb(dust, shade), Vec3::Y);
        }
    }
    for i in 0..if wooden { 12 } else { 14 } {
        let place = v3(r(i, 1) * 1.3 - 0.65, 0.84 + 0.16 * r(i, 2), r(i, 3) * 1.3 - 0.65);
        let turn = Quat::from_euler(glam::EulerRot::YXZ, r(i, 4) * 6.28, r(i, 5) * 1.0 - 0.5, r(i, 6) * 0.8 - 0.4);
        if wooden && i % 3 != 0 {
            b.mat(MAT_WOOD);
            b.bx_rot(place, v3(0.16, 0.05, 0.7 + 0.6 * r(i, 7)), turn, mul_rgb([0.36, 0.23, 0.13], 0.6 + 0.6 * r(i, 8)));
        } else {
            b.mat(if i % 2 == 0 { MAT_STONE } else { MAT_CONCRETE });
            let grey = 0.30 + 0.22 * r(i, 8);
            shard(&mut b, place, v3(0.24 + 0.36 * r(i, 7), 0.14 + 0.2 * r(i, 9), 0.2 + 0.3 * r(i, 10)), turn, seed + i, [grey, grey * 0.97, grey * 0.92]);
        }
    }
    b.finish_raw()
}

pub(super) fn traits(k: usize) -> MeshTraits {
    let glow = k < MATS.len() * SHAPES && MATS[k / SHAPES] == MAT_GLOW;
    MeshTraits { kind: MeshKind::Full, organic: false, casts_shadow: k < first_sign() && !glow, water: false, shadow_mesh: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panels_fill_what_the_plan_does() {
        for kind in KINDS {
            let (p, q) = (plan(kind), panels(kind));
            let solid = |v: Vec3| v.x * v.y * v.z;
            let whole: f32 = p.pieces.iter().filter(|x| x.solid == Solid::Body && x.part != Part::Slope).map(|x| solid(x.hi - x.lo)).sum();
            let roof = if p.gable > 0.0 { p.storeys } else { 9 };
            let cut: f32 = q.list.iter().filter(|x| x.solid == Solid::Body && !(x.storey == roof && x.at.y_axis.y != x.hi.y - x.lo.y)).map(|x| solid(x.hi - x.lo)).sum();
            let extra: f32 = q.list.iter().filter(|x| x.storey == roof && x.solid == Solid::Body && x.shape == Shape::Block && x.outer && x.hi.x - x.lo.x < 0.21).map(|x| solid(x.hi - x.lo)).sum();
            assert!((whole - (cut - extra)).abs() < whole * 0.01, "{kind:?}: {whole} and {cut} with {extra}");
            for x in q.list.iter().filter(|x| x.beam && x.shape == Shape::Block && x.solid == Solid::Body) {
                let d = x.hi - x.lo;
                assert!(d.x.max(d.z) < 3.4, "{kind:?}: a panel of {d}");
            }
        }
    }

    #[test]
    fn untouched_buildings_hold_themselves() {
        for kind in KINDS {
            let p = panels(kind);
            let free = p.list.iter().enumerate().filter(|(i, q)| q.beam && p.struts.limit[*i] == struts::NEVER).map(|(_, q)| (q.storey, q.lo, q.hi)).collect::<Vec<_>>();
            assert!(free.is_empty(), "{kind:?}: held by nothing {free:?}");
            let mut depth = vec![0; p.list.len()];
            p.struts.hold_rust(&p.struts.feet, &mut depth);
            assert!(p.list.iter().zip(&depth).all(|(q, d)| !q.beam || *d != struts::NEVER), "{kind:?}");
            // Whatever hangs does it from something of its floor, and the chain ends
            for (i, q) in p.list.iter().enumerate() {
                let mut at = i;
                for _ in 0..8 {
                    match p.list[at].host {
                        NOBODY => break,
                        h => at = h as usize,
                    }
                }
                assert!(p.list[at].host == NOBODY, "{kind:?}: {i} hangs in circles, {:?}", q.lo);
            }
        }
    }

    #[test]
    fn its_meshes_are_light() {
        for k in 0..count() {
            let m = build(k);
            assert!(!m.indices.is_empty() && m.indices.len() < 3 * 900, "{k}: {}", m.indices.len() / 3);
        }
    }
}
