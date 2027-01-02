//! Data-driven walkable vehicle interiors for dropships, tiltrotors, and helicopters.
//!
//! Defines static [`InteriorSpec`] layouts (cabin bounds, cockpit portal, optional rear ramp,
//! side/rear firing apertures, fast-rope and sling-load flags) and a zero-allocation
//! [`CabinWalker`] stepper for moving inside a parked or airborne vehicle in local space.

use glam::{Vec2, Vec3};

use super::VehicleKind;
use crate::game::models::dropship::{BULKHEAD, FLOOR as DROPSHIP_FLOOR, SILL as DROPSHIP_SILL};

/// Ramp openness threshold above which a walker can step onto the ramp or fire from it.
pub const RAMP_OPEN_THRESHOLD: f32 = 0.65;

/// Lateral reach (in meters) from a side door aperture within which a standing walker can fire out.
pub const DOOR_SHOOT_REACH: f32 = 0.55;

/// Default half-arc (radians) for firing personal weapons out of an open side door or ramp.
const APERTURE_ARC: (f32, f32) = (-1.35, 1.35);

/// Walkable interior archetype shared across air and space transports.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InteriorKind {
    Dropship,
    Osprey,
    BlackHawk,
    Chinook,
}

impl InteriorKind {
    /// Returns the matching [`InteriorKind`] for a [`VehicleKind`], if it has a walkable interior.
    ///
    /// `Chinook` is mapped once `VehicleKind::Chinook` is added.
    #[inline]
    pub const fn for_vehicle(kind: VehicleKind) -> Option<Self> {
        match kind {
            VehicleKind::Dropship => Some(InteriorKind::Dropship),
            VehicleKind::Osprey => Some(InteriorKind::Osprey),
            VehicleKind::BlackHawk => Some(InteriorKind::BlackHawk),
            _ => None,
        }
    }
}

/// Geometry of a rear boarding/cargo ramp in vehicle-local space.
#[derive(Copy, Clone, Debug)]
pub struct RampSpec {
    /// Local Z coordinate of the ramp hinge (rear edge of the cabin floor).
    pub hinge_z: f32,
    /// Horizontal length of the ramp extending toward `-Z`.
    pub length: f32,
    /// Half-width of the walkable ramp surface.
    pub half_width: f32,
    /// Local Y height at the hinge (matches cabin `floor_y`).
    pub floor_y: f32,
    /// Local Y height at the foot of the lowered ramp.
    pub drop_y: f32,
}

impl RampSpec {
    /// Interpolates the walkable ramp height at local `z` when lowered.
    #[inline]
    pub fn height_at(&self, z: f32) -> f32 {
        if self.length <= 0.0 {
            return self.floor_y;
        }
        let t = ((self.hinge_z - z) / self.length).clamp(0.0, 1.0);
        self.floor_y + (self.drop_y - self.floor_y) * t
    }
}

/// Open side door or rear ramp aperture through which a standing cabin occupant can fire.
///
/// A `side_x` of `0.0` denotes a rear ramp aperture (only active when the ramp is open).
#[derive(Copy, Clone, Debug)]
pub struct DoorAperture {
    /// Local X position of the side doorway, or `0.0` for a rear ramp opening.
    pub side_x: f32,
    /// Minimum local Z coordinate of the firing zone.
    pub z_min: f32,
    /// Maximum local Z coordinate of the firing zone.
    pub z_max: f32,
    /// Allowed `(min_yaw, max_yaw)` firing arc in radians.
    pub yaw_arc: (f32, f32),
}

impl DoorAperture {
    /// Returns `true` if `local_pos` is positioned to fire through this aperture.
    #[inline]
    pub fn contains(&self, local_pos: Vec3, ramp_is_open: bool) -> bool {
        if local_pos.z < self.z_min || local_pos.z > self.z_max {
            return false;
        }
        if self.side_x == 0.0 {
            ramp_is_open
        } else {
            (local_pos.x - self.side_x).abs() <= DOOR_SHOOT_REACH
        }
    }
}

/// Static layout and capability descriptor for a walkable vehicle interior.
#[derive(Copy, Clone, Debug)]
pub struct InteriorSpec {
    pub kind: InteriorKind,
    pub floor_y: f32,
    pub ceiling_y: f32,
    pub cabin_half_x: f32,
    pub cabin_z_min: f32,
    pub cabin_z_max: f32,
    /// Crossing forward (`z >= cockpit_portal_z`) enters the cockpit / Pilot seat zone.
    pub cockpit_portal_z: f32,
    pub ramp: Option<RampSpec>,
    pub doors: &'static [DoorAperture],
    pub supports_fast_rope: bool,
    pub supports_sling_load: bool,
}

