//! Hatchback, SUV and delivery van. One table gives the shape of each one, and from it come the
//! simple model of TOASTER and of the distance, and the detailed body of PHOTOREAL. The front is +Z
//! and the ground y = 0.

use glam::{Quat, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::types::*;

use super::chassis::{Shell, Station};
use super::fleet::{decal, gap, lamp, lips, mirror, sheet, wipers, Top, GLASS, LAMP, SEAL, TAIL, TRIM};
use super::traffic::{arch, wheel, Cabin};

const PAINT: Rgb = [0.79, 0.79, 0.79];
const CHROME: Rgb = [0.45, 0.45, 0.46];

/// Z of the axles, front and rear, middle of the wheel across, and its radius.
pub struct Stance {
    pub z: [f32; 2],
    pub x: f32,
    pub r: f32,
}

pub const HATCHBACK: Stance = Stance { z: [1.29, -1.27], x: 0.775, r: 0.33 };
pub const SUV: Stance = Stance { z: [1.45, -1.42], x: 0.850, r: 0.40 };
pub const VAN: Stance = Stance { z: [1.72, -1.62], x: 0.865, r: 0.36 };

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Kind {
    Hatchback,
    Suv,
    Van,
}

struct Shape {
    stance: Stance,
    stations: &'static [Station],
    sill: f32,
    top: Top,
    /// Side windows, from 0 at the back to 1 at the front, and the heights of their edges.
    windows: &'static [[f32; 2]],
    pane: [f32; 2],
    /// Shut lines of the doors.
    doors: &'static [f32],
    /// Height of the front and of the rear lamps, and size of the rear ones.
    lamps: [f32; 2],
    tail: Vec3,
}

fn shape(kind: Kind) -> Shape {
    match kind {
        Kind::Hatchback => Shape {
            stance: HATCHBACK,
            stations: &[(-2.03, 0.76, 0.88), (-1.98, 0.83, 0.96), (-1.80, 0.865, 0.985), (-1.00, 0.885, 0.990), (0.0, 0.89, 0.980), (0.85, 0.885, 0.960), (1.50, 0.865, 0.900), (1.92, 0.80, 0.80), (2.05, 0.71, 0.71)],
            sill: 0.29,
            top: Top { y: [0.965, 1.405], rear: [-1.90, -1.62], front: [1.05, 0.22], half: [0.81, 0.655], bow: 0.10, dome: 0.050, corner: 0.09 },
            windows: &[[0.06, 0.20], [0.23, 0.52], [0.555, 0.93]],
            pane: [0.12, 0.88],
            doors: &[-1.02, 0.0, 0.96],
            lamps: [0.665, 0.80],
            tail: v3(0.17, 0.27, 0.04),
        },
        Kind::Suv => Shape {
            stance: SUV,
            stations: &[(-2.36, 0.84, 1.00), (-2.30, 0.91, 1.10), (-2.05, 0.945, 1.125), (-1.00, 0.965, 1.125), (0.0, 0.97, 1.115), (1.05, 0.965, 1.10), (1.85, 0.945, 1.055), (2.25, 0.90, 0.985), (2.37, 0.83, 0.88)],
            sill: 0.42,
            top: Top { y: [1.105, 1.690], rear: [-2.24, -2.04], front: [1.18, 0.42], half: [0.885, 0.745], bow: 0.10, dome: 0.050, corner: 0.10 },
            windows: &[[0.035, 0.25], [0.28, 0.54], [0.575, 0.935]],
            pane: [0.12, 0.88],
            doors: &[-0.92, 0.12, 1.12],
            lamps: [0.82, 0.90],
            tail: v3(0.14, 0.36, 0.04),
        },
        Kind::Van => Shape {
            stance: VAN,
            stations: &[(-2.58, 0.92, 1.12), (-2.54, 0.955, 1.16), (-1.50, 0.97, 1.16), (0.0, 0.975, 1.16), (1.45, 0.97, 1.145), (2.15, 0.935, 1.045), (2.48, 0.87, 0.93), (2.60, 0.79, 0.81)],
            sill: 0.36,
            top: Top { y: [1.140, 1.990], rear: [-2.55, -2.50], front: [2.02, 1.10], half: [0.920, 0.835], bow: 0.10, dome: 0.050, corner: 0.10 },
            // The one of the driver has its rear edge upright: `body` makes it
            windows: &[],
            pane: [0.10, 0.68],
            doors: &[0.62, 1.52],
            lamps: [0.78, 1.02],
            tail: v3(0.12, 0.40, 0.04),
        },
    }
}

/// The model in one piece, no heavier than the saloon of the streets.
pub fn whole(kind: Kind) -> MeshData {
    let s = shape(kind);
    let mut b = MeshBuilder::new(MAT_PAINT);
    let rings: Vec<Ring> = s.stations.iter().map(|&(z, w, y)| rz(0.0, (y + s.sill) * 0.5, z, w, (y - s.sill) * 0.5, PAINT).p(5.5)).collect();
    b.loft(&rings, 28, true, true);
    let t = &s.top;
    let cabin = Cabin { z: [t.rear[0], t.rear[1], t.front[1], t.front[0]], y: [t.y[0] - 0.02, t.y[1]], half: t.half };
    cabin.build(&mut b, PAINT, PAINT, Some(GLASS), if kind == Kind::Van { &[[0.76, 0.93]] } else { &[[0.05, 0.26], [0.30, 0.55], [0.59, 0.90]] });
    let front = s.stations[s.stations.len() - 1].0;
    let back = s.stations[0].0;
    let side = s.stations[s.stations.len() / 2].1;
    for e in [-1.0f32, 1.0] {
        for z in s.stance.z {
            arch(&mut b, e, side + 0.003, s.stance.r, z, s.stance.r + 0.065);
            wheel(&mut b, e, s.stance.x + 0.10, z, s.stance.r, 0.22, CHROME);
        }
        b.mat(MAT_PLAIN);
        for z in s.doors {
            b.bx(v3(e * (side - 0.002), (s.sill + t.y[0]) * 0.5, *z), v3(0.012, (t.y[0] - s.sill) * 0.75, 0.014), SEAL);
        }
        b.bx(v3(e * (side + 0.002), s.sill + 0.18, 0.0), v3(0.03, 0.07, 1.9), TRIM);
        b.rbox(v3(e * (side + 0.07), t.y[0] + 0.09, t.front[0] - 0.24), v3(0.18, 0.14, 0.10), 0.03, TRIM);
        b.bx(v3(e * 0.60, s.lamps[0], front - 0.01), v3(0.28, 0.13, 0.06), [0.55, 0.55, 0.50]);
        b.bx(v3(e * (s.stations[0].1 - 0.09), s.lamps[1], back - 0.005), v3(s.tail.x, s.tail.y, 0.05), [0.32, 0.015, 0.012]);
    }
    b.rbox(v3(0.0, s.sill + 0.12, front - 0.01), v3(side * 1.80, 0.21, 0.16), 0.04, TRIM);
    b.rbox(v3(0.0, s.sill + 0.12, back + 0.01), v3(side * 1.86, 0.21, 0.16), 0.04, TRIM);
    b.bx(v3(0.0, s.lamps[0], front - 0.005), v3(0.76, 0.12, 0.05), SEAL);
    b.finish_grounded()
}

/// The detailed body, without wheels.
pub fn body(kind: Kind) -> MeshData {
    let s = shape(kind);
    let mut b = MeshBuilder::new(MAT_PAINT);
    let [zf, zr] = s.stance.z;
    let r = s.stance.r;
    let arches = [v3(zr, r + 0.01, r + 0.062), v3(zf, r + 0.01, r + 0.062)];
    let shell = Shell { stations: s.stations, sill: s.sill, round: 0.080, arches: &arches, deep: 0.34, paint: PAINT };
    shell.build(&mut b);
    let trim = if kind == Kind::Hatchback { mul_rgb(PAINT, 0.92) } else { TRIM };
    if kind != Kind::Hatchback {
        b.mat(MAT_PLAIN);
    }
    lips(&mut b, &shell, trim);
    b.mat(MAT_PAINT);
    let top = &s.top;
    top.build(&mut b, PAINT, PAINT);
    b.mat(MAT_PLAIN);
    for e in [-1.0f32, 1.0] {
        for w in s.windows {
            top.side_window(&mut b, e, *w, s.pane, GLASS);
        }
    }
    top.end_window(&mut b, 1.0, 0.93, [0.10, if kind == Kind::Van { 0.80 } else { 0.90 }], GLASS);
    if kind != Kind::Van {
        top.end_window(&mut b, -1.0, 0.88, [0.16, 0.88], GLASS);
    }
    let belt = top.y[0];
    for z in s.doors {
        gap(&mut b, &shell, *z, [s.sill + 0.08, belt - 0.07]);
    }
    let (front, back) = (s.stations[s.stations.len() - 1], s.stations[0]);
    // Hood
    let hood = top.front[0] + 0.12;
    b.bx(v3(0.0, shell.at(hood).1 + 0.010, hood), v3(shell.at(hood).0 * 1.68, 0.010, 0.012), SEAL);
    for e in [-1.0f32, 1.0] {
        let side = |z: f32| e * shell.at(z).0;
        b.mat(MAT_PAINT);
        for k in 0..4 {
            let z = |k: usize| hood + 0.04 + (front.0 - 0.22 - hood) * k as f32 / 4.0;
            let p = |k: usize| v3(e * (0.52 - k as f32 * 0.02), shell.at(z(k)).1 + 0.010, z(k));
            b.cyl(p(k), p(k + 1), 0.012, 0.012, 5, PAINT);
        }
        // Handles, behind each front shut line
        for w in s.doors.windows(2) {
            let z = w[0] + 0.17;
            b.mat(MAT_PLAIN);
            decal(&mut b, side(z) + e * 0.004, z, belt - 0.135, 0.17, 0.055, [0.03; 3]);
            b.rbox(v3(side(z) + e * 0.016, belt - 0.128, z), v3(0.018, 0.024, 0.15), 0.006, TRIM);
        }
        b.mat(MAT_PLAIN);
        b.rbox(v3(side(0.0) - e * 0.008, s.sill + 0.025, 0.03), v3(0.05, 0.08, zf - zr - 2.0 * r - 0.20), 0.02, TRIM);
        b.rbox(v3(side(0.0) + e * 0.004, s.sill + 0.26, 0.03), v3(0.018, 0.06, zf - zr - 2.0 * r - 0.24), 0.008, TRIM);
        let z = top.front[0] - 0.24;
        mirror(&mut b, v3(side(z) - e * 0.09, belt + 0.03, z), v3(side(z) + e * 0.075, belt + 0.10, z - 0.02), if kind == Kind::Van { v3(0.17, 0.25, 0.09) } else { v3(0.18, 0.14, 0.09) }, TRIM);
        // Lamps
        lamp(&mut b, v3(e * (front.1 - 0.17), s.lamps[0], front.0 - 0.018), v3(0.28, 0.13, 0.05), 1.0, LAMP);
        lamp(&mut b, v3(e * (back.1 - s.tail.x * 0.5 - 0.02), s.lamps[1], back.0 - 0.012), s.tail, -1.0, TAIL);
        b.mat(MAT_PLAIN);
        b.rbox(v3(side(front.0 - 0.10) - e * 0.02, s.lamps[0], front.0 - 0.10), v3(0.07, 0.10, 0.12), 0.015, [0.50, 0.20, 0.02]);
        b.cyl(v3(e * 0.56, s.sill + 0.07, front.0 + 0.055), v3(e * 0.56, s.sill + 0.07, front.0 + 0.085), 0.048, 0.044, 10, [0.55, 0.55, 0.50]);
    }
    // Bumpers, grille and plates
    b.mat(MAT_PLAIN);
    for (z, half, e) in [(front.0, front.1, 1.0f32), (back.0, back.1, -1.0)] {
        let y = s.sill + 0.115;
        b.rbox(v3(0.0, y, z + e * 0.01), v3(half * 1.98, 0.21, 0.12), 0.035, TRIM);
        for x in [-1.0f32, 1.0] {
            b.rbox_rot(v3(x * (half + 0.055), y, z - e * 0.085), v3(0.10, 0.205, 0.26), Quat::from_rotation_y(-x * e * 0.42), 0.035, TRIM);
        }
        b.rbox(v3(0.0, y + if e > 0.0 { 0.0 } else { 0.24 }, z + e * if e > 0.0 { 0.075 } else { 0.012 }), v3(0.42, 0.12, 0.016), 0.006, [0.55, 0.55, 0.50]);
    }
    let bars = if kind == Kind::Suv { 3 } else { 4 };
    b.rbox(v3(0.0, s.lamps[0], front.0 - 0.012), v3(front.1 * 1.0, 0.14, 0.04), 0.012, SEAL);
    b.mat(MAT_GUNMETAL);
    for k in 0..bars {
        b.bx(v3(0.0, s.lamps[0] - 0.045 + k as f32 * 0.09 / (bars - 1) as f32, front.0 + 0.012), v3(front.1 * 0.97, 0.012, 0.012), CHROME);
    }
    b.cyl(v3(0.0, s.lamps[0], front.0 + 0.010), v3(0.0, s.lamps[0], front.0 + 0.026), 0.045, 0.040, 12, CHROME);
    b.cyl(v3(-0.50, s.sill - 0.02, back.0 + 0.25), v3(-0.50, s.sill - 0.02, back.0 - 0.06), 0.030, 0.030, 10, [0.20, 0.19, 0.18]);
    wipers(&mut b, top);
    // Fuel cap on the left, at the back
    let z = zr - 0.10;
    decal(&mut b, shell.at(z).0 + 0.004, z, belt - 0.12, 0.15, 0.13, SEAL);
    b.mat(MAT_PAINT);
    decal(&mut b, shell.at(z).0 + 0.006, z, belt - 0.12, 0.135, 0.115, PAINT);
    b.mat(MAT_PLAIN);
    let tail = |h: f32, x: f32| top.end(-1.0, x, h) - Vec3::Z * 0.012;
    match kind {
        Kind::Hatchback => {
            // Tailgate: its shut line, handle, wiper and spoiler
            b.bx(v3(0.0, s.sill + 0.30, back.0 - 0.004), v3(1.18, 0.010, 0.010), SEAL);
            b.cyl(tail(0.10, 0.0), tail(0.18, 0.40), 0.010, 0.007, 5, SEAL);
            b.mat(MAT_PAINT);
            b.rbox_rot(v3(0.0, top.y[1] + 0.012, top.rear[1] - 0.06), v3(1.12, 0.035, 0.20), Quat::from_rotation_x(0.10), 0.014, PAINT);
            b.mat(MAT_PLAIN);
            b.cyl(v3(0.0, 1.45, -1.40), v3(0.0, 1.53, -1.62), 0.007, 0.005, 4, SEAL);
        }
        Kind::Suv => {
            b.bx(v3(0.0, s.sill + 0.30, back.0 - 0.004), v3(1.30, 0.010, 0.010), SEAL);
            b.cyl(tail(0.10, 0.0), tail(0.18, 0.40), 0.010, 0.007, 5, SEAL);
            // Roof rack with a box on it, and steps
            for e in [-1.0f32, 1.0] {
                let rail = |z: f32, up: f32| v3(e * 0.60, top.y[1] + up, z);
                b.tube(&[rail(0.22, 0.02), rail(0.14, 0.095), rail(-1.78, 0.095), rail(-1.86, 0.02)], 0.018, 0.018, 6, TRIM);
                b.rbox(v3(e * 0.99, s.sill - 0.035, 0.02), v3(0.14, 0.035, 1.66), 0.014, TRIM);
            }
            for z in [-0.15f32, -1.30] {
                b.rbox(v3(0.0, top.y[1] + 0.095, z), v3(1.20, 0.022, 0.06), 0.008, TRIM);
            }
        }
        Kind::Van => {
            // Two rear doors with their hinges, bar and windows
            b.bx(v3(0.0, 1.20, back.0 - 0.006), v3(0.014, 1.50, 0.026), SEAL);
            b.rbox(v3(0.09, 1.06, back.0 - 0.022), v3(0.05, 0.22, 0.03), 0.01, TRIM);
            for e in [-1.0f32, 1.0] {
                for y in [0.62f32, 1.08, 1.72] {
                    b.rbox(v3(e * (back.1 - 0.02), y, back.0 - 0.012), v3(0.05, 0.10, 0.05), 0.012, TRIM);
                }
                let q = |x: f32, h: f32| tail(h, x) - Vec3::Z * 0.004;
                b.quad([q(e * 0.16, 0.36), q(e * 0.86, 0.36), q(e * 0.86, 0.80), q(e * 0.16, 0.80)], GLASS, Vec3::NEG_Z);
                let at = |z: f32, h: f32| top.side(e, (z - top.side(e, 0.0, h).z) / (top.side(e, 1.0, h).z - top.side(e, 0.0, h).z), h);
                let edge = |x: f32, h: f32, grow: f32| {
                    let nose = top.side(e, 0.945, h).z;
                    at(0.86 - grow + (nose + grow - (0.86 - grow)) * x, h)
                };
                let out = v3(e, 0.0, 0.0);
                sheet(&mut b, [2, 3], SEAL, out, |x, y| edge(x, 0.08 + 0.64 * y, 0.02) + out * 0.006);
                sheet(&mut b, [2, 3], GLASS, out, |x, y| edge(x, 0.10 + 0.60 * y, 0.0) + out * 0.010);
                // Ribs pressed in the side, and the rail of the sliding door
                b.mat(MAT_PAINT);
                for z in [-2.10f32, -1.45, -0.80, -0.15] {
                    let p = |h: f32| at(z, h) + v3(e * 0.004, 0.0, 0.0);
                    b.cyl(p(0.10), p(0.90), 0.016, 0.016, 5, PAINT);
                }
                b.mat(MAT_PLAIN);
            }
            // The passenger side, on the right, has the sliding door
            decal(&mut b, -(shell.at(-0.9).0 + 0.006), -0.60, 1.055, 2.10, 0.030, SEAL);
            for z in [-0.58f32, 0.58] {
                decal(&mut b, -(shell.at(z).0 + 0.004), z, 0.78, 0.012, 0.66, SEAL);
            }
            for k in 0..3 {
                b.rbox(v3(0.0, top.y[1] + 0.075, 0.55 - k as f32 * 1.25), v3(1.46, 0.035, 0.06), 0.01, TRIM);
            }
        }
    }
    b.finish_grounded()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MeshId;
    use crate::game::models::raw;

    /// TOASTER draws these, in the place of some saloons.
    #[test]
    fn the_simple_ones_weigh_no_more_than_the_saloon() {
        let saloon = raw(MeshId::Saloon as usize).indices.len();
        for kind in [Kind::Hatchback, Kind::Suv, Kind::Van] {
            let n = whole(kind).indices.len();
            println!("{kind:?}: {} triangles, saloon {}", n / 3, saloon / 3);
            assert!(n <= saloon, "{kind:?}");
        }
    }
}
