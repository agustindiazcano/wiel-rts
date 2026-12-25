//! Detailed bodies, without wheels, of the older vehicles: sedan, taxi, police car, bus, ambulance
//! and fire engine. They keep the size, the lamps and the colors of the models of `city.rs`, which
//! TOASTER and the distance still draw. The front is +Z and the ground y = 0.

use glam::{Quat, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::chassis::{axle, Axle, Shell};
use crate::game::ids::MeshId;
use super::lettering::text;

pub(super) const GLASS: Rgb = [0.030, 0.042, 0.055];
pub(super) const TRIM: Rgb = [0.055, 0.055, 0.058];
pub(super) const SEAL: Rgb = [0.012; 3];
const STEEL: Rgb = [0.42, 0.43, 0.45];
pub(super) const LAMP: Rgb = [1.0, 0.95, 0.80];
pub(super) const TAIL: Rgb = [1.0, 0.04, 0.02];

/// Upper body with windows. The heights go from 0 at its base to 1 at the edge of the roof.
pub(super) struct Top {
    /// Height of the base and of the edge of the roof.
    pub(super) y: [f32; 2],
    /// Rear and front, at the base and at the roof.
    pub(super) rear: [f32; 2],
    pub(super) front: [f32; 2],
    pub(super) half: [f32; 2],
    /// How far the windshield bows out, and the rise of the roof.
    pub(super) bow: f32,
    pub(super) dome: f32,
    pub(super) corner: f32,
}

fn mix(a: [f32; 2], t: f32) -> f32 {
    a[0] + (a[1] - a[0]) * t
}

impl Top {
    fn half(&self, h: f32) -> f32 {
        mix(self.half, h) + (h * std::f32::consts::PI).sin() * 0.022
    }

    /// Point of the front (`s` = 1) or of the back (-1) at `x`, from -1 to 1 across the flat part.
    pub(super) fn end(&self, s: f32, x: f32, h: f32) -> Vec3 {
        let z = if s > 0.0 { mix(self.front, h) } else { mix(self.rear, h) };
        let bow = if s > 0.0 { self.bow } else { self.bow * 0.6 };
        v3(x * (self.half(h) - self.corner), mix(self.y, h), z + s * bow * (1.0 - x * x))
    }

    /// Point of the side `s`; `u` goes from 0 at the back to 1 at the front.
    pub(super) fn side(&self, s: f32, u: f32, h: f32) -> Vec3 {
        v3(s * self.half(h), mix(self.y, h), mix([mix(self.rear, h) + self.corner, mix(self.front, h) - self.corner], u))
    }

    /// Outline at a height, clockwise from the left of the front.
    fn outline(&self, h: f32) -> Vec<Vec3> {
        let c = self.corner * 0.30;
        let round = |s: f32, e: f32| {
            let (a, b) = (self.end(e, s, h), self.side(s, if e > 0.0 { 1.0 } else { 0.0 }, h));
            v3(b.x - s * c, a.y, a.z - e * c)
        };
        let mut out: Vec<Vec3> = [-1.0, -0.5, 0.0, 0.5, 1.0].map(|x| self.end(1.0, x, h)).to_vec();
        out.push(round(1.0, 1.0));
        out.extend([1.0, 0.5, 0.0].map(|u| self.side(1.0, u, h)));
        out.push(round(1.0, -1.0));
        out.extend([1.0, 0.5, 0.0, -0.5, -1.0].map(|x| self.end(-1.0, x, h)));
        out.push(round(-1.0, -1.0));
        out.extend([0.0, 0.5, 1.0].map(|u| self.side(-1.0, u, h)));
        out.push(round(-1.0, 1.0));
        out
    }

    pub(super) fn build(&self, b: &mut MeshBuilder, paint: Rgb, roof: Rgb) {
        let walls: Vec<Vec<Vec3>> = [0.0, 0.5, 1.0].map(|h| self.outline(h)).to_vec();
        b.skin(&walls, true, false, paint);
        let edge = self.outline(1.0);
        let mid = v3(0.0, self.y[1], (self.rear[1] + self.front[1]) * 0.5);
        let ring = |k: f32, up: f32| -> Vec<Vec3> { edge.iter().map(|p| (mid + (*p - mid) * k).with_y(self.y[1] + self.dome * up)).collect() };
        b.skin(&[edge.clone(), ring(0.965, 0.42), ring(0.86, 0.78), ring(0.5, 0.97), ring(0.02, 1.0)], true, false, roof);
    }

    /// Window of a side with its seal.
    pub(super) fn side_window(&self, b: &mut MeshBuilder, s: f32, u: [f32; 2], h: [f32; 2], glass: Rgb) {
        let long = self.side(s, 1.0, 0.5).z - self.side(s, 0.0, 0.5).z;
        let (e, k) = (0.018 / long, 0.018 / (self.y[1] - self.y[0]));
        let out = v3(s, 0.0, 0.0);
        sheet(b, [2, 3], SEAL, out, |x, y| self.side(s, mix([u[0] - e, u[1] + e], x), mix([h[0] - k, h[1] + k], y)) + out * 0.006);
        sheet(b, [2, 3], glass, out, |x, y| self.side(s, mix(u, x), mix(h, y)) + out * 0.010);
    }

    /// Windshield (`s` = 1) or rear window (-1).
    pub(super) fn end_window(&self, b: &mut MeshBuilder, s: f32, x: f32, h: [f32; 2], glass: Rgb) {
        let up = v3(0.0, 0.3, s).normalize();
        sheet(b, [6, 2], SEAL, up, |u, v| self.end(s, mix([-x - 0.02, x + 0.02], u), mix([h[0] - 0.03, h[1] + 0.03], v)) + up * 0.006);
        sheet(b, [6, 2], glass, up, |u, v| self.end(s, mix([-x, x], u), mix(h, v)) + up * 0.011);
    }
}

/// Grid of quads over a surface.
pub(super) fn sheet(b: &mut MeshBuilder, n: [usize; 2], col: Rgb, out: Vec3, at: impl Fn(f32, f32) -> Vec3) {
    let p = |i: usize, k: usize| at(i as f32 / n[0] as f32, k as f32 / n[1] as f32);
    for i in 0..n[0] {
        for k in 0..n[1] {
            b.quad([p(i, k), p(i + 1, k), p(i + 1, k + 1), p(i, k + 1)], col, out);
        }
    }
}

/// Thin panel on a side: middle and size along Z and Y.
pub(super) fn decal(b: &mut MeshBuilder, x: f32, z: f32, y: f32, long: f32, tall: f32, col: Rgb) {
    let (l, h) = (long * 0.5, tall * 0.5);
    b.quad([v3(x, y - h, z - l), v3(x, y - h, z + l), v3(x, y + h, z + l), v3(x, y + h, z - l)], col, v3(x, 0.0, 0.0));
}

/// Raised lips around the wheel arches.
pub(super) fn lips(b: &mut MeshBuilder, shell: &Shell, col: Rgb) {
    for a in shell.arches {
        let from = ((shell.sill - a.y) / a.z).asin();
        for s in [-1.0f32, 1.0] {
            let at = |k: usize, r: f32| {
                let t = from + (std::f32::consts::PI - 2.0 * from) * k as f32 / 14.0;
                let z = a.x + t.cos() * (a.z + r);
                v3(s * (shell.at(z).0 + 0.012), a.y + t.sin() * (a.z + r), z)
            };
            for k in 0..14 {
                b.quad([at(k, -0.004), at(k + 1, -0.004), at(k + 1, 0.045), at(k, 0.045)], col, v3(s, 0.0, 0.0));
                let inner = |p: Vec3| p - Vec3::X * s * 0.05;
                b.quad([at(k, -0.004), at(k + 1, -0.004), inner(at(k + 1, -0.004)), inner(at(k, -0.004))], col, v3(0.0, a.y, a.x) - at(k, 0.0).with_x(0.0));
                b.quad([at(k, 0.045), at(k + 1, 0.045), inner(at(k + 1, 0.045)), inner(at(k, 0.045))], col, at(k, 0.0).with_x(0.0) - v3(0.0, a.y, a.x));
            }
        }
    }
}

/// Vertical shut line on both sides.
pub(super) fn gap(b: &mut MeshBuilder, shell: &Shell, z: f32, y: [f32; 2]) {
    for s in [-1.0f32, 1.0] {
        decal(b, s * (shell.at(z).0 + 0.003), z, (y[0] + y[1]) * 0.5, 0.012, y[1] - y[0], SEAL);
    }
}

/// Lamp with its housing: `out` is where it looks along Z.
pub(super) fn lamp(b: &mut MeshBuilder, c: Vec3, size: Vec3, out: f32, col: Rgb) {
    b.mat(MAT_PLAIN);
    b.rbox(c - Vec3::Z * out * 0.012, size + v3(0.05, 0.05, 0.02), 0.012, TRIM);
    b.mat(MAT_GLOW);
    b.rbox(c, size, 0.012, col);
    b.mat(MAT_PAINT);
}

pub(super) fn mirror(b: &mut MeshBuilder, from: Vec3, to: Vec3, size: Vec3, col: Rgb) {
    b.mat(MAT_PLAIN);
    b.cyl(from, to, 0.016, 0.016, 6, TRIM);
    b.rbox(to, size, 0.025, col);
    b.bx(to - Vec3::Z * (size.z * 0.5 + 0.002), v3(size.x * 0.82, size.y * 0.82, 0.004), [0.30, 0.33, 0.36]);
    b.mat(MAT_PAINT);
}

/// Pair of wipers on a windshield.
pub(super) fn wipers(b: &mut MeshBuilder, top: &Top) {
    b.mat(MAT_PLAIN);
    let out = v3(0.0, 0.012, 0.018);
    for x in [-0.62f32, 0.10] {
        let (p, q) = (top.end(1.0, x, 0.06) + out, top.end(1.0, x + 0.42, 0.30) + out);
        b.cyl(p, q, 0.010, 0.006, 5, SEAL);
        b.cyl(q - v3(0.16, 0.05, -0.012), q + v3(0.16, 0.05, -0.012), 0.007, 0.007, 4, SEAL);
    }
    b.mat(MAT_PAINT);
}

#[derive(Copy, Clone, PartialEq)]
pub enum Livery {
    Civilian,
    Taxi,
    Police,
}

pub fn sedan(livery: Livery) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let police = livery == Livery::Police;
    let (paint, white) = (if police { [0.03, 0.03, 0.035] } else { [0.85; 3] }, [0.82; 3]);
    let chrome = [0.45, 0.45, 0.46];
    let shell = Shell {
        stations: &[(-2.27, 0.76, 0.80), (-2.22, 0.84, 0.90), (-2.00, 0.89, 0.945), (-1.20, 0.91, 0.955), (0.0, 0.915, 0.945), (1.00, 0.91, 0.925), (1.75, 0.885, 0.865), (2.12, 0.84, 0.79), (2.27, 0.74, 0.69)],
        sill: 0.31,
        round: 0.075,
        arches: &[v3(-1.42, 0.37, 0.425), v3(1.42, 0.37, 0.425)],
        deep: 0.33,
        paint,
    };
    shell.build(&mut b);
    lips(&mut b, &shell, mul_rgb(paint, 0.92));
    let top = Top { y: [0.925, 1.365], rear: [-1.62, -1.02], front: [1.02, 0.22], half: [0.83, 0.655], bow: 0.10, dome: 0.055, corner: 0.09 };
    top.build(&mut b, if police { white } else { paint }, if police { white } else { paint });
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        top.side_window(&mut b, s, [0.115, 0.215], [0.12, 0.84], GLASS);
        top.side_window(&mut b, s, [0.235, 0.535], [0.12, 0.90], GLASS);
        top.side_window(&mut b, s, [0.570, 0.935], [0.12, 0.90], GLASS);
    }
    top.end_window(&mut b, 1.0, 0.93, [0.10, 0.90], GLASS);
    top.end_window(&mut b, -1.0, 0.88, [0.14, 0.88], GLASS);
    // Doors, hood and trunk
    for z in [-0.92, 0.02, 0.98] {
        gap(&mut b, &shell, z, [0.38, 0.87]);
    }
    for (z, y, w) in [(1.12f32, 0.938f32, 1.52f32), (-1.70, 0.968, 1.56)] {
        b.bx(v3(0.0, y - 0.004, z), v3(w, 0.010, 0.012), SEAL);
    }
    for s in [-1.0f32, 1.0] {
        // Two creases of the hood, handles, sill and side trim
        b.mat(MAT_PAINT);
        for k in 0..4 {
            let (z0, z1) = (1.16 + k as f32 * 0.24, 1.40 + k as f32 * 0.24);
            let p = |z: f32| v3(s * (0.50 - (z - 1.16) * 0.10), shell.at(z).1 + 0.011, z);
            b.cyl(p(z0), p(z1), 0.012, 0.012, 5, paint);
        }
        b.mat(MAT_GUNMETAL);
        for z in [-0.68f32, 0.27] {
            decal(&mut b, s * (shell.at(z).0 + 0.004), z, 0.815, 0.17, 0.055, [0.03; 3]);
            b.rbox(v3(s * (shell.at(z).0 + 0.016), 0.822, z), v3(0.018, 0.024, 0.15), 0.006, chrome);
        }
        b.mat(MAT_PLAIN);
        b.rbox(v3(s * 0.905, 0.335, 0.0), v3(0.05, 0.08, 1.92), 0.02, TRIM);
        b.rbox(v3(s * 0.918, 0.60, 0.02), v3(0.018, 0.045, 1.86), 0.008, TRIM);
        mirror(&mut b, v3(s * 0.80, 0.955, 0.80), v3(s * 0.955, 1.01, 0.78), v3(0.18, 0.12, 0.09), if police { white } else { paint });
        // Lamps
        lamp(&mut b, v3(s * 0.60, 0.655, 2.255), v3(0.30, 0.115, 0.04), 1.0, LAMP);
        lamp(&mut b, v3(s * 0.64, 0.75, -2.285), v3(0.30, 0.10, 0.04), -1.0, TAIL);
        b.mat(MAT_PLAIN);
        b.rbox(v3(s * 0.795, 0.655, 2.17), v3(0.09, 0.10, 0.12), 0.015, [0.50, 0.20, 0.02]);
        b.cyl(v3(s * 0.62, 0.36, 2.29), v3(s * 0.62, 0.36, 2.325), 0.048, 0.044, 10, [0.55, 0.55, 0.50]);
    }
    // Fuel cap on the left, at the back
    decal(&mut b, shell.at(-1.98).0 + 0.004, -1.98, 0.80, 0.15, 0.13, SEAL);
    b.mat(MAT_PAINT);
    decal(&mut b, shell.at(-1.98).0 + 0.006, -1.98, 0.80, 0.135, 0.115, paint);
    // Bumpers, grille and plates
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(0.0, 0.415, s * 2.25), v3(1.60, 0.19, 0.11), 0.035, TRIM);
        for x in [-1.0f32, 1.0] {
            b.rbox_rot(v3(x * 0.845, 0.415, s * 2.165), v3(0.10, 0.185, 0.24), Quat::from_rotation_y(-x * s * 0.42), 0.035, TRIM);
        }
        b.rbox(v3(0.0, if s > 0.0 { 0.42 } else { 0.60 }, s * if s > 0.0 { 2.312 } else { 2.272 }), v3(0.42, 0.13, 0.016), 0.006, [0.55, 0.55, 0.50]);
    }
    b.rbox(v3(0.0, 0.655, 2.252), v3(0.78, 0.13, 0.04), 0.012, SEAL);
    b.mat(MAT_GUNMETAL);
    for k in 0..4 {
        b.bx(v3(0.0, 0.612 + k as f32 * 0.029, 2.277), v3(0.76, 0.010, 0.012), chrome);
    }
    b.cyl(v3(0.0, 0.725, 2.262), v3(0.0, 0.725, 2.288), 0.035, 0.032, 12, chrome);
    b.cyl(v3(-0.52, 0.30, -2.05), v3(-0.52, 0.30, -2.33), 0.030, 0.030, 10, [0.20, 0.19, 0.18]);
    wipers(&mut b, &top);
    match livery {
        Livery::Taxi => {
            b.mat(MAT_PLAIN);
            b.rbox(v3(0.0, 1.45, -0.2), v3(0.90, 0.07, 0.28), 0.02, TRIM);
            b.mat(MAT_GLOW);
            b.rbox(v3(0.0, 1.595, -0.2), v3(0.80, 0.22, 0.22), 0.035, [1.0, 0.85, 0.40]);
            b.mat(MAT_PLAIN);
            for s in [-1.0f32, 1.0] {
                text(&mut b, "TAXI", v3(0.0, 1.525, -0.2 + s * 0.114), v3(s, 0.0, 0.0), Vec3::Y, 0.14, SEAL);
                for k in 0..30 {
                    let z = -0.90 + k as f32 * 0.0633;
                    let y = 0.725 + if k % 2 == 0 { 0.016 } else { -0.016 };
                    decal(&mut b, s * (shell.at(z).0 + 0.007), z, y, 0.0633, 0.032, SEAL);
                }
            }
        }
        Livery::Police => {
            b.mat(MAT_PAINT);
            for s in [-1.0f32, 1.0] {
                for (z, long) in [(-0.45f32, 0.90f32), (0.50, 0.92)] {
                    decal(&mut b, s * 0.9185, z, 0.70, long, 0.18, white);
                }
                text(&mut b, "POLICE", v3(s * 0.924, 0.635, 0.50), v3(0.0, 0.0, -s), Vec3::Y, 0.125, [0.03, 0.05, 0.16]);
            }
            b.mat(MAT_PLAIN);
            b.rbox(v3(0.0, 1.455, -0.15), v3(1.30, 0.09, 0.32), 0.03, TRIM);
            for s in [-1.0f32, 1.0] {
                b.rbox(v3(s * 0.32, 0.50, 2.39), v3(0.06, 0.44, 0.10), 0.02, TRIM);
            }
            for y in [0.36f32, 0.60] {
                b.cyl(v3(-0.70, y, 2.41), v3(0.70, y, 2.41), 0.028, 0.028, 8, TRIM);
            }
            b.cyl(v3(0.45, 0.96, -1.9), v3(0.45, 1.44, -2.0), 0.008, 0.004, 5, SEAL);
        }
        Livery::Civilian => {
            b.mat(MAT_PLAIN);
            b.cyl(v3(-0.62, 0.93, 1.05), v3(-0.60, 1.40, 0.90), 0.006, 0.004, 4, SEAL);
        }
    }
    b.finish_grounded()
}

