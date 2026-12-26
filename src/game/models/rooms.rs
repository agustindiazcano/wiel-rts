//! Insides and roofs of the buildings of BIG CITY. A floor is a list of boxes and of models of the catalog
//! made from a seed when somebody goes in, and forgotten afterwards. Floors and windows are those
//! of the facade. Local axes: the front looks to +Z, `x` runs along it and `y` = 0 is the ground.

use glam::{Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use wiel_engine::mesh::builder::{hash2, mul_rgb, Rgb};

use super::city_meshes::{model, MODELS};
use super::catalog::{stock, Placed};
use super::{bigcity, civic as facades, downtown};
use crate::game::ids::MeshId;

mod civic;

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
const LAMPS: usize = 48;
/// Models of a floor, at most.
pub const MODELS_MAX: usize = 768;
/// Doors and people of a floor, at most.
pub const DOORS_MAX: usize = 64;
pub const SPOTS_MAX: usize = 48;
const SIGNS_MAX: usize = 24;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Usage {
    Homes,
    Offices,
    House,
    Store,
    Lobby,
    Depot,
    Police,
    Hospital,
    Mall,
}

impl Usage {
    /// With a plan of its own instead of one made from the seed.
    pub fn is_civic(self) -> bool {
        matches!(self, Self::Police | Self::Hospital | Self::Mall)
    }
}

/// What takes the place of the shop on the street floor.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Venue {
    Bar,
    Disco,
    Club,
}

impl Venue {
    #[cfg(test)]
    pub const ALL: [Venue; 3] = [Self::Bar, Self::Disco, Self::Club];

    pub fn name(self) -> &'static str {
        match self {
            Self::Bar => "BAR",
            Self::Disco => "DISCO",
            Self::Club => "NIGHT CLUB",
        }
    }

    /// Color of its sign and of most of its lights.
    pub fn color(self) -> Rgb {
        match self {
            Self::Bar => [1.0, 0.45, 0.08],
            Self::Disco => [0.10, 0.75, 1.0],
            Self::Club => [1.0, 0.08, 0.55],
        }
    }

    /// Beats per second of its music.
    pub fn tempo(self) -> f32 {
        match self {
            Self::Bar => 92.0 / 60.0,
            Self::Disco => 124.0 / 60.0,
            Self::Club => 112.0 / 60.0,
        }
    }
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

/// Public building of `civic`, and its roof.
fn public(mesh: MeshId, p: &facades::Plan, usage: Usage) -> Style {
    let around = |x: f32, z: f32, s: Vec2| (Vec2::new(x, z) - s * 0.5, Vec2::new(x, z) + s * 0.5);
    let mut blocks = vec![around(p.hut.x, p.hut.y, facades::HUT)];
    blocks.extend(p.units.iter().map(|&(x, z, w, d)| around(x, z, Vec2::new(w, d))));
    if usage == Usage::Mall {
        blocks.push(facades::SKYLIGHT);
    }
    let roof = Roof { y: p.deck(), lo: Vec2::new(-p.size.x * 0.5 + 0.34, -p.size.z + 0.34), hi: Vec2::new(p.size.x * 0.5 - 0.34, -0.34), blocks, hatch: p.hut + Vec2::Y * (facades::HUT.y * 0.5 + 0.7) };
    Style { mesh, first: p.storey, storey: p.storey, upper: p.floors - 1, street: Some(0.0), cols: p.cols, win: p.win, door: p.door, usage, top: p.top(), roof: Some(roof) }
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
        public(MeshId::CityPolice, &facades::POLICE, Usage::Police),
        public(MeshId::CityHospital, &facades::HOSPITAL, Usage::Hospital),
        public(MeshId::CityMall, &facades::MALL, Usage::Mall),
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
    pub venue: Option<Venue>,
}

