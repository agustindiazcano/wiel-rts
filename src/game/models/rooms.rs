//! Insides and roofs of the buildings of BIG CITY. Nothing here is a mesh: a floor is a list of boxes
//! made from a seed when somebody goes in, and forgotten afterwards. Floors and windows are those
//! of the facade. Local axes: the front looks to +Z, `x` runs along it and `y` = 0 is the ground.

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::mesh::builder::{hash2, mul_rgb, Rgb};

use super::city_meshes::{model, MODELS};
use super::{bigcity, downtown};
use crate::game::ids::MeshId;

/// Meters between the facade and the inner face of the walls: windows are set back into them.
pub const WALL: f32 = 0.6;
/// Half width and height of the front door.
pub const DOOR: (f32, f32) = (0.75, 2.3);
const SLAB: f32 = 0.2;
/// Width of the stairs and of the hall beside them.
const WELL: f32 = 1.7;
const HALL: f32 = 1.8;
/// Boxes of a floor, at most.
pub const PIECES: usize = 1200;
const LAMPS: usize = 8;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Usage {
    Homes,
    Offices,
    House,
    Store,
    Lobby,
    Depot,
}

/// Flat roof where somebody can stand, in the measures of the model.
#[derive(Clone, Debug)]
pub struct Roof {
    pub y: f32,
    /// Inside the parapet.
    pub lo: Vec2,
    pub hi: Vec2,
    /// What stands on it.
    pub blocks: Vec<(Vec2, Vec2)>,
    /// In front of the door of the stairs.
    pub hatch: Vec2,
}

/// How a model is inside.
pub struct Style {
    pub mesh: MeshId,
    /// First floor over the street (or over the podium), floor to floor, and how many there are.
    first: f32,
    storey: f32,
    upper: u8,
    /// The street floor belongs to it, at this height. Towers start over their podium.
    street: Option<f32>,
    /// Windows of each side: front, right, back and left.
    cols: [u8; 4],
    /// Width, sill and height of a window.
    win: (f32, f32, f32),
    /// Middle of the front door.
    pub door: f32,
    pub usage: Usage,
    /// Ceiling of the last floor.
    top: f32,
    pub roof: Option<Roof>,
}

/// Roof made by `downtown::roof`, with a water tank at `tank`.
fn flat_roof(size: Vec3, y: f32, seed: i32, tank: Option<(f32, f32)>) -> Option<Roof> {
    let (w, d) = (size.x, size.z);
    let around = |x: f32, z: f32, sx: f32, sz: f32| (Vec2::new(x - sx * 0.5, z - sz * 0.5), Vec2::new(x + sx * 0.5, z + sz * 0.5));
    let mut blocks = vec![around(w * 0.24, -d * 0.62, 2.8, 3.4)];
    blocks.extend((0..4).map(|k| around((hash2(k, seed) - 0.6) * w * 0.7, -d * (0.2 + 0.6 * hash2(seed, k + 9)), 1.5, 1.1)));
    blocks.extend((0..2).map(|k| around(-w * 0.5 + 1.2 + k as f32 * w * 0.4, -d + 0.9, 1.0, 0.8)));
    blocks.extend(tank.map(|(x, z)| around(x, z, 3.0, 3.0)));
    Some(Roof { y, lo: Vec2::new(-w * 0.5 + 0.34, -d + 0.34), hi: Vec2::new(w * 0.5 - 0.34, -0.34), blocks, hatch: Vec2::new(w * 0.24, -d * 0.62 + 2.4) })
}

/// Terrace around something of half size `core`.
fn terrace(y: f32, half: Vec2, core: (Vec2, Vec2), hatch: Vec2) -> Option<Roof> {
    Some(Roof { y, lo: -half, hi: half, blocks: vec![core], hatch })
}