static DROPSHIP_DOORS: [DoorAperture; 1] = [DoorAperture {
    side_x: 0.0,
    z_min: -7.65,
    z_max: DROPSHIP_SILL + 0.75,
    yaw_arc: APERTURE_ARC,
}];

static OSPREY_DOORS: [DoorAperture; 1] = [DoorAperture {
    side_x: 0.0,
    z_min: -8.00,
    z_max: -4.50,
    yaw_arc: APERTURE_ARC,
}];

static BLACK_HAWK_DOORS: [DoorAperture; 2] = [
    DoorAperture {
        side_x: -1.12,
        z_min: -0.75,
        z_max: 1.85,
        yaw_arc: APERTURE_ARC,
    },
    DoorAperture {
        side_x: 1.12,
        z_min: -0.75,
        z_max: 1.85,
        yaw_arc: APERTURE_ARC,
    },
];

static CHINOOK_DOORS: [DoorAperture; 1] = [DoorAperture {
    side_x: 0.0,
    z_min: -9.30,
    z_max: -5.20,
    yaw_arc: APERTURE_ARC,
}];

static DROPSHIP_SPEC: InteriorSpec = InteriorSpec {
    kind: InteriorKind::Dropship,
    floor_y: DROPSHIP_FLOOR,
    ceiling_y: 3.50,
    cabin_half_x: 1.40,
    cabin_z_min: DROPSHIP_SILL,
    cabin_z_max: 2.30,
    cockpit_portal_z: BULKHEAD,
    ramp: Some(RampSpec {
        hinge_z: DROPSHIP_SILL,
        length: 2.75,
        half_width: 1.35,
        floor_y: DROPSHIP_FLOOR,
        drop_y: 0.0,
    }),
    doors: &DROPSHIP_DOORS,
    supports_fast_rope: false,
    supports_sling_load: false,
};

static OSPREY_SPEC: InteriorSpec = InteriorSpec {
    kind: InteriorKind::Osprey,
    floor_y: 0.95,
    ceiling_y: 2.85,
    cabin_half_x: 1.15,
    cabin_z_min: -5.40,
    cabin_z_max: 5.60,
    cockpit_portal_z: 4.20,
    ramp: Some(RampSpec {
        hinge_z: -5.40,
        length: 2.60,
        half_width: 1.05,
        floor_y: 0.95,
        drop_y: 0.0,
    }),
    doors: &OSPREY_DOORS,
    supports_fast_rope: true,
    supports_sling_load: true,
};

static BLACK_HAWK_SPEC: InteriorSpec = InteriorSpec {
    kind: InteriorKind::BlackHawk,
    floor_y: 0.98,
    ceiling_y: 2.42,
    cabin_half_x: 1.12,
    cabin_z_min: -2.85,
    cabin_z_max: 2.85,
    cockpit_portal_z: 2.05,
    ramp: None,
    doors: &BLACK_HAWK_DOORS,
    supports_fast_rope: true,
    supports_sling_load: true,
};

static CHINOOK_SPEC: InteriorSpec = InteriorSpec {
    kind: InteriorKind::Chinook,
    floor_y: 1.05,
    ceiling_y: 3.05,
    cabin_half_x: 1.45,
    cabin_z_min: -6.20,
    cabin_z_max: 6.10,
    cockpit_portal_z: 4.60,
    ramp: Some(RampSpec {
        hinge_z: -6.20,
        length: 3.10,
        half_width: 1.30,
        floor_y: 1.05,
        drop_y: 0.0,
    }),
    doors: &CHINOOK_DOORS,
    supports_fast_rope: true,
    supports_sling_load: true,
};

/// Returns the static [`InteriorSpec`] for the given [`InteriorKind`].
#[inline]
pub fn spec(kind: InteriorKind) -> &'static InteriorSpec {
    match kind {
        InteriorKind::Dropship => &DROPSHIP_SPEC,
        InteriorKind::Osprey => &OSPREY_SPEC,
        InteriorKind::BlackHawk => &BLACK_HAWK_SPEC,
        InteriorKind::Chinook => &CHINOOK_SPEC,
    }
}

/// Edge-triggered and continuous events emitted by [`CabinWalker::step`].
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct CabinStepEvent {
    pub exited_ramp: bool,
    pub entered_cockpit_zone: bool,
    pub can_fire_from_aperture: bool,
}

/// Local-space state for a player or soldier walking inside a vehicle cabin.
#[derive(Copy, Clone, Debug, Default)]
pub struct CabinWalker {
    pub local_pos: Vec3,
    pub local_yaw: f32,
    pub on_ramp: bool,
    pub near_cockpit: bool,
    pub can_shoot_out: bool,
}

