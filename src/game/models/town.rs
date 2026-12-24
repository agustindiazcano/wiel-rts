//! TOWN: buildings that can be entered. Each kind is a plan made of boxes, and both what is drawn and
//! what is solid come from it. The front is +Z and the origin is the middle of the ground floor.
//!
//! Walls run through the middle of the 1 m cells of the paths (`x` or `z` ending in .5) and doors are
//! at least 1.6 m wide, so whoever follows the paths fits everywhere.

use std::sync::LazyLock;

use glam::{Vec2, Vec3};

use super::lettering::text;
use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::{MeshKind, MeshTraits};
use wiel_engine::types::*;

/// Floor to floor, and the slab that is part of it.
pub const STOREY: f32 = 3.2;
const SLAB: f32 = 0.2;
/// Half thickness of the outer walls and of the partitions.
const OUT: f32 = 0.15;
const IN: f32 = 0.08;
const PARAPET: f32 = 0.9;
/// Cells that a flight of stairs takes, and its width.
pub const FLIGHT: usize = 6;
const STEPS: usize = 12;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    HouseA,
    HouseB,
    Market,
    Police,
    Hospital,
    Flats,
    Station,
    Canopy,
    Burger,
}

pub const KINDS: [Kind; 9] = [Kind::HouseA, Kind::HouseB, Kind::Market, Kind::Police, Kind::Hospital, Kind::Flats, Kind::Station, Kind::Canopy, Kind::Burger];

/// What is drawn together.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Outer walls and roof: always.
    Shell,
    /// Floors, partitions, stairs and furniture: only with somebody looking in.
    Inside,
    /// Dark glass and closed doors, in place of the inside.
    Pane,
}

const PARTS: [Part; 3] = [Part::Shell, Part::Inside, Part::Pane];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Solid {
    No,
    Body,
    /// Step of a stair: stops bullets and the view; the feet follow the slope of the flight.
    Step,
}

#[derive(Copy, Clone, Debug)]
pub struct Piece {
    pub lo: Vec3,
    pub hi: Vec3,
    col: Rgb,
    mat: u8,
    pub storey: u8,
    part: Part,
    pub solid: Solid,
}

impl Piece {
    pub fn is_outer(&self) -> bool {
        self.part == Part::Shell
    }
}

struct Word {
    s: &'static str,
    at: Vec3,
    right: Vec3,
    h: f32,
    col: Rgb,
    storey: u8,
    glow: bool,
}

/// Hole in an outer wall. `post` is where somebody stands to shoot through it, looking to `out`.
#[derive(Copy, Clone, Debug)]
pub struct Opening {
    pub lo: Vec3,
    pub hi: Vec3,
    pub storey: u8,
    pub post: Vec2,
    pub out: Vec2,
    pub door: bool,
}

/// Flights of stairs one over the other, from the ground to the roof.
#[derive(Copy, Clone, Debug)]
pub struct Well {
    pub lo: Vec2,
    pub hi: Vec2,
    /// Direction in Z in which every flight goes up.
    pub up: f32,
}

pub struct Plan {
    /// Half size, measured to the middle of the outer walls.
    pub half: Vec2,
    /// Floors with a roof over them. The roof is one more; 0 is something without an inside.
    pub storeys: u8,
    pub pieces: Vec<Piece>,
    words: Vec<Word>,
    pub openings: Vec<Opening>,
    pub well: Option<Well>,
    /// Ceiling lamps.
    pub lamps: Vec<(u8, Vec3)>,
    wall: (Rgb, u8),
    paint: Rgb,
    trim: Rgb,
}

/// Opening of a wall: middle, width, sill and head over the floor.
#[derive(Copy, Clone)]
struct Op(f32, f32, f32, f32);

const fn window(at: f32) -> Op {
    Op(at, 1.5, 1.0, 2.35)
}

const fn door(at: f32) -> Op {
    Op(at, 1.6, 0.0, 2.35)
}

/// Shop window.
const fn front(at: f32, w: f32) -> Op {
    Op(at, w, 0.55, 2.6)
}

const WHITE: Rgb = [0.72, 0.71, 0.68];
const STEEL: Rgb = [0.36, 0.37, 0.39];
const DARK: Rgb = [0.045, 0.046, 0.050];
const OAK: Rgb = [0.34, 0.20, 0.10];
const PINE: Rgb = [0.50, 0.34, 0.19];
const PANE: Rgb = [0.030, 0.042, 0.052];

