//! Ship that carries the marines of HIVE WORLD, high above the planet: the hangar, a deck of rooms that
//! are dealt out from the seed, the bridge and the hull around them. Lengths along Z, with the mouth of
//! the hangar toward +Z; `ORIGIN` is the middle of its floor.

use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::SeedableRng;

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::hive_world;
use super::lettering::text;
use super::refinery::HANGAR;
use crate::game::ids::MeshId;

/// Height of the decks over the planet. Whatever is over `SPACE` is out of the air.
pub const ALTITUDE: f32 = 1500.0;
pub const SPACE: f32 = 900.0;
pub const ORIGIN: Vec2 = Vec2::new(0.0, -698.0);
/// The big ship over the hangar.
pub const KEEL: Vec3 = Vec3::new(0.0, 28.0, -20.0);

/// Deck behind the hangar: half width, height, and where the rooms and the bridge end.
const DECK_X: f32 = 17.0;
const DECK_H: f32 = 4.2;
const BACK: f32 = HANGAR.2;
const ROOM: f32 = 12.6;
const ROOMS_END: f32 = BACK - 3.0 * ROOM;
const STERN: f32 = ROOMS_END - 17.0;
const AISLE: f32 = 2.6;
const BRIDGE_X: f32 = 12.0;
const DOOR: f32 = 1.3;
/// Way between the hangar and the deck.
const GATE: f32 = 2.6;
const THICK: f32 = 0.3;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Room {
    Quarters,
    Armory,
    Infirmary,
    Lab,
    Mess,
    Engines,
}

impl Room {
    fn name(self) -> &'static str {
        match self {
            Self::Quarters => "BARRACKS",
            Self::Armory => "ARMORY",
            Self::Infirmary => "MEDBAY",
            Self::Lab => "LABORATORY",
            Self::Mess => "MESS HALL",
            Self::Engines => "REACTOR",
        }
    }

    /// Color of its lamps.
    pub fn lamp(self) -> [f32; 3] {
        match self {
            Self::Quarters => [1.0, 0.80, 0.55],
            Self::Armory => [1.0, 0.55, 0.32],
            Self::Infirmary => [0.80, 0.95, 1.0],
            Self::Lab => [0.45, 0.85, 1.0],
            Self::Mess => [1.0, 0.90, 0.70],
            Self::Engines => [0.35, 0.70, 1.0],
        }
    }
}

/// Six rooms, three on each side of the aisle: middle and what each one is.
pub fn rooms() -> [(Vec2, Room); 6] {
    let mut kinds = [Room::Quarters, Room::Armory, Room::Infirmary, Room::Lab, Room::Mess, Room::Engines];
    kinds.shuffle(&mut StdRng::seed_from_u64(hive_world::world().seed as u64 ^ 0x5817));
    std::array::from_fn(|k| {
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        (Vec2::new(side * (AISLE + DECK_X) * 0.5, BACK - ROOM * ((k / 2) as f32 + 0.5)), kinds[k])
    })
}

/// Middle of the bridge.
pub const BRIDGE: Vec2 = Vec2::new(0.0, (ROOMS_END + STERN) * 0.5);

/// Walls of the deck, as (x0, z0, x1, z1) on their middle lines.
pub fn walls() -> Vec<[f32; 4]> {
    let mut w = Vec::with_capacity(32);
    for s in [-1.0f32, 1.0] {
        w.push([s * GATE, BACK - 0.35, s * HANGAR.0, BACK - 0.35]);
        w.push([s * DECK_X, BACK, s * DECK_X, ROOMS_END]);
        for k in 0..3 {
            let (z0, mid) = (BACK - ROOM * k as f32, BACK - ROOM * (k as f32 + 0.5));
            w.push([s * AISLE, z0, s * AISLE, mid + DOOR]);
            w.push([s * AISLE, mid - DOOR, s * AISLE, z0 - ROOM]);
            w.push([s * AISLE, z0 - ROOM, s * DECK_X, z0 - ROOM]);
        }
        w.push([s * BRIDGE_X, ROOMS_END, s * BRIDGE_X, STERN]);
    }
    w.push([-BRIDGE_X, STERN, BRIDGE_X, STERN]);
    w
}

