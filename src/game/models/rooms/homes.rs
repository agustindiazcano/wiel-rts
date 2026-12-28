//! Insides of houses and flats: each room is for something, and things stand where they would. Rooms
//! change of size with the building, so nothing has a fixed place: `against` looks for one along
//! a wall, away from doors, windows and whatever is there already.

use std::f32::consts::{FRAC_PI_2, PI};

use super::civic::Gap;
use super::*;
use crate::game::models::catalog::quarter_turn;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

const FABRICS: [Rgb; 6] = [[0.32, 0.60, 0.50], [0.85, 0.36, 0.30], [0.36, 0.48, 0.90], [0.95, 0.76, 0.36], [0.55, 0.55, 0.58], [0.62, 0.42, 0.58]];
const TILE: Rgb = [0.52, 0.58, 0.60];
const CERAMIC: Rgb = [0.82, 0.83, 0.82];

pub(super) const KITCHEN: [MeshId; 4] = [MeshId::Fridge, MeshId::KitchenCounter, MeshId::Stove, MeshId::KitchenCounter];

/// Quarter turns of something with its back to a side: front, right, back and left.
pub(super) const FACING: [u8; 4] = [2, 3, 0, 1];

impl Maker<'_> {
    // ----------------------------------------------------------------------- where things fit

    /// How many windows a side has on this floor.
    pub(super) fn window_count(&self, side: usize) -> usize {
        let (s, st) = (self.s, self.s.style());
        let street = self.k == 0 && s.has_street();
        if s.blind[side] || street && st.usage != Usage::House && !st.usage.is_civic() { 0 } else { st.cols[side] as usize }
    }

    /// Ends of a window along its side.
    pub(super) fn window(&self, side: usize, c: usize) -> (f32, f32) {
        let (s, st) = (self.s, self.s.style());
        let (len, mid, k) = if side % 2 == 0 {
            (s.outer.1.x - s.outer.0.x, 0.0, s.scale.x)
        } else {
            (s.outer.1.y - s.outer.0.y, (s.outer.0.y + s.outer.1.y) * 0.5, s.scale.z)
        };
        let m = mid - len * 0.5 + (c as f32 + 0.5) * len / st.cols[side].max(1) as f32;
        (m - st.win.0 * k * 0.5, m + st.win.0 * k * 0.5)
    }

    fn glazed(&self, side: usize, a: f32, b: f32) -> bool {
        (0..self.window_count(side)).any(|c| {
            let (l, r) = self.window(side, c);
            a < r + 0.04 && b > l - 0.04
        })
    }

    /// The place closest to `line` for a wall that ends at these sides, and not in a window.
    pub(super) fn dodge(&self, line: f32, sides: &[usize]) -> f32 {
        (0..16).flat_map(|k| [line - k as f32 * 0.1, line + k as f32 * 0.1]).find(|&u| sides.iter().all(|&s| !self.glazed(s, u - 0.12, u + 0.12))).unwrap_or(line)
    }

    /// Nothing will stand here.
    pub(super) fn keep(&mut self, a: Vec2, b: Vec2) {
        if let Some(w) = self.ways.iter_mut().find(|w| w.0 == w.1) {
            *w = (a.min(b), a.max(b));
        }
    }

    /// From here on, things go only in this room: what is far away is not looked at.
    fn focus(&mut self, (lo, hi): Rect) {
        self.part = (lo - 2.0, hi + 2.0);
        let (part, pieces) = (self.part, &self.out.pieces);
        self.near.clear();
        self.near.extend(pieces.iter().enumerate().filter(|(_, p)| p.solid && flat(p.lo).cmplt(part.1).all() && flat(p.hi).cmpgt(part.0).all()).map(|(i, _)| i as u16));
    }

    fn solids(&self) -> impl Iterator<Item = &Piece> {
        self.near.iter().map(|&i| &self.out.pieces[i as usize])
    }

    /// Whether there is nothing in the rectangle over `from` meters, and it blocks no door.
    pub(super) fn clear_over(&self, a: Vec2, b: Vec2, from: f32) -> bool {
        let apart = |lo: Vec2, hi: Vec2| a.x > hi.x - 0.01 || b.x < lo.x + 0.01 || a.y > hi.y - 0.01 || b.y < lo.y + 0.01;
        self.free(a, b)
            && self.ways.iter().all(|w| w.0 == w.1 || apart(w.0, w.1))
            && self.solids().all(|p| p.hi.y < self.y + from + 0.05 || p.lo.y > self.y + 2.1 || apart(flat(p.lo), flat(p.hi)))
            && self.out.doors.iter().filter(|d| !d.front).all(|d| {
                let half = d.along.abs() * (d.width * 0.5 + 0.08) + v(d.along.y, d.along.x).abs() * 1.18;
                apart(flat(d.middle()) - half, flat(d.middle()) + half)
            })
    }

    pub(super) fn clear(&self, a: Vec2, b: Vec2) -> bool {
        self.clear_over(a, b, 0.0) && self.leaves_way(a, b)
    }

    /// Whether people can still go around something that stands in the rectangle: what is joined near
    /// it stays joined, so no room is ever closed by its furniture.
    fn leaves_way(&self, a: Vec2, b: Vec2) -> bool {
        const STEP: f32 = 0.25;
        const SIDE: usize = 40;
        const NEAR: f32 = 0.42;
        let from = ((a - 1.4 - self.s.lo) / STEP).floor().max(Vec2::ZERO);
        let to = ((b + 1.4).min(self.s.hi) - self.s.lo) / STEP;
        let (nx, nz) = (((to.x - from.x).ceil() as usize).min(SIDE), ((to.y - from.y).ceil() as usize).min(SIDE));
        let at = |x: usize, z: usize| self.s.lo + (from + v(x as f32, z as f32) + 0.5) * STEP;
        // 1: somebody fits. 2: also with this in place. 4 and 8: reached in each case
        let mut cells = [3u8; SIDE * SIDE];
        let mut mark = |lo: Vec2, hi: Vec2, keep: u8| {
            let i = ((lo - NEAR - self.s.lo) / STEP - from - 0.5).ceil().max(Vec2::ZERO);
            let j = ((hi + NEAR - self.s.lo) / STEP - from + 0.5).ceil().max(Vec2::ZERO);
            for z in i.y as usize..nz.min(j.y as usize) {
                for x in i.x as usize..nx.min(j.x as usize) {
                    let p = at(x, z);
                    if p.clamp(lo, hi).distance(p) < NEAR {
                        cells[z * SIDE + x] &= keep;
                    }
                }
            }
        };
        for p in self.solids().filter(|p| p.hi.y > self.y + 0.45 && p.lo.y < self.y + 1.7) {
            mark(flat(p.lo), flat(p.hi), 0);
        }
        mark(a, b, 1);
        let mut queue = [0u16; SIDE * SIDE];
        let mut fill = |cells: &mut [u8], start: usize, open: u8| {
            let (mut head, mut n, mut edge) = (0, 1, false);
            queue[0] = start as u16;
            cells[start] |= open << 2;
            while head < n {
                let c = queue[head] as usize;
                head += 1;
                let (x, z) = (c % SIDE, c / SIDE);
                edge |= x == 0 || z == 0 || x + 1 == nx || z + 1 == nz;
                for (go, d) in [(x > 0, c.wrapping_sub(1)), (x + 1 < nx, c + 1), (z > 0, c.wrapping_sub(SIDE)), (z + 1 < nz, c + SIDE)] {
                    if go && cells[d] & open != 0 && cells[d] & (open << 2) == 0 {
                        cells[d] |= open << 2;
                        queue[n] = d as u16;
                        n += 1;
                    }
                }
            }
            // What goes on past the edge may be large
            n + edge as usize * 1000
        };
        // Each part that was whole keeps one part, and loses a couple of corners at most
        for start in 0..nz * SIDE {
            if start % SIDE >= nx || cells[start] & 5 != 1 {
                continue;
            }
            fill(&mut cells, start, 1);
            let (mut all, mut most) = (0, 0);
            for c in 0..nz * SIDE {
                if c % SIDE < nx && cells[c] & 6 == 6 && cells[c] & 8 == 0 {
                    let n = fill(&mut cells, c, 2);
                    all += n;
                    most = most.max(n);
                }
            }
            if all > most + 2 {
                return false;
            }
        }
        true
    }

    /// Place for something of `w` by `d` meters and `h` high with its back to a side of a room, as
    /// close as it can to `wish`, from 0 to 1 along it.
    pub(super) fn wall_place(&self, room: Rect, side: usize, (w, h, d): (f32, f32, f32), wish: f32) -> Option<Vec2> {
        let (lo, hi) = room;
        let (a, b) = if side % 2 == 0 { (lo.x, hi.x) } else { (lo.y, hi.y) };
        let span = b - a - w - 0.04;
        if span < 0.0 {
            return None;
        }
        let edge = [self.s.hi.y, self.s.hi.x, self.s.lo.y, self.s.lo.x][side];
        let mine = [hi.y, hi.x, lo.y, lo.x][side];
        let (outer, sill) = ((edge - mine).abs() < 0.1, self.s.style().win.1 * self.s.scale.y);
        let at = |u: f32| match side {
            0 => v(u, hi.y - d * 0.5 - 0.01),
            1 => v(hi.x - d * 0.5 - 0.01, u),
            2 => v(u, lo.y + d * 0.5 + 0.01),
            _ => v(lo.x + d * 0.5 + 0.01, u),
        };
        let half = if side % 2 == 0 { v(w, d) } else { v(d, w) } * 0.5;
        let start = a + 0.02 + w * 0.5 + span * wish;
        (0..=(span / 0.1) as i32 + 1)
            .flat_map(|k| [start + k as f32 * 0.1, start - k as f32 * 0.1])
            .filter(|u| (a + 0.02 + w * 0.5..=b - 0.02 - w * 0.5 + 1e-3).contains(u))
            .filter(|&u| !(outer && h > sill + 0.45 && self.glazed(side, u - w * 0.5, u + w * 0.5)) && self.clear_over(at(u) - half, at(u) + half, 0.0))
            .step_by(2)
            .find(|&u| self.leaves_way(at(u) - half, at(u) + half))
            .map(at)
    }

    /// Stands a model against a wall of a room, if there is a place for it.
    pub(super) fn against(&mut self, room: Rect, side: usize, mesh: MeshId, wish: f32, tint: Rgb) -> Option<Vec2> {
        let size = Placed { mesh, at: Vec3::ZERO, quarter: 0, tint }.size();
        let at = self.wall_place(room, side, (size.x, size.y, size.z), wish)?;
        self.stand(mesh, at, FACING[side], tint);
        Some(at)
    }

    /// The same, at whichever side it fits, from `first` on.
    pub(super) fn somewhere(&mut self, room: Rect, first: usize, mesh: MeshId, wish: f32, tint: Rgb) -> Option<(Vec2, usize)> {
        (0..4).map(|k| (first + k) % 4).find_map(|side| self.against(room, side, mesh, wish, tint).map(|at| (at, side)))
    }

    // ----------------------------------------------------------------------- what makes it a home

    fn ceiling_lamp(&mut self, at: Vec2) {
        let h = self.tall;
        self.deco(at, h - 0.05, (0.16, 0.05, 0.16), Stuff::Plain, STEEL);
        self.deco(at, h - 0.17, (0.42, 0.12, 0.42), Stuff::Light, [0.95, 0.84, 0.62]);
        if self.out.lamps.len() < LAMPS {
            self.out.lamps.push(Vec3::new(at.x, self.y + h - 0.5, at.y));
        }
    }

    /// Rail with its two curtains at each window of a room.
    fn curtains(&mut self, (lo, hi): Rect, col: Rgb) {
        let st = self.s.style();
        let (sill, head) = (st.win.1 * self.s.scale.y, ((st.win.1 + st.win.2) * self.s.scale.y).min(self.tall - 0.12));
        for side in 0..4 {
            let edge = [self.s.hi.y, self.s.hi.x, self.s.lo.y, self.s.lo.x][side];
            let mine = [hi.y, hi.x, lo.y, lo.x][side];
            if (edge - mine).abs() > 0.1 {
                continue;
            }
            let (a, b) = if side % 2 == 0 { (lo.x, hi.x) } else { (lo.y, hi.y) };
            let into = if side < 2 { -1.0 } else { 1.0 };
            let at = |u: f32, w: f32| if side % 2 == 0 { v(u, edge + into * w) } else { v(edge + into * w, u) };
            for c in 0..self.window_count(side) {
                let (l, r) = self.window(side, c);
                if l < a + 0.05 || r > b - 0.05 {
                    continue;
                }
                let (from, to) = ((l - 0.16).max(a), (r + 0.16).min(b));
                self.add(at(from, 0.03), at(to, 0.06), (head + 0.04, head + 0.07), Stuff::Plain, STEEL, false, false);
                let w = (r - l) * 0.24;
                for (x0, x1) in [(from, from + w), (to - w, to)] {
                    for k in 0..3 {
                        let (p, q) = (x0 + (x1 - x0) * k as f32 / 3.0, x0 + (x1 - x0) * (k + 1) as f32 / 3.0);
                        self.add(at(p, 0.02), at(q, 0.06 + 0.02 * (k % 2) as f32), (sill - 0.22, head + 0.05), Stuff::Cloth, mul_rgb(col, 0.88 + 0.12 * (k % 2) as f32), false, false);
                    }
                }
            }
        }
    }

    /// Something in a frame on one of the walls, where there is nothing tall.
    fn picture(&mut self, room: Rect, r: &mut StdRng) {
        let (w, h) = (r.gen_range(0.5..0.95), r.gen_range(0.4..0.65));
        let side = r.gen_range(0..4);
        let Some(at) = self.wall_place_over(room, side, w, r.gen_range(0.1..0.9)) else { return };
        let q = FACING[side];
        let col = FABRICS[r.gen_range(0..FABRICS.len())];
        self.part(at, q, (0.0, 0.0), 1.45, (w, h, 0.035), Stuff::Wood, mul_rgb(OAK, 0.6));
        self.part(at, q, (0.0, 0.02), 1.50, (w - 0.1, h - 0.1, 0.02), Stuff::Plain, mul_rgb(col, 0.75));
        self.part(at, q, (w * 0.1, 0.028), 1.50, (w * 0.4, h * 0.45, 0.02), Stuff::Plain, mul_rgb(col, 0.4));
    }

    /// As `wall_place`, for what hangs over the furniture.
    fn wall_place_over(&self, (lo, hi): Rect, side: usize, w: f32, wish: f32) -> Option<Vec2> {
        let (a, b) = if side % 2 == 0 { (lo.x, hi.x) } else { (lo.y, hi.y) };
        let span = b - a - w - 0.2;
        if span < 0.0 {
            return None;
        }
        let at = |u: f32| [v(u, hi.y - 0.025), v(hi.x - 0.025, u), v(u, lo.y + 0.025), v(lo.x + 0.025, u)][side];
        let half = if side % 2 == 0 { v(w * 0.5, 0.02) } else { v(0.02, w * 0.5) };
        let start = a + 0.1 + w * 0.5 + span * wish;
        (0..12)
            .flat_map(|k| [start + k as f32 * 0.2, start - k as f32 * 0.2])
            .filter(|u| (a + 0.1 + w * 0.5..=b - 0.1 - w * 0.5).contains(u))
            .find(|&u| !self.glazed(side, u - w * 0.5, u + w * 0.5) && self.clear_over(at(u) - half, at(u) + half, 1.4))
            .map(at)
    }

    fn tiles(&mut self, (lo, hi): Rect, size: f32, col: Rgb) {
        self.add(lo, hi, (0.018, 0.026), Stuff::Plain, col, false, false);
        let n = ((hi - lo) / size).floor();
        for (along_x, count) in [(true, n.y as i32), (false, n.x as i32)] {
            for k in 1..=count {
                let u = k as f32 * size;
                let (a, b) = if along_x { (v(lo.x, lo.y + u - 0.006), v(hi.x, lo.y + u + 0.006)) } else { (v(lo.x + u - 0.006, lo.y), v(lo.x + u + 0.006, hi.y)) };
                self.add(a, b, (0.020, 0.028), Stuff::Plain, mul_rgb(col, 0.6), false, false);
            }
        }
    }

    fn rug(&mut self, at: Vec2, size: Vec2, col: Rgb) {
        self.deco(at, 0.022, (size.x, 0.012, size.y), Stuff::Cloth, mul_rgb(col, 0.55));
        self.deco(at, 0.030, (size.x - 0.3, 0.010, size.y - 0.3), Stuff::Cloth, mul_rgb(col, 0.8));
    }

    /// Table with chairs, and what somebody left on it.
    fn dining(&mut self, room: Rect, eating: f64, r: &mut StdRng) -> bool {
        let half = v(1.05, 1.12);
        let (lo, hi) = (room.0 + half, room.1 - half);
        if lo.cmpgt(hi).any() {
            return false;
        }
        let Some(at) = (0..24).map(|k| if k == 0 { (lo + hi) * 0.5 } else { v(r.gen_range(lo.x..=hi.x), r.gen_range(lo.y..=hi.y)) }).find(|&at| self.clear(at - half, at + half)) else { return false };
        self.stand(MeshId::DiningTable, at, 0, PLAIN);
        for (x, s) in [(-0.33f32, -1.0f32), (0.33, -1.0), (-0.33, 1.0), (0.33, 1.0)] {
            let seat = at + v(x + r.gen_range(-0.04..0.04), s * r.gen_range(0.66..0.76));
            self.put(MeshId::WoodChair, seat, 0.0, if s > 0.0 { 2 } else { 0 }, PLAIN);
            if r.gen_bool(eating) {
                self.person(seat, 0.45, if s > 0.0 { PI } else { 0.0 }, Act::Sit, Role::Guest, r);
                self.deco(at + v(x, s * 0.26), 0.75, (0.24, 0.02, 0.24), Stuff::Plain, CERAMIC);
            }
        }
        for (mesh, x) in [(MeshId::Bread, -0.12f32), (MeshId::Apple, 0.10), (MeshId::Bananas, 0.30), (MeshId::WaterBottle, -0.45)] {
            if r.gen_bool(0.5) {
                self.put(mesh, at + v(x, r.gen_range(-0.08..0.08)), 0.75, r.gen_range(0..4), PLAIN);
            }
        }
        true
    }

    /// Box on a wall that nothing else may hang over, `back` meters from what stands under it.
    fn hang(&mut self, at: Vec2, q: u8, back: f32, y: f32, (w, h, d): (f32, f32, f32), stuff: Stuff, col: Rgb) {
        let (c, half) = (at + quarter_turn(q, v(0.0, back)), quarter_turn(q, v(w, d) * 0.5).abs());
        self.add(c - half, c + half, (y, y + h), stuff, col, true, false);
    }

    /// Counters, stove and fridge in a row, with cupboards over them where there is no window.
    pub(super) fn kitchen_row(&mut self, room: Rect, side: usize, meshes: &[MeshId], r: &mut StdRng) {
        let wish = if r.gen_bool(0.5) { 0.0 } else { 1.0 };
        let paint = [[0.80, 0.80, 0.78], [0.42, 0.56, 0.52], [0.56, 0.36, 0.20], [0.30, 0.38, 0.50]][r.gen_range(0..4)];
        for &mesh in meshes {
            let Some(at) = self.against(room, side, mesh, wish, PLAIN) else { continue };
            let w = if mesh == MeshId::Stove { 0.60 } else { 1.20 };
            let u = if side % 2 == 0 { at.x } else { at.y };
            if mesh == MeshId::Fridge || self.glazed(side, u - w * 0.5, u + w * 0.5) {
                continue;
            }
            let q = FACING[side];
            if mesh == MeshId::Stove {
                // Hood
                self.hang(at, q, -0.08, 1.62, (0.60, 0.12, 0.45), Stuff::Plain, STEEL);
                self.part(at, q, (0.0, -0.18), 1.74, (0.26, self.tall - 1.74, 0.24), Stuff::Plain, STEEL);
                continue;
            }
            self.hang(at, q, -0.14, 1.50, (w - 0.02, 0.66, 0.33), Stuff::Wood, paint);
            for s in [-0.25f32, 0.25] {
                self.part(at, q, (s * w, 0.03), 1.52, (w * 0.5 - 0.05, 0.62, 0.02), Stuff::Wood, mul_rgb(paint, 1.12));
                self.part(at, q, (s * w * 0.35, 0.05), 1.56, (0.02, 0.12, 0.02), Stuff::Plain, STEEL);
            }
        }
    }

    fn living(&mut self, room: Rect, r: &mut StdRng) {
        let col = FABRICS[r.gen_range(0..FABRICS.len())];
        // The television at one wall and the sofa at the other
        let size = room.1 - room.0;
        let first = if size.x > size.y { [1usize, 3] } else { [0, 2] };
        let first = first[r.gen_range(0..2)];
        let wish = r.gen_range(0.35..0.65);
        let sofa = self.somewhere(room, first, MeshId::Sofa, wish, col);
        let side = sofa.map_or(first, |t| t.1);
        self.somewhere(room, (side + 2) % 4, MeshId::Television, wish, PLAIN);
        if let Some((at, s)) = sofa {
            let q = FACING[s];
            let table = at + quarter_turn(q, v(0.0, 1.10));
            self.rug(table, quarter_turn(q, v(2.3, 1.6)).abs(), FABRICS[r.gen_range(0..FABRICS.len())]);
            let half = quarter_turn(q, v(0.48, 0.28)).abs();
            if self.clear(table - half, table + half) {
                self.body(table, q, (0.95, 0.40, 0.55));
                self.part(table, q, (0.0, 0.0), 0.36, (0.95, 0.04, 0.55), Stuff::Wood, OAK);
                for (x, z) in [(-0.42f32, -0.22f32), (0.42, -0.22), (-0.42, 0.22), (0.42, 0.22)] {
                    self.part(table, q, (x, z), 0.0, (0.05, 0.36, 0.05), Stuff::Wood, mul_rgb(OAK, 0.7));
                }
                self.part(table, q, (0.2, 0.05), 0.40, (0.22, 0.03, 0.30), Stuff::Plain, mul_rgb(col, 0.6));
            }
            if r.gen_bool(0.45) {
                let seat = at + quarter_turn(q, v([-0.35f32, 0.35][r.gen_range(0..2)], 0.05));
                self.person(seat, 0.44, q as f32 * FRAC_PI_2, Act::Sit, Role::Guest, r);
            }
            // Lamp on its foot at an end of the sofa
            let foot = at + quarter_turn(q, v(1.05, -0.15));
            if self.clear(foot - 0.16, foot + 0.16) {
                self.body(foot, 0, (0.28, 1.55, 0.28));
                self.deco(foot, 0.0, (0.28, 0.03, 0.28), Stuff::Plain, STEEL);
                self.deco(foot, 0.03, (0.03, 1.27, 0.03), Stuff::Plain, STEEL);
                self.deco(foot, 1.28, (0.30, 0.26, 0.30), Stuff::Light, [0.80, 0.58, 0.30]);
            }
        }
        for _ in 0..r.gen_range(1..3) {
            self.somewhere(room, r.gen_range(0..4), MeshId::Bookcase, r.gen(), PLAIN);
        }
        let plant = if (self.s.seed as i64 + (room.0.x * 3.0) as i64) & 1 == 0 { MeshId::BroadleafPlant } else { MeshId::PottedPlant };
        self.somewhere(room, r.gen_range(0..4), plant, [0.0, 1.0][r.gen_range(0..2)], PLAIN);
    }

    /// Living room with the kitchen along one of its walls.
    fn parlor(&mut self, room: Rect, r: &mut StdRng) {
        let side = [0usize, 2][r.gen_range(0..2)];
        if room.1.x - room.0.x < 4.0 {
            // In a narrow one the sofa chooses before most of the kitchen
            self.kitchen_row(room, side, &KITCHEN[2..3], r);
            self.living(room, r);
            self.kitchen_row(room, side, &KITCHEN[..2], r);
        } else {
            self.kitchen_row(room, side, &KITCHEN, r);
            self.living(room, r);
        }
        self.dining(room, 0.12, r);
    }

    /// `alcove`: another part of the same room where the bed may go.
    fn bedroom(&mut self, room: Rect, alcove: Option<Rect>, r: &mut StdRng) {
        let col = FABRICS[r.gen_range(0..FABRICS.len())];
        let first = r.gen_range(0..4);
        let bed = if r.gen_bool(0.65) { self.somewhere(room, first, MeshId::BedDouble, 0.5, PLAIN) } else { None };
        let double = bed.is_some();
        let wide = if double { 1.60 } else { 1.0 };
        if let Some((at, side)) = bed.or_else(|| self.somewhere(room, first, MeshId::BedSingle, 0.5, PLAIN)).or_else(|| self.somewhere(alcove?, 1, MeshId::BedSingle, 0.5, PLAIN)) {
            let q = FACING[side];
            self.rug(at + quarter_turn(q, v(0.0, 0.7)), quarter_turn(q, v(wide + 1.1, 1.5)).abs(), col);
            for s in [-1.0f32, 1.0] {
                let p = at + quarter_turn(q, v(s * (wide * 0.5 + 0.27), -0.80));
                let half = quarter_turn(q, v(0.22, 0.20)).abs();
                if self.clear(p - half, p + half) {
                    self.body(p, q, (0.42, 0.50, 0.38));
                    self.part(p, q, (0.0, 0.0), 0.06, (0.42, 0.44, 0.38), Stuff::Wood, OAK);
                    self.part(p, q, (0.0, 0.20), 0.28, (0.36, 0.17, 0.02), Stuff::Wood, PINE);
                    self.part(p, q, (0.0, -0.05), 0.50, (0.05, 0.14, 0.05), Stuff::Plain, STEEL);
                    self.part(p, q, (0.0, -0.05), 0.64, (0.20, 0.16, 0.20), Stuff::Light, [0.80, 0.56, 0.28]);
                }
            }
            if r.gen_bool(0.12) {
                let x = if double { 0.38 } else { 0.0 };
                self.person(at + quarter_turn(q, v(x, 0.80)), 0.58, q as f32 * FRAC_PI_2, Act::Lie, Role::Guest, r);
            }
        }
        self.somewhere(room, r.gen_range(0..4), MeshId::Wardrobe, [0.0, 1.0][r.gen_range(0..2)], PLAIN);
        if let Some((at, side)) = self.somewhere(room, r.gen_range(0..4), MeshId::Drawers, r.gen(), PLAIN) {
            let u = if side % 2 == 0 { at.x } else { at.y };
            if !self.glazed(side, u - 0.35, u + 0.35) {
                self.part(at, FACING[side], (0.0, -0.20), 1.05, (0.60, 0.75, 0.03), Stuff::Wood, OAK);
                self.part(at, FACING[side], (0.0, -0.18), 1.09, (0.52, 0.67, 0.02), Stuff::Plain, [0.50, 0.58, 0.62]);
            }
        }
        if r.gen_bool(0.55) {
            self.study_corner(room, r);
        }
    }

    /// Desk with its computer against a wall, if the chair fits too.
    fn study_corner(&mut self, room: Rect, r: &mut StdRng) {
        let first = r.gen_range(0..4);
        for side in (0..4).map(|k| (first + k) % 4) {
            let Some(at) = self.wall_place(room, side, (1.50, 0.80, 1.65), r.gen()) else { continue };
            // The desk works from its +Z side: it has its back to the wall
            let q = FACING[side];
            let desk = at + quarter_turn(q, v(0.0, -0.44));
            self.stand(MeshId::OfficeDesk, desk, q, PLAIN);
            self.put(MeshId::Computer, desk + quarter_turn(q, v(-0.12, -0.05)), 0.74, q, PLAIN);
            let seat = desk + quarter_turn(q, v(0.0, 0.74));
            self.put(MeshId::SwivelChair, seat, 0.0, q + 2, PLAIN);
            if r.gen_bool(0.35) {
                self.person(seat, 0.47, q as f32 * FRAC_PI_2 + PI, Act::Sit, Role::Guest, r);
            }
            return;
        }
    }

    fn bathroom(&mut self, room: Rect, r: &mut StdRng) {
        let (lo, hi) = room;
        self.tiles(room, 0.45, TILE);
        self.somewhere(room, r.gen_range(0..4), MeshId::Toilet, 0.0, PLAIN);
        if let Some((at, side)) = self.somewhere(room, r.gen_range(0..4), MeshId::Washbasin, 0.5, PLAIN) {
            let u = if side % 2 == 0 { at.x } else { at.y };
            if !self.glazed(side, u - 0.3, u + 0.3) {
                self.part(at, FACING[side], (0.0, -0.205), 1.25, (0.50, 0.65, 0.03), Stuff::Plain, [0.52, 0.60, 0.64]);
                self.part(at, FACING[side], (0.0, -0.18), 1.95, (0.40, 0.06, 0.06), Stuff::Light, [0.90, 0.90, 0.82]);
            }
        }
        // Tub or shower across the end
        let first = r.gen_range(0..4);
        let tub = (0..4).map(|k| (first + k) % 4).find_map(|side| self.wall_place(room, side, (1.50, 0.56, 0.72), 0.0).map(|at| (at, side)));
        if let Some((at, side)) = tub {
            let q = FACING[side];
            self.body(at, q, (1.50, 0.56, 0.72));
            self.part(at, q, (0.0, 0.0), 0.0, (1.50, 0.14, 0.72), Stuff::Plain, CERAMIC);
            for (x, z, w, d) in [(0.0f32, -0.33f32, 1.50f32, 0.06f32), (0.0, 0.33, 1.50, 0.06), (-0.72, 0.0, 0.06, 0.60), (0.72, 0.0, 0.06, 0.60)] {
                self.part(at, q, (x, z), 0.14, (w, 0.42, d), Stuff::Plain, CERAMIC);
            }
            self.part(at, q, (0.55, -0.32), 0.60, (0.03, 1.40, 0.03), Stuff::Plain, STEEL);
            self.part(at, q, (0.55, -0.22), 1.98, (0.16, 0.03, 0.22), Stuff::Plain, STEEL);
        } else if let Some((at, side)) = (0..4).find_map(|side| self.wall_place(room, side, (0.85, 2.0, 0.85), 0.0).map(|at| (at, side))) {
            let q = FACING[side];
            self.body(at, q, (0.85, 2.0, 0.85));
            self.part(at, q, (0.0, 0.0), 0.0, (0.85, 0.10, 0.85), Stuff::Plain, CERAMIC);
            self.part(at, q, (0.0, 0.41), 0.10, (0.85, 1.90, 0.02), Stuff::Cloth, [0.46, 0.62, 0.66]);
            self.part(at, q, (0.0, -0.30), 1.98, (0.18, 0.03, 0.24), Stuff::Plain, STEEL);
        }
        self.ceiling_lamp((lo + hi) * 0.5);
    }

    /// Bedroom with a bathroom of its own in a corner of the right.
    fn suite(&mut self, room: Rect, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = room;
        let size = hi - lo;
        if size.x < 4.2 || size.y < 3.3 {
            return self.bedroom(room, None, r);
        }
        let x = self.dodge(hi.x - 2.15, &[0, 2]);
        let top = r.gen_bool(0.5);
        let z = self.dodge(if top { hi.y - 2.25 } else { lo.y + 2.25 }, &[1]);
        let (a, b) = if top { (z, hi.y) } else { (lo.y, z) };
        if hi.x - x < 1.5 || b - a < 1.7 || size.y - (b - a) < 1.1 {
            return self.bedroom(room, None, r);
        }
        self.partition(false, z, (x, hi.x), false, paint);
        self.partition(true, x, (a, b), true, paint);
        let bath = if top { (v(x + 0.07, z + 0.07), hi) } else { (v(x + 0.07, lo.y), v(hi.x, z - 0.07)) };
        self.bathroom(bath, r);
        // The bed goes to the part that is whole
        let rest = if top { (lo, v(hi.x, z - 0.07)) } else { (v(lo.x, z + 0.07), hi) };
        // Beside the bathroom there is no wall for anything to lean on
        self.ways[0] = (v(x - 0.15, rest.0.y), v(x - 0.07, rest.1.y));
        self.bedroom((lo, v(x - 0.07, hi.y)), Some(rest), r);
        self.ways[0] = (Vec2::ZERO, Vec2::ZERO);
    }

    fn finish_room(&mut self, room: Rect, r: &mut StdRng) {
        let col = FABRICS[r.gen_range(0..FABRICS.len())];
        self.curtains(room, col);
        for _ in 0..3 {
            self.picture(room, r);
        }
        self.ceiling_lamp((room.0 + room.1) * 0.5);
    }

    /// Street floor of a house: the living room by the door and the kitchen behind it.
    pub(super) fn ground_of_house(&mut self, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let x0 = lo.x + WELL + HALL;
        let z = self.dodge(lo.y + (hi.y - lo.y) * 0.45, &[1]);
        let mid = x0 + (hi.x - x0) * 0.36;
        self.wall(false, z, (x0, hi.x), &[(mid, Gap::Open(1.7))], paint);
        self.keep(v(mid - 0.85, z - 0.9), v(mid + 0.85, z + 0.9));
        self.wall(true, x0, (lo.y, z), &[], paint);
        self.wall(true, x0, (z, (hi.y - 2.5).max(z + 0.3)), &[], paint);
        let kitchen = (v(x0 + 0.07, lo.y), v(hi.x, z - 0.07));
        let living = (v(x0 + 0.07, z + 0.07), hi);
        self.tiles(kitchen, 0.6, [0.52, 0.47, 0.38]);
        // There is no wall in front of the hall
        self.keep(v(x0, hi.y - 2.6), v(x0 + 0.3, hi.y));
        self.kitchen_row(kitchen, if r.gen_bool(0.6) { 2 } else { 1 }, &KITCHEN, r);
        self.dining(kitchen, 0.25, r);
        self.living(living, r);
        self.finish_room(kitchen, r);
        self.finish_room(living, r);
        self.ceiling_lamp(v(x0 - HALL * 0.5, hi.y - 1.2));
    }

    /// Flats, or the bedrooms of a house: a hall by the stairs and rows of rooms, each with its way to
    /// the hall. In a row, a living room with its kitchen comes before the bedroom with its bathroom.
    pub(super) fn homes(&mut self, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let house = self.s.style().usage == Usage::House;
        let x0 = lo.x + WELL + HALL;
        let (nx, nz) = ((((hi.x - x0) / 5.0).round() as usize).max(1), (((hi.y - lo.y) / 4.8).round() as usize).max(1));
        // The last column has room for a bedroom with its bathroom
        let end = ((hi.x - x0) / nx as f32).max(4.75);
        let step = v((hi.x - x0 - end) / (nx - 1).max(1) as f32, (hi.y - lo.y) / nz as f32);
        // In a house the room at the back is the one with the bathroom
        let skew = if house && nz == 2 { 1.16 } else { 1.0 };
        let col = |m: &Self, i: usize| if i == 0 { x0 } else if i == nx { hi.x } else { m.dodge(x0 + i as f32 * step.x, &[0, 2]) };
        let row = |m: &Self, j: usize| if j == 0 { lo.y } else if j == nz { hi.y } else { m.dodge(lo.y + j as f32 * step.y * skew, &[1]) };
        // All the walls first, so that whatever stands in a room knows its doors
        for j in 0..nz {
            let (a, b) = (row(self, j), row(self, j + 1));
            for i in 0..nx {
                let (x, to) = (col(self, i), col(self, i + 1));
                self.partition(true, x, (a, b), true, paint);
                if j > 0 {
                    self.partition(false, a, (x, to), i + 1 < nx && nx > 2 && r.gen_bool(0.35), paint);
                }
            }
        }
        for j in 0..nz {
            let (a, b) = (row(self, j), row(self, j + 1));
            for i in 0..nx {
                let edge = |line: f32, end: f32, way: f32| if line == end { line } else { line + way * 0.07 };
                let room = (v(col(self, i) + 0.07, edge(a, lo.y, 1.0)), v(edge(col(self, i + 1), hi.x, -1.0), edge(b, hi.y, -1.0)));
                let last = i + 1 == nx;
                self.focus(room);
                match (house, i % 2 == 0 && !(last && nx > 1)) {
                    // Two bedrooms, one of them with the bathroom
                    (true, _) if j == 0 => self.suite(room, paint, r),
                    (true, _) => self.bedroom(room, None, r),
                    (_, true) => self.parlor(room, r),
                    _ if last => self.suite(room, paint, r),
                    _ => self.bedroom(room, None, r),
                }
                self.finish_room(room, r);
            }
        }
        self.ceiling_lamp(v(x0 - HALL * 0.5, hi.y - 1.2));
        self.ceiling_lamp(v(x0 - HALL * 0.5, lo.y + 1.2));
    }
}
