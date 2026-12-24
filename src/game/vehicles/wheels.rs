//! Motorcycles, cars and trucks: how they roll and turn, how they take a car that was parked in the
//! street, and how they drive themselves along the paths of the soldiers.

use super::*;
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
    name: "AUTO", speed: 31.0, back: 8.0, strafe: 0.0, turn: 0.62, climb: 0.0, agility: 7.5, room: 4.6, clearance: 0.0,
    body: (1.07, -2.9, 2.9), pick: (0.85, 2.6), seats: &CAR_SEATS, helm: Vec3::new(0.35, 1.72, 0.75), ride: Ride::Inside,
};
pub const CAR: Spec = WHEELS;
pub const MOTORCYCLE: Spec = Spec {
    name: "MOTO", speed: 40.0, back: 2.0, turn: 0.70, agility: 11.0, room: 2.6,
    body: (0.36, -1.05, 1.05), pick: (0.6, 1.3), seats: &PILLION, helm: Vec3::new(0.0, 0.80, -0.14), ride: Ride::Sitting, ..WHEELS
};
pub const VAN: Spec = Spec { name: "AMBULANCIA", speed: 27.0, agility: 5.5, room: 5.2, body: (1.22, -3.4, 3.4), pick: (1.5, 3.2), seats: &VAN_SEATS, helm: Vec3::new(0.4, 2.15, 2.3), ..WHEELS };
pub const HUMVEE: Spec = Spec { name: "HUMVEE", speed: 26.0, agility: 6.0, body: (1.24, -2.64, 2.64), pick: (1.1, 2.7), helm: Vec3::new(0.45, 1.95, 1.0), ..WHEELS };
pub const TRUCK: Spec = Spec { name: "CAMION", speed: 21.0, back: 5.0, turn: 0.55, agility: 3.2, room: 6.6, body: (1.33, -4.15, 4.15), pick: (1.7, 4.0), seats: &TRUCK_SEATS, helm: Vec3::new(0.5, 2.75, 3.6), ..WHEELS };
pub const BUS: Spec = Spec { name: "COLECTIVO", speed: 21.0, back: 5.0, turn: 0.55, agility: 2.8, room: 8.0, body: (1.50, -6.2, 6.2), pick: (1.8, 5.4), seats: &TRUCK_SEATS, helm: Vec3::new(0.5, 2.6, 6.3), ..WHEELS };

/// Fuel burnt per second at full throttle, as a part of the tank. Nobody runs out for now.
pub(super) const BURN: f32 = 0.0;
/// Vehicles taken from the street that stay where they were left. Then the farthest one goes.
const LEFT_BEHIND: usize = 32;

impl VehicleKind {
    /// The kind of a model that stands in the streets, if it can be driven.
    pub fn of(mesh: MeshId) -> Option<Self> {
        Some(match mesh {
            MeshId::Motorcycle | MeshId::MotorcycleBlack => Self::Motorcycle,
            MeshId::Sedan | MeshId::Taxi | MeshId::Saloon | MeshId::Cab | MeshId::Pickup | MeshId::PoliceCruiser => Self::Car,
            MeshId::Ambulance => Self::Van,
            MeshId::Humvee => Self::Humvee,
            MeshId::CargoTruck => Self::Truck,
            MeshId::Bus | MeshId::FireTruck => Self::Bus,
            _ => return None,
        })
    }

    pub fn rolls(self) -> bool {
        !self.flies() && self != Self::Boat
    }

    /// The driver sits in the open.
    pub fn shows_driver(self) -> bool {
        matches!(self, Self::Boat | Self::Motorcycle)
    }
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

impl Vehicle {
    pub fn roof(&self) -> f32 {
        self.spec().pick.0 * 1.9
    }

    pub fn half_width(&self) -> f32 {
        self.spec().body.0
    }

