//! Motorcycles, cars and trucks: how they roll and turn, how they take a car that was parked in the
//! street, and how they drive themselves along the paths of the soldiers.

use super::*;
use crate::game::models::chassis::{self, Motion};
use crate::game::world::Spot;
use wiel_engine::math::Aabb;

const CAR_SEATS: [Vec3; 3] = [Vec3::new(-0.45, 0.3, 0.3), Vec3::new(0.45, 0.3, -0.8), Vec3::new(-0.45, 0.3, -0.8)];
const VAN_SEATS: [Vec3; 5] = [Vec3::new(-0.45, 0.6, 1.6), Vec3::new(0.45, 0.6, 0.0), Vec3::new(-0.45, 0.6, 0.0), Vec3::new(0.45, 0.6, -1.4), Vec3::new(-0.45, 0.6, -1.4)];
const TRUCK_SEATS: [Vec3; 9] = [
    Vec3::new(-0.6, 1.2, 2.4), Vec3::new(0.6, 1.2, 0.4), Vec3::new(-0.6, 1.2, 0.4), Vec3::new(0.6, 1.2, -0.8), Vec3::new(-0.6, 1.2, -0.8),
    Vec3::new(0.6, 1.2, -2.0), Vec3::new(-0.6, 1.2, -2.0), Vec3::new(0.6, 1.2, -3.2), Vec3::new(-0.6, 1.2, -3.2),
];
/// Behind the rider, who sits at `helm`.
const PILLION: [Vec3; 1] = [Vec3::new(0.0, 0.84, -0.52)];

const WHEELS: Spec = Spec {
    name: "CAR", speed: 31.0, back: 8.0, strafe: 0.0, turn: 0.62, climb: 0.0, agility: 7.5, room: 4.6, clearance: 0.0,
    body: (1.07, -2.9, 2.9), pick: (0.85, 2.6), seats: &CAR_SEATS, helm: Vec3::new(0.35, 1.72, 0.75), ride: Ride::Inside,
};
pub const CAR: Spec = WHEELS;
pub const MOTORCYCLE: Spec = Spec {
    name: "MOTORCYCLE", speed: 40.0, back: 2.0, turn: 0.70, agility: 11.0, room: 2.6,
    body: (0.36, -1.05, 1.05), pick: (0.6, 1.3), seats: &PILLION, helm: Vec3::new(0.0, 0.80, -0.14), ride: Ride::Sitting, ..WHEELS
};
pub const HATCHBACK: Spec = Spec { name: "HATCHBACK", speed: 29.0, agility: 7.0, room: 4.0, body: (0.99, -2.3, 2.3), pick: (0.82, 2.3), helm: Vec3::new(0.35, 1.66, 0.45), ..WHEELS };
pub const SUV: Spec = Spec { name: "SUV", speed: 30.0, agility: 6.8, body: (1.08, -2.68, 2.68), pick: (1.0, 2.6), helm: Vec3::new(0.38, 1.98, 0.65), ..WHEELS };
pub const PANEL_VAN: Spec = Spec { name: "VAN", speed: 26.0, agility: 5.2, room: 5.0, body: (1.09, -2.9, 2.9), pick: (1.18, 2.9), seats: &VAN_SEATS, helm: Vec3::new(0.40, 2.05, 1.45), ..WHEELS };
pub const VAN: Spec = Spec { name: "AMBULANCE", speed: 27.0, agility: 5.5, room: 5.2, body: (1.22, -3.4, 3.4), pick: (1.5, 3.2), seats: &VAN_SEATS, helm: Vec3::new(0.4, 2.15, 2.3), ..WHEELS };
pub const HUMVEE: Spec = Spec { name: "HUMVEE", speed: 26.0, agility: 6.0, body: (1.24, -2.64, 2.64), pick: (1.1, 2.7), helm: Vec3::new(0.45, 1.95, 1.0), ..WHEELS };
pub const TRUCK: Spec = Spec { name: "TRUCK", speed: 21.0, back: 5.0, turn: 0.55, agility: 3.2, room: 6.6, body: (1.33, -4.15, 4.15), pick: (1.7, 4.0), seats: &TRUCK_SEATS, helm: Vec3::new(0.5, 2.75, 3.6), ..WHEELS };
pub const SCHOOL_BUS: Spec = Spec { name: "SCHOOL BUS", speed: 22.0, back: 5.0, turn: 0.55, agility: 3.0, room: 7.0, body: (1.27, -4.95, 4.95), pick: (1.6, 4.6), seats: &TRUCK_SEATS, helm: Vec3::new(0.5, 2.5, 3.0), ..WHEELS };
pub const BUS: Spec = Spec { name: "BUS", speed: 21.0, back: 5.0, turn: 0.55, agility: 2.8, room: 8.0, body: (1.50, -6.2, 6.2), pick: (1.8, 5.4), seats: &TRUCK_SEATS, helm: Vec3::new(0.5, 2.6, 6.3), ..WHEELS };
/// On tracks: slow, and it turns almost on the spot.
pub const DOZER: Spec = Spec { name: "BULLDOZER", speed: 8.0, back: 4.5, turn: 1.12, agility: 3.0, room: 4.4, body: (1.66, -2.45, 2.70), pick: (1.4, 2.8), seats: &[], helm: Vec3::new(0.0, 2.35, -0.32), ..WHEELS };

pub const EARTHMOVER: Spec = Spec { name: "BULLDOZER", speed: 10.0, back: 5.5, turn: 0.85, agility: 3.4, room: 6.0, body: (1.72, -2.6, 3.0), pick: (1.6, 3.2), helm: Vec3::new(0.0, 2.6, -0.4), ..WHEELS };
pub const ROVER: Spec = Spec { name: "ROVER", speed: 29.0, agility: 7.0, body: (1.48, -2.5, 2.45), pick: (1.25, 2.8), helm: Vec3::new(0.4, 2.1, 0.6), ..WHEELS };
pub const APC: Spec = Spec { name: "ARMORED APC", speed: 21.0, back: 7.0, turn: 0.60, agility: 4.2, room: 6.6, body: (1.56, -4.0, 3.95), pick: (1.4, 4.0), seats: &TRUCK_SEATS, helm: Vec3::new(0.0, 2.45, 2.6), ..WHEELS };
pub const TANK: Spec = Spec { name: "BATTLE TANK", speed: 17.0, back: 7.0, turn: 0.60, agility: 3.2, room: 7.0, body: (1.84, -3.8, 3.8), pick: (1.25, 4.0), seats: &TRUCK_SEATS, helm: Vec3::new(0.0, 2.75, -0.4), ..WHEELS };
pub const MEDIUM_TANK: Spec = Spec { name: "MEDIUM TANK", speed: 12.0, back: 4.0, turn: 0.60, agility: 2.8, room: 6.0, body: (1.32, -2.95, 2.95), pick: (1.35, 3.3), seats: &TRUCK_SEATS, helm: Vec3::new(-0.36, 2.95, -0.05), ..WHEELS };

/// Fuel burnt per second at full throttle, as a part of the tank: ten minutes. Jerry cans fill it.
pub(super) const BURN: f32 = 1.0 / 600.0;
/// Vehicles taken from the street that stay where they were left. Then the farthest one goes.
const LEFT_BEHIND: usize = 32;

