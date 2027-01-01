//! HOLLOW STATION: floors, walls and ceilings of the plan in `world/hollow.rs`, the dig, the doors
//! and what stands in the rooms. Walls only have the face that looks into their room, so from the
//! command view the station is open like a doll's house.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

mod west;

use super::lettering::text;
use crate::game::world::hollow::{walls, Gate, Piece, Room, Style, ARCH, CORE, DOOR, DOOR_H, ROOMS, THICK, VENTS, WAYS, WEST_HALL};

const DARK: Rgb = [0.030, 0.034, 0.040];
const STEEL: Rgb = [0.150, 0.160, 0.170];
const HAZARD: Rgb = [0.560, 0.330, 0.020];
const RESIN: Rgb = [0.040, 0.046, 0.044];
/// Meters of a wall panel.
const PANEL: f32 = 2.4;

/// Paint of a room: its walls, and the band that says which place it is.
fn paint(style: Style) -> (Rgb, Rgb) {
    match style {
        Style::Hall => (srgb(0.44, 0.47, 0.49), srgb(0.72, 0.42, 0.10)),
        Style::Quarters => (srgb(0.46, 0.47, 0.42), srgb(0.32, 0.46, 0.34)),
        Style::Works => (srgb(0.40, 0.39, 0.37), srgb(0.74, 0.56, 0.10)),
        Style::Lab => (srgb(0.60, 0.64, 0.65), srgb(0.14, 0.48, 0.56)),
        Style::Lift => (srgb(0.42, 0.44, 0.46), srgb(0.66, 0.16, 0.10)),
        Style::Dig => (RESIN, RESIN),
    }
}

fn flat(p: Vec2, y: f32) -> Vec3 {
    v3(p.x, y, p.y)
}

pub fn floor() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    for (k, room) in ROOMS.iter().enumerate() {
        let remainder = (k == WEST_HALL).then(|| west::original_section(room));
        let r = remainder.as_ref().unwrap_or(room);
        if r.style == Style::Dig {
            dig_floor(&mut b, r);
            continue;
        }
        let size = r.max - r.min;
        let lab = r.style == Style::Lab;
        b.mat(if lab { MAT_CONCRETE } else { MAT_GUNMETAL });
        let side = if lab { 3.0 } else { 2.0 };
        let n = (size / side).round().max(Vec2::ONE);
        let step = size / n;
        b.mat(MAT_PLAIN);
        b.quad([flat(r.min, -0.03), flat(Vec2::new(r.max.x, r.min.y), -0.03), flat(r.max, -0.03), flat(Vec2::new(r.min.x, r.max.y), -0.03)], DARK, Vec3::Y);
        b.mat(if lab { MAT_CONCRETE } else { MAT_GUNMETAL });
        for i in 0..n.x as i32 {
            for j in 0..n.y as i32 {
                let c = r.min + step * (Vec2::new(i as f32, j as f32) + 0.5);
                let h = hash2(i + 31 * k as i32, j + 17);
                let base = if lab { srgb(0.44, 0.47, 0.48) } else { mul_rgb(STEEL, 1.1) };
                let half = step * 0.5 - 0.02;
                let (a, z) = (c - half, c + half);
                b.quad([flat(a, 0.0), flat(Vec2::new(z.x, a.y), 0.0), flat(z, 0.0), flat(Vec2::new(a.x, z.y), 0.0)], mul_rgb(base, 0.72 + 0.4 * h), Vec3::Y);
            }
        }
        if r.style == Style::Hall {
            grating(&mut b, r);
        }
        if r.style == Style::Lift {
            hazard_edge(&mut b, r);
        }
    }
    west::floor(&mut b);
    // Thresholds of the doors
    for w in &WAYS {
        let dig = w.gate == Gate::Arch && w.at.y < -20.0;
        if dig {
            continue;
        }
        b.mat(MAT_GUNMETAL);
        let size = if w.along_x { v3(w.half() * 2.0, 0.012, THICK * 2.0 + 0.5) } else { v3(THICK * 2.0 + 0.5, 0.012, w.half() * 2.0) };
        b.bx(w.point() + Vec3::Y * 0.008, size, HAZARD);
    }
    b.finish_raw()
}

/// Strip of bars down the middle of a hall, over something darker.
fn grating(b: &mut MeshBuilder, r: &Room) {
    let size = r.max - r.min;
    let along = if size.x > size.y { Vec2::X } else { Vec2::Y };
    let across = along.perp().abs();
    let (mid, long) = (r.middle(), size.dot(along) - 1.0);
    let span = along * long * 0.5 + across * 0.75;
    let (a, z) = (mid - span, mid + span);
    b.mat(MAT_PLAIN);
    b.quad([flat(a, 0.006), flat(Vec2::new(z.x, a.y), 0.006), flat(z, 0.006), flat(Vec2::new(a.x, z.y), 0.006)], mul_rgb(DARK, 0.4), Vec3::Y);
    b.mat(MAT_GUNMETAL);
    let n = (long / 0.28) as i32;
    for k in 0..n {
        let c = mid + along * ((k as f32 + 0.5) / n as f32 - 0.5) * long;
        let half = along * 0.035 + across * 0.75;
        let (a, z) = (c - half, c + half);
        b.quad([flat(a, 0.022), flat(Vec2::new(z.x, a.y), 0.022), flat(z, 0.022), flat(Vec2::new(a.x, z.y), 0.022)], mul_rgb(STEEL, 1.5), Vec3::Y);
    }
    for s in [-1.0f32, 1.0] {
        let c = mid + across * s * 0.80;
        let size = along * long + across * 0.10;
        b.bx(flat(c, 0.012), v3(size.x, 0.03, size.y), mul_rgb(STEEL, 0.9));
    }
}

