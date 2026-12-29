//! CHIMERA OUTBREAK (playable organism): valley terrain with a deep clear lake, a rustic barn,
//! water surface, and the underground nest cavern at `Y = -16 m`.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec2, Vec3};

use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

/// Side of the terrain mesh in meters.
pub const SIZE: f32 = 240.0;
/// Outer hills begin past the town and lake.
const RIM: f32 = 82.0;
pub const MAX_HEIGHT: f32 = 13.0;

/// Center and mean radius of the lake where the meteorite falls.
pub const LAKE: Vec2 = Vec2::new(-46.0, -44.0);
pub const LAKE_RADIUS: f32 = 24.0;
/// Impact crater inside the lake.
pub const IMPACT: Vec2 = Vec2::new(-48.0, -46.0);
/// Lake bed depth in the middle.
pub const LAKE_DEPTH: f32 = 3.4;

/// Barn beside the lake and town street grid.
pub const BARN: Vec2 = Vec2::new(-22.0, -14.0);
pub const MAIN_X: f32 = 16.0;
pub const CROSS_Z: f32 = 22.0;

/// Underground nest chamber center and floor height (well below lake bed and terrain).
pub const NEST_POS: Vec3 = Vec3::new(-28.0, -16.0, -28.0);
pub const NEST_RADIUS: f32 = 13.5;

/// Normalized lake radius: `0.0` at center, `1.0` at shoreline, `> 1.0` on dry land.
pub fn lake_dist(x: f32, z: f32) -> f32 {
    let d = Vec2::new(x, z) - LAKE;
    let a = d.y.atan2(d.x);
    let wobble = 1.0 + 0.08 * (a * 2.0 + 0.5).sin() + 0.05 * (a * 3.0 - 0.9).sin() + 0.03 * (a * 5.0).cos();
    d.length() / (LAKE_RADIUS * wobble)
}

/// Signed distance to the town roads (negative on asphalt/dirt road).
pub fn road_gap(x: f32, z: f32) -> f32 {
    let main = (x - MAIN_X).abs() - 4.6;
    let cross = if x > -28.0 && x < 72.0 { (z - CROSS_Z).abs() - 4.0 } else { 99.0 };
    // Dirt lane from the barn up to the main road
    let lane = if x > -26.0 && x < MAIN_X + 2.0 {
        let t = ((x + 22.0) / (MAIN_X + 22.0)).clamp(0.0, 1.0);
        let zc = -14.0 + t * 18.0;
        (z - zc).abs() - 2.3
    } else {
        99.0
    };
    main.min(cross).min(lane)
}

/// Terrain surface height. Flat (`0.0`) across the farm and town so enterable buildings sit level,
/// dipping smoothly into the lake basin and rising into wooded hills beyond `RIM`.
pub fn height(x: f32, z: f32) -> f32 {
    let l = lake_dist(x, z);
    if l < 1.08 {
        let basin = -LAKE_DEPTH * smooth(1.06, 0.42, l);
        let crater = -0.75 * smooth(5.5, 1.2, Vec2::new(x, z).distance(IMPACT));
        let rim = 0.25 * smooth(8.5, 5.2, Vec2::new(x, z).distance(IMPACT)) * smooth(3.0, 5.0, Vec2::new(x, z).distance(IMPACT));
        return (basin + crater + rim).min(0.0);
    }
    let r = x.abs().max(z.abs());
    if r <= RIM {
        return 0.0;
    }
    let hill = 8.5 + 3.0 * (x * 0.055).sin() * (z * 0.050).cos() + 1.2 * (x * 0.11 - z * 0.08).sin();
    let pass = 0.12 + 0.88 * smooth(2.0, 15.0, (x - MAIN_X).abs());
    hill * smooth(RIM, 114.0, r) * pass
}

/// Ground soil tint for explosions.
pub fn soil(x: f32, z: f32) -> Option<[u8; 3]> {
    (lake_dist(x, z) > 1.02 && road_gap(x, z) > 0.4).then_some([62, 54, 42])
}

