//! THE VAULT: what HOLLOW STATION was dug to reach. Tubes and halls that somebody built before there
//! were people, and under them the caves where the hive keeps its queen. As on HOLLOW STATION, the
//! plan below is the only description: meshes, walls, ceilings and gates come from it.

use glam::{Quat, Vec2, Vec3};
use wiel_engine::math::Aabb;

use super::city::push_raw;
use super::refinery::Set;
use super::World;
use crate::game::barriers::{Opening, OpeningState};
use crate::game::ids::{MapId, MeshId};

pub const ARENA: f32 = 120.0;
const PI: f32 = std::f32::consts::PI;
/// Half the thickness of a wall.
pub const THICK: f32 = 0.2;
const SLAB: f32 = 0.6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Style {
    /// Ribbed tube with strips of light. It runs along Z, and its ways are at its ends.
    Tube,
    /// Cave. It runs along Z too.
    Cave,
    /// Cave with a walkway over nothing.
    Chasm,
    /// Hall of cut stone.
    Stone,
    Lift,
    /// Rock around, and the sky above.
    Open,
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

    /// Built along the arch of a vault instead of with flat walls.
    #[cfg(test)]
    pub fn arched(&self) -> bool {
        matches!(self.style, Style::Tube | Style::Cave | Style::Chasm)
    }
}

const fn room(name: &'static str, x: (f32, f32), z: (f32, f32), h: f32, style: Style) -> Room {
    Room { name, min: Vec2::new(x.0, z.0), max: Vec2::new(x.1, z.1), h, style }
}

pub const LIFT: usize = 3;
pub const STEAM: usize = 4;
pub const SPAN: usize = 8;
pub const GROTTO: usize = 9;
pub const HANDS: usize = 11;
pub const LANDING: usize = 13;

pub const ROOMS: [Room; 14] = [
    room("THE DROP", (-14.0, 14.0), (62.0, 84.0), 14.0, Style::Cave),
    room("OLD TUBE", (-6.0, 6.0), (22.0, 62.0), 7.0, Style::Tube),
    room("CROSSING", (-16.0, 16.0), (2.0, 22.0), 9.0, Style::Stone),
    room("LIFT", (16.0, 26.0), (7.0, 17.0), 6.0, Style::Lift),
    room("STEAM HALL", (26.0, 54.0), (-6.0, 26.0), 10.0, Style::Stone),
    room("SOUTH MAIN", (34.0, 46.0), (26.0, 62.0), 7.0, Style::Tube),
    room("CISTERN", (54.0, 78.0), (0.0, 22.0), 8.0, Style::Stone),
    room("LONG GALLERY", (34.0, 46.0), (-40.0, -6.0), 7.0, Style::Tube),
    room("BROKEN SPAN", (30.0, 50.0), (-62.0, -40.0), 12.0, Style::Chasm),
    room("DROWNED GROTTO", (-70.0, -46.0), (30.0, 56.0), 10.0, Style::Cave),
    room("THE CRACK", (-62.5, -55.5), (4.0, 30.0), 4.6, Style::Cave),
    room("HALL OF HANDS", (-82.0, -42.0), (-36.0, 4.0), 16.0, Style::Stone),
    room("STONE BRIDGE", (-70.0, -48.0), (-80.0, -36.0), 12.0, Style::Chasm),
    room("LANDING", (-82.0, -36.0), (-118.0, -80.0), 13.0, Style::Open),
];

/// What opens a gate.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Gate {
    /// There is none.
    Arch,
    LiftIn,
    LiftOut,
    /// The steam that moves it has to reach it.
    Steam,
    /// The queen has to be dead.
    Queen,
}

#[derive(Copy, Clone, Debug)]
pub struct Way {
    pub at: Vec2,
    /// The wall runs along X.
    pub along_x: bool,
    pub gate: Gate,
    pub half: f32,
    pub top: f32,
}

/// Half the width of a gate, and its height.
pub const GATE: (f32, f32) = (2.2, 3.9);

const fn arch(x: f32, z: f32, along_x: bool, half: f32, top: f32) -> Way {
    Way { at: Vec2::new(x, z), along_x, gate: Gate::Arch, half, top }
}