pub fn bus() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let paint = [0.85; 3];
    let shell = Shell {
        stations: &[(-6.24, 1.34, 1.70), (-6.14, 1.47, 1.70), (0.0, 1.50, 1.70), (6.06, 1.48, 1.70), (6.24, 1.30, 1.70)],
        sill: 0.34,
        round: 0.02,
        arches: &[v3(-3.9, 0.54, 0.64), v3(3.9, 0.54, 0.64)],
        deep: 0.46,
        paint,
    };
    shell.build(&mut b);
    lips(&mut b, &shell, TRIM);
    let top = Top { y: [1.68, 3.36], rear: [-6.22, -6.14], front: [6.22, 6.10], half: [1.485, 1.43], bow: 0.05, dome: 0.12, corner: 0.16 };
    top.build(&mut b, paint, paint);
    let u = |z: f32| (z + 6.02) / 11.98;
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        for k in 0..7 {
            let z = -5.85 + k as f32 * 1.714;
            if s < 0.0 && matches!(k, 3 | 6) {
                continue;
            }
            // The same windows are lit as in the simple model
            let lit = hash2(k, s as i32) < 0.55;
            b.mat(if lit { MAT_GLOW } else { MAT_PLAIN });
            top.side_window(&mut b, s, [u(z), u(z + 1.46)], [0.10, 0.70], if lit { [0.55, 0.52, 0.40] } else { GLASS });
            b.mat(MAT_PLAIN);
            // Bar of the sliding pane, and the heads of who travels
            let bar = |z: f32, h: f32| top.side(s, u(z), h) + v3(s * 0.016, 0.0, 0.0);
            b.cyl(bar(z, 0.52), bar(z + 1.46, 0.52), 0.012, 0.012, 4, TRIM);
            b.cyl(bar(z + 0.73, 0.52), bar(z + 0.73, 0.70), 0.012, 0.012, 4, TRIM);
            if lit {
                for (j, x) in [0.38f32, 1.08].into_iter().enumerate() {
                    if hash2(k * 7 + j as i32, 3 + s as i32) < 0.6 {
                        let c = bar(z + x, 0.22);
                        for (y, w, h) in [(-0.05f32, 0.21f32, 0.22f32), (0.25, 0.095, 0.13)] {
                            let at = |k: usize| {
                                let a = k as f32 * std::f32::consts::FRAC_PI_4;
                                v3(c.x, (c.y + y + a.sin() * h).max(top.y[0] + 0.18), c.z + a.cos() * w)
                            };
                            for k in 0..8 {
                                b.tri(c + Vec3::Y * y, at(k), at(k + 1), [0.035, 0.03, 0.03], v3(s, 0.0, 0.0));
                            }
                        }
                    }
                }
            }
        }
        // Panels, skirt and stripe
        for k in 0..7 {
            let z = -5.2 + k as f32 * 1.714;
            if (z.abs() - 3.9).abs() > 0.75 {
                gap(&mut b, &shell, z, [0.40, 1.60]);
            }
        }
        for (z, long) in [(-5.35f32, 1.40f32), (0.0, 6.30), (5.30, 1.30)] {
            b.rbox(v3(s * 1.49, 0.42, z), v3(0.05, 0.16, long), 0.02, TRIM);
        }
        decal(&mut b, s * 1.508, 0.0, 1.38, 11.0, 0.035, TRIM);
        text(&mut b, "CITY TRANSIT", v3(s * 1.512, 1.08, if s > 0.0 { 0.2 } else { -1.6 }), v3(0.0, 0.0, -s), Vec3::Y, 0.20, SEAL);
        lamp(&mut b, v3(s * 1.05, 0.85, 6.25), v3(0.42, 0.20, 0.04), 1.0, LAMP);
        lamp(&mut b, v3(s * 1.17, 1.05, -6.25), v3(0.22, 0.42, 0.04), -1.0, TAIL);
        for z in [6.20f32, -6.20] {
            lamp(&mut b, v3(s * 1.10, 3.32, z), v3(0.12, 0.05, 0.05), z.signum(), [0.9, 0.35, 0.05]);
        }
        mirror(&mut b, v3(s * 1.36, 2.95, 6.12), v3(s * 1.52, 2.50, 6.34), v3(0.20, 0.42, 0.09), TRIM);
    }
    // Two doors on the right: folding leaves with glass from top to bottom
    for z in [5.18f32, 0.02] {
        b.mat(MAT_PLAIN);
        let x = |y: f32| if y < 1.70 { -shell.at(z).0 - 0.012 } else { top.side(-1.0, 0.5, (y - 1.68) / 1.68).x - 0.014 };
        let leaf = |b: &mut MeshBuilder, z0: f32, z1: f32, y0: f32, y1: f32, off: f32, col: Rgb| {
            sheet(b, [1, 4], col, Vec3::NEG_X, |u, v| {
                let y = mix([y0, y1], v);
                v3(x(y) - off, y, mix([z0, z1], u))
            });
        };
        leaf(&mut b, z - 0.66, z + 0.66, 0.36, 3.02, 0.0, [0.20, 0.20, 0.21]);
        for s in [-1.0f32, 1.0] {
            let c = z + s * 0.32;
            leaf(&mut b, c - 0.25, c + 0.25, 0.50, 1.50, 0.012, GLASS);
            leaf(&mut b, c - 0.25, c + 0.25, 1.74, 2.90, 0.012, GLASS);
        }
        b.mat(MAT_PAINT);
    }
    // Windshield, sign of the line, wipers and bumpers
    b.mat(MAT_PLAIN);
    top.end_window(&mut b, 1.0, 0.94, [0.06, 0.74], GLASS);
    top.end_window(&mut b, -1.0, 0.70, [0.20, 0.72], GLASS);
    b.cyl(top.end(1.0, 0.0, 0.06) + Vec3::Z * 0.016, top.end(1.0, 0.0, 0.74) + Vec3::Z * 0.016, 0.014, 0.014, 4, SEAL);
    b.rbox(v3(0.0, 3.17, 6.17), v3(2.00, 0.34, 0.10), 0.03, SEAL);
    b.mat(MAT_GLOW);
    text(&mut b, "42 DOWNTOWN", v3(0.0, 3.08, 6.232), Vec3::X, Vec3::Y, 0.18, [1.0, 0.55, 0.10]);
    b.mat(MAT_PAINT);
    wipers(&mut b, &top);
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(0.0, 0.47, s * 6.24), v3(2.72, 0.28, 0.14), 0.05, TRIM);
        b.rbox(v3(0.0, 0.82, s * 6.25), v3(0.46, 0.14, 0.02), 0.006, [0.55, 0.55, 0.50]);
    }
    b.rbox(v3(0.0, 1.20, 6.25), v3(1.30, 0.26, 0.03), 0.01, SEAL);
    // Engine grille
    b.rbox(v3(0.0, 1.30, -6.25), v3(1.75, 0.62, 0.03), 0.01, SEAL);
    for k in 0..9 {
        b.bx(v3(0.0, 1.04 + k as f32 * 0.065, -6.272), v3(1.68, 0.022, 0.014), TRIM);
    }
    // Air conditioning and hatches on the roof
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 3.60, -2.0), v3(1.90, 0.32, 3.2), 0.10, mul_rgb(paint, 0.55));
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(0.0, 3.76, -2.0 + s * 0.75), v3(0.0, 3.772, -2.0 + s * 0.75), 0.42, 0.42, 18, SEAL);
        for k in 0..7 {
            b.bx(v3(s * 0.952, 3.60, -3.2 + k as f32 * 0.40), v3(0.012, 0.16, 0.26), SEAL);
        }
    }
    b.rbox(v3(0.0, 3.49, 2.6), v3(0.8, 0.07, 0.8), 0.03, TRIM);
    b.finish_grounded()
}