static STYLES: std::sync::LazyLock<Vec<Style>> = std::sync::LazyLock::new(|| {
    use downtown::{AD_BLOCK, BROWNSTONE, DECO, MASONRY, OFFICE, TENEMENT, TOWER_SLAB};
    let v = Vec2::new;
    let house = |mesh, door| Style { mesh, first: 3.0, storey: 2.65, upper: 1, street: Some(0.35), cols: [4, 3, 4, 3], win: (1.0, 0.75, 1.35), door, usage: Usage::House, top: 5.6, roof: None };
    let slab_box = (v(2.0 - TOWER_SLAB.x * 0.25, -TOWER_SLAB.z * 0.25), v(2.0 + TOWER_SLAB.x * 0.25, TOWER_SLAB.z * 0.25));
    vec![
        Style { mesh: MeshId::Tenement, first: 4.6, storey: 3.4, upper: 5, street: Some(0.0), cols: [6, 3, 3, 3], win: (1.15, 0.75, 1.95), door: -1.60, usage: Usage::Homes, top: 21.4, roof: flat_roof(TENEMENT, 21.6, 5, Some((-4.2, -5.2))) },
        Style { mesh: MeshId::Brownstone, first: 4.4, storey: 3.5, upper: 4, street: Some(0.0), cols: [5, 3, 3, 3], win: (1.2, 0.7, 2.1), door: 1.1, usage: Usage::Homes, top: 18.2, roof: flat_roof(BROWNSTONE, 18.4, 8, None) },
        Style { mesh: MeshId::Masonry, first: 5.6, storey: 3.6, upper: 8, street: Some(0.0), cols: [10, 8, 10, 8], win: (1.25, 0.8, 2.1), door: -1.35, usage: Usage::Offices, top: 34.6, roof: flat_roof(MASONRY, 35.0, 12, Some((-6.0, -9.0))) },
        Style {
            mesh: MeshId::OfficeRibs, first: 6.5, storey: 3.7, upper: 15, street: Some(0.0), cols: [6, 4, 6, 4], win: (4.5, 1.15, 2.2), door: 2.5, usage: Usage::Offices, top: 62.0,
            roof: Some(Roof {
                y: 62.9, lo: v(-OFFICE.x * 0.5 + 0.35, -OFFICE.z + 0.35), hi: v(OFFICE.x * 0.5 - 0.35, -0.35),
                blocks: vec![(v(1.0 - OFFICE.x * 0.3, -OFFICE.z * 0.75), v(1.0 + OFFICE.x * 0.3, -OFFICE.z * 0.25)), (v(-10.9, -4.9), v(-2.8, -3.1))],
                hatch: v(4.0, -4.1),
            }),
        },
        Style { mesh: MeshId::AdBlock, first: 4.0, storey: 3.5, upper: 6, street: Some(0.0), cols: [0, 6, 9, 6], win: (1.5, 0.9, 1.9), door: -2.0, usage: Usage::Homes, top: 24.8, roof: flat_roof(AD_BLOCK, 25.0, 15, Some((7.0, -13.0))) },
        Style { mesh: MeshId::Podium, first: 5.3, storey: 3.2, upper: 1, street: Some(0.0), cols: [12; 4], win: (2.6, 0.02, 2.25), door: 0.0, usage: Usage::Lobby, top: 8.3, roof: terrace(8.5, v(19.4, 19.4), (Vec2::ZERO, Vec2::ZERO), v(0.0, 18.3)) },
        Style { mesh: MeshId::SkylineSlab, first: 9.2, storey: 4.0, upper: 22, street: None, cols: [5; 4], win: (4.9, 0.8, 2.5), door: 0.0, usage: Usage::Offices, top: 97.2, roof: terrace(100.0, v(14.9, 12.9), slab_box, v(2.0, 7.4)) },
        Style { mesh: MeshId::TowerTall, first: 10.1, storey: 4.0, upper: 11, street: None, cols: [8; 4], win: (1.9, 0.8, 2.4), door: 0.0, usage: Usage::Offices, top: 54.1, roof: terrace(56.55, v(13.4, 12.4), (v(-10.2, -9.2), v(10.2, 9.2)), v(0.0, 10.2)) },
        Style { mesh: MeshId::SkylineDeco, first: 11.7, storey: 3.5, upper: 11, street: None, cols: [14; 4], win: (1.15, 0.5, 2.3), door: 0.0, usage: Usage::Homes, top: 50.2, roof: terrace(DECO.y * 52.0 / 140.0, v(16.9, 16.9), (v(-14.1, -14.1), v(14.1, 14.1)), v(0.0, 15.0)) },
        Style { mesh: MeshId::TowerGlass, first: 11.2, storey: 4.0, upper: 16, street: None, cols: [6; 4], win: (3.4, 0.8, 2.7), door: 0.0, usage: Usage::Offices, top: 75.2, roof: None },
        house(MeshId::House, 0.0),
        house(MeshId::HouseGable, -2.4),
        Style { mesh: MeshId::CornerShop, first: 0.0, storey: 0.0, upper: 0, street: Some(0.0), cols: [0; 4], win: (1.0, 1.0, 1.0), door: 1.0, usage: Usage::Store, top: 4.6, roof: Some(Roof { y: bigcity::CORNER.y - 0.25, lo: v(-6.9, -10.7), hi: v(6.9, -0.3), blocks: vec![(v(-4.1, -6.9), v(-1.9, -5.1))], hatch: v(-3.0, -4.4) }) },
        Style { mesh: MeshId::Warehouse, first: 0.0, storey: 0.0, upper: 0, street: Some(0.0), cols: [0; 4], win: (1.0, 1.0, 1.0), door: 0.0, usage: Usage::Depot, top: 7.8, roof: None },
    ]
});

pub fn style_of(mesh: MeshId) -> Option<usize> {
    STYLES.iter().position(|s| s.mesh == mesh)
}

/// A building in its real size.
#[derive(Clone, Debug)]
pub struct Shape {
    pub style: usize,
    pub scale: Vec3,
    /// Facades, and the inner faces of the walls.
    pub outer: (Vec2, Vec2),
    pub lo: Vec2,
    pub hi: Vec2,
    pub door: f32,
    /// Sides against another building: no windows.
    pub blind: [bool; 4],
    /// A tower that goes through it.
    pub core: Option<(Vec2, Vec2)>,
    pub seed: u64,
}

impl Shape {
    pub fn new(style: usize, scale: Vec3, seed: u64) -> Self {
        let s = &STYLES[style];
        let m = &MODELS[model(s.mesh)];
        let (w, d) = (m.size.x * scale.x, m.size.z * scale.z);
        let front = if m.front { 0.0 } else { d * 0.5 };
        let outer = (Vec2::new(-w * 0.5, front - d), Vec2::new(w * 0.5, front));
        Self { style, scale, outer, lo: outer.0 + WALL, hi: outer.1 - WALL, door: s.door * scale.x, blind: [false; 4], core: None, seed }
    }

