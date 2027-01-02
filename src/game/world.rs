use glam::{Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use wiel_engine::lights::{AreaLight, SpotLight};
use wiel_engine::math::{Aabb, Transform};
use wiel_engine::physics::bvh::{Bvh4, BvhBox};
use crate::game::models::chassis::{self, Motion};
use crate::game::models::{foliage, grass_cover, terrain_ceiling, terrain_height};
use wiel_engine::renderer::Renderer;
use wiel_engine::spatial::SpatialGrid;
use wiel_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::ordnance::Ordnance;
use crate::game::vehicles::{Parked, VehicleKind};

pub mod airfield;
pub mod bigcity;
mod blackstorm;
pub mod built;
pub mod hive_world;
pub mod hollow;
pub mod vault;
pub mod open;
mod carrier;
pub mod changes;
pub mod chimera;
pub mod fortress;
mod antarctica;
mod jungle;
pub mod effects_lab;
pub mod snowtown;
pub mod amoeba;
pub mod devonian;
pub mod graphics_lab;
pub mod anim_lab;
pub mod model_lab;
pub mod model_showcase;
pub mod texture_lab;
mod lab;
mod made;
mod water_lab;
mod city;
mod wallstreet;
pub mod normandy;
pub mod siege;
pub mod station_test;
pub mod town;
mod edit;
#[cfg(test)]
mod traces;
pub mod fall;
pub mod hull;
pub mod loose;
pub mod proving;
pub mod refinery;
pub mod xenoprime;

pub use blackstorm::MACHINE_CITY_Z;
pub use edit::{base_of, Kit};

#[derive(Clone, Debug)]
pub struct StaticProp {
    pub mesh: MeshId,
    pub transform: Transform,
    pub color: [f32; 4],
    pub instance: InstanceRaw,
    pub center: Vec3,
    pub radius: f32,
    pub collider: Option<Aabb>,
    /// Size of the solid box before turning it. `None`: the collider keeps its shape when the prop turns.
    pub footprint: Option<Vec3>,
    pub blocks_bullets: bool,
    /// Re-submitted every frame with an animated colour (neon signs); skipped by the static loop.
    pub dynamic: bool,
}

/// Where a parked vehicle comes from.
#[derive(Copy, Clone, Debug)]
pub enum Spot {
    Prop(usize),
    /// Block of BIG CITY and center of the piece.
    Street(u16, Vec3),
    /// Car of the traffic.
    Traffic,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SirenKind {
    Police,
    Ambulance,
    /// Rotating warning lights, dark until `World::alarm`.
    Red,
    Orange,
}

/// Flashing light bar on an emergency vehicle: two emissive lamps plus one point light.
#[derive(Copy, Clone, Debug)]
pub struct Siren {
    pub pos: Vec3,
    pub rot: Quat,
    pub kind: SirenKind,
    pub phase: f32,
}

/// Animated neon sign: the prop colour blends between two hues.
#[derive(Copy, Clone, Debug)]
pub struct NeonSign {
    pub prop: usize,
    pub colors: [[f32; 3]; 2],
    pub rate: f32,
    pub phase: f32,
}

/// Static coloured point light (neon spill on the street).
#[derive(Copy, Clone, Debug)]
pub struct SpillLight {
    pub pos: Vec3,
    pub color: [f32; 3],
    pub radius: f32,
    pub intensity: f32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Burn {
    /// With its column of black smoke.
    Wreck,
    /// Only the flames.
    Camp,
    /// Only the column.
    Smoke,
    Steam,
}

/// Wreck that keeps burning, or anything else that gives off fire or smoke.
#[derive(Copy, Clone, Debug)]
pub struct Fire {
    pub pos: Vec3,
    size: f32,
    burn: Burn,
    /// Seconds until the next flame and the next puff of smoke.
    flame: f32,
    smoke: f32,
}

impl Fire {
    pub(super) fn new(pos: Vec3, size: f32) -> Self {
        // Out of step with each other
        Self { pos, size, burn: Burn::Wreck, flame: 0.0, smoke: pos.x.abs().fract() * 0.4 }
    }
}

/// What stopped a bullet.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Surface {
    Wall,
    Ground,
    Metal,
}

/// Material at a bullet impact, when it can be tied to a prop collider.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ImpactMaterial {
    Wall,
    Wood,
    Metal,
}

/// Unified water surface and depth query result at a world XZ coordinate.
#[derive(Clone, Copy, Debug)]
pub struct WaterSample {
    pub surface_y: f32,
    pub bed_y: f32,
    pub depth: f32,
    pub palette: crate::game::custom::water::Palette,
    pub swimmable: bool,
}

pub struct World {
    pub props: Vec<StaticProp>,
    /// Grass patches (visual only), drawn within a short radius around the camera.
    grass: Vec<InstanceRaw>,
    pub arena_half_size: f32,
    /// Half side of the square that units on foot can reach.
    pub walk_half: f32,
    pub map_id: MapId,
    /// Per-map terrain albedo multiplier (keeps a single shared terrain mesh / VBO).
    pub terrain_tint: [f32; 4],
    /// Map-specific hostile entry points (empty = ring around the arena).
    pub spawn_points: Vec<Vec2>,
    pub sirens: Vec<Siren>,
    /// What harms on the ground of this map: kind, place and radius.
    pub stains: Vec<(crate::game::hazards::Stuff, Vec2, f32)>,
    pub signs: Vec<NeonSign>,
    pub spill_lights: Vec<SpillLight>,
    pub area_lights: Vec<AreaLight>,
    pub spot_lights: Vec<SpotLight>,
    pub fires: Vec<Fire>,
    /// Turns the warning beacons on.
    pub alarm: bool,
    /// Props that swap when the containers burst: (closed, torn open).
    breaches: Vec<(usize, usize)>,
    /// Roof and upper walls, hidden when the camera looks inside from above.
    roof: Option<usize>,
    pub roof_hidden: bool,
    /// Ceilings and lintels: they stop bullets and the view, and nobody bumps into them.
    pub overhead: Vec<Aabb>,
    /// Draws the plants of TOASTER in PHOTOREAL too, to compare them.
    pub plain_plants: bool,
    pub leaf_distance: f32,
    collider_grid: SpatialGrid,
    /// 4-wide static AABB BVH for bullet-blocking props (O(log N) raycasts & parallel LOS batches).
    bullet_bvh: Bvh4,
    /// Pre-indexed foliage/bush centers & radii `(pos_xz, radius_sq)` for zero-alloc `in_foliage` concealment checks.
    foliage: Vec<(Vec2, f32)>,
    /// Props of the map as generated; the editor adds its own after them.
    pub generated: usize,
    /// Generated props that the editor leaves alone.
    fixed: Vec<bool>,
    /// Vehicles that somebody drove away, with the lights on their roofs.
    taken: Vec<(usize, StaticProp)>,
    /// Crates and drums that somebody moved.
    pub loose: Vec<loose::Loose>,
    /// Lampposts, trees and signs that fell from blasts or vehicles.
    pub fallen: Vec<fall::Fallen>,
    /// Spill lights extinguished when their lamppost fell.
    taken_lights: Vec<(usize, f32)>,
    /// Collider-less fallable props (such as street signs), indexed once at map load.
    fall_signs: Vec<usize>,
    /// Props that went down with a crater, and how much.
    pub settled: Vec<(usize, f32)>,
    taken_sirens: Vec<Siren>,
    /// Prop that the editor is moving: drawn without the cached shadows.
    pub held: Vec<usize>,
    /// BIG CITY keeps its buildings and streets here instead of in `props`.
    pub city: Option<Box<bigcity::City>>,
    /// Blocks, plants and glass of the valley of CHIMERA OUTBREAK.
    pub valley: Option<Box<amoeba::Valley>>,
    /// Buildings of TOWN, with their floors.
    pub town: Option<Box<town::Town>>,
    /// Kits with doors, glass and floors (MODEL LAB).
    pub yard: Option<Box<crate::game::kits::Yard>>,
    /// What was built on the open maps, and the buildings that can be entered.
    pub built: built::Built,
    /// Destructible / weldable doors and barricadable windows.
    pub barriers: crate::game::barriers::Barriers,
    /// Ground and undergrowth of the open maps.
    pub open: Option<Box<open::Open>>,
    /// Settings and ground of a map made in the editor.
    pub made: Option<Box<crate::game::custom::Made>>,
    /// What drives around, this frame and the one before.
    pub hulls: Vec<hull::Hull>,
    old_hulls: Vec<hull::Hull>,
    /// Active craters on maps whose ground can be dug (mirror of `Soil::ground.craters()`).
    pub craters: Vec<crate::game::models::craters::Crater>,
    /// Where the shape of the map changed
    pub changes: changes::Changes,
    /// Whoever is on foot, for those who drive.
    pub people: Vec<Vec2>,
    /// The same up on the highways of BIG CITY.
    pub people_up: Vec<Vec2>,
}

/// Landing pad of the dropship on LV-426 (ship nose points to -Z, ramp opens toward +Z / the hive).
pub const DROPSHIP_PAD: Vec2 = Vec2::new(0.0, -17.0);
pub const DROPSHIP_YAW: f32 = std::f32::consts::PI;

impl World {
    /// Generates an atmospheric ~100x100m tactical battlefield with:
    /// - A central sandbag outpost with wide kiting lanes
    /// - Mid-ring ruined walls, crate clusters, and barrels
    /// - A dense perimeter low-poly forest framing the arena
    pub fn generate(map: MapId) -> Self {
        let mut world = match map {
            MapId::EarthOutpost => Self::generate_earth(),
            MapId::AlienHive => Self::generate_alien_hive(),
            MapId::XenomorphPrime => xenoprime::generate(),
            MapId::NeonCity => city::generate(),
            MapId::Blackstorm => blackstorm::generate(),
            MapId::Refinery => refinery::generate(),
            MapId::Carrier => carrier::generate(),
            MapId::Antarctica => antarctica::generate(),
            MapId::Jungle => jungle::generate(),
            MapId::Fortress => fortress::generate(),
            MapId::Normandy => normandy::generate(),
            MapId::PhysicsLab => lab::generate(),
            MapId::WaterLab => water_lab::generate(),
            MapId::WallStreet => wallstreet::generate(),
            MapId::BigCity | MapId::EmptyCity => bigcity::generate(map),
            MapId::Town => town::generate(),
            MapId::Siege => siege::generate(),
            MapId::StationTest => station_test::generate(),
            MapId::Hollow => hollow::generate(),
            MapId::Vault => vault::generate(),
            MapId::Desert | MapId::Terraformation => open::generate(map),
            MapId::HiveWorld => hive_world::generate(),
            MapId::Chimera => chimera::generate(),
            MapId::Leo => super::leo::generate(),
            MapId::ProvingGround => proving::generate(),
            MapId::GraphicsLab => graphics_lab::generate(),
            MapId::EffectsLab => effects_lab::generate(),
            MapId::SnowTown => snowtown::generate(),
            MapId::Amoeba => amoeba::generate(),
            MapId::Devonian => devonian::generate(),
            MapId::AirfieldRange => airfield::generate(),
            MapId::AnimLab => anim_lab::generate(),
            MapId::ModelLab => model_lab::generate(),
            MapId::ModelShowcase => model_showcase::generate(),
            MapId::TextureLab => texture_lab::generate(),
            // Bare: `World::made` has the ones with something in them.
            MapId::Custom => Self::finalize(Vec::new(), 52.0, map, [1.0; 4]),
        };
        world.fixed = (0..world.props.len()).map(|i| world.is_fixed(i)).collect();
        world
    }

    fn generate_earth() -> Self {
        let mut rng = StdRng::seed_from_u64(0x507A_B1E5_CAFE);
        let mut props = Vec::with_capacity(320);
        let arena_half_size = 52.0;

        // ------------------------------------------------------------------
        // 1. Central defensive outpost (clear spawn at (0,0) and N/S/E/W lanes)
        // ------------------------------------------------------------------
        let bunker_corners = [
            (Vec2::new(8.5, 8.5), -std::f32::consts::FRAC_PI_4),
            (Vec2::new(-8.5, 8.5), std::f32::consts::FRAC_PI_4),
            (Vec2::new(8.5, -8.5), -3.0 * std::f32::consts::FRAC_PI_4),
            (Vec2::new(-8.5, -8.5), 3.0 * std::f32::consts::FRAC_PI_4),
        ];

        for (corner, yaw) in bunker_corners {
            let dir = Vec2::new(yaw.sin(), yaw.cos());
            let right = Vec2::new(dir.y, -dir.x);

            // Front sandbag wall arc (low cover: blocks movement, bullets pass over)
            for offset in [-1.55_f32, 0.0, 1.55] {
                let p = corner + right * offset + dir * (if offset.abs() > 0.5 { -0.45 } else { 0.0 });
                let seg_yaw = yaw + offset * 0.16;
                let tint = rng.gen_range(0.90..1.10);
                push_prop(
                    &mut props,
                    MeshId::Sandbag,
                    p,
                    seg_yaw,
                    Vec3::new(1.0, 1.0, 1.0),
                    [tint, tint * 0.98, tint * 0.95, 1.0],
                    Some(Vec3::new(2.3, 1.0, 0.82)),
                    false,
                );
            }

            // Side supply crate tucked behind each bunker corner
            let crate_pos = corner - dir * 1.95 + right * (if corner.x > 0.0 { -1.25 } else { 1.25 });
            let crate_tint = rng.gen_range(0.88..1.12);
            push_prop(
                &mut props,
                MeshId::Crate,
                crate_pos,
                yaw + rng.gen_range(-0.25..0.25),
                Vec3::new(1.05, 1.05, 1.05),
                [crate_tint, crate_tint * 0.97, crate_tint * 0.92, 1.0],
                Some(Vec3::new(1.47, 1.26, 1.47)),
                true,
            );

            // Tactical fuel barrel near corner
            let barrel_pos = corner - dir * 2.1 + right * (if corner.x > 0.0 { 1.3 } else { -1.3 });
            push_prop(
                &mut props,
                MeshId::Barrel,
                barrel_pos,
                0.0,
                Vec3::new(0.68, 1.02, 0.68),
                [0.24, 0.34, 0.20, 1.0],
                Some(Vec3::new(0.68, 1.02, 0.68)),
                true,
            );
        }

        // Two small central landmark crate stacks offset from (0,0) so spawn is clean
        push_prop(
            &mut props,
            MeshId::Crate,
            Vec2::new(-4.0, -2.8),
            0.22,
            Vec3::new(0.92, 0.85, 0.92),
            [0.98, 0.95, 0.90, 1.0],
            Some(Vec3::new(1.29, 1.02, 1.29)),
            false,
        );
        push_prop(
            &mut props,
            MeshId::Barrel,
            Vec2::new(4.2, 2.4),
            0.0,
            Vec3::new(0.66, 0.98, 0.66),
            [0.52, 0.16, 0.12, 1.0],
            Some(Vec3::new(0.66, 0.98, 0.66)),
            false,
        );

        // ------------------------------------------------------------------
        // 2. Mid-ring ruined walls (kiting loops & choke points)
        // ------------------------------------------------------------------
        let ruin_count = 10;
        for i in 0..ruin_count {
            let base_angle = (i as f32 / ruin_count as f32) * std::f32::consts::TAU + 0.18;
            let dist = rng.gen_range(19.0..30.0);
            let p = Vec2::new(base_angle.cos() * dist, base_angle.sin() * dist);

            // Snap mostly tangential with slight tactical variance
            let yaw = base_angle + rng.gen_range(-0.35..0.35);
            let scale_x = rng.gen_range(0.95..1.35);
            let scale_y = rng.gen_range(0.9..1.25);
            let grey = rng.gen_range(0.86..1.12);
            push_prop(
                &mut props,
                MeshId::RuinWall,
                p,
                yaw,
                Vec3::new(scale_x, scale_y, 1.0),
                [grey, grey * 0.98, grey * 0.95, 1.0],
                Some(Vec3::new(4.0 * scale_x, 2.4 * scale_y, 0.72)),
                true,
            );

            // Occasional flanking sandbag or crate pile near the ruin
            if i % 2 == 0 {
                let side = Vec2::new(yaw.cos(), -yaw.sin()) * (2.9 * scale_x);
                let cp = p + side;
                push_prop(
                    &mut props,
                    MeshId::Crate,
                    cp,
                    yaw + rng.gen_range(-0.5..0.5),
                    Vec3::new(1.0, 1.0, 1.0),
                    [1.02, 0.98, 0.92, 1.0],
                    Some(Vec3::new(1.4, 1.2, 1.4)),
                    true,
                );
            } else {
                let offset = Vec2::new(-yaw.sin(), -yaw.cos()) * 1.9;
                push_prop(
                    &mut props,
                    MeshId::Sandbag,
                    p + offset,
                    yaw + 0.3,
                    Vec3::new(1.0, 1.0, 1.0),
                    [1.0, 0.97, 0.93, 1.0],
                    Some(Vec3::new(2.3, 1.0, 0.82)),
                    false,
                );
            }
        }

        // ------------------------------------------------------------------
        // 3. Outer mid-ring supply caches / barrels
        // ------------------------------------------------------------------
        for i in 0..12 {
            let angle = (i as f32 / 12.0) * std::f32::consts::TAU + 0.42;
            let dist = rng.gen_range(31.0..41.0);
            let center = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let yaw = rng.gen_range(0.0..std::f32::consts::TAU);

            let num_crates = rng.gen_range(1..=3);
            for c in 0..num_crates {
                let jitter = Vec2::new(rng.gen_range(-1.5..1.5), rng.gen_range(-1.5..1.5));
                let s = rng.gen_range(0.85..1.25);
                let is_tall = c == 0 && rng.gen_bool(0.55);
                let sy = if is_tall { s * 1.35 } else { s };
                let tint = rng.gen_range(0.88..1.12);
                push_prop(
                    &mut props,
                    MeshId::Crate,
                    center + jitter,
                    yaw + rng.gen_range(-0.4..0.4),
                    Vec3::new(s, sy, s),
                    [tint, tint * 0.96, tint * 0.91, 1.0],
                    Some(Vec3::new(1.4 * s, 1.2 * sy, 1.4 * s)),
                    is_tall,
                );
            }

            if rng.gen_bool(0.65) {
                let b_off = Vec2::new(rng.gen_range(-2.3..2.3), rng.gen_range(-2.3..2.3));
                let is_red = rng.gen_bool(0.35);
                let col = if is_red {
                    [0.52, 0.16, 0.12, 1.0]
                } else {
                    [0.24, 0.33, 0.19, 1.0]
                };
                push_prop(
                    &mut props,
                    MeshId::Barrel,
                    center + b_off,
                    0.0,
                    Vec3::new(0.68, 1.0, 0.68),
                    col,
                    Some(Vec3::new(0.68, 1.0, 0.68)),
                    true,
                );
            }
        }

        // ------------------------------------------------------------------
        // 4. Scattered inner-outer battlefield cover sandbags
        // ------------------------------------------------------------------
        for i in 0..8 {
            let angle = (i as f32 / 8.0) * std::f32::consts::TAU;
            let dist = 16.0;
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let yaw = -angle + std::f32::consts::FRAC_PI_2;
            push_prop(
                &mut props,
                MeshId::Sandbag,
                p,
                yaw,
                Vec3::new(1.08, 1.0, 1.0),
                [1.02, 0.98, 0.94, 1.0],
                Some(Vec3::new(2.5, 1.0, 0.82)),
                false,
            );
        }

        // ------------------------------------------------------------------
        // 5. Perimeter forest of low-poly trees framing the arena
        // ------------------------------------------------------------------
        // Inner forest edge (some with trunk colliders)
        let inner_trees = 64;
        for i in 0..inner_trees {
            let angle = (i as f32 / inner_trees as f32) * std::f32::consts::TAU
                + rng.gen_range(-0.04..0.04);
            let dist = rng.gen_range(44.5..53.5);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let sxz = rng.gen_range(0.85..1.45);
            let sy = rng.gen_range(0.9..1.65);
            let g_tint = rng.gen_range(0.82..1.18);
            let autumn = if rng.gen_bool(0.14) { 0.28 } else { 0.0 };
            let collider = if p.x.abs() < arena_half_size + 1.5 && p.y.abs() < arena_half_size + 1.5 {
                Some(Vec3::new(0.75 * sxz, 5.5 * sy, 0.75 * sxz))
            } else {
                None
            };
            push_prop(
                &mut props,
                MeshId::Tree,
                p,
                rng.gen_range(0.0..std::f32::consts::TAU),
                Vec3::new(sxz, sy, sxz),
                [g_tint + autumn, g_tint, g_tint * 0.92, 1.0],
                collider,
                collider.is_some(),
            );
        }

        // Outer dense backdrop forest (no colliders, cheap instancing)
        let outer_trees = 110;
        for _ in 0..outer_trees {
            let angle = rng.gen_range(0.0..std::f32::consts::TAU);
            let dist = rng.gen_range(54.0..76.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let sxz = rng.gen_range(1.0..1.9);
            let sy = rng.gen_range(1.0..2.1);
            let tint = rng.gen_range(0.74..1.08);
            push_prop(
                &mut props,
                MeshId::Tree,
                p,
                rng.gen_range(0.0..std::f32::consts::TAU),
                Vec3::new(sxz, sy, sxz),
                [tint, tint * 1.02, tint * 0.92, 1.0],
                None,
                false,
            );
        }

        // A few landmark trees inside the mid-outer ring for silhouettes
        let landmark_trees = [
            Vec2::new(26.0, 22.0),
            Vec2::new(-28.0, 20.0),
            Vec2::new(24.0, -29.0),
            Vec2::new(-25.0, -26.0),
            Vec2::new(36.0, -4.0),
            Vec2::new(-37.0, 6.0),
        ];
        for (k, p) in landmark_trees.into_iter().enumerate() {
            let sxz = rng.gen_range(1.0..1.3);
            let sy = rng.gen_range(1.1..1.45);
            push_prop(
                &mut props,
                if k % 2 == 0 { MeshId::DeadTree } else { MeshId::Tree },
                p,
                rng.gen_range(0.0..std::f32::consts::TAU),
                Vec3::new(sxz, sy, sxz),
                [1.04, 1.08, 0.96, 1.0],
                Some(Vec3::new(0.8 * sxz, 5.5 * sy, 0.8 * sxz)),
                true,
            );
        }

        // ------------------------------------------------------------------
        // 6. Points of interest: farmhouse ruins, watchtower, burned truck,
        //    fuel depot and barbed-wire lines (colliders are folded into
        //    the same static CSR grid).
        // ------------------------------------------------------------------
        add_earth_landmarks(&mut props, &mut rng);
        add_earth_dressing(&mut props);

        Self::finalize(props, arena_half_size, MapId::EarthOutpost, [1.0, 1.0, 1.0, 1.0])
    }

    /// LV-426 alien hive: dark resin plain, twisted hive spires, egg clusters, resin walls,
    /// and the landed dropship with a small colonial supply drop next to its ramp.
    fn generate_alien_hive() -> Self {
        let mut rng = StdRng::seed_from_u64(0x0426_A11E_4E57);
        let mut props = Vec::with_capacity(320);
        let arena_half_size = 52.0;
        let tau = std::f32::consts::TAU;

        // 1. Landed dropship: collider-only prop (rendered by the cinematic so it can fly in).
        {
            let base_y = terrain_height(DROPSHIP_PAD.x, DROPSHIP_PAD.y);
            let pos = Vec3::new(DROPSHIP_PAD.x, base_y, DROPSHIP_PAD.y);
            let rotation = Quat::from_rotation_y(DROPSHIP_YAW);
            let model = glam::Mat4::from_rotation_translation(rotation, pos);
            // Hull spans local z -5..7.6 (rotated by PI -> world z -24.6..-12)
            let collider = Aabb {
                min: Vec3::new(pos.x - 5.6, base_y, pos.z - 7.6),
                max: Vec3::new(pos.x + 5.6, base_y + 4.6, pos.z + 4.6),
            };
            props.push(StaticProp {
                mesh: MeshId::Dropship,
                transform: Transform {
                    position: pos,
                    rotation,
                    scale: Vec3::ONE,
                },
                color: [0.78, 0.82, 0.80, 1.0],
                instance: InstanceRaw::new(model, [0.78, 0.82, 0.80, 1.0]),
                center: pos + Vec3::new(0.0, 2.5, -1.3),
                radius: 9.5,
                collider: Some(collider),
                footprint: None,
                blocks_bullets: true,
                dynamic: false,
            });
        }

        // 2. Colonial supply drop beside the ramp (cover for the squad).
        for (off, yaw) in [
            (Vec2::new(-4.6, 7.0), 0.2_f32),
            (Vec2::new(-5.4, 5.4), -0.35),
            (Vec2::new(4.8, 6.6), 0.5),
        ] {
            push_prop(
                &mut props,
                MeshId::Crate,
                DROPSHIP_PAD + off,
                yaw,
                Vec3::ONE,
                [0.62, 0.70, 0.66, 1.0],
                Some(Vec3::new(1.4, 1.2, 1.4)),
                true,
            );
        }
        push_prop(
            &mut props,
            MeshId::Barrel,
            DROPSHIP_PAD + Vec2::new(5.8, 5.0),
            0.0,
            Vec3::new(0.68, 1.0, 0.68),
            [0.55, 0.42, 0.14, 1.0],
            Some(Vec3::new(0.68, 1.0, 0.68)),
            true,
        );

        // 3. Mid-ring hive spires (tall cover / choke points). Leave the dropship lane clear.
        let spire_count = 14;
        for i in 0..spire_count {
            let angle = (i as f32 / spire_count as f32) * tau + rng.gen_range(-0.12..0.12);
            let dist = rng.gen_range(18.0..32.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            if (p - DROPSHIP_PAD).length() < 12.0 {
                continue;
            }
            let s = rng.gen_range(0.75..1.25);
            let sy = rng.gen_range(0.8..1.35);
            let tint = rng.gen_range(0.85..1.1);
            push_prop(
                &mut props,
                MeshId::AlienHiveSpire,
                p,
                rng.gen_range(0.0..tau),
                Vec3::new(s, sy, s),
                [0.52 * tint, 0.62 * tint, 0.60 * tint, 1.0],
                Some(Vec3::new(1.9 * s, 7.0 * sy, 1.9 * s)),
                true,
            );
        }

        // 4. Secreted resin barricades.
        for i in 0..9 {
            let base_angle = (i as f32 / 9.0) * tau + 0.35;
            let dist = rng.gen_range(22.0..34.0);
            let p = Vec2::new(base_angle.cos() * dist, base_angle.sin() * dist);
            if (p - DROPSHIP_PAD).length() < 12.0 {
                continue;
            }
            let yaw = base_angle + rng.gen_range(-0.4..0.4);
            let sx = rng.gen_range(1.0..1.5);
            let sy = rng.gen_range(1.0..1.4);
            push_prop(
                &mut props,
                MeshId::ResinWall,
                p,
                yaw,
                Vec3::new(sx, sy, 1.0),
                [0.52, 0.62, 0.62, 1.0],
                Some(Vec3::new(4.0 * sx, 2.4 * sy, 0.72)),
                true,
            );
        }

        // 5. Egg clusters (low, walkable-around obstacles that do not stop bullets).
        for i in 0..7 {
            let angle = (i as f32 / 7.0) * tau + rng.gen_range(-0.2..0.2) + 0.9;
            let dist = rng.gen_range(26.0..42.0);
            let center = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            if (center - DROPSHIP_PAD).length() < 14.0 {
                continue;
            }
            let n = rng.gen_range(4..=7);
            for _ in 0..n {
                let off = Vec2::new(rng.gen_range(-2.4..2.4), rng.gen_range(-2.4..2.4));
                let s = rng.gen_range(0.85..1.15);
                push_prop(
                    &mut props,
                    MeshId::AlienEgg,
                    center + off,
                    rng.gen_range(0.0..tau),
                    Vec3::splat(s),
                    [0.95, 0.92, 0.85, 1.0],
                    Some(Vec3::new(0.8 * s, 1.0 * s, 0.8 * s)),
                    false,
                );
            }
        }

        // 6. Dense hive wall framing the arena (inner ring collides, outer backdrop does not).
        let inner = 40;
        for i in 0..inner {
            let angle = (i as f32 / inner as f32) * tau + rng.gen_range(-0.05..0.05);
            let dist = rng.gen_range(45.0..53.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let s = rng.gen_range(1.1..1.8);
            let sy = rng.gen_range(1.0..1.9);
            let tint = rng.gen_range(0.75..1.0);
            let inside = p.x.abs() < arena_half_size + 1.5 && p.y.abs() < arena_half_size + 1.5;
            let collider = if inside {
                Some(Vec3::new(1.9 * s, 7.0 * sy, 1.9 * s))
            } else {
                None
            };
            push_prop(
                &mut props,
                MeshId::AlienHiveSpire,
                p,
                rng.gen_range(0.0..tau),
                Vec3::new(s, sy, s),
                [0.44 * tint, 0.55 * tint, 0.56 * tint, 1.0],
                collider,
                collider.is_some(),
            );
        }
        for _ in 0..60 {
            let angle = rng.gen_range(0.0..tau);
            let dist = rng.gen_range(55.0..76.0);
            let p = Vec2::new(angle.cos() * dist, angle.sin() * dist);
            let s = rng.gen_range(1.5..2.6);
            let sy = rng.gen_range(1.4..2.6);
            push_prop(
                &mut props,
                MeshId::AlienHiveSpire,
                p,
                rng.gen_range(0.0..tau),
                Vec3::new(s, sy, s),
                [0.38, 0.50, 0.54, 1.0],
                None,
                false,
            );
        }

        add_hive_dressing(&mut props);
        Self::finalize(props, arena_half_size, MapId::AlienHive, [1.0, 1.0, 1.0, 1.0])
    }

    /// Indexes all static colliders once into a flat 64x64 CSR grid that covers the arena.
    pub(super) fn finalize(
        props: Vec<StaticProp>,
        arena_half_size: f32,
        map_id: MapId,
        terrain_tint: [f32; 4],
    ) -> Self {
        let generated = props.len();
        let mut world = Self {
            props,
            grass: Vec::new(),
            arena_half_size,
            walk_half: arena_half_size,
            map_id,
            terrain_tint,
            spawn_points: Vec::new(),
            sirens: Vec::new(),
            stains: Vec::new(),
            signs: Vec::new(),
            spill_lights: Vec::new(),
            area_lights: Vec::new(),
            spot_lights: Vec::new(),
            fires: Vec::new(),
            alarm: false,
            breaches: Vec::new(),
            roof: None,
            roof_hidden: false,
            overhead: Vec::new(),
            plain_plants: false,
            leaf_distance: 0.0,
            collider_grid: SpatialGrid::new(cell_for(arena_half_size, 2.0)),
            bullet_bvh: Bvh4::default(),
            foliage: Vec::new(),
            generated,
            fixed: Vec::new(),
            taken: Vec::with_capacity(loose::MOST + fall::MOST),
            loose: Vec::with_capacity(loose::MOST),
            fallen: Vec::with_capacity(fall::MOST),
            taken_lights: Vec::with_capacity(fall::MOST),
            fall_signs: Vec::new(),
            settled: Vec::with_capacity(64),
            taken_sirens: Vec::new(),
            held: Vec::new(),
            city: None,
            valley: None,
            town: None,
            yard: None,
            built: built::Built::new(cell_for(arena_half_size, 2.0), map_id.is_open() || map_id == MapId::Custom),
            barriers: crate::game::barriers::Barriers::default(),
            open: None,
            made: None,
            hulls: Vec::with_capacity(hull::MOST),
            old_hulls: Vec::with_capacity(hull::MOST),
            craters: Vec::with_capacity(crate::game::models::craters::MOST + 1),
            changes: changes::Changes::default(),
            people: Vec::with_capacity(192),
            people_up: Vec::with_capacity(64),
        };
        world.index_colliders();
        world
    }

    /// Rebuilds what depends on where the props are: the grid of colliders, the static bullet BVH4,
    /// and the grass around them.
    pub fn index_colliders(&mut self) {
        self.collider_grid.clear();
        self.foliage.clear();
        self.fall_signs.clear();
        let mut bvh_boxes = Vec::with_capacity(self.props.len());
        for (idx, prop) in self.props.iter().enumerate() {
            if let Some(aabb) = &prop.collider {
                self.collider_grid.insert_aabb(
                    idx,
                    Vec2::new(aabb.min.x, aabb.min.z),
                    Vec2::new(aabb.max.x, aabb.max.z),
                );
                if prop.blocks_bullets {
                    bvh_boxes.push(BvhBox {
                        min: aabb.min.to_array(),
                        max: aabb.max.to_array(),
                        id: idx as u32,
                    });
                }
            } else if fall::classify(prop.mesh).is_some() {
                self.fall_signs.push(idx);
            }
            if matches!(
                prop.mesh,
                MeshId::Tree
                    | MeshId::TreeLod
                    | MeshId::DeadTree
                    | MeshId::JungleTree
                    | MeshId::Palm
                    | MeshId::Fern
                    | MeshId::GrassPatch
                    | MeshId::StreetTree
                    | MeshId::CapTree
                    | MeshId::Oak
                    | MeshId::Birch
                    | MeshId::Willow
                    | MeshId::Bush
                    | MeshId::FlowerBush
                    | MeshId::Reeds
            ) {
                let p = prop.transform.position;
                let r = match prop.mesh {
                    MeshId::Fern | MeshId::GrassPatch | MeshId::Bush | MeshId::FlowerBush | MeshId::Reeds => 2.2_f32,
                    _ => 3.0_f32,
                };
                self.foliage.push((Vec2::new(p.x, p.z), r * r));
            }
        }
        self.collider_grid.finalize();
        self.bullet_bvh = Bvh4::build(&bvh_boxes);
        if let Some(valley) = &mut self.valley {
            valley.measure(&self.props);
        }
        if self.map_id == MapId::EarthOutpost {
            self.grass = scatter_grass(&self.props);
        }
    }

    /// Vehicles that can be driven, up to `reach` meters from `p`.
    pub fn for_each_parked(&self, p: Vec2, reach: f32, mut f: impl FnMut(Parked)) {
        if let Some(city) = &self.city {
            return city.for_each_parked(p, reach, f);
        }
        for (i, prop) in self.props.iter().enumerate() {
            let t = &prop.transform;
            let near = Vec2::new(t.position.x, t.position.z).distance_squared(p) < reach * reach;
            // Neither the ones that drove away nor those that lie on their side
            if near && t.scale != Vec3::ZERO && VehicleKind::of(prop.mesh).is_some() && (t.rotation * Vec3::Y).y > 0.95 {
                let ahead = t.rotation * Vec3::Z;
                f(Parked { mesh: prop.mesh, pos: t.position, yaw: ahead.x.atan2(ahead.z), scale: t.scale.x, tint: prop.color, spot: Spot::Prop(i) });
            }
        }
    }

    /// Takes a parked vehicle off the map: whoever drives it draws it from now on.
    pub fn take(&mut self, spot: &Spot) {
        match *spot {
            Spot::Prop(i) => {
                let prop = &mut self.props[i];
                self.taken.push((i, prop.clone()));
                (prop.transform.scale, prop.collider) = (Vec3::ZERO, None);
                let at = prop.transform.position;
                let mut k = 0;
                while k < self.sirens.len() {
                    let s = self.sirens[k].pos;
                    if Vec2::new(s.x - at.x, s.z - at.z).length() < 3.0 {
                        self.taken_sirens.push(self.sirens.remove(k));
                    } else {
                        k += 1;
                    }
                }
            }
            // The traffic lets go of it.
            Spot::Traffic => {}
            Spot::Street(block, center) => {
                if let Some(city) = &mut self.city {
                    city.take(block, center);
                }
            }
        }
    }

    /// Every vehicle, crate and drum back where the map had it.
    /// Something that was part of the map is no longer in its place.
    pub fn is_missing_props(&self) -> bool {
        !self.taken.is_empty() || self.town.as_ref().is_some_and(|t| t.is_damaged())
    }

    pub fn put_back(&mut self) {
        self.loose.clear();
        self.fallen.clear();
        for (li, intensity) in self.taken_lights.drain(..) {
            if let Some(l) = self.spill_lights.get_mut(li) {
                l.intensity = intensity;
            }
        }
        if let Some(town) = &mut self.town {
            town.restore();
        }
        for (i, prop) in self.taken.drain(..) {
            self.props[i] = prop;
        }
        self.sirens.append(&mut self.taken_sirens);
        if let Some(city) = &mut self.city {
            city.put_back();
        }
    }

    /// Loads the blocks around `p` at once.
    #[cfg(test)]
    pub fn stream_all(&mut self, p: Vec2) {
        let eye = Vec3::new(p.x, 2.0, p.y);
        let view = bigcity::View { eye, focus: eye, player: p, push: 0.0, lens: 1.0, frustum: wiel_engine::math::Frustum::from_view_proj(glam::Mat4::IDENTITY), night: false };
        for _ in 0..4000 {
            self.city.as_mut().expect("BIG CITY").stream(&view);
        }
    }

    /// Feeds the burning wrecks.
    pub fn burn(&mut self, dt: f32, ordnance: &mut Ordnance) {
        for f in &mut self.fires {
            f.flame -= dt;
            f.smoke -= dt;
            if f.flame <= 0.0 && matches!(f.burn, Burn::Wreck | Burn::Camp) {
                f.flame = 0.16;
                ordnance.blaze(f.pos, f.size);
            }
            if f.smoke <= 0.0 {
                f.smoke = 0.42;
                match f.burn {
                    Burn::Wreck | Burn::Smoke => ordnance.smoke(f.pos + Vec3::Y * 1.6, Vec3::new(1.4, 5.6, 0.5), f.size * 1.5, 8.5, 0.05),
                    Burn::Steam => ordnance.mist(f.pos, Vec3::new(0.5, 4.2, 0.2), f.size, 2.6),
                    Burn::Camp => {}
                }
            }
        }
    }

    /// Every solid box of the map.
    pub fn colliders(&self) -> impl Iterator<Item = &Aabb> {
        self.props
            .iter()
            .filter_map(|p| p.collider.as_ref())
            .chain(self.loose_solids())
            .chain(self.fallen_solids())
            .chain(self.city.iter().flat_map(|c| c.solids()))
            .chain(self.built.blocks.iter().filter(|b| !b.gate).map(|b| &b.aabb))
    }

    /// Finds the material of a prop box touching `at`; unknown structural colliders stay stone.
    pub fn impact_material(&self, at: Vec3) -> ImpactMaterial {
        let mut nearest = (0.35f32 * 0.35, ImpactMaterial::Wall);
        let p = Vec2::new(at.x, at.z);
        self.collider_grid.for_each_in_aabb(p - 0.35, p + 0.35, |idx| {
            let prop = &self.props[idx];
            let Some(box_) = &prop.collider else { return };
            let gap = (at - at.clamp(box_.min, box_.max)).length_squared();
            if gap > nearest.0 { return; }
            let material = match prop.mesh {
                MeshId::Crate | MeshId::LabCrate | MeshId::Tree | MeshId::TreeLod
                | MeshId::DeadTree | MeshId::JungleTree | MeshId::Fence | MeshId::StreetTree
                | MeshId::Bench | MeshId::Watchtower | MeshId::Palisade | MeshId::RoomWood => ImpactMaterial::Wood,
                MeshId::Barrel | MeshId::Container | MeshId::ContainerBurst | MeshId::StorageTank
                | MeshId::PipeRack | MeshId::Truck | MeshId::Sedan | MeshId::Taxi | MeshId::PoliceCar
                | MeshId::Ambulance | MeshId::Bus | MeshId::FireTruck | MeshId::Carrier
                | MeshId::Jet | MeshId::Hovercraft | MeshId::Armor | MeshId::TankWreck
                | MeshId::Humvee | MeshId::CargoTruck | MeshId::PatrolCar | MeshId::SchoolBus
                | MeshId::BoxTruck | MeshId::Motorcycle | MeshId::MotorcycleBlack => ImpactMaterial::Metal,
                _ => ImpactMaterial::Wall,
            };
            nearest = (gap, material);
        });
        for loose in &self.loose {
            if let Some((gap, wood)) = loose.impact_at(at) {
                if gap <= nearest.0 {
                    nearest = (gap, if wood { ImpactMaterial::Wood } else { ImpactMaterial::Metal });
                }
            }
        }
        nearest.1
    }

    /// Whether `p` is natural/soft ground (soil, sand, snow, mud, grass, biomass) that burrowing
    /// creatures can dig into and emerge from, as opposed to concrete/asphalt/metal decking.
    pub fn soft_ground(&self, p: Vec2) -> bool {
        if !self.walkable(p) || self.indoors(Vec3::new(p.x, terrain_height(p.x, p.y), p.y)) {
            return false;
        }
        let natural = matches!(
            self.map_id,
            MapId::EarthOutpost
                | MapId::AlienHive
                | MapId::XenomorphPrime
                | MapId::Jungle
                | MapId::Antarctica
                | MapId::Desert
                | MapId::Terraformation
                | MapId::HiveWorld
                | MapId::Chimera
                | MapId::Normandy
                | MapId::SnowTown
                | MapId::Town
                | MapId::Custom
        );
        natural && self.resolve_circle(p, 0.55).distance_squared(p) < 0.04
    }

    /// Whether `p` is a valid surprise ambush entry/exit: either soft natural ground (burrowing)
    /// or a station/vault/refinery/city vent, grate, or wall-adjacent shadow.
    pub fn ambush_spot(&self, p: Vec2) -> bool {
        if self.soft_ground(p) {
            return true;
        }
        if !self.walkable(p) || self.resolve_circle(p, 0.55).distance_squared(p) >= 0.04 {
            return false;
        }
        let has_vents = matches!(
            self.map_id,
            MapId::Refinery
                | MapId::Vault
                | MapId::Hollow
                | MapId::Blackstorm
                | MapId::NeonCity
                | MapId::WallStreet
                | MapId::BigCity
                | MapId::EmptyCity
                | MapId::ProvingGround
                | MapId::StationTest
        );
        // On station/city/vault maps, emerge near a wall, grate, or prop (within 4.2 m) for realistic vent ambushes.
        has_vents && self.resolve_circle(p, 4.2).distance_squared(p) > 0.02
    }

    /// True if `p` is inside a bush, fern, grass patch, or under tree canopy (for `concealed` radar/visual stealth).
    pub fn in_foliage(&self, p: Vec2) -> bool {
        self.foliage.iter().any(|&(c, r2)| c.distance_squared(p) <= r2)
    }

    /// Solid boxes around `p`. Some may come more than once.
    pub fn near(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        if let Some(city) = &self.city {
            return city.near(p, radius, f);
        }
        self.collider_grid.for_each_in_radius(p, radius, |idx| {
            if let Some(c) = &self.props[idx].collider {
                f(c);
            }
        });
        self.loose_solids().filter(|c| c.intersects_circle_xz(p, radius)).for_each(&mut f);
        self.fallen_solids().filter(|c| c.intersects_circle_xz(p, radius)).for_each(&mut f);
        self.built.near(p, radius, f);
    }

    /// Static and building boxes around `p` that stop bullets, sandbags, rubble and fallen trunks
    /// included (everything except vehicle hulls, which have rotated OBBs in `self.hulls`).
    pub fn static_shields(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        let mut close = |c: &Aabb| {
            let d = Vec2::new(p.x.clamp(c.min.x, c.max.x), p.y.clamp(c.min.z, c.max.z)) - p;
            if d.length_squared() <= radius * radius {
                f(c);
            }
        };
        if let Some(city) = &self.city {
            city.near(p, radius, &mut close);
        } else {
            self.collider_grid.for_each_in_radius(p, radius, |idx| {
                let prop = &self.props[idx];
                if let Some(c) = prop.collider.as_ref().filter(|_| prop.blocks_bullets || is_low_wall(prop.mesh)) {
                    close(c);
                }
            });
            if let Some(town) = &self.town {
                town.low_walls(p, radius, &mut close);
                // Building exterior walls & corners on TOWN, SNOW TOWN, HOSPITAL SIEGE, and AMOEBA.
                town.grounded_near(p, radius, &mut close);
            }
        }
        self.loose_solids().for_each(&mut close);
        self.fallen_solids().for_each(&mut close);
        self.built.near(p, radius, close);
    }

    /// Solid boxes around `p` that a bullet does not go through, sandbags and stationary vehicles
    /// included. Some may come more than once.
    pub fn shields(&self, p: Vec2, radius: f32, mut f: impl FnMut(&Aabb)) {
        self.static_shields(p, radius, &mut f);
        let mut close = |c: &Aabb| {
            let d = Vec2::new(p.x.clamp(c.min.x, c.max.x), p.y.clamp(c.min.z, c.max.z)) - p;
            if d.length_squared() <= radius * radius {
                f(c);
            }
        };
        // Parked & stationary vehicles (cars, trucks, APCs, ambulances, taxis) are valid cover on every map,
        // including BIG CITY and WALL STREET.
        for h in &self.hulls {
            if h.vel.length_squared() < 0.25 && !h.queued && h.top >= 0.55 {
                let fwd = h.ahead();
                let right = Vec2::new(fwd.y, -fwd.x);
                let c0 = h.xz() + fwd * h.front + right * h.half;
                let c1 = h.xz() + fwd * h.front - right * h.half;
                let c2 = h.xz() + fwd * h.back + right * h.half;
                let c3 = h.xz() + fwd * h.back - right * h.half;
                let min_xz = c0.min(c1).min(c2).min(c3);
                let max_xz = c0.max(c1).max(c2).max(c3);
                let box_h = Aabb {
                    min: Vec3::new(min_xz.x, h.pos.y, min_xz.y),
                    max: Vec3::new(max_xz.x, h.pos.y + h.top, max_xz.y),
                };
                close(&box_h);
            }
        }
    }

    /// Distance at which a bullet meets a low wall that `trace` lets it fly over. Whoever leans on
    /// one shoots over it.
    pub fn trace_low(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        const LEAN: f32 = 1.6;
        let end = origin + dir * range;
        let mut best = range;
        self.collider_grid.for_each_in_aabb(Vec2::new(origin.x, origin.z).min(Vec2::new(end.x, end.z)), Vec2::new(origin.x, origin.z).max(Vec2::new(end.x, end.z)), |idx| {
            let prop = &self.props[idx];
            if prop.blocks_bullets || !is_low_wall(prop.mesh) {
                return;
            }
            if let Some(t) = prop.collider.as_ref().and_then(|c| c.enter_ray(origin, dir)) {
                if t > LEAN && t < best {
                    best = t;
                }
            }
        });
        if let Some(t) = self.trace_loose(origin, dir, true).filter(|&t| t > LEAN && t < best) {
            best = t;
        }
        (best < range).then_some(best)
    }

    /// Whether `p` is inside the hive of TERRAFORMATION or HIVE WORLD.
    pub fn in_hive(&self, p: Vec2) -> bool {
        match self.map_id {
            MapId::Terraformation => open::hive_cell(p).is_some(),
            MapId::HiveWorld => crate::game::models::hive_world::world().in_hive(p),
            _ => false,
        }
    }

    /// Whether the ground at `p` can carry somebody on foot, props aside.
    pub fn walkable(&self, p: Vec2) -> bool {
        if crate::game::models::relief::is_hole(p.x, p.y) {
            return false;
        }
        // Straight to the answer: looking for the closest shore from every cell of a lake takes minutes.
        if let Some(made) = &self.made {
            return crate::game::models::custom::standable(p, Some(&made.plan));
        }
        self.foothold(p, 0.3).distance_squared(p) < 1e-4
    }

    /// Closest ground to `p` for somebody on foot, `margin` meters away from any edge.
    pub fn foothold(&self, p: Vec2, margin: f32) -> Vec2 {
        match self.map_id {
            MapId::Carrier => crate::game::models::carrier::footing(p, margin),
            MapId::Fortress => crate::game::models::fortress::footing(p, margin),
            MapId::Normandy => crate::game::models::normandy::footing(p, margin),
            MapId::WaterLab => crate::game::models::water_lab::footing(p, margin),
            MapId::HiveWorld => hive_world::footing(p, margin),
            MapId::Chimera => crate::game::models::chimera::footing(p, margin),
            MapId::Custom => self.made.as_ref().map_or(p, |made| crate::game::models::custom::footing(p, &made.plan)),
            _ => p,
        }
    }

    /// Resolves a horizontal circle against arena boundaries and nearby static prop colliders.
    pub fn resolve_circle(&self, pos: Vec2, radius: f32) -> Vec2 {
        self.resolve_circle_above(pos, radius, f32::NEG_INFINITY)
    }

    /// `resolve_circle` for somebody who clears whatever ends below `reach`.
    pub fn resolve_circle_above(&self, pos: Vec2, radius: f32, reach: f32) -> Vec2 {
        self.foothold(self.resolve_object(pos, radius, reach), 0.3)
    }

    /// `resolve_circle_above` that allows entering swimmable water or stepping off edges into it.
    pub fn resolve_circle_swimmable(&self, pos: Vec2, radius: f32, reach: f32) -> Vec2 {
        let resolved = self.resolve_object(pos, radius, reach);
        let probe = radius + 0.35;
        let near_water = [
            Vec2::ZERO,
            Vec2::new(probe, 0.0),
            Vec2::new(-probe, 0.0),
            Vec2::new(0.0, probe),
            Vec2::new(0.0, -probe),
        ]
        .into_iter()
        .any(|d| self.water_sample(resolved + d).is_some_and(|w| w.swimmable));
        if near_water {
            resolved
        } else {
            self.foothold(resolved, 0.3)
        }
    }

    /// Unified water query at world `xz`: surface elevation, bed height, depth, palette, and swimmability.
    pub fn water_sample(&self, xz: Vec2) -> Option<WaterSample> {
        use crate::game::custom::water::Palette;
        match self.map_id {
            MapId::Custom => {
                let made = self.made.as_ref()?;
                let bed_y = terrain_height(xz.x, xz.y);
                let surface = made.plan.water_at(xz, bed_y)?;
                let depth = (surface.level - bed_y).max(0.0);
                Some(WaterSample {
                    surface_y: surface.level,
                    bed_y,
                    depth,
                    palette: surface.palette,
                    swimmable: true,
                })
            }
            MapId::Carrier => {
                // On OPEN SEA, `carrier::height` returns `DECK_H` on the flight deck, > 0 on islets,
                // and clamps open ocean to 0.0 above the -17 m seabed.
                let h = terrain_height(xz.x, xz.y);
                if h > 0.001 {
                    return None;
                }
                let bed_y = if h < -0.001 { h } else { -17.0 };
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: -bed_y,
                    palette: Palette::Atlantic,
                    swimmable: true,
                })
            }
            MapId::Fortress => {
                let h = terrain_height(xz.x, xz.y);
                if h > 0.001 {
                    return None;
                }
                let edge = crate::game::models::fortress::shore(xz);
                let out = (xz.length() - edge).max(0.0);
                let bed_y = if h < -0.001 {
                    h
                } else if out > 0.0 {
                    (-19.0 * (out / 70.0).powf(1.25)).max(-19.0)
                } else {
                    -0.5
                };
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: -bed_y,
                    palette: Palette::Atlantic,
                    swimmable: true,
                })
            }
            MapId::Normandy => {
                let line = crate::game::models::normandy::waterline(xz.x);
                if xz.y >= line {
                    return None;
                }
                let d = line - xz.y;
                let bed_y = -(0.045 * d + 0.00035 * d * d).min(16.0);
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: -bed_y,
                    palette: Palette::Atlantic,
                    swimmable: true,
                })
            }
            MapId::BigCity | MapId::EmptyCity => {
                let surface_y = crate::game::models::bigcity::WATER_Y;
                let bed_y = terrain_height(xz.x, xz.y);
                if bed_y >= surface_y {
                    return None;
                }
                Some(WaterSample {
                    surface_y,
                    bed_y,
                    depth: surface_y - bed_y,
                    palette: Palette::Tropical,
                    swimmable: true,
                })
            }
            MapId::WaterLab => {
                let bed_y = terrain_height(xz.x, xz.y);
                if bed_y >= 0.0 {
                    return None;
                }
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: -bed_y,
                    palette: Palette::Clear,
                    swimmable: true,
                })
            }
            MapId::Chimera => {
                let bed_y = terrain_height(xz.x, xz.y);
                if bed_y >= 0.0 {
                    return None;
                }
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: -bed_y,
                    palette: Palette::Turbid,
                    swimmable: true,
                })
            }
            MapId::Amoeba => {
                let bed_y = terrain_height(xz.x, xz.y);
                if bed_y >= 0.0 {
                    return None;
                }
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: -bed_y,
                    palette: Palette::Clear,
                    swimmable: true,
                })
            }
            MapId::Devonian => {
                let bed_y = terrain_height(xz.x, xz.y);
                Some(WaterSample {
                    surface_y: 0.0,
                    bed_y,
                    depth: (0.0 - bed_y).max(0.0),
                    palette: Palette::Clear,
                    swimmable: true,
                })
            }
            _ => None,
        }
    }

    /// Water sample and submersion depth (`surface_y - at.y`) when `at` is underwater above the bed.
    pub fn submersion(&self, at: Vec3) -> Option<(WaterSample, f32)> {
        let sample = self.water_sample(Vec2::new(at.x, at.z))?;
        if at.y < sample.surface_y && at.y >= sample.bed_y - 0.15 {
            Some((sample, sample.surface_y - at.y))
        } else {
            None
        }
    }

    fn resolve_object(&self, mut pos: Vec2, radius: f32, reach: f32) -> Vec2 {
        // Two relaxation passes keep corner sliding silky smooth.
        for _ in 0..2 {
            let cur = pos;
            self.near(cur, radius, |c| {
                if c.max.y > reach {
                    pos = c.resolve_circle_xz(pos, radius);
                }
            });
            if let Some(town) = &self.town {
                let cur = pos;
                town.street(cur, radius, |c| pos = c.resolve_circle_xz(pos, radius));
            }
            pos = self.barriers.resolve_circle(pos, radius);
        }

        let limit = if self.city.is_some() { self.walk_half } else { self.arena_half_size } - radius;
        pos.x = pos.x.clamp(-limit, limit);
        pos.y = pos.y.clamp(-limit, limit);
        pos
    }

    /// `resolve_circle` for whoever swims or flies: walls stop it, water does not.
    pub fn clear_of_walls(&self, mut pos: Vec2, radius: f32) -> Vec2 {
        let cur = pos;
        self.near(cur, radius, |c| pos = c.resolve_circle_xz(pos, radius));
        let limit = Vec2::splat(if self.city.is_some() { self.walk_half } else { self.arena_half_size } - radius);
        pos.clamp(-limit, limit)
    }

    /// Height of what holds somebody at `p`: the ground, or the top of a prop that ends below `reach`.
    pub fn support(&self, p: Vec2, reach: f32) -> f32 {
        let mut top = terrain_height(p.x, p.y);
        self.near(p, 0.0, |c| {
            if c.max.y <= reach && p.x >= c.min.x && p.x <= c.max.x && p.y >= c.min.z && p.y <= c.max.z {
                top = top.max(c.max.y);
            }
        });
        top
    }

    /// 4-wide static AABB BVH of bullet-blocking props (for batched parallel LOS/ballistics queries).
    #[allow(dead_code)]
    pub fn bullet_bvh(&self) -> &Bvh4 {
        &self.bullet_bvh
    }

    /// Distance to the wall or ground that stops a bullet, if it is closer than `range`.
    pub fn trace(&self, origin: Vec3, dir: Vec3, range: f32) -> Option<(f32, Surface)> {
        let mut best = range;
        let mut surface = None;
        if let Some(t) = self.city.as_ref().and_then(|c| c.trace(origin, dir, range)) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        if let Some(t) = self.built.trace(origin, dir, best) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        if let Some(t) = self.town.as_ref().and_then(|c| c.trace(origin, dir, best)) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        if let Some((t, _)) = self.barriers.trace(origin, dir, best) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        if let Some(hit) = self.bullet_bvh.trace(origin.to_array(), dir.to_array(), best) {
            let prop = &self.props[hit.id as usize];
            if prop.blocks_bullets && prop.collider.is_some() {
                if hit.t < best {
                    (best, surface) = (hit.t, Some(Surface::Wall));
                }
            } else {
                // Lifting or toppling a prop clears its collider without rebuilding the
                // static index. Recover the next live blocker, even if boxes overlap.
                let end = origin + dir * best;
                let (a, b) = (Vec2::new(origin.x, origin.z), Vec2::new(end.x, end.z));
                self.collider_grid.for_each_in_aabb(a.min(b), a.max(b), |idx| {
                    let prop = &self.props[idx];
                    if prop.blocks_bullets {
                        if let Some(t) = prop.collider.as_ref().and_then(|c| c.enter_ray(origin, dir)).filter(|&t| t < best) {
                            (best, surface) = (t, Some(Surface::Wall));
                        }
                    }
                });
            }
        }
        if let Some(t) = self.trace_loose(origin, dir, false).filter(|&t| t < best) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        if let Some(t) = self.trace_fallen(origin, dir).filter(|&t| t < best) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        if let Some(t) = self.city.as_ref().and_then(|_| crate::game::models::viaduct::trace(origin, dir, best)) {
            (best, surface) = (t, Some(Surface::Wall));
        }
        for slab in &self.overhead {
            if let Some(t) = slab.enter_ray(origin, dir).filter(|t| *t < best) {
                (best, surface) = (t, Some(Surface::Wall));
            }
        }
        // Only a falling bullet, or one that starts low, can reach the ground: the meters over its highest point are
        // not looked at. The ones that are left are the same whole meters as from the start.
        let top = terrain_ceiling();
        let mut s = 0.0_f32;
        if origin.y > top && dir.y < 0.0 {
            s = ((origin.y - top) / -dir.y - 1.0).floor().clamp(0.0, best.floor().max(0.0));
        }
        while s < best {
            s = (s + 1.0).min(best);
            let p = origin + dir * s;
            if p.y > top && dir.y >= 0.0 {
                break;
            }
            let under = terrain_height(p.x, p.z) - p.y;
            if under > 0.0 {
                let prev = origin + dir * (s - 1.0).max(0.0);
                let over = (prev.y - terrain_height(prev.x, prev.z)).max(0.0);
                best = (s - 1.0).max(0.0) + over / (over + under);
                surface = Some(Surface::Ground);
                break;
            }
        }
        surface.map(|s| (best, s))
    }

    /// Shows the containers closed (and the alarm off) or torn open.
    pub fn set_breached(&mut self, breached: bool) {
        self.alarm &= breached;
        for &(closed, open) in &self.breaches {
            self.props[closed].transform.scale = if breached { Vec3::ZERO } else { Vec3::ONE };
            self.props[open].transform.scale = if breached { Vec3::ONE } else { Vec3::ZERO };
        }
    }

    /// Warning light: a lamp whose beam sweeps around it.
    fn render_beacon(&self, renderer: &mut Renderer, siren: &Siren, time: f32, lights: bool) {
        let color = if siren.kind == SirenKind::Red { [1.0, 0.07, 0.04] } else { [1.0, 0.42, 0.05] };
        let tint = |a: f32, k: f32| [color[0] * k, color[1] * k, color[2] * k, a];
        let turn = Quat::from_rotation_y(time * 4.4 + siren.phase * std::f32::consts::TAU);
        let mut part = |mesh, pos: Vec3, rot, size: Vec3, tint| {
            let m = glam::Mat4::from_scale_rotation_translation(size, rot, pos);
            renderer.submit(mesh, InstanceRaw::new(m, tint), pos, size.max_element() + 0.1);
        };
        let lit = if self.alarm { tint(3.4, 1.0) } else { tint(1.0, 0.35) };
        part(MeshId::Cylinder, siren.pos, Quat::IDENTITY, Vec3::new(0.24, 0.26, 0.24), lit);
        if self.alarm {
            for s in [-1.0f32, 1.0] {
                // Two short opposite beams
                let dir = turn * Vec3::Z * s;
                part(MeshId::Box, siren.pos + dir * 0.75, turn, Vec3::new(0.07, 0.10, 1.2), tint(1.9, 1.0));
            }
            if lights {
                renderer.push_point_light(siren.pos + turn * Vec3::new(0.0, -0.4, 3.0), 13.0, color, 4.2);
            }
        }
    }

    /// Submits terrain and all frustum-culled props to the instanced renderer using precomputed
    /// matrices, then the animated neon signs, siren lamps and their point lights.
    pub fn render(&self, renderer: &mut Renderer, time: f32, scoped: bool) {
        if let Some(city) = &self.city {
            return city.render(renderer);
        }
        if let Some(open) = &self.open {
            open.render(renderer);
            self.barriers.render(renderer);
            self.render_far_apart(renderer);
        } else if let Some(valley) = &self.valley {
            self.barriers.render(renderer);
            self.render_valley(renderer, valley);
        } else {
            self.barriers.render(renderer);
            self.render_whole(renderer, scoped);
        }
        // Maps made in the editor have buildings too; on the others the list is empty.
        self.built.render(renderer, !self.roof_hidden, crate::game::graphics::object_reach(renderer, [240.0, 330.0]));
        self.render_loose(renderer);
        self.render_fallen(renderer);
        self.render_lamps(renderer, time);
        for f in &self.fires {
            if matches!(f.burn, Burn::Wreck | Burn::Camp) {
                renderer.push_heat_source(f.pos + Vec3::Y * 0.85, 3.2 * f.size, 0.75);
            }
        }
    }

    /// Props of the open maps: each one as far as its size deserves.
    fn render_far_apart(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        // From the air there is much more in sight, and less in front of it.
        let high = if self.map_id == MapId::HiveWorld && !crate::game::voyage::in_space(eye) { ((eye.y - 20.0) / 70.0).clamp(0.0, 2.2) } else { 0.0 };
        let near = crate::game::graphics::object_reach(renderer, [55.0, 90.0]) * (1.0 + high);
        for prop in &self.props {
            let reach = near + prop.radius * 20.0;
            if prop.transform.scale == Vec3::ZERO || prop.center.distance_squared(eye) > reach * reach {
                continue;
            }
            let over = matches!(prop.mesh, MeshId::HiveRoof | MeshId::HiveMound | MeshId::HiveTower) && prop.transform.position.y > 4.0;
            if self.roof_hidden && (prop.mesh == MeshId::HiveRoof || over) {
                renderer.submit_static_shadow(prop.mesh, prop.instance, prop.center, prop.radius);
            } else {
                self.submit_prop(renderer, prop, prop.mesh, prop.instance, true);
            }
        }
    }

    /// Draws a prop. Vehicles that stand near are drawn in pieces.
    fn submit_prop(&self, renderer: &mut Renderer, prop: &StaticProp, mesh: MeshId, instance: InstanceRaw, still: bool) {
        if chassis::of(mesh).is_some() {
            chassis::draw(renderer, mesh, &prop.transform.to_matrix(), prop.color, prop.center, prop.radius, Motion::default(), still);
        } else if still {
            renderer.submit_static(mesh, instance, prop.center, prop.radius);
        } else {
            renderer.submit(mesh, instance, prop.center, prop.radius);
        }
    }

    fn render_whole(&self, renderer: &mut Renderer, scoped: bool) {
        let identity = InstanceRaw::new(glam::Mat4::IDENTITY, self.terrain_tint);
        let terrain = match self.map_id {
            MapId::EarthOutpost | MapId::StationTest => MeshId::Terrain,
            MapId::AlienHive => MeshId::TerrainAlien,
            MapId::XenomorphPrime => MeshId::TerrainXenoPrime,
            MapId::NeonCity => MeshId::TerrainCity,
            MapId::WallStreet => MeshId::TerrainWall,
            MapId::BigCity | MapId::EmptyCity | MapId::Desert | MapId::Terraformation | MapId::HiveWorld => return,
            MapId::Town => MeshId::TerrainTown,
            MapId::Siege => MeshId::TerrainSiege,
            MapId::Hollow => MeshId::HollowFloor,
            MapId::Vault => MeshId::VaultFloor,
            MapId::Blackstorm => MeshId::TerrainWaste,
            MapId::Refinery => MeshId::TerrainRefinery,
            MapId::Carrier | MapId::Fortress | MapId::Normandy => MeshId::Sea,
            MapId::Antarctica => MeshId::TerrainIce,
            MapId::Jungle | MapId::GraphicsLab => MeshId::TerrainJungle,
            MapId::Chimera => MeshId::TerrainChimera,
            MapId::Leo => MeshId::TerrainLeo,
            MapId::ProvingGround => MeshId::TerrainProving,
            MapId::EffectsLab => MeshId::TerrainEffects,
            MapId::SnowTown => MeshId::TerrainSnowTown,
            MapId::Amoeba => MeshId::TerrainAmoeba,
            MapId::Devonian => MeshId::TerrainDevonian,
            MapId::AirfieldRange => MeshId::TerrainAirfield,
            MapId::PhysicsLab | MapId::AnimLab | MapId::ModelShowcase | MapId::TextureLab => MeshId::TerrainLab,
            MapId::ModelLab => MeshId::LabFloor,
            MapId::WaterLab => MeshId::TerrainWaterLab,
            MapId::Custom => MeshId::Sea,
        };
        if self.made.is_some() {
            self.render_made(renderer);
        } else {
            renderer.submit_uncullable(terrain, identity);
        }
        if crate::game::models::relief::any() {
            renderer.submit_uncullable(MeshId::GroundPatches, identity);
        }
        if self.map_id == MapId::PhysicsLab {
            renderer.submit_uncullable(MeshId::LabYard, identity);
        }
        if self.map_id == MapId::AirfieldRange {
            renderer.submit_uncullable(MeshId::Sea, identity);
        }
        if self.map_id == MapId::SnowTown {
            renderer.submit_uncullable(MeshId::SnowTownDetail, identity);
            renderer.submit_uncullable(MeshId::SnowTownIce, identity);
        }
        if let Some(town) = &self.town {
            town.render(renderer);
        }

        let eye = renderer.camera_pos();
        let tree_lod = crate::game::graphics::object_reach(renderer, [26.0, 42.0]);
        let grass_dist = crate::game::graphics::plant_reach(renderer, [34.0, 52.0]);
        let rich = !self.plain_plants && renderer.by_mode([0.0, 1.0]) > 0.5;
        for (i, prop) in self.props.iter().enumerate() {
            if self.roof_hidden && self.roof == Some(i) {
                renderer.submit_static_shadow(prop.mesh, prop.instance, prop.center, prop.radius);
                continue;
            }
            // The dropship is drawn by the landing cinematic (it may still be airborne).
            if prop.dynamic || prop.mesh == MeshId::Dropship || prop.transform.scale == Vec3::ZERO {
                continue;
            }
            let far = |d: f32| prop.center.distance_squared(eye) > d * d;
            let mesh = match prop.mesh {
                MeshId::Tree if far(tree_lod) => MeshId::TreeLod,
                m => m,
            };
            let instance = match self.season_tint(mesh) {
                Some(t) => prop.instance.with_color([prop.color[0] * t[0], prop.color[1] * t[1], prop.color[2] * t[2], prop.color[3]]),
                None => prop.instance,
            };
            // Scrub and cargo remain visible through the long lens beyond the
            // normal angular cutoff. Keep the original bounds for physics.
            if scoped && self.map_id == MapId::Leo && far(70.0) && prop.radius < 5.0 && matches!(mesh, MeshId::Rock | MeshId::Boulder | MeshId::Sagebrush | MeshId::LeoRack | MeshId::Cylinder | MeshId::Box) {
                renderer.submit_static(mesh, instance, prop.center, 5.5);
                continue;
            }
            let detailed = if rich { foliage::detailed(mesh, prop.center.distance_squared(eye), self.leaf_distance) } else { None };
            match detailed {
                Some(plant) if self.held.contains(&i) => renderer.submit(plant, instance, prop.center, prop.radius),
                Some(plant) => renderer.submit_static(plant, instance, prop.center, prop.radius),
                None => self.submit_prop(renderer, prop, mesh, instance, !self.held.contains(&i)),
            }
        }

        // Grass shrinks into the ground over the last 30% of its radius instead of popping.
        for g in &self.grass {
            let c = g.translation();
            let d2 = c.distance_squared(eye);
            if d2 > grass_dist * grass_dist {
                continue;
            }
            let k = ((1.0 - d2.sqrt() / grass_dist) / 0.3).min(1.0);
            // None where the earth was turned over
            if crate::game::models::relief::dug_near(c.x, c.z, 1.2) {
                continue;
            }
            let mut inst = *g;
            inst.scale_local_y(k);
            renderer.submit_static(MeshId::GrassPatch, inst, c, 1.9);
        }
    }

    /// Everything that shines: signs, lamps and beacons.
    fn render_lamps(&self, renderer: &mut Renderer, time: f32) {
        for sign in &self.signs {
            let prop = &self.props[sign.prop];
            if prop.transform.scale == Vec3::ZERO {
                continue;
            }
            let w = ((time * sign.rate + sign.phase) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
            let k = w * w * (3.0 - 2.0 * w);
            let [a, b] = sign.colors;
            let col = [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k];
            let inst = prop.instance.with_color([col[0], col[1], col[2], prop.color[3]]);
            renderer.submit(prop.mesh, inst, prop.center, prop.radius);
            if renderer.is_advanced() && renderer.quality().area_lights {
                let s = prop.transform.scale;
                let rot = prop.transform.rotation;
                renderer.push_area_light(AreaLight {
                    center: prop.center,
                    right: rot * Vec3::X,
                    up: rot * Vec3::Y,
                    half_size: [(s.x * 0.5).clamp(0.4, 8.0), (s.y * 0.5).clamp(0.4, 8.0)],
                    color: col,
                    intensity: 2.2,
                    radius: (s.x.max(s.y) * 2.2).clamp(14.0, 28.0),
                    two_sided: false,
                });
            }
        }

        // The alarm cuts the lamps of the warehouse.
        for light in self.spill_lights.iter().filter(|l| !(self.alarm && self.map_id == MapId::Refinery && refinery::inside(Vec2::new(l.pos.x, l.pos.z)))) {
            // Only a few fit: on the open maps, those at hand.
            if self.open.is_some() && light.pos.distance_squared(renderer.camera_pos()) > 70.0 * 70.0 {
                continue;
            }
            if !self.lamp_counts(light.pos, renderer.camera_pos()) {
                continue;
            }
            renderer.push_point_light(light.pos, light.radius, light.color, light.intensity);
        }
        for &area in &self.area_lights {
            renderer.push_area_light(area);
        }
        for &spot in &self.spot_lights {
            renderer.push_spotlight(spot);
        }
        if renderer.is_advanced() && renderer.quality().local_probes {
            use wiel_engine::gi::EnvProbe;
            match self.map_id {
                MapId::NeonCity => {
                    renderer.push_env_probe(EnvProbe {
                        pos: Vec3::new(0.0, 3.0, 0.0),
                        radius: 42.0,
                        sky_color: [0.16, 0.12, 0.28],
                        ground_color: [0.12, 0.06, 0.14],
                        accent_color: [0.95, 0.22, 0.72],
                        accent_dir: Vec3::new(-0.7, 0.0, -0.7).normalize(),
                        indoor: 0.25,
                    });
                    renderer.push_env_probe(EnvProbe {
                        pos: Vec3::new(16.0, 3.0, 14.0),
                        radius: 30.0,
                        sky_color: [0.10, 0.20, 0.30],
                        ground_color: [0.06, 0.10, 0.14],
                        accent_color: [0.18, 0.85, 1.0],
                        accent_dir: Vec3::new(0.8, 0.0, 0.6).normalize(),
                        indoor: 0.20,
                    });
                }
                MapId::GraphicsLab => {
                    renderer.push_env_probe(EnvProbe {
                        pos: Vec3::new(0.0, 2.2, -16.0),
                        radius: 10.5,
                        sky_color: [0.12, 0.15, 0.18],
                        ground_color: [0.06, 0.065, 0.07],
                        accent_color: [0.45, 0.65, 0.85],
                        accent_dir: Vec3::Z,
                        indoor: 0.92,
                    });
                    renderer.push_env_probe(EnvProbe {
                        pos: Vec3::new(-12.0, 2.5, 0.0),
                        radius: 16.0,
                        sky_color: [0.24, 0.16, 0.30],
                        ground_color: [0.12, 0.08, 0.14],
                        accent_color: [0.95, 0.24, 0.68],
                        accent_dir: Vec3::NEG_X,
                        indoor: 0.15,
                    });
                }
                MapId::BigCity | MapId::EmptyCity => {
                    let cam = renderer.camera_pos();
                    let snap = Vec3::new((cam.x / 64.0).round() * 64.0, 4.0, (cam.z / 64.0).round() * 64.0);
                    renderer.push_env_probe(EnvProbe {
                        pos: snap,
                        radius: 48.0,
                        sky_color: [0.22, 0.26, 0.34],
                        ground_color: [0.12, 0.12, 0.13],
                        accent_color: [0.30, 0.24, 0.18],
                        accent_dir: Vec3::Z,
                        indoor: 0.18,
                    });
                }
                _ => {}
            }
        }

        for (i, siren) in self.sirens.iter().enumerate() {
            if !self.lamp_counts(siren.pos, renderer.camera_pos()) {
                continue;
            }
            if matches!(siren.kind, SirenKind::Red | SirenKind::Orange) {
                self.render_beacon(renderer, siren, time, i % 3 != 2);
                continue;
            }
            draw_siren(renderer, siren, time, true);
        }
    }
}