/// Valley ground mesh: meadow, pine needles, muddy shore, lakebed, dirt lane and town asphalt.
pub fn terrain() -> MeshData {
    let meadow = srgb(0.22, 0.31, 0.18);
    let forest = srgb(0.15, 0.22, 0.13);
    let dirt = srgb(0.36, 0.30, 0.22);
    let mud = srgb(0.20, 0.18, 0.14);
    let deep = srgb(0.05, 0.14, 0.16);
    let road = srgb(0.18, 0.19, 0.20);
    let scorched = srgb(0.12, 0.10, 0.11);

    let mut mesh = grid(SIZE, MAT_TERRAIN, height, |x, _y, z, n| {
        let p = Vec3::new(x, 0.0, z);
        let (n1, n2) = (fbm3(p * 0.08 + Vec3::splat(13.0), 4), fbm3(p * 0.55, 3));
        let mut c = lerp_rgb(meadow, forest, smooth(0.35, 0.72, n1));

        // Town streets and farm lane
        let rg = road_gap(x, z) + (n2 - 0.5) * 0.8;
        let is_asphalt = (x - MAIN_X).abs() < 5.5 || ((z - CROSS_Z).abs() < 4.8 && x > -24.0);
        let surface = if is_asphalt { road } else { dirt };
        c = lerp_rgb(c, surface, smooth(0.6, -0.6, rg) * 0.92);

        // Lake shore and underwater bed
        let l = lake_dist(x, z);
        if l < 1.25 {
            c = lerp_rgb(c, mud, smooth(1.25, 0.98, l) * 0.75);
            c = lerp_rgb(c, deep, smooth(0.98, 0.48, l));
        }
        // Scorched meteorite impact basin under the lake
        let cr = Vec2::new(x, z).distance(IMPACT);
        if cr < 9.0 {
            c = lerp_rgb(c, scorched, smooth(8.5, 2.5, cr) * 0.85);
        }
        // Steep outer hills show dark rock
        c = lerp_rgb(c, srgb(0.24, 0.25, 0.24), smooth(0.92, 0.78, n.y));
        mul_rgb(c, 0.82 + 0.34 * n2)
    });
    for v in &mut mesh.vertices {
        let (x, z) = (v.position[0], v.position[2]);
        if road_gap(x, z) < -0.2 && ((x - MAIN_X).abs() < 5.2 || (z - CROSS_Z).abs() < 4.4) {
            v.color[3] = MAT_CONCRETE;
        }
    }
    mesh
}

/// Clear water surface of the lake at `Y = 0.0`.
pub fn water() -> MeshData {
    const SIDES: usize = 56;
    const RINGS: usize = 6;
    let mut b = MeshBuilder::new(MAT_WATER);
    let deep = srgb(0.05, 0.18, 0.21);
    let shore = srgb(0.14, 0.26, 0.24);
    let at = |ring: usize, k: usize| {
        let a = k as f32 / SIDES as f32 * TAU;
        let wobble = 1.0 + 0.08 * (a * 2.0 + 0.5).sin() + 0.05 * (a * 3.0 - 0.9).sin() + 0.03 * (a * 5.0).cos();
        let r = ((LAKE_RADIUS * wobble + 3.0) * ring as f32 / RINGS as f32).max(0.05);
        v3(LAKE.x + a.cos() * r, 0.0, LAKE.y + a.sin() * r)
    };
    for ring in 0..RINGS {
        let c = lerp_rgb(deep, shore, smooth(0.45, 1.0, ring as f32 / (RINGS - 1) as f32));
        for k in 0..SIDES {
            b.quad([at(ring, k), at(ring, k + 1), at(ring + 1, k + 1), at(ring + 1, k)], c, Vec3::Y);
        }
    }
    b.finish_raw()
}

