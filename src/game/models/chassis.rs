//! Vehicles in pieces: a body without wheels and its wheels, which roll and steer. Only PHOTOREAL
//! draws them, and only near the camera; TOASTER and the distance keep the model in one piece.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::mesh::builder::*;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::*;

use crate::game::ids::MeshId;

/// Radius of every wheel mesh, before scaling. The middle of the hub is the origin.
const R: f32 = 0.5;
const RUBBER: Rgb = [0.020, 0.020, 0.021];
/// Bare metal: the tint of the instance gives it the color of the vehicle.
const METAL: Rgb = [0.42, 0.42, 0.42];

/// A pair of wheels.
pub struct Axle {
    pub mesh: MeshId,
    /// Distance from the middle of the vehicle to the middle of the wheel, and along it.
    pub x: f32,
    pub z: f32,
    /// Height of the hub: its radius, unless something else touches the ground.
    pub y: f32,
    pub radius: f32,
    pub steers: bool,
}

/// Links of a track around its wheels.
pub struct Belt {
    pub mesh: MeshId,
    /// Middle of the track across.
    pub x: f32,
    /// Wheels that it goes around, (z, y, radius to the middle of the links): the front one on the
    /// ground, the front one, the rear one, and the rear one on the ground.
    pub wheels: [(f32, f32, f32); 4],
    pub links: usize,
}

impl Belt {
    /// Every link in its place, after the belt has gone `far` meters forward along the ground.
    pub fn each(&self, far: f32, mut put: impl FnMut(Mat4)) {
        const ARC: usize = 8;
        let c = |k: usize| Vec2::new(self.wheels[k % 4].0, self.wheels[k % 4].1);
        // Direction out of the belt on the stretch from the wheel `k` to the next one
        let out = |k: usize| {
            let (d, r) = (c(k + 1) - c(k), self.wheels[k % 4].2 - self.wheels[(k + 1) % 4].2);
            let (u, t) = (d.normalize(), r / d.length());
            u * t + Vec2::new(u.y, -u.x) * (1.0 - t * t).sqrt()
        };
        let mut path = [Vec2::ZERO; 4 * (ARC + 1) + 1];
        for k in 0..4 {
            let (a, b) = (out(k + 3), out(k));
            let (from, turn) = (a.y.atan2(a.x), a.angle_to(b).rem_euclid(TAU));
            for i in 0..=ARC {
                path[k * (ARC + 1) + i] = c(k) + Vec2::from_angle(from + turn * i as f32 / ARC as f32) * self.wheels[k].2;
            }
        }
        path[4 * (ARC + 1)] = path[0];
        let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        let step = total / self.links as f32;
        // On the ground the links stand still, so along the hull they go back.
        let (mut seg, mut left) = (0, (-far).rem_euclid(step));
        for _ in 0..self.links {
            while seg + 2 < path.len() && left > path[seg].distance(path[seg + 1]) {
                left -= path[seg].distance(path[seg + 1]);
                seg += 1;
            }
            let d = (path[seg + 1] - path[seg]).normalize_or(Vec2::X);
            let p = path[seg] + d * left;
            put(Mat4::from_rotation_translation(Quat::from_rotation_x(-d.y.atan2(d.x)), v3(0.0, p.y, p.x)));
            left += step;
        }
    }
}

pub struct Chassis {
    pub body: MeshId,
    pub axles: &'static [Axle],
    pub belt: Option<&'static Belt>,
    /// Color of the metal of the wheels.
    pub hub: Rgb,
}

pub const fn axle(mesh: MeshId, x: f32, z: f32, radius: f32, steers: bool) -> Axle {
    Axle { mesh, x, z, y: radius, radius, steers }
}

/// Wheel of a track, at the height `y`.
pub const fn sprocket(mesh: MeshId, x: f32, (z, y): (f32, f32), radius: f32) -> Axle {
    Axle { mesh, x, z, y, radius, steers: false }
}

const CHROME: Rgb = [0.86, 0.86, 0.86];
const STREET: [Axle; 2] = [axle(MeshId::WheelCar, 0.885, 1.62, 0.35, true), axle(MeshId::WheelCar, 0.885, -1.52, 0.35, false)];

/// Both axles of `models/family.rs`.
const fn pair(s: super::family::Stance) -> [Axle; 2] {
    [axle(MeshId::WheelCar, s.x, s.z[0], s.r, true), axle(MeshId::WheelCar, s.x, s.z[1], s.r, false)]
}

