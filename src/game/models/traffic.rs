//! Vehicles of WALL STREET. The front is +Z and the wheels stand on y = 0.

use glam::{Quat, Vec3};

use super::chassis::Shell;
use super::lettering::text;
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

/// Width, height and length.
pub const CAR: Vec3 = Vec3::new(1.95, 1.55, 5.3);
pub const HUMVEE: Vec3 = Vec3::new(2.25, 2.0, 4.8);
pub const CARGO: Vec3 = Vec3::new(2.5, 3.1, 7.9);
#[cfg(test)]
pub const SCHOOL: Vec3 = Vec3::new(2.5, 3.1, 9.8);
/// Middle of the light bar of the police car.
pub const LIGHT_BAR: Vec3 = Vec3::new(0.0, 1.62, -0.35);

const RUBBER: Rgb = [0.020, 0.020, 0.021];
const GLASS: Rgb = [0.030, 0.042, 0.050];
const TRIM: Rgb = [0.055, 0.055, 0.058];

/// Upper body with sloped sides: z of the rear base, rear top, front top and front base.
#[derive(Copy, Clone)]
pub(super) struct Cabin {
    pub(super) z: [f32; 4],
    pub(super) y: [f32; 2],
    /// Half width at the base and at the roof.
    pub(super) half: [f32; 2],
}

/// Point of a quad given as bottom left, bottom right, top right, top left.
fn on(q: &[Vec3; 4], u: f32, v: f32) -> Vec3 {
    q[0].lerp(q[1], u).lerp(q[3].lerp(q[2], u), v)
}

fn inset(b: &mut MeshBuilder, q: &[Vec3; 4], u: [f32; 2], v: [f32; 2], out: Vec3, col: Rgb) {
    let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize();
    let n = if n.dot(out) < 0.0 { -n } else { n } * 0.022;
    b.quad([on(q, u[0], v[0]) + n, on(q, u[1], v[0]) + n, on(q, u[1], v[1]) + n, on(q, u[0], v[1]) + n], col, out);
}

impl Cabin {
    fn side(&self, s: f32) -> [Vec3; 4] {
        let ([a, b, c, d], [y0, y1], [h0, h1]) = (self.z, self.y, self.half);
        [v3(s * h0, y0, a), v3(s * h0, y0, d), v3(s * h1, y1, c), v3(s * h1, y1, b)]
    }

    /// Walls and roof; `glass` is `None` when the windows are gone.
    pub(super) fn build(&self, b: &mut MeshBuilder, paint: Rgb, roof: Rgb, glass: Option<Rgb>, pillars: &[[f32; 2]]) {
        let pane = glass.unwrap_or([0.006; 3]);
        let (l, r) = (self.side(-1.0), self.side(1.0));
        let front = [l[1], r[1], r[2], l[2]];
        let back = [r[0], l[0], l[3], r[3]];
        b.quad(l, paint, v3(-1.0, 0.3, 0.0));
        b.quad(r, paint, v3(1.0, 0.3, 0.0));
        b.quad(front, paint, v3(0.0, 0.5, 1.0));
        b.quad(back, paint, v3(0.0, 0.5, -1.0));
        // Slightly domed roof
        let c = v3(0.0, self.y[1] + 0.045, (self.z[1] + self.z[2]) * 0.5);
        for (p, q) in [(l[3], l[2]), (l[2], r[2]), (r[2], r[3]), (r[3], l[3])] {
            b.tri(p, q, c, roof, Vec3::Y);
        }
        b.mat(MAT_PLAIN);
        for (q, s) in [(&l, -1.0f32), (&r, 1.0)] {
            for &u in pillars {
                inset(b, q, u, [0.10, 0.88], v3(s, 0.3, 0.0), pane);
            }
        }
        inset(b, &front, [0.06, 0.94], [0.08, 0.92], v3(0.0, 0.5, 1.0), pane);
        inset(b, &back, [0.08, 0.92], [0.10, 0.88], v3(0.0, 0.5, -1.0), pane);
        b.mat(MAT_PAINT);
    }
}

/// Wheel with its dark arch, on the side `s`; `x` is the outer face.
pub(super) fn wheel(b: &mut MeshBuilder, s: f32, x: f32, z: f32, r: f32, w: f32, hub: Rgb) {
    let at = |d: f32| v3(s * (x + d), r, z);
    b.mat(MAT_PLAIN);
    b.cyl(at(-w), at(-w * 0.12), r, r, 18, RUBBER);
    b.cyl(at(-w * 0.12), at(0.0), r, r * 0.86, 18, RUBBER);
    b.mat(MAT_PAINT);
    b.cyl(at(-0.02), at(0.012), r * 0.62, r * 0.56, 14, hub);
    b.cyl(at(0.0), at(0.03), r * 0.20, r * 0.16, 8, mul_rgb(hub, 0.5));
    for k in 0..5 {
        let a = k as f32 * 1.2566;
        b.bx(at(0.012) + v3(0.0, a.sin() * r * 0.38, a.cos() * r * 0.38), v3(0.02, r * 0.14, r * 0.14), mul_rgb(hub, 0.35));
    }
}

pub(super) fn arch(b: &mut MeshBuilder, s: f32, x: f32, y: f32, z: f32, r: f32) {
    b.mat(MAT_PLAIN);
    for k in 0..12 {
        let p = |i: usize| {
            let a = -0.35 + i as f32 * (std::f32::consts::PI + 0.7) / 12.0;
            v3(s * x, y + a.sin() * r, z + a.cos() * r)
        };
        b.tri(v3(s * x, y, z), p(k), p(k + 1), [0.008; 3], v3(s, 0.0, 0.0));
    }
    b.mat(MAT_PAINT);
}

#[derive(Copy, Clone, PartialEq)]
pub enum Body {
    /// With the driver's door open.
    Police,
    Patrol,
    Cab,
    Saloon,
    Pickup,
    Burnt,
}

