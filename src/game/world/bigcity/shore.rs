//! What stands on the sand of BIG CITY, block by block. The pieces of the map and the places of the
//! people (`beach.rs`) come from the same list.

use glam::Vec2;
use rand::Rng;

use super::{lot, on_side, rng};
use crate::game::models::bigcity::{district, height, sides, District, BLOCKS, COURT, HALF};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Thing {
    Palm,
    Hut,
    /// A parasol with its two loungers.
    Shade,
    Court,
    Towel,
}

/// The most things that a block has.
const MOST: usize = 40;

/// Things of a block: what, where and its yaw.
pub struct Shore {
    list: [(Thing, Vec2, f32); MOST],
    len: usize,
    /// Whether it has the street of the seafront: most people stay close to it.
    pub busy: bool,
}

impl Shore {
    pub fn iter(&self) -> impl Iterator<Item = (Thing, Vec2, f32)> + '_ {
        self.list[..self.len].iter().copied()
    }

    fn push(&mut self, what: Thing, at: Vec2, yaw: f32) {
        debug_assert!(self.len < MOST);
        if self.len < MOST {
            self.list[self.len] = (what, at, yaw);
            self.len += 1;
        }
    }

    /// Whether a towel fits at `p`.
    fn has_room(&self, p: Vec2, shop: Option<f32>) -> bool {
        let [length, width, _] = COURT;
        shop.map_or(true, |x| (p.x - x).abs() > 9.0)
            && self.iter().all(|(what, at, _)| {
                let d = (p - at).abs();
                match what {
                    Thing::Palm => d.length() > 1.7,
                    Thing::Hut => d.x > 3.4,
                    Thing::Shade => d.length() > 3.3,
                    Thing::Court => d.x > length + 2.0 || d.y > width + 2.2,
                    Thing::Towel => d.length() > 2.7,
                }
            })
    }
}

/// Every block with sand.
pub fn blocks() -> impl Iterator<Item = (i32, i32)> {
    (0..BLOCKS).map(|ix| (ix, BLOCKS - 1)).filter(|&(ix, iz)| district(ix, iz) == District::Beach)
}

/// Ends along X of the sand that `x` is on.
pub fn stretch(x: f32) -> (f32, f32) {
    let on_sand = |ix: i32| (0..BLOCKS).contains(&ix) && district(ix, BLOCKS - 1) == District::Beach;
    let mut ix = ((x + HALF) / (HALF * 2.0) * BLOCKS as f32).floor() as i32;
    let mut last = ix;
    while on_sand(ix - 1) {
        ix -= 1;
    }
    while on_sand(last + 1) {
        last += 1;
    }
    (on_side(ix, BLOCKS - 1, 0, 0.0, 0.0).x, on_side(last, BLOCKS - 1, 1, 0.0, 0.0).x)
}

/// How much the sand goes down toward the sea at `p`, in radians.
pub fn slope(p: Vec2) -> f32 {
    (height(p.x, p.y - 0.5) - height(p.x, p.y + 0.5)).atan()
}

/// Middle of the shop on the seafront, if the block has one.
pub fn shop(ix: i32, iz: i32) -> Option<f32> {
    let mut r = rng(ix, iz, 99);
    (sides(ix, iz)[2].is_street() && r.gen_bool(0.55)).then(|| lot(ix, iz).0.x + r.gen_range(-12.0..12.0))
}

/// The things of a block of the beach.
pub fn plan(ix: i32, iz: i32) -> Shore {
    let (c, half) = lot(ix, iz);
    let top = c.y - half.y;
    let mut s = Shore { list: [(Thing::Palm, Vec2::ZERO, 0.0); MOST], len: 0, busy: sides(ix, iz)[2].is_street() };
    // Palms by the street, the hut of the lifeguard and rows of parasols on the dry sand
    let mut r = rng(ix, iz, 5);
    for n in 0..5 {
        let p = Vec2::new(c.x - 26.0 + n as f32 * 13.0 + r.gen_range(-2.5..2.5), top + r.gen_range(13.0..16.0));
        s.push(Thing::Palm, p, r.gen_range(0.0..6.28));
    }
    let hut = (ix + iz) % 2 == 0;
    if hut {
        s.push(Thing::Hut, Vec2::new(c.x, HALF - 27.0), 0.0);
    }
    for row in 0..2 {
        for n in 0..7 {
            let x = -26.0 + n as f32 * 8.6;
            if r.gen_bool(0.72) && !(hut && x.abs() < 6.0) {
                s.push(Thing::Shade, Vec2::new(c.x + x + r.gen_range(-1.0..1.0), HALF - 30.0 + row as f32 * 6.5), r.gen_range(-0.2..0.2));
            }
        }
    }
    // Other dice, so that the rest stays where it was
    let mut r = rng(ix, iz, 300);
    let shop = shop(ix, iz);
    if s.busy && shop.is_none() {
        s.push(Thing::Court, Vec2::new(c.x, top + 6.0), 0.0);
    }
    let mut left = if s.busy { 7 } else { 2 };
    for _ in 0..60 {
        let p = Vec2::new(c.x + r.gen_range(-27.0..27.0), r.gen_range(HALF - 47.0..HALF - 34.5));
        if left == 0 {
            break;
        }
        if s.has_room(p, shop) {
            let yaw = r.gen_range(-0.35..0.35f32);
            s.push(Thing::Towel, p, yaw);
            left -= 1;
            // Two that came together
            let mate = p + Vec2::new(yaw.cos(), -yaw.sin()) * 1.15;
            let alone = s.iter().filter(|(_, at, _)| *at != p).all(|(what, at, _)| at.distance(mate) > if what == Thing::Shade { 3.3 } else { 2.0 });
            if left > 0 && r.gen_bool(0.45) && alone && shop.map_or(true, |x| (mate.x - x).abs() > 8.6) && s.iter().all(|(what, at, _)| what != Thing::Court || (mate - at).abs().x > COURT[0] + 1.5 || (mate - at).abs().y > COURT[1] + 1.8) {
                s.push(Thing::Towel, mate, yaw);
                left -= 1;
            }
        }
    }
    s
}
