//! Aircraft and boats that the player drives, or sends somewhere from the command view, and that
//! the squad rides.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

use wiel_engine::camera::TacticalCamera;
use wiel_engine::math::Ray;
use crate::game::models::carrier::{off_shore, DECK, DECK_H, HELI_SPOTS, TOWER, TOWER_H};
use crate::game::models::dropship::{ramp_height, BENCH_X, BENCH_Y, BENCH_Z, FLOOR, PILOT};
use crate::game::models::{hive_world, starship, terrain_height};
use crate::game::voyage::{self, in_space};
use wiel_engine::physics::space::{SpaceCollision, SpaceFleet, SpaceParams};
use crate::game::gait;
use crate::game::models::vehicles::*;
use crate::game::models::desert::STRIP;
use crate::game::models::machines::{APC_GUN, APC_REACH};
use crate::game::models::{sherman, tank};
use crate::game::models::planet::{COLONY, REFINERY};
use crate::game::touchdown::{APC_POST, ESCORTS, ROVER_POST};
use crate::game::allies::AllyShot;
use crate::game::weapons::WeaponKind;
use crate::game::zombie::ZombieManager;
use crate::game::ballistics::Zone;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::allies::{AllyManager, Ride};
use crate::game::effects::Effects;
use crate::game::insertion::{draw_helicopter, rotor_wash};
use crate::game::sea_route;
use crate::game::world::hull::{Hull, Owner};
use crate::game::world::World;

pub mod cargo;
pub mod flight;
pub mod interiors;
pub mod ropes;
pub mod seats;
pub mod streets;
pub mod uav;
pub mod weapons;
mod damage;
mod fire;
mod rollover;
mod saloon;
pub mod wheels;
pub use fire::Flare;
pub use wheels::{draw_tail_lamps, parked, profile, Parked};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VehicleKind {
    BlackHawk,
    LittleBird,
    Osprey,
    /// The lander of the marines: ten seats in its cabin, a cockpit and a ramp.
    Dropship,
    Boat,
    /// Compact personal watercraft: fast carving, shallow draft, wave-crest hopping.
    JetSki,
    Motorcycle,
    Car,
    Van,
    Humvee,
    Truck,
    Bus,
    /// Bulldozer.
    Dozer,
    SchoolBus,
    /// Bulldozer that helps to build.
    Earthmover,
    Rover,
    Apc,
    Tank,
    /// The one of 1944.
    MediumTank,
    Hatchback,
    Suv,
    PanelVan,
}

/// Turret of an armored vehicle.
pub struct Mount {
    pub mesh: MeshId,
    /// Gun that goes up and down on its own, how high it is over the origin of the turret and how far ahead.
    gun: Option<(MeshId, f32, f32)>,
    /// Where it turns, on the vehicle, at the height of the gun, and distance to its muzzle.
    pub hinge: Vec3,
    pub reach: f32,
    /// How far the gun goes down and up.
    lift: (f32, f32),
    /// Radians per second.
    turn: f32,
    range: f32,
    cannon: Option<Cannon>,
}

/// Gun of a tank: seconds between shells, and radius and damage of each one.
struct Cannon {
    reload: f32,
    blast: (f32, f32),
}

static APC_MOUNT: Mount = Mount { mesh: MeshId::ApcTurret, gun: None, hinge: APC_GUN, reach: APC_REACH, lift: (-1.6, 1.6), turn: 3.6, range: 46.0, cannon: None };
static TANK_MOUNT: Mount = Mount {
    mesh: MeshId::TankTurret, gun: Some((MeshId::TankGun, tank::BORE, tank::TRUNNION)), hinge: Vec3::new(tank::RING.x, tank::RING.y + tank::BORE, tank::RING.z), reach: tank::REACH,
    lift: (-0.17, 0.35), turn: 1.1, range: 90.0, cannon: Some(Cannon { reload: 5.0, blast: (4.2, 260.0) }),
};
static MEDIUM_MOUNT: Mount = Mount {
    mesh: MeshId::MediumTurret, gun: Some((MeshId::MediumGun, sherman::BORE, sherman::TRUNNION)), hinge: Vec3::new(sherman::RING.x, sherman::RING.y + sherman::BORE, sherman::RING.z), reach: sherman::REACH,
    lift: (-0.17, 0.43), turn: 0.45, range: 75.0, cannon: Some(Cannon { reload: 4.0, blast: (3.4, 170.0) }),
};

/// How close a tank fires its shells, and distance that it leaves to its own side.
const SHELL_NEAR: f32 = 14.0;
const SHELL_CLEAR: f32 = 7.0;

/// What sets one kind apart from another. Speeds in m/s, sizes in meters.
pub struct Spec {
    pub name: &'static str,
    speed: f32,
    back: f32,
    strafe: f32,
    turn: f32,
    climb: f32,
    /// How fast it reaches the speed asked for, per second.
    agility: f32,
    /// Free space it needs around it to land.
    room: f32,
    /// Distance it keeps from walls in flight.
    clearance: f32,
    /// Half width, tail and nose of the part that blocks people.
    pub body: (f32, f32, f32),
    /// Center height and radius of what the cursor can click.
    pick: (f32, f32),
    pub seats: &'static [Vec3],
    helm: Vec3,
    ride: Ride,
}

const BLACK_HAWK: Spec = Spec {
    name: "BLACK HAWK", speed: 32.0, back: 14.0, strafe: 13.0, turn: 1.15, climb: 9.0, agility: 0.95, room: 8.5, clearance: 4.2,
    body: (1.75, -5.0, 6.2), pick: (2.2, 4.2), seats: &HELI_SEATS, helm: HELI_EYE, ride: Ride::Standing,
};
const LITTLE_BIRD: Spec = Spec {
    name: "LITTLE BIRD", speed: 38.0, back: 17.0, strafe: 17.0, turn: 1.8, climb: 11.5, agility: 1.5, room: 4.8, clearance: 2.8,
    body: (1.30, -1.4, 2.1), pick: (1.5, 2.6), seats: &LITTLE_SEATS, helm: LITTLE_EYE, ride: Ride::Sitting,
};
const OSPREY: Spec = Spec {
    name: "V-22 OSPREY", speed: 56.0, back: 11.0, strafe: 10.0, turn: 0.75, climb: 9.5, agility: 0.55, room: 12.5, clearance: 8.0,
    body: (1.95, -6.4, 8.6), pick: (2.6, 5.6), seats: &OSPREY_SEATS, helm: OSPREY_EYE, ride: Ride::Inside,
};
const fn bench(k: usize) -> Vec3 {
    Vec3::new(if k % 2 == 0 { -BENCH_X } else { BENCH_X }, BENCH_Y, BENCH_Z[k / 2])
}
/// The ones by the cockpit fill up first, so nobody has to step over anybody.
const DROPSHIP_SEATS: [Vec3; 10] = [bench(0), bench(1), bench(2), bench(3), bench(4), bench(5), bench(6), bench(7), bench(8), bench(9)];
/// Where the pilot sees from.
pub const PILOT_EYE: Vec3 = Vec3::new(PILOT.x, PILOT.y + 0.78, PILOT.z + 0.14);
const DROPSHIP: Spec = Spec {
    name: "DROPSHIP", speed: 62.0, back: 16.0, strafe: 17.0, turn: 0.95, climb: 13.0, agility: 0.80, room: 10.0, clearance: 6.5,
    body: (2.1, -5.6, 7.6), pick: (2.4, 5.6), seats: &DROPSHIP_SEATS, helm: PILOT_EYE, ride: Ride::Sitting,
};
const BOAT: Spec = Spec {
    name: "BOAT", speed: 19.0, back: 5.0, strafe: 0.0, turn: 0.95, climb: 0.0, agility: 0.75, room: 6.0, clearance: 2.4,
    body: (1.6, -5.0, 5.0), pick: (0.9, 3.8), seats: &BOAT_SEATS, helm: BOAT_HELM, ride: Ride::Standing,
};
const JET_SKI: Spec = Spec {
    name: "JET SKI", speed: 32.0, back: 7.0, strafe: 0.0, turn: 2.6, climb: 0.0, agility: 2.4, room: 2.6, clearance: 1.0,
    body: (0.55, -1.45, 1.45), pick: (0.55, 1.5), seats: &JETSKI_SEATS, helm: JETSKI_HELM, ride: Ride::Sitting,
};

impl VehicleKind {
    pub fn mount(self) -> Option<&'static Mount> {
        match self {
            Self::Apc => Some(&APC_MOUNT),
            Self::Tank => Some(&TANK_MOUNT),
            Self::MediumTank => Some(&MEDIUM_MOUNT),
            _ => None,
        }
    }

    pub fn spec(self) -> &'static Spec {
        match self {
            Self::BlackHawk => &BLACK_HAWK,
            Self::LittleBird => &LITTLE_BIRD,
            Self::Osprey => &OSPREY,
            Self::Dropship => &DROPSHIP,
            Self::Earthmover => &wheels::EARTHMOVER,
            Self::Rover => &wheels::ROVER,
            Self::Apc => &wheels::APC,
            Self::Tank => &wheels::TANK,
            Self::MediumTank => &wheels::MEDIUM_TANK,
            Self::Hatchback => &wheels::HATCHBACK,
            Self::Suv => &wheels::SUV,
            Self::PanelVan => &wheels::PANEL_VAN,
            Self::Boat => &BOAT,
            Self::JetSki => &JET_SKI,
            Self::Motorcycle => &wheels::MOTORCYCLE,
            Self::Car => &wheels::CAR,
            Self::Van => &wheels::VAN,
            Self::Humvee => &wheels::HUMVEE,
            Self::Truck => &wheels::TRUCK,
            Self::Bus => &wheels::BUS,
            Self::Dozer => &wheels::DOZER,
            Self::SchoolBus => &wheels::SCHOOL_BUS,
        }
    }

    pub fn flies(self) -> bool {
        matches!(self, Self::BlackHawk | Self::LittleBird | Self::Osprey | Self::Dropship)
    }

    pub fn floats(self) -> bool {
        matches!(self, Self::Boat | Self::JetSki)
    }
}

/// What the driver asks for, each from -1 to 1.
#[derive(Copy, Clone, Debug, Default)]
pub struct Controls {
    pub forward: f32,
    /// Positive to the left, like `turn`.
    pub strafe: f32,
    pub turn: f32,
    pub lift: f32,
    pub pitch: f32,
    pub roll: f32,
}

/// Rotor power needed to leave the ground.
const FLY_POWER: f32 = 0.85;
const CEILING: f32 = 130.0;
/// Height over the water where an aircraft waits.
const HOVER: f32 = 14.0;
/// Seconds an ordered vehicle waits for the soldiers that are getting on.
const PATIENCE: f32 = 16.0;
/// Seconds that the ramp of the dropship takes, how fast people walk on it and the way from its foot to its hinge.
const RAMP_TIME: f32 = 1.5;
const AISLE_PACE: f32 = 2.7;
const RAMP_WAY: f32 = 3.0;
/// Forward tilt of the engines of the tiltrotor in cruise.
const FULL_TILT: f32 = 1.40;