/// Full-size american car of the nineties. Without its wheels it has open arches for the ones that turn.
pub fn car(kind: Body, wheels: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let burnt = kind == Body::Burnt;
    let police = matches!(kind, Body::Police | Body::Patrol);
    let white = srgb(0.86, 0.87, 0.87);
    let paint = match kind {
        Body::Police | Body::Patrol => srgb(0.20, 0.47, 0.80),
        Body::Cab => srgb(0.96, 0.70, 0.10),
        Body::Burnt => srgb(0.25, 0.20, 0.17),
        _ => srgb(0.90, 0.90, 0.90),
    };
    let chrome = if burnt { TRIM } else { [0.36, 0.36, 0.36] };
    let ring = |z: f32, cy: f32, hw: f32, hh: f32| rz(0.0, cy, z, hw, hh, paint).p(5.5);
    let m = b.mark();
    if !wheels {
        let stations = [(-2.62, 0.78, 0.84), (-2.56, 0.88, 0.94), (-2.30, 0.93, 0.985), (-1.40, 0.955, 1.010), (0.0, 0.965, 1.000), (1.15, 0.955, 0.980), (2.15, 0.92, 0.905), (2.52, 0.88, 0.845), (2.62, 0.80, 0.76)];
        Shell { stations: &stations, sill: 0.325, round: 0.09, arches: &[v3(-1.52, 0.36, 0.42), v3(1.62, 0.36, 0.42)], deep: 0.34, paint }.build(&mut b);
    } else {
        b.loft(
            &[
            ring(-2.62, 0.66, 0.78, 0.18),
            ring(-2.56, 0.67, 0.88, 0.27),
            ring(-2.30, 0.67, 0.93, 0.32),
            ring(-1.40, 0.67, 0.955, 0.345),
            ring(0.00, 0.66, 0.965, 0.345),
            ring(1.15, 0.65, 0.955, 0.335),
            ring(2.15, 0.62, 0.92, 0.29),
            ring(2.52, 0.60, 0.88, 0.25),
            ring(2.62, 0.59, 0.80, 0.17),
            ],
            28,
            true,
            true,
        );
    }
    if burnt {
        b.sculpt(m, |p, n| p + n * (fbm3(p * 3.1, 2) - 0.5) * 0.10);
        b.paint(m, |p, _, _| lerp_rgb([0.018, 0.016, 0.015], srgb(0.42, 0.24, 0.15), smooth(0.45, 0.70, fbm3(p * 2.3 + Vec3::splat(9.0), 3))));
    }
    let cabin = match kind {
        Body::Pickup => Cabin { z: [-0.42, -0.28, 0.50, 1.22], y: [0.97, 1.55], half: [0.88, 0.70] },
        _ => Cabin { z: [-1.95, -1.15, 0.42, 1.28], y: [0.96, 1.46], half: [0.89, 0.67] },
    };
    let roof = if police { white } else { paint };
    let upper = if police { white } else { paint };
    let pillars: &[[f32; 2]] = if kind == Body::Pickup { &[[0.10, 0.86]] } else { &[[0.10, 0.46], [0.50, 0.88]] };
    cabin.build(&mut b, upper, roof, (!burnt).then_some(GLASS), pillars);

    // Wheels, or bare rims on the ground
    for s in [-1.0f32, 1.0] {
        for z in if wheels { &[-1.52f32, 1.62][..] } else { &[] } {
            let z = *z;
            arch(&mut b, s, 0.968, 0.36, z, 0.42);
            if burnt {
                b.cyl(v3(s * 0.72, 0.24, z), v3(s * 0.94, 0.24, z), 0.22, 0.22, 12, [0.05, 0.035, 0.028]);
            } else {
                wheel(&mut b, s, 0.975, z, 0.35, 0.24, chrome);
            }
        }
        // Panel lines, handles, rub strip and mirrors
        b.mat(MAT_PLAIN);
        let lines: &[f32] = if kind == Body::Pickup { &[-0.30, 0.98] } else { &[-1.02, 0.02, 1.02] };
        for &z in lines {
            b.bx(v3(s * 0.962, 0.66, z), v3(0.012, 0.52, 0.014), [0.01; 3]);
        }
        if !burnt {
            for &z in &lines[..lines.len() - 1] {
                b.bx(v3(s * 0.970, 0.84, z + 0.20), v3(0.03, 0.035, 0.16), chrome);
            }
            b.bx(v3(s * 0.966, 0.50, 0.05), v3(0.03, 0.06, 2.3), TRIM);
            b.mat(MAT_PAINT);
            b.rbox(v3(s * 1.03, 1.06, 0.95), v3(0.20, 0.13, 0.10), 0.03, upper);
        }
        b.mat(MAT_PAINT);
    }
    // Bumpers, grille and lamps
    let bumper = if matches!(kind, Body::Saloon | Body::Pickup) { chrome } else { TRIM };
    b.rbox(v3(0.0, 0.44, 2.62), v3(1.80, 0.20, 0.18), 0.05, bumper);
    b.rbox(v3(0.0, 0.46, -2.62), v3(1.80, 0.20, 0.18), 0.05, bumper);
    b.bx(v3(0.0, 0.66, 2.625), v3(0.86, 0.17, 0.05), [0.02; 3]);
    for k in 0..9 {
        b.bx(v3(-0.38 + k as f32 * 0.095, 0.66, 2.655), v3(0.018, 0.16, 0.012), chrome);
    }
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        let (lamp, tail) = if burnt { ([0.01; 3], [0.01; 3]) } else { ([0.55, 0.55, 0.50], [0.32, 0.015, 0.012]) };
        b.bx(v3(s * 0.62, 0.67, 2.62), v3(0.32, 0.15, 0.05), lamp);
        b.bx(v3(s * 0.83, 0.66, 2.55), v3(0.10, 0.13, 0.14), if burnt { lamp } else { [0.45, 0.18, 0.02] });
        b.bx(v3(s * 0.66, 0.72, -2.61), v3(0.38, 0.15, 0.05), tail);
    }
    b.bx(v3(0.0, 0.66, -2.625), v3(0.34, 0.16, 0.03), [0.45, 0.43, 0.34]);
    if kind != Body::Pickup {
        // Hood, trunk and wipers
        for (z, y) in [(1.30f32, 0.985f32), (-2.0, 1.005)] {
            b.bx(v3(0.0, y, z), v3(1.55, 0.008, 0.014), [0.01; 3]);
        }
    }
    b.mat(MAT_PAINT);

    match kind {
        Body::Police | Body::Patrol => {
            for s in [-1.0f32, 1.0] {
                // White band with the name on it
                b.quad([v3(s * 0.972, 0.60, -1.08), v3(s * 0.972, 0.60, 1.18), v3(s * 0.972, 0.80, 1.18), v3(s * 0.972, 0.80, -1.08)], white, v3(s, 0.0, 0.0));
                text(&mut b, "POLICE", v3(s * 0.985, 0.605, if s > 0.0 { -0.53 } else { 0.0 }), v3(0.0, 0.0, -s), Vec3::Y, 0.19, srgb(0.10, 0.18, 0.45));
            }
            text(&mut b, "3100", v3(0.0, 1.525, -1.02), Vec3::NEG_X, Vec3::Z, 0.30, srgb(0.10, 0.18, 0.45));
            text(&mut b, "3100", v3(0.0, 0.86, -2.60), Vec3::NEG_X, Vec3::Y, 0.10, white);
            // Light bar: the lamps are drawn by the siren
            b.rbox(LIGHT_BAR - Vec3::Y * 0.09, v3(1.24, 0.07, 0.34), 0.02, TRIM);
            // Push bar
            for s in [-1.0f32, 1.0] {
                b.rbox(v3(s * 0.34, 0.60, 2.78), v3(0.07, 0.48, 0.10), 0.02, TRIM);
            }
            for y in [0.48f32, 0.72] {
                b.rbox(v3(0.0, y, 2.80), v3(0.95, 0.06, 0.06), 0.02, TRIM);
            }
            if kind == Body::Patrol {
                return b.finish_grounded();
            }
            // Driver's door left open
            let (hinge, q) = (v3(0.97, 0.0, 1.02), Quat::from_rotation_y(-1.05));
            let put = |p: Vec3| hinge + q * p;
            b.mat(MAT_PLAIN);
            b.quad([v3(0.976, 0.36, 0.04), v3(0.976, 0.36, 1.0), v3(0.976, 0.94, 1.0), v3(0.976, 0.94, 0.04)], [0.010; 3], Vec3::X);
            b.mat(MAT_PAINT);
            b.rbox_rot(put(v3(0.0, 0.66, -0.50)), v3(0.07, 0.62, 0.98), q, 0.02, paint);
            b.bx_rot(put(v3(0.0, 0.70, -0.50)), v3(0.082, 0.20, 0.96), q, white);
            for (c, s) in [(v3(-0.05, 1.18, -0.95), v3(0.03, 0.46, 0.04)), (v3(-0.05, 1.40, -0.62), v3(0.03, 0.04, 0.70)), (v3(-0.02, 1.18, -0.16), v3(0.03, 0.46, 0.04))] {
                b.bx_rot(put(c), s, q, white);
            }
        }
        Body::Cab => {
            b.rbox(v3(0.0, 1.58, -0.30), v3(0.78, 0.17, 0.20), 0.03, [0.62, 0.60, 0.52]);
            for s in [-1.0f32, 1.0] {
                text(&mut b, "TAXI", v3(0.0, 1.525, -0.30 + s * 0.108), v3(s, 0.0, 0.0), Vec3::Y, 0.10, [0.02; 3]);
                text(&mut b, "NYC TAXI", v3(s * 0.985, 0.66, 0.52), v3(0.0, 0.0, -s), Vec3::Y, 0.13, [0.02; 3]);
                for k in 0..22 {
                    let z = -2.0 + k as f32 * 0.17;
                    if k % 2 == 0 {
                        b.quad([v3(s * 0.984, 0.56, z), v3(s * 0.984, 0.56, z + 0.17), v3(s * 0.984, 0.62, z + 0.17), v3(s * 0.984, 0.62, z)], [0.02; 3], v3(s, 0.0, 0.0));
                    }
                }
            }
        }
        Body::Pickup => {
            // Bed: dark floor inside tall walls
            b.mat(MAT_PLAIN);
            b.bx(v3(0.0, 1.00, -1.50), v3(1.62, 0.03, 2.05), [0.03; 3]);
            b.mat(MAT_PAINT);
            for s in [-1.0f32, 1.0] {
                b.rbox(v3(s * 0.87, 1.04, -1.50), v3(0.13, 0.26, 2.16), 0.03, paint);
            }
            b.rbox(v3(0.0, 1.02, -2.54), v3(1.80, 0.28, 0.09), 0.03, paint);
            b.rbox(v3(0.0, 1.06, -0.50), v3(1.70, 0.26, 0.09), 0.03, paint);
            b.mat(MAT_WOOD);
            b.rbox(v3(0.25, 1.22, -1.9), v3(0.75, 0.42, 0.6), 0.02, srgb(0.50, 0.38, 0.24));
            b.mat(MAT_PLAIN);
            b.cyl(v3(-0.4, 1.10, -1.2), v3(-0.4, 1.32, -1.2), 0.34, 0.34, 16, RUBBER);
            b.mat(MAT_PAINT);
        }
        Body::Burnt => {
            // Hood blown open, springs of the seats, ash around
            let q = Quat::from_rotation_x(-0.75);
            b.bx_rot(v3(0.05, 1.40, 1.72), v3(1.50, 0.04, 1.15), q * Quat::from_rotation_z(0.07), [0.035, 0.026, 0.022]);
            b.bx(v3(0.0, 0.92, 1.85), v3(0.85, 0.26, 0.8), [0.03, 0.026, 0.024]);
            b.mat(MAT_PLAIN);
            for k in 0..12 {
                let a = k as f32 * 0.5236;
                let (p, n) = (v3(a.cos() * 1.6, 0.03, a.sin() * 3.0), v3((a + 0.5236).cos() * 1.6, 0.03, (a + 0.5236).sin() * 3.0));
                let k2 = 0.8 + 0.4 * hash2(k, 2);
                b.tri(v3(0.0, 0.035, 0.0), p * v3(k2, 1.0, k2), n * v3(0.8 + 0.4 * hash2((k + 1) % 12, 2), 1.0, 0.8 + 0.4 * hash2((k + 1) % 12, 2)), [0.010; 3], Vec3::Y);
            }
        }
        Body::Saloon => {
            b.mat(MAT_GUNMETAL);
            b.cyl(v3(0.75, 0.98, -2.1), v3(0.80, 1.65, -2.2), 0.012, 0.006, 5, TRIM);
        }
    }
    b.finish_grounded()
}