const fn gate(x: f32, z: f32, along_x: bool, gate: Gate) -> Way {
    Way { at: Vec2::new(x, z), along_x, gate, half: GATE.0, top: GATE.1 }
}

pub const WAYS: [Way; 12] = [
    arch(0.0, 62.0, true, 2.8, 4.6),
    arch(0.0, 22.0, true, 2.8, 4.6),
    gate(16.0, 12.0, false, Gate::LiftIn),
    gate(26.0, 12.0, false, Gate::LiftOut),
    arch(40.0, 26.0, true, 2.8, 4.6),
    arch(54.0, 11.0, false, 2.8, 4.6),
    gate(40.0, -6.0, true, Gate::Steam),
    arch(40.0, -40.0, true, 2.8, 4.6),
    arch(-59.0, 30.0, true, 1.7, 3.2),
    arch(-59.0, 4.0, true, 1.7, 3.2),
    gate(-59.0, -36.0, true, Gate::Queen),
    arch(-59.0, -80.0, true, 2.8, 4.6),
];

impl Way {
    pub fn point(&self) -> Vec3 {
        Vec3::new(self.at.x, 0.0, self.at.y)
    }
}

/// Half the width of the walkway of a chasm, and its middle.
pub const WALK: f32 = 3.4;

pub fn walkway(r: &Room) -> f32 {
    WAYS.iter().find(|w| w.along_x && w.at.x > r.min.x && w.at.x < r.max.x && (w.at.y - r.max.y).abs() < 0.01).map_or(r.middle().x, |w| w.at.x)
}

/// Where the floor of BROKEN SPAN gives way.
pub const BREAK: f32 = -47.0;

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
            out.push(Piece { a: a + along * from, b: a + along * (u - w.half), inward, from: 0.0 });
            out.push(Piece { a: a + along * (u - w.half), b: a + along * (u + w.half), inward, from: w.top });
            from = u + w.half;
        }
        out.push(Piece { a: a + along * from, b, inward, from: 0.0 });
    }
    out
}

pub fn room_at(p: Vec2) -> Option<usize> {
    ROOMS.iter().position(|r| r.holds(p))
}

/// Where the exosuit comes down, and where its pilot wakes up without it.
pub const START: Vec2 = Vec2::new(0.0, 74.0);
pub const WAKE: Vec2 = Vec2::new(-60.0, 45.0);
pub const NORTH: f32 = PI;
/// Panel of the lift.
pub const LEVER: Vec2 = Vec2::new(24.6, 15.6);
/// Marines who came before, with a smart gun that still works.
pub const CACHE: Vec2 = Vec2::new(-61.3, 11.0);
pub const QUEEN: Vec2 = Vec2::new(-62.0, -30.5);
/// Hands of stone in the middle of the hall, and the columns around them.
pub const STATUE: Vec2 = Vec2::new(-62.0, -17.0);
pub const COLUMNS: [(f32, f32); 4] = [(-75.0, -5.5), (-49.0, -5.5), (-75.0, -27.0), (-49.0, -27.0)];
/// The dropship at the end, with its nose to -Z, and the foot of its ramp.
pub const SHIP: Vec2 = Vec2::new(-59.0, -103.0);
pub const RAMP: Vec2 = Vec2::new(-59.0, -95.0);

/// Growth over a valve of the steam pipes: where it is, and where it looks.
pub const PLUGS: [(Vec3, Vec2); 3] = [
    (Vec3::new(53.0, 3.0, 20.5), Vec2::NEG_X),
    (Vec3::new(40.0, 2.8, 61.0), Vec2::NEG_Y),
    (Vec3::new(77.0, 3.0, 11.0), Vec2::NEG_X),
];
pub const PLUG_NAMES: [&str; 3] = ["STEAM HALL", "SOUTH MAIN", "CISTERN"];

/// Steam that crosses the stone bridge: where on Z, and its moment in the cycle.
pub const JETS: [(f32, f32); 4] = [(-46.0, 0.0), (-54.0, 0.35), (-62.0, 0.7), (-70.0, 0.15)];

