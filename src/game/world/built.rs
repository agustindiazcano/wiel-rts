//! What gets built during a battle, and the buildings that can be entered: their solid boxes, in a
//! grid of their own that is indexed again after each change, and the furniture of the room where
//! the player is, the only one that exists.

use glam::{Quat, Vec2, Vec3};

use wiel_engine::math::Aabb;
use wiel_engine::renderer::Renderer;
use wiel_engine::spatial::SpatialGrid;
use wiel_engine::types::InstanceRaw;

use crate::game::ids::MeshId;
use crate::game::models::terrain_height;
use crate::game::models::works::{Style, DOOR, LARGE, SMALL, STOREY, THICK};

/// Owner of what belongs to the map and cannot be torn down.
pub const MAP: u16 = u16::MAX;
/// Distance to the walls at which a room gets its furniture, and at which it loses it.
const FURNISH: f32 = 9.0;
const EMPTY: f32 = 14.0;

#[derive(Copy, Clone, Debug)]
pub struct Block {
    pub aabb: Aabb,
    pub bullets: bool,
    /// Leaf of a gate: paths go through it.
    pub gate: bool,
    pub open: bool,
    /// Place in the list of structures, or `MAP`.
    pub owner: u16,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RoomKind {
    Bunker,
    Quarters,
    Armory,
    Infirmary,
    Lab,
    Home,
}

/// Building with a door on the side that faces `quarter`.
#[derive(Copy, Clone, Debug)]
pub struct Room {
    pub at: Vec2,
    pub quarter: u8,
    pub style: Style,
    pub large: bool,
    pub kind: RoomKind,
    pub owner: u16,
}

/// Turns `p` by quarters, like a yaw of 90 degrees each.
pub fn turn(p: Vec2, quarter: u8) -> Vec2 {
    match quarter % 4 {
        0 => p,
        1 => Vec2::new(p.y, -p.x),
        2 => -p,
        _ => Vec2::new(-p.y, p.x),
    }
}

pub fn yaw_of(quarter: u8) -> f32 {
    (quarter % 4) as f32 * std::f32::consts::FRAC_PI_2
}

/// Box of `size` (x, height, z before turning) that stands at `at` on ground `y`.
pub fn standing(at: Vec2, y: f32, size: Vec3, quarter: u8) -> Aabb {
    let half = turn(Vec2::new(size.x, size.z) * 0.5, quarter).abs();
    Aabb { min: Vec3::new(at.x - half.x, y - 1.0, at.y - half.y), max: Vec3::new(at.x + half.x, y + size.y, at.y + half.y) }
}

impl Room {
    /// Half width and half depth, before turning.
    pub fn half(&self) -> Vec2 {
        if self.large { Vec2::new(LARGE.0, LARGE.1) } else { Vec2::new(SMALL.0, SMALL.1) }
    }

    pub fn local(&self, p: Vec2) -> Vec2 {
        turn(p - self.at, 4 - self.quarter % 4)
    }

    pub fn contains(&self, p: Vec2) -> bool {
        self.local(p).abs().cmplt(self.half()).all()
    }

    /// Distance from `p` to the walls, 0 inside.
    fn gap(&self, p: Vec2) -> f32 {
        (self.local(p).abs() - self.half()).max(Vec2::ZERO).length()
    }

    /// Spot in front of the door.
    #[cfg(test)]
    pub fn doorstep(&self) -> Vec2 {
        self.at + turn(Vec2::new(0.0, self.half().y + 1.6), self.quarter)
    }

    pub fn meshes(&self) -> [MeshId; 2] {
        use MeshId::*;
        match (self.style, self.large) {
            (Style::Army, false) => [BunkerSmall, BunkerRoofSmall],
            (Style::Army, true) => [BunkerLarge, BunkerRoofLarge],
            (Style::Colony, false) => [ModuleSmall, ModuleRoofSmall],
            (Style::Colony, true) => [ModuleLarge, ModuleRoofLarge],
            (Style::Adobe, false) => [AdobeSmall, AdobeRoofSmall],
            (Style::Adobe, true) => [AdobeLarge, AdobeRoofLarge],
        }
    }

