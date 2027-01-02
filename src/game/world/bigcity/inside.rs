//! What can be entered and climbed in BIG CITY. Every building keeps where its door and its roof
//! are. Only one has an inside, the one the player is at: three floors in memory that is reserved
//! once, made from the seed of the building when the player gets to the door and dropped later.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::math::{Aabb, Ray};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::{gap, City, NO_SLOT};
use crate::game::ids::MeshId;
use crate::game::models::catalog::Placed;
use crate::game::models::lettering::glyph;
use crate::game::models::rooms::{self, Door, Floor, Piece, Quarters, Shape, Sign, Spot, Stuff, Venue, DOOR, DOORS_MAX};
use crate::game::models::{terrain_height, viaduct};
use super::viaduct::STEP as KERB;

/// Meters from the player to a door when the inside appears, and when it goes.
const OPEN: f32 = 9.0;
const SHUT: f32 = 12.0;
/// How far in front of the facade somebody is already in the doorway.
const PORCH: f32 = 1.0;
const STEP: f32 = 0.45;
const BODY: f32 = 1.7;
/// Height over the street from which somebody is on a floor or a roof.
const UP: f32 = 2.0;
/// Steps of the player that the squad walks after, and the distance between them.
const TRAIL: usize = 256;
const STRIDE: f32 = 0.5;
/// Distance at which a lift or a door is used.
const REACH: f32 = 1.3;
/// Distance from the feet to the middle of a door that the hand reaches, and to a leaf that somebody
/// who walks into it opens.
const HANDLE: f32 = 1.75;
const PUSH: f32 = 0.95;
/// Openings per second of a door.
const TURN: f32 = 3.4;
/// Distance to which the doors are marked.
const MARKS: f32 = 48.0;
/// Lights of an inside in a frame, how far they reach, and the distance to which signs are read.
const LIGHTS: usize = 8;
const GLOW: f32 = 19.0;
const READ: f32 = 45.0;

/// Roof in the world.
pub struct Deck {
    pub y: f32,
    lo: Vec2,
    hi: Vec2,
    blocks: Vec<(Vec2, Vec2)>,
    pub hatch: Vec2,
}

pub struct Site {
    pub mesh: MeshId,
    shape: Shape,
    at: Vec3,
    turn: u8,
    /// Facades.
    pub lo: Vec2,
    pub hi: Vec2,
    /// The box that everybody outside bumps into.
    own: Aabb,
    /// Middle of the door, the way out of it, and the first free place in front.
    pub door: Vec2,
    out: Vec2,
    pub entrance: Vec2,
    pub deck: Option<Deck>,
    /// The tower over a podium, or the podium under a tower.
    pair: Option<u32>,
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

fn up(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

fn holds(lo: Vec2, hi: Vec2, p: Vec2) -> bool {
    p.cmpge(lo).all() && p.cmple(hi).all()
}

/// Seconds that somebody is out of sight on the way between two heights.
fn climb_time(rise: f32) -> f32 {
    (2.5 + rise.abs() * 0.25).min(14.0)
}

impl Site {
    /// `None` for what nobody enters or climbs.
    pub(super) fn new(mesh: MeshId, at: Vec3, yaw: f32, scale: Vec3, own: Aabb) -> Option<Self> {
        let style = rooms::style_of(mesh)?;
        let seed = (at.x * 8.0) as i64 as u64 ^ ((at.z * 8.0) as i64 as u64) << 24;
        let mut shape = Shape::new(style, scale, seed);
        if mesh == MeshId::CityBarracks {
            shape.quarters = super::quarters_at(flat(at));
        }
        let turn = (yaw / std::f32::consts::FRAC_PI_2).round() as i32;
        let mut s = Self { mesh, at, turn: turn.rem_euclid(4) as u8, lo: Vec2::ZERO, hi: Vec2::ZERO, own, door: Vec2::ZERO, out: Vec2::ZERO, entrance: Vec2::ZERO, deck: None, pair: None, shape };
        (s.lo, s.hi) = s.area(s.shape.outer);
        s.door = s.place(Vec2::new(s.shape.door, s.shape.outer.1.y));
        s.out = s.turned(Vec2::Y);
        s.find_deck();
        Some(s)
    }

    /// What goes on over the terrace of a tower.
    pub(super) fn tier(&self) -> Option<(Vec2, Vec2)> {
        let stepped = matches!(self.mesh, MeshId::TowerTall | MeshId::SkylineDeco);
        self.deck.as_ref().filter(|_| stepped).map(|d| d.blocks[0])
    }

    pub(super) fn lower(&mut self, y: f32) {
        self.own.max.y = y;
    }

    fn find_deck(&mut self) {
        self.deck = self.shape.deck().map(|r| {
            let (lo, hi) = self.area((r.lo, r.hi));
            Deck { y: self.at.y + r.y, lo, hi, blocks: r.blocks.iter().map(|&b| self.area(b)).collect(), hatch: self.place(r.hatch) }
        });
    }

    /// Joins a tower to the podium around it.
    pub(super) fn join(podium: (usize, &mut Site), tower: (usize, &mut Site)) {
        let (a, b) = (podium.1, tower.1);
        let (lo, hi) = (a.local(b.lo), a.local(b.hi));
        a.shape.core = Some((lo.min(hi), lo.max(hi)));
        a.find_deck();
        (a.pair, b.pair) = (Some(tower.0 as u32), Some(podium.0 as u32));
        (b.door, b.out) = (a.door, a.out);
    }

    pub(super) fn is_tower(&self) -> bool {
        !self.shape.has_street()
    }

    /// No windows toward the buildings next to it.
    pub(super) fn close_sides(&mut self, others: &[(Vec2, Vec2)]) {
        for side in 0..4 {
            let (lo, hi) = self.shape.outer;
            let mid = (lo + hi) * 0.5;
            let p = self.place(match side {
                0 => Vec2::new(mid.x, hi.y + 0.8),
                1 => Vec2::new(hi.x + 0.8, mid.y),
                2 => Vec2::new(mid.x, lo.y - 0.8),
                _ => Vec2::new(lo.x - 0.8, mid.y),
            });
            self.shape.blind[side] = !self.is_tower() && others.iter().any(|&(a, b)| (a, b) != (self.lo, self.hi) && !holds(a, b, (self.lo + self.hi) * 0.5) && holds(a, b, p));
        }
    }

    fn turned(&self, v: Vec2) -> Vec2 {
        match self.turn {
            0 => v,
            1 => Vec2::new(v.y, -v.x),
            2 => -v,
            _ => Vec2::new(-v.y, v.x),
        }
    }

    fn place(&self, v: Vec2) -> Vec2 {
        flat(self.at) + self.turned(v)
    }

    fn local(&self, p: Vec2) -> Vec2 {
        let v = p - flat(self.at);
        match self.turn {
            0 => v,
            1 => Vec2::new(-v.y, v.x),
            2 => -v,
            _ => Vec2::new(v.y, -v.x),
        }
    }

    fn area(&self, (a, b): (Vec2, Vec2)) -> (Vec2, Vec2) {
        let (a, b) = (self.place(a), self.place(b));
        (a.min(b), a.max(b))
    }

    pub fn levels(&self) -> usize {
        self.shape.levels()
    }

    pub fn trade(&self) -> Option<&'static str> {
        self.shape.trade()
    }

    pub fn quarters(&self) -> Option<Quarters> {
        (self.mesh == MeshId::CityBarracks).then_some(self.shape.quarters)
    }

    pub fn venue(&self) -> Option<Venue> {
        self.shape.venue
    }

    /// In the doorway, inside the wall or right in front of it.
    fn at_door(&self, q: Vec2) -> bool {
        self.shape.has_street() && (q.x - self.shape.door).abs() < DOOR.0 && q.y > self.shape.hi.y - 0.8 && q.y < self.shape.outer.1.y + PORCH
    }

    /// Somebody at `p` is in the building, under the roof.
    fn contains(&self, p: Vec3) -> bool {
        let top = self.at.y + self.shape.level(self.shape.levels());
        let bottom = self.at.y + self.shape.level(0) - 1.0;
        if p.y > top - 0.5 || p.y < bottom {
            return false;
        }
        let q = self.local(flat(p));
        holds(self.shape.outer.0, self.shape.outer.1, q) || self.at_door(q) && p.y < self.at.y + self.shape.level(0) + 1.6
    }

    fn storey(&self, y: f32) -> usize {
        self.shape.storey_at(y - self.at.y)
    }

    /// The floor that a camera at `y` sees: the last one under it, also in a jump or near the ceiling.
    fn seen_from(&self, y: f32) -> usize {
        (1..self.shape.levels()).take_while(|&k| y - self.at.y > self.shape.level(k) + 0.4).count()
    }

    /// What holds somebody whose feet are at `feet`.
    fn floor(&self, p: Vec2, feet: f32) -> f32 {
        let (q, s) = (self.local(p), &self.shape);
        let (a, b) = s.well();
        let in_well = s.has_stairs() && holds(a, b, q);
        let reach = feet - self.at.y + 0.62;
        let mut best = s.ramp(q).filter(|&y| y <= reach).unwrap_or(s.level(0)).max(s.level(0));
        for k in 0..s.levels() {
            if s.hole(k).is_some_and(|h| holds(h.0, h.1, q)) {
                continue;
            }
            let y = if !in_well { s.level(k) } else if k + 1 < s.levels() { s.flight(k, q) } else { continue };
            if y <= reach {
                best = best.max(y);
            }
        }
        self.at.y + best
    }

    /// Highest that the feet get before the head touches the ceiling.
    fn ceiling(&self, p: Vec2, feet: f32) -> f32 {
        let (a, b) = self.shape.well();
        let k = self.storey(feet);
        let q = self.local(p);
        let open = self.shape.has_stairs() && holds(a, b, q) || self.shape.hole(k + 1).is_some_and(|h| holds(h.0, h.1, q));
        let over = if open { k + 2 } else { k + 1 };
        self.at.y + self.shape.level(over.min(self.shape.levels())) - 0.2 - 1.75
    }

    /// Standing place at a point of floor `k`.
    fn stand(&self, q: Vec2, k: usize) -> Vec3 {
        up(self.place(q), self.at.y + self.shape.level(k))
    }
}

impl Deck {
    /// Closest place to `p` for somebody of this radius: never over the edge.
    fn settle(&self, mut p: Vec2, radius: f32) -> Vec2 {
        for _ in 0..2 {
            for &(a, b) in &self.blocks {
                // Around the corners, so whoever brushes past one slides along it
                let edge = p.clamp(a, b);
                let away = p - edge;
                if away.length_squared() > 1e-8 {
                    if away.length() < radius {
                        p = edge + away.normalize() * radius;
                    }
                    continue;
                }
                let (lo, hi) = (a - radius, b + radius);
                if p.cmpgt(lo).all() && p.cmplt(hi).all() {
                    // Out by the closest side that is still on the roof
                    let ways = [(p.x - lo.x, Vec2::new(lo.x, p.y)), (hi.x - p.x, Vec2::new(hi.x, p.y)), (p.y - lo.y, Vec2::new(p.x, lo.y)), (hi.y - p.y, Vec2::new(p.x, hi.y))];
                    let on = |q: Vec2| holds(self.lo + radius, self.hi - radius, q);
                    if let Some(w) = ways.into_iter().filter(|w| on(w.1)).min_by(|x, y| x.0.total_cmp(&y.0)) {
                        p = w.1;
                    }
                }
            }
            p = p.clamp(self.lo + radius, self.hi - radius);
        }
        p
    }