    fn from_parked(p: &Parked) -> Option<Self> {
        let mut v = Self::new(VehicleKind::of(p.mesh)?, Vec2::new(p.pos.x, p.pos.z), p.yaw);
        v.look = (p.mesh, p.scale, p.tint);
        Some(v)
    }

    pub(super) fn wheels_name(&self) -> &'static str {
        match self.look.0 {
            MeshId::Taxi | MeshId::Cab => "TAXI",
            MeshId::PoliceCruiser => "PATRULLERO",
            MeshId::Pickup => "CAMIONETA",
            MeshId::FireTruck => "AUTOBOMBA",
            _ => self.spec().name,
        }
    }

    /// Nose of the vehicle, where its lights are, and where they point.
    pub fn headlight(&self) -> (Vec3, Vec3) {
        let rot = self.rotation();
        let (_, _, front) = self.spec().body;
        (self.pos + rot * Vec3::new(0.0, 0.85, front + 0.1), rot * Vec3::new(0.0, -0.07, 1.0).normalize())
    }

    /// Middle and size of its tail lamps, before scaling: one on each side, or a single one at x = 0.
    fn tail_lamps(&self) -> (Vec3, Vec3) {
        match self.look.0 {
            MeshId::Motorcycle | MeshId::MotorcycleBlack => (Vec3::new(0.0, 0.76, -0.86), Vec3::new(0.12, 0.055, 0.02)),
            MeshId::Sedan | MeshId::Taxi => (Vec3::new(0.70, 0.76, -2.28), Vec3::new(0.32, 0.12, 0.02)),
            MeshId::Ambulance => (Vec3::new(0.92, 0.75, -3.02), Vec3::new(0.20, 0.32, 0.02)),
            MeshId::Humvee => (Vec3::new(0.80, 0.80, -2.24), Vec3::new(0.19, 0.11, 0.02)),
            MeshId::CargoTruck => (Vec3::new(1.00, 1.38, -3.92), Vec3::new(0.26, 0.14, 0.03)),
            MeshId::Bus => (Vec3::new(1.25, 1.05, -6.31), Vec3::new(0.26, 0.46, 0.02)),
            MeshId::FireTruck => (Vec3::new(1.15, 1.10, -5.26), Vec3::new(0.31, 0.46, 0.02)),
            _ => (Vec3::new(0.66, 0.72, -2.65), Vec3::new(0.39, 0.16, 0.02)),
        }
    }

    pub(super) fn roll_on(&mut self, dt: f32, driven: Option<Controls>, world: &World) {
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
            let top = c.forward * if c.forward > 0.0 { spec.speed } else { spec.back };
            let gain = spec.agility * c.forward.signum() * (1.0 - along / top).clamp(-1.0, 1.0);
            along + gain * dt
        } else {
            stop(along, 1.6 + 0.02 * along.abs())
        };