const SEDAN: [Axle; 2] = [axle(MeshId::WheelCar, 0.795, 1.42, 0.36, true), axle(MeshId::WheelCar, 0.795, -1.42, 0.36, false)];

macro_rules! chassis {
    ($body:ident, $axles:expr, $hub:expr) => {{
        static C: Chassis = Chassis { body: MeshId::$body, axles: &$axles, belt: None, hub: $hub };
        Some(&C)
    }};
    ($body:ident, $axles:expr, $hub:expr, $belt:expr) => {{
        static C: Chassis = Chassis { body: MeshId::$body, axles: &$axles, belt: Some(&$belt), hub: $hub };
        Some(&C)
    }};
}

/// Every vehicle with pieces.
#[cfg(test)]
const WHOLE: [MeshId; 24] = {
    use MeshId::*;
    [Saloon, Cab, PatrolCar, PoliceCruiser, Pickup, Humvee, CargoTruck, BoxTruck, SchoolBus, Motorcycle, MotorcycleBlack, Sedan, Taxi, PoliceCar, Bus, Ambulance, FireTruck, TankWreck, Hatchback, Suv, PanelVan, SwatTruck, TankHull, MediumHull]
};

/// The pieces of a vehicle, if it has them.
pub fn of(mesh: MeshId) -> Option<&'static Chassis> {
    use MeshId::*;
    match mesh {
        Saloon => chassis!(SaloonBody, STREET, CHROME),
        Cab => chassis!(CabBody, STREET, CHROME),
        PatrolCar => chassis!(PatrolBody, STREET, CHROME),
        PoliceCruiser => chassis!(CruiserBody, STREET, CHROME),
        Pickup => chassis!(PickupBody, STREET, CHROME),
        Humvee => chassis!(HumveeBody, [axle(WheelRough, 1.00, 1.62, 0.48, true), axle(WheelRough, 1.00, -1.62, 0.48, false)], [0.70, 0.60, 0.40]),
        CargoTruck => chassis!(CargoBody, [axle(WheelRough, 1.06, 2.70, 0.56, true), axle(WheelTwin, 0.90, -1.30, 0.56, false), axle(WheelTwin, 0.90, -2.58, 0.56, false)], [0.26, 0.30, 0.15]),
        BoxTruck => chassis!(BoxTruckBody, [axle(WheelTruck, 0.99, 2.86, 0.48, true), axle(WheelTwin, 0.87, -2.35, 0.48, false)], [0.62, 0.62, 0.62]),
        SchoolBus => chassis!(SchoolBody, [axle(WheelTruck, 1.10, 3.86, 0.50, true), axle(WheelTruck, 1.10, -2.90, 0.50, false)], [0.35, 0.35, 0.35]),
        Motorcycle => chassis!(MotorcycleBody, BIKE, [1.0; 3]),
        MotorcycleBlack => chassis!(MotorcycleBlackBody, BIKE, [1.0; 3]),
        Sedan => chassis!(SedanBody, SEDAN, CHROME),
        Taxi => chassis!(TaxiBody, SEDAN, CHROME),
        PoliceCar => chassis!(PoliceBody, SEDAN, CHROME),
        Bus => chassis!(BusBody, [axle(WheelTruck, 1.33, 3.9, 0.52, true), axle(WheelTwin, 1.20, -3.9, 0.52, false)], [0.72, 0.72, 0.74]),
        Ambulance => chassis!(AmbulanceBody, [axle(WheelTruck, 0.85, 2.25, 0.42, true), axle(WheelTwin, 0.82, -1.9, 0.42, false)], CHROME),
        FireTruck => chassis!(FireTruckBody, [axle(WheelTruck, 1.28, 3.6, 0.55, true), axle(WheelTwin, 1.14, -2.4, 0.55, false), axle(WheelTwin, 1.14, -3.7, 0.55, false)], CHROME),
        SwatTruck => chassis!(SwatBody, super::fleet::SWAT_AXLES, [0.10, 0.10, 0.11]),
        Hatchback => chassis!(HatchbackBody, pair(super::family::HATCHBACK), CHROME),
        Suv => chassis!(SuvBody, pair(super::family::SUV), CHROME),
        PanelVan => chassis!(PanelVanBody, pair(super::family::VAN), [0.60, 0.60, 0.60]),
        TankHull => chassis!(TankRolling, super::tank::AXLES, [1.0; 3], super::tank::BELT),
        MediumHull => chassis!(MediumRolling, super::sherman::AXLES, [1.0; 3], super::sherman::BELT),
        // Burnt out, it is only another model
        TankWreck => chassis!(TankRuin, [], METAL),
        _ => None,
    }
}