impl CabinWalker {
    /// Creates a walker standing on the cabin floor at `(x, spec.floor_y, z)`.
    #[inline]
    pub fn new(spec: &InteriorSpec, x: f32, z: f32) -> Self {
        Self {
            local_pos: Vec3::new(
                x.clamp(-spec.cabin_half_x, spec.cabin_half_x),
                spec.floor_y,
                z.clamp(spec.cabin_z_min, spec.cabin_z_max),
            ),
            local_yaw: 0.0,
            on_ramp: false,
            near_cockpit: z >= spec.cockpit_portal_z,
            can_shoot_out: false,
        }
    }

    /// Advances the walker by `move_local` (X lateral, Y forward/+Z) for `dt` seconds.
    ///
    /// Keeps the walker clamped inside the cabin walls when the ramp is closed, lets them walk
    /// smoothly down the lowered ramp (`ramp_open > 0.65`), and reports cockpit-zone entry,
    /// ramp exit, and open-aperture firing eligibility with zero heap allocations.
    pub fn step(
        &mut self,
        spec: &InteriorSpec,
        move_local: Vec2,
        ramp_open: f32,
        speed: f32,
        dt: f32,
    ) -> CabinStepEvent {
        let len_sq = move_local.length_squared();
        let dir = if len_sq > 1.0 {
            move_local / len_sq.sqrt()
        } else {
            move_local
        };

        let dist = speed.max(0.0) * dt.max(0.0);
        let mut next_x = self.local_pos.x + dir.x * dist;
        let mut next_z = self.local_pos.z + dir.y * dist;
        let ramp_is_open = ramp_open > RAMP_OPEN_THRESHOLD;
        let mut exited_ramp = false;
        let next_y;

        if ramp_is_open {
            if let Some(ramp) = spec.ramp {
                let ramp_foot_z = ramp.hinge_z - ramp.length;
                if next_z <= ramp_foot_z {
                    exited_ramp = true;
                    next_z = ramp_foot_z;
                } else {
                    next_z = next_z.min(spec.cabin_z_max);
                }

                if next_z < ramp.hinge_z {
                    next_x = next_x.clamp(-ramp.half_width, ramp.half_width);
                    next_y = ramp.height_at(next_z);
                    self.on_ramp = true;
                } else {
                    next_x = next_x.clamp(-spec.cabin_half_x, spec.cabin_half_x);
                    next_y = spec.floor_y;
                    self.on_ramp = false;
                }
            } else {
                next_x = next_x.clamp(-spec.cabin_half_x, spec.cabin_half_x);
                next_z = next_z.clamp(spec.cabin_z_min, spec.cabin_z_max);
                next_y = spec.floor_y;
                self.on_ramp = false;
            }
        } else {
            next_x = next_x.clamp(-spec.cabin_half_x, spec.cabin_half_x);
            next_z = next_z.clamp(spec.cabin_z_min, spec.cabin_z_max);
            next_y = spec.floor_y;
            self.on_ramp = false;
        }

        self.local_pos = Vec3::new(next_x, next_y, next_z);

        let was_near_cockpit = self.near_cockpit;
        self.near_cockpit = self.local_pos.z >= spec.cockpit_portal_z;
        let entered_cockpit_zone = self.near_cockpit && !was_near_cockpit;

        let mut can_fire_from_aperture = false;
        for door in spec.doors {
            if door.contains(self.local_pos, ramp_is_open) {
                can_fire_from_aperture = true;
                break;
            }
        }
        self.can_shoot_out = can_fire_from_aperture;

        CabinStepEvent {
            exited_ramp,
            entered_cockpit_zone,
            can_fire_from_aperture,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_KINDS: [InteriorKind; 4] = [
        InteriorKind::Dropship,
        InteriorKind::Osprey,
        InteriorKind::BlackHawk,
        InteriorKind::Chinook,
    ];

    #[test]
    fn all_specs_have_valid_bounds() {
        for kind in ALL_KINDS {
            let s = spec(kind);
            assert!(s.cabin_z_min < s.cabin_z_max, "{kind:?}: invalid Z bounds");
            assert!(s.floor_y < s.ceiling_y, "{kind:?}: invalid Y bounds");
            assert!(s.cabin_half_x > 0.0, "{kind:?}: invalid half width");
            assert!(
                s.cockpit_portal_z > s.cabin_z_min && s.cockpit_portal_z <= s.cabin_z_max,
                "{kind:?}: cockpit portal outside cabin"
            );
            if let Some(ramp) = s.ramp {
                assert!(ramp.length > 0.0, "{kind:?}: invalid ramp length");
                assert!(ramp.half_width > 0.0, "{kind:?}: invalid ramp width");
                assert!(ramp.drop_y <= ramp.floor_y, "{kind:?}: ramp slopes upward");
            }
        }
    }

    #[test]
    fn vehicle_mapping_matches_current_kinds() {
        assert_eq!(InteriorKind::for_vehicle(VehicleKind::Dropship), Some(InteriorKind::Dropship));
        assert_eq!(InteriorKind::for_vehicle(VehicleKind::Osprey), Some(InteriorKind::Osprey));
        assert_eq!(InteriorKind::for_vehicle(VehicleKind::BlackHawk), Some(InteriorKind::BlackHawk));
        assert_eq!(InteriorKind::for_vehicle(VehicleKind::Car), None);
    }

    #[test]
    fn walking_forward_enters_cockpit_zone_on_all_interiors() {
        for kind in ALL_KINDS {
            let s = spec(kind);
            let mut walker = CabinWalker::new(s, 0.0, s.cabin_z_min + 0.5);
            let mut entered = false;
            for _ in 0..80 {
                let ev = walker.step(s, Vec2::new(0.0, 1.0), 0.0, 3.0, 0.1);
                if ev.entered_cockpit_zone {
                    entered = true;
                    break;
                }
            }
            assert!(entered, "{kind:?}: failed to enter cockpit zone");
            assert!(walker.near_cockpit);
            assert!(walker.local_pos.z >= s.cockpit_portal_z);
        }
    }

    #[test]
    fn ramp_closed_clamps_and_ramp_open_exits() {
        for kind in [InteriorKind::Dropship, InteriorKind::Osprey, InteriorKind::Chinook] {
            let s = spec(kind);
            let ramp = s.ramp.expect("ramp expected");

            // With ramp closed, walking backward clamps at cabin_z_min.
            let mut closed_walker = CabinWalker::new(s, 0.0, ramp.hinge_z + 0.5);
            for _ in 0..30 {
                let ev = closed_walker.step(s, Vec2::new(0.0, -1.0), 0.2, 3.0, 0.1);
                assert!(!ev.exited_ramp);
                assert!(!closed_walker.on_ramp);
            }
            assert!((closed_walker.local_pos.z - s.cabin_z_min).abs() < 1e-4);
            assert!((closed_walker.local_pos.y - s.floor_y).abs() < 1e-4);

            // With ramp open, walking backward walks down the ramp and triggers exited_ramp.
            let mut open_walker = CabinWalker::new(s, 0.0, ramp.hinge_z + 0.3);
            let mut saw_on_ramp = false;
            let mut exited = false;
            for _ in 0..40 {
                let ev = open_walker.step(s, Vec2::new(0.0, -1.0), 1.0, 3.0, 0.1);
                if open_walker.on_ramp {
                    saw_on_ramp = true;
                    assert!(open_walker.local_pos.y <= s.floor_y);
                }
                if ev.exited_ramp {
                    exited = true;
                    break;
                }
            }
            assert!(saw_on_ramp, "{kind:?}: walker never stepped onto ramp");
            assert!(exited, "{kind:?}: walker never exited ramp");
            assert!((open_walker.local_pos.y - ramp.drop_y).abs() < 1e-4);
        }
    }

    #[test]
    fn aperture_firing_by_black_hawk_door_and_rear_ramps() {
        // Black Hawk left side door.
        let bh = spec(InteriorKind::BlackHawk);
        let mut bh_walker = CabinWalker::new(bh, -0.95, 0.5);
        let ev = bh_walker.step(bh, Vec2::ZERO, 0.0, 3.0, 0.1);
        assert!(ev.can_fire_from_aperture);
        assert!(bh_walker.can_shoot_out);

        // Moving to center of Black Hawk cabin disables side-door firing.
        let mut bh_center = CabinWalker::new(bh, 0.0, 0.5);
        let ev_center = bh_center.step(bh, Vec2::ZERO, 0.0, 3.0, 0.1);
        assert!(!ev_center.can_fire_from_aperture);
        assert!(!bh_center.can_shoot_out);

        // Osprey and Chinook rear ramp firing requires ramp open.
        for kind in [InteriorKind::Osprey, InteriorKind::Chinook] {
            let s = spec(kind);
            let ramp = s.ramp.expect("ramp expected");
            let mut walker = CabinWalker::new(s, 0.0, ramp.hinge_z + 0.25);

            let ev_closed = walker.step(s, Vec2::ZERO, 0.0, 3.0, 0.1);
            assert!(!ev_closed.can_fire_from_aperture, "{kind:?}: fired with closed ramp");

            let ev_open = walker.step(s, Vec2::ZERO, 1.0, 3.0, 0.1);
            assert!(ev_open.can_fire_from_aperture, "{kind:?}: could not fire with open ramp");
            assert!(walker.can_shoot_out);
        }
    }
}