/// Lamps of a light bar, flashing when it is `on`, and what they light.
pub fn draw_siren(renderer: &mut Renderer, siren: &Siren, time: f32, on: bool) {
    let cycle = (time * 1.6 + siren.phase).fract();
    // Double strobe per half cycle: left lamp in the first half, right lamp in the second.
    let strobe = ((cycle * 2.0).fract() * 4.0).fract() < 0.55;
    let left_on = on && cycle < 0.5 && strobe;
    let right_on = on && cycle >= 0.5 && strobe;
    let (lc, rc) = match siren.kind {
        SirenKind::Police => ([1.0, 0.05, 0.04], [0.08, 0.25, 1.0]),
        _ => ([1.0, 0.06, 0.04], [1.0, 0.92, 0.85]),
    };
    for (side, lit, c) in [(-1.0_f32, left_on, lc), (1.0, right_on, rc)] {
        let p = siren.pos + siren.rot * Vec3::new(side * 0.38, 0.0, 0.0);
        let m = glam::Mat4::from_scale_rotation_translation(Vec3::new(0.42, 0.16, 0.30), siren.rot, p);
        let (k, a) = if lit { (1.0, 3.6) } else { (0.25, 1.02) };
        renderer.submit(
            MeshId::Box,
            InstanceRaw::new(m, [c[0] * k, c[1] * k, c[2] * k, a]),
            p,
            0.5,
        );
    }
    if left_on || right_on {
        let c = if left_on { lc } else { rc };
        renderer.push_point_light(siren.pos + Vec3::Y * 0.6, 11.0, c, 3.2);
    }
}

