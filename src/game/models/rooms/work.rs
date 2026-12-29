//! Offices and shops of the city. The seed of the building decides what a shop sells.

use std::f32::consts::{FRAC_PI_2, PI};

use super::civic::Gap;
use super::homes::{FACING, KITCHEN};
use super::*;
use crate::game::models::catalog::quarter_turn;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Trade {
    Grocery,
    Clothes,
    Books,
    Electronics,
    Diner,
    Barber,
    Laundry,
    Drugs,
}

impl Trade {
    pub fn of(seed: u64) -> Self {
        use Trade::*;
        [Grocery, Clothes, Diner, Books, Drugs, Electronics, Grocery, Barber, Laundry, Diner][(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as usize % 10]
    }

    pub fn sign(self) -> (&'static str, Rgb) {
        match self {
            Trade::Grocery => ("GROCERY", [0.35, 0.95, 0.40]),
            Trade::Clothes => ("CLOTHES", [1.0, 0.45, 0.62]),
            Trade::Books => ("BOOKS", [1.0, 0.70, 0.22]),
            Trade::Electronics => ("ELECTRONICS", [0.25, 0.75, 1.0]),
            Trade::Diner => ("DINER", [1.0, 0.35, 0.20]),
            Trade::Barber => ("BARBER", [0.85, 0.90, 1.0]),
            Trade::Laundry => ("LAUNDRY", [0.25, 0.85, 0.90]),
            Trade::Drugs => ("PHARMACY", [0.20, 0.95, 0.40]),
        }
    }
}

const BRIGHT: [Rgb; 6] = [[0.70, 0.14, 0.16], [0.14, 0.32, 0.66], [0.80, 0.60, 0.14], [0.20, 0.52, 0.28], [0.76, 0.76, 0.74], [0.45, 0.18, 0.50]];
const PILLS: [Rgb; 5] = [[0.80, 0.82, 0.80], [0.20, 0.45, 0.62], [0.62, 0.20, 0.18], [0.24, 0.52, 0.34], [0.78, 0.62, 0.22]];

/// Middles of the cells of a grid in a rectangle, about `step` apart.
fn grid((lo, hi): Rect, step: Vec2) -> impl Iterator<Item = Vec2> {
    let n = ((hi - lo) / step).floor().max(Vec2::ZERO);
    let gap = (hi - lo) / n.max(Vec2::ONE);
    (0..(n.x * n.y) as i32).map(move |k| lo + gap * (v((k % n.x as i32) as f32, (k / n.x as i32) as f32) + 0.5))
}

impl Maker<'_> {
    /// People around a room, where there is nothing: some of them walk.
    fn visitors(&mut self, (lo, hi): Rect, n: usize, r: &mut StdRng) {
        for k in 0..n {
            let spot = (0..12).map(|_| v(r.gen_range(lo.x + 0.6..hi.x - 0.6), r.gen_range(lo.y + 0.6..hi.y - 0.6))).find(|&p| self.clear_over(p - 0.42, p + 0.42, 0.0) && self.apart_from_people(p));
            let Some(p) = spot else { continue };
            let long = (3..=7).rev().map(|d| d as f32).find(|&d| self.clear_over(p - 0.42, p + v(0.42, d + 0.42), 0.0));
            match long {
                Some(d) if k % 3 == 0 => self.walker(p, p + Vec2::Y * d, Role::Guest, r),
                _ => self.person(p, 0.0, r.gen_range(-PI..PI), Act::Stand, Role::Guest, r),
            }
        }
    }

    fn apart_from_people(&self, p: Vec2) -> bool {
        self.out.spots.iter().all(|s| flat(s.at).distance(p) > 0.9)
    }

    /// Long table with a screen at its end, and who listens.
    fn meeting(&mut self, (lo, hi): Rect, r: &mut StdRng) {
        let c = (lo + hi) * 0.5;
        let long = (hi.y - lo.y - 3.0).clamp(1.6, 4.0);
        let half = v(1.25, long * 0.5 + 0.2);
        if !self.clear(c - half, c + half) {
            return;
        }
        self.body(c, 0, (1.2, 0.76, long));
        self.deco(c, 0.70, (1.2, 0.06, long), Stuff::Wood, OAK);
        for s in [-1.0f32, 1.0] {
            self.deco(c + Vec2::Y * s * long * 0.35, 0.0, (0.7, 0.70, 0.10), Stuff::Plain, STEEL);
        }
        let n = (long / 0.85) as i32;
        for i in 0..n {
            for s in [-1.0f32, 1.0] {
                let seat = c + v(s * 0.92, (i as f32 + 0.5 - n as f32 * 0.5) * 0.85);
                self.put(MeshId::SwivelChair, seat, 0.0, if s > 0.0 { 3 } else { 1 }, PLAIN);
                if r.gen_bool(0.35) {
                    self.person(seat, 0.47, -s * FRAC_PI_2, Act::Sit, Role::Guest, r);
                }
            }
        }
    }

