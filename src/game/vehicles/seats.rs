//! Data-driven vehicle seat/station manifests and zero-allocation occupant pool.
//!
//! Every [`VehicleKind`] maps to a static slice of [`SeatSpec`] entries describing its
//! operator stations, turrets, loaders, passengers, external riders, and stretcher slots.
//! Runtime occupancy is stored in a single preallocated [`SeatPool`] indexed by [`SeatSpan`]
//! so boarding, unboarding, faction derivation, and seat swapping never allocate on the heap.

use std::f32::consts::{FRAC_PI_2, PI};

use glam::Vec3;

use super::VehicleKind;

/// Dynamic allegiance derived from the live occupants inside a vehicle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Faction {
    Neutral,
    Player,
    Enemy,
}

/// Functional role of a seat or station inside or on a vehicle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SeatRole {
    Driver,
    Pilot,
    Helm,
    Copilot,
    /// Aims and fires weapon mount `u8` (tank cannon, roof MG, door gun, etc.).
    Gunner(u8),
    /// Commander cupola / optics; may also control a roof MG mount (`Option<u8>`).
    Commander(Option<u8>),
    /// Active ammunition loader for heavy mount `u8` (e.g., tank main cannon).
    Loader(u8),
    Passenger,
    /// External seat (tank hull riders, truck bed, Little Bird skids, motorcycle pillion).
    ExternalRider,
    /// Wounded / medevac stretcher slot (ambulance, medevac helicopter).
    Stretcher,
}

impl SeatRole {
    /// Returns `true` if this role satisfies the mandatory live-operator requirement.
    #[inline]
    pub const fn is_operator(self) -> bool {
        matches!(self, SeatRole::Driver | SeatRole::Pilot | SeatRole::Helm)
    }
}

/// Protection level of a seat against incoming fire and blast.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SeatExposure {
    Armored,
    Enclosed,
    Partial,
    Exposed,
}

/// Static description of one seat or station on a vehicle.
#[derive(Copy, Clone, Debug)]
pub struct SeatSpec {
    pub label: &'static str,
    pub role: SeatRole,
    pub local_pos: Vec3,
    pub local_yaw: f32,
    pub eye_offset: Vec3,
    pub exposure: SeatExposure,
    pub can_fire_personal: bool,
    /// Allowed `(min_yaw, max_yaw)` aiming arc in radians relative to `local_yaw`.
    pub aim_arc: (f32, f32),
    /// Whether an occupant can switch directly between this seat and other internal seats.
    pub internal_access: bool,
}

/// Live character occupying a seat slot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Occupant {
    Player,
    Ally(u16),
    Enemy(u16),
}

impl Occupant {
    /// Returns the faction allegiance of this occupant.
    #[inline]
    pub const fn faction(self) -> Faction {
        match self {
            Occupant::Player | Occupant::Ally(_) => Faction::Player,
            Occupant::Enemy(_) => Faction::Enemy,
        }
    }
}

/// Reload time multiplier applied when a vehicle has a Loader seat for a mount and it is empty.
pub const NO_LOADER_RELOAD_MULT: f32 = 1.65;

/// Fixed maximum number of seat slots kept in [`SeatPool`].
pub const MAX_SEAT_SLOTS: usize = 2048;

/// Contiguous slice of slots inside a [`SeatPool`] belonging to one vehicle instance.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SeatSpan {
    pub start: u16,
    pub count: u8,
}

const EYE_SEATED: Vec3 = Vec3::new(0.0, 0.72, 0.05);
const EYE_STANDING: Vec3 = Vec3::new(0.0, 1.52, 0.05);
const ARC_NONE: (f32, f32) = (0.0, 0.0);
const ARC_FORWARD: (f32, f32) = (-1.1, 1.1);
const ARC_SIDE: (f32, f32) = (-1.35, 1.35);
const ARC_PILLION: (f32, f32) = (-2.356_194_5, 2.356_194_5); // ~270 deg
const ARC_FULL: (f32, f32) = (-PI, PI);

const fn seat(
    label: &'static str,
    role: SeatRole,
    local_pos: Vec3,
    local_yaw: f32,
    eye_offset: Vec3,
    exposure: SeatExposure,
    can_fire_personal: bool,
    aim_arc: (f32, f32),
    internal_access: bool,
) -> SeatSpec {
    SeatSpec {
        label,
        role,
        local_pos,
        local_yaw,
        eye_offset,
        exposure,
        can_fire_personal,
        aim_arc,
        internal_access,
    }
}

const fn bus_seat(label: &'static str, x: f32, z: f32) -> SeatSpec {
    seat(label, SeatRole::Passenger, Vec3::new(x, 0.78, z), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true)
}

