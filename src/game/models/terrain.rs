//! Battlefield terrain: height function shared with gameplay, and the two painted ground meshes.

use std::sync::atomic::{AtomicU8, Ordering};

use glam::Vec3;

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use super::{antarctica, bigcity, carrier, chimera, city, custom, desert, downtown, fortress, hive_world, jungle, lab, normandy, planet, relief, starship, water_lab, xenoprime};
use wiel_engine::math::Ray;
use wiel_engine::types::*;

/// Ground profile selected by the active map (read by every `terrain_height` caller).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GroundProfile {
    Rolling = 0,
    City = 1,
    Refinery = 2,
    Carrier = 3,
    Jungle = 4,
    Antarctica = 5,
    Fortress = 6,
    Lab = 7,
    WaterLab = 8,
    WallStreet = 9,
    BigCity = 10,
    /// Flat: the floors of the buildings are measured from it.
    Town = 11,
    Desert = 12,
    Planet = 13,
    Normandy = 14,
    /// Sculpted in the editor.
    Custom = 15,
    /// The planet and, high above its northern edge, the decks of the ship.
    HiveWorld = 16,
    Chimera = 17,
    /// Flat too.
    Proving = 18,
    Leo = 19,
    /// Flat too, with a square of each material.
    Effects = 20,
    /// Flat up to the hills around: the floors are measured from it.
    SnowTown = 21,
    /// Valley with a deep lake, barn and flat town.
    Amoeba = 22,
    /// Xenomorph Prime: dark volcanic-chitin basin ringed by jagged alien ridges.
    XenoPrime = 23,
    Devonian = 24,
    Airfield = 25,
}

#[cfg(not(test))]
static GROUND_PROFILE: AtomicU8 = AtomicU8::new(GroundProfile::Rolling as u8);

#[cfg(not(test))]
pub fn set_ground_profile(p: GroundProfile) {
    GROUND_PROFILE.store(p as u8, Ordering::Relaxed);
    relief::open(None);
}

#[cfg(not(test))]
#[inline]
fn ground_profile() -> u8 {
    GROUND_PROFILE.load(Ordering::Relaxed)
}

// Tests run in parallel: each thread has its own ground.
#[cfg(test)]
thread_local!(static GROUND_PROFILE: AtomicU8 = const { AtomicU8::new(GroundProfile::Rolling as u8) });

#[cfg(test)]
pub fn set_ground_profile(p: GroundProfile) {
    GROUND_PROFILE.with(|g| g.store(p as u8, Ordering::Relaxed));
    relief::open(None);
}

#[cfg(test)]
fn ground_profile() -> u8 {
    GROUND_PROFILE.with(|g| g.load(Ordering::Relaxed))
}

/// City ground: streets at 0, raised sidewalks and lots at curb height.
fn city_height(x: f32, z: f32) -> f32 {
    if city::on_block(x, z) { city::CURB_H } else { 0.0 }
}

/// Upper bound of `terrain_height` where fights happen; particles above it skip the ground test.
pub fn terrain_ceiling() -> f32 {
    natural_ceiling() + if relief::any() { super::craters::RIM } else { 0.0 }
}