    /// Open floor of desks, and at the right a meeting room, the manager and where they have lunch.
    pub(super) fn offices(&mut self, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + if self.s.has_stairs() { WELL + HALL } else { 0.0 };
        let mut right = hi.x;
        if self.s.core.is_none() && hi.x - x0 > 15.0 && hi.y - lo.y > 14.0 {
            right = self.dodge(hi.x - 6.0, &[0, 2]);
            let d = hi.y - lo.y;
            let (a, b) = (self.dodge(lo.y + d * 0.30, &[1]), self.dodge(lo.y + d * 0.62, &[1]));
            self.wall(true, right, (lo.y, a), &[(lo.y + (a - lo.y) * 0.5, Gap::Door)], paint);
            self.wall(true, right, (a, b), &[(a + 1.1, Gap::Door), (a + (b - a) * 0.5 + 0.9, Gap::Glass(2.2))], paint);
            self.wall(true, right, (b, hi.y), &[(b + 1.1, Gap::Door), (b + (hi.y - b) * 0.5 + 0.9, Gap::Glass(3.0))], paint);
            for z in [a, b] {
                self.wall(false, z, (right, hi.x), &[], paint);
            }
            for (z, name) in [(lo.y + (a - lo.y) * 0.5, "BREAK ROOM"), (a + 1.1, "MANAGER"), (b + 1.1, "MEETING")] {
                self.sign(v(right - 0.07, z), 2.35, Vec2::NEG_X, name, 0.022, [0.75, 0.85, 1.0]);
            }
            self.columns();
            let room = |from: f32, to: f32| (v(right + 0.07, from), v(hi.x, to));
            // Lunch
            let lunch = room(lo.y, a - 0.07);
            self.kitchen_row(lunch, 1, &KITCHEN, r);
            let c = (lunch.0 + lunch.1) * 0.5;
            for at in [c - Vec2::X * 0.4, c - v(0.4, 1.3), c - v(0.4, -1.3)] {
                if self.clear(at - v(0.8, 1.05), at + v(0.8, 1.05)) {
                    self.dinner(at, 0.35, Role::Guest, r);
                    break;
                }
            }
            self.lamp(c);
            // Manager
            let boss = room(a + 0.07, b - 0.07);
            let c = (boss.0 + boss.1) * 0.5 + Vec2::X * 0.5;
            if self.clear(c - v(0.85, 0.45), c + v(0.85, 1.2)) {
                self.station(c, 0, 0.8, Role::Guest, r);
                self.put(MeshId::WoodChair, c - Vec2::Y * 0.95, 0.0, 0, PLAIN);
            }
            self.against(boss, 1, MeshId::Bookcase, 0.0, PLAIN);
            self.against(boss, 2, MeshId::Bookcase, 1.0, PLAIN);
            self.against(boss, 0, MeshId::Sofa, 0.8, [0.36, 0.30, 0.26]);
            self.against(boss, 2, MeshId::BroadleafPlant, 0.3, PLAIN);
            self.lamp(c);
            let meet = room(b + 0.07, hi.y);
            self.meeting(meet, r);
            self.screens(v((right + hi.x) * 0.5, b + 0.08), 0, 1, (2.0, 1.1), 1.1, [0.10, 0.34, 0.62]);
            self.lamp((meet.0 + meet.1) * 0.5);
        }
        if right == hi.x {
            self.columns();
        }
        let floor = (v(x0 + 0.2, lo.y + 0.2), v(right - 0.3, hi.y - 0.2));
        // Along the walls: files, plants and the water
        for (side, mesh, wish) in [(2, MeshId::FilingCabinet, 0.2), (2, MeshId::FilingCabinet, 0.2), (2, MeshId::FilingCabinet, 0.2), (0, MeshId::BroadleafPlant, 1.0), (0, MeshId::PottedPlant, 0.0), (2, MeshId::BroadleafPlant, 1.0), (0, MeshId::DrinksFridge, 0.5)] {
            self.against((v(x0, lo.y), v(right - 0.07, hi.y)), side, mesh, wish, PLAIN);
        }
        // Desks in pairs, face to face, with an aisle between the rows
        for at in grid((floor.0 + v(0.6, 0.5), floor.1 - v(0.4, 0.5)), v(r.gen_range(3.1..3.6), 3.0)) {
            if r.gen_bool(0.9) && self.clear(at - v(1.35, 0.85), at + v(1.35, 0.85)) {
                self.station(at - Vec2::X * 0.38, 3, 0.42, Role::Guest, r);
                self.station(at + Vec2::X * 0.38, 1, 0.42, Role::Guest, r);
            }
        }
        self.visitors(floor, 3, r);
        self.lamps();
    }

