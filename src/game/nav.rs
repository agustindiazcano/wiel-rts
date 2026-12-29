//! Path finding on a 1 m grid. Units walk straight while the way is clear and otherwise follow a
//! flow field: a map of walking distances to a goal, shared by everyone who goes there.

use std::collections::VecDeque;

use glam::{Vec2, Vec3};

use crate::game::models::bigcity::{BLOCK, BLOCKS, HALF, WALK};
use crate::game::world::World;
use floors::Floors;

pub mod floors;

/// Clearance kept from walls, about the radius of a soldier.
const CLEARANCE: f32 = 0.42;
const FAR: u16 = u16::MAX;
/// Fields kept at once: the player, move orders and patients.
const FIELDS: usize = 12;
/// Seconds between updates of the field that hostiles follow.
const PREY_PERIOD: f32 = 0.2;

/// BIG CITY is too large to flood whole: fields cover a square of this side around their goal, and
/// longer ways go from one street corner to another.
const SPAN: usize = 288;
const CITY_FIELDS: usize = 40;
/// Up to here a unit follows the field of the goal itself.
const DIRECT: f32 = 128.0;
/// Fields that may be flooded in one frame there. Who has to wait stands still for a frame.
const FLOODS: u32 = 3;

/// Square of the grid that a field covers.
#[derive(Copy, Clone, Default)]
struct Window {
    x: usize,
    y: usize,
    span: usize,
}

impl Window {
    /// Index in the window of cell `i` of a grid of side `size`.
    #[inline]
    fn local(&self, size: usize, i: usize) -> Option<usize> {
        let (x, y) = ((i % size).wrapping_sub(self.x), (i / size).wrapping_sub(self.y));
        (x < self.span && y < self.span).then(|| y * self.span + x)
    }
}

struct Field {
    goal: usize,
    used: u32,
    area: Window,
    dist: Vec<u16>,
}

pub struct Nav {
    /// Cells per side; the grid covers `World::walk_half` around the origin.
    size: usize,
    /// Side of the fields: the whole grid, except in BIG CITY and the open maps.
    span: usize,
    /// Open country: long ways go by points on the line to the goal instead of street corners.
    open: bool,
    blocked: Vec<bool>,
    fields: Vec<Field>,
    /// Distance to the closest prey of the hostiles.
    prey: Vec<u16>,
    prey_area: Window,
    prey_timer: f32,
    queue: VecDeque<u32>,
    clock: u32,
    /// Fields flooded in this frame.
    floods: u32,
    /// Floors of the buildings of TOWN.
    pub floors: Option<Box<Floors>>,
}

fn cell(size: usize, p: Vec2) -> usize {
    let c = |v: f32| ((v + size as f32 * 0.5).max(0.0) as usize).min(size - 1);
    c(p.y) * size + c(p.x)
}

fn center(size: usize, i: usize) -> Vec2 {
    Vec2::new((i % size) as f32, (i / size) as f32) + Vec2::splat(0.5 - size as f32 * 0.5)
}

/// Walking distances from the free cells of a window to the nearest seed.
fn flood(size: usize, blocked: &[bool], area: Window, seeds: impl Iterator<Item = usize>, dist: &mut [u16], queue: &mut VecDeque<u32>) {
    let span = area.span;
    dist.fill(FAR);
    queue.clear();
    for s in seeds.filter_map(|s| area.local(size, s)) {
        if dist[s] != 0 {
            dist[s] = 0;
            queue.push_back(s as u32);
        }
    }
    let origin = area.y * size + area.x;
    while let Some(i) = queue.pop_front() {
        let i = i as usize;
        let (x, y, next) = (i % span, i / span, dist[i] + 1);
        let whole = origin + y * size + x;
        let mut visit = |n: usize, cell: usize| {
            if dist[n] == FAR && !blocked[cell] {
                dist[n] = next;
                queue.push_back(n as u32);
            }
        };
        if x > 0 {
            visit(i - 1, whole - 1);
        }
        if x + 1 < span {
            visit(i + 1, whole + 1);
        }
        if y > 0 {
            visit(i - span, whole - size);
        }
        if y + 1 < span {
            visit(i + span, whole + size);
        }
    }
}