fn natural_ceiling() -> f32 {
    match ground_profile() {
        p if p == GroundProfile::Leo as u8 => 100.0,
        p if p == GroundProfile::City as u8 => city::CURB_H,
        p if p == GroundProfile::WallStreet as u8 => downtown::CURB_H,
        p if p == GroundProfile::BigCity as u8 => bigcity::CURB_H,
        p if p == GroundProfile::Town as u8 || p == GroundProfile::Proving as u8 || p == GroundProfile::Effects as u8 => 0.0,
        p if p == GroundProfile::Refinery as u8 => 16.0,
        p if p == GroundProfile::Carrier as u8 => carrier::DECK_H,
        p if p == GroundProfile::Jungle as u8 => jungle::MAX_HEIGHT,
        p if p == GroundProfile::Antarctica as u8 => antarctica::MAX_HEIGHT,
        p if p == GroundProfile::SnowTown as u8 => super::snowtown::MAX_HEIGHT,
        p if p == GroundProfile::Amoeba as u8 => super::amoeba::MAX_HEIGHT,
        p if p == GroundProfile::XenoPrime as u8 => xenoprime::MAX_HEIGHT,
        p if p == GroundProfile::Fortress as u8 => fortress::MAX_HEIGHT,
        p if p == GroundProfile::Lab as u8 => lab::MAX_HEIGHT,
        p if p == GroundProfile::Normandy as u8 => normandy::MAX_HEIGHT,
        p if p == GroundProfile::WaterLab as u8 => water_lab::MAX_HEIGHT,
        p if p == GroundProfile::Devonian as u8 => super::devonian::MAX_HEIGHT,
        p if p == GroundProfile::Airfield as u8 => 16.0,
        p if p == GroundProfile::Desert as u8 => desert::MAX_HEIGHT,
        p if p == GroundProfile::Planet as u8 => planet::MAX_HEIGHT,
        p if p == GroundProfile::HiveWorld as u8 => starship::ALTITUDE + 0.1,
        p if p == GroundProfile::Chimera as u8 => chimera::MAX_HEIGHT,
        p if p == GroundProfile::Custom as u8 => custom::ceiling().max(super::decks::top().unwrap_or(f32::MIN)),
        _ => ROLLING_MAX,
    }
}

/// Upper bound of `rolling_height`: `(0.48 + 0.26 + 0.22 + 0.42) * 0.78 + 0.55`, rounded up.
pub const ROLLING_MAX: f32 = 1.63;

/// Where a ray meets the ground: marches down from the highest ground, then bisects.
pub fn raycast_ground(ray: &Ray, range: f32) -> Option<Vec3> {
    let at = |t: f32| ray.origin + ray.dir * t;
    let above = |p: Vec3| p.y > terrain_height(p.x, p.z);
    let top = terrain_ceiling();
    let mut t = if ray.origin.y > top {
        if ray.dir.y >= -1e-4 {
            return None;
        }
        (top - ray.origin.y) / ray.dir.y
    } else {
        0.0
    };
    while t < range {
        let next = t + 0.8;
        if !above(at(next)) {
            let (mut lo, mut hi) = (t, next);
            for _ in 0..12 {
                let mid = (lo + hi) * 0.5;
                if above(at(mid)) { lo = mid } else { hi = mid }
            }
            return Some(at(hi));
        }
        t = next;
    }
    None
}

/// Ground height of the active map, with its craters and the holes of its ice.
#[inline]
pub fn terrain_height(x: f32, z: f32) -> f32 {
    super::decks::raise(relief::bend(natural_height(x, z), x, z), x, z)
}

/// Ground height as the map was made.
pub fn natural_height(x: f32, z: f32) -> f32 {
    match ground_profile() {
        p if p == GroundProfile::Leo as u8 => crate::game::leo::height(x,z),
        p if p == GroundProfile::City as u8 => city_height(x, z),
        p if p == GroundProfile::WallStreet as u8 => downtown::height(x, z),
        p if p == GroundProfile::BigCity as u8 => bigcity::height(x, z),
        p if p == GroundProfile::Town as u8 || p == GroundProfile::Proving as u8 || p == GroundProfile::Effects as u8 => 0.0,
        p if p == GroundProfile::Refinery as u8 => crater_height(x, z),
        p if p == GroundProfile::Carrier as u8 => carrier::height(x, z),
        p if p == GroundProfile::Jungle as u8 => jungle::height(x, z),
        p if p == GroundProfile::Antarctica as u8 => antarctica::height(x, z),
        p if p == GroundProfile::SnowTown as u8 => super::snowtown::height(x, z),
        p if p == GroundProfile::Amoeba as u8 => super::amoeba::height(x, z),
        p if p == GroundProfile::XenoPrime as u8 => xenoprime::height(x, z),
        p if p == GroundProfile::Fortress as u8 => fortress::height(x, z),
        p if p == GroundProfile::Lab as u8 => lab::height(x, z),
        p if p == GroundProfile::Normandy as u8 => normandy::height(x, z),
        p if p == GroundProfile::WaterLab as u8 => water_lab::height(x, z),
        p if p == GroundProfile::Devonian as u8 => super::devonian::height(x, z),
        p if p == GroundProfile::Airfield as u8 => crate::game::world::airfield::terrain_height(x, z),
        p if p == GroundProfile::Desert as u8 => desert::height(x, z),
        p if p == GroundProfile::Planet as u8 => planet::height(x, z),
        p if p == GroundProfile::HiveWorld as u8 => hive_world::floor(x, z),
        p if p == GroundProfile::Chimera as u8 => chimera::height(x, z),
        p if p == GroundProfile::Custom as u8 => custom::height(x, z),
        _ => rolling_height(x, z),
    }
}

