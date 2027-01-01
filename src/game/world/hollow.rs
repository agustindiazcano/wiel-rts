//! HOLLOW STATION: a research station buried under the LV-2 refinery. Rooms that touch each other,
//! with a wall between them and a door or an arch in it, and under them the dig that woke the hive.
//! The plan below is the only description: the mesh, the walls that stop people and bullets, the
//! ceilings and the doors come from it.

use glam::{Quat, Vec2, Vec3};
use wiel_engine::math::Aabb;

use super::city::push_raw;
use super::refinery::Set;
use super::World;
use crate::game::barriers::{Opening, OpeningState};
use crate::game::ids::{MapId, MeshId};

pub const ARENA: f32 = 54.0;
const FRAC_PI_2: f32 = std::f32::consts::FRAC_PI_2;
const PI: f32 = std::f32::consts::PI;
/// Half the thickness of a wall.
pub const THICK: f32 = 0.15;
/// Half the hole that a door leaves in a wall, with its frame, and its height.
pub const DOOR: f32 = 1.52;
pub const DOOR_H: f32 = 2.82;
/// The same of an arch.
pub const ARCH: f32 = 2.0;
/// Height of a ceiling slab, more than what a bullet goes through in a step.
const SLAB: f32 = 0.6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Style {
    Hall,
    Quarters,
    Works,
    Lab,
    Lift,
    /// Dug in the rock and covered with resin.
    Dig,
}

pub struct Room {
    pub name: &'static str,
    pub min: Vec2,
    pub max: Vec2,
    pub h: f32,
    pub style: Style,
}

impl Room {
    pub fn holds(&self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    pub fn middle(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }
}

const fn room(name: &'static str, x: (f32, f32), z: (f32, f32), h: f32, style: Style) -> Room {
    Room { name, min: Vec2::new(x.0, z.0), max: Vec2::new(x.1, z.1), h, style }
}

pub const WATCH: usize = 0;
pub const LIFT: usize = 4;
pub const WEST_HALL: usize = 5;
pub const TUNNEL: usize = 13;
pub const HOLLOW: usize = 14;

pub const ROOMS: [Room; 16] = [
    room("WATCH ROOM", (-6.0, 6.0), (36.0, 46.0), 3.4, Style::Quarters),
    room("SOUTH HALL", (-28.0, 28.0), (31.0, 36.0), 3.4, Style::Hall),
    room("BARRACKS", (-28.0, -10.0), (36.0, 48.0), 3.4, Style::Quarters),
    room("ARMORY", (10.0, 24.0), (36.0, 46.0), 3.4, Style::Quarters),
    room("LIFT", (28.0, 36.0), (30.0, 37.0), 5.0, Style::Lift),
    room("WEST HALL", (-28.0, -23.0), (-8.0, 31.0), 3.4, Style::Hall),
    room("EAST HALL", (23.0, 28.0), (-8.0, 31.0), 3.4, Style::Hall),
    room("GENERATOR", (-23.0, -4.0), (12.0, 31.0), 6.0, Style::Works),
    room("LABORATORY", (-4.0, 23.0), (12.0, 31.0), 4.6, Style::Lab),
    room("CONTROL ROOM", (-23.0, -4.0), (-8.0, 12.0), 3.8, Style::Quarters),
    room("CONTAINMENT", (-4.0, 23.0), (-8.0, 12.0), 6.6, Style::Lab),
    room("NORTH HALL", (-28.0, 28.0), (-13.0, -8.0), 3.4, Style::Hall),
    room("AIRLOCK", (-4.0, 4.0), (-20.0, -13.0), 3.6, Style::Lift),
    room("DIG", (-5.0, 5.0), (-34.0, -20.0), 4.8, Style::Dig),
    room("THE HOLLOW", (-20.0, 20.0), (-50.0, -34.0), 9.0, Style::Dig),
    room("BURROW", (14.0, 20.0), (-34.0, -13.0), 4.2, Style::Dig),
];

/// What opens a door.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    /// Whoever comes.
    Hand,
    /// Locked until the generator runs.
    Power,
    /// Locked until the quarantine is lifted.
    Quarantine,
    /// Locked until the way out is the only thing left.
    Escape,
    /// Nothing: there is no door.
    Arch,
}