/// Walks from all around the arena, as the hostiles do, to the first landing point.
#[cfg(test)]
fn assert_reachable(world: &World) {
    let mut nav = crate::game::nav::Nav::new(world);
    let goal = crate::game::insertion::Insertion::pads(world.map_id)[0];
    for k in 0..32 {
        let from = Vec2::from_angle(k as f32 * std::f32::consts::TAU / 32.0) * world.arena_half_size * 0.9;
        let mut p = world.resolve_circle(from, 0.75);
        for _ in 0..2600 {
            p = world.resolve_circle(p + nav.steer(p, goal) * 0.1, 0.42);
        }
        assert!(p.distance(goal) < 2.0, "from {from}: stuck at {p}");
    }
}

/// Props that bullets fly over but that stop the ones that come lower.
fn is_low_wall(mesh: MeshId) -> bool {
    matches!(mesh, MeshId::Sandbag | MeshId::Crate | MeshId::Barrier | MeshId::JerseyBarrier | MeshId::StripedBarrier)
}

/// Cell size of a `SpatialGrid` that covers an arena, at least `min`.
pub fn cell_for(arena_half_size: f32, min: f32) -> f32 {
    min.max((arena_half_size + 4.0) * 2.0 / wiel_engine::spatial::GRID_DIM as f32)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn push_prop(
    props: &mut Vec<StaticProp>,
    mesh: MeshId,
    xz: Vec2,
    yaw: f32,
    scale: Vec3,
    color: [f32; 4],
    local_box_size: Option<Vec3>,
    blocks_bullets: bool,
) {
    let base_y = terrain_height(xz.x, xz.y);
    let y = match mesh {
        MeshId::Barrel | MeshId::Cylinder | MeshId::Box => base_y + 0.5 * scale.y,
        _ => base_y,
    };
    let pos = Vec3::new(xz.x, y, xz.y);
    let rotation = Quat::from_rotation_y(yaw);
    let transform = Transform {
        position: pos,
        rotation,
        scale,
    };
    let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, pos);
    let instance = InstanceRaw::new(model, color);

    let (center, radius, collider) = match mesh {
        MeshId::Tree | MeshId::DeadTree | MeshId::AlienHiveSpire => {
            let h = if mesh == MeshId::AlienHiveSpire { 7.0 } else { 5.5 } * scale.y;
            let r = 2.6 * scale.x.max(scale.z).max(h * 0.52);
            let col = local_box_size.map(|sz| Aabb {
                min: Vec3::new(xz.x - sz.x * 0.5, base_y, xz.y - sz.z * 0.5),
                max: Vec3::new(xz.x + sz.x * 0.5, base_y + sz.y, xz.y + sz.z * 0.5),
            });
            (Vec3::new(xz.x, base_y + h * 0.5, xz.y), r, col)
        }
        _ => {
            let sz = local_box_size.unwrap_or(Vec3::ONE * scale);
            let c = yaw.cos().abs();
            let s = yaw.sin().abs();
            // Slightly tighter than raw rotated bbox so angled walls/sandbags feel natural to walk past.
            let half_x = (sz.x * c + sz.z * s) * 0.44;
            let half_z = (sz.x * s + sz.z * c) * 0.44;
            let col = local_box_size.map(|_| Aabb {
                min: Vec3::new(xz.x - half_x, base_y, xz.y - half_z),
                max: Vec3::new(xz.x + half_x, base_y + sz.y, xz.y + half_z),
            });
            let r = (sz * 0.55).length() + 0.35;
            (Vec3::new(xz.x, base_y + sz.y * 0.5, xz.y), r, col)
        }
    };

    props.push(StaticProp {
        mesh,
        transform,
        color,
        instance,
        center,
        radius,
        collider,
        footprint: local_box_size.filter(|_| !matches!(mesh, MeshId::Tree | MeshId::DeadTree | MeshId::AlienHiveSpire)),
        blocks_bullets,
        dynamic: false,
    });
}