/// Linear color of what an explosion throws up at a point, grayer than the ground because the light goes through it, or nothing where the ground is hard.
pub fn ground_soil(x: f32, z: f32) -> Option<[u8; 3]> {
    let on = ground_profile();
    let is = |p: GroundProfile| on == p as u8;
    if is(GroundProfile::Rolling) {
        Some([38, 31, 24])
    } else if is(GroundProfile::Jungle) {
        Some([27, 21, 16])
    } else if is(GroundProfile::Antarctica) {
        (antarctica::lake(x, z) > 1.3).then_some([150, 160, 172])
    } else if is(GroundProfile::Fortress) || is(GroundProfile::Normandy) {
        Some([66, 57, 44])
    } else if is(GroundProfile::Desert) {
        (!desert::on_road(x)).then_some([88, 62, 44])
    } else if is(GroundProfile::Effects) {
        super::effects_lab::soil(x, z)
    } else if is(GroundProfile::SnowTown) {
        super::snowtown::soil(x, z)
    } else if is(GroundProfile::Amoeba) {
        super::amoeba::soil(x, z)
    } else if is(GroundProfile::Planet) || is(GroundProfile::Chimera) {
        Some([40, 37, 35])
    } else {
        // Streets, decks and floors. The maps made in the editor mix both kinds
        None
    }
}

/// LV-2: level ground inside the rim of a crater. The far sets of the opening are level too.
fn crater_height(x: f32, z: f32) -> f32 {
    let r2 = x * x + z * z;
    if !(55.0 * 55.0..120.0 * 120.0).contains(&r2) {
        return 0.0;
    }
    let r = r2.sqrt();
    let t = ((r - 55.0) / 24.0).min(1.0);
    t * t * (9.0 + 5.0 * (x * 0.11).sin() * (z * 0.09).cos() + 2.0 * (x * 0.31 + z * 0.23).sin())
}

/// Deterministic, smooth low-amplitude battlefield terrain height function.
/// Nearly flat (`~0.0`) inside radius 16m around the origin so the central combat
/// area feels crisp and clean, with gentle rolling berms/hills (up to ~1.6m) further out.
fn rolling_height(x: f32, z: f32) -> f32 {
    let r2 = x * x + z * z;
    // The blend mask below is zero up to 15 m.
    if r2 <= 15.0 * 15.0 {
        return 0.0;
    }
    let r = r2.sqrt();
    // Smoothstep transition from flat central arena (<= 15m) into rolling berms
    let t = ((r - 15.0) / 18.0).clamp(0.0, 1.0);
    let mask = t * t * (3.0 - 2.0 * t);

    let h1 = (x * 0.048).sin() * (z * 0.044).cos();
    let h2 = ((x * 0.095 + 1.3).sin() + (z * 0.088 - 0.7).cos()) * 0.5;
    let h3 = (x * 0.031 - z * 0.037 + 0.5).sin();

    // Gentle outer tactical bowl/ridge
    let edge_t = ((r - 36.0) / 34.0).clamp(0.0, 1.0);
    let bowl = edge_t * edge_t * 0.55;

    let raw = (h1 * 0.48 + h2 * 0.26 + h3 * 0.22 + 0.42) * 0.78 + bowl;
    raw * mask
}