/// Naked street motorcycle with its tank and fenders in `paint`.
pub fn motorcycle(paint: Rgb, wheels: bool) -> MeshData {
    const R: f32 = 0.32;
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let chrome = [0.40, 0.40, 0.41];
    let axles = [v3(0.0, R, -0.70), v3(0.0, R, 0.72)];
    for c in axles.into_iter().filter(|_| wheels) {
        let round = |r: f32, k: usize| {
            let a = k as f32 / 28.0 * std::f32::consts::TAU;
            c + v3(0.0, a.sin(), a.cos()) * r
        };
        let tire: Vec<Vec3> = (0..=28).map(|k| round(R - 0.055, k)).collect();
        b.tube(&tire, 0.055, 0.055, 10, RUBBER);
        b.mat(MAT_GUNMETAL);
        let rim: Vec<Vec3> = (0..=28).map(|k| round(R - 0.105, k)).collect();
        b.tube(&rim, 0.018, 0.018, 6, chrome);
        b.cyl(c - Vec3::X * 0.07, c + Vec3::X * 0.07, 0.045, 0.045, 12, chrome);
        for k in 0..10 {
            b.cyl(c, round(R - 0.11, k * 3 - k / 5), 0.009, 0.007, 5, chrome);
        }
        b.cyl(c + Vec3::X * 0.055, c + Vec3::X * 0.063, 0.13, 0.13, 20, [0.22, 0.22, 0.23]);
        b.mat(MAT_PLAIN);
    }
    // Fork, frame and swing arm
    b.mat(MAT_GUNMETAL);
    for s in [-1.0f32, 1.0] {
        b.cyl(axles[1] + v3(s * 0.10, 0.0, 0.0), v3(s * 0.10, 0.93, 0.44), 0.022, 0.026, 10, chrome);
        b.cyl(axles[0] + v3(s * 0.09, 0.0, 0.0), v3(s * 0.09, 0.42, -0.12), 0.022, 0.028, 8, TRIM);
        b.cyl(axles[0] + v3(s * 0.11, 0.06, 0.05), v3(s * 0.11, 0.74, -0.44), 0.024, 0.024, 8, chrome);
        b.tube(&[v3(s * 0.05, 0.88, 0.40), v3(s * 0.12, 0.50, 0.28), v3(s * 0.12, 0.27, 0.08), v3(s * 0.12, 0.30, -0.20), v3(s * 0.10, 0.70, -0.30)], 0.020, 0.020, 8, TRIM);
        // Handlebar with its grips, mirrors and foot pegs
        b.tube(&[v3(0.0, 0.96, 0.42), v3(s * 0.16, 1.00, 0.42), v3(s * 0.36, 1.02, 0.34)], 0.013, 0.013, 8, chrome);
        b.cyl(v3(s * 0.27, 1.012, 0.375), v3(s * 0.38, 1.022, 0.332), 0.019, 0.019, 10, RUBBER);
        b.cyl(v3(s * 0.22, 1.01, 0.39), v3(s * 0.30, 1.18, 0.40), 0.006, 0.006, 5, TRIM);
        b.blob(v3(s * 0.31, 1.20, 0.40), v3(0.065, 0.040, 0.014), 3.0, Quat::IDENTITY, 10, TRIM);
        b.cyl(v3(s * 0.10, 0.34, -0.10), v3(s * 0.27, 0.34, -0.10), 0.014, 0.014, 6, RUBBER);
    }
    // Twin engine with cooling fins
    b.rbox(v3(0.0, 0.36, 0.06), v3(0.26, 0.20, 0.34), 0.04, [0.16, 0.16, 0.17]);
    for (z, tilt) in [(0.14f32, 0.35f32), (-0.02, -0.25)] {
        let q = Quat::from_rotation_x(tilt);
        let c = v3(0.0, 0.52, z);
        b.rbox_rot(c, v3(0.17, 0.20, 0.13), q, 0.02, [0.12, 0.12, 0.13]);
        for k in 0..5 {
            b.bx_rot(c + q * v3(0.0, -0.08 + k as f32 * 0.04, 0.0), v3(0.21, 0.010, 0.17), q, chrome);
        }
    }
    // Exhaust on the right side
    b.tube(&[v3(-0.08, 0.50, 0.24), v3(-0.13, 0.36, 0.32), v3(-0.15, 0.24, 0.16), v3(-0.16, 0.26, -0.25)], 0.021, 0.024, 10, chrome);
    b.cyl(v3(-0.17, 0.27, -0.25), v3(-0.18, 0.36, -0.86), 0.042, 0.050, 14, chrome);
    b.cyl(v3(-0.18, 0.36, -0.855), v3(-0.18, 0.362, -0.868), 0.034, 0.034, 12, [0.01; 3]);
    // Tank, side covers and fenders
    b.mat(MAT_PAINT);
    b.loft(&[rz(0.0, 0.80, -0.08, 0.07, 0.06, paint), rz(0.0, 0.82, 0.04, 0.125, 0.10, paint), rz(0.0, 0.84, 0.20, 0.145, 0.125, paint), rz(0.0, 0.84, 0.32, 0.120, 0.11, paint), rz(0.0, 0.83, 0.38, 0.06, 0.06, paint)], 20, true, true);
    b.loft(&[rz(0.0, 0.62, -0.34, 0.09, 0.09, paint), rz(0.0, 0.62, -0.20, 0.13, 0.11, paint), rz(0.0, 0.62, -0.08, 0.10, 0.09, paint)], 14, true, true);
    for (c, from, to) in [(axles[1], 0.5f32, 2.5f32), (axles[0], 0.7, 2.6)] {
        for k in 0..10 {
            let a = |i: usize| from + (to - from) * i as f32 / 10.0;
            let p = |i: usize, x: f32| c + v3(x, a(i).sin() * (R + 0.035), a(i).cos() * (R + 0.035));
            b.quad([p(k, -0.075), p(k, 0.075), p(k + 1, 0.075), p(k + 1, -0.075)], paint, (p(k, 0.0) - c).normalize());
            b.quad([p(k, -0.075), p(k, 0.075), p(k + 1, 0.075), p(k + 1, -0.075)], paint, (c - p(k, 0.0)).normalize());
        }
    }
    // Seat, lamps, dial and plate
    b.mat(MAT_PLAIN);
    b.loft(&[rz(0.0, 0.84, -0.74, 0.07, 0.035, RUBBER), rz(0.0, 0.81, -0.62, 0.12, 0.045, RUBBER), rz(0.0, 0.78, -0.36, 0.13, 0.045, RUBBER), rz(0.0, 0.76, -0.14, 0.12, 0.045, RUBBER), rz(0.0, 0.79, -0.05, 0.07, 0.04, RUBBER)], 16, true, true);
    b.cyl(v3(0.0, 0.86, 0.48), v3(0.0, 0.86, 0.60), 0.060, 0.092, 18, TRIM);
    b.cyl(v3(0.0, 0.86, 0.60), v3(0.0, 0.86, 0.612), 0.084, 0.080, 18, [0.58, 0.58, 0.52]);
    b.cyl(v3(0.0, 0.98, 0.47), v3(0.0, 1.01, 0.44), 0.045, 0.045, 14, TRIM);
    b.rbox(v3(0.0, 0.76, -0.83), v3(0.13, 0.06, 0.04), 0.012, [0.32, 0.015, 0.012]);
    b.bx(v3(0.0, 0.64, -0.95), v3(0.17, 0.11, 0.01), [0.45, 0.43, 0.34]);
    // Stand
    b.cyl(v3(0.10, 0.28, -0.02), v3(0.24, 0.015, -0.06), 0.011, 0.011, 6, TRIM);
    b.finish_grounded()
}