#[derive(Copy, Clone, Debug)]
pub struct Way {
    pub at: Vec2,
    /// The wall runs along X.
    pub along_x: bool,
    pub gate: Gate,
    /// Written over it.
    pub sign: &'static str,
}

const fn way(x: f32, z: f32, along_x: bool, gate: Gate, sign: &'static str) -> Way {
    Way { at: Vec2::new(x, z), along_x, gate, sign }
}

pub const WAYS: [Way; 20] = [
    way(0.0, 36.0, true, Gate::Hand, "WATCH ROOM"),
    way(-19.0, 36.0, true, Gate::Hand, "BARRACKS"),
    way(17.0, 36.0, true, Gate::Power, "ARMORY"),
    way(28.0, 33.5, false, Gate::Escape, "LIFT"),
    way(-25.5, 31.0, true, Gate::Arch, ""),
    way(25.5, 31.0, true, Gate::Quarantine, "EAST HALL"),
    way(-23.0, 21.5, false, Gate::Hand, "GENERATOR"),
    way(-23.0, 2.0, false, Gate::Power, "CONTROL ROOM"),
    way(-4.0, 21.5, false, Gate::Quarantine, "LABORATORY"),
    way(-4.0, 2.0, false, Gate::Quarantine, "CONTAINMENT"),
    way(23.0, 21.5, false, Gate::Quarantine, "LABORATORY"),
    way(23.0, 2.0, false, Gate::Quarantine, "CONTAINMENT"),
    way(9.5, 12.0, true, Gate::Quarantine, "CONTAINMENT"),
    way(-25.5, -8.0, true, Gate::Quarantine, "NORTH HALL"),
    way(25.5, -8.0, true, Gate::Quarantine, "NORTH HALL"),
    way(0.0, -13.0, true, Gate::Quarantine, "AIRLOCK"),
    way(0.0, -20.0, true, Gate::Quarantine, "DIG SITE"),
    way(0.0, -34.0, true, Gate::Arch, ""),
    way(17.0, -34.0, true, Gate::Arch, ""),
    way(17.0, -13.0, true, Gate::Escape, "SURVEY TUNNEL"),
];

impl Way {
    pub fn half(&self) -> f32 {
        if self.gate == Gate::Arch { ARCH } else { DOOR }
    }

    /// Height of the hole.
    pub fn top(&self) -> f32 {
        if self.gate == Gate::Arch { 3.0 } else { DOOR_H }
    }

    pub fn point(&self) -> Vec3 {
        Vec3::new(self.at.x, 0.0, self.at.y)
    }
}

/// Stretch of a wall seen from inside a room: its ends, from left to right, and where it looks.
#[derive(Copy, Clone, Debug)]
pub struct Piece {
    pub a: Vec2,
    pub b: Vec2,
    pub inward: Vec2,
    /// Height where it starts: 0, or the top of the hole under it.
    pub from: f32,
}

/// The four walls of a room, with holes where the ways are.
pub fn walls(r: &Room) -> Vec<Piece> {
    let mut out = Vec::new();
    let (lo, hi) = (r.min, r.max);
    for (a, b, inward) in [
        (lo, Vec2::new(hi.x, lo.y), Vec2::Y),
        (Vec2::new(lo.x, hi.y), hi, Vec2::NEG_Y),
        (lo, Vec2::new(lo.x, hi.y), Vec2::X),
        (Vec2::new(hi.x, lo.y), hi, Vec2::NEG_X),
    ] {
        let along = (b - a).normalize();
        let mut holes: Vec<(f32, &Way)> = WAYS
            .iter()
            .filter(|w| w.along_x == (along.x > 0.5) && (w.at - a).dot(inward).abs() < 0.01)
            .map(|w| ((w.at - a).dot(along), w))
            .filter(|(u, _)| *u > 0.0 && *u < a.distance(b))
            .collect();
        holes.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut from = 0.0;
        for (u, w) in holes {
            out.push(Piece { a: a + along * from, b: a + along * (u - w.half()), inward, from: 0.0 });
            out.push(Piece { a: a + along * (u - w.half()), b: a + along * (u + w.half()), inward, from: w.top() });
            from = u + w.half();
        }
        out.push(Piece { a: a + along * from, b, inward, from: 0.0 });
    }
    out
}

