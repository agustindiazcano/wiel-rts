//! AIRFIELD RANGE: layout, terrain height, zones, and spawn roster for the
//! `2.6 × 2.6 km` Combined-Arms Test Map (`MapId::AirfieldRange`).
//!
//! Covers all five vehicle testing zones from Section 9 of `docs/VEHICLE_ARCHITECTURE_PLAN.md`:
//! - Paved `900 m × 45 m` runway and hangar apron (fixed-wing aircraft, AC-130, military UAV)
//! - Four-pad helipad yard (rotary-wing, tiltrotor, fast-rope & sling-load practice)
//! - Armored, civilian, and off-road proving course (rolling hills & motocross dirt jumps)
//! - Target range north of the runway (infantry & empty/crewed vehicle targets)
//! - Naval harbor and deep-water open sea basin (`-22.0 m` floor for submarines and warships)
//! - East launch pad for armed spacecraft
//!
//! This module is pure math over `const`/`static` tables with zero heap allocations.

use glam::Vec2;

/// Half-extent of the `2.6 × 2.6 km` map in metres (`x, z ∈ [-HALF_EXTENT, HALF_EXTENT]`).
pub const HALF_EXTENT: f32 = 1300.0;

/// Centre of the main east–west paved runway.
pub const RUNWAY_CENTER: Vec2 = Vec2::new(0.0, -320.0);

/// Length of the paved runway along the X axis in metres.
pub const RUNWAY_LENGTH: f32 = 900.0;

/// Width of the paved runway along the Z axis in metres.
pub const RUNWAY_WIDTH: f32 = 45.0;

/// Mean water surface elevation in the harbor and open sea basin.
pub const HARBOR_WATER_LEVEL: f32 = 0.0;

/// Base elevation of flat paved airfield terrain in metres.
pub const LAND_ELEVATION: f32 = 4.0;

/// Maximum seafloor depth of the harbor channel and open sea basin in metres.
const SEAFLOOR_DEPTH: f32 = -22.0;

/// Z coordinate where coastal land begins sloping down into the harbor basin.
const SHORELINE_START_Z: f32 = 240.0;

/// Z coordinate where the seafloor reaches full [`SEAFLOOR_DEPTH`].
const SEAFLOOR_FULL_Z: f32 = 480.0;

/// Z coordinate separating the sheltered harbor zone from the open sea.
const OPEN_SEA_Z: f32 = 620.0;

/// Logical functional zones on the `AIRFIELD RANGE` map.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AirfieldZone {
    /// Paved `900 m × 45 m` main runway.
    Runway,
    /// Hangar apron and taxiway south of the runway.
    HangarApron,
    /// Four marked helicopter landing pads and sling-load yard.
    HelipadYard,
    /// Motor pool, mud pit, hills, and motocross dirt jumps.
    ProvingCourse,
    /// Downrange live-fire target range north of the runway.
    TargetRange,
    /// Sheltered coastal harbor, pier, and deep-water channel.
    NavalHarbor,
    /// Deep open sea basin offshore for warships and carrier operations.
    OpenSea,
    /// Spacecraft launch pad east of the airfield.
    LaunchPad,
    /// Surrounding coastal buffer and perimeter terrain.
    Perimeter,
}

/// A static vehicle spawn entry on the `AIRFIELD RANGE` lineup.
#[derive(Copy, Clone, Debug)]
pub struct RangeSpawn {
    /// Human-readable vehicle label.
    pub label: &'static str,
    /// Expected zone containing `pos`.
    pub zone: AirfieldZone,
    /// World horizontal position `(x, z)` in metres.
    pub pos: Vec2,
    /// Initial facing yaw in radians.
    pub yaw: f32,
    /// Whether the vehicle spawns with an initial crew seated inside.
    pub crewed: bool,
}

/// Four marked helipad centres in [`AirfieldZone::HelipadYard`].
pub static HELIPADS: &[Vec2] = &[
    Vec2::new(130.0, -60.0),
    Vec2::new(290.0, -60.0),
    Vec2::new(130.0, 50.0),
    Vec2::new(290.0, 50.0),
];