    /// The four walls, with the way in.
    fn walls(&self, mut f: impl FnMut(Vec2, Vec3)) {
        let h = self.half();
        let side = h.x - DOOR * 0.5;
        f(Vec2::new(0.0, -h.y + THICK * 0.5), Vec3::new(h.x * 2.0, STOREY, THICK));
        for s in [-1.0f32, 1.0] {
            f(Vec2::new(s * (h.x - THICK * 0.5), 0.0), Vec3::new(THICK, STOREY, h.y * 2.0));
            f(Vec2::new(s * (DOOR * 0.5 + side * 0.5), h.y - THICK * 0.5), Vec3::new(side, STOREY, THICK));
        }
    }

    /// What is inside: model, place as a part of the free half size, quarter turns and solid size.
    fn furniture(&self) -> &'static [(MeshId, f32, f32, u8, Vec3)] {
        use MeshId::*;
        const BED: Vec3 = Vec3::new(1.1, 1.0, 2.1);
        const SHELF: Vec3 = Vec3::new(2.0, 2.0, 0.6);
        const TABLE: Vec3 = Vec3::new(1.8, 0.9, 1.0);
        const DESK: Vec3 = Vec3::new(1.8, 1.2, 0.8);
        const RACK: Vec3 = Vec3::new(2.0, 1.8, 0.5);
        const BOX: Vec3 = Vec3::new(1.4, 1.2, 1.4);
        match self.kind {
            RoomKind::Bunker => &[(GunRack, -0.45, -1.0, 0, RACK), (ScreenDesk, 0.45, -1.0, 0, DESK), (Crate, -0.95, 0.75, 0, BOX)],
            RoomKind::Quarters => &[(Bunk, -0.95, -0.7, 0, BED), (Bunk, -0.45, -0.7, 0, BED), (Bunk, 0.45, -0.7, 0, BED), (Bunk, 0.95, -0.7, 0, BED), (MapTable, 0.80, 0.70, 0, TABLE)],
            RoomKind::Armory => &[(GunRack, -0.62, -1.0, 0, RACK), (GunRack, 0.0, -1.0, 0, RACK), (GunRack, 0.62, -1.0, 0, RACK), (Shelf, -1.0, 0.1, 1, SHELF), (MapTable, 0.75, 0.45, 0, TABLE)],
            RoomKind::Infirmary => &[(MedBed, -0.90, -0.6, 0, BED), (MedBed, 0.0, -0.6, 0, BED), (MedBed, 0.90, -0.6, 0, BED), (Shelf, -0.95, 0.85, 1, SHELF)],
            RoomKind::Lab => &[(ScreenDesk, -0.60, -1.0, 0, DESK), (ScreenDesk, 0.0, -1.0, 0, DESK), (ScreenDesk, 0.60, -1.0, 0, DESK), (MapTable, -0.65, 0.30, 0, TABLE), (MedBed, 0.80, 0.25, 0, BED)],
            RoomKind::Home => &[(Bunk, -0.90, -0.65, 0, BED), (Shelf, 0.40, -1.0, 0, SHELF), (MapTable, 0.70, 0.35, 0, TABLE)],
        }
    }

    /// Color of the lamp inside.
    fn lamp(&self) -> [f32; 3] {
        match (self.kind, self.style) {
            (RoomKind::Infirmary | RoomKind::Lab, _) => [0.75, 0.92, 1.0],
            (_, Style::Colony) => [0.62, 0.86, 1.0],
            _ => [1.0, 0.76, 0.46],
        }
    }
}

pub struct Built {
    pub blocks: Vec<Block>,
    grid: SpatialGrid,
    pub rooms: Vec<Room>,
    /// Rooms of the map, at the start of the list.
    fixed: usize,
    /// The one with furniture, and whether the player is inside.
    furnished: Option<usize>,
    pub inside: Option<usize>,
}

impl Built {
    /// Room for everything from the start: nothing grows during a battle.
    pub fn new(cell: f32, open: bool) -> Self {
        let most = if open { 1024 } else { 0 };
        Self { blocks: Vec::with_capacity(most), grid: SpatialGrid::new(cell), rooms: Vec::with_capacity(most / 8), fixed: 0, furnished: None, inside: None }
    }

    /// Rooms that come with the map.
    pub fn furnish_map(&mut self, rooms: &[Room]) {
        self.rooms.extend_from_slice(rooms);
        self.fixed = rooms.len();
        self.begin();
        self.index();
    }

    /// Empties the list of what was built, to fill it in again with `push` and `push_room`.
    pub fn begin(&mut self) {
        self.blocks.clear();
        self.rooms.truncate(self.fixed);
        (self.furnished, self.inside) = (None, None);
        for i in 0..self.fixed {
            self.wall_in(i);
        }
    }