/// Room that holds `p`.
pub fn room_at(p: Vec2) -> Option<usize> {
    ROOMS.iter().position(|r| r.holds(p))
}

/// Where the player and the squad start, and where they look.
pub const START: Vec2 = Vec2::new(0.0, 42.0);
pub const START_YAW: f32 = PI;
/// Marines that hold out in the armory.
pub const SURVIVORS: [Vec2; 2] = [Vec2::new(15.0, 42.5), Vec2::new(19.0, 42.5)];

/// Panel that is worked by hand, and where it looks.
pub const POWER_SWITCH: (Vec2, f32) = (Vec2::new(-13.5, 29.9), PI);
pub const QUARANTINE_SWITCH: (Vec2, f32) = (Vec2::new(-13.5, -6.9), 0.0);
/// Pedestal of what the company dug up.
pub const CORE: Vec2 = Vec2::new(0.0, -43.0);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LampKind {
    Industrial,
    Emergency,
}

#[derive(Clone, Copy)]
pub struct Lamp {
    pub pos: Vec3,
    pub room: usize,
    pub kind: LampKind,
    pub failed: bool,
}

fn west_lamps() -> impl Iterator<Item = Lamp> {
    use LampKind::{Emergency, Industrial};
    [
        (-25.90, 3.19, 28.35, Industrial, false),
        (-25.73, 3.19, 23.45, Industrial, true),
        (-25.14, 3.19, 16.00, Industrial, false),
        (-25.85, 3.19,  8.35, Industrial, false),
        (-25.18, 3.19, -2.40, Industrial, false),
        (-27.61, 2.27, 25.75, Emergency, false),
        (-23.40, 2.66, 20.10, Emergency, false),
        (-27.61, 2.33, 12.15, Emergency, false),
        (-23.40, 2.61,  3.12, Emergency, false),
        (-27.61, 2.27, -5.84, Emergency, false),
    ].into_iter().map(|(x, y, z, kind, failed)| Lamp { pos: Vec3::new(x, y, z), room: WEST_HALL, kind, failed })
}

pub fn lamps() -> impl Iterator<Item = Lamp> {
    ROOMS.iter().enumerate().filter(|(k, r)| *k != WEST_HALL && r.style != Style::Dig).flat_map(|(room, r)| {
        let size = r.max - r.min;
        let n = (size / 10.0).round().max(Vec2::ONE);
        (0..n.x as i32 * n.y as i32).map(move |i| {
            let offset = ((room as i32 * 5 + i * 7) % 9 - 4) as f32 * 0.045;
            let u = (i % n.x as i32) as f32 + 0.5 + offset;
            let v = (i / n.x as i32) as f32 + 0.5 - offset;
            let p = r.min + size * Vec2::new(u, v) / n;
            let emergency = (i + room as i32) % 3 == 0;
            Lamp {
                pos: Vec3::new(p.x, r.h - 0.22, p.y),
                room,
                kind: if emergency { LampKind::Emergency } else { LampKind::Industrial },
                failed: !emergency && (i + room as i32 * 3) % 11 == 4,
            }
        })
    }).chain(west_lamps())
}

/// Steam outlets in the service run, shared by the modeled hardware and the plume.
pub const SERVICE_OUTLETS: [(Vec3, Vec3); 2] = [
    (Vec3::new(-26.66, 2.62, 16.92), Vec3::new(0.42, -0.85, 0.28)),
    (Vec3::new(-23.76, 2.77, 27.02), Vec3::new(-0.62, -0.69, -0.20)),
];