/// Weathered wooden barn near the lake: wide open double doorway on `-Z` so creatures and farmers
/// can walk right inside, with stalls and rafters visible from above or inside.
pub fn barn() -> MeshData {
    let mut b = MeshBuilder::new(MAT_WOOD);
    let red = srgb(0.42, 0.13, 0.10);
    let trim = srgb(0.76, 0.72, 0.64);
    let roof = srgb(0.22, 0.23, 0.24);
    let timber = srgb(0.28, 0.20, 0.13);
    let floor = srgb(0.32, 0.25, 0.17);
    let hay = srgb(0.68, 0.56, 0.24);

    let (hw, hd, wh) = (5.4, 4.4, 3.8);
    // Floor slab
    b.bx(v3(0.0, 0.06, 0.0), v3(hw * 2.0, 0.12, hd * 2.0), floor);
    // Side walls (+X, -X) and back wall (+Z)
    b.bx(v3(-hw + 0.16, wh * 0.5, 0.0), v3(0.32, wh, hd * 2.0), red);
    b.bx(v3(hw - 0.16, wh * 0.5, 0.0), v3(0.32, wh, hd * 2.0), red);
    b.bx(v3(0.0, wh * 0.5, hd - 0.16), v3(hw * 2.0, wh, 0.32), red);
    // Front wall (-Z) split around a wide 3.8 m doorway
    b.bx(v3(-3.65, wh * 0.5, -hd + 0.16), v3(3.5, wh, 0.32), red);
    b.bx(v3(3.65, wh * 0.5, -hd + 0.16), v3(3.5, wh, 0.32), red);
    b.bx(v3(0.0, wh - 0.45, -hd + 0.16), v3(3.8, 0.9, 0.34), red);
    // White door frame & open barn doors swung outward
    b.bx(v3(-1.95, 1.5, -hd + 0.02), v3(0.18, 3.0, 0.18), trim);
    b.bx(v3(1.95, 1.5, -hd + 0.02), v3(0.18, 3.0, 0.18), trim);
    b.bx(v3(0.0, 2.95, -hd + 0.02), v3(4.1, 0.20, 0.18), trim);
    b.bx_rot(v3(-2.75, 1.45, -hd - 0.75), v3(1.85, 2.8, 0.14), Quat::from_rotation_y(0.65), red);
    b.bx_rot(v3(2.75, 1.45, -hd - 0.75), v3(1.85, 2.8, 0.14), Quat::from_rotation_y(-0.65), red);
    // Corner trim posts
    for sx in [-1.0, 1.0] {
        for sz in [-1.0, 1.0] {
            b.bx(v3(sx * (hw - 0.06), wh * 0.5, sz * (hd - 0.06)), v3(0.22, wh + 0.1, 0.22), trim);
        }
    }
    // Interior stalls & hay bales
    for sx in [-1.0, 1.0] {
        b.bx(v3(sx * 3.4, 0.85, 0.8), v3(3.4, 1.5, 0.16), timber);
        b.bx(v3(sx * 3.4, 0.85, -1.6), v3(3.4, 1.5, 0.16), timber);
    }
    b.mat(MAT_PLAIN);
    for (x, y, z) in [(3.6, 0.45, 2.6), (3.9, 0.45, 1.4), (3.7, 1.15, 2.1), (-3.7, 0.45, 2.8)] {
        b.bx(v3(x, y, z), v3(1.15, 0.72, 0.78), hay);
    }
    // Pitched metal/shingle roof slabs (pitched 32 deg)
    b.mat(MAT_ROCK);
    let slope_len = hw / 0.84 + 0.65;
    b.bx_rot(v3(-hw * 0.52, wh + 1.55, 0.0), v3(slope_len, 0.24, hd * 2.0 + 0.9), Quat::from_rotation_z(0.54), roof);
    b.bx_rot(v3(hw * 0.52, wh + 1.55, 0.0), v3(slope_len, 0.24, hd * 2.0 + 0.9), Quat::from_rotation_z(-0.54), roof);
    // Gable end triangles (approximated with stepped planks)
    b.mat(MAT_WOOD);
    for k in 0..4 {
        let w = (hw * 2.0) * (1.0 - (k as f32 + 0.5) / 4.2);
        let y = wh + 0.40 + k as f32 * 0.72;
        b.bx(v3(0.0, y, -hd + 0.18), v3(w, 0.74, 0.28), red);
        b.bx(v3(0.0, y, hd - 0.18), v3(w, 0.74, 0.28), red);
    }
    b.finish()
}