    pub fn push(&mut self, aabb: Aabb, bullets: bool, gate: bool, owner: u16) {
        self.blocks.push(Block { aabb, bullets, gate, open: false, owner });
    }

    pub fn push_room(&mut self, room: Room) {
        self.rooms.push(room);
        self.wall_in(self.rooms.len() - 1);
    }

    fn wall_in(&mut self, i: usize) {
        let room = self.rooms[i];
        let y = terrain_height(room.at.x, room.at.y);
        let blocks = &mut self.blocks;
        room.walls(|p, size| blocks.push(Block { aabb: standing(room.at + turn(p, room.quarter), y, size, room.quarter), bullets: true, gate: false, open: false, owner: room.owner }));
    }

    pub fn index(&mut self) {
        self.grid.clear();
        for (i, b) in self.blocks.iter().enumerate() {
            self.grid.insert_aabb(i, Vec2::new(b.aabb.min.x, b.aabb.min.z), Vec2::new(b.aabb.max.x, b.aabb.max.z));
        }
        self.grid.finalize();
    }

    /// Solid boxes around `p`.
    pub fn near(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        if !self.blocks.is_empty() {
            self.grid.for_each_in_radius(p, radius, |i| {
                if !self.blocks[i].open {
                    f(&self.blocks[i].aabb);
                }
            });
        }
    }

    /// Distance to the first box that stops a bullet.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        if self.blocks.is_empty() {
            return None;
        }
        let end = origin + dir * range;
        let mut best = None;
        self.grid.for_each_in_aabb(Vec2::new(origin.x, origin.z), Vec2::new(end.x, end.z), |i| {
            let b = &self.blocks[i];
            if b.bullets && !b.open {
                if let Some(t) = b.aabb.enter_ray(origin, dir).filter(|&t| t < best.unwrap_or(range)) {
                    best = Some(t);
                }
            }
        });
        best
    }

    /// Structure that somebody at `p` touches, if it can be torn down.
    pub fn owner_near(&self, p: Vec2, reach: f32) -> Option<u16> {
        let mut best: Option<(f32, u16)> = None;
        if !self.blocks.is_empty() {
            self.grid.for_each_in_radius(p, reach, |i| {
                let b = &self.blocks[i];
                let d = p.clamp(Vec2::new(b.aabb.min.x, b.aabb.min.z), Vec2::new(b.aabb.max.x, b.aabb.max.z)).distance(p);
                if b.owner != MAP && !b.open && d <= reach && best.map_or(true, |b| d < b.0) {
                    best = Some((d, b.owner));
                }
            });
        }
        best.map(|b| b.1)
    }

    /// Opens or closes the gates of structure `owner`.
    pub fn set_gate(&mut self, owner: u16, open: bool) {
        for b in self.blocks.iter_mut().filter(|b| b.gate && b.owner == owner) {
            b.open = open;
        }
    }

    /// Loads the furniture of the room next to `p` and drops the rest. Returns whether the solid
    /// boxes changed.
    pub fn visit(&mut self, p: Vec2) -> bool {
        self.inside = self.rooms.iter().position(|r| r.contains(p));
        if self.furnished.is_some_and(|i| self.rooms[i].gap(p) < EMPTY && self.inside.map_or(true, |k| k == i)) {
            return false;
        }
        let next = self.inside.or_else(|| {
            let near = (0..self.rooms.len()).filter(|&i| self.rooms[i].gap(p) < FURNISH);
            near.min_by(|&a, &b| self.rooms[a].gap(p).total_cmp(&self.rooms[b].gap(p)))
        });
        if next == self.furnished {
            return false;
        }
        self.blocks.retain(|b| b.owner != FURNITURE);
        self.furnished = next;
        if let Some(i) = next {
            let room = self.rooms[i];
            let y = terrain_height(room.at.x, room.at.y);
            for (at, quarter, _, size) in pieces(room) {
                self.blocks.push(Block { aabb: standing(at, y, size, quarter), bullets: false, gate: false, open: false, owner: FURNITURE });
            }
        }
        self.index();
        true
    }

    /// Room of `kind` where the player is.
    pub fn visiting(&self) -> Option<&Room> {
        self.inside.map(|i| &self.rooms[i])
    }

    /// Buildings of the map, the furniture at hand and the lamp over it. `lid` is false when the
    /// view looks into the room where the player is.
    pub fn render(&self, renderer: &mut Renderer, lid: bool, reach: f32) {
        let eye = renderer.camera_pos();
        for (i, room) in self.rooms.iter().enumerate() {
            let open = !lid && self.inside == Some(i);
            let pos = Vec3::new(room.at.x, terrain_height(room.at.x, room.at.y), room.at.y);
            if pos.distance_squared(eye) > reach * reach {
                continue;
            }
            let inst = InstanceRaw::new(glam::Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(room.quarter)), pos), [1.0; 4]);
            let [shell, roof] = room.meshes();
            let (top, radius) = (pos + Vec3::Y * STOREY, room.half().length() + 1.0);
            renderer.submit_static(shell, inst, pos + Vec3::Y * 1.6, radius);
            if open {
                renderer.submit_static_shadow(roof, inst, top, radius);
            } else {
                renderer.submit_static(roof, inst, top, radius);
            }
        }
        let Some(room) = self.furnished.map(|i| self.rooms[i]) else { return };
        let y = terrain_height(room.at.x, room.at.y);
        for (at, quarter, mesh, size) in pieces(room) {
            let pos = Vec3::new(at.x, y, at.y);
            renderer.submit(mesh, InstanceRaw::new(glam::Mat4::from_rotation_translation(Quat::from_rotation_y(yaw_of(quarter)), pos), [1.0; 4]), pos + Vec3::Y * size.y * 0.5, size.length() * 0.6 + 0.3);
        }
        renderer.push_point_light(Vec3::new(room.at.x, y + 2.6, room.at.y), if room.large { 11.0 } else { 7.5 }, room.lamp(), 2.2);
    }
}