/// The front wheel of a motorcycle turns with its fork, which is part of the body.
const BIKE: [Axle; 2] = [axle(MeshId::WheelBike, 0.0, 0.72, 0.32, false), axle(MeshId::WheelBike, 0.0, -0.70, 0.32, false)];

/// Turn of the first wheel after moving `far` meters, added to the turn that it had.
pub fn rolled(mesh: MeshId, scale: f32, turn: f32, far: f32) -> f32 {
    of(mesh).and_then(|c| c.axles.first()).map_or(turn, |a| (turn + far / (a.radius * scale)).rem_euclid(TAU))
}

/// How the wheels stand: their turn around the hub, and to the left.
#[derive(Copy, Clone, Debug, Default)]
pub struct Motion {
    pub flats: u32,
    pub custom: bool,
    /// How black the wheels are from a fire, from 0 to 1.
    pub soot: f32,
    /// How much the body came down with its flats: the wheels stay on the ground.
    pub sag: f32,
    pub roll: f32,
    pub steer: f32,
    /// Meters that the tracks have run, the right one first.
    pub belts: [f32; 2],
}

/// Place of a wheel in its vehicle. The left one has the same face outside.
fn place(a: &Axle, side: f32, m: Motion) -> Mat4 {
    let lead = if a.steers { m.steer.clamp(-0.5, 0.5) } else { 0.0 };
    // Wheels of another size turn at another pace, but nobody can tell.
    Mat4::from_translation(Vec3::new(side * a.x, a.y, a.z))
        * Mat4::from_rotation_y(lead)
        * Mat4::from_rotation_x(m.roll)
        * Mat4::from_rotation_y(if side < 0.0 { PI } else { 0.0 })
        * Mat4::from_scale(Vec3::splat(a.radius / R))
}

/// How far a vehicle is drawn in pieces, from the radius around it.
fn reach(radius: f32) -> f32 {
    45.0 + radius * 12.0
}

/// Draws a vehicle with the matrix `m`. `still` is for what never moves, whose shadow is kept.
pub fn draw(renderer: &mut Renderer, mesh: MeshId, m: &Mat4, tint: [f32; 4], center: Vec3, radius: f32, motion: Motion, still: bool) {
    draw_inner(renderer, mesh, m, None, tint, center, radius, motion, still);
}

/// Draws a moving vehicle together with its previous-frame matrix `prev_m` for per-object velocity vectors.
pub fn draw_moving(renderer: &mut Renderer, mesh: MeshId, m: &Mat4, prev_m: &Mat4, tint: [f32; 4], center: Vec3, radius: f32, motion: Motion) {
    draw_inner(renderer, mesh, m, Some(*prev_m), tint, center, radius, motion, false);
}