/// The resin and the core faintly glow.
pub const GLOWS: [(Vec3, [f32; 3]); 9] = [
    (Vec3::new(-3.4, 1.2, -25.0), [0.35, 1.0, 0.45]),
    (Vec3::new(3.6, 2.4, -31.0), [0.35, 1.0, 0.45]),
    (Vec3::new(-15.5, 1.6, -38.0), [0.30, 0.95, 0.50]),
    (Vec3::new(15.5, 2.0, -45.0), [0.30, 0.95, 0.50]),
    (Vec3::new(-10.0, 1.2, -48.0), [0.55, 0.95, 0.25]),
    (Vec3::new(9.0, 1.2, -37.0), [0.55, 0.95, 0.25]),
    (Vec3::new(0.0, 2.6, -43.0), [0.25, 0.75, 1.0]),
    (Vec3::new(18.4, 1.4, -28.0), [0.35, 1.0, 0.45]),
    (Vec3::new(15.4, 2.2, -18.0), [0.35, 1.0, 0.45]),
];

/// Holes where creatures come out: place and room.
pub const VENTS: [(f32, f32, usize); 26] = [
    (-20.0, 32.2, 1), (9.0, 32.2, 1), (22.0, 32.2, 1),
    (-26.8, 13.0, 5), (-26.8, -3.0, 5), (-26.8, 27.0, 5),
    (26.8, 27.0, 6), (26.8, 12.0, 6), (26.8, -4.0, 6),
    (-21.6, 14.0, 7), (-6.0, 13.6, 7),
    (21.6, 29.4, 8), (-2.4, 29.4, 8), (1.0, 13.4, 8),
    (-21.6, 10.6, 9), (-6.0, 10.6, 9),
    (21.6, 10.4, 10), (21.6, -6.6, 10), (-2.4, -6.6, 10),
    (-12.0, -11.8, 11), (10.0, -11.8, 11),
    (-18.0, -47.8, 14), (18.0, -47.8, 14), (-18.0, -36.2, 14), (6.0, -48.4, 14),
    (18.6, -24.0, 15),
];

/// Hole `k`: the point in front of it, and the way out of its wall.
pub fn hole(k: usize) -> (Vec2, Vec2) {
    let (x, z, room) = VENTS[k];
    let (p, r) = (Vec2::new(x, z), &ROOMS[room]);
    let sides = [(p.y - r.min.y, Vec2::Y), (r.max.y - p.y, Vec2::NEG_Y), (p.x - r.min.x, Vec2::X), (r.max.x - p.x, Vec2::NEG_X)];
    let out = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("four sides").1;
    (p, out)
}

/// Creatures that already sleep in a place when the squad arrives. Each group shares a nest.
pub const SLEEPERS: [(f32, f32, u8); 17] = [
    (-26.5, 9.0, 0),
    (-19.0, 26.5, 0), (-8.5, 16.0, 0),
    (4.0, 26.0, 1), (19.6, 19.6, 1), (12.0, 28.0, 1),
    (3.5, -4.0, 1), (17.0, 2.0, 1), (12.0, -5.0, 1),
    (18.0, -10.5, 1), (-16.0, -10.5, 1),
    (-3.0, -30.0, 2),
    (-13.0, -41.0, 2), (13.0, -42.0, 2), (-7.0, -47.0, 2), (8.0, -47.0, 2), (0.0, -47.5, 2),
];

fn unseen(s: &mut Set, aabb: Aabb) {
    let p = Vec3::new((aabb.min.x + aabb.max.x) * 0.5, 0.0, (aabb.min.z + aabb.max.z) * 0.5);
    push_raw(&mut s.props, MeshId::Box, p, Quat::IDENTITY, Vec3::ZERO, [0.0; 4], Some(aabb), true, 0.0, Vec3::ZERO);
}