/// Light of the place: point, room and color.
pub const GLOWS: [(Vec3, usize, [f32; 3]); 38] = {
    const TEAL: [f32; 3] = [0.25, 0.78, 1.0];
    const GREEN: [f32; 3] = [0.35, 1.0, 0.45];
    const AMBER: [f32; 3] = [1.0, 0.62, 0.25];
    const RED: [f32; 3] = [1.0, 0.20, 0.10];
    const fn g(x: f32, y: f32, z: f32, room: usize, c: [f32; 3]) -> (Vec3, usize, [f32; 3]) {
        (Vec3::new(x, y, z), room, c)
    }
    [
        g(0.0, 9.0, 74.0, 0, [0.62, 1.0, 0.72]), g(-10.5, 1.4, 68.0, 0, GREEN), g(10.5, 1.8, 79.0, 0, GREEN),
        g(-4.6, 2.6, 56.0, 1, TEAL), g(4.6, 2.6, 48.0, 1, TEAL), g(-4.6, 2.6, 40.0, 1, TEAL), g(4.6, 2.6, 32.0, 1, TEAL), g(-4.6, 2.6, 25.0, 1, TEAL),
        g(-11.0, 5.0, 12.0, 2, TEAL), g(0.0, 6.0, 12.0, 2, TEAL), g(11.0, 5.0, 12.0, 2, AMBER),
        g(32.0, 6.0, 2.0, 4, AMBER), g(48.0, 6.0, 2.0, 4, AMBER), g(32.0, 6.0, 18.0, 4, AMBER), g(48.0, 6.0, 18.0, 4, AMBER),
        g(35.4, 2.6, 32.0, 5, TEAL), g(44.6, 2.6, 41.0, 5, TEAL), g(35.4, 2.6, 50.0, 5, TEAL), g(44.6, 2.6, 57.0, 5, GREEN),
        g(60.0, 4.5, 11.0, 6, TEAL), g(72.0, 4.5, 5.0, 6, GREEN), g(72.0, 4.5, 17.0, 6, GREEN),
        g(35.4, 2.6, -11.0, 7, TEAL), g(44.6, 2.6, -19.0, 7, TEAL), g(35.4, 2.6, -27.0, 7, TEAL), g(44.6, 2.6, -35.0, 7, GREEN),
        g(33.5, 3.0, -46.0, 8, GREEN), g(46.5, 3.0, -56.0, 8, GREEN),
        g(-66.0, 2.2, 50.0, 9, GREEN), g(-50.0, 2.2, 38.0, 9, TEAL),
        g(-57.0, 1.8, 24.0, 10, GREEN), g(-60.8, 1.6, 9.5, 10, AMBER),
        g(-62.0, 9.0, -17.0, 11, AMBER), g(-76.0, 4.0, -30.0, 11, RED), g(-48.0, 4.0, -3.0, 11, RED),
        g(-59.0, -5.0, -48.0, 12, [1.0, 0.42, 0.16]), g(-59.0, -5.0, -68.0, 12, [1.0, 0.42, 0.16]),
        g(-59.0, 6.0, -90.0, 13, [0.55, 1.0, 0.70]),
    ]
};

/// Burrows of the hive: place and room.
pub const VENTS: [(f32, f32, usize); 32] = [
    (-12.8, 72.0, 0), (12.8, 66.0, 0),
    (-4.9, 52.0, 1), (4.9, 44.0, 1), (-4.9, 36.0, 1), (4.9, 28.0, 1),
    (-14.8, 18.0, 2), (-14.8, 6.0, 2), (8.0, 3.2, 2), (-6.0, 3.2, 2),
    (27.2, 24.0, 4), (30.0, -4.8, 4), (50.0, -4.8, 4), (52.8, 2.0, 4), (28.0, 0.0, 4),
    (35.1, 36.0, 5), (44.9, 46.0, 5), (35.1, 55.0, 5),
    (60.0, 1.2, 6), (68.0, 20.8, 6), (76.0, 1.2, 6),
    (35.1, -14.0, 7), (44.9, -23.0, 7), (35.1, -32.0, 7),
    (-68.8, 36.0, 9), (-47.2, 50.0, 9),
    (-80.8, -10.0, 11), (-43.2, -14.0, 11), (-80.8, -32.0, 11), (-43.2, -32.0, 11),
    (-80.8, -86.0, 13), (-37.2, -86.0, 13),
];