static MOTORCYCLE_SEATS: [SeatSpec; 2] = [
    seat("Driver", SeatRole::Driver, Vec3::new(0.0, 0.52, 0.12), 0.0, EYE_SEATED, SeatExposure::Exposed, false, ARC_NONE, false),
    seat("Pillion", SeatRole::ExternalRider, Vec3::new(0.0, 0.56, -0.52), 0.0, EYE_SEATED, SeatExposure::Exposed, true, ARC_PILLION, false),
];

static CAR_SEATS: [SeatSpec; 4] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.42, 0.48, 0.35), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Front Passenger", SeatRole::Passenger, Vec3::new(0.42, 0.48, 0.35), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Left", SeatRole::Passenger, Vec3::new(-0.42, 0.48, -0.58), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Right", SeatRole::Passenger, Vec3::new(0.42, 0.48, -0.58), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
];

static HATCHBACK_SEATS: [SeatSpec; 4] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.40, 0.46, 0.28), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Front Passenger", SeatRole::Passenger, Vec3::new(0.40, 0.46, 0.28), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Left", SeatRole::Passenger, Vec3::new(-0.40, 0.46, -0.56), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Right", SeatRole::Passenger, Vec3::new(0.40, 0.46, -0.56), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
];

static SUV_SEATS: [SeatSpec; 5] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.45, 0.62, 0.50), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Front Passenger", SeatRole::Passenger, Vec3::new(0.45, 0.62, 0.50), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Left", SeatRole::Passenger, Vec3::new(-0.46, 0.62, -0.45), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Center", SeatRole::Passenger, Vec3::new(0.0, 0.62, -0.45), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Right", SeatRole::Passenger, Vec3::new(0.46, 0.62, -0.45), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
];

static PANEL_VAN_SEATS: [SeatSpec; 6] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.48, 0.72, 1.15), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Front Passenger", SeatRole::Passenger, Vec3::new(0.48, 0.72, 1.15), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Cargo 1", SeatRole::Passenger, Vec3::new(-0.62, 0.70, -0.25), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Cargo 2", SeatRole::Passenger, Vec3::new(0.62, 0.70, -0.25), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Cargo 3", SeatRole::Passenger, Vec3::new(-0.62, 0.70, -1.25), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Cargo 4", SeatRole::Passenger, Vec3::new(0.62, 0.70, -1.25), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
];

static AMBULANCE_SEATS: [SeatSpec; 6] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.48, 0.76, 1.45), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Cab Medic", SeatRole::Passenger, Vec3::new(0.48, 0.76, 1.45), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Medic 1", SeatRole::Passenger, Vec3::new(-0.22, 0.72, -0.35), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Medic 2", SeatRole::Passenger, Vec3::new(0.22, 0.72, -0.35), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Stretcher Left", SeatRole::Stretcher, Vec3::new(-0.72, 0.86, -1.15), 0.0, Vec3::new(0.0, 0.30, 0.0), SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Stretcher Right", SeatRole::Stretcher, Vec3::new(0.72, 0.86, -1.15), 0.0, Vec3::new(0.0, 0.30, 0.0), SeatExposure::Enclosed, false, ARC_NONE, true),
];

static HUMVEE_SEATS: [SeatSpec; 5] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.56, 0.74, 0.42), 0.0, EYE_SEATED, SeatExposure::Partial, false, ARC_NONE, true),
    seat("Front Passenger", SeatRole::Passenger, Vec3::new(0.56, 0.74, 0.42), 0.0, EYE_SEATED, SeatExposure::Partial, true, ARC_FORWARD, true),
    seat("Roof Gunner", SeatRole::Gunner(0), Vec3::new(0.0, 1.28, -0.15), 0.0, EYE_STANDING, SeatExposure::Partial, false, ARC_FULL, true),
    seat("Rear Left", SeatRole::Passenger, Vec3::new(-0.56, 0.74, -0.68), 0.0, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Rear Right", SeatRole::Passenger, Vec3::new(0.56, 0.74, -0.68), 0.0, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
];

static TRUCK_SEATS: [SeatSpec; 10] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.62, 1.15, 2.15), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Cab Passenger", SeatRole::Passenger, Vec3::new(0.62, 1.15, 2.15), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bed L1", SeatRole::ExternalRider, Vec3::new(-0.88, 1.12, 0.35), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed R1", SeatRole::ExternalRider, Vec3::new(0.88, 1.12, 0.35), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed L2", SeatRole::ExternalRider, Vec3::new(-0.88, 1.12, -0.65), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed R2", SeatRole::ExternalRider, Vec3::new(0.88, 1.12, -0.65), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed L3", SeatRole::ExternalRider, Vec3::new(-0.88, 1.12, -1.65), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed R3", SeatRole::ExternalRider, Vec3::new(0.88, 1.12, -1.65), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed L4", SeatRole::ExternalRider, Vec3::new(-0.88, 1.12, -2.65), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Bed R4", SeatRole::ExternalRider, Vec3::new(0.88, 1.12, -2.65), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
];