fn furnish(s: &mut Set) {
    use MeshId::*;
    let v = |x: f32, z: f32| Vec2::new(x, z);
    let (white, dim, warm) = ([1.0f32; 3], [0.72, 0.76, 0.80], [0.86, 0.80, 0.72]);
    let lab = Vec3::new(2.4, 1.1, 0.9);
    let desk = Vec3::new(2.2, 1.45, 0.75);
    let shelf = Vec3::new(2.0, 2.0, 0.55);
    // Watch room: where the squad comes to
    s.solid(ScreenDesk, v(0.0, 45.2), PI, white, desk);
    s.solid(ScreenDesk, v(-2.9, 45.2), PI, white, desk);
    s.solid(Bunk, v(-5.0, 38.2), 0.0, dim, Vec3::new(1.0, 1.7, 2.0));
    for k in 0..4 {
        s.solid(Locker, v(5.5, 37.9 + 0.66 * k as f32), -FRAC_PI_2, dim, Vec3::new(0.6, 1.9, 0.55));
    }
    s.solid(Crate, v(4.7, 44.7), 0.2, warm, Vec3::splat(1.0));
    // Barracks
    for k in 0..5 {
        s.solid(Bunk, v(-26.6 + 2.5 * k as f32, 46.6), 0.0, dim, Vec3::new(1.0, 1.7, 2.0));
    }
    for k in 0..6 {
        s.solid(Locker, v(-27.4, 37.6 + 0.66 * k as f32), FRAC_PI_2, dim, Vec3::new(0.6, 1.9, 0.55));
    }
    s.solid(MedBed, v(-11.4, 45.0), 0.0, white, Vec3::new(0.9, 0.7, 2.1));
    s.solid(MedBed, v(-11.4, 41.6), 0.0, white, Vec3::new(0.9, 0.7, 2.1));
    s.solid(FilingCabinet, v(-15.0, 47.5), PI, dim, Vec3::new(0.46, 1.32, 0.62));
    // Armory
    for x in [12.2f32, 14.6, 19.4, 21.8] {
        s.solid(GunRack, v(x, 45.4), PI, white, Vec3::new(2.0, 1.9, 0.5));
    }
    s.solid(AmmoStack, v(11.8, 38.4), FRAC_PI_2, dim, Vec3::new(2.4, 1.3, 1.5));
    s.solid(Shelf, v(23.5, 41.0), -FRAC_PI_2, white, shelf);
    // Halls: what somebody left on the way out
    for (x, z, yaw) in [(-9.0f32, 35.1, 0.3f32), (-7.8, 35.3, 0.0), (12.0, 31.9, 0.1), (-27.2, 18.0, 0.2), (-27.1, 16.8, 0.0), (23.9, 6.2, 0.1), (27.1, 17.0, 0.4), (-8.0, -12.2, 0.2), (6.6, -8.8, 0.0)] {
        super::push_prop(&mut s.props, Crate, v(x, z), yaw, Vec3::ONE, [warm[0], warm[1], warm[2], 1.0], Some(Vec3::splat(1.1)), false);
    }
    for (x, z) in [(-4.6f32, 31.9f32), (-23.8, 25.8), (23.8, 15.0), (12.5, -12.2), (13.4, -12.3)] {
        super::push_prop(&mut s.props, Barrel, v(x, z), 0.0, Vec3::ONE, [0.55, 0.60, 0.62, 1.0], Some(Vec3::new(0.85, 1.1, 0.85)), true);
    }
    // Generator
    s.solid(Reactor, v(-13.5, 21.5), 0.0, white, Vec3::new(3.0, 2.7, 3.0));
    s.solid(HollowPanel, POWER_SWITCH.0, POWER_SWITCH.1, white, Vec3::new(1.6, 1.5, 0.7));
    for x in [-21.4f32, -18.8] {
        s.solid(Generator, v(x, 28.6), 0.0, dim, Vec3::new(1.8, 1.7, 2.8));
    }
    s.solid(Shelf, v(-10.0, 12.6), 0.0, white, shelf);
    s.solid(Shelf, v(-12.2, 12.6), 0.0, white, shelf);
    // Laboratory
    for (x, z) in [(3.0f32, 22.5f32), (9.5, 22.5), (16.0, 22.5), (3.0, 17.0), (16.0, 17.0), (3.0, 28.0), (9.5, 28.0), (16.0, 28.0)] {
        s.solid(LabStation, v(x, z), if z > 25.0 { PI } else { 0.0 }, white, lab);
    }
    s.solid(FilingCabinet, v(-3.4, 25.5), FRAC_PI_2, dim, Vec3::new(0.46, 1.32, 0.62));
    s.solid(FilingCabinet, v(-3.4, 26.1), FRAC_PI_2, dim, Vec3::new(0.46, 1.32, 0.62));
    // Control room, that looks at the containment
    s.solid(HollowPanel, QUARANTINE_SWITCH.0, QUARANTINE_SWITCH.1, white, Vec3::new(1.6, 1.5, 0.7));
    for (x, z, yaw) in [(-17.0f32, -2.4f32, PI), (-10.0, -2.4, PI), (-17.0, 5.0, 0.0), (-10.0, 5.0, 0.0), (-13.5, 5.0, 0.0)] {
        s.solid(ScreenDesk, v(x, z), yaw, white, desk);
    }
    s.solid(Shelf, v(-13.5, 11.4), PI, white, shelf);
    // Containment: tanks in two rows, some of them broken from inside
    for (k, &(x, z)) in TANKS.iter().enumerate() {
        let mesh = if BROKEN.contains(&k) { HollowTankBroken } else { HollowTank };
        s.solid(mesh, v(x, z), if z > 2.0 { PI } else { 0.0 }, white, Vec3::new(2.0, 3.6, 2.0));
    }
    // The dig
    s.solid(HollowPlinth, CORE, 0.0, white, Vec3::new(1.7, 1.0, 1.7));
    let egg = Vec3::new(1.4, 1.0, 1.4);
    for (x, z) in [(-9.0f32, -39.0f32), (-11.5, -44.5), (-6.0, -36.8), (10.5, -39.0), (7.0, -45.6), (12.0, -47.4), (-15.8, -46.5), (3.0, -30.4), (-14.8, -35.8)] {
        s.solid(AlienEgg, v(x, z), x * 1.7, white, egg);
    }
}