impl Plan {
    fn new(half: (f32, f32), storeys: u8, wall: Rgb, mat: u8, paint: Rgb, trim: Rgb) -> Self {
        Self { half: Vec2::new(half.0, half.1), storeys, pieces: Vec::new(), words: Vec::new(), openings: Vec::new(), well: None, lamps: Vec::new(), wall: (wall, mat), paint, trim }
    }

    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, k: u8, part: Part, solid: Solid, mat: u8, lo: Vec3, hi: Vec3, col: Rgb) {
        let up = Vec3::Y * k as f32 * STOREY;
        self.pieces.push(Piece { lo: lo.min(hi) + up, hi: lo.max(hi) + up, col, mat, storey: k, part, solid });
    }

    /// Furniture that stands on floor `k`: middle, size and how high it starts.
    fn item(&mut self, k: u8, (x, z): (f32, f32), size: (f32, f32, f32), mat: u8, col: Rgb) {
        let (w, h, d) = size;
        self.add(k, Part::Inside, Solid::Body, mat, v3(x - w * 0.5, 0.0, z - d * 0.5), v3(x + w * 0.5, h, z + d * 0.5), col);
    }

    /// The same, only to be seen.
    fn deco(&mut self, k: u8, (x, y, z): (f32, f32, f32), size: (f32, f32, f32), mat: u8, col: Rgb) {
        let (w, h, d) = size;
        self.add(k, Part::Inside, Solid::No, mat, v3(x - w * 0.5, y, z - d * 0.5), v3(x + w * 0.5, y + h, z + d * 0.5), col);
    }

    /// Outside, only to be seen.
    fn trim(&mut self, k: u8, (x, y, z): (f32, f32, f32), size: (f32, f32, f32), mat: u8, col: Rgb) {
        let (w, h, d) = size;
        self.add(k, Part::Shell, Solid::No, mat, v3(x - w * 0.5, y, z - d * 0.5), v3(x + w * 0.5, y + h, z + d * 0.5), col);
    }

    fn sign(&mut self, k: u8, s: &'static str, at: Vec3, right: Vec3, h: f32, col: Rgb, glow: bool) {
        self.words.push(Word { s, at: at + Vec3::Y * k as f32 * STOREY, right, h, col, storey: k, glow });
    }

    /// Wall of floor `k` on the line `z = line` (or `x = line`), from `a` to `b`, with its openings.
    fn wall(&mut self, k: u8, along_x: bool, line: f32, (a, b): (f32, f32), outer: bool, ops: &[Op]) {
        let side = line.signum();
        let half = if outer { OUT } else { IN };
        let at = move |u: f32, y: f32, w: f32| if along_x { v3(u, y, w) } else { v3(w, y, u) };
        let (part, (col, mat)) = if outer { (Part::Shell, self.wall) } else { (Part::Inside, (self.paint, MAT_PLAIN)) };
        // The partitions stop under the slab, so nothing sticks out of the floor above.
        let top = if outer { STOREY } else { STOREY - SLAB };
        let put = |p: &mut Self, u0: f32, u1: f32, y0: f32, y1: f32| {
            if u1 - u0 < 0.01 || y1 - y0 < 0.01 {
                return;
            }
            p.add(k, part, Solid::Body, mat, at(u0, y0, line - half), at(u1, y1, line + half), col);
            if outer {
                // Painted on the inside
                let (w0, w1) = (line - side * half, line - side * (half + 0.02));
                p.add(k, Part::Inside, Solid::No, MAT_PLAIN, at(u0, y0, w0), at(u1, y1.min(STOREY - SLAB), w1), p.paint);
            }
        };
        let mut u = a;
        let mut ops = ops.to_vec();
        ops.sort_by(|p, q| p.0.total_cmp(&q.0));
        for Op(c, w, sill, head) in ops {
            let (l, r) = (c - w * 0.5, c + w * 0.5);
            put(self, u, l, 0.0, top);
            put(self, l, r, 0.0, sill);
            put(self, l, r, head, top);
            u = r;
            if !outer {
                continue;
            }
            // Frame, dark pane and the place to stand at
            let (f, trim) = (0.07, self.trim);
            for (u0, u1, y0, y1) in [(l, l + f, sill, head), (r - f, r, sill, head), (l, r, head - f, head), (l, r, sill, sill + if sill > 0.0 { f } else { 0.02 })] {
                self.add(k, Part::Shell, Solid::No, MAT_PLAIN, at(u0, y0, line - OUT - 0.03), at(u1, y1, line + OUT + 0.03), trim);
            }
            let (z0, z1) = (line + side * 0.02, line + side * 0.06);
            let is_door = sill == 0.0;
            self.add(k, Part::Pane, Solid::No, MAT_PLAIN, at(l + f, sill, z0), at(r - f, head - f, z1), if is_door { mul_rgb(trim, 0.55) } else { PANE });
            if !is_door {
                // Curtain behind some of them, and a cross bar
                let h = hash2((c * 2.0) as i32 + k as i32 * 17, (line * 2.0) as i32);
                if h < 0.5 {
                    self.add(k, Part::Pane, Solid::No, MAT_CLOTH, at(l + f, head - f - (head - sill) * (0.25 + h), z1), at(r - f, head - f, z1 + side * 0.01), [0.42, 0.39, 0.33]);
                }
            }
            let (lo, hi) = (at(l, sill, line - OUT), at(r, head, line + OUT));
            let up = Vec3::Y * k as f32 * STOREY;
            let inward = line - side * 0.64;
            let (post, out) = if along_x { (Vec2::new(c, inward), Vec2::new(0.0, side)) } else { (Vec2::new(inward, c), Vec2::new(side, 0.0)) };
            self.openings.push(Opening { lo: lo.min(hi) + up, hi: lo.max(hi) + up, storey: k, post, out, door: is_door });
        }
        put(self, u, b, 0.0, top);
    }

    /// The four outer walls of a floor: front, back, left (-X) and right.
    fn around(&mut self, k: u8, f: &[Op], b: &[Op], l: &[Op], r: &[Op]) {
        let Vec2 { x, y: z } = self.half;
        self.wall(k, true, z, (-x - OUT, x + OUT), true, f);
        self.wall(k, true, -z, (-x - OUT, x + OUT), true, b);
        self.wall(k, false, -x, (-z + OUT, z - OUT), true, l);
        self.wall(k, false, x, (-z + OUT, z - OUT), true, r);
    }

    /// Stairs against the left wall, between z = -3 and 3, that go up toward the back.
    fn stairs(&mut self) {
        let x0 = -self.half.x + 0.5;
        let (lo, hi) = (Vec2::new(x0, -3.0), Vec2::new(x0 + 2.0, 3.0));
        self.well = Some(Well { lo, hi, up: -1.0 });
        let (n, side) = (self.storeys, x0 + 2.5);
        let (tread, riser) = (PINE, mul_rgb(WHITE, 0.8));
        for k in 0..n {
            for s in 0..STEPS {
                let (run, rise) = (FLIGHT as f32 / STEPS as f32, STOREY / STEPS as f32);
                let (z, y) = (hi.y - s as f32 * run, s as f32 * rise);
                self.add(k, Part::Inside, Solid::Step, MAT_PLAIN, v3(lo.x, (y - 0.22).max(0.0), z - run), v3(hi.x, y + rise - 0.04, z), riser);
                self.add(k, Part::Inside, Solid::No, MAT_WOOD, v3(lo.x, y + rise - 0.04, z - run), v3(hi.x, y + rise, z + 0.03), tread);
            }
            self.wall(k, false, side, (lo.y, hi.y), false, &[]);
        }
        // Closed under the first flight
        self.wall(0, true, lo.y - 0.5, (lo.x - 0.35, side + IN), false, &[]);
        // Hut over the last one, open to the back
        let (col, mat) = self.wall;
        let top = 2.4;
        let mut put = |x: (f32, f32), z: (f32, f32), y: (f32, f32)| self.add(n, Part::Shell, Solid::Body, mat, v3(x.0, y.0, z.0), v3(x.1, y.1, z.1), col);
        put((side - OUT, side + OUT), (lo.y, hi.y + 0.65), (0.0, top));
        put((lo.x - 0.5 - OUT, lo.x - 0.5 + OUT), (lo.y, hi.y + 0.65), (0.0, top));
        put((lo.x - 0.35, side - OUT), (hi.y + 0.35, hi.y + 0.65), (0.0, top));
        put((lo.x - 0.75, side + 0.25), (lo.y - 0.15, hi.y + 0.75), (top, top + 0.14));
        self.add(n, Part::Pane, Solid::No, MAT_PLAIN, v3(lo.x - 0.35, 0.0, lo.y + 0.06), v3(side - OUT, top, lo.y + 0.10), DARK);
    }

    /// Slab of floor `k`, with the hole of the stairs, and its finish.
    fn floor(&mut self, k: u8, col: Rgb, mat: u8) {
        let e = self.half - Vec2::splat(OUT);
        let roof = k == self.storeys;
        let part = if roof { Part::Shell } else { Part::Inside };
        if k == 0 {
            return self.add(0, Part::Inside, Solid::No, mat, v3(-e.x, 0.0, -e.y), v3(e.x, 0.02, e.y), col);
        }
        let mut rects = vec![(-e, e)];
        if let Some(w) = self.well {
            rects = vec![(-e, Vec2::new(e.x, w.lo.y)), (Vec2::new(-e.x, w.hi.y), e), (Vec2::new(w.hi.x, w.lo.y), Vec2::new(e.x, w.hi.y))];
        }
        for (a, b) in rects {
            self.add(k, part, Solid::Body, MAT_PLAIN, v3(a.x, -SLAB, a.y), v3(b.x, -0.03, b.y), WHITE);
            self.add(k, part, Solid::Body, mat, v3(a.x, -0.03, a.y), v3(b.x, 0.0, b.y), col);
        }
    }

    /// Flat roof with a parapet.
    fn roof(&mut self, col: Rgb) {
        let n = self.storeys;
        self.floor(n, col, MAT_CONCRETE);
        let Vec2 { x, y: z } = self.half;
        let ((wall, mat), trim) = (self.wall, self.trim);
        for s in [-1.0f32, 1.0] {
            for (a, b) in [((-x - OUT, s * z - OUT), (x + OUT, s * z + OUT)), ((s * x - OUT, -z + OUT), (s * x + OUT, z - OUT))] {
                self.add(n, Part::Shell, Solid::Body, mat, v3(a.0, 0.0, a.1), v3(b.0, PARAPET - 0.08, b.1), wall);
                self.add(n, Part::Shell, Solid::Body, MAT_CONCRETE, v3(a.0 - 0.04, PARAPET - 0.08, a.1 - 0.04), v3(b.0 + 0.04, PARAPET, b.1 + 0.04), trim);
            }
        }
    }

    /// Lamp on the ceiling of floor `k`. It goes away with the slab that holds it.
    fn lamp(&mut self, k: u8, x: f32, z: f32) {
        self.add(k + 1, Part::Inside, Solid::No, MAT_GLOW, v3(x - 0.55, -SLAB - 0.06, z - 0.12), v3(x + 0.55, -SLAB - 0.005, z + 0.12), [0.95, 0.92, 0.80]);
        self.lamps.push((k, v3(x, (k + 1) as f32 * STOREY - 0.6, z)));
    }

    // ------------------------------------------------------------------------- furniture

    fn table(&mut self, k: u8, at: (f32, f32), w: f32, d: f32, col: Rgb) {
        self.item(k, at, (w, 0.74, d), MAT_WOOD, col);
        // Dark below, so it reads as legs in the shade
        self.deco(k, (at.0, 0.05, at.1 + d * 0.5), (w - 0.16, 0.60, 0.02), MAT_PLAIN, DARK);
        self.deco(k, (at.0, 0.05, at.1 - d * 0.5), (w - 0.16, 0.60, 0.02), MAT_PLAIN, DARK);
    }

    fn chair(&mut self, k: u8, (x, z): (f32, f32), back: (f32, f32), col: Rgb) {
        self.deco(k, (x, 0.42, z), (0.44, 0.06, 0.44), MAT_PLAIN, col);
        let (w, d) = if back.0 != 0.0 { (0.05, 0.44) } else { (0.44, 0.05) };
        self.deco(k, (x + back.0 * 0.2, 0.48, z + back.1 * 0.2), (w, 0.45, d), MAT_PLAIN, col);
        for (a, b) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.deco(k, (x + a * 0.18, 0.0, z + b * 0.18), (0.04, 0.42, 0.04), MAT_PLAIN, DARK);
        }
    }

    /// Bed with its head toward `head` in Z.
    fn bed(&mut self, k: u8, (x, z): (f32, f32), w: f32, head: f32, cover: Rgb) {
        self.item(k, (x, z), (w, 0.50, 2.0), MAT_CLOTH, WHITE);
        self.deco(k, (x, 0.50, z - head * 0.3), (w + 0.04, 0.05, 1.42), MAT_CLOTH, cover);
        self.deco(k, (x, 0.50, z + head * 0.72), (w * 0.75, 0.12, 0.36), MAT_CLOTH, [0.80, 0.80, 0.78]);
        self.deco(k, (x, 0.0, z + head * 1.02), (w + 0.1, 0.95, 0.07), MAT_WOOD, OAK);
    }

    /// Double-sided shelves along Z, full of boxes.
    fn shelves(&mut self, k: u8, (x, z): (f32, f32), len: f32, high: f32, seed: i32) {
        self.item(k, (x, z), (0.5, high, len), MAT_PLAIN, STEEL);
        let rows = (high / 0.45) as i32;
        for s in [-1.0f32, 1.0] {
            for r in 0..rows {
                let y = 0.08 + r as f32 * 0.45;
                self.deco(k, (x + s * 0.34, y - 0.03, z), (0.20, 0.03, len), MAT_PLAIN, WHITE);
                let mut u = -len * 0.5 + 0.05;
                let mut n = 0;
                while u < len * 0.5 - 0.3 {
                    let h = hash2(seed * 31 + n + r * 57, s as i32 * 7 + r);
                    let w = 0.35 + h * 0.5;
                    let c = [srgb(0.75, 0.20, 0.15), srgb(0.90, 0.72, 0.18), srgb(0.20, 0.45, 0.70), srgb(0.28, 0.56, 0.28), srgb(0.85, 0.84, 0.80), srgb(0.80, 0.45, 0.15)][(h * 5.99) as usize];
                    let end = (u + w).min(len * 0.5 - 0.05);
                    self.deco(k, (x + s * 0.34, y, z + (u + end) * 0.5), (0.17, 0.22 + 0.12 * (h * 7.0).fract(), end - u - 0.03), MAT_PLAIN, c);
                    u += w;
                    n += 1;
                }
            }
        }
    }

    /// Fridge with a lit glass front that looks to `face` in Z.
    fn cooler(&mut self, k: u8, (x, z): (f32, f32), w: f32, face: f32) {
        self.item(k, (x, z), (w, 2.0, 0.7), MAT_PLAIN, WHITE);
        self.add(k, Part::Inside, Solid::No, MAT_GLOW, v3(x - w * 0.5 + 0.06, 0.25, z + face * 0.35), v3(x + w * 0.5 - 0.06, 1.75, z + face * 0.37), [0.20, 0.27, 0.32]);
        for r in 0..4 {
            for c in 0..(w / 0.3) as i32 {
                let h = hash2(c * 3 + r, (x * 2.0) as i32);
                let col = [srgb(0.75, 0.15, 0.12), srgb(0.20, 0.55, 0.25), srgb(0.85, 0.60, 0.12), srgb(0.15, 0.30, 0.65)][(h * 3.99) as usize];
                self.deco(k, (x - w * 0.5 + 0.2 + c as f32 * 0.3, 0.32 + r as f32 * 0.36, z + face * 0.385), (0.13, 0.24, 0.02), MAT_PLAIN, col);
            }
        }
    }

    fn desk(&mut self, k: u8, at: (f32, f32), face: f32) {
        self.table(k, at, 1.6, 0.8, OAK);
        self.deco(k, (at.0, 0.78, at.1 - face * 0.12), (0.52, 0.34, 0.05), MAT_PLAIN, DARK);
        self.add(k, Part::Inside, Solid::No, MAT_GLOW, v3(at.0 - 0.23, 0.83, at.1 - face * 0.09), v3(at.0 + 0.23, 1.08, at.1 - face * 0.085), [0.10, 0.17, 0.24]);
        self.deco(k, (at.0 + 0.5, 0.74, at.1), (0.28, 0.05, 0.36), MAT_PLAIN, [0.70, 0.69, 0.64]);
        self.chair(k, (at.0, at.1 + face * 0.85), (0.0, face), DARK);
    }

    fn sofa(&mut self, k: u8, (x, z): (f32, f32), w: f32, back: f32, col: Rgb) {
        self.item(k, (x, z), (w, 0.50, 0.85), MAT_CLOTH, col);
        self.deco(k, (x, 0.50, z + back * 0.32), (w, 0.40, 0.21), MAT_CLOTH, mul_rgb(col, 0.9));
        for s in [-1.0f32, 1.0] {
            self.deco(k, (x + s * (w * 0.5 - 0.1), 0.50, z), (0.2, 0.18, 0.85), MAT_CLOTH, mul_rgb(col, 0.8));
        }
    }
}