    pub(super) fn shop(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + if self.s.has_stairs() { WELL + HALL } else { 0.0 };
        let room = (v(x0, lo.y), hi);
        if self.s.style().roof.is_some() {
            let p = self.s.roof_door();
            self.keep(p - v(0.8, 0.8), p + v(0.8, 0.9));
        }
        self.front_soffit();
        self.columns();
        let trade = Trade::of(self.s.seed);
        let (name, col) = trade.sign();
        // Over whoever comes in, at the back
        self.sign(v((x0 + hi.x) * 0.5, lo.y), 2.75, Vec2::Y, name, 0.07, col);
        // Where people walk and things are shown
        let inner = (v(x0 + 0.3, lo.y + 1.1), v(hi.x - 0.9, hi.y - 2.3));
        match trade {
            Trade::Grocery => return self.grocery(r),
            Trade::Clothes => {
                self.pay_desk(room, r);
                self.wall_boards(room, 1, 3, (0.28, 0.13), &BRIGHT, r);
                for at in grid(inner, v(2.6, 1.9)) {
                    if self.clear(at - v(0.9, 0.45), at + v(0.9, 0.45)) {
                        self.rack(at, 0, r);
                    }
                }
                for wish in [0.2, 0.8] {
                    if let Some(at) = self.wall_place(room, 2, (0.8, 2.0, 0.5), wish) {
                        self.part(at, 0, (0.0, -0.20), 0.25, (0.70, 1.75, 0.04), Stuff::Wood, OAK);
                        self.part(at, 0, (0.0, -0.17), 0.30, (0.60, 1.65, 0.02), Stuff::Plain, [0.52, 0.60, 0.64]);
                    }
                }
            }
            Trade::Books => {
                self.pay_desk(room, r);
                for k in 0..8 {
                    self.against(room, 1, MeshId::Bookcase, k as f32 / 8.0, PLAIN);
                    self.against(room, 2, MeshId::Bookcase, k as f32 / 8.0, PLAIN);
                }
                for at in grid(inner, v(2.6, 2.0)) {
                    if self.clear(at - v(1.02, 0.34), at + v(1.02, 0.34)) {
                        // Two cases each way, back to back
                        for (x, z, q) in [(-0.51f32, -0.165f32, 2u8), (0.51, -0.165, 2), (-0.51, 0.165, 0), (0.51, 0.165, 0)] {
                            self.stand(MeshId::Bookcase, at + v(x, z), q, PLAIN);
                        }
                    }
                }
            }
            Trade::Electronics => {
                self.pay_desk(room, r);
                if let Some(at) = self.wall_place(room, 1, (5.4, 2.4, 0.2), 0.4) {
                    self.screens(v(hi.x - 0.01, at.y), 3, 3, (1.6, 0.95), 1.15, [0.18, 0.44, 0.80]);
                }
                for at in grid(inner, v(2.7, 2.2)) {
                    if self.clear(at - v(0.75, 0.55), at + v(0.75, 0.55)) {
                        self.stand(MeshId::DiningTable, at, 0, [0.82, 0.84, 0.86]);
                        for (x, q) in [(-0.36f32, 0u8), (0.36, 2)] {
                            self.put(MeshId::Computer, at + Vec2::X * x, 0.75, q, PLAIN);
                        }
                    }
                }
            }
            Trade::Diner => {
                let w = (hi.x - x0 - 3.2).clamp(2.4, 7.0);
                let red = [0.55, 0.06, 0.05];
                if let Some(at) = self.wall_place(room, 2, (w, 0.6, 3.4), 1.0) {
                    let c = v(at.x, lo.y + 2.45);
                    self.counter_desk(c, 0, w, red, 2, Role::Guest, r);
                    for (mesh, x) in [(MeshId::Grill, -0.30f32), (MeshId::KitchenCounter, 0.0), (MeshId::Stove, 0.0), (MeshId::Fridge, 0.4)] {
                        self.against((v(c.x - w * 0.5, lo.y), v(c.x + w * 0.5, lo.y + 1.5)), 2, mesh, 0.5 + x, PLAIN);
                    }
                    let n = (w / 0.8) as i32;
                    for i in 0..n {
                        let at = c + v((i as f32 + 0.5 - n as f32 * 0.5) * 0.8, 0.85);
                        self.deco(at, 0.0, (0.36, 0.03, 0.36), Stuff::Plain, STEEL);
                        self.deco(at, 0.03, (0.05, 0.62, 0.05), Stuff::Plain, STEEL);
                        self.deco(at, 0.65, (0.36, 0.08, 0.36), Stuff::Cloth, red);
                    }
                    self.keep(c + v(-w * 0.5, 0.3), c + v(w * 0.5, 1.4));
                }
                for at in grid((v(x0 + 0.1, lo.y + 3.6), v(hi.x - 0.1, hi.y - 0.2)), v(2.4, 2.5)) {
                    if self.clear(at - v(0.8, 1.06), at + v(0.8, 1.06)) {
                        self.dinner(at, 0.4, Role::Guest, r);
                    }
                }
            }
            Trade::Barber => {
                let mut z = lo.y + 1.6;
                while z < hi.y - 2.6 {
                    let at = v(hi.x - 1.35, z);
                    if self.clear(at - v(0.5, 0.75), v(hi.x, z + 0.75)) {
                        self.part(at, 3, (0.0, -1.32), 0.95, (1.1, 1.2, 0.04), Stuff::Plain, [0.52, 0.60, 0.64]);
                        self.part(at, 3, (0.0, -1.30), 2.18, (1.0, 0.06, 0.06), Stuff::Light, [0.95, 0.92, 0.84]);
                        self.add(v(hi.x - 0.36, z - 0.6), v(hi.x, z + 0.6), (0.72, 0.78), Stuff::Wood, PINE, true, false);
                        self.stand(MeshId::SwivelChair, at, 1, [0.55, 0.16, 0.14]);
                        if r.gen_bool(0.6) {
                            self.person(at, 0.47, FRAC_PI_2, Act::Sit, Role::Guest, r);
                            self.person(at - Vec2::X * 0.72, 0.0, FRAC_PI_2, Act::Stand, Role::Guest, r);
                        }
                    }
                    z += 1.9;
                }
                self.waiting(room, r);
                self.against(room, 2, MeshId::Washbasin, 0.9, PLAIN);
                self.against(room, 2, MeshId::Washbasin, 0.75, PLAIN);
                self.against(room, 2, MeshId::Drawers, 0.5, PLAIN);
                self.against(room, 0, MeshId::BroadleafPlant, 1.0, PLAIN);
            }
            Trade::Laundry => {
                for (side, wish) in [(1usize, 0.0f32), (2, 1.0)] {
                    for _ in 0..12 {
                        self.washer(room, side, wish, r);
                    }
                }
                for at in grid(inner, v(3.0, 2.6)) {
                    if self.clear(at - v(0.75, 0.5), at + v(0.75, 0.5)) {
                        self.stand(MeshId::DiningTable, at, 0, [0.90, 0.92, 0.94]);
                        for x in [-0.4f32, 0.1, 0.45] {
                            let c = BRIGHT[r.gen_range(0..BRIGHT.len())];
                            self.deco(at + v(x, r.gen_range(-0.2..0.2)), 0.75, (0.34, 0.06 + 0.05 * r.gen_range(0..4) as f32, 0.30), Stuff::Cloth, c);
                        }
                    }
                }
                self.waiting(room, r);
            }
            Trade::Drugs => {
                let w = (hi.x - x0 - 3.0).clamp(2.2, 5.0);
                if let Some(at) = self.wall_place(room, 2, (w, 0.6, 2.6), 1.0) {
                    self.counter_desk(v(at.x, lo.y + 1.85), 0, w, [0.06, 0.34, 0.16], 1, Role::Doctor, r);
                    self.boards(v(at.x, lo.y + 0.2), 0, w - 0.3, 4, (0.20, 0.24), &PILLS, r);
                    self.keep(v(at.x - w * 0.5, lo.y), v(at.x + w * 0.5, lo.y + 3.0));
                }
                self.wall_boards(room, 1, 4, (0.20, 0.24), &PILLS, r);
                for at in grid(inner, v(2.8, 1.9)) {
                    if self.clear(at - v(1.0, 0.45), at + v(1.0, 0.45)) {
                        self.boards(at, 0, 1.9, 3, (0.20, 0.24), &PILLS, r);
                        for x in [-0.96f32, 0.96] {
                            self.deco(at + Vec2::X * x, 0.0, (0.03, 1.62, 0.36), Stuff::Wood, PINE);
                        }
                        self.deco(at, 0.0, (1.9, 0.30, 0.34), Stuff::Wood, mul_rgb(PINE, 0.7));
                    }
                }
            }
        }
        self.visitors(inner, 4, r);
        self.lamps();
    }