    fn free(&self, p: Vec2, radius: f32) -> bool {
        holds(self.lo + radius, self.hi - radius, p) && !self.blocks.iter().any(|&(a, b)| p.cmpgt(a - radius).all() && p.cmplt(b + radius).all())
    }

    /// Nothing stands closer than `margin` to the way between two points.
    fn clear(&self, a: Vec2, b: Vec2, margin: f32) -> bool {
        let d = b - a;
        !self.blocks.iter().any(|&(lo, hi)| {
            let (lo, hi) = (lo - margin, hi + margin);
            let (mut t0, mut t1) = (0.0f32, 1.0f32);
            for k in 0..2 {
                if d[k].abs() < 1e-5 {
                    if a[k] <= lo[k] || a[k] >= hi[k] {
                        return false;
                    }
                } else {
                    let (u, v) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
                    (t0, t1) = (t0.max(u.min(v)), t1.min(u.max(v)));
                }
            }
            t1 - t0 > 1e-3
        })
    }

    /// Next point on the shortest way to `to`, around the corners of what is in between.
    fn next(&self, from: Vec2, to: Vec2) -> Vec2 {
        const MOST: usize = 48;
        const MARGIN: f32 = 0.42;
        // Whoever cuts a corner slides along it: with the full margin they would turn back.
        const SLACK: f32 = 0.28;
        if self.clear(from, to, SLACK) {
            return to;
        }
        let mut nodes = [(Vec2::ZERO, f32::MAX, false); MOST];
        let mut n = 0;
        for &(a, b) in &self.blocks {
            let (a, b) = (a - 0.5, b + 0.5);
            for c in [a, b, Vec2::new(a.x, b.y), Vec2::new(b.x, a.y)] {
                if n < MOST && self.free(c, 0.43) {
                    nodes[n] = (c, if self.clear(c, to, MARGIN) { c.distance(to) } else { f32::MAX }, false);
                    n += 1;
                }
            }
        }
        // Lengths of the way from each corner to the goal, the closest first
        while let Some(k) = (0..n).filter(|&k| !nodes[k].2 && nodes[k].1 < f32::MAX).min_by(|&a, &b| nodes[a].1.total_cmp(&nodes[b].1)) {
            nodes[k].2 = true;
            for j in 0..n {
                let d = nodes[k].1 + nodes[k].0.distance(nodes[j].0);
                if !nodes[j].2 && d < nodes[j].1 && self.clear(nodes[j].0, nodes[k].0, MARGIN) {
                    nodes[j].1 = d;
                }
            }
        }
        let far = |k: &usize| from.distance(nodes[*k].0) + nodes[*k].1;
        let seen = (0..n).filter(|&k| nodes[k].1 < f32::MAX && from.distance(nodes[k].0) > 0.12 && self.clear(from, nodes[k].0, SLACK));
        seen.min_by(|a, b| far(a).total_cmp(&far(b))).map_or(to, |k| nodes[k].0)
    }
}

/// Joins the towers and podiums of a block, whose sites start at `first`, and closes the windows of
/// the walls between buildings.
pub(super) fn settle_block(first: usize, sites: &mut [Site]) {
    let block = &mut sites[first..];
    if let Some(t) = block.iter().position(Site::is_tower) {
        let p = block.iter().position(|s| s.mesh == MeshId::Podium).expect("towers stand on a podium");
        let (a, b) = block.split_at_mut(p.max(t));
        let (podium, tower) = if p < t { (&mut a[p], &mut b[0]) } else { (&mut b[0], &mut a[t]) };
        Site::join((first + p, podium), (first + t, tower));
    }
    let around: Vec<_> = block.iter().map(|s| (s.lo, s.hi)).collect();
    block.iter_mut().for_each(|s| s.close_sides(&around));
}

/// The first place in front of each door where somebody fits.
pub(super) fn find_entrances(sites: &mut [Site], solids: &super::Solids) {
    for s in sites {
        let bumps = |p: Vec2| {
            let r = 0.6;
            let cells = [p - r, p + r, Vec2::new(p.x - r, p.y + r), Vec2::new(p.x + r, p.y - r)];
            cells.iter().any(|c| solids.in_cell(super::Solids::cell(c.x), super::Solids::cell(c.y)).any(|b| b.aabb.resolve_circle_xz(p, r) != p))
        };
        // Clear of the doorway, or whoever comes out would be in it
        let steps = (4..60).map(|k| s.door + s.out * k as f32 * 0.35);
        s.entrance = steps.clone().find(|&p| !bumps(p)).unwrap_or(s.door + s.out * 1.4);
    }
}

/// Where somebody is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Street,
    /// On the roof of a building.
    Deck(usize),
    /// Up on the viaduct of a highway.
    Highway,
    /// In the building that has an inside.
    Room,
}