// ----------------------------------------------------------------------------------- plans

/// Two floors: living room and kitchen below, two bedrooms above.
fn house(wide: bool) -> Plan {
    let x = if wide { 6.5 } else { 5.5 };
    let paint = if wide { srgb(0.80, 0.82, 0.78) } else { srgb(0.86, 0.80, 0.70) };
    let mut p = Plan::new((x, 5.5), 2, srgb(0.86, 0.85, 0.82), if wide { MAT_STONE } else { MAT_PLAIN }, paint, if wide { srgb(0.35, 0.22, 0.14) } else { srgb(0.88, 0.88, 0.86) });
    p.stairs();
    // The partitions keep to the right of the stairs, which end at x - 3
    let hall = -x + 5.0;
    p.around(0, &[window(-x + 2.0), door(hall + 1.0), window(x - 2.0)], &[door(hall + 1.0), window(x - 2.0)], &[window(4.5)], &[window(-2.5), window(2.5)]);
    p.floor(0, PINE, MAT_WOOD);
    p.wall(0, true, -0.5, (-x + 3.0, x - OUT), false, &[Op(hall + 1.0, 2.6, 0.0, 2.35)]);
    // Living room
    p.deco(0, (x - 2.6, 0.02, 2.6), (3.0, 0.015, 2.4), MAT_CLOTH, srgb(0.52, 0.20, 0.18));
    p.sofa(0, (x - 1.9, 0.5), 1.9, -1.0, srgb(0.34, 0.42, 0.48));
    p.item(0, (x - 3.9, 4.75), (0.9, 0.5, 0.45), MAT_WOOD, OAK);
    p.deco(0, (x - 3.9, 0.5, 4.8), (0.85, 0.5, 0.06), MAT_PLAIN, DARK);
    // Kitchen
    p.item(0, (x - 0.55, -3.9), (0.65, 0.92, 1.4), MAT_PLAIN, WHITE);
    p.deco(0, (x - 0.55, 0.92, -3.9), (0.68, 0.04, 1.4), MAT_STONE, [0.12, 0.12, 0.13]);
    p.item(0, (x - 0.55, -1.0), (0.7, 1.85, 0.62), MAT_PLAIN, [0.60, 0.61, 0.62]);
    p.table(0, (x - 3.0, -2.5), 0.9, 1.1, PINE);
    p.chair(0, (x - 3.0, -3.4), (0.0, -1.0), OAK);
    p.chair(0, (x - 3.0, -1.6), (0.0, 1.0), OAK);
    p.lamp(0, x - 3.0, 2.5);
    p.lamp(0, x - 3.0, -2.5);

    p.around(1, &[window(-x + 2.0), window(hall - 0.0), window(x - 2.0)], &[window(-x + 2.0), window(x - 2.0)], &[window(4.5), window(-4.5)], &[window(-3.5), window(2.5)]);
    p.floor(1, OAK, MAT_WOOD);
    p.wall(1, false, hall + 1.0, (-5.5 + OUT, 5.5 - OUT), false, &[door(-2.5), door(2.5)]);
    p.wall(1, true, -0.5, (hall + 1.0 + IN, x - OUT), false, &[]);
    for (z, head, c) in [(1.0f32, -1.0f32, srgb(0.25, 0.36, 0.55)), (-1.6, 1.0, srgb(0.62, 0.45, 0.30))] {
        let z = z + if head > 0.0 { 0.0 } else { 0.1 };
        p.bed(1, (x - 1.0, z), 1.0, head, c);
    }
    p.item(1, (x - 0.55, -4.9), (0.7, 1.9, 0.7), MAT_WOOD, OAK);
    p.item(1, (x - 0.55, 4.85), (0.7, 1.9, 0.75), MAT_WOOD, PINE);
    p.lamp(1, x - 2.0, 2.5);
    p.lamp(1, x - 2.0, -2.5);
    p.lamp(1, hall, 0.0);
    p.roof([0.24, 0.21, 0.19]);
    // Step and porch
    p.trim(0, (hall + 1.0, 0.0, 6.2), (2.4, 0.03, 1.3), MAT_CONCRETE, [0.30, 0.29, 0.27]);
    p.trim(0, (hall + 1.0, 2.55, 6.1), (2.4, 0.12, 1.2), MAT_PLAIN, p.trim);
    // Water tank on the roof
    let at = (x - 1.5, -3.5);
    p.add(2, Part::Shell, Solid::Body, MAT_PLAIN, v3(at.0 - 0.55, 0.0, at.1 - 0.55), v3(at.0 + 0.55, 1.5, at.1 + 0.55), srgb(0.22, 0.38, 0.55));
    p
}