/// Four-seat utility truck with a hatch and a heavy machine gun on the roof.
pub fn humvee(wheels: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let tan = srgb(0.64, 0.58, 0.45);
    let low = mul_rgb(tan, 0.72);
    b.rbox(v3(0.0, 0.62, 0.0), v3(1.20, 0.34, 4.5), 0.05, TRIM);
    b.rbox(v3(0.0, 1.00, -0.55), v3(2.16, 0.50, 3.30), 0.05, tan);
    // Hood: slopes to the grille
    let hood = [v3(-0.98, 1.27, 0.95), v3(0.98, 1.27, 0.95), v3(0.92, 1.12, 2.30), v3(-0.92, 1.12, 2.30)];
    b.quad(hood, tan, Vec3::Y);
    b.quad([v3(-0.92, 0.70, 2.30), v3(0.92, 0.70, 2.30), hood[2], hood[3]], tan, Vec3::Z);
    for s in [-1.0f32, 1.0] {
        let k = if s > 0.0 { (1, 2) } else { (0, 3) };
        b.quad([hood[k.0], hood[k.1], v3(s * 0.92, 0.70, 2.30), v3(s * 0.98, 0.70, 0.95)], tan, v3(s, 0.0, 0.0));
        b.rbox(v3(s * 0.93, 1.13, 1.60), v3(0.36, 0.09, 1.30), 0.03, low);
    }
    b.bx(v3(0.0, 1.245, 1.55), v3(0.72, 0.03, 0.60), low);
    for k in 0..8 {
        b.bx(v3(0.0, 1.265, 1.30 + k as f32 * 0.07), v3(0.66, 0.012, 0.03), TRIM);
    }
    for k in 0..7 {
        b.bx(v3(-0.42 + k as f32 * 0.14, 0.93, 2.312), v3(0.07, 0.30, 0.02), [0.012; 3]);
    }
    // Slant back cabin
    Cabin { z: [-2.18, -1.05, 0.62, 0.95], y: [1.24, 1.86], half: [1.06, 0.88] }.build(&mut b, tan, mul_rgb(tan, 1.04), Some(GLASS), &[[0.32, 0.60], [0.64, 0.92]]);
    b.bx(v3(0.0, 1.55, 0.815), v3(0.07, 0.62, 0.05), tan);
    // The rear slope is metal, with ribs
    let back = [v3(1.0, 1.32, -2.06), v3(-1.0, 1.32, -2.06), v3(-0.86, 1.80, -1.18), v3(0.86, 1.80, -1.18)];
    b.quad(back.map(|p| p + v3(0.0, 0.03, -0.03)), tan, v3(0.0, 1.0, -0.6));
    for k in 0..4 {
        let u = 0.2 + k as f32 * 0.2;
        let (p, q) = (on(&back, u, 0.05), on(&back, u, 0.95));
        b.bx_rot((p + q) * 0.5 + v3(0.0, 0.05, -0.04), v3(0.06, 0.03, (q - p).length()), Quat::from_rotation_arc(Vec3::Z, (q - p).normalize()), low);
    }
    for s in [-1.0f32, 1.0] {
        for z in [-1.62f32, 1.62] {
            arch(&mut b, s, 1.084, 0.52, z, 0.58);
            if wheels {
                wheel(&mut b, s, 1.12, z, 0.48, 0.32, low);
            }
        }
        // Doors with the X of the armor, mirrors, lamps
        for z in [-0.62f32, 0.36] {
            for a in [-0.45f32, 0.45] {
                b.bx_rot(v3(s * 1.088, 1.00, z), v3(0.02, 0.05, 0.86), Quat::from_rotation_x(a), low);
            }
            b.bx(v3(s * 1.087, 1.00, z + 0.48), v3(0.014, 0.48, 0.02), TRIM);
            b.bx(v3(s * 1.10, 1.17, z - 0.36), v3(0.03, 0.05, 0.12), TRIM);
        }
        b.cyl(v3(s * 1.0, 1.35, 0.95), v3(s * 1.28, 1.52, 1.02), 0.016, 0.016, 5, TRIM);
        b.rbox(v3(s * 1.28, 1.56, 1.02), v3(0.19, 0.28, 0.05), 0.02, TRIM);
        b.cyl(v3(s * 0.70, 0.98, 2.30), v3(s * 0.70, 0.98, 2.35), 0.11, 0.11, 12, [0.50, 0.50, 0.46]);
        b.bx(v3(s * 0.80, 0.80, -2.21), v3(0.18, 0.10, 0.03), [0.25, 0.02, 0.015]);
        // Jerry cans
        b.rbox(v3(s * 0.72, 1.02, -2.32), v3(0.34, 0.46, 0.17), 0.04, srgb(0.36, 0.38, 0.27));
    }
    b.rbox(v3(0.0, 0.66, 2.42), v3(1.90, 0.22, 0.14), 0.03, low);
    b.rbox(v3(0.0, 0.72, -2.30), v3(1.90, 0.16, 0.12), 0.03, low);
    b.cyl(v3(0.0, 0.70, 2.48), v3(0.0, 0.70, 2.60), 0.13, 0.13, 10, TRIM);
    // Roof ring and gun
    b.cyl(v3(0.0, 1.88, -0.25), v3(0.0, 1.97, -0.25), 0.52, 0.50, 20, low);
    b.cyl(v3(0.0, 1.97, -0.25), v3(0.0, 1.975, -0.25), 0.42, 0.42, 20, [0.01; 3]);
    b.mat(MAT_GUNMETAL);
    b.cyl(v3(0.0, 1.95, 0.22), v3(0.0, 2.20, 0.22), 0.045, 0.035, 8, TRIM);
    b.rbox(v3(0.0, 2.26, 0.10), v3(0.12, 0.15, 0.66), 0.02, TRIM);
    b.cyl(v3(0.0, 2.27, 0.42), v3(0.0, 2.27, 1.40), 0.028, 0.022, 8, TRIM);
    b.mat(MAT_PAINT);
    b.rbox(v3(0.19, 2.24, 0.14), v3(0.18, 0.18, 0.30), 0.02, srgb(0.30, 0.33, 0.23));
    for s in [-1.0f32, 1.0] {
        b.bx_rot(v3(s * 0.24, 2.24, 0.44), v3(0.34, 0.46, 0.03), Quat::from_rotation_y(s * 0.35), tan);
    }
    b.cyl(v3(-0.95, 1.30, -1.75), v3(-1.02, 3.10, -1.95), 0.014, 0.006, 5, TRIM);
    b.finish_grounded()
}

