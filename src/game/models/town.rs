//! TOWN: buildings that can be entered. Each kind is a plan made of boxes, and both what is drawn and
//! what is solid come from it. The front is +Z and the origin is the middle of the ground floor.
//!
//! Walls run through the middle of the 1 m cells of the paths (`x` or `z` ending in .5) and doors are
//! at least 1.6 m wide, so whoever follows the paths fits everywhere.

pub mod panels;

use std::sync::LazyLock;

use glam::{Quat, Vec2, Vec3};

use super::catalog::{stock, Placed};
use super::lettering::text;
use crate::game::ids::MeshId;
use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::{MeshKind, MeshTraits};
use wiel_engine::types::*;

#[cfg(feature = "local-water-optics")]
const FLOOR_POLISHED: u8 = MAT_POLISHED_FLOOR;
#[cfg(not(feature = "local-water-optics"))]
const FLOOR_POLISHED: u8 = MAT_CONCRETE;

#[cfg(feature = "local-water-optics")]
const FLOOR_WOOD_FINE: u8 = MAT_WOOD_FINE;
#[cfg(not(feature = "local-water-optics"))]
const FLOOR_WOOD_FINE: u8 = MAT_WOOD;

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
    /// The large hospital of SIEGE.
    Mercy,
    /// Houses of SNOW TOWN, each one from its seed.
    Lodge0,
    Lodge1,
    Lodge2,
    Lodge3,
    Lodge4,
    Lodge5,
    Lodge6,
    Lodge7,
    Lodge8,
    Lodge9,
    /// The same houses without the snow, for the valley of CHIMERA OUTBREAK.
    Cabin0,
    Cabin1,
    Cabin2,
    Cabin3,
    Cabin4,
    Cabin5,
    /// Rural and industrial buildings for the map editor.
    Shed,
    Barn,
    Church,
    Factory,
}

pub const KINDS: [Kind; 10 + LODGES.len() + CABINS.len() + 4] = [Kind::HouseA, Kind::HouseB, Kind::Market, Kind::Police, Kind::Hospital, Kind::Flats, Kind::Station, Kind::Canopy, Kind::Burger, Kind::Mercy, Kind::Lodge0, Kind::Lodge1, Kind::Lodge2, Kind::Lodge3, Kind::Lodge4, Kind::Lodge5, Kind::Lodge6, Kind::Lodge7, Kind::Lodge8, Kind::Lodge9, Kind::Cabin0, Kind::Cabin1, Kind::Cabin2, Kind::Cabin3, Kind::Cabin4, Kind::Cabin5, Kind::Shed, Kind::Barn, Kind::Church, Kind::Factory];
pub const CABINS: [Kind; 6] = [Kind::Cabin0, Kind::Cabin1, Kind::Cabin2, Kind::Cabin3, Kind::Cabin4, Kind::Cabin5];
pub const LODGES: [Kind; 10] = [Kind::Lodge0, Kind::Lodge1, Kind::Lodge2, Kind::Lodge3, Kind::Lodge4, Kind::Lodge5, Kind::Lodge6, Kind::Lodge7, Kind::Lodge8, Kind::Lodge9];

/// What is drawn together.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Outer walls and roof: always.
    Shell,
    /// Floors, partitions, stairs and furniture: only with somebody looking in.
    Inside,
    /// Dark glass and closed doors, in place of the inside.
    Pane,
    /// The whole house in one mesh, from afar.
    Far,
    /// Never: the solid box of a model.
    Hidden,
    /// Never: the steps that stop bullets under a sloped roof.
    Slope,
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
    /// Flights of stairs: as many as floors, or one less where the roof is sloped and nobody goes up there.
    pub flights: u8,
    /// Height of a sloped roof whose ridge runs along X, or 0 if it is flat.
    pub gable: f32,
    /// Snow on the roof, the sills and the foot of the walls.
    snow: bool,
    pub pieces: Vec<Piece>,
    words: Vec<Word>,
    pub openings: Vec<Opening>,
    /// Every doorway, inside and outside: floor, middle, a normal (outward in the outer walls) and half width.
    pub doors: Vec<(u8, Vec2, Vec2, f32)>,
    pub well: Option<Well>,
    /// Furniture that is drawn with the inside of its floor.
    pub models: Vec<(u8, Placed)>,
    /// Tops of the tables where there may be food.
    pub tables: Vec<Vec3>,
    /// Ceiling lamps.
    pub lamps: Vec<(u8, Vec3)>,
    pub wall: (Rgb, u8),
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
const NONE: Rgb = [1.0; 3];