/// What stands on the deck: model, place, quarter turns and solid size.
pub fn furniture() -> Vec<(MeshId, Vec2, u8, Vec3)> {
    use MeshId::*;
    const BED: Vec3 = Vec3::new(1.1, 1.0, 2.1);
    const SHELF: Vec3 = Vec3::new(2.0, 2.0, 0.6);
    const DESK: Vec3 = Vec3::new(1.8, 1.2, 0.8);
    const RACK: Vec3 = Vec3::new(2.0, 1.8, 0.5);
    const CRATE: Vec3 = Vec3::new(1.4, 1.2, 1.4);
    let mut out = Vec::with_capacity(64);
    for (c, kind) in rooms() {
        // `x` grows away from the aisle.
        let s = c.x.signum();
        let mut put = |mesh, x: f32, z: f32, q: u8, size| out.push((mesh, c + Vec2::new(s * x, z), q, size));
        match kind {
            Room::Quarters => (0..5).for_each(|k| {
                put(Bunk, -4.6 + k as f32 * 2.4, -4.9, 0, BED);
                put(Bunk, -4.6 + k as f32 * 2.4, 4.9, 2, BED);
            }),
            Room::Armory => {
                for k in 0..4 {
                    put(GunRack, -3.6 + k as f32 * 2.6, -5.8, 0, RACK);
                    put(GunRack, -3.6 + k as f32 * 2.6, 5.8, 2, RACK);
                }
                put(Crate, 5.8, -2.0, 0, CRATE);
                put(Crate, 5.8, 1.6, 0, CRATE);
            }
            Room::Infirmary => {
                for k in 0..4 {
                    put(MedBed, -3.6 + k as f32 * 2.8, -4.9, 0, BED);
                }
                put(Shelf, -2.0, 5.8, 2, SHELF);
                put(Shelf, 1.0, 5.8, 2, SHELF);
                put(ScreenDesk, 4.4, 5.6, 2, DESK);
            }
            Room::Lab => {
                for k in 0..3 {
                    put(LabStation, -2.4 + k as f32 * 3.0, -5.4, 0, Vec3::new(2.4, 1.1, 0.9));
                    put(ScreenDesk, -2.4 + k as f32 * 3.0, 5.6, 2, DESK);
                }
                put(MedBed, 1.4, 0.0, 0, BED);
            }
            Room::Mess => (0..3).for_each(|k| {
                put(Shelf, -2.8 + k as f32 * 3.4, -5.8, 0, SHELF);
            }),
            Room::Engines => {
                put(Reactor, 1.6, 0.0, 0, Vec3::new(4.0, 3.6, 4.0));
                put(ScreenDesk, -3.4, 5.6, 2, DESK);
                put(ScreenDesk, -3.4, -5.6, 0, DESK);
            }
        }
    }
    // Bridge: consoles in front of the window
    for x in [-7.6f32, -4.6, -1.6, 1.6, 4.6, 7.6] {
        out.push((ScreenDesk, Vec2::new(x, STERN + 2.3), 0, DESK));
    }
    out
}

/// Tables of the armory and of the mess, part of the deck: middle and size.
pub fn tables() -> Vec<(Vec2, Vec3)> {
    let mut out = Vec::with_capacity(8);
    for (c, kind) in rooms() {
        match kind {
            Room::Armory => out.push((c + Vec2::X * c.x.signum(), Vec3::new(3.2, 0.95, 1.3))),
            Room::Mess => (0..4).for_each(|k| out.push((c + Vec2::new(c.x.signum() * if k < 2 { -1.6 } else { 3.4 }, if k % 2 == 0 { -2.6 } else { 2.6 }), Vec3::new(3.6, 0.78, 1.0)))),
            _ => {}
        }
    }
    out
}

/// Radius of the table of the bridge, with the planet floating over it.
pub const CHART: f32 = 1.5;

