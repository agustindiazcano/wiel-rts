//! Maps made in the editor: the ground, its water, the grass and what burns or shines on it.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::town::Town;
use super::{on_slope, Burn, Fire, SpillLight, World};
use crate::game::custom::{Blaze, Ground, Made, Mark, Season, What};
use crate::game::ids::{MapId, MeshId};
use crate::game::models::{custom, custom_tile, terrain_height};

/// Half side of what is drawn past the edge of the ground.
const BEYOND: f32 = 1600.0;
/// Maps with an arena larger than this find their way by parts.
const WIDE: f32 = 150.0;
/// Meters from which a building is drawn as a plain one, in each graphics mode, and as a single mesh if it has it.
const PLAIN: [f32; 2] = [220.0, 420.0];
const WHOLE: f32 = 60.0;

impl World {
    /// The map as it was saved, without its objects.
    pub fn made(made: Made) -> Self {
        made.land.publish_all();
        let mut world = Self::finalize(Vec::new(), made.land.size.arena(), MapId::Custom, [1.0; 4]);
        world.made = Some(Box::new(made));
        world.raise_buildings();
        world.light_up();
        world
    }

    /// Too large for paths over the whole map.
    pub fn wide(&self) -> bool {
        self.map_id.is_open() || self.made.is_some() && self.arena_half_size > WIDE
    }

    /// Puts up the buildings of the map as its marks say, on level ground; what stands around goes up or down with it.
    /// Returns whether any of them changed.
    pub fn raise_buildings(&mut self) -> bool {
        let Some(made) = &self.made else { return false };
        let plots = || made.plan.marks.iter().filter_map(Mark::plot);
        if !plots().map(|p| (p.lo, p.hi)).eq(made.land.pads().iter().map(|p| (p.lo, p.hi))) {
            let boxes: Vec<_> = plots().map(|p| (p.lo, p.hi)).collect();
            self.shift(&mut Vec::new(), None, |land| land.set_pads(boxes.into_iter()));
        }
        self.settle_buildings()
    }

    /// Makes the town again if its buildings are others or the ground under them moved.
    fn settle_buildings(&mut self) -> bool {
        let Some(made) = &self.made else { return false };
        let list = || made.plan.marks.iter().filter_map(Mark::plot).zip(made.land.pads());
        let there = self.town.iter().flat_map(|t| &t.buildings).map(|b| (b.kind, b.at, b.turn, b.base, b.tint));
        if list().map(|(p, pad)| (p.kind, p.at, p.turn, pad.y, p.tint)).eq(there) {
            return false;
        }
        let mut town = Town::new();
        for (p, pad) in list() {
            town.build_on(p.kind, p.at.into(), p.turn, p.tint, pad.y);
        }
        (town.far, town.whole_from) = (Some(PLAIN), Some(WHOLE));
        self.town = (!town.buildings.is_empty()).then(|| town.into());
        true
    }

    /// Fires, smoke and lamps of the map, after they were changed.
    pub fn light_up(&mut self) {
        let Some(made) = &self.made else { return };
        self.fires.clear();
        self.spill_lights.clear();
        self.spawn_points.clear();
        for m in &made.plan.marks {
            let at = Vec3::new(m.pos.x, terrain_height(m.pos.x, m.pos.y).max(0.0), m.pos.y);
            let mut lamp = |up: f32, color, radius, intensity| self.spill_lights.push(SpillLight { pos: at + Vec3::Y * up, color, radius, intensity });
            match m.kind.what {
                What::Lamp(color) => lamp(2.6, color, 16.0, 4.0),
                What::Blaze(b) => {
                    let (size, burn) = match b {
                        Blaze::Fire => (0.55, Burn::Camp),
                        Blaze::Big => (1.7, Burn::Wreck),
                        Blaze::Smoke => (1.5, Burn::Smoke),
                        Blaze::Steam => (0.9, Burn::Steam),
                    };
                    match b {
                        Blaze::Fire => lamp(1.0, [1.0, 0.55, 0.20], 10.0, 2.6),
                        Blaze::Big => lamp(2.4, [1.0, 0.50, 0.18], 20.0, 4.0),
                        _ => {}
                    }
                    self.fires.push(Fire { burn, ..Fire::new(at + Vec3::Y * 0.3, size) });
                }
                What::Entry => self.spawn_points.push(m.pos),
                _ => {}
            }
        }
        // Lamp props placed directly from the palette cast real light around them.
        for p in self.props.iter().filter(|p| !p.is_removed()) {
            let (up, color, radius, intensity) = match p.mesh {
                MeshId::Lantern => (3.35, [1.0, 0.78, 0.42], 13.0, 2.2),
                MeshId::StreetLamp => (5.2, [1.0, 0.86, 0.62], 18.0, 2.6),
                _ => continue,
            };
            self.spill_lights.push(SpillLight {
                pos: p.transform.position + Vec3::Y * (up * p.transform.scale.y),
                color,
                radius,
                intensity,
            });
        }
    }

