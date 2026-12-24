//! Traffic of BIG CITY. Cars appear on the streets around the player and go from crossing to
//! crossing on the right-hand lane. They obey the lights, keep their distance, brake for people and
//! go around what stands in their way. Everything is in memory that is reserved once.

use glam::{Mat4, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use crate::game::crowd::{dress, empty_handed};
use crate::game::ids::MeshId;
use crate::game::models::bigcity::BLOCK;
use crate::game::models::terrain_height;
use crate::game::soldier::{submit_passerby, Look, SoldierPose};
use crate::game::vehicles::streets::{neighbours, point, road_half, Node};
use crate::game::vehicles::{Parked, VehicleKind};
use crate::game::world::hull::{Hull, Owner};
use crate::game::world::{Spot, World};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

/// Cars at once, and how far from the player they appear and leave.
pub const CARS: usize = 30;
const NEAR: f32 = 62.0;
const FAR: f32 = 135.0;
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

/// Where the lane is, from the middle of the street.
pub fn lane(half: f32) -> f32 {
    if half > 8.0 { 4.4 } else { 2.7 }
}

fn right_of(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// Seconds of green left for whoever comes to `to` from `from`; 0 with the light in red.
pub fn green(time: f32, from: Node, to: Node) -> f32 {
    let ways = neighbours(to).count().max(1);
    let k = neighbours(to).position(|n| n == from).unwrap_or(0);
    let t = (time + (to.0 * 7 + to.1 * 13) as f32 * 2.3).rem_euclid(ways as f32 * SHARE);
    let mine = t - k as f32 * SHARE;
    if (0.0..GREEN).contains(&mine) { GREEN - mine } else { 0.0 }
}

/// Seconds until the cars that come to `to` from `from` have a green light; 0 while they have it.
pub fn until_green(time: f32, from: Node, to: Node) -> f32 {
    if green(time, from, to) > 0.0 {
        return 0.0;
    }
    let ways = neighbours(to).count().max(1) as f32;
    let k = neighbours(to).position(|n| n == from).unwrap_or(0) as f32;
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
    braking: bool,
    /// Who rides it, when it is a motorcycle.
    rider: Look,
    /// Seconds behind something that does not move, and seconds that it stays stopped after a crash.
    waiting: f32,
    /// Stopped for a light, or behind somebody who is.
    queued: bool,
    /// Seconds at the line of a light that is green.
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

    fn on_lane(&self, s: f32, shift: f32) -> Vec2 {
        let d = self.dir();
        let half = crate::game::vehicles::streets::width(self.from, self.to);
        point(self.from) + d * s + right_of(d) * (lane(half) - shift)
    }

    /// Point `far` meters ahead on its way.
    fn ahead(&self, far: f32) -> Vec2 {
        match self.bend {
            None => {
                let (end, ease) = (self.line(), (far / 9.0).min(1.0));
                let over = self.s + far - end;
                let shift = self.shift + (self.aside - self.shift) * ease;
                if over <= 0.0 { self.on_lane(self.s + far, shift) } else { self.way_through().map_or_else(|| self.on_lane(end, shift), |b| along(&b, over)) }
            }
            Some(b) => along(&b, far),
        }
    }

    /// Where the street after the crossing starts, past the crosswalk.
    fn entry(&self) -> Vec2 {
        let d = (point(self.next) - point(self.to)) / BLOCK;
        let half = crate::game::vehicles::streets::width(self.to, self.next);
        point(self.to) + d * self.entry_s() + right_of(d) * lane(half)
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

    pub fn parked(&self, k: usize) -> Parked {
        Parked { mesh: self.mesh, pos: Vec3::new(self.pos.x, terrain_height(self.pos.x, self.pos.y), self.pos.y), yaw: self.yaw, scale: self.scale, tint: self.tint, spot: Spot::Traffic(k) }
    }

    pub fn is_motorcycle(&self) -> bool {
        VehicleKind::of(self.mesh) == Some(VehicleKind::Motorcycle)
    }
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
        Self { cars: Vec::with_capacity(CARS * 2), rng: StdRng::seed_from_u64(0x7AF1C), time: 0.0, on: false, wanted: CARS, fresh: true, count: 0, close: Vec::with_capacity(32), folk: Vec::with_capacity(64) }
    }
}

impl Traffic {
    /// Empties the streets; `on` says whether the map has traffic.
    pub fn reset(&mut self, on: bool) {
        self.cars.clear();
        (self.on, self.fresh, self.time) = (on, true, 0.0);
        self.rng = StdRng::seed_from_u64(0x7AF1C);
    }

    fn choose(rng: &mut StdRng, from: Node, to: Node) -> Node {
        // Straight on more often than not
        let straight = (2 * to.0 as i32 - from.0 as i32, 2 * to.1 as i32 - from.1 as i32);
        let on = neighbours(to).find(|n| (n.0 as i32, n.1 as i32) == straight);
        if let Some(n) = on.filter(|_| rng.gen_bool(0.55)) {
            return n;
        }
        let count = neighbours(to).filter(|&n| n != from).count();
        if count == 0 {
            return from;
        }
        let k = rng.gen_range(0..count);
        neighbours(to).filter(|&n| n != from).nth(k).unwrap_or(from)
    }

    fn appear(&mut self, focus: Vec2, world: &World) {
        let near = if self.fresh { 14.0 } else { NEAR };
        let r = &mut self.rng;
        let at = focus + Vec2::from_angle(r.gen_range(0.0..std::f32::consts::TAU)) * r.gen_range(near..FAR);
        let half = crate::game::models::bigcity::HALF;
        let line = |v: f32| ((v + half) / BLOCK).round().clamp(0.0, 13.0) as usize;
        let from = (line(at.x), line(at.y));
        let count = neighbours(from).count();
        if count == 0 {
            return;
        }
        let to = neighbours(from).nth(r.gen_range(0..count)).unwrap_or(from);
        let next = Self::choose(r, from, to);
        // Nowhere to go but back
        if next == from {
            return;
        }
        let paint = [[0.62, 0.08, 0.05], [0.13, 0.24, 0.22], [0.52, 0.53, 0.52], [0.07, 0.10, 0.26], [0.68, 0.68, 0.66], [0.36, 0.29, 0.20], [0.05, 0.05, 0.055], [0.20, 0.34, 0.52]][r.gen_range(0..8)];
        let paint = [paint[0], paint[1], paint[2], 1.0];
        let white = [1.0; 4];
        let (mesh, scale, tint) = match r.gen_range(0..100) {
            0..=49 => (MeshId::Saloon, 1.10, paint),
            50..=69 => (MeshId::Cab, 1.10, white),
            70..=85 => (MeshId::Pickup, 1.10, paint),
            86..=92 => (MeshId::Motorcycle, 1.0, white),
            _ => (MeshId::MotorcycleBlack, 1.0, white),
        };
        let Some((body, top)) = VehicleKind::of(mesh).map(|k| k.shape()) else { return };
        self.count += 1;
        let rider = dress(&mut self.rng);
        let mut car = Car {
            id: self.count, mesh, scale, tint, body, top, from, to, next, s: 0.0, bend: None, speed: CRUISE * 0.7, shift: 0.0, aside: 0.0,
            pos: Vec2::ZERO, yaw: 0.0, braking: false, rider, waiting: 0.0, queued: false, held: 0.0, hurt: 0.0, slip: Vec2::ZERO,
        };
        let start = road_half(from, from, to) + 2.0;
        car.s = self.rng.gen_range(start..car.line() - 1.0);
        car.pos = car.on_lane(car.s, 0.0);
        let d = car.dir();
        car.yaw = d.x.atan2(d.y);
        let away = car.pos.distance(focus);
        let free = |p: Vec2| world.hulls.iter().all(|h| h.gap(p) > 9.0) && world.people.iter().all(|q| q.distance_squared(p) > 49.0) && self.cars.iter().all(|c| c.pos.distance_squared(p) > 144.0);
        if (near..FAR).contains(&away) && free(car.pos) {
            self.cars.push(car);
        }
    }

    /// Moves everybody. `focus` is what the player looks at.
    pub fn update(&mut self, dt: f32, focus: Vec2, world: &World) {
        if !self.on {
            return;
        }
        self.time += dt;
        self.cars.retain(|c| c.pos.distance_squared(focus) < LEAVE * LEAVE);
        for _ in 0..if self.fresh { 900 } else { 3 } {
            if self.cars.len() < self.wanted {
                self.appear(focus, world);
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
        let clear = self.cars.iter().enumerate().all(|(k, o)| k == i || o.bend.is_none() || o.to != c.to || o.from == c.from);
        // Nobody waits in the middle of a crossing for the street behind it to move.
        let entry = c.entry();
        let ahead = (point(c.next) - point(c.to)) / BLOCK;
        let full = self.close.iter().any(|h| h.vel.length_squared() < 2.0 && h.gap(entry + ahead * 3.0) < 3.4);
        // Nor in the middle of people who stand on the crossing.
        let folk = c.way_through().is_some_and(|b| (0..=8).any(|k| self.folk.iter().any(|q| q.distance_squared(b.at(k as f32 / 8.0)) < 3.0)));
        green(self.time, c.from, c.to) > 0.6 && clear && !full && !folk
    }

    /// Distance to the first thing on the way of a car, and how fast it goes the same way.
    fn look(&self, c: &Car, far: f32) -> (f32, f32, bool, bool) {
        let (half, _, front) = c.body;
        let mut s = front;
        let mut last = c.pos;
        while s < far {
            let p = c.ahead(s) + c.slip;
            let way = (p - last).normalize_or(c.dir());
            last = p;
            for h in &self.close {
                if h.gap(p) < half + 0.30 {
                    let standing = h.vel.length_squared() < 0.09 && !matches!(h.owner, Owner::Traffic(k) if self.cars.get(k).is_some_and(|o| o.hurt <= 0.0 && (o.queued || o.waiting < 4.0)));
                    let queued = matches!(h.owner, Owner::Traffic(k) if self.cars.get(k).is_some_and(|o| o.queued));
                    return (s - front, h.vel.dot(way).max(0.0), standing, queued);
                }
            }
            if self.folk.iter().any(|q| q.distance_squared(p) < (half + 0.75) * (half + 0.75)) {
                return (s - front, 0.0, false, false);
            }
            s += 1.3;
        }
        (f32::MAX, 0.0, false, false)
    }

    /// Whether the street is free with the car `shift` meters to the left, from `s0` to `s1` ahead.
    fn free(&self, c: &Car, shift: f32, s0: f32, s1: f32) -> bool {
        let mut s = s0;
        while s < s1 {
            let p = c.on_lane(c.s + s, shift);
            if self.close.iter().any(|h| h.gap(p) < c.body.0 + 0.25) || self.folk.iter().any(|q| q.distance_squared(p) < 2.6) {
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
        let me = Owner::Traffic(i);
        let reach = 12.0 + c.speed * 2.4;
        self.close.clear();
        self.close.extend(world.hulls.iter().filter(|h| h.owner != me && h.xz().distance_squared(c.pos) < (reach + 34.0) * (reach + 34.0)).copied());
        self.folk.clear();
        self.folk.extend(world.people.iter().filter(|p| p.distance_squared(c.pos) < reach * reach));

        let (gap, lead, standing, line_up) = self.look(&c, reach);
        c.waiting = if gap < 7.0 && lead < 0.3 && c.speed < 0.8 { c.waiting + dt } else { (c.waiting - dt).max(0.0) };

        // Around what does not move, when nobody comes the other way
        let line = c.line();
        if c.bend.is_none() {
            let room = line - c.s;
            if c.aside == 0.0 && standing && gap < 16.0 && room > gap + 20.0 {
                let step = [1.9f32, 3.0, 5.2].into_iter().find(|&k| {
                    let oncoming = self.close.iter().any(|h| {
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
        let turn = c.speed.max(0.4) * 0.42 * dt;
        c.shift += (c.aside - c.shift).clamp(-turn, turn);

        // The slowest of: its street, the curve, the light and who goes ahead
        let mut want = CRUISE + (c.id % 5) as f32 * 0.6;
        let slow = |limit: f32, far: f32| (limit * limit + 2.0 * BRAKES * 0.7 * far.max(0.0)).sqrt();
        let bend_speed = if c.turning() { 5.0 } else { 9.0 };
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
            None => {
                let left = line - c.s;
                want = want.min(slow(bend_speed, left));
                if left < 45.0 && !self.may_enter(i) {
                    stop = left - c.body.2;
                    if left < c.body.2 + 2.0 && green(self.time, c.from, c.to) > 0.6 {
                        c.held += dt;
                        // Somebody stays in the way: another way out of the crossing
                        if c.held > 3.0 {
                            c.held = 0.0;
                            c.next = Self::choose(&mut self.rng, c.from, c.to);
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
            let keep = 1.6 + 0.35 * c.speed;
            want = want.min(if gap < 1.0 { 0.0 } else { slow(lead, gap - keep) });
        }
        c.hurt = (c.hurt - dt).max(0.0);
        if c.hurt > 0.0 {
            want = 0.0;
        }
        let before = c.speed;
        let hard = if gap < 6.0 { 2.0 } else { 1.0 };
        c.speed = (c.speed + (want - c.speed).clamp(-BRAKES * hard * dt, PULL * dt)).max(0.0);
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
                    let next = Self::choose(&mut self.rng, c.to, c.next);
                    c.s = c.entry_s();
                    (c.from, c.to, c.next) = (c.to, c.next, next);
                    (c.bend, c.shift, c.aside) = (None, 0.0, 0.0);
                    p = c.on_lane(c.s, 0.0);
                }
            }
            None => {
                c.s += step;
                p = c.on_lane(c.s, c.shift);
                if c.s >= line {
                    c.bend = c.way_through();
                    if c.bend.is_none() {
                        // A street without an exit: back on the other lane
                        (c.from, c.to) = (c.to, c.from);
                        c.next = Self::choose(&mut self.rng, c.from, c.to);
                        (c.s, c.shift, c.aside) = (BLOCK - c.s, 0.0, 0.0);
                        p = c.on_lane(c.s, 0.0);
                    }
                }
            }
        }
        let went = p - old;
        if went.length_squared() > 1e-6 {
            let yaw = went.x.atan2(went.y);
            let off = (yaw - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            c.yaw += off * (1.0 - (-14.0 * dt).exp());
        }
        c.pos = p + c.slip;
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
    pub fn at_hand(&self, p: Vec2, reach: f32) -> Option<(f32, usize)> {
        let gap = |c: &Car| self.hull(0, c).gap(p);
        self.cars.iter().enumerate().filter(|(_, c)| c.speed < 3.0).map(|(k, c)| (gap(c), k)).filter(|g| g.0 < reach).min_by(|a, b| a.0.total_cmp(&b.0))
    }

    fn hull(&self, k: usize, c: &Car) -> Hull {
        Hull::new(Owner::Traffic(k), Vec3::new(c.pos.x, terrain_height(c.pos.x, c.pos.y), c.pos.y), c.yaw, c.body, c.top, c.velocity()).shaped((c.mesh, c.scale))
    }

    pub fn list_hulls(&self, world: &mut World) {
        for (k, c) in self.cars.iter().enumerate() {
            world.add_hull(self.hull(k, c));
        }
    }

    /// Position and pitch of the closest running engine.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32, f32)> {
        let at = |c: &Car| Vec3::new(c.pos.x, 0.6, c.pos.y);
        self.cars.iter().min_by(|a, b| at(a).distance_squared(ear).total_cmp(&at(b).distance_squared(ear))).map(|c| (at(c), 0.16 + 0.018 * c.speed, 0.60 + 0.045 * c.speed))
    }

    pub fn render(&self, renderer: &mut Renderer, eye: Vec3) {
        if !self.on {
            return;
        }
        for c in &self.cars {
            let p = c.parked(0);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(c.scale), glam::Quat::from_rotation_y(c.yaw), p.pos);
            renderer.submit(c.mesh, InstanceRaw::new(m, c.tint), p.pos + Vec3::Y * 0.8, c.body.2 + 1.0);
            if c.is_motorcycle() {
                let seat = glam::Quat::from_rotation_y(c.yaw) * Vec3::new(0.0, 0.80, -0.14);
                submit_passerby(renderer, &SoldierPose { ground: p.pos + seat, seated: true, ..empty_handed(c.yaw, 0.0) }, &c.rider);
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
                if x < 0 || z < 0 || x > 13 || z > 13 {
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
        let half = crate::game::vehicles::streets::width(from, to);
        let post = point(to) - d * (road_half(to, from, to) + 0.9) + right_of(d) * (half + 0.9);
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
    use crate::game::vehicles::streets::width;

    const DT: f32 = 1.0 / 30.0;
    const START: Vec2 = Vec2::new(32.0, 96.0);

    fn city() -> (World, Traffic) {
        set_ground_profile(GroundProfile::BigCity);
        let mut t = Traffic::default();
        t.reset(true);
        (World::generate(MapId::BigCity), t)
    }

    fn step(t: &mut Traffic, world: &mut World, more: &[Hull]) {
        t.update(DT, START, world);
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
        for to in [(7, 8), (4, 4), (9, 5), (1, 1)] {
            for t in 0..400 {
                let open = neighbours(to).filter(|&n| green(t as f32 * 0.25, n, to) > 0.0).count();
                assert!(open <= 1);
            }
            assert!(neighbours(to).all(|n| (0..400).any(|t| green(t as f32 * 0.25, n, to) > 3.0)), "{to:?} never opens");
        }
    }

    #[test]
    fn cars_flow_without_crashing_or_leaving_the_road() {
        let (mut world, mut t) = city();
        let (mut crashes, mut moved, mut turns) = (0, 0.0, 0);
        let mut longest = 0.0f32;
        for k in 0..(240.0 / DT) as usize {
            let before = t.cars.iter().filter(|c| c.bend.is_some()).count();
            step(&mut t, &mut world, &[]);
            turns += (t.cars.iter().filter(|c| c.bend.is_some()).count() > before) as u32;
            moved += t.cars.iter().map(|c| c.speed * DT).sum::<f32>();
            for c in &t.cars {
                longest = longest.max(c.waiting);
                let solid = world.resolve_circle(c.pos, 0.95).distance(c.pos);
                assert!(solid < 0.05, "car {} in something solid at {} ({:?} to {:?})", c.id, c.pos, c.from, c.to);
            }
            for a in 0..world.hulls.len() {
                for b in a + 1..world.hulls.len() {
                    if overlap(&world.hulls[a], &world.hulls[b], 0.15) {
                        crashes += 1;
                        if crashes < 6 {
                            let show = |c: &Car| println!("  {:?}>{:?}>{:?} s {:.1} shift {:.1}/{:.1} v {:.1} wait {:.1} q {} bend {}", c.from, c.to, c.next, c.s, c.shift, c.aside, c.speed, c.waiting, c.queued, c.bend.is_some());
                            println!("crash at {:.1} s: {:.1} {:.1}", k as f32 * DT, world.hulls[a].xz(), world.hulls[b].xz());
                            show(&t.cars[a]);
                            show(&t.cars[b]);
                        }
                    }
                }
            }
        }
        println!("{} cars, {moved:.0} m, {turns} turns, longest wait {longest:.0} s", t.cars.len());
        assert!(t.cars.len() >= CARS - 3, "only {} cars", t.cars.len());
        assert_eq!(crashes, 0);
        assert!(moved > 240.0 * CARS as f32 * 2.0, "they went {moved} m");
        assert!(turns > 40);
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
                    t.appear(START, &world);
                }
            }
            let c = &mut t.cars[0];
            // From one crossing to the next, close to the start
            (c.from, c.to, c.next, c.bend) = ((7, 8), (7, 7), (7, 6), None);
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
            (c.from, c.to, c.next, c.bend) = ((7, 8), (7, 7), (7, 6), None);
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
        assert!(width((7, 8), (7, 7)) > 5.0);
    }
}