/// How to go on toward somewhere that is not on the same ground.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Way {
    Stay,
    /// Along the streets to this point.
    Street(Vec2),
    /// Straight in this direction.
    Toward(Vec2),
    /// Through a part of the building that nobody sees: out there after some seconds.
    Climb(Vec3, f32),
}

/// What `E` does at a place of a building.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Passage {
    pub label: &'static str,
    pub site: usize,
    pub to: Vec3,
    /// It is a lift, which asks for a floor.
    pub lift: bool,
    /// What the player looks at to use it.
    pub mark: Vec2,
}

/// Where a lift stops.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Stop {
    /// 0 is the street.
    Floor(u32),
    /// Roof of the podium of a tower.
    Terrace,
    Roof,
}

/// The only inside there is.
pub(super) struct Inside {
    pub site: Option<usize>,
    floors: [Floor; 3],
    /// Where the player walked since getting here.
    trail: Vec<Vec3>,
    /// Building that has just lost its inside: whoever was in it comes out.
    left: Option<usize>,
    /// Floor and number of the doors left open.
    ajar: Vec<(u16, u16)>,
    /// Seconds, for the lights that follow the music.
    pub clock: f32,
}

impl Inside {
    pub fn new() -> Self {
        Self { site: None, floors: [Floor::new(), Floor::new(), Floor::new()], trail: Vec::with_capacity(TRAIL), left: None, ajar: Vec::with_capacity(DOORS_MAX * 4), clock: 0.0 }
    }
}

fn boxed(p: &Piece) -> Aabb {
    Aabb { min: p.lo, max: p.hi }
}