/// Distance to the two crossing dirt roads of the Earth map (meters from each centerline).
pub fn road_distance(x: f32, z: f32) -> (f32, f32) {
    ((z + (x * 0.06).sin() * 2.5).abs(), (x - (z * 0.05).sin() * 3.0).abs())
}

/// 0..1 grass coverage: shared by the terrain painter and the grass scatter in `world.rs`.
pub fn grass_cover(x: f32, z: f32) -> f32 {
    let (a, b) = road_distance(x, z);
    let road = smooth(2.6, 5.4, a.min(b * 1.2));
    let patch = smooth(0.38, 0.60, fbm3(Vec3::new(x * 0.085, 3.0, z * 0.085), 4));
    let worn = smooth(5.0, 19.0, (x * x + z * z).sqrt());
    road * patch * worn
}

/// Terrain side in meters.
pub const TERRAIN_SIZE: f32 = 140.0;

/// 0: temperate battlefield: meadow, leaf litter, rutted dirt roads, scorched craters.
pub fn earth() -> MeshData {
    let meadow = srgb(0.36, 0.39, 0.23);
    let dry = srgb(0.51, 0.47, 0.31);
    let litter = srgb(0.36, 0.30, 0.22);
    let dirt = srgb(0.50, 0.42, 0.32);
    let mud = srgb(0.31, 0.25, 0.19);
    let ash = srgb(0.16, 0.15, 0.14);
    grid(TERRAIN_SIZE, MAT_TERRAIN, rolling_height, |x, y, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let (a, b) = road_distance(x, z);
        let n1 = fbm3(p * 0.16 + Vec3::splat(5.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let r = (x * x + z * z).sqrt();

        let bare = lerp_rgb(dirt, dry, smooth(0.35, 0.65, n1));
        let mut c = lerp_rgb(bare, lerp_rgb(meadow, dry, smooth(0.42, 0.70, n1) * 0.7), grass_cover(x, z));
        c = lerp_rgb(c, litter, smooth(41.0, 49.0, r + (n2 - 0.5) * 8.0) * 0.85);
        // Roads: compacted dirt with wet wheel ruts and a grassy crown
        let edge = (n2 - 0.5) * 1.6;
        let road = smooth(3.6, 2.2, a + edge).max(smooth(3.1, 1.9, b + edge));
        c = lerp_rgb(c, dirt, road * 0.9);
        let rut = |d: f32| smooth(0.55, 0.15, (d - 1.15).abs());
        c = lerp_rgb(c, mud, (rut(a) * smooth(5.0, 3.0, a)).max(rut(b) * smooth(5.0, 3.0, b)) * (0.45 + n2 * 0.6));
        c = lerp_rgb(c, mud, smooth(0.02, -0.12, y) * 0.5);
        // Shell craters: scorched center, pale ejecta ring
        for (cx, cz, cr) in [(11.5f32, -4.5f32, 2.0f32), (-12.0, 4.0, 1.7), (3.0, 15.0, 2.3), (-7.5, -14.5, 1.9), (22.0, 12.0, 2.6), (-24.0, -14.0, 2.4)] {
            let d = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt() / cr + (n2 - 0.5) * 0.7;
            c = lerp_rgb(c, dry, smooth(1.9, 1.2, d) * 0.35);
            c = lerp_rgb(c, ash, smooth(1.15, 0.45, d) * 0.85);
        }
        mul_rgb(c, 0.80 + 0.40 * n2)
    })
}

/// 18: LV-426: fractured basalt, ash drifts, resin creep spreading from the hive ring.
pub fn alien() -> MeshData {
    let basalt = srgb(0.37, 0.38, 0.40);
    let ash = srgb(0.55, 0.53, 0.49);
    let wet = srgb(0.20, 0.22, 0.24);
    let creep = srgb(0.21, 0.27, 0.26);
    grid(TERRAIN_SIZE, MAT_ROCK, rolling_height, |x, y, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.11 + Vec3::splat(9.0), 4);
        let n2 = fbm3(p * 0.6, 3);
        let r = (x * x + z * z).sqrt();
        let mut c = lerp_rgb(basalt, ash, smooth(0.50, 0.70, n1));
        c = lerp_rgb(c, wet, smooth(0.46, 0.32, n1) * 0.85);
        // Branching creep: domain-warped ridges that thicken toward the hive wall
        let w = p + Vec3::new(fbm3(p * 0.25, 3), 0.0, fbm3(p * 0.25 + Vec3::splat(40.0), 3)) * 7.0;
        let ridge = 1.0 - (fbm3(w * 0.16, 3) - 0.5).abs() * 9.0;
        c = lerp_rgb(c, creep, (ridge.clamp(0.0, 1.0) * smooth(12.0, 36.0, r)).max(smooth(38.0, 50.0, r + (n2 - 0.5) * 10.0)) * 0.9);
        // Landing pad scorch below the dropship thrusters
        let pad = ((x.abs() - 5.1).powi(2) + (z + 17.0).powi(2)).sqrt();
        c = lerp_rgb(c, srgb(0.13, 0.12, 0.12), smooth(3.6, 0.8, pad + (n2 - 0.5) * 2.0) * 0.85);
        mul_rgb(c, (0.78 + 0.44 * n2) * (1.0 + y * 0.04))
    })
}