/// Purely visual static prop with an arbitrary rotation (no collider, never blocks bullets).
fn push_visual(props: &mut Vec<StaticProp>, mesh: MeshId, pos: Vec3, rotation: Quat, scale: Vec3, color: [f32; 4]) {
    let model = glam::Mat4::from_scale_rotation_translation(scale, rotation, pos);
    props.push(StaticProp {
        mesh,
        transform: Transform {
            position: pos,
            rotation,
            scale,
        },
        color,
        instance: InstanceRaw::new(model, color),
        center: pos,
        radius: scale.max_element() * 0.9 + 0.3,
        collider: None,
        footprint: None,
        blocks_bullets: false,
        dynamic: false,
    });
}

fn add_earth_landmarks(props: &mut Vec<StaticProp>, rng: &mut StdRng) {
    let tau = std::f32::consts::TAU;

    // Farmhouse ruins: 4 walls with a doorway gap and a collapsed roof slab, between supply caches.
    for (k, angle) in [0.42 + 0.5 / 12.0 * tau, 0.42 + 4.5 / 12.0 * tau, 0.42 + 8.5 / 12.0 * tau]
        .into_iter()
        .enumerate()
    {
        let c = Vec2::new(angle.cos(), angle.sin()) * 36.0;
        let yaw = angle + std::f32::consts::FRAC_PI_2;
        let fwd = Vec2::new(yaw.sin(), yaw.cos());
        let right = Vec2::new(fwd.y, -fwd.x);
        let grey = rng.gen_range(0.92..1.08);
        let col = [grey, grey * 0.97, grey * 0.93, 1.0];
        let walls = [
            (fwd * 3.2, yaw, 1.0),
            (-fwd * 3.2 + right * 1.4, yaw, 0.6), // doorway gap on the side facing the arena
            (right * 3.2, yaw + std::f32::consts::FRAC_PI_2, 1.0),
            (-right * 3.2, yaw + std::f32::consts::FRAC_PI_2, if k == 1 { 0.55 } else { 1.0 }),
        ];
        for (off, wyaw, sx) in walls {
            push_prop(props, MeshId::HouseWall, c + off, wyaw, Vec3::new(1.6 * sx, 1.15, 1.0), col, Some(Vec3::new(6.4 * sx, 2.76, 0.72)), true);
        }
        // Collapsed roof slab leaning into the interior + rubble
        let base = terrain_height(c.x, c.y);
        push_visual(
            props,
            MeshId::Box,
            Vec3::new(c.x, base + 1.2, c.y),
            Quat::from_rotation_y(yaw) * Quat::from_rotation_z(0.38),
            Vec3::new(5.6, 0.18, 4.2),
            [0.42, 0.30, 0.24, 1.0],
        );
        for _ in 0..4 {
            let off = Vec2::new(rng.gen_range(-2.2..2.2), rng.gen_range(-2.2..2.2));
            let p = c + off;
            let s = rng.gen_range(0.3..0.6);
            let tilt = Quat::from_euler(glam::EulerRot::YXZ, rng.gen_range(0.0..tau), rng.gen_range(-0.4..0.4) * 0.2, rng.gen_range(-0.4..0.4) * 0.2);
            push_visual(props, MeshId::Rubble, Vec3::new(p.x, terrain_height(p.x, p.y), p.y), tilt, Vec3::splat(s * 1.6), [1.0; 4]);
        }
    }

    // Wooden watchtower overlooking the outpost
    let tower = Vec2::new(-15.0, 13.0);
    push_visual(props, MeshId::Watchtower, Vec3::new(tower.x, terrain_height(tower.x, tower.y), tower.y), Quat::IDENTITY, Vec3::ONE, [1.0; 4]);
    if let Some(p) = props.last_mut() {
        p.center.y += 3.6;
        p.radius = 4.8;
    }
    // Invisible (zero-scale) leg colliders
    for (dx, dz) in [(-1.1_f32, -1.1_f32), (1.1, -1.1), (-1.1, 1.1), (1.1, 1.1)] {
        push_prop(props, MeshId::Box, tower + Vec2::new(dx, dz), 0.0, Vec3::ZERO, [1.0; 4], Some(Vec3::new(0.25, 5.0, 0.25)), false);
    }

    // Burned-out truck on the main road
    let truck = Vec2::new(14.0, -21.0);
    let tyaw = 0.35_f32;
    // Supply crates scattered earlier must not clip into the wreck
    props.retain(|p| p.mesh != MeshId::Crate || Vec2::new(p.center.x, p.center.z).distance(truck) > 4.0);
    push_prop(props, MeshId::Truck, truck, tyaw, Vec3::ONE, [1.0; 4], Some(Vec3::new(2.3, 2.8, 6.0)), true);

    // Fuel depot: barrel cluster + jerry cans behind sandbags
    let depot = Vec2::new(-31.0, -9.0);
    for i in 0..9 {
        let off = Vec2::new((i % 3) as f32 * 0.8 - 0.8, (i / 3) as f32 * 0.8 - 0.8);
        let col = if i % 4 == 0 { [0.55, 0.15, 0.10, 1.0] } else { [0.22, 0.30, 0.18, 1.0] };
        push_prop(props, MeshId::Barrel, depot + off, 0.0, Vec3::new(0.66, 1.0, 0.66), col, Some(Vec3::new(0.66, 1.0, 0.66)), true);
    }
    for (off, y) in [(Vec2::new(0.0, 2.3), 0.0_f32), (Vec2::new(2.3, 0.0), 1.57)] {
        push_prop(props, MeshId::Sandbag, depot + off, y, Vec3::ONE, [1.0, 0.97, 0.92, 1.0], Some(Vec3::new(2.3, 1.0, 0.82)), false);
    }

    // Barbed-wire fence lines funnelling the northern approaches
    for (start, end) in [(Vec2::new(-10.0, 30.0), Vec2::new(6.0, 33.0)), (Vec2::new(30.0, 6.0), Vec2::new(33.0, -8.0))] {
        let d = end - start;
        let len = d.length();
        let dir = d / len;
        let fyaw = dir.x.atan2(dir.y);
        let posts = (len / 2.5) as i32;
        for k in 0..posts {
            let p = start + dir * ((k as f32 + 0.5) * len / posts as f32);
            let ground = Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
            push_visual(props, MeshId::BarbedWire, ground, Quat::from_rotation_y(fyaw), Vec3::new(1.0, 1.0, len / posts as f32 / 2.5), [1.0; 4]);
        }
        let mid = start + d * 0.5;
        // Invisible (zero-scale) collider: fence blocks movement but not bullets
        push_prop(props, MeshId::Box, mid, fyaw, Vec3::ZERO, [1.0; 4], Some(Vec3::new(0.3, 1.2, len)), false);
    }
}