/// Specimen tanks, and those that are open.
pub const TANKS: [(f32, f32); 8] = [(1.5, -3.5), (6.5, -3.5), (14.0, -3.5), (19.0, -3.5), (1.5, 7.5), (5.5, 7.5), (14.5, 7.5), (19.0, 7.5)];
pub const BROKEN: [usize; 3] = [1, 4, 7];

pub(super) fn generate() -> World {
    let mut s = Set::with_capacity(320);
    // One mesh for each kind of place: the ground is drawn as the terrain of the map.
    let mid = 5.0;
    s.at(MeshId::HollowWalls, Vec2::ZERO, 0.0, [1.0; 3], mid, 75.0);
    s.at(MeshId::HollowDig, Vec2::ZERO, 0.0, [1.0; 3], mid, 75.0);
    let roof = s.props.len();
    s.at(MeshId::HollowCeiling, Vec2::ZERO, 0.0, [1.0; 3], mid, 75.0);

    let mut overhead = Vec::with_capacity(ROOMS.len() + WAYS.len());
    for r in &ROOMS {
        for p in walls(r) {
            let (lo, hi) = (p.a.min(p.b) - THICK, p.a.max(p.b) + THICK);
            // A hole is as wide as it says: only the thickness of the wall goes out.
            let along = (p.b - p.a).normalize().abs();
            let (lo, hi) = (lo + along * THICK, hi - along * THICK);
            let aabb = Aabb { min: Vec3::new(lo.x, p.from, lo.y), max: Vec3::new(hi.x, r.h, hi.y) };
            if p.from == 0.0 {
                unseen(&mut s, aabb);
            } else {
                overhead.push(aabb);
            }
        }
        overhead.push(Aabb { min: Vec3::new(r.min.x, r.h, r.min.y), max: Vec3::new(r.max.x, r.h + SLAB, r.max.y) });
    }
    furnish(&mut s);

    let mut world = World::finalize(s.props, ARENA, MapId::Hollow, [1.0; 4]);
    world.roof = Some(roof);
    world.overhead = overhead;
    for w in WAYS.iter().filter(|w| w.gate != Gate::Arch) {
        let mut door = Opening::scifi_door(w.point(), if w.along_x { 0.0 } else { FRAC_PI_2 });
        door.state = if w.gate == Gate::Hand { OpeningState::Closed } else { OpeningState::Locked };
        world.barriers.push(door);
    }
    world
}

