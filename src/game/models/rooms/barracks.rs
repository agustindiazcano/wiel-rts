//! Insides of the barracks of the military base of BIG CITY: where they sleep, eat, command and keep
//! the weapons. One floor each, drawn by hand like the public buildings.

use std::f32::consts::{FRAC_PI_2, PI};

use super::civic::Gap;
use super::*;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

/// What one of them is for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Quarters {
    Bunks,
    Mess,
    Command,
    Armory,
}

impl Quarters {
    pub const ALL: [Quarters; 4] = [Self::Bunks, Self::Mess, Self::Command, Self::Armory];

    /// Painted over the door.
    pub fn name(self) -> &'static str {
        match self {
            Self::Bunks => "BARRACKS",
            Self::Mess => "MESS HALL",
            Self::Command => "COMMAND",
            Self::Armory => "ARMORY",
        }
    }
}

const OLIVE: Rgb = [0.12, 0.14, 0.075];
const BLANKET: Rgb = [0.17, 0.19, 0.11];
const DARK: Rgb = [0.030, 0.032, 0.040];
const PALE: Rgb = [0.80, 0.82, 0.82];
const TILE: Rgb = [0.50, 0.55, 0.55];
const MAP: Rgb = [0.035, 0.15, 0.095];
const AMBER: Rgb = [1.0, 0.70, 0.20];

