//! REDLINE RIDGE: highland valley with rolling hills, a shallow fordable creek,
//! leveled hilltop pads for enterable garrison buildings, and a bio-stained alien hive ridge.

use glam::Vec3;

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

/// Side of the ground mesh, in meters.
pub const SIZE: f32 = 210.0;
/// Upper bound of `height`.
pub const MAX_HEIGHT: f32 = 6.2;
/// Surface of the shallow creek (wadeable by infantry and vehicles).
pub const WATER_LEVEL: f32 = -0.05;
const RIVER_BED: f32 = -0.26;

/// Centers of the three enterable hilltop buildings: (x, z, flat radius, target plateau height).
pub const PADS: [(f32, f32, f32, f32); 3] = [
    (-24.0, -14.0, 10.5, 2.8), // West Hill Garrison HQ (2-storey Flats)
    (-38.0, -2.0, 8.5, 2.4),   // West Flank Guardhouse
    (4.0, -18.0, 7.0, 3.6),    // Central Overlook Cabin
];

/// Centers of the three destructible Alien Hive clusters on the eastern/northern ridge.
pub const HIVES: [(f32, f32); 3] = [
    (24.0, -14.0),
    (38.0, -28.0),
    (18.0, -40.0),
];

/// Distance to the winding east-west creek centerline.
pub fn river_dist(x: f32, z: f32) -> f32 {
    let cz = 12.0 + 7.5 * (x * 0.048).sin() + 2.2 * (x * 0.11).cos();
    (z - cz).abs()
}

/// Smooth Gaussian hill bump.
#[inline]
fn hill(x: f32, z: f32, cx: f32, cz: f32, rx: f32, rz: f32, h: f32) -> f32 {
    let dx = (x - cx) / rx;
    let dz = (z - cz) / rz;
    let d2 = dx * dx + dz * dz;
    if d2 > 9.0 {
        return 0.0;
    }
    h * (-d2).exp()
}

/// Ground height of REDLINE RIDGE (shared between terrain mesh and gameplay).
pub fn height(x: f32, z: f32) -> f32 {
    // Base highland undulation
    let base = 0.65
        + 0.35 * (x * 0.042 + 0.5).sin() * (z * 0.038).cos()
        + 0.18 * (x * 0.095 - z * 0.075).sin();

    // Distinct tactical hills: South LZ, West Garrison Hill, Central Overlook, NE Alien Ridge
    let south_lz = hill(x, z, -2.0, 44.0, 22.0, 14.0, 1.35);
    let west_hill = hill(x, z, -28.0, -10.0, 22.0, 18.0, 2.35);
    let mid_hill = hill(x, z, 4.0, -18.0, 14.0, 12.0, 2.95);
    let hive_ridge = hill(x, z, 28.0, -30.0, 24.0, 20.0, 3.85);
    let north_rim = hill(x, z, -6.0, -54.0, 34.0, 14.0, 2.60);
    let outer_rim = smooth(68.0, 96.0, (x * x + z * z).sqrt()) * 1.4;

    let mut land = base + south_lz + west_hill + mid_hill + hive_ridge + north_rim + outer_rim;

    // Shallow bio-basin dipped slightly around the central eastern hive
    land -= hill(x, z, 28.0, -24.0, 8.0, 8.0, 0.75);

    // Smoothly level hilltop pads under the enterable buildings so foundations sit flush
    for &(px, pz, rad, target_h) in &PADS {
        let d = ((x - px).powi(2) + (z - pz).powi(2)).sqrt();
        let blend = 1.0 - smooth(rad, rad + 6.5, d);
        land += (target_h - land) * blend;
    }

    // Carve the winding creek channel; keep a shallower pebble ford near x = 0
    let rd = river_dist(x, z);
    let ford = 1.0 - smooth(3.8, 8.5, (x + 1.5).abs());
    let bed = RIVER_BED + ford * 0.19;
    let bank = smooth(3.6, 9.8, rd);
    bed + (land - bed) * bank
}

/// Linear soil color for explosions on REDLINE RIDGE.
pub fn soil(x: f32, z: f32) -> Option<[u8; 3]> {
    for &(hx, hz) in &HIVES {
        if (x - hx).powi(2) + (z - hz).powi(2) < 13.0 * 13.0 {
            return Some([34, 38, 30]);
        }
    }
    if river_dist(x, z) < 6.0 {
        Some([42, 36, 28])
    } else {
        Some([46, 38, 28])
    }
}

/// Painted highland ground mesh with grassy hills, rocky slopes, muddy creek banks, and alien hive creep.
pub fn terrain() -> MeshData {
    let grass = srgb(0.26, 0.34, 0.16);
    let dry_grass = srgb(0.36, 0.35, 0.19);
    let rock = srgb(0.34, 0.33, 0.30);
    let dirt = srgb(0.37, 0.29, 0.20);
    let mud = srgb(0.22, 0.18, 0.13);
    let creep = srgb(0.14, 0.20, 0.13);

    grid(SIZE, MAT_TERRAIN, height, |x, _, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let n1 = fbm3(p * 0.11 + Vec3::splat(7.0), 4);
        let n2 = fbm3(p * 0.62, 3);
        let mut c = lerp_rgb(grass, dry_grass, smooth(0.40, 0.66, n1));

        // Rocky slopes on hillsides
        c = lerp_rgb(c, rock, smooth(0.95, 0.82, n.y) * 0.85);

        // Dirt road from South LZ across the ford up to the West Garrison Hill
        let ford_road = smooth(6.5, 2.5, (x + 1.5).abs()) * smooth(48.0, 26.0, (z - 22.0).abs());
        c = lerp_rgb(c, dirt, ford_road * 0.72);

        // Muddy creek bed & banks
        let rd = river_dist(x, z);
        c = lerp_rgb(c, mud, smooth(8.5, 4.2, rd + (n2 - 0.5) * 2.5));

        // Dark organic bio-creep around the 3 alien hives
        let mut hive_d = f32::MAX;
        for &(hx, hz) in &HIVES {
            hive_d = hive_d.min(((x - hx).powi(2) + (z - hz).powi(2)).sqrt());
        }
        let creep_mask = smooth(15.5, 5.0, hive_d + (n1 - 0.5) * 4.5);
        c = lerp_rgb(c, creep, creep_mask * 0.88);

        mul_rgb(c, 0.78 + 0.44 * n2)
    })
}

/// Shimmering water ribbon following the winding east-west creek.
pub fn water() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WATER);
    const N: usize = 52;
    let at = |i: usize, s: f32| {
        let x = -SIZE * 0.5 + i as f32 * SIZE / N as f32;
        let cz = 12.0 + 7.5 * (x * 0.048).sin() + 2.2 * (x * 0.11).cos();
        v3(x, WATER_LEVEL, cz + s * 9.5)
    };
    for i in 0..N {
        b.quad([at(i, -1.0), at(i, 1.0), at(i + 1, 1.0), at(i + 1, -1.0)], srgb(0.16, 0.30, 0.32), Vec3::Y);
    }
    b.finish_raw()
}