/// Owner of the furniture: it cannot be torn down either, and it goes away with its room.
const FURNITURE: u16 = u16::MAX - 1;

/// Furniture of a room on the map: place, quarter, model and size. A large one has it twice.
fn pieces(room: Room) -> impl Iterator<Item = (Vec2, u8, MeshId, Vec3)> {
    let free = room.half() - Vec2::new(THICK + 0.75, THICK + 0.5);
    let copies = if room.large { 2 } else { 1 };
    (0..copies).flat_map(move |k| {
        room.furniture().iter().filter_map(move |&(mesh, u, v, quarter, size)| {
            // Two groups, one at each side of the way in, like in a mirror
            let u = if !room.large { u } else if k == 0 { u * 0.5 - 0.56 } else { 0.56 - u * 0.5 };
            let half = turn(Vec2::new(size.x, size.z) * 0.5, quarter).abs();
            let reach = room.half() - Vec2::splat(THICK + 0.05) - half;
            let p = Vec2::new(u * free.x, v * free.y).clamp(-reach, reach);
            // Nothing between the door and the back wall
            let aside = !room.large || p.x.abs() > half.x + 0.9;
            aside.then(|| (room.at + turn(p, room.quarter), room.quarter + quarter, mesh, size))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_has_a_way_in_and_furniture_only_for_visitors() {
        for (quarter, large) in [(0u8, false), (1, false), (2, true), (3, true)] {
            for kind in [RoomKind::Bunker, RoomKind::Quarters, RoomKind::Armory, RoomKind::Infirmary, RoomKind::Lab, RoomKind::Home] {
                let mut b = Built::new(14.0, true);
                let room = Room { at: Vec2::new(20.0, -30.0), quarter, style: Style::Army, large, kind, owner: 3 };
                b.begin();
                b.push_room(room);
                b.index();
                let walls = b.blocks.len();
                assert_eq!(walls, 5);
                assert!(!b.visit(Vec2::ZERO) && b.blocks.len() == walls);
                assert!(b.visit(room.doorstep()) && b.blocks.len() > walls);
                // Straight from the doorstep to the middle
                for k in 0..=20 {
                    let p = room.doorstep().lerp(room.at + turn(Vec2::new(0.0, 0.8), quarter), k as f32 / 20.0);
                    let mut q = p;
                    b.near(p, 0.42, |c| q = c.resolve_circle_xz(q, 0.42));
                    assert!(q.distance(p) < 1e-3, "{kind:?} {quarter} {large}: blocked at {:?}", room.local(p));
                }
                b.visit(room.at);
                assert_eq!(b.inside, Some(0));
                assert_eq!(b.owner_near(room.at + turn(Vec2::new(0.0, room.half().y + 0.3), quarter) + turn(Vec2::new(2.5, 0.0), quarter), 0.5), Some(3));
                assert!(b.visit(Vec2::ZERO) && b.blocks.len() == walls);
            }
        }
    }
}