/// Six-wheel army truck with a canvas top.
pub fn cargo(wheels: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_CAMO);
    let olive = srgb(0.38, 0.40, 0.29);
    let low = mul_rgb(olive, 0.75);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.42, 0.88, -0.2), v3(0.14, 0.24, 7.3), TRIM);
    }
    // Hood, radiator, fenders
    b.rbox(v3(0.0, 1.45, 2.90), v3(1.16, 0.86, 1.50), 0.09, olive);
    b.mat(MAT_PAINT);
    for k in 0..9 {
        b.bx(v3(-0.44 + k as f32 * 0.11, 1.42, 3.665), v3(0.05, 0.68, 0.03), low);
    }
    b.bx(v3(0.0, 1.42, 3.650), v3(0.98, 0.72, 0.02), [0.012; 3]);
    b.mat(MAT_CAMO);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 0.96, 1.24, 2.70), v3(0.52, 0.08, 1.50), 0.03, olive);
        b.bx_rot(v3(s * 0.96, 1.05, 3.50), v3(0.50, 0.06, 0.45), Quat::from_rotation_x(0.9), olive);
        b.bx_rot(v3(s * 0.96, 0.98, 1.86), v3(0.50, 0.06, 0.62), Quat::from_rotation_x(-0.9), olive);
        b.bx(v3(s * 1.02, 0.72, 1.35), v3(0.40, 0.05, 0.62), low);
        b.mat(MAT_PLAIN);
        b.cyl(v3(s * 0.80, 1.42, 3.62), v3(s * 0.80, 1.42, 3.72), 0.12, 0.12, 12, [0.50, 0.50, 0.46]);
        b.mat(MAT_PAINT);
        b.cyl(v3(s * 0.80, 1.42, 3.45), v3(s * 0.80, 1.42, 3.63), 0.14, 0.14, 12, low);
        b.mat(MAT_CAMO);
    }
    b.rbox(v3(0.0, 0.84, 3.84), v3(2.40, 0.26, 0.14), 0.03, low);
    // Cab with a canvas roof
    b.rbox(v3(0.0, 1.36, 1.55), v3(2.20, 0.98, 1.30), 0.06, olive);
    Cabin { z: [0.92, 0.98, 1.95, 2.16], y: [1.84, 2.50], half: [1.08, 0.98] }.build(&mut b, olive, srgb(0.33, 0.34, 0.24), Some(GLASS), &[[0.12, 0.86]]);
    b.bx(v3(0.0, 2.17, 2.075), v3(0.07, 0.66, 0.05), olive);
    b.mat(MAT_PAINT);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 1.105, 1.36, 0.98), v3(0.012, 0.9, 0.02), [0.01; 3]);
        b.bx(v3(s * 1.115, 1.62, 1.16), v3(0.03, 0.05, 0.16), TRIM);
        text(&mut b, "US ARMY", v3(s * 0.592, 1.46, 2.9), v3(0.0, 0.0, -s), Vec3::Y, 0.17, [0.35, 0.34, 0.28]);
        b.cyl(v3(s * 1.05, 1.9, 2.05), v3(s * 1.36, 2.10, 2.12), 0.016, 0.016, 5, TRIM);
        b.rbox(v3(s * 1.36, 2.08, 2.12), v3(0.20, 0.36, 0.05), 0.02, TRIM);
        // Front wheel and the double rear ones
        if wheels {
            wheel(&mut b, s, 1.20, 2.70, 0.56, 0.30, low);
            for z in [-1.30f32, -2.58] {
                wheel(&mut b, s, 1.20, z, 0.56, 0.62, low);
            }
        }
        b.cyl(v3(s * 0.98, 0.98, 0.15), v3(s * 0.98, 0.98, -0.55), 0.26, 0.26, 14, low);
    }
    // Bed with stakes
    b.mat(MAT_CAMO);
    b.bx(v3(0.0, 1.22, -1.55), v3(2.42, 0.14, 4.60), low);
    for s in [-1.0f32, 1.0] {
        b.rbox(v3(s * 1.18, 1.56, -1.55), v3(0.07, 0.56, 4.60), 0.02, olive);
        for k in 0..6 {
            b.bx(v3(s * 1.225, 1.56, -3.72 + k as f32 * 0.87), v3(0.05, 0.60, 0.09), low);
        }
    }
    b.rbox(v3(0.0, 1.56, 0.74), v3(2.40, 0.56, 0.07), 0.02, olive);
    b.rbox(v3(0.0, 1.50, -3.86), v3(2.40, 0.46, 0.07), 0.02, olive);
    // Canvas stretched over the bows
    b.mat(MAT_CLOTH);
    let canvas = srgb(0.42, 0.43, 0.31);
    let arc = |z: f32, sag: f32| -> Vec<Vec3> {
        let mut v = vec![v3(1.17, 1.80, z)];
        for k in 0..=8 {
            let a = k as f32 / 8.0 * std::f32::consts::PI;
            v.push(v3(a.cos().signum() * a.cos().abs().powf(0.55) * (1.15 - sag * 0.6), 2.42 + a.sin().max(0.0).powf(0.8) * 0.52 - sag, z));
        }
        v.push(v3(-1.17, 1.80, z));
        v
    };
    let bows: Vec<Vec<Vec3>> = (0..=12).map(|k| arc(0.74 - k as f32 * 4.58 / 12.0, if k % 2 == 1 { 0.045 } else { 0.0 })).collect();
    b.skin(&bows, false, true, canvas);
    b.mat(MAT_PLAIN);
    for (z, n) in [(0.72f32, Vec3::Z), (-3.80, Vec3::NEG_Z)] {
        // Dark inside
        let rim = arc(z, 0.02);
        let c = v3(0.0, 2.2, z);
        for w in rim.windows(2) {
            b.tri(c, w[0], w[1], if z > 0.0 { mul_rgb(canvas, 0.7) } else { [0.010, 0.010, 0.008] }, n);
        }
    }
    b.finish_grounded()
}