/// Rotation that stands a prop on the local terrain slope with the given heading.
fn on_slope(p: Vec2, yaw: f32) -> (Vec3, Quat) {
    let h = |dx: f32, dz: f32| terrain_height(p.x + dx, p.y + dz);
    let n = Vec3::new(h(-0.8, 0.0) - h(0.8, 0.0), 1.6, h(0.0, -0.8) - h(0.0, 0.8)).normalize();
    (Vec3::new(p.x, h(0.0, 0.0), p.y), Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(yaw))
}

/// Projects a direction onto the square arena limit (52 m half size) plus a 1 m margin.
fn past_rim(p: Vec2) -> Vec2 {
    p * (53.0 / p.abs().max_element().max(1e-3))
}

/// Jittered-grid grass where the terrain painter also shows meadow, skipping prop footprints.
fn scatter_grass(props: &[StaticProp]) -> Vec<InstanceRaw> {
    let mut rng = StdRng::seed_from_u64(0x6EA5_5EED);
    let mut out = Vec::with_capacity(1400);
    let step = 1.9_f32;
    let n = (54.0 / step) as i32;
    for gx in -n..=n {
        for gz in -n..=n {
            let p = Vec2::new(gx as f32 + rng.gen_range(-0.45..0.45), gz as f32 + rng.gen_range(-0.45..0.45)) * step;
            let (yaw, s, dry) = (rng.gen_range(0.0..std::f32::consts::TAU), rng.gen_range(0.75..1.25), rng.gen_range(0.82..1.12));
            let cover = grass_cover(p.x, p.y);
            if cover < 0.35 {
                continue;
            }
            let blocked = props.iter().any(|q| {
                q.collider.is_some_and(|c| {
                    p.x > c.min.x - 0.7 && p.x < c.max.x + 0.7 && p.y > c.min.z - 0.7 && p.y < c.max.z + 0.7
                })
            });
            if blocked {
                continue;
            }
            let (pos, rot) = on_slope(p, yaw);
            let model = glam::Mat4::from_scale_rotation_translation(Vec3::new(s, s * (0.55 + 0.6 * cover), s), rot, pos);
            out.push(InstanceRaw::new(model, [dry * 1.03, dry, dry * 0.92, 1.0]));
        }
    }
    out
}

