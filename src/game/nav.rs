//! Path finding on a 1 m grid. Units walk straight while the way is clear and otherwise follow a
//! flow field: a map of walking distances to a goal, shared by everyone who goes there.

use glam::{Vec2, Vec3};

use crate::game::barriers::{OpeningKind, OpeningState};
use crate::game::models::bigcity::{BLOCK, BLOCKS, HALF, WALK};
use crate::game::tactics_grid::TacticalGrid;
use crate::game::world::built;
use crate::game::world::World;
use floors::Floors;

pub mod floors;

/// Wall cost tiers in `Nav::wall_cost`.
pub const WALL_OPEN: u8 = 0;
pub const WALL_LIGHT: u8 = 15;   // wire, glass, unbarricaded window
pub const WALL_WOOD: u8 = 40;    // wooden fence, barricaded window/door, palisade
pub const WALL_BRICK: u8 = 110;  // wooden door frame, light barricade
pub const WALL_HEAVY: u8 = 200;  // concrete wall, welded bulkhead, gate, bunker
pub const WALL_SOLID: u8 = 255;  // indestructible terrain/bedrock

/// Ring-bucket count for zero-alloc Dial's Algorithm weighted flow fields.
const DIAL_BUCKETS: usize = 128;

/// Weighted flow-field step costs: 2 for land, 7 for swimmable water (exact 3.5× land cost).
pub const LAND_STEP_COST: u16 = 2;
pub const WATER_STEP_COST: u16 = 7;
/// Coastal water bounds: shallow water (< 12 m) or water within < 40 m of dry shore is nav-traversable.
const COASTAL_MAX_DEPTH: f32 = 12.0;
const COASTAL_MAX_SHORE_DIST: u8 = 40;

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
    /// Coastal swimmable water cells (`!blocked` with `WATER_STEP_COST` = 3.5× land cost).
    water: Vec<bool>,
    /// True if the current map has any swimmable coastal water cells in the nav grid.
    has_water: bool,
    /// Material-aware breach cost per 1 m cell (`0` open, `1..254` breachable, `255` indestructible).
    wall_cost: Vec<u8>,
    /// True if the current map has any breachable walls/barriers/built structures.
    has_breachable: bool,
    fields: Vec<Field>,
    /// Distance to the closest prey of the hostiles.
    prey: Vec<u16>,
    prey_area: Window,
    prey_timer: f32,
    /// Half-resolution (2 m) threat-weighted flanking flow fields (Dial's Algorithm):
    /// `prey_flank` favors the left pincer, `prey_flank_r` favors the right pincer.
    flank_span: usize,
    prey_flank: Vec<u16>,
    prey_flank_r: Vec<u16>,
    /// Half-resolution (2 m) breach-aware weighted flow field (traverses `wall_cost < 255`).
    prey_breach: Vec<u16>,
    /// Alternates flanking vs breach rebuilds so only one weighted flood runs per cycle.
    prey_cycle: u32,
    /// Pre-allocated Dial's Algorithm buckets (zero per-frame heap allocations).
    dial_buckets: Vec<Vec<u32>>,
    /// Dedicated 8-bucket Dial ring for 1 m water-weighted floods (runs in parallel with `dial_buckets`).
    water_buckets: [Vec<u32>; 8],
    /// Coarse 4 m tactical influence grid (fire lanes, corpse memory, view cones).
    pub tactical: TacticalGrid,
    /// Flat BFS queue packing `(x as u32) | ((y as u32) << 16)` — zero divisions, zero wrap.
    queue: Vec<u32>,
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

fn opening_wall_cost(kind: OpeningKind, state: OpeningState) -> u8 {
    match (kind, state) {
        (_, OpeningState::Locked) => WALL_SOLID,
        (OpeningKind::Window, OpeningState::Barricaded) => WALL_WOOD,
        (OpeningKind::Window, _) => WALL_LIGHT,
        (OpeningKind::WoodDoor, OpeningState::Barricaded) => WALL_BRICK,
        (OpeningKind::WoodDoor, _) => WALL_WOOD,
        (OpeningKind::SciFiDoor, OpeningState::Welded) => WALL_HEAVY,
        (OpeningKind::SciFiDoor, _) => WALL_BRICK,
    }
}

fn center(size: usize, i: usize) -> Vec2 {
    Vec2::new((i % size) as f32, (i / size) as f32) + Vec2::splat(0.5 - size as f32 * 0.5)
}