/// Yellow and black around the floor of the lift and of the airlock.
fn hazard_edge(b: &mut MeshBuilder, r: &Room) {
    b.mat(MAT_PAINT);
    let (lo, hi) = (r.min + 0.7, r.max - 0.7);
    for (a, z) in [(lo, Vec2::new(hi.x, lo.y)), (Vec2::new(lo.x, hi.y), hi), (lo, Vec2::new(lo.x, hi.y)), (Vec2::new(hi.x, lo.y), hi)] {
        let n = (a.distance(z) / 0.4) as i32;
        for k in 0..n {
            let c = a.lerp(z, (k as f32 + 0.5) / n as f32);
            let d = (z - a).normalize().abs() * 0.4 + (z - a).normalize().perp().abs() * 0.22;
            b.quad([flat(c - d * 0.5, 0.01), flat(c + d * Vec2::new(0.5, -0.5), 0.01), flat(c + d * 0.5, 0.01), flat(c + d * Vec2::new(-0.5, 0.5), 0.01)], if k % 2 == 0 { HAZARD } else { DARK }, Vec3::Y);
        }
    }
}

/// Place on a wall: `u` along it from its left end, `y` up and `out` toward the room.
struct Face {
    a: Vec2,
    along: Vec2,
    inward: Vec2,
}

impl Face {
    fn of(p: &Piece) -> Self {
        Self { a: p.a + p.inward * THICK, along: (p.b - p.a).normalize(), inward: p.inward }
    }

    fn at(&self, u: f32, y: f32, out: f32) -> Vec3 {
        flat(self.a + self.along * u + self.inward * out, y)
    }

    fn quad(&self, b: &mut MeshBuilder, (u0, u1): (f32, f32), (y0, o0): (f32, f32), (y1, o1): (f32, f32), col: Rgb) {
        let hint = flat(self.inward, 0.0) + Vec3::Y * if (y1 - y0).abs() < 1e-3 { o1.signum() * 3.0 } else { 0.0 };
        b.quad([self.at(u0, y0, o0), self.at(u1, y0, o0), self.at(u1, y1, o1), self.at(u0, y1, o1)], col, hint);
    }

    /// Box that sticks out of the wall, without its back.
    fn block(&self, b: &mut MeshBuilder, (u0, u1): (f32, f32), (y0, y1): (f32, f32), out: f32, col: Rgb) {
        self.quad(b, (u0, u1), (y0, out), (y1, out), col);
        for (u, s) in [(u0, -1.0f32), (u1, 1.0)] {
            b.quad([self.at(u, y0, 0.0), self.at(u, y0, out), self.at(u, y1, out), self.at(u, y1, 0.0)], mul_rgb(col, 0.8), flat(self.along * s, 0.0));
        }
        for (y, s) in [(y0, -1.0f32), (y1, 1.0)] {
            b.quad([self.at(u0, y, 0.0), self.at(u1, y, 0.0), self.at(u1, y, out), self.at(u0, y, out)], mul_rgb(col, 0.9), Vec3::Y * s);
        }
    }
}