        // At speed the wheels turn less, or the slightest touch would throw it across the street.
        let grip = 1.0 / (1.0 + (along / 11.0).powi(2));
        self.steer += (c.turn * spec.turn * grip - self.steer) * (1.0 - (-6.0 * dt).exp());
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
                let push = world.resolve_circle(p, half) - p;
                (at, along) = self.bump(at, ahead, along, reach, push);
            }
        }
        self.vel = Vec3::new(ahead.x, 0.0, ahead.y) * along;

        let ground = |z: f32| terrain_height(at.x + ahead.x * z, at.y + ahead.y * z);
        let (rear, nose) = (ground(back * 0.6), ground(front * 0.6));
        let ease = 1.0 - (-12.0 * dt).exp();
        let y = (rear + nose) * 0.5;
        self.pos = Vec3::new(at.x, self.pos.y + (y - self.pos.y) * ease, at.y);
        self.pitch += ((rear - nose).atan2((front - back) * 0.6) - self.pitch) * ease;
        // A motorcycle leans into the turn; the rest, a little to the outside.
        let side = along * turn / 9.8;
        let lean = if self.kind == VehicleKind::Motorcycle { -side.atan().clamp(-0.75, 0.75) } else { (side * 0.045).clamp(-0.06, 0.06) };
        self.roll += (lean - self.roll) * (1.0 - (-7.0 * dt).exp());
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

    /// Controls to follow `heading`, the way that the paths give to the goal.
    pub(super) fn chauffeur(&mut self, dt: f32) -> Controls {
        let Some(o) = self.order else { return Controls::default() };
        let left = self.xz().distance(o.goal);
        // Blocked for too long: that is as far as it gets.
        if left < 2.5 || self.tries > 6 || left < 9.0 && self.tries > 1 {
            (self.order, self.tries, self.stuck) = (None, 0, 0.0);
            return Controls::default();
        }
        let off = wrap(self.heading.x.atan2(self.heading.y) - self.yaw);
        if self.stuck < 0.0 {
            // Backing off with the nose toward the way out
            self.stuck = (self.stuck + dt).min(0.0);
            return Controls { forward: -0.8, turn: -off.signum(), ..Default::default() };
        }
        self.stuck = if self.speed() < 0.6 { self.stuck + dt } else { 0.0 };
        if self.stuck > 1.3 || off.abs() > 2.0 && self.speed() < 3.0 {
            self.tries += (self.stuck > 1.3) as u8;
            self.stuck = -1.5;
        }
        // Slow enough to stop at the goal and to make the turn.
        let want = (left * 0.7).min(13.0) * (1.15 - off.abs()).clamp(0.22, 1.0);
        let forward = ((want.max(2.0) - self.speed()) * 0.5).clamp(-0.6, 1.0);
        Controls { forward, turn: (off * 2.2).clamp(-1.0, 1.0), ..Default::default() }
    }

    /// Where the hull pushes somebody at `p`, on the ground plane.
    pub(super) fn hull(&self, p: Vec2, radius: f32) -> Option<Vec2> {
        let d = self.local(p);
        let (half, back, front) = self.spec().body;
        let (half, back, front) = (half + radius, back - radius, front + radius);
        (d.x.abs() < half && d.y > back && d.y < front).then(|| {
            let side = half - d.x.abs();
            self.at(if side < front - d.y && side < d.y - back {
                Vec2::new(half.copysign(d.x), d.y)
            } else {
                // Sideways too, or somebody who walks straight at the nose would never get around.
                Vec2::new(d.x + 0.05f32.copysign(d.x), if front - d.y < d.y - back { front } else { back })
            })
        })
    }

    pub fn render_wheels(&self, renderer: &mut Renderer) {
        let (mesh, scale, tint) = self.look;
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), self.rotation(), self.pos);
        let (height, _) = self.spec().pick;
        renderer.submit(mesh, InstanceRaw::new(m, tint), self.pos + Vec3::Y * height, self.spec().body.2 + 1.3);
        if !self.braking {
            return;
        }
        let (at, size) = self.tail_lamps();
        for s in if at.x == 0.0 { &[1.0f32][..] } else { &[-1.0, 1.0] } {
            let lamp = m * Mat4::from_translation(at * Vec3::new(*s, 1.0, 1.0)) * Mat4::from_scale(size);
            renderer.submit(MeshId::Box, InstanceRaw::new(lamp, [1.0, 0.012, 0.008, 2.0]), lamp.w_axis.truncate(), 0.5);
        }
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
    pub fn wheels_near(&self, p: Vec2) -> Option<usize> {
        let gap = |i: &usize| self.list[*i].gap(p);
        (0..self.list.len()).filter(|i| self.list[*i].kind.rolls() && self.list[*i].speed() < 2.0 && gap(i) < 1.6).min_by(|a, b| gap(a).total_cmp(&gap(b)))
    }

    /// Takes a parked car off the street and returns its place in the list.
    pub fn take(&mut self, car: &Parked, world: &mut World, allies: &AllyManager) -> Option<usize> {
        let v = Vehicle::from_parked(car)?;
        world.take(&car.spot);
        let idle = |i: &usize| self.list[*i].kind.rolls() && self.driving != Some(*i) && allies.allies.iter().all(|a| a.seat.map(|s| s.0 as usize) != Some(*i) && a.boarding != Some(*i as u8));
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

    pub fn has_wheels(&self) -> bool {
        self.list.iter().any(|v| v.kind.rolls())
    }

    /// Asks the paths of the soldiers which way each vehicle under orders has to go.
    pub fn find_way(&mut self, mut steer: impl FnMut(Vec2, Vec2) -> Vec2) {
        for v in self.list.iter_mut().filter(|v| v.kind.rolls()) {
            if let Some(o) = v.order {
                let way = steer(v.xz(), o.goal);
                v.heading = if way == Vec2::ZERO { o.goal - v.xz() } else { way };
            }
        }
    }

    /// Vehicles do not go through each other.
    pub(super) fn crash(&mut self) {
        for i in 0..self.list.len() {
            if !self.list[i].kind.rolls() || self.list[i].speed() < 0.05 {
                continue;
            }
            for k in 0..self.list.len() {
                if k == i || !self.list[k].kind.rolls() {
                    continue;
                }
                let (mut v, other) = (self.list[i], self.list[k]);
                let (half, back, front) = v.spec().body;
                let ahead = Vec2::new(v.yaw.sin(), v.yaw.cos());
                let (mut at, mut along) = (v.xz(), Vec2::new(v.vel.x, v.vel.z).dot(ahead));
                for reach in [front - half, 0.0, back + half] {
                    let p = at + ahead * reach;
                    if let Some(q) = other.hull(p, half) {
                        (at, along) = v.bump(at, ahead, along, reach, q - p);
                    }
                }
                (v.pos.x, v.pos.z) = (at.x, at.y);
                v.vel = Vec3::new(ahead.x, 0.0, ahead.y) * along;
                self.list[i] = v;
            }
        }
    }

    /// Distance to the first vehicle with wheels that stops a bullet.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        let hit = |v: &Vehicle| {
            let turn = v.rotation().inverse();
            let (half, back, front) = v.spec().body;
            let hull = Aabb { min: Vec3::new(-half, 0.1, back), max: Vec3::new(half, v.roof(), front) };
            hull.enter_ray(turn * (origin - v.pos), turn * dir).filter(|&t| t < range)
        };
        self.list.iter().filter(|v| v.kind.rolls()).filter_map(hit).min_by(f32::total_cmp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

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
    fn everything_with_wheels_runs_turns_and_stops() {
        // On the open concrete of the laboratory
        set_ground_profile(GroundProfile::Lab);
        let mut world = World::generate(MapId::PhysicsLab);
        world.props.clear();
        world.index_colliders();
        let (mut squad, mut fx) = (AllyManager::new(), Effects::new());
        for mesh in [MeshId::Motorcycle, MeshId::Saloon, MeshId::Ambulance, MeshId::Humvee, MeshId::CargoTruck, MeshId::Bus] {
            let mut cars = Vehicles::default();
            let v = put(&mut cars, mesh, Vec2::ZERO, 0.0);
            cars.driving = Some(v);
            let mut run = |cars: &mut Vehicles, steps: usize, c: Controls| (0..steps).for_each(|_| cars.update(DT, c, &world, &mut squad, &mut fx));
            run(&mut cars, 90, Controls { forward: 1.0, ..Default::default() });
            let car = cars.list[v];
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
            assert_eq!(cars.list[v].fuel, 1.0);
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
            cars.find_way(|a, b| nav.steer(a, b));
            cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
        }
        let end = cars.list[v].xz();
        assert!(!cars.list[v].ordered() && end.distance(goal) < 12.0, "stopped at {end} instead of {goal}");
    }
}