static APC_SEATS: [SeatSpec; 10] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.62, 0.95, 1.85), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Turret Gunner", SeatRole::Gunner(0), Vec3::new(0.0, 1.45, 0.45), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_FULL, true),
    seat("Troop L1", SeatRole::Passenger, Vec3::new(-0.78, 0.92, -0.25), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop R1", SeatRole::Passenger, Vec3::new(0.78, 0.92, -0.25), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop L2", SeatRole::Passenger, Vec3::new(-0.78, 0.92, -1.05), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop R2", SeatRole::Passenger, Vec3::new(0.78, 0.92, -1.05), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop L3", SeatRole::Passenger, Vec3::new(-0.78, 0.92, -1.85), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop R3", SeatRole::Passenger, Vec3::new(0.78, 0.92, -1.85), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop L4", SeatRole::Passenger, Vec3::new(-0.78, 0.92, -2.65), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Troop R4", SeatRole::Passenger, Vec3::new(0.78, 0.92, -2.65), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
];

static TANK_SEATS: [SeatSpec; 10] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.55, 0.95, 1.65), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Gunner", SeatRole::Gunner(0), Vec3::new(-0.42, 1.48, 0.25), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_FULL, true),
    seat("Commander", SeatRole::Commander(Some(1)), Vec3::new(0.45, 1.72, 0.15), 0.0, EYE_STANDING, SeatExposure::Armored, false, ARC_FULL, true),
    seat("Loader", SeatRole::Loader(0), Vec3::new(0.42, 1.42, -0.35), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Hull Rider L1", SeatRole::ExternalRider, Vec3::new(-1.18, 1.18, -0.40), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider R1", SeatRole::ExternalRider, Vec3::new(1.18, 1.18, -0.40), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider L2", SeatRole::ExternalRider, Vec3::new(-1.18, 1.18, -1.35), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider R2", SeatRole::ExternalRider, Vec3::new(1.18, 1.18, -1.35), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider L3", SeatRole::ExternalRider, Vec3::new(-1.10, 1.18, -2.25), PI, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider R3", SeatRole::ExternalRider, Vec3::new(1.10, 1.18, -2.25), PI, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
];

static MEDIUM_TANK_SEATS: [SeatSpec; 10] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.48, 0.92, 1.42), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Gunner", SeatRole::Gunner(0), Vec3::new(-0.36, 1.44, 0.18), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_FULL, true),
    seat("Commander", SeatRole::Commander(Some(1)), Vec3::new(0.38, 1.68, 0.08), 0.0, EYE_STANDING, SeatExposure::Armored, false, ARC_FULL, true),
    seat("Loader", SeatRole::Loader(0), Vec3::new(0.36, 1.38, -0.32), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Hull Rider L1", SeatRole::ExternalRider, Vec3::new(-1.08, 1.14, -0.30), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider R1", SeatRole::ExternalRider, Vec3::new(1.08, 1.14, -0.30), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider L2", SeatRole::ExternalRider, Vec3::new(-1.08, 1.14, -1.18), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider R2", SeatRole::ExternalRider, Vec3::new(1.08, 1.14, -1.18), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider L3", SeatRole::ExternalRider, Vec3::new(-0.98, 1.14, -2.02), PI, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Hull Rider R3", SeatRole::ExternalRider, Vec3::new(0.98, 1.14, -2.02), PI, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
];

static SCHOOL_BUS_SEATS: [SeatSpec; 18] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.68, 0.92, 3.60), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    bus_seat("Row 1 Left", -0.68, 2.55),
    bus_seat("Row 1 Right", 0.68, 2.55),
    bus_seat("Row 2 Left", -0.68, 1.70),
    bus_seat("Row 2 Right", 0.68, 1.70),
    bus_seat("Row 3 Left", -0.68, 0.85),
    bus_seat("Row 3 Right", 0.68, 0.85),
    bus_seat("Row 4 Left", -0.68, 0.0),
    bus_seat("Row 4 Right", 0.68, 0.0),
    bus_seat("Row 5 Left", -0.68, -0.85),
    bus_seat("Row 5 Right", 0.68, -0.85),
    bus_seat("Row 6 Left", -0.68, -1.70),
    bus_seat("Row 6 Right", 0.68, -1.70),
    bus_seat("Row 7 Left", -0.68, -2.55),
    bus_seat("Row 7 Right", 0.68, -2.55),
    bus_seat("Row 8 Left", -0.68, -3.40),
    bus_seat("Row 8 Right", 0.68, -3.40),
    bus_seat("Rear Center", 0.0, -4.15),
];