/// Walking distances from the free cells of a window to the nearest seed.
/// Uses a flat `Vec<u32>` queue packing `(x | (y << 16))` to eliminate per-cell integer divisions
/// and `VecDeque` wrap checks.
fn flood(size: usize, blocked: &[bool], area: Window, seeds: impl Iterator<Item = usize>, dist: &mut [u16], queue: &mut Vec<u32>) {
    let span = area.span;
    let total = span * span;
    dist.fill(FAR);
    queue.clear();
    if queue.capacity() < total {
        queue.reserve(total - queue.capacity());
    }
    for s in seeds.filter_map(|s| area.local(size, s)) {
        if dist[s] != 0 {
            dist[s] = 0;
            let (sx, sy) = (s % span, s / span);
            queue.push((sx as u32) | ((sy as u32) << 16));
        }
    }
    let origin = area.y * size + area.x;
    let span_m1 = span - 1;
    let mut head = 0usize;
    while head < queue.len() {
        let packed = queue[head];
        head += 1;
        let x = (packed & 0xFFFF) as usize;
        let y = (packed >> 16) as usize;
        let i = y * span + x;
        let next = dist[i] + 1;
        let whole = origin + y * size + x;
        if x > 0 {
            let n = i - 1;
            if dist[n] == FAR && !blocked[whole - 1] {
                dist[n] = next;
                queue.push(((x - 1) as u32) | ((y as u32) << 16));
            }
        }
        if x < span_m1 {
            let n = i + 1;
            if dist[n] == FAR && !blocked[whole + 1] {
                dist[n] = next;
                queue.push(((x + 1) as u32) | ((y as u32) << 16));
            }
        }
        if y > 0 {
            let n = i - span;
            if dist[n] == FAR && !blocked[whole - size] {
                dist[n] = next;
                queue.push((x as u32) | (((y - 1) as u32) << 16));
            }
        }
        if y < span_m1 {
            let n = i + span;
            if dist[n] == FAR && !blocked[whole + size] {
                dist[n] = next;
                queue.push((x as u32) | (((y + 1) as u32) << 16));
            }
        }
    }
}

/// Water-aware Dial's Algorithm flood on a 1 m window: land steps cost `LAND_STEP_COST` (2) and
/// swimmable coastal water steps cost `WATER_STEP_COST` (7 = 3.5× land cost).
/// Uses an 8-bucket ring (zero per-frame heap allocations).
fn flood_water(
    size: usize,
    blocked: &[bool],
    water: &[bool],
    area: Window,
    seeds: impl Iterator<Item = usize>,
    dist: &mut [u16],
    buckets: &mut [Vec<u32>; 8],
) {
    let span = area.span;
    dist.fill(FAR);
    for b in buckets.iter_mut() {
        b.clear();
    }
    let mut active = 0usize;
    for s in seeds.filter_map(|s| area.local(size, s)) {
        if dist[s] != 0 {
            dist[s] = 0;
            let (sx, sy) = (s % span, s / span);
            buckets[0].push((sx as u32) | ((sy as u32) << 16));
            active += 1;
        }
    }
    if active == 0 {
        return;
    }
    let origin = area.y * size + area.x;
    let span_m1 = span - 1;
    let mut cur_dist = 0usize;
    let max_dist = (FAR - WATER_STEP_COST - 1) as usize;
    while active > 0 && cur_dist < max_dist {
        let b_idx = cur_dist & 7;
        while let Some(packed) = buckets[b_idx].pop() {
            active -= 1;
            let x = (packed & 0xFFFF) as usize;
            let y = (packed >> 16) as usize;
            let i = y * span + x;
            if dist[i] as usize != cur_dist {
                continue;
            }
            let whole = origin + y * size + x;
            let mut relax = |nx: usize, ny: usize, n: usize, whole_n: usize| {
                if blocked[whole_n] {
                    return;
                }
                let step = if water[whole_n] { WATER_STEP_COST } else { LAND_STEP_COST } as usize;
                let nd = cur_dist + step;
                if nd < max_dist && (nd as u16) < dist[n] {
                    dist[n] = nd as u16;
                    buckets[nd & 7].push((nx as u32) | ((ny as u32) << 16));
                    active += 1;
                }
            };
            if x > 0 {
                relax(x - 1, y, i - 1, whole - 1);
            }
            if x < span_m1 {
                relax(x + 1, y, i + 1, whole + 1);
            }
            if y > 0 {
                relax(x, y - 1, i - span, whole - size);
            }
            if y < span_m1 {
                relax(x, y + 1, i + span, whole + size);
            }
        }
        cur_dist += 1;
    }
}