/// Where a vehicle goes on its own.
#[derive(Copy, Clone, Debug)]
struct Order {
    goal: Vec2,
    /// Lands there instead of waiting in the air.
    land: bool,
    /// Altitude of the trip.
    cruise: f32,
    /// Over the goal already, going down.
    down: bool,
    wait: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Vehicle {
    pub kind: VehicleKind,
    /// Wheels of an aircraft, waterline of a boat.
    pub pos: Vec3,
    vel: Vec3,
    pub yaw: f32,
    pitch: f32,
    pub roll: f32,
    /// 0 stopped, 1 ready to fly.
    pub power: f32,
    spin: f32,
    /// Engines of the tiltrotor: 0 up, 1 forward.
    tilt: f32,
    pub selected: bool,
    order: Option<Order>,
    route: sea_route::Route,
    /// What is left in the tank, from 0 to 1.
    pub fuel: f32,
    /// Structural health of the vehicle (repaired with Repair Kit or Welder).
    pub hp: f32,
    pub max_hp: f32,
    pub faults: damage::Faults,
    pub blaze: fire::Blaze,
    pub(super) cannon_delay: f32,
    pub tip: rollover::Tip,
    /// Model, size and color of what has wheels.
    look: (MeshId, f32, [f32; 4]),
    /// Red lights on, for the brake and for the reverse.
    braking: bool,
    last_track_pos: Option<Vec3>,
    /// Angle of the front wheels.
    steer: f32,
    /// Way to its goal, seconds without moving (negative while it backs off) and times it got stuck.
    heading: Vec2,
    stuck: f32,
    tries: u8,
    /// Side it turns to on the way to its goal: 1 is left.
    side: f32,
    /// Turret of the carrier: where it points and seconds until its next shot.
    gun: (f32, f32),
    /// How high its gun aims, and meters that its tracks have run, the right one first.
    lift: f32,
    belts: [f32; 2],
    /// Seconds until the next shell of a tank.
    reload: f32,
    /// Ramp of the dropship, from 0, closed, to 1, down, and whether it should be down.
    pub ramp: f32,
    pub ramp_down: bool,
    /// Somebody is walking on the ramp: it does not move up.
    pub on_ramp: bool,
    /// On the ground in the last frame.
    landed: bool,
    /// Ground/water contact state for suspension, jumps, and wave-crest hopping.
    pub grounded: bool,
    /// Vertical visual suspension compression offset (meters) and velocity (m/s).
    pub suspension_offset: f32,
    pub suspension_vel: f32,
    /// True while sliding/drifting laterally under handbrake or high slip.
    pub drifting: bool,
    /// Motocross wheelie pitch offset (negative = nose up).
    pub wheelie: f32,
    /// Flies without leaning, for who stands inside.
    pub steady: bool,
    /// Meters that it went down in the water; what sinks does not come back.
    pub sunk: f32,
    pub(super) water_contact: Option<WaterContact>,
    /// Contiguous occupant slot span in `Vehicles::seats`.
    pub seat_span: Option<seats::SeatSpan>,
    /// Direct-control FPS-style weapon state for armed vehicles.
    pub direct_weapon: weapons::DirectWeaponState,
    /// Selectable AI loiter/orbit/hold behavior mode.
    pub ai_mode: weapons::AiBehavior,
    /// Helicopter fast-rope deployment and descending rider state.
    pub fast_rope: ropes::FastRopeState,
    /// Helicopter winch / sling-load suspended cargo state.
    pub sling_load: ropes::SlingLoadState,
}

#[derive(Copy, Clone, Debug)]
pub(super) enum WaterContact {
    Impact(Vec3, f32),
    Wake(Vec3, f32, Vec2),
}

impl Vehicle {
    pub fn new(kind: VehicleKind, at: Vec2, yaw: f32) -> Self {
        let y = if !kind.floats() { terrain_height(at.x, at.y) } else { 0.0 };
        let max_hp = match kind {
            VehicleKind::Tank | VehicleKind::MediumTank => 900.0,
            VehicleKind::Apc | VehicleKind::Dropship | VehicleKind::Osprey | VehicleKind::BlackHawk => 500.0,
            VehicleKind::Truck | VehicleKind::Bus | VehicleKind::SchoolBus | VehicleKind::Dozer | VehicleKind::Earthmover | VehicleKind::Humvee => 360.0,
            VehicleKind::Motorcycle | VehicleKind::JetSki => 120.0,
            _ => 240.0,
        };
        let direct_weapon = weapons::mount_spec(kind)
            .map(weapons::DirectWeaponState::new)
            .unwrap_or_default();
        Self {
            kind, pos: Vec3::new(at.x, y, at.y), vel: Vec3::ZERO, yaw, pitch: 0.0, roll: 0.0, power: 0.0, spin: 0.6, tilt: 0.0,
            selected: false, order: None, route: sea_route::Route::default(),
            faults: Default::default(), blaze: Default::default(), cannon_delay: 0.0, tip: Default::default(), fuel: 1.0, hp: max_hp, max_hp, look: (MeshId::Saloon, 1.0, [1.0; 4]), braking: false, last_track_pos: None, steer: 0.0, heading: Vec2::ZERO, stuck: 0.0, tries: 0, side: 0.0, gun: (yaw, 0.0), lift: 0.0, belts: [0.0; 2], reload: 0.0,
            ramp: 1.0, ramp_down: true, on_ramp: false, landed: true, grounded: true, suspension_offset: 0.0, suspension_vel: 0.0, drifting: false, wheelie: 0.0, steady: false, sunk: 0.0, water_contact: None,
            seat_span: None, direct_weapon, ai_mode: weapons::AiBehavior::Idle,
            fast_rope: ropes::FastRopeState::default(),
            sling_load: ropes::SlingLoadState::default(),
        }
    }

    pub fn repair(&mut self, amount: f32) -> bool {
        if !self.needs_repair() || amount <= 0.0 {
            return false;
        }
        let rest = self.faults.service(amount);
        self.hp = (self.hp + rest).min(self.max_hp);
        true
    }

    pub fn needs_repair(&self) -> bool {
        self.hp > 0.0 && !self.on_fire() && self.work_left() > 0.001
    }

    pub fn spec(&self) -> &'static Spec {
        self.kind.spec()
    }