impl City {
    fn sites_at(&self, p: Vec2) -> impl Iterator<Item = usize> + '_ {
        self.blocks.iter().filter(move |b| gap(b.ix, b.iz, p) < 0.01).flat_map(|b| b.sites.clone()).map(|k| k as usize)
    }

    pub fn on_deck(&self, p: Vec3) -> bool {
        matches!(self.place_of(p), Place::Deck(_))
    }

    pub fn site(&self, k: usize) -> &Site {
        &self.sites[k]
    }

    pub fn site_count(&self) -> usize {
        self.sites.len()
    }

    /// Building with an inside, and the boxes and lamps it has now.
    pub fn open_site(&self) -> Option<(usize, usize, usize)> {
        let made = self.inside.floors.iter().filter(|f| f.level != usize::MAX);
        self.inside.site.map(|k| (k, made.clone().map(|f| f.pieces.len()).sum(), made.count()))
    }

    /// Zero-allocation indoor room AABB and conservative exterior window/door portals for `eye`.
    /// Emits portals for all non-blind exterior facade walls on the current storey plus the front
    /// street doorway on floor 0, and fails open (`None`) if `out` cannot hold them.
    #[cfg(feature = "local-water-optics")]
    pub fn indoor_portals(&self, eye: Vec3, out: &mut [wiel_engine::RoomPortal]) -> Option<((Vec3, Vec3), usize)> {
        let k = self.inside.site?;
        let s = &self.sites[k];
        if !s.contains(eye) {
            return None;
        }
        let storey = s.storey(eye.y);
        if storey >= s.shape.levels() {
            return None;
        }
        let y0 = s.at.y + s.shape.level(storey);
        let y1 = s.at.y + s.shape.level((storey + 1).min(s.shape.levels()));
        let room_min = Vec3::new(s.lo.x - 0.5, y0 - 0.3, s.lo.y - 0.5);
        let room_max = Vec3::new(s.hi.x + 0.5, y1 + 0.3, s.hi.y + 0.5);
        let (olo, ohi) = s.shape.outer;
        let mid_l = (olo + ohi) * 0.5;
        let half_w = ((ohi.x - olo.x) * 0.5).max(0.5);
        let half_d = ((ohi.y - olo.y) * 0.5).max(0.5);
        let win_y = (y0 + y1) * 0.5;
        let win_hh = ((y1 - y0) * 0.45).max(0.5);
        let mut count = 0usize;
        // 4 outer facade sides: 0 = +Z, 1 = +X, 2 = -Z, 3 = -X in local space.
        let sides = [
            (Vec2::new(mid_l.x, ohi.y), Vec2::X, half_w),
            (Vec2::new(ohi.x, mid_l.y), Vec2::Y, half_d),
            (Vec2::new(mid_l.x, olo.y), Vec2::X, half_w),
            (Vec2::new(olo.x, mid_l.y), Vec2::Y, half_d),
        ];
        for (idx, &(local_mid, local_right, hw)) in sides.iter().enumerate() {
            if s.shape.blind[idx] {
                continue;
            }
            if count >= out.len() {
                return None;
            }
            let world_xz = s.place(local_mid);
            let r2 = s.turned(local_right);
            out[count] = wiel_engine::RoomPortal {
                center: Vec3::new(world_xz.x, win_y, world_xz.y),
                right: Vec3::new(r2.x, 0.0, r2.y).normalize_or(Vec3::X),
                up: Vec3::Y,
                half_size: Vec2::new(hw, win_hh),
                open: true,
            };
            count += 1;
        }
        // Front street doorway on ground floor if the front side was marked blind.
        if storey == 0 && s.shape.has_street() && s.shape.blind[0] {
            if count >= out.len() {
                return None;
            }
            let r2 = s.turned(Vec2::X);
            let front_open = self.inside.floors.iter().flat_map(|f| &f.doors).any(|d| d.front && d.open);
            out[count] = wiel_engine::RoomPortal {
                center: Vec3::new(s.door.x, y0 + 1.25, s.door.y),
                right: Vec3::new(r2.x, 0.0, r2.y).normalize_or(Vec3::X),
                up: Vec3::Y,
                half_size: Vec2::new(DOOR.0 + 0.2, 1.35),
                open: front_open,
            };
            count += 1;
        }
        Some(((room_min, room_max), count))
    }

    pub fn place_of(&self, p: Vec3) -> Place {
        if self.inside.site.is_some_and(|k| self.sites[k].contains(p)) {
            return Place::Room;
        }
        if viaduct::at(flat(p), p.y, KERB).is_some_and(|on| on.aloft()) {
            return Place::Highway;
        }
        if p.y < UP {
            return Place::Street;
        }
        let on = |k: &usize| self.sites[*k].deck.as_ref().is_some_and(|d| holds(d.lo - 0.5, d.hi + 0.5, flat(p)) && p.y > d.y - 1.0 && p.y < d.y + 4.0);
        self.sites_at(flat(p)).find(on).map_or(Place::Street, Place::Deck)
    }

    /// Where somebody ends when walking to `p`. `None` on the street.
    pub fn settle(&self, p: Vec2, radius: f32, feet: f32) -> Option<Vec2> {
        match self.place_of(up(p, feet)) {
            Place::Street => None,
            Place::Deck(k) => self.sites[k].deck.as_ref().map(|d| d.settle(p, radius)),
            Place::Highway => viaduct::at(p, feet, KERB).map(|on| on.keep(radius)),
            Place::Room => Some(self.settle_room(p, radius, feet)),
        }
    }

    fn settle_room(&self, mut p: Vec2, radius: f32, feet: f32) -> Vec2 {
        let s = &self.sites[self.inside.site.expect("somebody is in it")];
        let hits = |b: &Aabb| b.max.y > feet + STEP && b.min.y < feet + BODY;
        for _ in 0..2 {
            self.near(p, radius, |b| {
                if *b != s.own && hits(b) {
                    p = b.resolve_circle_xz(p, radius);
                }
            });
            for f in &self.inside.floors {
                // Slabs hold the feet, but nobody bumps into them on the stairs.
                for q in f.pieces.iter().filter(|q| q.solid && !(q.frame && q.hi.y - q.lo.y < 0.25)) {
                    let b = boxed(q);
                    if hits(&b) {
                        p = b.resolve_circle_xz(p, radius);
                    }
                }
            }
            for d in self.inside.floors.iter().flat_map(|f| &f.doors).filter(|d| !d.open) {
                let b = leaf(d);
                if hits(&b) {
                    p = b.resolve_circle_xz(p, radius);
                }
            }
            let (lo, hi) = (s.shape.lo + radius, s.shape.hi - radius);
            let mut q = s.local(p);
            let slack = DOOR.0 - radius;
            if s.storey(feet) == 0 && s.at_door(q) && q.y > hi.y {
                // Between the two sides of the door while it is in the wall
                if q.y < s.shape.outer.1.y + radius {
                    q.x = q.x.clamp(s.shape.door - slack, s.shape.door + slack);
                }
            } else {
                q = q.clamp(lo, hi);
            }
            p = s.place(q);
        }
        p
    }

    /// Height of what holds somebody at `p`. `None` on the street.
    pub fn floor(&self, p: Vec2, feet: f32) -> Option<f32> {
        match self.place_of(up(p, feet)) {
            Place::Street => None,
            Place::Deck(k) => self.sites[k].deck.as_ref().map(|d| d.y),
            Place::Highway => viaduct::at(p, feet, KERB).map(|on| on.y),
            Place::Room => self.inside.site.map(|k| self.sites[k].floor(p, feet)),
        }
    }

    pub fn ceiling(&self, p: Vec2, feet: f32) -> Option<f32> {
        let k = self.inside.site.filter(|&k| self.sites[k].contains(up(p, feet)))?;
        Some(self.sites[k].ceiling(p, feet))
    }

    /// Box of the building around `p`, which does not stop who is in it.
    pub(in crate::game::world) fn own_box(&self, p: Vec3) -> Option<Aabb> {
        self.inside.site.map(|k| &self.sites[k]).filter(|s| s.contains(p)).map(|s| s.own)
    }

    /// Walls, furniture and closed doors of the building that is open.
    pub(in crate::game::world) fn room_boxes(&self, f: &mut impl FnMut(&Aabb)) {
        for floor in &self.inside.floors {
            floor.pieces.iter().filter(|q| q.solid).for_each(|q| f(&boxed(q)));
            floor.doors.iter().filter(|d| !d.open).for_each(|d| f(&leaf(d)));
        }
    }

    /// Closest wall or closed door.
    pub(super) fn trace_room(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        let doors = self.inside.floors.iter().flat_map(|f| &f.doors).filter(|d| !d.open);
        let door = doors.filter_map(|d| leaf(d).enter_ray(origin, dir)).filter(|&t| t < range).min_by(f32::total_cmp);
        self.trace_walls(origin, dir, door.unwrap_or(range)).or(door)
    }

    fn trace_walls(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        let solid = self.inside.floors.iter().flat_map(|f| &f.pieces).filter(|p| p.solid);
        solid.filter_map(|p| boxed(p).enter_ray(origin, dir)).filter(|&t| t < range).min_by(f32::total_cmp)
    }

    // ----------------------------------------------------------------- opening and closing

    /// Makes, keeps or drops the inside for a player with the feet at `feet`.
    pub fn visit(&mut self, feet: Vec3) {
        self.inside.left = None;
        let p = flat(feet);
        let street = feet.y < UP;
        let away = |s: &Site| if s.is_tower() { f32::MAX } else { s.door.distance(p) };
        if let Some(k) = self.inside.site.filter(|&k| !self.sites[k].contains(feet)) {
            if !street || away(&self.sites[k]) > SHUT {
                self.shut();
            }
        }
        let within = self.inside.site.is_some_and(|k| self.sites[k].contains(feet));
        if street && !within {
            let near = |b: &super::Block| gap(b.ix, b.iz, p) < OPEN;
            let ids = self.blocks.iter().filter(|b| near(b)).flat_map(|b| b.sites.clone()).map(|k| k as usize);
            let best = ids.map(|k| (k, away(&self.sites[k]))).filter(|d| d.1 < OPEN).min_by(|a, b| a.1.total_cmp(&b.1));
            // Another door has to be clearly closer
            let now = self.inside.site.map_or(f32::MAX, |k| away(&self.sites[k]) - 1.5);
            if let Some((k, _)) = best.filter(|b| Some(b.0) != self.inside.site && b.1 < now) {
                self.shut();
                self.open(k);
            }
        }
        if let Some(k) = self.inside.site {
            self.make_floors(k, self.sites[k].storey(feet.y));
            if self.inside.trail.last().map_or(true, |l| l.distance(feet) > STRIDE) {
                if self.inside.trail.len() == TRAIL {
                    self.inside.trail.drain(..TRAIL / 4);
                }
                self.inside.trail.push(feet);
            }
        }
    }

    fn open(&mut self, k: usize) {
        self.inside.site = Some(k);
        self.inside.trail.clear();
        self.inside.ajar.clear();
        self.inside.floors.iter_mut().for_each(Floor::clear);
    }

    fn shut(&mut self) {
        self.inside.left = self.inside.site.take();
        self.inside.trail.clear();
        self.inside.ajar.clear();
        self.inside.floors.iter_mut().for_each(Floor::clear);
    }

    /// The floor of the player and the ones over and under it.
    fn make_floors(&mut self, site: usize, k: usize) {
        let s = &self.sites[site];
        let wanted = k.saturating_sub(1)..(k + 2).min(s.shape.levels());
        for level in wanted.clone() {
            if self.inside.floors.iter().any(|f| f.level == level) {
                continue;
            }
            let Some(f) = self.inside.floors.iter_mut().find(|f| !wanted.contains(&f.level)) else { break };
            rooms::build(&s.shape, level, f);
            for p in &mut f.pieces {
                let (lo, hi) = s.area((flat(p.lo), flat(p.hi)));
                (p.lo, p.hi) = (up(lo, p.lo.y + s.at.y), up(hi, p.hi.y + s.at.y));
            }
            for m in &mut f.models {
                *m = m.moved(s.at, s.turn);
            }
            for l in &mut f.lamps {
                *l = up(s.place(flat(*l)), l.y + s.at.y);
            }
            for (i, d) in f.doors.iter_mut().enumerate() {
                d.hinge = up(s.place(flat(d.hinge)), d.hinge.y + s.at.y);
                (d.along, d.swing) = (s.turned(d.along), s.turned(d.swing));
                d.open = self.inside.ajar.contains(&(level as u16, i as u16));
                d.turn = d.open as u32 as f32;
            }
            for g in &mut f.signs {
                g.at = up(s.place(flat(g.at)), g.at.y + s.at.y);
                g.out = s.turned(g.out);
            }
            for p in &mut f.spots {
                p.at = up(s.place(flat(p.at)), p.at.y + s.at.y);
                p.yaw += s.turn as f32 * std::f32::consts::FRAC_PI_2;
            }
        }
        self.inside.floors.iter_mut().filter(|f| !wanted.contains(&f.level)).for_each(Floor::clear);
    }

    /// Memory of the buildings, their roofs and the only inside.
    pub(super) fn building_bytes(&self) -> usize {
        let roofs: usize = self.sites.iter().filter_map(|s| s.deck.as_ref()).map(|d| d.blocks.capacity() * size_of::<(Vec2, Vec2)>()).sum();
        let floors: usize = self.inside.floors.iter().map(|f| f.pieces.capacity() * size_of::<Piece>() + f.models.capacity() * size_of::<Placed>() + f.lamps.capacity() * size_of::<Vec3>() + f.doors.capacity() * size_of::<Door>() + f.spots.capacity() * size_of::<Spot>() + f.signs.capacity() * size_of::<Sign>()).sum();
        self.sites.capacity() * size_of::<Site>() + roofs + floors + self.inside.trail.capacity() * size_of::<Vec3>() + self.inside.ajar.capacity() * size_of::<(u16, u16)>()
    }

    // ----------------------------------------------------------------- lifts and doors

    fn door_at(&self, feet: Vec3, reach: f32, mut worth: impl FnMut(Vec2) -> Option<f32>) -> Option<(f32, usize, usize)> {
        let mut best: Option<(f32, usize, usize)> = None;
        for (i, f) in self.inside.floors.iter().enumerate() {
            for (j, d) in f.doors.iter().enumerate().filter(|(_, d)| (d.hinge.y - feet.y).abs() < 1.2) {
                let to = flat(d.middle()) - flat(feet);
                if to.length() < reach {
                    if let Some(w) = worth(to).filter(|&w| best.map_or(true, |b| w < b.0)) {
                        best = Some((w, i, j));
                    }
                }
            }
        }
        best
    }

    /// The door at hand of somebody who looks at `ahead`: how far, and whether it is open.
    pub fn door(&self, feet: Vec3, ahead: Vec2) -> Option<(f32, bool)> {
        let (w, i, j) = self.door_at(feet, HANDLE, |to| facing(to, ahead))?;
        Some((w, self.inside.floors[i].doors[j].open))
    }

    /// Opens or closes the door at hand. Returns where it is.
    pub fn use_door(&mut self, feet: Vec3, ahead: Vec2) -> Option<Vec3> {
        let (_, i, j) = self.door_at(feet, HANDLE, |to| facing(to, ahead))?;
        Some(self.turn_door(i, j))
    }

    /// Whether there is a closed door right next to somebody.
    pub fn shut_near(&self, feet: Vec3) -> bool {
        self.inside.site.is_some() && self.inside.floors.iter().any(|f| f.doors.iter().any(|d| !d.open && d.middle().distance_squared(feet) < PUSH * PUSH))
    }

    /// Somebody of the squad walks into a closed door and opens it.
    pub fn push_door(&mut self, feet: Vec3, goes: Vec2) -> Option<Vec3> {
        let (_, i, j) = self.door_at(feet, PUSH, |to| (to.dot(goes) > 0.0).then_some(to.length()))?;
        (!self.inside.floors[i].doors[j].open).then(|| self.turn_door(i, j))
    }

    fn turn_door(&mut self, i: usize, j: usize) -> Vec3 {
        let f = &mut self.inside.floors[i];
        let (d, id) = (&mut f.doors[j], (f.level as u16, j as u16));
        d.open = !d.open;
        let at = d.middle() + Vec3::Y;
        if d.open {
            self.inside.ajar.push(id);
        } else {
            self.inside.ajar.retain(|a| *a != id);
        }
        at
    }

    /// Turns the leaves and moves the clock of the lights.
    pub fn tick(&mut self, dt: f32) {
        self.inside.clock = (self.inside.clock + dt) % 3600.0;
        for d in self.inside.floors.iter_mut().flat_map(|f| &mut f.doors) {
            let to = d.open as u32 as f32;
            d.turn += (to - d.turn).clamp(-TURN * dt, TURN * dt);
        }
    }

    pub fn clock(&self) -> f32 {
        self.inside.clock
    }

    /// The people of the floor at this height, or of all of them where they see each other: its
    /// number, where they are and what it is.
    pub fn company(&self, y: f32) -> Option<((usize, usize), impl Iterator<Item = &Spot>, Option<Venue>)> {
        let k = self.inside.site?;
        let open = self.sites[k].shape.is_open();
        let level = self.sites[k].storey(y);
        let shown = move |f: &&Floor| if open { f.level != usize::MAX } else { f.level == level };
        let venue = self.inside.floors.iter().find(shown)?.venue;
        Some(((k, if open { usize::MAX } else { level }), self.inside.floors.iter().filter(shown).flat_map(|f| &f.spots), venue))
    }

    /// The bar or disco of the building at hand, where its music comes from, whether `p` is in it and
    /// whether its door is open.
    pub fn music(&self, p: Vec3) -> Option<(Venue, Vec3, bool, bool)> {
        let s = &self.sites[self.inside.site?];
        let v = s.shape.venue?;
        let mid = (s.shape.lo + s.shape.hi) * 0.5;
        let within = s.contains(p) && s.storey(p.y - 0.8) == 0;
        // From the street it comes through the door
        let at = if within || s.contains(p) { s.stand(mid, 0) } else { up(s.door, s.at.y) };
        let open = self.inside.floors.iter().flat_map(|f| &f.doors).any(|d| d.front && d.open);
        Some((v, at + Vec3::Y * 1.5, within, open))
    }

    // ----------------------------------------------------------------- stops of a lift

    /// The building where the lift starts, and the tower over it.
    fn shaft(&self, site: usize) -> (usize, Option<usize>) {
        let pair = self.sites[site].pair.map(|k| k as usize);
        if self.sites[site].is_tower() { (pair.unwrap_or(site), Some(site)) } else { (site, pair) }
    }

    pub fn stop_count(&self, site: usize) -> usize {
        let (base, tower) = self.shaft(site);
        let n = |k: usize| self.sites[k].shape.levels() + self.sites[k].deck.is_some() as usize;
        n(base) + tower.map_or(0, n)
    }

    /// Stop `i` from the street up, and the way to it.
    pub fn stop(&self, site: usize, i: usize) -> Option<(Stop, Passage)> {
        let (base, tower) = self.shaft(site);
        let (mut i, mut below) = (i, 0);
        for k in [Some(base), tower.filter(|&t| t != base)].into_iter().flatten() {
            let s = &self.sites[k];
            let n = s.shape.levels();
            if i < n {
                let to = s.stand(s.shape.lift(), i);
                return Some((Stop::Floor((below + i) as u32), Passage { label: "", site: k, to, lift: false, mark: flat(to) }));
            }
            i -= n;
            below += n;
            if let Some(d) = &s.deck {
                if i == 0 {
                    let what = if k == base && tower.is_some() { Stop::Terrace } else { Stop::Roof };
                    return Some((what, Passage { label: "", site: k, to: up(d.hatch, d.y), lift: false, mark: d.hatch }));
                }
                i -= 1;
            }
        }
        None
    }

    /// The stop where somebody is.
    pub fn stop_at(&self, site: usize, feet: Vec3) -> usize {
        let away = |i: &usize| self.stop(site, *i).map_or(f32::MAX, |s| (s.1.to.y - feet.y).abs());
        (0..self.stop_count(site)).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap_or(0)
    }

    /// What there is to use where the player stands.
    pub fn passage(&self, feet: Vec3) -> Option<Passage> {
        let p = flat(feet);
        match self.place_of(feet) {
            Place::Street | Place::Highway => None,
            Place::Deck(k) => {
                let s = &self.sites[k];
                let near = s.deck.as_ref()?.hatch.distance(p) < REACH + 0.3;
                let door = s.shape.roof_door() + Vec2::Y * 0.2;
                let lift = s.shape.has_lift() && s.shape.has_stairs();
                near.then(|| Passage { label: if lift { "LIFT" } else { "GO DOWN TO THE TOP FLOOR" }, site: k, to: s.stand(door, s.shape.levels() - 1), lift, mark: s.deck.as_ref().map_or(p, |d| d.hatch) })
            }
            Place::Room => {
                let k = self.inside.site?;
                let s = &self.sites[k];
                let (at, storey, last) = (s.local(p), s.storey(feet.y), s.shape.levels() - 1);
                if storey == last && at.distance(s.shape.roof_door()) < REACH {
                    if let Some(d) = &s.deck {
                        return Some(Passage { label: "GO OUT ON THE ROOF", site: k, to: up(d.hatch, d.y), lift: false, mark: s.place(Vec2::new(s.shape.roof_door().x, s.shape.lo.y)) });
                    }
                }
                if at.distance(s.shape.lift()) > REACH || !s.shape.has_stairs() || !s.shape.has_lift() {
                    return None;
                }
                let lift = |k: usize, floor: usize| self.sites[k].stand(self.sites[k].shape.lift(), floor);
                let (site, floor) = match s.pair.map(|t| t as usize) {
                    Some(podium) if s.is_tower() => (podium, 0),
                    Some(tower) if storey == 0 => (tower, self.sites[tower].shape.levels() - 1),
                    None if storey == 0 => (k, last),
                    _ => (k, 0),
                };
                Some(Passage { label: "LIFT", site, to: lift(site, floor), lift: true, mark: s.place(s.shape.lift() - Vec2::X * 0.75) })
            }
        }
    }

    /// Way to floor `k` of a building, as if by its lift.
    pub fn lift_to(&self, site: usize, k: usize) -> Option<Passage> {
        let s = self.sites.get(site).filter(|s| k < s.shape.levels())?;
        let at = if s.shape.has_stairs() { s.shape.lift() } else { Vec2::new(s.shape.door, s.shape.hi.y - 1.0) };
        Some(Passage { label: "", site, to: s.stand(at, k), lift: false, mark: s.place(at) })
    }

    /// Opens the building where a passage leads, before the player gets there.
    pub fn pass(&mut self, way: &Passage) {
        // A roof has no inside: `visit` drops the one that is left behind
        if self.sites[way.site].deck.as_ref().is_some_and(|d| (d.y - way.to.y).abs() < 0.01) {
            return;
        }
        if self.inside.site != Some(way.site) {
            self.inside.left = self.inside.site;
            self.open(way.site);
        }
        self.inside.trail.clear();
        self.inside.trail.push(way.to);
        let storey = self.sites[way.site].storey(way.to.y);
        self.make_floors(way.site, storey);
    }

    // ----------------------------------------------------------------- the squad

    /// Where somebody has to appear because the inside they were in is gone.
    pub fn put_out(&self, feet: Vec3) -> Option<Vec3> {
        let s = &self.sites[self.inside.left?];
        s.contains(feet).then(|| up(s.entrance, terrain_height(s.entrance.x, s.entrance.y)))
    }

    fn sees(&self, a: Vec3, b: Vec3) -> bool {
        let (a, b) = (a + Vec3::Y * 0.7, b + Vec3::Y * 0.7);
        let d = a.distance(b);
        d < 0.05 || self.trace_walls(a, (b - a) / d, d).is_none()
    }

    /// The last step of the player that somebody at `from` can walk to.
    fn on_trail(&self, from: Vec3) -> Option<usize> {
        let trail = &self.inside.trail;
        (0..trail.len()).rev().find(|&i| trail[i].distance_squared(from) < 1.1 && self.sees(from, trail[i]))
    }

    /// Along the steps of the player: `ahead` toward them, otherwise back to the street.
    fn along(&self, from: Vec3, ahead: bool, rank: usize) -> Option<Way> {
        let i = self.on_trail(from)?;
        let last = self.inside.trail.len() - 1;
        if ahead && ((last - i) as f32) * STRIDE < 1.6 + rank as f32 * 0.9 {
            return Some(Way::Stay);
        }
        let next = if ahead { (i + 2).min(last) } else { i.saturating_sub(2) };
        Some(Way::Toward((flat(self.inside.trail[next]) - flat(from)).normalize_or_zero()))
    }

    /// How somebody goes from `from` to `to`. `rank` is the place in the line of who follows the
    /// player; `None` for an order. `None` when both are on the street, as anywhere else.
    pub fn way(&self, from: Vec3, to: Vec3, rank: Option<usize>) -> Option<Way> {
        let street = |k: usize| {
            let e = self.sites[k].entrance;
            up(e, terrain_height(e.x, e.y))
        };
        let climb = |to: Vec3| Way::Climb(to, climb_time(to.y - from.y));
        let hatch = |k: usize| self.sites[k].deck.as_ref().map_or(street(k), |d| up(d.hatch, d.y));
        let first = self.inside.trail.first().copied();
        // Where the player went in, if that was from the street
        let doorstep = || self.inside.trail.iter().rev().find(|&&p| self.place_of(p) == Place::Street).copied();
        let at = flat(from);
        let (here, mut there) = (self.place_of(from), self.place_of(to));
        // Orders lead to the street or to a roof: a place that falls inside a wall is the street.
        if rank.is_none() && here != Place::Room && there == Place::Room {
            there = Place::Street;
        }
        // A highway: along it, down its ramps, or from the street to the foot of one
        let road = |p: Vec3| viaduct::at(flat(p), p.y, KERB);
        if here == Place::Highway {
            let (on, to) = (road(from)?, road(to));
            let goal = on.toward(to.filter(|_| there == Place::Highway));
            return Some(if goal.distance(at) < if rank.is_some() { 2.5 } else { 0.35 } { Way::Stay } else { Way::Toward((goal - at).normalize_or_zero()) });
        }
        if here == Place::Street && there == Place::Highway {
            let foot = road(to)?.way_up(at);
            // The first steps are still the street
            return Some(match road(from) {
                Some(on) => Way::Toward((on.toward(road(to)) - at).normalize_or_zero()),
                None if foot.distance(at) < 1.6 => Way::Toward((road(to)?.start(foot) - at).normalize_or_zero()),
                None => Way::Street(foot),
            });
        }
        Some(match (here, there) {
            (Place::Street, Place::Street) | (Place::Highway, _) | (Place::Street, Place::Highway) => return None,
            (Place::Deck(i), Place::Deck(j)) if i == j => {
                let d = self.sites[i].deck.as_ref()?;
                let goal = d.settle(flat(to), 0.45);
                if goal.distance(at) < 0.35 { Way::Stay } else { Way::Toward((d.next(at, goal) - at).normalize_or_zero()) }
            }
            (Place::Deck(i), there) => {
                let d = self.sites[i].deck.as_ref()?;
                if d.hatch.distance(at) > 1.2 {
                    Way::Toward((d.next(at, d.hatch) - at).normalize_or_zero())
                } else {
                    climb(first.filter(|_| there == Place::Room).unwrap_or(street(i)))
                }
            }
            (Place::Street, Place::Deck(j)) => {
                let e = self.sites[j].entrance;
                if e.distance(at) < 1.6 { climb(hatch(j)) } else { Way::Street(e) }
            }
            (Place::Street, Place::Room) => {
                let k = self.inside.site?;
                let e = self.sites[k].entrance;
                if let Some(w) = self.along(from, true, rank.unwrap_or(0)) {
                    w
                } else if let Some(p) = doorstep() {
                    Way::Street(flat(p))
                } else if e.distance(at) < 1.6 {
                    climb(first?)
                } else {
                    Way::Street(e)
                }
            }
            (Place::Room, Place::Deck(j)) => climb(hatch(j)),
            (Place::Room, there) => {
                let ahead = rank.is_some();
                if !ahead && there == Place::Room {
                    return Some(Way::Stay);
                }
                let known = ahead || doorstep().is_some();
                match self.along(from, ahead, rank.unwrap_or(0)).filter(|_| known) {
                    Some(w) => w,
                    // Lost on another floor
                    None if ahead => climb(first?),
                    None => climb(street(self.inside.site?)),
                }
            }
        })
    }

    /// Roof under the cursor: the point of it.
    pub fn pick_deck(&self, ray: &Ray, range: f32) -> Option<(usize, Vec3)> {
        let t = self.trace(ray.origin, ray.dir, range)?;
        let p = ray.origin + ray.dir * (t + 0.02);
        let on = |k: &usize| self.sites[*k].deck.as_ref().is_some_and(|d| (p.y - d.y).abs() < 0.35 && holds(d.lo - 0.4, d.hi + 0.4, flat(p)));
        let k = self.sites_at(flat(p)).find(on)?;
        Some((k, p))
    }

    /// Places for `n` soldiers on a roof: the point itself for one, or along the closest edge.
    pub fn spread(&self, site: usize, at: Vec2, n: usize, out: &mut Vec<Vec3>) {
        const INSET: f32 = 0.55;
        let Some(d) = &self.sites[site].deck else { return };
        if n == 1 {
            return out.push(up(d.settle(at, 0.45), d.y));
        }
        let (lo, hi) = (d.lo + INSET, d.hi - INSET);
        let size = hi - lo;
        let around = (size.x + size.y) * 2.0;
        let count = (around / 1.6) as usize;
        let edge = |i: usize| {
            let u = around * i as f32 / count as f32;
            let (a, b, c) = (size.x, size.x + size.y, size.x * 2.0 + size.y);
            if u < a { lo + Vec2::X * u } else if u < b { Vec2::new(hi.x, lo.y + u - a) } else if u < c { Vec2::new(hi.x - (u - b), hi.y) } else { Vec2::new(lo.x, hi.y - (u - c)) }
        };
        for _ in 0..n {
            let taken = |p: Vec2| out.iter().any(|q| flat(*q).distance(p) < 1.2);
            let best = (0..count).map(edge).filter(|&p| d.free(p, 0.45) && !taken(p)).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
            out.push(up(best.unwrap_or(d.settle(at, 0.45)), d.y));
        }
    }

    // ----------------------------------------------------------------- drawing

    /// Footprint of the tower over the podium whose inside is on view. Its model starts at the
    /// ground, so it would stand in the middle of the lobby.
    pub(super) fn tower_overhead(&self, eye: Vec3) -> Option<(Vec2, Vec2)> {
        let s = &self.sites[self.inside.site?];
        let tower = &self.sites[s.pair.filter(|_| !s.is_tower() && s.contains(eye))? as usize];
        Some((tower.lo, tower.hi))
    }

    /// The closest lamps of the floor of the camera. Where there are more than the lights of a frame
    /// they fade with the distance, so nobody sees one take the place of another.
    fn light_floors(&self, renderer: &mut Renderer, eye: Vec3, here: usize, open: bool) {
        let mut near = [(f32::MAX, Vec3::ZERO, 0usize, None); LIGHTS];
        let mut count = 0;
        for f in self.inside.floors.iter().filter(|f| f.level == here || open && f.level != usize::MAX) {
            for (i, &l) in f.lamps.iter().enumerate() {
                count += 1;
                let worst = near.iter_mut().max_by(|a, b| a.0.total_cmp(&b.0)).expect("some lights");
                let d = l.distance(eye);
                if d < worst.0 {
                    *worst = (d, l, i, f.venue);
                }
            }
        }
        for (d, l, i, venue) in near.into_iter().filter(|n| n.0 < f32::MAX) {
            let (color, power) = match venue {
                None => ([1.0, 0.90, 0.72], 1.5),
                Some(Venue::Bar) => ([1.0, 0.62, 0.30], 1.1),
                Some(v) => (pulse(v, self.inside.clock, i as f32 * 1.7), 1.9),
            };
            let k = if count > LIGHTS { ((1.0 - d / GLOW) * 2.0).clamp(0.0, 1.0) } else { 1.0 };
            if k > 0.01 {
                renderer.push_point_light(l, 9.0, color, power * k);
            }
        }
    }

    pub(super) fn render_inside(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        // The facades hide it from anywhere else.
        if let Some(s) = self.inside.site.map(|k| &self.sites[k]).filter(|s| s.contains(eye) && s.storey(eye.y) < s.shape.levels()) {
            let here = s.seen_from(eye.y);
            let open = s.shape.is_open();
            self.light_floors(renderer, eye, here, open);
            if renderer.is_advanced() && renderer.quality().local_probes {
                use crate::game::models::rooms::Usage;
                use wiel_engine::gi::EnvProbe;
                let usage = s.shape.style().usage;
                if matches!(usage, Usage::Mall | Usage::Hospital | Usage::Police) {
                    let y0 = s.at.y + s.shape.level(here);
                    let y1 = s.at.y + s.shape.level((here + 1).min(s.shape.levels()));
                    let center = Vec3::new((s.lo.x + s.hi.x) * 0.5, (y0 + y1) * 0.5, (s.lo.y + s.hi.y) * 0.5);
                    let radius = ((s.hi.x - s.lo.x).max(s.hi.y - s.lo.y) * 0.65).max(16.0);
                    let (sky_color, ground_color, accent_color, indoor) = match usage {
                        Usage::Mall => ([0.42, 0.40, 0.36], [0.22, 0.20, 0.17], [1.0, 0.85, 0.58], if open { 0.62 } else { 0.78 }),
                        Usage::Hospital => ([0.34, 0.42, 0.42], [0.16, 0.20, 0.20], [0.75, 0.94, 0.92], 0.90),
                        _ => ([0.26, 0.30, 0.36], [0.12, 0.13, 0.15], [0.55, 0.72, 0.95], 0.88),
                    };
                    renderer.push_env_probe(EnvProbe {
                        pos: center,
                        radius,
                        sky_color,
                        ground_color,
                        accent_color,
                        accent_dir: Vec3::Y,
                        indoor,
                    });
                }
            }
            for f in self.inside.floors.iter().filter(|f| f.level != usize::MAX) {
                if f.level == here || open {
                    for g in f.signs.iter().filter(|g| g.at.distance_squared(eye) < READ * READ && flat(eye - g.at).dot(g.out) > 0.0) {
                        letters(g.name, g.px, |x0, x1, y0, y1| {
                            let right = up(Vec2::new(g.out.y, -g.out.x), 0.0);
                            let (a, b) = (g.at + right * x0, g.at + right * x1 + up(g.out, 0.0) * 0.02);
                            let piece = Piece { lo: a.min(b) + Vec3::Y * y0, hi: a.max(b) + Vec3::Y * y1, col: g.col, stuff: Stuff::Light, solid: false, frame: true };
                            submit_within(renderer, &piece, g.px * 7.0);
                        });
                    }
                    f.models.iter().for_each(|m| m.submit(renderer));
                    f.doors.iter().filter(|d| !d.front).for_each(|d| hang(renderer, d));
                }
            }
            // The closest walls first: in TOASTER they save shading what they hide.
            let mut from = 0.0;
            for to in [2.5f32, 5.0, 9.0, 16.0, f32::MAX] {
                for f in self.inside.floors.iter().filter(|f| f.level != usize::MAX) {
                    for p in f.pieces.iter().filter(|p| p.frame || f.level == here || open) {
                        let d = eye.distance_squared(eye.clamp(p.lo, p.hi));
                        if d >= from && d < to * to {
                            if let (Stuff::Neon, Some(v)) = (p.stuff, f.venue) {
                                let (at, strength) = ((p.lo + p.hi) * 0.5, p.col.iter().fold(0.0, |a: f32, &c| a.max(c)));
                                let col = pulse(v, self.inside.clock, at.x * 0.83 + at.z * 1.31).map(|c| c * strength);
                                submit(renderer, &Piece { col, ..*p });
                            } else {
                                submit(renderer, p);
                            }
                        }
                    }
                }
                from = to * to;
            }
        }
        for b in self.blocks.iter().filter(|b| b.slot != NO_SLOT && gap(b.ix, b.iz, flat(eye)) < MARKS) {
            for s in self.sites[b.sites.start as usize..b.sites.end as usize].iter().filter(|s| !s.is_tower()) {
                let at = up(s.door, s.at.y + 1.3);
                if at.distance_squared(eye) < MARKS * MARKS && self.frustum.contains_sphere(at, 3.2) {
                    let mine = self.inside.site.is_some_and(|k| std::ptr::eq(s, &self.sites[k]));
                    let front = self.inside.floors.iter().flat_map(|f| &f.doors).find(|d| d.front && mine);
                    s.mark_door(renderer, front, mine && s.contains(eye), self.inside.clock);
                }
            }
        }
    }
}