    /// Changes the ground with `f`; the objects and the buildings on it go up and down with it.
    pub fn reshape(&mut self, lifts: &mut Vec<(usize, f32)>, reach: Option<(Vec2, Vec2)>, f: impl FnOnce(&mut custom::Land)) {
        // A building takes along the ground around it, past the reach of the brush.
        let built = self.made.as_ref().is_some_and(|m| !m.land.pads().is_empty());
        self.shift(lifts, reach.filter(|_| !built), f);
        self.settle_buildings();
    }

    fn shift(&mut self, lifts: &mut Vec<(usize, f32)>, reach: Option<(Vec2, Vec2)>, f: impl FnOnce(&mut custom::Land)) {
        let Some(made) = &mut self.made else { return };
        lifts.clear();
        for (i, p) in self.props.iter().enumerate().filter(|(_, p)| !p.is_removed()) {
            let at = p.xz();
            if reach.is_none_or(|(lo, hi)| at.cmpge(lo - 2.5).all() && at.cmple(hi + 2.5).all()) {
                lifts.push((i, p.transform.position.y - super::edit::base_of(p.mesh, at)));
            }
        }
        f(&mut made.land);
        for &(i, lift) in lifts.iter() {
            let at = self.props[i].transform.position;
            let y = super::edit::base_of(self.props[i].mesh, Vec2::new(at.x, at.z)) + lift;
            if (y - at.y).abs() > 1e-5 {
                self.props[i].shift(Vec3::new(at.x, y, at.z));
            }
        }
    }