    pub fn name(&self) -> &'static str {
        if self.kind.rolls() { self.wheels_name() } else { self.spec().name }
    }

    /// Going somewhere by itself.
    pub fn ordered(&self) -> bool {
        self.order.is_some()
    }

    fn grounded(&self, world: &World) -> bool {
        // Under the decks of the big ship there is no ground either.
        (-2.0..0.08).contains(&(self.pos.y - terrain_height(self.pos.x, self.pos.z))) && world.walkable(self.xz())
    }

    pub fn rotation(&self) -> Quat {
        let roll = if self.tip.righting > 0.0 {
            self.roll * (1.0 - 0.30 * self.tip.righting)
        } else {
            self.roll
        };
        Quat::from_euler(EulerRot::YXZ, self.yaw, self.pitch, roll)
    }

    pub fn xz(&self) -> Vec2 {
        Vec2::new(self.pos.x, self.pos.z)
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    pub fn velocity(&self) -> Vec3 {
        self.vel
    }

    pub fn slow_by(&mut self, drag: f32) {
        self.vel *= (1.0 - drag).clamp(0.0, 1.0);
    }

    pub fn seats(&self) -> &'static [Vec3] {
        self.spec().seats
    }

    /// Where the driver's feet are.
    pub fn helm(&self) -> Vec3 {
        let eye = self.spec().helm;
        self.pos + self.rotation() * if self.kind.shows_driver() { eye } else { eye - Vec3::Y * 1.52 }
    }

    /// What the driver sees from.
    pub fn eye(&self) -> Vec3 {
        self.helm() + self.rotation() * if matches!(self.kind, VehicleKind::Motorcycle | VehicleKind::JetSki) { Vec3::new(0.0, 0.55, 0.65) } else { Vec3::Y * 1.52 }
    }

    /// People can get in and out: standing on something solid, or next to it for a boat.
    pub fn docked(&self, world: &World) -> bool {
        if self.kind.rolls() {
            return self.speed() < 2.0;
        }
        if self.kind.flies() { self.grounded(world) } else { self.speed() < 4.0 && self.shore(world).distance(self.xz()) < BOARD_REACH }
    }

    pub fn has_ramp(&self) -> bool {
        self.kind == VehicleKind::Dropship
    }

    /// Whether people can walk in: always, unless a ramp is up.
    pub fn is_open(&self) -> bool {
        !self.has_ramp() || self.ramp >= 1.0
    }

    /// Moves the ramp. It only goes down on the ground, and by itself after a landing.
    fn work_ramp(&mut self, dt: f32, wants_up: bool, world: &World) {
        let landed = self.grounded(world);
        if wants_up || !landed {
            self.ramp_down = false;
        } else if !self.landed {
            self.ramp_down = true;
        }
        self.landed = landed;
        let step = dt / RAMP_TIME;
        if self.ramp_down {
            self.ramp = (self.ramp + step).min(1.0);
        } else if !self.on_ramp {
            self.ramp = (self.ramp - step).max(0.0);
        }
    }

    /// Place and heading, seen from the ship, of who has walked `way` meters from the foot of the ramp to `seat`.
    fn aisle(seat: Vec3, way: f32) -> (Vec3, f32, bool) {
        let side = seat.x.signum();
        let lane = side * 0.34;
        let (foot, sill) = (Vec3::new(lane, 0.05, -4.95 - 2.65), Vec3::new(lane, FLOOR, -4.95));
        let along = seat.z - sill.z;
        let (up, across) = (RAMP_WAY, seat.x.abs() - 0.34);
        if way < up {
            let z = foot.z + (sill.z - foot.z) * (way / up).max(0.0);
            (Vec3::new(lane, ramp_height(z).min(FLOOR), z), 0.0, false)
        } else if way < up + along {
            (Vec3::new(lane, FLOOR, sill.z + way - up), 0.0, false)
        } else {
            let k = ((way - up - along) / across).clamp(0.0, 1.0);
            // Turns its back to the bench and sits down.
            (Vec3::new(lane + side * across * k, if k > 0.999 { seat.y } else { FLOOR }, seat.z), -side * FRAC_PI_2, k > 0.999)
        }
    }

    /// Length of that way.
    fn way(seat: Vec3) -> f32 {
        RAMP_WAY + seat.z + 4.95 + seat.x.abs() - 0.34
    }

    /// Closest place to stand.
    fn shore(&self, world: &World) -> Vec2 {
        world.foothold(self.xz(), 0.5)
    }

    fn at(&self, local: Vec2) -> Vec2 {
        let d = Quat::from_rotation_y(self.yaw) * Vec3::new(local.x, 0.0, local.y);
        self.xz() + Vec2::new(d.x, d.z)
    }

    /// Distance from `p` to the hull, on the ground plane.
    pub(super) fn gap(&self, p: Vec2) -> f32 {
        let (center, (half, back, front), _, _) = self.hull_box();
        let d = Quat::from_rotation_y(-self.yaw) * Vec3::new(p.x - center.x, 0.0, p.y - center.y);
        Vec2::new((d.x.abs() - half).max(0.0), (d.z - front).max(back - d.z).max(0.0)).length()
    }

    /// Takes in the wounded and looks after them: ambulances, and the big aircraft with a cabin.
    pub fn medical(&self) -> bool {
        matches!(self.kind, VehicleKind::BlackHawk | VehicleKind::Osprey | VehicleKind::Dropship) || self.kind == VehicleKind::Van && self.look.0 == MeshId::Ambulance
    }

    /// Where to stand on each side to load somebody.
    pub(super) fn doors(&self, world: &World) -> [Vec2; 2] {
        [0, 1].map(|i| self.door(i, world))
    }

    /// Where soldier `i` waits to get on.
    fn door(&self, i: usize, world: &World) -> Vec2 {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        match self.kind {
            VehicleKind::BlackHawk => self.at(Vec2::new(side * 2.6, 0.2)),
            VehicleKind::LittleBird => self.at(Vec2::new(side * 2.0, 0.3)),
            VehicleKind::Osprey => self.at(Vec2::new(side * 0.5, -9.2)),
            VehicleKind::Dropship => self.at(Vec2::new(side * 0.5, -7.4)),
            VehicleKind::Boat | VehicleKind::JetSki => self.shore(world),
            _ => self.at(Vec2::new(side * (self.spec().body.0 + 0.8), 0.0)),
        }
    }

    /// Something else moves it, at `vel`.
    pub fn push(&mut self, vel: Vec3, dt: f32) {
        self.vel += (vel - self.vel) * (1.0 - (-3.0 * dt).exp());
    }

    /// Takes it to `at`, still on the ground or on its way in the air.
    pub fn warp(&mut self, at: Vec3, yaw: f32) {
        let aloft = at.y - terrain_height(at.x, at.z) > 0.1;
        (self.pos, self.yaw, self.pitch, self.roll, self.order, self.tip) = (at, yaw, 0.0, 0.0, None, Default::default());
        self.vel = if aloft { Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.0, 46.0) } else { Vec3::ZERO };
        (self.power, self.landed) = (if aloft { 1.0 } else { self.power }, !aloft);
        (self.grounded, self.suspension_offset, self.suspension_vel, self.drifting, self.wheelie) = (!aloft, 0.0, 0.0, false, 0.0);
        (self.ramp, self.ramp_down) = if aloft { (0.0, false) } else { (1.0, true) };
    }

    // The vehicle owns its pose, even across warps and atmosphere transitions.
    // Reuse the one-body buffer and carry angular momentum between manual steps.
    fn free_flight(&mut self, dt: f32, c: Controls, fleet: &mut SpaceFleet) {
        let omega = if fleet.is_empty() { Vec3::ZERO } else { fleet.omega(0) };
        fleet.clear();
        let fast = voyage::boost(self.pos);
        fleet.push(self.pos, self.vel, self.rotation(), 1.0, Vec3::splat(1.0),
            Vec3::new(18.0, 18.0, 38.0) * fast, Vec3::splat(2.5), 1.0);
        (fleet.wx[0], fleet.wy[0], fleet.wz[0]) = (omega.x, omega.y, omega.z);
        fleet.set_controls(0, Vec3::new(c.strafe, c.lift, c.forward), Vec3::new(c.pitch, c.turn, c.roll));
        fleet.step(&SpaceParams {
            dt, bounds_half: 0.0, collision_mode: SpaceCollision::None,
            assist: 0.8, lin_damp: 0.85, max_speed: self.spec().speed * fast,
            ..SpaceParams::default()
        }, &[]);
        self.vel = fleet.vel(0);
        (self.yaw, self.pitch, self.roll) = fleet.rot(0).to_euler(EulerRot::YXZ);
        self.move_in_space(fleet.pos(0));
    }

    fn move_in_space(&mut self, asked: Vec3) {
        self.pos = voyage::confine(starship::berth(self.pos, asked));
        if self.pos != asked {
            let n = (self.pos - asked).normalize();
            self.vel -= n * self.vel.dot(n).min(0.0);
        }
    }

    fn fly(&mut self, dt: f32, driven: Option<Controls>, world: &World, fleet: Option<&mut SpaceFleet>) {
        let spec = self.spec();
        let floor = terrain_height(self.pos.x, self.pos.z);
        let grounded = self.grounded(world);
        // Without a pilot the engine only stops on the ground.
        let wrecked = self.hp <= 0.0;
        let run = !wrecked && (driven.is_some() || !grounded);
        self.power = (self.power + if run { dt / 2.6 } else { -dt / 5.0 }).clamp(0.0, 1.0);
        let rate = if self.kind == VehicleKind::LittleBird { 34.0 } else { 24.0 };
        self.spin = (self.spin + dt * rate * self.power * self.power) % TAU;
        let ahead = (Quat::from_rotation_y(-self.yaw) * self.vel).z;
        let tilt = if self.kind == VehicleKind::Osprey { ((ahead - 7.0) / 34.0).clamp(0.0, 1.0) } else { 0.0 };
        self.tilt += (tilt - self.tilt) * (1.0 - (-1.6 * dt).exp());
        let c = driven.unwrap_or_default();
        if grounded && (c.lift <= 0.0 || self.power < FLY_POWER || self.has_ramp() && self.ramp > 0.0) {
            self.vel = Vec3::ZERO;
            self.pos.y = floor;
            self.pitch *= (-6.0 * dt).exp();
            self.roll *= (-6.0 * dt).exp();
            return;
        }
        if let Some(fleet) = fleet {
            self.free_flight(dt, c, fleet);
            return;
        }
        self.yaw += c.turn * spec.turn * dt;
        let heading = Quat::from_rotation_y(self.yaw);
        let fast = if in_space(self.pos) { voyage::boost(self.pos) } else { 1.0 };
        let want = heading * Vec3::new(c.strafe * spec.strafe, 0.0, c.forward * if c.forward > 0.0 { spec.speed } else { spec.back }) * fast;
        let before = self.vel;
        let ease = 1.0 - (-spec.agility * dt).exp();
        self.vel.x += (want.x - self.vel.x) * ease;
        self.vel.z += (want.z - self.vel.z) * ease;
        if wrecked {
            self.vel.y = (self.vel.y - 9.81 * dt).max(-48.0);
        } else {
            self.vel.y += (c.lift * spec.climb * fast - self.vel.y) * (1.0 - (-2.2 * dt).exp());
        }
        let accel = Quat::from_rotation_y(-self.yaw) * ((self.vel - before) / dt.max(1e-4));
        let local = Quat::from_rotation_y(-self.yaw) * self.vel;
        let lean = 1.0 - (-3.0 * dt).exp();
        let most = if self.steady { 0.30 } else { 1.0 };
        self.pitch += (most * (accel.z * 0.016 + local.z * 0.005 * (1.0 - self.tilt)).clamp(-0.32, 0.36) - self.pitch) * lean;
        self.roll += (most * (-accel.x * 0.016 - c.turn * (0.05 + local.z.max(0.0) * 0.009)).clamp(-0.40, 0.40) - self.roll) * lean;

        let from = self.pos;
        if in_space(from) {
            self.move_in_space(from + self.vel * dt);
            return;
        }
        self.pos += self.vel * dt;
        // Under the level of the deck, its side is a wall.
        let clear = keep_off_hull(self.xz(), spec.clearance);
        if self.pos.y < DECK_H - 0.4 && from.y < DECK_H - 0.4 && clear != self.xz() && world.map_id == MapId::Carrier {
            self.pos = Vec3::new(clear.x, self.pos.y, clear.y);
        }
        let y = self.pos.y;
        let mut at = self.xz();
        world.near(at, spec.clearance, |c| {
            if y < c.max.y + 0.3 && y + 4.0 > c.min.y {
                at = c.resolve_circle_xz(at, spec.clearance);
            }
        });
        self.pos = Vec3::new(at.x, y, at.y);
        let strange = world.map_id == MapId::HiveWorld;
        let limit = if strange { hive_world::HALF - 10.0 } else { world.arena_half_size };
        self.pos.x = self.pos.x.clamp(-limit, limit);
        self.pos.z = self.pos.z.clamp(-limit, limit);
        let floor = terrain_height(self.pos.x, self.pos.z);
        // Over the sea it stops just above the waves.
        let surface = super::water_contact::level(world, self.pos);
        let lowest = if strange {
            floor.max(hive_world::WATER + 0.4)
        } else if wrecked {
            surface.unwrap_or(floor).max(floor)
        } else if world.walkable(self.xz()) {
            floor.max(surface.map_or(floor, |level| level + 1.6))
        } else {
            surface.map_or(floor + 1.6, |level| floor.max(level + 1.6))
        };
        let descent = -self.vel.y;
        if descent > 2.5 {
            let impact = super::water_contact::entry(world, from, self.pos).or_else(|| {
                let level = surface?;
                (self.pos.y < lowest && (lowest - level - 1.6).abs() < 0.001 && from.y > lowest)
                    .then_some(self.pos.with_y(level))
            });
            if let Some(hit) = impact {
                self.water_contact = Some(WaterContact::Impact(hit, (0.65 + descent * 0.095).min(3.2)));
            }
        }
        if self.pos.y < lowest {
            self.pos.y = self.pos.y.max(lowest);
            self.vel.y = self.vel.y.max(0.0);
        }
        self.pos.y = self.pos.y.min(if strange { voyage::TOP } else { CEILING });
    }

    fn sail(&mut self, dt: f32, driven: Option<Controls>, world: &World, time: f32) {
        let c = driven.unwrap_or_default();
        let is_jetski = self.kind == VehicleKind::JetSki;
        let spec = self.spec();
        let draft = if is_jetski { 0.22 } else { 0.35 };
        let half_len = if is_jetski { 1.35 } else { 4.5 };
        let half_beam = if is_jetski { 0.55 } else { 1.6 };
        let max_bank = if is_jetski { 0.66 } else { 0.24 }; // ~38 deg inward banking on JetSki
        let plane_lift = if is_jetski { 0.16 } else { 0.12 };
        let hull_probes = if is_jetski { [-1.2f32, 0.0, 1.2] } else { [-3.8, 0.0, 3.8] };
        let hull_margin = if is_jetski { 1.0 } else { 2.4 };

        self.power += ((c.forward.abs().max(if driven.is_some() { 0.25 } else { 0.0 })) - self.power) * (1.0 - (-2.0 * dt).exp());
        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let mut along = self.vel.dot(ahead);

        if self.grounded {
            // Jet ski carves briskly with jet thrust; boat answers the rudder as water flows past.
            let turn_auth = if is_jetski {
                let speed_k = (along.abs() / 3.5).clamp(0.28, 1.0);
                if along < -0.4 { -speed_k } else { speed_k }
            } else {
                (along / 7.0).clamp(-0.5, 1.0)
            };
            self.yaw += c.turn * turn_auth * spec.turn * dt;
            let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
            let push = c.forward * if c.forward > 0.0 { spec.speed } else { spec.back };
            along = along + (push - along) * (1.0 - (-spec.agility * dt).exp());
            let slip = self.vel - ahead * self.vel.dot(ahead);
            let slip_damp = if is_jetski { -4.2 } else { -2.4 };
            let xz_vel = ahead * along + Vec3::new(slip.x, 0.0, slip.z) * (slip_damp * dt).exp();
            self.vel.x = xz_vel.x;
            self.vel.z = xz_vel.z;
        } else {
            // Airborne off a wave crest: preserve horizontal momentum under light air drag.
            let air_drag = (-0.15 * dt).exp();
            self.vel.x *= air_drag;
            self.vel.z *= air_drag;
        }

        let ahead = Quat::from_rotation_y(self.yaw) * Vec3::Z;
        let from = self.pos;
        self.pos.x += self.vel.x * dt;
        self.pos.z += self.vel.z * dt;
        if world.map_id == MapId::Carrier {
            for reach in hull_probes {
                let p = self.xz() + Vec2::new(ahead.x, ahead.z) * reach;
                let push = keep_out(p, hull_margin) - p;
                if push != Vec2::ZERO {
                    self.pos += Vec3::new(push.x, 0.0, push.y);
                    let n = Vec3::new(push.x, 0.0, push.y).normalize_or_zero();
                    self.vel -= n * self.vel.dot(n).min(0.0);
                }
            }
        }
        let limit = world.arena_half_size;
        self.pos.x = self.pos.x.clamp(-limit, limit);
        self.pos.z = self.pos.z.clamp(-limit, limit);

        let ahead2 = Vec2::new(ahead.x, ahead.z);
        let fast = (along / spec.speed).clamp(0.0, 1.0);
        let (wave_y, wave_pitch, wave_roll) = if let Some(made) = &world.made {
            let center = self.xz();
            let bed = terrain_height(center.x, center.y);
            let water = made.plan.water_at(center, bed);
            let floats = water.filter(|surface| hull_probes.into_iter().all(|offset| {
                let p = center + ahead2 * offset;
                let bed = terrain_height(p.x, p.y);
                surface.level - bed >= draft && made.plan.water_at(p, bed).is_some_and(|s| s.level == surface.level)
            }));
            if let Some(surface) = floats {
                let sea = made.plan.sea(time);
                let base_level = surface.level;
                crate::game::lab::water::ride_waves_5pt(
                    center,
                    ahead2,
                    half_len,
                    half_beam,
                    |p| {
                        let wave = if let Some(sea) = sea {
                            sea.surface(p).x
                        } else {
                            0.05 * (time * 1.4 + p.x * 0.24 + p.y * 0.19).sin()
                                + 0.03 * (time * 2.2 - p.x * 0.16 + p.y * 0.26).sin()
                        };
                        base_level + wave
                    },
                )
            } else {
                self.pos = from;
                self.vel = Vec3::ZERO;
                self.grounded = true;
                let bed = terrain_height(from.x, from.z);
                self.pos.y = made.plan.water_at(self.xz(), bed).map_or(bed, |s| s.level);
                return;
            }
        } else {
            crate::game::lab::water::ride_waves_5pt(
                self.xz(),
                ahead2,
                half_len,
                half_beam,
                |p| 0.07 * (time * 1.3 + p.x * 0.22 + p.y * 0.18).sin() + 0.04 * (time * 2.1 + 1.0 - p.x * 0.15 + p.y * 0.28).sin(),
            )
        };

        let target_y = wave_y + plane_lift * fast;
        let ease = 1.0 - (if is_jetski { -6.5 } else { -3.0 } * dt).exp();

        if self.grounded {
            // Wave-crest hopping: hitting a steep wave crest at high speed launches airborne.
            let crest_thresh = if is_jetski { 0.55 } else { 0.80 };
            let slope_up = -wave_pitch; // positive when bow is higher than stern
            let drop_gap = self.pos.y - target_y;
            if fast > crest_thresh && (slope_up > 0.065 || drop_gap > 0.18) {
                let launch_vy = (along * slope_up.max(0.08) * if is_jetski { 1.15 } else { 0.65 })
                    .clamp(if is_jetski { 1.8 } else { 1.1 }, if is_jetski { 6.2 } else { 3.2 });
                self.grounded = false;
                self.vel.y = launch_vy;
                self.pos.y += self.vel.y * dt;
            } else {
                self.pos.y = target_y;
                self.vel.y = 0.0;
                let bow_lift = if is_jetski { -0.14 } else { -0.10 } * fast;
                self.pitch += (bow_lift + wave_pitch - self.pitch) * ease;
                self.roll += (-c.turn * max_bank * fast + wave_roll - self.roll) * ease;
            }
        } else {
            self.vel.y -= 9.81 * dt;
            self.pos.y += self.vel.y * dt;
            if is_jetski && driven.is_some() {
                // Mid-air pitch (W/S) and roll/whip (A/D) control on JetSki jumps.
                self.pitch = (self.pitch + c.forward * 1.8 * dt).clamp(-0.65, 0.55);
                self.roll = (self.roll - c.turn * 2.2 * dt).clamp(-0.75, 0.75);
            }
            if self.pos.y <= target_y {
                let impact_vy = -self.vel.y;
                if impact_vy > 1.6 {
                    self.water_contact = Some(WaterContact::Impact(
                        self.pos.with_y(wave_y),
                        (0.42 + impact_vy * 0.18).min(2.2),
                    ));
                }
                self.pos.y = target_y;
                self.vel.y = 0.0;
                self.grounded = true;
            }
        }
    }

    /// Controls that carry out the order of an aircraft. Drops the order once it is done.
    fn autopilot(&mut self, world: &World) -> Controls {
        let Some(mut o) = self.order else { return Controls::default() };
        let spec = self.spec();
        let to = o.goal - self.xz();
        let d = to.length();
        let height = self.pos.y - terrain_height(self.pos.x, self.pos.z);
        o.down |= d < 1.6 && self.vel.length() < 4.0;
        let over_goal = terrain_height(o.goal.x, o.goal.y) + HOVER;
        if o.down && if o.land { self.grounded(world) } else { (self.pos.y - over_goal).abs() < 1.0 } {
            self.order = None;
            return Controls::default();
        }
        self.order = Some(o);
        // Straight up first, clear of what is parked around.
        let go = if o.down || height > 6.0 { 1.0 } else { 0.0 };
        let v = to.normalize_or_zero() * (d * 0.40 * spec.agility.min(1.0)).min(spec.speed) * go;
        let v = Quat::from_rotation_y(-self.yaw) * Vec3::new(v.x, 0.0, v.y);
        let off = wrap(to.x.atan2(to.y) - self.yaw);
        Controls {
            pitch: 0.0, roll: 0.0,
            forward: (v.z / if v.z > 0.0 { spec.speed } else { spec.back }).clamp(-1.0, 1.0),
            strafe: (v.x / spec.strafe).clamp(-1.0, 1.0),
            turn: if d > 12.0 && go > 0.0 { (off * 1.6).clamp(-1.0, 1.0) } else { 0.0 },
            lift: if o.down && o.land { -(height * 0.20).clamp(0.20, 0.8) } else { ((if o.down { over_goal } else { o.cruise } - self.pos.y) * 0.25).clamp(-1.0, 1.0) },
        }
    }

    /// The same for a boat, along its route.
    fn helmsman(&mut self) -> Controls {
        let last = self.route.left() <= 1;
        let Some(next) = self.route.next() else {
            self.order = None;
            return Controls::default();
        };
        let to = next - self.xz();
        let d = to.length();
        if d < if last { 3.5 } else { 11.0 } {
            self.route.advance();
            return self.helmsman();
        }
        let off = wrap(to.x.atan2(to.y) - self.yaw);
        // Too close to turn towards it: backs off while it swings the bow.
        if d < 15.0 && off.abs() > 1.1 {
            return Controls { forward: -1.0, turn: -off.signum(), ..Default::default() };
        }
        let calm = if last { (d / 34.0).clamp(0.16, 1.0) } else { 1.0 };
        Controls { forward: calm * (1.25 - off.abs() * 0.9).clamp(0.30, 1.0), turn: (off * 1.8).clamp(-1.0, 1.0), ..Default::default() }
    }
}