impl Plan {
    fn new(half: (f32, f32), storeys: u8, wall: Rgb, mat: u8, paint: Rgb, trim: Rgb) -> Self {
        Self { half: Vec2::new(half.0, half.1), storeys, flights: storeys, gable: 0.0, snow: false, pieces: Vec::new(), words: Vec::new(), openings: Vec::new(), doors: Vec::new(), well: None, models: Vec::new(), tables: Vec::new(), lamps: Vec::new(), wall: (wall, mat), paint, trim }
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
                // Not in the thickness of the walls at both ends, where its edge would show outside
                let (i0, i1) = if along_x { (u0.max(a + 2.0 * OUT), u1.min(b - 2.0 * OUT)) } else { (u0, u1) };
                if i1 - i0 > 0.01 {
                    p.add(k, Part::Inside, Solid::No, MAT_PLAIN, at(i0, y0, w0), at(i1, y1.min(STOREY - SLAB), w1), p.paint);
                }
                if p.snow && k == 0 && y0 == 0.0 {
                    // Drift against the foot of the wall
                    let h = hash2((u0 * 3.0) as i32, (line * 5.0) as i32);
                    p.add(k, Part::Shell, Solid::No, MAT_SNOW, at(u0, 0.0, line + side * half), at(u1, 0.10 + 0.10 * h, line + side * (half + 0.34 + 0.2 * h)), SNOW);
                    p.add(k, Part::Shell, Solid::No, MAT_SNOW, at(u0, 0.0, line + side * half), at(u1, 0.20 + 0.16 * h, line + side * (half + 0.14 + 0.1 * h)), SNOW);
                }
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
            if sill == 0.0 && w < 5.0 {
                let (middle, out) = if along_x { (Vec2::new(c, line), Vec2::new(0.0, side)) } else { (Vec2::new(line, c), Vec2::new(side, 0.0)) };
                self.doors.push((k, middle, out, w * 0.5));
            }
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
            if !is_door && self.snow {
                self.add(k, Part::Shell, Solid::No, MAT_SNOW, at(l - 0.04, sill + f, line + side * 0.04), at(r + 0.04, sill + f + 0.07, line + side * (OUT + 0.09)), SNOW);
            }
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
        let (n, side) = (self.flights, x0 + 2.5);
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
        if n < self.storeys {
            // The top floor has a railing around the hole
            let (side, y) = (side - 0.25, 1.0);
            self.add(n, Part::Inside, Solid::Body, MAT_WOOD, v3(side - 0.05, 0.0, lo.y), v3(side + 0.05, y, hi.y + 0.1), OAK);
            return self.add(n, Part::Inside, Solid::Body, MAT_WOOD, v3(lo.x - 0.35, 0.0, hi.y), v3(side - 0.05, y, hi.y + 0.1), OAK);
        }
        // Hut over the last one, open to the back
        let (col, mat) = self.wall;
        let top = 2.4;
        let mut put = |x: (f32, f32), z: (f32, f32), y: (f32, f32)| self.add(n, Part::Shell, Solid::Body, mat, v3(x.0, y.0, z.0), v3(x.1, y.1, z.1), col);
        put((side - OUT, side + OUT), (lo.y, hi.y + 0.65), (0.0, top));
        put((lo.x - 0.5 - OUT, lo.x - 0.5 + OUT), (lo.y, hi.y + 0.65), (0.0, top));
        put((lo.x - 0.35, side - OUT), (hi.y + 0.35, hi.y + 0.65), (0.0, top));
        put((lo.x - 0.75, side + 0.25), (lo.y - 0.15, hi.y + 0.75), (top, top + 0.14));
        if self.snow {
            self.add(n, Part::Shell, Solid::No, MAT_SNOW, v3(lo.x - 0.70, top + 0.14, lo.y - 0.10), v3(side + 0.20, top + 0.36, hi.y + 0.70), SNOW);
        }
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
        if let Some(w) = self.well.filter(|_| k <= self.flights) {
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
        self.floor(n, col, if self.snow { MAT_SNOW } else { MAT_CONCRETE });
        let Vec2 { x, y: z } = self.half;
        let ((wall, mat), trim) = (self.wall, self.trim);
        for s in [-1.0f32, 1.0] {
            for (a, b) in [((-x - OUT, s * z - OUT), (x + OUT, s * z + OUT)), ((s * x - OUT, -z + OUT), (s * x + OUT, z - OUT))] {
                self.add(n, Part::Shell, Solid::Body, mat, v3(a.0, 0.0, a.1), v3(b.0, PARAPET - 0.08, b.1), wall);
                let (mat, trim, more) = if self.snow { (MAT_SNOW, SNOW, 0.08) } else { (MAT_CONCRETE, trim, 0.0) };
                self.add(n, Part::Shell, Solid::Body, mat, v3(a.0 - 0.04, PARAPET - 0.08, a.1 - 0.04), v3(b.0 + 0.04, PARAPET + more, b.1 + 0.04), trim);
            }
        }
    }

    /// Sloped roof: what is drawn comes from `slopes`, and these are its solid steps.
    fn pitch(&mut self, h: f32) {
        let n = self.storeys;
        self.gable = h;
        self.floor(n, OAK, MAT_WOOD);
        let (x, z) = (self.half.x + OUT, self.half.y + OUT);
        for s in 0..4 {
            let (y, w) = (s as f32 * h * 0.25, z * (1.0 - (s as f32 + 0.5) * 0.25));
            self.add(n, Part::Slope, Solid::Body, MAT_PLAIN, v3(-x, y, -w), v3(x, y + h * 0.25, w), OAK);
        }
    }

    /// Lamp on the ceiling of floor `k`. It goes away with the slab that holds it.
    fn lamp(&mut self, k: u8, x: f32, z: f32) {
        self.add(k + 1, Part::Inside, Solid::No, MAT_GLOW, v3(x - 0.55, -SLAB - 0.06, z - 0.12), v3(x + 0.55, -SLAB - 0.005, z + 0.12), [0.95, 0.92, 0.80]);
        self.lamps.push((k, v3(x, (k + 1) as f32 * STOREY - 0.6, z)));
    }

    // ------------------------------------------------------------------------- furniture

    /// Model at `y` over floor `k` that stops nobody. It looks to +Z, and to +X after one quarter.
    fn put(&mut self, k: u8, mesh: MeshId, (x, y, z): (f32, f32, f32), quarter: u8, tint: Rgb) {
        self.models.push((k, Placed { mesh, at: v3(x, y + k as f32 * STOREY, z), quarter: quarter % 4, tint }));
    }

    /// Model with its solid box.
    fn stack(&mut self, k: u8, mesh: MeshId, (x, y, z): (f32, f32, f32), quarter: u8, tint: Rgb) {
        let (lo, hi) = Placed { mesh, at: v3(x, y, z), quarter, tint }.bounds();
        self.add(k, Part::Hidden, Solid::Body, MAT_PLAIN, lo, hi, tint);
        self.put(k, mesh, (x, y, z), quarter, tint);
    }

    /// Table to eat at.
    fn table(&mut self, k: u8, (x, z): (f32, f32), quarter: u8) {
        self.stand(k, MeshId::DiningTable, (x, z), quarter);
        self.tables.push(v3(x, k as f32 * STOREY + 0.75, z));
    }

    fn stand(&mut self, k: u8, mesh: MeshId, (x, z): (f32, f32), quarter: u8) {
        self.stack(k, mesh, (x, 0.0, z), quarter, NONE);
    }

    /// Chairs are walked through, so nobody gets stuck among them.
    fn chair(&mut self, k: u8, (x, z): (f32, f32), quarter: u8) {
        self.put(k, MeshId::WoodChair, (x, 0.0, z), quarter, NONE);
    }

    /// Double-sided shelves along Z, full of goods.
    fn shelves(&mut self, k: u8, (x, z): (f32, f32), n: i32, seed: i32) {
        for i in 0..n {
            let z = z + i as f32 + 0.5 - n as f32 * 0.5;
            self.stand(k, MeshId::ShopShelf, (x, z), 1);
            stock(v3(x, k as f32 * STOREY, z), 1, seed * 31 + i, |g| self.models.push((k, g)));
        }
    }

    /// Piles of boxes along Z.
    fn pallets(&mut self, k: u8, (x, z): (f32, f32), n: i32, seed: i32) {
        for i in 0..n {
            let h = hash2(seed, i);
            for level in 0..(h * 2.7) as i32 {
                self.stack(k, MeshId::PalletLoad, (x, level as f32 * 1.152, z + (i as f32 + 0.5 - n as f32 * 0.5) * 1.06), 0, [0.85 + h * 0.25; 3]);
            }
        }
    }

    /// Whoever works at it sits on the +Z side.
    fn desk(&mut self, k: u8, (x, z): (f32, f32)) {
        self.stand(k, MeshId::OfficeDesk, (x, z), 0);
        self.put(k, MeshId::Computer, (x - 0.12, 0.74, z - 0.05), 0, NONE);
        self.put(k, MeshId::SwivelChair, (x - 0.08, 0.0, z + 0.80), 2, NONE);
    }
}

fn house(wide: bool) -> Plan {
    let x = if wide { 6.5 } else { 5.5 };
    let paint = if wide { srgb(0.80, 0.82, 0.78) } else { srgb(0.86, 0.80, 0.70) };
    let mut p = Plan::new((x, 5.5), 2, srgb(0.86, 0.85, 0.82), if wide { MAT_STONE } else { MAT_PLAIN }, paint, if wide { srgb(0.35, 0.22, 0.14) } else { srgb(0.88, 0.88, 0.86) });
    p.stairs();
    // The partitions keep to the right of the stairs, which end at x - 3
    let hall = -x + 5.0;
    p.around(0, &[window(-x + 2.0), door(hall + 1.0), window(x - 2.0)], &[door(hall + 1.0), window(x - 2.0)], &[window(4.5)], &[window(-2.5), window(2.5)]);
    p.floor(0, PINE, FLOOR_WOOD_FINE);
    p.wall(0, true, -0.5, (-x + 3.0, x - OUT), false, &[Op(hall + 1.0, 2.6, 0.0, 2.35)]);
    // Living room
    p.deco(0, (x - 2.6, 0.02, 2.6), (3.0, 0.015, 2.4), MAT_CLOTH, srgb(0.52, 0.20, 0.18));
    p.stack(0, MeshId::Sofa, (x - 1.9, 0.0, 0.5), 0, [0.42, 0.55, 0.66]);
    p.stand(0, MeshId::Television, (x - 3.9, 5.1), 2);
    p.stand(0, MeshId::BroadleafPlant, (x - 0.6, 0.45), 0);
    // Kitchen (tiled floor section)
    let (kx0, kx1) = (-x + 3.0, x - OUT);
    let (kz0, kz1) = (-5.5 + OUT, -0.5 - IN);
    p.deco(0, ((kx0 + kx1) * 0.5, 0.004, (kz0 + kz1) * 0.5), (kx1 - kx0, 0.006, kz1 - kz0), FLOOR_POLISHED, [0.76, 0.78, 0.77]);
    p.stand(0, MeshId::KitchenCounter, (x - 0.50, -3.9), 3);
    p.stand(0, MeshId::Stove, (x - 0.50, -2.99), 3);
    p.stand(0, MeshId::Fridge, (x - 0.55, -1.0), 3);
    p.table(0, (x - 3.0, -2.5), 1);
    p.chair(0, (x - 3.0, -3.4), 0);
    p.chair(0, (x - 3.0, -1.6), 2);
    p.lamp(0, x - 3.0, 2.5);
    p.lamp(0, x - 3.0, -2.5);

    p.around(1, &[window(-x + 2.0), window(hall - 0.0), window(x - 2.0)], &[window(-x + 2.0), window(x - 2.0)], &[window(4.5), window(-4.5)], &[window(-3.5), window(2.5)]);
    p.floor(1, OAK, FLOOR_WOOD_FINE);
    p.wall(1, false, hall + 1.0, (-5.5 + OUT, 5.5 - OUT), false, &[door(-2.5), door(2.5)]);
    p.wall(1, true, -0.5, (hall + 1.0 + IN, x - OUT), false, &[]);
    p.stand(1, MeshId::BedDouble, (x - 1.0, 0.68), 0);
    p.stand(1, MeshId::BedSingle, (x - 0.75, -1.70), 2);
    p.stand(1, MeshId::Wardrobe, (x - 0.55, -4.75), 3);
    p.stand(1, MeshId::Wardrobe, (x - 0.55, 4.75), 3);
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
    p.floor(0, [0.50, 0.50, 0.48], FLOOR_POLISHED);
    for (n, x) in [-7.5f32, -4.5, -1.5, 1.5, 4.5, 7.5].into_iter().enumerate() {
        p.shelves(0, (x, -1.0), 7, n as i32);
        p.lamp(0, x + 1.5, -1.0);
    }
    for k in 0..15 {
        p.stand(0, MeshId::DrinksFridge, (-9.6 + k as f32 * 1.35, -8.92), 0);
    }
    // Tills
    for x in [2.5f32, 5.5, 8.5] {
        p.stand(0, MeshId::Checkout, (x, 5.5), 0);
        p.tables.push(v3(x + 0.05, 0.85, 5.9));
    }
    // Fruit
    for (x, c) in [(-7.5f32, srgb(0.85, 0.45, 0.08)), (-5.5, srgb(0.70, 0.10, 0.08)), (-3.5, srgb(0.35, 0.60, 0.12))] {
        p.stand(0, MeshId::FruitStand, (x, 5.5), 0);
        p.put(0, MeshId::FruitPile, (x, 0.555, 5.5), 0, mul_rgb(c, 1.4));
    }
    // Stock and offices above
    p.around(1, &[window(-12.5), window(-8.5), window(-4.5), window(0.5), window(4.5), window(8.5), window(12.5)], &[window(-8.5), window(-1.5), window(4.5), window(10.5)], &[window(6.5), window(-6.5)], &[window(5.5), window(-5.5)]);
    p.floor(1, [0.30, 0.30, 0.29], MAT_CONCRETE);
    p.wall(1, false, 3.5, (-9.5 + OUT, 9.5 - OUT), false, &[door(-4.5), door(5.5)]);
    p.wall(1, true, 0.5, (3.5 + IN, 14.5 - OUT), false, &[door(8.5)]);
    for (n, x) in [-6.5f32, -3.5, -0.5].into_iter().enumerate() {
        p.pallets(1, (x, 0.5), 7, 20 + n as i32);
        p.lamp(1, x + 1.5, 1.0);
    }
    for (x, z) in [(6.5f32, 4.0f32), (10.5, 4.0), (6.5, -5.0), (11.5, -5.0)] {
        p.desk(1, (x, z));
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
    p.sign(1, "SUPERMARKET", v3(0.0, 2.72, 9.80), Vec3::X, 0.95, srgb(0.80, 0.16, 0.10), false);
    p
}

fn police() -> Plan {
    let blue = srgb(0.12, 0.22, 0.42);
    let mut p = Plan::new((10.5, 7.5), 2, srgb(0.80, 0.82, 0.85), MAT_CONCRETE, srgb(0.76, 0.80, 0.84), blue);
    p.stairs();
    p.around(0, &[window(-8.5), window(-4.5), Op(0.5, 2.6, 0.0, 2.5), window(5.5), window(8.5)], &[door(-6.5), window(0.5)], &[window(5.5)], &[window(4.5)]);
    p.floor(0, [0.34, 0.36, 0.38], FLOOR_POLISHED);
    // Counter of the front desk
    p.item(0, (-1.5, 2.5), (5.0, 1.05, 0.6), MAT_WOOD, OAK);
    p.deco(0, (-1.5, 1.05, 2.5), (5.1, 0.05, 0.75), MAT_WOOD, PINE);
    p.desk(0, (-3.0, -1.5));
    p.desk(0, (0.5, -1.5));
    for z in 0..2 {
        p.chair(0, (6.5 + z as f32 * 0.7, 5.6), 2);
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
        p.stand(0, MeshId::Locker, (-2.4 + i as f32 * 0.62, -7.05), 0);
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
    for i in 0..4 {
        p.stand(1, MeshId::DiningTable, (4.15 + i as f32 * 0.902, 4.0), 1);
        p.put(1, MeshId::SwivelChair, (4.2 + i as f32 * 0.9, 0.0, 5.1), 2, NONE);
        p.put(1, MeshId::SwivelChair, (4.2 + i as f32 * 0.9, 0.0, 2.9), 0, NONE);
    }
    p.stand(1, MeshId::FilingCabinet, (-1.2, -6.95), 0);
    p.stand(1, MeshId::FilingCabinet, (-0.7, -6.95), 0);
    p.stand(1, MeshId::BroadleafPlant, (0.8, 6.8), 0);
    p.deco(1, (5.5, 1.0, 0.62), (2.6, 1.2, 0.04), MAT_PLAIN, [0.80, 0.81, 0.80]);
    p.desk(1, (-3.5, -3.0));
    p.desk(1, (-3.5, 2.0));
    p.desk(1, (5.5, -3.5));
    // Gun rack
    p.item(1, (9.9, -6.2), (0.6, 1.9, 1.4), MAT_PLAIN, [0.10, 0.11, 0.12]);
    p.lamp(1, -3.5, 3.0);
    p.lamp(1, -3.5, -3.0);
    p.lamp(1, 5.5, 4.0);
    p.lamp(1, 5.5, -3.5);
    p.roof([0.26, 0.27, 0.29]);
    p.trim(0, (0.5, 2.62, 8.4), (4.6, 0.16, 1.7), MAT_CONCRETE, blue);
    p.trim(1, (0.0, 2.55, 7.70), (9.4, 1.25, 0.12), MAT_PLAIN, blue);
    p.sign(1, "POLICE", v3(0.0, 2.75, 7.78), Vec3::X, 0.85, [0.80, 0.82, 0.85], false);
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
    p.floor(0, [0.56, 0.60, 0.59], FLOOR_POLISHED);
    p.item(0, (-4.5, 0.5), (3.4, 1.0, 0.6), MAT_PLAIN, WHITE);
    p.deco(0, (-4.5, 1.0, 0.5), (3.5, 0.05, 0.75), MAT_PLAIN, srgb(0.30, 0.55, 0.55));
    for i in 0..5 {
        p.chair(0, (-6.4 + i as f32 * 0.65, 5.4), 2);
    }
    p.wall(0, false, 2.5, (-7.5 + OUT, 7.5 - OUT), false, &[door(-4.5), door(4.5)]);
    p.wall(0, true, 0.5, (2.5 + IN, 12.5 - OUT), false, &[door(10.5)]);
    for (x, z) in [(5.0f32, 2.0f32), (8.0, 2.0), (5.5, -1.0), (8.5, -1.0)] {
        p.stand(0, MeshId::HospitalBed, (x, z), if z > 0.0 { 0 } else { 2 });
        // Curtain and drip
        p.deco(0, (x + 1.2, 0.35, z), (0.03, 1.75, 1.9), MAT_CLOTH, srgb(0.72, 0.84, 0.82));
        p.put(0, MeshId::DripStand, (x - 0.75, 0.0, z - z.signum() * 0.75), 0, NONE);
    }
    for i in 0..3 {
        p.stand(0, MeshId::Locker, (-0.62 + i as f32 * 0.62, -7.05), 0);
    }
    p.stand(0, MeshId::PottedPlant, (-7.2, 5.4), 0);
    p.lamp(0, -4.5, 3.5);
    p.lamp(0, -4.5, -3.5);
    p.lamp(0, 7.0, 4.0);
    p.lamp(0, 7.0, -4.0);
    // Ward and operating room
    p.around(1, &[window(-10.5), window(-6.5), window(-2.5), window(1.5), window(5.5), window(9.5)], &[window(-5.5), window(-1.5), window(4.5), window(8.5)], &[window(5.5), window(-5.5)], &[window(3.5), window(-3.5)]);
    p.floor(1, [0.50, 0.58, 0.57], FLOOR_POLISHED);
    p.wall(1, false, 3.5, (-7.5 + OUT, 7.5 - OUT), false, &[Op(-3.5, 2.6, 0.0, 2.35), door(4.5)]);
    p.wall(1, true, 0.5, (3.5 + IN, 12.5 - OUT), false, &[door(11.5)]);
    for i in 0..4 {
        let x = -6.5 + i as f32 * 2.6;
        p.stand(1, MeshId::HospitalBed, (x, 1.5), 0);
        p.stand(1, MeshId::HospitalBed, (x, -1.5), 2);
        p.put(1, MeshId::DripStand, (x + 0.75, 0.0, 0.75), 0, NONE);
        p.put(1, MeshId::DripStand, (x + 0.75, 0.0, -0.75), 0, NONE);
    }
    p.item(1, (8.0, -3.5), (0.8, 0.95, 2.0), MAT_PLAIN, srgb(0.35, 0.60, 0.58));
    p.deco(1, (8.0, 2.2, -3.5), (1.0, 0.12, 1.0), MAT_PLAIN, WHITE);
    p.add(1, Part::Inside, Solid::No, MAT_GLOW, v3(7.6, 2.17, -3.9), v3(8.4, 2.20, -3.1), [1.0, 0.98, 0.92]);
    p.stand(1, MeshId::FilingCabinet, (11.95, -6.0), 3);
    p.stand(1, MeshId::Washbasin, (11.95, -2.0), 3);
    p.put(1, MeshId::DripStand, (7.3, 0.0, -4.6), 0, NONE);
    p.desk(1, (7.5, 3.5));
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

/// Large hospital: a corridor from side to side on each floor, with rooms at both sides, three ways
/// in and doors between the rooms, so there is always another way around.
fn mercy() -> Plan {
    let red = srgb(0.78, 0.10, 0.10);
    let teal = srgb(0.30, 0.55, 0.55);
    let sheet = srgb(0.72, 0.84, 0.82);
    let mut p = Plan::new((17.5, 10.5), 2, srgb(0.90, 0.90, 0.88), MAT_CONCRETE, srgb(0.80, 0.88, 0.87), srgb(0.42, 0.55, 0.60));
    p.stairs();
    let (x, z) = (17.5 - OUT, 10.5 - OUT);
    p.around(
        0,
        &[window(-15.5), window(-11.5), window(-5.5), Op(-2.0, 3.6, 0.0, 2.6), window(1.5), window(5.5), window(8.5), window(12.5), window(15.5)],
        &[window(-14.5), window(-10.5), door(-3.5), window(2.5), window(6.5), window(10.5), window(14.5)],
        &[window(6.5), window(-6.5)],
        &[window(5.5), Op(0.0, 2.0, 0.0, 2.35), window(-5.5)],
    );
    p.floor(0, [0.56, 0.60, 0.59], FLOOR_POLISHED);
    p.wall(0, true, 1.5, (-14.5 + IN, x), false, &[door(-10.5), Op(-2.0, 3.6, 0.0, 2.6), door(6.5), door(13.5)]);
    p.wall(0, true, -1.5, (-14.5 + IN, x), false, &[door(-10.5), door(-3.5), door(4.5), door(12.5)]);
    p.wall(0, false, -7.5, (1.5 + IN, z), false, &[]);
    p.wall(0, false, 3.5, (1.5 + IN, z), false, &[door(7.5)]);
    p.wall(0, false, 10.5, (1.5 + IN, z), false, &[]);
    p.wall(0, false, -7.5, (-z, -1.5 - IN), false, &[door(-6.5)]);
    p.wall(0, false, 0.5, (-z, -1.5 - IN), false, &[]);
    p.wall(0, false, 8.5, (-z, -1.5 - IN), false, &[door(-7.5)]);
    // Lobby: front desk, chairs and the way to the corridor
    p.item(0, (-5.5, 4.0), (2.6, 1.0, 0.6), MAT_PLAIN, WHITE);
    p.deco(0, (-5.5, 1.0, 4.0), (2.7, 0.05, 0.75), MAT_PLAIN, teal);
    p.put(0, MeshId::Computer, (-5.6, 1.05, 4.0), 2, NONE);
    p.deco(0, (-2.0, 0.021, 6.0), (3.4, 0.006, 8.0), MAT_PLAIN, mul_rgb(teal, 0.8));
    for i in 0..4 {
        p.chair(0, (2.9, 3.2 + i as f32 * 0.7), 3);
    }
    p.stand(0, MeshId::BroadleafPlant, (-6.9, 9.8), 0);
    p.stand(0, MeshId::PottedPlant, (2.9, 9.8), 0);
    // First aid, an office, the ward and a small operating room
    for x in [4.9f32, 8.8] {
        p.stand(0, MeshId::HospitalBed, (x, 3.0), 0);
        p.deco(0, (x + 0.8, 0.35, 3.0), (0.03, 1.75, 1.9), MAT_CLOTH, sheet);
        p.put(0, MeshId::DripStand, (x - 0.7, 0.0, 2.2), 0, NONE);
    }
    p.desk(0, (13.5, 6.5));
    p.stand(0, MeshId::FilingCabinet, (11.2, 9.95), 2);
    p.stand(0, MeshId::Bookcase, (16.2, 1.78), 0);
    for x in [1.9f32, 7.2] {
        p.stand(0, MeshId::HospitalBed, (x, -3.0), 2);
        p.put(0, MeshId::DripStand, (x + 0.7, 0.0, -2.2), 0, NONE);
    }
    p.deco(0, (3.0, 0.35, -3.0), (0.03, 1.75, 1.9), MAT_CLOTH, sheet);
    p.item(0, (13.0, -6.0), (0.8, 0.95, 2.0), MAT_PLAIN, srgb(0.35, 0.60, 0.58));
    p.deco(0, (13.0, 2.2, -6.0), (1.0, 0.12, 1.0), MAT_PLAIN, WHITE);
    p.add(0, Part::Inside, Solid::No, MAT_GLOW, v3(12.6, 2.17, -6.4), v3(13.4, 2.20, -5.6), [1.0, 0.98, 0.92]);
    p.stand(0, MeshId::Washbasin, (16.95, -3.0), 3);
    for i in 0..3 {
        p.stand(0, MeshId::Locker, (-13.4 + i as f32 * 0.62, -10.05), 0);
    }
    for i in 0..2 {
        p.stand(0, MeshId::FilingCabinet, (-0.1 - i as f32 * 0.5, -10.0), 0);
    }
    // Beds left in the corridors
    p.stand(0, MeshId::HospitalBed, (10.0, 0.88), 1);
    p.stand(0, MeshId::HospitalBed, (-7.0, -0.88), 1);
    for (x, z) in [(-12.0f32, 6.0f32), (-2.0, 6.0), (7.0, 6.0), (14.0, 5.0), (-11.5, -6.0), (-3.5, -6.0), (4.5, -6.5), (13.0, -4.0), (-10.0, 0.0), (0.0, 0.0), (9.0, 0.0)] {
        p.lamp(0, x, z);
    }

    p.around(
        1,
        &[window(-15.5), window(-11.5), window(-5.5), window(-2.5), window(0.5), window(5.5), window(8.5), window(12.5), window(15.5)],
        &[window(-14.5), window(-10.5), window(-5.5), window(-2.5), window(0.5), window(5.5), window(9.5), window(14.5)],
        &[window(6.5), window(-6.5)],
        &[window(5.5), window(0.5), window(-5.5)],
    );
    p.floor(1, [0.50, 0.58, 0.57], FLOOR_POLISHED);
    p.wall(1, true, 1.5, (-14.5 + IN, x), false, &[door(-10.5), door(-2.5), door(6.5), door(13.5)]);
    p.wall(1, true, -1.5, (-14.5 + IN, x), false, &[door(-10.5), door(-2.5), door(9.5)]);
    p.wall(1, false, -7.5, (1.5 + IN, z), false, &[door(7.5)]);
    p.wall(1, false, 3.5, (1.5 + IN, z), false, &[]);
    p.wall(1, false, 10.5, (1.5 + IN, z), false, &[door(7.5)]);
    p.wall(1, false, -7.5, (-z, -1.5 - IN), false, &[]);
    p.wall(1, false, 3.5, (-z, -1.5 - IN), false, &[door(-7.5)]);
    // Two wards, one at each side of the corridor
    for (z, head) in [(3.0f32, 0u8), (-3.0, 2)] {
        for x in [-6.4f32, -4.5, -0.4, 1.7] {
            p.stand(1, MeshId::HospitalBed, (x, z), head);
            p.put(1, MeshId::DripStand, (x + 0.72, 0.0, z - z.signum() * 0.75), 0, NONE);
        }
    }
    p.desk(1, (7.0, 6.5));
    p.stand(1, MeshId::FilingCabinet, (3.95, 3.0), 1);
    p.stand(1, MeshId::HospitalBed, (16.2, 3.0), 0);
    p.stand(1, MeshId::HospitalBed, (11.6, 3.0), 0);
    // Operating theater
    p.item(1, (7.0, -6.0), (0.8, 0.95, 2.0), MAT_PLAIN, srgb(0.35, 0.60, 0.58));
    p.item(1, (13.0, -6.0), (0.8, 0.95, 2.0), MAT_PLAIN, srgb(0.35, 0.60, 0.58));
    for x in [7.0f32, 13.0] {
        p.deco(1, (x, 2.2, -6.0), (1.0, 0.12, 1.0), MAT_PLAIN, WHITE);
        p.add(1, Part::Inside, Solid::No, MAT_GLOW, v3(x - 0.4, 2.17, -6.4), v3(x + 0.4, 2.20, -5.6), [1.0, 0.98, 0.92]);
        p.put(1, MeshId::DripStand, (x - 0.8, 0.0, -7.0), 0, NONE);
    }
    p.stand(1, MeshId::Washbasin, (16.95, -3.0), 3);
    p.stand(1, MeshId::FilingCabinet, (16.95, -8.5), 3);
    p.stand(1, MeshId::HospitalBed, (3.0, 0.88), 1);
    for (x, z) in [(-12.0f32, 6.0f32), (-2.5, 6.0), (7.0, 6.0), (14.0, 6.0), (-11.5, -6.0), (-2.5, -6.0), (7.0, -3.5), (13.0, -3.5), (-10.0, 0.0), (0.0, 0.0), (10.0, 0.0)] {
        p.lamp(1, x, z);
    }
    p.roof([0.36, 0.36, 0.36]);
    for (x, z) in [(-7.0f32, -6.0f32), (-3.5, -6.0), (14.0, -7.0)] {
        p.add(2, Part::Shell, Solid::Body, MAT_PLAIN, v3(x - 0.9, 0.0, z - 0.7), v3(x + 0.9, 1.2, z + 0.7), [0.42, 0.43, 0.43]);
        p.trim(2, (x, 1.2, z), (1.1, 0.06, 1.1), MAT_PLAIN, DARK);
    }
    // Canopy over the entrance, names and crosses
    p.trim(0, (-2.0, 2.78, 12.3), (8.4, 0.34, 3.4), MAT_PLAIN, red);
    p.sign(0, "EMERGENCY", v3(-2.0, 2.83, 14.02), Vec3::X, 0.24, [0.92, 0.92, 0.90], false);
    for x in [-5.7f32, 1.7] {
        // Solid as props of the map: the building ends at its walls
        p.trim(0, (x, 0.0, 13.64), (0.28, 2.78, 0.28), MAT_PLAIN, WHITE);
    }
    p.trim(0, (0.0, 3.05, 10.67), (35.3, 0.16, 0.10), MAT_PLAIN, teal);
    p.trim(1, (-2.0, 2.55, 10.70), (18.0, 1.5, 0.14), MAT_PLAIN, WHITE);
    p.sign(1, "MERCY HOSPITAL", v3(-2.0, 2.84, 10.79), Vec3::X, 0.95, red, false);
    for (w, h) in [(2.1f32, 0.66f32), (0.66, 2.1)] {
        p.trim(1, (12.5, 3.3 - h * 0.5, 10.72), (w, h, 0.18), MAT_PLAIN, red);
        p.trim(2, (6.5, 0.01, 0.0), (w * 2.6, 0.015, h * 2.6), MAT_PLAIN, red);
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
        p.floor(k, if k == 0 { [0.40, 0.38, 0.35] } else { OAK }, if k == 0 { FLOOR_POLISHED } else { FLOOR_WOOD_FINE });
        p.wall(k, false, 0.5, (-6.5 + OUT, 6.5 - OUT), false, &[door(-3.5), door(3.5)]);
        p.wall(k, true, 0.5, (0.5 + IN, 8.5 - OUT), false, &[]);
        let c = [[0.36, 0.60, 0.48], [0.85, 0.42, 0.34], [0.38, 0.50, 0.90], [0.95, 0.78, 0.42]][k as usize];
        p.stack(k, MeshId::Sofa, (4.5, 0.0, 1.5), 0, c);
        p.stand(k, MeshId::BedSingle, (7.6, 1.75), 0);
        p.stand(k, MeshId::Bookcase, (3.0, 0.78), 0);
        p.table(k, (5.5, -3.0), 0);
        p.chair(k, (5.5, -3.7), 0);
        p.chair(k, (5.5, -2.3), 2);
        p.stand(k, MeshId::KitchenCounter, (1.8, 0.05), 2);
        p.stand(k, MeshId::Stove, (2.72, 0.05), 2);
        p.stand(k, MeshId::Fridge, (7.9, 0.02), 2);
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
    p.sign(0, "SUN BUILDING", v3(-1.5, 2.80, 7.20), Vec3::X, 0.26, [0.80, 0.76, 0.62], false);
    p
}

const BRAND: Rgb = [0.02, 0.10, 0.42];
const AMBER: Rgb = [0.82, 0.48, 0.03];

/// Shop of the filling station.
fn station() -> Plan {
    let mut p = Plan::new((6.5, 5.5), 1, srgb(0.92, 0.92, 0.90), MAT_PLAIN, srgb(0.88, 0.88, 0.84), BRAND);
    p.stairs();
    p.around(0, &[window(-4.5), door(-0.5), front(3.5, 3.6)], &[door(3.5)], &[], &[window(1.5)]);
    p.floor(0, [0.52, 0.52, 0.50], FLOOR_POLISHED);
    p.shelves(0, (0.5, -0.5), 3, 41);
    p.shelves(0, (3.5, -0.5), 3, 42);
    for i in 0..3 {
        p.stand(0, MeshId::DrinksFridge, (-0.6 + i as f32 * 1.27, -4.92), 0);
    }
    p.stand(0, MeshId::Checkout, (5.35, 4.0), 2);
    p.tables.push(v3(5.30, 0.85, 3.6));
    p.lamp(0, 2.0, 2.0);
    p.lamp(0, 2.0, -2.5);
    p.roof([0.32, 0.32, 0.32]);
    p.trim(0, (0.0, 2.72, 5.76), (13.4, 0.62, 0.22), MAT_PLAIN, BRAND);
    p.sign(0, "SOUTH GAS", v3(0.0, 2.82, 5.90), Vec3::X, 0.42, [0.90, 0.72, 0.10], false);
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
        p.sign(1, "SOUTH GAS", v3(0.0, top + 0.24, z + z.signum() * 0.07), r, 0.44, [0.92, 0.92, 0.90], false);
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
    p.floor(0, [0.55, 0.50, 0.42], FLOOR_POLISHED);
    // Counter and lit menu
    p.item(0, (3.5, -0.5), (7.0, 1.05, 0.7), MAT_PLAIN, red);
    p.deco(0, (3.5, 1.05, -0.5), (7.0, 0.05, 0.85), MAT_PLAIN, [0.70, 0.69, 0.66]);
    for (n, s) in ["DOUBLE", "FRIES", "COMBO 1"].into_iter().enumerate() {
        let x = 1.6 + n as f32 * 2.1;
        p.deco(0, (x, 2.1, -1.1), (1.9, 0.75, 0.06), MAT_PLAIN, DARK);
        p.sign(0, s, v3(x, 2.32, -1.05), Vec3::X, 0.24, yellow, true);
    }
    for x in [2.5f32, 5.0] {
        p.put(0, MeshId::Computer, (x, 1.1, -0.55), 2, NONE);
    }
    // Kitchen
    for x in [1.0f32, 2.45] {
        p.stand(0, MeshId::Grill, (x, -5.9), 0);
    }
    p.stand(0, MeshId::KitchenCounter, (7.6, -5.9), 0);
    p.stand(0, MeshId::Fridge, (6.6, -5.9), 0);
    p.deco(0, (2.6, 2.1, -5.8), (1.8, 0.6, 0.9), MAT_GUNMETAL, STEEL);
    // Tables with benches
    for x in [2.5f32, 5.5] {
        p.table(0, (x, 3.5), 1);
        p.put(0, MeshId::Booth, (x - 0.80, 0.0, 3.5), 1, NONE);
        p.put(0, MeshId::Booth, (x + 0.80, 0.0, 3.5), 3, NONE);
    }
    p.lamp(0, -2.0, 3.5);
    p.lamp(0, 4.0, 2.0);
    p.lamp(0, 4.0, -3.5);
    p.roof([0.30, 0.28, 0.26]);
    p.trim(0, (0.0, 2.68, 6.8), (17.4, 0.55, 0.3), MAT_PLAIN, red);
    p.trim(0, (0.0, 2.60, 6.8), (17.4, 0.08, 0.34), MAT_PLAIN, yellow);
    p.sign(0, "HAMBURGERS", v3(1.0, 2.76, 6.97), Vec3::X, 0.40, yellow, false);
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

const SNOW: Rgb = [0.71, 0.77, 0.85];

/// House of SNOW TOWN: size, floors, roof, walls, windows and what each floor is used for come from the seed.
fn lodge(seed: i32, snow: bool) -> Plan {
    let dice = |k: i32| hash2(seed * 13 + 5, k * 7 + 3);
    let x = 5.5 + (seed * 2 % 3) as f32;
    let z = if seed % 4 < 2 { 5.5 } else { 6.5 };
    let storeys = [2u8, 1, 2, 3, 2, 1, 3, 2, 2, 1][seed as usize % 10];
    let sloped = storeys == 1 || storeys == 2 && seed % 8 != 7;
    let (wall, mat) = [
        (srgb(0.45, 0.28, 0.17), MAT_WOOD),
        (srgb(0.50, 0.16, 0.13), MAT_WOOD),
        (srgb(0.80, 0.76, 0.68), MAT_PLAIN),
        (srgb(0.52, 0.51, 0.49), MAT_STONE),
        (srgb(0.24, 0.36, 0.42), MAT_WOOD),
        (srgb(0.62, 0.47, 0.30), MAT_WOOD),
        (srgb(0.74, 0.58, 0.36), MAT_PLAIN),
    ][seed as usize % 7];
    let paint = lerp_rgb(srgb(0.86, 0.80, 0.70), srgb(0.72, 0.78, 0.80), dice(1));
    let trim = if seed % 3 == 0 { srgb(0.24, 0.15, 0.10) } else { srgb(0.86, 0.86, 0.84) };
    let mut p = Plan::new((x, z), storeys, wall, mat, paint, trim);
    p.snow = snow;
    p.flights = storeys - sloped as u8;
    if p.flights > 0 {
        p.stairs();
    }
    // The rooms keep to the right of the stairs, which end at x - 3
    let hall = -x + 5.0;
    let way = hall + 1.0;
    let left = if p.flights > 0 { -x + 3.0 } else { -x + OUT };
    let more = |k: i32| x > 7.0 && dice(k) < 0.7;
    for k in 0..storeys {
        let n = k as i32 * 10;
        let mut f = vec![window(-x + 2.0), window(x - 2.0)];
        let mut b = vec![window(x - 2.0)];
        if k == 0 {
            f.push(door(way));
            b.push(door(way));
        } else {
            // Off the partition of the bedrooms
            f.push(window(hall));
            b.push(window(-x + 2.0));
        }
        if more(n + 11) {
            f.push(window(way + 3.5));
        }
        let mut l = vec![window(4.5)];
        if k > 0 && dice(n + 12) < 0.6 {
            l.push(window(-4.5));
        }
        // Between the furniture of that wall
        let back = match (k, seed % 3) {
            (0, 0) => -2.5,
            (0, 1) => -4.5,
            _ => -3.5,
        };
        p.around(k, &f, &b, &l, &[window(back), window(2.5)]);
        p.floor(k, if dice(n + 13) < 0.5 { PINE } else { OAK }, FLOOR_WOOD_FINE);
        p.lamp(k, x - 3.0, 2.5);
        p.lamp(k, x - 3.0, -2.5);
        if k == 0 {
            p.wall(0, true, -0.5, (left, x - OUT), false, &[Op(way, 2.6, 0.0, 2.35)]);
            match seed % 3 {
                // Living room and kitchen
                0 => {
                    p.deco(0, (x - 2.6, 0.02, 2.6), (3.0, 0.015, 2.4), MAT_CLOTH, lerp_rgb(srgb(0.52, 0.20, 0.18), srgb(0.18, 0.28, 0.42), dice(20)));
                    p.stack(0, MeshId::Sofa, (x - 1.9, 0.0, 0.5), 0, [0.42 + 0.3 * dice(21), 0.50, 0.60]);
                    p.stand(0, MeshId::Television, (x - 3.9, z - 0.4), 2);
                    p.stand(0, MeshId::KitchenCounter, (x - 0.50, -3.9), 3);
                    p.stand(0, MeshId::Stove, (x - 0.50, -2.99), 3);
                    p.stand(0, MeshId::Fridge, (x - 0.55, -1.0), 3);
                    p.table(0, (x - 3.0, -2.5), 1);
                    p.chair(0, (x - 3.0, -3.4), 0);
                    p.chair(0, (x - 3.0, -1.6), 2);
                }
                // Shop, with its stock at the back
                1 => {
                    p.shelves(0, (x - 2.5, 2.9), 2, seed);
                    p.stand(0, MeshId::DrinksFridge, (x - 0.9, 0.12), 0);
                    p.stand(0, MeshId::DrinksFridge, (x - 2.25, 0.12), 0);
                    p.pallets(0, (x - 1.0, -2.0), 2, seed);
                    p.sign(0, ["GROCERY", "HARDWARE", "BAKERY"][seed as usize / 3 % 3], v3(way, 2.52, z + OUT + 0.06), Vec3::X, 0.34, srgb(0.95, 0.90, 0.78), false);
                }
                // Office of the town, or its doctor
                _ => {
                    p.desk(0, (x - 1.9, 1.2));
                    p.stand(0, MeshId::BedSingle, (x - 0.75, -1.7), 2);
                    p.stand(0, MeshId::Wardrobe, (x - 0.55, 0.75 - z), 3);
                    p.sign(0, ["CLINIC", "POST", "RANGERS"][seed as usize / 3 % 3], v3(way, 2.52, z + OUT + 0.06), Vec3::X, 0.34, srgb(0.95, 0.90, 0.78), false);
                }
            }
            if p.flights == 0 {
                p.stand(0, MeshId::BedSingle, (-x + 0.75, -1.7), 2);
                p.stand(0, MeshId::BroadleafPlant, (-x + 0.6, 0.45), 0);
            }
            continue;
        }
        match (seed + k as i32) % 3 {
            // One open room, for storage
            0 => p.pallets(k, (x - 1.0, -0.3), 3, seed + 40),
            // Desks
            1 => {
                p.desk(k, (x - 1.9, -1.2));
                p.stand(k, MeshId::Wardrobe, (x - 0.55, z - 0.75), 3);
            }
            // Two bedrooms
            _ => {
                p.wall(k, false, way, (-z + OUT, z - OUT), false, &[door(-2.5), door(2.5)]);
                p.wall(k, true, -0.5, (way + IN, x - OUT), false, &[]);
                p.stand(k, MeshId::BedDouble, (x - 1.0, 0.68), 0);
                p.stand(k, MeshId::BedSingle, (x - 0.75, -1.70), 2);
                p.stand(k, MeshId::Wardrobe, (x - 0.55, 0.75 - z), 3);
                p.stand(k, MeshId::Wardrobe, (x - 0.55, z - 0.75), 3);
            }
        }
    }
    let top = if sloped { 2.3 + 0.9 * dice(3) } else { 0.0 };
    if sloped { p.pitch(top) } else { p.roof(if snow { SNOW } else { srgb(0.30, 0.30, 0.31) }) }
    // Chimney, against the right wall
    let (cx, cz, tall) = (x - 1.0, -1.3, if sloped { top + 0.5 } else { 1.7 });
    p.add(storeys, Part::Shell, Solid::Body, MAT_STONE, v3(cx - 0.4, 0.0, cz - 0.4), v3(cx + 0.4, tall, cz + 0.4), srgb(0.40, 0.33, 0.30));
    let (cap, white) = if snow { (MAT_SNOW, SNOW) } else { (MAT_STONE, srgb(0.27, 0.25, 0.24)) };
    p.trim(storeys, (cx, tall, cz), (0.92, 0.14, 0.92), cap, white);
    // Step and porch
    p.trim(0, (way, 0.0, z + 0.7), (2.4, 0.03, 1.3), MAT_WOOD, OAK);
    p.trim(0, (way, 2.80, z + 0.75), (2.7, 0.10, 1.3), MAT_WOOD, OAK);
    p.trim(0, (way, 2.90, z + 0.75), (2.8, if snow { 0.20 } else { 0.08 }, 1.4), cap, white);
    for s in [-1.2, 1.2] {
        p.trim(0, (way + s, 0.0, z + 1.3), (0.12, 2.80, 0.12), MAT_WOOD, OAK);
    }
    p
}

/// Small wooden tool and storage shed with a pitched timber roof.
fn shed() -> Plan {
    let wood = srgb(0.46, 0.34, 0.22);
    let paint = srgb(0.68, 0.60, 0.48);
    let mut p = Plan::new((4.5, 3.5), 1, wood, MAT_WOOD, paint, OAK);
    p.flights = 0;
    p.around(0, &[window(-2.5), Op(0.5, 2.0, 0.0, 2.35)], &[window(0.5)], &[window(0.5)], &[window(0.5)]);
    p.floor(0, PINE, MAT_WOOD);
    p.stack(0, MeshId::PalletLoad, (-2.6, 0.0, -2.5), 0, [0.92; 3]);
    p.stack(0, MeshId::PalletLoad, (2.6, 0.0, -2.5), 0, [0.85; 3]);
    p.table(0, (-0.3, -0.2), 0);
    p.chair(0, (-0.3, 0.7), 2);
    p.lamp(0, 0.0, 0.0);
    p.pitch(1.5);
    p.trim(0, (0.5, 0.0, 4.05), (2.2, 0.05, 0.9), MAT_WOOD, OAK);
    p
}

/// Two-storey red timber barn with stalls below and a hayloft above.
fn barn() -> Plan {
    let red = srgb(0.56, 0.14, 0.11);
    let trim = srgb(0.90, 0.90, 0.88);
    let paint = srgb(0.66, 0.56, 0.42);
    let mut p = Plan::new((7.5, 5.5), 2, red, MAT_WOOD, paint, trim);
    p.flights = 1;
    p.stairs();
    p.around(
        0,
        &[window(-5.5), Op(0.5, 3.2, 0.0, 2.55), window(5.5)],
        &[window(-5.5), Op(0.5, 2.6, 0.0, 2.55), window(5.5)],
        &[window(4.5)],
        &[window(-3.5), window(3.5)],
    );
    p.floor(0, PINE, MAT_WOOD);
    // Open-front stall dividers on the right side
    p.wall(0, true, -1.5, (4.5, 7.5 - OUT), false, &[]);
    p.wall(0, true, 1.5, (4.5, 7.5 - OUT), false, &[]);
    p.pallets(0, (-2.5, 0.0), 3, 7);
    p.stack(0, MeshId::PalletLoad, (5.8, 0.0, 0.0), 0, [0.95, 0.85, 0.55]);
    p.table(0, (-2.0, 3.6), 0);
    p.chair(0, (-2.0, 4.4), 2);
    p.lamp(0, 0.5, 2.5);
    p.lamp(0, 0.5, -2.5);
    p.lamp(0, 5.0, 0.0);

    // Hayloft
    p.around(
        1,
        &[window(-5.5), window(0.5), window(5.5)],
        &[window(-5.5), window(0.5), window(5.5)],
        &[window(-4.5), window(4.5)],
        &[window(-3.5), window(3.5)],
    );
    p.floor(1, OAK, FLOOR_WOOD_FINE);
    p.pallets(1, (3.0, 0.0), 4, 19);
    p.pallets(1, (-1.5, -0.5), 2, 23);
    p.lamp(1, 0.5, 2.5);
    p.lamp(1, 0.5, -2.5);

    p.pitch(3.1);
    // White corner battens (split by storey so cutaway views stay clean) and front hoist beam
    for k in 0..2u8 {
        for sx in [-7.66f32, 7.66] {
            for sz in [-5.66f32, 5.66] {
                p.trim(k, (sx, 0.0, sz), (0.18, STOREY, 0.18), MAT_WOOD, trim);
            }
        }
    }
    p.trim(1, (0.5, 3.0, 6.2), (0.24, 0.24, 1.3), MAT_WOOD, trim);
    p
}

/// Stone country church with pews, sanctuary altar, pitched roof and front bell tower.
fn church() -> Plan {
    let stone = srgb(0.84, 0.81, 0.75);
    let paint = srgb(0.88, 0.85, 0.78);
    let mut p = Plan::new((6.5, 9.5), 1, stone, MAT_STONE, paint, OAK);
    p.flights = 0;
    p.around(
        0,
        &[Op(-3.5, 1.2, 1.0, 2.55), Op(0.5, 2.6, 0.0, 2.6), Op(4.5, 1.2, 1.0, 2.55)],
        &[Op(-3.5, 1.2, 1.0, 2.55), Op(3.5, 1.2, 1.0, 2.55)],
        &[window(-6.5), window(-2.5), window(1.5), window(5.5)],
        &[window(-6.5), window(-2.5), window(1.5), window(5.5)],
    );
    p.floor(0, [0.52, 0.50, 0.46], FLOOR_POLISHED);
    // Center aisle carpet and oak wooden pews
    p.deco(0, (0.5, 0.02, 0.5), (1.8, 0.015, 14.5), MAT_CLOTH, srgb(0.54, 0.14, 0.14));
    for z in [-3.5f32, -1.5, 0.5, 2.5, 4.5] {
        for x in [-2.6f32, 3.4] {
            p.deco(0, (x, 0.44, z), (2.6, 0.08, 0.46), MAT_WOOD, OAK);
            p.deco(0, (x, 0.52, z + 0.19), (2.6, 0.48, 0.08), MAT_WOOD, OAK);
            p.deco(0, (x - 1.18, 0.0, z), (0.10, 0.52, 0.46), MAT_WOOD, OAK);
            p.deco(0, (x + 1.18, 0.0, z), (0.10, 0.52, 0.46), MAT_WOOD, OAK);
        }
    }
    // Sanctuary platform and altar
    p.deco(0, (0.0, 0.02, -7.2), (7.0, 0.14, 3.2), MAT_WOOD, OAK);
    p.stand(0, MeshId::DiningTable, (0.0, -7.4), 0);
    p.stand(0, MeshId::BroadleafPlant, (-2.6, -8.3), 0);
    p.stand(0, MeshId::BroadleafPlant, (2.6, -8.3), 0);
    p.lamp(0, 0.5, 5.0);
    p.lamp(0, 0.5, 0.0);
    p.lamp(0, 0.5, -5.0);

    p.pitch(3.4);
    // Front stone bell tower and spire rising above the gable
    let (tx, tz) = (0.0, 6.2);
    p.add(1, Part::Shell, Solid::Body, MAT_STONE, v3(tx - 1.6, 0.0, tz - 1.6), v3(tx + 1.6, 7.4, tz + 1.6), stone);
    p.trim(1, (tx, 5.5, tz + 1.62), (1.2, 1.5, 0.08), MAT_WOOD, DARK);
    p.trim(1, (tx, 5.5, tz - 1.62), (1.2, 1.5, 0.08), MAT_WOOD, DARK);
    p.trim(1, (tx + 1.62, 5.5, tz), (0.08, 1.5, 1.2), MAT_WOOD, DARK);
    p.trim(1, (tx - 1.62, 5.5, tz), (0.08, 1.5, 1.2), MAT_WOOD, DARK);
    let slate = srgb(0.24, 0.25, 0.28);
    p.trim(1, (tx, 7.4, tz), (3.6, 0.22, 3.6), MAT_STONE, OAK);
    for (k, (w, h)) in [(3.0f32, 0.9f32), (2.3, 0.9), (1.6, 0.9), (0.95, 0.9), (0.45, 0.8)].into_iter().enumerate() {
        p.trim(1, (tx, 7.62 + k as f32 * 0.88, tz), (w, h, w), MAT_PLAIN, slate);
    }
    // Cross atop the spire
    p.trim(1, (tx, 12.0, tz), (0.14, 1.6, 0.14), MAT_GUNMETAL, srgb(0.82, 0.72, 0.36));
    p.trim(1, (tx, 12.95, tz), (0.95, 0.14, 0.14), MAT_GUNMETAL, srgb(0.82, 0.72, 0.36));
    // Front stone steps
    p.trim(0, (0.5, 0.0, 10.2), (3.2, 0.08, 1.3), MAT_STONE, [0.58, 0.56, 0.52]);
    p
}

/// Two-storey brick factory with loading bays, workshop floor, foreman offices and twin smokestacks.
fn factory() -> Plan {
    let brick = srgb(0.54, 0.25, 0.20);
    let paint = srgb(0.72, 0.72, 0.70);
    let mut p = Plan::new((12.5, 8.5), 2, brick, MAT_STONE, paint, STEEL);
    p.stairs();
    p.around(
        0,
        &[window(-9.5), Op(-3.5, 3.6, 0.0, 2.65), window(1.0), Op(5.5, 3.6, 0.0, 2.65), window(9.5)],
        &[window(-8.5), window(-2.5), window(3.5), door(8.5)],
        &[window(-6.5), window(6.5)],
        &[window(-5.5), window(-0.5), window(4.5)],
    );
    p.floor(0, [0.34, 0.34, 0.33], MAT_CONCRETE);
    p.pallets(0, (-6.5, -1.0), 5, 31);
    p.pallets(0, (1.5, -1.5), 4, 37);
    p.shelves(0, (8.5, -0.5), 5, 41);
    p.item(0, (-2.5, -4.5), (2.4, 1.8, 1.6), MAT_GUNMETAL, STEEL);
    p.item(0, (5.5, -4.5), (2.4, 1.8, 1.6), MAT_GUNMETAL, STEEL);
    for (x, z) in [(-5.0f32, 3.0f32), (2.0, 3.0), (8.0, 3.0), (-5.0, -4.0), (4.0, -4.0)] {
        p.lamp(0, x, z);
    }

    // Upper floor: storage bay + foreman offices
    p.around(
        1,
        &[window(-9.5), window(-4.5), window(0.5), window(5.5), window(9.5)],
        &[window(-8.5), window(-3.5), window(1.0), window(6.5)],
        &[window(-6.5), window(6.5)],
        &[window(-5.5), window(-0.5), window(4.5)],
    );
    p.floor(1, [0.38, 0.38, 0.37], MAT_CONCRETE);
    p.wall(1, false, 3.5, (-8.5 + OUT, 8.5 - OUT), false, &[door(-4.5), door(4.5)]);
    p.pallets(1, (-4.5, 0.0), 5, 53);
    p.pallets(1, (-0.5, 0.0), 4, 59);
    p.desk(1, (7.0, 3.0));
    p.desk(1, (7.0, -3.5));
    for (x, z) in [(-4.5f32, 4.0f32), (-4.5, -4.0), (7.5, 3.0), (7.5, -3.5)] {
        p.lamp(1, x, z);
    }

    p.roof([0.24, 0.24, 0.25]);
    // Twin smokestacks on rear-right roof
    for x in [6.5f32, 9.0] {
        p.add(2, Part::Shell, Solid::Body, MAT_STONE, v3(x - 0.7, 0.0, -4.7), v3(x + 0.7, 7.6, -3.3), brick);
        p.trim(2, (x, 7.6, -4.0), (1.56, 0.35, 1.56), MAT_GUNMETAL, DARK);
    }
    // Rooftop ventilation housings
    for z in [-2.8f32, 2.8] {
        p.add(2, Part::Shell, Solid::Body, MAT_GUNMETAL, v3(-2.0, 0.0, z - 0.9), v3(2.0, 1.2, z + 0.9), STEEL);
    }
    // Industrial fascia and sign
    p.trim(1, (0.0, 2.55, 8.72), (10.5, 1.25, 0.14), MAT_GUNMETAL, DARK);
    p.sign(1, "FACTORY", v3(0.0, 2.75, 8.80), Vec3::X, 0.85, srgb(0.92, 0.86, 0.72), false);
    p
}

/// Snow on a flat roof, by squares of a meter: one large square would be as dark in the middle as next to the parapet.
fn roof_snow(b: &mut MeshBuilder, plan: &Plan) {
    let e = plan.half - OUT;
    let y = plan.storeys as f32 * STOREY;
    let (nx, nz) = ((e.x * 2.0).round() as i32, (e.y * 2.0).round() as i32);
    let at = |i: i32, j: i32| {
        let (u, w) = (i as f32 / nx as f32, j as f32 / nz as f32);
        let edge = (u.min(1.0 - u) * 2.0 * e.x).min(w.min(1.0 - w) * 2.0 * e.y);
        v3((u * 2.0 - 1.0) * e.x, y + 0.02 + 0.16 * smooth(0.9, 0.0, edge) + 0.03 * hash2(i, j), (w * 2.0 - 1.0) * e.y)
    };
    b.mat(MAT_SNOW);
    for i in 0..nx {
        for j in 0..nz {
            let mid = (at(i, j) + at(i + 1, j + 1)) * 0.5;
            // The stairs and their hut
            if plan.well.is_some_and(|w| mid.x < w.hi.x + 0.8 && mid.z > w.lo.y - 0.9 && mid.z < w.hi.y + 0.9) {
                continue;
            }
            b.quad([at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)], SNOW, Vec3::Y);
        }
    }
}

/// Sloped roof of a plan: gables, boards, the snow over them and icicles. `far` is the color of the
/// gables when it is seen from afar, without the icicles.
fn slopes(b: &mut MeshBuilder, plan: &Plan, far: Option<Rgb>) {
    let (y, h) = (plan.storeys as f32 * STOREY, plan.gable);
    let (x, z) = (plan.half.x + OUT, plan.half.y + OUT);
    let (col, mat) = (far.unwrap_or(plan.wall.0), plan.wall.1);
    b.mat(mat);
    for s in [-1.0f32, 1.0] {
        b.tri(v3(s * x, y, -z), v3(s * x, y, z), v3(s * x, y + h, 0.0), col, Vec3::X * s);
        b.mat(MAT_PLAIN);
        b.bx(v3(s * x, y + h * 0.36, 0.0), v3(0.10, 0.9, 0.9), plan.trim);
        b.bx(v3(s * (x + 0.03), y + h * 0.36, 0.0), v3(0.08, 0.72, 0.72), PANE);
        b.mat(mat);
    }
    let long = (z * z + h * h).sqrt();
    let (reach, wide) = (long + 0.65, 2.0 * x + 1.0);
    for s in [-1.0f32, 1.0] {
        let tilt = Quat::from_rotation_x(s * (h / z).atan());
        let (down, up) = (tilt * v3(0.0, 0.0, s), tilt * Vec3::Y);
        let ridge = v3(0.0, y + h, 0.0);
        b.mat(MAT_WOOD);
        b.bx_rot(ridge + down * reach * 0.5 + up * 0.06, v3(wide, 0.14, reach), tilt, OAK);
        if !plan.snow {
            // Rows of shingles, each one over the next
            let tone = lerp_rgb(srgb(0.25, 0.20, 0.18), srgb(0.22, 0.25, 0.28), hash2(plan.half.x as i32, plan.storeys as i32));
            let rows = (reach / 0.55).ceil();
            for i in 0..rows as i32 {
                let at = ridge + down * ((i as f32 + 0.5) * reach / rows) + up * 0.165;
                b.bx_rot(at, v3(wide + 0.04, 0.05, reach / rows + 0.04), tilt * Quat::from_rotation_x(s * 0.05), mul_rgb(tone, 0.85 + 0.3 * hash2(i, 7)));
            }
            continue;
        }
        b.mat(MAT_SNOW);
        if far.is_some() {
            b.bx_rot(ridge + down * (reach * 0.5 - 0.05) + up * 0.25, v3(wide + 0.04, 0.26, reach + 0.10), tilt, SNOW);
            continue;
        }
        b.rbox_rot(ridge + down * (reach * 0.5 - 0.05) + up * 0.25, v3(wide + 0.04, 0.26, reach + 0.10), tilt, 0.09, SNOW);
        b.mat(MAT_ICE);
        let eave = ridge + down * reach;
        for i in 0..(wide * 2.2) as i32 {
            let r = hash2(i, (plan.half.x * 7.0 + s * 3.0) as i32 + plan.storeys as i32 * 31);
            if r > 0.35 {
                let at = eave + v3((i as f32 + r) / 2.2 - wide * 0.5, 0.0, 0.0);
                b.cyl(at, at - Vec3::Y * (0.12 + 0.50 * r * r), 0.028, 0.003, 4, [0.55, 0.72, 0.84]);
            }
        }
    }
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
        Kind::Mercy => mercy(),
        Kind::Cabin0 | Kind::Cabin1 | Kind::Cabin2 | Kind::Cabin3 | Kind::Cabin4 | Kind::Cabin5 => lodge(k as i32 - Kind::Cabin0 as i32, false),
        Kind::Shed => shed(),
        Kind::Barn => barn(),
        Kind::Church => church(),
        Kind::Factory => factory(),
        _ => lodge(k as i32 - Kind::Lodge0 as i32, true),
    })
});

/// Corners of what is solid of a building that looks to +Z, with its place in the middle.
pub fn footprint(kind: Kind) -> (Vec2, Vec2) {
    static ALL: LazyLock<Vec<(Vec2, Vec2)>> = LazyLock::new(|| {
        let whole = |k: &Kind| {
            plan(*k).pieces.iter().filter(|q| q.solid != Solid::No).fold((Vec2::ZERO, Vec2::ZERO), |(lo, hi), q| (lo.min(Vec2::new(q.lo.x, q.lo.z)), hi.max(Vec2::new(q.hi.x, q.hi.z))))
        };
        KINDS.iter().map(whole).collect()
    });
    ALL[kind as usize]
}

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
        if plan(kind).snow {
            list.push((kind, 0, Part::Far));
        }
    }
    list
});