#[allow(clippy::too_many_arguments)]
fn draw_inner(renderer: &mut Renderer, mesh: MeshId, m: &Mat4, prev_m: Option<Mat4>, tint: [f32; 4], center: Vec3, radius: f32, motion: Motion, still: bool) {
    let near = renderer.by_mode([0.0, reach(radius)]);
    let far = center.distance_squared(renderer.camera_pos()) >= near * near;
    let mut put = |mesh: MeshId, cur: Mat4, prev: Option<Mat4>, tint: [f32; 4], center: Vec3, radius: f32| {
        let one = InstanceRaw::new(cur, tint);
        if still {
            renderer.submit_static(mesh, one, center, radius);
        } else if let Some(pm) = prev {
            renderer.submit_moving(mesh, one, pm, center, radius);
        } else {
            renderer.submit(mesh, one, center, radius);
        }
    };
    let Some(c) = of(mesh).filter(|_| !far || motion.flats != 0 || motion.custom) else { return put(mesh, *m, prev_m, tint, center, radius) };
    if !motion.custom { put(c.body, *m, prev_m, tint, center, radius); }
    // The wheels of a track turn with it
    let turning = |a: &Axle, side: f32| match c.belt {
        Some(_) => Motion { roll: (motion.belts[(side > 0.0) as usize] / a.radius) % TAU, ..motion },
        None => motion,
    };
    if let Some(belt) = c.belt {
        for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
            let at = *m * Mat4::from_translation(Vec3::X * side * belt.x);
            let prev_at = prev_m.map(|pm| pm * Mat4::from_translation(Vec3::X * side * belt.x));
            belt.each(motion.belts[k], |l| {
                let cur = at * l;
                put(belt.mesh, cur, prev_at.map(|pa| pa * l), tint, cur.w_axis.truncate(), 0.4);
            });
        }
    }
    for (i,a) in c.axles.iter().enumerate() {
        for side in if a.x == 0.0 { &[1.0f32][..] } else { &[-1.0, 1.0] } {
            let mut local = place(a, *side, turning(a, *side));
            if motion.flats & (1 << (2*i + (*side > 0.0) as usize)) != 0 {
                // Around its own middle, and down to the ground
                let x = Vec3::X * local.w_axis.x;
                local = Mat4::from_translation(x) * Mat4::from_scale(Vec3::new(1.16, 0.72, 1.0)) * Mat4::from_translation(-x) * local;
            }
            local.w_axis.y += motion.sag;
            let w = *m * local;
            let hub = c.hub.map(|x| x * (1.0 - 0.88 * motion.soot));
            put(a.mesh, w, prev_m.map(|pm| pm * local), [hub[0], hub[1], hub[2], 1.0], w.w_axis.truncate(), a.radius * 1.4);
        }
    }
}

/// Turned shape around X, from the inner side to the outer face: (x, radius, color).
fn turned(b: &mut MeshBuilder, rings: &[(f32, f32, Rgb)], segs: usize) {
    let rings: Vec<Ring> = rings.iter().map(|&(x, r, col)| Ring { c: v3(x, 0.0, 0.0), u: Vec3::Y * r, v: Vec3::Z * r, p: 2.0, col }).collect();
    b.loft(&rings, segs, false, false);
}

fn around(a: f32, r: f32, x: f32) -> Vec3 {
    v3(x, a.sin() * r, a.cos() * r)
}

/// Rings of metal seen from outside, from the edge to the middle: (x, radius, color of what follows).
fn face(b: &mut MeshBuilder, rings: &[(f32, f32, Rgb)], segs: usize) {
    for w in rings.windows(2) {
        let ((x0, r0, col), (x1, r1, _)) = (w[0], w[1]);
        for k in 0..segs {
            let (p, q) = (k as f32 / segs as f32 * TAU, (k + 1) as f32 / segs as f32 * TAU);
            // A wall that faces the hub has no side to the outside
            let hint = if r0 - r1 > 0.004 { Vec3::X } else { -around((p + q) * 0.5, 1.0, 0.0) };
            b.quad([around(p, r0, x0), around(q, r0, x0), around(q, r1, x1), around(p, r1, x1)], col, hint);
        }
    }
}

/// Tire of a width `w` with grooves around it, open where the rim of radius `rim` goes.
fn tire(b: &mut MeshBuilder, w: f32, rim: f32, segs: usize) {
    let h = w * 0.5;
    b.mat(MAT_PLAIN);
    let groove = mul_rgb(RUBBER, 0.35);
    turned(b, &[(-h * 0.86, rim, RUBBER), (-h, (rim + R) * 0.5, RUBBER), (-h * 0.86, R * 0.965, RUBBER), (-h * 0.70, R, RUBBER)], segs);
    for (from, to) in [(-0.70f32, -0.28f32), (-0.18, 0.18), (0.28, 0.70)] {
        turned(b, &[(h * from, R, RUBBER), (h * to, R, RUBBER)], segs);
    }
    turned(b, &[(-h * 0.36, R * 0.972, groove), (-h * 0.10, R * 0.972, groove)], segs);
    turned(b, &[(h * 0.10, R * 0.972, groove), (h * 0.36, R * 0.972, groove)], segs);
    turned(b, &[(h * 0.70, R, RUBBER), (h * 0.86, R * 0.965, RUBBER), (h, (rim + R) * 0.5, RUBBER), (h * 0.86, rim, RUBBER)], segs);
    back(b, h, rim);
}

/// Closes the inner side of a wheel.
fn back(b: &mut MeshBuilder, h: f32, rim: f32) {
    b.cyl(v3(-h * 0.80, 0.0, 0.0), v3(-h * 0.76, 0.0, 0.0), rim + 0.01, rim + 0.01, 20, [0.012; 3]);
}

