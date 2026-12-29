//! Traffic of BIG CITY. Cars appear on the streets around the player and go from crossing to
//! crossing on the right-hand lane. They obey the lights, keep their distance, brake for people and
//! go around what stands in their way. Everything is in memory that is reserved once.

use glam::{Mat4, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::game::crowd::{dress, empty_handed};
use crate::game::ids::MeshId;
use crate::game::models::bigcity::{block_at, sides, BLOCK, BLOCKS, HIGHWAY};
use crate::game::models::chassis::{self, Motion};
use crate::game::models::viaduct::{self, Line};
use crate::game::models::terrain_height;
use crate::game::soldier::{submit_passerby, Look, SoldierPose};
use crate::game::vehicles::streets::{neighbours, point, road_half, width, Node, RAMP};
use crate::game::vehicles::{Parked, VehicleKind};
use crate::game::world::hull::{Hull, Owner};
use crate::game::models::traffic::LIGHT_BAR;
use crate::game::world::{draw_siren, Siren, SirenKind, Spot, World};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

/// Cars at once, and how far from the player they appear and leave.
pub const CARS: usize = 96;
const NEAR: f32 = 62.0;
const FAR: f32 = 135.0;
/// Nobody appears closer than this in front of the camera.
pub const IN_SIGHT: f32 = 108.0;
const LEAVE: f32 = 160.0;
const CRUISE: f32 = 10.0;
/// Seconds of green of each way into a crossing, and until the next one starts.
const GREEN: f32 = 6.0;
const SHARE: f32 = 8.0;
/// From the edge of a crossing to where cars stop, behind the crosswalk.
const LINE: f32 = 6.4;
/// Steady brakes, and pull of the engine.
const BRAKES: f32 = 5.0;
const PULL: f32 = 3.4;

/// What drives around, and how many of each in a hundred.
const FLEET: [(MeshId, f32, u32); 15] = [
    (MeshId::Saloon, 1.10, 14),
    (MeshId::Hatchback, 1.10, 8),
    (MeshId::Suv, 1.10, 7),
    (MeshId::PanelVan, 1.10, 4),
    (MeshId::Cab, 1.10, 14),
    (MeshId::Pickup, 1.10, 11),
    (MeshId::PatrolCar, 1.10, 8),
    (MeshId::BoxTruck, 1.05, 9),
    (MeshId::Bus, 1.0, 6),
    (MeshId::SchoolBus, 1.0, 5),
    (MeshId::Ambulance, 1.10, 5),
    (MeshId::FireTruck, 1.0, 2),
    (MeshId::CargoTruck, 1.05, 1),
    (MeshId::Motorcycle, 1.0, 3),
    (MeshId::MotorcycleBlack, 1.0, 3),
];
/// Seconds without moving after which it is not the light: it takes two whole turns of them.
const JAM: f32 = 60.0;
/// Speed over the others of whoever goes with its siren on.
const HURRY: f32 = 4.0;
/// How much faster everybody goes on the highways, up on their viaducts.
const FAST: f32 = 9.0;
/// Meters past the border of the city where whoever leaves it by a highway is gone.
const AWAY: f32 = 150.0;
/// Crossing from which those who go down to the beach keep to one lane.
const ONE_LANE: usize = 22;
/// Speed on the ramp to the beach.
const DOWNHILL: f32 = 8.0;

/// Where the lane is, from the middle of the street.
pub fn lane(half: f32) -> f32 {
    if half > 12.0 { 6.6 } else if half > 8.0 { 4.4 } else { 2.7 }
}

fn right_of(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// The highway between two crossings, for whoever is up there.
fn highway(a: Node, b: Node) -> Line {
    if a.0 == b.0 { Line::Beach } else { Line::Country }
}

/// Up or down the ramp to the beach.
fn on_ramp(a: Node, b: Node) -> bool {
    (a, b) == RAMP || (b, a) == RAMP
}

/// Streets that share the lights of a crossing, and the turn of the one that comes from `from`. The
/// ramp of the highway has one too.
fn turns(from: Node, to: Node) -> (usize, usize) {
    let streets = neighbours(to).count();
    let k = if on_ramp(from, to) { streets } else { neighbours(to).position(|n| n == from).unwrap_or(0) };
    ((streets + (to == RAMP.1) as usize).max(1), k)
}

/// Seconds of green left for whoever comes to `to` from `from`; 0 with the light in red.
pub fn green(time: f32, from: Node, to: Node) -> f32 {
    let (ways, k) = turns(from, to);
    let t = (time + (to.0 * 7 + to.1 * 13) as f32 * 2.3).rem_euclid(ways as f32 * SHARE);
    let mine = t - k as f32 * SHARE;
    if (0.0..GREEN).contains(&mine) { GREEN - mine } else { 0.0 }
}

/// Seconds until the cars that come to `to` from `from` have a green light; 0 while they have it.
pub fn until_green(time: f32, from: Node, to: Node) -> f32 {
    if green(time, from, to) > 0.0 {
        return 0.0;
    }
    let (ways, k) = turns(from, to);
    let (ways, k) = (ways as f32, k as f32);
    let t = time + (to.0 * 7 + to.1 * 13) as f32 * 2.3;
    (k * SHARE - t).rem_euclid(ways * SHARE)
}

/// Curve through a crossing.
#[derive(Copy, Clone, Debug)]
struct Bend {
    p: [Vec2; 3],
    t: f32,
}

impl Bend {
    fn at(&self, t: f32) -> Vec2 {
        let u = 1.0 - t;
        self.p[0] * u * u + self.p[1] * 2.0 * u * t + self.p[2] * t * t
    }

    fn slope(&self, t: f32) -> Vec2 {
        (self.p[1] - self.p[0]) * 2.0 * (1.0 - t) + (self.p[2] - self.p[1]) * 2.0 * t
    }
}

#[derive(Clone, Debug)]
pub struct Car {
    /// Stays the same while the car exists.
    id: u32,
    mesh: MeshId,
    scale: f32,
    tint: [f32; 4],
    /// Half width, tail and nose.
    body: (f32, f32, f32),
    top: f32,
    from: Node,
    to: Node,
    next: Node,
    /// Meters from the crossing it left, while it is between two.
    s: f32,
    bend: Option<Bend>,
    pub speed: f32,
    /// How far to the left of its lane it goes, and wants to go.
    shift: f32,
    aside: f32,
    pub pos: Vec2,
    pub yaw: f32,
    /// Height of the road under it, and how much it leans with the slope.
    y: f32,
    pitch: f32,
    /// Up on a highway: there are no lights nor crossings until its ramp gets to the ground.
    high: bool,
    braking: bool,
    motion: Motion,
    /// With its lights and siren on.
    duty: bool,
    /// Who rides it, when it is a motorcycle.
    rider: Look,
    /// Seconds behind something that does not move, and seconds that it stays stopped after a crash.
    waiting: f32,
    /// Stopped for a light, or behind somebody who is.
    queued: bool,
    /// Seconds at the line of a light that is green.
    /// Seconds without moving, for whatever reason.
    idle: f32,
    held: f32,
    hurt: f32,
    /// Pushed off its way by a crash.
    slip: Vec2,
}

impl Car {
    fn dir(&self) -> Vec2 {
        (point(self.to) - point(self.from)) / BLOCK
    }

    /// Where it has to stop for the light.
    fn line(&self) -> f32 {
        BLOCK - road_half(self.to, self.from, self.to) - LINE
    }

    /// Too fast to stop before the crossing, braking all it can.
    fn cannot_stop(&self) -> bool {
        self.speed > 2.0 && self.line() - self.s - self.body.2 < self.speed * self.speed / (2.0 * BRAKES)
    }

    fn on_lane(&self, s: f32, shift: f32) -> Vec2 {
        let d = self.dir();
        point(self.from) + d * s + right_of(d) * (self.lane(self.from, self.to) - shift)
    }

    /// Where its lane is on the way between two crossings.
    fn lane(&self, a: Node, b: Node) -> f32 {
        if self.high && a == self.from || on_ramp(a, b) { self.slot() } else { lane(width(a, b)) }
    }

    /// Its lane on a highway: the long ones, on the slow one. On the way down to the beach everybody
    /// gets on that one, because the ramp ends in a street with a single lane.
    fn slot(&self) -> f32 {
        let down = self.from.0 == self.to.0 && self.to.1 > self.from.1 && self.from.1 >= ONE_LANE;
        viaduct::LANES[if self.is_long() || down { 0 } else { (self.id % 2) as usize }]
    }

    /// On a highway, with no crossing ahead to stop at.
    fn flows(&self) -> bool {
        self.high && !(self.from, self.to).eq(&RAMP)
    }

    /// The road under it.
    fn settle(&mut self) {
        let at = |s: f32| {
            let p = self.pos + Vec2::new(self.yaw.sin(), self.yaw.cos()) * s;
            let up = if self.high || on_ramp(self.from, self.to) || on_ramp(self.to, self.next) { viaduct::at(p, self.y, 2.5) } else { None };
            up.map_or_else(|| terrain_height(p.x, p.y), |on| on.y)
        };
        let (tail, nose) = (at(self.body.1 * 0.6), at(self.body.2 * 0.6));
        let y = at(0.0);
        self.pitch = if self.high || (tail - nose).abs() > 0.2 { (tail - nose).atan2((self.body.2 - self.body.1) * 0.6) } else { 0.0 };
        self.y = y;
    }

    fn turn(&self) -> glam::Quat {
        glam::Quat::from_euler(glam::EulerRot::YXZ, self.yaw, self.pitch, 0.0)
    }

    fn at(&self) -> Vec3 {
        Vec3::new(self.pos.x, self.y, self.pos.y)
    }

    /// Point `far` meters ahead on its way.
    fn ahead(&self, far: f32, end: f32, through: &Option<Bend>) -> Vec2 {
        match self.bend {
            None => {
                let ease = (far / 9.0).min(1.0);
                let over = self.s + far - end;
                let shift = self.shift + (self.aside - self.shift) * ease;
                if over <= 0.0 || self.flows() { self.on_lane(self.s + far, shift) } else { through.map_or_else(|| self.on_lane(end, shift), |b| along(&b, over)) }
            }
            Some(b) => along(&b, far),
        }
    }

    /// Where the street after the crossing starts, past the crosswalk.
    fn entry(&self) -> Vec2 {
        let d = (point(self.next) - point(self.to)) / BLOCK;
        let across = if on_ramp(self.to, self.next) { self.slot() } else { lane(width(self.to, self.next)) };
        point(self.to) + d * self.entry_s() + right_of(d) * across
    }

    fn entry_s(&self) -> f32 {
        road_half(self.to, self.to, self.next) + 1.5
    }

    fn way_through(&self) -> Option<Bend> {
        if self.next == self.from {
            return None;
        }
        let (a, c) = (self.on_lane(self.line(), self.shift), self.entry());
        let (d, e) = (self.dir(), (point(self.next) - point(self.to)) / BLOCK);
        // Where both lanes meet
        let corner = if d.dot(e) > 0.5 { (a + c) * 0.5 } else { a + d * (c - a).dot(d) };
        Some(Bend { p: [a, corner, c], t: 0.0 })
    }

    fn turning(&self) -> bool {
        let e = (point(self.next) - point(self.to)) / BLOCK;
        self.dir().dot(e) < 0.5
    }

    fn velocity(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos()) * self.speed
    }

    pub fn parked(&self) -> Parked {
        Parked { mesh: self.mesh, pos: self.at(), yaw: self.yaw, scale: self.scale, tint: self.tint, spot: Spot::Traffic }
    }

    /// Too long for a tight corner.
    fn is_long(&self) -> bool {
        self.body.2 > 4.0
    }

    /// Light bar of the ones that have one.
    fn siren(&self) -> Option<Siren> {
        let (at, kind) = match self.mesh {
            MeshId::PatrolCar => (LIGHT_BAR, SirenKind::Police),
            MeshId::Ambulance => (Vec3::new(0.0, 2.86, 2.0), SirenKind::Ambulance),
            MeshId::FireTruck => (Vec3::new(0.0, 3.10, 4.5), SirenKind::Ambulance),
            _ => return None,
        };
        let rot = self.turn();
        let base = self.at();
        Some(Siren { pos: base + rot * at * self.scale, rot, kind, phase: (self.id as f32 * 0.37).fract() })
    }

    pub fn is_motorcycle(&self) -> bool {
        VehicleKind::of(self.mesh) == Some(VehicleKind::Motorcycle)
    }
}

/// In front of the camera and close enough to notice who comes and goes.
fn seen(p: Vec2, focus: Vec2, look: Vec2) -> bool {
    let away = p.distance(focus);
    away < IN_SIGHT && (p - focus).dot(look) > 0.35 * away
}

/// Point `far` meters after `b.t`, straight on once the curve ends.
fn along(b: &Bend, far: f32) -> Vec2 {
    let (mut t, mut left) = (b.t, far);
    while left > 0.0 {
        let step = left.min(1.5);
        let dt = step / b.slope(t).length().max(1.0);
        if t + dt >= 1.0 {
            return b.p[2] + (b.p[2] - b.p[1]).normalize_or_zero() * left;
        }
        t += dt;
        left -= step;
    }
    b.at(t)
}

pub struct Traffic {
    pub cars: Vec<Car>,
    rng: StdRng,
    pub time: f32,
    last_dt: f32,
    pub on: bool,
    /// Cars wanted; the sandbox changes it.
    pub wanted: usize,
    fresh: bool,
    count: u32,
    /// What is around the car that decides, to look at less.
    close: Vec<Hull>,
    folk: Vec<Vec2>,
}

impl Default for Traffic {
    fn default() -> Self {
        Self { cars: Vec::with_capacity(CARS * 2), rng: StdRng::seed_from_u64(0x7AF1C), time: 0.0, last_dt: 0.0, on: false, wanted: CARS, fresh: true, count: 0, close: Vec::with_capacity(32), folk: Vec::with_capacity(64) }
    }
}

impl Traffic {
    /// Empties the streets; `on` says whether the map has traffic.
    pub fn reset(&mut self, on: bool) {
        self.cars.clear();
        (self.on, self.fresh, self.time) = (on, true, 0.0);
        self.rng = StdRng::seed_from_u64(0x7AF1C);
    }

    /// Next crossing after `to`. Long vehicles look for avenues and stay away from tight right turns.
    #[cfg(test)]
    pub(super) fn reseed(&mut self, seed: u64) {
        self.rng = StdRng::seed_from_u64(seed);
    }

    fn choose(rng: &mut StdRng, from: Node, to: Node, long: bool) -> Node {
        // Up to the highway: the seafront ends there
        if to == RAMP.1 && from != RAMP.0 {
            return RAMP.0;
        }
        // Streets that end at the border of the city are the last choice
        let goes_on = |n: &Node| *n != from && (neighbours(*n).count() > 1 || *n == RAMP.1);
        if long {
            let d = (point(to) - point(from)) / BLOCK;
            let worth = |n: &Node| {
                let e = (point(*n) - point(to)) / BLOCK;
                let turn = right_of(d).dot(e);
                (if width(to, *n) > 8.0 { 3.0 } else { 0.0 }) + if turn > 0.5 { 0.0 } else if turn < -0.5 { 1.0 } else { 2.5 }
            };
            let best = neighbours(to).filter(goes_on).map(|n| (worth(&n) + rng.gen_range(0.0..1.6f32), n)).max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, n)) = best {
                return n;
            }
        }
        // Straight on more often than not
        let straight = (2 * to.0 as i32 - from.0 as i32, 2 * to.1 as i32 - from.1 as i32);
        let on = neighbours(to).find(|n| (n.0 as i32, n.1 as i32) == straight);
        if let Some(n) = on.filter(|n| goes_on(n) && rng.gen_bool(0.55)) {
            return n;
        }
        let count = neighbours(to).filter(goes_on).count();
        if count == 0 {
            return neighbours(to).find(|&n| n != from).unwrap_or(from);
        }
        let k = rng.gen_range(0..count);
        neighbours(to).filter(goes_on).nth(k).unwrap_or(from)
    }

    /// Whether a highway goes by a crossing.
    fn by_highway(n: Node) -> bool {
        n.0 == HIGHWAY.0 as usize && n.1 <= RAMP.0.1 || n.1 == HIGHWAY.1 as usize
    }

    /// Stretch of highway that starts at a crossing.
    fn ways_up(n: Node) -> Option<(Node, Node)> {
        if n.1 == HIGHWAY.1 as usize {
            Some(if n.0 < BLOCKS as usize { (n, (n.0 + 1, n.1)) } else { ((n.0 - 1, n.1), n) })
        } else if n.0 == HIGHWAY.0 as usize {
            Some(if n.1 < RAMP.0.1 { (n, (n.0, n.1 + 1)) } else { ((n.0, n.1 - 1), n) })
        } else {
            None
        }
    }

    /// The crossing after `to` for whoever stays on a highway. At the border of the city, `to` again.
    fn onward(from: Node, to: Node) -> Node {
        let on = |a: usize, b: usize| (2 * b as i32 - a as i32).clamp(0, BLOCKS) as usize;
        if to == RAMP.1 { (to.0 - 1, to.1) } else { (on(from.0, to.0), on(from.1, to.1)) }
    }

    fn appear(&mut self, focus: Vec2, look: Vec2, world: &World) {
        let near = if self.fresh { 14.0 } else { NEAR };
        let r = &mut self.rng;
        let at = focus + Vec2::from_angle(r.gen_range(0.0..std::f32::consts::TAU)) * r.gen_range(near..FAR);
        let half = crate::game::models::bigcity::HALF;
        let line = |v: f32| ((v + half) / BLOCK).round().clamp(0.0, crate::game::models::bigcity::BLOCKS as f32) as usize;
        let from = (line(at.x), line(at.y));
        let count = neighbours(from).count();
        if count == 0 {
            return;
        }
        let to = neighbours(from).nth(r.gen_range(0..count)).unwrap_or(from);
        // Something that is not already all over the place
        let mut roll = r.gen_range(0..FLEET.iter().map(|f| f.2).sum::<u32>());
        // The rare ones too: there is always one of each around
        let missing = FLEET.iter().find(|f| self.cars.len() * 2 > self.wanted && self.cars.iter().all(|c| c.mesh != f.0));
        let missing = missing.filter(|_| r.gen_bool(0.5));
        let (mesh, scale, share) = *missing.or_else(|| FLEET.iter().find(|f| { let hit = roll < f.2; roll = roll.saturating_sub(f.2); hit })).unwrap_or(&FLEET[0]);
        let have = self.cars.iter().filter(|c| c.mesh == mesh).count();
        if have * 100 >= share as usize * self.wanted + 99 {
            return;
        }
        let Some((body, top)) = VehicleKind::of(mesh).map(|k| k.shape()) else { return };
        // Next to a highway, half of them are on it
        let up = Self::ways_up(from).filter(|_| Self::by_highway(from) && r.gen_bool(0.5));
        let (from, to, next) = match up {
            Some((a, b)) => if r.gen_bool(0.5) { (a, b, Self::onward(a, b)) } else { (b, a, Self::onward(b, a)) },
            None => (from, to, Self::choose(r, from, to, body.2 > 4.0)),
        };
        let high = up.is_some();
        // Nowhere to go but back, or a bus that starts in a narrow street
        if next == from || (!high && body.2 > 5.5 && width(from, to) < 8.0 && r.gen_bool(0.8)) {
            return;
        }
        let paint = [[0.62, 0.08, 0.05], [0.13, 0.24, 0.22], [0.52, 0.53, 0.52], [0.07, 0.10, 0.26], [0.68, 0.68, 0.66], [0.36, 0.29, 0.20], [0.05, 0.05, 0.055], [0.20, 0.34, 0.52]][r.gen_range(0..8)];
        let paint = [paint[0], paint[1], paint[2], 1.0];
        let tint = match mesh {
            MeshId::Saloon | MeshId::Pickup | MeshId::Hatchback | MeshId::Suv => paint,
            MeshId::Bus => [[0.16, 0.34, 0.75, 1.0], [0.85, 0.85, 0.86, 1.0], [0.70, 0.12, 0.10, 1.0], [0.10, 0.42, 0.26, 1.0]][r.gen_range(0..4)],
            MeshId::BoxTruck | MeshId::PanelVan => [[0.95, 0.95, 0.95, 1.0], [0.75, 0.62, 0.35, 1.0], [0.45, 0.62, 0.80, 1.0], [0.70, 0.25, 0.18, 1.0]][r.gen_range(0..4)],
            _ => [1.0; 4],
        };
        let duty = matches!(mesh, MeshId::PatrolCar | MeshId::Ambulance | MeshId::FireTruck) && r.gen_bool(0.4);
        self.count += 1;
        let rider = dress(&mut self.rng);
        let mut car = Car {
            id: self.count, mesh, scale, tint, body, top, from, to, next, s: 0.0, bend: None, speed: CRUISE * 0.7, shift: 0.0, aside: 0.0,
            pos: Vec2::ZERO, yaw: 0.0, y: if high { f32::MAX } else { 0.0 }, pitch: 0.0, high, braking: false, motion: Motion::default(), duty, rider, waiting: 0.0, queued: false, idle: 0.0, held: 0.0, hurt: 0.0, slip: Vec2::ZERO,
        };
        let start = road_half(from, from, to) + 2.0 - body.1.min(-2.0) - 2.0;
        if high {
            car.s = self.rng.gen_range(0.0..BLOCK);
            car.speed = CRUISE + FAST;
        } else {
            car.s = self.rng.gen_range(start..(car.line() - body.2).max(start + 0.5));
            // Slow enough to stop at the light
            car.speed = car.speed.min((1.4 * BRAKES * (car.line() - body.2 - car.s - 0.3).max(0.0)).sqrt());
        }
        car.pos = car.on_lane(car.s, 0.0);
        let d = car.dir();
        car.yaw = d.x.atan2(d.y);
        if high {
            car.y = highway(from, to).level(highway(from, to).local(car.pos).y).unwrap_or(0.0);
        }
        car.settle();
        let (y, crowd) = (car.y, if high { &world.people_up } else { &world.people });
        // At this speed nobody appears right in front of somebody
        let room_ahead = if high { 14.0 } else { 0.0 };
        if high {
            // Slow enough to stop behind whoever is ahead
            let ahead = self.cars.iter().filter(|c| (c.y - car.y).abs() < 3.0 && (c.pos - car.pos).dot(right_of(d)).abs() < 2.6).map(|c| ((c.pos - car.pos).dot(d) + c.body.1 - body.2, c.speed));
            for (gap, speed) in ahead.filter(|a| a.0 > 0.0) {
                car.speed = car.speed.min((speed * speed + 1.2 * BRAKES * (gap - 6.0).max(0.0)).sqrt());
            }
        }
        let away = car.pos.distance(focus);
        let room = body.2 + 5.0 + room_ahead;
        let free = |p: Vec2| {
            world.hulls.iter().all(|h| (h.pos.y - y).abs() > 3.0 || h.gap(p) > room)
                && crowd.iter().all(|q| q.distance_squared(p) > (room - 1.0) * (room - 1.0))
                && self.cars.iter().all(|c| (c.y - y).abs() > 3.0 || c.pos.distance_squared(p) > (room + c.body.2) * (room + c.body.2))
        };
        let seen = !self.fresh && seen(car.pos, focus, look);
        if (near..FAR).contains(&away) && !seen && free(car.pos) {
            self.cars.push(car);
        }
    }

    /// Moves everybody. `focus` is where the player is, or what it looks at from above, and `look` the way of the camera.
    pub fn update(&mut self, dt: f32, focus: Vec2, look: Vec2, world: &World) {
        if !self.on {
            return;
        }
        self.time += dt;
        self.last_dt = dt;
        // Whoever is in a jam that does not clear goes away, when nobody looks
        self.cars.retain(|c| c.idle < JAM || seen(c.pos, focus, look));
        self.cars.retain(|c| c.pos.distance_squared(focus) < LEAVE * LEAVE && c.s < BLOCK + AWAY);
        for _ in 0..if self.fresh { 3000 } else { 4 } {
            if self.cars.len() < self.wanted {
                self.appear(focus, look, world);
            }
        }
        self.cars.truncate(self.wanted);
        self.fresh = false;
        for i in 0..self.cars.len() {
            self.drive(i, dt, world);
        }
    }

    /// The light is green and nobody is in the way through the crossing.
    fn may_enter(&self, i: usize) -> bool {
        let c = &self.cars[i];
        let clear = self.cars.iter().enumerate().all(|(k, o)| k == i || o.bend.is_none() || o.to != c.to || o.from == c.from && c.shift.abs().max(o.shift.abs()) < 0.3);
        // A siren that is about to go through has the way.
        let siren = self.cars.iter().enumerate().any(|(k, o)| {
            k != i && o.duty && o.bend.is_none() && o.to == c.to && o.from != c.from && o.speed > 2.0 && o.line() - o.s < 18.0 && (!c.duty || k < i)
        });
        // And whoever has the siren on waits for those who cannot brake any more.
        let late = c.duty && self.cars.iter().any(|o| {
            let left = o.line() - o.s - o.body.2;
            o.bend.is_none() && o.to == c.to && o.from != c.from && o.speed > 2.0 && green(self.time, o.from, o.to) > 0.0 && left < o.speed * o.speed / (1.4 * BRAKES) + 2.0
        });
        // Nobody enters in front of one that comes from another street and has no room left to stop.
        let runs = self.cars.iter().enumerate().any(|(k, o)| k != i && o.bend.is_none() && o.to == c.to && o.from != c.from && o.cannot_stop() && !c.cannot_stop());
        // Nobody waits in the middle of a crossing for the street behind it to move.
        let entry = c.entry();
        let ahead = (point(c.next) - point(c.to)) / BLOCK;
        let length = c.body.2 - c.body.1;
        let full = if c.next == c.from {
            // A dead-end U-turn flips straight onto the opposite lane: require the landing footprint to be clear at any speed.
            let origin = point(c.to) + ahead * (BLOCK - c.line()) + right_of(ahead) * c.slot();
            let (from_d, to_d) = (c.body.1 - 1.0, c.body.2 + 3.5);
            let steps = ((to_d - from_d) / 1.5).ceil().max(1.0) as usize;
            (0..=steps).any(|k| {
                let p = origin + ahead * (from_d + (to_d - from_d) * k as f32 / steps as f32);
                self.close.iter().any(|h| h.gap(p) < c.body.0 + 0.6)
            })
        } else {
            (0..=(length / 3.0) as usize).any(|k| {
                let p = entry + ahead * (k as f32 * 3.0);
                self.close.iter().any(|h| h.vel.length_squared() < 2.0 && h.gap(p) < c.body.0 + 0.6)
            })
        };
        // Nor in the middle of people who stand on the crossing.
        let folk = c.way_through().is_some_and(|b| (0..=8).any(|k| self.folk.iter().any(|q| q.distance_squared(b.at(k as f32 / 8.0)) < 3.0)));
        // With the siren on the light does not count, only that the crossing is free.
        (c.duty || green(self.time, c.from, c.to) > 0.6) && clear && !siren && !late && !runs && !full && !folk
    }

    /// Distance to the first thing on the way of a car, and how fast it goes the same way.
    fn look(&self, c: &Car, far: f32) -> (f32, f32, bool, bool) {
        let (half, _, front) = c.body;
        let mut s = front;
        let mut last = c.pos;
        let (end, through) = (c.line(), if c.bend.is_none() { c.way_through() } else { None });
        while s < far {
            let p = c.ahead(s, end, &through) + c.slip;
            let way = (p - last).normalize_or(c.dir());
            last = p;
            for h in &self.close {
                let near = half + 0.32 + h.front.max(-h.back) + h.half;
                if h.xz().distance_squared(p) < near * near && h.gap(p) < half + 0.32 {
                    let standing = h.vel.length_squared() < 0.09 && !matches!(h.owner, Owner::Traffic(k) if self.cars.get(k).is_some_and(|o| o.hurt <= 0.0 && (o.queued || o.waiting < 4.0)));
                    // Two face to face are not in line, each one behind the other
                    let queued = h.queued && h.ahead().dot(way) > 0.5;
                    return (s - front, h.vel.dot(way).max(0.0), standing, queued);
                }
            }
            if self.folk.iter().any(|q| q.distance_squared(p) < (half + 0.75) * (half + 0.75)) {
                return (s - front, 0.0, false, false);
            }
            // Finer probe near the bumper prevents low-speed quantization bumps and narrow motorcycle misses.
            s += if s - front < 4.0 { 0.45 } else { 1.1 };
        }
        (f32::MAX, 0.0, false, false)
    }

    /// Whether the street is free with the car `shift` meters to the left, from `s0` to `s1` ahead.
    fn free(&self, c: &Car, shift: f32, s0: f32, s1: f32) -> bool {
        let mut s = s0;
        while s < s1 {
            let p = c.on_lane(c.s + s, shift);
            if self.close.iter().any(|h| h.xz().distance_squared(p) < 100.0 && h.gap(p) < c.body.0 + 0.25) || self.folk.iter().any(|q| q.distance_squared(p) < 2.6) {
                return false;
            }
            s += 1.6;
        }
        true
    }

    /// Leaves a crossing by a street that nobody blocks, from where the car is.
    fn turn_off(&self, c: &mut Car) {
        let ahead = Vec2::new(c.yaw.sin(), c.yaw.cos());
        for next in neighbours(c.to).filter(|&n| n != c.from && n != c.next) {
            let mut other = c.clone();
            other.next = next;
            let (a, e) = (c.pos, other.entry());
            let along = (e - a).dot(ahead);
            // Not with the wheels turned all the way
            if along < 3.0 {
                continue;
            }
            let corner = if other.turning() { a + ahead * along } else { (a + e) * 0.5 };
            let bend = Bend { p: [a, corner, e], t: 0.0 };
            let free = (0..=10).all(|k| {
                let p = bend.at(k as f32 / 10.0);
                self.folk.iter().all(|q| q.distance_squared(p) > 3.2) && self.close.iter().all(|h| h.gap(p) > c.body.0 + 0.3)
            });
            if free {
                (c.next, c.bend, c.slip) = (next, Some(bend), Vec2::ZERO);
                return;
            }
        }
    }

    fn drive(&mut self, i: usize, dt: f32, world: &World) {
        let mut c = self.cars[i].clone();
        let reach = 12.0 + c.speed * if c.high { 4.0 } else { 2.4 };
        let around = (reach + 10.0).max(40.0);
        let around_sq = around * around;
        self.close.clear();
        // Use non-traffic world hulls plus live traffic positions on the same deck so cars react immediately when a lead car brakes.
        self.close.extend(world.hulls.iter().filter(|h| !matches!(h.owner, Owner::Traffic(_)) && (h.pos.y - c.y).abs() < 3.0 && h.xz().distance_squared(c.pos) < around_sq).copied());
        for (k, other) in self.cars.iter().enumerate() {
            if k != i && (other.y - c.y).abs() < 3.0 && other.pos.distance_squared(c.pos) < around_sq {
                self.close.push(self.hull(k, other));
            }
        }
        self.folk.clear();
        self.folk.extend(if c.high { &world.people_up } else { &world.people }.iter().filter(|p| p.distance_squared(c.pos) < reach * reach));

        let (gap, lead, standing, line_up) = self.look(&c, reach);
        c.waiting = if gap < 7.0 && lead < 0.3 && c.speed < 0.8 { c.waiting + dt } else { (c.waiting - dt).max(0.0) };

        // Around what does not move, when nobody comes the other way
        let line = if c.flows() { f32::MAX } else { c.line() };
        if c.high {
            // To the other lane and back
            let other = if c.slot() > 4.0 { 3.2 } else { -3.2 };
            if c.aside == 0.0 && standing && gap < 40.0 && self.free(&c, other, c.body.1 - 1.0, gap + 13.0) {
                c.aside = other;
            } else if c.aside != 0.0 && self.free(&c, 0.0, c.body.1 - 1.0, 16.0) {
                c.aside = 0.0;
            }
        } else if c.bend.is_none() {
            let room = line - c.s;
            if c.aside == 0.0 && standing && gap < 16.0 && room > gap + 20.0 {
                let step = [1.9f32, 3.0, 5.2].into_iter().filter(|&k| k < 4.0 || !c.is_long()).find(|&k| {
                    let oncoming = world.hulls.iter().any(|h| {
                        let (d, rel) = (c.dir(), h.xz() - c.pos);
                        let side = (h.xz() - point(c.from)).dot(right_of(d));
                        h.vel.dot(d) < -0.5 && rel.dot(d) > 0.0 && rel.dot(d) < 45.0 && side < 1.0 && side > -8.0
                    });
                    !(oncoming && k > 1.9) && self.free(&c, k, 3.0, gap + 13.0)
                });
                c.aside = step.unwrap_or(0.0);
            } else if c.aside != 0.0 && (room < 9.0 || self.free(&c, 0.0, c.body.1 - 1.0, 13.0)) {
                c.aside = 0.0;
            }
        }
        // Standing still it only moves aside to get out from behind something
        let least = if c.aside != 0.0 { 0.4 } else { 0.0 };
        let turn = if c.is_long() { c.speed.max(least * 0.5) * 0.26 } else { c.speed.max(least) * 0.42 } * dt;
        let shift = c.shift + (c.aside - c.shift).clamp(-turn, turn);
        // Not over somebody who is alongside
        let (half, back, front) = c.body;
        let beside = shift != c.shift && c.bend.is_none() && (0..=4).any(|k| {
            let s = c.s + back + (front - back) * k as f32 / 4.0;
            let (now, then) = (c.on_lane(s, c.shift), c.on_lane(s, shift + (shift - c.shift).signum() * 0.25));
            self.close.iter().any(|h| h.gap(then) < half + 0.1 && h.gap(then) < h.gap(now))
        });
        if !beside {
            c.shift = shift;
        }

        // The slowest of: its street, the curve, the light and who goes ahead
        let mut want = CRUISE + (c.id % 5) as f32 * 0.6 + if c.duty { HURRY } else if c.is_long() { -1.5 } else { 0.0 } + if c.high { FAST } else { 0.0 };
        let slow = |limit: f32, far: f32| (limit * limit + 2.0 * BRAKES * 0.7 * far.max(0.0)).sqrt();
        let bend_speed = if c.turning() { if c.is_long() { 3.8 } else { 5.0 } } else { 9.0 };
        let mut stop = f32::MAX;
        match c.bend {
            Some(_) => {
                want = want.min(bend_speed);
                // Somebody stands on the crossing and does not move: out by another street
                c.held = if c.speed < 0.2 && gap < 4.0 { c.held + dt } else { 0.0 };
                if c.held > 4.0 {
                    c.held = 2.0;
                    self.turn_off(&mut c);
                }
            }
            // Slow enough at the top of the ramp for the queue at its end
            None if c.flows() => {
                if c.next == RAMP.1 && c.to == RAMP.0 {
                    want = want.min(slow(DOWNHILL, BLOCK - c.s));
                }
            }
            None => {
                if c.high {
                    want = want.min(DOWNHILL);
                }
                let left = line - c.s;
                want = want.min(slow(bend_speed, left));
                if left < 45.0 && !self.may_enter(i) {
                    stop = left - c.body.2;
                    if left < c.body.2 + 2.0 && green(self.time, c.from, c.to) > 0.6 {
                        c.held += dt;
                        // Somebody stays in the way: another way out of the crossing
                        if c.held > 3.0 {
                            c.held = 0.0;
                            c.next = Self::choose(&mut self.rng, c.from, c.to, c.is_long());
                        }
                    }
                }
            }
        }
        c.queued = stop < f32::MAX && gap > stop || line_up && gap < 12.0;
        if c.queued {
            c.waiting = 0.0;
        }
        if stop < f32::MAX {
            want = want.min(if stop < 0.4 { 0.0 } else { slow(0.0, stop - 0.3) });
        }
        if gap < f32::MAX {
            let stop_gap = if c.is_long() { 1.5 } else { 1.25 };
            let keep = if c.is_long() { 3.0 } else { 1.9 } + 0.40 * c.speed;
            let cap = if gap <= stop_gap {
                0.0
            } else if gap < keep {
                // Slow below the lead vehicle's speed inside the safety buffer so trailing cars reopen the gap.
                let frac = ((gap - stop_gap) / (keep - stop_gap).max(0.4)).clamp(0.0, 1.0);
                lead * frac
            } else {
                slow(lead, gap - keep)
            };
            want = want.min(cap);
        }
        c.idle = if c.speed < 0.2 { c.idle + dt } else { 0.0 };
        c.hurt = (c.hurt - dt).max(0.0);
        if c.hurt > 0.0 {
            want = 0.0;
        }
        let before = c.speed;
        let hard = if gap < 1.8 { 2.8 } else if gap < 6.0 { 2.0 } else { 1.0 };
        c.speed = (c.speed + (want - c.speed).clamp(-BRAKES * hard * dt, PULL * dt)).max(0.0);
        if gap < 0.85 {
            c.speed = c.speed.min(lead * 0.5);
        }
        c.braking = c.speed < 0.3 || c.speed < before - 0.6 * dt;
        c.slip *= (-(0.12 * c.speed) * dt).exp();

        let step = c.speed * dt;
        let old = c.pos - c.slip;
        let mut p;
        match &mut c.bend {
            Some(b) => {
                b.t += step / b.slope(b.t).length().max(1.0);
                p = b.at(b.t.min(1.0));
                if b.t >= 1.0 {
                    let next = Self::choose(&mut self.rng, c.to, c.next, c.is_long());
                    c.s = c.entry_s();
                    c.high = on_ramp(c.to, c.next);
                    let next = if c.high { Self::onward(c.to, c.next) } else { next };
                    (c.from, c.to, c.next) = (c.to, c.next, next);
                    (c.bend, c.shift, c.aside) = (None, 0.0, 0.0);
                    p = c.on_lane(c.s, 0.0);
                }
            }
            None => {
                c.s += step;
                if c.flows() && c.s >= BLOCK && c.next != c.to {
                    c.s -= BLOCK;
                    let was = c.slot();
                    (c.from, c.to, c.next) = (c.to, c.next, Self::onward(c.to, c.next));
                    if c.slot() != was {
                        // It stays where it is until there is room beside it
                        c.shift += c.slot() - was;
                        c.aside = c.slot() - was;
                    }
                }
                p = c.on_lane(c.s, c.shift);
                if c.s >= line {
                    c.bend = c.way_through();
                    if c.bend.is_none() {
                        // A street without an exit: back on the other lane
                        (c.from, c.to) = (c.to, c.from);
                        c.next = Self::choose(&mut self.rng, c.from, c.to, c.is_long());
                        (c.s, c.shift, c.aside) = (BLOCK - c.s, 0.0, 0.0);
                        p = c.on_lane(c.s, 0.0);
                    }
                }
            }
        }
        let mut went = p - old;
        if c.bend.is_none() {
            // Moving aside it never ends across the street
            let d = c.dir();
            went += d * (went.dot(right_of(d)).abs() * 2.5 - went.dot(d)).max(0.0);
        }
        c.motion.roll = chassis::rolled(c.mesh, c.scale, c.motion.roll, step);
        if went.length_squared() > 1e-6 {
            let was = c.yaw;
            let yaw = went.x.atan2(went.y);
            let off = (yaw - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            // A long one pivots on its rear axle: the back comes around later
            c.yaw += if c.is_long() { off.sin() * (went.length() / (c.body.2 * 0.6)).min(0.5) } else { off * (1.0 - (-14.0 * dt).exp()) };
            // The front wheels point where the turn takes the nose
            let lead = ((c.yaw - was) * (c.body.2 - c.body.1) * 0.6 / went.length()).atan();
            c.motion.steer += (lead - c.motion.steer) * (1.0 - (-6.0 * dt).exp());
        }
        c.pos = p + c.slip;
        c.settle();
        self.cars[i] = c;
    }

    /// Something hits a car: it gives way and stops for a while.
    pub fn hit(&mut self, k: usize, push: Vec2) {
        if let Some(c) = self.cars.get_mut(k) {
            let d = push.clamp_length_max(0.35);
            c.slip = (c.slip + d).clamp_length_max(2.4);
            c.pos += d;
            c.hurt = c.hurt.max(4.0);
        }
    }

    /// Takes a car out: somebody else drives it now.
    pub fn take(&mut self, k: usize) {
        if k < self.cars.len() {
            self.cars.swap_remove(k);
        }
    }

    /// The closest car within `reach` of somebody at `p` that is slow enough to get in.
    pub fn at_hand(&self, feet: Vec3, reach: f32) -> Option<(f32, usize)> {
        let p = Vec2::new(feet.x, feet.z);
        let gap = |c: &Car| self.hull(0, c).gap(p);
        self.cars.iter().enumerate().filter(|(_, c)| c.speed < 3.0 && (c.y - feet.y).abs() < 3.0).map(|(k, c)| (gap(c), k)).filter(|g| g.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn hull(&self, k: usize, c: &Car) -> Hull {
        let mut hull = Hull::new(Owner::Traffic(k), c.at(), c.yaw, c.body, c.top, c.velocity()).shaped((c.mesh, c.scale));
        hull.queued = c.queued;
        hull
    }

    pub fn list_hulls(&self, world: &mut World) {
        for (k, c) in self.cars.iter().enumerate() {
            world.add_hull(self.hull(k, c));
        }
    }

    /// Camera beside the first one of a kind.
    pub fn portrait(&self, name: &str) -> Option<(Vec3, Vec3)> {
        let mesh = match name {
            "bus" => MeshId::Bus,
            "school" => MeshId::SchoolBus,
            "truck" => MeshId::BoxTruck,
            "police" => MeshId::PatrolCar,
            "ambulance" => MeshId::Ambulance,
            "fire" => MeshId::FireTruck,
            _ => return None,
        };
        let c = self.cars.iter().find(|c| c.mesh == mesh)?;
        let at = c.at();
        // From the middle of the street, ahead of it
        let away = glam::Quat::from_rotation_y(c.yaw) * Vec3::new(0.75, 0.0, 1.0) * (c.body.2 + 2.6);
        Some((at + away + Vec3::Y * 2.3, at + Vec3::Y * 1.2))
    }

    /// Emergency vehicles currently on duty, including the type of siren.
    pub fn active_sirens(&self) -> impl Iterator<Item = Siren> + '_ {
        self.cars.iter().filter(|c| c.duty).filter_map(Car::siren)
    }

    /// Position and pitch of the closest running engine.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32, f32)> {
        let at = |c: &Car| c.at() + Vec3::Y * 0.6;
        self.cars.iter().min_by(|a, b| at(a).distance_squared(ear).total_cmp(&at(b).distance_squared(ear))).map(|c| (at(c), 0.16 + 0.018 * c.speed, 0.60 + 0.045 * c.speed))
    }

    pub fn render(&self, renderer: &mut Renderer, eye: Vec3) {
        if !self.on {
            return;
        }
        let dt = self.last_dt;
        for c in &self.cars {
            let p = c.parked();
            let turn = c.turn();
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(c.scale), turn, p.pos);
            let vel = c.velocity();
            let prev_pos = p.pos - Vec3::new(vel.x, 0.0, vel.y) * dt;
            let prev_m = Mat4::from_scale_rotation_translation(Vec3::splat(c.scale), turn, prev_pos);
            chassis::draw_moving(renderer, c.mesh, &m, &prev_m, c.tint, p.pos + Vec3::Y * 0.8, c.body.2 + 1.0, c.motion);
            if renderer.is_advanced() && p.pos.distance_squared(eye) < 38.0 * 38.0 {
                renderer.push_capsule_shadow(p.pos + Vec3::Y * 0.72, (c.body.0 * c.scale).clamp(0.75, 2.0));
            }
            if renderer.is_advanced() && (c.duty || c.speed > 1.5) && p.pos.distance_squared(eye) < 55.0 * 55.0 {
                let dir = (turn * Vec3::new(0.0, -0.12, 1.0)).normalize();
                renderer.push_spotlight(wiel_engine::lights::SpotLight {
                    pos: p.pos + turn * Vec3::new(0.0, 0.75 * c.scale, c.body.2 * c.scale),
                    dir,
                    range: 28.0,
                    inner_cos: 14.0_f32.to_radians().cos(),
                    outer_cos: 26.0_f32.to_radians().cos(),
                    color: [1.0, 0.94, 0.82],
                    intensity: if c.duty { 2.4 } else { 1.6 },
                    volumetric: if c.duty { 0.85 } else { 0.45 },
                });
            }
            if c.is_motorcycle() {
                let seat = glam::Quat::from_rotation_y(c.yaw) * Vec3::new(0.0, 0.80, -0.14);
                submit_passerby(renderer, &SoldierPose { ground: p.pos + seat, seated: true, ..empty_handed(c.yaw, 0.0) }, &c.rider);
            }
            if let Some(s) = c.siren() {
                draw_siren(renderer, &s, self.time, c.duty);
            }
            if c.braking {
                crate::game::vehicles::draw_tail_lamps(renderer, c.mesh, &m);
            }
        }
        // What the lights show to each way in
        let half = crate::game::models::bigcity::HALF;
        let line = |v: f32| ((v + half) / BLOCK).round() as i32;
        for z in line(eye.z) - 2..=line(eye.z) + 2 {
            for x in line(eye.x) - 2..=line(eye.x) + 2 {
                if x < 0 || z < 0 || x > crate::game::models::bigcity::BLOCKS || z > crate::game::models::bigcity::BLOCKS {
                    continue;
                }
                let to = (x as usize, z as usize);
                for from in neighbours(to) {
                    self.lamp(renderer, from, to);
                }
            }
        }
    }

    fn lamp(&self, renderer: &mut Renderer, from: Node, to: Node) {
        const SCALE: f32 = 1.25;
        let d = (point(to) - point(from)) / BLOCK;
        let left = green(self.time, from, to);
        let (k, color) = if left > 1.2 { (2.0, [0.03, 1.0, 0.30, 2.4]) } else if left > 0.0 { (1.0, [1.0, 0.55, 0.04, 2.4]) } else { (0.0, [1.0, 0.03, 0.02, 2.4]) };
        // The post stands at the near corner, and its arm reaches over the lane
        let half = width(from, to);
        let post = point(to) - d * (road_half(to, from, to) + 0.9) + right_of(d) * (half + 0.9);
        // Only at the corners of two streets
        let (ix, iz) = block_at(post.x, post.y);
        let (s, q) = (sides(ix, iz), post - point((ix.max(0) as usize, iz.max(0) as usize)));
        if s[(q.x > BLOCK * 0.5) as usize].road() == 0.0 || s[2 + (q.y > BLOCK * 0.5) as usize].road() == 0.0 {
            return;
        }
        let at = post - right_of(d) * 5.2 * SCALE - d * 0.24 * SCALE;
        let pos = Vec3::new(at.x, terrain_height(post.x, post.y) + (5.48 - k * 0.38) * SCALE, at.y);
        let m = Mat4::from_rotation_translation(glam::Quat::from_rotation_y(d.x.atan2(d.y)), pos) * Mat4::from_scale(Vec3::new(0.34, 0.34, 0.06));
        renderer.submit(MeshId::Box, InstanceRaw::new(m, color), pos, 0.6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 30.0;
    const START: Vec2 = Vec2::new(32.0, 96.0);

    fn city() -> (World, Traffic) {
        set_ground_profile(GroundProfile::BigCity);
        let mut t = Traffic::default();
        t.reset(true);
        (World::generate(MapId::BigCity), t)
    }

    fn step(t: &mut Traffic, world: &mut World, more: &[Hull]) {
        t.update(DT, START, Vec2::ZERO, world);
        world.clear_hulls();
        more.iter().for_each(|h| world.add_hull(*h));
        t.list_hulls(world);
    }

    /// Whether two boxes overlap by more than `slack`.
    fn overlap(a: &Hull, b: &Hull, slack: f32) -> bool {
        let inside = |a: &Hull, b: &Hull| {
            (0..=6).any(|k| {
                let p = a.xz() + a.ahead() * (a.back + slack + (a.front - a.back - 2.0 * slack) * k as f32 / 6.0);
                b.gap(p) <= 0.0
            })
        };
        inside(a, b) || inside(b, a)
    }

    #[test]
    fn lights_give_way_to_one_arm_at_a_time() {
        for to in [(16, 17), (13, 13), (18, 14), (10, 10)] {
            for t in 0..400 {
                let open = neighbours(to).filter(|&n| green(t as f32 * 0.25, n, to) > 0.0).count();
                assert!(open <= 1);
            }
            assert!(neighbours(to).all(|n| (0..400).any(|t| green(t as f32 * 0.25, n, to) > 3.0)), "{to:?} never opens");
        }
    }

    #[test]
    fn cars_flow_without_crashing_or_leaving_the_road() {
        // Several traffics at once: what fails is rare
        std::thread::scope(|s| (0..5).for_each(|seed| drop(s.spawn(move || flow(seed)))));
    }

    fn flow(seed: u64) {
        let (mut world, mut t) = city();
        t.rng = StdRng::seed_from_u64(seed);
        let (mut crashes, mut moved, mut turns) = (0, 0.0, 0);
        let (mut longest, mut idle) = (0.0f32, 0.0f32);
        let mut scraped = std::collections::BTreeMap::<String, usize>::new();
        for k in 0..(240.0 / DT) as usize {
            let before = t.cars.iter().filter(|c| c.bend.is_some()).count();
            step(&mut t, &mut world, &[]);
            turns += (t.cars.iter().filter(|c| c.bend.is_some()).count() > before) as u32;
            moved += t.cars.iter().map(|c| c.speed * DT).sum::<f32>();
            for c in &t.cars {
                longest = longest.max(c.waiting);
                idle = idle.max(c.idle);
                let solid = world.resolve_circle(c.pos, c.body.0.min(0.95)).distance(c.pos);
                // Nose and tail too: nobody cuts a corner over a post or a parked car
                for z in [c.body.1 + c.body.0, c.body.2 - c.body.0] {
                    let p = c.pos + Vec2::new(c.yaw.sin(), c.yaw.cos()) * z;
                    if world.resolve_circle(p, c.body.0 - 0.1).distance(p) > 0.05 {
                        *scraped.entry(format!("{:?} turning {}", c.mesh, c.bend.is_some())).or_insert(0) += 1;
                    }
                }
                assert!(solid < 0.05, "car {} in something solid at {} ({:?} to {:?})", c.id, c.pos, c.from, c.to);
            }
            for a in 0..world.hulls.len() {
                for b in a + 1..world.hulls.len() {
                    if world.hulls[a].xz().distance_squared(world.hulls[b].xz()) < 169.0 && overlap(&world.hulls[a], &world.hulls[b], 0.15) {
                        crashes += 1;
                        if crashes < 6 {
                            let show = |c: &Car| println!("  {:?} yaw {:.2} id {} duty {} {:?}>{:?}>{:?} s {:.1} shift {:.1}/{:.1} v {:.1} wait {:.1} q {} bend {}", c.mesh, c.yaw, c.id, c.duty, c.from, c.to, c.next, c.s, c.shift, c.aside, c.speed, c.waiting, c.queued, c.bend.is_some());
                            println!("crash at {:.1} s: {:.1} {:.1}", k as f32 * DT, world.hulls[a].xz(), world.hulls[b].xz());
                            show(&t.cars[a]);
                            show(&t.cars[b]);
                        }
                    }
                }
            }
        }
        println!("seed {seed} scraped {scraped:?}");
        println!("{} cars, {moved:.0} m, {turns} turns, longest wait {longest:.0} s, longest stop {idle:.0} s", t.cars.len());
        assert!(t.cars.len() >= CARS - 3, "only {} cars", t.cars.len());
        assert_eq!(crashes, 0, "seed {seed}");
        assert!(scraped.values().sum::<usize>() < 30, "{scraped:?}");
        assert!(moved > 240.0 * CARS as f32 * 2.0, "they went {moved} m");
        assert!(turns > 40);
    }

    /// The highways: over the streets, over each other and at the ramp to the beach.
    #[test]
    fn the_traffic_of_the_highways_and_the_one_under_them_do_not_touch() {
        std::thread::scope(|s| {
            let beach = Vec2::new(600.0, 880.0);
            for (k, at) in [Vec2::new(608.0, 300.0), Vec2::new(608.0, -672.0), beach, beach, beach].into_iter().enumerate() {
                s.spawn(move || {
                    let (mut world, mut t) = city();
                    t.rng = StdRng::seed_from_u64(k as u64);
                    let (mut fast, mut low, mut came_down, mut went_up) = (0.0f32, 0, 0, 0);
                    for _ in 0..(90.0 / DT) as usize {
                        let before: Vec<(u32, bool)> = t.cars.iter().map(|c| (c.id, c.high)).collect();
                        t.update(DT, at, Vec2::ZERO, &world);
                        world.clear_hulls();
                        t.list_hulls(&mut world);
                        for c in &t.cars {
                            match before.iter().find(|b| b.0 == c.id) {
                                Some((_, true)) if !c.high => came_down += 1,
                                Some((_, false)) if c.high => went_up += 1,
                                _ => {}
                            }
                            if c.high && c.y > 0.0 {
                                fast = fast.max(c.speed);
                                assert!(viaduct::at(c.pos, c.y, 0.3).is_some_and(|on| (on.y - c.y).abs() < 0.05), "car {} at {} {}", c.id, c.pos, c.y);
                            } else {
                                low += 1;
                                let solid = world.resolve_circle(c.pos, 0.95).distance(c.pos);
                                assert!(solid < 0.05 || c.y > 0.0, "car {} in something solid at {} ({:?} to {:?})", c.id, c.pos, c.from, c.to);
                            }
                        }
                        for (a, h) in world.hulls.iter().enumerate() {
                            for o in &world.hulls[a + 1..] {
                                let near = (h.pos.y - o.pos.y).abs() < 2.5 && h.xz().distance_squared(o.xz()) < 169.0;
                                let show = |h: &Hull| match h.owner {
                                    Owner::Traffic(k) => { let c = &t.cars[k]; format!("{:?} at {} {:?}>{:?} v {:.1} shift {:.1}/{:.1}", c.mesh, h.pos, c.from, c.to, c.speed, c.shift, c.aside) }
                                    _ => String::new(),
                                };
                                assert!(!(near && overlap(h, o, 0.15)), "crash: {} and {}", show(h), show(o));
                            }
                        }
                    }
                    println!("{at}: {} cars, {fast:.0} m/s, {went_up} up, {came_down} down", t.cars.len());
                    assert!(fast > CRUISE + 5.0 && low > 0);
                    assert!(k < 2 || came_down > 0 && went_up > 0, "nobody uses the ramp");
                });
            }
        });
    }

    /// The light has just changed: who has it waits for the one that comes too fast to stop.
    #[test]
    fn nobody_enters_a_crossing_in_front_of_one_that_cannot_stop() {
        let (mut world, mut t) = city();
        t.wanted = 2;
        (0..4000).for_each(|_| if t.cars.len() < 2 { t.appear(START, Vec2::ZERO, &world) });
        assert_eq!(t.cars.len(), 2);
        let place = |c: &mut Car, from: Node, next: Node, left: f32, speed: f32| {
            (c.mesh, (c.body, c.top)) = (MeshId::Saloon, VehicleKind::Car.shape());
            (c.from, c.to, c.next, c.bend, c.duty, c.shift, c.speed) = (from, (16, 16), next, None, false, 0.0, speed);
            c.s = c.line() - c.body.2 - left;
            c.pos = c.on_lane(c.s, 0.0);
        };
        place(&mut t.cars[0], (16, 17), (16, 15), 0.5, 0.0);
        t.time = (0..400).map(|k| k as f32 * 0.25).find(|&s| green(s, (16, 17), (16, 16)) > 3.0).unwrap();
        world.clear_hulls();
        for (left, speed, enters) in [(5.0, 9.0, false), (12.0, 9.0, true), (0.2, 0.0, true)] {
            place(&mut t.cars[1], (17, 16), (15, 16), left, speed);
            assert_eq!(t.may_enter(0), enters, "one at {left} m and {speed} m/s");
        }
    }

    #[test]
    fn cars_brake_for_people_and_go_around_a_wreck() {
        let (mut world, mut t) = city();
        t.wanted = 0;
        step(&mut t, &mut world, &[]);
        let place = |t: &mut Traffic| {
            t.cars.clear();
            t.wanted = 1;
            (t.fresh, t.time) = (true, 0.0);
            for _ in 0..4000 {
                if t.cars.is_empty() {
                    t.appear(START, Vec2::ZERO, &world);
                }
            }
            let c = &mut t.cars[0];
            // From one crossing to the next, close to the start
            (c.mesh, (c.body, c.top)) = (MeshId::Saloon, VehicleKind::Car.shape());
            (c.from, c.to, c.next, c.bend) = ((16, 17), (16, 16), (16, 15), None);
            (c.s, c.speed, c.shift, c.aside) = (12.0, 8.0, 0.0, 0.0);
            c.pos = c.on_lane(12.0, 0.0);
            t.fresh = false;
        };
        place(&mut t);
        let somebody = t.cars[0].on_lane(34.0, 0.0);
        world.people.push(somebody);
        for _ in 0..200 {
            step(&mut t, &mut world, &[]);
            let h = world.hulls[0];
            assert!(h.gap(somebody) > 0.4, "it ran somebody over");
        }
        assert!(t.cars[0].speed < 0.05 && t.cars[0].pos.distance(somebody) < 9.0);
        world.people.clear();

        let place = |t: &mut Traffic| {
            let c = &mut t.cars[0];
            (c.from, c.to, c.next, c.bend) = ((16, 17), (16, 16), (16, 15), None);
            (c.s, c.speed, c.waiting) = (11.0, 6.0, 0.0);
            c.pos = c.on_lane(11.0, 0.0);
        };
        place(&mut t);
        let at = t.cars[0].on_lane(29.0, 0.0);
        let wreck = Hull::new(Owner::Vehicle(0), Vec3::new(at.x, 0.0, at.y), 0.3, (1.07, -2.9, 2.9), 1.7, Vec2::ZERO);
        let mut least = f32::MAX;
        for _ in 0..(14.0 / DT) as usize {
            step(&mut t, &mut world, &[wreck]);
            let h = *world.hulls.iter().find(|h| h.owner == Owner::Traffic(0)).unwrap();
            assert!(!overlap(&h, &wreck, 0.1), "it hit the wreck at {}", h.xz());
            least = least.min(t.cars[0].pos.y);
        }
        assert!(least < at.y - 6.0, "it stayed behind the wreck, at {least}");
        assert!(width((16, 17), (16, 16)) > 5.0);
    }
}