pub fn count() -> usize {
    MESHES.len() + panels::count()
}

/// Color of the outer face of a wall of `shell` that looks to `out`, between two heights, with the shade that was baked in
/// its vertices.
fn shade(shell: &MeshData, plan: &Plan, out: Vec3, (y0, y1): (f32, f32)) -> Rgb {
    let face = (plan.half + OUT).dot(Vec2::new(out.x.abs(), out.z.abs()));
    let (mut sum, mut area) = (Vec3::ZERO, 0.0);
    for t in shell.indices.chunks_exact(3) {
        let v = [0, 1, 2].map(|k| &shell.vertices[t[k] as usize]);
        let p = v.map(|v| Vec3::from(v.position));
        let there = |p: Vec3| (p.dot(out) - face).abs() < 0.005 && p.y > y0 - 0.01 && p.y < y1 + 0.01;
        let cross = (p[1] - p[0]).cross(p[2] - p[0]);
        if v[0].color[3] == plan.wall.1 && p.into_iter().all(there) && cross.dot(out) > 0.0 {
            let a = cross.length();
            sum += v.map(|v| Vec3::from([0, 1, 2].map(|c| v.color[c] as f32 / 255.0))).iter().sum::<Vec3>() * (a / 3.0);
            area += a;
        }
    }
    if area > 0.0 { (sum / area).to_array() } else { plan.wall.0 }
}