impl Nav {
    pub fn new(world: &World) -> Self {
        let mut nav = Self {
            size: 0,
            span: 0,
            open: false,
            blocked: Vec::new(),
            fields: Vec::with_capacity(FIELDS),
            prey: Vec::new(),
            prey_area: Window::default(),
            prey_timer: 0.0,
            queue: VecDeque::new(),
            clock: 0,
            floods: 0,
            floors: None,
        };
        nav.rebuild(world);
        nav
    }

    pub fn rebuild(&mut self, world: &World) {
        let size = world.walk_half.ceil() as usize * 2;
        let cells = size * size;
        self.size = size;
        self.open = world.wide();
        let large = world.city.is_some() || self.open;
        self.span = if large { SPAN } else { size };
        let field = self.span * self.span;
        self.fields.clear();
        if large {
            // Reserved now: nothing is allocated while playing.
            self.fields.extend((0..CITY_FIELDS).map(|_| Field { goal: usize::MAX, used: 0, area: Window::default(), dist: vec![FAR; field] }));
        }
        self.prey = vec![FAR; field];
        self.prey_area = Window { x: 0, y: 0, span: self.span };
        self.prey_timer = 0.0;
        self.blocked.clear();
        self.blocked.extend((0..cells).map(|i| !world.walkable(center(size, i))));
        // Whole floods of a large map are only for tests and the editor
        self.queue.reserve(if large { field } else { cells });
        for c in world.colliders().chain(world.town.iter().flat_map(|t| t.grounded())) {
            self.block(c, Vec2::NEG_INFINITY, Vec2::INFINITY);
        }
        for o in &world.barriers.list {
            if let Some(c) = o.blocking_aabb() {
                self.block(&c, Vec2::NEG_INFINITY, Vec2::INFINITY);
            }
        }
        self.floors = world.town.as_ref().map(|t| Box::new(Floors::new(t, size, &self.blocked)));
    }

    /// Cells whose center lies between `a` and `b` on one axis.
    fn range(&self, a: f32, b: f32) -> std::ops::Range<usize> {
        let half = self.size as f32 * 0.5;
        let first = (a + half - 0.5).ceil().max(0.0) as usize;
        let last = (b + half - 0.5).floor();
        first..if last < 0.0 { 0 } else { (last as usize + 1).min(self.size) }
    }

    /// Blocks the cells that `c` covers, without leaving the box from `lo` to `hi`.
    fn block(&mut self, c: &wiel_engine::math::Aabb, lo: Vec2, hi: Vec2) {
        let lo = (Vec2::new(c.min.x, c.min.z) - CLEARANCE).max(lo);
        let hi = (Vec2::new(c.max.x, c.max.z) + CLEARANCE).min(hi);
        for y in self.range(lo.y, hi.y) {
            for x in self.range(lo.x, hi.x) {
                self.blocked[y * self.size + x] = true;
            }
        }
    }

    /// `steer` for somebody with the feet at a height: in TOWN the way may go through the stairs.
    pub fn steer_to(&mut self, from: Vec3, goal: Vec3) -> Vec2 {
        match &mut self.floors {
            Some(f) => f.steer(from, goal),
            None => self.steer(Vec2::new(from.x, from.z), Vec2::new(goal.x, goal.z)),
        }
    }

    pub fn clear_to(&self, a: Vec3, b: Vec3) -> bool {
        match &self.floors {
            Some(f) => f.clear(a, b),
            None => self.clear(Vec2::new(a.x, a.z), Vec2::new(b.x, b.z)),
        }
    }

    pub fn hunt_to(&mut self, from: Vec3, goal: Vec3) -> Vec2 {
        match &self.floors {
            Some(f) => f.hunt(from, goal),
            None => self.hunt(Vec2::new(from.x, from.z), Vec2::new(goal.x, goal.z)),
        }
    }