fn wall(b: &mut MeshBuilder, r: &Room, p: &Piece, seed: i32) {
    let len = p.a.distance(p.b);
    if len < 0.05 {
        return;
    }
    let (base, band) = paint(r.style);
    let f = Face::of(p);
    if p.from > 0.0 {
        // Over a door
        b.mat(MAT_PAINT);
        f.quad(b, (0.0, len), (p.from, 0.0), (r.h, 0.0), mul_rgb(base, 0.85));
        // The underside of the hole, half of it for each room
        b.quad([f.at(0.0, p.from, 0.0), f.at(len, p.from, 0.0), f.at(len, p.from, -THICK), f.at(0.0, p.from, -THICK)], mul_rgb(STEEL, 0.8), -Vec3::Y);
        return;
    }
    // Sides of the holes
    b.mat(MAT_GUNMETAL);
    for (u, s) in [(0.0, -1.0f32), (len, 1.0)] {
        b.quad([f.at(u, 0.0, -THICK), f.at(u, 0.0, 0.0), f.at(u, 3.0, 0.0), f.at(u, 3.0, -THICK)], mul_rgb(STEEL, 0.8), flat(f.along * s, 0.0));
    }
    let n = (len / PANEL).round().max(1.0) as i32;
    let step = len / n as f32;
    for k in 0..n {
        let (u0, u1) = (k as f32 * step, (k + 1) as f32 * step);
        let h = hash2(seed * 13 + k, seed);
        let tone = 0.80 + 0.32 * h;
        b.mat(MAT_GUNMETAL);
        // Skirting that leans back, dark below
        f.quad(b, (u0, u1), (0.0, 0.16), (0.34, 0.10), mul_rgb(STEEL, 0.55));
        f.quad(b, (u0, u1), (0.34, 0.10), (0.36, 0.0), mul_rgb(STEEL, 0.8));
        b.mat(MAT_PAINT);
        f.quad(b, (u0, u1), (0.36, 0.0), (1.12, 0.0), mul_rgb(base, 0.62 * tone));
        f.quad(b, (u0, u1), (1.12, 0.015), (1.26, 0.015), band);
        // Only the lower part and the works are chipped down to the rust.
        b.mat(if matches!(r.style, Style::Works) || h > 0.80 { MAT_PAINT } else { MAT_ANODIZED });
        f.quad(b, (u0, u1), (1.26, 0.0), (r.h, 0.0), mul_rgb(base, tone));
        if step < 1.4 {
            continue;
        }
        // What each panel has on it
        let (m, w) = ((u0 + u1) * 0.5, step - 0.5);
        match (h * 7.0) as i32 {
            0 => {
                // Louvers
                b.mat(MAT_GUNMETAL);
                for i in 0..5 {
                    let y = 1.55 + 0.17 * i as f32;
                    f.quad(b, (m - w * 0.34, m + w * 0.34), (y, 0.06), (y + 0.12, 0.01), mul_rgb(STEEL, 0.9));
                }
            }
            1 => {
                // Pipes up the wall
                b.mat(MAT_GUNMETAL);
                for (i, r0) in [0.055f32, 0.04, 0.03].into_iter().enumerate() {
                    let u = m - 0.2 + 0.2 * i as f32;
                    b.cyl(f.at(u, 0.3, 0.12), f.at(u, r.h, 0.12), r0, r0, 6, mul_rgb([STEEL, HAZARD, DARK][i], 1.1));
                }
            }
            2 => {
                b.mat(MAT_PAINT);
                f.block(b, (m - 0.32, m + 0.32), (1.45, 2.15), 0.14, mul_rgb(base, 0.7));
                b.mat(MAT_GLOW);
                f.quad(b, (m - 0.22, m - 0.10), (2.0, 0.143), (2.05, 0.143), [0.85, 0.12, 0.05]);
            }
            _ => {
                // Plate with a seam around it
                b.mat(MAT_ANODIZED);
                f.block(b, (m - w * 0.5, m + w * 0.5), (1.42, (r.h - 0.35).min(2.7)), 0.035, mul_rgb(base, tone * 1.12));
            }
        }
    }
    // Ribs between the panels, with a brace that holds the ceiling
    b.mat(MAT_GUNMETAL);
    for k in 0..=n {
        let end = k == 0 || k == n;
        let u = (k as f32 * step).clamp(0.09, len - 0.09);
        let (w, out) = if end { (0.09, 0.12) } else { (0.13, 0.22) };
        let col = mul_rgb(STEEL, 0.95);
        f.block(b, (u - w, u + w), (0.0, r.h), out, col);
        if !end {
            let top = r.h;
            let (y0, reach) = (top - 0.85, 0.85);
            f.quad(b, (u - w, u + w), (y0, out), (top, out + reach), mul_rgb(col, 1.2));
            for s in [-1.0f32, 1.0] {
                b.tri(f.at(u + s * w, y0, out), f.at(u + s * w, top, out), f.at(u + s * w, top, out + reach), mul_rgb(col, 0.8), flat(f.along * s, 0.0));
            }
        }
    }
}

pub fn shell() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for (k, r) in ROOMS.iter().enumerate().filter(|(_, r)| r.style != Style::Dig) {
        for (i, p) in walls(r).iter().enumerate() {
            let seed = (k * 16 + i) as i32;
            if k != WEST_HALL || p.from > 0.0 || p.a.x != p.b.x || p.b.y <= west::START {
                wall(&mut b, r, p, seed);
                continue;
            }
            if p.a.y < west::START {
                let end = Vec2::new(p.a.x, west::START);
                wall(&mut b, r, &Piece { b: end, ..*p }, seed);
                west::wall(&mut b, r, &Piece { a: end, ..*p });
            } else {
                west::wall(&mut b, r, p);
            }
        }
    }
    west::wall_fixtures(&mut b);
    // The name of the place that each door leads to, on both sides
    for w in &WAYS {
        let out = if w.along_x { Vec2::Y } else { Vec2::X };
        for s in [-1.0f32, 1.0] {
            let n = out * s;
            let Some(r) = ROOMS.iter().find(|r| r.holds(w.at + n) && r.style != Style::Dig) else { continue };
            let there = ROOMS.iter().find(|r| r.holds(w.at - n)).expect("two rooms");
            let sign = if there.name == "SOUTH HALL" || there.name.ends_with("HALL") { there.name } else { w.sign };
            let right = flat(n, 0.0).cross(-Vec3::Y);
            let at = |y: f32, o: f32| flat(w.at + n * (THICK + o), y);
            if sign.is_empty() || r.h < 3.2 {
                continue;
            }
            b.mat(MAT_PLAIN);
            let size = (right.abs() * 2.9 + flat(n.abs(), 0.0) * 0.05).max(Vec3::splat(0.05));
            b.bx(at(3.08, 0.03), v3(size.x, 0.34, size.z), DARK);
            b.mat(MAT_GLOW);
            text(&mut b, sign, at(3.08, 0.065), right, Vec3::Y, 0.19, [0.85, 0.62, 0.20]);
        }
    }
    // Torn grilles
    for &(x, z, k) in VENTS.iter().filter(|v| ROOMS[v.2].style != Style::Dig) {
        vent(&mut b, &ROOMS[k], Vec2::new(x, z));
    }
    b.finish_raw()
}

