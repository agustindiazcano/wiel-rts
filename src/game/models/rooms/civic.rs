//! Insides of the public buildings: police station, hospital and mall. Each floor is a plan drawn by
//! hand in meters, unlike the rest of the city, and the seed only decides small things. The strip along
//! the left wall is always the hall of the stairs and the lift; rooms start at `x0`.

use std::f32::consts::{FRAC_PI_2, PI};

use super::*;
use crate::game::models::catalog::quarter_turn;

/// Moving stairs of the mall, up toward -Z from the street floor to the edge of the hole over it.
pub const RAMPS: [Rect; 2] = [(Vec2::new(0.35, -23.5), Vec2::new(1.55, -14.5)), (Vec2::new(1.95, -23.5), Vec2::new(3.15, -14.5))];

const TEAL: Rgb = [0.06, 0.28, 0.31];
const NAVY: Rgb = [0.035, 0.07, 0.19];
const SHEET: Rgb = [0.46, 0.64, 0.62];
const PALE: Rgb = [0.80, 0.82, 0.82];
const DARK: Rgb = [0.030, 0.032, 0.040];
const RED: Rgb = [1.0, 0.10, 0.08];
const SCREEN: Rgb = [0.10, 0.34, 0.62];

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[cfg(feature = "local-water-optics")]
const FLOOR_POLISHED: u8 = wiel_engine::types::MAT_POLISHED_FLOOR;
#[cfg(not(feature = "local-water-optics"))]
const FLOOR_POLISHED: u8 = wiel_engine::types::MAT_CONCRETE;

#[cfg(feature = "local-water-optics")]
const FLOOR_WOOD_FINE: u8 = wiel_engine::types::MAT_WOOD_FINE;
#[cfg(not(feature = "local-water-optics"))]
const FLOOR_WOOD_FINE: u8 = wiel_engine::types::MAT_WOOD;

/// Finish and color of a floor, and the paint of its walls.
pub fn finish(u: Usage, k: usize) -> (Stuff, Rgb, Rgb) {
    match (u, k) {
        (Usage::Police, 0) => (Stuff::Stone, [0.30, 0.31, 0.32], [0.52, 0.56, 0.60]),
        (Usage::Police, 1) => (Stuff::Cloth, [0.10, 0.12, 0.16], [0.58, 0.55, 0.47]),
        (Usage::Police, _) => (Stuff::Stone, [0.20, 0.22, 0.24], [0.46, 0.50, 0.52]),
        (Usage::Barracks, _) => (Stuff::Stone, [0.27, 0.27, 0.25], [0.56, 0.55, 0.46]),
        (Usage::Hospital, 2) => (Stuff::Stone, [0.40, 0.52, 0.50], [0.60, 0.72, 0.70]),
        (Usage::Hospital, _) => (Stuff::Stone, [0.52, 0.55, 0.54], [0.70, 0.74, 0.72]),
        (_, 0) => (Stuff::Stone, [0.56, 0.52, 0.45], [0.68, 0.65, 0.59]),
        _ => (Stuff::Stone, [0.48, 0.47, 0.46], [0.66, 0.64, 0.60]),
    }
}

/// Physical PBR material ID for civic building floors: marble/ceramic tile for mall concourses,
/// hospital lobbies/corridors, and police station stone floors; varnished wood for wood accents.
#[allow(dead_code)]
pub const fn floor_material(u: Usage, k: usize) -> u8 {
    match (u, k) {
        (Usage::Police, 1) => wiel_engine::types::MAT_CLOTH,
        (Usage::Police | Usage::Hospital | Usage::Mall | Usage::Barracks, _) => FLOOR_POLISHED,
        (Usage::House | Usage::Homes, _) => FLOOR_WOOD_FINE,
        _ => FLOOR_POLISHED,
    }
}

/// What there is at a place of a wall.
#[derive(Copy, Clone)]
pub(super) enum Gap {
    Door,
    /// Nothing, this wide.
    Open(f32),
    /// A window to the next room, over a low wall.
    Glass(f32),
}

impl Gap {
    fn width(self) -> f32 {
        match self {
            Gap::Door => 1.3,
            Gap::Open(w) | Gap::Glass(w) => w,
        }
    }
}