    /// The facade of some shops comes in over the windows: a box of the ceiling hides it.
    pub(super) fn front_soffit(&mut self) {
        let (lo, hi, tall) = (self.s.lo, self.s.hi, self.tall);
        if tall > 3.0 {
            self.add(v(lo.x, hi.y - 0.55), hi, (2.75, tall), Stuff::Plain, WHITE, true, true);
        }
    }

    /// Till by the front, on the side away from the door.
    fn pay_desk(&mut self, room: Rect, r: &mut StdRng) {
        let far = self.s.door < (room.0.x + room.1.x) * 0.5;
        let at = v(if far { room.1.x - 1.7 } else { room.0.x + 1.0 }, room.1.y - 1.6);
        if self.clear(at - v(0.45, 1.15), at + v(1.35, 1.15)) {
            self.till(at, 0, r);
            self.keep(at - v(0.4, 1.1), at + v(1.4, 1.1));
        }
    }

    /// Shelves of small things along a wall, in pieces of two meters.
    fn wall_boards(&mut self, room: Rect, side: usize, rows: usize, size: (f32, f32), cols: &[Rgb], r: &mut StdRng) {
        for k in 0..6 {
            if let Some(at) = self.wall_place(room, side, (2.0, 0.45 + rows as f32 * 0.46, 0.36), k as f32 / 6.0) {
                self.boards(at, FACING[side], 1.96, rows, size, cols, r);
            }
        }
    }