/// Distance to something at `to`, longer the more somebody has to turn to it. `None` behind them.
fn facing(to: Vec2, ahead: Vec2) -> Option<f32> {
    let d = to.length();
    let turn = if d < 0.3 { 1.0 } else { to.dot(ahead) / d };
    (turn > -0.2).then_some(d + (1.0 - turn) * 1.2)
}

impl Passage {
    /// How much the player has to turn and walk to it, as in `City::door`.
    pub fn worth(&self, feet: Vec3, ahead: Vec2) -> f32 {
        facing(self.mark - flat(feet), ahead).unwrap_or(9.0)
    }
}

fn leaf(d: &Door) -> Aabb {
    let (min, max) = d.leaf();
    Aabb { min, max }
}

/// Color of a light that follows the music. `phase` makes neighbours differ.
fn pulse(v: Venue, clock: f32, phase: f32) -> [f32; 3] {
    let beat = clock * v.tempo();
    // Strong on the beat, and another color on each one
    let k = 0.45 + 0.55 * (1.0 - beat.fract()).powi(2);
    let hue = (phase.sin() * 43.7).fract().abs() + beat.floor() * 0.31;
    let base = v.color();
    let wheel = [0.0f32, 0.33, 0.66].map(|o| (0.5 + 0.5 * ((hue + o) * std::f32::consts::TAU).cos()).powi(2));
    let mix = match v {
        Venue::Bar => 0.0,
        Venue::Disco => 0.85,
        Venue::Club => 0.35,
    };
    [0, 1, 2].map(|i| (base[i] * (1.0 - mix) + wheel[i] * mix) * k)
}