impl Maker<'_> {
    // ----------------------------------------------------------------------- walls and signs

    /// Wall on `x = line` (or `z = line`) from `a` to `b` with what is in it, in order.
    pub(super) fn wall(&mut self, along_z: bool, line: f32, (a, b): (f32, f32), gaps: &[(f32, Gap)], paint: Rgb) {
        let at = |u: f32, w: f32| if along_z { v(line + w, u) } else { v(u, line + w) };
        let (h, tall) = (0.07, self.tall);
        let mut from = a;
        for &(mid, gap) in gaps {
            let (l, r) = (mid - gap.width() * 0.5, mid + gap.width() * 0.5);
            self.add(at(from, -h), at(l, h), (0.0, tall), Stuff::Plain, paint, true, true);
            from = r;
            let head = if let Gap::Open(_) = gap { 2.75 } else { 2.2 };
            self.add(at(l, -h), at(r, h), (head, tall), Stuff::Plain, paint, true, true);
            match gap {
                Gap::Door => {
                    for u in [(l, l + 0.05), (r - 0.05, r)] {
                        self.add(at(u.0, -h - 0.03), at(u.1, h + 0.03), (0.0, head), Stuff::Plain, STEEL, false, true);
                    }
                    let (along, swing) = if along_z { (Vec2::Y, Vec2::X) } else { (Vec2::X, Vec2::Y) };
                    self.door(at(l + 0.05, 0.0), along, swing, r - l - 0.10, head, false);
                }
                Gap::Open(_) => {
                    for u in [(l, l + 0.08), (r - 0.08, r)] {
                        self.add(at(u.0, -h - 0.04), at(u.1, h + 0.04), (0.0, head), Stuff::Plain, STEEL, false, true);
                    }
                }
                Gap::Glass(w) => {
                    self.add(at(l, -h), at(r, h), (0.0, 0.95), Stuff::Plain, paint, true, true);
                    self.add(at(l, -h - 0.03), at(r, h + 0.03), (0.95, 1.0), Stuff::Plain, STEEL, false, true);
                    let n = (w / 1.3).round().max(1.0);
                    for i in 0..=n as i32 {
                        let u = l + w * i as f32 / n;
                        self.add(at(u - 0.03, -0.04), at(u + 0.03, 0.04), (1.0, head), Stuff::Plain, STEEL, false, true);
                    }
                }
            }
        }
        self.add(at(from, -h), at(b, h), (0.0, tall), Stuff::Plain, paint, true, true);
    }

    /// Bars along X from `a` to `b` with a gate at `gate`, and wall over them.
    pub(super) fn bars(&mut self, z: f32, (a, b): (f32, f32), gate: f32, paint: Rgb) {
        let iron = [0.16, 0.17, 0.18];
        let (l, r) = (gate - 0.62, gate + 0.62);
        for (from, to) in [(a, l), (r, b)] {
            let n = ((to - from) / 0.15).round().max(1.0);
            for i in 0..=n as i32 {
                let x = from + (to - from) * i as f32 / n;
                self.add(v(x - 0.016, z - 0.016), v(x + 0.016, z + 0.016), (0.0, 2.35), Stuff::Plain, iron, true, true);
            }
            for y in [0.08f32, 1.15] {
                self.add(v(from, z - 0.02), v(to, z + 0.02), (y, y + 0.05), Stuff::Plain, iron, false, true);
            }
        }
        self.add(v(a, z - 0.04), v(b, z + 0.04), (2.32, 2.42), Stuff::Plain, iron, true, true);
        self.add(v(a, z - 0.07), v(b, z + 0.07), (2.42, self.tall), Stuff::Plain, paint, true, true);
        self.door(v(l + 0.03, z), Vec2::X, Vec2::Y, r - l - 0.06, 2.3, false);
        if let Some(d) = self.out.doors.last_mut() {
            d.bars = true;
        }
    }

    pub(super) fn sign(&mut self, at: Vec2, y: f32, out: Vec2, name: &'static str, px: f32, col: Rgb) {
        if self.out.signs.len() < SIGNS_MAX {
            let c = at + out * 0.09;
            // The box behind the letters
            let (half, side) = ((name.len() as f32 * 3.0 + 1.0) * px, v(out.y, -out.x).abs());
            self.add(at - side * half - out * 0.02, at + side * half + out * 0.08, (y - px * 2.0, y + px * 9.0), Stuff::Plain, DARK, false, false);
            self.out.signs.push(Sign { at: Vec3::new(c.x, self.y + y, c.y), out, name, px, col });
        }
    }

    // ----------------------------------------------------------------------- furniture

    /// Box that belongs to something at `at` turned `q` quarters: `off` from it, in its own axes.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn part(&mut self, at: Vec2, q: u8, off: (f32, f32), y: f32, size: (f32, f32, f32), stuff: Stuff, col: Rgb) {
        let c = at + quarter_turn(q, v(off.0, off.1));
        let h = quarter_turn(q, v(size.0, size.2)).abs() * 0.5;
        self.add(c - h, c + h, (y, y + size.1), stuff, col, false, false);
    }

    /// What stops people around something made of parts.
    pub(super) fn body(&mut self, at: Vec2, q: u8, size: (f32, f32, f32)) {
        let h = quarter_turn(q, v(size.0, size.2)).abs() * 0.5;
        self.add(at - h, at + h, (0.0, size.1), Stuff::Void, WHITE, true, false);
    }

    fn place(&mut self, mesh: MeshId, at: Vec2, q: u8) {
        if self.fits(mesh, at, q) {
            self.stand(mesh, at, q, PLAIN);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn person(&mut self, at: Vec2, y: f32, yaw: f32, act: Act, role: Role, r: &mut StdRng) {
        self.spot(at, y, yaw, act, r);
        if let Some(s) = self.out.spots.last_mut() {
            s.role = role;
        }
    }

    /// Somebody who goes from `a` to `b` and back.
    pub(super) fn walker(&mut self, a: Vec2, b: Vec2, role: Role, r: &mut StdRng) {
        let d = b - a;
        if self.out.spots.len() < SPOTS_MAX {
            self.person(a, 0.0, d.x.atan2(d.y), Act::Walk, role, r);
            self.out.spots.last_mut().expect("just added").span = d.length();
        }
    }

    /// Seats side by side in a row, looking to `q`, with people on some of them.
    pub(super) fn seats(&mut self, at: Vec2, n: usize, q: u8, col: Rgb, full: f64, role: Role, r: &mut StdRng) {
        let w = n as f32 * 0.58;
        self.body(at, q, (w, 0.85, 0.56));
        self.part(at, q, (0.0, 0.0), 0.30, (w, 0.05, 0.08), Stuff::Plain, STEEL);
        for s in [-0.42f32, 0.42] {
            self.part(at, q, (s * w, 0.0), 0.0, (0.05, 0.32, 0.46), Stuff::Plain, STEEL);
        }
        for i in 0..n {
            let u = (i as f32 + 0.5) * 0.58 - w * 0.5;
            self.part(at, q, (u, 0.03), 0.38, (0.50, 0.07, 0.46), Stuff::Cloth, col);
            self.part(at, q, (u, -0.23), 0.50, (0.50, 0.38, 0.06), Stuff::Cloth, col);
            if r.gen_bool(full) {
                self.person(at + quarter_turn(q, v(u, 0.02)), 0.45, q as f32 * FRAC_PI_2, Act::Sit, role, r);
            }
        }
    }

    /// Counter `w` wide that is attended from behind, with screens and somebody at each one.
    pub(super) fn counter_desk(&mut self, at: Vec2, q: u8, w: f32, col: Rgb, staff: usize, role: Role, r: &mut StdRng) {
        self.body(at, q, (w, 1.08, 0.70));
        self.part(at, q, (0.0, 0.05), 0.0, (w, 1.02, 0.50), Stuff::Plain, PALE);
        self.part(at, q, (0.0, 0.31), 0.0, (w - 0.1, 0.96, 0.03), Stuff::Plain, col);
        self.part(at, q, (0.0, 0.05), 1.02, (w + 0.1, 0.06, 0.62), Stuff::Wood, mul_rgb(OAK, 0.8));
        self.part(at, q, (0.0, 0.33), 0.10, (w - 0.2, 0.04, 0.02), Stuff::Light, mul_rgb(col, 2.0));
        for i in 0..staff {
            let u = ((i as f32 + 0.5) / staff as f32 - 0.5) * w;
            self.part(at, q, (u + 0.35, -0.02), 1.08, (0.46, 0.32, 0.05), Stuff::Plain, DARK);
            self.part(at, q, (u + 0.35, -0.05), 1.11, (0.42, 0.26, 0.02), Stuff::Light, SCREEN);
            let turn = q as f32 * FRAC_PI_2 + r.gen_range(-0.25..0.25);
            self.person(at + quarter_turn(q, v(u - 0.1, -0.78)), 0.0, turn, Act::Stand, role, r);
        }
    }

    /// Desk with its computer. Whoever works at it sits on the side of `q`.
    pub(super) fn station(&mut self, at: Vec2, q: u8, chance: f64, role: Role, r: &mut StdRng) {
        if !self.fits(MeshId::OfficeDesk, at, q) {
            return;
        }
        self.stand(MeshId::OfficeDesk, at, q, PLAIN);
        self.put(MeshId::Computer, at + quarter_turn(q, v(-0.12, -0.05)), 0.74, q, PLAIN);
        let seat = at + quarter_turn(q, v(0.0, 0.74));
        self.put(MeshId::SwivelChair, seat, 0.0, q + 2, PLAIN);
        if r.gen_bool(0.5) {
            self.part(at, q, (0.48, 0.12), 0.74, (0.24, 0.05 + 0.05 * r.gen_range(0..3) as f32, 0.32), Stuff::Plain, [0.62, 0.60, 0.52]);
        }
        if r.gen_bool(chance) {
            self.person(seat, 0.47, q as f32 * FRAC_PI_2 + PI, Act::Sit, role, r);
        }
    }

    /// Hospital bed with the feet to `q`, its drip and its monitor, and now and then who is in it.
    fn sickbed(&mut self, at: Vec2, q: u8, chance: f64, r: &mut StdRng) {
        self.stand(MeshId::HospitalBed, at, q, PLAIN);
        self.put(MeshId::DripStand, at + quarter_turn(q, v(-0.78, -0.72)), 0.0, q, PLAIN);
        // On an arm from the wall
        self.part(at, q, (0.72, -0.92), 1.35, (0.42, 0.30, 0.08), Stuff::Plain, DARK);
        self.part(at, q, (0.72, -0.87), 1.38, (0.36, 0.24, 0.02), Stuff::Light, [0.05, 0.62, 0.30]);
        self.part(at, q, (0.72, -0.92), 0.0, (0.05, 1.35, 0.05), Stuff::Plain, STEEL);
        if r.gen_bool(chance) {
            self.person(at + quarter_turn(q, v(0.0, 0.80)), 0.62, q as f32 * FRAC_PI_2, Act::Lie, Role::Patient, r);
        }
    }

    /// Curtain on its rail from `a` to `b`.
    fn curtain(&mut self, a: Vec2, b: Vec2, col: Rgb) {
        let along = (b - a).normalize_or(Vec2::X);
        let side = v(along.y, along.x).abs();
        self.add(a - side * 0.02, b + side * 0.02, (2.15, 2.19), Stuff::Plain, STEEL, false, false);
        let n = (a.distance(b) / 0.14) as i32;
        for i in 0..n {
            let c = a + along * (i as f32 + 0.5) * 0.14 + side * if i % 2 == 0 { 0.018 } else { -0.018 };
            let h = along.abs() * 0.075 + side * 0.012;
            self.add(c - h, c + h, (0.30, 2.15), Stuff::Cloth, mul_rgb(col, if i % 2 == 0 { 1.0 } else { 0.88 }), false, false);
        }
    }

    /// Screens on a wall that looks to `q`: `w` by `h` meters each.
    pub(super) fn screens(&mut self, at: Vec2, q: u8, n: usize, (w, h): (f32, f32), y: f32, col: Rgb) {
        for i in 0..n {
            let u = (i as f32 - (n as f32 - 1.0) * 0.5) * (w + 0.08);
            self.part(at, q, (u, 0.03), y, (w, h, 0.05), Stuff::Plain, DARK);
            let k = 0.75 + 0.25 * (i % 2) as f32;
            self.part(at, q, (u, 0.062), y + 0.05, (w - 0.1, h - 0.1, 0.012), Stuff::Light, mul_rgb(col, k));
            // Lines of something on it
            for j in 0..3 {
                self.part(at, q, (u - w * 0.12, 0.070), y + h * (0.25 + 0.2 * j as f32), (w * (0.6 - 0.12 * j as f32), 0.025, 0.006), Stuff::Light, PALE);
            }
        }
    }

    /// Boards on a wall that looks to `q` with small boxes on them: shoes, parts or toys.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn boards(&mut self, at: Vec2, q: u8, w: f32, rows: usize, (bw, bh): (f32, f32), cols: &[Rgb], r: &mut StdRng) {
        self.body(at, q, (w, 0.45 + rows as f32 * 0.46, 0.36));
        for row in 0..rows {
            let y = 0.35 + row as f32 * 0.46;
            self.part(at, q, (0.0, 0.0), y, (w, 0.03, 0.34), Stuff::Wood, PINE);
            let n = (w / (bw + 0.12)) as i32;
            for i in 0..n {
                if r.gen_bool(0.85) {
                    let u = (i as f32 + 0.5) / n as f32 * w - w * 0.5;
                    self.part(at, q, (u, r.gen_range(-0.03..0.05)), y + 0.03, (bw, bh * r.gen_range(0.75..1.0), 0.22), Stuff::Plain, cols[r.gen_range(0..cols.len())]);
                }
            }
        }
    }

    /// Rail with clothes, along X for an even `q`.
    pub(super) fn rack(&mut self, at: Vec2, q: u8, r: &mut StdRng) {
        let cloth = [[0.55, 0.10, 0.12], [0.10, 0.16, 0.42], [0.70, 0.66, 0.56], [0.06, 0.06, 0.07], [0.62, 0.42, 0.10], [0.14, 0.34, 0.24]];
        self.body(at, q, (1.7, 1.45, 0.55));
        self.part(at, q, (0.0, 0.0), 1.42, (1.7, 0.035, 0.035), Stuff::Plain, STEEL);
        for s in [-0.83f32, 0.83] {
            self.part(at, q, (s, 0.0), 0.0, (0.035, 1.45, 0.035), Stuff::Plain, STEEL);
            self.part(at, q, (s, 0.0), 0.0, (0.05, 0.04, 0.50), Stuff::Plain, STEEL);
        }
        let col = r.gen_range(0..cloth.len());
        for i in 0..9 {
            let long = r.gen_range(0.65..0.95);
            let c = cloth[(col + i / 4) % cloth.len()];
            self.part(at, q, (-0.68 + i as f32 * 0.17, 0.0), 1.40 - long, (0.085, long, 0.44), Stuff::Cloth, mul_rgb(c, r.gen_range(0.8..1.15)));
        }
    }

    /// Table for four, with who eats at it.
    pub(super) fn dinner(&mut self, at: Vec2, chance: f64, role: Role, r: &mut StdRng) {
        if !self.free(at - v(0.8, 1.05), at + v(0.8, 1.05)) {
            return;
        }
        self.stand(MeshId::DiningTable, at, 0, [0.95, 0.92, 0.88]);
        for (x, s) in [(-0.33f32, -1.0f32), (0.33, -1.0), (-0.33, 1.0), (0.33, 1.0)] {
            let seat = at + v(x, s * 0.72);
            self.put(MeshId::WoodChair, seat, 0.0, if s > 0.0 { 2 } else { 0 }, PLAIN);
            if r.gen_bool(chance) {
                self.person(seat, 0.45, if s > 0.0 { PI } else { 0.0 }, Act::Sit, role, r);
                let tray = [[0.55, 0.10, 0.08], [0.10, 0.22, 0.42]][r.gen_range(0..2)];
                self.deco(at + v(x, s * 0.24), 0.75, (0.40, 0.02, 0.28), Stuff::Plain, tray);
                self.put(MeshId::WaterBottle, at + v(x + 0.14, s * 0.24), 0.77, 0, PLAIN);
            }
        }
    }

    fn lockers(&mut self, at: Vec2, q: u8, n: usize) {
        for i in 0..n {
            let u = (i as f32 - (n as f32 - 1.0) * 0.5) * 0.62;
            self.stand(MeshId::Locker, at + quarter_turn(q, v(u, 0.0)), q, PLAIN);
        }
    }

    /// Rifles side by side on the back wall `z0`, from `a` to `b`.
    pub(super) fn guns(&mut self, (a, b): (f32, f32), z0: f32) {
        self.body(v((a + b) * 0.5, z0 + 0.20), 0, (b - a, 2.1, 0.36));
        self.add(v(a, z0), v(b, z0 + 0.06), (0.35, 2.2), Stuff::Wood, mul_rgb(OAK, 0.6), false, false);
        self.add(v(a, z0 + 0.06), v(b, z0 + 0.34), (0.35, 0.42), Stuff::Wood, OAK, false, false);
        self.add(v(a, z0 + 0.06), v(b, z0 + 0.20), (1.30, 1.35), Stuff::Wood, OAK, false, false);
        let n = ((b - a) / 0.26) as i32;
        for i in 0..n {
            let at = v(a + (i as f32 + 0.5) * 0.26, z0 + 0.18);
            // Butt, body, magazine and barrel
            self.deco(at, 0.42, (0.045, 0.28, 0.13), Stuff::Plain, DARK);
            self.deco(at, 0.70, (0.050, 0.34, 0.08), Stuff::Plain, [0.055, 0.055, 0.06]);
            self.deco(at + v(0.0, 0.08), 0.78, (0.030, 0.10, 0.12), Stuff::Plain, DARK);
            self.deco(at, 1.04, (0.024, 0.42, 0.024), Stuff::Plain, [0.10, 0.10, 0.11]);
        }
    }

    // ----------------------------------------------------------------------- police station

    pub fn police(&mut self, paint: Rgb, r: &mut StdRng) {
        let (x0, x1, z0, z1) = (self.s.lo.x + WELL + HALL, self.s.hi.x, self.s.lo.y, self.s.hi.y);
        match self.k {
            0 => {
                // Lobby, a corridor behind it, and at the back evidence, interviews and the cells
                self.wall(false, -7.0, (x0, x1), &[(-8.6, Gap::Door), (2.4, Gap::Door), (9.2, Gap::Door)], paint);
                self.wall(true, 4.2, (-7.0, z1), &[(-4.2, Gap::Glass(2.4)), (-1.6, Gap::Door)], paint);
                self.wall(false, -9.0, (x0, x1), &[(-8.0, Gap::Door), (-3.2, Gap::Glass(1.3)), (-1.2, Gap::Door), (7.2, Gap::Door)], paint);
                self.wall(true, x0, (z0, -9.0), &[], paint);
                self.wall(true, -4.6, (z0, -9.0), &[], paint);
                self.wall(true, 0.0, (z0, -9.0), &[], paint);
                // A blue band around the lobby
                self.add(v(x0, -6.93), v(-9.3, -6.90), (1.05, 1.25), Stuff::Plain, NAVY, false, true);
                self.add(v(-7.9, -6.93), v(1.7, -6.90), (1.05, 1.25), Stuff::Plain, NAVY, false, true);
                self.counter_desk(v(-3.6, -4.9), 0, 6.4, NAVY, 3, Role::Officer, r);
                self.sign(v(-3.6, -6.93), 2.45, Vec2::Y, "FRONT DESK", 0.055, [0.35, 0.60, 1.0]);
                self.seats(v(-6.0, -1.15), 5, 2, NAVY, 0.45, Role::Guest, r);
                self.seats(v(-9.3, -1.15), 3, 2, NAVY, 0.45, Role::Guest, r);
                self.place(MeshId::BroadleafPlant, v(3.6, -6.4), 0);
                self.place(MeshId::DrinksFridge, v(3.72, -3.6 + 0.0), 3);
                // Board with the wanted
                self.add(v(-0.1, -6.93), v(1.6, -6.88), (1.35, 2.25), Stuff::Wood, PINE, false, false);
                for i in 0..6 {
                    self.deco(v(0.18 + (i % 3) as f32 * 0.55, -6.87), 1.42 + (i / 3) as f32 * 0.42, (0.30, 0.36, 0.01), Stuff::Plain, PALE);
                    self.deco(v(0.18 + (i % 3) as f32 * 0.55, -6.86), 1.55 + (i / 3) as f32 * 0.42, (0.16, 0.18, 0.01), Stuff::Plain, [0.22, 0.18, 0.15]);
                }
                self.person(v(-2.3, -3.9), 0.0, PI, Act::Stand, Role::Guest, r);
                self.walker(v(-9.6, -3.2), v(2.6, -3.0), Role::Officer, r);
                self.walker(v(-9.5, -8.0), v(12.8, -8.0), Role::Officer, r);
                // Reports
                for (x, z) in [(6.6f32, -3.2f32), (9.6, -3.2), (12.6, -3.2)] {
                    self.station(v(x, z), 0, 0.8, Role::Officer, r);
                    self.put(MeshId::WoodChair, v(x, z - 0.95), 0.0, 0, PLAIN);
                    if r.gen_bool(0.4) {
                        self.person(v(x, z - 0.92), 0.45, 0.0, Act::Sit, Role::Guest, r);
                    }
                }
                for i in 0..5 {
                    self.stand(MeshId::FilingCabinet, v(11.8 + i as f32 * 0.5, -6.6), 0, PLAIN);
                }
                // Evidence: shelves of boxes, with a cage of its own
                let cardboard = [[0.42, 0.30, 0.17], [0.48, 0.35, 0.20], [0.36, 0.26, 0.15], [0.30, 0.34, 0.40]];
                for z in [z0 + 0.25, -14.2, -11.6] {
                    self.boards(v(-7.9, z), 0, 5.2, 4, (0.42, 0.32), &cardboard, r);
                }
                self.sign(v(-8.0, -8.92), 2.35, Vec2::Y, "EVIDENCE", 0.030, [1.0, 0.70, 0.20]);
                // Interview room, seen from the corridor
                self.stand(MeshId::DiningTable, v(-2.3, -13.4), 0, [0.55, 0.57, 0.60]);
                for (dz, role) in [(-0.72f32, Role::Inmate), (0.72, Role::Officer)] {
                    let q = if dz > 0.0 { 2 } else { 0 };
                    self.put(MeshId::WoodChair, v(-2.3, -13.4 + dz), 0.0, q, PLAIN);
                    self.person(v(-2.3, -13.4 + dz), 0.45, q as f32 * FRAC_PI_2, Act::Sit, role, r);
                }
                self.deco(v(-2.3, -13.4), 0.75, (0.30, 0.03, 0.22), Stuff::Plain, PALE);
                self.person(v(-3.9, -11.2), 0.0, 2.6, Act::Stand, Role::Officer, r);
                self.sign(v(-1.2, -8.92), 2.35, Vec2::Y, "INTERVIEW", 0.030, [1.0, 0.70, 0.20]);
                // Cells
                self.sign(v(7.2, -8.92), 2.35, Vec2::Y, "CELLS", 0.040, RED);
                self.station(v(12.6, -10.6), 1, 1.0, Role::Officer, r);
                self.screens(v(x1 - 0.02, -9.7), 3, 1, (0.9, 0.5), 1.5, [0.20, 0.42, 0.40]);
                let concrete = [0.40, 0.41, 0.42];
                for i in 0..4 {
                    let (a, b) = (i as f32 * 3.6, (i + 1) as f32 * 3.6);
                    if i > 0 {
                        self.wall(true, a, (z0, -13.2), &[], concrete);
                    }
                    self.bars(-13.2, (a + 0.07, b.min(x1)), a + 2.5, concrete);
                    // Bunk, toilet and washbasin
                    let bunk = v(a + 0.62, -16.2);
                    self.body(bunk, 0, (0.90, 1.55, 2.1));
                    for y in [0.42f32, 1.38] {
                        self.deco(bunk, y, (0.90, 0.06, 2.1), Stuff::Plain, STEEL);
                        self.deco(bunk, y + 0.06, (0.84, 0.10, 2.0), Stuff::Cloth, [0.30, 0.33, 0.38]);
                    }
                    for (x, z) in [(-0.43f32, -1.0f32), (0.43, -1.0), (-0.43, 1.0), (0.43, 1.0)] {
                        self.deco(bunk + v(x, z), 0.0, (0.05, 1.6, 0.05), Stuff::Plain, STEEL);
                    }
                    self.stand(MeshId::Toilet, v(b - 0.55, z0 + 0.42), 0, [0.8; 3]);
                    self.stand(MeshId::Washbasin, v(b - 1.35, z0 + 0.30), 0, [0.8; 3]);
                    if i != 2 {
                        self.person(v(a + 2.2, -14.5 - r.gen_range(0.0..1.0)), 0.0, r.gen_range(-0.7..0.7), Act::Stand, Role::Inmate, r);
                    }
                }
                self.walker(v(1.0, -11.6), v(10.6, -11.6), Role::Officer, r);
            }
            1 => {
                // Detectives, briefings and the captain
                self.wall(true, 5.0, (z0, z1), &[(-14.4, Gap::Door), (-10.6, Gap::Glass(3.4)), (-5.4, Gap::Door), (-3.0, Gap::Glass(2.6))], paint);
                self.wall(false, -7.0, (5.0, x1), &[], paint);
                for z in [-3.2f32, -7.4, -11.6, -15.6] {
                    for x in [-8.8f32, -5.2, -1.6, 2.0] {
                        // Two desks face to face
                        self.station(v(x - 0.38, z), 3, 0.55, Role::Officer, r);
                        self.station(v(x + 0.38, z), 1, 0.45, Role::Officer, r);
                    }
                }
                self.sign(v(5.0 - 0.07, -8.2), 2.45, Vec2::NEG_X, "BRIEFING", 0.035, [0.35, 0.60, 1.0]);
                self.sign(v(5.0 - 0.07, -3.6), 2.45, Vec2::NEG_X, "CAPTAIN", 0.035, [1.0, 0.70, 0.20]);
                for i in 0..5 {
                    self.stand(MeshId::FilingCabinet, v(-7.0 + i as f32 * 0.5, z0 + 0.33), 0, PLAIN);
                }
                // The case board, with its red threads
                self.add(v(-2.4, z0), v(3.2, z0 + 0.05), (0.95, 2.45), Stuff::Wood, PINE, false, false);
                for i in 0..14 {
                    let at = v(-2.1 + (i % 7) as f32 * 0.80 + r.gen_range(-0.1..0.1), z0 + 0.06);
                    self.deco(at, 1.10 + (i / 7) as f32 * 0.68 + r.gen_range(-0.05..0.1), (0.34, 0.42, 0.012), Stuff::Plain, [[0.72, 0.70, 0.62], [0.30, 0.26, 0.22], [0.62, 0.58, 0.30]][i % 3]);
                }
                for y in [1.45f32, 1.98] {
                    self.add(v(-2.0, z0 + 0.075), v(2.9, z0 + 0.08), (y, y + 0.014), Stuff::Plain, [0.60, 0.03, 0.03], false, false);
                }
                self.person(v(0.4, z0 + 1.0), 0.0, PI, Act::Stand, Role::Officer, r);
                self.walker(v(-7.0, -9.4), v(3.8, -9.4), Role::Officer, r);
                self.walker(v(3.9, -13.4), v(3.9, -1.6), Role::Officer, r);
                // Briefing room: rows of chairs before a screen
                self.add(v(x1 - 0.10, -14.2), v(x1, -10.2), (0.85, 2.95), Stuff::Plain, DARK, false, false);
                self.screens(v(x1 - 0.12, -12.2), 3, 1, (3.6, 1.8), 1.0, SCREEN);
                self.deco(v(12.4, -9.4), 0.0, (0.55, 1.15, 0.45), Stuff::Wood, OAK);
                self.body(v(12.4, -9.4), 0, (0.55, 1.15, 0.45));
                self.person(v(13.1, -9.4), 0.0, -FRAC_PI_2, Act::Stand, Role::Officer, r);
                for x in [6.8f32, 8.2, 9.6] {
                    for z in [-15.4f32, -10.2] {
                        self.seats(v(x, z), 4, 1, NAVY, 0.45, Role::Officer, r);
                    }
                }
                // The captain
                self.stand(MeshId::OfficeDesk, v(10.4, -3.6), 1, [0.6, 0.42, 0.30]);
                self.put(MeshId::Computer, v(10.35, -3.3), 0.74, 1, PLAIN);
                self.put(MeshId::SwivelChair, v(11.3, -3.6), 0.0, 3, [0.4; 3]);
                self.person(v(11.3, -3.6), 0.47, -FRAC_PI_2, Act::Sit, Role::Officer, r);
                for z in [-4.3f32, -2.9] {
                    self.put(MeshId::WoodChair, v(9.2, z), 0.0, 1, PLAIN);
                }
                for z in [-5.3f32, -4.25] {
                    self.stand(MeshId::Bookcase, v(x1 - 0.18, z), 3, PLAIN);
                }
                self.place(MeshId::Sofa, v(7.6, -6.4), 0);
                self.place(MeshId::PottedPlant, v(13.8, -1.1), 0);
                self.deco(v(13.9, -6.4), 0.0, (0.05, 2.3, 0.05), Stuff::Plain, [0.62, 0.45, 0.12]);
                self.deco(v(13.9, -6.4), 1.2, (0.10, 1.0, 0.45), Stuff::Cloth, NAVY);
            }
            _ => {
                // Gym, lockers, armory and dispatch
                self.wall(true, 2.0, (z0, z1), &[(-14.0, Gap::Door), (-4.0, Gap::Door)], paint);
                self.wall(false, -8.0, (x0, 2.0), &[(-9.6, Gap::Door), (0.6, Gap::Door)], paint);
                self.wall(false, -9.2, (2.0, x1), &[], paint);
                self.sign(v(2.0 - 0.07, -14.0), 2.4, Vec2::NEG_X, "ARMORY", 0.035, RED);
                self.sign(v(2.0 - 0.07, -4.0), 2.4, Vec2::NEG_X, "DISPATCH", 0.035, [0.35, 0.60, 1.0]);
                // Gym: mats, bags and weights
                for i in 0..3 {
                    self.deco(v(-8.0 + i as f32 * 2.2, -15.2), 0.02, (2.1, 0.05, 3.4), Stuff::Cloth, if i % 2 == 0 { NAVY } else { [0.22, 0.05, 0.05] });
                }
                for x in [-7.2f32, -5.0] {
                    self.deco(v(x, -15.2), 1.0, (0.36, 1.15, 0.36), Stuff::Cloth, [0.30, 0.06, 0.05]);
                    self.deco(v(x, -15.2), 2.15, (0.03, self.tall - 2.15, 0.03), Stuff::Plain, STEEL);
                    self.body(v(x, -15.2), 0, (0.36, 2.1, 0.36));
                    self.person(v(x + 0.75, -15.2), 0.07, -FRAC_PI_2, Act::Dance, Role::Guest, r);
                }
                for x in [-1.8f32, 0.4] {
                    let at = v(x, -11.4);
                    self.body(at, 0, (0.5, 1.1, 1.5));
                    self.deco(at, 0.40, (0.32, 0.10, 1.4), Stuff::Cloth, DARK);
                    self.deco(at, 0.0, (0.08, 0.40, 1.2), Stuff::Plain, STEEL);
                    self.deco(at - Vec2::Y * 0.5, 1.02, (1.7, 0.035, 0.035), Stuff::Plain, STEEL);
                    for s in [-1.0f32, 1.0] {
                        self.deco(at + v(s * 0.72, -0.5), 0.84, (0.10, 0.40, 0.40), Stuff::Plain, DARK);
                        self.deco(at + v(s * 0.22, -0.5), 0.0, (0.05, 1.02, 0.05), Stuff::Plain, STEEL);
                    }
                }
                self.boards(v(-1.0, z0 + 0.25), 0, 4.0, 2, (0.26, 0.14), &[DARK, [0.12, 0.12, 0.13], [0.40, 0.08, 0.06]], r);
                // Lockers in rows with benches between them
                for (z, q) in [(-7.6f32, 0u8), (-4.70, 2), (-4.14, 0)] {
                    self.lockers(v(-4.6, z), q, 10);
                }
                for z in [-6.1f32, -2.4] {
                    // Low enough to step over it
                    self.body(v(-4.6, z), 0, (4.6, 0.44, 0.40));
                    self.deco(v(-4.6, z), 0.38, (4.6, 0.06, 0.40), Stuff::Wood, PINE);
                    for s in [-1.9f32, 0.0, 1.9] {
                        self.deco(v(-4.6 + s, z), 0.0, (0.08, 0.38, 0.32), Stuff::Plain, STEEL);
                    }
                    self.person(v(-5.4, z), 0.44, 0.0, Act::Sit, Role::Officer, r);
                }
                self.person(v(-2.6, -5.3), 0.0, PI, Act::Stand, Role::Officer, r);
                // Armory: guns behind bars, vests and ammunition
                self.bars(-13.2, (2.07, x1), 4.6, [0.36, 0.37, 0.38]);
                self.guns((3.0, 8.2), z0);
                self.guns((8.8, 14.0), z0);
                let olive = [[0.12, 0.14, 0.08], [0.16, 0.17, 0.10], [0.10, 0.10, 0.10]];
                self.boards(v(7.0, -15.3), 0, 4.0, 3, (0.36, 0.20), &olive, r);
                self.boards(v(11.8, -15.3), 0, 3.6, 3, (0.36, 0.20), &olive, r);
                self.counter_desk(v(9.4, -11.8), 0, 4.0, NAVY, 1, Role::Officer, r);
                for i in 0..3 {
                    self.place(MeshId::Locker, v(12.6 + i as f32 * 0.62, -9.6), 2);
                }
                // Dispatch: two rows before a wall of screens
                self.add(v(x1 - 0.10, -8.7), v(x1, -1.1), (0.85, 3.10), Stuff::Plain, DARK, false, false);
                self.screens(v(x1 - 0.12, -4.9), 3, 4, (1.7, 1.0), 1.35, SCREEN);
                self.screens(v(x1 - 0.12, -4.9), 3, 4, (1.7, 0.55), 2.42, [0.14, 0.42, 0.24]);
                for x in [6.4f32, 9.8] {
                    for z in [-6.9f32, -4.8, -2.7] {
                        self.station(v(x, z), 3, 0.85, Role::Officer, r);
                    }
                }
                self.person(v(12.4, -4.6), 0.0, FRAC_PI_2, Act::Stand, Role::Officer, r);
            }
        }
        self.lamps();
    }

    // ----------------------------------------------------------------------- hospital

    /// Room of the hospital from `a` to `b` along the corridor, at the front or at the back.
    fn ward(&mut self, (a, b): (f32, f32), front: bool, n: usize, r: &mut StdRng) {
        let (wall, q) = if front { (self.s.hi.y, 2u8) } else { (self.s.lo.y, 0) };
        let into = if front { -1.0 } else { 1.0 };
        let step = (b - a) / n as f32;
        for i in 0..n {
            let x = a + (i as f32 + 0.5) * step;
            self.sickbed(v(x, wall + into * 1.25), q, 0.75, r);
            if i > 0 {
                self.curtain(v(x - step * 0.5, wall + into * 0.2), v(x - step * 0.5, wall + into * 2.8), SHEET);
            }
            self.put(MeshId::WoodChair, v(x + 1.15, wall + into * 2.2), 0.0, if front { 0 } else { 2 }, PLAIN);
        }
        // By the corridor: washbasin, cupboard and television
        let (back, turn) = if front { (-8.8, 0u8) } else { (-11.2, 2) };
        let at = |x: f32, d: f32| v(x, back - into * (0.07 + d * 0.5));
        self.stand(MeshId::Washbasin, at(a + 0.55, 0.46), turn, PLAIN);
        self.stand(MeshId::Wardrobe, at(b - 0.75, 0.60), turn, [1.25, 1.35, 1.4]);
        self.screens(v(b - 2.2, back - into * 0.07), turn, 1, (1.0, 0.6), 1.7, SCREEN);
        if r.gen_bool(0.6) {
            let role = if r.gen_bool(0.5) { Role::Nurse } else { Role::Doctor };
            self.person(v((a + b) * 0.5, wall + into * 3.3), 0.0, if front { 0.0 } else { PI }, Act::Stand, role, r);
        }
    }

    /// Operating room: table under the big lamp, the team around it and machines.
    fn theater(&mut self, c: Vec2, r: &mut StdRng) {
        self.body(c, 0, (2.0, 0.95, 0.75));
        self.deco(c, 0.0, (0.40, 0.70, 0.40), Stuff::Plain, STEEL);
        self.deco(c, 0.70, (2.1, 0.14, 0.72), Stuff::Cloth, TEAL);
        self.person(c + v(0.85, 0.0), 0.86, FRAC_PI_2, Act::Lie, Role::Patient, r);
        let h = self.tall;
        self.deco(c, 2.40, (0.06, h - 2.40, 0.06), Stuff::Plain, STEEL);
        for (dx, dz) in [(-0.38f32, 0.0f32), (0.38, 0.0), (0.0, 0.38), (0.0, -0.38)] {
            self.deco(c + v(dx, dz), 2.32, (0.36, 0.10, 0.36), Stuff::Plain, PALE);
            self.deco(c + v(dx, dz), 2.30, (0.30, 0.025, 0.30), Stuff::Light, [1.0, 0.98, 0.90]);
        }
        for (dx, dz, role) in [(-0.4f32, 0.85f32, Role::Doctor), (0.5, 0.85, Role::Nurse), (0.0, -0.85, Role::Doctor)] {
            self.person(c + v(dx, dz), 0.0, if dz > 0.0 { PI } else { 0.0 }, Act::Stand, role, r);
        }
        // Anesthesia and instruments
        let m = c + v(-1.95, -0.7);
        self.body(m, 0, (0.60, 1.50, 0.60));
        self.deco(m, 0.10, (0.56, 0.90, 0.56), Stuff::Plain, PALE);
        self.deco(m + v(0.0, 0.05), 1.05, (0.50, 0.42, 0.10), Stuff::Plain, DARK);
        self.deco(m + v(0.0, 0.11), 1.09, (0.42, 0.32, 0.02), Stuff::Light, [0.06, 0.62, 0.34]);
        let t = c + v(1.9, 0.9);
        self.body(t, 0, (0.80, 0.95, 0.50));
        self.deco(t, 0.86, (0.80, 0.04, 0.50), Stuff::Plain, STEEL);
        for s in [-0.36f32, 0.36] {
            self.deco(t + Vec2::X * s, 0.0, (0.04, 0.86, 0.44), Stuff::Plain, STEEL);
        }
        for i in 0..6 {
            self.deco(t + v(-0.28 + i as f32 * 0.11, 0.0), 0.90, (0.025, 0.012, 0.26), Stuff::Plain, PALE);
        }
        self.put(MeshId::DripStand, c + v(1.35, -0.75), 0.0, 0, PLAIN);
    }

    pub fn hospital(&mut self, paint: Rgb, r: &mut StdRng) {
        let (x0, x1, z0, z1) = (self.s.lo.x + WELL + HALL, self.s.hi.x, self.s.lo.y, self.s.hi.y);
        // Corridor from side to side between these two walls
        let (f, b) = (-8.8f32, -11.2f32);
        // Band of color that leads along it, broken at the doors by the frames
        self.add(v(x0, -10.12), v(x1, -9.88), (0.021, 0.026), Stuff::Plain, [TEAL, [0.10, 0.22, 0.46], [0.12, 0.36, 0.22], [0.46, 0.30, 0.10]][self.k % 4], false, false);
        self.wall(true, x0, (z0, b), &[], paint);
        match self.k {
            0 => {
                self.wall(false, f, (x0, x1), &[(-10.4, Gap::Open(3.4)), (0.6, Gap::Open(3.4)), (6.0, Gap::Door), (15.2, Gap::Open(2.2))], paint);
                self.wall(true, 3.8, (f, z1), &[(-5.0, Gap::Open(2.2))], paint);
                self.wall(false, b, (x0, x1), &[(-9.2, Gap::Door), (-5.6, Gap::Door), (2.6, Gap::Glass(2.6)), (6.4, Gap::Door), (13.0, Gap::Open(4.4))], paint);
                for x in [-7.6f32, 0.0, 7.6] {
                    self.wall(true, x, (z0, b), &[], paint);
                }
                // Lobby
                self.counter_desk(v(-4.9, -6.9), 0, 5.6, TEAL, 3, Role::Nurse, r);
                self.sign(v(-4.9, f + 0.07), 2.75, Vec2::Y, "RECEPTION", 0.060, [0.25, 0.85, 0.90]);
                for (x, z, q) in [(-11.2f32, -5.2f32, 0u8), (-11.2, -4.0, 2), (-11.2, -1.2, 2), (1.6, -1.2, 2), (0.6, -4.6, 1)] {
                    self.seats(v(x, z), 5 - (q == 1) as usize, q, TEAL, 0.28, Role::Guest, r);
                }
                self.place(MeshId::BroadleafPlant, v(-14.3, -1.1), 0);
                self.place(MeshId::PottedPlant, v(-7.9, -1.1), 0);
                self.place(MeshId::DrinksFridge, v(3.36, -7.6), 3);
                self.person(v(-3.4, -5.8), 0.0, PI, Act::Stand, Role::Guest, r);
                self.walker(v(-13.8, -10.0), v(17.0, -10.0), Role::Doctor, r);
                self.walker(v(-7.6, -3.0), v(2.6, -3.0), Role::Guest, r);
                // First aid: four beds with their curtains
                self.sign(v(3.8 - 0.07, -5.0), 2.85, Vec2::NEG_X, "EMERGENCY", 0.045, RED);
                for i in 0..4 {
                    let x = 5.6 + i as f32 * 3.7;
                    self.sickbed(v(x, -1.85), 2, 0.85, r);
                    if i > 0 {
                        self.curtain(v(x - 1.85, -0.8), v(x - 1.85, -3.5), SHEET);
                    }
                    if i % 2 == 0 {
                        self.person(v(x + 1.0, -2.2), 0.0, -FRAC_PI_2, Act::Stand, if i == 0 { Role::Doctor } else { Role::Nurse }, r);
                    }
                }
                self.counter_desk(v(10.4, -6.6), 0, 3.4, [0.55, 0.06, 0.05], 2, Role::Nurse, r);
                self.stand(MeshId::HospitalBed, v(17.6, -6.4), 0, PLAIN);
                self.walker(v(5.2, -4.7), v(16.6, -4.7), Role::Nurse, r);
                // Examination
                self.sign(v(-9.2, b + 0.07), 2.4, Vec2::Y, "TRIAGE", 0.032, [0.25, 0.85, 0.90]);
                self.sickbed(v(-13.6, -17.9), 0, 0.6, r);
                self.station(v(-9.6, -14.2), 0, 1.0, Role::Doctor, r);
                self.put(MeshId::WoodChair, v(-9.6, -15.3), 0.0, 0, PLAIN);
                self.person(v(-9.6, -15.25), 0.45, 0.0, Act::Sit, Role::Patient, r);
                self.stand(MeshId::Washbasin, v(-8.1, z0 + 0.30), 0, PLAIN);
                self.lockers(v(-11.4, z0 + 0.32), 0, 3);
                // X-ray: the arm over the table, and plates on the wall
                self.sign(v(-5.6, b + 0.07), 2.4, Vec2::Y, "X-RAY", 0.032, [1.0, 0.70, 0.20]);
                let c = v(-3.8, -16.0);
                self.body(c, 0, (2.3, 0.90, 0.85));
                self.deco(c, 0.0, (0.60, 0.72, 0.60), Stuff::Plain, PALE);
                self.deco(c, 0.72, (2.3, 0.10, 0.80), Stuff::Plain, [0.16, 0.18, 0.20]);
                self.body(c + v(0.0, -1.0), 0, (0.50, 2.5, 0.40));
                self.deco(c + v(0.0, -1.0), 0.0, (0.40, 2.5, 0.34), Stuff::Plain, PALE);
                self.deco(c + v(0.0, -0.45), 2.15, (0.30, 0.26, 1.2), Stuff::Plain, PALE);
                self.deco(c, 1.75, (0.46, 0.45, 0.46), Stuff::Plain, STEEL);
                self.deco(c, 1.73, (0.24, 0.02, 0.24), Stuff::Light, [1.0, 0.86, 0.40]);
                self.person(c + v(0.85, 0.0), 0.84, FRAC_PI_2, Act::Lie, Role::Patient, r);
                self.screens(v(-7.52, -14.0), 1, 3, (0.7, 0.9), 1.3, [0.34, 0.50, 0.60]);
                self.counter_desk(v(-1.4, -12.9), 3, 1.8, TEAL, 1, Role::Doctor, r);
                // Pharmacy, open to the corridor
                self.sign(v(2.6, b + 0.07), 2.4, Vec2::Y, "PHARMACY", 0.040, [0.20, 0.95, 0.40]);
                let pills = [[0.80, 0.82, 0.80], [0.20, 0.45, 0.62], [0.62, 0.20, 0.18], [0.24, 0.52, 0.34], [0.78, 0.62, 0.22]];
                self.boards(v(3.8, z0 + 0.22), 0, 1.8, 4, (0.20, 0.24), &pills, r);
                for z in [-17.0f32, -14.9] {
                    self.boards(v(3.4, z), 0, 4.6, 4, (0.20, 0.24), &pills, r);
                }
                self.person(v(2.6, -12.0), 0.0, 0.0, Act::Stand, Role::Nurse, r);
                // Cafeteria
                self.sign(v(13.0, b + 0.07), 2.95, Vec2::Y, "CAFETERIA", 0.040, [1.0, 0.70, 0.20]);
                for x in [9.4f32, 11.9, 14.4, 16.9] {
                    for z in [-13.0f32, -15.4] {
                        self.dinner(v(x, z), 0.28, if x < 12.0 { Role::Nurse } else { Role::Guest }, r);
                    }
                }
                self.counter_desk(v(12.6, -17.7), 0, 7.0, [0.55, 0.26, 0.06], 2, Role::Guest, r);
                self.stand(MeshId::DrinksFridge, v(15.2, z0 + 0.40), 0, PLAIN);
            }
            1 => {
                // Wards at both sides, and the nurses in the middle of the back
                self.wall(false, f, (x0, x1), &[(-11.0, Gap::Door), (-3.8, Gap::Door), (3.8, Gap::Door), (13.0, Gap::Door)], paint);
                self.wall(false, b, (x0, x1), &[(-11.0, Gap::Door), (-3.8, Gap::Open(5.4)), (3.8, Gap::Door), (13.0, Gap::Door)], paint);
                for x in [-7.6f32, 0.0, 7.6] {
                    self.wall(true, x, (f, z1), &[], paint);
                    self.wall(true, x, (z0, b), &[], paint);
                }
                for (a, c, n) in [(x0, -7.6f32, 2usize), (-7.6, 0.0, 2), (0.0, 7.6, 2), (7.6, x1, 3)] {
                    self.ward((a, c), true, n, r);
                    if a != -7.6 {
                        self.ward((a, c), false, n, r);
                    }
                }
                self.sign(v(-3.8, b + 0.07), 2.95, Vec2::Y, "NURSES", 0.045, [0.25, 0.85, 0.90]);
                self.counter_desk(v(-3.8, -12.9), 0, 4.2, TEAL, 2, Role::Nurse, r);
                self.station(v(-5.6, -16.6), 0, 0.7, Role::Nurse, r);
                self.station(v(-2.2, -16.6), 0, 0.7, Role::Nurse, r);
                self.lockers(v(-3.8, z0 + 0.32), 0, 3);
                self.walker(v(-13.6, -9.5), v(17.0, -9.5), Role::Nurse, r);
                self.walker(v(16.0, -10.6), v(-13.0, -10.6), Role::Doctor, r);
            }
            2 => {
                // Operating rooms, and intensive care behind glass
                self.wall(false, f, (x0, x1), &[(-11.6, Gap::Glass(4.6)), (-7.0, Gap::Door), (-2.6, Gap::Glass(4.6)), (2.4, Gap::Door), (13.0, Gap::Door)], paint);
                self.wall(true, 7.6, (f, z1), &[], paint);
                self.wall(false, b, (x0, x1), &[(-12.6, Gap::Glass(2.6)), (-9.4, Gap::Door), (-1.9, Gap::Door), (3.6, Gap::Door), (7.4, Gap::Glass(3.4)), (15.0, Gap::Door)], paint);
                for x in [-3.8f32, 0.0, 11.4] {
                    self.wall(true, x, (z0, b), &[], paint);
                }
                self.sign(v(-9.4, b + 0.07), 2.4, Vec2::Y, "SURGERY 1", 0.032, RED);
                self.sign(v(3.6, b + 0.07), 2.4, Vec2::Y, "SURGERY 2", 0.032, RED);
                self.sign(v(-7.0, f - 0.07), 2.4, Vec2::NEG_Y, "INTENSIVE CARE", 0.030, [0.25, 0.85, 0.90]);
                self.theater(v(-9.3, -15.6), r);
                self.theater(v(5.7, -15.6), r);
                for x in [-11.4f32, 3.8] {
                    self.stand(MeshId::Wardrobe, v(x, z0 + 0.32), 0, [1.25, 1.4, 1.4]);
                }
                for x in [-7.6f32, 7.6] {
                    self.screens(v(x, z0 + 0.01), 0, 1, (1.7, 1.0), 1.4, [0.10, 0.40, 0.46]);
                }
                // Where they wash
                for i in 0..4 {
                    self.stand(MeshId::Washbasin, v(-3.5, -17.6 + i as f32 * 1.2), 1, PLAIN);
                }
                self.stand(MeshId::Locker, v(-0.36, -18.6), 3, PLAIN);
                self.stand(MeshId::Locker, v(-0.36, -17.9), 3, PLAIN);
                self.person(v(-2.7, -15.2), 0.0, -FRAC_PI_2, Act::Stand, Role::Doctor, r);
                // Waking up
                self.ward((11.4, x1), false, 2, r);
                for i in 0..6 {
                    let x = -13.2 + i as f32 * 3.7;
                    self.sickbed(v(x, -1.85), 2, 0.9, r);
                    // Breathing machine
                    let m = v(x - 1.35, -1.6);
                    self.body(m, 0, (0.45, 1.25, 0.45));
                    self.deco(m, 0.0, (0.42, 0.95, 0.42), Stuff::Plain, PALE);
                    self.deco(m, 0.98, (0.40, 0.30, 0.10), Stuff::Plain, DARK);
                    self.deco(m - Vec2::Y * 0.055, 1.02, (0.34, 0.22, 0.012), Stuff::Light, [0.85, 0.62, 0.12]);
                }
                self.counter_desk(v(-3.0, -5.9), 0, 4.4, TEAL, 2, Role::Nurse, r);
                self.walker(v(-12.8, -4.0), v(6.2, -4.0), Role::Nurse, r);
                // Staff
                self.sign(v(13.0, f - 0.07), 2.4, Vec2::NEG_Y, "STAFF ONLY", 0.032, [1.0, 0.70, 0.20]);
                self.lockers(v(9.6, f + 0.36), 0, 5);
                self.stand(MeshId::Sofa, v(8.15, -4.0), 1, [0.36, 0.48, 0.60]);
                self.stand(MeshId::Sofa, v(8.15, -2.2), 1, [0.36, 0.48, 0.60]);
                self.person(v(8.3, -4.2), 0.46, FRAC_PI_2, Act::Sit, Role::Doctor, r);
                for x in [12.2f32, 14.8] {
                    self.dinner(v(x, -3.0), 0.4, Role::Nurse, r);
                }
                self.stand(MeshId::KitchenCounter, v(x1 - 0.34, -5.0), 3, PLAIN);
                self.stand(MeshId::Fridge, v(x1 - 0.38, -6.1), 3, PLAIN);
                self.walker(v(-13.6, -10.0), v(17.0, -10.0), Role::Doctor, r);
            }
            _ => {
                // Newborns, consulting rooms, the laboratory, the director and the chapel
                self.wall(false, f, (x0, x1), &[(-12.0, Gap::Glass(4.4)), (-8.8, Gap::Door), (-1.9, Gap::Door), (5.7, Gap::Door), (13.0, Gap::Door)], paint);
                self.wall(false, b, (x0, x1), &[(-11.0, Gap::Door), (-6.0, Gap::Glass(4.0)), (3.8, Gap::Door), (13.0, Gap::Open(2.6))], paint);
                for x in [-3.8f32, 0.0 + 3.8, 9.5] {
                    self.wall(true, x, (f, z1), &[], paint);
                }
                for x in [0.0f32, 7.6] {
                    self.wall(true, x, (z0, b), &[], paint);
                }
                self.sign(v(-12.0, f - 0.07), 2.4, Vec2::NEG_Y, "MATERNITY", 0.036, [1.0, 0.45, 0.62]);
                for row in 0..2 {
                    for i in 0..6 {
                        let at = v(-13.9 + i as f32 * 1.35, -5.9 + row as f32 * 1.9);
                        self.body(at, 0, (0.55, 0.95, 0.85));
                        self.deco(at, 0.0, (0.46, 0.60, 0.70), Stuff::Plain, PALE);
                        self.deco(at, 0.60, (0.55, 0.28, 0.85), Stuff::Plain, [0.62, 0.74, 0.80]);
                        let sheet = if (i + row) % 2 == 0 { [0.80, 0.50, 0.58] } else { [0.45, 0.60, 0.82] };
                        self.deco(at, 0.885, (0.44, 0.03, 0.72), Stuff::Cloth, sheet);
                        if r.gen_bool(0.7) {
                            self.deco(at + v(0.0, 0.05), 0.91, (0.20, 0.10, 0.36), Stuff::Cloth, mul_rgb(sheet, 1.2));
                            self.deco(at + v(0.0, -0.20), 0.91, (0.12, 0.11, 0.13), Stuff::Plain, [0.55, 0.36, 0.27]);
                        }
                    }
                }
                self.person(v(-9.6, -2.4), 0.0, PI, Act::Stand, Role::Nurse, r);
                self.stand(MeshId::Sofa, v(-5.0, -1.10), 2, [0.80, 0.52, 0.56]);
                self.stand(MeshId::Drawers, v(-12.6, -0.90), 2, PLAIN);
                // Two consulting rooms
                for (a, role) in [(-3.8f32, Role::Guest), (3.8, Role::Patient)] {
                    self.station(v(a + 2.8, -3.0), 0, 1.0, Role::Doctor, r);
                    self.put(MeshId::WoodChair, v(a + 2.8, -4.05), 0.0, 0, PLAIN);
                    self.person(v(a + 2.8, -4.0), 0.45, 0.0, Act::Sit, role, r);
                    self.stand(MeshId::Bookcase, v(a + 0.25, -3.6), 1, PLAIN);
                    self.stand(if a < 0.0 { MeshId::BroadleafPlant } else { MeshId::PottedPlant }, v(a + 0.55, -1.1), 0, PLAIN);
                    self.stand(MeshId::FilingCabinet, v(a + 4.9, f + 0.40), 0, PLAIN);
                }
                // The director
                self.sign(v(13.0, f - 0.07), 2.4, Vec2::NEG_Y, "DIRECTOR", 0.032, [1.0, 0.70, 0.20]);
                self.stand(MeshId::OfficeDesk, v(14.0, -3.0), 0, [0.6, 0.42, 0.30]);
                self.put(MeshId::Computer, v(13.7, -3.05), 0.74, 0, PLAIN);
                self.put(MeshId::SwivelChair, v(14.0, -2.2), 0.0, 2, [0.4; 3]);
                self.person(v(14.0, -2.2), 0.47, PI, Act::Sit, Role::Doctor, r);
                for i in 0..3 {
                    self.stand(MeshId::Bookcase, v(x1 - 0.18, -6.05 + i as f32 * 1.05), 3, PLAIN);
                }
                self.stand(MeshId::Sofa, v(10.05, -4.0), 1, [0.34, 0.20, 0.14]);
                // Laboratory: benches with flasks, seen through the glass
                self.sign(v(-11.0, b + 0.07), 2.4, Vec2::Y, "LABORATORY", 0.032, [0.20, 0.95, 0.40]);
                for x in [-12.2f32, -7.6, -3.0] {
                    let at = v(x, -15.6);
                    self.body(at, 0, (2.6, 0.95, 1.1));
                    self.deco(at, 0.0, (2.5, 0.88, 1.0), Stuff::Plain, PALE);
                    self.deco(at, 0.88, (2.6, 0.05, 1.1), Stuff::Plain, DARK);
                    for i in 0..7 {
                        let p = at + v(-1.1 + i as f32 * 0.32, r.gen_range(-0.35..0.35));
                        let c = [[0.15, 0.70, 0.35], [0.75, 0.30, 0.10], [0.20, 0.42, 0.85], [0.70, 0.72, 0.70]][r.gen_range(0..4)];
                        self.deco(p, 0.93, (0.09, r.gen_range(0.10..0.26), 0.09), Stuff::Plain, c);
                    }
                    self.person(at + v(r.gen_range(-0.6..0.6), 1.0), 0.0, PI, Act::Stand, Role::Doctor, r);
                }
                for x in [-11.4f32, -7.6, -3.8] {
                    self.boards(v(x, z0 + 0.22), 0, 1.8, 4, (0.24, 0.24), &[[0.24, 0.50, 0.42], PALE, [0.52, 0.32, 0.12]], r);
                }
                // Records
                for z in [-13.2f32, -15.6, -18.6] {
                    for i in 0..9 {
                        self.stand(MeshId::FilingCabinet, v(1.8 + i as f32 * 0.49, z), 0, PLAIN);
                    }
                }
                // Chapel
                self.sign(v(13.0, b + 0.07), 2.95, Vec2::Y, "CHAPEL", 0.036, [1.0, 0.80, 0.45]);
                for i in 0..4 {
                    for x in [10.2f32, 15.8] {
                        let at = v(x, -13.4 - i as f32 * 1.05);
                        self.body(at, 0, (3.4, 0.85, 0.5));
                        self.deco(at, 0.40, (3.4, 0.05, 0.42), Stuff::Wood, OAK);
                        self.deco(at + Vec2::Y * 0.22, 0.0, (3.4, 0.88, 0.05), Stuff::Wood, OAK);
                        if r.gen_bool(0.4) {
                            self.person(at + v(r.gen_range(-1.2..1.2), 0.0), 0.44, PI, Act::Sit, Role::Guest, r);
                        }
                    }
                }
                self.body(v(13.0, -18.4), 0, (1.8, 0.95, 0.6));
                self.deco(v(13.0, -18.4), 0.0, (1.8, 0.95, 0.6), Stuff::Wood, PINE);
                self.deco(v(13.3, z0 + 0.09), 1.2, (0.14, 1.6, 0.06), Stuff::Wood, OAK);
                self.deco(v(13.3, z0 + 0.09), 2.1, (0.90, 0.14, 0.06), Stuff::Wood, OAK);
                // Colored glass over the three windows
                let glass = [[0.50, 0.10, 0.08], [0.08, 0.16, 0.50], [0.55, 0.36, 0.06], [0.08, 0.36, 0.16]];
                for w in 0..3 {
                    let x = 9.5 + w as f32 * 3.8;
                    self.deco(v(x, z0 + 0.015), 0.80, (2.06, 1.90, 0.03), Stuff::Plain, DARK);
                    for i in 0..12 {
                        let c = glass[(i + i / 4 + w * 2) % glass.len()];
                        self.deco(v(x - 0.72 + (i % 4) as f32 * 0.48, z0 + 0.04), 0.88 + (i / 4) as f32 * 0.60, (0.43, 0.54, 0.02), Stuff::Light, c);
                    }
                }
                self.walker(v(-13.6, -10.0), v(17.0, -10.0), Role::Nurse, r);
            }
        }
        self.lamps();
    }

    // ----------------------------------------------------------------------- mall

    /// Shopkeeper behind a till.
    pub(super) fn till(&mut self, at: Vec2, q: u8, r: &mut StdRng) {
        self.stand(MeshId::Checkout, at, q, PLAIN);
        // The belt runs along Z: whoever charges is at its side
        let p = at + quarter_turn(q, v(0.85, 0.0));
        self.person(p, 0.0, q as f32 * FRAC_PI_2 - FRAC_PI_2, Act::Stand, Role::Guest, r);
    }

    /// Rail around the hole of the upper floor, but for the ends of the moving stairs.
    fn rail(&mut self) {
        let (lo, hi) = facades::SKYLIGHT;
        let mut run = |a: Vec2, b: Vec2| {
            let side = if a.x == b.x { Vec2::X } else { Vec2::Y } * 0.035;
            self.add(a - side, b + side, (0.0, 0.95), Stuff::Plain, [0.42, 0.55, 0.60], true, true);
            self.add(a - side * 1.8, b + side * 1.8, (0.95, 1.05), Stuff::Wood, OAK, true, true);
        };
        run(lo, v(lo.x, hi.y));
        run(v(hi.x, lo.y), hi);
        run(v(lo.x, hi.y), hi);
        let mut from = lo.x;
        for (a, b) in RAMPS {
            run(v(from, lo.y), v(a.x, lo.y));
            from = b.x;
        }
        run(v(from, lo.y), v(hi.x, lo.y));
    }

    /// The moving stairs, seen from both floors. They belong to the lower one.
    fn moving_stairs(&mut self) {
        const N: usize = 18;
        for (a, b) in RAMPS {
            let (run, rise) = ((b.y - a.y) / N as f32, (self.s.level(1) - self.y) / N as f32);
            for i in 0..N {
                let (z1, y) = (b.y - i as f32 * run, i as f32 * rise);
                let z0 = z1 - run;
                for j in 0..2 {
                    // Two steps for each piece of the sides
                    let (far, high) = (z1 - run * 0.5 * (j + 1) as f32, y + rise * (0.5 * j as f32 + 0.25));
                    let end = far + run * 0.5;
                    self.add(v(a.x, far), v(b.x, end), ((high - 0.40).max(0.0), high), Stuff::Plain, mul_rgb(STEEL, if j == 0 { 0.62 } else { 0.50 }), false, true);
                    for x in [a.x - 0.10, b.x + 0.02] {
                        self.add(v(x, far), v(x + 0.08, end), ((high - 0.55).max(0.0), high + 0.86), Stuff::Plain, [0.50, 0.55, 0.58], true, true);
                        self.add(v(x - 0.02, far), v(x + 0.10, end), (high + 0.82, high + 0.82 + rise * 0.5 + 0.03), Stuff::Plain, DARK, false, true);
                    }
                }
                // Nobody walks under them where the head does not fit
                let top = y - 0.55;
                if (0.5..1.9).contains(&top) {
                    self.add(v(a.x, z0), v(b.x, z1), (0.0, top), Stuff::Void, WHITE, true, true);
                }
            }
        }
    }

    pub fn mall(&mut self, paint: Rgb, r: &mut StdRng) {
        let (x0, x1, z0, z1) = (self.s.lo.x + WELL + HALL, self.s.hi.x, self.s.lo.y, self.s.hi.y);
        // The square around the hole: shops at its four sides
        let (l, rt, back, front) = (-8.5f32, 12.0f32, -28.0f32, -7.5f32);
        let ground = self.k == 0;
        let gold = [1.0, 0.70, 0.22];
        // Walls that both floors share. The lift opens to the passage at the left.
        self.wall(true, x0, (z0, -20.0), &[], paint);
        self.wall(true, x0, (-16.0, z1), &[], paint);
        self.wall(false, -20.0, (x0, l), &[], paint);
        self.wall(false, -16.0, (x0, l), &[], paint);
        self.wall(true, l, (-16.0, front), &[(-13.6, Gap::Glass(3.0)), (-10.4, Gap::Open(2.4))], paint);
        self.wall(true, l, (back, -20.0), &[(-25.6, Gap::Glass(3.0)), (-22.4, Gap::Open(2.4))], paint);
        self.wall(false, front, (x0, -1.5), &[(-6.6, Gap::Glass(2.6)), (-3.4, Gap::Open(2.4))], paint);
        self.wall(false, front, (5.0, x1), &[(7.0, Gap::Open(2.4)), (10.0, Gap::Glass(2.6))], paint);
        self.wall(true, -1.5, (front, z1), &[(-4.0, Gap::Glass(3.6))], paint);
        self.wall(true, 5.0, (front, z1), &[(-4.0, Gap::Glass(3.6))], paint);
        let bright = [[0.70, 0.14, 0.16], [0.14, 0.32, 0.66], [0.80, 0.60, 0.14], [0.20, 0.52, 0.28], [0.76, 0.76, 0.74], [0.45, 0.18, 0.50]];
        if ground {
            self.wall(true, rt, (back, front), &[(-25.4, Gap::Glass(3.4)), (-20.6, Gap::Open(2.4)), (-14.8, Gap::Glass(3.4)), (-10.6, Gap::Open(2.4))], paint);
            self.wall(false, -17.7, (rt, x1), &[], paint);
            self.wall(false, back, (x0, x1), &[(-5.6, Gap::Open(4.0)), (1.75, Gap::Open(4.0)), (9.0, Gap::Open(4.0))], paint);
            self.moving_stairs();
            for (at, out, name, col) in [
                (v(-3.4, front - 0.07), Vec2::NEG_Y, "VELVET", [1.0, 0.45, 0.62]),
                (v(7.0, front - 0.07), Vec2::NEG_Y, "PIXEL", [0.25, 0.75, 1.0]),
                (v(l + 0.07, -10.4), Vec2::X, "BOOKS", gold),
                (v(l + 0.07, -22.4), Vec2::X, "TOYS", [0.35, 0.95, 0.40]),
                (v(rt - 0.07, -10.6), Vec2::NEG_X, "SNEAKERS", [1.0, 0.45, 0.15]),
                (v(rt - 0.07, -20.6), Vec2::NEG_X, "JEWELS", [0.75, 0.90, 1.0]),
                (v(1.75, back + 0.07), Vec2::Y, "SUPERMARKET", [0.35, 0.95, 0.40]),
            ] {
                self.sign(at, 3.15, out, name, 0.075, col);
            }
            // Clothes
            for z in [-5.7f32, -3.9, -2.1] {
                for x in [-12.6f32, -10.3, -8.0, -5.7] {
                    self.rack(v(x, z), 0, r);
                }
            }
            self.till(v(-14.9, -4.0), 0, r);
            // Computers and televisions
            for x in [9.0f32, 12.4, 15.8] {
                for z in [-5.0f32, -2.6] {
                    self.stand(MeshId::DiningTable, v(x, z), 0, PALE);
                    self.put(MeshId::Computer, v(x - 0.36, z), 0.75, 0, PLAIN);
                    self.put(MeshId::Computer, v(x + 0.36, z), 0.75, 2, PLAIN);
                }
            }
            self.screens(v(x1 - 0.01, -4.2), 3, 3, (1.7, 1.0), 1.2, [0.18, 0.44, 0.80]);
            self.till(v(6.2, -2.0), 2, r);
            self.person(v(10.6, -3.8), 0.0, 1.2, Act::Stand, Role::Guest, r);
            // Books
            for z in [-8.2f32, -10.2, -12.2, -14.2] {
                for i in 0..4 {
                    self.stand(MeshId::Bookcase, v(-14.6 + i as f32 * 1.02, z), 0, PLAIN);
                }
            }
            self.till(v(-10.2, -14.8), 0, r);
            self.person(v(-12.6, -11.4), 0.0, PI, Act::Stand, Role::Guest, r);
            // Toys
            self.boards(v(x0 + 0.27, -24.0), 1, 7.0, 4, (0.32, 0.30), &bright, r);
            for z in [-26.2f32, -23.6] {
                self.boards(v(-12.6, z), 0, 3.4, 3, (0.32, 0.30), &bright, r);
            }
            self.till(v(-10.2, -26.6), 0, r);
            // Shoes
            self.boards(v(x1 - 0.20, -12.6), 3, 9.0, 4, (0.28, 0.13), &bright, r);
            for z in [-9.2f32, -12.4, -15.4] {
                self.seats(v(15.4, z), 3, 1, [0.20, 0.20, 0.22], 0.35, Role::Guest, r);
            }
            self.till(v(13.2, -16.3), 2, r);
            // Jewels: lit cases
            for (x, z) in [(14.0f32, -19.6f32), (14.0, -22.4), (14.0, -25.2), (17.2, -19.6), (17.2, -22.4), (17.2, -25.2)] {
                let at = v(x, z);
                self.body(at, 0, (1.6, 1.05, 0.7));
                self.deco(at, 0.0, (1.6, 0.85, 0.7), Stuff::Wood, mul_rgb(OAK, 0.4));
                self.deco(at, 0.85, (1.5, 0.02, 0.6), Stuff::Light, [0.70, 0.74, 0.80]);
                for i in 0..6 {
                    let c = [[0.95, 0.70, 0.15], [0.85, 0.90, 1.0], [0.90, 0.10, 0.18]][i % 3];
                    self.deco(at + v(-0.6 + i as f32 * 0.24, 0.0), 0.87, (0.07, 0.10, 0.07), Stuff::Light, c);
                }
            }
            self.person(v(15.6, -23.8), 0.0, -FRAC_PI_2, Act::Stand, Role::Officer, r);
            self.person(v(17.2, -21.4), 0.0, PI, Act::Stand, Role::Guest, r);
            // Supermarket: tills in front, rows of shelves, fruit and drinks along the back
            for x in [-1.6f32, 5.2, 12.6] {
                self.till(v(x, back - 1.5), 0, r);
            }
            for i in 0..12 {
                let x = -13.6 + i as f32 * 2.6;
                let rows = if i % 3 == 0 { 2.0 } else { 3.0 };
                self.shelves(v(x, z0 + 2.55), rows, r);
            }
            for x in [-13.2f32, -10.9] {
                self.stand(MeshId::FruitStand, v(x, -29.5), 1, PLAIN);
                self.put(MeshId::FruitPile, v(x, -29.5), 0.72, 1, PLAIN);
            }
            let mut x = x0 + 0.9;
            while x < x1 - 0.7 {
                self.stand(MeshId::DrinksFridge, v(x, z0 + 0.38), 0, PLAIN);
                x += 2.54;
            }
            self.walker(v(-14.0, -31.0), v(18.4, -31.0), Role::Guest, r);
            // Under the glass: a planter with seats around it, and the directory
            let c = v(5.9, -18.0);
            self.body(c, 0, (2.0, 0.55, 5.0));
            self.deco(c, 0.0, (2.0, 0.50, 5.0), Stuff::Stone, [0.42, 0.40, 0.36]);
            self.deco(c, 0.50, (1.8, 0.04, 4.8), Stuff::Plain, [0.05, 0.035, 0.02]);
            for i in 0..5 {
                let plant = if i % 2 == 0 { MeshId::BroadleafPlant } else { MeshId::PottedPlant };
                self.put(plant, c + v(0.3 * (i % 2) as f32 - 0.15, -1.9 + i as f32 * 0.95), 0.40, i as u8, [0.9, 1.05, 0.9]);
            }
            self.seats(v(5.9, -21.0), 3, 2, OAK, 0.5, Role::Guest, r);
            self.seats(v(5.9, -14.9), 3, 0, OAK, 0.5, Role::Guest, r);
            self.seats(v(-2.4, -18.0), 6, 3, OAK, 0.4, Role::Guest, r);
            let d = v(-2.4, -13.6);
            self.body(d, 0, (1.0, 2.0, 0.25));
            self.deco(d, 0.0, (1.0, 2.0, 0.22), Stuff::Plain, DARK);
            for s in [-1.0f32, 1.0] {
                self.deco(d + Vec2::Y * s * 0.115, 0.75, (0.86, 1.1, 0.01), Stuff::Light, SCREEN);
            }
            self.person(v(-2.2, -12.6), 0.0, PI, Act::Stand, Role::Guest, r);
        } else {
            self.rail();
            // Cinema at the right, food at the back
            self.wall(true, rt, (z0, front), &[(-9.6, Gap::Door)], [0.14, 0.05, 0.07]);
            for x in [-8.5f32, 1.75] {
                self.add(v(x - 0.3, back - 0.3), v(x + 0.3, back + 0.3), (0.0, self.tall), Stuff::Stone, WHITE, true, true);
            }
            for (at, out, name, col) in [
                (v(-3.4, front - 0.07), Vec2::NEG_Y, "ARCADE", [0.85, 0.25, 1.0]),
                (v(7.0, front - 0.07), Vec2::NEG_Y, "HOME", gold),
                (v(l + 0.07, -10.4), Vec2::X, "SPORTS", [0.25, 0.75, 1.0]),
                (v(l + 0.07, -22.4), Vec2::X, "SALON", [1.0, 0.45, 0.62]),
                (v(rt - 0.07, -11.5), Vec2::NEG_X, "CINEMA", RED),
            ] {
                self.sign(at, 3.15, out, name, 0.075, col);
            }
            // Arcade: machines in rows with their screens
            for z in [-6.6f32, -3.6, -1.4] {
                for i in 0..8 {
                    let at = v(-14.6 + i as f32 * 1.05, z);
                    if z < -6.0 && at.x > -8.6 {
                        continue;
                    }
                    let q = if z < -6.0 { 0u8 } else { 2 };
                    let c = bright[(i + z.abs() as usize) % bright.len()];
                    self.body(at, q, (0.72, 1.75, 0.80));
                    self.part(at, q, (0.0, -0.08), 0.0, (0.70, 1.0, 0.62), Stuff::Plain, mul_rgb(c, 0.5));
                    self.part(at, q, (0.0, 0.10), 0.92, (0.70, 0.08, 0.55), Stuff::Plain, DARK);
                    self.part(at, q, (0.0, -0.18), 1.0, (0.70, 0.75, 0.42), Stuff::Plain, DARK);
                    self.part(at, q, (0.0, 0.035), 1.06, (0.58, 0.42, 0.012), Stuff::Light, mul_rgb(c, 1.3));
                    self.part(at, q, (0.0, 0.035), 1.55, (0.66, 0.16, 0.014), Stuff::Light, c);
                    if r.gen_bool(0.25) {
                        self.person(at + quarter_turn(q, v(0.0, 0.85)), 0.0, q as f32 * FRAC_PI_2 + PI, Act::Stand, Role::Guest, r);
                    }
                }
            }
            // Furniture on show
            self.stand(MeshId::BedDouble, v(17.6, -1.9), 2, PLAIN);
            self.stand(MeshId::BedDouble, v(14.6, -1.9), 2, PLAIN);
            self.stand(MeshId::Wardrobe, v(12.4, -1.0), 2, PLAIN);
            self.stand(MeshId::Drawers, v(11.2, -0.9), 2, PLAIN);
            for (x, c) in [(17.4f32, [0.72, 0.26, 0.22]), (14.6, [0.30, 0.44, 0.78]), (11.9, [0.42, 0.52, 0.34])] {
                self.stand(MeshId::Sofa, v(x, -6.8), 0, c);
            }
            self.stand(MeshId::DiningTable, v(8.4, -3.2), 0, PLAIN);
            for s in [-1.0f32, 1.0] {
                self.put(MeshId::WoodChair, v(8.4, -3.2 + s * 0.72), 0.0, if s > 0.0 { 2 } else { 0 }, PLAIN);
            }
            self.till(v(6.2, -2.2), 2, r);
            // Between them, sofas before the big window
            self.stand(MeshId::Sofa, v(0.2, -5.6), 1, [0.60, 0.50, 0.36]);
            self.stand(MeshId::Sofa, v(3.3, -5.6), 3, [0.60, 0.50, 0.36]);
            self.stand(MeshId::BroadleafPlant, v(-0.9, -1.2), 0, PLAIN);
            self.stand(MeshId::BroadleafPlant, v(4.4, -1.2), 0, PLAIN);
            self.person(v(0.35, -5.4), 0.46, FRAC_PI_2, Act::Sit, Role::Guest, r);
            // Sports
            self.boards(v(x0 + 0.27, -11.8), 1, 7.0, 4, (0.24, 0.24), &bright, r);
            for z in [-9.4f32, -11.8] {
                self.rack(v(-12.2, z), 0, r);
            }
            self.till(v(-10.2, -14.6), 0, r);
            // Salon: chairs before mirrors
            for i in 0..4 {
                let at = v(-14.4, -27.0 + i as f32 * 1.75);
                self.part(at, 1, (0.0, -1.35), 0.9, (1.1, 1.3, 0.04), Stuff::Light, [0.42, 0.50, 0.54]);
                self.part(at, 1, (0.0, -1.15), 0.72, (1.2, 0.06, 0.36), Stuff::Wood, PINE);
                self.put(MeshId::SwivelChair, at, 0.0, 3, [0.35; 3]);
                if i % 2 == 0 {
                    self.person(at, 0.47, -FRAC_PI_2, Act::Sit, Role::Guest, r);
                    self.person(at + v(0.72, 0.0), 0.0, -FRAC_PI_2, Act::Stand, Role::Guest, r);
                }
            }
            self.seats(v(-9.0, -26.0), 4, 3, [0.66, 0.30, 0.40], 0.3, Role::Guest, r);
            // Cinema: the screen at the far end, and rows before it
            let mid = (rt + x1) * 0.5;
            self.add(v(rt + 0.6, z0 + 0.05), v(x1 - 0.5, z0 + 0.10), (1.0, 4.3), Stuff::Plain, DARK, false, false);
            self.add(v(rt + 0.8, z0 + 0.10), v(x1 - 0.7, z0 + 0.12), (1.15, 4.15), Stuff::Light, [0.55, 0.60, 0.72], false, false);
            for (a, b, y, c) in [(0.10f32, 0.42f32, 1.3f32, [0.12, 0.20, 0.34]), (0.50, 0.92, 1.3, [0.36, 0.20, 0.10]), (0.62, 0.74, 2.0, [0.90, 0.62, 0.30])] {
                let w = x1 - rt - 1.5;
                self.add(v(rt + 0.8 + w * a, z0 + 0.12), v(rt + 0.8 + w * b, z0 + 0.13), (1.15, 1.15 + y), Stuff::Light, c, false, false);
            }
            for row in 0..8 {
                self.seats(v(mid + 0.45, -30.0 + row as f32 * 2.0), 8, 2, [0.36, 0.03, 0.05], 0.08, Role::Guest, r);
            }
            // Where the food is made, and the tables
            let kitchens = [("BURGERS", -12.4f32, [0.62, 0.10, 0.07]), ("PIZZA", -6.4, [0.12, 0.42, 0.16]), ("NOODLES", -0.4, [0.70, 0.42, 0.06]), ("COFFEE", 5.6, [0.26, 0.14, 0.08])];
            for (name, x, c) in kitchens {
                self.counter_desk(v(x + 0.2, -33.2), 0, 4.6, c, 2, Role::Guest, r);
                self.add(v(x - 2.3, -33.6), v(x + 2.7, -33.4), (2.6, 3.5), Stuff::Plain, c, false, false);
                self.sign(v(x + 0.2, -33.4), 2.78, Vec2::Y, name, 0.065, gold);
                self.stand(MeshId::Grill, v(x - 1.1, z0 + 0.40), 0, PLAIN);
                self.stand(MeshId::KitchenCounter, v(x + 0.6, z0 + 0.34), 0, PLAIN);
                self.stand(MeshId::Fridge, v(x + 1.8, z0 + 0.38), 0, PLAIN);
                self.person(v(x + 0.9, -32.2), 0.0, PI, Act::Stand, Role::Guest, r);
            }
            for x in [-13.6f32, -10.6, -5.6, -2.6, 4.6, 7.6, 10.4] {
                self.dinner(v(x, -30.2), 0.18, Role::Guest, r);
            }
        }
        // People around the hole, clear of what stands there
        self.walker(v(-6.8, -9.2), v(-6.8, -26.6), Role::Guest, r);
        self.walker(v(10.6, -26.4), v(10.6, -9.0), Role::Guest, r);
        self.walker(v(-7.6, -10.6), v(11.2, -10.6), Role::Guest, r);
        self.walker(v(9.4, -25.4), v(-7.4, -25.4), Role::Guest, r);
        self.walker(v(1.9, -9.6), v(1.9, -4.4), if ground { Role::Officer } else { Role::Guest }, r);
        self.lamps();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floors(mut f: impl FnMut(&Shape, usize, &Floor)) {
        for (i, st) in STYLES.iter().enumerate() {
            for seed in 0..if st.usage.is_civic() { 5 } else { 12 } {
                let s = Shape::new(i, Vec3::ONE, seed);
                for k in 0..s.levels() {
                    let mut floor = Floor::new();
                    build(&s, k, &mut floor);
                    f(&s, k, &floor);
                }
            }
        }
    }

    /// Whoever stands, sits or walks has room, all along the way.
    #[test]
    fn people_are_clear_of_walls_and_furniture() {
        floors(|s, k, f| {
            let name = format!("{:?} floor {k}", s.style().mesh);
            // Bars and discos are crowded on purpose
            if f.venue.is_some() {
                return;
            }
            assert!(!s.style().usage.is_civic() || f.spots.len() >= 8 && f.spots.len() < SPOTS_MAX, "{name}: {} people", f.spots.len());
            assert!(!f.signs.is_empty() || !matches!(s.style().usage, Usage::Hospital | Usage::Mall), "{name}: no signs");
            for p in &f.spots {
                let dir = Vec2::new(p.yaw.sin(), p.yaw.cos());
                let slack = match p.act {
                    Act::Walk => 0.30,
                    Act::Stand => 0.15,
                    // Seats and beds are solid
                    _ => continue,
                };
                for i in 0..=(p.span / 0.2) as i32 {
                    let q = flat(p.at) + dir * i as f32 * 0.2;
                    let hit = f.pieces.iter().find(|b| b.solid && b.hi.y > p.at.y + 0.3 && b.lo.y < p.at.y + 1.7 && q.clamp(flat(b.lo), flat(b.hi)).distance(q) < slack);
                    assert!(hit.is_none(), "{name}: {:?} {:?} at {q} is in {hit:?}", p.act, p.role);
                    assert!(q.cmpgt(s.lo).all() && q.cmplt(s.hi).all(), "{name}: {q} is outside");
                }
            }
        });
    }

    /// Nothing that somebody bumps into closes a door, and no wall stands in the middle of a window.
    #[test]
    fn doors_are_not_blocked() {
        floors(|s, k, f| {
            for d in &f.doors {
                let (mid, across) = (flat(d.middle()), Vec2::new(d.along.y, d.along.x).abs());
                for side in [-0.75f32, 0.0, 0.75] {
                    let q = mid + across * side;
                    if d.front && side > 0.0 {
                        continue;
                    }
                    let hit = f.pieces.iter().find(|b| b.solid && b.hi.y > d.hinge.y + 0.45 && b.lo.y < d.hinge.y + 1.7 && q.clamp(flat(b.lo), flat(b.hi)).distance(q) < 0.42);
                    assert!(hit.is_none(), "{:?} floor {k}: the door at {mid} is blocked by {hit:?}", s.style().mesh);
                }
            }
        });
    }
}