/// Hole in the closest wall, with its grille on the floor and resin around it.
fn vent(b: &mut MeshBuilder, r: &Room, p: Vec2) {
    let sides = [(p.y - r.min.y, Vec2::Y), (r.max.y - p.y, Vec2::NEG_Y), (p.x - r.min.x, Vec2::X), (r.max.x - p.x, Vec2::NEG_X)];
    let (d, n) = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("four sides");
    let c = p - n * (d - THICK - 0.05);
    let f = Face { a: c, along: n.perp().abs(), inward: n };
    b.mat(MAT_PLAIN);
    f.quad(b, (-0.75, 0.75), (0.05, 0.19), (1.45, 0.19), [0.002; 3]);
    b.mat(MAT_RESIN);
    let ring: Vec<(Vec3, f32, Rgb)> = (0..=18)
        .map(|k| {
            let a = k as f32 / 18.0 * TAU;
            let bump = hash2(k % 18 + (p.x * 3.0) as i32, (p.y * 5.0) as i32);
            (f.at(a.cos() * (0.80 + 0.12 * bump), 0.75 + a.sin() * (0.74 + 0.1 * bump), 0.16 + 0.12 * bump), 0.10 + 0.09 * bump, mul_rgb(RESIN, 0.8 + bump))
        })
        .collect();
    b.tube_c(&ring, 6, false);
    for k in 0..5 {
        let h = hash2(k + 7, (p.x + p.y * 9.0) as i32);
        let u = -0.9 + 0.45 * k as f32;
        b.tube(&[f.at(u, 1.4, 0.2), f.at(u * 1.3, 1.9 + h * 0.4, 0.10), f.at(u * 1.5 + h - 0.5, 2.5 + h * 0.6, 0.06)], 0.07, 0.015, 5, RESIN);
    }
    // The grille, thrown forward
    b.mat(MAT_GUNMETAL);
    let q = Quat::from_rotation_y(n.x.atan2(n.y) + 0.4);
    for k in 0..6 {
        b.bx_rot(f.at(0.35, 0.03, 1.1) + q * v3(-0.5 + 0.2 * k as f32, 0.0, 0.0), v3(0.05, 0.03, 1.2), q, STEEL);
    }
}

pub fn ceiling() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    for (k, room) in ROOMS.iter().enumerate().filter(|(_, room)| room.style != Style::Dig) {
        let remainder = (k == WEST_HALL).then(|| west::original_section(room));
        let r = remainder.as_ref().unwrap_or(room);
        let size = r.max - r.min;
        let (base, _) = paint(r.style);
        b.mat(MAT_PLAIN);
        let n = (size / 3.0).round().max(Vec2::ONE);
        let step = size / n;
        for i in 0..n.x as i32 {
            for j in 0..n.y as i32 {
                let a = r.min + step * Vec2::new(i as f32, j as f32);
                let z = a + step;
                let col = mul_rgb(base, 0.30 + 0.16 * hash2(i + 5 * k as i32, j));
                b.quad([flat(a, r.h), flat(Vec2::new(z.x, a.y), r.h), flat(z, r.h), flat(Vec2::new(a.x, z.y), r.h)], col, -Vec3::Y);
            }
        }
        // Beams across, and pipes and cable trays along
        let along = if size.x > size.y { Vec2::X } else { Vec2::Y };
        let across = along.perp().abs();
        let (long, wide) = (size.dot(along), size.dot(across));
        let mid = r.middle();
        b.mat(MAT_GUNMETAL);
        let beams = (long / 3.5).round() as i32;
        for i in 1..beams {
            let c = mid + along * (i as f32 / beams as f32 - 0.5) * long;
            let s = along * 0.24 + across * (wide - THICK * 2.0);
            b.bx(flat(c, r.h - 0.13), v3(s.x, 0.26, s.y), mul_rgb(STEEL, 0.8));
        }
        for (i, (off, rad)) in [(-0.36f32, 0.13f32), (-0.30, 0.06), (0.33, 0.09), (0.38, 0.05), (0.26, 0.04)].into_iter().enumerate() {
            // Clear of the signs over the doors: those of the quarters are all on the same side.
            let off = match r.style {
                Style::Hall => off * 2.9,
                Style::Lift => off * 1.8,
                Style::Quarters if r.h < 3.5 => (off.abs() + 0.02 * i as f32) * wide.min(9.0),
                _ => off * wide.min(9.0),
            };
            let c = mid + across * off;
            let (a, z) = (c - along * (long * 0.5 - THICK), c + along * (long * 0.5 - THICK));
            let y = r.h - 0.30 - rad;
            b.cyl(flat(a, y), flat(z, y), rad, rad, 8, mul_rgb([STEEL, HAZARD, STEEL, DARK, DARK][i], 0.9));
        }
        // Cables that hang
        b.mat(MAT_MOLDED);
        for i in 0..(long / 9.0) as i32 {
            let h = hash2(i + 40, k as i32 + 3);
            let c = mid + along * ((i as f32 + h) * 9.0 - long * 0.5 + 1.0) + across * (h - 0.5) * wide * 0.5;
            let drop = 0.35 + 0.6 * h;
            let path: Vec<Vec3> = (0..=6).map(|j| { let t = j as f32 / 6.0; flat(c + along * t * 1.8, r.h - 0.2 - drop * (1.0 - (2.0 * t - 1.0).powi(2))) }).collect();
            b.tube(&path, 0.022, 0.022, 5, DARK);
        }
    }
    west::ceiling(&mut b, &ROOMS[WEST_HALL]);
    b.finish_raw()
}