static BUS_SEATS: [SeatSpec; 24] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.72, 0.90, 4.55), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    bus_seat("Seat 1", -0.72, 3.55),
    bus_seat("Seat 2", 0.72, 3.55),
    bus_seat("Seat 3", -0.72, 2.75),
    bus_seat("Seat 4", 0.72, 2.75),
    bus_seat("Seat 5", -0.72, 1.95),
    bus_seat("Seat 6", 0.72, 1.95),
    bus_seat("Seat 7", -0.72, 1.15),
    bus_seat("Seat 8", 0.72, 1.15),
    bus_seat("Seat 9", -0.72, 0.35),
    bus_seat("Seat 10", 0.72, 0.35),
    bus_seat("Seat 11", -0.72, -0.45),
    bus_seat("Seat 12", 0.72, -0.45),
    bus_seat("Seat 13", -0.72, -1.25),
    bus_seat("Seat 14", 0.72, -1.25),
    bus_seat("Seat 15", -0.72, -2.05),
    bus_seat("Seat 16", 0.72, -2.05),
    bus_seat("Seat 17", -0.72, -2.85),
    bus_seat("Seat 18", 0.72, -2.85),
    bus_seat("Seat 19", -0.72, -3.65),
    bus_seat("Seat 20", 0.72, -3.65),
    bus_seat("Seat 21", -0.72, -4.45),
    bus_seat("Seat 22", 0.0, -4.45),
    bus_seat("Seat 23", 0.72, -4.45),
];

static DOZER_SEATS: [SeatSpec; 1] = [
    seat("Driver", SeatRole::Driver, Vec3::new(0.0, 1.25, -0.25), 0.0, EYE_SEATED, SeatExposure::Partial, false, ARC_NONE, true),
];

static EARTHMOVER_SEATS: [SeatSpec; 1] = [
    seat("Driver", SeatRole::Driver, Vec3::new(0.0, 1.28, -0.22), 0.0, EYE_SEATED, SeatExposure::Partial, false, ARC_NONE, true),
];