    pub(super) fn render_made(&self, renderer: &mut Renderer) {
        let Some(made) = &self.made else { return };
        let plain = InstanceRaw::new(Mat4::IDENTITY, [1.0; 4]);
        let land = &made.land;
        for k in 0..land.size.tiles().pow(2) {
            renderer.submit_uncullable(custom_tile(k), plain);
        }
        if made.plan.global_water() && custom::wet() {
            renderer.submit_uncullable(MeshId::Sea, plain);
        }
        for (_index, water) in made.plan.water.iter().enumerate() {
            let [x, z] = water.center;
            let center = Vec3::new(x, water.level, z);
            let scale = Vec3::new(water.radius, 1.0, water.radius);
            let [r, g, b] = water.color();
            let transform = Mat4::from_scale_rotation_translation(scale, Quat::IDENTITY, center);
            let instance = InstanceRaw::new(transform, [r, g, b, 1.0]);
            #[cfg(feature = "local-water-optics")]
            renderer.submit_water_body_styled(MeshId::LocalWater, instance, wiel_engine::ocean::WaterBody {
                center,
                radius: water.radius,
                palette: water.optics(),
            }, made.shores.sample(_index, water), water.waves);
            #[cfg(not(feature = "local-water-optics"))]
            renderer.submit(MeshId::LocalWater, instance, center, water.radius);
        }
        self.render_beyond(renderer);
        self.render_grass(renderer);
        let color = made.plan.marks.iter().filter_map(|m| if let What::Lamp(c) = m.kind.what { Some((m.pos, c)) } else { None });
        for (p, c) in color {
            // Post with its lamp
            let foot = Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
            let mut part = |up: f32, size: Vec3, tint: [f32; 4]| {
                let at = foot + Vec3::Y * up;
                renderer.submit(MeshId::Cylinder, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, at), tint), at, size.max_element());
            };
            part(1.2, Vec3::new(0.09, 2.4, 0.09), [0.10, 0.10, 0.11, 1.0]);
            part(2.5, Vec3::new(0.30, 0.34, 0.30), [c[0], c[1], c[2], 3.2]);
        }
    }

    /// Level ground around the map, at the height of its lowest border, so that it does not end in the air.
    fn render_beyond(&self, renderer: &mut Renderer) {
        let Some(made) = &self.made else { return };
        let (land, half) = (&made.land, made.land.size.side() * 0.5);
        let (n, heights) = (land.size.nodes(), land.level());
        let (mut low, mut ground) = (f32::MAX, Ground::Grass);
        for k in 0..n {
            for i in [k, (n - 1) * n + k, k * n, k * n + n - 1] {
                if heights[i] < low {
                    (low, ground) = (heights[i], land.paint[i]);
                }
            }
        }
        let [a, b] = ground.tones();
        let winter = made.plan.snow_cover() > 0.6 && low > 0.0;
        let tone = if winter { Ground::Snow.tones()[1] } else { [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5) };
        let tint = [tone[0], tone[1], tone[2], 1.0];
        let wide = (BEYOND - half) * 0.5;
        for (x, z, w, d) in [(half + wide, 0.0, wide, BEYOND), (-half - wide, 0.0, wide, BEYOND), (0.0, half + wide, half, wide), (0.0, -half - wide, half, wide)] {
            let m = Mat4::from_scale_rotation_translation(Vec3::new(w * 2.0, 2.0, d * 2.0), Quat::IDENTITY, Vec3::new(x, low - 1.04, z));
            renderer.submit_uncullable(MeshId::Box, InstanceRaw::new(m, tint));
        }
    }

    /// Grass around the camera, always the same for the same place.
    fn render_grass(&self, renderer: &mut Renderer) {
        const STEP: f32 = 1.9;
        let Some(made) = &self.made else { return };
        let (land, season) = (&made.land, made.plan.season());
        if made.plan.snow_cover() > 0.6 {
            return;
        }
        let tint = match season {
            Season::Spring => [0.92, 1.18, 0.72],
            Season::Autumn => [1.55, 1.02, 0.52],
            _ => [1.0, 1.0, 0.92],
        };
        let reach = crate::game::graphics::plant_reach(renderer, [34.0, 52.0]);
        let eye = renderer.camera_pos();
        let (cx, cz, r) = ((eye.x / STEP) as i32, (eye.z / STEP) as i32, (reach / STEP) as i32);
        let (nodes, half, step) = (land.size.nodes(), land.size.side() * 0.5, land.size.step());
        for gz in cz - r..=cz + r {
            for gx in cx - r..=cx + r {
                let h = (gx as u32).wrapping_mul(0x9E37_79B1) ^ (gz as u32).wrapping_mul(0x85EB_CA6B);
                let h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
                let roll = |bits: u32| ((h >> bits) & 255) as f32 / 255.0;
                let p = Vec2::new(gx as f32 + roll(0) * 0.9, gz as f32 + roll(8) * 0.9) * STEP;
                let (u, v) = ((p.x + half) / step, (p.y + half) / step);
                if u < 0.0 || v < 0.0 || u >= nodes as f32 || v >= nodes as f32 {
                    continue;
                }
                let ground = land.paint[v as usize * nodes + u as usize];
                // Bare spots
                if !ground.grows() || roll(16) < if ground == Ground::Grass { 0.25 } else { 0.55 } {
                    continue;
                }
                let y = terrain_height(p.x, p.y);
                let d2 = Vec3::new(p.x, y, p.y).distance_squared(eye);
                if d2 > reach * reach || made.plan.water_at(p, y - 0.45).is_some() {
                    continue;
                }
                if self.town.as_ref().is_some_and(|t| t.buildings.iter().any(|b| b.holds(p, 0.5))) {
                    continue;
                }
                if crate::game::models::decks::covers(p, 0.8)
                    || self.props.iter().any(|q| {
                        !q.is_removed()
                            && crate::game::models::studio_props::deck(q.mesh)
                                .is_some_and(|d| crate::game::models::decks::covers_prop(d, q.xz(), q.yaw(), q.transform.scale.x, p, 0.8))
                    })
                {
                    continue;
                }
                let (pos, rot) = on_slope(p, roll(4) * 6.28);
                if (rot * Vec3::Y).y < 0.86 {
                    continue;
                }
                let s = 0.75 + 0.5 * roll(12);
                let k = ((1.0 - d2.sqrt() / reach) / 0.3).min(1.0);
                let dry = if ground == Ground::Grass { 1.0 } else { 1.25 };
                let m = Mat4::from_scale_rotation_translation(Vec3::new(s, s * 0.9 * k, s), rot, pos);
                renderer.submit(MeshId::GrassPatch, InstanceRaw::new(m, [tint[0] * dry, tint[1], tint[2], 1.0]), pos, 1.9);
            }
        }
    }

    /// Color that the season gives to a plant.
    pub(super) fn season_tint(&self, mesh: MeshId) -> Option<[f32; 3]> {
        let season = self.made.as_ref()?.plan.season();
        if !matches!(mesh, MeshId::Tree | MeshId::TreeLod | MeshId::StreetTree | MeshId::JungleTree | MeshId::Fern | MeshId::Palm | MeshId::Oak | MeshId::Birch | MeshId::Willow | MeshId::Bush | MeshId::FlowerBush | MeshId::Reeds) {
            return None;
        }
        match season {
            // Only the pines are dark enough to turn white with a tint
            Season::Winter if !matches!(mesh, MeshId::Tree | MeshId::TreeLod) => None,
            Season::Spring => Some([0.95, 1.20, 0.75]),
            Season::Summer => None,
            Season::Autumn => Some([2.3, 1.05, 0.45]),
            Season::Winter => Some([6.0, 3.9, 9.0]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::custom::{kind_named, Recipe, Shape, Size, KINDS};
    use crate::game::models::town;
    use crate::game::nav::Nav;
    use crate::game::world::town::tests::{all_within_reach, windows_open};
    use crate::game::editor::palette::kit;
    use crate::game::models::{set_ground_profile, GroundProfile};

    /// Every building, each on its own hill: somebody on foot gets to all its floors and windows, and shoots out of them.
    #[test]
    fn buildings_stand_on_hills_and_every_floor_can_be_reached() {
        set_ground_profile(GroundProfile::Custom);
        let recipe = Recipe { size: Size::Large, shape: Shape::Hills, ground: Ground::Grass, seed: 4 };
        let mut made = Made::new(0, recipe);
        let kinds = KINDS.iter().filter(|k| matches!(k.what, What::Building(..)));
        for (n, k) in kinds.enumerate() {
            let at = Vec2::new((n % 6) as f32 * 76.0 - 190.0, (n / 6) as f32 * 72.0 - 180.0);
            made.plan.marks.push(Mark::new(k, at + 0.3, n as f32 * std::f32::consts::FRAC_PI_2));
        }
        let raw = made.land.heights.clone();
        let mut world = World::made(made);
        let town = world.town.as_ref().unwrap();
        assert_eq!(town.buildings.len(), 34);
        let (low, high) = town.buildings.iter().fold((f32::MAX, f32::MIN), |(a, b), t| (a.min(t.base), b.max(t.base)));
        assert!(high - low > 4.0, "they are not on hills: {low} {high}");
        for b in &town.buildings {
            for c in [b.lo, b.hi, (b.lo + b.hi) * 0.5] {
                assert!((terrain_height(c.x, c.y) - b.base).abs() < 1e-3, "{:?} {}", b.kind, b.at);
            }
        }
        let nav = Nav::new(&world);
        all_within_reach(&world, nav, Vec2::ZERO);
        windows_open(&world);
        assert!(world.made.as_ref().unwrap().land.heights == raw);
        // Without them the land is what it was
        world.made.as_mut().unwrap().plan.marks.clear();
        assert!(world.raise_buildings() && world.town.is_none() && !world.raise_buildings());
        assert!(world.made.as_ref().unwrap().land.level() == raw);
    }

    #[test]
    fn what_stands_next_to_a_building_goes_with_its_ground() {
        set_ground_profile(GroundProfile::Custom);
        let recipe = Recipe { size: Size::Medium, shape: Shape::Hills, ground: Ground::Grass, seed: 9 };
        let mut world = World::made(Made::new(0, recipe));
        let spots = [Vec2::new(60.0, 40.0), Vec2::new(68.0, 47.0), Vec2::new(52.0, 40.0)];
        world.props.extend(spots.map(|p| kit("crate").unwrap().build(p)));
        let lift = |w: &World| spots.iter().zip(&w.props).map(|(p, q)| q.transform.position.y - terrain_height(p.x, p.y)).collect::<Vec<_>>();
        let (was, y) = (lift(&world), world.props[0].transform.position.y);
        world.made.as_mut().unwrap().plan.marks.push(Mark::new(kind_named("flats").unwrap(), Vec2::new(60.0, 40.0), 0.0));
        assert!(world.raise_buildings());
        assert!((world.props[0].transform.position.y - y).abs() > 0.05, "it was level already");
        assert!(lift(&world).iter().zip(&was).all(|(a, b)| (a - b).abs() < 1e-3));
        // The brush raises the building too
        let base = world.town.as_ref().unwrap().buildings[0].base;
        world.reshape(&mut Vec::new(), Some((Vec2::new(50.0, 30.0), Vec2::new(70.0, 50.0))), |land| {
            let area = land.around(Vec2::new(60.0, 40.0), 24.0).unwrap();
            land.alter(area, |_, h, g| (h + 3.0, g));
        });
        assert!((world.town.as_ref().unwrap().buildings[0].base - base - 3.0).abs() < 1e-3);
        assert!(lift(&world).iter().zip(&was).all(|(a, b)| (a - b).abs() < 1e-3));
        assert_eq!(town::plan(town::Kind::Flats).storeys, world.town.as_ref().unwrap().buildings[0].storeys);
    }

    #[test]
    fn objects_follow_the_ground_and_nobody_walks_into_a_lake() {
        set_ground_profile(GroundProfile::Custom);
        let recipe = Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 };
        let mut world = World::made(Made::new(0, recipe));
        world.props.push(kit("crate").unwrap().build(Vec2::new(10.0, 10.0)));
        world.index_colliders();
        let before = world.props[0].transform.position.y;
        let mut lifts = Vec::new();
        world.reshape(&mut lifts, None, |land| {
            let area = land.around(Vec2::new(10.0, 10.0), 5.0).unwrap();
            land.alter(area, |_, h, g| (h + 3.0, g));
            let lake = land.around(Vec2::new(-20.0, 0.0), 8.0).unwrap();
            land.alter(lake, |_, _, g| (-4.0, g));
        });
        assert!((world.props[0].transform.position.y - before - 3.0).abs() < 1e-3);
        assert!(!world.walkable(Vec2::new(-20.0, 0.0)) && world.walkable(Vec2::ZERO));
        let shore = world.resolve_circle(Vec2::new(-20.0, 0.0), 0.4);
        assert!(world.walkable(shore) && shore.distance(Vec2::new(-20.0, 0.0)) < 14.0, "{shore}");
    }

    #[test]
    fn lantern_prop_casts_spill_light_and_bridge_hides_editor_grass() {
        set_ground_profile(GroundProfile::Custom);
        let mut world = World::made(Made::new(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 2 }));
        assert!(world.spill_lights.is_empty());
        world.props.push(kit("lantern").unwrap().build(Vec2::new(6.0, 4.0)));
        world.light_up();
        assert_eq!(world.spill_lights.len(), 1);
        assert!((world.spill_lights[0].pos.x - 6.0).abs() < 1e-3 && world.spill_lights[0].pos.y > 2.5);

        // Even with decks cleared (editor mode), grass tufts over a bridge prop are suppressed.
        crate::game::models::decks::clear();
        let deck = crate::game::models::studio_props::deck(MeshId::WoodBridge).unwrap();
        assert!(crate::game::models::decks::covers_prop(deck, Vec2::ZERO, 0.0, 1.0, Vec2::new(0.0, 2.0), 0.8));
        assert!(!crate::game::models::decks::covers_prop(deck, Vec2::ZERO, 0.0, 1.0, Vec2::new(10.0, 2.0), 0.8));
    }

    #[test]
    fn vehicle_crosses_wood_bridge_over_river() {
        set_ground_profile(GroundProfile::Custom);
        let mut made = Made::new(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 3 });
        // Dig a river channel along X (z in -4..4) with banks at y = 1.6 m.
        made.land.heights.fill(1.6);
        let river = made.land.around(Vec2::ZERO, 6.0).unwrap();
        made.land.alter(river, |p, h, g| if p.y.abs() < 3.8 { (-1.6, g) } else { (h, g) });
        let mut world = World::made(made);
        let mut bridge = kit("bridge_wood").unwrap().build(Vec2::ZERO);
        bridge.shift(Vec3::new(0.0, 0.0, 0.0));
        world.props.push(bridge);
        world.index_colliders();
        // Activate decks as in play mode and verify terrain_height carries a vehicle across.
        let deck = crate::game::models::studio_props::deck(MeshId::WoodBridge).unwrap();
        crate::game::models::decks::clear();
        crate::game::models::decks::lay(deck, Vec2::ZERO, 0.0, 0.0, 1.0);
        // Sample the wheel track of a Humvee (track half-width ~1.0 m) from south bank (+8) to north bank (-8).
        for step in -8..=8 {
            let z = step as f32;
            for side in [-0.95f32, 0.0, 0.95] {
                let h = terrain_height(side, z);
                assert!(h > 1.2, "wheel at ({side}, {z}) dipped into river: y={h}");
            }
        }
        crate::game::models::decks::clear();
    }
}