/// Burrow `k`: the point in front of it, and the way out of its wall.
pub fn hole(k: usize) -> (Vec2, Vec2) {
    let (x, z, room) = VENTS[k];
    let (p, r) = (Vec2::new(x, z), &ROOMS[room]);
    let sides = [(p.y - r.min.y, Vec2::Y), (r.max.y - p.y, Vec2::NEG_Y), (p.x - r.min.x, Vec2::X), (r.max.x - p.x, Vec2::NEG_X)];
    let out = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("four sides").1;
    (p, out)
}

/// Creatures already there: place, and the part of the mission that they belong to.
pub const SLEEPERS: [(f32, f32, u8); 15] = [
    (-3.0, 38.0, 0), (3.0, 34.0, 0), (-9.0, 8.0, 0), (6.0, 18.0, 0),
    (34.0, 6.0, 1), (49.5, 13.5, 1), (40.0, 48.0, 1), (43.0, 56.0, 1), (66.0, 6.0, 1), (70.0, 16.0, 1),
    (38.0, -22.0, 2), (42.0, -30.0, 2),
    (-58.0, 20.0, 3), (-52.0, 33.0, 3), (-65.5, 34.0, 3),
];

fn unseen(s: &mut Set, aabb: Aabb) {
    let p = Vec3::new((aabb.min.x + aabb.max.x) * 0.5, 0.0, (aabb.min.z + aabb.max.z) * 0.5);
    push_raw(&mut s.props, MeshId::Box, p, Quat::IDENTITY, Vec3::ZERO, [0.0; 4], Some(aabb), true, 0.0, Vec3::ZERO);
}

/// Edge that stops people and lets bullets go over it.
fn kerb(s: &mut Set, min: Vec2, max: Vec2) {
    let aabb = Aabb { min: Vec3::new(min.x, 0.0, min.y), max: Vec3::new(max.x, 7.0, max.y) };
    let p = Vec3::new((min.x + max.x) * 0.5, 0.0, (min.y + max.y) * 0.5);
    push_raw(&mut s.props, MeshId::Box, p, Quat::IDENTITY, Vec3::ZERO, [0.0; 4], Some(aabb), false, 0.0, Vec3::ZERO);
}

fn furnish(s: &mut Set) {
    use MeshId::*;
    let v = |x: f32, z: f32| Vec2::new(x, z);
    let white = [1.0f32; 3];
    s.solid(VaultHands, STATUE, 0.0, white, Vec3::new(7.4, 9.5, 5.0));
    for (x, z) in COLUMNS {
        s.solid(VaultColumn, v(x, z), 0.0, white, Vec3::new(2.4, 16.0, 2.4));
    }
    for (x, z) in [(-9.0f32, 12.0f32), (6.0, 7.5), (33.0, 10.0), (47.0, 10.0), (60.0, 16.5), (70.0, 6.5)] {
        s.solid(HollowPlinth, v(x, z), x, [0.85, 0.92, 1.0], Vec3::new(1.7, 1.0, 1.7));
    }
    s.solid(HollowPanel, LEVER, PI, white, Vec3::new(1.6, 1.5, 0.7));
    let egg = Vec3::new(1.4, 1.0, 1.4);
    for (x, z) in [(-9.5f32, 80.0f32), (-4.2, 45.6), (4.0, 54.0), (-13.0, 14.0), (36.0, 58.0), (43.8, 36.5), (74.5, 3.0), (75.0, 19.5), (57.0, 2.5), (36.0, -36.0), (-71.0, -33.0), (-67.0, -34.2), (-52.0, -33.6), (-78.5, -24.0), (-79.0, -19.0), (-45.0, -21.5), (-68.0, 41.0)] {
        s.solid(AlienEgg, v(x, z), x * 1.7, white, egg);
    }
    for (x, z, k) in [(11.0f32, 71.0f32, 1.3f32), (-9.0, 65.0, 1.0), (9.0, 82.0, 1.5), (-66.5, 53.0, 1.4), (-49.0, 45.0, 1.7), (-51.5, 54.0, 1.0), (-72.0, -88.0, 1.6), (-45.0, -92.0, 1.9), (-74.0, -108.0, 2.2), (-42.0, -110.0, 1.7)] {
        super::push_prop(&mut s.props, Rock, v(x, z), x + z, Vec3::splat(k), [0.62, 0.70, 0.66, 1.0], Some(Vec3::new(1.5, 1.1, 1.5) * k), true);
    }
    // What the survey left behind: in the lift, and where it ended
    super::push_prop(&mut s.props, Crate, v(17.4, 8.4), 0.1, Vec3::ONE, [0.86, 0.80, 0.72, 1.0], Some(Vec3::splat(1.1)), false);
    super::push_prop(&mut s.props, Crate, v(-56.6, 8.0), 0.3, Vec3::ONE, [0.70, 0.72, 0.62, 1.0], Some(Vec3::splat(1.1)), false);
}