fn market() -> Plan {
    let mut p = Plan::new((14.5, 9.5), 2, srgb(0.86, 0.85, 0.82), MAT_CONCRETE, srgb(0.86, 0.87, 0.85), srgb(0.80, 0.22, 0.14));
    p.stairs();
    p.around(
        0,
        &[front(-10.5, 3.6), front(-5.5, 3.6), Op(-0.5, 3.6, 0.0, 2.6), front(4.5, 3.6), front(9.5, 3.6)],
        &[door(12.5)],
        &[window(6.5), window(-6.5)],
        &[window(4.5), window(-0.5)],
    );
    p.floor(0, [0.50, 0.50, 0.48], MAT_STONE);
    for (n, x) in [-7.5f32, -4.5, -1.5, 1.5, 4.5, 7.5].into_iter().enumerate() {
        p.shelves(0, (x, -1.0), 7.0, 1.75, n as i32);
        p.lamp(0, x + 1.5, -1.0);
    }
    for k in 0..7 {
        p.cooler(0, (-9.0 + k as f32 * 2.9, -8.85), 2.7, 1.0);
    }
    // Tills
    for x in [2.5f32, 5.5, 8.5] {
        p.item(0, (x, 5.5), (0.8, 0.9, 2.2), MAT_PLAIN, srgb(0.80, 0.22, 0.14));
        p.deco(0, (x, 0.9, 5.7), (0.6, 0.03, 1.5), MAT_PLAIN, DARK);
        p.deco(0, (x, 0.9, 4.7), (0.35, 0.35, 0.3), MAT_PLAIN, DARK);
    }
    // Fruit
    for (x, c) in [(-7.5f32, srgb(0.85, 0.45, 0.08)), (-5.5, srgb(0.70, 0.10, 0.08)), (-3.5, srgb(0.35, 0.60, 0.12))] {
        p.item(0, (x, 5.5), (0.9, 0.75, 1.3), MAT_WOOD, PINE);
        for i in 0..4 {
            for j in 0..6 {
                p.deco(0, (x - 0.3 + i as f32 * 0.2, 0.75, 5.0 + j as f32 * 0.2), (0.15, 0.13, 0.15), MAT_PLAIN, mul_rgb(c, 0.8 + 0.4 * hash2(i, j)));
            }
        }
    }
    // Stock and offices above
    p.around(1, &[window(-12.5), window(-8.5), window(-4.5), window(0.5), window(4.5), window(8.5), window(12.5)], &[window(-8.5), window(-1.5), window(4.5), window(10.5)], &[window(6.5), window(-6.5)], &[window(5.5), window(-5.5)]);
    p.floor(1, [0.30, 0.30, 0.29], MAT_CONCRETE);
    p.wall(1, false, 3.5, (-9.5 + OUT, 9.5 - OUT), false, &[door(-4.5), door(5.5)]);
    p.wall(1, true, 0.5, (3.5 + IN, 14.5 - OUT), false, &[door(8.5)]);
    for (n, x) in [-6.5f32, -3.5, -0.5].into_iter().enumerate() {
        p.shelves(1, (x, 0.5), 8.0, 2.2, 20 + n as i32);
        p.lamp(1, x + 1.5, 1.0);
    }
    for (x, z) in [(6.5f32, 4.0f32), (10.5, 4.0), (6.5, -5.0), (11.5, -5.0)] {
        p.desk(1, (x, z), 1.0);
        p.lamp(1, x, z + 0.8);
    }
    p.roof([0.30, 0.30, 0.30]);
    for (x, z) in [(4.5f32, -4.5f32), (9.5, -4.5)] {
        p.add(2, Part::Shell, Solid::Body, MAT_PLAIN, v3(x - 0.9, 0.0, z - 0.7), v3(x + 0.9, 1.2, z + 0.7), [0.42, 0.43, 0.43]);
        p.trim(2, (x, 1.2, z), (1.1, 0.06, 1.1), MAT_PLAIN, DARK);
    }
    // Band and name
    p.trim(0, (0.0, 2.75, 9.75), (29.4, 0.75, 0.24), MAT_PLAIN, srgb(0.80, 0.22, 0.14));
    p.trim(0, (0.0, 2.68, 10.4), (29.4, 0.08, 1.5), MAT_PLAIN, srgb(0.80, 0.22, 0.14));
    p.trim(1, (0.0, 2.45, 9.72), (15.0, 1.45, 0.14), MAT_PLAIN, srgb(0.95, 0.94, 0.90));
    p.sign(1, "SUPERMERCADO", v3(0.0, 2.72, 9.80), Vec3::X, 0.95, srgb(0.80, 0.16, 0.10), false);
    p
}

fn police() -> Plan {
    let blue = srgb(0.12, 0.22, 0.42);
    let mut p = Plan::new((10.5, 7.5), 2, srgb(0.80, 0.82, 0.85), MAT_CONCRETE, srgb(0.76, 0.80, 0.84), blue);
    p.stairs();
    p.around(0, &[window(-8.5), window(-4.5), Op(0.5, 2.6, 0.0, 2.5), window(5.5), window(8.5)], &[door(-6.5), window(0.5)], &[window(5.5)], &[window(4.5)]);
    p.floor(0, [0.34, 0.36, 0.38], MAT_STONE);
    // Counter of the front desk
    p.item(0, (-1.5, 2.5), (5.0, 1.05, 0.6), MAT_WOOD, OAK);
    p.deco(0, (-1.5, 1.05, 2.5), (5.1, 0.05, 0.75), MAT_WOOD, PINE);
    p.desk(0, (-3.0, -1.5), 1.0);
    p.desk(0, (0.5, -1.5), 1.0);
    for z in 0..2 {
        p.chair(0, (6.5 + z as f32 * 0.7, 5.6), (0.0, 1.0), blue);
    }
    // Two cells with bars
    p.wall(0, true, -0.5, (3.5, 10.5 - OUT), false, &[]);
    p.wall(0, false, 3.5, (-7.5 + OUT, -0.5 + IN), false, &[door(-5.5), door(-1.5)]);
    p.wall(0, true, -3.5, (3.5 + IN, 10.5 - OUT), false, &[]);
    for z in [-5.5f32, -1.5] {
        // Open gate
        for b in 0..7 {
            p.deco(0, (3.7 + b as f32 * 0.16, 0.0, z - 0.72), (0.035, 2.3, 0.035), MAT_GUNMETAL, STEEL);
        }
        p.deco(0, (4.2, 2.25, z - 0.72), (1.1, 0.06, 0.06), MAT_GUNMETAL, STEEL);
        p.item(0, (9.6, z), (0.8, 0.48, 1.7), MAT_PLAIN, [0.30, 0.31, 0.33]);
    }
    for i in 0..3 {
        p.item(0, (-2.4 + i as f32 * 0.62, -6.95), (0.6, 1.9, 0.55), MAT_PLAIN, mul_rgb(blue, 1.4));
    }
    p.lamp(0, -1.5, 4.5);
    p.lamp(0, -1.5, -2.5);
    p.lamp(0, 7.0, 3.0);
    p.lamp(0, 7.0, -5.5);
    p.lamp(0, 7.0, -2.0);
    // Offices and briefing room above
    p.around(1, &[window(-8.5), window(-4.5), window(-1.5), window(2.5), window(5.5), window(8.5)], &[window(-4.5), window(0.5), window(5.5)], &[window(5.5), window(-5.5)], &[window(3.5), window(-3.5)]);
    p.floor(1, [0.26, 0.29, 0.34], MAT_CLOTH);
    p.wall(1, false, 1.5, (-7.5 + OUT, 7.5 - OUT), false, &[door(-4.5), door(4.5)]);
    p.wall(1, true, 0.5, (1.5 + IN, 10.5 - OUT), false, &[door(8.5)]);
    p.table(1, (5.5, 4.0), 3.6, 1.4, OAK);
    for i in 0..4 {
        p.chair(1, (4.2 + i as f32 * 0.9, 5.1), (0.0, 1.0), DARK);
        p.chair(1, (4.2 + i as f32 * 0.9, 2.9), (0.0, -1.0), DARK);
    }
    p.deco(1, (5.5, 1.0, 0.62), (2.6, 1.2, 0.04), MAT_PLAIN, [0.80, 0.81, 0.80]);
    p.desk(1, (-3.5, -3.0), 1.0);
    p.desk(1, (-3.5, 2.0), 1.0);
    p.desk(1, (5.5, -3.5), 1.0);
    // Gun rack
    p.item(1, (9.9, -6.2), (0.6, 1.9, 1.4), MAT_PLAIN, [0.10, 0.11, 0.12]);
    p.lamp(1, -3.5, 3.0);
    p.lamp(1, -3.5, -3.0);
    p.lamp(1, 5.5, 4.0);
    p.lamp(1, 5.5, -3.5);
    p.roof([0.26, 0.27, 0.29]);
    p.trim(0, (0.5, 2.62, 8.4), (4.6, 0.16, 1.7), MAT_CONCRETE, blue);
    p.trim(1, (0.0, 2.55, 7.70), (9.4, 1.25, 0.12), MAT_PLAIN, blue);
    p.sign(1, "POLICIA", v3(0.0, 2.75, 7.78), Vec3::X, 0.85, [0.80, 0.82, 0.85], false);
    // Mast on the roof
    p.trim(2, (8.5, 0.0, -5.5), (0.09, 5.5, 0.09), MAT_GUNMETAL, STEEL);
    p.trim(2, (8.5, 4.2, -5.5), (1.3, 0.05, 0.05), MAT_GUNMETAL, STEEL);
    p
}