impl Maker<'_> {
    pub fn barracks(&mut self, paint: Rgb, r: &mut StdRng) {
        match self.s.quarters {
            Quarters::Bunks => self.bunks(paint, r),
            Quarters::Mess => self.mess(r),
            Quarters::Command => self.command(paint, r),
            Quarters::Armory => self.armory(r),
        }
        // A band of green around the walls, under the windows
        let (lo, hi) = (self.s.lo, self.s.hi);
        self.add(lo, v(self.s.roof_door().x - 0.6, lo.y + 0.012), (0.0, 0.9), Stuff::Plain, OLIVE, false, true);
        self.add(v(self.s.roof_door().x + 0.6, lo.y), v(hi.x, lo.y + 0.012), (0.0, 0.9), Stuff::Plain, OLIVE, false, true);
        self.add(lo, v(lo.x + 0.012, hi.y), (0.0, 0.9), Stuff::Plain, OLIVE, false, true);
        self.add(v(hi.x - 0.012, lo.y), hi, (0.0, 0.9), Stuff::Plain, OLIVE, false, true);
        self.lamps();
    }

    /// Two beds, one over the other, with the heads against the wall that looks to `q`, and a
    /// footlocker before them.
    fn bunk(&mut self, at: Vec2, q: u8, r: &mut StdRng) {
        self.body(at, q, (0.90, 1.62, 2.05));
        for (x, z) in [(-0.43f32, -1.0f32), (0.43, -1.0), (-0.43, 1.0), (0.43, 1.0)] {
            self.part(at, q, (x, z), 0.0, (0.05, 1.72, 0.05), Stuff::Plain, STEEL);
        }
        for y in [0.40f32, 1.36] {
            self.part(at, q, (0.0, 0.0), y, (0.90, 0.05, 2.05), Stuff::Plain, STEEL);
            self.part(at, q, (0.0, 0.0), y + 0.05, (0.84, 0.12, 1.98), Stuff::Cloth, [0.52, 0.50, 0.44]);
            // Made: the blanket up to the pillow
            self.part(at, q, (0.0, 0.28), y + 0.15, (0.87, 0.035, 1.42), Stuff::Cloth, mul_rgb(BLANKET, r.gen_range(0.85..1.15)));
            self.part(at, q, (0.0, -0.74), y + 0.17, (0.56, 0.10, 0.34), Stuff::Cloth, PALE);
        }
        self.part(at, q, (0.46, 0.55), 0.45, (0.03, 0.05, 0.36), Stuff::Plain, STEEL);
        self.part(at, q, (0.46, 0.55), 0.90, (0.03, 0.05, 0.36), Stuff::Plain, STEEL);
        let chest = at + quarter_turn(q, v(0.0, 1.28));
        self.body(chest, q, (0.80, 0.42, 0.42));
        self.part(chest, q, (0.0, 0.0), 0.0, (0.80, 0.36, 0.42), Stuff::Wood, mul_rgb(OLIVE, 1.5));
        self.part(chest, q, (0.0, 0.0), 0.36, (0.82, 0.06, 0.44), Stuff::Wood, OLIVE);
        self.part(chest, q, (0.0, 0.22), 0.26, (0.10, 0.10, 0.02), Stuff::Plain, STEEL);
    }

    /// Flag on its mast.
    fn standard(&mut self, at: Vec2, col: Rgb) {
        self.body(at, 0, (0.30, 1.8, 0.30));
        self.deco(at, 0.0, (0.30, 0.05, 0.30), Stuff::Plain, STEEL);
        self.deco(at, 0.0, (0.045, 2.35, 0.045), Stuff::Plain, [0.62, 0.45, 0.12]);
        self.deco(at + v(0.05, 0.0), 1.15, (0.12, 1.10, 0.46), Stuff::Cloth, col);
    }

    fn bunks(&mut self, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let mid = (lo.y + hi.y) * 0.5;
        self.wall(true, 4.6, (lo.y, hi.y), &[(mid, Gap::Door)], paint);
        self.sign(v(4.53, mid), 2.42, Vec2::NEG_X, "WASHROOM", 0.026, AMBER);
        // A bunk every two meters with a locker between them, along both walls
        let back = [-8.35f32, -4.80, -2.85, -0.90, 1.05, 3.0];
        let front = [-8.35f32, -6.40, -4.45, -2.50, 3.0];
        for (row, q, z) in [(&back[..], 0u8, lo.y + 1.05), (&front[..], 2, hi.y - 1.05)] {
            for (i, &x) in row.iter().enumerate() {
                self.bunk(v(x, z), q, r);
                let wall = if q == 0 { lo.y + 0.29 } else { hi.y - 0.29 };
                if row.get(i + 1).is_some_and(|n| n - x < 2.2) {
                    self.stand(MeshId::Locker, v(x + 0.975, wall), q, [0.62, 0.70, 0.50]);
                }
                // Asleep, or on the footlocker
                let turn = q as f32 * FRAC_PI_2;
                let into = if q == 0 { 1.0 } else { -1.0 };
                match (i + q as usize) % 3 {
                    0 => self.person(v(x, z + into * 0.86), 0.60, turn, Act::Lie, Role::Soldier, r),
                    1 => self.person(v(x, z + into * 1.28), 0.42, turn, Act::Sit, Role::Soldier, r),
                    _ => {}
                }
            }
        }
        self.walker(v(-7.6, mid), v(2.8, mid), Role::Soldier, r);
        self.person(v(1.6, hi.y - 1.2), 0.0, -2.2, Act::Stand, Role::Soldier, r);
        // Orders of the day by the door
        self.add(v(1.05, hi.y - 0.05), v(2.05, hi.y), (1.25, 2.05), Stuff::Wood, PINE, false, false);
        for i in 0..3 {
            self.deco(v(1.22 + i as f32 * 0.32, hi.y - 0.055), 1.42 + 0.08 * (i % 2) as f32, (0.24, 0.34, 0.012), Stuff::Plain, PALE);
        }
        // Washroom: toilets at the back, basins on the right and showers at the front
        self.add(v(4.67, lo.y), hi, (0.021, 0.028), Stuff::Stone, TILE, false, true);
        for i in 0..3 {
            let x = 5.35 + i as f32 * 1.40;
            self.stand(MeshId::Toilet, v(x, lo.y + 0.40), 0, PLAIN);
            if i > 0 {
                self.add(v(x - 0.72, lo.y), v(x - 0.68, lo.y + 1.45), (0.15, 1.95), Stuff::Plain, mul_rgb(OLIVE, 2.6), true, false);
            }
        }
        for i in 0..3 {
            let z = mid + 1.10 - i as f32 * 1.05;
            self.stand(MeshId::Washbasin, v(hi.x - 0.26, z), 3, PLAIN);
            self.add(v(hi.x - 0.03, z - 0.36), v(hi.x, z + 0.36), (1.25, 2.0), Stuff::Light, [0.30, 0.36, 0.38], false, false);
        }
        self.person(v(hi.x - 0.88, mid + 1.10), 0.0, FRAC_PI_2, Act::Stand, Role::Soldier, r);
        for i in 0..3 {
            let x = 5.35 + i as f32 * 1.40;
            self.add(v(x - 0.03, hi.y - 0.10), v(x + 0.03, hi.y), (0.95, 2.20), Stuff::Plain, STEEL, false, false);
            self.deco(v(x, hi.y - 0.24), 2.14, (0.20, 0.05, 0.28), Stuff::Plain, STEEL);
            self.deco(v(x, hi.y - 0.62), 0.028, (0.20, 0.006, 0.20), Stuff::Plain, DARK);
            if i > 0 {
                self.add(v(x - 0.72, hi.y - 1.25), v(x - 0.68, hi.y), (0.0, 1.95), Stuff::Plain, mul_rgb(TILE, 1.2), true, false);
            }
        }
    }

    fn mess(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        // Food on the right, served over a counter
        let line = v(4.5, -6.0);
        self.counter_desk(line, 3, 5.6, OLIVE, 0, Role::Soldier, r);
        for i in 0..5 {
            let at = v(line.x, line.y - 2.2 + i as f32 * 0.9);
            self.deco(at, 1.08, (0.46, 0.05, 0.70), Stuff::Plain, STEEL);
            self.deco(at, 1.10, (0.38, 0.05, 0.60), Stuff::Cloth, [[0.40, 0.12, 0.05], [0.62, 0.52, 0.30], [0.16, 0.30, 0.08], [0.55, 0.30, 0.08], [0.70, 0.66, 0.56]][i]);
        }
        for z in [-7.7f32, -6.0, -4.4] {
            self.person(v(line.x + 0.86, z), 0.0, -FRAC_PI_2, Act::Stand, Role::Cook, r);
        }
        for z in [-8.3f32, -7.2] {
            self.person(v(line.x - 0.80, z), 0.0, FRAC_PI_2, Act::Stand, Role::Soldier, r);
        }
        let mut z = lo.y + 0.45;
        for mesh in [MeshId::Fridge, MeshId::KitchenCounter, MeshId::Grill, MeshId::Stove, MeshId::Stove, MeshId::KitchenCounter, MeshId::Fridge] {
            let (a, b) = Placed { mesh, at: Vec3::ZERO, quarter: 3, tint: PLAIN }.bounds();
            let deep = b.z - a.z;
            if z + deep < hi.y - 0.4 {
                self.stand(mesh, v(hi.x + a.x - 0.03, z + deep * 0.5), 3, PLAIN);
            }
            z += deep + 0.04;
        }
        // Hood over the stoves
        self.add(v(hi.x - 0.85, -7.4), v(hi.x, -4.4), (2.35, self.tall), Stuff::Plain, STEEL, false, false);
        self.sign(v(hi.x, -5.9), 1.55, Vec2::NEG_X, "TODAY CHILI", 0.034, AMBER);
        // Tables, away from the two doors
        for (row, z) in [-8.0f32, -5.05, -2.10].into_iter().enumerate() {
            for x in [-7.55f32, -5.20, -2.85, -0.50, 1.85] {
                if row > 0 || x > -4.0 {
                    self.dinner(v(x, z), 0.42, Role::Soldier, r);
                }
            }
        }
        self.walker(v(3.2, -3.55), v(-7.6, -3.55), Role::Soldier, r);
        self.standard(v(lo.x + 0.35, lo.y + 0.35), [0.06, 0.10, 0.30]);
    }

    fn command(&mut self, paint: Rgb, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        self.wall(true, 4.4, (lo.y, hi.y), &[(-7.4, Gap::Glass(2.2)), (-4.6, Gap::Door)], paint);
        self.sign(v(4.33, -4.6), 2.42, Vec2::NEG_X, "COMMANDER", 0.026, AMBER);
        // Screens along the back wall and the map before them
        self.add(v(-4.9, lo.y), v(3.6, lo.y + 0.08), (0.85, 3.05), Stuff::Plain, DARK, false, false);
        self.screens(v(-0.65, lo.y + 0.08), 0, 3, (2.55, 1.45), 1.35, MAP);
        let table = v(-0.6, -6.2);
        self.body(table, 0, (3.0, 0.95, 1.6));
        self.deco(table, 0.0, (2.6, 0.80, 1.2), Stuff::Plain, OLIVE);
        self.deco(table, 0.80, (3.0, 0.10, 1.6), Stuff::Plain, DARK);
        self.deco(table, 0.90, (2.8, 0.015, 1.4), Stuff::Light, mul_rgb(MAP, 0.35));
        for i in 0..11 {
            // Streets, and who is where
            let across = i % 2 == 0;
            let u = -1.2 + i as f32 * 0.24;
            let (at, size) = if across { (v(u, 0.0), (0.02, 0.004, 1.4)) } else { (v(0.0, u * 0.5), (2.8, 0.004, 0.02)) };
            self.deco(table + at, 0.915, size, Stuff::Light, mul_rgb(MAP, 1.6));
        }
        for i in 0..9 {
            let at = table + v(r.gen_range(-1.25..1.25), r.gen_range(-0.6..0.6));
            self.deco(at, 0.915, (0.07, 0.05, 0.07), Stuff::Light, if i % 3 == 0 { [0.9, 0.12, 0.08] } else { [0.15, 0.45, 1.0] });
        }
        for (x, z, yaw) in [(-1.5f32, 1.25f32, PI), (0.6, 1.25, PI), (-2.0, -0.2, FRAC_PI_2), (1.95, 0.1, -FRAC_PI_2)] {
            self.person(table + v(x, z), 0.0, yaw, Act::Stand, Role::Soldier, r);
        }
        // Whoever follows the screens
        for x in [-7.3f32, -5.0, -2.7, 2.9] {
            self.station(v(x, -2.9), 0, 0.85, Role::Soldier, r);
        }
        // Radios on the left wall
        for i in 0..3 {
            let at = v(lo.x + 0.33, -7.2 + i as f32 * 0.95);
            self.body(at, 1, (0.85, 1.9, 0.60));
            self.part(at, 1, (0.0, 0.0), 0.0, (0.85, 1.9, 0.60), Stuff::Plain, mul_rgb(OLIVE, 0.8));
            for k in 0..5 {
                let y = 0.35 + k as f32 * 0.30;
                self.part(at, 1, (0.0, 0.305), y, (0.74, 0.24, 0.02), Stuff::Plain, DARK);
                self.part(at, 1, (-0.22, 0.318), y + 0.09, (0.20, 0.07, 0.01), Stuff::Light, if (k + i) % 3 == 0 { [0.9, 0.35, 0.08] } else { [0.10, 0.70, 0.25] });
                self.part(at, 1, (0.18, 0.325), y + 0.08, (0.09, 0.09, 0.03), Stuff::Plain, STEEL);
            }
        }
        self.person(v(lo.x + 1.15, -6.2), 0.0, -FRAC_PI_2, Act::Stand, Role::Soldier, r);
        self.walker(v(-6.6, -4.3), v(3.4, -4.3), Role::Soldier, r);
        // The commander
        self.stand(MeshId::OfficeDesk, v(6.9, -7.3), 1, [0.6, 0.42, 0.30]);
        self.put(MeshId::Computer, v(6.85, -7.0), 0.74, 1, PLAIN);
        self.put(MeshId::SwivelChair, v(7.75, -7.3), 0.0, 3, [0.4; 3]);
        self.person(v(7.75, -7.3), 0.47, -FRAC_PI_2, Act::Sit, Role::Soldier, r);
        self.put(MeshId::WoodChair, v(5.75, -7.3), 0.0, 1, PLAIN);
        self.stand(MeshId::Bookcase, v(hi.x - 0.18, -4.6), 3, PLAIN);
        self.stand(MeshId::FilingCabinet, v(hi.x - 0.34, -3.6), 3, PLAIN);
        self.stand(MeshId::Sofa, v(6.6, hi.y - 0.50), 2, [0.30, 0.34, 0.22]);
        self.stand(MeshId::PottedPlant, v(8.2, hi.y - 0.50), 0, PLAIN);
        self.standard(v(8.5, lo.y + 0.4), [0.06, 0.10, 0.30]);
        self.standard(v(5.0, lo.y + 0.4), [0.30, 0.05, 0.05]);
    }

    fn armory(&mut self, r: &mut StdRng) {
        let (lo, hi) = (self.s.lo, self.s.hi);
        let grey = [0.36, 0.37, 0.38];
        self.bars(-4.3, (lo.x, hi.x), 5.4, grey);
        self.sign(v(-0.5, -4.2), 2.62, Vec2::Y, "SIGN FOR EVERYTHING", 0.030, [1.0, 0.10, 0.08]);
        // Behind the bars: rifles on the back wall, ammunition in the middle
        self.guns((-4.9, 1.6), lo.y);
        self.guns((2.2, 8.7), lo.y);
        let boxes = [[0.12, 0.14, 0.08], [0.16, 0.17, 0.10], [0.10, 0.10, 0.10], [0.34, 0.27, 0.14]];
        for (at, q, w, rows) in [(v(-2.2, -7.35), 0u8, 4.6f32, 3), (v(3.0, -7.35), 0, 3.6, 3), (v(lo.x + 0.22, -6.6), 1, 3.0, 4), (v(hi.x - 0.22, -6.6), 3, 3.0, 4)] {
            self.boards(at, q, w, rows, (0.36, 0.22), &boxes, r);
            for (x, z) in [(-0.5f32, -0.15f32), (0.5, -0.15), (-0.5, 0.15), (0.5, 0.15)] {
                self.part(at, q, (x * w, z), 0.0, (0.05, 0.45 + rows as f32 * 0.46, 0.05), Stuff::Plain, STEEL);
            }
        }
        self.counter_desk(v(-2.2, -4.95), 0, 4.4, OLIVE, 2, Role::Soldier, r);
        self.walker(v(-6.6, -6.1), v(-6.6, -7.7), Role::Soldier, r);
        // In front: who waits, and a bench to clean them
        for (x, turn) in [(-2.9f32, PI), (-1.5, PI), (0.9, 2.6)] {
            self.person(v(x, -3.55), 0.0, turn, Act::Stand, Role::Soldier, r);
        }
        let bench = v(-6.0, hi.y - 0.45);
        self.body(bench, 0, (4.6, 0.92, 0.75));
        self.deco(bench, 0.84, (4.6, 0.08, 0.75), Stuff::Wood, PINE);
        for s in [-2.15f32, 0.0, 2.15] {
            self.deco(bench + v(s, 0.0), 0.0, (0.10, 0.84, 0.60), Stuff::Wood, OAK);
        }
        for i in 0..4 {
            // A rifle taken apart on a cloth
            let at = bench + v(-1.65 + i as f32 * 1.10, -0.05);
            self.deco(at, 0.92, (0.90, 0.008, 0.46), Stuff::Cloth, mul_rgb(OLIVE, 1.4));
            self.deco(at + v(-0.20, 0.05), 0.928, (0.42, 0.05, 0.08), Stuff::Plain, DARK);
            self.deco(at + v(0.22, 0.05), 0.928, (0.40, 0.024, 0.024), Stuff::Plain, [0.10, 0.10, 0.11]);
            self.deco(at + v(0.05, -0.12), 0.928, (0.12, 0.03, 0.10), Stuff::Plain, DARK);
            if i % 2 == 0 {
                self.person(at - Vec2::Y * 0.78, 0.0, 0.0, Act::Stand, Role::Soldier, r);
            }
        }
        for i in 0..6 {
            self.stand(MeshId::Locker, v(3.4 + i as f32 * 0.62, hi.y - 0.29), 2, [0.62, 0.70, 0.50]);
        }
        self.person(v(4.0, -2.0), 0.0, 0.2, Act::Stand, Role::Soldier, r);
    }
}