/// Whether (x, z) of the map is under the ship: there the ground is its deck.
pub fn over_deck(x: f32, z: f32) -> bool {
    let (x, z) = (x - ORIGIN.x, z - ORIGIN.y);
    x.abs() < HANGAR.0 + 1.5 && z > STERN - 1.5 && z < HANGAR.3 + 0.6
}

/// Closest place of the decks to stand on, `margin` meters from any edge.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    let l = p - ORIGIN;
    let bay = l.clamp(Vec2::new(-HANGAR.0 + 0.8 + margin, BACK - 0.2), Vec2::new(HANGAR.0 - 0.8 - margin, HANGAR.3 - 0.6 - margin));
    let deck = l.clamp(Vec2::new(-DECK_X + margin, STERN + margin), Vec2::new(DECK_X - margin, BACK));
    ORIGIN + if bay.distance_squared(l) <= deck.distance_squared(l) { bay } else { deck }
}

/// `p`, a point of the map, from the middle of the hangar floor.
pub fn local(p: Vec3) -> Vec3 {
    p - Vec3::new(ORIGIN.x, ALTITUDE, ORIGIN.y)
}

/// Outside of the decks, and of the ship over them, as (low, high) corners.
const HULL: (Vec3, Vec3) = (Vec3::new(-28.0, -3.0, STERN - 4.0), Vec3::new(28.0, 18.0, HANGAR.3 + 1.0));
const SHIP: (Vec3, Vec3) = (Vec3::new(-21.0, 17.0, -92.0), Vec3::new(21.0, 46.0, 56.0));
/// Room that a dropship needs to its sides, under and over it.
const WINGS: f32 = 6.6;
const HEAD: f32 = 5.4;

/// Where a dropship that goes from `from` to `to` ends: the mouth of the hangar is the only way in.
pub fn berth(from: Vec3, to: Vec3) -> Vec3 {
    let (a, mut b) = (local(from), local(to));
    let (side, top) = (HANGAR.0 - 0.9 - WINGS, HANGAR.1 - HEAD);
    let aligned = |p: Vec3| p.x.abs() <= side + 0.05 && p.y >= -0.3 && p.y <= top + 0.05;
    let lip = HULL.1.z + 8.0;
    if b.z < lip && aligned(a) && a.z > BACK + 7.0 {
        b.x = b.x.clamp(-side, side);
        b.y = b.y.clamp(0.0, top);
        b.z = b.z.max(BACK + 8.0);
    } else {
        for (lo, hi) in [HULL, SHIP] {
            let (lo, hi) = (lo - Vec3::new(WINGS, HEAD, 8.0), hi + Vec3::new(WINGS, 0.5, 8.0));
            if b.cmpgt(lo).all() && b.cmplt(hi).all() && !(aligned(b) && b.z > HULL.1.z) {
                let (down, up) = (b - lo, hi - b);
                let least = down.min_element().min(up.min_element());
                for k in 0..3 {
                    if down[k] == least {
                        b[k] = lo[k];
                        break;
                    }
                    if up[k] == least {
                        b[k] = hi[k];
                        break;
                    }
                }
            }
        }
    }
    b + Vec3::new(ORIGIN.x, ALTITUDE, ORIGIN.y)
}

const STEEL: Rgb = [0.20, 0.21, 0.22];
const DARK: Rgb = [0.045, 0.048, 0.055];
const YELLOW: Rgb = [0.62, 0.38, 0.05];