/// Rectangles of light that write `name` around x = 0, over y = 0: from and to along it, and heights.
fn letters(name: &str, px: f32, mut part: impl FnMut(f32, f32, f32, f32)) {
    let wide = (name.len() as f32 * 6.0 - 1.0) * px;
    for (k, c) in name.bytes().enumerate() {
        for (row, bits) in glyph(c).into_iter().enumerate() {
            let mut i = 0;
            while i < 5 {
                let run = (i..5).take_while(|b| bits & (0x10 >> b) != 0).count();
                if run > 0 {
                    let (x, y) = (-wide * 0.5 + (k * 6 + i) as f32 * px, (6 - row) as f32 * px);
                    part(x, x + run as f32 * px, y, y + px);
                }
                i += run.max(1);
            }
        }
    }
}

/// Draws a leaf with its panels and handles, as far open as it is.
fn hang(renderer: &mut Renderer, d: &Door) {
    let a = d.turn * d.turn * (3.0 - 2.0 * d.turn) * 1.62;
    let dir = d.along * a.cos() + d.swing * a.sin();
    let rot = Quat::from_rotation_y(f32::atan2(-dir.y, dir.x));
    let middle = d.hinge + Vec3::new(dir.x, 0.0, dir.y) * d.width * 0.5 + Vec3::Y * d.tall * 0.5;
    let mut part = |c: Vec3, size: Vec3, mesh: MeshId, col: [f32; 3]| {
        let m = Mat4::from_scale_rotation_translation(size, rot, middle + rot * c);
        renderer.submit(mesh, InstanceRaw::new(m, [col[0], col[1], col[2], 1.0]), middle, d.tall * 0.6);
    };
    let (w, h) = (d.width, d.tall);
    if d.bars {
        let iron = [0.16, 0.17, 0.18];
        for i in 0..8 {
            part(Vec3::new((i as f32 / 7.0 - 0.5) * (w - 0.04), 0.0, 0.0), Vec3::new(0.034, h, 0.034), MeshId::RoomPlain, iron);
        }
        for y in [-0.48f32, 0.0, 0.48] {
            part(Vec3::new(0.0, y * h, 0.0), Vec3::new(w, 0.05, 0.042), MeshId::RoomPlain, iron);
        }
        return part(Vec3::new(w * 0.36, -h * 0.02, 0.0), Vec3::new(0.16, 0.20, 0.09), MeshId::RoomPlain, [0.40, 0.38, 0.32]);
    }
    let wood = if d.front { [0.10, 0.17, 0.13] } else { [0.36, 0.24, 0.14] };
    part(Vec3::ZERO, Vec3::new(w, h - 0.02, 0.040), MeshId::RoomWood, wood);
    let panel = wood.map(|c| c * 1.35);
    for (y, tall) in [(-h * 0.24, h * 0.38), (h * 0.21, h * 0.42)] {
        part(Vec3::new(0.0, y, 0.0), Vec3::new(w * 0.68, tall, 0.056), MeshId::RoomWood, panel);
    }
    let steel = [0.62, 0.60, 0.55];
    part(Vec3::new(w * 0.42, -h * 0.04, 0.0), Vec3::new(0.035, 0.15, 0.075), MeshId::RoomPlain, steel);
    for s in [-1.0f32, 1.0] {
        part(Vec3::new(w * 0.42 - 0.05, -h * 0.04, s * 0.065), Vec3::new(0.13, 0.022, 0.022), MeshId::RoomPlain, steel);
    }
}