/// Alloy wheel with five pairs of spokes.
pub fn car() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let w = 0.31;
    tire(&mut b, w, 0.335, 24);
    let face = w * 0.5 - 0.012;
    b.mat(MAT_GUNMETAL);
    self::face(&mut b, &[(face - 0.004, 0.340, METAL), (face + 0.010, 0.328, METAL), (face, 0.305, METAL), (face - 0.030, 0.298, mul_rgb(METAL, 0.4))], 24);
    // Drum behind the spokes
    b.mat(MAT_PLAIN);
    b.cyl(v3(face - 0.10, 0.0, 0.0), v3(face - 0.030, 0.0, 0.0), 0.335, 0.335, 20, [0.025; 3]);
    b.mat(MAT_GUNMETAL);
    for k in 0..10 {
        let a = (k / 2) as f32 / 5.0 * TAU + if k % 2 == 0 { -0.17 } else { 0.17 };
        let (p, q) = (around(a, 0.055, face - 0.004), around(a * 1.0, 0.312, face - 0.006));
        b.bx_rot((p + q) * 0.5, v3(0.026, (q - p).length(), 0.036), glam::Quat::from_rotation_arc(Vec3::Y, (q - p).normalize()), METAL);
    }
    b.cyl(v3(face - 0.03, 0.0, 0.0), v3(face + 0.012, 0.0, 0.0), 0.075, 0.062, 14, METAL);
    for k in 0..5 {
        let a = (k as f32 + 0.5) / 5.0 * TAU;
        b.cyl(around(a, 0.048, face), around(a, 0.048, face + 0.018), 0.010, 0.010, 6, mul_rgb(METAL, 0.45));
    }
    b.finish()
}

/// Steel disc with hand holes and a hub that stands out.
fn disc(b: &mut MeshBuilder, x: f32, rim: f32, deep: f32) {
    b.mat(MAT_GUNMETAL);
    face(b, &[(x - 0.004, rim + 0.006, METAL), (x + 0.010, rim - 0.010, METAL), (x - 0.006, rim - 0.030, METAL), (x - deep, rim - 0.050, mul_rgb(METAL, 0.7)), (x - deep, 0.11, mul_rgb(METAL, 0.85))], 24);
    let hub = x - deep;
    b.cyl(v3(hub - 0.02, 0.0, 0.0), v3(hub + deep * 0.55 + 0.012, 0.0, 0.0), 0.112, 0.085, 16, METAL);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        b.mat(MAT_PLAIN);
        b.cyl(around(a, 0.215, hub), around(a, 0.215, hub + 0.004), 0.034, 0.034, 8, [0.010; 3]);
        b.mat(MAT_GUNMETAL);
        let a = a + TAU / 16.0;
        b.cyl(around(a, 0.145, hub), around(a, 0.145, hub + 0.020), 0.012, 0.012, 6, mul_rgb(METAL, 0.5));
    }
}

pub fn truck() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    tire(&mut b, 0.28, 0.315, 24);
    disc(&mut b, 0.13, 0.315, 0.022);
    b.finish()
}

/// The two tires of a rear axle, with a deep disc.
pub fn twin() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    for x in [-0.145f32, 0.145] {
        b.set_xf(Mat4::from_translation(Vec3::X * x));
        tire(&mut b, 0.27, 0.315, 24);
    }
    b.set_xf(Mat4::IDENTITY);
    disc(&mut b, 0.270, 0.315, 0.13);
    b.finish()
}

/// Wide tire with blocks for mud.
pub fn rough() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let w = 0.32;
    let h = w * 0.5;
    turned(&mut b, &[(-h * 0.86, 0.30, RUBBER), (-h, 0.40, RUBBER), (-h * 0.9, R * 0.95, RUBBER), (h * 0.9, R * 0.95, RUBBER), (h, 0.40, RUBBER), (h * 0.86, 0.30, RUBBER)], 24);
    back(&mut b, h, 0.30);
    const BLOCKS: usize = 20;
    for k in 0..BLOCKS {
        for s in [-1.0f32, 1.0] {
            let a = (k as f32 + if s > 0.0 { 0.5 } else { 0.0 }) / BLOCKS as f32 * TAU;
            let q = glam::Quat::from_rotation_x(-a) * glam::Quat::from_rotation_y(s * 0.35);
            b.bx_rot(around(a, R - 0.036, s * h * 0.52), v3(h * 0.98, 0.080, 0.068), q, mul_rgb(RUBBER, 1.25));
        }
    }
    disc(&mut b, h - 0.012, 0.30, 0.022);
    b.finish()
}