// ---------------------------------------------------------------------------------- the dig

/// Point of the vault of a room dug in the rock: `u` goes from one side to the other over the top.
fn vault(r: &Room, u: f32, z: f32) -> Vec3 {
    let a = u * PI;
    let half = (r.max.x - r.min.x) * 0.5 - THICK;
    // Between a box and an arch, so that nobody walks into it
    let e = 0.42;
    let (c, s) = (a.cos(), a.sin().max(0.0));
    let p = v3(r.middle().x - c.signum() * c.abs().powf(e) * half, s.powf(e) * r.h, z);
    let rough = fbm3(p * 0.55 + v3(3.0, 1.0, 7.0), 3) - 0.35;
    let inward = v3(c, -s, 0.0);
    p + inward * (rough * 0.7 * (r.h / 5.0).min(1.5)).max(0.0) * (0.35 + s)
}

fn dig_floor(b: &mut MeshBuilder, r: &Room) {
    b.mat(MAT_RESIN);
    let (nx, nz) = (((r.max.x - r.min.x) / 0.8) as usize, ((r.max.y - r.min.y) / 0.8) as usize);
    let rows: Vec<Vec<Vec3>> = (0..=nz)
        .map(|j| {
            (0..=nx)
                .map(|i| {
                    let p = r.min + (r.max - r.min) * Vec2::new(i as f32 / nx as f32, j as f32 / nz as f32);
                    // Lumps that nobody stumbles on: the feet stay at 0
                    let edge = (p - r.min).min(r.max - p).min_element();
                    let y = (fbm3(flat(p, 0.0) * 0.9, 3) - 0.62) * 0.35 + (0.7 - edge).max(0.0) * 0.5;
                    flat(p, y.min(0.4))
                })
                .collect()
        })
        .collect();
    b.skin(&rows, false, true, mul_rgb(RESIN, 1.15));
}

/// End of a room of the dig, with a round hole where a way is.
fn dig_end(b: &mut MeshBuilder, r: &Room, z: f32, look: f32) {
    let across = 72;
    let holes: Vec<_> = WAYS.iter().filter(|w| (w.at.y - z).abs() < 0.01 && w.at.x > r.min.x && w.at.x < r.max.x).collect();
    // From the rim of the vault to the closest hole, or to the middle of the wall
    for i in 0..across {
        let rim = |k: usize| vault(r, k as f32 / across as f32, z);
        let (p, q) = (rim(i), rim(i + 1));
        let target = |p: Vec3| -> Vec3 {
            let Some(w) = holes.first() else { return v3(p.x * 0.98, 0.0, z) };
            // Edge of a rectangle around the way, reached straight from the rim
            let (half, top) = (w.half() - 0.05, w.top() + 0.05);
            let d = p - w.point();
            let k = (half / d.x.abs().max(0.01)).min(top / d.y.max(0.01)).min(1.0);
            w.point() + v3(d.x, d.y, 0.0) * k
        };
        let (s, t) = (target(p), target(q));
        const STEPS: usize = 7;
        for j in 0..STEPS {
            let at = |a: Vec3, c: Vec3, k: usize| {
                let t = k as f32 / STEPS as f32;
                let m = a.lerp(c, t);
                let bump = fbm3(m * 0.7 + v3(z, 0.0, 0.0), 3) * 0.7 * (t * (1.0 - t) * 4.0);
                v3(m.x, m.y, z + look * (THICK + bump))
            };
            b.quad([at(p, s, j), at(q, t, j), at(q, t, j + 1), at(p, s, j + 1)], mul_rgb(RESIN, 0.75 + 0.5 * hash2(i as i32, j as i32)), Vec3::Z * look);
        }
        if holes.is_empty() {
            continue;
        }
        // Thickness of the wall around the hole
        let inner = (s + t) * 0.5 - holes[0].point();
        b.quad([v3(s.x, s.y, z), v3(t.x, t.y, z), v3(t.x, t.y, z + look * THICK), v3(s.x, s.y, z + look * THICK)], RESIN, -inner);
    }
}

