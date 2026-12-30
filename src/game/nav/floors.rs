//! Paths inside the buildings of TOWN. Every floor has its own grid of 1 m cells; the one of the
//! street covers the whole map, and the flights of stairs link each floor to the next.
//!
//! A flight takes six cells: the lower three belong to its floor and the upper three to the next.

use std::collections::VecDeque;

use glam::{Vec2, Vec3};

use super::{cell, center, CLEARANCE, FAR, PREY_PERIOD};
use crate::game::models::terrain_height;
use crate::game::models::town::STOREY;
use crate::game::world::town::{layer, Ramp, Town};

/// Fields kept at once, and how many may be flooded in one frame.
const FIELDS: usize = 40;
/// Over these cells fewer fields are kept, for the memory, and the way to the prey is only known this near to it, some
/// 170 m around.
const HUGE: usize = 200_000;
const HUNT: usize = 60_000;
/// Cells of a large map looked at in one frame for the way to the prey.
const PREY_CELLS: usize = 8_000;
const FEW_FIELDS: usize = 16;
const FLOODS: u32 = 3;
/// Over these cells a map is flooded little by little: all at once is a frame of 15 ms or more.
const LARGE: usize = 80_000;
/// Cells of a large map looked at in one frame, among all the fields.
const CELLS: usize = 14_000;
const NONE: u32 = u32::MAX;

/// Part of a flight in which a cell is.
const LOWER: u8 = 1;
const UPPER: u8 = 2;

/// Cells of one floor of a building.
struct Deck {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    first: usize,
}

/// Corners of a building, its first deck, its floors and the height of the ground under it.
type Tower = (Vec2, Vec2, usize, usize, f32);

struct Field {
    goal: usize,
    used: u32,
    dist: Vec<u16>,
    /// Border of what is flooded so far; empty when there is nothing left.
    queue: VecDeque<u32>,
}

pub struct Floors {
    size: usize,
    blocked: Vec<bool>,
    stair: Vec<u8>,
    /// Cell of the other half of the flight.
    link: Vec<u32>,
    /// Deck of each cell, for those over the street.
    deck_of: Vec<u16>,
    decks: Vec<Deck>,
    /// First deck and floors of each building.
    towers: Vec<Tower>,
    fields: Vec<Field>,
    prey: Vec<u16>,
    /// The next `prey`, while it is flooded little by little, and the cells it has left.
    prey_next: Vec<u16>,
    prey_left: usize,
    prey_timer: f32,
    queue: VecDeque<u32>,
    clock: u32,
    floods: u32,
    /// Cells still allowed in this frame, on a large map.
    cells: usize,
}

/// Whether nobody can stand at `p` on floor `k`, over the street at the height `base`.
fn shut(town: &Town, p: Vec2, k: usize, base: f32) -> bool {
    let feet = base + k as f32 * STOREY;
    let mut wall = town.floor(p, feet) <= feet - 0.1;
    town.bodies(p, CLEARANCE, feet, |_| wall = true);
    wall
}

/// The building of a flight touches the box from `lo` to `hi`.
fn near_tower(town: &Town, r: &Ramp, lo: Vec2, hi: Vec2) -> bool {
    let b = &town.buildings[r.building as usize];
    b.lo.cmple(hi).all() && b.hi.cmpge(lo).all()
}

impl Floors {
    /// `ground` says which cells of the street are blocked, buildings included.
    pub fn new(town: &Town, size: usize, ground: &[bool]) -> Self {
        let mut f = Self {
            size,
            blocked: ground.to_vec(),
            stair: vec![0; size * size],
            link: Vec::new(),
            deck_of: vec![0; size * size],
            decks: Vec::new(),
            towers: Vec::new(),
            fields: Vec::new(),
            prey: Vec::new(),
            prey_next: Vec::new(),
            prey_left: 0,
            prey_timer: 0.0,
            queue: VecDeque::new(),
            clock: 0,
            floods: 0,
            cells: CELLS,
        };
        let half = size as f32 * 0.5;
        for b in &town.buildings {
            let first = f.decks.len();
            for k in 1..=b.storeys as usize {
                let (x, y) = ((b.lo.x + half).floor() as usize, (b.lo.y + half).floor() as usize);
                let (w, h) = ((b.hi.x + half).ceil() as usize - x, (b.hi.y + half).ceil() as usize - y);
                let deck = Deck { x, y, w, h, first: f.blocked.len() };
                for i in 0..w * h {
                    f.blocked.push(shut(town, center(size, (y + i / w) * size + x + i % w), k, b.base));
                    f.stair.push(0);
                    f.deck_of.push(f.decks.len() as u16);
                }
                f.decks.push(deck);
            }
            f.towers.push((b.lo, b.hi, first, b.storeys as usize, b.base));
        }
        f.link = vec![NONE; f.blocked.len()];
        f.climb(town, |_| true);
        let cells = f.blocked.len();
        f.fields.extend((0..if cells > HUGE { FEW_FIELDS } else { FIELDS }).map(|_| Field { goal: usize::MAX, used: 0, dist: vec![FAR; cells], queue: VecDeque::with_capacity(4096) }));
        f.prey = vec![FAR; cells];
        f.prey_next = vec![FAR; cells];
        f.queue.reserve(cells);
        f
    }