/// Underground Nest Cavern placed at `NEST_POS` (`Y = -16 m`).
/// Built as a ribbed open-top organic bowl so cameras looking down from RTS or 3rd-person never
/// clip through a roof, with 8 organic wall alcoves where kidnapped humans are glued in resin.
pub fn cavern() -> MeshData {
    let mut b = MeshBuilder::new(MAT_TERRAIN);
    let floor_a = srgb(0.14, 0.07, 0.09);
    let floor_b = srgb(0.24, 0.10, 0.12);
    let wall_a = srgb(0.16, 0.09, 0.12);
    let wall_b = srgb(0.28, 0.12, 0.15);
    let rib = srgb(0.32, 0.15, 0.16);
    let vein = srgb(0.14, 0.72, 0.58);

    const SEGS: usize = 32;
    let r = NEST_RADIUS;

    // Organic floor disk
    for ring in 0..4 {
        let (r0, r1) = (r * ring as f32 / 4.0, r * (ring + 1) as f32 / 4.0);
        let c = lerp_rgb(floor_b, floor_a, ring as f32 / 3.0);
        for k in 0..SEGS {
            let (a0, a1) = (k as f32 / SEGS as f32 * TAU, (k + 1) as f32 / SEGS as f32 * TAU);
            let p00 = v3(a0.cos() * r0.max(0.05), 0.0, a0.sin() * r0.max(0.05));
            let p10 = v3(a1.cos() * r0.max(0.05), 0.0, a1.sin() * r0.max(0.05));
            let p11 = v3(a1.cos() * r1, 0.08 * (a1 * 5.0).sin(), a1.sin() * r1);
            let p01 = v3(a0.cos() * r1, 0.08 * (a0 * 5.0).sin(), a0.sin() * r1);
            b.quad([p00, p01, p11, p10], c, Vec3::Y);
        }
    }

    // Curved organic cavern walls (6.5 m tall, slightly leaning inward at top)
    b.mat(MAT_ROCK);
    for k in 0..SEGS {
        let (a0, a1) = (k as f32 / SEGS as f32 * TAU, (k + 1) as f32 / SEGS as f32 * TAU);
        let mid = (a0 + a1) * 0.5;
        let n = v3(-mid.cos(), 0.15, -mid.sin()).normalize();
        let rb = r + 0.5 * (mid * 4.0).sin();
        let rt = r - 0.8 + 0.5 * (mid * 4.0 + 1.0).sin();
        let h = 6.2 + 0.7 * (mid * 3.0).cos();
        let c = lerp_rgb(wall_a, wall_b, (mid * 4.0).sin() * 0.5 + 0.5);
        b.quad(
            [
                v3(a0.cos() * rb, -0.2, a0.sin() * rb),
                v3(a0.cos() * rt, h, a0.sin() * rt),
                v3(a1.cos() * rt, h, a1.sin() * rt),
                v3(a1.cos() * rb, -0.2, a1.sin() * rb),
            ],
            c,
            n,
        );
    }

    // 8 ribbed wall niches (matching the 8 wall-cocoon victim slots!)
    b.mat(MAT_CHITIN);
    for slot in 0..8 {
        let a = slot as f32 / 8.0 * TAU + PI * 0.125;
        let dir = v3(a.cos(), 0.0, a.sin());
        let side = v3(-a.sin(), 0.0, a.cos());
        let base = dir * (r - 0.9);
        // Two flanking organic ribs framing each cocoon wall spot
        for s in [-1.0, 1.0] {
            let p = base + side * (s * 1.15) + Vec3::Y * 2.5;
            b.bx_rot(p, v3(0.45, 5.2, 0.75), Quat::from_rotation_y(-a), rib);
        }
        // Organic resin bed behind the victim
        b.blob(base + Vec3::Y * 1.6, v3(0.75, 1.55, 0.75), 2.2, Quat::from_rotation_y(-a), 8, wall_b);
    }

    // Bioluminescent radial veins across the floor toward the central Heart pedestal
    b.mat(MAT_GLOW);
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU + PI * 0.125;
        let dir = v3(a.cos(), 0.0, a.sin());
        b.bx_rot(dir * (r * 0.48) + Vec3::Y * 0.05, v3(r * 0.82, 0.06, 0.16), Quat::from_rotation_y(-a), vein);
    }
    // Central fleshy pedestal
    b.mat(MAT_CHITIN);
    b.blob(v3(0.0, 0.25, 0.0), v3(2.8, 0.65, 2.8), 2.0, Quat::IDENTITY, 12, wall_b);
    b.finish_raw()
}

/// Returns the world position and inward-facing yaw of wall cocoon slot `slot` (`0..8`) inside the nest.
pub fn cocoon_slot(slot: usize) -> (Vec3, f32) {
    let a = (slot % 8) as f32 / 8.0 * TAU + PI * 0.125;
    let dist = NEST_RADIUS - 1.55;
    let pos = NEST_POS + Vec3::new(a.cos() * dist, 1.35, a.sin() * dist);
    // Face inward toward the center of the chamber
    let yaw = (-a.cos()).atan2(-a.sin());
    (pos, yaw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lake_is_deep_and_farm_town_sit_level() {
        assert!(height(LAKE.x, LAKE.y) < -3.0);
        assert!(height(IMPACT.x, IMPACT.y) < -3.5);
        assert_eq!(height(BARN.x, BARN.y), 0.0);
        assert_eq!(height(MAIN_X, CROSS_Z), 0.0);
        assert!(NEST_POS.y < -LAKE_DEPTH - 10.0);
    }
}
