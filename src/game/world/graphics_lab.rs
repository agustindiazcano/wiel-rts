//! GRAPHICS LAB (`MapId::GraphicsLab`): peaceful visual showcase courtyard designed to display
//! every SOTA rendering feature in one compact, walkable gallery:
//! - Center plaza: wet puddles with raindrop ripples, hex-tiling, Shader Twins close micro-detail,
//!   capsule shadows, contact shadows, multi-scatter GGX & specular AA on squad, vehicles & props.
//! - North Pavilion (`z = -16`): walk-in roofed concrete bunker for Skylighting (dark & dry inside).
//! - West Wing (`x = -15`): animated neon billboards, spill lights & police siren for SSILVB GI
//!   color bleed, bloom, film halation, GGX point lights & wet SSR reflections.
//! - East Bank (`x = +13..+34`): river water (Jerlov scatter, wave-crest SSS, SSR), broadleaf
//!   jungle trees & palms (`DETAILED TREE LEAVES`), plus an alien resin/egg alcove.
//! - South-East Pit (`x = +11, z = +11`): burning car wrecks for Blackbody fire, 6-way lightmapped
//!   volumetric smoke & thermal heat haze.
//! - South-West Horizon (`x = -15, z = +13`): watchtower, ruins & pines framing sun light shafts,
//!   PCSS soft shadows, physical Rayleigh/Mie sky & Nubis3 3D volumetric clouds.

use glam::{Quat, Vec2, Vec3};

use super::city::push_raw;
use super::{push_prop, push_visual, Burn, Fire, NeonSign, Siren, SirenKind, SpillLight, StaticProp, World};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::jungle::{river, SIZE};
use crate::game::models::terrain_height;
use wiel_engine::lights::{AreaLight, SpotLight};
use wiel_engine::math::Aabb;

pub const ARENA: f32 = 64.0;
pub const START: Vec2 = Vec2::new(0.0, 11.5);

fn wall_box(props: &mut Vec<StaticProp>, pos: Vec3, size: Vec3, tint: [f32; 4]) {
    let half = size * 0.5;
    let center = Vec3::new(pos.x, pos.y + half.y, pos.z);
    let aabb = Aabb { min: Vec3::new(pos.x - half.x, pos.y, pos.z - half.z), max: Vec3::new(pos.x + half.x, pos.y + size.y, pos.z + half.z) };
    push_raw(props, MeshId::Box, center, Quat::IDENTITY, size, tint, Some(aabb), true, size.length() * 0.5 + 0.5, center);
}

fn push_neon(
    props: &mut Vec<StaticProp>,
    signs: &mut Vec<NeonSign>,
    mesh: MeshId,
    at: Vec3,
    normal: Vec3,
    w: f32,
    h: f32,
    col_a: [f32; 3],
    col_b: [f32; 3],
    phase: f32,
) {
    let yaw = normal.x.atan2(normal.z);
    let pos = at + normal * 0.14;
    let idx = push_raw(
        props,
        mesh,
        pos,
        Quat::from_rotation_y(yaw),
        Vec3::new(w, h, 1.0),
        [col_a[0], col_a[1], col_a[2], 1.0],
        None,
        false,
        w.max(h) * 0.85,
        pos + Vec3::Y * h * 0.5,
    );
    props[idx].dynamic = true;
    signs.push(NeonSign { prop: idx, colors: [col_a, col_b], rate: 0.25, phase });
}