/// Tiltrotor with its engines from 0, up, to 1, forward.
pub fn draw_osprey(renderer: &mut Renderer, pos: Vec3, rot: Quat, tilt: f32, spin: f32) {
    let model = Mat4::from_rotation_translation(rot, pos);
    let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
    renderer.submit(MeshId::Osprey, plain(model), pos + rot * Vec3::new(0.0, 2.6, -0.3), 10.2);
    for s in [-1.0f32, 1.0] {
        let hinge = model * Mat4::from_translation(OSPREY_HINGE * Vec3::new(s, 1.0, 1.0)) * Mat4::from_rotation_x(tilt * FULL_TILT);
        renderer.submit(MeshId::Nacelle, plain(hinge), hinge.w_axis.truncate(), 3.0);
        let hub = hinge * Mat4::from_translation(Vec3::Y * OSPREY_HUB) * Mat4::from_rotation_y(spin * s);
        renderer.submit(MeshId::ProRotor, plain(hub), hub.w_axis.truncate(), OSPREY_RADIUS);
    }
}

/// Moves `p` out of the ship, `margin` meters away.
pub fn keep_off_hull(p: Vec2, margin: f32) -> Vec2 {
    let mut p = p;
    // Twice: leaving one part of the hull can end inside the other.
    for _ in 0..2 {
        for d in DECK {
            let (lo, hi) = (Vec2::new(d[0], d[2]) - margin, Vec2::new(d[1], d[3]) + margin);
            if p.cmpgt(lo).all() && p.cmplt(hi).all() {
                let (a, b) = (p - lo, hi - p);
                let least = a.min_element().min(b.min_element());
                if least == b.x { p.x = hi.x } else if least == a.x { p.x = lo.x } else if least == a.y { p.y = lo.y } else { p.y = hi.y }
            }
        }
    }
    p
}

/// Moves `p` out of the ship and off the beaches, `margin` meters away.
fn keep_out(p: Vec2, margin: f32) -> Vec2 {
    off_shore(keep_off_hull(p, margin), margin)
}

/// `a` as the shortest turn, from -PI to PI.
fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

/// How far from a vehicle people can climb on.
const BOARD_REACH: f32 = 8.0;

#[derive(Default)]
pub struct Vehicles {
    pub six_dof: Option<SpaceFleet>,
    pub list: Vec<Vehicle>,
    /// The one the player drives.
    pub driving: Option<usize>,
    time: f32,
    last_dt: f32,
    wash: f32,
    /// Cars of the traffic that they ran into in this frame, and how hard they were pushed.
    pub hits: Vec<(usize, Vec2)>,
    /// Seat that the player took among the passengers.
    pub taken: Option<(u8, u8)>,
    /// Ship that is seen from inside, and the one on whose ramp the player stands.
    pub inside: Option<usize>,
    pub stepping: Option<usize>,
    /// Shells that the tanks fire in this frame.
    pub shells: Vec<Shell>,
    /// Aircraft lift-offs since the last sound update.
    pub takeoffs: Vec<Vec3>,
    /// Zero-allocation occupant seat pool indexed by each `Vehicle::seat_span`.
    pub seats: seats::SeatPool,
    /// Per-vehicle universal cargo inventory pool aligned with `self.list`.
    pub cargo: cargo::CargoPool,
}

/// Shell of a tank: muzzle, where it hits, and radius and damage there.
pub struct Shell {
    pub from: Vec3,
    pub to: Vec3,
    pub blast: (f32, f32),
}

impl Vehicles {
    /// Sandbox setup for a real physics-driven wreck.
    pub(super) fn drop_disabled_aircraft(&mut self, at: Vec3) {
        let mut aircraft = Vehicle::new(VehicleKind::BlackHawk, Vec2::new(at.x, at.z), 0.0);
        aircraft.pos.y = at.y;
        aircraft.vel.y = -12.0;
        aircraft.hurt_hull(1e6, true);
        self.list.push(aircraft);
    }

    /// Leaves an empty one at `at`.
    pub fn park(&mut self, kind: VehicleKind, at: Vec2, yaw: f32) {
        // The kinds that roll do not say which model they are.
        match kind {
            VehicleKind::Humvee => self.leave(MeshId::Humvee, at, yaw),
            VehicleKind::Motorcycle => self.leave(MeshId::Motorcycle, at, yaw),
            VehicleKind::Rover => self.leave(MeshId::Rover, at, yaw),
            VehicleKind::Apc => self.leave(MeshId::Apc, at, yaw),
            VehicleKind::Tank => self.leave(MeshId::Tank, at, yaw),
            VehicleKind::MediumTank => self.leave(MeshId::MediumTank, at, yaw),
            _ => self.list.push(Vehicle::new(kind, at, yaw)),
        }
    }

    /// Ensures every vehicle in `self.list` has an allocated `seat_span` and matching `CargoPool` slot.
    pub fn ensure_pools(&mut self) {
        while self.cargo.len() < self.list.len() {
            let kind = self.list[self.cargo.len()].kind;
            self.cargo.push_for(kind);
        }
        for v in &mut self.list {
            if v.seat_span.is_none() {
                v.seat_span = self.seats.alloc(v.kind);
            }
        }
    }