    /// Looks again at what is between `lo` and `hi`: something has broken there. `ground` as in `new`.
    pub fn touch(&mut self, town: &Town, lo: Vec2, hi: Vec2, ground: &[bool]) {
        let size = self.size;
        let near = |a: Vec2, b: Vec2| a.cmple(hi).all() && b.cmpge(lo).all();
        // Whole buildings, since the stairs of one join all its floors
        for t in 0..self.towers.len() {
            let (a, b, first, storeys, base) = self.towers[t];
            if !near(a, b) {
                continue;
            }
            for y in cell(size, a) / size..=cell(size, b) / size {
                for x in cell(size, a) % size..=cell(size, b) % size {
                    let i = y * size + x;
                    (self.blocked[i], self.stair[i], self.link[i]) = (ground[i], 0, NONE);
                }
            }
            for k in 1..=storeys {
                let Deck { x, y, w, h, first } = self.decks[first + k - 1];
                for n in 0..w * h {
                    let i = first + n;
                    (self.blocked[i], self.stair[i], self.link[i]) = (shut(town, center(size, (y + n / w) * size + x + n % w), k, base), 0, NONE);
                }
            }
        }
        let (a, b) = (cell(size, lo), cell(size, hi));
        for y in a / size..=b / size {
            for i in y * size + a % size..=y * size + b % size {
                self.blocked[i] = ground[i];
            }
        }
        self.climb(town, |r| near_tower(town, r, lo, hi));
        for f in &mut self.fields {
            (f.goal, f.used) = (usize::MAX, 0);
            f.queue.clear();
        }
        (self.prey_timer, self.prey_left) = (0.0, 0);
    }

    /// Joins the floors through the flights that `which` says.
    fn climb(&mut self, town: &Town, which: impl Fn(&Ramp) -> bool) {
        let size = self.size;
        let f = self;
        for r in town.ramps.iter().filter(|r| !r.gone && which(r)) {
            let across = Vec2::new(r.up.y, -r.up.x);
            let mid = (r.lo + r.hi) * 0.5;
            for side in [-0.5f32, 0.5] {
                let at = |t: usize| mid + across * side + r.up * (t as f32 - 2.5);
                for t in 0..6 {
                    let upper = t >= 3;
                    let k = r.storey as usize + upper as usize;
                    let Some(i) = f.node_on(at(t), k) else { continue };
                    f.stair[i] = if upper { UPPER } else { LOWER };
                    // A wall next to the end of a flight may close it.
                    let y = r.height(at(t));
                    let mut wall = false;
                    town.bodies(at(t), CLEARANCE, y, |_| wall = true);
                    f.blocked[i] = wall;
                    if r.storey == 0 && upper {
                        let under = cell(size, at(t));
                        f.blocked[under] = true;
                    }
                }
                if let (Some(a), Some(b)) = (f.node_on(at(2), r.storey as usize), f.node_on(at(3), r.storey as usize + 1)) {
                    f.link[a] = b as u32;
                    f.link[b] = a as u32;
                }
            }
        }
    }

    /// Cell `i` of the street is under water.
    pub fn drown(&mut self, i: usize) {
        self.blocked[i] = true;
    }

    /// The paths have to be looked for again.
    pub fn forget(&mut self) {
        for f in &mut self.fields {
            (f.goal, f.used) = (usize::MAX, 0);
            f.queue.clear();
        }
        (self.prey_timer, self.prey_left) = (0.0, 0);
    }

    /// Cell at `p` on floor `k`, or `None` where that floor does not exist.
    fn node_on(&self, p: Vec2, k: usize) -> Option<usize> {
        if k == 0 {
            return Some(cell(self.size, p));
        }
        let t = self.towers.iter().find(|t| t.3 >= k && p.cmpge(t.0).all() && p.cmple(t.1).all())?;
        let d = &self.decks[t.2 + k - 1];
        let i = cell(self.size, p);
        let (x, y) = ((i % self.size).checked_sub(d.x)?, (i / self.size).checked_sub(d.y)?);
        (x < d.w && y < d.h).then(|| d.first + y * d.w + x)
    }