    fn waiting(&mut self, room: Rect, r: &mut StdRng) {
        for side in [3usize, 0, 2] {
            if let Some(at) = self.wall_place(room, side, (2.4, 0.9, 0.62), 0.6) {
                self.seats(at, 4, FACING[side], [0.12, 0.14, 0.20], 0.4, Role::Guest, r);
                return;
            }
        }
    }

    fn washer(&mut self, room: Rect, side: usize, wish: f32, r: &mut StdRng) {
        let Some(at) = self.wall_place(room, side, (0.70, 1.0, 0.68), wish) else { return };
        let q = FACING[side];
        self.body(at, q, (0.68, 1.0, 0.68));
        self.part(at, q, (0.0, 0.0), 0.0, (0.68, 0.98, 0.66), Stuff::Plain, [0.72, 0.74, 0.76]);
        self.part(at, q, (0.0, 0.335), 0.80, (0.62, 0.14, 0.02), Stuff::Plain, [0.10, 0.12, 0.16]);
        self.part(at, q, (0.0, 0.335), 0.24, (0.44, 0.44, 0.03), Stuff::Plain, STEEL);
        let c = BRIGHT[r.gen_range(0..BRIGHT.len())];
        self.part(at, q, (0.0, 0.345), 0.30, (0.32, 0.32, 0.03), Stuff::Plain, mul_rgb(c, 0.45));
        self.part(at, q, (0.22, 0.345), 0.85, (0.06, 0.04, 0.02), Stuff::Light, if r.gen_bool(0.5) { [0.10, 0.90, 0.30] } else { [0.90, 0.20, 0.10] });
    }

    fn grocery(&mut self, r: &mut StdRng) {
        self.store(r);
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + if self.s.has_stairs() { WELL + HALL } else { 0.0 };
        // Who charges stands at the inner side of the till
        let till = self.out.models.iter().find(|m| m.mesh == MeshId::Checkout).map(|m| flat(m.at));
        if let Some(at) = till {
            let p = at + quarter_turn(1, v(0.85, 0.0));
            if self.clear(p - 0.25, p + 0.25) {
                self.person(p, 0.0, 0.0, Act::Stand, Role::Guest, r);
            }
        }
        self.visitors((v(x0, lo.y), hi), 4, r);
    }
}