impl VehicleKind {
    /// The kind of a model that stands in the streets, if it can be driven.
    pub fn of(mesh: MeshId) -> Option<Self> {
        Some(match mesh {
            MeshId::Motorcycle | MeshId::MotorcycleBlack => Self::Motorcycle,
            MeshId::Sedan | MeshId::Taxi | MeshId::Saloon | MeshId::Cab | MeshId::Pickup | MeshId::PoliceCruiser | MeshId::PatrolCar => Self::Car,
            MeshId::Hatchback => Self::Hatchback,
            MeshId::Suv => Self::Suv,
            MeshId::PanelVan => Self::PanelVan,
            MeshId::Ambulance => Self::Van,
            MeshId::Humvee => Self::Humvee,
            MeshId::CargoTruck | MeshId::BoxTruck => Self::Truck,
            MeshId::SchoolBus => Self::SchoolBus,
            MeshId::Dozer => Self::Earthmover,
            MeshId::Rover => Self::Rover,
            MeshId::Apc => Self::Apc,
            MeshId::Tank => Self::Tank,
            MeshId::MediumTank => Self::MediumTank,
            MeshId::Bus | MeshId::FireTruck => Self::Bus,
            MeshId::Bulldozer => Self::Dozer,
            _ => return None,
        })
    }

    /// Half width, tail and nose, and height.
    pub fn shape(self) -> ((f32, f32, f32), f32) {
        (self.spec().body, self.spec().pick.0 * 1.9)
    }

    pub fn rolls(self) -> bool {
        !self.flies() && self != Self::Boat
    }

    /// Share of a shot or a blow that reaches whoever drives.
    pub fn armor(self) -> f32 {
        match self { Self::Tank | Self::MediumTank => 0.1, Self::Humvee | Self::Apc => 0.32, _ => 1.0 }
    }

    /// The driver sits in the open.
    pub fn shows_driver(self) -> bool {
        matches!(self, Self::Boat | Self::Motorcycle)
    }
}

/// Height of a car along its length: trunk, roof and hood. None for what is as flat as its box.
pub fn profile(mesh: MeshId, scale: f32, z: f32) -> Option<f32> {
    // Where the cabin starts and ends, below and above; height of the hood, and of the roof over it
    let ([back, rear, front, base], low, rise) = match mesh {
        MeshId::Hatchback => ([-1.95f32, -1.62, 0.22, 1.05], 0.97, 0.48),
        MeshId::Suv => ([-2.30, -2.04, 0.42, 1.18], 1.11, 0.63),
        MeshId::PanelVan => ([-2.60, -2.50, 1.10, 2.02], 1.10, 0.94),
        MeshId::Pickup => ([-0.42, -0.28, 0.50, 1.22], 0.99, 0.53),
        MeshId::Saloon | MeshId::Cab | MeshId::PoliceCruiser | MeshId::PatrolCar | MeshId::Sedan | MeshId::Taxi => ([-1.95, -1.15, 0.42, 1.28], 0.99, 0.53),
        _ => return None,
    };
    let z = z / scale;
    let up = ((z - back) / (rear - back)).min((base - z) / (base - front)).clamp(0.0, 1.0);
    Some((low + rise * up) * scale)
}

/// Something with wheels that stands in the street, ready to be driven.
pub struct Parked {
    pub mesh: MeshId,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub tint: [f32; 4],
    pub spot: Spot,
}

impl Parked {
    pub fn name(&self) -> &'static str {
        Vehicle::from_parked(self).map_or("", |v| v.name())
    }
}

/// Middle and size of its tail lamps, before scaling: one on each side, or a single one at x = 0.
fn tail_lamps(mesh: MeshId) -> (Vec3, Vec3) {
    match mesh {
        MeshId::Motorcycle | MeshId::MotorcycleBlack => (Vec3::new(0.0, 0.76, -0.86), Vec3::new(0.12, 0.055, 0.02)),
        MeshId::Sedan | MeshId::Taxi => (Vec3::new(0.70, 0.76, -2.28), Vec3::new(0.32, 0.12, 0.02)),
        MeshId::Hatchback => (Vec3::new(0.655, 0.80, -2.065), Vec3::new(0.17, 0.27, 0.02)),
        MeshId::Suv => (Vec3::new(0.75, 0.90, -2.395), Vec3::new(0.14, 0.36, 0.02)),
        MeshId::PanelVan => (Vec3::new(0.84, 1.02, -2.615), Vec3::new(0.12, 0.40, 0.02)),
        MeshId::Ambulance => (Vec3::new(0.92, 0.75, -3.02), Vec3::new(0.20, 0.32, 0.02)),
        MeshId::Humvee => (Vec3::new(0.80, 0.80, -2.24), Vec3::new(0.19, 0.11, 0.02)),
        MeshId::Dozer => (Vec3::new(0.95, 1.50, -2.70), Vec3::new(0.20, 0.12, 0.02)),
        MeshId::Rover => (Vec3::new(0.62, 1.12, -2.50), Vec3::new(0.24, 0.10, 0.02)),
        MeshId::Apc => (Vec3::new(1.02, 1.90, -3.98), Vec3::new(0.20, 0.14, 0.02)),
        MeshId::Tank => (Vec3::new(0.95, 1.22, -3.83), Vec3::new(0.19, 0.11, 0.02)),
        MeshId::MediumTank => (Vec3::new(0.98, 1.46, -2.83), Vec3::new(0.15, 0.09, 0.02)),
        MeshId::CargoTruck => (Vec3::new(1.00, 1.38, -3.92), Vec3::new(0.26, 0.14, 0.03)),
        MeshId::SchoolBus => (Vec3::new(0.98, 1.05, -4.84), Vec3::new(0.24, 0.24, 0.02)),
        MeshId::BoxTruck => (Vec3::new(0.92, 0.84, -3.92), Vec3::new(0.24, 0.24, 0.02)),
        MeshId::Bus => (Vec3::new(1.25, 1.05, -6.31), Vec3::new(0.26, 0.46, 0.02)),
        MeshId::Bulldozer => (Vec3::new(0.60, 1.25, -2.46), Vec3::new(0.16, 0.12, 0.02)),
        MeshId::FireTruck => (Vec3::new(1.15, 1.10, -5.26), Vec3::new(0.31, 0.46, 0.02)),
        _ => (Vec3::new(0.66, 0.72, -2.65), Vec3::new(0.39, 0.16, 0.02)),
    }
}

/// Lit tail lamps of a vehicle with the matrix `m`, and their glow on the road.
pub fn draw_tail_lamps(renderer: &mut Renderer, mesh: MeshId, m: &Mat4) {
    let (at, size) = tail_lamps(mesh);
    for s in if at.x == 0.0 { &[1.0f32][..] } else { &[-1.0, 1.0] } {
        let lamp = *m * Mat4::from_translation(at * Vec3::new(*s, 1.0, 1.0)) * Mat4::from_scale(size);
        renderer.submit(MeshId::Box, InstanceRaw::new(lamp, [1.0, 0.012, 0.008, 2.0]), lamp.w_axis.truncate(), 0.5);
    }
}