/// BLACKSTORM: churned grey plain, burnt patches and tracks frozen in the mud.
pub fn waste() -> MeshData {
    let dust = srgb(0.40, 0.375, 0.34);
    let clay = srgb(0.48, 0.44, 0.39);
    let mud = srgb(0.27, 0.245, 0.22);
    let burnt = srgb(0.13, 0.125, 0.12);
    grid(TERRAIN_SIZE, MAT_TERRAIN, rolling_height, |x, y, z, _| {
        let p = Vec3::new(x, 0.0, z);
        let (a, b) = road_distance(x, z);
        let n1 = fbm3(p * 0.13 + Vec3::splat(21.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let mut c = lerp_rgb(dust, clay, smooth(0.40, 0.65, n1));
        c = lerp_rgb(c, burnt, smooth(0.50, 0.34, n1) * 0.8);
        let edge = (n2 - 0.5) * 1.6;
        c = lerp_rgb(c, mud, smooth(3.6, 2.0, a + edge).max(smooth(3.1, 1.8, b + edge)) * 0.7);
        c = lerp_rgb(c, mud, smooth(0.02, -0.12, y) * 0.5);
        mul_rgb(c, 0.78 + 0.44 * n2)
    })
}

/// LV-2: ochre dust packed by traffic, oil stains, paved lanes from the pad to the warehouse.
pub fn refinery() -> MeshData {
    let dust = srgb(0.50, 0.41, 0.32);
    let sand = srgb(0.58, 0.48, 0.37);
    let rock = srgb(0.30, 0.25, 0.22);
    let paved = srgb(0.33, 0.33, 0.32);
    let oil = srgb(0.12, 0.11, 0.10);
    grid(TERRAIN_SIZE, MAT_TERRAIN, crater_height, |x, y, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.11 + Vec3::splat(33.0), 4);
        let n2 = fbm3(p * 0.7, 3);
        let mut c = lerp_rgb(dust, sand, smooth(0.38, 0.64, n1));
        let lane = (x.abs() - 5.0).max(z - 8.0).min((z + 12.0).abs() - 4.0) + (n2 - 0.5) * 1.8;
        c = lerp_rgb(c, paved, smooth(1.2, -0.6, lane) * 0.9);
        c = lerp_rgb(c, oil, smooth(0.62, 0.72, fbm3(p * 0.23 + Vec3::splat(9.0), 3)) * 0.7);
        c = lerp_rgb(c, rock, smooth(0.6, 5.0, y).max(smooth(0.94, 0.80, n.y)));
        mul_rgb(c, 0.78 + 0.44 * n2)
    })
}