/// The house from afar, all its floors at once: a box with its windows where they are, painted over the walls, and what
/// sticks out enough to be seen. It leaves out the frames, the sills, the icicles and the letters.
fn far(kind: Kind, plan: &Plan) -> MeshData {
    let n = plan.storeys;
    let face = plan.half + OUT;
    let mat = plan.wall.1;
    let mut b = MeshBuilder::new(mat);
    let shells: Vec<_> = (0..n).filter_map(|k| mesh(kind, k, Part::Shell).map(build)).collect();
    for out in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let (middle, side) = (out * v3(face.x, 0.0, face.y), out.cross(Vec3::Y) * v3(face.x, 0.0, face.y));
        let tones: Vec<Rgb> = shells.iter().enumerate().map(|(k, shell)| shade(shell, plan, out, (k as f32 * STOREY, (k + 1) as f32 * STOREY))).collect();
        for k in 0..tones.len() {
            let at = |s: f32, k: usize| middle + side * s + Vec3::Y * k as f32 * STOREY;
            let m = b.mark();
            b.quad([at(-1.0, k), at(1.0, k), at(1.0, k + 1), at(-1.0, k + 1)], WHITE, out);
            // From one floor to the next little by little
            b.paint(m, |p, _, _| {
                let next = if p.y > (k as f32 + 0.5) * STOREY { k + 1 } else { k.saturating_sub(1) };
                lerp_rgb(tones[k], tones[next.min(tones.len() - 1)], 0.5)
            });
        }
    }
    // The roof with its hut and its chimney, and the porch and the drifts of below
    let bulky = |p: &&Piece| p.storey == n && p.part != Part::Inside || p.storey == 0 && p.solid == Solid::No && p.mat != MAT_PLAIN && (p.hi - p.lo).max_element() > 1.65;
    for p in plan.pieces.iter().filter(|p| matches!(p.part, Part::Shell | Part::Pane)).filter(bulky) {
        b.mat(p.mat);
        // A bit of the shade that corners have from near
        let dim = if p.mat == MAT_SNOW { 1.0 } else { 0.75 };
        b.bx((p.lo + p.hi) * 0.5, p.hi - p.lo, mul_rgb(p.col, dim));
    }
    if plan.gable > 0.0 {
        let top = n as f32 * STOREY;
        let col = mesh(kind, n, Part::Shell).map(build).map(|shell| shade(&shell, plan, Vec3::X, (top, top + plan.gable)));
        slopes(&mut b, plan, col);
    }
    // Far enough from each other for the depth of a distant pixel
    let mut paint = |lo: Vec3, hi: Vec3, out: Vec2, off: f32, mat: u8, col: Rgb| {
        b.mat(mat);
        let at = if out.x != 0.0 {
            let x = out.x * (face.x + off);
            [v3(x, lo.y, lo.z), v3(x, lo.y, hi.z), v3(x, hi.y, hi.z), v3(x, hi.y, lo.z)]
        } else {
            let z = out.y * (face.y + off);
            [v3(lo.x, lo.y, z), v3(hi.x, lo.y, z), v3(hi.x, hi.y, z), v3(lo.x, hi.y, z)]
        };
        b.quad(at, col, v3(out.x, 0.0, out.y));
    };
    for o in &plan.openings {
        paint(o.lo, o.hi, o.out, 0.03, MAT_PLAIN, plan.trim);
        for p in plan.pieces.iter().filter(|p| p.part == Part::Pane && p.storey == o.storey) {
            // The glass or the door of this hole, and its curtain
            let c = (p.lo + p.hi) * 0.5;
            if c.cmpge(o.lo).all() && c.cmple(o.hi).all() {
                // They are in the shade of the wall
                paint(p.lo, p.hi, o.out, if p.mat == MAT_CLOTH { 0.09 } else { 0.06 }, p.mat, mul_rgb(p.col, 0.7));
            }
        }
        if plan.snow && !o.door {
            paint(o.lo, v3(o.hi.x, o.lo.y + 0.12, o.hi.z), o.out, 0.12, MAT_SNOW, SNOW);
        }
    }
    b.finish_raw()
}