/// Rooms, aisle and bridge. The ceilings only face down, so from above the deck is open.
pub fn deck() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (wall, trim) = (srgb(0.52, 0.55, 0.57), srgb(0.28, 0.30, 0.32));
    // Floor plates
    b.mat(MAT_GUNMETAL);
    for i in 0..12 {
        for j in 0..18 {
            let (w, l) = (DECK_X * 2.0 / 12.0, (BACK - STERN) / 18.0);
            let c = v3(-DECK_X + (i as f32 + 0.5) * w, -0.1, STERN + (j as f32 + 0.5) * l);
            if c.z < ROOMS_END && c.x.abs() > BRIDGE_X + 0.5 {
                continue;
            }
            b.bx(c, v3(w - 0.04, 0.2, l - 0.04), mul_rgb(STEEL, 0.75 + 0.35 * hash2(i, j + 90)));
        }
    }
    b.bx(v3(0.0, -0.26, (BACK + STERN) * 0.5), v3(DECK_X * 2.0, 0.2, BACK - STERN), DARK);
    // Ceilings
    b.mat(MAT_PLAIN);
    let mut ceiling = |x: f32, z0: f32, z1: f32, y: f32| b.quad([v3(-x, y, z0), v3(x, y, z0), v3(x, y, z1), v3(-x, y, z1)], mul_rgb(wall, 0.35), -Vec3::Y);
    ceiling(DECK_X, BACK, ROOMS_END, DECK_H);
    ceiling(BRIDGE_X, ROOMS_END, STERN - 0.2, DECK_H);
    // Walls with a dark skirting and a rail
    for [x0, z0, x1, z1] in walls() {
        let (c, long) = (v3((x0 + x1) * 0.5, 0.0, (z0 + z1) * 0.5), ((x1 - x0).abs().max(THICK), (z1 - z0).abs().max(THICK)));
        let mut slab = |y0: f32, y1: f32, fat: f32, col: Rgb| b.bx(c + Vec3::Y * (y0 + y1) * 0.5, v3(long.0 + fat, y1 - y0, long.1 + fat), col);
        if z0 == STERN && z1 == STERN {
            // Window of the bridge
            slab(0.0, 0.95, 0.0, wall);
            slab(3.55, DECK_H, 0.0, wall);
        } else {
            slab(0.0, DECK_H, 0.0, wall);
            slab(1.15, 1.27, 0.06, YELLOW);
        }
        slab(0.0, 0.22, 0.05, trim);
        // Ribs on both faces, and the seams of the panels between them
        let along_x = long.0 > long.1;
        let n = (long.0.max(long.1) / 2.1).floor() as i32;
        for k in 1..n {
            let d = (k as f32 / n as f32 - 0.5) * long.0.max(long.1);
            let at = c + if along_x { v3(d, 0.0, 0.0) } else { v3(0.0, 0.0, d) };
            let size = |w: f32, h: f32, t: f32| if along_x { v3(w, h, THICK + t) } else { v3(THICK + t, h, w) };
            if z0 == STERN && z1 == STERN {
                break;
            }
            b.bx(at + Vec3::Y * DECK_H * 0.5, size(0.20, DECK_H, 0.20), trim);
            b.bx(at + Vec3::Y * 2.35, size(0.34, 0.5, 0.26), mul_rgb(trim, 1.35));
        }
    }
    for k in 0..7 {
        b.rbox(v3(-BRIDGE_X + k as f32 * BRIDGE_X / 3.0, 2.25, STERN), v3(0.22, 2.7, 0.30), 0.04, trim);
    }
    // Lintels over the doors, frames and lamps in the color of each room
    for (c, kind) in rooms() {
        let s = c.x.signum();
        b.mat(MAT_PLAIN);
        b.bx(v3(s * AISLE, (2.5 + DECK_H) * 0.5, c.y), v3(THICK, DECK_H - 2.5, DOOR * 2.0), wall);
        for d in [-DOOR, DOOR] {
            b.rbox(v3(s * AISLE, 1.25, c.y + d), v3(0.44, 2.5, 0.16), 0.03, trim);
        }
        b.rbox(v3(s * AISLE, 2.52, c.y), v3(0.44, 0.16, DOOR * 2.0 + 0.2), 0.03, trim);
        for k in 0..4 {
            b.rbox(v3(c.x, DECK_H - 0.14, c.y - 4.7 + k as f32 * 3.13), v3(DECK_X - AISLE, 0.28, 0.24), 0.03, trim);
        }
        b.mat(MAT_GLOW);
        b.bx(v3(s * (AISLE - 0.23), 2.70, c.y), v3(0.03, 0.07, 2.4), kind.lamp());
        // Seen from the aisle, which is on the other side of the wall
        let right = v3(0.0, 0.0, s);
        text(&mut b, kind.name(), v3(s * (AISLE - 0.17), 3.12, c.y), right, Vec3::Y, 0.36, mul_rgb(kind.lamp(), 0.9));
        for z in [-3.2f32, 3.2] {
            b.bx(v3(c.x, DECK_H - 0.03, c.y + z), v3(10.0, 0.05, 0.28), kind.lamp());
        }
    }
    b.mat(MAT_GLOW);
    for k in 0..9 {
        b.bx(v3(0.0, DECK_H - 0.03, BACK - 2.0 - k as f32 * 4.2), v3(2.4, 0.05, 0.24), [0.85, 0.94, 1.0]);
    }
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * (AISLE - 0.18), 0.30, (BACK + ROOMS_END) * 0.5), v3(0.02, 0.05, BACK - ROOMS_END), [0.10, 0.45, 0.70]);
        b.bx(v3(s * 7.0, DECK_H - 0.03, BRIDGE.y), v3(0.24, 0.05, 10.0), [0.30, 0.60, 0.90]);
        b.mat(MAT_GUNMETAL);
        for (x, r) in [(1.9f32, 0.09f32), (1.55, 0.06), (1.35, 0.04)] {
            b.cyl(v3(s * x, DECK_H - 0.14, BACK), v3(s * x, DECK_H - 0.14, ROOMS_END), r, r, 8, trim);
        }
        b.mat(MAT_GLOW);
    }
    // Tables with benches, and the chart of the bridge
    for (c, size) in tables() {
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(c.x, size.y - 0.04, c.y), v3(size.x, 0.08, size.z), 0.03, mul_rgb(STEEL, 1.7));
        for s in [-1.0f32, 1.0] {
            b.rbox(v3(c.x + s * size.x * 0.34, size.y * 0.5, c.y), v3(0.14, size.y - 0.06, size.z * 0.6), 0.03, STEEL);
            if size.y < 0.9 {
                b.rbox(v3(c.x, 0.44, c.y + s * 0.92), v3(size.x, 0.07, 0.36), 0.03, mul_rgb(STEEL, 1.4));
                b.rbox(v3(c.x, 0.21, c.y + s * 0.92), v3(size.x * 0.8, 0.42, 0.10), 0.02, STEEL);
            }
        }
    }
    let c = v3(BRIDGE.x, 0.0, BRIDGE.y);
    let ring = |r: f32, y: f32| -> Vec<Vec3> { (0..24).map(|k| { let a = k as f32 / 24.0 * std::f32::consts::TAU; c + v3(a.cos() * r, y, a.sin() * r) }).collect() };
    b.mat(MAT_GUNMETAL);
    b.skin(&[ring(0.9, 0.0), ring(0.8, 0.6), ring(CHART, 0.85), ring(CHART, 0.95), ring(CHART - 0.16, 0.98), ring(0.02, 0.96)], true, true, mul_rgb(STEEL, 1.3));
    b.mat(MAT_GLOW);
    b.skin(&[ring(CHART - 0.30, 0.985), ring(CHART - 0.36, 0.985)], true, true, [0.20, 0.75, 1.0]);
    let world = hive_world::world();
    let ball = c + v3(0.0, 1.85, 0.0);
    // Meridians and parallels of light, with the hive marked on them
    for k in 0..9 {
        let q = if k < 6 { Quat::from_rotation_y(k as f32 * std::f32::consts::PI / 6.0) } else { Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) };
        let (r, off) = if k < 6 { (0.62, 0.0) } else { let y = (k as f32 - 7.0) * 0.32; ((0.62f32 * 0.62 - y * y).sqrt(), y) };
        let path: Vec<Vec3> = (0..=28).map(|i| { let a = i as f32 / 28.0 * std::f32::consts::TAU; ball + q * v3(a.cos() * r, a.sin() * r, 0.0) + Vec3::Y * off }).collect();
        b.tube(&path, 0.006, 0.006, 4, mul_rgb(world.palette.glow, 0.7));
    }
    b.blob(ball + v3(world.hive.x, 380.0, world.hive.y).normalize() * 0.62, Vec3::splat(0.05), 2.0, Quat::IDENTITY, 8, [1.0, 0.35, 0.08]);

    // Gate to the hangar
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * (GATE + 0.15), 1.9, BACK - 0.25), v3(0.5, 3.8, 0.9), 0.05, YELLOW);
    }
    b.finish_raw()
}