fn hospital() -> Plan {
    let red = srgb(0.78, 0.10, 0.10);
    let mut p = Plan::new((12.5, 7.5), 2, srgb(0.93, 0.93, 0.92), MAT_CONCRETE, srgb(0.80, 0.89, 0.87), srgb(0.55, 0.66, 0.68));
    p.stairs();
    p.around(0, &[window(-10.5), window(-6.5), Op(-0.5, 3.6, 0.0, 2.6), window(5.5), window(9.5)], &[door(-3.5), window(3.5), window(8.5)], &[window(5.5)], &[window(4.5), window(-3.5)]);
    p.floor(0, [0.56, 0.60, 0.59], MAT_STONE);
    p.item(0, (-4.5, 0.5), (3.4, 1.0, 0.6), MAT_PLAIN, WHITE);
    p.deco(0, (-4.5, 1.0, 0.5), (3.5, 0.05, 0.75), MAT_PLAIN, srgb(0.30, 0.55, 0.55));
    for i in 0..5 {
        p.chair(0, (-6.4 + i as f32 * 0.65, 5.4), (0.0, 1.0), srgb(0.25, 0.50, 0.55));
    }
    p.wall(0, false, 2.5, (-7.5 + OUT, 7.5 - OUT), false, &[door(-4.5), door(4.5)]);
    p.wall(0, true, 0.5, (2.5 + IN, 12.5 - OUT), false, &[door(10.5)]);
    let blanket = srgb(0.45, 0.65, 0.72);
    for (x, z) in [(5.0f32, 2.0f32), (8.0, 2.0), (5.5, -1.0), (8.5, -1.0)] {
        p.bed(0, (x, z), 0.95, if z > 0.0 { -1.0 } else { 1.0 }, blanket);
        // Curtain and drip
        p.deco(0, (x + 1.2, 0.35, z), (0.03, 1.75, 1.9), MAT_CLOTH, srgb(0.72, 0.84, 0.82));
        p.deco(0, (x - 0.7, 0.0, z - 0.8), (0.03, 1.8, 0.03), MAT_GUNMETAL, STEEL);
        p.deco(0, (x - 0.7, 1.55, z - 0.8), (0.14, 0.22, 0.05), MAT_PLAIN, [0.75, 0.80, 0.82]);
    }
    p.item(0, (0.0, -6.95), (1.8, 1.8, 0.5), MAT_PLAIN, WHITE);
    p.lamp(0, -4.5, 3.5);
    p.lamp(0, -4.5, -3.5);
    p.lamp(0, 7.0, 4.0);
    p.lamp(0, 7.0, -4.0);
    // Ward and operating room
    p.around(1, &[window(-10.5), window(-6.5), window(-2.5), window(1.5), window(5.5), window(9.5)], &[window(-5.5), window(-1.5), window(4.5), window(8.5)], &[window(5.5), window(-5.5)], &[window(3.5), window(-3.5)]);
    p.floor(1, [0.50, 0.58, 0.57], MAT_STONE);
    p.wall(1, false, 3.5, (-7.5 + OUT, 7.5 - OUT), false, &[Op(-3.5, 2.6, 0.0, 2.35), door(4.5)]);
    p.wall(1, true, 0.5, (3.5 + IN, 12.5 - OUT), false, &[door(11.5)]);
    for i in 0..4 {
        let x = -6.5 + i as f32 * 2.6;
        p.bed(1, (x, 1.5), 0.95, -1.0, blanket);
        p.bed(1, (x, -1.5), 0.95, 1.0, blanket);
    }
    p.item(1, (8.0, -3.5), (0.8, 0.95, 2.0), MAT_PLAIN, srgb(0.35, 0.60, 0.58));
    p.deco(1, (8.0, 2.2, -3.5), (1.0, 0.12, 1.0), MAT_PLAIN, WHITE);
    p.add(1, Part::Inside, Solid::No, MAT_GLOW, v3(7.6, 2.17, -3.9), v3(8.4, 2.20, -3.1), [1.0, 0.98, 0.92]);
    p.item(1, (11.9, -6.0), (0.6, 1.3, 0.8), MAT_PLAIN, WHITE);
    p.desk(1, (7.5, 3.5), 1.0);
    p.lamp(1, -4.0, 4.0);
    p.lamp(1, -4.0, -4.0);
    p.lamp(1, 0.0, 0.0);
    p.lamp(1, 7.5, 4.0);
    p.roof([0.36, 0.36, 0.36]);
    // Canopy, name and crosses
    p.trim(0, (-0.5, 2.72, 8.9), (6.0, 0.2, 2.7), MAT_CONCRETE, WHITE);
    p.trim(1, (0.5, 2.50, 7.70), (10.6, 1.3, 0.12), MAT_PLAIN, WHITE);
    p.sign(1, "HOSPITAL", v3(0.5, 2.72, 7.78), Vec3::X, 0.85, red, false);
    for (w, h) in [(1.9f32, 0.6f32), (0.6, 1.9)] {
        p.trim(1, (9.5, 3.3 - h * 0.5, 7.72), (w, h, 0.16), MAT_PLAIN, red);
        // On the roof, for the helicopters
        p.trim(2, (5.5, 0.01, 0.0), (w * 2.4, 0.015, h * 2.4), MAT_PLAIN, red);
    }
    p
}

/// Four floors of flats.
fn flats() -> Plan {
    let mut p = Plan::new((8.5, 6.5), 4, srgb(0.60, 0.33, 0.25), MAT_STONE, srgb(0.84, 0.80, 0.72), srgb(0.80, 0.78, 0.72));
    p.stairs();
    for k in 0..4u8 {
        let f: &[Op] = if k == 0 { &[window(-6.5), Op(-1.5, 2.4, 0.0, 2.5), window(2.5), window(6.5)] } else { &[window(-6.5), window(-3.5), window(-0.5), window(2.5), window(6.5)] };
        let b: &[Op] = if k == 0 { &[door(-3.5), window(3.5)] } else { &[window(-6.5), window(-3.5), window(3.5), window(6.5)] };
        p.around(k, f, b, &[window(5.5), window(-5.5)], &[window(-3.5), window(3.5)]);
        p.floor(k, if k == 0 { [0.40, 0.38, 0.35] } else { OAK }, if k == 0 { MAT_STONE } else { MAT_WOOD });
        p.wall(k, false, 0.5, (-6.5 + OUT, 6.5 - OUT), false, &[door(-3.5), door(3.5)]);
        p.wall(k, true, 0.5, (0.5 + IN, 8.5 - OUT), false, &[]);
        let c = [srgb(0.30, 0.44, 0.36), srgb(0.50, 0.28, 0.24), srgb(0.28, 0.34, 0.52), srgb(0.55, 0.48, 0.30)][k as usize];
        p.sofa(k, (4.5, 1.5), 2.0, -1.0, c);
        p.bed(k, (7.3, 1.75), 1.0, -1.0, mul_rgb(c, 1.3));
        p.table(k, (5.5, -3.0), 1.4, 0.9, PINE);
        p.chair(k, (5.5, -3.8), (0.0, -1.0), OAK);
        p.chair(k, (5.5, -2.2), (0.0, 1.0), OAK);
        p.item(k, (2.0, -0.1), (1.8, 0.92, 0.65), MAT_PLAIN, WHITE);
        p.item(k, (7.9, -0.1), (0.7, 1.85, 0.62), MAT_PLAIN, [0.60, 0.61, 0.62]);
        p.lamp(k, 4.5, 3.5);
        p.lamp(k, 4.5, -3.0);
        p.lamp(k, -2.0, 0.0);
        if k > 0 {
            // Cornice between floors
            p.trim(k, (0.0, -0.12, 6.70), (17.4, 0.18, 0.14), MAT_CONCRETE, [0.66, 0.64, 0.58]);
        }
    }
    p.roof([0.22, 0.21, 0.21]);
    p.add(4, Part::Shell, Solid::Body, MAT_WOOD, v3(4.6, 0.0, -4.4), v3(6.4, 2.6, -2.6), srgb(0.40, 0.28, 0.18));
    p.trim(0, (-1.5, 2.62, 7.3), (3.6, 0.14, 1.5), MAT_CONCRETE, [0.66, 0.64, 0.58]);
    p.sign(0, "EDIFICIO SOL", v3(-1.5, 2.80, 7.20), Vec3::X, 0.26, [0.80, 0.76, 0.62], false);
    p
}