    /// Floor of whoever has the feet at `p`. Out of the buildings there is only the street, on any hill.
    fn layer_at(&self, p: Vec3) -> usize {
        let within = |t: &&Tower| p.x >= t.0.x && p.z >= t.0.y && p.x <= t.1.x && p.z <= t.1.y;
        self.towers.iter().find(within).map_or(0, |t| layer(p.y - t.4))
    }

    fn node(&self, p: Vec3) -> usize {
        let xz = Vec2::new(p.x, p.z);
        (0..=self.layer_at(p)).rev().find_map(|k| self.node_on(xz, k)).unwrap_or(0)
    }

    /// Cell of the grid of the map over or under node `i`, and its floor.
    fn column(&self, i: usize) -> (usize, usize) {
        if i < self.size * self.size {
            return (i % self.size, i / self.size);
        }
        let d = &self.decks[self.deck_of[i] as usize];
        let n = i - d.first;
        (d.x + n % d.w, d.y + n / d.w)
    }

    fn middle(&self, i: usize) -> Vec2 {
        let (x, y) = self.column(i);
        center(self.size, y * self.size + x)
    }

    /// Free neighbor of `i` on the same floor, if one can walk there.
    fn next_to(&self, i: usize, dx: i32, dy: i32) -> Option<usize> {
        let ground = self.size * self.size;
        let (x, y, w, h, first) = if i < ground {
            (i % self.size, i / self.size, self.size, self.size, 0)
        } else {
            let d = &self.decks[self.deck_of[i] as usize];
            ((i - d.first) % d.w, (i - d.first) / d.w, d.w, d.h, d.first)
        };
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
            return None;
        }
        let n = first + ny as usize * w + nx as usize;
        // Two flights share a floor: one arrives where the other leaves, one over the other.
        (!self.blocked[n] && self.stair[i] + self.stair[n] != LOWER + UPPER).then_some(n)
    }

    fn flood(&self, dist: &mut [u16], queue: &mut VecDeque<u32>) {
        self.flood_to(dist, queue, None, usize::MAX);
    }

    /// Floods until it gets to the cell `to` or has looked at `cells`, and returns how many it looked at.
    /// Cells are reached in the order of their distance, so what is flooded already leads to the goal.
    fn flood_to(&self, dist: &mut [u16], queue: &mut VecDeque<u32>, to: Option<usize>, cells: usize) -> usize {
        let mut seen = 0;
        while seen < cells && to.is_none_or(|k| dist[k] == FAR) {
            let Some(i) = queue.pop_front() else { break };
            seen += 1;
            let i = i as usize;
            let next = dist[i] + 1;
            let mut visit = |n: usize| {
                if dist[n] == FAR {
                    dist[n] = next;
                    queue.push_back(n as u32);
                }
            };
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if let Some(n) = self.next_to(i, dx, dy) {
                    visit(n);
                }
            }
            if self.link[i] != NONE && !self.blocked[self.link[i] as usize] {
                visit(self.link[i] as usize);
            }
        }
        seen
    }

    fn descend(&self, dist: &[u16], p: Vec3) -> Option<Vec2> {
        let i = self.node(p);
        let xz = Vec2::new(p.x, p.z);
        let mut best = (dist[i], None);
        // Pressed against a thin wall, the way may be shorter on the other side: only cells on this one.
        let pressed = self.blocked[i];
        let link = self.link[i];
        if link != NONE && dist[link as usize] < best.0 {
            best = (dist[link as usize], Some(link as usize));
        }
        for dy in -1..=1 {
            for dx in -1..=1 {
                let Some(n) = self.next_to(i, dx, dy) else { continue };
                let corner = dx != 0 && dy != 0;
                // Neither across corners nor sideways on the stairs.
                if corner && (self.stair[i] + self.stair[n] != 0 || self.next_to(i, dx, 0).is_none() || self.next_to(i, 0, dy).is_none()) {
                    continue;
                }
                if dist[n] < best.0 && !(pressed && self.middle(n).distance(xz) > 1.1) {
                    best = (dist[n], Some(n));
                }
            }
        }
        best.1.map(|n| (self.middle(n) - xz).normalize_or_zero())
    }

    /// Whether somebody can walk straight from `a` to `b` without changing floors.
    pub fn clear(&self, a: Vec3, b: Vec3) -> bool {
        let (from, goal) = (self.node(a), self.node(b));
        // Over the ground: hills and craters are walked across
        let over = |p: Vec3| (p.y - terrain_height(p.x, p.z)).max(0.0);
        if (over(a) - over(b)).abs() > 0.6 || self.stair[from] != 0 || self.stair[goal] != 0 {
            return from == goal;
        }
        let (p, q) = (Vec2::new(a.x, a.z), Vec2::new(b.x, b.z));
        let steps = (p.distance(q) / 0.25).ceil().max(1.0) as usize;
        let k = self.layer_at(a);
        // The ends may touch a wall: units stand next to them.
        (1..steps).all(|s| self.node_on(p.lerp(q, s as f32 / steps as f32), k).is_some_and(|i| i == from || i == goal || !self.blocked[i] && self.stair[i] == 0))
    }

    /// The closest free cell to `p` on its floor.
    fn free_near(&self, p: Vec3) -> usize {
        let i = self.node(p);
        if !self.blocked[i] {
            return i;
        }
        let (xz, k) = (Vec2::new(p.x, p.z), self.layer_at(p));
        for r in 1..9 {
            let around = (0..r * 8).map(|k| xz + Vec2::from_angle(k as f32 / (r * 8) as f32 * std::f32::consts::TAU) * r as f32);
            if let Some(n) = around.filter_map(|q| self.node_on(q, k)).find(|&n| !self.blocked[n]) {
                return n;
            }
        }
        i
    }

    /// Whether somebody can stand at `p`: neither in a wall nor on the stairs.
    pub fn is_free(&self, p: Vec3) -> bool {
        self.node_on(Vec2::new(p.x, p.z), self.layer_at(p)).is_some_and(|i| !self.blocked[i] && self.stair[i] == 0)
    }

    pub fn begin_frame(&mut self) {
        self.floods = 0;
        self.cells = CELLS;
    }

    /// Unit direction to walk from `from` to `goal`; zero for who has to wait for the next frame.
    pub fn steer(&mut self, from: Vec3, goal: Vec3) -> Vec2 {
        let direct = Vec2::new(goal.x - from.x, goal.z - from.z).normalize_or_zero();
        if self.clear(from, goal) {
            return direct;
        }
        let target = self.free_near(goal);
        self.clock += 1;
        let large = self.blocked.len() > LARGE;
        let slot = match self.fields.iter().position(|f| f.goal == target) {
            Some(k) => k,
            None if !large && self.floods >= FLOODS => return Vec2::ZERO,
            None => {
                self.floods += 1;
                let k = (0..self.fields.len()).min_by_key(|&k| self.fields[k].used).unwrap_or(0);
                let f = &mut self.fields[k];
                f.goal = target;
                f.dist.fill(FAR);
                f.dist[target] = 0;
                f.queue.clear();
                f.queue.push_back(target as u32);
                k
            }
        };
        self.fields[slot].used = self.clock;
        let here = self.node(from);
        if !self.fields[slot].queue.is_empty() {
            let mut dist = std::mem::take(&mut self.fields[slot].dist);
            let mut queue = std::mem::take(&mut self.fields[slot].queue);
            if large {
                self.cells -= self.flood_to(&mut dist, &mut queue, Some(here), self.cells);
            } else {
                self.flood(&mut dist, &mut queue);
            }
            (self.fields[slot].dist, self.fields[slot].queue) = (dist, queue);
        }
        let field = &self.fields[slot];
        if field.dist[here] == FAR && !field.queue.is_empty() {
            // Not there yet: it goes on in the next frame.
            return Vec2::ZERO;
        }
        let dist = &field.dist;
        // Pressed against a wall: back to the closest free cell.
        if dist[here] == FAR && self.blocked[here] {
            let out = self.middle(self.free_near(from)) - Vec2::new(from.x, from.z);
            return self.descend(dist, from).unwrap_or(out.normalize_or_zero());
        }
        self.descend(dist, from).unwrap_or(if here == target { direct } else { Vec2::ZERO })
    }

    pub fn update_prey(&mut self, dt: f32, prey: impl Iterator<Item = Vec3>) {
        self.prey_timer -= dt;
        if self.prey_left == 0 && self.prey_timer > 0.0 {
            return;
        }
        let mut dist = std::mem::take(&mut self.prey_next);
        let mut queue = std::mem::take(&mut self.queue);
        let cells = self.blocked.len();
        if self.prey_left == 0 {
            self.prey_timer = PREY_PERIOD;
            self.prey_left = if cells > HUGE { HUNT } else { cells };
            dist.fill(FAR);
            queue.clear();
            for p in prey {
                let i = self.free_near(p);
                if dist[i] != 0 {
                    dist[i] = 0;
                    queue.push_back(i as u32);
                }
            }
        }
        // Until the new one is whole, whoever hunts follows the one of before.
        let share = if cells > LARGE { PREY_CELLS.min(self.prey_left) } else { self.prey_left };
        self.flood_to(&mut dist, &mut queue, None, share);
        self.prey_left = if queue.is_empty() { 0 } else { self.prey_left - share };
        if self.prey_left == 0 {
            std::mem::swap(&mut self.prey, &mut dist);
        }
        (self.prey_next, self.queue) = (dist, queue);
    }

    pub fn hunt(&self, from: Vec3, goal: Vec3) -> Vec2 {
        let direct = Vec2::new(goal.x - from.x, goal.z - from.z).normalize_or_zero();
        if self.clear(from, goal) {
            return direct;
        }
        self.descend(&self.prey, from).unwrap_or_else(|| {
            let here = self.node(from);
            if self.blocked[here] { (self.middle(self.free_near(from)) - Vec2::new(from.x, from.z)).normalize_or_zero() } else { direct }
        })
    }

    /// Fills `out` up to `n` places for soldiers around `goal`, on its floor and apart from each other. On a roof they
    /// prefer the edge, where they can shoot down.
    pub fn spread(&self, goal: Vec3, n: usize, out: &mut Vec<Vec3>) {
        let xz = Vec2::new(goal.x, goal.z);
        let k = self.layer_at(goal);
        let Some(t) = self.towers.iter().find(|t| t.3 >= k && xz.cmpge(t.0).all() && xz.cmple(t.1).all()) else { return };
        let roof = k == t.3;
        while out.len() < n {
            let mut best = (f32::MAX, None);
            let (lo, hi) = (t.0.ceil(), t.1.floor());
            let (w, h) = ((hi.x - lo.x) as usize, (hi.y - lo.y) as usize);
            for i in 0..w * h {
                let p = lo + Vec2::new((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
                let Some(c) = self.node_on(p, k).filter(|&c| !self.blocked[c] && self.stair[c] == 0) else { continue };
                if self.next_to(c, 1, 0).or(self.next_to(c, -1, 0)).or(self.next_to(c, 0, 1)).is_none() || out.iter().any(|q| Vec2::new(q.x, q.z).distance(p) < 1.5) {
                    continue;
                }
                let edge = (p - t.0).min(t.1 - p).min_element();
                let cost = p.distance(xz) + if roof && edge > 1.8 { 3.0 } else { 0.0 };
                if cost < best.0 {
                    best = (cost, Some(p));
                }
            }
            let Some(p) = best.1 else { return };
            out.push(Vec3::new(p.x, t.4 + k as f32 * STOREY, p.y));
        }
    }

    #[cfg(test)]
    pub fn same(&self, other: &Self) -> bool {
        self.blocked == other.blocked && self.stair == other.stair && self.link == other.link
    }

    #[cfg(test)]
    pub fn reach(&mut self, goal: Vec3) -> impl Fn(Vec3) -> bool + '_ {
        self.floods = 0;
        // A goal that is never in sight, so the field is made
        let target = self.free_near(goal);
        let mut dist = vec![FAR; self.blocked.len()];
        dist[target] = 0;
        let mut queue = VecDeque::from([target as u32]);
        self.flood(&mut dist, &mut queue);
        move |p| dist[self.free_near(p)] != FAR
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::world::{amoeba, World};

    /// The way across a large map comes in a few frames, each with its share of cells, and is that of a whole flood.
    #[test]
    fn a_large_map_is_flooded_little_by_little() {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut nav = super::super::Nav::new(&world);
        let f = nav.floors.as_mut().expect("the valley has floors");
        assert!(f.blocked.len() > LARGE);
        let at = |p: Vec2| Vec3::new(p.x, 0.0, p.y);
        let (from, goal) = (at(amoeba::FARMERS[0]), at(amoeba::CONVOY_ENTRY));
        let mut frames = 0;
        let way = loop {
            f.begin_frame();
            let way = f.steer(from, goal);
            assert!(f.cells <= CELLS);
            if way != Vec2::ZERO {
                break way;
            }
            frames += 1;
            assert!(frames < 40, "no way in {frames} frames");
        };
        assert!(frames > 0, "all at once");
        let target = f.free_near(goal);
        let mut dist = vec![FAR; f.blocked.len()];
        dist[target] = 0;
        f.flood(&mut dist, &mut VecDeque::from([target as u32]));
        assert_eq!(Some(way), f.descend(&dist, from));
    }
}