    /// Something was built or torn down between `lo` and `hi`: looks at that part again.
    pub fn touch(&mut self, world: &World, lo: Vec2, hi: Vec2) {
        let (lo, hi) = (lo - 1.0, hi + 1.0);
        for y in self.range(lo.y, hi.y) {
            for x in self.range(lo.x, hi.x) {
                let i = y * self.size + x;
                self.blocked[i] = !world.walkable(center(self.size, i));
            }
        }
        for c in world.colliders().chain(world.town.iter().flat_map(|t| t.grounded())).filter(|c| c.max.x > lo.x - 1.0 && c.min.x < hi.x + 1.0 && c.max.z > lo.y - 1.0 && c.min.z < hi.y + 1.0) {
            self.block(c, lo, hi);
        }
        for o in &world.barriers.list {
            if let Some(c) = o.blocking_aabb() {
                self.block(&c, lo, hi);
            }
        }
        if let (Some(town), Some(floors)) = (&world.town, &mut self.floors) {
            floors.touch(town, lo, hi, &self.blocked);
        }
        let (xs, ys) = (self.range(lo.x, hi.x), self.range(lo.y, hi.y));
        for f in &mut self.fields {
            let a = f.area;
            if a.x < xs.end && a.x + a.span > xs.start && a.y < ys.end && a.y + a.span > ys.start {
                (f.goal, f.used) = (usize::MAX, 0);
            }
        }
        self.prey_timer = 0.0;
    }

    /// The ice opened between `lo` and `hi`: nobody goes that way. Only a new `rebuild` closes it again.
    pub fn drown(&mut self, lo: Vec2, hi: Vec2) {
        let (lo, hi) = (lo - 2.0, hi + 2.0);
        for y in self.range(lo.y, hi.y) {
            for x in self.range(lo.x, hi.x) {
                let i = y * self.size + x;
                let c = center(self.size, i);
                let wet = [Vec2::ZERO, Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].iter().any(|d| crate::game::models::relief::is_hole(c.x + d.x * 0.45, c.y + d.y * 0.45));
                if wet {
                    self.blocked[i] = true;
                    if let Some(f) = &mut self.floors {
                        f.drown(i);
                    }
                }
            }
        }
        if let Some(f) = &mut self.floors {
            f.forget();
        }
        for f in &mut self.fields {
            (f.goal, f.used) = (usize::MAX, 0);
        }
        self.prey_timer = 0.0;
    }

    /// How many of `starts` have no way to `goal`. Meant for the editor: it floods the whole map.
    pub fn cut_off(&mut self, starts: impl Iterator<Item = Vec2>, goal: Vec2) -> usize {
        let dist = self.reach(goal);
        let size = self.size;
        starts.filter(|&p| Self::around(size, p).all(|c| dist[c] == FAR)).count()
    }

    /// Leaves in `places` those with a way to `goal`. Floods the whole map too.
    pub fn keep_reachable(&mut self, places: &mut Vec<Vec2>, goal: Vec2) {
        let dist = self.reach(goal);
        places.retain(|&p| dist[cell(self.size, p)] != FAR);
    }

    /// The cells at `p` and around it: units get pushed out of what blocks them.
    fn around(size: usize, p: Vec2) -> impl Iterator<Item = usize> {
        (0..49).map(move |k| cell(size, p + Vec2::new((k % 7) as f32 - 3.0, (k / 7) as f32 - 3.0)))
    }

    /// Walking distances from the whole map to `goal`.
    fn reach(&mut self, goal: Vec2) -> Vec<u16> {
        let size = self.size;
        let mut dist = vec![FAR; size * size];
        let seed = Self::around(size, goal).filter(|&c| !self.blocked[c]).min_by(|&a, &b| center(size, a).distance(goal).total_cmp(&center(size, b).distance(goal)));
        flood(size, &self.blocked, Window { x: 0, y: 0, span: size }, seed.into_iter(), &mut dist, &mut self.queue);
        dist
    }

    pub fn is_blocked(&self, p: Vec2) -> bool {
        self.blocked[cell(self.size, p)]
    }