/// Wheel of a motorcycle: rim, wire spokes and brake disc.
pub fn bike() -> MeshData {
    let mut b = MeshBuilder::new(MAT_PLAIN);
    let chrome = [0.40, 0.40, 0.41];
    let ring = |r: f32| -> Vec<Vec3> { (0..=28).map(|k| around(k as f32 / 28.0 * TAU, r, 0.0)).collect() };
    b.tube(&ring(R - 0.086), 0.086, 0.086, 10, RUBBER);
    b.mat(MAT_GUNMETAL);
    b.tube(&ring(R - 0.164), 0.028, 0.028, 6, chrome);
    b.cyl(v3(-0.11, 0.0, 0.0), v3(0.11, 0.0, 0.0), 0.070, 0.070, 12, chrome);
    for k in 0..16 {
        let (a, s) = (k as f32 / 16.0 * TAU, if k % 2 == 0 { 1.0 } else { -1.0 });
        b.cyl(around(a, 0.06, s * 0.07), around(a + s * 0.18, R - 0.172, 0.0), 0.0075, 0.0075, 4, chrome);
    }
    b.cyl(v3(0.086, 0.0, 0.0), v3(0.098, 0.0, 0.0), 0.20, 0.20, 20, [0.22, 0.22, 0.23]);
    b.finish()
}

/// Section of a body at `z`: half width and height of its top.
pub type Station = (f32, f32, f32);

/// Body panels with open wheel arches.
pub struct Shell<'a> {
    pub stations: &'a [Station],
    pub sill: f32,
    /// Radius of the shoulder where the sides meet the top.
    pub round: f32,
    /// Middle and radius of each arch: z, y, radius.
    pub arches: &'a [Vec3],
    /// How deep the wells are.
    pub deep: f32,
    pub paint: Rgb,
}