static ROVER_SEATS: [SeatSpec; 4] = [
    seat("Driver", SeatRole::Driver, Vec3::new(-0.48, 0.78, 0.75), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Copilot", SeatRole::Copilot, Vec3::new(0.48, 0.78, 0.75), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Left", SeatRole::Passenger, Vec3::new(-0.48, 0.78, -0.35), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Rear Right", SeatRole::Passenger, Vec3::new(0.48, 0.78, -0.35), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
];

static BOAT_SEATS: [SeatSpec; 9] = [
    seat("Helm", SeatRole::Helm, Vec3::new(0.0, 0.60, -0.75), 0.0, EYE_STANDING, SeatExposure::Exposed, false, ARC_NONE, false),
    seat("Rider L1", SeatRole::ExternalRider, Vec3::new(-0.95, 0.60, 1.50), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider R1", SeatRole::ExternalRider, Vec3::new(0.95, 0.60, 1.50), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider L2", SeatRole::ExternalRider, Vec3::new(-0.95, 0.60, 2.70), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider R2", SeatRole::ExternalRider, Vec3::new(0.95, 0.60, 2.70), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider L3", SeatRole::ExternalRider, Vec3::new(-0.95, 0.60, -1.70), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider R3", SeatRole::ExternalRider, Vec3::new(0.95, 0.60, -1.70), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider L4", SeatRole::ExternalRider, Vec3::new(-0.95, 0.60, -2.90), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
    seat("Rider R4", SeatRole::ExternalRider, Vec3::new(0.95, 0.60, -2.90), 0.0, EYE_STANDING, SeatExposure::Exposed, true, ARC_FULL, false),
];

static JETSKI_SEATS: [SeatSpec; 2] = [
    seat("Helm", SeatRole::Helm, Vec3::new(0.0, 0.58, -0.06), 0.0, EYE_SEATED, SeatExposure::Exposed, false, ARC_NONE, false),
    seat("Pillion", SeatRole::ExternalRider, Vec3::new(0.0, 0.56, -0.56), 0.0, EYE_SEATED, SeatExposure::Exposed, true, ARC_PILLION, false),
];

static LITTLE_BIRD_SEATS: [SeatSpec; 6] = [
    seat("Pilot", SeatRole::Pilot, Vec3::new(-0.34, 0.96, 1.15), 0.0, EYE_SEATED, SeatExposure::Partial, false, ARC_NONE, true),
    seat("Copilot", SeatRole::Copilot, Vec3::new(0.34, 0.96, 1.15), 0.0, EYE_SEATED, SeatExposure::Partial, false, ARC_NONE, true),
    seat("Skid L1", SeatRole::ExternalRider, Vec3::new(-1.10, 0.76, 0.75), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Skid R1", SeatRole::ExternalRider, Vec3::new(1.10, 0.76, 0.75), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Skid L2", SeatRole::ExternalRider, Vec3::new(-1.10, 0.76, -0.20), FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
    seat("Skid R2", SeatRole::ExternalRider, Vec3::new(1.10, 0.76, -0.20), -FRAC_PI_2, EYE_SEATED, SeatExposure::Exposed, true, ARC_SIDE, false),
];

static BLACK_HAWK_SEATS: [SeatSpec; 12] = [
    seat("Pilot", SeatRole::Pilot, Vec3::new(-0.56, 1.12, 3.10), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Copilot", SeatRole::Copilot, Vec3::new(0.56, 1.12, 3.10), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Left Door Gunner", SeatRole::Gunner(0), Vec3::new(-1.05, 0.98, 1.45), FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, false, ARC_SIDE, true),
    seat("Right Door Gunner", SeatRole::Gunner(1), Vec3::new(1.05, 0.98, 1.45), -FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, false, ARC_SIDE, true),
    seat("Cabin L1", SeatRole::Passenger, Vec3::new(-0.80, 0.98, 0.75), FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin R1", SeatRole::Passenger, Vec3::new(0.80, 0.98, 0.75), -FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin L2", SeatRole::Passenger, Vec3::new(-0.80, 0.98, -0.30), FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin R2", SeatRole::Passenger, Vec3::new(0.80, 0.98, -0.30), -FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin L3", SeatRole::Passenger, Vec3::new(-0.80, 0.98, -1.35), FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin R3", SeatRole::Passenger, Vec3::new(0.80, 0.98, -1.35), -FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin L4", SeatRole::Passenger, Vec3::new(-0.80, 0.98, -2.40), FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
    seat("Cabin R4", SeatRole::Passenger, Vec3::new(0.80, 0.98, -2.40), -FRAC_PI_2, EYE_SEATED, SeatExposure::Partial, true, ARC_SIDE, true),
];

static OSPREY_SEATS: [SeatSpec; 18] = [
    seat("Pilot", SeatRole::Pilot, Vec3::new(-0.52, 1.38, 6.20), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Copilot", SeatRole::Copilot, Vec3::new(0.52, 1.38, 6.20), 0.0, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L1", SeatRole::Passenger, Vec3::new(-0.70, 0.95, 2.70), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R1", SeatRole::Passenger, Vec3::new(0.70, 0.95, 2.70), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L2", SeatRole::Passenger, Vec3::new(-0.70, 0.95, 1.60), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R2", SeatRole::Passenger, Vec3::new(0.70, 0.95, 1.60), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L3", SeatRole::Passenger, Vec3::new(-0.70, 0.95, 0.50), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R3", SeatRole::Passenger, Vec3::new(0.70, 0.95, 0.50), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L4", SeatRole::Passenger, Vec3::new(-0.70, 0.95, -0.60), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R4", SeatRole::Passenger, Vec3::new(0.70, 0.95, -0.60), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L5", SeatRole::Passenger, Vec3::new(-0.70, 0.95, -1.70), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R5", SeatRole::Passenger, Vec3::new(0.70, 0.95, -1.70), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L6", SeatRole::Passenger, Vec3::new(-0.70, 0.95, -2.80), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R6", SeatRole::Passenger, Vec3::new(0.70, 0.95, -2.80), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L7", SeatRole::Passenger, Vec3::new(-0.70, 0.95, -3.90), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R7", SeatRole::Passenger, Vec3::new(0.70, 0.95, -3.90), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench L8", SeatRole::Passenger, Vec3::new(-0.70, 0.95, -5.00), FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
    seat("Bench R8", SeatRole::Passenger, Vec3::new(0.70, 0.95, -5.00), -FRAC_PI_2, EYE_SEATED, SeatExposure::Enclosed, false, ARC_NONE, true),
];

static DROPSHIP_SEATS: [SeatSpec; 12] = [
    seat("Pilot", SeatRole::Pilot, Vec3::new(-0.55, 1.35, 5.10), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Copilot", SeatRole::Copilot, Vec3::new(0.55, 1.35, 5.10), 0.0, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench L1", SeatRole::Passenger, Vec3::new(-1.05, 0.90, 2.20), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench R1", SeatRole::Passenger, Vec3::new(1.05, 0.90, 2.20), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench L2", SeatRole::Passenger, Vec3::new(-1.05, 0.90, 1.15), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench R2", SeatRole::Passenger, Vec3::new(1.05, 0.90, 1.15), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench L3", SeatRole::Passenger, Vec3::new(-1.05, 0.90, 0.10), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench R3", SeatRole::Passenger, Vec3::new(1.05, 0.90, 0.10), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench L4", SeatRole::Passenger, Vec3::new(-1.05, 0.90, -0.95), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench R4", SeatRole::Passenger, Vec3::new(1.05, 0.90, -0.95), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench L5", SeatRole::Passenger, Vec3::new(-1.05, 0.90, -2.00), FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
    seat("Bench R5", SeatRole::Passenger, Vec3::new(1.05, 0.90, -2.00), -FRAC_PI_2, EYE_SEATED, SeatExposure::Armored, false, ARC_NONE, true),
];

/// Returns the static seat and station manifest for a [`VehicleKind`].
pub fn manifest(kind: VehicleKind) -> &'static [SeatSpec] {
    match kind {
        VehicleKind::Motorcycle => &MOTORCYCLE_SEATS,
        VehicleKind::Car => &CAR_SEATS,
        VehicleKind::Hatchback => &HATCHBACK_SEATS,
        VehicleKind::Suv => &SUV_SEATS,
        VehicleKind::PanelVan => &PANEL_VAN_SEATS,
        VehicleKind::Van => &AMBULANCE_SEATS,
        VehicleKind::Humvee => &HUMVEE_SEATS,
        VehicleKind::Truck => &TRUCK_SEATS,
        VehicleKind::Apc => &APC_SEATS,
        VehicleKind::Tank => &TANK_SEATS,
        VehicleKind::MediumTank => &MEDIUM_TANK_SEATS,
        VehicleKind::SchoolBus => &SCHOOL_BUS_SEATS,
        VehicleKind::Bus => &BUS_SEATS,
        VehicleKind::Dozer => &DOZER_SEATS,
        VehicleKind::Earthmover => &EARTHMOVER_SEATS,
        VehicleKind::Rover => &ROVER_SEATS,
        VehicleKind::Boat => &BOAT_SEATS,
        VehicleKind::JetSki => &JETSKI_SEATS,
        VehicleKind::LittleBird => &LITTLE_BIRD_SEATS,
        VehicleKind::BlackHawk => &BLACK_HAWK_SEATS,
        VehicleKind::Osprey => &OSPREY_SEATS,
        VehicleKind::Dropship => &DROPSHIP_SEATS,
    }
}

/// Preallocated fixed-capacity pool of seat occupant slots for all active vehicles.
pub struct SeatPool {
    slots: Vec<Option<Occupant>>,
    next: usize,
}

impl Default for SeatPool {
    fn default() -> Self {
        Self::new()
    }
}

impl SeatPool {
    /// Creates a new pool with [`MAX_SEAT_SLOTS`] preallocated once upfront.
    pub fn new() -> Self {
        Self {
            slots: vec![None; MAX_SEAT_SLOTS],
            next: 0,
        }
    }

    /// Reserves a contiguous span of seats for `kind`, returning `None` if the pool is full.
    pub fn alloc(&mut self, kind: VehicleKind) -> Option<SeatSpan> {
        let count = manifest(kind).len();
        if count > u8::MAX as usize || self.next + count > self.slots.len() || self.next > u16::MAX as usize {
            return None;
        }
        let start = self.next as u16;
        self.next += count;
        let span = SeatSpan { start, count: count as u8 };
        self.clear_span(span);
        Some(span)
    }

    /// Empties every occupant slot in `span`, reverting the vehicle to [`Faction::Neutral`].
    pub fn clear_span(&mut self, span: SeatSpan) {
        if let Some(slice) = self.span_mut(span) {
            slice.fill(None);
        }
    }

    /// Returns a read-only slice over the occupant slots belonging to `span`.
    #[inline]
    pub fn occupants(&self, span: SeatSpan) -> &[Option<Occupant>] {
        let start = span.start as usize;
        let end = start + span.count as usize;
        self.slots.get(start..end).unwrap_or(&[])
    }

    #[inline]
    fn span_mut(&mut self, span: SeatSpan) -> Option<&mut [Option<Occupant>]> {
        let start = span.start as usize;
        let end = start + span.count as usize;
        self.slots.get_mut(start..end)
    }

    /// Derives the vehicle's active faction from its live occupants (`Neutral` when empty).
    pub fn effective_faction(&self, span: SeatSpan) -> Faction {
        for slot in self.occupants(span) {
            if let Some(occ) = slot {
                return occ.faction();
            }
        }
        Faction::Neutral
    }

    /// Returns `true` if a live occupant sits in a `Driver`, `Pilot`, or `Helm` station.
    pub fn has_live_operator(&self, kind: VehicleKind, span: SeatSpan) -> bool {
        let specs = manifest(kind);
        let occs = self.occupants(span);
        specs
            .iter()
            .zip(occs.iter())
            .any(|(spec, occ)| spec.role.is_operator() && occ.is_some())
    }

    /// Returns `true` if `faction` is permitted to board (vehicle is `Neutral` or same faction).
    #[inline]
    pub fn can_board(&self, span: SeatSpan, faction: Faction) -> bool {
        if faction == Faction::Neutral {
            return false;
        }
        let current = self.effective_faction(span);
        current == Faction::Neutral || current == faction
    }

    /// Boards `occupant` into an empty seat, preferring an operator seat when `prefer_operator` is set.
    ///
    /// Returns the boarded seat index within `span`, or `None` if blocked by faction or full.
    pub fn board_preferred(
        &mut self,
        kind: VehicleKind,
        span: SeatSpan,
        occupant: Occupant,
        prefer_operator: bool,
    ) -> Option<usize> {
        if !self.can_board(span, occupant.faction()) {
            return None;
        }
        let specs = manifest(kind);
        let occs = self.span_mut(span)?;
        let len = specs.len().min(occs.len());

        // Prevent duplicate seating of the exact same occupant in the same vehicle.
        if let Some(existing) = occs[..len].iter().position(|slot| *slot == Some(occupant)) {
            return Some(existing);
        }

        if prefer_operator {
            if let Some(idx) = (0..len).find(|&i| specs[i].role.is_operator() && occs[i].is_none()) {
                occs[idx] = Some(occupant);
                return Some(idx);
            }
        }

        let idx = (0..len).find(|&i| occs[i].is_none())?;
        occs[idx] = Some(occupant);
        Some(idx)
    }

    /// Removes `occupant` from `span`. Returns `true` if found and removed.
    pub fn unboard(&mut self, span: SeatSpan, occupant: Occupant) -> bool {
        let Some(occs) = self.span_mut(span) else {
            return false;
        };
        if let Some(slot) = occs.iter_mut().find(|slot| **slot == Some(occupant)) {
            *slot = None;
            return true;
        }
        false
    }

    /// Moves an occupant from `from_seat` to `to_seat` if both share internal access.
    ///
    /// If `to_seat` is occupied by the same faction, the two occupants swap seats cleanly.
    pub fn switch_or_swap(
        &mut self,
        kind: VehicleKind,
        span: SeatSpan,
        from_seat: usize,
        to_seat: usize,
    ) -> bool {
        if from_seat == to_seat {
            return false;
        }
        let specs = manifest(kind);
        let Some(occs) = self.span_mut(span) else {
            return false;
        };
        let len = specs.len().min(occs.len());
        if from_seat >= len || to_seat >= len {
            return false;
        }
        if !specs[from_seat].internal_access || !specs[to_seat].internal_access {
            return false;
        }
        let Some(mover) = occs[from_seat] else {
            return false;
        };
        if let Some(other) = occs[to_seat] {
            if other.faction() != mover.faction() {
                return false;
            }
            occs.swap(from_seat, to_seat);
            return true;
        }
        occs[to_seat] = Some(mover);
        occs[from_seat] = None;
        true
    }

    /// Returns the reload time multiplier for weapon `mount`.
    ///
    /// - `1.0` if the vehicle has no `Loader(mount)` seat.
    /// - `1.0` if a live occupant is seated in `Loader(mount)`.
    /// - `NO_LOADER_RELOAD_MULT` (`1.65`) if the vehicle has a `Loader(mount)` seat and it is empty.
    pub fn loader_reload_mult(&self, kind: VehicleKind, span: SeatSpan, mount: u8) -> f32 {
        let specs = manifest(kind);
        let occs = self.occupants(span);
        let mut has_loader_seat = false;
        for (spec, occ) in specs.iter().zip(occs.iter()) {
            if spec.role == SeatRole::Loader(mount) {
                has_loader_seat = true;
                if occ.is_some() {
                    return 1.0;
                }
            }
        }
        if has_loader_seat {
            NO_LOADER_RELOAD_MULT
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_vehicle_is_neutral_without_operator() {
        let mut pool = SeatPool::new();
        let span = pool.alloc(VehicleKind::Car).expect("alloc car");
        assert_eq!(pool.effective_faction(span), Faction::Neutral);
        assert!(!pool.has_live_operator(VehicleKind::Car, span));
    }

    #[test]
    fn boarding_faction_lock_and_capture_flow() {
        let mut pool = SeatPool::new();
        let span = pool.alloc(VehicleKind::Humvee).expect("alloc humvee");

        assert!(pool.can_board(span, Faction::Enemy));
        let enemy_seat = pool.board_preferred(VehicleKind::Humvee, span, Occupant::Enemy(1), true);
        assert_eq!(enemy_seat, Some(0));
        assert_eq!(pool.effective_faction(span), Faction::Enemy);
        assert!(pool.has_live_operator(VehicleKind::Humvee, span));

        // Opposing faction is blocked while occupied.
        assert!(!pool.can_board(span, Faction::Player));
        assert_eq!(pool.board_preferred(VehicleKind::Humvee, span, Occupant::Player, true), None);

        // Unboarding reverts to Neutral and allows capture.
        assert!(pool.unboard(span, Occupant::Enemy(1)));
        assert_eq!(pool.effective_faction(span), Faction::Neutral);
        assert!(!pool.has_live_operator(VehicleKind::Humvee, span));
        assert!(pool.can_board(span, Faction::Player));
        assert_eq!(pool.board_preferred(VehicleKind::Humvee, span, Occupant::Player, true), Some(0));
        assert_eq!(pool.effective_faction(span), Faction::Player);
    }

    #[test]
    fn seat_switching_and_allied_swap() {
        let mut pool = SeatPool::new();
        let span = pool.alloc(VehicleKind::Tank).expect("alloc tank");

        let p_idx = pool.board_preferred(VehicleKind::Tank, span, Occupant::Player, true).unwrap();
        let a_idx = pool.board_preferred(VehicleKind::Tank, span, Occupant::Ally(7), false).unwrap();
        assert_eq!(p_idx, 0); // Driver
        assert_eq!(a_idx, 1); // Gunner

        // Swap Player (Driver) and Ally (Gunner).
        assert!(pool.switch_or_swap(VehicleKind::Tank, span, 0, 1));
        assert_eq!(pool.occupants(span)[0], Some(Occupant::Ally(7)));
        assert_eq!(pool.occupants(span)[1], Some(Occupant::Player));

        // Move Player from Gunner (1) into empty Commander seat (2).
        assert!(pool.switch_or_swap(VehicleKind::Tank, span, 1, 2));
        assert_eq!(pool.occupants(span)[1], None);
        assert_eq!(pool.occupants(span)[2], Some(Occupant::Player));

        // Cannot switch internally to an external hull rider seat (4).
        assert!(!pool.switch_or_swap(VehicleKind::Tank, span, 2, 4));
    }

    #[test]
    fn tank_manifest_and_loader_reload_mult() {
        let tank_seats = manifest(VehicleKind::Tank);
        assert_eq!(tank_seats.len(), 10);
        let crew_count = tank_seats.iter().filter(|s| s.internal_access).count();
        let rider_count = tank_seats.iter().filter(|s| s.role == SeatRole::ExternalRider).count();
        assert_eq!(crew_count, 4);
        assert_eq!(rider_count, 6);
        assert!(tank_seats.iter().filter(|s| s.role == SeatRole::ExternalRider).all(|s| s.can_fire_personal));

        let mut pool = SeatPool::new();
        let span = pool.alloc(VehicleKind::Tank).expect("alloc tank");
        assert!((pool.loader_reload_mult(VehicleKind::Tank, span, 0) - 1.65).abs() < 1e-5);

        // Seat driver, gunner, commander — loader (seat 3) still empty.
        pool.board_preferred(VehicleKind::Tank, span, Occupant::Player, true);
        pool.board_preferred(VehicleKind::Tank, span, Occupant::Ally(1), false);
        pool.board_preferred(VehicleKind::Tank, span, Occupant::Ally(2), false);
        assert!((pool.loader_reload_mult(VehicleKind::Tank, span, 0) - 1.65).abs() < 1e-5);

        // Seat loader (seat 3) -> reload multiplier returns to 1.0.
        let loader_idx = pool.board_preferred(VehicleKind::Tank, span, Occupant::Ally(3), false);
        assert_eq!(loader_idx, Some(3));
        assert!((pool.loader_reload_mult(VehicleKind::Tank, span, 0) - 1.0).abs() < 1e-5);

        // Vehicle without a loader seat always returns 1.0.
        let car_span = pool.alloc(VehicleKind::Car).expect("alloc car");
        assert!((pool.loader_reload_mult(VehicleKind::Car, car_span, 0) - 1.0).abs() < 1e-5);
    }

    #[test]
    fn motorcycle_pillion_can_fire_personal() {
        let moto_seats = manifest(VehicleKind::Motorcycle);
        assert_eq!(moto_seats.len(), 2);
        assert_eq!(moto_seats[0].role, SeatRole::Driver);
        assert_eq!(moto_seats[1].role, SeatRole::ExternalRider);
        assert!(moto_seats[1].can_fire_personal);
        let arc_deg = (moto_seats[1].aim_arc.1 - moto_seats[1].aim_arc.0).to_degrees();
        assert!((arc_deg - 270.0).abs() < 0.5);
    }
}