pub(super) fn generate() -> World {
    let mut s = Set::with_capacity(220);
    // The ground of the map is the mesh of its floors; the rest is one mesh for each kind of place.
    let place = |s: &mut Set, mesh, k: &[usize]| {
        let lo = k.iter().map(|&k| ROOMS[k].min).reduce(Vec2::min).expect("a room");
        let hi = k.iter().map(|&k| ROOMS[k].max).reduce(Vec2::max).expect("a room");
        let (c, r) = ((lo + hi) * 0.5, (hi - lo).length() * 0.5 + 9.0);
        let prop = s.at(mesh, Vec2::ZERO, 0.0, [1.0; 3], 0.0, r);
        prop.center = Vec3::new(c.x, 2.0, c.y);
    };
    place(&mut s, MeshId::VaultUpper, &[0, 1, 5, 7, 8]);
    place(&mut s, MeshId::VaultLower, &[9, 10, 12, 13]);
    place(&mut s, MeshId::VaultHalls, &[2, 3, 4, 6]);
    place(&mut s, MeshId::VaultHall, &[HANDS]);
    place(&mut s, MeshId::VaultPipes, &[4, 5, 6]);
    place(&mut s, MeshId::VaultWater, &[GROTTO]);
    let roof = s.props.len();
    place(&mut s, MeshId::VaultCeiling, &[2, 3, 4, 6, HANDS]);

    let mut overhead = Vec::with_capacity(ROOMS.len() + WAYS.len());
    for r in &ROOMS {
        for p in walls(r) {
            // A hole is as wide as it says: only the thickness of the wall goes out.
            let along = (p.b - p.a).normalize().abs();
            // What goes over it rests on both sides, so that nothing passes along the joint.
            let rest = along * if p.from > 0.0 { 0.05 } else { 0.0 };
            let (lo, hi) = (p.a.min(p.b) - THICK + along * THICK - rest, p.a.max(p.b) + THICK - along * THICK + rest);
            let aabb = Aabb { min: Vec3::new(lo.x, p.from, lo.y), max: Vec3::new(hi.x, r.h, hi.y) };
            if p.from == 0.0 {
                unseen(&mut s, aabb);
            } else {
                overhead.push(aabb);
            }
        }
        if r.style != Style::Open {
            overhead.push(Aabb { min: Vec3::new(r.min.x, r.h, r.min.y), max: Vec3::new(r.max.x, r.h + SLAB, r.max.y) });
        }
        if r.style == Style::Chasm {
            let x = walkway(r);
            kerb(&mut s, r.min, Vec2::new(x - WALK, r.max.y));
            kerb(&mut s, Vec2::new(x + WALK, r.min.y), r.max);
        }
    }
    furnish(&mut s);

    let mut world = World::finalize(s.props, ARENA, MapId::Vault, [1.0; 4]);
    world.roof = Some(roof);
    world.overhead = overhead;
    for w in gates() {
        let mut door = Opening::scifi_door(w.point(), if w.along_x { 0.0 } else { std::f32::consts::FRAC_PI_2 });
        (door.half_w, door.height, door.state) = (w.half, w.top, shut(w.gate));
        world.barriers.push(door);
    }
    world
}