    pub fn reset(&mut self, map: MapId, allies: &mut AllyManager) {
        self.six_dof = None;
        self.list.clear();
        self.seats = seats::SeatPool::new();
        self.cargo.clear();
        self.takeoffs.clear();
        self.takeoffs.reserve(4);
        (self.driving, self.taken, self.inside, self.stepping) = (None, None, None, None);
        match map {
            MapId::Carrier => {}
            MapId::AirfieldRange => {
                // Helipads: Black Hawk, Little Bird, V-22 Osprey
                self.list.push(Vehicle::new(VehicleKind::BlackHawk, Vec2::new(190.0, -210.0), -FRAC_PI_2));
                self.list.push(Vehicle::new(VehicleKind::LittleBird, Vec2::new(190.0, -110.0), -FRAC_PI_2));
                self.list.push(Vehicle::new(VehicleKind::Osprey, Vec2::new(340.0, -210.0), -FRAC_PI_2));
                // Launch Pad: Marine Dropship
                self.list.push(Vehicle::new(VehicleKind::Dropship, Vec2::new(620.0, -130.0), 0.0));
                // Motor Pool: Battle Tank, Medium Tank, APC, Humvee, Motorcycle, Cars, Ambulance, Buses, Truck
                self.park(VehicleKind::Tank, Vec2::new(-380.0, -85.0), 0.0);
                self.park(VehicleKind::MediumTank, Vec2::new(-355.0, -85.0), 0.0);
                self.park(VehicleKind::Apc, Vec2::new(-330.0, -85.0), 0.0);
                self.park(VehicleKind::Humvee, Vec2::new(-305.0, -85.0), 0.0);
                self.park(VehicleKind::Motorcycle, Vec2::new(-280.0, -85.0), 0.0);
                self.leave(MeshId::Saloon, Vec2::new(-260.0, -85.0), 0.0);
                self.leave(MeshId::Ambulance, Vec2::new(-240.0, -85.0), 0.0);
                self.leave(MeshId::Truck, Vec2::new(-215.0, -85.0), 0.0);
                self.leave(MeshId::SchoolBus, Vec2::new(-185.0, -85.0), 0.0);
                self.leave(MeshId::Bus, Vec2::new(-155.0, -85.0), 0.0);
                // Naval Harbor: Assault Boat
                self.list.push(Vehicle::new(VehicleKind::Boat, Vec2::new(0.0, 390.0), 0.0));
                self.ensure_pools();
                return;
            }
            MapId::Desert => {
                for (at, yaw) in [(Vec2::new(-13.0, 4.0), 0.4), (Vec2::new(14.0, 4.0), -0.3)] {
                    self.leave(MeshId::Dozer, at, yaw);
                }
                self.list.push(Vehicle::new(VehicleKind::BlackHawk, STRIP, 0.0));
                self.list.push(Vehicle::new(VehicleKind::LittleBird, STRIP + Vec2::new(34.0, 0.0), 0.0));
                return;
            }
            MapId::HiveWorld => {
                for side in [-11.0f32, 11.0] {
                    self.list.push(Vehicle::new(VehicleKind::Dropship, starship::ORIGIN + Vec2::new(side, 3.0), 0.0));
                }
                return;
            }
            MapId::Terraformation => {
                for (at, yaw) in ESCORTS {
                    self.list.push(Vehicle::new(VehicleKind::Dropship, at, yaw));
                }
                self.leave(MeshId::Apc, APC_POST.0, APC_POST.1);
                self.leave(MeshId::Rover, ROVER_POST.0, ROVER_POST.1);
                self.leave(MeshId::Dozer, Vec2::new(-24.0, -8.0), 0.3);
                self.leave(MeshId::Rover, COLONY + Vec2::new(4.0, 9.0), 1.57);
                self.leave(MeshId::Rover, REFINERY + Vec2::new(-24.0, 24.0), 0.0);
                return;
            }
            MapId::GraphicsLab => {
                self.leave(MeshId::Tank, Vec2::new(-8.6, 5.4), 0.45);
                self.leave(MeshId::Apc, Vec2::new(8.4, 4.8), -0.55);
                self.list.push(Vehicle::new(VehicleKind::BlackHawk, Vec2::new(-16.0, -22.0), 0.5));
                return;
            }
            _ => return,
        }
        for (kind, (spot, _)) in [VehicleKind::BlackHawk, VehicleKind::LittleBird, VehicleKind::Osprey].into_iter().zip(HELI_SPOTS) {
            self.list.push(Vehicle::new(kind, spot, 0.0));
        }
        self.list.push(Vehicle::new(VehicleKind::Boat, Vec2::new(27.4, -112.0), 0.0));
        // The boat comes with its crew.
        let boat = self.list.len() - 1;
        for k in 0..6 {
            allies.enlist(k, self.list[boat].xz(), 0.0);
            if let Some(a) = allies.allies.last_mut() {
                a.seat = Some((boat as u8, k as u8));
            }
        }
        self.carry(allies);
    }

    /// The vehicle at hand for somebody at `p`.
    pub fn near(&self, p: Vec2, world: &World) -> Option<usize> {
        let reach = |v: &Vehicle| if v.kind.flies() { 3.2 } else { BOARD_REACH };
        (0..self.list.len()).filter(|&i| !self.list[i].kind.rolls() && self.list[i].gap(p) < reach(&self.list[i]) && self.list[i].docked(world)).min_by(|&a, &b| self.list[a].gap(p).total_cmp(&self.list[b].gap(p)))
    }

    pub fn aboard(&self, v: usize, allies: &AllyManager) -> usize {
        allies.allies.iter().filter(|a| a.seat.is_some_and(|s| s.0 as usize == v)).count()
    }

    /// Lowest seat of `v` that nobody has.
    pub(super) fn free_seat(&self, v: usize, allies: &AllyManager) -> Option<u8> {
        (0..self.list[v].seats().len() as u8).find(|&k| self.taken != Some((v as u8, k)) && allies.allies.iter().all(|a| a.seat != Some((v as u8, k))))
    }

    /// Lays wounded `i` on a free seat of `v`.
    pub(super) fn admit(&mut self, v: usize, i: usize, allies: &mut AllyManager) -> bool {
        let Some(seat) = self.free_seat(v, allies) else { return false };
        let whole = Vehicle::way(self.list[v].seats()[seat as usize]);
        let a = &mut allies.allies[i];
        (a.seat, a.stretcher, a.carried, a.selected) = (Some((v as u8, seat)), true, None, false);
        // Straight to its place: whoever brought it does not wait in the aisle.
        (a.aisle, a.leaving, a.order_pos, a.lift) = (whole, false, None, 0.0);
        self.carry(allies);
        true
    }

    /// Soldier `i` is fit again and gets off.
    pub(super) fn discharge(&mut self, i: usize, allies: &mut AllyManager, world: &World) {
        let Some((v, k)) = allies.allies[i].seat else { return };
        let out = self.exit(v as usize, k as usize, world);
        let lift = self.exit_lift(v as usize, out, world);
        let car = &mut self.list[v as usize];
        let a = &mut allies.allies[i];
        a.stretcher = false;
        if car.has_ramp() {
            (car.ramp_down, a.leaving) = (true, true);
            return;
        }
        (a.seat, a.stand, a.pos, a.was, a.order_pos, a.lift) = (None, None, out, out, None, lift);
    }

    /// Sends the selected units, or everybody around, to vehicle `v`. Returns how many go.
    pub fn call(&mut self, v: usize, allies: &mut AllyManager) -> usize {
        let at = self.list[v].xz();
        let picked = allies.allies.iter().any(|a| a.selected && a.is_up() && a.seat.is_none());
        let mine = self.taken.is_some_and(|s| s.0 as usize == v) as usize;
        let mut room = self.list[v].seats().len().saturating_sub(self.aboard(v, allies) + mine);
        self.list[v].ramp_down = true;
        let mut sent = 0;
        for a in &mut allies.allies {
            if room == 0 {
                break;
            }
            if a.is_up() && a.seat.is_none() && if picked { a.selected } else { a.pos.distance(at) < 45.0 } {
                a.boarding = Some(v as u8);
                room -= 1;
                sent += 1;
            }
        }
        sent
    }

    /// Everybody gets off vehicle `v`, if there is ground to step on. The driver stays.
    pub fn unload(&mut self, v: usize, allies: &mut AllyManager, world: &World) -> bool {
        if !self.list[v].docked(world) {
            return false;
        }
        if self.list[v].has_ramp() {
            // One after another down the ramp, first the ones next to it.
            self.list[v].ramp_down = true;
            for a in &mut allies.allies {
                if let Some(k) = a.seat.filter(|s| s.0 as usize == v && !a.leaving).map(|s| s.1 as usize) {
                    a.leaving = true;
                    let whole = Vehicle::way(self.list[v].seats()[k]);
                    if a.aisle >= whole {
                        a.aisle = whole + (4 - k / 2) as f32 * 0.7 + (k % 2) as f32 * 1.0;
                    }
                }
            }
            return true;
        }
        for a in allies.allies.iter_mut().filter(|a| a.seat.is_some_and(|s| s.0 as usize == v)) {
            let k = a.seat.take().map_or(0, |s| s.1 as usize);
            a.stand = None;
            a.pos = self.exit(v, k, world);
            a.lift = self.exit_lift(v, a.pos, world);
            a.order(a.pos, a.pos);
        }
        true
    }

    /// Where passenger `k` of vehicle `v` steps out.
    pub fn exit(&self, v: usize, k: usize, world: &World) -> Vec2 {
        let car = &self.list[v];
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let p = match car.kind {
            VehicleKind::BlackHawk => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(side * 3.0, 0.0, 2.2 - (k / 2) as f32 * 1.2),
            VehicleKind::LittleBird => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(side * 2.4, 0.0, 1.2 - (k / 2) as f32 * 1.3),
            VehicleKind::Dropship => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(((k % 4) as f32 - 1.5) * 1.3, 0.0, -8.0 - (k / 4) as f32 * 1.4),
            VehicleKind::Osprey => car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(((k % 4) as f32 - 1.5) * 1.3, 0.0, -10.2 - (k / 4) as f32 * 1.4),
            VehicleKind::Boat | VehicleKind::JetSki => {
                let shore = car.shore(world);
                let inland = (shore - car.xz()).normalize_or(Vec2::X);
                let q = shore + inland * (1.0 + (k / 4) as f32 * 1.5) + inland.perp() * ((k % 4) as f32 - 1.5) * 1.5;
                Vec3::new(q.x, 0.0, q.y)
            }
            _ => {
                let (half, _, front) = car.spec().body;
                let q = car.at(Vec2::new(-side * (half + 0.7), front * 0.3 - (k / 2) as f32 * 1.1));
                Vec3::new(q.x, 0.0, q.y)
            }
        };
        if car.kind.rolls() { world.hold(Vec2::new(p.x, p.z), 0.45, car.pos) } else { world.resolve_circle(Vec2::new(p.x, p.z), 0.45) }
    }

    /// Height over the ground of the feet of who gets out of `v` at `p`: on a highway they stay up.
    pub fn exit_lift(&self, v: usize, p: Vec2, world: &World) -> f32 {
        let car = &self.list[v];
        if car.kind.rolls() { world.road(p, car.pos) - terrain_height(p.x, p.y) } else { 0.0 }
    }