fn submit(renderer: &mut Renderer, p: &Piece) {
    submit_within(renderer, p, 0.0);
}

/// The same for a part of something with this radius: small parts are not left out before the rest.
fn submit_within(renderer: &mut Renderer, p: &Piece, whole: f32) {
    let (c, size) = ((p.lo + p.hi) * 0.5, p.hi - p.lo);
    let mesh = match p.stuff {
        Stuff::Plain | Stuff::Light | Stuff::Neon => MeshId::RoomPlain,
        Stuff::Wood => MeshId::RoomWood,
        Stuff::Stone => MeshId::RoomStone,
        Stuff::Cloth => MeshId::RoomCloth,
        Stuff::Void => return,
    };
    let [r, g, b] = p.col;
    let glow = if matches!(p.stuff, Stuff::Light | Stuff::Neon) { 1.8 } else { 1.0 };
    let m = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, c);
    renderer.submit(mesh, InstanceRaw::new(m, [r, g, b, glow]), c, (size.length() * 0.5).max(whole));
}

impl Site {
    /// Frame, leaf and lamp of the front door, and the sign of what is inside. `door` is the leaf of
    /// the building that is open; the others are closed.
    fn mark_door(&self, renderer: &mut Renderer, door: Option<&Door>, within: bool, clock: f32) {
        let (half, head) = DOOR;
        let y = self.at.y + self.shape.level(0);
        let (x, z) = (self.shape.door, self.shape.outer.1.y);
        let mut part = |x0: f32, x1: f32, y0: f32, y1: f32, z1: f32, stuff: Stuff, col: [f32; 3]| {
            let (lo, hi) = self.area((Vec2::new(x + x0, z - 0.05), Vec2::new(x + x1, z + z1)));
            submit(renderer, &Piece { lo: up(lo, y + y0), hi: up(hi, y + y1), col, stuff, solid: false, frame: true });
        };
        let green = [0.05, 0.16, 0.11];
        if !within {
            part(-half, half, 0.0, head, 0.012, Stuff::Plain, [0.012, 0.012, 0.014]);
        }
        part(-half - 0.12, -half, 0.0, head + 0.12, 0.14, Stuff::Wood, green);
        part(half, half + 0.12, 0.0, head + 0.12, 0.14, Stuff::Wood, green);
        part(-half, half, head, head + 0.12, 0.14, Stuff::Wood, green);
        let lamp = self.shape.venue.map_or([1.0, 0.72, 0.36], Venue::color);
        part(-0.35, 0.35, head + 0.18, head + 0.30, 0.20, Stuff::Light, lamp);
        if let Some(v) = self.shape.venue {
            // Letters of light on a dark box that sticks out past the pillars
            let name = v.name();
            let px = 0.058;
            let (wide, low) = ((name.len() as f32 * 6.0 - 1.0) * px, head + 0.46);
            part(-wide * 0.5 - 0.14, wide * 0.5 + 0.14, low - 0.12, low + 7.0 * px + 0.12, 0.62, Stuff::Plain, [0.014, 0.012, 0.018]);
            let flicker = 0.85 + 0.15 * (clock * 9.0 + self.door.x).sin() * (clock * 2.3).sin();
            let col = v.color().map(|c| c * flicker);
            letters(name, px, |x0, x1, y0, y1| part(x0, x1, low + y0, low + y1, 0.65, Stuff::Light, col));
        }
        if let Some(q) = self.quarters() {
            // Painted on a board over the entrance
            let px = 0.045;
            part(-1.55, 1.55, head + 0.36, head + 0.84, 0.30, Stuff::Plain, [0.07, 0.085, 0.045]);
            letters(q.name(), px, |x0, x1, y0, y1| part(x0, x1, head + 0.44 + y0, head + 0.44 + y1, 0.32, Stuff::Plain, [0.72, 0.70, 0.55]));
        }
        // Outside the facade, which hides whatever is behind it
        let still = Door { hinge: up(self.place(Vec2::new(x - half, z + 0.045)), y), along: self.turned(Vec2::X), swing: self.turned(Vec2::Y), width: half * 2.0, tall: head, front: true, bars: false, open: false, turn: 0.0 };
        hang(renderer, &door.map_or(still, |d| Door { turn: d.turn, ..still }));
    }
}

#[cfg(test)]
mod tests;