/// Zero-allocation Dial's Algorithm weighted flood on a 2 m half-resolution window.
/// `breach == false`: impassable wherever `blocked` is true; adds tactical threat cost + optional
/// left/right pincer half-plane bias (`flank_bias`: `-1` left, `+1` right, `0` neutral).
/// `breach == true`: allows traversing cells with `wall_cost < WALL_SOLID` at `+wall_cost/2`.
#[allow(clippy::too_many_arguments)]
fn flood_weighted(
    size: usize,
    blocked: &[bool],
    water: &[bool],
    wall_cost: &[u8],
    tactical: &TacticalGrid,
    area: Window,
    flank_span: usize,
    seeds: &[usize],
    dist: &mut [u16],
    buckets: &mut [Vec<u32>],
    breach: bool,
    flank_bias: i8,
) {
    dist.fill(FAR);
    for b in buckets.iter_mut() {
        b.clear();
    }
    let mut active = 0usize;
    for &s in seeds {
        if let Some(l) = area.local(size, s) {
            let lx = (l % area.span) >> 1;
            let ly = (l / area.span) >> 1;
            if lx < flank_span && ly < flank_span {
                let ci = ly * flank_span + lx;
                if dist[ci] != 0 {
                    dist[ci] = 0;
                    buckets[0].push(ci as u32);
                    active += 1;
                }
            }
        }
    }
    if active == 0 {
        return;
    }

    let (v_pos, v_fwd) = tactical.primary_viewer();
    let v_perp = v_fwd.perp();
    let mut cur_dist = 0usize;
    let max_dist = (FAR - 256) as usize;
    while active > 0 && cur_dist < max_dist {
        let b_idx = cur_dist & (DIAL_BUCKETS - 1);
        while let Some(ci) = buckets[b_idx].pop() {
            active -= 1;
            let ci = ci as usize;
            let d = dist[ci] as usize;
            if d != cur_dist {
                continue;
            }
            let (cx, cy) = (ci % flank_span, ci / flank_span);
            let dirs = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
            for (dx, dy) in dirs {
                let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                if nx < 0 || ny < 0 || nx >= flank_span as i32 || ny >= flank_span as i32 {
                    continue;
                }
                let (nx, ny) = (nx as usize, ny as usize);
                // Sample the 2×2 fine block at (area.x + nx*2, area.y + ny*2).
                let fx = (area.x + nx * 2).min(size - 1);
                let fy = (area.y + ny * 2).min(size - 1);
                let fi = fy * size + fx;
                let fi_r = fy * size + (fx + 1).min(size - 1);
                let fi_d = (fy + 1).min(size - 1) * size + fx;
                // A 2 m cell is passable if at least one of its sub-cells is open, or (in breach mode) has a breachable wall.
                let min_wall = wall_cost[fi].min(wall_cost[fi_r]).min(wall_cost[fi_d]);
                let open = !blocked[fi] || !blocked[fi_r] || !blocked[fi_d];
                let extra_wall = if open {
                    0usize
                } else if breach && min_wall < WALL_SOLID {
                    // Scale wall_cost (15..200) into Dial's bucket step cost (8..100).
                    ((min_wall as usize) >> 1).clamp(6, DIAL_BUCKETS - 16)
                } else {
                    continue;
                };
                let world_p = center(size, fi) + Vec2::splat(0.5);
                let threat = tactical.threat_at(world_p) as usize;
                // Dual-pincer half-plane bias: penalize the opposite flank side so left & right
                // fields split packs into two distinct flanking prongs instead of one conga line.
                let side_pen = if flank_bias != 0 {
                    let rel = world_p - v_pos;
                    if rel.length_squared() > 25.0 && rel.dot(v_perp) * (flank_bias as f32) < 0.0 {
                        7usize
                    } else {
                        0usize
                    }
                } else {
                    0usize
                };
                // Base step = 4 (2 m) on land, 14 (3.5×) in coastal water; threat adds up to +85.
                let wet_cell = water[fi] && water[fi_r] && water[fi_d];
                let base_step = if wet_cell { 14usize } else { 4usize };
                let step = (base_step + (threat / if breach { 12 } else { 3 }) + side_pen + extra_wall).min(DIAL_BUCKETS - 1);
                let nd = cur_dist + step;
                if nd < max_dist {
                    let ni = ny * flank_span + nx;
                    if (nd as u16) < dist[ni] {
                        dist[ni] = nd as u16;
                        buckets[nd & (DIAL_BUCKETS - 1)].push(ni as u32);
                        active += 1;
                    }
                }
            }
        }
        cur_dist += 1;
    }
}