pub fn ambulance() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (white, red, orange) = ([0.86, 0.86, 0.84], [0.62, 0.03, 0.03], [0.85, 0.30, 0.02]);
    // Cab of a van
    let cab = Shell {
        stations: &[(1.10, 0.96, 1.42), (1.90, 0.985, 1.40), (2.55, 0.96, 1.33), (2.95, 0.91, 1.20), (3.08, 0.80, 1.06)],
        sill: 0.44,
        round: 0.10,
        arches: &[v3(2.25, 0.44, 0.52)],
        deep: 0.36,
        paint: white,
    };
    cab.build(&mut b);
    lips(&mut b, &cab, mul_rgb(white, 0.92));
    let top = Top { y: [1.38, 2.18], rear: [1.10, 1.10], front: [2.62, 1.92], half: [0.93, 0.78], bow: 0.10, dome: 0.05, corner: 0.10 };
    top.build(&mut b, white, white);
    // Box, which goes on over the cab
    let body = Shell {
        stations: &[(-2.95, 1.05, 2.68), (-2.90, 1.10, 2.70), (1.20, 1.10, 2.70), (1.25, 1.05, 2.68)],
        sill: 0.44,
        round: 0.06,
        arches: &[v3(-1.9, 0.44, 0.52)],
        deep: 0.44,
        paint: white,
    };
    body.build(&mut b);
    lips(&mut b, &body, TRIM);
    b.rbox(v3(0.0, 2.46, 1.72), v3(1.96, 0.44, 1.05), 0.10, white);
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        top.side_window(&mut b, s, [0.34, 0.92], [0.10, 0.84], GLASS);
        gap(&mut b, &cab, 1.42, [0.56, 1.30]);
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(s * 0.992, 1.20, 1.56), v3(0.02, 0.03, 0.14), 0.006, STEEL);
        b.mat(MAT_PAINT);
        decal(&mut b, s * 1.104, -0.85, 1.10, 4.10, 0.22, red);
        decal(&mut b, s * 1.104, -0.85, 1.36, 4.10, 0.10, orange);
        b.mat(MAT_PLAIN);
        text(&mut b, "AMBULANCE", v3(s * 1.110, 1.52, -1.55), v3(0.0, 0.0, -s), Vec3::Y, 0.20, red);
        // Cross of the emblem
        for (l, h) in [(0.16f32, 0.55f32), (0.55, 0.16)] {
            decal(&mut b, s * 1.112, -0.55, 2.10, l, h, red);
        }
        // Side door or lockers, with their window and handle
        b.rbox(v3(s * 1.09, 1.42, 0.58), v3(0.04, 1.86, 0.92), 0.01, mul_rgb(white, 0.93));
        b.mat(MAT_PAINT);
        decal(&mut b, s * 1.1135, 0.58, 1.10, 0.92, 0.22, red);
        decal(&mut b, s * 1.1135, 0.58, 1.36, 0.92, 0.10, orange);
        b.mat(MAT_PLAIN);
        b.rbox(v3(s * 1.108, 1.95, 0.58), v3(0.02, 0.52, 0.60), 0.006, SEAL);
        decal(&mut b, s * 1.1195, 0.58, 1.95, 0.54, 0.46, GLASS);
        b.mat(MAT_GUNMETAL);
        b.rbox(v3(s * 1.125, 1.50, 0.22), v3(0.03, 0.16, 0.05), 0.01, STEEL);
        for (z, y, l, h) in [(-0.72f32, 0.74f32, 1.10f32, 0.42f32), (-2.68, 0.74, 0.40, 0.42)] {
            b.rbox(v3(s * 1.10, y, z), v3(0.02, h, l), 0.006, mul_rgb(STEEL, 1.4));
            b.rbox(v3(s * 1.115, y, z + l * 0.36), v3(0.02, 0.09, 0.05), 0.006, TRIM);
        }
        // Lamps of the box, off
        b.mat(MAT_PLAIN);
        for z in [-2.6f32, 1.0] {
            b.rbox(v3(s * 1.105, 2.52, z), v3(0.03, 0.14, 0.24), 0.01, [0.36, 0.02, 0.02]);
        }
        b.rbox(v3(s * 1.105, 2.52, -0.8), v3(0.03, 0.14, 0.24), 0.01, [0.55, 0.55, 0.50]);
        lamp(&mut b, v3(s * 0.68, 0.88, 3.055), v3(0.30, 0.17, 0.05), 1.0, LAMP);
        lamp(&mut b, v3(s * 0.94, 0.75, -2.965), v3(0.16, 0.28, 0.04), -1.0, TAIL);
        mirror(&mut b, v3(s * 0.90, 1.46, 2.12), v3(s * 1.09, 1.60, 2.16), v3(0.16, 0.30, 0.08), TRIM);
        // Rear doors
        b.rbox(v3(s * 0.45, 1.55, -2.955), v3(0.86, 1.98, 0.03), 0.008, mul_rgb(white, 0.90));
        b.mat(MAT_PLAIN);
        b.rbox(v3(s * 0.45, 2.02, -2.972), v3(0.56, 0.56, 0.02), 0.006, SEAL);
        b.bx(v3(s * 0.45, 2.02, -2.985), v3(0.50, 0.50, 0.006), GLASS);
        b.mat(MAT_PAINT);
        for k in 0..4 {
            let y = 0.68 + k as f32 * 0.21;
            let c = if k % 2 == 0 { red } else { orange };
            b.quad([v3(s * 0.04, y + 0.16, -2.9725), v3(s * 0.86, y - 0.06, -2.9725), v3(s * 0.86, y + 0.08, -2.9725), v3(s * 0.04, y + 0.30, -2.9725)], c, Vec3::NEG_Z);
        }
        b.mat(MAT_GUNMETAL);
        b.cyl(v3(s * 0.09, 1.30, -3.0), v3(s * 0.09, 1.70, -3.0), 0.014, 0.014, 6, STEEL);
    }
    b.mat(MAT_PLAIN);
    top.end_window(&mut b, 1.0, 0.93, [0.10, 0.88], GLASS);
    text(&mut b, "AMBULANCE", v3(0.0, 2.36, 2.252), Vec3::X, Vec3::Y, 0.19, red);
    b.mat(MAT_PAINT);
    wipers(&mut b, &top);
    // Front: grille, bumper and plate; step at the back
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.88, 3.075), v3(0.90, 0.24, 0.04), 0.012, SEAL);
    b.mat(MAT_GUNMETAL);
    for k in 0..5 {
        b.bx(v3(0.0, 0.79 + k as f32 * 0.045, 3.10), v3(0.88, 0.014, 0.012), STEEL);
    }
    b.rbox(v3(0.0, 0.55, 3.06), v3(1.86, 0.22, 0.14), 0.04, STEEL);
    b.rbox(v3(0.0, 0.46, -2.98), v3(1.90, 0.08, 0.16), 0.02, STEEL);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 0.55, 3.135), v3(0.40, 0.12, 0.012), 0.004, [0.55, 0.55, 0.50]);
    b.rbox(v3(0.0, 2.72, 2.0), v3(1.60, 0.10, 0.30), 0.03, TRIM);
    // On the roof: fan and lamps at the back
    b.rbox(v3(0.35, 2.74, -1.6), v3(0.46, 0.08, 0.46), 0.03, TRIM);
    b.finish_grounded()
}

