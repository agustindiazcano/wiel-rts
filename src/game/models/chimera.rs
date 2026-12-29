//! CHIMERA: ground of the infected planet, and its lake.

use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

pub mod flesh;


/// Side of the ground, in meters.
pub const SIZE: f32 = 240.0;
/// Upper bound of `height`.
pub const MAX_HEIGHT: f32 = 16.0;

/// Pads of the dropship of the marines and of the big ship of the colonists.
pub const DROPSHIP: Vec2 = Vec2::new(-27.0, -66.0);
pub const LANDER: Vec2 = Vec2::new(14.0, -70.0);
/// Middle of the colony and of the excavation.
pub const CAMP: Vec2 = Vec2::new(0.0, -14.0);
pub const DIG: Vec2 = Vec2::new(-4.0, 56.0);
/// Where the organism sits, at the bottom of the excavation.
pub const HEART: Vec2 = Vec2::new(-4.0, 65.0);
/// Middle of the lake and its mean radius.
pub const LAKE: Vec2 = Vec2::new(58.0, 14.0);
const LAKE_RADIUS: f32 = 26.0;
/// Bed of the lake at its edge, where a person can still stand, and in the middle.
const SHALLOW: f32 = -0.30;
const DEPTH: f32 = 3.1;

/// Distance to the edge that people on foot do not cross: negative over deep water.
pub fn lake(p: Vec2) -> f32 {
    let v = p - LAKE;
    v.length() - edge(v.y.atan2(v.x))
}

/// Radius of the lake at an angle around its middle.
fn edge(a: f32) -> f32 {
    LAKE_RADIUS + 2.4 * (a * 3.0 + 0.6).sin() + 1.3 * (a * 5.0).sin()
}

/// Closest place to `p` for somebody on foot, `margin` meters away from the deep water.
pub fn footing(p: Vec2, margin: f32) -> Vec2 {
    if lake(p) >= margin {
        return p;
    }
    let v = (p - LAKE).normalize_or(Vec2::NEG_X);
    LAKE + v * (edge(v.y.atan2(v.x)) + margin)
}

pub fn height(x: f32, z: f32) -> f32 {
    let p = Vec2::new(x, z);
    // Level where the ships land and people live
    let wild = smooth(38.0, 58.0, x.abs()).max(smooth(6.0, 26.0, z));
    let hills = 1.5 + 0.9 * (x * 0.060 + 0.8).sin() * (z * 0.055).cos() + 0.5 * (x * 0.12 - z * 0.09).sin();
    // Crags out of reach, all around
    let rim = smooth(92.0, 116.0, x.abs().max(z.abs())) * (9.0 + 2.6 * (x * 0.16).sin() * (z * 0.14).cos());
    let mut land = 0.32 + hills * wild + rim;
    // The excavation: a pit with a level floor and what was dug out around it
    let r = p.distance(DIG + Vec2::Y * 6.0);
    land += 1.6 * smooth(21.0, 28.0, r) * smooth(39.0, 30.0, r) * wild;
    land = 0.32 + (land - 0.32) * smooth(15.0, 27.0, r);
    let d = lake(p);
    if d <= 0.0 { SHALLOW - DEPTH * smooth(0.0, -13.0, d) } else { SHALLOW + (land - SHALLOW) * smooth(0.0, 9.0, d) }
}

pub fn terrain() -> MeshData {
    let (dust, clay) = (srgb(0.40, 0.35, 0.40), srgb(0.50, 0.40, 0.40));
    let (rock, wet) = (srgb(0.24, 0.22, 0.27), srgb(0.17, 0.17, 0.17));
    let (lichen, flesh) = (srgb(0.25, 0.40, 0.37), srgb(0.38, 0.15, 0.17));
    let scorched = srgb(0.13, 0.12, 0.13);
    grid(SIZE, MAT_TERRAIN, height, |x, y, z, n| {
        let q = Vec3::new(x, 0.0, z);
        let p = Vec2::new(x, z);
        let (n1, n2) = (fbm3(q * 0.12 + Vec3::splat(27.0), 4), fbm3(q * 0.7, 3));
        let mut c = lerp_rgb(dust, clay, smooth(0.38, 0.64, n1));
        c = lerp_rgb(c, lichen, smooth(0.52, 0.68, fbm3(q * 0.09 + Vec3::splat(61.0), 4)) * 0.75);
        // Veins that come from the pit and thin out with the distance
        let w = q + Vec3::new(fbm3(q * 0.25, 3), 0.0, fbm3(q * 0.25 + Vec3::splat(40.0), 3)) * 7.0;
        let vein = (1.0 - (fbm3(w * 0.15, 3) - 0.5).abs() * 10.0).clamp(0.0, 1.0);
        c = lerp_rgb(c, flesh, vein * smooth(62.0, 14.0, p.distance(HEART)) * 0.85);
        c = lerp_rgb(c, wet, smooth(9.0, 3.0, lake(p) + (n2 - 0.5) * 3.0) * 0.8);
        c = lerp_rgb(c, rock, smooth(3.5, 7.0, y).max(smooth(0.93, 0.80, n.y)));
        for (pad, reach) in [(DROPSHIP, 8.0), (LANDER, 19.0)] {
            c = lerp_rgb(c, scorched, smooth(reach, reach * 0.4, p.distance(pad) + (n2 - 0.5) * 5.0) * 0.6);
        }
        mul_rgb(c, 0.76 + 0.46 * n2)
    })
}

/// Surface of the lake, at height 0. The shore hides its edge.
pub fn water() -> MeshData {
    const SIDES: usize = 48;
    const RINGS: usize = 6;
    let mut b = MeshBuilder::new(MAT_WATER);
    let (deep, shore) = (srgb(0.07, 0.17, 0.17), srgb(0.20, 0.27, 0.22));
    let at = |ring: usize, k: usize| {
        let a = k as f32 / SIDES as f32 * TAU;
        let r = (edge(a) + 6.0) * ring as f32 / RINGS as f32;
        v3(LAKE.x + a.cos() * r, 0.0, LAKE.y + a.sin() * r)
    };
    for ring in 0..RINGS {
        let c = lerp_rgb(deep, shore, smooth(0.5, 1.0, ring as f32 / (RINGS - 1) as f32));
        for k in 0..SIDES {
            b.quad([at(ring, k), at(ring, k + 1), at(ring + 1, k + 1), at(ring + 1, k)], c, Vec3::Y);
        }
    }
    b.finish_raw()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lake_is_deep_the_sites_are_level_and_nobody_stands_on_the_water() {
        assert!(height(LAKE.x, LAKE.y) < -3.0);
        for site in [DROPSHIP, LANDER, CAMP, DIG, HEART] {
            for k in 0..12 {
                let p = site + Vec2::from_angle(k as f32 * 0.5236) * 7.0;
                assert!((height(p.x, p.y) - 0.32).abs() < 0.05, "{p} is at {}", height(p.x, p.y));
            }
        }
        for k in 0..4000 {
            let p = Vec2::new((k % 63) as f32 - 31.0, (k / 63) as f32 - 31.0) * 3.0;
            let h = height(p.x, p.y);
            assert!(h < MAX_HEIGHT, "{h} at {p}");
            // Dry land stays over the surface everywhere else
            assert!(lake(p) < 8.0 || h > 0.2, "{h} at {p}");
            let on = footing(p, 0.3);
            assert!(lake(on) > 0.29 && height(on.x, on.y) > SHALLOW - 0.01, "{p} -> {on}");
        }
    }
}