/// Lamps, bumpers and plate shared by the tall ones: `front` and `back` are where the body ends.
fn ends(b: &mut MeshBuilder, half: f32, front: f32, back: f32, y: f32) {
    b.rbox(v3(0.0, 0.62, front + 0.06), v3(half * 2.0, 0.26, 0.16), 0.03, TRIM);
    b.rbox(v3(0.0, 0.62, back - 0.06), v3(half * 2.0, 0.26, 0.16), 0.03, TRIM);
    b.mat(MAT_PLAIN);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * (half - 0.22), y, back - 0.02), v3(0.24, 0.24, 0.05), [0.32, 0.015, 0.012]);
        b.bx(v3(s * (half - 0.50), y, back - 0.02), v3(0.18, 0.20, 0.05), [0.45, 0.18, 0.02]);
    }
    b.bx(v3(0.0, y - 0.25, back - 0.03), v3(0.34, 0.16, 0.03), [0.45, 0.43, 0.34]);
    b.mat(MAT_PAINT);
}

/// Yellow school bus with its engine in front.
pub fn school_bus(wheels: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let yellow = srgb(0.96, 0.66, 0.07);
    let black = [0.022, 0.022, 0.023];
    // Body and rounded roof
    let ring = |z: f32, k: f32| rz(0.0, 1.88, z, 1.22 * k, 1.17 * k, yellow).p(7.0);
    b.loft(&[ring(-4.80, 0.96), ring(-4.72, 1.0), ring(2.92, 1.0), ring(3.00, 0.97)], 32, true, true);
    // Hood, grille and fenders
    b.rbox(v3(0.0, 1.22, 3.90), v3(1.70, 0.96, 1.86), 0.12, yellow);
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 1.20, 4.835), v3(1.10, 0.62, 0.03), black);
    for k in 0..7 {
        b.bx(v3(0.0, 0.96 + k as f32 * 0.08, 4.855), v3(1.06, 0.022, 0.02), [0.30, 0.30, 0.30]);
    }
    for s in [-1.0f32, 1.0] {
        b.cyl(v3(s * 0.70, 1.20, 4.80), v3(s * 0.70, 1.20, 4.87), 0.12, 0.12, 12, [0.55, 0.55, 0.50]);
    }
    b.mat(MAT_PAINT);
    // Windshield, back door and the windows along both sides
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 2.20, 3.005), v3(2.10, 0.82, 0.05), GLASS);
    b.bx(v3(0.0, 2.15, -4.80), v3(0.80, 0.80, 0.05), GLASS);
    for x in [-0.78f32, 0.78] {
        b.bx(v3(x, 2.30, -4.80), v3(0.52, 0.52, 0.05), GLASS);
    }
    b.mat(MAT_PAINT);
    b.bx(v3(0.0, 2.20, 3.04), v3(0.06, 0.84, 0.03), yellow);
    for s in [-1.0f32, 1.0] {
        b.mat(MAT_PLAIN);
        for k in 0..9 {
            b.bx(v3(s * 1.215, 2.28, -4.18 + k as f32 * 0.82), v3(0.03, 0.56, 0.66), GLASS);
        }
        // Rub rails
        for y in [1.02f32, 1.36, 1.84] {
            b.bx(v3(s * 1.228, y, -0.90), v3(0.03, 0.055, 7.6), black);
        }
        b.mat(MAT_PAINT);
        text(&mut b, "CITY SCHOOLS", v3(s * 1.232, 1.52, -0.90), v3(0.0, 0.0, -s), Vec3::Y, 0.20, black);
        b.rbox(v3(s * 1.02, 1.02, 3.86), v3(0.42, 0.10, 1.30), 0.04, yellow);
        b.bx(v3(s * 1.02, 0.86, 3.22), v3(0.40, 0.36, 0.06), yellow);
        // Round mirrors on the hood
        b.cyl(v3(s * 0.80, 1.66, 4.55), v3(s * 1.02, 1.98, 4.70), 0.014, 0.014, 5, TRIM);
        b.blob(v3(s * 1.04, 2.02, 4.71), v3(0.12, 0.13, 0.06), 2.0, Quat::IDENTITY, 10, black);
        for (z, w) in [(-2.90f32, 0.52), (3.86, 0.30)] {
            arch(&mut b, s, 1.236, 0.50, z, 0.60);
            if wheels {
                wheel(&mut b, s, 1.20, z, 0.50, w, [0.12, 0.12, 0.12]);
            }
        }
        // Warning lamps over the glass, front and back
        b.mat(MAT_PLAIN);
        for (x, c) in [(0.98f32, [0.45, 0.02, 0.015]), (0.72, [0.50, 0.24, 0.02])] {
            b.cyl(v3(s * x, 2.82, 2.98), v3(s * x, 2.82, 3.05), 0.09, 0.09, 10, c);
            b.cyl(v3(s * x, 2.82, -4.78), v3(s * x, 2.82, -4.84), 0.09, 0.09, 10, c);
        }
        b.mat(MAT_PAINT);
    }
    text(&mut b, "SCHOOL BUS", v3(0.0, 2.74, 3.03), Vec3::X, Vec3::Y, 0.13, black);
    text(&mut b, "SCHOOL BUS", v3(0.0, 2.74, -4.825), Vec3::NEG_X, Vec3::Y, 0.13, black);
    // Stop sign folded against the side
    b.cyl(v3(1.24, 1.62, 2.25), v3(1.27, 1.62, 2.25), 0.20, 0.20, 8, srgb(0.75, 0.05, 0.05));
    ends(&mut b, 1.20, 4.80, -4.78, 1.05);
    b.finish_grounded()
}