const BRAND: Rgb = [0.02, 0.10, 0.42];
const AMBER: Rgb = [0.82, 0.48, 0.03];

/// Shop of the filling station.
fn station() -> Plan {
    let mut p = Plan::new((6.5, 5.5), 1, srgb(0.92, 0.92, 0.90), MAT_PLAIN, srgb(0.88, 0.88, 0.84), BRAND);
    p.stairs();
    p.around(0, &[window(-4.5), door(-0.5), front(3.5, 3.6)], &[door(3.5)], &[], &[window(1.5)]);
    p.floor(0, [0.52, 0.52, 0.50], MAT_STONE);
    p.shelves(0, (0.5, -0.5), 3.0, 1.5, 41);
    p.shelves(0, (3.5, -0.5), 3.0, 1.5, 42);
    p.cooler(0, (0.4, -4.85), 2.8, 1.0);
    p.item(0, (5.75, 4.0), (0.7, 1.0, 1.6), MAT_PLAIN, BRAND);
    p.deco(0, (5.75, 1.0, 4.0), (0.35, 0.35, 0.35), MAT_PLAIN, DARK);
    p.lamp(0, 2.0, 2.0);
    p.lamp(0, 2.0, -2.5);
    p.roof([0.32, 0.32, 0.32]);
    p.trim(0, (0.0, 2.72, 5.76), (13.4, 0.62, 0.22), MAT_PLAIN, BRAND);
    p.sign(0, "NAFTA SUR", v3(0.0, 2.82, 5.90), Vec3::X, 0.42, [0.90, 0.72, 0.10], false);
    p
}

/// Roof over the pumps, on columns, and the tall sign with the prices.
fn canopy() -> Plan {
    let mut p = Plan::new((8.5, 5.5), 0, WHITE, MAT_PLAIN, WHITE, BRAND);
    for x in [-4.5f32, 4.5] {
        for z in [-3.5f32, 3.5] {
            p.add(0, Part::Shell, Solid::Body, MAT_PLAIN, v3(x - 0.2, 0.0, z - 0.2), v3(x + 0.2, 5.0, z + 0.2), WHITE);
        }
        // Island with two pumps
        p.trim(0, (x, 0.0, 0.0), (1.3, 0.14, 6.0), MAT_CONCRETE, [0.42, 0.41, 0.39]);
        for z in [-1.5f32, 1.5] {
            p.add(0, Part::Shell, Solid::Body, MAT_PLAIN, v3(x - 0.35, 0.14, z - 0.5), v3(x + 0.35, 1.75, z + 0.5), [0.75, 0.76, 0.76]);
            p.trim(0, (x, 1.75, z), (0.74, 0.28, 1.04), MAT_PLAIN, AMBER);
            for s in [-1.0f32, 1.0] {
                p.trim(0, (x + s * 0.36, 1.15, z), (0.03, 0.42, 0.72), MAT_PLAIN, DARK);
                p.trim(0, (x + s * 0.38, 0.72, z + 0.25), (0.08, 0.30, 0.10), MAT_PLAIN, BRAND);
                p.trim(0, (x + s * 0.38, 0.72, z - 0.25), (0.08, 0.30, 0.10), MAT_PLAIN, [0.50, 0.04, 0.03]);
                p.trim(0, (x + s * 0.40, 0.30, z + 0.42), (0.05, 0.75, 0.05), MAT_PLAIN, DARK);
            }
        }
    }
    let top = 5.0 - STOREY;
    p.add(1, Part::Shell, Solid::Body, MAT_PLAIN, v3(-8.5, top, -5.5), v3(8.5, top + 0.75, 5.5), WHITE);
    for (z, r) in [(5.52f32, Vec3::X), (-5.52, Vec3::NEG_X)] {
        p.trim(1, (0.0, top - 0.02, z), (17.1, 0.79, 0.08), MAT_PLAIN, BRAND);
        p.trim(1, (0.0, top + 0.08, z), (17.12, 0.10, 0.10), MAT_PLAIN, AMBER);
        p.sign(1, "NAFTA SUR", v3(0.0, top + 0.24, z + z.signum() * 0.07), r, 0.44, [0.92, 0.92, 0.90], false);
    }
    for x in [-8.52f32, 8.52] {
        p.trim(1, (x, top - 0.02, 0.0), (0.08, 0.79, 11.0), MAT_PLAIN, BRAND);
        p.trim(1, (x, top + 0.08, 0.0), (0.10, 0.10, 11.02), MAT_PLAIN, AMBER);
    }
    for x in [-4.5f32, 0.0, 4.5] {
        for z in [-2.5f32, 2.5] {
            p.add(1, Part::Shell, Solid::No, MAT_GLOW, v3(x - 0.5, top - 0.03, z - 0.5), v3(x + 0.5, top - 0.005, z + 0.5), [0.9, 0.9, 0.85]);
        }
    }
    p
}

fn burger() -> Plan {
    let red = srgb(0.76, 0.12, 0.08);
    let yellow = srgb(0.97, 0.72, 0.10);
    let mut p = Plan::new((8.5, 6.5), 1, srgb(0.93, 0.90, 0.83), MAT_PLAIN, srgb(0.93, 0.86, 0.72), red);
    p.stairs();
    p.around(0, &[window(-6.5), Op(-1.5, 2.4, 0.0, 2.5), front(3.5, 5.0)], &[door(-3.5), window(5.5)], &[], &[front(3.5, 3.4), window(-3.5)]);
    p.floor(0, [0.55, 0.50, 0.42], MAT_STONE);
    // Counter and lit menu
    p.item(0, (3.5, -0.5), (7.0, 1.05, 0.7), MAT_PLAIN, red);
    p.deco(0, (3.5, 1.05, -0.5), (7.0, 0.05, 0.85), MAT_PLAIN, [0.70, 0.69, 0.66]);
    for (n, s) in ["DOBLE", "PAPAS", "COMBO 1"].into_iter().enumerate() {
        let x = 1.6 + n as f32 * 2.1;
        p.deco(0, (x, 2.1, -1.1), (1.9, 0.75, 0.06), MAT_PLAIN, DARK);
        p.sign(0, s, v3(x, 2.32, -1.05), Vec3::X, 0.24, yellow, true);
    }
    for x in [2.5f32, 5.0] {
        p.deco(0, (x, 1.1, -0.5), (0.36, 0.30, 0.30), MAT_PLAIN, DARK);
    }
    // Kitchen
    for (x, c) in [(1.0f32, STEEL), (2.6, [0.12, 0.12, 0.13]), (7.6, STEEL)] {
        p.item(0, (x, -5.0 - 0.75), (1.4, 0.95, 0.75), MAT_GUNMETAL, c);
    }
    p.deco(0, (2.6, 2.1, -5.8), (1.8, 0.6, 0.9), MAT_GUNMETAL, STEEL);
    // Tables with benches
    for x in [2.5f32, 5.5] {
        p.table(0, (x, 3.5), 0.8, 1.2, WHITE);
        for s in [-1.0f32, 1.0] {
            p.deco(0, (x + s * 0.85, 0.0, 3.5), (0.45, 0.45, 1.2), MAT_PLAIN, red);
            p.deco(0, (x + s * 1.04, 0.45, 3.5), (0.10, 0.55, 1.2), MAT_PLAIN, yellow);
        }
    }
    p.lamp(0, -2.0, 3.5);
    p.lamp(0, 4.0, 2.0);
    p.lamp(0, 4.0, -3.5);
    p.roof([0.30, 0.28, 0.26]);
    p.trim(0, (0.0, 2.68, 6.8), (17.4, 0.55, 0.3), MAT_PLAIN, red);
    p.trim(0, (0.0, 2.60, 6.8), (17.4, 0.08, 0.34), MAT_PLAIN, yellow);
    p.sign(0, "HAMBURGUESAS", v3(1.0, 2.76, 6.97), Vec3::X, 0.40, yellow, false);
    // A burger on the roof
    let (x, z) = (4.5, 2.5);
    let bun = srgb(0.82, 0.52, 0.22);
    p.trim(1, (x, 0.0, z), (0.25, 1.1, 0.25), MAT_GUNMETAL, STEEL);
    for (y, w, h, c) in [(1.1f32, 2.6f32, 0.45f32, bun), (1.55, 2.8, 0.14, srgb(0.32, 0.58, 0.14)), (1.69, 2.65, 0.36, srgb(0.30, 0.15, 0.08)), (2.05, 2.8, 0.10, yellow), (2.15, 2.6, 0.45, bun), (2.60, 2.1, 0.30, bun), (2.90, 1.3, 0.16, bun)] {
        p.trim(1, (x, y, z), (w, h, w * 0.72), MAT_PLAIN, c);
        p.trim(1, (x, y, z), (w * 0.72, h, w), MAT_PLAIN, c);
    }
    p
}