/// Visual-only debris and rocks. Uses its own RNG so gameplay layout stays bit-identical.
fn add_earth_dressing(props: &mut Vec<StaticProp>) {
    let tau = std::f32::consts::TAU;
    let mut rng = StdRng::seed_from_u64(0x0DEB_1215);
    // Rubble spilled at the foot of every ruined wall
    let walls: Vec<(Vec3, Quat)> = props.iter().filter(|p| p.mesh == MeshId::RuinWall).map(|p| (p.transform.position, p.transform.rotation)).collect();
    for (pos, rot) in walls {
        let side = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
        let o = pos + rot * Vec3::new(rng.gen_range(-1.6..1.6), 0.0, side * 0.55);
        let (g, q) = on_slope(Vec2::new(o.x, o.z), rng.gen_range(0.0..tau));
        push_visual(props, MeshId::Rubble, g, q, Vec3::splat(rng.gen_range(0.45..0.75)), [1.0; 4]);
    }
    for i in 0..70 {
        let (a, r) = (rng.gen_range(0.0..tau), rng.gen_range(14.0..54.0_f32));
        let p = Vec2::new(a.cos(), a.sin()) * r;
        // Ankle-high stones inside the arena; boulders only past the playable edge
        let s = if i % 4 == 0 { rng.gen_range(0.8..1.6) } else { rng.gen_range(0.10..0.28) };
        let p = if s > 0.5 { past_rim(p) * rng.gen_range(1.02..1.15) } else { p };
        let (g, q) = on_slope(p, rng.gen_range(0.0..tau));
        let k = rng.gen_range(0.8..1.1);
        push_visual(props, MeshId::Rock, g, q, Vec3::new(s, s * rng.gen_range(0.7..1.1), s), [k, k * 0.96, k * 0.88, 1.0]);
    }
}