/// AIRFIELD RANGE: 2.6 x 2.6 km combined-arms airfield, runway, helipads, proving course, harbor and sea basin.
pub fn airfield() -> MeshData {
    use crate::game::world::airfield::{self, AirfieldZone};
    let grass = srgb(0.28, 0.37, 0.21);
    let dirt = srgb(0.45, 0.37, 0.27);
    let asphalt = srgb(0.16, 0.17, 0.18);
    let stripe = srgb(0.86, 0.86, 0.82);
    let concrete = srgb(0.44, 0.45, 0.44);
    let pad = srgb(0.36, 0.38, 0.37);
    let sand = srgb(0.64, 0.56, 0.42);
    let seabed = srgb(0.14, 0.20, 0.24);

    let half = airfield::HALF_EXTENT;
    let steps: usize = 130;
    let span = half * 2.0;
    let step = span / steps as f32;
    let row = steps + 1;
    let mut verts = Vec::with_capacity(row * row);
    for iz in 0..row {
        let z = -half + iz as f32 * step;
        for ix in 0..row {
            let x = -half + ix as f32 * step;
            let y = airfield::terrain_height(x, z);
            let zone = airfield::zone_at(x, z);
            let p = Vec3::new(x, 0.0, z);
            let n = fbm3(p * 0.015 + Vec3::splat(7.0), 3);
            let mut c = match zone {
                AirfieldZone::Runway => {
                    let dz = (z - airfield::RUNWAY_CENTER.y).abs();
                    let dash = ((x + 500.0) * 0.06).sin() > 0.0;
                    if (dz < 1.8 && dash) || dz > airfield::RUNWAY_WIDTH * 0.5 - 2.2 {
                        stripe
                    } else {
                        asphalt
                    }
                }
                AirfieldZone::HangarApron | AirfieldZone::LaunchPad => concrete,
                AirfieldZone::HelipadYard => pad,
                AirfieldZone::ProvingCourse => lerp_rgb(grass, dirt, smooth(0.38, 0.66, n)),
                AirfieldZone::TargetRange => lerp_rgb(dirt, grass, 0.45),
                AirfieldZone::NavalHarbor | AirfieldZone::OpenSea => {
                    if y > -1.0 { sand } else { seabed }
                }
                AirfieldZone::Perimeter => {
                    if y < 1.5 { sand } else { lerp_rgb(grass, dirt, smooth(0.45, 0.72, n) * 0.55) }
                }
            };
            c = mul_rgb(c, 0.90 + 0.20 * n);
            let hx = airfield::terrain_height(x + 2.0, z) - airfield::terrain_height(x - 2.0, z);
            let hz = airfield::terrain_height(x, z + 2.0) - airfield::terrain_height(x, z - 2.0);
            let norm = Vec3::new(-hx, 4.0, -hz).normalize();
            verts.push(Vertex::pack_full([x, y, z], norm.to_array(), c, 0, MAT_TERRAIN));
        }
    }
    let mut indices = Vec::with_capacity(steps * steps * 6);
    for iz in 0..steps {
        for ix in 0..steps {
            let a = (iz * row + ix) as u16;
            let b0 = a + 1;
            let c0 = ((iz + 1) * row + ix) as u16;
            let d = c0 + 1;
            indices.extend_from_slice(&[a, c0, b0, b0, c0, d]);
        }
    }
    MeshData { vertices: verts, indices }
}