    pub fn style(&self) -> &'static Style {
        &STYLES[self.style]
    }

    pub fn levels(&self) -> usize {
        let s = self.style();
        s.upper as usize + s.street.is_some() as usize
    }

    pub fn has_street(&self) -> bool {
        self.style().street.is_some()
    }

    /// Height of floor `k`. The one past the last is its ceiling.
    pub fn level(&self, k: usize) -> f32 {
        let s = self.style();
        let up = match s.street {
            Some(y) if k == 0 => return y * self.scale.y,
            Some(_) => k - 1,
            None => k,
        };
        self.scale.y * if up >= s.upper as usize { s.top } else { s.first + s.storey * up as f32 }
    }

    /// The floor on which somebody at `y` stands. The middle of a flight is the border.
    pub fn storey_at(&self, y: f32) -> usize {
        (1..self.levels()).take_while(|&k| y > (self.level(k) + self.level(k - 1)) * 0.5).count()
    }

    pub fn has_stairs(&self) -> bool {
        self.levels() > 1
    }

    /// Stairs: against the left wall, up toward the back. The upper end is `lo.y`.
    pub fn well(&self) -> (Vec2, Vec2) {
        let deep = self.hi.y - self.lo.y;
        let run = (deep - 3.0).clamp(3.2, 6.4);
        let mid = (self.lo.y + self.hi.y) * 0.5;
        (Vec2::new(self.lo.x, mid - run * 0.5), Vec2::new(self.lo.x + WELL, mid + run * 0.5))
    }

    /// Height of the flight that leaves floor `k`, at `p` in the well.
    pub fn flight(&self, k: usize, p: Vec2) -> f32 {
        let (a, b) = self.well();
        let t = ((b.y - p.y) / (b.y - a.y)).clamp(0.0, 1.0);
        self.level(k) + (self.level(k + 1) - self.level(k)) * t
    }

    /// Where somebody calls the lift, on any floor.
    pub fn lift(&self) -> Vec2 {
        let (a, b) = self.well();
        Vec2::new(b.x + 0.75, (a.y + b.y) * 0.5)
    }

    /// In front of the door to the roof, on the last floor.
    pub fn roof_door(&self) -> Vec2 {
        Vec2::new(self.lo.x + WELL + 0.8, self.lo.y + 0.7)
    }

    /// Flat roof in real size.
    pub fn deck(&self) -> Option<Roof> {
        let r = self.style().roof.as_ref()?;
        let k = Vec2::new(self.scale.x, self.scale.z);
        let mut blocks: Vec<_> = r.blocks.iter().filter(|b| b.0 != b.1).map(|b| (b.0 * k, b.1 * k)).collect();
        blocks.extend(self.core);
        Some(Roof { y: r.y * self.scale.y, lo: r.lo * k, hi: r.hi * k, blocks, hatch: r.hatch * k })
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Stuff {
    Plain,
    Wood,
    Stone,
    Cloth,
    /// Shines by itself.
    Light,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Piece {
    pub lo: Vec3,
    pub hi: Vec3,
    pub col: Rgb,
    pub stuff: Stuff,
    /// Stops people and bullets.
    pub solid: bool,
    /// Walls, floors and stairs; the rest is only seen from the same floor.
    pub frame: bool,
}

/// One floor: its boxes and lamps.
pub struct Floor {
    pub level: usize,
    pub pieces: Vec<Piece>,
    pub lamps: Vec<Vec3>,
}

impl Floor {
    pub fn new() -> Self {
        Self { level: usize::MAX, pieces: Vec::with_capacity(PIECES), lamps: Vec::with_capacity(LAMPS) }
    }
}

const WHITE: Rgb = [0.68, 0.67, 0.64];
const STEEL: Rgb = [0.34, 0.35, 0.37];
const DARK: Rgb = [0.040, 0.042, 0.048];
const OAK: Rgb = [0.30, 0.18, 0.09];
const PINE: Rgb = [0.46, 0.31, 0.17];

struct Maker<'a> {
    s: &'a Shape,
    k: usize,
    /// Height of this floor and room up to the slab over it.
    y: f32,
    tall: f32,
    out: &'a mut Floor,
}

type Rect = (Vec2, Vec2);

impl Maker<'_> {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, a: Vec2, b: Vec2, y: (f32, f32), stuff: Stuff, col: Rgb, solid: bool, frame: bool) {
        let (lo, hi) = (a.min(b), a.max(b));
        // Never grows past what was reserved
        if self.out.pieces.len() < PIECES && (hi - lo).min_element() > 0.005 && y.1 - y.0 > 0.005 {
            self.out.pieces.push(Piece { lo: Vec3::new(lo.x, self.y + y.0, lo.y), hi: Vec3::new(hi.x, self.y + y.1, hi.y), col, stuff, solid, frame });
        }
    }

    fn item(&mut self, at: Vec2, size: (f32, f32, f32), stuff: Stuff, col: Rgb) {
        let h = Vec2::new(size.0, size.2) * 0.5;
        self.add(at - h, at + h, (0.0, size.1), stuff, col, true, false);
    }

    fn deco(&mut self, at: Vec2, y: f32, size: (f32, f32, f32), stuff: Stuff, col: Rgb) {
        let h = Vec2::new(size.0, size.2) * 0.5;
        self.add(at - h, at + h, (y, y + size.1), stuff, col, false, false);
    }

    /// Whether furniture may stand in the rectangle: not on the stairs, the core or the ways in.
    fn free(&self, a: Vec2, b: Vec2) -> bool {
        let s = self.s;
        let apart = |r: Rect, m: f32| a.x > r.1.x + m || b.x < r.0.x - m || a.y > r.1.y + m || b.y < r.0.y - m;
        let hall = (Vec2::new(s.lo.x, s.lo.y), Vec2::new(s.lo.x + WELL + HALL, s.hi.y));
        let way = (Vec2::new(s.door - 1.1, s.hi.y - 2.2), Vec2::new(s.door + 1.1, s.hi.y));
        (!s.has_stairs() || apart(hall, 0.0))
            && (self.k > 0 || !s.has_street() || apart(way, 0.0))
            && s.core.map_or(true, |c| apart(c, 0.9))
            && a.x >= s.lo.x && a.y >= s.lo.y && b.x <= s.hi.x && b.y <= s.hi.y
    }

    /// Outer wall of a side with its windows and, in front, the door.
    fn outer(&mut self, side: usize, paint: Rgb) {
        let s = self.s;
        let st = s.style();
        let street = self.k == 0 && s.has_street();
        let (lo, hi) = (s.lo, s.hi);
        // Along the wall from `a` to `b`; `w` goes from the inner face outward.
        let (a, b, len, mid) = match side {
            0 | 2 => (lo.x, hi.x, s.outer.1.x - s.outer.0.x, 0.0),
            _ => (lo.y, hi.y, s.outer.1.y - s.outer.0.y, (s.outer.0.y + s.outer.1.y) * 0.5),
        };
        let at = |u: f32, w: f32| match side {
            0 => Vec2::new(u, hi.y + w),
            1 => Vec2::new(hi.x + w, u),
            2 => Vec2::new(u, lo.y - w),
            _ => Vec2::new(lo.x - w, u),
        };
        let deep = 0.14;
        let tall = self.tall;
        if street && side == 0 {
            let (half, head) = DOOR;
            let (l, r) = (s.door - half, s.door + half);
            self.add(at(a, 0.0), at(l, deep), (0.0, tall), Stuff::Plain, paint, true, true);
            self.add(at(r, 0.0), at(b, deep), (0.0, tall), Stuff::Plain, paint, true, true);
            self.add(at(l, 0.0), at(r, deep), (head, tall), Stuff::Plain, paint, true, true);
            // Reveal up to the facade
            for u in [(l - 0.1, l), (r, r + 0.1)] {
                self.add(at(u.0, deep), at(u.1, WALL), (0.0, head), Stuff::Wood, OAK, false, true);
            }
            self.add(at(l, deep), at(r, WALL), (head, head + 0.1), Stuff::Wood, OAK, false, true);
            self.add(at(l, 0.0), at(r, WALL), (-0.06, 0.02), Stuff::Stone, STEEL, false, true);
            return;
        }
        let n = if s.blind[side] || street && st.usage != Usage::House { 0 } else { st.cols[side] as usize };
        let k = if side % 2 == 0 { s.scale.x } else { s.scale.z };
        let (half, sill, head) = (st.win.0 * k * 0.5, st.win.1 * s.scale.y, ((st.win.1 + st.win.2) * s.scale.y).min(tall - 0.05));
        if n == 0 {
            return self.add(at(a, 0.0), at(b, deep), (0.0, tall), Stuff::Plain, paint, true, true);
        }
        self.add(at(a, 0.0), at(b, deep), (0.0, sill), Stuff::Plain, paint, true, true);
        self.add(at(a, 0.0), at(b, deep), (head, tall), Stuff::Plain, paint, true, true);
        let mut u = a;
        for c in 0..n {
            let m = mid - len * 0.5 + (c as f32 + 0.5) * len / n as f32;
            let (l, r) = (m - half, m + half);
            if l < a + 0.05 || r > b - 0.05 {
                continue;
            }
            self.add(at(u, 0.0), at(l, deep), (sill, head), Stuff::Plain, paint, true, true);
            self.add(at(l, -0.10), at(r, deep), (sill - 0.05, sill), Stuff::Wood, WHITE, false, true);
            u = r;
        }
        self.add(at(u, 0.0), at(b, deep), (sill, head), Stuff::Plain, paint, true, true);
    }

    /// Partition on `x = line` (or `z = line`) from `a` to `b`, with a door in the middle if asked.
    fn partition(&mut self, along_z: bool, line: f32, (a, b): (f32, f32), door: bool, paint: Rgb) {
        let at = |u: f32, w: f32| if along_z { Vec2::new(line + w, u) } else { Vec2::new(u, line + w) };
        let (h, tall) = (0.07, self.tall);
        if !door {
            return self.add(at(a, -h), at(b, h), (0.0, tall), Stuff::Plain, paint, true, true);
        }
        let (l, r, head) = ((a + b) * 0.5 - 0.65, (a + b) * 0.5 + 0.65, 2.2f32.min(tall));
        self.add(at(a, -h), at(l, h), (0.0, tall), Stuff::Plain, paint, true, true);
        self.add(at(r, -h), at(b, h), (0.0, tall), Stuff::Plain, paint, true, true);
        self.add(at(l, -h), at(r, h), (head, tall), Stuff::Plain, paint, true, true);
        for u in [(l, l + 0.05), (r - 0.05, r)] {
            self.add(at(u.0, -h - 0.03), at(u.1, h + 0.03), (0.0, head), Stuff::Wood, OAK, false, true);
        }
    }

    fn slab(&mut self, y: f32, hole: Option<Rect>, stuff: Stuff, col: Rgb) {
        let (lo, hi) = (self.s.lo - 0.14, self.s.hi + 0.14);
        // The ground of the block is at the height of the street floor: stay over it
        let over = if self.k == 0 && y == 0.0 { 0.02 } else { 0.0 };
        let mut lay = |a: Vec2, b: Vec2| {
            self.add(a, b, (y - SLAB, y - 0.03), Stuff::Plain, WHITE, true, true);
            self.add(a, b, (y - 0.03, y + over), stuff, col, false, true);
        };
        match hole {
            None => lay(lo, hi),
            Some((a, b)) => {
                lay(lo, Vec2::new(hi.x, a.y));
                lay(Vec2::new(lo.x, b.y), hi);
                lay(Vec2::new(b.x, a.y), Vec2::new(hi.x, b.y));
            }
        }
    }

    fn stairs(&mut self, last: bool) {
        let (a, b) = self.s.well();
        let (rise, run) = (self.s.level(self.k + 1) - self.y, b.y - a.y);
        let tall = self.tall;
        let grey = mul_rgb(WHITE, 0.72);
        // Wall between the stairs and the hall, with the lift in it
        self.add(Vec2::new(b.x - 0.1, a.y), b, (0.0, tall), Stuff::Plain, grey, true, true);
        if last {
            // Nothing goes up from here: a rail around the hole
            self.add(Vec2::new(a.x, b.y - 0.08), b, (0.0, 1.05), Stuff::Wood, OAK, true, true);
        } else {
            let n = (rise / 0.24).round().max(4.0);
            for i in 0..n as i32 {
                let (z, y) = (b.y - run * i as f32 / n, rise * (i + 1) as f32 / n);
                self.add(Vec2::new(a.x, z - run / n), Vec2::new(b.x - 0.1, z), ((y - 0.30).max(0.0), y), Stuff::Wood, mul_rgb(PINE, 0.85 + 0.15 * (i % 2) as f32), false, true);
            }
        }
        if self.k == 0 {
            // Nothing goes down from the first floor either
            self.add(a, Vec2::new(b.x, a.y + 0.1), (0.0, tall), Stuff::Plain, grey, true, true);
        }
        if self.has_lift() {
            let (x, z) = (b.x, (a.y + b.y) * 0.5);
            for s in [-1.0f32, 1.0] {
                self.add(Vec2::new(x, z + s * 0.52 - 0.5), Vec2::new(x + 0.04, z + s * 0.52 + 0.5), (0.0, 2.15), Stuff::Plain, STEEL, false, false);
            }
            self.add(Vec2::new(x, z - 0.25), Vec2::new(x + 0.05, z + 0.25), (2.25, 2.37), Stuff::Light, [0.9, 0.35, 0.10], false, false);
        }
        if last && self.s.style().roof.is_some() {
            self.roof_door();
        }
    }

    fn has_lift(&self) -> bool {
        self.s.levels() > 2 || self.s.core.is_some()
    }

    fn roof_door(&mut self) {
        let (x, z) = (self.s.roof_door().x, self.s.lo.y);
        self.add(Vec2::new(x - 0.5, z), Vec2::new(x + 0.5, z + 0.06), (0.0, 2.1), Stuff::Plain, [0.10, 0.26, 0.17], false, false);
        self.add(Vec2::new(x - 0.3, z), Vec2::new(x + 0.3, z + 0.05), (2.2, 2.36), Stuff::Light, [0.10, 0.85, 0.30], false, false);
    }

    fn lamp(&mut self, at: Vec2) {
        let h = self.tall;
        self.deco(at, h - 0.07, (1.1, 0.06, 0.24), Stuff::Light, [0.95, 0.90, 0.76]);
        if self.out.lamps.len() < LAMPS {
            self.out.lamps.push(Vec3::new(at.x, self.y + h - 0.5, at.y));
        }
    }

    // ------------------------------------------------------------------------- furniture

    fn desk(&mut self, at: Vec2, face: f32) {
        let half = Vec2::new(0.75, 0.40);
        let chair = at + Vec2::Y * face * 0.75;
        if !self.free(at - half, at + half) {
            return;
        }
        self.item(at, (1.5, 0.74, 0.75), Stuff::Wood, PINE);
        self.deco(at - Vec2::Y * face * 0.12, 0.80, (0.55, 0.34, 0.05), Stuff::Plain, DARK);
        self.deco(at - Vec2::Y * face * 0.085, 0.84, (0.47, 0.25, 0.03), Stuff::Light, [0.10, 0.18, 0.26]);
        self.deco(chair, 0.42, (0.46, 0.08, 0.46), Stuff::Cloth, DARK);
        self.deco(chair + Vec2::Y * face * 0.21, 0.50, (0.44, 0.48, 0.06), Stuff::Cloth, DARK);
    }

    fn bed(&mut self, corner: Vec2, dir: Vec2, cover: Rgb) {
        let at = corner + dir * Vec2::new(0.80, 1.08);
        self.item(at, (1.5, 0.48, 2.0), Stuff::Cloth, WHITE);
        self.deco(at + Vec2::Y * dir.y * 0.3, 0.48, (1.54, 0.05, 1.4), Stuff::Cloth, cover);
        self.deco(at - Vec2::Y * dir.y * 0.75, 0.48, (1.1, 0.12, 0.36), Stuff::Cloth, [0.78, 0.78, 0.76]);
        self.deco(at - Vec2::Y * dir.y * 1.02, 0.0, (1.6, 0.95, 0.07), Stuff::Wood, OAK);
    }

    fn shelves(&mut self, at: Vec2, along_z: bool, len: f32, r: &mut StdRng) {
        // `less`: the ends of the goods stay inside the ends of the shelves
        let size = |w: f32, h: f32, less: f32| if along_z { (w, h, len - less) } else { (len - less, h, w) };
        let (sx, _, sz) = size(0.8, 1.0, 0.0);
        if !self.free(at - Vec2::new(sx, sz) * 0.5, at + Vec2::new(sx, sz) * 0.5) {
            return;
        }
        self.item(at, size(0.45, 1.75, 0.0), Stuff::Plain, STEEL);
        for row in 0..4 {
            let y = 0.12 + row as f32 * 0.42;
            self.deco(at, y - 0.03, size(0.78, 0.03, 0.04), Stuff::Plain, WHITE);
            let c = [[0.52, 0.05, 0.03], [0.75, 0.46, 0.04], [0.05, 0.16, 0.45], [0.07, 0.27, 0.07], [0.60, 0.58, 0.52]][r.gen_range(0..5)];
            self.deco(at, y, size(0.68, r.gen_range(0.18..0.32), 0.12), Stuff::Plain, c);
        }
    }

    /// Room with walls all around and doors in the middle of them: furniture stays in the corners.
    fn furnish(&mut self, room: Rect, r: &mut StdRng) {
        let (lo, hi) = (room.0 + 0.12, room.1 - 0.12);
        let size = hi - lo;
        if size.min_element() < 2.6 {
            return;
        }
        let colors = [[0.05, 0.14, 0.11], [0.22, 0.05, 0.04], [0.05, 0.08, 0.22], [0.26, 0.19, 0.06], [0.14, 0.14, 0.15]];
        let c: Rgb = colors[r.gen_range(0..colors.len())];
        let corner = |sx: f32, sy: f32| Vec2::new(if sx < 0.0 { lo.x } else { hi.x }, if sy < 0.0 { lo.y } else { hi.y });
        let flip = if r.gen_bool(0.5) { 1.0 } else { -1.0 };
        let deep = size.y > 5.4;
        match r.gen_range(0..4) {
            // Bedroom
            0 | 1 if size.x > 4.0 && deep => {
                self.bed(corner(flip, -1.0), Vec2::new(-flip, 1.0), mul_rgb(c, 1.6));
                self.item(corner(-flip, -1.0) + Vec2::new(flip * 0.55, 0.32), (1.0, 2.0, 0.6), Stuff::Wood, OAK);
                self.item(corner(flip, 1.0) + Vec2::new(-flip * 0.5, -0.25), (0.9, 0.8, 0.45), Stuff::Wood, PINE);
            }
            // Kitchen
            2 => {
                let at = corner(flip, -1.0);
                self.item(at + Vec2::new(-flip * 0.32, 0.62), (0.62, 0.92, 1.2), Stuff::Plain, WHITE);
                self.deco(at + Vec2::new(-flip * 0.32, 0.62), 0.92, (0.66, 0.04, 1.24), Stuff::Stone, DARK);
                self.item(corner(-flip, -1.0) + Vec2::new(flip * 0.36, 0.36), (0.7, 1.85, 0.7), Stuff::Plain, [0.58, 0.59, 0.60]);
                self.item(corner(flip, 1.0) + Vec2::new(-flip * 0.55, -0.5), (0.9, 0.74, 0.9), Stuff::Wood, PINE);
            }
            // Living room
            _ => {
                let at = corner(flip, 1.0) + Vec2::new(-flip * 0.45, -0.62);
                self.item(at, (0.85, 0.46, 1.2), Stuff::Cloth, c);
                self.deco(at + Vec2::X * flip * 0.32, 0.46, (0.2, 0.40, 1.2), Stuff::Cloth, mul_rgb(c, 0.85));
                let tv = corner(-flip, 1.0) + Vec2::new(flip * 0.24, -0.62);
                self.item(tv, (0.45, 0.5, 1.2), Stuff::Wood, OAK);
                self.deco(tv, 0.55, (0.06, 0.62, 1.05), Stuff::Plain, DARK);
                self.shelf(corner(-flip, -1.0) + Vec2::new(flip * 0.6, 0.18), r);
            }
        }
        self.lamp((lo + hi) * 0.5);
    }

    /// Bookcase against a wall.
    fn shelf(&mut self, at: Vec2, r: &mut StdRng) {
        self.item(at, (1.1, 1.9, 0.32), Stuff::Wood, OAK);
        for row in 0..4 {
            let c: Rgb = [r.gen_range(0.05..0.5), r.gen_range(0.05..0.3), r.gen_range(0.04..0.3)];
            self.deco(at, 0.15 + row as f32 * 0.45, (1.0, 0.28, 0.36), Stuff::Plain, c);
        }
    }

    /// Homes: a hall by the stairs and rooms in rows, each with a way to the hall.
    fn rooms(&mut self, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + WELL + HALL;
        let (nx, nz) = ((((hi.x - x0) / 5.0).round() as usize).max(1), (((hi.y - lo.y) / 4.8).round() as usize).max(1));
        let step = Vec2::new((hi.x - x0) / nx as f32, (hi.y - lo.y) / nz as f32);
        for j in 0..nz {
            let (a, b) = (lo.y + j as f32 * step.y, lo.y + (j + 1) as f32 * step.y);
            for i in 0..nx {
                let x = x0 + i as f32 * step.x;
                self.partition(true, x, (a, b), true, paint);
                if j > 0 {
                    self.partition(false, a, (x, x + step.x), r.gen_bool(0.35), paint);
                }
                self.furnish((Vec2::new(x, a), Vec2::new(x + step.x, b)), r);
            }
        }
        self.lamp(Vec2::new(x0 - HALL * 0.5, hi.y - 1.2));
    }

    fn lamps(&mut self) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let n = ((hi - lo) / 7.0).ceil().max(Vec2::ONE);
        for i in 0..(n.x * n.y) as i32 {
            let c = Vec2::new((i % n.x as i32) as f32 + 0.5, (i / n.x as i32) as f32 + 0.5);
            let at = lo + (hi - lo) * c / n;
            if self.s.core.map_or(true, |k| at.cmplt(k.0).any() || at.cmpgt(k.1).any()) {
                self.lamp(at);
            }
        }
    }

    fn columns(&mut self) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let n = ((hi - lo) / 7.5).floor();
        for i in 1..n.x as i32 {
            for j in 1..n.y as i32 {
                let at = lo + (hi - lo) * Vec2::new(i as f32, j as f32) / n;
                if self.free(at - 0.3, at + 0.3) {
                    let tall = self.tall;
                    self.add(at - 0.25, at + 0.25, (0.0, tall), Stuff::Stone, WHITE, true, true);
                }
            }
        }
    }

    fn offices(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        self.columns();
        let (dx, dz) = (r.gen_range(2.8..3.4), 3.0);
        let mut z = lo.y + 1.6;
        while z < hi.y - 1.2 {
            let mut x = lo.x + WELL + HALL + 1.2;
            while x < hi.x - 1.0 {
                if r.gen_bool(0.8) {
                    self.desk(Vec2::new(x, z), 1.0);
                } else if r.gen_bool(0.4) {
                    let at = Vec2::new(x, z);
                    if self.free(at - 0.6, at + 0.6) {
                        self.item(at, (0.9, 1.3, 0.5), Stuff::Plain, STEEL);
                    }
                }
                x += dx;
            }
            z += dz;
        }
        self.lamps();
    }

    fn store(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + if self.s.has_stairs() { WELL + HALL } else { 0.0 };
        self.columns();
        let mut x = x0 + 1.8;
        while x < hi.x - 1.2 {
            let len = (hi.y - lo.y - 5.6).min(5.0);
            if len > 1.0 {
                self.shelves(Vec2::new(x, lo.y + 1.8 + len * 0.5), true, len, r);
            }
            x += 2.4;
        }
        // Counter with its till, on the side away from the door
        let side = if self.s.door > (x0 + hi.x) * 0.5 { x0 + 1.6 } else { hi.x - 1.8 };
        let at = Vec2::new(side, hi.y - 1.6);
        if self.free(at - Vec2::new(1.2, 0.4), at + Vec2::new(1.2, 0.4)) {
            self.item(at, (2.2, 1.0, 0.6), Stuff::Wood, OAK);
            self.deco(at, 1.0, (0.4, 0.3, 0.35), Stuff::Plain, DARK);
        }
        self.lamps();
    }

    fn lobby(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let sofa = [[0.20, 0.05, 0.04], [0.05, 0.10, 0.20], [0.12, 0.12, 0.13]][r.gen_range(0..3)];
        for k in 0..12 {
            // Around the walls
            let u = (k % 3) as f32 * 0.28 + 0.22;
            let at = match k / 3 {
                0 => Vec2::new(lo.x + (hi.x - lo.x) * u, hi.y - 0.7),
                1 => Vec2::new(lo.x + (hi.x - lo.x) * u, lo.y + 0.7),
                2 => Vec2::new(hi.x - 0.7, lo.y + (hi.y - lo.y) * u),
                _ => continue,
            };
            let size = if k / 3 == 2 { (0.85, 0.46, 2.0) } else { (2.0, 0.46, 0.85) };
            let half = Vec2::new(size.0, size.2) * 0.5;
            if self.free(at - half, at + half) {
                self.item(at, size, Stuff::Cloth, sofa);
                self.item(at + if k / 3 == 2 { Vec2::Y * 1.5 } else { Vec2::X * 1.5 }, (0.45, 0.9, 0.45), Stuff::Stone, [0.10, 0.22, 0.08]);
            }
        }
        self.lamps();
    }

    fn depot(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let mut x = lo.x + 2.0;
        while x < hi.x - 1.5 {
            for row in 0..2 {
                let at = Vec2::new(x, lo.y + 3.4 + row as f32 * 6.0);
                if (x - self.s.door).abs() < 2.0 || !self.free(at - Vec2::new(0.7, 2.2), at + Vec2::new(0.7, 2.2)) {
                    continue;
                }
                for level in 0..r.gen_range(1..4) {
                    let c = mul_rgb([0.42, 0.29, 0.15], r.gen_range(0.7..1.2));
                    let h = Vec2::new(0.6, 2.0) * r.gen_range(0.85..1.0);
                    self.add(at - h, at + h, (level as f32 * 1.25, level as f32 * 1.25 + 1.15), Stuff::Wood, c, true, false);
                }
            }
            x += 3.4;
        }
        self.lamps();
    }
}