pub(super) fn generate() -> World {
    let mut props: Vec<StaticProp> = Vec::with_capacity(260);
    let mut signs: Vec<NeonSign> = Vec::new();
    let mut spill_lights: Vec<SpillLight> = Vec::new();
    let mut area_lights: Vec<AreaLight> = Vec::new();
    let mut spot_lights: Vec<SpotLight> = Vec::new();
    let mut sirens: Vec<Siren> = Vec::new();
    let mut fires: Vec<Fire> = Vec::new();

    // ------------------------------------------------------------------
    // 0. Shimmering river along the East bank (x ≈ +27 m)
    // ------------------------------------------------------------------
    push_visual(&mut props, MeshId::RiverWater, Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.center = Vec3::new(27.0, 0.0, 0.0);
        p.radius = SIZE * 0.55;
    }

    // ------------------------------------------------------------------
    // 1. Center Material & Micro-Detail Showcase Row (z = -3.5..+0.5)
    //    Shader Twins (< 8 m), Specular AA, Multi-Scatter GGX, POM, AO
    // ------------------------------------------------------------------
    for (x, z, yaw) in [(-4.2, -2.6, 0.22), (-2.6, -2.9, -0.35), (2.8, -2.6, 0.45)] {
        push_prop(&mut props, MeshId::Crate, Vec2::new(x, z), yaw, Vec3::ONE, [1.0; 4], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    }
    // Stacked crate for vertical contact shadow & AO crevice test
    let base_y = terrain_height(-4.2, -2.6);
    push_raw(
        &mut props,
        MeshId::Crate,
        Vec3::new(-4.1, base_y + 1.2, -2.6),
        Quat::from_rotation_y(0.65),
        Vec3::splat(0.88),
        [0.95, 0.90, 0.84, 1.0],
        None,
        true,
        1.1,
        Vec3::new(-4.1, base_y + 1.7, -2.6),
    );
    // Metallic red & olive barrels (Specular AA + GGX + wet sheen)
    for (x, z, tint) in [
        (-0.8, -2.8, [0.95, 0.22, 0.16, 1.0]),
        (0.2, -3.1, [0.28, 0.52, 0.30, 1.0]),
        (1.1, -2.6, [0.88, 0.62, 0.18, 1.0]),
    ] {
        push_prop(&mut props, MeshId::Barrel, Vec2::new(x, z), x * 1.1, Vec3::ONE, tint, Some(Vec3::new(0.85, 1.1, 0.85)), true);
    }
    // Sandbags & Ruin Wall (burlap grain, POM stone relief, cavity micro-shadowing)
    push_prop(&mut props, MeshId::Sandbag, Vec2::new(-5.8, -0.2), 0.25, Vec3::ONE, [1.0; 4], Some(Vec3::new(2.4, 1.0, 1.0)), true);
    push_prop(&mut props, MeshId::Sandbag, Vec2::new(5.8, -0.2), -0.25, Vec3::ONE, [1.0; 4], Some(Vec3::new(2.4, 1.0, 1.0)), true);
    push_prop(&mut props, MeshId::RuinWall, Vec2::new(6.8, -5.2), -0.45, Vec3::ONE, [0.92, 0.88, 0.82, 1.0], Some(Vec3::new(3.6, 2.4, 1.2)), true);

    // ------------------------------------------------------------------
    // 2. North Pavilion — Walk-in Roofed Shelter for SKYLIGHTING (z = -16)
    // ------------------------------------------------------------------
    let py = terrain_height(0.0, -16.0);
    let concrete = [0.54, 0.56, 0.58, 1.0];
    let roof_col = [0.40, 0.42, 0.45, 1.0];
    // Back wall (z = -20)
    wall_box(&mut props, Vec3::new(0.0, py, -20.0), Vec3::new(12.4, 3.6, 0.55), concrete);
    // Left & right side walls (with open side slots for light shafts)
    wall_box(&mut props, Vec3::new(-6.0, py, -17.6), Vec3::new(0.55, 3.6, 4.8), concrete);
    wall_box(&mut props, Vec3::new(-6.0, py, -13.0), Vec3::new(0.55, 3.6, 2.2), concrete);
    wall_box(&mut props, Vec3::new(6.0, py, -17.6), Vec3::new(0.55, 3.6, 4.8), concrete);
    wall_box(&mut props, Vec3::new(6.0, py, -13.0), Vec3::new(0.55, 3.6, 2.2), concrete);
    // Front pillars flanking a wide 6.4 m walk-in opening (z = -12)
    wall_box(&mut props, Vec3::new(-4.6, py, -12.0), Vec3::new(2.8, 3.6, 0.55), concrete);
    wall_box(&mut props, Vec3::new(4.6, py, -12.0), Vec3::new(2.8, 3.6, 0.55), concrete);
    // Thick overhead roof slab (triggers Skylighting darkening & dryness inside)
    wall_box(&mut props, Vec3::new(0.0, py + 3.6, -16.0), Vec3::new(13.2, 0.55, 9.2), roof_col);
    // Interior crates, barrel & warm tactical lamp
    push_prop(&mut props, MeshId::Crate, Vec2::new(-3.6, -17.6), 0.15, Vec3::ONE, [1.0; 4], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    push_prop(&mut props, MeshId::Crate, Vec2::new(3.6, -17.4), -0.30, Vec3::ONE, [1.0; 4], Some(Vec3::new(1.4, 1.2, 1.4)), true);
    push_prop(&mut props, MeshId::Barrel, Vec2::new(2.0, -18.2), 0.4, Vec3::ONE, [0.90, 0.25, 0.20, 1.0], Some(Vec3::new(0.85, 1.1, 0.85)), true);
    spill_lights.push(SpillLight { pos: Vec3::new(0.0, py + 3.0, -16.2), color: [1.0, 0.78, 0.46], radius: 9.0, intensity: 0.9 });
    // Dual overhead LTC fluorescent ceiling tubes inside the roofed pavilion (crisp specular bands on crates & floor).
    for ox in [-2.6_f32, 2.6] {
        area_lights.push(AreaLight {
            center: Vec3::new(ox, py + 3.25, -16.0),
            right: Vec3::Z,
            up: Vec3::X,
            half_size: [1.6, 0.14],
            color: [0.86, 0.94, 1.0],
            intensity: 1.45,
            radius: 9.0,
            two_sided: false,
        });
    }

    // ------------------------------------------------------------------
    // 3. West Wing — Neon SSILVB Color Bleed, Bloom, Halation & Wet SSR
    // ------------------------------------------------------------------
    let wy = terrain_height(-15.5, -2.0);
    // Dark monolith backdrop walls facing +X toward the wet plaza
    wall_box(&mut props, Vec3::new(-16.2, wy, -7.0), Vec3::new(1.6, 8.2, 7.6), [0.16, 0.18, 0.22, 1.0]);
    wall_box(&mut props, Vec3::new(-16.2, wy, 2.2), Vec3::new(1.6, 7.4, 7.6), [0.18, 0.16, 0.20, 1.0]);
    // Animated Cyan, Magenta & Gold Neon Billboards facing +X
    push_neon(&mut props, &mut signs, MeshId::Billboard, Vec3::new(-15.35, wy + 2.2, -7.0), Vec3::X, 6.4, 4.8, [0.06, 0.90, 1.0], [0.22, 1.0, 0.62], 0.0);
    push_neon(&mut props, &mut signs, MeshId::Billboard, Vec3::new(-15.35, wy + 2.0, 2.2), Vec3::X, 6.2, 4.4, [1.0, 0.12, 0.66], [1.0, 0.56, 0.08], 0.5);
    push_neon(&mut props, &mut signs, MeshId::BillboardTall, Vec3::new(-15.35, wy + 1.4, -2.4), Vec3::X, 2.2, 5.4, [1.0, 0.76, 0.12], [0.95, 0.22, 0.22], 0.25);
    // Colored GGX spill lights feeding wet reflections & SSILVB bounce
    spill_lights.push(SpillLight { pos: Vec3::new(-13.2, wy + 3.6, -7.0), color: [0.10, 0.88, 1.0], radius: 18.0, intensity: 3.4 });
    spill_lights.push(SpillLight { pos: Vec3::new(-13.2, wy + 3.4, 2.2), color: [1.0, 0.18, 0.68], radius: 18.0, intensity: 3.4 });
    // Parked Police Car with active red/blue sirens + metallic container
    let cop_xz = Vec2::new(-11.4, -2.2);
    let cop_y = terrain_height(cop_xz.x, cop_xz.y);
    let cop_rot = Quat::from_rotation_y(0.42);
    push_prop(&mut props, MeshId::PoliceCar, cop_xz, 0.42, Vec3::splat(1.12), [1.0; 4], Some(Vec3::new(2.2, 1.8, 4.8)), true);
    sirens.push(Siren { pos: Vec3::new(cop_xz.x, cop_y, cop_xz.y) + cop_rot * Vec3::new(0.0, 1.75, -0.15), rot: cop_rot, kind: SirenKind::Police, phase: 0.0 });
    push_prop(&mut props, MeshId::Container, Vec2::new(-11.8, -11.8), 0.18, Vec3::ONE, [0.22, 0.36, 0.52, 1.0], Some(Vec3::new(2.6, 2.6, 6.2)), true);

    // ------------------------------------------------------------------
    // 4. North-East Wing — Alien Organic Resin/Chitin & Emissive Eggs
    // ------------------------------------------------------------------
    push_prop(&mut props, MeshId::AlienHiveSpire, Vec2::new(13.2, -10.5), 0.4, Vec3::splat(1.1), [1.0; 4], Some(Vec3::new(2.4, 6.0, 2.4)), true);
    push_prop(&mut props, MeshId::AlienHiveSpire, Vec2::new(15.6, -7.2), 1.8, Vec3::splat(0.85), [1.0; 4], Some(Vec3::new(2.0, 4.8, 2.0)), true);
    for (x, z, yaw) in [(11.6, -8.8, 0.2), (12.4, -7.4, 1.1), (13.8, -8.2, 2.3), (11.2, -10.2, 0.8)] {
        push_prop(&mut props, MeshId::AlienEgg, Vec2::new(x, z), yaw, Vec3::ONE, [1.0; 4], Some(Vec3::new(0.8, 1.1, 0.8)), true);
    }
    spill_lights.push(SpillLight { pos: Vec3::new(12.6, terrain_height(12.6, -8.6) + 1.6, -8.6), color: [0.35, 1.0, 0.38], radius: 12.0, intensity: 2.2 });

    // ------------------------------------------------------------------
    // 5. South-East Fire & Volumetrics Pit — Blackbody, 6-Way Smoke & Heat Haze
    // ------------------------------------------------------------------
    let wreck_xz = Vec2::new(11.2, 10.6);
    push_prop(&mut props, MeshId::BurntCar, wreck_xz, -0.65, Vec3::splat(1.1), [0.85, 0.82, 0.80, 1.0], Some(Vec3::new(2.2, 1.6, 4.5)), true);
    let wy1 = terrain_height(wreck_xz.x, wreck_xz.y);
    fires.push(Fire { burn: Burn::Wreck, ..Fire::new(Vec3::new(wreck_xz.x, wy1 + 0.55, wreck_xz.y), 1.35) });
    let pit2 = Vec2::new(14.5, 6.4);
    let wy2 = terrain_height(pit2.x, pit2.y);
    fires.push(Fire { burn: Burn::Wreck, ..Fire::new(Vec3::new(pit2.x, wy2 + 0.35, pit2.y), 0.95) });
    spill_lights.push(SpillLight { pos: Vec3::new(wreck_xz.x, wy1 + 1.8, wreck_xz.y), color: [1.0, 0.48, 0.14], radius: 18.0, intensity: 3.6 });
    push_prop(&mut props, MeshId::Barrel, Vec2::new(13.6, 7.6), 0.3, Vec3::ONE, [0.95, 0.18, 0.14, 1.0], Some(Vec3::new(0.85, 1.1, 0.85)), true);
    push_prop(&mut props, MeshId::Barrel, Vec2::new(14.8, 8.2), 1.2, Vec3::ONE, [0.95, 0.18, 0.14, 1.0], Some(Vec3::new(0.85, 1.1, 0.85)), true);

    // ------------------------------------------------------------------
    // 6. South-West Silhouette + East Riverbank Foliage (`DETAILED TREE LEAVES`)
    // ------------------------------------------------------------------
    push_prop(&mut props, MeshId::Watchtower, Vec2::new(-16.5, 13.5), 0.35, Vec3::ONE, [1.0; 4], Some(Vec3::new(3.6, 7.5, 3.6)), true);
    push_prop(&mut props, MeshId::RuinWall, Vec2::new(-11.0, 15.8), 0.15, Vec3::ONE, [0.90, 0.86, 0.80, 1.0], Some(Vec3::new(3.6, 2.4, 1.2)), true);

    // Broadleaf JungleTrees & Palms right along the East riverbank (easy to test DETAILED TREE LEAVES)
    let bank_trees = [
        (16.8, -1.5, true, 1.05),
        (17.5, 3.8, false, 1.0),
        (18.2, -13.5, false, 1.15),
        (19.0, 12.0, true, 1.1),
        (36.5, -10.0, false, 1.2),
        (35.5, -2.5, true, 1.05),
        (36.0, 5.5, false, 1.15),
        (37.5, 13.0, true, 1.1),
    ];
    for (x, z, palm, s) in bank_trees {
        let p = Vec2::new(x, z);
        if river(p.x, p.y) < 5.5 {
            continue;
        }
        let (mesh, trunk, mid, r) = if palm { (MeshId::Palm, 0.5, 4.0, 5.2) } else { (MeshId::JungleTree, 0.95, 7.0, 8.2) };
        push_prop(&mut props, mesh, p, x * 0.7 + z * 0.3, Vec3::splat(s), [1.0; 4], Some(Vec3::new(trunk * s, 6.0, trunk * s)), true);
        if let Some(prop) = props.last_mut() {
            prop.center.y = prop.transform.position.y + mid * s;
            prop.radius = r * s;
        }
    }
    // Ferns & river boulders for natural shoreline detail
    for (x, z) in [(18.4, 0.8), (19.6, -4.8), (18.8, 7.2), (17.2, -6.2), (20.2, 2.2), (16.4, 1.4)] {
        push_prop(&mut props, MeshId::Fern, Vec2::new(x, z), x * 1.3, Vec3::splat(1.35), [1.0; 4], None, false);
    }
    for (x, z, s) in [(20.5, -2.2, 1.25), (21.2, 5.0, 1.05), (18.8, -10.5, 1.4)] {
        push_prop(&mut props, MeshId::Rock, Vec2::new(x, z), x, Vec3::splat(s), [0.76, 0.80, 0.74, 1.0], Some(Vec3::new(1.6, 1.2, 1.6) * s), true);
    }

    // Perimeter pines framing the sky & sun light shafts
    for k in 0..22 {
        let a = k as f32 * std::f32::consts::TAU / 22.0;
        let p = Vec2::from_angle(a) * (36.0 + (k % 3) as f32 * 5.0);
        if river(p.x, p.y) < 7.0 || (p.x > 12.0 && p.y.abs() < 16.0) {
            continue;
        }
        let s = 0.95 + (k % 4) as f32 * 0.14;
        push_prop(&mut props, MeshId::Tree, p, a * 2.1, Vec3::splat(s), [1.0; 4], Some(Vec3::new(0.8, 5.0, 0.8)), true);
    }

    // ------------------------------------------------------------------
    // 7. Phase 3A Scalable Local Lighting Showcase (64+ SRS lights & volumetric spotlights)
    // ------------------------------------------------------------------
    let palette = [
        [0.12, 0.88, 1.0],
        [1.0, 0.24, 0.62],
        [1.0, 0.78, 0.34],
        [0.24, 1.0, 0.56],
        [0.58, 0.46, 1.0],
        [1.0, 0.48, 0.18],
    ];
    for ring in 0..2 {
        let r = if ring == 0 { 11.5_f32 } else { 24.5_f32 };
        let n = 32usize;
        for k in 0..n {
            let a = k as f32 * std::f32::consts::TAU / n as f32 + ring as f32 * 0.1;
            let x = a.cos() * r;
            let z = a.sin() * r;
            let y = terrain_height(x, z) + 1.4;
            spill_lights.push(SpillLight {
                pos: Vec3::new(x, y, z),
                color: palette[(k + ring * 3) % palette.len()],
                radius: 6.5,
                intensity: 0.72,
            });
        }
    }
    // Watchtower volumetric searchlight sweeping the central plaza, police cruiser headlights, and pavilion floodlight.
    let wt_y = terrain_height(-16.5, 13.5);
    spot_lights.push(SpotLight {
        pos: Vec3::new(-16.0, wt_y + 6.4, 12.8),
        dir: Vec3::new(0.76, -0.34, -0.55).normalize(),
        range: 42.0,
        inner_cos: 11.0_f32.to_radians().cos(),
        outer_cos: 24.0_f32.to_radians().cos(),
        color: [0.96, 0.98, 1.0],
        intensity: 2.3,
        volumetric: 1.15,
    });
    let cop_dir = (cop_rot * Vec3::new(0.0, -0.14, 1.0)).normalize();
    spot_lights.push(SpotLight {
        pos: Vec3::new(cop_xz.x, cop_y + 0.9, cop_xz.y) + cop_rot * Vec3::new(0.0, 0.0, 2.3),
        dir: cop_dir,
        range: 30.0,
        inner_cos: 14.0_f32.to_radians().cos(),
        outer_cos: 28.0_f32.to_radians().cos(),
        color: [1.0, 0.93, 0.80],
        intensity: 2.4,
        volumetric: 1.0,
    });
    spot_lights.push(SpotLight {
        pos: Vec3::new(0.0, py + 3.5, -11.6),
        dir: Vec3::new(0.0, -0.38, 0.92).normalize(),
        range: 22.0,
        inner_cos: 18.0_f32.to_radians().cos(),
        outer_cos: 34.0_f32.to_radians().cos(),
        color: [0.76, 0.90, 1.0],
        intensity: 1.35,
        volumetric: 0.85,
    });

    let mut world = World::finalize(props, ARENA, MapId::GraphicsLab, [1.0; 4]);
    world.signs = signs;
    world.spill_lights = spill_lights;
    world.area_lights = area_lights;
    world.spot_lights = spot_lights;
    world.sirens = sirens;
    world.fires = fires;
    world
}