impl Nav {
    pub fn new(world: &World) -> Self {
        let mut nav = Self {
            size: 0,
            span: 0,
            open: false,
            blocked: Vec::new(),
            water: Vec::new(),
            has_water: false,
            wall_cost: Vec::new(),
            has_breachable: false,
            fields: Vec::with_capacity(FIELDS),
            prey: Vec::new(),
            prey_area: Window::default(),
            prey_timer: 0.0,
            flank_span: 0,
            prey_flank: Vec::new(),
            prey_flank_r: Vec::new(),
            prey_breach: Vec::new(),
            prey_cycle: 0,
            dial_buckets: (0..DIAL_BUCKETS).map(|_| Vec::new()).collect(),
            water_buckets: std::array::from_fn(|_| Vec::new()),
            tactical: TacticalGrid::default(),
            queue: Vec::new(),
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
        self.flank_span = (self.span + 1) / 2;
        let fcells = self.flank_span * self.flank_span;
        self.prey_flank = vec![FAR; fcells];
        self.prey_flank_r = vec![FAR; fcells];
        self.prey_breach = vec![FAR; fcells];
        self.prey_cycle = 0;
        // Pre-allocate Dial buckets so weighted floods never allocate during gameplay.
        let per_bucket = (fcells / 8).clamp(64, 2048);
        for b in &mut self.dial_buckets {
            b.clear();
            if b.capacity() < per_bucket {
                b.reserve(per_bucket - b.capacity());
            }
        }
        self.tactical.rebuild(Vec2::ZERO, self.span as f32);
        self.blocked.clear();
        self.blocked.extend((0..cells).map(|i| !world.walkable(center(size, i))));
        self.wall_cost.clear();
        self.wall_cost.extend(self.blocked.iter().map(|&b| if b { WALL_SOLID } else { WALL_OPEN }));
        self.mark_coastal_water(world);
        self.has_breachable = false;
        // Whole floods of a large map are only for tests and the editor
        self.queue.reserve(if large { field } else { cells });
        for c in world.colliders().chain(world.town.iter().flat_map(|t| t.grounded())) {
            self.block_cost(c, Vec2::NEG_INFINITY, Vec2::INFINITY, WALL_SOLID);
        }
        // Mark player-built structures with material-aware breach cost.
        for b in &world.built.blocks {
            if b.owner != built::MAP && !b.open {
                let cost = if b.gate { WALL_HEAVY } else if b.bullets { WALL_HEAVY } else { WALL_WOOD };
                self.block_cost(&b.aabb, Vec2::NEG_INFINITY, Vec2::INFINITY, cost);
                self.has_breachable = true;
            }
        }
        // Mark interactive doors/windows with material-aware breach cost.
        for o in &world.barriers.list {
            if let Some(c) = o.blocking_aabb() {
                let cost = opening_wall_cost(o.kind, o.state);
                self.block_cost(&c, Vec2::NEG_INFINITY, Vec2::INFINITY, cost);
                if cost < WALL_SOLID {
                    self.has_breachable = true;
                }
            }
        }
        self.floors = world.town.as_ref().map(|t| Box::new(Floors::new(t, size, &self.blocked)));
    }

    /// Marks coastal/shallow swimmable water cells (`depth < 12 m` or `< 40 m` from dry shore) as
    /// traversable at `WATER_STEP_COST` (3.5× land cost) while keeping open deep oceans blocked.
    fn mark_coastal_water(&mut self, world: &World) {
        let size = self.size;
        let cells = size * size;
        self.water.clear();
        self.water.resize(cells, false);
        self.has_water = false;

        let mut deep_water = Vec::new();
        let mut has_deep = false;
        for i in 0..cells {
            if !self.blocked[i] {
                continue;
            }
            let Some(sample) = world.water_sample(center(size, i)) else { continue };
            if !sample.swimmable {
                continue;
            }
            if sample.depth < COASTAL_MAX_DEPTH {
                self.blocked[i] = false;
                self.water[i] = true;
                self.wall_cost[i] = WALL_OPEN;
                self.has_water = true;
            } else {
                if !has_deep {
                    deep_water.resize(cells, false);
                    has_deep = true;
                }
                deep_water[i] = true;
            }
        }
        if !has_deep {
            return;
        }
        // Bounded multi-source BFS from dry shore cells into water up to COASTAL_MAX_SHORE_DIST (40 m).
        let mut shore_dist = vec![u8::MAX; cells];
        self.queue.clear();
        for y in 0..size {
            for x in 0..size {
                let i = y * size + x;
                // Dry shoreline cell: walkable and not water, adjacent to any water cell.
                if self.blocked[i] || self.water[i] {
                    continue;
                }
                let near_water = (x > 0 && (self.water[i - 1] || deep_water[i - 1]))
                    || (x + 1 < size && (self.water[i + 1] || deep_water[i + 1]))
                    || (y > 0 && (self.water[i - size] || deep_water[i - size]))
                    || (y + 1 < size && (self.water[i + size] || deep_water[i + size]));
                if near_water {
                    shore_dist[i] = 0;
                    self.queue.push((x as u32) | ((y as u32) << 16));
                }
            }
        }
        let mut head = 0usize;
        while head < self.queue.len() {
            let packed = self.queue[head];
            head += 1;
            let x = (packed & 0xFFFF) as usize;
            let y = (packed >> 16) as usize;
            let i = y * size + x;
            let d = shore_dist[i];
            if d + 1 >= COASTAL_MAX_SHORE_DIST {
                continue;
            }
            let nd = d + 1;
            let mut visit = |nx: usize, ny: usize, n: usize| {
                if shore_dist[n] != u8::MAX || !(self.water[n] || deep_water[n]) {
                    return;
                }
                shore_dist[n] = nd;
                if deep_water[n] {
                    self.blocked[n] = false;
                    self.water[n] = true;
                    self.wall_cost[n] = WALL_OPEN;
                    self.has_water = true;
                }
                self.queue.push((nx as u32) | ((ny as u32) << 16));
            };
            if x > 0 {
                visit(x - 1, y, i - 1);
            }
            if x + 1 < size {
                visit(x + 1, y, i + 1);
            }
            if y > 0 {
                visit(x, y - 1, i - size);
            }
            if y + 1 < size {
                visit(x, y + 1, i + size);
            }
        }
    }

    /// Cells whose center lies between `a` and `b` on one axis.
    fn range(&self, a: f32, b: f32) -> std::ops::Range<usize> {
        let half = self.size as f32 * 0.5;
        let first = (a + half - 0.5).ceil().max(0.0) as usize;
        let last = (b + half - 0.5).floor();
        first..if last < 0.0 { 0 } else { (last as usize + 1).min(self.size) }
    }

    /// Blocks the cells that `c` covers, without leaving the box from `lo` to `hi`, setting `wall_cost`.
    fn block_cost(&mut self, c: &wiel_engine::math::Aabb, lo: Vec2, hi: Vec2, cost: u8) {
        let lo = (Vec2::new(c.min.x, c.min.z) - CLEARANCE).max(lo);
        let hi = (Vec2::new(c.max.x, c.max.z) + CLEARANCE).min(hi);
        for y in self.range(lo.y, hi.y) {
            for x in self.range(lo.x, hi.x) {
                let i = y * self.size + x;
                self.blocked[i] = true;
                self.water[i] = false;
                // Keep the lowest breach cost if a breakable door/structure overlaps a wall margin.
                if self.wall_cost[i] == WALL_OPEN || cost < self.wall_cost[i] {
                    self.wall_cost[i] = cost;
                }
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
                let c = center(self.size, i);
                let dry = world.walkable(c);
                let wet = !dry
                    && world
                        .water_sample(c)
                        .is_some_and(|w| w.swimmable && w.depth < COASTAL_MAX_DEPTH);
                self.blocked[i] = !(dry || wet);
                self.water[i] = wet;
                if wet {
                    self.has_water = true;
                }
                self.wall_cost[i] = if self.blocked[i] { WALL_SOLID } else { WALL_OPEN };
            }
        }
        for c in world.colliders().chain(world.town.iter().flat_map(|t| t.grounded())).filter(|c| c.max.x > lo.x - 1.0 && c.min.x < hi.x + 1.0 && c.max.z > lo.y - 1.0 && c.min.z < hi.y + 1.0) {
            self.block_cost(c, lo, hi, WALL_SOLID);
        }
        for b in &world.built.blocks {
            if b.owner != built::MAP && !b.open && b.aabb.max.x > lo.x - 1.0 && b.aabb.min.x < hi.x + 1.0 && b.aabb.max.z > lo.y - 1.0 && b.aabb.min.z < hi.y + 1.0 {
                let cost = if b.gate || b.bullets { WALL_HEAVY } else { WALL_WOOD };
                self.block_cost(&b.aabb, lo, hi, cost);
                self.has_breachable = true;
            }
        }
        for o in &world.barriers.list {
            if let Some(c) = o.blocking_aabb() {
                let cost = opening_wall_cost(o.kind, o.state);
                self.block_cost(&c, lo, hi, cost);
                if cost < WALL_SOLID {
                    self.has_breachable = true;
                }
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
                    self.water[i] = false;
                    self.wall_cost[i] = WALL_SOLID;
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

    /// Material breach cost at `p` (`0` = open, `1..254` = breachable, `255` = indestructible).
    #[inline]
    pub fn wall_cost_at(&self, p: Vec2) -> u8 {
        self.wall_cost[cell(self.size, p)]
    }

    #[inline]
    pub fn has_breachable(&self) -> bool {
        self.has_breachable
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

    /// Dry-land walking distances from the whole map to `goal` (used by editor reachability/bridge checks).
    fn reach(&mut self, goal: Vec2) -> Vec<u16> {
        let size = self.size;
        let mut dist = vec![FAR; size * size];
        let area = Window { x: 0, y: 0, span: size };
        if self.has_water {
            let dry_blocked: Vec<bool> = self.blocked.iter().zip(&self.water).map(|(&b, &w)| b || w).collect();
            let seed = Self::around(size, goal).filter(|&c| !dry_blocked[c]).min_by(|&a, &b| center(size, a).distance(goal).total_cmp(&center(size, b).distance(goal)));
            flood(size, &dry_blocked, area, seed.into_iter(), &mut dist, &mut self.queue);
        } else {
            let seed = Self::around(size, goal).filter(|&c| !self.blocked[c]).min_by(|&a, &b| center(size, a).distance(goal).total_cmp(&center(size, b).distance(goal)));
            flood(size, &self.blocked, area, seed.into_iter(), &mut dist, &mut self.queue);
        }
        dist
    }

    pub fn is_blocked(&self, p: Vec2) -> bool {
        self.blocked[cell(self.size, p)]
    }

    /// Whether `p` is a swimmable coastal water cell in the navigation grid.
    #[inline]
    pub fn is_water(&self, p: Vec2) -> bool {
        self.water.get(cell(self.size, p)).copied().unwrap_or(false)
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
            if self.blocked[i] || (self.has_water && self.water[i]) {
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
                if self.has_water {
                    flood_water(self.size, &self.blocked, &self.water, area, std::iter::once(target), &mut f.dist, &mut self.water_buckets);
                } else {
                    flood(self.size, &self.blocked, area, std::iter::once(target), &mut f.dist, &mut self.queue);
                }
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
        self.tactical.step(dt);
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
                self.prey_flank.fill(FAR);
                self.prey_flank_r.fill(FAR);
                self.prey_breach.fill(FAR);
                return;
            };
            self.tactical.recenter(first);
            self.prey_area = self.window(cell(size, first));
            // Collect up to 16 prey seeds on the stack (zero heap allocations).
            let mut seed_buf = [0usize; 16];
            seed_buf[0] = cell(size, first);
            let mut n_seeds = 1usize;
            for p in prey {
                if n_seeds < seed_buf.len() {
                    seed_buf[n_seeds] = cell(size, p);
                    n_seeds += 1;
                }
            }
            let seeds = &seed_buf[..n_seeds];
            // Alternate left-flank, right-flank, and breach floods so only one weighted flood runs per cycle.
            self.prey_cycle = self.prey_cycle.wrapping_add(1);
            let phase = if self.has_breachable { self.prey_cycle % 3 } else { self.prey_cycle % 2 };
            let (out_weighted, breach, bias) = if phase == 1 {
                (&mut self.prey_flank, false, -1i8)
            } else if phase == 0 {
                (&mut self.prey_flank_r, false, 1i8)
            } else {
                (&mut self.prey_breach, true, 0i8)
            };
            // On large maps (span >= 128, e.g. BIG CITY 288x288), run base flood and weighted flank/breach
            // flood in parallel over disjoint output buffers (bit-for-bit identical to sequential).
            let blocked = &self.blocked;
            let water = &self.water;
            let has_water = self.has_water;
            let wall_cost = &self.wall_cost;
            let tactical = &self.tactical;
            let prey_area = self.prey_area;
            let flank_span = self.flank_span;
            let prey_out = &mut self.prey;
            let queue = &mut self.queue;
            let water_buckets = &mut self.water_buckets;
            let dial_buckets = &mut self.dial_buckets;
            if self.span >= 128 {
                std::thread::scope(|s| {
                    s.spawn(|| {
                        flood_weighted(
                            size,
                            blocked,
                            water,
                            wall_cost,
                            tactical,
                            prey_area,
                            flank_span,
                            seeds,
                            out_weighted,
                            dial_buckets,
                            breach,
                            bias,
                        );
                    });
                    if has_water {
                        flood_water(size, blocked, water, prey_area, seeds.iter().copied(), prey_out, water_buckets);
                    } else {
                        flood(size, blocked, prey_area, seeds.iter().copied(), prey_out, queue);
                    }
                });
            } else {
                if has_water {
                    flood_water(size, blocked, water, prey_area, seeds.iter().copied(), prey_out, water_buckets);
                } else {
                    flood(size, blocked, prey_area, seeds.iter().copied(), prey_out, queue);
                }
                flood_weighted(size, blocked, water, wall_cost, tactical, prey_area, flank_span, seeds, out_weighted, dial_buckets, breach, bias);
            }
        }
    }

    /// Refreshes tactical sight cones using `Nav`'s 2D wall occlusion so cover blocks sight heat.
    pub fn refresh_sight(&mut self, viewers: &[crate::game::tactics_grid::Viewer]) {
        let size = self.size;
        let blocked = &self.blocked;
        self.tactical.refresh_sight_occluded(viewers, |p| size > 0 && blocked[cell(size, p)]);
    }

    /// Direction downhill in a 2 m half-resolution weighted field with obstacle & corner-cutting guards.
    fn descend_coarse(&self, dist: &[u16], p: Vec2, allow_breach: bool) -> Option<(Vec2, u8)> {
        let i = cell(self.size, p);
        let l = self.prey_area.local(self.size, i)?;
        let cx = ((l % self.prey_area.span) >> 1).min(self.flank_span.saturating_sub(1));
        let cy = ((l / self.prey_area.span) >> 1).min(self.flank_span.saturating_sub(1));
        let here = dist[cy * self.flank_span + cx];
        if here == FAR && !allow_breach {
            return None;
        }
        let coarse_open = |qx: usize, qy: usize| -> bool {
            let fx = (self.prey_area.x + qx * 2).min(self.size - 1);
            let fy = (self.prey_area.y + qy * 2).min(self.size - 1);
            let fi = fy * self.size + fx;
            let fi_r = fy * self.size + (fx + 1).min(self.size - 1);
            let fi_d = (fy + 1).min(self.size - 1) * self.size + fx;
            !self.blocked[fi] || !self.blocked[fi_r] || !self.blocked[fi_d]
        };
        let mut best = (here, None::<(usize, usize, u8)>);
        for dy in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                if nx < 0 || ny < 0 || nx >= self.flank_span as i32 || ny >= self.flank_span as i32 {
                    continue;
                }
                let (nx, ny) = (nx as usize, ny as usize);
                if !allow_breach {
                    if !coarse_open(nx, ny) {
                        continue;
                    }
                    if dx != 0 && dy != 0 && (!coarse_open(nx, cy) || !coarse_open(cx, ny)) {
                        continue;
                    }
                }
                let d = dist[ny * self.flank_span + nx];
                if d < best.0 {
                    let fx = (self.prey_area.x + nx * 2).min(self.size - 1);
                    let fy = (self.prey_area.y + ny * 2).min(self.size - 1);
                    let w = self.wall_cost[fy * self.size + fx];
                    best = (d, Some((nx, ny, w)));
                }
            }
        }
        best.1.map(|(nx, ny, w)| {
            let fx = (self.prey_area.x + nx * 2).min(self.size - 1);
            let fy = (self.prey_area.y + ny * 2).min(self.size - 1);
            let target = center(self.size, fy * self.size + fx) + Vec2::splat(0.5);
            ((target - p).normalize_or_zero(), w)
        })
    }

    /// Threat-aware hunting direction: only takes the straight-line `clear()` bypass when the
    /// tactical threat along `[from, goal]` is below `courage`; otherwise follows `prey_flank`.
    pub fn hunt_flank(&mut self, from: Vec2, goal: Vec2, courage: u8) -> Vec2 {
        self.hunt_flank_side(from, goal, courage, -1)
    }

    /// Dual-pincer threat-aware hunting direction (`side < 0`: left field, `side > 0`: right field).
    pub fn hunt_flank_side(&mut self, from: Vec2, goal: Vec2, courage: u8, side: i8) -> Vec2 {
        let direct = (goal - from).normalize_or_zero();
        if self.clear(from, goal) && self.tactical.line_threat(from, goal) < courage {
            return direct;
        }
        let primary = if side > 0 { &self.prey_flank_r } else { &self.prey_flank };
        if let Some((way, _)) = self.descend_coarse(primary, from, false) {
            if way.length_squared() > 0.01 {
                return way;
            }
        }
        // Fallback to the opposite flank field if the preferred side has not rebuilt yet.
        let fallback = if side > 0 { &self.prey_flank } else { &self.prey_flank_r };
        if let Some((way, _)) = self.descend_coarse(fallback, from, false) {
            if way.length_squared() > 0.01 {
                return way;
            }
        }
        self.hunt(from, goal)
    }

    /// Breach-aware hunting direction: returns `(dir, needs_heavy)` where `needs_heavy` is true
    /// when the best breach path goes through a wall tougher than `breach_power`.
    pub fn hunt_breach(&mut self, from: Vec2, goal: Vec2, breach_power: u8) -> (Vec2, bool) {
        if self.has_breachable {
            if let Some((way, wcost)) = self.descend_coarse(&self.prey_breach, from, true) {
                if way.length_squared() > 0.01 {
                    let needs_heavy = wcost > WALL_OPEN && wcost < WALL_SOLID && wcost > breach_power;
                    return (way, needs_heavy);
                }
            }
        }
        (self.hunt_flank(from, goal, 70), false)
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

    #[test]
    fn flank_field_routes_around_killzone() {
        let mut nav = Nav::new(&World::generate(MapId::EarthOutpost));
        nav.blocked.fill(false);
        nav.wall_cost.fill(WALL_OPEN);
        let goal = Vec2::new(0.0, 18.0);
        let start = Vec2::new(0.0, -14.0);
        // Stamp heavy gunfire + death heat straight down x = 0 between start and goal.
        nav.tactical.stamp_fire(Vec2::new(0.0, -8.0), Vec2::new(0.0, 12.0), 220);
        nav.tactical.stamp_death(Vec2::new(0.0, 2.0), 180);
        nav.prey_timer = 0.0;
        nav.update_prey(0.0, std::iter::once(Vec3::new(goal.x, 0.0, goal.y)));
        let way = nav.hunt_flank(start, goal, 40);
        // Should deflect laterally off the dead-straight +Y killzone.
        assert!(way.x.abs() > 0.15, "expected lateral flank around killzone, got {way:?}");
    }

    #[test]
    fn breach_field_picks_weak_wall_when_blocked() {
        let mut nav = Nav::new(&World::generate(MapId::EarthOutpost));
        nav.blocked.fill(false);
        nav.wall_cost.fill(WALL_OPEN);
        // Seal x = 0 completely with concrete (WALL_HEAVY), except a wooden section around y = 0 (WALL_WOOD).
        for y in 0..nav.size {
            let i = y * nav.size + nav.size / 2;
            nav.blocked[i] = true;
            let wy = y as f32 - nav.size as f32 * 0.5;
            nav.wall_cost[i] = if wy.abs() < 4.0 { WALL_WOOD } else { WALL_HEAVY };
        }
        nav.has_breachable = true;
        let goal = Vec2::new(10.0, 0.0);
        let start = Vec2::new(-10.0, 8.0);
        // Run two update_prey ticks so both prey_flank and prey_breach rebuild.
        nav.prey_timer = 0.0;
        nav.update_prey(0.0, std::iter::once(Vec3::new(goal.x, 0.0, goal.y)));
        nav.prey_timer = 0.0;
        nav.update_prey(0.0, std::iter::once(Vec3::new(goal.x, 0.0, goal.y)));
        let (way, needs_heavy) = nav.hunt_breach(start, goal, WALL_WOOD);
        assert!(way.length() > 0.5, "expected breach path direction");
        assert!(!needs_heavy, "wooden section should be breachable by WALL_WOOD power");
    }

    #[test]
    fn coastal_water_is_traversable_and_deep_ocean_is_excluded() {
        crate::game::models::set_ground_profile(crate::game::models::GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let nav = Nav::new(&world);
        // Right off the carrier deck edge (-X < -24.0, depth 17 m) is within < 40 m of dry deck: traversable coastal water!
        let coastal = Vec2::new(-32.0, 40.0);
        assert!(nav.is_water(coastal) && !nav.is_blocked(coastal), "expected coastal water near carrier deck to be traversable");
        // Far out in open ocean (> 45 m from carrier/islets, depth 17 m >= 12 m): must remain blocked so open ocean never floods!
        let deep_ocean = Vec2::new(-90.0, 40.0);
        assert!(nav.is_blocked(deep_ocean) && !nav.is_water(deep_ocean), "expected deep open ocean > 40 m from shore to stay blocked");
    }

    #[test]
    fn weighted_water_nav_prefers_short_land_bridge_over_swimming() {
        let mut nav = Nav::new(&World::generate(MapId::EarthOutpost));
        nav.blocked.fill(false);
        nav.water.fill(false);
        nav.has_water = true;
        // A 10 m wide river along x in [-5, 5], with a dry bridge at y = 8..10.
        // Straight swim across = 10 m * 3.5 = 35 land-equivalent; detour via bridge at y = 9 is ~18 m land!
        for y in 0..nav.size {
            let wy = y as f32 - nav.size as f32 * 0.5 + 0.5;
            if (8.0..=10.5).contains(&wy) {
                continue;
            }
            for x in 0..nav.size {
                let wx = x as f32 - nav.size as f32 * 0.5 + 0.5;
                if (-5.0..=5.0).contains(&wx) {
                    nav.water[y * nav.size + x] = true;
                }
            }
        }
        let start = Vec2::new(-8.0, 0.0);
        let goal = Vec2::new(8.0, 0.0);
        let dir = nav.steer(start, goal);
        // Should steer northward (+Y) toward the dry bridge instead of swimming straight east (+X).
        assert!(dir.y > 0.3, "expected detour toward dry bridge (+Y), got {dir:?}");
    }

    /// Cost of a window of BIG CITY, with a wall every 12 m: runs along with `crowd_cost`.
    #[test]
    #[ignore]
    fn crowd_cost_of_a_field() {
        let blocked: Vec<bool> = (0..SPAN * SPAN).map(|i| i % 12 == 0 && i / SPAN % 24 > 2).collect();
        let (mut dist, mut queue) = (vec![FAR; SPAN * SPAN], Vec::with_capacity(SPAN * SPAN));
        let area = Window { x: 0, y: 0, span: SPAN };
        let t = std::time::Instant::now();
        for k in 0..200 {
            flood(SPAN, &blocked, area, std::iter::once((SPAN / 2) * SPAN + SPAN / 2 + 1 + k % 5), &mut dist, &mut queue);
        }
        println!("field of {SPAN} x {SPAN}: {:.3} ms, {} cells reached", t.elapsed().as_secs_f64() * 5.0, dist.iter().filter(|&&d| d != FAR).count());
    }
}