/// Hull around the decks, seen only from outside, with the frame of the mouth.
pub fn hull() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (plate, dark) = (srgb(0.40, 0.42, 0.44), srgb(0.22, 0.23, 0.25));
    let (lo, hi) = HULL;
    let (hx, h) = (HANGAR.0, HANGAR.1);
    let z1 = hi.z;
    // Four sides with their edges cut, and the stern
    let cut = 4.0;
    let ring = [v3(lo.x + cut, lo.y, 0.0), v3(hi.x - cut, lo.y, 0.0), v3(hi.x, lo.y + cut, 0.0), v3(hi.x, hi.y - cut, 0.0), v3(hi.x - cut, hi.y, 0.0), v3(lo.x + cut, hi.y, 0.0), v3(lo.x, hi.y - cut, 0.0), v3(lo.x, lo.y + cut, 0.0)];
    let mid = v3(0.0, (lo.y + hi.y) * 0.5, 0.0);
    let bays = 9;
    for k in 0..8 {
        let (p, q) = (ring[k], ring[(k + 1) % 8]);
        let out = (p + q) * 0.5 - mid;
        for i in 0..bays {
            let (a, c) = (lo.z + (z1 - lo.z) * i as f32 / bays as f32, lo.z + (z1 - lo.z) * (i + 1) as f32 / bays as f32);
            b.quad([p + Vec3::Z * a, q + Vec3::Z * a, q + Vec3::Z * c, p + Vec3::Z * c], mul_rgb(plate, 0.8 + 0.35 * hash2(k as i32, i)), out);
        }
    }
    for k in 1..7 {
        b.tri(ring[0] + Vec3::Z * lo.z, ring[k] + Vec3::Z * lo.z, ring[k + 1] + Vec3::Z * lo.z, mul_rgb(plate, 0.7), -Vec3::Z);
    }
    // Face around the mouth
    let mut face = |x0: f32, y0: f32, x1: f32, y1: f32| b.quad([v3(x0, y0, z1), v3(x1, y0, z1), v3(x1, y1, z1), v3(x0, y1, z1)], plate, Vec3::Z);
    face(lo.x + cut, lo.y, hi.x - cut, -0.2);
    face(lo.x + cut, h, hi.x - cut, hi.y);
    face(lo.x, lo.y + cut, -hx, hi.y - cut);
    face(hx, lo.y + cut, hi.x, hi.y - cut);
    for s in [-1.0f32, 1.0] {
        for (y, t) in [(lo.y, 1.0f32), (hi.y, -1.0)] {
            b.tri(v3(s * hi.x, y + t * cut, z1), v3(s * (hi.x - cut), y, z1), v3(s * (hi.x - cut), y + t * cut, z1), plate, Vec3::Z);
        }
        b.rbox(v3(s * (hx + 0.7), h * 0.5, z1 + 0.3), v3(1.2, h + 2.4, 1.4), 0.15, YELLOW);
    }
    b.rbox(v3(0.0, h + 0.6, z1 + 0.3), v3(hx * 2.0 + 2.6, 1.2, 1.4), 0.15, YELLOW);
    b.rbox(v3(0.0, -0.75, z1 + 0.3), v3(hx * 2.0 + 2.6, 1.0, 1.4), 0.15, YELLOW);
    // Machinery on the sides and under the belly, and the pylons that hold the pod
    for i in 0..70 {
        let (a, c, d) = (hash2(i, 1), hash2(i, 2), hash2(i, 3));
        let z = lo.z + 4.0 + (z1 - lo.z - 8.0) * a;
        let size = 1.0 + 3.0 * d;
        let col = if i % 3 == 0 { dark } else { mul_rgb(plate, 0.85) };
        match i % 3 {
            0 => b.rbox(v3((c - 0.5) * 44.0, lo.y, z), v3(size, 0.8 + c, size * 1.7), 0.12, col),
            k => b.rbox(v3(if k == 1 { hi.x } else { lo.x }, 1.5 + c * 11.0, z), v3(0.8 + d, size * 0.8, size * 1.7), 0.12, col),
        }
    }
    for z in [-66.0f32, -30.0, 6.0] {
        b.rbox(v3(0.0, 19.0, z), v3(14.0, 5.0, 9.0), 0.5, dark);
    }
    b.mat(MAT_GLOW);
    for k in 0..26 {
        for s in [-1.0f32, 1.0] {
            if hash2(k, 40 + s as i32) > 0.35 {
                b.bx(v3(s * (hi.x + 0.03), 3.0 + (k % 2) as f32 * 2.4, lo.z + 8.0 + k as f32 * 3.6), v3(0.08, 0.40, 1.1), if k % 5 == 0 { [1.0, 0.70, 0.35] } else { [0.62, 0.84, 1.0] });
            }
        }
    }
    // Lights that show the way in
    for k in 0..12 {
        let x = -22.0 + k as f32 * 4.0;
        b.bx(v3(x, h + 0.6, z1 + 1.03), v3(1.6, 0.3, 0.06), [0.75, 0.90, 1.0]);
        b.bx(v3(x, -0.75, z1 + 1.03), v3(1.6, 0.22, 0.06), [1.0, 0.45, 0.12]);
    }
    b.finish_raw()
}