pub const SWAT_AXLES: [Axle; 2] = [axle(MeshId::WheelRough, 0.93, 2.15, 0.50, true), axle(MeshId::WheelRough, 0.93, -1.85, 0.50, false)];
/// Middle of the light bar of the armored truck.
pub const SWAT_BAR: Vec3 = Vec3::new(0.0, 2.80, 1.05);
/// Hinge of the left rear door, on the ground side of its middle, and the size of a door.
pub const SWAT_HINGE: Vec3 = Vec3::new(0.86, 1.62, -3.05);
pub const SWAT_DOOR: Vec3 = Vec3::new(0.85, 1.86, 0.06);

/// Armored truck of the S.W.A.T. team, with its wheels if it is `whole`. The rear doors are drawn apart, to open.
pub fn swat(whole: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (black, white, plate) = ([0.022, 0.025, 0.032], [0.80, 0.81, 0.82], [0.040, 0.044, 0.054]);
    let arches = |z: f32| [v3(z, 0.52, 0.60)];
    let (front, rear) = (arches(2.15), arches(-1.85));
    let hood = Shell { stations: &[(1.20, 1.04, 1.62), (2.00, 1.04, 1.56), (2.90, 1.00, 1.46), (3.20, 0.94, 1.34)], sill: 0.56, round: 0.07, arches: &front, deep: 0.34, paint: black };
    hood.build(&mut b);
    lips(&mut b, &hood, TRIM);
    let top = Top { y: [1.58, 2.56], rear: [1.10, 1.10], front: [2.10, 1.62], half: [1.01, 0.90], bow: 0.03, dome: 0.03, corner: 0.06 };
    top.build(&mut b, black, black);
    let body = Shell { stations: &[(-3.00, 1.05, 2.66), (-2.96, 1.09, 2.68), (1.18, 1.09, 2.68), (1.22, 1.05, 2.66)], sill: 0.56, round: 0.10, arches: &rear, deep: 0.40, paint: black };
    body.build(&mut b);
    lips(&mut b, &body, TRIM);
    b.mat(MAT_PLAIN);
    top.end_window(&mut b, 1.0, 0.90, [0.14, 0.84], GLASS);
    for s in [-1.0f32, 1.0] {
        top.side_window(&mut b, s, [0.20, 0.90], [0.14, 0.82], GLASS);
        gap(&mut b, &hood, 1.30, [0.66, 1.52]);
        // Names, and small windows with a port under each one
        text(&mut b, "POLICE", v3(s * 1.105, 1.36, -0.90), v3(0.0, 0.0, -s), Vec3::Y, 0.26, white);
        text(&mut b, "SWAT", v3(s * 1.105, 1.74, -0.90), v3(0.0, 0.0, -s), Vec3::Y, 0.30, white);
        for z in [-2.35f32, -0.90, 0.55] {
            b.rbox(v3(s * 1.090, 2.32, z), v3(0.05, 0.30, 0.62), 0.012, SEAL);
            decal(&mut b, s * 1.118, z, 2.32, 0.50, 0.20, GLASS);
        }
        b.mat(MAT_GUNMETAL);
        // Running board, rail to hold on to and bolts of the armor
        b.rbox(v3(s * 1.12, 0.58, 0.15), v3(0.24, 0.05, 2.30), 0.015, plate);
        b.cyl(v3(s * 1.15, 2.05, -2.60), v3(s * 1.15, 2.05, 0.90), 0.020, 0.020, 6, STEEL);
        for z in [-2.60f32, -0.85, 0.90] {
            b.cyl(v3(s * 1.07, 2.05, z), v3(s * 1.15, 2.05, z), 0.016, 0.016, 6, STEEL);
        }
        lamp(&mut b, v3(s * 0.76, 1.08, 3.195), v3(0.24, 0.17, 0.05), 1.0, LAMP);
        lamp(&mut b, v3(s * 0.90, 0.92, -3.015), v3(0.16, 0.24, 0.04), -1.0, TAIL);
        mirror(&mut b, v3(s * 1.0, 1.62, 1.98), v3(s * 1.24, 1.82, 2.02), v3(0.16, 0.30, 0.08), TRIM);
    }
    // Dark inside and the step
    b.bx(v3(0.0, 1.62, -3.012), v3(1.66, 1.84, 0.02), [0.008; 3]);
    b.mat(MAT_GUNMETAL);
    b.rbox(v3(0.0, 0.52, -3.18), v3(1.70, 0.07, 0.38), 0.015, plate);
    // Hatch, light bar and push bar
    b.rbox(v3(0.0, 2.74, -1.10), v3(1.00, 0.10, 1.00), 0.03, plate);
    b.cyl(v3(0.0, 2.72, -1.10), v3(0.0, 2.88, -1.10), 0.42, 0.38, 16, plate);
    b.rbox(SWAT_BAR - Vec3::Y * 0.09, v3(1.40, 0.07, 0.34), 0.02, TRIM);
    b.rbox(v3(0.0, 0.70, 3.26), v3(1.96, 0.26, 0.16), 0.04, plate);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.40, 0.96, 3.40), v3(0.08, 0.74, 0.10), 0.02, plate);
    }
    for y in [0.78f32, 1.02, 1.26] {
        b.rbox(v3(0.0, y, 3.42), v3(1.18, 0.06, 0.06), 0.02, plate);
    }
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 1.10, 3.20), v3(1.04, 0.30, 0.04), 0.012, SEAL);
    text(&mut b, "SWAT", v3(0.0, 1.62, 2.60), Vec3::NEG_X, Vec3::NEG_Z, 0.26, white);
    wipers(&mut b, &top);
    if whole {
        for a in &SWAT_AXLES {
            for s in [-1.0f32, 1.0] {
                super::traffic::wheel(&mut b, s, a.x + 0.14, a.z, a.radius, 0.28, [0.10, 0.10, 0.11]);
            }
        }
    }
    b.finish_grounded()
}