pub fn dig() -> MeshData {
    let mut b = MeshBuilder::new(MAT_RESIN);
    for (k, r) in ROOMS.iter().enumerate().filter(|(_, r)| r.style == Style::Dig) {
        let long = r.max.y - r.min.y;
        let (nu, nz) = (if r.h > 6.0 { 52 } else { 30 }, (long / 0.55) as usize);
        let rows: Vec<Vec<Vec3>> = (0..=nz).map(|j| (0..=nu).map(|i| vault(r, i as f32 / nu as f32, r.min.y + long * j as f32 / nz as f32)).collect()).collect();
        b.mat(MAT_RESIN);
        b.skin(&rows, false, false, RESIN);
        // Two holes at one end are more than the fan can do: that wall is split where they meet.
        for (z, look) in [(r.min.y, 1.0f32), (r.max.y, -1.0)] {
            if r.name == "THE HOLLOW" && look < 0.0 {
                hollow_front(&mut b, r);
            } else {
                dig_end(&mut b, r, z, look);
            }
        }
        // Ribs
        let ribs = (long / 2.3).round() as usize;
        for j in 0..ribs {
            let z = r.min.y + long * (j as f32 + 0.5) / ribs as f32;
            let path: Vec<(Vec3, f32, Rgb)> = (0..=22)
                .map(|i| {
                    let u = i as f32 / 22.0;
                    let p = vault(r, u, z + 0.35 * (u * 9.0 + j as f32).sin() * 0.4);
                    let c = v3(r.middle().x, 0.3 * r.h, z);
                    let fat = if r.h > 6.0 { 0.34 } else { 0.20 };
                    (p + (c - p).normalize() * 0.08, fat * (1.15 - 0.5 * (u * PI).sin()) * (0.9 + 0.2 * hash2(i, (j + 9 * k) as i32)), mul_rgb(RESIN, 1.5 + 0.8 * (u * PI).sin()))
                })
                .collect();
            b.mat(MAT_CHITIN);
            b.tube_c(&path, 7, false);
        }
        // Strands along the walls
        for i in 0..(long / 1.1) as i32 {
            let (h, g) = (hash2(i, k as i32 + 60), hash2(i + 90, k as i32));
            let u = 0.06 + 0.88 * h;
            let z = r.min.y + 0.6 + (long - 2.4) * g;
            let path: Vec<Vec3> = (0..=5).map(|j| { let t = j as f32 / 5.0; vault(r, (u + 0.10 * (t * 5.0 + h * 9.0).sin()).clamp(0.03, 0.97), z + t * 1.7) }).collect();
            b.mat(MAT_RESIN);
            b.tube(&path, 0.11, 0.05, 5, mul_rgb(RESIN, 1.3));
        }
    }
    // Bulbs that light the way
    for (p, c) in crate::game::world::hollow::GLOWS {
        if p.distance(v3(CORE.x, p.y, CORE.y)) < 0.5 {
            continue;
        }
        b.mat(MAT_GLOW);
        for k in 0..3 {
            let a = k as f32 * 2.1;
            b.blob(p + v3(a.cos() * 0.22, -0.3 + 0.24 * k as f32, a.sin() * 0.22), Vec3::splat(0.13 - 0.025 * k as f32), 2.0, Quat::IDENTITY, 8, mul_rgb(c, 0.55));
        }
    }
    b.finish_raw()
}

/// The wall of the big chamber where two tunnels come in: a grid with two holes.
fn hollow_front(b: &mut MeshBuilder, r: &Room) {
    let z = r.max.y;
    let ways: Vec<_> = WAYS.iter().filter(|w| (w.at.y - z).abs() < 0.01).collect();
    let (nx, ny) = (80usize, 18usize);
    let step = v3((r.max.x - r.min.x) / nx as f32, r.h / ny as f32, 0.0);
    let point = |i: usize, j: usize| -> Vec3 {
        let (x, y) = (r.min.x + step.x * i as f32, step.y * j as f32);
        let bump = fbm3(v3(x, y, z) * 0.7, 3) * 0.8;
        let near = ways.iter().map(|w| ((x - w.at.x).abs() - ARCH).max(y - 3.0)).fold(f32::MAX, f32::min);
        v3(x, y, z - THICK - bump * (near * 0.8).clamp(0.0, 1.0))
    };
    for i in 0..nx {
        for j in 0..ny {
            let c = (point(i, j) + point(i + 1, j + 1)) * 0.5;
            if ways.iter().any(|w| (c.x - w.at.x).abs() < ARCH && c.y < 3.0) {
                continue;
            }
            b.quad([point(i, j), point(i + 1, j), point(i + 1, j + 1), point(i, j + 1)], mul_rgb(RESIN, 0.75 + 0.5 * hash2(i as i32, j as i32)), Vec3::NEG_Z);
        }
    }
    for w in ways {
        let path: Vec<(Vec3, f32, Rgb)> = (0..=14).map(|k| { let a = k as f32 / 14.0 * PI; (w.point() + v3(-a.cos() * (ARCH + 0.12), a.sin().max(0.0).powf(0.6) * 3.1, -0.2), 0.30, mul_rgb(RESIN, 1.7)) }).collect();
        b.mat(MAT_CHITIN);
        b.tube_c(&path, 8, false);
        b.mat(MAT_RESIN);
    }
}

// ---------------------------------------------------------------------------------- pieces

/// Half of a sliding door, from the middle toward +X, on its base. It is drawn twice.
pub fn door_leaf() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (w, h) = (1.25f32, 2.5f32);
    b.rbox(v3(w * 0.5, h * 0.5, 0.0), v3(w - 0.01, h, 0.13), 0.02, srgb(0.42, 0.44, 0.45));
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_PAINT);
        b.rbox(v3(w * 0.54, 1.86, s * 0.06), v3(w * 0.72, 0.84, 0.07), 0.03, srgb(0.52, 0.54, 0.55));
        b.rbox(v3(w * 0.54, 0.52, s * 0.06), v3(w * 0.72, 0.64, 0.07), 0.03, srgb(0.36, 0.38, 0.39));
        // Stripes across the middle
        for k in 0..6 {
            let x = 0.02 + k as f32 * 0.205;
            let slant = 0.14 * s.abs();
            b.quad([v3(x, 0.98, s * 0.0665), v3(x + 0.205, 0.98, s * 0.0665), v3((x + 0.205 + slant).min(w - 0.01), 1.30, s * 0.0665), v3((x + slant).min(w - 0.01), 1.30, s * 0.0665)], if k % 2 == 0 { HAZARD } else { DARK }, Vec3::Z * s);
        }
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(0.075, 1.65, s * 0.07), v3(0.10, 1.1, 0.07), 0.02, STEEL);
        b.rbox(v3(0.16, 1.14, s * 0.08), v3(0.12, 0.40, 0.06), 0.02, DARK);
    }
    b.finish()
}