impl Vehicle {
    pub fn roof(&self) -> f32 {
        self.spec().pick.0 * 1.9
    }

    pub fn half_width(&self) -> f32 {
        self.spec().body.0
    }

    /// Model and scale.
    pub(super) fn model(&self) -> (MeshId, f32) {
        (self.look.0, self.look.1)
    }

    pub(in crate::game) fn from_parked(p: &Parked) -> Option<Self> {
        let mut v = Self::new(VehicleKind::of(p.mesh)?, Vec2::new(p.pos.x, p.pos.z), p.yaw);
        // Nobody drives with the door open.
        let mesh = if p.mesh == MeshId::PoliceCruiser { MeshId::PatrolCar } else { p.mesh };
        v.look = (mesh, p.scale, p.tint);
        Some(v)
    }

    pub(super) fn wheels_name(&self) -> &'static str {
        match self.look.0 {
            MeshId::Taxi | MeshId::Cab => "TAXI",
            MeshId::PatrolCar | MeshId::PoliceCruiser => "PATROL CAR",
            MeshId::Pickup => "PICKUP",
            MeshId::FireTruck => "FIRE TRUCK",
            _ => self.spec().name,
        }
    }

    /// Nose of the vehicle, where its lights are, and where they point.
    pub fn headlight(&self) -> (Vec3, Vec3) {
        let rot = self.rotation();
        let (_, _, front) = self.spec().body;
        (self.pos + rot * Vec3::new(0.0, 0.85, front + 0.1), rot * Vec3::new(0.0, -0.07, 1.0).normalize())
    }

    pub(super) fn roll_on(&mut self, dt: f32, driven: Option<Controls>, world: &World) {
        if self.tip.over {
            self.step_rollover(dt, world);
            return;
        }
        if self.founder(dt) {
            return;
        }
        let spec = self.spec();
        let c = driven.unwrap_or_default();
        let mut ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let mut along = Vec2::new(self.vel.x, self.vel.z).dot(ahead);
        let work = if driven.is_some() { 0.30 + 0.70 * (along.abs() / spec.speed).min(1.0).max(c.forward.abs() * 0.5) } else { 0.0 };
        self.power += (work - self.power) * (1.0 - (-3.0 * dt).exp());

        // The red lights: on the brake and in reverse.
        self.braking = driven.is_some() && (c.lift > 0.0 || c.forward < 0.0 || c.forward * along < -0.2);

        // Pulls less the faster it goes; against the way it moves, the pedal is the brake.
        const BRAKES: f32 = 13.0;
        let stop = |v: f32, by: f32| v.signum() * (v.abs() - by * dt).max(0.0);
        along = if driven.is_none() || c.lift > 0.0 {
            stop(along, BRAKES)
        } else if c.forward * along < -0.2 {
            stop(along, BRAKES * c.forward.abs())
        } else if c.forward != 0.0 {
            let top = self.mobility() * c.forward * if c.forward > 0.0 { spec.speed } else { spec.back };
            let gain = self.mobility() * spec.agility * c.forward.signum() * (1.0 - along / top).clamp(-1.0, 1.0);
            along + gain * dt
        } else {
            stop(along, 1.6 + 0.02 * along.abs())
        };

        // At speed the wheels turn less, or the slightest touch would throw it across the street.
        let grip = 1.0 / (1.0 + (along / 11.0).powi(2));
        self.steer += (self.mobility().sqrt() * c.turn * spec.turn * grip - self.steer) * (1.0 - (-6.0 * dt).exp());
        let (half, back, front) = spec.body;
        let base = (front - back) * 0.62;
        let turn = along * self.steer.tan() / base;
        self.yaw += turn * dt;
        ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());

        // Small steps, so nothing thin is jumped over.
        let far = along * dt;
        let steps = (far.abs() / (half * 0.7)).ceil().max(1.0);
        let mut at = self.xz();
        for _ in 0..steps as usize {
            at += ahead * far / steps;
            for k in 0..5 {
                let reach = back + half + (front - back - 2.0 * half) * k as f32 / 4.0;
                let p = at + ahead * reach;
                let push = world.hold(p, half, self.pos) - p;
                (at, along) = self.bump(at, ahead, along, reach, push);
            }
        }
        self.vel = Vec3::new(ahead.x, 0.0, ahead.y) * along;
        self.spin = chassis::rolled(self.look.0, self.look.1, self.spin, far);
        // In a turn the track of the inner side runs less
        let apart = half * 0.8 * turn * dt;
        self.belts = [self.belts[0] + far + apart, self.belts[1] + far - apart];

        let ground = |z: f32| world.road(at + ahead * z, self.pos);
        let (rear, nose) = (ground(back * 0.6), ground(front * 0.6));
        let left_dir = Vec2::new(ahead.y, -ahead.x);
        let (left_y, right_y) = (world.road(at + left_dir * half, self.pos), world.road(at - left_dir * half, self.pos));
        let slope_roll = (left_y - right_y).atan2(2.0 * half);
        let ease = 1.0 - (-12.0 * dt).exp();
        let y = (rear + nose) * 0.5;
        self.pos = Vec3::new(at.x, self.pos.y + (y - self.pos.y) * ease, at.y);
        self.pitch += ((rear - nose).atan2((front - back) * 0.6) - self.pitch) * ease;
        if self.check_tip_drive(dt, along, turn, slope_roll) {
            self.step_rollover(dt, world);
            return;
        }
        // A motorcycle leans into the turn; the rest, a little to the outside, plus ground slope.
        let side = along * turn / 9.8;
        let lean = if self.kind == VehicleKind::Motorcycle { -side.atan().clamp(-0.75, 0.75) } else { (side * 0.045).clamp(-0.06, 0.06) };
        self.roll += ((slope_roll + lean) - self.roll) * (1.0 - (-7.0 * dt).exp());
    }

    /// Kilos, about those of the real ones.
    pub fn kilos(&self) -> f32 {
        use VehicleKind::*;
        match self.kind {
            Motorcycle => 250.0,
            Car | Hatchback | Rover => 1500.0,
            Suv | Van | PanelVan => 2300.0,
            Humvee => 3500.0,
            Truck | Bus | SchoolBus => 11_000.0,
            Dozer | Earthmover | Apc => 18_000.0,
            MediumTank => 33_000.0,
            Tank => 60_000.0,
            BlackHawk | LittleBird | Osprey | Dropship | Boat => 6000.0,
        }
    }

    /// Goes to the bottom when the ice under its middle opens. Returns whether it is in the water.
    pub(super) fn founder(&mut self, dt: f32) -> bool {
        use crate::game::models::{ice, relief};
        if self.sunk == 0.0 && !relief::is_hole(self.pos.x, self.pos.z) {
            return false;
        }
        let deep = -ice::bed(self.pos.x, self.pos.z);
        // It floats for a moment, with the nose going down first
        self.sunk = (self.sunk + dt * (0.35 + 0.5 * self.sunk.min(1.0))).min(deep.max(0.2));
        self.vel *= (-3.0 * dt).exp();
        self.pos += self.vel * dt;
        self.pos.y = -self.sunk;
        let way = (self.sunk / deep.max(0.2)).min(1.0);
        self.pitch = 0.36 * (way * std::f32::consts::PI).sin() + 0.06 * way;
        self.roll = 0.10 * way;
        (self.power, self.order, self.braking, self.selected) = (0.0, None, false, false);
        true
    }

    /// Something pushes the hull `reach` meters ahead of its middle: it gives way, turns with the
    /// push and loses the speed that went against it.
    fn bump(&mut self, at: Vec2, ahead: Vec2, along: f32, reach: f32, push: Vec2) -> (Vec2, f32) {
        if push.length_squared() < 1e-8 {
            return (at, along);
        }
        let n = push.normalize();
        self.yaw += (reach * (ahead.y * push.x - ahead.x * push.y) * 0.12).clamp(-0.05, 0.05);
        let against = (n.dot(ahead) * along.signum()).min(0.0);
        (at + push, along * (1.0 + against))
    }

    /// Angle to turn to follow `heading`. The paths are made for people: between them and the nose it
    /// picks the closest direction where the whole width fits, past what stands or comes.
    fn open_way(&self, left: f32, world: &World, me: usize) -> f32 {
        let want = wrap(self.heading.x.atan2(self.heading.y) - self.yaw);
        if want.abs() > 1.6 {
            return want;
        }
        let (half, _, front) = self.spec().body;
        let far = (front + 9.0).min(left);
        let mut best = (f32::MAX, want);
        for k in -6..=6 {
            let off = want + k as f32 * 0.17;
            let dir = Vec2::from_angle(-off).rotate(Vec2::new(self.yaw.sin(), self.yaw.cos()));
            // How far it gets before touching something
            let mut free = half;
            let open = |p: Vec2, s: f32| world.resolve_circle(p, half + 0.25).distance_squared(p) < 1e-4 && !self.meets(p, s, world, me);
            while free < far && open(self.xz() + dir * free, free) {
                free += half + 0.4;
            }
            let cost = (k as f32 * 0.17).abs() + 0.2 * off.abs() + 2.5 * (1.0 - (free / far).min(1.0));
            if cost < best.0 {
                best = (cost, off);
            }
        }
        best.1
    }

    /// Some other vehicle will be at `p`, `s` meters ahead, when this one gets there.
    fn meets(&self, p: Vec2, s: f32, world: &World, me: usize) -> bool {
        let t = (s / self.speed().max(5.0)).min(2.5);
        world.hulls.iter().any(|h| h.owner != Owner::Vehicle(me) && !self.in_line(h) && h.xz().distance_squared(p) < 900.0 && h.gap(p - h.vel * t) < self.half_width() + 0.45)
    }

    /// Behind those who wait for a light it waits too, but not next to them.
    fn in_line(&self, h: &crate::game::world::hull::Hull) -> bool {
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        h.queued && h.ahead().dot(ahead) > 0.5 && (h.xz() - self.xz()).dot(ahead) > self.spec().body.2 + h.front * 0.5
    }

    /// Distance to who is right in front, vehicle or person, and how fast it goes the same way.
    fn in_front(&self, world: &World, me: usize) -> Option<(f32, f32, bool)> {
        let (half, _, front) = self.spec().body;
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let bend = Vec2::new(ahead.y, -ahead.x) * self.steer * 0.09;
        let far = front + 4.0 + self.speed() * 1.6;
        let mut s = front;
        while s < far {
            let p = self.xz() + ahead * s + bend * s * s * 0.5;
            if let Some(h) = world.hulls.iter().find(|h| h.owner != Owner::Vehicle(me) && h.gap(p) < half + 0.15) {
                return Some((s - front, h.vel.dot(ahead).max(0.0), self.in_line(h)));
            }
            if world.people.iter().any(|q| q.distance_squared(p) < (half + 0.6) * (half + 0.6)) {
                return Some((s - front, 0.0, false));
            }
            s += 1.1;
        }
        None
    }

    /// Another vehicle is right behind, where this one would back off to.
    fn behind(&self, world: &World, me: usize) -> bool {
        let (half, back, _) = self.spec().body;
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let tail = self.xz() + ahead * (back + half - 0.9);
        world.hulls.iter().any(|h| h.owner != Owner::Vehicle(me) && (h.xz() - self.xz()).dot(ahead) < 0.0 && h.gap(tail) < half)
    }

    /// Controls to follow `heading`, the way that the paths give to the goal. It always travels nose
    /// first: to turn around it drives in a circle, and backs up a few meters only when something is
    /// in the way or the goal is too close to turn toward it.
    pub(super) fn chauffeur(&mut self, dt: f32, world: &World, me: usize) -> Controls {
        let Some(o) = self.order else { return Controls::default() };
        let left = self.xz().distance(o.goal);
        // Blocked for too long: that is as far as it gets.
        if left < 2.5 || self.tries > 14 || left < 9.0 && self.tries > 3 {
            (self.order, self.tries, self.stuck) = (None, 0, 0.0);
            return Controls::default();
        }
        let ahead = Vec2::new(self.yaw.sin(), self.yaw.cos());
        let along = Vec2::new(self.vel.x, self.vel.z).dot(ahead);
        let off = self.open_way(left, world, me);
        // With the goal behind, either side is as good: it keeps the one it began with.
        if off.abs() < 2.4 || self.side == 0.0 {
            self.side = 1f32.copysign(off);
        }
        if self.stuck < 0.0 && self.behind(world, me) {
            // Somebody came close behind: it goes no further back
            self.stuck = 0.0;
            return Controls { lift: 1.0, ..Default::default() };
        }
        if self.stuck < 0.0 {
            // Backing off with the nose toward the way out
            let aligned = off.abs() < 0.35;
            self.stuck = if aligned && self.stuck > -0.7 { 0.0 } else { (self.stuck + dt).min(0.0) };
            // Caught by a corner of the body: loose to one side, and then to the other
            let turn = if !aligned { -self.side } else if self.tries % 2 == 0 { 0.8 } else { -0.8 };
            return Controls { forward: if along > -2.6 { -0.7 } else { 0.0 }, turn, ..Default::default() };
        }
        let before = self.in_front(world, me);
        // Waiting for somebody is not being stuck, at least for a while.
        let pace = before.filter(|f| f.0 < 4.0).map_or(1.0, |f| if f.2 { 0.04 } else { 0.22 });
        self.stuck = if along < 0.6 { self.stuck + dt * pace } else { 0.0 };
        if along > 5.0 {
            self.tries = 0;
        }
        // Inside its turning circle there is no way to reach the goal going forward.
        let (_, back, front) = self.spec().body;
        let radius = (front - back) * 0.62 / self.spec().turn.tan();
        let middle = self.xz() + Vec2::new(ahead.y, -ahead.x) * radius * self.side;
        let inside = off.abs() > 0.5 && middle.distance(o.goal) < radius - 1.0;
        if self.stuck > if off.abs() > 0.8 { 0.7 } else { 1.3 } || inside && along < 3.0 {
            self.tries += 1;
            self.stuck = -1.8;
        }
        // Slow enough to stop at the goal and to make the turn.
        let want = (left * 0.7).min(13.0) * (1.15 - off.abs()).clamp(0.22, 1.0);
        let mut forward = ((want.max(2.0) - along) * 0.5).clamp(-0.6, 1.0);
        if let Some((gap, pace, _)) = before {
            let safe = pace + (9.0 * (gap - 1.2).max(0.0)).sqrt();
            forward = forward.min((safe - along).clamp(-1.0, 1.0));
            if safe < 0.5 && along < 0.4 {
                return Controls { lift: 1.0, ..Default::default() };
            }
        }
        let turn = if off.abs() > 1.0 { self.side } else { (off * 2.2).clamp(-1.0, 1.0) };
        Controls { forward, turn, ..Default::default() }
    }

    /// Where the hull pushes somebody at `p`, on the ground plane.
    pub(super) fn hull(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        let (center, (half, back, front), _, _) = self.hull_box();
        let d3 = Quat::from_rotation_y(-self.yaw) * Vec3::new(p.x - center.x, 0.0, p.y - center.y);
        let d = Vec2::new(d3.x, d3.z);
        let (half, back, front) = (half + radius, back - radius, front + radius);
        (d.x.abs() < half && d.y > back && d.y < front).then(|| {
            let side = half - d.x.abs();
            let loc = if side < front - d.y && side < d.y - back {
                Vec2::new(half.copysign(d.x), d.y)
            } else {
                // Sideways too, or somebody who walks straight at the nose would never get around.
                Vec2::new(d.x + 0.05f32.copysign(d.x), if front - d.y < d.y - back { front } else { back })
            };
            let w = Quat::from_rotation_y(self.yaw) * Vec3::new(loc.x, 0.0, loc.y);
            center + Vec2::new(w.x, w.z)
        })
    }

    pub fn render_wheels(&self, renderer: &mut Renderer, dt: f32) {
        let (mesh, scale, tint) = self.look;
        let mesh = match mesh {
            MeshId::Tank => MeshId::TankHull,
            MeshId::MediumTank => MeshId::MediumHull,
            _ => mesh,
        };
        let rot = self.rotation();
        let sag = if self.overturned() { 0.0 } else { 0.025 * self.faults.flats.count_ones().min(4) as f32 };
        let at = self.pos - Vec3::Y * sag * scale;
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, at);
        let prev_m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, at - self.vel * dt);
        let (height, _) = self.spec().pick;
        let tint = self.sooty(tint);
        let custom = self.saloon();
        if custom { self.draw_saloon(renderer, m); }
        let motion = Motion { custom, soot: self.blaze.char, sag, flats: self.faults.flats, roll: self.spin, steer: self.steer, belts: self.belts };
        let bound_center = if self.overturned() { self.center() } else { self.pos + Vec3::Y * height };
        chassis::draw_moving(renderer, mesh, &m, &prev_m, tint, bound_center, self.spec().body.2 + 1.3, motion);
        if !self.overturned() && (self.speed() > 0.5 || self.power > 0.1) && renderer.is_advanced() {
            let nose = self.spec().body.2 * scale;
            let dir = (rot * Vec3::new(0.0, -0.14, 1.0)).normalize();
            renderer.push_spotlight(wiel_engine::lights::SpotLight {
                pos: self.pos + rot * Vec3::new(0.0, 0.85 * scale, nose),
                dir,
                range: 34.0,
                inner_cos: 14.0_f32.to_radians().cos(),
                outer_cos: 28.0_f32.to_radians().cos(),
                color: [1.0, 0.94, 0.82],
                intensity: 2.4,
                volumetric: 0.75,
            });
        }
        if !self.braking {
            return;
        }
        draw_tail_lamps(renderer, self.look.0, &m);
        let at = tail_lamps(self.look.0).0;
        let glow = m.transform_point3(Vec3::new(0.0, at.y, at.z - 0.7));
        renderer.push_point_light(glow, 6.0, [1.0, 0.08, 0.04], 2.2);
    }
}