    /// Whether somebody can stand at `p`, on the floor at that height.
    pub fn is_free_at(&self, p: Vec3) -> bool {
        match &self.floors {
            Some(f) => f.is_free(p),
            None => !self.is_blocked(Vec2::new(p.x, p.z)),
        }
    }

    /// Whether a unit can walk straight from `a` to `b`.
    pub fn clear(&self, a: Vec2, b: Vec2) -> bool {
        let d = b - a;
        let (size, goal, start) = (self.size, cell(self.size, b), cell(self.size, a));
        let (mut x, mut y) = ((start % size) as i32, (start / size) as i32);
        let step = |v: f32| if v < 0.0 { -1 } else { 1 };
        // Distance along the line, in units of `d`, to the next border and between borders.
        let border = |c: i32, p: f32, v: f32| {
            let edge = (c + (v >= 0.0) as i32) as f32 - self.size as f32 * 0.5;
            if v == 0.0 { f32::INFINITY } else { (edge - p) / v }
        };
        let (mut tx, mut ty) = (border(x, a.x, d.x), border(y, a.y, d.y));
        let (dx, dy) = (1.0 / d.x.abs(), 1.0 / d.y.abs());
        while tx.min(ty) < 1.0 {
            if tx < ty {
                (x, tx) = (x + step(d.x), tx + dx);
            } else {
                (y, ty) = (y + step(d.y), ty + dy);
            }
            if !(0..size as i32).contains(&x) || !(0..size as i32).contains(&y) {
                return true;
            }
            // The ends may touch a wall: units stand next to them.
            let i = y as usize * size + x as usize;
            if i == goal {
                return true;
            }
            if self.blocked[i] {
                return false;
            }
        }
        true
    }

    fn free_near(&self, p: Vec2) -> usize {
        let i = cell(self.size, p);
        if !self.blocked[i] {
            return i;
        }
        for r in 1..8 {
            let best = (0..r * 8)
                .map(|k| p + Vec2::from_angle(k as f32 / (r * 8) as f32 * std::f32::consts::TAU) * r as f32)
                .map(|p| cell(self.size, p))
                .find(|&c| !self.blocked[c]);
            if let Some(c) = best {
                return c;
            }
        }
        if self.open {
            // The middle of a mesa, or of the walls of the hive
            let far = (4..34).flat_map(|r| (0..24).map(move |k| Vec2::from_angle(k as f32 / 24.0 * std::f32::consts::TAU) * r as f32 * 2.0));
            return far.map(|d| cell(self.size, p + d)).find(|&c| !self.blocked[c]).unwrap_or(i);
        }
        i
    }