/// Frame of a sliding door: posts and lintel, without the lamps that say how it is.
pub fn door_frame() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * (DOOR - 0.13), DOOR_H * 0.5, 0.0), v3(0.28, DOOR_H, 0.52), 0.05, mul_rgb(STEEL, 1.1));
        for z in [-1.0f32, 1.0] {
            b.rbox(v3(s * (DOOR - 0.13), 1.25, z * 0.28), v3(0.18, 0.42, 0.08), 0.02, DARK);
        }
    }
    b.rbox(v3(0.0, DOOR_H - 0.16, 0.0), v3(DOOR * 2.0, 0.32, 0.56), 0.05, mul_rgb(STEEL, 1.1));
    b.finish()
}

/// Panel with a big lever, worked from its front.
pub fn panel() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.rbox(v3(0.0, 0.45, -0.05), v3(1.5, 0.90, 0.55), 0.04, srgb(0.40, 0.42, 0.42));
    let q = Quat::from_rotation_x(0.55);
    b.rbox_rot(v3(0.0, 0.98, 0.04), v3(1.5, 0.07, 0.62), q, 0.02, srgb(0.28, 0.30, 0.31));
    b.rbox(v3(0.0, 1.32, -0.28), v3(1.5, 0.62, 0.10), 0.03, srgb(0.36, 0.38, 0.38));
    for k in 0..9 {
        b.mat(MAT_PAINT);
        b.bx(v3(-0.66 + 0.165 * k as f32, 0.86, 0.235), v3(0.165, 0.07, 0.01), if k % 2 == 0 { HAZARD } else { DARK });
    }
    b.mat(MAT_GLOW);
    b.bx(v3(-0.34, 1.34, -0.225), v3(0.62, 0.40, 0.01), [0.42, 0.20, 0.03]);
    for k in 0..4 {
        b.bx(v3(-0.40 + 0.03 * k as f32, 1.46 - 0.08 * k as f32, -0.218), v3(0.42 - 0.07 * k as f32, 0.022, 0.006), [1.0, 0.62, 0.18]);
    }
    for k in 0..6 {
        b.bx_rot(v3(-0.55 + 0.14 * k as f32, 1.03, 0.08), v3(0.07, 0.02, 0.05), q, [[0.9, 0.15, 0.06], [0.9, 0.6, 0.1], [0.15, 0.8, 0.3]][k % 3]);
    }
    // Lever
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.42, 1.34, -0.20), v3(0.34, 0.46, 0.08), 0.02, DARK);
    b.cyl(v3(0.42, 1.20, -0.14), v3(0.42, 1.48, 0.06), 0.022, 0.022, 8, mul_rgb(STEEL, 2.0));
    b.mat(MAT_MOLDED);
    b.blob(v3(0.42, 1.50, 0.075), Vec3::splat(0.055), 2.0, Quat::IDENTITY, 12, [0.55, 0.03, 0.02]);
    b.finish_grounded()
}