static PLANS: LazyLock<[Plan; KINDS.len()]> = LazyLock::new(|| {
    KINDS.map(|k| match k {
        Kind::HouseA => house(false),
        Kind::HouseB => house(true),
        Kind::Market => market(),
        Kind::Police => police(),
        Kind::Hospital => hospital(),
        Kind::Flats => flats(),
        Kind::Station => station(),
        Kind::Canopy => canopy(),
        Kind::Burger => burger(),
    })
});

pub fn plan(kind: Kind) -> &'static Plan {
    &PLANS[kind as usize]
}

// ---------------------------------------------------------------------------------- meshes

/// Meshes in order: kind, floor and part. Empty ones are left out.
static MESHES: LazyLock<Vec<(Kind, u8, Part)>> = LazyLock::new(|| {
    let mut list = Vec::new();
    for kind in KINDS {
        for storey in 0..=plan(kind).storeys.max(1) {
            for part in PARTS {
                if plan(kind).pieces.iter().any(|p| p.storey == storey && p.part == part) {
                    list.push((kind, storey, part));
                }
            }
        }
    }
    list
});

pub fn count() -> usize {
    MESHES.len()
}

/// Position of a mesh among those of the town.
pub fn mesh(kind: Kind, storey: u8, part: Part) -> Option<usize> {
    MESHES.iter().position(|m| *m == (kind, storey, part))
}

pub fn build(k: usize) -> MeshData {
    let (kind, storey, part) = MESHES[k];
    let plan = plan(kind);
    let mut b = MeshBuilder::new(MAT_PLAIN);
    for p in plan.pieces.iter().filter(|p| p.storey == storey && p.part == part) {
        b.mat(p.mat);
        b.bx((p.lo + p.hi) * 0.5, p.hi - p.lo, p.col);
    }
    for w in plan.words.iter().filter(|w| w.storey == storey && (part == if w.glow { Part::Inside } else { Part::Shell })) {
        b.mat(if w.glow { MAT_GLOW } else { MAT_PLAIN });
        text(&mut b, w.s, w.at, w.right, Vec3::Y, w.h, w.col);
    }
    if part == Part::Pane { b.finish_raw() } else { b.finish() }
}

pub fn traits(k: usize) -> MeshTraits {
    MeshTraits { kind: MeshKind::Full, organic: false, casts_shadow: MESHES[k].2 == Part::Shell, water: false, shadow_mesh: None }
}

// ---------------------------------------------------------------------------------- ground

/// Half width of the two main roads and of the ring around them, and where the ring is.
pub const MAIN: f32 = 7.0;
pub const RING: f32 = 5.0;
pub const RING_X: f32 = 64.0;
pub const RING_Z: f32 = 60.0;
pub const SIDEWALK: f32 = 3.0;
const HALF: f32 = 150.0;

/// Roads as (runs along Z, center, half width, from, to).
pub const ROADS: [(bool, f32, f32, f32, f32); 6] = [
    (true, 0.0, MAIN, -HALF, HALF),
    (false, 0.0, MAIN, -HALF, HALF),
    (true, RING_X, RING, -RING_Z - RING, RING_Z + RING),
    (true, -RING_X, RING, -RING_Z - RING, RING_Z + RING),
    (false, RING_Z, RING, -RING_X - RING, RING_X + RING),
    (false, -RING_Z, RING, -RING_X - RING, RING_X + RING),
];

/// Distance to the edge of the closest road, negative on the asphalt.
pub fn road_gap(x: f32, z: f32) -> f32 {
    ROADS.iter().map(|&(along_z, c, half, from, to)| {
        let (u, w) = if along_z { (z, x) } else { (x, z) };
        ((w - c).abs() - half).max((from - u).max(u - to))
    }).fold(f32::MAX, f32::min)
}

/// Lawns, roads with their paint and sidewalks, and the paved lots: (min, max) in XZ.
pub fn ground(lots: &[(Vec2, Vec2)]) -> MeshData {
    let mut b = MeshBuilder::new(MAT_TERRAIN);
    let flat = |b: &mut MeshBuilder, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, c: Rgb| {
        b.quad([v3(x0, y, z0), v3(x0, y, z1), v3(x1, y, z1), v3(x1, y, z0)], c, Vec3::Y);
    };
    let n = 60;
    let step = 2.0 * HALF / n as f32;
    let m = b.mark();
    for i in 0..n {
        for j in 0..n {
            let (x, z) = (-HALF + i as f32 * step, -HALF + j as f32 * step);
            flat(&mut b, x, z, x + step, z + step, 0.0, WHITE);
        }
    }
    let (grass, dry) = (srgb(0.33, 0.42, 0.20), srgb(0.50, 0.47, 0.28));
    b.paint(m, |p, _, _| mul_rgb(lerp_rgb(grass, dry, smooth(0.40, 0.68, fbm3(p * 0.05 + Vec3::splat(4.0), 4))), 0.75 + 0.5 * fbm3(p * 0.3, 2)));

    b.mat(MAT_CONCRETE);
    let (asphalt, paving) = ([0.070, 0.070, 0.072], [0.30, 0.29, 0.27]);
    let tile = |b: &mut MeshBuilder, along_z: bool, c: f32, half: f32, from: f32, to: f32, y: f32, col: Rgb, len: f32| {
        let mut u = from;
        while u < to {
            let e = (u + len).min(to);
            let k = 0.85 + 0.3 * hash2(u as i32, (c + half) as i32);
            if along_z { flat(b, c - half, u, c + half, e, y, mul_rgb(col, k)) } else { flat(b, u, c - half, e, c + half, y, mul_rgb(col, k)) }
            u = e;
        }
    };
    for (z, c, half, from, to) in ROADS {
        tile(&mut b, z, c, half + SIDEWALK, from, to, 0.012, paving, 2.0);
        // Curb
        tile(&mut b, z, c, half + 0.18, from, to, 0.018, mul_rgb(paving, 1.35), 6.0);
    }
    for (z, c, half, from, to) in ROADS {
        tile(&mut b, z, c, half, from, to, 0.024, asphalt, 10.0);
    }
    for &(lo, hi) in lots {
        let mut z = lo.y;
        while z < hi.y {
            let e = (z + 4.0).min(hi.y);
            flat(&mut b, lo.x, z, hi.x, e, 0.015, mul_rgb(asphalt, 1.5 + 0.4 * hash2(z as i32, lo.x as i32)));
            z = e;
        }
    }
    // Lane paint and crosswalks
    let (yellow, white) = ([0.55, 0.40, 0.06], [0.55, 0.55, 0.52]);
    let crossings: Vec<(f32, f32, f32, f32)> = vec![(0.0, 0.0, MAIN, MAIN), (RING_X, 0.0, RING, MAIN), (-RING_X, 0.0, RING, MAIN), (0.0, RING_Z, MAIN, RING), (0.0, -RING_Z, MAIN, RING),
        (RING_X, RING_Z, RING, RING), (-RING_X, RING_Z, RING, RING), (RING_X, -RING_Z, RING, RING), (-RING_X, -RING_Z, RING, RING)];
    for (along_z, c, half, from, to) in ROADS {
        let mut u = from + 1.0;
        while u < to {
            let (x, z) = if along_z { (c, u + 1.2) } else { (u + 1.2, c) };
            if crossings.iter().all(|q| (x - q.0).abs() > q.2 + 5.5 || (z - q.1).abs() > q.3 + 5.5) {
                if along_z { flat(&mut b, c - 0.08, u, c + 0.08, u + 2.4, 0.032, yellow) } else { flat(&mut b, u, c - 0.08, u + 2.4, c + 0.08, 0.032, yellow) }
            }
            u += 4.4;
        }
        for q in &crossings {
            let (qc, qh, other) = if along_z { (q.1, q.3, q.0) } else { (q.0, q.2, q.1) };
            if (other - c).abs() > 0.1 {
                continue;
            }
            for s in [-1.0f32, 1.0] {
                let (a, e) = (qc + s * (qh + 1.0), qc + s * (qh + 3.6));
                let (a, e) = (a.min(e), a.max(e));
                let mut w = -half + 0.5;
                while a > from && e < to && w < half - 0.5 {
                    if along_z { flat(&mut b, c + w, a, c + w + 0.6, e, 0.032, white) } else { flat(&mut b, a, c + w, e, c + w + 0.6, 0.032, white) }
                    w += 1.25;
                }
            }
        }
    }
    b.finish_raw()
}

// -------------------------------------------------------------------------------- vehicles

const RUBBER: Rgb = [0.020, 0.020, 0.021];