pub fn fire_truck() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let (red, white) = ([0.60, 0.025, 0.02], [0.80, 0.80, 0.78]);
    let cab = Shell {
        stations: &[(2.55, 1.43, 1.72), (4.95, 1.45, 1.72), (5.14, 1.40, 1.70), (5.24, 1.22, 1.68)],
        sill: 0.50,
        round: 0.03,
        arches: &[v3(3.6, 0.58, 0.68)],
        deep: 0.48,
        paint: red,
    };
    cab.build(&mut b);
    lips(&mut b, &cab, STEEL);
    let top = Top { y: [1.70, 2.92], rear: [2.55, 2.55], front: [5.20, 5.02], half: [1.435, 1.36], bow: 0.05, dome: 0.10, corner: 0.14 };
    top.build(&mut b, red, white);
    let body = Shell {
        stations: &[(-5.20, 1.42, 2.60), (-5.14, 1.45, 2.60), (2.34, 1.45, 2.60), (2.40, 1.42, 2.60)],
        sill: 0.50,
        round: 0.05,
        arches: &[v3(-3.7, 0.58, 0.63), v3(-2.4, 0.58, 0.63)],
        deep: 0.52,
        paint: red,
    };
    body.build(&mut b);
    lips(&mut b, &body, STEEL);
    let u = |z: f32| (z - 2.69) / 2.33;
    for s in [-1.0f32, 1.0] {
        // Four doors
        b.mat(MAT_PLAIN);
        top.side_window(&mut b, s, [u(2.82), u(3.62)], [0.14, 0.78], GLASS);
        top.side_window(&mut b, s, [u(4.02), u(4.86)], [0.14, 0.78], GLASS);
        gap(&mut b, &cab, 2.70, [1.0, 1.66]);
        for z in [3.80f32, 4.94] {
            gap(&mut b, &cab, z, [1.32, 1.66]);
        }
        b.mat(MAT_GUNMETAL);
        for z in [2.86f32, 4.02] {
            b.cyl(v3(s * 1.49, 1.55, z), v3(s * 1.49, 2.45, z), 0.016, 0.016, 6, STEEL);
        }
        // White band; the gold line over it
        b.mat(MAT_PAINT);
        for (z, long) in [(-1.40f32, 7.40f32), (3.75, 2.30)] {
            decal(&mut b, s * 1.456, z, 1.36, long, 0.24, white);
            decal(&mut b, s * 1.456, z, 1.50, long, 0.025, [0.62, 0.42, 0.08]);
        }
        b.mat(MAT_PLAIN);
        text(&mut b, "FIRE DEPT", v3(s * 1.462, 1.27, -0.35), v3(0.0, 0.0, -s), Vec3::Y, 0.17, red);
        text(&mut b, "7", v3(s * 1.462, 1.27, 3.1), v3(0.0, 0.0, -s), Vec3::Y, 0.17, red);
        // Roller shutters of the lockers
        for k in 0..4 {
            let z = -4.3 + k as f32 * 1.7;
            b.mat(MAT_PLAIN);
            b.rbox(v3(s * 1.455, 2.03, z), v3(0.03, 0.92, 1.50), 0.01, SEAL);
            b.mat(MAT_GUNMETAL);
            for j in 0..9 {
                // Each slat leans out over the one below
                let (x, y) = (s * 1.471, 1.596 + j as f32 * 0.096);
                b.quad([v3(x, y, z - 0.71), v3(x, y, z + 0.71), v3(s * 1.484, y + 0.088, z + 0.71), v3(s * 1.484, y + 0.088, z - 0.71)], STEEL, v3(s, 0.0, 0.0));
            }
            b.cyl(v3(s * 1.492, 1.64, z - 0.35), v3(s * 1.492, 1.64, z + 0.35), 0.013, 0.013, 6, STEEL);
        }
        // Low lockers between the axles
        for (z, long) in [(-0.80f32, 1.30f32), (0.62, 1.30), (-4.80, 0.52)] {
            b.rbox(v3(s * 1.448, 0.88, z), v3(0.03, 0.62, long), 0.01, mul_rgb(STEEL, 1.1));
            b.rbox(v3(s * 1.468, 0.95, z + long * 0.36), v3(0.02, 0.10, 0.06), 0.006, TRIM);
        }
        // Pump: gauges, valves and hose connections
        b.rbox(v3(s * 1.455, 1.62, 1.90), v3(0.04, 1.74, 0.78), 0.01, mul_rgb(STEEL, 0.8));
        for k in 0..6 {
            let (y, z) = (2.22 - (k / 3) as f32 * 0.24, 1.66 + (k % 3) as f32 * 0.24);
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(s * 1.47, y, z), v3(s * 1.492, y, z), 0.085, 0.085, 10, STEEL);
            b.mat(MAT_PLAIN);
            b.cyl(v3(s * 1.47, y, z), v3(s * 1.496, y, z), 0.068, 0.068, 10, [0.70; 3]);
            b.bx_rot(v3(s * 1.499, y + 0.015, z), v3(0.004, 0.06, 0.010), Quat::from_rotation_x(0.5 * k as f32), red);
        }
        b.mat(MAT_GUNMETAL);
        for (y, z, r) in [(1.05f32, 1.90f32, 0.15f32), (1.52, 1.70, 0.075), (1.52, 2.10, 0.075)] {
            b.cyl(v3(s * 1.46, y, z), v3(s * 1.54, y, z), r, r, 16, STEEL);
            b.cyl(v3(s * 1.54, y, z), v3(s * 1.56, y, z), r * 1.15, r * 1.15, 8, mul_rgb(STEEL, 0.7));
        }
        lamp(&mut b, v3(s * 0.98, 1.05, 5.33), v3(0.42, 0.24, 0.04), 1.0, LAMP);
        lamp(&mut b, v3(s * 1.15, 1.10, -5.21), v3(0.28, 0.42, 0.04), -1.0, TAIL);
        mirror(&mut b, v3(s * 1.40, 2.55, 4.96), v3(s * 1.52, 2.25, 5.20), v3(0.16, 0.44, 0.08), TRIM);
        // Red and yellow stripes at the back
        b.mat(MAT_PAINT);
        for k in 0..6 {
            let y = 0.75 + k as f32 * 0.29;
            let c = if k % 2 == 0 { [0.72, 0.55, 0.05] } else { red };
            b.quad([v3(s * 0.42, y + 0.29, -5.204), v3(s * 0.96, y, -5.204), v3(s * 0.96, y + 0.29, -5.204), v3(s * 0.42, y + 0.58, -5.204)], c, Vec3::NEG_Z);
        }
        // Ladder: two rails, their braces and the rungs
        b.mat(MAT_GUNMETAL);
        for y in [3.06f32, 3.26] {
            b.rbox(v3(s * 0.42, y, -0.4), v3(0.075, 0.05, 9.4), 0.012, STEEL);
        }
        for k in 0..15 {
            let z = -4.9 + k as f32 * 0.6;
            b.cyl(v3(s * 0.42, 3.07, z), v3(s * 0.42, 3.25, z + if k % 2 == 0 { 0.55 } else { 0.05 }), 0.014, 0.014, 4, STEEL);
        }
        // Rail along the top of the body
        b.cyl(v3(s * 1.36, 2.78, -5.0), v3(s * 1.36, 2.78, 2.2), 0.020, 0.020, 6, STEEL);
        for k in 0..6 {
            let z = -5.0 + k as f32 * 1.44;
            b.cyl(v3(s * 1.36, 2.56, z), v3(s * 1.36, 2.78, z), 0.016, 0.016, 5, STEEL);
        }
    }
    b.mat(MAT_GUNMETAL);
    for k in 0..16 {
        let z = -4.9 + k as f32 * 0.6;
        b.cyl(v3(-0.42, 3.10, z), v3(0.42, 3.10, z), 0.020, 0.020, 6, STEEL);
    }
    // Turntable with its two jacks, and hoses folded on the body
    b.mat(MAT_PLAIN);
    b.cyl(v3(0.0, 2.58, -3.4), v3(0.0, 2.76, -3.4), 0.88, 0.80, 24, TRIM);
    b.rbox(v3(0.0, 2.88, -3.6), v3(1.10, 0.30, 0.90), 0.05, TRIM);
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.30, 2.76, -3.1), v3(s * 0.30, 3.04, -1.7), 0.06, 0.045, 8, STEEL);
        for k in 0..6 {
            b.bx(v3(s * 0.98, 2.64, -2.0 + k as f32 * 0.62), v3(0.46, 0.10, 0.56), [0.46, 0.42, 0.30]);
        }
    }
    // Front
    top.end_window(&mut b, 1.0, 0.95, [0.08, 0.80], GLASS);
    b.cyl(top.end(1.0, 0.0, 0.06) + Vec3::Z * 0.016, top.end(1.0, 0.0, 0.80) + Vec3::Z * 0.016, 0.018, 0.018, 4, SEAL);
    wipers(&mut b, &top);
    b.rbox(v3(0.0, 1.05, 5.27), v3(2.62, 0.42, 0.09), 0.03, white);
    b.mat(MAT_PLAIN);
    b.rbox(v3(0.0, 1.05, 5.315), v3(1.30, 0.32, 0.03), 0.01, SEAL);
    text(&mut b, "FIRE", v3(0.0, 1.39, 5.262), Vec3::X, Vec3::Y, 0.22, white);
    b.mat(MAT_GUNMETAL);
    for k in 0..12 {
        b.bx(v3(-0.60 + k as f32 * 0.109, 1.05, 5.334), v3(0.030, 0.30, 0.012), STEEL);
    }
    b.rbox(v3(0.0, 0.62, 5.28), v3(2.86, 0.30, 0.24), 0.05, STEEL);
    // Back step, locker and hose reel
    b.rbox(v3(0.0, 0.56, -5.22), v3(2.80, 0.08, 0.30), 0.02, STEEL);
    b.rbox(v3(0.0, 1.55, -5.21), v3(0.78, 1.60, 0.03), 0.01, STEEL);
    b.mat(MAT_PLAIN);
    for k in 0..5 {
        b.bx(v3(0.0, 0.95 + k as f32 * 0.30, -5.228), v3(0.72, 0.012, 0.006), SEAL);
    }
    b.finish_grounded()
}