/// Downrange target sites (infantry & empty/crewed target vehicles) in [`AirfieldZone::TargetRange`].
pub static TARGET_SITES: &[Vec2] = &[
    Vec2::new(-300.0, -540.0),
    Vec2::new(-180.0, -560.0),
    Vec2::new(-60.0, -540.0),
    Vec2::new(60.0, -560.0),
    Vec2::new(180.0, -540.0),
    Vec2::new(300.0, -560.0),
    Vec2::new(-240.0, -760.0),
    Vec2::new(0.0, -790.0),
    Vec2::new(240.0, -760.0),
];

/// Full combined-arms vehicle roster covering every test zone.
pub static VEHICLE_LINEUP: &[RangeSpawn] = &[
    // Hangar apron: fixed-wing aircraft, gunship, and unmanned UAV
    RangeSpawn { label: "2-Seat Light Plane", zone: AirfieldZone::HangarApron, pos: Vec2::new(-260.0, -210.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "8-Seat Utility Plane", zone: AirfieldZone::HangarApron, pos: Vec2::new(-140.0, -210.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Fighter Jet", zone: AirfieldZone::HangarApron, pos: Vec2::new(0.0, -210.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "AC-130 Gunship", zone: AirfieldZone::HangarApron, pos: Vec2::new(160.0, -210.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "Military Drone", zone: AirfieldZone::HangarApron, pos: Vec2::new(310.0, -210.0), yaw: 0.0, crewed: false },

    // Helipad yard: rotary-wing and tiltrotor aircraft on the 4 marked pads
    RangeSpawn { label: "Little Bird", zone: AirfieldZone::HelipadYard, pos: Vec2::new(130.0, -60.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Black Hawk", zone: AirfieldZone::HelipadYard, pos: Vec2::new(290.0, -60.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "V-22 Osprey", zone: AirfieldZone::HelipadYard, pos: Vec2::new(130.0, 50.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "Chinook", zone: AirfieldZone::HelipadYard, pos: Vec2::new(290.0, 50.0), yaw: 0.0, crewed: true },

    // Proving course motor pool: armored, utility, and civilian ground vehicles
    RangeSpawn { label: "Battle Tank", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-320.0, -70.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "Medium Tank", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-260.0, -70.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "APC", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-200.0, -70.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "Humvee", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-145.0, -70.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Tractor", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-95.0, -70.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Motorcycle", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-50.0, -70.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Car", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-15.0, -70.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Ambulance", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(15.0, -70.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "School Bus", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-320.0, -25.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "City Bus", zone: AirfieldZone::ProvingCourse, pos: Vec2::new(-250.0, -25.0), yaw: 0.0, crewed: false },

    // Naval harbor: small craft, submarine, and corvette in sheltered channel
    RangeSpawn { label: "Assault Boat", zone: AirfieldZone::NavalHarbor, pos: Vec2::new(-180.0, 420.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Jet Ski", zone: AirfieldZone::NavalHarbor, pos: Vec2::new(-90.0, 400.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Submarine", zone: AirfieldZone::NavalHarbor, pos: Vec2::new(40.0, 520.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "Corvette", zone: AirfieldZone::NavalHarbor, pos: Vec2::new(220.0, 540.0), yaw: 0.0, crewed: true },

    // Open sea: heavy warships and aircraft carrier offshore
    RangeSpawn { label: "Destroyer", zone: AirfieldZone::OpenSea, pos: Vec2::new(-220.0, 780.0), yaw: 0.0, crewed: true },
    RangeSpawn { label: "Aircraft Carrier", zone: AirfieldZone::OpenSea, pos: Vec2::new(180.0, 940.0), yaw: 0.0, crewed: true },

    // Launch pad: atmospheric/orbital armed spacecraft
    RangeSpawn { label: "Dropship", zone: AirfieldZone::LaunchPad, pos: Vec2::new(680.0, -160.0), yaw: 0.0, crewed: false },
    RangeSpawn { label: "Space Fighter", zone: AirfieldZone::LaunchPad, pos: Vec2::new(800.0, -160.0), yaw: 0.0, crewed: false },
];

/// Returns the [`AirfieldZone`] containing horizontal world coordinate `(x, z)`.
#[inline]
pub fn zone_at(x: f32, z: f32) -> AirfieldZone {
    let rdx = (x - RUNWAY_CENTER.x).abs();
    let rdz = (z - RUNWAY_CENTER.y).abs();
    if rdx <= RUNWAY_LENGTH * 0.5 && rdz <= RUNWAY_WIDTH * 0.5 {
        return AirfieldZone::Runway;
    }

    if z > OPEN_SEA_Z || (z > SHORELINE_START_Z && x.abs() > 520.0) {
        return AirfieldZone::OpenSea;
    }
    if z > SHORELINE_START_Z {
        return AirfieldZone::NavalHarbor;
    }

    if (-460.0..=460.0).contains(&x) && (-297.5..=-130.0).contains(&z) {
        return AirfieldZone::HangarApron;
    }
    if (60.0..=380.0).contains(&x) && (-130.0..=120.0).contains(&z) {
        return AirfieldZone::HelipadYard;
    }
    if (-760.0..=60.0).contains(&x) && (-130.0..=200.0).contains(&z) {
        return AirfieldZone::ProvingCourse;
    }
    if (-460.0..=460.0).contains(&x) && (-980.0..=-342.5).contains(&z) {
        return AirfieldZone::TargetRange;
    }
    if (520.0..=960.0).contains(&x) && (-440.0..=120.0).contains(&z) {
        return AirfieldZone::LaunchPad;
    }

    AirfieldZone::Perimeter
}

/// Smooth Hermite interpolation clamped to `[0.0, 1.0]`.
#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Height contribution of a single Gaussian mound or dirt jump centred at `(cx, cz)`.
#[inline]
fn bump(x: f32, z: f32, cx: f32, cz: f32, radius: f32, height: f32) -> f32 {
    let dx = x - cx;
    let dz = z - cz;
    let d2 = dx * dx + dz * dz;
    height * (-d2 / (2.0 * radius * radius)).exp()
}

/// Terrain height in metres at horizontal world coordinate `(x, z)`.
///
/// - Flat [`LAND_ELEVATION`] across the runway, hangar apron, helipads, and launch pad.
/// - Rolling hills and motocross dirt jumps in [`AirfieldZone::ProvingCourse`] south of the motor pool.
/// - Smooth coastal slope down to [`SEAFLOOR_DEPTH`] (`-22.0 m`) in the harbor and open sea.
#[inline]
pub fn terrain_height(x: f32, z: f32) -> f32 {
    if z > SHORELINE_START_Z {
        let t = smoothstep(SHORELINE_START_Z, SEAFLOOR_FULL_Z, z);
        return LAND_ELEVATION + (SEAFLOOR_DEPTH - LAND_ELEVATION) * t;
    }

    match zone_at(x, z) {
        AirfieldZone::Runway
        | AirfieldZone::HangarApron
        | AirfieldZone::HelipadYard
        | AirfieldZone::LaunchPad
        | AirfieldZone::TargetRange => LAND_ELEVATION,
        AirfieldZone::ProvingCourse => {
            // Keep the motor pool strip flat; add hills and dirt jumps further south.
            let blend = smoothstep(-5.0, 35.0, z) * smoothstep(200.0, 165.0, z);
            if blend <= 0.0 {
                return LAND_ELEVATION;
            }
            let rolling = 2.6 * (x * 0.018).sin() * (z * 0.022).cos()
                + 1.4 * ((x + z) * 0.011).sin();
            let jumps = bump(x, z, -520.0, 85.0, 14.0, 4.2)
                + bump(x, z, -440.0, 110.0, 12.0, 3.6)
                + bump(x, z, -360.0, 95.0, 13.0, 3.8)
                + bump(x, z, -600.0, 120.0, 26.0, 6.5);
            LAND_ELEVATION + blend * (rolling + jumps)
        }
        AirfieldZone::Perimeter => {
            let coast_fade = 1.0 - smoothstep(180.0, SHORELINE_START_Z, z);
            let outer_hill = 1.8 * (x * 0.008).sin() * (z * 0.009).cos();
            let flat_guard = smoothstep(460.0, 560.0, x.abs());
            LAND_ELEVATION + outer_hill * coast_fade * flat_guard
        }
        AirfieldZone::NavalHarbor | AirfieldZone::OpenSea => {
            // Unreachable because `z > SHORELINE_START_Z` is handled above.
            SEAFLOOR_DEPTH
        }
    }
}

/// Builds the playable `AIRFIELD RANGE` world with hangars, target range cover, and showcase aircraft/ships.
pub(super) fn generate() -> super::World {
    use super::{push_prop, World};
    use crate::game::ids::{MapId, MeshId};
    use glam::Vec3;

    let mut props = Vec::with_capacity(96);
    let mut place = |mesh: MeshId, p: Vec2, yaw: f32, scale: Vec3, col: Option<Vec3>| {
        push_prop(&mut props, mesh, p, yaw, scale, [1.0; 4], col, true);
    };

    // Hangars along the apron edge (facing the runway)
    for x in [-160.0f32, -85.0, -10.0] {
        place(MeshId::Hangar, Vec2::new(x, -110.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(22.0, 10.0, 26.0)));
    }
    // Control tower & fast-rope practice tower
    place(MeshId::WaterTower, Vec2::new(65.0, -125.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(8.0, 18.0, 8.0)));
    place(MeshId::Box, Vec2::new(255.0, -150.0), 0.0, Vec3::new(6.0, 12.0, 6.0), Some(Vec3::new(6.0, 12.0, 6.0)));

    // New fixed-wing aircraft & UAV parked on the Hangar Apron
    place(MeshId::LightPlane2, Vec2::new(-180.0, -210.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(8.0, 3.0, 8.0)));
    place(MeshId::UtilityPlane8, Vec2::new(-110.0, -210.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(12.0, 4.0, 12.0)));
    place(MeshId::Jet, Vec2::new(-35.0, -210.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(10.0, 3.5, 14.0)));
    place(MeshId::Ac130Gunship, Vec2::new(45.0, -220.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(26.0, 8.0, 24.0)));
    place(MeshId::MilitaryDrone, Vec2::new(120.0, -205.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(8.0, 2.5, 8.0)));

    // Heavy Chinook showcase on Helipad 4 + Tractor in motor pool
    place(MeshId::ChinookHull, Vec2::new(340.0, -110.0), -std::f32::consts::FRAC_PI_2, Vec3::splat(1.0), Some(Vec3::new(4.0, 4.5, 15.0)));
    place(MeshId::TractorHull, Vec2::new(-300.0, -55.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(2.2, 2.6, 3.8)));

    // Armed Spacecraft on the Launch Pad
    place(MeshId::SpaceFighter, Vec2::new(660.0, -210.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(9.0, 3.2, 11.0)));
    place(MeshId::SpaceShuttle, Vec2::new(720.0, -170.0), 0.0, Vec3::splat(1.0), Some(Vec3::new(12.0, 5.0, 16.0)));

    // Target range cover & sandbags
    for &site in TARGET_SITES {
        place(MeshId::Sandbag, site + Vec2::new(0.0, 6.0), 0.0, Vec3::splat(1.2), Some(Vec3::new(3.0, 1.2, 1.0)));
        place(MeshId::Crate, site + Vec2::new(3.5, 4.0), 0.3, Vec3::splat(1.2), Some(Vec3::new(1.5, 1.5, 1.5)));
    }

    // Naval Warships in the Harbor / Open Sea (at y = 0 waterline)
    for (mesh, p, yaw, col) in [
        (MeshId::CorvetteHull, Vec2::new(-180.0, 520.0), 0.2, Vec3::new(8.0, 8.0, 34.0)),
        (MeshId::DestroyerHull, Vec2::new(160.0, 620.0), -0.15, Vec3::new(12.0, 12.0, 60.0)),
    ] {
        push_prop(&mut props, mesh, p, yaw, Vec3::splat(1.0), [1.0; 4], Some(col), true);
        if let Some(last) = props.last_mut() {
            last.transform.position.y = HARBOR_WATER_LEVEL;
            last.instance = super::InstanceRaw::new(last.transform.to_matrix(), [1.0; 4]);
            last.center.y = HARBOR_WATER_LEVEL + 3.0;
        }
    }

    World::finalize(props, HALF_EXTENT - 40.0, MapId::AirfieldRange, [1.0; 4])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runway_is_flat_across_full_length_and_width() {
        let half_len = RUNWAY_LENGTH * 0.5;
        let half_wid = RUNWAY_WIDTH * 0.5;
        for ix in 0..=90 {
            let tx = ix as f32 / 90.0;
            let x = RUNWAY_CENTER.x - half_len + tx * RUNWAY_LENGTH;
            for iz in 0..=10 {
                let tz = iz as f32 / 10.0;
                let z = RUNWAY_CENTER.y - half_wid + tz * RUNWAY_WIDTH;
                let h = terrain_height(x, z);
                assert!(
                    (h - LAND_ELEVATION).abs() < 1e-4,
                    "runway not flat at ({x}, {z}): h={h}"
                );
                assert_eq!(zone_at(x, z), AirfieldZone::Runway);
            }
        }
    }

    #[test]
    fn harbor_and_open_sea_reach_deep_water() {
        assert!(terrain_height(0.0, 500.0) <= -15.0);
        assert!(terrain_height(0.0, 900.0) <= -15.0);
        assert!(terrain_height(0.0, 500.0) < HARBOR_WATER_LEVEL);
        assert_eq!(zone_at(0.0, 500.0), AirfieldZone::NavalHarbor);
        assert_eq!(zone_at(0.0, 900.0), AirfieldZone::OpenSea);
        assert_eq!(zone_at(0.0, SHORELINE_START_Z), AirfieldZone::Perimeter);
        assert!((terrain_height(0.0, SHORELINE_START_Z) - LAND_ELEVATION).abs() < 1e-4);
    }

    #[test]
    fn vehicle_lineup_is_in_bounds_and_in_declared_zone() {
        assert!(!VEHICLE_LINEUP.is_empty());
        for spawn in VEHICLE_LINEUP {
            assert!(
                spawn.pos.x.abs() <= HALF_EXTENT && spawn.pos.y.abs() <= HALF_EXTENT,
                "{} out of bounds at {:?}",
                spawn.label,
                spawn.pos
            );
            assert_eq!(
                zone_at(spawn.pos.x, spawn.pos.y),
                spawn.zone,
                "{} at {:?} is not in {:?}",
                spawn.label,
                spawn.pos,
                spawn.zone
            );
        }
    }

    #[test]
    fn helipads_are_flat_and_well_separated() {
        assert_eq!(HELIPADS.len(), 4);
        for (i, &a) in HELIPADS.iter().enumerate() {
            assert_eq!(zone_at(a.x, a.y), AirfieldZone::HelipadYard);
            assert!(
                (terrain_height(a.x, a.y) - LAND_ELEVATION).abs() < 1e-4,
                "helipad {i} not flat at {a:?}"
            );
            for (j, &b) in HELIPADS.iter().enumerate().skip(i + 1) {
                let dist = a.distance(b);
                assert!(
                    dist >= 24.0,
                    "helipads {i} and {j} too close: {dist:.2} m"
                );
            }
        }
    }
}