/// Position of a mesh among those of the town.
pub fn mesh(kind: Kind, storey: u8, part: Part) -> Option<usize> {
    MESHES.iter().position(|m| *m == (kind, storey, part))
}

pub fn build(k: usize) -> MeshData {
    if let Some(k) = k.checked_sub(MESHES.len()) {
        return panels::build(k);
    }
    let (kind, storey, part) = MESHES[k];
    let plan = plan(kind);
    if part == Part::Far {
        return far(kind, plan);
    }
    let mut b = MeshBuilder::new(MAT_PLAIN);
    for p in plan.pieces.iter().filter(|p| p.storey == storey && p.part == part) {
        b.mat(p.mat);
        b.bx((p.lo + p.hi) * 0.5, p.hi - p.lo, p.col);
    }
    for w in plan.words.iter().filter(|w| w.storey == storey && (part == if w.glow { Part::Inside } else { Part::Shell })) {
        b.mat(if w.glow { MAT_GLOW } else { MAT_PLAIN });
        text(&mut b, w.s, w.at, w.right, Vec3::Y, w.h, w.col);
    }
    if plan.gable > 0.0 && storey == plan.storeys && part == Part::Shell {
        slopes(&mut b, plan, None);
    }
    if part == Part::Pane {
        return b.finish_raw();
    }
    let mut mesh = b.finish();
    if plan.snow && plan.gable == 0.0 && storey == plan.storeys && part == Part::Shell {
        let mut b = MeshBuilder::new(MAT_SNOW);
        roof_snow(&mut b, plan);
        let (more, first) = (b.finish_raw(), mesh.vertices.len() as u16);
        mesh.indices.extend(more.indices.iter().map(|i| i + first));
        mesh.vertices.extend(more.vertices);
    }
    mesh
}