    /// Direction downhill in a field, or `None` where it does not reach.
    fn descend(size: usize, blocked: &[bool], area: Window, dist: &[u16], p: Vec2) -> Option<Vec2> {
        let i = cell(size, p);
        let here = area.local(size, i)?;
        let (x, y) = ((i % size) as i32, (i / size) as i32);
        let at = |dx: i32, dy: i32| {
            let (nx, ny) = (x + dx, y + dy);
            let inside = (0..size as i32).contains(&nx) && (0..size as i32).contains(&ny);
            inside.then(|| ny as usize * size + nx as usize).filter(|&n| !blocked[n])
        };
        let mut best = (dist[here], None);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let Some(n) = at(dx, dy) else { continue };
                // Do not cut corners.
                if dx != 0 && dy != 0 && (at(dx, 0).is_none() || at(0, dy).is_none()) {
                    continue;
                }
                let Some(d) = area.local(size, n).map(|l| dist[l]) else { continue };
                if d < best.0 {
                    best = (d, Some(n));
                }
            }
        }
        best.1.map(|n| (center(size, n) - p).normalize_or_zero())
    }

    fn is_city(&self) -> bool {
        self.span < self.size
    }

    /// Window of a field around a cell, inside the grid.
    fn window(&self, i: usize) -> Window {
        let from = |c: usize| c.saturating_sub(self.span / 2).min(self.size - self.span);
        Window { x: from(i % self.size), y: from(i / self.size), span: self.span }
    }

    /// The field that leads to the free cell `target`, flooded now if nobody was using it. `None`
    /// when this frame has flooded enough.
    fn field(&mut self, target: usize) -> Option<usize> {
        self.clock += 1;
        let slot = match self.fields.iter().position(|f| f.goal == target) {
            Some(k) => k,
            None => {
                let city = self.is_city();
                if city && self.floods >= FLOODS {
                    return None;
                }
                self.floods += 1;
                let area = self.window(target);
                let k = if !city && self.fields.len() < FIELDS {
                    self.fields.push(Field { goal: 0, used: 0, area, dist: vec![FAR; self.span * self.span] });
                    self.fields.len() - 1
                } else {
                    (0..self.fields.len()).min_by_key(|&k| self.fields[k].used).unwrap_or(0)
                };
                let f = &mut self.fields[k];
                (f.goal, f.area) = (target, area);
                flood(self.size, &self.blocked, area, std::iter::once(target), &mut f.dist, &mut self.queue);
                k
            }
        };
        self.fields[slot].used = self.clock;
        Some(slot)
    }

    fn follow(&self, slot: usize, from: Vec2) -> Option<Vec2> {
        let f = &self.fields[slot];
        Self::descend(self.size, &self.blocked, f.area, &f.dist, from)
    }

    /// Unit direction to walk from `from` to `goal`.
    pub fn steer(&mut self, from: Vec2, goal: Vec2) -> Vec2 {
        let direct = (goal - from).normalize_or_zero();
        if self.clear(from, goal) {
            return direct;
        }
        if !self.is_city() || (goal - from).abs().max_element() < DIRECT {
            let target = self.free_near(goal);
            let Some(slot) = self.field(target) else { return Vec2::ZERO };
            if let Some(way) = self.follow(slot, from) {
                return way;
            }
            if !self.is_city() {
                return direct;
            }
        }
        let corner = if self.open { self.milestone(from, goal) } else { Self::corner(from, goal) };
        let Some(slot) = self.field(self.free_near(corner)) else { return Vec2::ZERO };
        self.follow(slot, from).unwrap_or(direct)
    }

    /// Point some 84 m ahead on the line to a far goal, on a coarse grid so that a group shares it.
    fn milestone(&self, from: Vec2, goal: Vec2) -> Vec2 {
        const GRID: f32 = 24.0;
        let edge = self.size as f32 * 0.5 - 6.0;
        (((from + (goal - from).normalize_or_zero() * 84.0) / GRID).round() * GRID).clamp(Vec2::splat(-edge), Vec2::splat(edge))
    }

    /// Street corner on the way to a far goal: up to two blocks ahead of the block of `from`. It is
    /// the same for the whole block, so nobody hesitates between two, and it is always ahead: when
    /// a unit gets close it is already in another block.
    fn corner(from: Vec2, goal: Vec2) -> Vec2 {
        let axis = |p: f32, g: f32| {
            let line = |v: f32| (v + HALF) / BLOCK;
            let block = (line(p).floor() as i32).clamp(0, BLOCKS - 1);
            let to = (line(g).round() as i32).clamp(0, BLOCKS).clamp(block - 1, block + 2);
            (to as f32 * BLOCK - HALF).clamp(5.0 - WALK, WALK - 5.0)
        };
        Vec2::new(axis(from.x, goal.x), axis(from.y, goal.y))
    }

    /// A new frame: fields can be flooded again.
    pub fn begin_frame(&mut self) {
        self.floods = 0;
        if let Some(f) = &mut self.floors {
            f.begin_frame();
        }
    }

    /// Refreshes the field that leads hostiles to the nearest of `prey`. In BIG CITY it covers the
    /// surroundings of the first one, the player.
    pub fn update_prey(&mut self, dt: f32, prey: impl Iterator<Item = Vec3>) {
        if let Some(f) = &mut self.floors {
            return f.update_prey(dt, prey);
        }
        let mut prey = prey.map(|p| Vec2::new(p.x, p.z));
        self.prey_timer -= dt;
        if self.prey_timer <= 0.0 {
            self.prey_timer = PREY_PERIOD;
            let size = self.size;
            let Some(first) = prey.next() else {
                self.prey.fill(FAR);
                return;
            };
            self.prey_area = self.window(cell(size, first));
            let seeds = std::iter::once(first).chain(prey).map(|p| cell(size, p));
            flood(size, &self.blocked, self.prey_area, seeds, &mut self.prey, &mut self.queue);
        }
    }

    /// Whether no path leads from `p` to any of the prey: walls close every way.
    pub fn is_shut(&self, p: Vec2) -> bool {
        // Whoever stands against a wall is on one of its cells.
        !self.is_city() && Self::descend(self.size, &self.blocked, self.prey_area, &self.prey, p).is_none()
    }

    /// Direction of a hostile at `from` that wants to reach `goal`, the prey it chose.
    pub fn hunt(&mut self, from: Vec2, goal: Vec2) -> Vec2 {
        let direct = (goal - from).normalize_or_zero();
        if self.clear(from, goal) {
            return direct;
        }
        match Self::descend(self.size, &self.blocked, self.prey_area, &self.prey, from) {
            Some(way) => way,
            // Beyond the field it comes through the streets, like the soldiers.
            None if self.is_city() => self.steer(from, goal),
            None => direct,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;

    /// An open grid with a wall along x = 0 that leaves a gap at the north end.
    fn walled() -> Nav {
        let mut nav = Nav::new(&World::generate(MapId::EarthOutpost));
        nav.blocked.fill(false);
        for y in 0..90 {
            nav.blocked[y * nav.size + nav.size / 2] = true;
        }
        nav
    }

    #[test]
    fn units_walk_around_a_wall() {
        let mut nav = walled();
        let goal = Vec2::new(10.0, 0.0);
        let (mut a, mut b) = (Vec2::new(-10.0, 0.0), Vec2::new(-10.0, 3.0));
        nav.update_prey(0.0, std::iter::once(Vec3::new(goal.x, 0.0, goal.y)));
        for _ in 0..1200 {
            a += nav.steer(a, goal) * 0.12;
            b += nav.hunt(b, goal) * 0.12;
            assert!(!nav.is_blocked(a) && !nav.is_blocked(b));
        }
        assert!(a.distance(goal) < 1.0 && b.distance(goal) < 1.0, "{a} {b}");
        assert_eq!(nav.fields.len(), 1);
    }

    #[test]
    fn straight_way_needs_no_field() {
        let mut nav = walled();
        let d = nav.steer(Vec2::new(5.0, 0.0), Vec2::new(5.0, 20.0));
        assert!((d - Vec2::Y).length() < 1e-5 && nav.fields.is_empty());
    }

    #[test]
    fn many_goals_reuse_the_oldest_field() {
        let mut nav = walled();
        for k in 0..FIELDS * 2 {
            nav.steer(Vec2::new(-10.0, 0.0), Vec2::new(10.0, k as f32 - 10.0));
        }
        assert_eq!(nav.fields.len(), FIELDS);
        // A goal inside a wall still leads somewhere.
        assert!(nav.steer(Vec2::new(-10.0, 0.0), Vec2::new(0.5, 0.0)).length() > 0.9);
    }

    /// Cost of a window of BIG CITY, with a wall every 12 m: runs along with `crowd_cost`.
    #[test]
    #[ignore]
    fn crowd_cost_of_a_field() {
        let blocked: Vec<bool> = (0..SPAN * SPAN).map(|i| i % 12 == 0 && i / SPAN % 24 > 2).collect();
        let (mut dist, mut queue) = (vec![FAR; SPAN * SPAN], VecDeque::with_capacity(SPAN * SPAN));
        let area = Window { x: 0, y: 0, span: SPAN };
        let t = std::time::Instant::now();
        for k in 0..200 {
            flood(SPAN, &blocked, area, std::iter::once((SPAN / 2) * SPAN + SPAN / 2 + 1 + k % 5), &mut dist, &mut queue);
        }
        println!("field of {SPAN} x {SPAN}: {:.3} ms, {} cells reached", t.elapsed().as_secs_f64() * 5.0, dist.iter().filter(|&&d| d != FAR).count());
    }
}