    /// The vehicle under the cursor.
    pub fn pick(&self, ray: &Ray) -> Option<usize> {
        let along = |v: &Vehicle| {
            let (height, radius) = v.spec().pick;
            let to = v.pos + Vec3::Y * height - ray.origin;
            let t = to.dot(ray.dir);
            (t > 0.0 && to.length_squared() - t * t < radius * radius).then_some(t)
        };
        (0..self.list.len()).filter_map(|i| along(&self.list[i]).map(|t| (i, t))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    pub fn select(&mut self, only: Option<usize>, add: bool) {
        for (i, v) in self.list.iter_mut().enumerate() {
            v.selected = only == Some(i) || add && v.selected;
        }
    }

    /// Box selection, in `0..1` screen coordinates.
    pub fn select_in_rect(&mut self, lo: Vec2, hi: Vec2, camera: &TacticalCamera, add: bool) {
        for v in &mut self.list {
            let inside = camera.world_to_screen01(v.pos + Vec3::Y * v.spec().pick.0).is_some_and(|p| p.cmpge(lo).all() && p.cmple(hi).all());
            v.selected = inside || add && v.selected;
        }
    }

    pub fn selected(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.list.len()).filter(|&i| self.list[i].selected)
    }

    /// Selected vehicles stay where they are; in the air, hovering.
    pub fn halt_selected(&mut self) {
        for v in self.list.iter_mut().filter(|v| v.selected) {
            v.order = None;
        }
    }

    /// Room for vehicle `i` to land at `p`: solid, level, and clear of props and other vehicles.
    fn can_land(&self, i: usize, p: Vec2, world: &World) -> bool {
        let room = self.list[i].spec().room;
        let h = |x: f32, z: f32| terrain_height(p.x + x, p.y + z);
        let level = [(3.0, 0.0), (-3.0, 0.0), (0.0, 3.0), (0.0, -3.0)].iter().all(|&(x, z)| (h(x, z) - h(0.0, 0.0)).abs() < 0.9);
        level
            && world.foothold(p, 3.5).distance(p) < 1e-2
            && world.colliders().all(|c| p.clamp(Vec2::new(c.min.x, c.min.z), Vec2::new(c.max.x, c.max.z)).distance(p) > room)
            && self.list.iter().enumerate().all(|(k, v)| {
                let taken = v.order.map_or(v.xz(), |o| o.goal);
                k == i || !v.kind.flies() || taken.distance(p) > (room + v.spec().room) * 0.9
            })
    }

    /// Sends vehicle `i` to `goal`: aircraft land if there is where, boats go around the ship and the
    /// islands and stop at the shore.
    pub fn send(&mut self, i: usize, goal: Vec2, world: &World) {
        let strange = world.map_id == MapId::HiveWorld;
        if strange && in_space(self.list[i].pos) {
            // Only a pilot takes a ship out of the hangar.
            return;
        }
        let limit = if strange { hive_world::HALF - 60.0 } else { world.arena_half_size - 6.0 };
        let goal = goal.clamp(Vec2::splat(-limit), Vec2::splat(limit));
        let from = self.list[i].xz();
        if self.list[i].kind.rolls() {
            let goal = world.resolve_circle(goal, 1.3);
            (self.list[i].stuck, self.list[i].tries, self.list[i].side) = (0.0, 0, 0.0);
            self.list[i].order = Some(Order { goal, land: false, cruise: 0.0, down: false, wait: PATIENCE });
            return;
        }
        if !self.list[i].kind.flies() {
            let goal = keep_out(goal, 3.4);
            self.list[i].route = sea_route::find(from, goal);
            self.list[i].order = Some(Order { goal, land: false, cruise: 0.0, down: false, wait: PATIENCE });
            return;
        }
        // The closest free spot, spiraling out from where the player pointed.
        let spot = if world.walkable(goal) { (0..90).map(|k| goal + Vec2::from_angle(k as f32 * 2.399) * (k as f32).sqrt() * 3.0).find(|&p| self.can_land(i, p, world)) } else { None };
        let goal = spot.unwrap_or(goal);
        let ground = |p: Vec2| terrain_height(p.x, p.y);
        // A short hop stays low; anything longer, or across the tower, goes over it. One altitude
        // for each aircraft, so their paths never meet.
        let room = self.list[i].spec().room;
        let tower = sea_route::crosses_box(from, goal, Vec2::new(TOWER[0], TOWER[2]) - room, Vec2::new(TOWER[1], TOWER[3]) + room);
        let cruise = if world.map_id.is_open() { 48.0 } else if from.distance(goal) > 70.0 || tower { DECK_H + TOWER_H + 20.0 } else { ground(from).max(ground(goal)) + 12.0 } + 8.0 * i as f32;
        self.list[i].order = Some(Order { goal, land: spot.is_some(), cruise, down: false, wait: PATIENCE });
    }

    pub fn send_selected(&mut self, goal: Vec2, world: &World) {
        let count = self.selected().count();
        let mut k = 0;
        for i in 0..self.list.len() {
            if self.list[i].selected {
                // Side by side, far enough for the largest rotors.
                let shift = (k as f32 - (count as f32 - 1.0) * 0.5) * if self.list[i].kind.rolls() { 5.0 } else { 24.0 };
                self.send(i, goal + Vec2::new(shift, 0.0), world);
                k += 1;
            }
        }
    }

    /// Z in the command view: the selected vehicles drop who they carry, or call soldiers.
    pub fn load_or_unload_selected(&mut self, allies: &mut AllyManager, world: &World) {
        for v in 0..self.list.len() {
            if self.list[v].selected {
                self.load_or_unload(v, allies, world);
            }
        }
    }

    /// Aboard already: they get off. Units selected on the ground get on.
    pub fn load_or_unload(&mut self, v: usize, allies: &mut AllyManager, world: &World) {
        let waiting = allies.allies.iter().any(|a| a.selected && a.seat.is_none());
        if self.aboard(v, allies) > 0 && !waiting {
            self.unload(v, allies, world);
        } else if self.list[v].docked(world) {
            self.call(v, allies);
        }
    }

    /// Passengers of a ship with a ramp walk to their seats, or back to the ground.
    fn walk_aisles(&mut self, dt: f32, allies: &mut AllyManager, world: &World) {
        for v in 0..self.list.len() {
            if !self.list[v].has_ramp() {
                continue;
            }
            let car = self.list[v];
            let mut crowded = false;
            for a in allies.allies.iter_mut().filter(|a| a.seat.is_some_and(|s| s.0 as usize == v)) {
                let k = a.seat.map_or(0, |s| s.1 as usize);
                let whole = Vehicle::way(car.seats()[k]);
                let before = a.aisle;
                if a.leaving && car.docked(world) {
                    if car.is_open() || a.aisle > RAMP_WAY + 0.4 {
                        a.aisle -= dt * AISLE_PACE;
                    }
                } else {
                    a.leaving = false;
                    a.aisle = (a.aisle + dt * AISLE_PACE).min(whole);
                }
                let walks = a.aisle != before && a.aisle > 0.0 && a.aisle < whole;
                a.gait = if walks { gait::stride(AISLE_PACE) } else { 0.0 };
                if walks {
                    a.walk_phase += dt * gait::pace(AISLE_PACE);
                }
                crowded |= a.aisle < RAMP_WAY + 0.3;
                if a.leaving && a.aisle <= 0.0 {
                    let (at, _, _) = Vehicle::aisle(car.seats()[k], 0.0);
                    let goal = self.exit(v, k, world);
                    (a.seat, a.stand, a.leaving, a.gait) = (None, None, false, 0.0);
                    a.pos = car.at(Vec2::new(at.x, at.z));
                    a.was = a.pos;
                    a.order(goal, goal);
                }
            }
            self.list[v].on_ramp = crowded || self.stepping == Some(v);
        }
    }

    /// Keeps the passengers on their seats.
    fn carry(&self, allies: &mut AllyManager) {
        for a in &mut allies.allies {
            if let Some((v, k)) = a.seat.filter(|s| self.list[s.0 as usize].has_ramp()) {
                let car = &self.list[v as usize];
                let seat = car.seats()[k as usize];
                let (at, turn, seated) = Vehicle::aisle(seat, a.aisle);
                let mut at = car.pos + car.rotation() * at;
                if a.aisle < RAMP_WAY {
                    at.y = at.y.max(terrain_height(at.x, at.z));
                }
                (a.pos, a.stand, a.stowed) = (Vec2::new(at.x, at.z), Some(at), true);
                a.yaw = car.yaw + turn + if a.leaving && !seated { PI } else { 0.0 };
                let hidden = car.ramp <= 0.0 && self.inside != Some(v as usize);
                a.ride = if hidden { Ride::Inside } else if seated { Ride::Sitting } else { Ride::Standing };
                continue;
            }
            a.stowed = false;
            if let Some((v, k)) = a.seat {
                let car = &self.list[v as usize];
                let at = car.pos + car.rotation() * car.seats()[k as usize];
                a.pos = Vec2::new(at.x, at.z);
                a.stand = Some(at);
                let out = if k % 2 == 0 { -1.0 } else { 1.0 };
                a.ride = car.spec().ride;
                a.yaw = car.yaw + out * match car.kind {
                    VehicleKind::LittleBird => FRAC_PI_2,
                    VehicleKind::Boat => 0.6,
                    VehicleKind::Motorcycle | VehicleKind::JetSki => 0.0,
                    _ => 1.1,
                };
            }
        }
    }

    /// Moves the vehicles and boards whoever reached the one that called them.
    pub fn update(&mut self, dt: f32, controls: Controls, world: &World, allies: &mut AllyManager, effects: &mut Effects) {
        self.hits.clear();
        if self.list.is_empty() {
            return;
        }
        self.time += dt;
        self.last_dt = dt;
        self.wash -= dt;
        let puff = self.wash <= 0.0;
        if puff {
            self.wash = 0.05;
        }
        let takeoffs = &mut self.takeoffs;
        for i in 0..self.list.len() {
            let boarding = allies.allies.iter().any(|a| a.boarding == Some(i as u8));
            let mine = self.driving == Some(i);
            let v = &mut self.list[i];
            v.water_contact = None;
            if mine && (controls.forward != 0.0 || controls.strafe != 0.0 || controls.turn != 0.0 || controls.lift != 0.0) {
                v.order = None;
            }
            if v.has_ramp() {
                // It closes before it leaves, and does not leave until it is closed.
                let leaves = mine && controls.lift > 0.0 || v.order.is_some() && !boarding;
                v.work_ramp(dt, leaves, world);
            }
            // It does not leave while somebody runs to it.
            let held = boarding && v.docked(world) && v.order.is_some_and(|o| o.wait > 0.0);
            if let (true, Some(o)) = (held, &mut v.order) {
                o.wait -= dt;
            }
            let driven = if v.order.is_some() && !held {
                Some(if v.kind.rolls() { v.chauffeur(dt, world, i) } else if v.kind.flies() { v.autopilot(world) } else { v.helmsman() })
            } else {
                mine.then_some(controls)
            };
            let effort = driven.map_or(0.0, |c| c.forward.abs().max(c.lift.abs()));
            // Only what the player drives on wheels: nobody is left hanging in the air or halfway through an order.
            if mine && v.kind.rolls() && !v.overturned() {
                v.fuel = (v.fuel - wheels::BURN * effort * dt).max(0.0);
            }
            let driven = driven.filter(|_| v.fuel > 0.0 && v.hp > 0.0 && v.faults.engine < 110.0 && !v.overturned());
            if v.kind.rolls() {
                v.roll_on(dt, driven, world);
                if puff && v.grounded && v.speed() > 1.2 && (world.soft_ground(v.xz()) || v.drifting) {
                    let snow = matches!(world.map_id, MapId::Antarctica | MapId::SnowTown);
                    effects.spawn_tire_track(v.pos, v.yaw, v.spec().body.0 * 0.72, snow, &mut v.last_track_pos);
                }
            } else if v.kind.flies() {
                let was_grounded = v.grounded(world);
                let manual = mine && driven.is_some() && v.order.is_none() && v.kind == VehicleKind::Dropship
                    && world.map_id == MapId::HiveWorld && in_space(v.pos) && !voyage::on_deck(v.pos);
                let fleet = self.six_dof.as_mut().filter(|_| manual);
                v.fly(dt, driven, world, fleet);
                if mine && !manual {
                    if let Some(fleet) = &mut self.six_dof { fleet.clear(); }
                }
                if was_grounded && !v.grounded(world) && takeoffs.len() < 4 && v.kind != VehicleKind::Dropship {
                    takeoffs.push(v.pos);
                }
                let height = v.pos.y - terrain_height(v.pos.x, v.pos.z);
                if puff && v.power > 0.7 && height < 12.0 {
                    if world.walkable(v.xz()) {
                        rotor_wash(effects, v.pos, height, self.time);
                        let wash = ((1.0 - height / 12.0) * 0.85).max(0.15);
                        effects.push_foliage_blast(Vec3::new(v.pos.x, terrain_height(v.pos.x, v.pos.z), v.pos.z), 8.5, wash);
                    } else {
                        let out = Vec2::from_angle(self.time * 9.1);
                        effects.spawn_spray(Vec3::new(v.pos.x + out.x * 5.0, 0.1, v.pos.z + out.y * 5.0), Vec3::new(out.x * 5.0, 1.2, out.y * 5.0), 0.7);
                    }
                }
            } else {
                v.sail(dt, driven, world, self.time);
                let speed = v.speed();
                let is_jetski = v.kind == VehicleKind::JetSki;
                let top_speed = v.spec().speed;
                if v.grounded && speed > 3.0 && v.water_contact.is_none() && (self.time * 5.0).floor() != ((self.time - dt).max(0.0) * 5.0).floor() {
                    let course = Vec2::new(v.vel.x, v.vel.z).normalize_or_zero();
                    let stern_off = if is_jetski { 1.5 } else { 4.0 };
                    let stern = v.pos - Vec3::new(course.x, 0.0, course.y) * stern_off;
                    if let Some(level) = super::water_contact::level(world, stern) {
                        let wake_size = if is_jetski { 0.30 + 0.65 * (speed / top_speed).min(1.0) } else { 0.48 + (speed / top_speed).min(1.0) };
                        v.water_contact = Some(WaterContact::Wake(stern.with_y(level), wake_size, course));
                    }
                }
                if puff && v.grounded && speed > 3.0 {
                    let rot = v.rotation();
                    let k = (speed / top_speed).min(1.0);
                    let (side_x, bow_z, stern_z, scale) = if is_jetski { (0.58, 0.8, -1.65, 0.55) } else { (1.5, 2.6, -5.4, 1.0) };
                    for s in [-1.0f32, 1.0] {
                        effects.spawn_spray(v.pos + rot * Vec3::new(s * side_x, 0.16, bow_z), rot * Vec3::new(s * 4.0 * k, 2.6 * k, -1.0), (0.45 + 0.35 * k) * scale);
                    }
                    effects.spawn_spray(v.pos + rot * Vec3::new(0.0, 0.1, stern_z), rot * Vec3::new(0.0, 2.2 * k, -4.5 * k), 0.8 * scale);
                }
            }
        }
        self.keep_apart(dt, world);
        self.crash();
        self.ram_traffic(world);
        for i in 0..allies.allies.len() {
            let Some(v) = allies.allies[i].boarding.map(usize::from) else { continue };
            let car = self.list[v];
            let a = &mut allies.allies[i];
            if !car.docked(world) || !a.is_up() {
                a.boarding = None;
                a.order(a.pos, a.pos);
                continue;
            }
            let goal = car.door(i, world);
            a.order(goal, goal);
            let reach = if car.kind.floats() { BOARD_REACH } else { 1.9 };
            // The tiltrotor only opens at the back.
            let there = if matches!(car.kind, VehicleKind::Osprey | VehicleKind::Dropship) { a.pos.distance(goal) < 1.5 && car.is_open() } else { car.gap(a.pos) < reach };
            if there {
                a.boarding = None;
                a.order_pos = None;
                a.selected = false;
                if let Some(seat) = self.free_seat(v, allies) {
                    // Behind the last one on the ramp
                    let last = allies.allies.iter().filter(|a| a.seat.is_some_and(|s| s.0 as usize == v)).map(|a| a.aisle).fold(1.0f32, f32::min);
                    allies.allies[i].seat = Some((v as u8, seat));
                    (allies.allies[i].aisle, allies.allies[i].leaving) = (last - 1.0, false);
                }
            }
        }
        self.walk_aisles(dt, allies, world);
        self.carry(allies);
        for a in allies.allies.iter_mut().filter(|a| a.seat.is_none()) {
            a.pos = self.push_out(a.pos, 0.42, world);
        }
    }

    /// The turret of an armored vehicle with somebody inside fires on its own at what comes close.
    pub fn guns(&mut self, dt: f32, zombies: &ZombieManager, world: &World, allies: &AllyManager, leader: Vec3, out: &mut Vec<AllyShot>) {
        for i in 0..self.list.len() {
            if self.list[i].hp <= 0.0 || self.list[i].overturned() { continue; }
            let Some(mount) = self.list[i].kind.mount() else { continue };
            let manned = self.driving == Some(i) || self.aboard(i, allies) > 0;
            let v = &mut self.list[i];
            v.gun.1 -= dt;
            v.reload = (v.reload - dt).max(0.0);
            let rot = v.rotation();
            let hinge = v.pos + rot * mount.hinge * v.look.1;
            let wall = |from: Vec3, dir: Vec3, far: f32| matches!(world.trace(from, dir, far.max(0.0)), Some((_, crate::game::world::Surface::Wall)));
            // Neither over nor under what the gun can reach
            let within = |p: Vec3| {
                let d = rot.inverse() * (p - hinge);
                (mount.lift.0..=mount.lift.1).contains(&d.y.atan2(d.x.hypot(d.z)))
            };
            let seen = |p: Vec3| within(p) && !wall(hinge, (p - hinge).normalize_or(Vec3::Z), p.distance(hinge) - 0.8);
            let target = if manned { zombies.find_in_sight(hinge, mount.range, seen) } else { None };
            let Some(k) = target else {
                v.gun.0 += wrap(v.yaw - v.gun.0).clamp(-0.5 * mount.turn * dt, 0.5 * mount.turn * dt);
                v.lift -= v.lift.clamp(-0.3 * dt, 0.3 * dt);
                continue;
            };
            let aim = zombies.aim_point(k, Zone::Torso);
            let to = aim - hinge;
            let off = wrap(to.x.atan2(to.z) - v.gun.0);
            v.gun.0 += off.clamp(-mount.turn * dt, mount.turn * dt);
            let d = to.length().max(0.1);
            // The gun goes up and down ahead of the ring
            let turret = rot * Quat::from_rotation_y(v.gun.0 - v.yaw);
            let ahead = mount.gun.map_or(0.0, |g| g.2);
            let pivot = hinge + turret * Vec3::Z * ahead * v.look.1;
            let up = turret.inverse() * (aim - pivot);
            let high = up.y.atan2(up.z).clamp(mount.lift.0, mount.lift.1) - v.lift;
            v.lift += high.clamp(-mount.turn * 0.6 * dt, mount.turn * 0.6 * dt);
            let line = (aim - pivot).normalize_or(Vec3::Z);
            let muzzle = pivot + line * (mount.reach - ahead) * v.look.1;
            if v.gun.1 > 0.0 || off.abs() > 0.12 || mount.gun.is_some() && high.abs() > 0.06 || d < mount.reach {
                continue;
            }
            let hidden = wall(muzzle, line, muzzle.distance(aim) - 0.8);
            v.gun.1 = if hidden { 0.3 } else { 0.11 };
            if hidden {
                continue;
            }
            // The shell, where it cannot hurt its own side
            let safe = |p: Vec3| p.distance_squared(aim) > SHELL_CLEAR * SHELL_CLEAR;
            let ready = v.reload == 0.0 && off.abs() < 0.03 && (mount.gun.is_none() || high.abs() < 0.02);
            if let Some(c) = mount.cannon.as_ref().filter(|_| ready && d > SHELL_NEAR && safe(leader) && allies.allies.iter().all(|a| !a.is_up() || a.seat.is_some() || safe(a.feet()))) {
                v.reload = c.reload;
                self.shells.push(Shell { from: muzzle, to: aim, blast: c.blast });
            }
            out.push(AllyShot { weapon: WeaponKind::M249, muzzle, dir: line, range: mount.range + 14.0, damage: 24.0 });
        }
    }

    /// Aircraft that share an altitude slide away from each other.
    fn keep_apart(&mut self, dt: f32, world: &World) {
        for i in 0..self.list.len() {
            for k in 0..i {
                let (a, b) = (self.list[i], self.list[k]);
                let d = a.xz() - b.xz();
                let near = (a.spec().room + b.spec().room) * 0.9;
                if !a.kind.flies() || !b.kind.flies() || (a.pos.y - b.pos.y).abs() > 7.0 || d.length() > near {
                    continue;
                }
                let push = d.normalize_or(Vec2::X) * (near - d.length()).min(6.0) * dt;
                for (n, s) in [(i, 1.0), (k, -1.0)] {
                    if !self.list[n].grounded(world) {
                        self.list[n].pos += Vec3::new(push.x * s, 0.0, push.y * s);
                    }
                }
            }
        }
    }

    /// Parked aircraft and cars block the way.
    pub fn push_out(&self, p: Vec2, radius: f32, world: &World) -> Vec2 {
        let floor = terrain_height(p.x, p.y);
        let mut p = p;
        for v in self.list.iter().filter(|v| !v.kind.floats() && v.pos.y - floor < 1.5 && v.sunk < 0.5) {
            if let Some(out) = v.hull(p, radius) {
                p = world.resolve_circle(out, radius);
            }
        }
        p
    }

    /// Boxes of all of them, for who walks around or stands on top.
    pub fn list_hulls(&self, world: &mut World) {
        for (i, v) in self.list.iter().enumerate().filter(|(_, v)| !v.kind.floats() && v.sunk < 0.5) {
            let (center, body, top, base_y) = v.hull_box();
            world.add_hull(Hull::new(Owner::Vehicle(i), Vec3::new(center.x, base_y, center.y), v.yaw, body, top, Vec2::new(v.vel.x, v.vel.z)).shaped(v.model()));
        }
    }

    /// Position, loudness and pitch of the running engine closest to `ear`.
    pub fn engine(&self, ear: Vec3) -> Option<(Vec3, f32, f32)> {
        let v = self.list.iter().filter(|v| v.power > 0.05).min_by(|a, b| a.pos.distance_squared(ear).total_cmp(&b.pos.distance_squared(ear)))?;
        let (gain, pitch) = match v.kind {
            VehicleKind::Boat => (0.75, 1.0 + 0.55 * v.power),
            VehicleKind::JetSki => (0.68, 1.25 + 1.15 * v.power),
            VehicleKind::Motorcycle => (0.60, 1.1 + 1.3 * v.power),
            _ if v.kind.rolls() => (0.55, 0.60 + 0.80 * v.power),
            _ => (1.2, 0.35 + 0.27 * v.power),
        };
        Some((v.pos, gain * v.power, pitch))
    }

    pub fn nearest_rotor(&self, ear: Vec3) -> Option<Vec3> {
        self.list.iter()
            .filter(|v| v.power > 0.05 && matches!(v.kind, VehicleKind::BlackHawk | VehicleKind::LittleBird | VehicleKind::Osprey))
            .map(|v| v.pos)
            .min_by(|a, b| a.distance_squared(ear).total_cmp(&b.distance_squared(ear)))
    }

    pub fn render(&self, renderer: &mut Renderer) {
        const MARK: [f32; 4] = [0.15, 1.3, 0.35, 1.8];
        let dt = self.last_dt;
        // The engine has room for a few lights
        let eye = renderer.camera_pos();
        for v in self.list.iter().filter(|v| v.on_fire() && v.pos.distance_squared(eye) < 70.0 * 70.0).take(3) {
            renderer.push_point_light(v.pos + Vec3::Y * 1.8, 11.0, [1.0, 0.48, 0.14], 3.0 + 0.6 * (self.time * 11.0 + v.pos.x).sin());
        }
        for (i, v) in self.list.iter().enumerate() {
            let (rot, spin) = (v.rotation(), v.spin + i as f32 * 0.5);
            renderer.push_capsule_shadow(v.pos + Vec3::Y * 0.9, v.spec().body.0.clamp(0.9, 2.2));
            if matches!(v.kind, VehicleKind::Dropship | VehicleKind::Osprey) && v.power > 0.25 {
                renderer.push_heat_source(v.pos - Vec3::Y * 0.6, 5.5, 0.85 * v.power);
            }
            if v.kind.flies() && v.power > 0.2 && renderer.is_advanced() {
                let search_dir = (rot * Vec3::new(0.0, -0.35, 1.0)).normalize();
                renderer.push_spotlight(wiel_engine::lights::SpotLight {
                    pos: v.pos + rot * Vec3::new(0.0, 0.6, 2.8),
                    dir: search_dir,
                    range: 48.0,
                    inner_cos: 11.0_f32.to_radians().cos(),
                    outer_cos: 24.0_f32.to_radians().cos(),
                    color: [1.0, 0.96, 0.88],
                    intensity: 2.8 * v.power,
                    volumetric: 1.0,
                });
            }
            let model = Mat4::from_rotation_translation(rot, v.pos);
            let prev_pos = v.pos - v.vel * dt;
            let prev_model = Mat4::from_rotation_translation(rot, prev_pos);
            let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
            let at = |m: &Mat4| m.w_axis.truncate();
            match v.kind {
                VehicleKind::BlackHawk => draw_helicopter(renderer, v.pos, rot, spin, [1.0; 4]),
                VehicleKind::LittleBird => {
                    renderer.submit_moving(MeshId::LittleBird, plain(model), prev_model, v.pos + rot * Vec3::new(0.0, 1.6, -1.3), 4.0);
                    let mast = model * Mat4::from_translation(LITTLE_MAST) * Mat4::from_rotation_y(spin);
                    let prev_mast = prev_model * Mat4::from_translation(LITTLE_MAST) * Mat4::from_rotation_y(spin);
                    renderer.submit_moving(MeshId::LittleRotor, plain(mast), prev_mast, at(&mast), LITTLE_RADIUS);
                    let tail = model * Mat4::from_translation(LITTLE_TAIL_ROTOR) * Mat4::from_rotation_z(-FRAC_PI_2) * Mat4::from_rotation_y(spin * 1.9) * Mat4::from_scale(Vec3::splat(0.17));
                    let prev_tail = prev_model * Mat4::from_translation(LITTLE_TAIL_ROTOR) * Mat4::from_rotation_z(-FRAC_PI_2) * Mat4::from_rotation_y(spin * 1.9) * Mat4::from_scale(Vec3::splat(0.17));
                    renderer.submit_moving(MeshId::LittleRotor, plain(tail), prev_tail, at(&tail), 0.8);
                }
                VehicleKind::Osprey => draw_osprey(renderer, v.pos, rot, v.tilt, spin),
                VehicleKind::Dropship => crate::game::cinematic::draw_dropship(renderer, v.pos, rot, v.power, v.ramp * v.ramp * (3.0 - 2.0 * v.ramp)),
                VehicleKind::Apc | VehicleKind::Tank | VehicleKind::MediumTank => {
                    v.render_wheels(renderer, dt);
                    if let Some(mount) = v.kind.mount() {
                        // The model of the turret of a tank starts at its ring, under the gun.
                        let base = mount.hinge - Vec3::Y * mount.gun.map_or(0.0, |g| g.1);
                        let turn = rot * Quat::from_rotation_y(v.gun.0 - v.yaw);
                        let gun = Mat4::from_scale_rotation_translation(Vec3::splat(v.look.1), turn, v.pos + rot * base * v.look.1);
                        let prev_gun = Mat4::from_scale_rotation_translation(Vec3::splat(v.look.1), turn, prev_pos + rot * base * v.look.1);
                        renderer.submit_moving(mount.mesh, InstanceRaw::new(gun, v.look.2), prev_gun, at(&gun), mount.reach + 0.6);
                        if let Some((mesh, y, z)) = mount.gun {
                            let barrel_off = Mat4::from_translation(Vec3::new(0.0, y, z)) * Mat4::from_rotation_x(-v.lift);
                            let gun = gun * barrel_off;
                            let prev_gun = prev_gun * barrel_off;
                            renderer.submit_moving(mesh, InstanceRaw::new(gun, v.look.2), prev_gun, at(&gun), mount.reach);
                        }
                    }
                }
                VehicleKind::Boat => renderer.submit_moving(MeshId::AssaultBoat, plain(model), prev_model, v.pos + Vec3::Y, 6.4),
                VehicleKind::JetSki => renderer.submit_moving(MeshId::JetSki, plain(model), prev_model, v.pos + Vec3::Y * 0.45, 2.0),
                _ => v.render_wheels(renderer, dt),
            }
            if v.selected {
                let ring = |p: Vec3, r: f32| (Mat4::from_scale_rotation_translation(Vec3::new(r, 1.0, r), Quat::IDENTITY, p), p, r);
                let floor = Vec3::new(v.pos.x, terrain_height(v.pos.x, v.pos.z) + 0.12, v.pos.z);
                let (m, p, r) = ring(floor, v.spec().room * 0.85);
                renderer.submit(MeshId::SelectRing, InstanceRaw::new(m, MARK), p, r);
                let rise = v.pos.y - floor.y;
                if rise > 2.0 {
                    // A line down to the ring shows where it is over the ground.
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(0.10, rise, 0.10), Quat::IDENTITY, floor + Vec3::Y * rise * 0.5);
                    renderer.submit(MeshId::Cylinder, InstanceRaw::new(m, [0.10, 0.9, 0.25, 1.4]), floor + Vec3::Y * rise * 0.5, rise * 0.5 + 0.3);
                }
                if let Some(o) = v.order {
                    let (m, p, r) = ring(Vec3::new(o.goal.x, terrain_height(o.goal.x, o.goal.y) + 0.14, o.goal.y), if o.land { v.spec().room * 0.6 } else { 3.0 });
                    renderer.submit(MeshId::SelectRing, InstanceRaw::new(m, [0.25, 0.75, 1.5, 1.8]), p, r);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::carrier::{footing, ISLETS};
    use crate::game::models::{set_ground_profile, GroundProfile};

    const DT: f32 = 1.0 / 60.0;

    fn scene() -> (World, Vehicles, AllyManager, Effects) {
        set_ground_profile(GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        let (mut cars, mut squad) = (Vehicles::default(), AllyManager::new());
        cars.reset(MapId::Carrier, &mut squad);
        (world, cars, squad, Effects::new())
    }

    #[test]
    fn the_hull_and_the_beach_stop_the_boat() {
        for i in -100..=100 {
            for j in -100..=100 {
                let p = Vec2::new(i as f32 * 2.3, j as f32 * 2.3);
                let q = keep_out(p, 2.4);
                assert!(footing(q, 0.0).distance(q) > 1.2, "{p} -> {q}");
                assert!(keep_out(q, 2.4).distance(q) < 1e-2);
            }
        }
    }

    #[test]
    fn soldiers_board_each_aircraft_and_the_driver_takes_off() {
        for (v, seats) in [(0, 10), (1, 4), (2, 16)] {
            let (world, mut cars, mut squad, mut fx) = scene();
            assert_eq!((cars.list.len(), cars.aboard(3, &squad)), (4, 6));
            let door = cars.list[v].door(0, &world);
            for k in 0..seats + 2 {
                squad.enlist(k, door, 0.0);
            }
            assert_eq!(cars.call(v, &mut squad), seats);
            cars.driving = Some(v);
            // Nobody walks in this test: put them at their door.
            for (i, a) in squad.allies.iter_mut().enumerate().filter(|(_, a)| a.boarding.is_some()) {
                a.pos = cars.list[v].door(i, &world);
            }
            cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
            assert_eq!(cars.aboard(v, &squad), seats);
            for _ in 0..420 {
                cars.update(DT, Controls { lift: 1.0, ..Default::default() }, &world, &mut squad, &mut fx);
            }
            assert!(cars.list[v].pos.y > DECK_H + 20.0, "did not take off: {}", cars.list[v].pos);
            assert!(!cars.unload(v, &mut squad, &world), "nobody jumps in flight");
        }
    }

    #[test]
    fn ordered_aircraft_land_on_every_island_and_come_back() {
        let (world, mut cars, mut squad, mut fx) = scene();
        for (island, _) in ISLETS {
            for goal in [island, HELI_SPOTS[0].0] {
                cars.select(None, false);
                cars.list[..3].iter_mut().for_each(|v| v.selected = true);
                cars.send_selected(goal, &world);
                for _ in 0..60 * 75 {
                    cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
                    for v in &cars.list[..3] {
                        let inside = v.pos.x > TOWER[0] && v.pos.x < TOWER[1] && v.pos.z > TOWER[2] && v.pos.z < TOWER[3] && v.pos.y < DECK_H + TOWER_H;
                        assert!(!inside, "flew into the tower at {}", v.pos);
                    }
                }
                for (i, v) in cars.list[..3].iter().enumerate() {
                    assert!(!v.ordered() && v.docked(&world), "{} did not land near {goal}: {}", v.spec().name, v.pos);
                    assert!(v.xz().distance(goal) < 55.0, "{} landed far from {goal}: {}", v.spec().name, v.pos);
                    for w in &cars.list[..i] {
                        assert!(w.xz().distance(v.xz()) > 9.0, "{} and {} landed together", v.spec().name, w.spec().name);
                    }
                }
            }
        }
        // Over the water they wait in the air.
        cars.send(1, Vec2::new(90.0, -200.0), &world);
        for _ in 0..60 * 40 {
            cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
        }
        let v = cars.list[1];
        assert!(!v.ordered() && v.pos.y > 8.0 && v.xz().distance(Vec2::new(90.0, -200.0)) < 6.0, "{}", v.pos);
    }

    #[test]
    fn the_boat_finds_its_way_around_the_ship_and_the_islands() {
        let (world, mut cars, mut squad, mut fx) = scene();
        for goal in [Vec2::new(-60.0, 0.0), ISLETS[1].0, Vec2::new(-260.0, -60.0), ISLETS[2].0, Vec2::new(0.0, 0.0), ISLETS[0].0, Vec2::new(300.0, 160.0), Vec2::new(30.0, -112.0)] {
            cars.send(3, goal, &world);
            let end = keep_out(goal, 3.4);
            for _ in 0..60 * 90 {
                cars.update(DT, Controls::default(), &world, &mut squad, &mut fx);
                let p = cars.list[3].xz();
                assert!(footing(p, 0.0).distance(p) > 0.8, "aground at {p}");
            }
            let v = cars.list[3];
            assert!(!v.ordered() && v.xz().distance(end) < 16.0, "to {goal}: stopped at {} instead of {end}", v.pos);
        }
    }

    #[test]
    fn jetski_carves_banks_jumps_and_rides_waves_on_sea_and_custom_maps() {
        let (world, mut cars, mut squad, mut fx) = scene();
        let idx = cars.list.len();
        cars.list.push(Vehicle::new(VehicleKind::JetSki, Vec2::new(120.0, -140.0), 0.0));
        cars.driving = Some(idx);

        // Accelerate to high speed on OPEN SEA.
        let mut saw_wave_motion = false;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for _ in 0..180 {
            cars.update(DT, Controls { forward: 1.0, ..Default::default() }, &world, &mut squad, &mut fx);
            let y = cars.list[idx].pos.y;
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
        assert!(cars.list[idx].speed() > 24.0, "JetSki must reach high planing speed: {}", cars.list[idx].speed());
        if max_y - min_y > 0.02 {
            saw_wave_motion = true;
        }
        assert!(saw_wave_motion, "JetSki must ride waves on OPEN SEA: y in [{min_y}, {max_y}]");

        // Sharp carving turn banks strongly inward.
        let yaw_before = cars.list[idx].yaw;
        for _ in 0..45 {
            cars.update(DT, Controls { forward: 1.0, turn: 1.0, ..Default::default() }, &world, &mut squad, &mut fx);
        }
        assert!(cars.list[idx].yaw - yaw_before > 0.7, "JetSki must carve sharply: dyaw={}", cars.list[idx].yaw - yaw_before);
        assert!(cars.list[idx].roll < -0.25, "JetSki must bank inward into a left turn: roll={}", cars.list[idx].roll);

        // Wave-crest jump splashdown produces a water impact.
        cars.list[idx].grounded = false;
        cars.list[idx].pos.y = 1.6;
        cars.list[idx].vel.y = 2.0;
        let mut splashed = false;
        for _ in 0..120 {
            cars.update(DT, Controls { forward: 0.5, ..Default::default() }, &world, &mut squad, &mut fx);
            if matches!(cars.list[idx].water_contact, Some(WaterContact::Impact(..))) {
                splashed = true;
                break;
            }
        }
        assert!(splashed && cars.list[idx].grounded, "JetSki landing from wave jump must splash down cleanly");

        // Custom map wave riding for boats & jet skis.
        let mut made = crate::game::custom::Made::new(
            0,
            crate::game::custom::Recipe {
                size: crate::game::custom::Size::Small,
                shape: crate::game::custom::Shape::Flat,
                ground: crate::game::custom::Ground::Sand,
                seed: 1,
            },
        );
        let lake_level = terrain_height(0.0, 0.0) + 6.0;
        made.plan.water.push(crate::game::custom::water::Body::new(
            [0.0, 0.0],
            45.0,
            lake_level,
            crate::game::custom::water::Palette::Atlantic,
        ));
        let custom_world = World::made(made);
        let mut custom_ski = Vehicle::new(VehicleKind::JetSki, Vec2::ZERO, 0.0);
        custom_ski.pos.y = lake_level;
        let mut custom_min_y = f32::MAX;
        let mut custom_max_y = f32::MIN;
        for k in 0..90 {
            custom_ski.sail(DT, Some(Controls { forward: 0.6, ..Default::default() }), &custom_world, k as f32 * DT);
            custom_min_y = custom_min_y.min(custom_ski.pos.y);
            custom_max_y = custom_max_y.max(custom_ski.pos.y);
        }
        assert!(custom_max_y - custom_min_y > 0.005, "Custom map watercraft must ride waves rather than staying flat: [{custom_min_y}, {custom_max_y}]");
    }
}