impl Shell<'_> {
    pub fn at(&self, z: f32) -> (f32, f32) {
        let s = self.stations;
        let k = s.iter().rposition(|q| q.0 <= z).unwrap_or(0).min(s.len() - 2);
        let t = ((z - s[k].0) / (s[k + 1].0 - s[k].0)).clamp(0.0, 1.0);
        (s[k].1 + (s[k + 1].1 - s[k].1) * t, s[k].2 + (s[k + 1].2 - s[k].2) * t)
    }

    /// Lower edge of the side at `z`.
    fn edge(&self, z: f32) -> f32 {
        self.arches.iter().fold(self.sill, |low, a| {
            let d = z - a.x;
            if d.abs() > a.z + 1e-4 { low } else { low.max(a.y + (a.z * a.z - d * d).max(0.0).sqrt()) }
        })
    }

    pub fn build(&self, b: &mut MeshBuilder) {
        const ARC: usize = 12;
        let mut cuts: Vec<f32> = self.stations.iter().map(|s| s.0).collect();
        let (first, last) = (cuts[0], cuts[cuts.len() - 1]);
        for a in self.arches {
            cuts.extend((0..=ARC).map(|k| a.x - (k as f32 / ARC as f32 * PI).cos() * a.z));
            cuts.extend([a.x - a.z - 0.004, a.x + a.z + 0.004]);
        }
        cuts.retain(|z| (first..=last).contains(z));
        cuts.sort_by(f32::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
        let rows: Vec<Vec<Vec3>> = cuts
            .iter()
            .map(|&z| {
                let ((w, top), low, r) = (self.at(z), self.edge(z), self.round);
                let mid = low.max(self.sill + (top - self.sill) * 0.35).min(top - r - 0.02);
                let half = [
                    v3(w - 0.030 * (1.0 - (low - self.sill) / (top - self.sill)), low.min(top - r - 0.03), z), v3(w, mid, z), v3(w, top - r - 0.01, z), v3(w - 0.004, top - r, z),
                    v3(w - r * 0.29, top - r * 0.29, z), v3(w - r, top, z), v3(w - r - 0.02, top + 0.002, z),
                ];
                let crown = v3(0.0, top + 0.012, z);
                half.iter().copied().chain([crown]).chain(half.iter().rev().map(|p| v3(-p.x, p.y, p.z))).collect()
            })
            .collect();
        b.skin(&rows, false, false, self.paint);
        for (row, n) in [(&rows[0], Vec3::NEG_Z), (&rows[rows.len() - 1], Vec3::Z)] {
            let mid = v3(0.0, (self.sill + row[7].y) * 0.5, row[0].z);
            for k in 0..row.len() {
                b.tri(mid, row[k], row[(k + 1) % row.len()], self.paint, n);
            }
        }
        let mat = MAT_PLAIN;
        b.mat(mat);
        for a in self.arches {
            let w = self.at(a.x).0;
            let from = ((self.sill - a.y) / a.z).clamp(-1.0, 1.0).asin();
            let p = |k: usize, x: f32| {
                let t = from + (PI - 2.0 * from) * k as f32 / ARC as f32;
                v3(x, a.y + t.sin() * a.z, a.x + t.cos() * a.z)
            };
            for s in [-1.0f32, 1.0] {
                let (out, inner) = (s * (w - 0.004), s * (w - self.deep));
                let c = v3(inner, a.y, a.x);
                for k in 0..ARC {
                    let (m, n) = (p(k, inner), p(k + 1, inner));
                    b.quad([p(k, out), p(k + 1, out), n, m], [0.010; 3], c - m);
                    b.tri(c, m, n, [0.008; 3], v3(s, 0.0, 0.0));
                }
            }
        }
        // Floor, so that nobody sees through it
        let steps: Vec<f32> = cuts.iter().copied().step_by(4).chain([last]).collect();
        for z in steps.windows(2) {
            let half = |z: f32| self.at(z).0 - self.deep;
            b.quad([v3(-half(z[0]), self.sill, z[0]), v3(half(z[0]), self.sill, z[0]), v3(half(z[1]), self.sill, z[1]), v3(-half(z[1]), self.sill, z[1])], [0.012; 3], Vec3::NEG_Y);
        }
        b.mat(MAT_PAINT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{build_all_meshes, raw};

    pub fn bounds(m: &MeshData) -> (Vec3, Vec3) {
        let p = || m.vertices.iter().map(|v| Vec3::from_array(v.position));
        (p().fold(Vec3::splat(f32::MAX), Vec3::min), p().fold(Vec3::splat(f32::MIN), Vec3::max))
    }

    fn all() -> impl Iterator<Item = (MeshId, &'static Chassis)> {
        WHOLE.into_iter().map(|m| (m, of(m).unwrap()))
    }

    /// Whoever sees both must not notice when one takes the place of the other.
    #[test]
    fn the_pieces_take_the_room_of_the_whole_model() {
        for (mesh, c) in all() {
            let whole = bounds(&raw(mesh as usize));
            let (mut lo, mut hi) = bounds(&raw(c.body as usize));
            for a in c.axles {
                let wheel = raw(a.mesh as usize);
                for side in [-1.0, 1.0] {
                    let m = place(a, side, Motion::default());
                    for v in &wheel.vertices {
                        let p = m.transform_point3(Vec3::from_array(v.position));
                        (lo, hi) = (lo.min(p), hi.max(p));
                    }
                }
            }
            if let Some(belt) = c.belt {
                let link = raw(belt.mesh as usize);
                belt.each(0.3, |l| link.vertices.iter().for_each(|v| {
                    let p = l.transform_point3(Vec3::from_array(v.position));
                    (lo, hi) = (lo.min(p + Vec3::NEG_X * belt.x), hi.max(p + Vec3::X * belt.x));
                }));
            }
            println!("{mesh:?}: {lo:.2} {hi:.2}, whole {:.2} {:.2}", whole.0, whole.1);
            // The gun of the wreck does not hang as in the simple model
            assert!(c.axles.is_empty() || (lo - whole.0).abs().max_element() < 0.16 && (hi - whole.1).abs().max_element() < 0.16, "{mesh:?}");
            assert!(c.axles.is_empty() || lo.y.abs() < 0.03, "{mesh:?} does not stand on its wheels: {}", lo.y);
        }
    }

    /// Rolling forward the top of the wheel goes forward, on both sides, and to the left it steers left.
    #[test]
    fn wheels_roll_and_steer_the_right_way() {
        let a = axle(MeshId::WheelCar, 0.9, 1.5, 0.35, true);
        for side in [-1.0f32, 1.0] {
            let rest = place(&a, side, Motion::default());
            let top = rest.inverse().transform_point3(Vec3::new(side * 0.9, 0.70, 1.5));
            assert!(place(&a, side, Motion { roll: 0.3, ..Default::default() }).transform_point3(top).z > 1.55);
            let nose = rest.inverse().transform_point3(Vec3::new(side * 0.9, 0.35, 1.85));
            assert!(place(&a, side, Motion { steer: 0.3, ..Default::default() }).transform_point3(nose).x > side * 0.9 + 0.05);
            // The face looks out
            assert!((rest.transform_vector3(Vec3::X).x * side) > 0.5);
        }
        // One whole turn for each circumference
        let round = TAU * 0.35;
        assert!((rolled(MeshId::Saloon, 1.0, 0.0, round * 1.25) - TAU * 0.25).abs() < 1e-3);
        assert!((rolled(MeshId::Saloon, 2.0, 0.0, round) - PI).abs() < 1e-3);
        assert_eq!(rolled(MeshId::Crate, 1.0, 0.5, 3.0), 0.5);
    }

    /// The links touch the ground without sliding, at the same distance from one to the next.
    #[test]
    fn the_links_stay_on_the_ground_while_the_tank_moves() {
        for belt in [&super::super::tank::BELT, &super::super::sherman::BELT] {
            let at = |far: f32| {
                let mut out = Vec::new();
                belt.each(far, |m| out.push(m.w_axis.truncate()));
                out
            };
            let rest = at(0.0);
            assert_eq!(rest.len(), belt.links);
            let gaps: Vec<f32> = (0..belt.links).map(|k| rest[k].distance(rest[(k + 1) % belt.links])).collect();
            let (least, most) = gaps.iter().fold((f32::MAX, 0.0f32), |(l, h), g| (l.min(*g), h.max(*g)));
            assert!(most < 0.22 && least > most * 0.93, "{least} to {most}");
            // One in the middle of the lower stretch, seen from the ground
            let far = most * 0.4;
            let low = |v: &[Vec3]| *v.iter().filter(|p| p.y < 0.1).min_by(|a, b| a.z.abs().total_cmp(&b.z.abs())).unwrap();
            let was = low(&rest);
            assert!(at(far).iter().any(|p| (p.z + far - was.z).abs() < 1e-3 && (p.y - was.y).abs() < 1e-3));
            assert!(was.y > 0.0 && was.y < 0.06, "{was}");
        }
    }

    /// The panels face outside, or one would see through them.
    #[test]
    fn the_panels_look_out() {
        let shell = Shell { stations: &[(-2.0, 0.9, 1.0), (0.0, 1.0, 1.1), (2.0, 0.9, 0.9)], sill: 0.3, round: 0.1, arches: &[v3(1.2, 0.36, 0.42)], deep: 0.3, paint: [1.0; 3] };
        let mut b = MeshBuilder::new(MAT_PAINT);
        shell.build(&mut b);
        let m = b.finish_raw();
        // Signed volume of the panels alone: the wells are plain
        let volume: f32 = m.indices.chunks(3).filter(|t| m.vertices[t[0] as usize].color[3] == MAT_PAINT).map(|t| {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from_array(m.vertices[i as usize].position) - v3(0.0, 0.6, 0.0));
            a.dot(b.cross(c)) / 6.0
        }).sum();
        assert!(volume > 2.0, "{volume}");
    }

    #[test]
    fn pieces_keep_to_their_budget() {
        let meshes = build_all_meshes();
        let tris = |m: MeshId| meshes[m as usize].lods[0].range.len() / 3;
        for wheel in [MeshId::WheelCar, MeshId::WheelTruck, MeshId::WheelTwin, MeshId::WheelRough, MeshId::WheelBike] {
            let levels: Vec<usize> = meshes[wheel as usize].lods.iter().map(|l| l.range.len() / 3).collect();
            println!("{wheel:?}: {levels:?}");
            assert!(levels[0] <= 2000 && levels.last().unwrap() * 2 < levels[0], "{wheel:?}: {levels:?}");
        }
        for (mesh, c) in all() {
            let levels: Vec<usize> = meshes[c.body as usize].lods.iter().map(|l| l.range.len() / 3).collect();
            println!("{:?}: {levels:?}, whole {}", c.body, tris(mesh));
            assert!(levels[0] <= 9000 && levels.last().unwrap() * 3 < levels[0], "{:?}: {levels:?}", c.body);
        }
    }
}