/// Builds floor `k` of a building in `out`, always the same for the same building.
pub fn build(s: &Shape, k: usize, out: &mut Floor) {
    out.level = k;
    out.pieces.clear();
    out.lamps.clear();
    let mut r = StdRng::seed_from_u64(s.seed ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let y = s.level(k);
    let last = k + 1 == s.levels();
    let mut m = Maker { s, k, y, tall: s.level(k + 1) - y - SLAB, out };
    let usage = s.style().usage;
    let paints = [[0.62, 0.56, 0.45], [0.47, 0.55, 0.52], [0.58, 0.58, 0.56], [0.55, 0.47, 0.42], [0.42, 0.49, 0.58]];
    let paint: Rgb = paints[r.gen_range(0..paints.len())];
    let street = k == 0 && s.has_street();
    let (stuff, col) = match usage {
        Usage::Depot | Usage::Lobby => (Stuff::Stone, [0.30, 0.29, 0.27]),
        Usage::Offices if !street => (Stuff::Cloth, [0.10, 0.12, 0.15]),
        _ if street && usage != Usage::House => (Stuff::Stone, [0.36, 0.33, 0.29]),
        _ => (Stuff::Wood, OAK),
    };
    let hole = (s.has_stairs() && k > 0).then(|| s.well());
    m.slab(0.0, hole, stuff, col);
    if last {
        let tall = m.tall;
        m.slab(tall + SLAB, None, Stuff::Stone, STEEL);
    }
    for side in 0..4 {
        m.outer(side, paint);
    }
    if s.has_stairs() {
        m.stairs(last);
    } else if s.style().roof.is_some() {
        m.roof_door();
    }
    match usage {
        Usage::Depot => m.depot(&mut r),
        Usage::Lobby => m.lobby(&mut r),
        Usage::House if street => {
            let x0 = s.lo.x + WELL + HALL;
            m.furnish((Vec2::new(x0, s.lo.y), Vec2::new(s.hi.x, s.hi.y - 2.2)), &mut r);
        }
        _ if street => m.store(&mut r),
        Usage::Offices => m.offices(&mut r),
        _ => m.rooms(paint, &mut r),
    }
}

/// Unit cubes of each material, in the order of `Stuff`: color and size come from the instance.
pub fn cube(stuff: Stuff) -> wiel_engine::types::MeshData {
    use wiel_engine::types::{MAT_CLOTH, MAT_CONCRETE, MAT_PLAIN, MAT_WOOD};
    let mat = match stuff {
        Stuff::Plain | Stuff::Light => MAT_PLAIN,
        Stuff::Wood => MAT_WOOD,
        Stuff::Stone => MAT_CONCRETE,
        Stuff::Cloth => MAT_CLOTH,
    };
    let mut b = wiel_engine::mesh::builder::MeshBuilder::new(mat);
    b.bx(Vec3::ZERO, Vec3::ONE, [1.0; 3]);
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_are_repeatable_and_fit_in_what_was_reserved() {
        for (i, st) in STYLES.iter().enumerate() {
            let s = Shape::new(i, Vec3::new(1.15, 1.0, 1.1), 77);
            assert!(s.levels() > 0);
            for k in 0..s.levels() {
                assert!(s.level(k + 1) - s.level(k) > 2.3, "{:?}: floor {k} is too low", st.mesh);
                let (mut a, mut b) = (Floor::new(), Floor::new());
                build(&s, k, &mut a);
                build(&s, k, &mut b);
                assert_eq!(a.pieces, b.pieces);
                assert!(a.pieces.len() < PIECES, "{:?} floor {k}: {}", st.mesh, a.pieces.len());
                assert_eq!(s.storey_at(s.level(k) + 0.1), k);
                for p in &a.pieces {
                    let slack = 0.01;
                    assert!(p.lo.x > s.outer.0.x - slack && p.hi.x < s.outer.1.x + slack && p.lo.z > s.outer.0.y - slack && p.hi.z < s.outer.1.y + slack, "{:?}: {p:?} sticks out", st.mesh);
                }
            }
        }
    }

    /// Floods a grid of 25 cm with the size of the player.
    #[test]
    fn every_floor_can_be_walked_from_the_door_to_the_stairs_the_lift_and_the_rooms() {
        const STEP: f32 = 0.25;
        for (i, st) in STYLES.iter().enumerate() {
            for (scale, seed) in [(Vec3::ONE, 1u64), (Vec3::new(1.2, 1.0, 1.1), 9), (Vec3::new(0.95, 1.0, 1.0), 40)] {
                let s = Shape::new(i, scale, seed);
                for k in [0, 1, s.levels() - 1] {
                    if k >= s.levels() {
                        continue;
                    }
                    let mut f = Floor::new();
                    build(&s, k, &mut f);
                    let y = s.level(k);
                    let n = ((s.hi - s.lo) / STEP).ceil().as_ivec2();
                    let at = |x: i32, z: i32| s.lo + Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * STEP;
                    let (a, b) = s.well();
                    let open = |p: Vec2| {
                        let hit = f.pieces.iter().any(|q| q.solid && q.hi.y > y + 0.45 && q.lo.y < y + 1.7 && Vec2::new(p.x.clamp(q.lo.x, q.hi.x), p.y.clamp(q.lo.z, q.hi.z)).distance(p) < 0.40);
                        !hit && !(s.has_stairs() && p.cmpgt(a).all() && p.cmplt(b).all())
                    };
                    let start = if s.has_street() && k == 0 { Vec2::new(s.door, s.hi.y - 0.7) } else { s.lift() };
                    let cell = |p: Vec2| ((p - s.lo) / STEP).floor().as_ivec2();
                    let mut seen = vec![false; (n.x * n.y) as usize];
                    let mut queue = vec![cell(start)];
                    seen[(cell(start).y * n.x + cell(start).x) as usize] = true;
                    while let Some(c) = queue.pop() {
                        for d in [glam::IVec2::X, glam::IVec2::Y, glam::IVec2::NEG_X, glam::IVec2::NEG_Y] {
                            let q = c + d;
                            if q.x < 0 || q.y < 0 || q.x >= n.x || q.y >= n.y || seen[(q.y * n.x + q.x) as usize] || !open(at(q.x, q.y)) {
                                continue;
                            }
                            seen[(q.y * n.x + q.x) as usize] = true;
                            queue.push(q);
                        }
                    }
                    let reached = |p: Vec2| (0..n.x * n.y).any(|c| seen[c as usize] && at(c % n.x, c / n.x).distance(p) < 0.45);
                    let name = format!("{:?} floor {k} scale {scale}", st.mesh);
                    if s.has_stairs() {
                        assert!(reached(s.lift()), "{name}: no way to the lift");
                        assert!(reached(Vec2::new((a.x + b.x) * 0.5 - 0.1, b.y + 0.5)), "{name}: no way to the stairs up");
                        assert!(reached(Vec2::new((a.x + b.x) * 0.5 - 0.1, a.y - 0.5)), "{name}: no way to the stairs down");
                    }
                    assert!(reached(s.roof_door()), "{name}: no way to the roof");
                    // Nothing is walled in: most of what is open can be reached
                    let free = (0..n.x * n.y).filter(|&c| open(at(c % n.x, c / n.x))).count();
                    let got = seen.iter().filter(|&&x| x).count();
                    assert!(got * 100 > free * 93, "{name}: {got} of {free}");
                }
            }
        }
    }
}