pub fn traits(k: usize) -> MeshTraits {
    if let Some(k) = k.checked_sub(MESHES.len()) {
        return panels::traits(k);
    }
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

/// Road as (runs along Z, center, half width, from, to).
pub type Road = (bool, f32, f32, f32, f32);

pub const ROADS: [Road; 6] = [
    (true, 0.0, MAIN, -HALF, HALF),
    (false, 0.0, MAIN, -HALF, HALF),
    (true, RING_X, RING, -RING_Z - RING, RING_Z + RING),
    (true, -RING_X, RING, -RING_Z - RING, RING_Z + RING),
    (false, RING_Z, RING, -RING_X - RING, RING_X + RING),
    (false, -RING_Z, RING, -RING_X - RING, RING_X + RING),
];

/// Streets of SIEGE: the avenue ends in front of the hospital, and four streets go around it.
pub const SIEGE_ROADS: [Road; 5] = [
    (true, 0.0, MAIN, 24.0, HALF),
    (false, 30.0, 6.0, -HALF, HALF),
    (false, -30.0, 6.0, -HALF, HALF),
    (true, 42.0, 6.0, -HALF, HALF),
    (true, -42.0, 6.0, -HALF, HALF),
];

/// Distance to the edge of the closest road, negative on the asphalt.
pub fn road_gap(x: f32, z: f32) -> f32 {
    ROADS.iter().map(|&(along_z, c, half, from, to)| {
        let (u, w) = if along_z { (z, x) } else { (x, z) };
        ((w - c).abs() - half).max((from - u).max(u - to))
    }).fold(f32::MAX, f32::min)
}

/// Lawns, or slabs in a `city`, roads with their paint and sidewalks, and the paved lots: (min, max) in XZ.
pub fn ground(roads: &[Road], city: bool, lots: &[(Vec2, Vec2)]) -> MeshData {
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
    let (grass, dry) = if city { ([0.20, 0.20, 0.195], [0.26, 0.255, 0.24]) } else { (srgb(0.33, 0.42, 0.20), srgb(0.50, 0.47, 0.28)) };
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
    for (z, c, half, from, to) in roads.iter().copied() {
        tile(&mut b, z, c, half + SIDEWALK, from, to, 0.012, paving, 2.0);
        // Curb
        tile(&mut b, z, c, half + 0.18, from, to, 0.018, mul_rgb(paving, 1.35), 6.0);
    }
    for (z, c, half, from, to) in roads.iter().copied() {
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
    let mut crossings: Vec<(f32, f32, f32, f32)> = Vec::new();
    for v in roads.iter().filter(|r| r.0) {
        for h in roads.iter().filter(|r| !r.0 && (v.3..=v.4).contains(&r.1) && (r.3..=r.4).contains(&v.1)) {
            crossings.push((v.1, h.1, v.2, h.2));
        }
    }
    for (along_z, c, half, from, to) in roads.iter().copied() {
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
            println!("{:?}: {} tris", MESHES.get(k), m.indices.len() / 3);
            assert!(m.vertices.len() < 60_000 && !m.indices.is_empty());
        }
        for kind in KINDS {
            for p in &plan(kind).pieces {
                assert!((p.hi - p.lo).min_element() > 0.0, "{kind:?}: {p:?}");
            }
        }
    }

    /// From afar a house is one light mesh that fills the same place, so that the change does not show.
    #[test]
    fn far_houses_are_light_and_as_big_as_the_whole_ones() {
        let around = |ids: &[usize]| {
            let mut list = ids.iter().flat_map(|&k| build(k).vertices).map(|v| Vec3::from(v.position)).collect::<Vec<_>>();
            let first = list.pop().unwrap();
            list.into_iter().fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)))
        };
        for kind in LODGES {
            let far = mesh(kind, 0, Part::Far).unwrap();
            let whole: Vec<_> = (0..=plan(kind).storeys).flat_map(|s| [mesh(kind, s, Part::Shell), mesh(kind, s, Part::Pane)]).flatten().collect();
            let tris = |k: usize| build(k).indices.len() / 3;
            let all: usize = whole.iter().map(|&k| tris(k)).sum();
            println!("{kind:?}: {} tris against {all} in {} meshes", tris(far), whole.len());
            assert!(tris(far) * 2 < all);
            let ((a, b), (c, d)) = (around(&[far]), around(&whole));
            assert!((a - c).abs().max_element() < 0.3 && (b - d).abs().max_element() < 0.3, "{kind:?}: {a} {b} against {c} {d}");
        }
    }

    /// Models keep within the walls and under the ceiling, out of partitions, stairs and each other.
    #[test]
    fn furniture_stands_inside_and_apart() {
        for kind in KINDS {
            let p = plan(kind);
            println!("{kind:?}: {} models", p.models.len());
            assert_eq!(p.models.is_empty(), p.storeys == 0, "{kind:?}");
            for (k, m) in &p.models {
                let (lo, hi) = m.bounds();
                let (floor, e) = (*k as f32 * STOREY, p.half - OUT + 0.01);
                assert!(lo.x > -e.x && hi.x < e.x && lo.z > -e.y && hi.z < e.y && lo.y > floor - 0.01 && hi.y < floor + STOREY - SLAB, "{kind:?} {k}: {m:?}");
            }
            let bodies: Vec<_> = p.pieces.iter().filter(|q| q.solid != Solid::No).collect();
            for (i, a) in bodies.iter().enumerate().filter(|a| a.1.part == Part::Hidden) {
                for (_, b) in bodies.iter().enumerate().filter(|b| b.0 < i || b.1.part != Part::Hidden) {
                    let deep = (a.hi.min(b.hi) - a.lo.max(b.lo)).min_element();
                    assert!(deep < 0.05, "{kind:?} {}: {a:?} runs {deep} into {b:?}", a.storey);
                }
            }
        }
    }
}