/// Visual-only hive growth: resin roots, basalt boulders and vaulted arches at the arena rim.
fn add_hive_dressing(props: &mut Vec<StaticProp>) {
    let tau = std::f32::consts::TAU;
    let mut rng = StdRng::seed_from_u64(0x0A11_E4D0);
    for i in 0..58 {
        let a = i as f32 / 58.0 * tau + rng.gen_range(-0.2..0.2);
        let p = Vec2::new(a.cos(), a.sin()) * rng.gen_range(19.0..50.0_f32);
        let (g, q) = on_slope(p, rng.gen_range(0.0..tau));
        let s = rng.gen_range(0.8..1.7);
        if (p - DROPSHIP_PAD).length() > 11.0 {
            push_visual(props, MeshId::HiveTendrils, g, q, Vec3::new(s, s * 0.9, s), [0.44, 0.54, 0.54, 1.0]);
            if let Some(p) = props.last_mut() {
                p.radius = 3.4 * s;
            }
        }
    }
    for i in 0..90 {
        let p = Vec2::from_angle(rng.gen_range(0.0..tau)) * rng.gen_range(11.0..52.0_f32);
        let s = if i % 5 == 0 { rng.gen_range(1.0..2.2) } else { rng.gen_range(0.10..0.32) };
        let p = if s > 0.5 { past_rim(p) * rng.gen_range(1.02..1.15) } else { p };
        let (g, q) = on_slope(p, rng.gen_range(0.0..tau));
        push_visual(props, MeshId::Rock, g, q, Vec3::new(s, s * rng.gen_range(0.7..1.3), s), [0.55, 0.57, 0.62, 1.0]);
    }
    // Arches stand just past the square arena limit, so nobody can walk through their legs.
    for i in 0..9 {
        let a = i as f32 / 9.0 * tau + 0.2;
        let p = past_rim(Vec2::from_angle(a)) * 1.04;
        let ground = Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
        let s = rng.gen_range(1.1..1.6);
        push_visual(props, MeshId::HiveArch, ground, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 - a), Vec3::splat(s), [0.46, 0.57, 0.58, 1.0]);
        if let Some(p) = props.last_mut() {
            p.center.y += 2.5 * s;
            p.radius = 5.2 * s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::custom::water::Palette;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn water_sample_carrier_sea_is_swimmable_and_deck_is_dry() {
        set_ground_profile(GroundProfile::Carrier);
        let world = World::generate(MapId::Carrier);
        assert!(world.water_sample(Vec2::ZERO).is_none(), "carrier flight deck should be dry");
        let sea = world.water_sample(Vec2::new(60.0, 0.0)).expect("open sea around carrier should have water");
        assert!(sea.swimmable);
        assert_eq!(sea.surface_y, 0.0);
        assert!(sea.depth > 10.0, "expected deep sea, got {}", sea.depth);
        assert_eq!(sea.palette, Palette::Atlantic);
        let (sub, depth) = world.submersion(Vec3::new(60.0, -2.5, 0.0)).expect("underwater point should be submerged");
        assert_eq!(sub.palette, Palette::Atlantic);
        assert!((depth - 2.5).abs() < 1e-3);
        assert!(world.submersion(Vec3::new(60.0, 0.5, 0.0)).is_none(), "above sea level should not be submerged");
    }

    #[test]
    fn water_sample_earth_outpost_is_none() {
        set_ground_profile(GroundProfile::Rolling);
        let world = World::generate(MapId::EarthOutpost);
        assert!(world.water_sample(Vec2::ZERO).is_none());
        assert!(world.submersion(Vec3::new(0.0, -1.0, 0.0)).is_none());
    }

    #[test]
    fn water_sample_normandy_sea_is_swimmable_and_beach_is_dry() {
        set_ground_profile(GroundProfile::Normandy);
        let world = World::generate(MapId::Normandy);
        assert!(world.water_sample(Vec2::new(0.0, 0.0)).is_none(), "inland beach should be dry");
        let sea = world.water_sample(Vec2::new(0.0, -130.0)).expect("Normandy sea should have water");
        assert!(sea.swimmable);
        assert_eq!(sea.surface_y, 0.0);
        assert!(sea.bed_y < -1.0 && sea.depth > 1.0, "expected swimmable sea depth, got {sea:?}");
        assert_eq!(sea.palette, Palette::Atlantic);
    }
}