/// What stands parked within reach of somebody at `p`.
pub fn parked(world: &World, p: Vec2, reach: f32) -> Option<Parked> {
    let mut best: Option<(f32, Parked)> = None;
    world.for_each_parked(p, reach + 7.0, |car| {
        if let Some(gap) = Vehicle::from_parked(&car).map(|v| v.gap(p)) {
            if gap < best.as_ref().map_or(reach, |b| b.0) {
                best = Some((gap, car));
            }
        }
    });
    best.map(|b| b.1)
}

impl Vehicles {
    /// The vehicle with wheels at hand for somebody at `p`.
    pub fn wheels_near(&self, feet: Vec3) -> Option<usize> {
        let p = Vec2::new(feet.x, feet.z);
        let gap = |i: &usize| self.list[*i].gap(p);
        (0..self.list.len()).filter(|i| self.list[*i].hp > 0.0 && !self.list[*i].on_fire() && !self.list[*i].overturned() && self.list[*i].kind.rolls() && self.list[*i].sunk == 0.0 && (self.list[*i].pos.y - feet.y).abs() < 3.0 && self.list[*i].speed() < 2.0 && gap(i) < 1.6).min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    /// An overturned vehicle at hand for somebody at `feet` to right.
    pub fn overturned_near(&self, feet: Vec3) -> Option<usize> {
        let p = Vec2::new(feet.x, feet.z);
        let gap = |i: &usize| self.list[*i].gap(p);
        (0..self.list.len())
            .filter(|i| {
                let v = &self.list[*i];
                v.kind.rolls() && v.on_side_or_roof() && !v.on_fire() && v.sunk == 0.0 && (v.pos.y - feet.y).abs() < 3.5 && v.speed() < 0.8 && gap(i) < 2.2
            })
            .min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    /// Takes a parked car off the street and returns its place in the list.
    pub fn take(&mut self, car: &Parked, world: &mut World, allies: &AllyManager) -> Option<usize> {
        let v = Vehicle::from_parked(car)?;
        world.take(&car.spot);
        let idle = |i: &usize| self.list[*i].kind.rolls() && !self.list[*i].on_fire() && self.driving != Some(*i) && allies.allies.iter().all(|a| a.seat.map(|s| s.0 as usize) != Some(*i) && a.boarding != Some(*i as u8));
        let far = |i: &usize| self.list[*i].xz().distance_squared(v.xz());
        let old = (0..self.list.len()).filter(idle).max_by(|a, b| far(a).total_cmp(&far(b))).filter(|_| self.list.len() >= LEFT_BEHIND);
        Some(match old {
            Some(i) => {
                self.list[i] = v;
                i
            }
            None => {
                self.list.push(v);
                self.list.len() - 1
            }
        })
    }

    /// Leaves a motorcycle standing at `at`.
    pub fn leave_motorcycle(&mut self, at: Vec2, yaw: f32) {
        let mut v = Vehicle::new(VehicleKind::Motorcycle, at, yaw);
        v.look = (MeshId::Motorcycle, 1.0, [1.0; 4]);
        self.list.push(v);
    }

    /// Leaves something with wheels standing at `at`.
    pub fn leave(&mut self, mesh: MeshId, at: Vec2, yaw: f32) {
        if let Some(kind) = VehicleKind::of(mesh) {
            let mut v = Vehicle::new(kind, at, yaw);
            v.look = (mesh, 1.0, [1.0; 4]);
            self.list.push(v);
        }
    }

    pub fn has_wheels(&self) -> bool {
        self.list.iter().any(|v| v.kind.rolls())
    }

    /// Which way each vehicle under orders has to go: by the streets of BIG CITY, and elsewhere and
    /// for the last meters by the paths of the soldiers.
    pub fn find_way(&mut self, streets: bool, mut steer: impl FnMut(Vec2, Vec2) -> Vec2) {
        for v in self.list.iter_mut().filter(|v| v.kind.rolls()) {
            if let Some(o) = v.order {
                let nose = Vec2::new(v.yaw.sin(), v.yaw.cos());
                if let Some(to) = streets.then(|| streets::aim(v.xz(), nose, v.spec().body.2 - v.spec().body.1, o.goal)).flatten() {
                    v.heading = to - v.xz();
                    continue;
                }
                let way = steer(v.xz(), o.goal);
                v.heading = if way == Vec2::ZERO { o.goal - v.xz() } else { way };
            }
        }
    }

    /// Vehicles collide by mass and speed: heavy pushes or flips light, and can right overturned ones.
    pub(super) fn crash(&mut self) {
        let n = self.list.len();
        for i in 1..n {
            if !self.list[i].kind.rolls() || self.list[i].sunk > 0.0 {
                continue;
            }
            let (left, right) = self.list.split_at_mut(i);
            let a = &mut right[0];
            for b in left.iter_mut() {
                if !b.kind.rolls() || b.sunk > 0.0 {
                    continue;
                }
                if a.speed() < 0.05 && b.speed() < 0.05 {
                    continue;
                }
                Vehicle::collide_pair(a, b);
            }
        }
    }

    /// Runs into the cars of the traffic: mass decides how much each side yields.
    pub(super) fn ram_traffic(&mut self, world: &World) {
        for i in 0..self.list.len() {
            let mut v = self.list[i];
            if !v.kind.rolls() || v.sunk > 0.0 {
                continue;
            }
            let (half, back, front) = v.spec().body;
            let my_mass = v.kilos().max(200.0);
            for h in &world.hulls {
                let Owner::Traffic(k) = h.owner else { continue };
                if h.xz().distance_squared(v.xz()) > 200.0 || (h.pos.y - v.pos.y).abs() > 3.0 {
                    continue;
                }
                let other_mass = if h.half > 1.32 { 11_000.0 } else if h.half > 1.15 { 2_500.0 } else { 1_500.0 };
                let my_share = other_mass / (my_mass + other_mass);
                let other_share = 1.0 - my_share;
                let ahead = Vec2::new(v.yaw.sin(), v.yaw.cos());
                let (mut at, mut along) = (v.xz(), Vec2::new(v.vel.x, v.vel.z).dot(ahead));
                let mut push = Vec2::ZERO;
                for reach in [front - half, 0.0, back + half] {
                    let p = at + ahead * reach;
                    if let Some(q) = h.push(p, half) {
                        push += (p - q) * other_share;
                        (at, along) = v.bump(at, ahead, along, reach, (q - p) * my_share);
                    }
                }
                if push != Vec2::ZERO {
                    self.hits.push((k, push));
                    (v.pos.x, v.pos.z) = (at.x, at.y);
                    v.vel = Vec3::new(ahead.x, 0.0, ahead.y) * along;
                    self.list[i] = v;
                }
            }
        }
    }

    /// Distance to the first vehicle with wheels that stops a bullet.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(usize, f32)> {
        let hit = |v: &Vehicle| {
            let turn = v.rotation().inverse();
            let (half, back, front) = v.spec().body;
            let hull = Aabb { min: Vec3::new(-half, 0.1, back), max: Vec3::new(half, v.roof(), front) };
            hull.enter_ray(turn * (origin - v.pos), turn * dir).filter(|&t| t < range)
        };
        // The guns of a turret do not hit their own vehicle.
        let own = |v: &Vehicle| v.kind.mount().is_some_and(|m| origin.y > v.pos.y + m.hinge.y - 0.62 && v.xz().distance(Vec2::new(origin.x, origin.z)) < m.reach + 1.2);
        self.list.iter().enumerate().filter(|(_, v)| v.kind.rolls() && !own(v)).filter_map(|(i,v)| hit(v).map(|t| (i,t))).min_by(|a,b| a.1.total_cmp(&b.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

    /// A tank with its driver turns the turret, fires the machine gun, and one shell for each reload.
    #[test]
    fn a_tank_fires_its_guns() {
        set_ground_profile(GroundProfile::Lab);
        let world = World::generate(MapId::PhysicsLab);
        let (mut cars, allies, mut foes) = (Vehicles::default(), AllyManager::new(), crate::game::zombie::ZombieManager::new());
        let at = Vec2::new(0.0, -30.0);
        cars.leave(MeshId::Tank, at, 0.0);
        foes.add(at + Vec2::new(28.0, 0.0), Vec2::NEG_X, crate::game::zombie::ZombieKind::Brute);
        foes.rebuild_grid();
        let mut out = Vec::new();
        let run = |cars: &mut Vehicles, out: &mut Vec<_>, s: f32, foes: &crate::game::zombie::ZombieManager| {
            for _ in 0..(s / DT) as usize {
                cars.guns(DT, foes, &world, &allies, Vec3::new(at.x, 0.0, at.y), out);
            }
        };
        run(&mut cars, &mut out, 3.0, &foes);
        assert!(out.is_empty() && cars.shells.is_empty(), "nobody is inside");
        cars.driving = Some(0);
        run(&mut cars, &mut out, 0.5, &foes);
        assert!(out.is_empty(), "the turret needs time to turn");
        run(&mut cars, &mut out, 6.0, &foes);
        assert!(out.len() > 20 && cars.shells.len() == 2, "{} shots, {} shells", out.len(), cars.shells.len());
        assert!((cars.list[0].gun.0 - std::f32::consts::FRAC_PI_2).abs() < 0.1);
        // Its own hull does not stop them
        for s in &out {
            assert!(cars.trace(s.muzzle, s.dir, 50.0).is_none(), "from {}", s.muzzle);
        }
        // Nor does it fire a shell at what is on top of it
        (cars.shells.clear(), cars.list[0].reload = 0.0);
        foes.add(at + Vec2::new(9.0, 0.0), Vec2::NEG_X, crate::game::zombie::ZombieKind::Brute);
        foes.rebuild_grid();
        run(&mut cars, &mut out, 2.0, &foes);
        assert!(cars.shells.is_empty());
    }

    /// Turning, the track of the outer side runs more; straight, both run the same.
    #[test]
    fn the_tracks_run_with_the_tank() {
        set_ground_profile(GroundProfile::Lab);
        let world = World::generate(MapId::PhysicsLab);
        let mut cars = Vehicles::default();
        let v = put(&mut cars, MeshId::Tank, Vec2::new(0.0, -34.0), 0.0);
        let car = &mut cars.list[v];
        let start = car.xz();
        (0..90).for_each(|_| car.roll_on(DT, Some(Controls { forward: 1.0, ..Default::default() }), &world));
        let far = car.xz().distance(start);
        assert!(far > 1.0 && (car.belts[0] - far).abs() < 0.05 && car.belts[0] == car.belts[1], "{:?} in {far} m", car.belts);
        let was = car.belts;
        (0..90).for_each(|_| car.roll_on(DT, Some(Controls { forward: 1.0, turn: 1.0, ..Default::default() }), &world));
        // To the left, which is the second one
        assert!(car.belts[0] - was[0] > car.belts[1] - was[1] + 0.2, "{:?}", car.belts);
    }

    fn city() -> (World, Vehicles, AllyManager, Effects) {
        set_ground_profile(GroundProfile::BigCity);
        (World::generate(MapId::BigCity), Vehicles::default(), AllyManager::new(), Effects::new())
    }

    fn put(cars: &mut Vehicles, mesh: MeshId, at: Vec2, yaw: f32) -> usize {
        let p = Parked { mesh, pos: Vec3::new(at.x, 0.0, at.y), yaw, scale: 1.0, tint: [1.0; 4], spot: Spot::Prop(0) };
        cars.list.push(Vehicle::from_parked(&p).unwrap());
        cars.list.len() - 1
    }

    #[test]
    fn a_car_drives_up_to_the_highway_and_a_bus_too() {
        use crate::game::models::viaduct::{Line, DECK, END, FOOT, WIDE};
        let (world, ..) = city();
        for mesh in [MeshId::Saloon, MeshId::Bus] {
            // By the side ramp of each one, and by the end of the one to the beach
            for (line, l, u) in [(Line::Beach, WIDE + 2.7, FOOT + 10.0), (Line::Country, WIDE + 2.7, FOOT + 10.0), (Line::Beach, 4.0, END + 8.0)] {
                let (from, ahead) = (line.world(l, u), line.world(l, u - 1.0) - line.world(l, u));
                let mut cars = Vehicles::default();
                let v = put(&mut cars, mesh, from, ahead.x.atan2(ahead.y));
                let car = &mut cars.list[v];
                let mut last = car.pos.y;
                for _ in 0..840 {
                    // Off the ramp to the deck, where there is no wall between them
                    let at = line.local(car.xz());
                    let want = if at.y < 58.0 { 4.0 } else { l };
                    let turn = ((ahead.x.atan2(ahead.y) + ((at.x - want) * 0.06).clamp(-0.3, 0.3) - car.yaw) * 2.0).clamp(-1.0, 1.0);
                    car.roll_on(DT, Some(Controls { forward: if car.speed() < 14.0 { 1.0 } else { 0.0 }, turn, ..Default::default() }), &world);
                    assert!((car.pos.y - last).abs() < 0.5, "{mesh:?} jumped at {}", car.pos);
                    last = car.pos.y;
                }
                assert!(car.pos.y > DECK - 0.1 && world.on_highway(car.pos), "{mesh:?} from {l} {u} of {line:?} ended at {}, {:?}", car.pos, line.local(car.xz()));
                assert!(line.local(car.xz()).x.abs() < WIDE);
            }
            // The road under the deck is still a road
            let mut cars = Vehicles::default();
            let v = put(&mut cars, mesh, Line::Beach.world(5.2, 420.0), std::f32::consts::PI);
            (0..600).for_each(|_| cars.list[v].roll_on(DT, Some(Controls { forward: 1.0, ..Default::default() }), &world));
            assert!(cars.list[v].pos.y < 0.2 && cars.list[v].pos.z < 370.0, "{}", cars.list[v].pos);
        }
    }

    #[test]
    fn everything_with_wheels_runs_turns_and_stops() {
        // On the open concrete of the laboratory
        set_ground_profile(GroundProfile::Lab);
        let mut world = World::generate(MapId::PhysicsLab);
        world.props.clear();
        world.index_colliders();
        let (mut squad, mut fx) = (AllyManager::new(), Effects::new());
        for mesh in [MeshId::Motorcycle, MeshId::Saloon, MeshId::Hatchback, MeshId::Suv, MeshId::PanelVan, MeshId::Ambulance, MeshId::Humvee, MeshId::CargoTruck, MeshId::Bus] {
            let mut cars = Vehicles::default();
            let v = put(&mut cars, mesh, Vec2::ZERO, 0.0);
            cars.driving = Some(v);
            let mut run = |cars: &mut Vehicles, steps: usize, c: Controls| (0..steps).for_each(|_| cars.update(DT, c, &world, &mut squad, &mut fx));
            run(&mut cars, 90, Controls { forward: 1.0, ..Default::default() });
            let car = cars.list[v];
            assert!(car.spin != Vehicle::new(car.kind, Vec2::ZERO, 0.0).spin || chassis::of(mesh).is_none(), "the wheels of {} do not turn", car.name());
            assert!(car.pos.z > 2.0 && car.pos.x.abs() < 0.1 && car.speed() > 3.0, "{} did not start: {}", car.name(), car.pos);
            run(&mut cars, 30, Controls { turn: 1.0, ..Default::default() });
            assert!(cars.list[v].yaw > 0.05, "{} did not turn left", car.name());
            run(&mut cars, 240, Controls { lift: 1.0, ..Default::default() });
            assert!(cars.list[v].speed() < 0.01 && cars.list[v].braking);
            run(&mut cars, 90, Controls { forward: -1.0, ..Default::default() });
            assert!(cars.list[v].vel.dot(cars.list[v].rotation() * Vec3::Z) < -0.8, "{} does not back up", car.name());
            assert!(cars.list[v].braking);
            run(&mut cars, 60, Controls { forward: 1.0, ..Default::default() });
            assert!(!cars.list[v].braking);
            assert!((0.95..1.0).contains(&cars.list[v].fuel));
            // With a dry tank it stops for good
            cars.list[v].fuel = 0.0;
            run(&mut cars, 600, Controls { forward: 1.0, ..Default::default() });
            assert!(cars.list[v].speed() < 0.01);
        }
    }

    #[test]
    fn a_parked_car_leaves_its_place_and_comes_back_on_restart() {
        let (mut world, mut cars, squad, _) = city();
        let at = Vec2::new(32.0, 96.0);
        world.stream_all(at);
        let car = parked(&world, at, 60.0).expect("some car by the first crossing");
        let spot = Vec2::new(car.pos.x, car.pos.z);
        assert!(world.resolve_circle(spot, 0.4).distance(spot) > 0.3);
        cars.take(&car, &mut world, &squad).unwrap();
        assert!(world.resolve_circle(spot, 0.4).distance(spot) < 0.01, "its place is still solid");
        let again = |w: &World| parked(w, spot, 0.5).is_some_and(|p| p.pos.distance(car.pos) < 0.01);
        assert!(!again(&world));
        world.put_back();
        world.stream_all(at);
        assert!(again(&world) && world.resolve_circle(spot, 0.4).distance(spot) > 0.3);
    }

    #[test]
    fn walls_stop_cars_and_an_order_takes_them_along_the_streets() {
        let (world, mut cars, mut squad, mut fx) = city();
        let v = put(&mut cars, MeshId::Saloon, Vec2::new(32.0, 96.0), 0.0);
        cars.driving = Some(v);
        // Full throttle against whatever is there, in every direction
        for k in 0..16 {
            cars.list[v].yaw = k as f32 * TAU / 16.0;
            (cars.list[v].pos, cars.list[v].vel) = (Vec3::new(32.0, cars.list[v].pos.y, 96.0), Vec3::ZERO);
            for _ in 0..240 {
                cars.update(DT, Controls { forward: 1.0, ..Default::default() }, &world, &mut squad, &mut fx);
                let p = cars.list[v].xz();
                assert!(world.resolve_circle(p, 0.6).distance(p) < 0.25, "inside a wall at {p}");
            }
        }
        cars.driving = None;
        let mut nav = crate::game::nav::Nav::new(&world);
        (cars.list[v].pos, cars.list[v].vel, cars.list[v].yaw) = (Vec3::new(32.0, 0.0, 96.0), Vec3::ZERO, 0.0);
        let goal = Vec2::new(32.0, -30.0);
        cars.send(v, goal, &world);
        for _ in 0..60 * 60 {
            nav.begin_frame();
            cars.find_way(true, |a, b| nav.steer(a, b));
            cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
        }
        let end = cars.list[v].xz();
        assert!(!cars.list[v].ordered() && end.distance(goal) < 12.0, "stopped at {end} instead of {goal}");
    }

    #[test]
    fn an_ordered_car_makes_its_way_through_the_traffic() {
        // Each one in its own city, all at once
        let trip = |k: usize, mesh: MeshId, seed: u64| {
            let (mut world, mut cars, mut squad, mut fx) = city();
            let mut nav = crate::game::nav::Nav::new(&world);
            let mut traffic = crate::game::traffic::Traffic::default();
            traffic.reset(true);
            traffic.reseed(seed);
            put(&mut cars, mesh, Vec2::new(34.7, 80.0), PI);
            let goal = [Vec2::new(226.0, -130.0), Vec2::new(-160.0, -100.0), Vec2::new(226.0, 170.0), Vec2::new(-98.0, 130.0)][k];
            cars.send(0, goal, &world);
            let (mut hits, mut touched, mut time) = (0, -9.0f32, 0.0);
            while cars.list[0].ordered() && time < 240.0 {
                nav.begin_frame();
                cars.find_way(true, |a, b| nav.steer(a, b));
                cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
                if !cars.hits.is_empty() {
                    hits += (time - touched > 1.0) as u32;
                    touched = time;
                }
                for &(k, push) in &cars.hits {
                    traffic.hit(k, push);
                }
                traffic.update(DT, cars.list[0].xz(), Vec2::ZERO, &world);
                world.clear_hulls();
                cars.list_hulls(&mut world);
                traffic.list_hulls(&mut world);
                time += DT;
            }
            let (name, end) = (cars.list[0].name(), cars.list[0].xz());
            println!("traffic {name} to {goal}: {time:.0} s, {hits} bumps, missed {:.1}", end.distance(goal));
            (hits, (end.distance(goal) > 12.0) as u32)
        };
        let fleet = [MeshId::Saloon, MeshId::Motorcycle, MeshId::Humvee, MeshId::CargoTruck];
        // One traffic says little: from one to another the bumps go from 0 to 10, with 4 on average.
        const ROUNDS: u64 = 3;
        let (total, late) = (0..ROUNDS).map(|seed| std::thread::scope(|s| {
            let trip = &trip;
            let runs: Vec<_> = fleet.into_iter().enumerate().map(|(k, mesh)| s.spawn(move || trip(k, mesh, seed))).collect();
            runs.into_iter().map(|r| r.join().unwrap()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
        })).fold((0, 0), |a: (u32, u32), b| (a.0 + b.0, a.1 + b.1));
        assert_eq!(late, 0);
        assert!(total <= 4 * ROUNDS as u32, "{total} bumps");
    }

    /// Sends it and returns where it ended and the longest stretch it covered in reverse.
    fn errand(cars: &mut Vehicles, world: &World, goal: Vec2, seconds: usize, mut way: impl FnMut(Vec2, Vec2) -> Vec2) -> (Vec2, f32) {
        let (mut squad, mut fx) = (AllyManager::new(), Effects::new());
        cars.send(0, goal, world);
        let (mut back, mut worst) = (0.0f32, 0.0f32);
        for _ in 0..seconds * 60 {
            cars.find_way(world.city.is_some(), &mut way);
            cars.update(DT, Controls::default(), world, &mut squad, &mut fx);
            let car = &cars.list[0];
            let along = car.vel.dot(Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos()));
            back = if along < -0.05 { back - along * DT } else { 0.0 };
            worst = worst.max(back);
        }
        assert!(!cars.list[0].ordered(), "{} still on its way to {goal}, at {}", cars.list[0].name(), cars.list[0].xz());
        (cars.list[0].xz(), worst)
    }

    #[test]
    fn an_ordered_car_goes_nose_first() {
        set_ground_profile(GroundProfile::Lab);
        let mut world = World::generate(MapId::PhysicsLab);
        world.props.clear();
        world.index_colliders();
        // Room to manoeuvre: about its own length
        let reverse = |cars: &Vehicles| (cars.list[0].spec().body.2 - cars.list[0].spec().body.1) * 1.15 + 2.5;
        let kinds = [MeshId::Motorcycle, MeshId::Saloon, MeshId::Ambulance, MeshId::Humvee, MeshId::CargoTruck, MeshId::Bus];
        for mesh in kinds {
            for k in 0..12 {
                for far in [7.0, 15.0, 30.0] {
                    let mut cars = Vehicles::default();
                    put(&mut cars, mesh, Vec2::ZERO, 0.0);
                    let goal = Vec2::from_angle(k as f32 * TAU / 12.0) * far;
                    let (end, back) = errand(&mut cars, &world, goal, 40, |a, b| b - a);
                    let name = cars.list[0].name();
                    println!("{name} {k} {far}: missed {:.1} back {back:.1}", end.distance(goal));
                    assert!(end.distance(goal) < if far < 10.0 { 9.0 } else { 3.0 }, "{name} stopped at {end} instead of {goal}");
                    assert!(back < reverse(&cars), "{name} went {back} m in reverse to {goal}");
                }
            }
        }
        // Turning around in a street, with the goal right behind
        set_ground_profile(GroundProfile::BigCity);
        let world = World::generate(MapId::BigCity);
        let mut nav = crate::game::nav::Nav::new(&world);
        for mesh in kinds {
            for (yaw, goal) in [(0.0, Vec2::new(32.0, 20.0)), (PI, Vec2::new(32.0, 170.0)), (0.0, Vec2::new(100.0, 32.0))] {
                let mut cars = Vehicles::default();
                put(&mut cars, mesh, Vec2::new(32.0, 80.0), yaw);
                let (end, back) = errand(&mut cars, &world, goal, 150, |a, b| {
                    nav.begin_frame();
                    nav.steer(a, b)
                });
                let name = cars.list[0].name();
                println!("street {name} {goal}: missed {:.1} back {back:.1}", end.distance(goal));
                assert!(end.distance(goal) < 12.0, "{name} stopped at {end} instead of {goal}");
                assert!(back < reverse(&cars), "{name} went {back} m in reverse to {goal}");
            }
        }
    }
}