impl Shape {
    pub fn new(style: usize, scale: Vec3, seed: u64) -> Self {
        let s = &STYLES[style];
        let m = &MODELS[model(s.mesh)];
        let (w, d) = (m.size.x * scale.x, m.size.z * scale.z);
        let front = if m.front { 0.0 } else { d * 0.5 };
        let outer = (Vec2::new(-w * 0.5, front - d), Vec2::new(w * 0.5, front));
        let shop = s.street.is_some() && matches!(s.usage, Usage::Homes | Usage::Offices | Usage::Store);
        // Splitmix: neighbours have seeds that look alike
        let mut dice = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        dice = (dice ^ (dice >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        dice = (dice ^ (dice >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let venue = match (dice ^ (dice >> 31)) % 100 {
            0..=13 => Some(Venue::Bar),
            14..=22 => Some(Venue::Disco),
            23..=29 => Some(Venue::Club),
            _ => None,
        };
        Self { style, scale, outer, lo: outer.0 + WALL, hi: outer.1 - WALL, door: s.door * scale.x, blind: [false; 4], core: None, seed, venue: venue.filter(|_| shop) }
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

    pub fn has_lift(&self) -> bool {
        self.levels() > 2 || self.core.is_some() || !self.has_street()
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

    /// Hole in the floor `k`, with the floor under it on view.
    pub fn hole(&self, k: usize) -> Option<Rect> {
        (self.style().usage == Usage::Mall && k == 1).then_some(facades::SKYLIGHT)
    }

    /// Whether floors are seen from one another.
    pub fn is_open(&self) -> bool {
        self.style().usage == Usage::Mall
    }

    /// Height at `p` of the moving stairs that leave the street floor.
    pub fn ramp(&self, p: Vec2) -> Option<f32> {
        let (a, b) = self.is_open().then(|| civic::RAMPS.into_iter().find(|r| p.cmpge(r.0).all() && p.cmple(r.1).all())).flatten()?;
        Some(self.level(0) + (self.level(1) - self.level(0)) * (b.y - p.y) / (b.y - a.y))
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
    /// The same, with a color that changes with the music.
    Neon,
    /// Not drawn: the solid box of a model.
    Void,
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

/// Leaf that turns around `hinge`.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Door {
    pub hinge: Vec3,
    /// Along the leaf when it is closed, and the side it opens to.
    pub along: Vec2,
    pub swing: Vec2,
    pub width: f32,
    pub tall: f32,
    /// The one of the street.
    pub front: bool,
    /// Gate of a cell.
    pub bars: bool,
    pub open: bool,
    /// 0 closed, 1 open: on its way to `open`.
    pub turn: f32,
}

impl Door {
    /// The middle of the closed leaf, on the floor.
    pub fn middle(&self) -> Vec3 {
        let c = self.along * self.width * 0.5;
        self.hinge + Vec3::new(c.x, 0.0, c.y)
    }

    /// Box of the closed leaf.
    pub fn leaf(&self) -> (Vec3, Vec3) {
        let (a, b) = (flat(self.hinge), flat(self.hinge) + self.along * self.width);
        let (lo, hi) = (a.min(b) - 0.04, a.max(b) + 0.04);
        (Vec3::new(lo.x, self.hinge.y, lo.y), Vec3::new(hi.x, self.hinge.y + self.tall, hi.y))
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Dance,
    /// Stands with a drink, looking around.
    Stand,
    Sit,
    /// Plays the music.
    Mix,
    /// Goes ahead for `span` meters and back.
    Walk,
    /// On a bed.
    Lie,
}

/// What somebody wears.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Role {
    Guest,
    Officer,
    Inmate,
    Doctor,
    Nurse,
    Patient,
}

/// Letters of light on a wall.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Sign {
    /// Middle of the lowest line.
    pub at: Vec3,
    /// The side it is read from.
    pub out: Vec2,
    pub name: &'static str,
    /// Side of a dot; a letter has seven of them.
    pub px: f32,
    pub col: Rgb,
}

/// Where somebody is while the floor is on view. `seed` gives the looks.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Spot {
    pub at: Vec3,
    pub yaw: f32,
    pub act: Act,
    pub seed: u32,
    pub role: Role,
    pub span: f32,
}

/// One floor: its boxes, models, lamps, doors and people.
pub struct Floor {
    pub level: usize,
    pub pieces: Vec<Piece>,
    pub models: Vec<Placed>,
    pub lamps: Vec<Vec3>,
    pub doors: Vec<Door>,
    pub spots: Vec<Spot>,
    pub signs: Vec<Sign>,
    pub venue: Option<Venue>,
}

impl Floor {
    pub fn new() -> Self {
        Self {
            level: usize::MAX,
            pieces: Vec::with_capacity(PIECES),
            models: Vec::with_capacity(MODELS_MAX),
            lamps: Vec::with_capacity(LAMPS),
            doors: Vec::with_capacity(DOORS_MAX),
            spots: Vec::with_capacity(SPOTS_MAX),
            signs: Vec::with_capacity(SIGNS_MAX),
            venue: None,
        }
    }

    pub fn clear(&mut self) {
        self.level = usize::MAX;
        self.pieces.clear();
        self.models.clear();
        self.lamps.clear();
        self.doors.clear();
        self.spots.clear();
        self.signs.clear();
        self.venue = None;
    }
}

const WHITE: Rgb = [0.68, 0.67, 0.64];
const STEEL: Rgb = [0.34, 0.35, 0.37];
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

pub type Rect = (Vec2, Vec2);
const PLAIN: Rgb = [1.0; 3];

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

impl Maker<'_> {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, a: Vec2, b: Vec2, y: (f32, f32), stuff: Stuff, col: Rgb, solid: bool, frame: bool) {
        let (lo, hi) = (a.min(b), a.max(b));
        // Never grows past what was reserved
        if self.out.pieces.len() < PIECES && (hi - lo).min_element() > 0.005 && y.1 - y.0 > 0.005 {
            self.out.pieces.push(Piece { lo: Vec3::new(lo.x, self.y + y.0, lo.y), hi: Vec3::new(hi.x, self.y + y.1, hi.y), col, stuff, solid, frame });
        }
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
            if !st.usage.is_civic() {
                self.add(at(a, 0.0), at(l, deep), (0.0, tall), Stuff::Plain, paint, true, true);
                self.add(at(r, 0.0), at(b, deep), (0.0, tall), Stuff::Plain, paint, true, true);
            }
            self.add(at(l, 0.0), at(r, deep), (head, tall), Stuff::Plain, paint, true, true);
            // Reveal up to the facade
            for u in [(l - 0.1, l), (r, r + 0.1)] {
                self.add(at(u.0, deep), at(u.1, WALL), (0.0, head), Stuff::Wood, OAK, false, true);
            }
            self.add(at(l, deep), at(r, WALL), (head, head + 0.1), Stuff::Wood, OAK, false, true);
            self.add(at(l, 0.0), at(r, WALL), (-0.06, 0.02), Stuff::Stone, STEEL, false, true);
            self.door(at(l, WALL - 0.03), Vec2::X, Vec2::Y, r - l, head, true);
            if !st.usage.is_civic() {
                return;
            }
        }
        let n = if s.blind[side] || street && st.usage != Usage::House && !st.usage.is_civic() { 0 } else { st.cols[side] as usize };
        let k = if side % 2 == 0 { s.scale.x } else { s.scale.z };
        let (half, sill, head) = (st.win.0 * k * 0.5, st.win.1 * s.scale.y, ((st.win.1 + st.win.2) * s.scale.y).min(tall - 0.05));
        if n == 0 {
            return self.add(at(a, 0.0), at(b, deep), (0.0, tall), Stuff::Plain, paint, true, true);
        }
        // The front door of a public building stands between its windows
        let gap = if street && side == 0 { (s.door - DOOR.0, s.door + DOOR.0) } else { (b, b) };
        for (a, b) in [(a, gap.0), (gap.1, b)] {
            self.add(at(a, 0.0), at(b, deep), (0.0, sill), Stuff::Plain, paint, true, true);
            self.add(at(a, 0.0), at(b, deep), (head, tall), Stuff::Plain, paint, true, true);
        }
        let mut u = a;
        for c in 0..n {
            let m = mid - len * 0.5 + (c as f32 + 0.5) * len / n as f32;
            let (l, r) = (m - half, m + half);
            if l < a + 0.05 || r > b - 0.05 {
                continue;
            }
            if gap.0 < gap.1 {
                if l < gap.1 + facades::PORTAL && r > gap.0 - facades::PORTAL {
                    continue;
                }
                if u < gap.0 && l > gap.1 {
                    self.add(at(u, 0.0), at(gap.0, deep), (sill, head), Stuff::Plain, paint, true, true);
                    u = gap.1;
                }
            }
            self.add(at(u, 0.0), at(l, deep), (sill, head), Stuff::Plain, paint, true, true);
            self.add(at(l, -0.10), at(r, deep), (sill - 0.05, sill), Stuff::Wood, WHITE, false, true);
            u = r;
        }
        self.add(at(u, 0.0), at(b, deep), (sill, head), Stuff::Plain, paint, true, true);
    }

    fn door(&mut self, hinge: Vec2, along: Vec2, swing: Vec2, width: f32, tall: f32, front: bool) {
        if self.out.doors.len() < DOORS_MAX {
            self.out.doors.push(Door { hinge: Vec3::new(hinge.x, self.y, hinge.y), along, swing, width, tall, front, bars: false, open: false, turn: 0.0 });
        }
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
        let (along, swing) = if along_z { (Vec2::Y, Vec2::X) } else { (Vec2::X, Vec2::Y) };
        self.door(at(l + 0.05, 0.0), along, swing, r - l - 0.10, head, false);
    }

    /// Floor with its finish. Holes go from left to right.
    fn slab(&mut self, y: f32, holes: [Option<Rect>; 2], stuff: Stuff, col: Rgb) {
        let (lo, hi) = (self.s.lo - 0.14, self.s.hi + 0.14);
        // The ground of the block is at the height of the street floor: stay over it
        let over = if self.k == 0 && y == 0.0 { 0.02 } else { 0.0 };
        let mut lay = |a: Vec2, b: Vec2| {
            self.add(a, b, (y - SLAB, y - 0.03), Stuff::Plain, WHITE, true, true);
            self.add(a, b, (y - 0.03, y + over), stuff, col, false, true);
        };
        let mut from = lo.x;
        for (a, b) in holes.into_iter().flatten() {
            lay(Vec2::new(from, lo.y), Vec2::new(a.x, hi.y));
            lay(Vec2::new(a.x, lo.y), Vec2::new(b.x, a.y));
            lay(Vec2::new(a.x, b.y), Vec2::new(b.x, hi.y));
            from = b.x;
        }
        lay(Vec2::new(from, lo.y), hi);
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
        if self.s.has_lift() {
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

    /// Model at `y` over the floor that stops nobody.
    fn put(&mut self, mesh: MeshId, at: Vec2, y: f32, quarter: u8, tint: Rgb) {
        if self.out.models.len() < MODELS_MAX {
            self.out.models.push(Placed { mesh, at: Vec3::new(at.x, self.y + y, at.y), quarter: quarter % 4, tint });
        }
    }

    /// Model on the floor, with its solid box.
    fn stand(&mut self, mesh: MeshId, at: Vec2, quarter: u8, tint: Rgb) {
        self.stack(mesh, at, 0.0, quarter, tint);
    }

    fn stack(&mut self, mesh: MeshId, at: Vec2, y: f32, quarter: u8, tint: Rgb) {
        let (lo, hi) = Placed { mesh, at: Vec3::new(at.x, y, at.y), quarter, tint }.bounds();
        self.add(flat(lo), flat(hi), (lo.y, hi.y), Stuff::Void, tint, true, false);
        self.put(mesh, at, y, quarter, tint);
    }

    fn fits(&self, mesh: MeshId, at: Vec2, quarter: u8) -> bool {
        let (lo, hi) = Placed { mesh, at: Vec3::new(at.x, 0.0, at.y), quarter, tint: PLAIN }.bounds();
        self.free(flat(lo), flat(hi))
    }

    /// Whoever works at it sits on the +Z side.
    fn desk(&mut self, at: Vec2, r: &mut StdRng) {
        if !self.fits(MeshId::OfficeDesk, at, 0) {
            return;
        }
        self.stand(MeshId::OfficeDesk, at, 0, PLAIN);
        self.put(MeshId::Computer, at + Vec2::new(-0.12, -0.05), 0.74, 0, PLAIN);
        self.put(MeshId::SwivelChair, at + Vec2::new(r.gen_range(-0.25..0.15), r.gen_range(0.62..0.95)), 0.0, 2, PLAIN);
    }

    /// Double shelves in a row along Z, full of goods.
    fn shelves(&mut self, at: Vec2, len: f32, r: &mut StdRng) {
        let n = len as i32;
        for k in 0..n {
            let p = at + Vec2::Y * (k as f32 + 0.5 - n as f32 * 0.5);
            if self.fits(MeshId::ShopShelf, p, 1) {
                self.stand(MeshId::ShopShelf, p, 1, PLAIN);
                let base = Vec3::new(p.x, self.y, p.y);
                let models = &mut self.out.models;
                stock(base, 1, r.gen_range(0..10_000), |g| {
                    if models.len() < MODELS_MAX {
                        models.push(g);
                    }
                });
            }
        }
    }

    /// Room with walls all around and doors in the middle of them: furniture stays in the corners.
    fn furnish(&mut self, room: Rect, r: &mut StdRng) {
        let (lo, hi) = (room.0 + 0.10, room.1 - 0.10);
        let size = hi - lo;
        if size.min_element() < 2.6 {
            return;
        }
        let colors = [[0.32, 0.60, 0.50], [0.85, 0.36, 0.30], [0.36, 0.48, 0.90], [0.95, 0.76, 0.36], [0.55, 0.55, 0.58]];
        let c: Rgb = colors[r.gen_range(0..colors.len())];
        let flip = if r.gen_bool(0.5) { 1.0 } else { -1.0 };
        let deep = size.y > 5.4;
        // Middle of something of `w` by `d` meters, `u` along X from the corner (sx, sz)
        let corner = |sx: f32, sz: f32, u: f32, w: f32, d: f32| Vec2::new(if sx < 0.0 { lo.x + u + w * 0.5 } else { hi.x - u - w * 0.5 }, if sz < 0.0 { lo.y + d * 0.5 } else { hi.y - d * 0.5 });
        // Looking away from the wall at that side of X
        let (from_flip, from_other) = if flip > 0.0 { (3, 1) } else { (1, 3) };
        match r.gen_range(0..9) {
            // Bedroom
            0..=2 if size.x > 4.0 && deep => {
                let double = r.gen_bool(0.6);
                let (bed, w) = if double { (MeshId::BedDouble, 1.60) } else { (MeshId::BedSingle, 1.0) };
                self.stand(bed, corner(flip, -1.0, 0.0, w, 2.10), 0, PLAIN);
                self.stand(MeshId::Wardrobe, corner(-flip, -1.0, 0.0, 1.0, 0.60), 0, PLAIN);
                self.stand(MeshId::Drawers, corner(flip, 1.0, 0.0, 0.90, 0.45), 2, PLAIN);
            }
            // Bathroom
            3 if self.k > 0 || self.s.style().usage != Usage::House => {
                self.stand(MeshId::Toilet, corner(flip, -1.0, 0.12, 0.40, 0.68), 0, PLAIN);
                self.stand(MeshId::Washbasin, corner(flip, -1.0, 0.75, 0.55, 0.46), 0, PLAIN);
                self.stand(MeshId::Drawers, corner(-flip, -1.0, 0.0, 0.90, 0.45), 0, [1.3, 1.45, 1.6]);
                self.stand(MeshId::PottedPlant, corner(flip, 1.0, 0.0, 0.70, 0.70), 0, PLAIN);
            }
            // Kitchen
            4 | 5 => {
                self.stand(MeshId::KitchenCounter, corner(flip, -1.0, 0.0, 1.20, 0.62), 0, PLAIN);
                self.stand(MeshId::Fridge, corner(-flip, -1.0, 0.0, 0.70, 0.70), 0, PLAIN);
                self.stand(MeshId::Stove, corner(-flip, -1.0, 0.70, 0.60, 0.62), 0, PLAIN);
                let table = corner(flip, 1.0, 0.25, 1.40, 0.90);
                self.stand(MeshId::DiningTable, table, 0, PLAIN);
                for x in [-0.33f32, 0.33] {
                    self.put(MeshId::WoodChair, table + Vec2::new(x, r.gen_range(-0.62..-0.45)), 0.0, 0, PLAIN);
                }
            }
            // Living room
            _ => {
                self.stand(MeshId::Sofa, corner(flip, 1.0, 0.0, 0.90, 1.60), from_flip, c);
                self.stand(MeshId::Television, corner(-flip, 1.0, 0.0, 0.40, 1.20), from_other, PLAIN);
                self.stand(MeshId::Bookcase, corner(-flip, -1.0, 0.1, 1.0, 0.32), 0, PLAIN);
                self.stand(MeshId::PottedPlant, corner(flip, -1.0, 0.0, 0.70, 0.70), 0, PLAIN);
            }
        }
        self.lamp((lo + hi) * 0.5);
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
            // Nothing hangs from a hole in the ceiling
            let out = |r: Option<Rect>| r.map_or(true, |k| at.cmplt(k.0).any() || at.cmpgt(k.1).any());
            if out(self.s.core) && out(self.s.hole(self.k + 1)) {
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
                    self.desk(Vec2::new(x, z), r);
                } else if r.gen_bool(0.5) {
                    let at = Vec2::new(x, z);
                    if self.free(at - 0.6, at + 0.6) {
                        self.stand(MeshId::FilingCabinet, at - Vec2::X * 0.24, 0, PLAIN);
                        self.stand(MeshId::FilingCabinet, at + Vec2::X * 0.24, 0, PLAIN);
                    }
                } else if self.fits(MeshId::PottedPlant, Vec2::new(x, z), 0) {
                    self.stand(MeshId::PottedPlant, Vec2::new(x, z), 0, PLAIN);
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
                self.shelves(Vec2::new(x, lo.y + 1.8 + len * 0.5), len, r);
            }
            x += 2.4;
        }
        // Counter with its till, on the side away from the door
        let side = if self.s.door > (x0 + hi.x) * 0.5 { x0 + 1.6 } else { hi.x - 1.8 };
        let at = Vec2::new(side, hi.y - 1.6);
        if self.fits(MeshId::Checkout, at, 1) {
            self.stand(MeshId::Checkout, at, 1, PLAIN);
        }
        // Drinks along the back wall, away from the door to the roof
        let mut x = (x0 + 0.75).max(self.s.roof_door().x + 1.5);
        while x < hi.x - 0.65 {
            let at = Vec2::new(x, lo.y + 0.38);
            if self.fits(MeshId::DrinksFridge, at, 0) {
                self.stand(MeshId::DrinksFridge, at, 0, PLAIN);
            }
            x += 1.27;
        }
        self.lamps();
    }

    fn spot(&mut self, at: Vec2, y: f32, yaw: f32, act: Act, r: &mut StdRng) {
        if self.out.spots.len() < SPOTS_MAX {
            self.out.spots.push(Spot { at: Vec3::new(at.x, self.y + y, at.y), yaw, act, seed: r.gen(), role: Role::Guest, span: 0.0 });
        }
    }

    /// Solid box on the floor, if there is room for it.
    fn block(&mut self, at: Vec2, size: Vec3, stuff: Stuff, col: Rgb) -> bool {
        let h = Vec2::new(size.x, size.z) * 0.5;
        let free = self.free(at - h, at + h);
        if free {
            self.add(at - h, at + h, (0.0, size.y), stuff, col, true, false);
        }
        free
    }

    fn speaker(&mut self, at: Vec2, face: Vec2) {
        if !self.block(at, Vec3::new(0.62, 1.70, 0.62), Stuff::Plain, [0.020, 0.020, 0.024]) {
            return;
        }
        for (y, w) in [(0.22, 0.46), (0.76, 0.46), (1.30, 0.22)] {
            let (c, side) = (at + face * 0.315, Vec2::new(face.y, face.x).abs());
            self.add(c - side * w * 0.5 - face * 0.012, c + side * w * 0.5 + face * 0.012, (y, y + w), Stuff::Cloth, [0.075, 0.075, 0.085], false, false);
        }
    }

    /// Counter along the back wall with bottles behind it and stools in front. Returns where it ends.
    fn counter(&mut self, (x0, x1): (f32, f32), v: Venue, r: &mut StdRng) -> f32 {
        let z = self.s.lo.y;
        let len = x1 - x0;
        let (top, wood) = (mul_rgb(OAK, 0.55), mul_rgb(OAK, 0.34));
        let glow = v.color();
        self.add(Vec2::new(x0, z + 1.55), Vec2::new(x1, z + 2.05), (0.0, 1.04), Stuff::Wood, wood, true, false);
        self.add(Vec2::new(x0 - 0.05, z + 1.48), Vec2::new(x1 + 0.05, z + 2.20), (1.04, 1.10), Stuff::Wood, top, true, false);
        self.add(Vec2::new(x0 + 0.05, z + 2.05), Vec2::new(x1 - 0.05, z + 2.07), (0.90, 0.95), Stuff::Light, glow, false, false);
        self.add(Vec2::new(x0, z + 2.05), Vec2::new(x1, z + 2.16), (0.16, 0.20), Stuff::Plain, STEEL, false, false);
        // Shelves with light behind the bottles
        self.add(Vec2::new(x0, z), Vec2::new(x1, z + 0.42), (0.0, 0.92), Stuff::Wood, wood, true, false);
        self.add(Vec2::new(x0, z), Vec2::new(x1, z + 0.03), (0.92, 2.25), Stuff::Light, mul_rgb(glow, 0.30), false, false);
        for y in [1.32f32, 1.74, 2.20] {
            self.add(Vec2::new(x0, z + 0.03), Vec2::new(x1, z + 0.32), (y, y + 0.03), Stuff::Wood, top, false, false);
        }
        let tints = [[0.55, 0.85, 0.45], [0.95, 0.60, 0.25], [0.95, 0.92, 0.80], [0.55, 0.25, 0.18], [0.45, 0.65, 0.95]];
        for k in 0..(len / 0.98) as i32 {
            for y in [0.93f32, 1.355, 1.775] {
                self.put(MeshId::GoodsBottles, Vec2::new(x0 + 0.52 + k as f32 * 0.98, z + 0.18), y, 0, tints[r.gen_range(0..tints.len())]);
            }
        }
        let mut x = x0 + 0.5;
        while x < x1 - 0.3 {
            let at = Vec2::new(x, z + 2.66);
            self.deco(at, 0.0, (0.40, 0.03, 0.40), Stuff::Plain, STEEL);
            self.deco(at, 0.03, (0.05, 0.68, 0.05), Stuff::Plain, STEEL);
            self.deco(at, 0.71, (0.36, 0.08, 0.36), Stuff::Cloth, mul_rgb(glow, 0.22));
            if r.gen_bool(0.35) {
                self.spot(Vec2::new(x + 0.42, z + 2.62), 0.0, std::f32::consts::PI + r.gen_range(-0.5..0.5), Act::Stand, r);
            }
            x += 0.95;
        }
        // Who serves
        for k in 0..if len > 6.0 { 2 } else { 1 } {
            self.spot(Vec2::new(x0 + len * (0.3 + 0.42 * k as f32), z + 0.98), 0.0, r.gen_range(-0.4..0.4), Act::Stand, r);
        }
        z + 3.2
    }

    /// Table for two with somebody at it.
    fn table(&mut self, at: Vec2, chance: f64, r: &mut StdRng) {
        if !self.free(at - Vec2::new(0.8, 1.05), at + Vec2::new(0.8, 1.05)) || !self.fits(MeshId::DiningTable, at, 0) {
            return;
        }
        self.stand(MeshId::DiningTable, at, 0, [0.55, 0.50, 0.48]);
        self.put(MeshId::WaterBottle, at + Vec2::new(r.gen_range(-0.4..0.4), r.gen_range(-0.2..0.2)), 0.75, 0, [0.9, 0.7, 0.3]);
        for s in [-1.0f32, 1.0] {
            let seat = at + Vec2::new(r.gen_range(-0.25..0.25), s * 0.72);
            self.put(MeshId::WoodChair, seat, 0.0, if s > 0.0 { 2 } else { 0 }, [0.6; 3]);
            if r.gen_bool(chance) {
                self.spot(seat, 0.45, if s > 0.0 { std::f32::consts::PI } else { 0.0 }, Act::Sit, r);
            }
        }
    }

    /// Bars, discos and night clubs.
    fn nightlife(&mut self, v: Venue, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + if self.s.has_stairs() { WELL + HALL } else { 0.0 };
        self.out.venue = Some(v);
        let glow = v.color();
        // Not in front of the door to the roof; the way behind it is at its right end
        let start = if self.s.has_stairs() { x0 + 0.5 } else { self.s.roof_door().x + 1.3 };
        let end = (hi.x - 1.15).min(start + 9.5);
        let z0 = self.counter((start, end), v, r) + 0.3;
        // Strips of light along the walls
        for y in [0.06f32, 2.7] {
            self.add(Vec2::new(hi.x - 0.04, lo.y), Vec2::new(hi.x - 0.005, hi.y), (y, y + 0.05), Stuff::Neon, glow, false, false);
        }
        self.add(Vec2::new(self.s.door + 1.1, hi.y - 0.04), Vec2::new(hi.x, hi.y - 0.005), (2.7, 2.75), Stuff::Neon, glow, false, false);
        let z1 = hi.y - 2.3;
        if v == Venue::Bar {
            let mut z = z0 + 1.0;
            while z < z1 {
                let mut x = x0 + 1.3;
                while x < hi.x - 1.35 {
                    self.table(Vec2::new(x, z), 0.55, r);
                    x += 2.7;
                }
                z += 3.0;
            }
            let tv = Vec2::new(hi.x - 0.25, z0 + 0.4);
            if self.fits(MeshId::Television, tv, 3) {
                self.stand(MeshId::Television, tv, 3, PLAIN);
            }
            self.lamps();
            return;
        }
        // Who plays, against the right wall, between two speakers
        let mid = (z0 + z1) * 0.5;
        let desk = Vec2::new(hi.x - 1.45, mid);
        if self.block(desk, Vec3::new(0.62, 1.02, 2.0), Stuff::Plain, [0.018, 0.018, 0.022]) {
            let front = desk.x - 0.31;
            self.add(Vec2::new(front - 0.02, mid - 0.9), Vec2::new(front, mid + 0.9), (0.30, 0.72), Stuff::Neon, glow, false, false);
            for s in [-0.55f32, 0.55] {
                self.deco(desk + Vec2::Y * s, 1.02, (0.40, 0.04, 0.40), Stuff::Plain, STEEL);
                self.deco(desk + Vec2::Y * s, 1.06, (0.27, 0.012, 0.27), Stuff::Plain, [0.01; 3]);
            }
            self.deco(desk, 1.02, (0.36, 0.06, 0.30), Stuff::Light, [0.15, 0.9, 0.35]);
            self.spot(Vec2::new(hi.x - 0.62, mid), 0.0, -std::f32::consts::FRAC_PI_2, Act::Mix, r);
            for s in [-1.0f32, 1.0] {
                self.speaker(Vec2::new(hi.x - 1.35, mid + s * 1.55), Vec2::NEG_X);
            }
        }
        // The floor: tiles that light up
        let (a, b) = (Vec2::new(x0 + if v == Venue::Club { 2.2 } else { 0.9 }, z0), Vec2::new(hi.x - 2.6, z1));
        let n = ((b - a) / 1.0).floor().max(Vec2::ZERO);
        let from = (a + b - n) * 0.5;
        // All over the floor, however big it is
        let crowd = (24.0 / (n.x * n.y).max(1.0)).min(0.55) as f64;
        for i in 0..n.x as i32 {
            for j in 0..n.y as i32 {
                let at = from + Vec2::new(i as f32 + 0.5, j as f32 + 0.5);
                if !self.free(at - 0.5, at + 0.5) {
                    continue;
                }
                let shine = if v == Venue::Disco { 0.42 } else { 0.10 };
                self.add(at - 0.47, at + 0.47, (0.02, 0.045), Stuff::Neon, mul_rgb(glow, shine), false, false);
                if r.gen_bool(crowd) {
                    self.spot(at + Vec2::new(r.gen_range(-0.2..0.2), r.gen_range(-0.2..0.2)), 0.04, r.gen_range(-3.1..3.1), Act::Dance, r);
                }
            }
        }
        if v == Venue::Club {
            // Sofas along the hall, and somebody on them
            let mut z = z0 + 0.9;
            while z < z1 {
                let at = Vec2::new(x0 + 0.60, z);
                if self.fits(MeshId::Sofa, at, 1) {
                    self.stand(MeshId::Sofa, at, 1, [0.42, 0.06, 0.16]);
                    if r.gen_bool(0.7) {
                        self.spot(at + Vec2::new(0.12, r.gen_range(-0.35..0.35)), 0.46, std::f32::consts::FRAC_PI_2, Act::Sit, r);
                    }
                }
                z += 2.1;
            }
        }
        // Truss with the lights over the floor
        let y = (self.tall - 0.5).min(3.6);
        for s in [0.25f32, 0.75] {
            let z = z0 + (z1 - z0) * s;
            self.add(Vec2::new(x0 + 0.3, z - 0.06), Vec2::new(hi.x - 0.3, z + 0.06), (y, y + 0.12), Stuff::Plain, STEEL, false, false);
            for k in 0..4 {
                let at = Vec2::new(x0 + (hi.x - x0) * (k as f32 + 0.5) / 4.0, z);
                self.deco(at, y - 0.24, (0.20, 0.24, 0.20), Stuff::Neon, glow);
                if self.out.lamps.len() < LAMPS {
                    self.out.lamps.push(Vec3::new(at.x, self.y + y - 0.5, at.y));
                }
            }
        }
    }

    fn lobby(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let sofa = [[0.72, 0.26, 0.22], [0.30, 0.44, 0.78], [0.34, 0.34, 0.37]][r.gen_range(0..3)];
        for k in 0..12 {
            // Around the walls
            let u = (k % 3) as f32 * 0.28 + 0.22;
            let at = match k / 3 {
                0 => Vec2::new(lo.x + (hi.x - lo.x) * u, hi.y - 0.7),
                1 => Vec2::new(lo.x + (hi.x - lo.x) * u, lo.y + 0.7),
                2 => Vec2::new(hi.x - 0.7, lo.y + (hi.y - lo.y) * u),
                _ => continue,
            };
            let q = [2, 0, 3][k / 3];
            if self.fits(MeshId::Sofa, at, q) {
                self.stand(MeshId::Sofa, at, q, sofa);
                self.stand(MeshId::PottedPlant, at + if q == 3 { Vec2::Y * 1.3 } else { Vec2::X * 1.3 }, 0, PLAIN);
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
                for k in 0..4 {
                    let p = at + Vec2::Y * (k as f32 - 1.5) * 1.04;
                    for level in 0..r.gen_range(0..4) {
                        let shade = r.gen_range(0.85..1.12);
                        self.stack(MeshId::PalletLoad, p, level as f32 * 1.152, 0, [shade; 3]);
                    }
                }
            }
            x += 3.4;
        }
        self.lamps();
    }
}

/// Builds floor `k` of a building in `out`, always the same for the same building.
pub fn build(s: &Shape, k: usize, out: &mut Floor) {
    out.clear();
    out.level = k;
    let mut r = StdRng::seed_from_u64(s.seed ^ (k as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let y = s.level(k);
    let last = k + 1 == s.levels();
    let mut m = Maker { s, k, y, tall: s.level(k + 1) - y - SLAB, out };
    let usage = s.style().usage;
    let paints = [[0.62, 0.56, 0.45], [0.47, 0.55, 0.52], [0.58, 0.58, 0.56], [0.55, 0.47, 0.42], [0.42, 0.49, 0.58]];
    let mut paint: Rgb = paints[r.gen_range(0..paints.len())];
    let street = k == 0 && s.has_street();
    let venue = s.venue.filter(|_| street);
    if let Some(v) = venue {
        paint = if v == Venue::Bar { [0.20, 0.085, 0.045] } else { [0.045, 0.040, 0.060] };
    }
    let (stuff, col) = match usage {
        _ if venue == Some(Venue::Bar) => (Stuff::Wood, mul_rgb(OAK, 0.6)),
        _ if venue.is_some() => (Stuff::Stone, [0.055, 0.052, 0.065]),
        u if u.is_civic() => {
            let (stuff, col, wall) = civic::finish(u, k);
            paint = wall;
            (stuff, col)
        }
        Usage::Depot | Usage::Lobby => (Stuff::Stone, [0.30, 0.29, 0.27]),
        Usage::Offices if !street => (Stuff::Cloth, [0.10, 0.12, 0.15]),
        _ if street && usage != Usage::House => (Stuff::Stone, [0.36, 0.33, 0.29]),
        _ => (Stuff::Wood, OAK),
    };
    let hole = (s.has_stairs() && k > 0).then(|| s.well());
    m.slab(0.0, [hole, s.hole(k)], stuff, col);
    if last {
        let tall = m.tall;
        m.slab(tall + SLAB, [None; 2], Stuff::Stone, STEEL);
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
        Usage::Police => m.police(paint, &mut r),
        Usage::Hospital => m.hospital(paint, &mut r),
        Usage::Mall => m.mall(paint, &mut r),
        Usage::House if street => {
            let x0 = s.lo.x + WELL + HALL;
            m.furnish((Vec2::new(x0, s.lo.y), Vec2::new(s.hi.x, s.hi.y - 2.2)), &mut r);
        }
        _ if street => match venue {
            Some(v) => m.nightlife(v, &mut r),
            None => m.store(&mut r),
        },
        Usage::Offices => m.offices(&mut r),
        _ => m.rooms(paint, &mut r),
    }
}

/// Unit cubes of each material, in the order of `Stuff`: color and size come from the instance.
pub fn cube(stuff: Stuff) -> wiel_engine::types::MeshData {
    use wiel_engine::types::{MAT_CLOTH, MAT_CONCRETE, MAT_PLAIN, MAT_WOOD};
    let mat = match stuff {
        Stuff::Plain | Stuff::Light | Stuff::Neon | Stuff::Void => MAT_PLAIN,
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

    /// Room to dance, to serve and to sit, and nobody inside a wall or on top of somebody else.
    #[test]
    fn bars_and_discos_have_people_where_there_is_room() {
        for (i, st) in STYLES.iter().enumerate() {
            if st.street.is_none() || !matches!(st.usage, Usage::Homes | Usage::Offices | Usage::Store) {
                continue;
            }
            for v in Venue::ALL {
                for seed in 0..5 {
                    let mut s = Shape::new(i, Vec3::new(1.05, 1.0, 1.0), seed);
                    s.venue = Some(v);
                    let mut f = Floor::new();
                    build(&s, 0, &mut f);
                    let count = |a: Act| f.spots.iter().filter(|p| p.act == a).count();
                    assert_eq!(f.venue, Some(v));
                    assert!(f.doors.iter().filter(|d| d.front).count() == 1);
                    assert!(count(Act::Stand) >= 1, "{:?} {v:?}: nobody serves", st.mesh);
                    if v != Venue::Bar {
                        assert!(count(Act::Dance) >= 6 && count(Act::Mix) == 1, "{:?} {v:?}: {} dance, {} play", st.mesh, count(Act::Dance), count(Act::Mix));
                    }
                    for (n, p) in f.spots.iter().enumerate() {
                        let q = flat(p.at);
                        assert!(q.cmpgt(s.lo + 0.2).all() && q.cmplt(s.hi - 0.2).all(), "{:?} {v:?}: {p:?} is in the wall", st.mesh);
                        if p.act != Act::Sit {
                            let hit = f.pieces.iter().find(|b| b.solid && b.hi.y > p.at.y + 0.3 && b.lo.y < p.at.y + 1.6 && flat(p.at.clamp(b.lo, b.hi)).distance(q) < 0.2);
                            assert!(hit.is_none(), "{:?} {v:?}: {p:?} is in {hit:?}", st.mesh);
                        }
                        assert!(f.spots[..n].iter().all(|o| flat(o.at).distance(q) > 0.4), "{:?} {v:?}: two people at {q}", st.mesh);
                    }
                }
            }
        }
    }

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
                assert_eq!((&a.pieces, &a.models), (&b.pieces, &b.models));
                assert!(a.models.len() < MODELS_MAX, "{:?} floor {k}: {} models", st.mesh, a.models.len());
                assert!(a.pieces.len() < PIECES, "{:?} floor {k}: {}", st.mesh, a.pieces.len());
                assert_eq!(s.storey_at(s.level(k) + 0.1), k);
                for p in &a.pieces {
                    let slack = 0.01;
                    assert!(p.lo.x > s.outer.0.x - slack && p.hi.x < s.outer.1.x + slack && p.lo.z > s.outer.0.y - slack && p.hi.z < s.outer.1.y + slack, "{:?}: {p:?} sticks out", st.mesh);
                }
            }
        }
    }

    /// Every usage has its furniture, within the walls and under the ceiling, and no two pieces that stand
    /// on the floor are in the same place.
    #[test]
    fn furniture_stands_inside_and_apart() {
        for (i, st) in STYLES.iter().enumerate() {
            let mut most = (0, 0);
            for seed in 0..6 {
                let s = Shape::new(i, Vec3::new(1.1, 1.0, 1.05), seed);
                for k in 0..s.levels() {
                    let mut f = Floor::new();
                    build(&s, k, &mut f);
                    most = most.max((f.models.len(), f.pieces.len()));
                    for m in &f.models {
                        let (lo, hi) = m.bounds();
                        assert!(flat(lo).cmpge(s.lo - 0.02).all() && flat(hi).cmple(s.hi + 0.02).all(), "{:?} {k}: {m:?}", st.mesh);
                        assert!(lo.y > s.level(k) - 0.01 && hi.y < s.level(k + 1) - SLAB, "{:?} {k}: {m:?}", st.mesh);
                    }
                    let solid: Vec<_> = f.pieces.iter().filter(|p| p.stuff == Stuff::Void).collect();
                    for (n, p) in solid.iter().enumerate() {
                        let over = |q: &Piece| (p.hi.min(q.hi) - p.lo.max(q.lo)).min_element() > 0.03;
                        assert!(!solid[..n].iter().any(|q| over(q)), "{:?} {k}: {p:?}", st.mesh);
                    }
                }
            }
            println!("{:?}: {} models and {} boxes on the fullest floor", st.mesh, most.0, most.1);
            assert!(most.0 > 0, "{:?} is empty", st.mesh);
        }
    }

    /// Floods a grid of 25 cm with the size of the player.
    #[test]
    fn every_floor_can_be_walked_from_the_door_to_the_stairs_the_lift_and_the_rooms() {
        const STEP: f32 = 0.25;
        for (i, st) in STYLES.iter().enumerate() {
            for (n, (scale, seed)) in [(Vec3::ONE, 1u64), (Vec3::new(1.2, 1.0, 1.1), 9), (Vec3::new(0.95, 1.0, 1.0), 40)].into_iter().cycle().take(12).enumerate() {
                let mut s = Shape::new(i, scale, seed);
                let shop = s.has_street() && matches!(st.usage, Usage::Homes | Usage::Offices | Usage::Store);
                s.venue = [None, Some(Venue::Bar), Some(Venue::Disco), Some(Venue::Club)][n / 3].filter(|_| shop);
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
                        let void = s.hole(k).is_some_and(|h| p.cmpgt(h.0).all() && p.cmplt(h.1).all());
                        !hit && !void && !(s.has_stairs() && p.cmpgt(a).all() && p.cmplt(b).all())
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
                    let lost = (0..n.x * n.y).filter(|&c| !seen[c as usize] && open(at(c % n.x, c / n.x))).map(|c| at(c % n.x, c / n.x));
                    let (from, to) = lost.fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(p), b.max(p)));
                    assert!(got * 100 > free * 93, "{name}: {got} of {free}, what is left goes from {from} to {to}");
                }
            }
        }
    }
}