/// A corner of the view of space that rocks do not fill: they are lumps of 2 m that get scaled.
pub fn asteroid() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    let m = b.mark();
    b.blob(Vec3::ZERO, v3(1.0, 0.82, 0.92), 2.2, Quat::IDENTITY, 36, srgb(0.44, 0.41, 0.40));
    b.sculpt(m, |p, n| {
        let crater = (0..7).map(|k| {
            let c = Quat::from_rotation_y(k as f32 * 2.4) * Quat::from_rotation_x(hash2(k, 3) * 3.0 - 1.5) * Vec3::Z * 0.92;
            let d = p.distance(c) / (0.24 + 0.22 * hash2(k, 5));
            smooth(1.0, 0.3, d) * 0.14
        }).sum::<f32>();
        p + n * ((fbm3(p * 1.7 + Vec3::splat(5.0), 4) - 0.5) * 0.75 - crater)
    });
    b.paint(m, |p, _, c| mul_rgb(c, 0.55 + 0.9 * fbm3(p * 3.5, 3)));
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouth_is_the_only_way_into_the_hangar() {
        let at = |x: f32, y: f32, z: f32| v3(x, y, z) + Vec3::new(ORIGIN.x, ALTITUDE, ORIGIN.y);
        let fly = |from: Vec3, to: Vec3| {
            let mut p = from;
            for _ in 0..4000 {
                p = berth(p, p + (to - p).clamp_length_max(1.0));
            }
            local(p)
        };
        // Straight in, down on the deck, and out again
        assert!(fly(at(11.0, 3.0, 120.0), at(11.0, 0.0, 9.0)).distance(v3(11.0, 0.0, 9.0)) < 0.1);
        assert!(fly(at(-11.0, 0.0, 9.0), at(-11.0, 3.0, 160.0)).z > 150.0);
        // Through the sides, the roof, the belly or the stern there is no way
        for from in [at(140.0, 4.0, 0.0), at(0.0, -90.0, 0.0), at(-140.0, 4.0, -40.0), at(0.0, 4.0, -220.0), at(0.0, 130.0, 0.0)] {
            let end = fly(from, at(0.0, 3.0, 0.0));
            assert!(end.x.abs() > 28.0 || end.y < -3.0 || end.y > 18.0 || end.z < STERN - 4.0, "got in from {from}: {end}");
        }
    }

    #[test]
    fn every_seed_deals_all_the_rooms() {
        let dealt = rooms();
        for kind in [Room::Quarters, Room::Armory, Room::Infirmary, Room::Lab, Room::Mess, Room::Engines] {
            assert_eq!(dealt.iter().filter(|r| r.1 == kind).count(), 1);
        }
    }
}