/// Yellow bus with its engine in front, 12.4 m long: the size of the city bus.
pub fn school_bus() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let yellow = srgb(0.95, 0.62, 0.06);
    // Body, roof and hood
    b.rbox(v3(0.0, 1.55, -1.05), v3(2.8, 1.5, 10.2), 0.08, yellow);
    b.rbox(v3(0.0, 3.05, -1.05), v3(2.75, 0.45, 10.2), 0.20, yellow);
    b.rbox(v3(0.0, 1.35, 5.05), v3(2.2, 1.05, 2.2), 0.14, yellow);
    b.bx(v3(0.0, 0.62, 0.0), v3(2.5, 0.30, 12.0), RUBBER);
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 2.58, -1.05), v3(2.70, 0.80, 10.0), PANE);
    b.bx(v3(0.0, 2.45, 4.04), v3(2.45, 1.0, 0.05), PANE);
    b.bx(v3(0.0, 1.35, 6.16), v3(1.5, 0.62, 0.04), [0.015; 3]);
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        for k in 0..=10 {
            b.bx(v3(s * 1.36, 2.58, -6.0 + k as f32 * 0.99), v3(0.06, 0.84, 0.16), yellow);
        }
        b.bx(v3(s * 1.33, 2.6, 4.0), v3(0.14, 1.1, 0.14), yellow);
        b.mat(MAT_PLAIN);
        for y in [1.15f32, 1.62, 2.02] {
            b.bx(v3(s * 1.405, y, -1.05), v3(0.02, 0.07, 10.1), DARK);
        }
        text(&mut b, "ESCOLAR", v3(s * 1.418, 1.70, -1.4), v3(0.0, 0.0, -s), Vec3::Y, 0.25, DARK);
        for z in [-3.9f32, 4.6] {
            b.cyl(v3(s * 0.95, 0.52, z), v3(s * 1.42, 0.52, z), 0.52, 0.52, 18, RUBBER);
            b.cyl(v3(s * 1.40, 0.52, z), v3(s * 1.45, 0.52, z), 0.27, 0.25, 12, [0.45, 0.45, 0.44]);
        }
        // Lamps, mirrors and the red lights of the stop
        b.bx(v3(s * 0.92, 1.35, 6.17), v3(0.26, 0.26, 0.05), [0.60, 0.60, 0.54]);
        b.bx(v3(s * 1.25, 1.05, -6.18), v3(0.26, 0.46, 0.04), [0.32, 0.015, 0.012]);
        for z in [4.08f32, -6.17] {
            b.bx(v3(s * 0.95, 3.08, z), v3(0.24, 0.20, 0.06), [0.42, 0.02, 0.015]);
            b.bx(v3(s * 0.62, 3.08, z), v3(0.24, 0.20, 0.06), [0.50, 0.26, 0.02]);
        }
        b.bx(v3(s * 1.52, 2.45, 4.35), v3(0.18, 0.42, 0.06), DARK);
        b.bx(v3(s * 1.42, 2.62, 4.2), v3(0.20, 0.04, 0.30), DARK);
        b.mat(MAT_PAINT);
    }
    b.mat(MAT_PLAIN);
    for (z, r) in [(4.10f32, Vec3::X), (-6.19, Vec3::NEG_X)] {
        text(&mut b, "ESCOLAR", v3(0.0, 2.98, z), r, Vec3::Y, 0.17, DARK);
    }
    b.bx(v3(0.0, 2.5, -6.16), v3(0.9, 0.7, 0.03), PANE);
    b.bx(v3(0.0, 0.70, 6.22), v3(2.4, 0.26, 0.14), DARK);
    b.bx(v3(0.0, 0.70, -6.22), v3(2.6, 0.26, 0.10), DARK);
    // Stop sign folded on the left side
    b.bx(v3(1.44, 1.95, 2.9), v3(0.03, 0.46, 0.46), [0.50, 0.02, 0.015]);
    b.finish_grounded()
}

/// Tracked bulldozer: the blade is part of its 5.6 m.
pub fn bulldozer() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let yellow = srgb(0.93, 0.62, 0.07);
    for s in [-1.0f32, 1.0] {
        // Track around its wheels
        let x = s * 1.12;
        let (z0, z1, r) = (-1.75f32, 1.45f32, 0.46f32);
        let path = |k: usize| {
            let t = k as f32 / 36.0 * 4.0;
            let a = std::f32::consts::PI * t.fract();
            match t as u32 % 4 {
                0 => v3(x, 0.03 + r * 2.0, z0 + (z1 - z0) * t.fract()),
                1 => v3(x, 0.03 + r + a.cos() * r, z1 + a.sin() * r),
                2 => v3(x, 0.03, z1 + (z0 - z1) * t.fract()),
                _ => v3(x, 0.03 + r - a.cos() * r, z0 - a.sin() * r),
            }
        };
        b.mat(MAT_GUNMETAL);
        for k in 0..36 {
            let (p, q) = (path(k), path(k + 1));
            let turn = glam::Quat::from_rotation_arc(Vec3::Z, (q - p).normalize_or(Vec3::Z));
            b.bx_rot((p + q) * 0.5, v3(0.52, 0.09, (q - p).length() + 0.02), turn, [0.075, 0.07, 0.065]);
            if k % 2 == 0 {
                b.bx_rot((p + q) * 0.5, v3(0.54, 0.15, 0.06), turn, [0.11, 0.10, 0.09]);
            }
        }
        for (z, r) in [(z0, 0.36f32), (z1, 0.36), (-1.05, 0.17), (-0.5, 0.17), (0.05, 0.17), (0.6, 0.17)] {
            let y = if r > 0.3 { 0.49 } else { 0.25 };
            b.cyl(v3(x - 0.2, y, z), v3(x + 0.2, y, z), r, r, 16, [0.13, 0.12, 0.11]);
        }
        b.mat(MAT_PAINT);
        b.bx(v3(x, 0.52, -0.15), v3(0.34, 0.30, 2.4), mul_rgb(yellow, 0.8));
        // Arm and ram of the blade
        b.bx(v3(s * 1.46, 0.52, 0.95), v3(0.14, 0.22, 2.5), yellow);
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.55, 1.35, 1.55), v3(s * 0.55, 0.85, 2.25), 0.055, 0.04, 8, [0.42, 0.42, 0.43]);
        b.mat(MAT_PAINT);
    }
    // Hood, engine and cab
    b.rbox(v3(0.0, 1.25, 0.75), v3(1.15, 0.95, 1.9), 0.08, yellow);
    b.rbox(v3(0.0, 0.85, -0.6), v3(1.6, 0.6, 2.6), 0.05, mul_rgb(yellow, 0.85));
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 1.25, 1.71), v3(0.95, 0.75, 0.03), DARK);
    b.bx(v3(0.0, 2.05, -1.05), v3(1.42, 1.05, 1.42), PANE);
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 1.35, -1.05), v3(1.50, 0.45, 1.50), 0.04, yellow);
    b.rbox(v3(0.0, 2.65, -1.05), v3(1.72, 0.14, 1.75), 0.04, yellow);
    for (x, z) in [(-0.71f32, -1.76f32), (0.71, -1.76), (-0.71, -0.34), (0.71, -0.34)] {
        b.bx(v3(x, 2.05, z), v3(0.10, 1.1, 0.10), DARK);
    }
    b.rbox(v3(0.0, 1.0, -2.15), v3(1.5, 0.75, 0.55), 0.05, mul_rgb(yellow, 0.9));
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.36, 1.7, 0.75), v3(0.36, 2.55, 0.75), 0.07, 0.07, 10, DARK);
    // Curved blade
    let row = |x: f32| -> Vec<Vec3> {
        (0..=6).map(|k| {
            let t = k as f32 / 6.0;
            v3(x, 0.06 + t * 1.15, 2.62 - (t * std::f32::consts::PI).sin() * 0.22 + 0.10 * (1.0 - t))
        }).collect()
    };
    let (l, r) = (row(-1.65), row(1.65));
    for k in 0..6 {
        b.quad([l[k], r[k], r[k + 1], l[k + 1]], [0.40, 0.39, 0.37], Vec3::Z);
        let d = v3(0.0, 0.0, -0.07);
        b.quad([l[k] + d, r[k] + d, r[k + 1] + d, l[k + 1] + d], yellow, Vec3::NEG_Z);
    }
    for x in [-1.65f32, 1.65] {
        b.bx(v3(x, 0.63, 2.52), v3(0.05, 1.15, 0.36), yellow);
    }
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.6, 2.62, -0.15), v3(0.20, 0.14, 0.06), [0.60, 0.60, 0.54]);
        b.bx(v3(s * 0.6, 1.25, -2.44), v3(0.16, 0.12, 0.03), [0.32, 0.015, 0.012]);
    }
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_have_solid_boxes_and_light_meshes() {
        for k in 0..count() {
            let m = build(k);
            let (kind, storey, part) = MESHES[k];
            println!("{kind:?} {storey} {part:?}: {} tris", m.indices.len() / 3);
            assert!(m.vertices.len() < 60_000 && !m.indices.is_empty());
        }
        for kind in KINDS {
            for p in &plan(kind).pieces {
                assert!((p.hi - p.lo).min_element() > 0.0, "{kind:?}: {p:?}");
            }
        }
    }
}