/// How a gate is when the mission starts.
pub fn shut(gate: Gate) -> OpeningState {
    if gate == Gate::LiftIn { OpeningState::Open } else { OpeningState::Locked }
}

/// Gates in the order of the barriers of the map.
pub fn gates() -> impl Iterator<Item = &'static Way> {
    WAYS.iter().filter(|w| w.gate != Gate::Arch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};
    use crate::game::nav::Nav;

    fn vault() -> World {
        set_ground_profile(GroundProfile::Town);
        World::generate(MapId::Vault)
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
            assert!(a.is_some() && b.is_some() && a != b, "{w:?}");
            // Vaults only have holes at their ends.
            for k in [a, b].into_iter().flatten() {
                assert!(w.along_x || !ROOMS[k].arched(), "{w:?} is on a side of {}", ROOMS[k].name);
            }
        }
        for (p, k, _) in GLOWS {
            assert_eq!(room_at(Vec2::new(p.x, p.z)), Some(k), "light at {p}");
        }
        for (x, z, k) in VENTS {
            assert_eq!(room_at(Vec2::new(x, z)), Some(k), "burrow at {x} {z}");
        }
    }

    #[test]
    fn with_the_gates_open_everything_can_be_reached() {
        let mut world = vault();
        world.barriers.list.iter_mut().for_each(|d| d.state = OpeningState::Open);
        let mut nav = Nav::new(&world);
        let vents = VENTS.iter().map(|v| Vec2::new(v.0, v.1));
        let places = [LEVER - Vec2::Y * 1.3, Vec2::new(40.0, BREAK - 3.0), CACHE + Vec2::X * 1.2, QUEEN, RAMP, START, WAKE, Vec2::new(40.0, 57.0), Vec2::new(73.0, 11.0)];
        for from in vents.chain(SLEEPERS.iter().map(|v| Vec2::new(v.0, v.1))).chain(places) {
            assert!(world.resolve_circle(from, 0.42).distance(from) < 0.05, "{from} is inside something");
            // The two halves of the vault are only joined by the fall.
            let goal = if from.x < -30.0 { WAKE } else { START };
            let mut p = from;
            for _ in 0..4000 {
                p = world.resolve_circle(p + nav.steer(p, goal) * 0.1, 0.42);
            }
            assert!(p.distance(goal) < 2.0, "from {from}: stuck at {p}");
        }
    }

    #[test]
    fn shut_gates_keep_the_parts_of_the_mission_apart() {
        let world = vault();
        let mut nav = Nav::new(&world);
        let far = [ROOMS[STEAM].middle() + Vec2::Y * 3.0, ROOMS[7].middle()];
        assert_eq!(nav.cut_off(far.into_iter(), START), far.len());
        assert_eq!(nav.cut_off([RAMP].into_iter(), WAKE), 1);
    }

    #[test]
    fn nobody_shoots_through_a_shut_gate() {
        let world = vault();
        for w in gates().filter(|w| w.gate != Gate::LiftIn) {
            let (along, across) = if w.along_x { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
            for i in -14..=14 {
                for y in [0.3f32, 1.5, 3.0, 3.8, 4.4] {
                    let at = w.point() + along * (i as f32 * 0.2) + Vec3::Y * y;
                    assert!(!world.in_sight(at - across * 0.8, at + across * 0.8), "{:?}: {at}", w.gate);
                }
            }
        }
    }

    #[test]
    fn the_growths_can_be_shot_from_the_floor() {
        let world = vault();
        for (k, (p, out)) in PLUGS.into_iter().enumerate() {
            let from = p + Vec3::new(out.x, 0.0, out.y) * 9.0 - Vec3::Y * 0.5;
            let to = p + Vec3::new(out.x, 0.0, out.y) * 0.8;
            assert!(world.in_sight(from, to), "{}", PLUG_NAMES[k]);
        }
    }
}