/// Tank for a creature: whole with somebody inside, or burst.
pub fn tank(broken: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    b.cyl(v3(0.0, 0.0, 0.0), v3(0.0, 0.42, 0.0), 1.0, 0.94, 24, srgb(0.40, 0.42, 0.43));
    b.cyl(v3(0.0, 0.42, 0.0), v3(0.0, 0.58, 0.0), 0.86, 0.80, 24, STEEL);
    b.cyl(v3(0.0, 3.0, 0.0), v3(0.0, 3.16, 0.0), 0.80, 0.86, 24, STEEL);
    b.cyl(v3(0.0, 3.16, 0.0), v3(0.0, 3.55, 0.0), 0.94, 0.80, 24, srgb(0.40, 0.42, 0.43));
    b.mat(MAT_GUNMETAL);
    for k in 0..4 {
        let q = Quat::from_rotation_y(k as f32 * PI * 0.5 + PI * 0.25);
        b.cyl(q * v3(0.0, 0.5, 0.80), q * v3(0.0, 3.1, 0.80), 0.045, 0.045, 7, STEEL);
    }
    b.tube(&[v3(0.3, 3.5, 0.0), v3(0.5, 4.2, 0.1), v3(0.4, 5.6, 0.3), v3(0.5, 6.6, 0.3)], 0.09, 0.09, 7, DARK);
    b.rbox(v3(0.0, 0.30, 0.96), v3(0.62, 0.34, 0.14), 0.03, DARK);
    b.mat(MAT_GLOW);
    let lit = if broken { [0.55, 0.05, 0.03] } else { [0.12, 0.60, 0.42] };
    b.bx(v3(0.0, 0.32, 1.035), v3(0.46, 0.16, 0.01), lit);
    if broken {
        // Teeth of glass around the base and something that dripped
        b.mat(MAT_MOLDED);
        for k in 0..18 {
            let q = Quat::from_rotation_y(k as f32 / 18.0 * TAU);
            let h = 0.12 + 0.75 * hash2(k, 5).powi(2);
            let (a, c, d) = (q * v3(-0.13, 0.58, 0.76), q * v3(0.13, 0.58, 0.76), q * v3(0.05, 0.58 + h, 0.77));
            for s in [-1.0f32, 1.0] {
                b.tri(a, c, d, [0.10, 0.17, 0.16], q * Vec3::Z * s);
            }
        }
        b.mat(MAT_RESIN);
        b.blob(v3(0.0, 0.60, 0.1), v3(0.66, 0.12, 0.60), 2.0, Quat::IDENTITY, 14, RESIN);
        for k in 0..5 {
            let q = Quat::from_rotation_y(k as f32 * 0.5 - 1.0);
            b.tube(&[q * v3(0.0, 0.62, 0.6), q * v3(0.0, 0.5, 1.02), q * v3(0.05, 0.02, 1.25 + 0.1 * k as f32)], 0.06, 0.09, 6, RESIN);
        }
        return b.finish_raw();
    }
    // What floats: lit from below, folded on itself
    b.mat(MAT_GLOW);
    b.cyl(v3(0.0, 0.585, 0.0), v3(0.0, 0.60, 0.0), 0.72, 0.72, 24, [0.10, 0.62, 0.40]);
    b.cyl(v3(0.0, 2.985, 0.0), v3(0.0, 2.97, 0.0), 0.60, 0.60, 24, [0.06, 0.34, 0.24]);
    b.mat(MAT_CHITIN);
    let skin: Rgb = [0.075, 0.11, 0.09];
    b.tube(&[v3(0.0, 1.05, -0.05), v3(0.0, 1.45, -0.20), v3(0.0, 1.95, -0.10), v3(0.0, 2.25, 0.10)], 0.17, 0.12, 9, skin);
    b.blob(v3(0.0, 2.36, 0.16), v3(0.13, 0.14, 0.34), 2.0, Quat::from_rotation_x(0.5), 12, skin);
    for s in [-1.0f32, 1.0] {
        b.tube(&[v3(s * 0.14, 1.95, -0.05), v3(s * 0.36, 1.65, 0.14), v3(s * 0.16, 1.45, 0.38)], 0.06, 0.03, 6, skin);
        b.tube(&[v3(s * 0.10, 1.05, 0.0), v3(s * 0.26, 1.28, 0.34), v3(s * 0.18, 0.86, 0.20), v3(s * 0.2, 0.80, 0.36)], 0.08, 0.03, 6, skin);
    }
    b.tube(&[v3(0.0, 1.0, -0.1), v3(0.2, 0.80, -0.36), v3(-0.2, 0.84, -0.42), v3(-0.42, 1.1, 0.0), v3(-0.2, 1.3, 0.42)], 0.07, 0.02, 6, skin);
    // Bubbles, and edges of the glass
    b.mat(MAT_GLOW);
    for k in 0..16 {
        let (h, a) = (hash2(k, 21), k as f32 * 2.4);
        b.blob(v3(a.cos() * 0.55 * h.sqrt(), 0.8 + 2.0 * hash2(k, 33), a.sin() * 0.55 * h.sqrt()), Vec3::splat(0.018 + 0.02 * h), 2.0, Quat::IDENTITY, 5, [0.10, 0.5, 0.36]);
    }
    b.finish_raw()
}

/// Table of stone that was there before the station.
pub fn plinth() -> MeshData {
    let mut b = MeshBuilder::new(MAT_ROCK);
    let stone = srgb(0.30, 0.31, 0.33);
    b.cyl(v3(0.0, 0.0, 0.0), v3(0.0, 0.16, 0.0), 1.15, 1.05, 8, stone);
    b.cyl(v3(0.0, 0.16, 0.0), v3(0.0, 0.86, 0.0), 0.62, 0.46, 8, mul_rgb(stone, 0.8));
    b.cyl(v3(0.0, 0.86, 0.0), v3(0.0, 0.98, 0.0), 0.66, 0.72, 8, stone);
    b.mat(MAT_GLOW);
    for k in 0..8 {
        let q = Quat::from_rotation_y((k as f32 + 0.5) / 8.0 * TAU);
        b.bx_rot(q * v3(0.0, 0.51, 0.51), v3(0.05, 0.42, 0.02), q * Quat::from_rotation_x(-0.22), [0.06, 0.32, 0.50]);
    }
    b.mat(MAT_CHITIN);
    for k in 0..5 {
        let q = Quat::from_rotation_y(k as f32 / 5.0 * TAU);
        b.tube(&[q * v3(0.0, 0.0, 1.2), q * v3(0.1, 0.55, 0.95), q * v3(0.05, 1.05, 0.72), q * v3(0.0, 1.42, 0.42)], 0.10, 0.02, 6, mul_rgb(RESIN, 1.6));
    }
    b.finish_raw()
}

/// The thing itself: a shell with light in its cracks. Its pivot is in the middle.
pub fn core() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GLOW);
    b.blob(Vec3::ZERO, Vec3::splat(0.17), 2.0, Quat::IDENTITY, 16, [0.25, 0.80, 1.0]);
    b.mat(MAT_CHITIN);
    for k in 0..7 {
        let q = Quat::from_rotation_y(k as f32 / 7.0 * TAU);
        let path: Vec<(Vec3, f32, Rgb)> = (0..=10).map(|i| { let a = (i as f32 / 10.0 - 0.5) * 2.7; let o = 0.35 * a; (q * Quat::from_rotation_y(o) * v3(0.0, a.sin() * 0.26, a.cos() * 0.20), 0.045 * (1.1 - (a / 1.6).powi(2) * 0.8), mul_rgb(RESIN, 1.4)) }).collect();
        b.tube_c(&path, 6, true);
    }
    b.finish_raw()
}