/// Delivery truck: white, so that the tint paints it.
pub fn box_truck(wheels: bool) -> MeshData {
    let mut b = MeshBuilder::new(MAT_PAINT);
    let white = srgb(0.90, 0.90, 0.90);
    let gray = mul_rgb(white, 0.45);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.42, 0.78, -0.3), v3(0.14, 0.24, 7.2), TRIM);
    }
    // Cab
    b.rbox(v3(0.0, 1.22, 2.98), v3(2.16, 0.96, 1.70), 0.10, white);
    Cabin { z: [2.02, 2.06, 3.12, 3.74], y: [1.66, 2.46], half: [1.06, 0.92] }.build(&mut b, white, white, Some(GLASS), &[[0.14, 0.86]]);
    b.mat(MAT_PLAIN);
    b.bx(v3(0.0, 1.20, 3.845), v3(1.36, 0.36, 0.03), [0.02; 3]);
    for s in [-1.0f32, 1.0] {
        b.bx(v3(s * 0.86, 1.20, 3.84), v3(0.28, 0.20, 0.05), [0.55, 0.55, 0.50]);
        b.bx(v3(s * 1.085, 1.24, 2.16), v3(0.012, 0.84, 0.02), [0.01; 3]);
        b.bx(v3(s * 1.09, 1.44, 2.36), v3(0.03, 0.05, 0.16), TRIM);
        b.rbox(v3(s * 1.24, 2.00, 3.46), v3(0.16, 0.40, 0.06), 0.02, TRIM);
        b.cyl(v3(s * 1.04, 1.85, 3.42), v3(s * 1.24, 1.95, 3.46), 0.016, 0.016, 5, TRIM);
    }
    // Box with its rails, roll-up door and bumper step
    b.mat(MAT_PAINT);
    b.rbox(v3(0.0, 2.02, -1.05), v3(2.44, 2.14, 5.70), 0.04, white);
    for s in [-1.0f32, 1.0] {
        for y in [0.99f32, 3.05] {
            b.bx(v3(s * 1.215, y, -1.05), v3(0.05, 0.10, 5.72), gray);
        }
        for z in [-3.87f32, 1.77] {
            b.bx(v3(s * 1.215, 2.02, z), v3(0.05, 2.1, 0.09), gray);
        }
        b.quad([v3(s * 1.224, 1.24, -3.75), v3(s * 1.224, 1.24, 1.65), v3(s * 1.224, 1.42, 1.65), v3(s * 1.224, 1.42, -3.75)], [0.03, 0.05, 0.12], v3(s, 0.0, 0.0));
        text(&mut b, "HARBOR FREIGHT LINES", v3(s * 1.232, 2.15, -1.05), v3(0.0, 0.0, -s), Vec3::Y, 0.24, [0.03, 0.05, 0.12]);
        if wheels {
            wheel(&mut b, s, 1.12, 2.86, 0.48, 0.28, gray);
            wheel(&mut b, s, 1.14, -2.35, 0.48, 0.56, gray);
        }
    }
    for k in 0..8 {
        b.bx(v3(0.0, 1.10 + k as f32 * 0.25, -3.905), v3(2.12, 0.225, 0.02), mul_rgb(white, 0.75));
    }
    ends(&mut b, 1.14, 3.80, -3.86, 0.84);
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vehicles_match_their_declared_size() {
        for (mesh, size) in [(car(Body::Cab, true), CAR), (car(Body::Saloon, true), CAR), (humvee(true), HUMVEE), (cargo(true), CARGO), (box_truck(true), CARGO), (school_bus(true), SCHOOL), (car(Body::Patrol, true), CAR)] {
            let hi = mesh.vertices.iter().fold(Vec3::splat(f32::MIN), |m, v| m.max(Vec3::from_array(v.position)));
            let lo = mesh.vertices.iter().fold(Vec3::splat(f32::MAX), |m, v| m.min(Vec3::from_array(v.position)));
            let d = hi - lo;
            assert!(lo.y >= -0.02 && lo.y < 0.05, "off the ground: {lo}");
            assert!((d.z - size.z).abs() < 0.45 && (d.x - size.x).abs() < 0.75, "{d} against {size}");
        }
    }
}