/// Doors in the order of the barriers of the map.
pub fn doors() -> impl Iterator<Item = &'static Way> {
    WAYS.iter().filter(|w| w.gate != Gate::Arch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    fn station() -> World {
        set_ground_profile(GroundProfile::Town);
        World::generate(MapId::Hollow)
    }

    #[test]
    fn rooms_do_not_overlap_and_every_way_joins_two() {
        for (i, a) in ROOMS.iter().enumerate() {
            for b in &ROOMS[i + 1..] {
                let (lo, hi) = (a.min.max(b.min), a.max.min(b.max));
                assert!(lo.x >= hi.x || lo.y >= hi.y, "{} and {}", a.name, b.name);
            }
        }
        for w in &WAYS {
            let out = if w.along_x { Vec2::Y } else { Vec2::X };
            let (a, b) = (room_at(w.at + out), room_at(w.at - out));
            assert!(a.is_some() && b.is_some() && a != b, "{:?}", w);
        }
    }

    #[test]
    fn with_the_doors_open_everything_can_be_reached() {
        let mut world = station();
        world.barriers.list.iter_mut().for_each(|d| d.state = OpeningState::Open);
        let mut nav = Nav::new(&world);
        let spots = VENTS.iter().map(|v| Vec2::new(v.0, v.1)).chain(SLEEPERS.iter().map(|v| Vec2::new(v.0, v.1))).chain(SURVIVORS);
        let places = [POWER_SWITCH.0 - Vec2::Y * 1.4, QUARANTINE_SWITCH.0 + Vec2::Y * 1.4, CORE + Vec2::Y * 1.8, ROOMS[LIFT].middle()];
        for from in spots.chain(places) {
            assert!(world.resolve_circle(from, 0.42).distance(from) < 0.05, "{from} is inside something");
            let mut p = from;
            for _ in 0..3000 {
                p = world.resolve_circle(p + nav.steer(p, START) * 0.1, 0.42);
            }
            assert!(p.distance(START) < 2.0, "from {from}: stuck at {p}");
        }
    }

    #[test]
    fn locked_doors_keep_the_rest_of_the_station_apart() {
        let world = station();
        let mut nav = Nav::new(&world);
        // Laboratory, core, lift and armory
        let far = [ROOMS[8].middle(), CORE, ROOMS[LIFT].middle(), ROOMS[3].middle()];
        assert_eq!(nav.cut_off(far.into_iter(), START), far.len());
    }

    #[test]
    fn a_shut_door_leaves_no_slit() {
        let world = station();
        for w in WAYS.iter().filter(|w| w.gate != Gate::Arch) {
            let (along, across) = if w.along_x { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
            for i in -20..=20 {
                for y in [0.3f32, 1.5, 2.45, 2.7] {
                    let at = w.point() + along * (i as f32 * 0.1) + Vec3::Y * y;
                    for from in [at - across * 0.7, at + across * 0.7 + along * 0.3] {
                        let to = 2.0 * at - from;
                        assert!(!world.in_sight(from, to), "{}: from {from} to {to}", w.sign);
                    }
                }
            }
        }
    }

    #[test]
    fn ceilings_and_lintels_stop_bullets_and_doorways_let_them_through() {
        let mut world = station();
        for r in &ROOMS {
            let p = r.middle() + Vec2::new(0.3, if r.name == "THE HOLLOW" { 5.0 } else { 2.0 });
            let at = Vec3::new(p.x, 1.5, p.y);
            if let Some((t, _)) = world.trace(at, Vec3::Y, 30.0) {
                assert!((t - (r.h - 1.5)).abs() < 0.01, "{}: {t}", r.name);
            } else {
                panic!("{} has no ceiling", r.name);
            }
        }
        // Through the arch, and into the wall over it
        let from = Vec3::new(-25.5, 1.5, 33.0);
        assert!(world.trace(from, Vec3::NEG_Z, 6.0).is_none());
        assert!(world.trace(from + Vec3::Y * 1.7, Vec3::NEG_Z, 6.0).is_some());
        // The door of the watch room, closed and open
        let from = Vec3::new(0.0, 1.5, 38.5);
        assert!(world.trace(from, Vec3::NEG_Z, 5.0).is_some());
        world.barriers.list[0].state = OpeningState::Open;
        assert!(world.trace(from, Vec3::NEG_Z, 5.0).is_none());
    }
}
