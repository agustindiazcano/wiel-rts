//! Joins the maps made in the editor with the game: opening and creating them, putting their units in
//! place, their weather, and the meshes of a ground that changes while it is sculpted.

use std::time::{Duration, Instant};

use glam::{Vec2, Vec3};

use wiel_engine::mesh::{build_parallel, OptimizedMesh};
use wiel_engine::renderer::Renderer;

use super::custom::{Made, Recipe, Season, Waves, Weather, What, SLOTS};
use super::ids::MapId;
use super::models::{custom, custom_tile, terrain_height};
use super::weapons::WeaponKind;
use super::weather::WeatherShow;
use super::world::World;
use super::zombie::Post;
use super::Game;

/// Nest of the hostiles placed by hand: they wait there until somebody comes close.
const CAMP: u8 = 254;
/// Squad that a map gets when nobody was placed on it.
const DEFAULT_SQUAD: usize = 4;

#[derive(Default)]
pub struct Workshop {
    /// Map that `switch_map` opens.
    pub slot: usize,
    /// Every mesh of the game: the renderer takes the whole list when the ground changes.
    pub meshes: Vec<OptimizedMesh>,
    /// Large ones of the other maps, out of the list while the ground is sculpted: it is sent whole with every change.
    aside: Vec<(usize, OptimizedMesh)>,
    pub weather: WeatherShow,
    /// When the ground may be sent again, so that sculpting does not take every frame.
    due: Option<Instant>,
    /// Milliseconds that the last change of the ground took.
    pub cost: f32,
}

impl Game {
    pub fn open_made(&mut self, slot: usize) {
        self.workshop.slot = slot.min(SLOTS - 1);
        self.switch_map(MapId::Custom);
    }

    /// Replaces the map in `slot` with a new one and opens the editor on it. A map that was there is kept as `.bak`.
    pub fn create_made(&mut self, slot: usize, recipe: Recipe) {
        let slot = slot.min(SLOTS - 1);
        if let Some(dir) = &self.editor.dir {
            let world = World::made(Made::new(slot, recipe));
            let text = super::editor::file::write(&world, &[]);
            if let Err(e) = super::editor::file::store(&super::editor::file::slot_path(dir, slot), &text, true) {
                println!("cannot write map {}: {e}", slot + 1);
            }
        }
        self.open_made(slot);
        self.enter_editor();
    }

    /// Looks at which maps are saved, for the menu.
    pub(super) fn list_made(&mut self) {
        self.menu.made = std::array::from_fn(|k| self.editor.recipe(k));
        self.menu.made_here = self.world.made.as_ref().map(|m| m.slot);
    }

    /// Units and effects of the map in their places.
    pub(super) fn populate(&mut self) {
        self.storm.wild = None;
        self.world.light_up();
        let Some(made) = &self.world.made else { return };
        self.storm.wild = made.plan.bolts();
        self.menu.time_of_day = made.plan.time();
        self.zombies.set_map(&self.world);
        self.allies.reset();
        self.vehicles.list.clear();
        let (start, yaw) = made.start();
        (self.player.position, self.player.yaw) = (self.world.resolve_circle(start, 0.42), yaw);
        let mut squad = 0;
        for m in &made.plan.marks {
            let (at, yaw) = (m.pos, m.yaw);
            match m.kind.what {
                What::Squad(role) => {
                    self.allies.post(role, self.world.resolve_circle(at, 0.42), yaw);
                    squad += 1;
                }
                What::Foe(kind) => self.zombies.settle(self.world.resolve_circle(at, 0.75), kind, CAMP),
                What::Xeno(kind) => self.zombies.settle_xeno(self.world.resolve_circle(at, 0.75), kind, CAMP),
                What::Guard => self.zombies.station(self.world.resolve_circle(at, 0.42), yaw, WeaponKind::AssaultRifle, Post::Trench),
                What::Ride(kind) => self.vehicles.park(kind, at, yaw),
                What::Start | What::Entry | What::Blaze(_) | What::Lamp(_) => {}
            }
        }
        if squad == 0 && !self.editor.active {
            for k in 0..DEFAULT_SQUAD {
                let side = Vec2::from_angle(-yaw) * if k % 2 == 0 { -1.8 } else { 1.8 };
                let back = Vec2::new(yaw.sin(), yaw.cos()) * -(1.0 + (k / 2) as f32 * 1.8);
                self.allies.enlist(k, self.world.resolve_circle(start + side + back, 0.42), yaw);
            }
        }
        self.zombies.hold = self.editor.active || made.plan.waves() == Waves::Off;
        if self.zombies.hold {
            self.zombies.to_spawn = 0;
        } else if self.world.spawn_points.is_empty() {
            self.find_entries(start);
        }
        self.zombies.turn_residents(&made_yaws(&self.world));
    }

    /// Places all over the map from where the waves can walk to the player.
    fn find_entries(&mut self, start: Vec2) {
        let half = self.world.arena_half_size - 4.0;
        let n = (half * 2.0 / 14.0) as i32;
        let grid = (0..n * n).map(|k| Vec2::new((k % n) as f32 + 0.5, (k / n) as f32 + 0.5) * (half * 2.0 / n as f32) - half);
        let mut places: Vec<Vec2> = grid.filter(|p| p.distance(start) > (half * 0.6).min(42.0) && self.world.walkable(*p)).collect();
        self.nav.keep_reachable(&mut places, start);
        self.world.spawn_points = places;
    }

    /// Weather, fire and lightning, also while the map is edited.
    pub(super) fn update_weather(&mut self, dt: f32) {
        if let Some(made) = &self.world.made {
            self.workshop.weather.update(dt, &made.plan);
        }
    }

    /// The battle is stopped in the editor, but the map is alive.
    pub(super) fn update_made_in_editor(&mut self, dt: f32) {
        if std::mem::take(&mut self.editor.replant) {
            self.populate();
        }
        let Some(made) = &self.world.made else { return };
        self.menu.time_of_day = made.plan.time();
        self.camera.far = self.far + self.haze_push();
        let at = Vec2::new(self.camera.target.x, self.camera.target.z);
        self.update_weather(dt);
        self.storm.update(dt, false, at, &mut self.camera);
        self.world.burn(dt, &mut self.ordnance);
        self.ordnance.update(dt);
    }

    pub(super) fn render_weather(&self, renderer: &mut Renderer) {
        let Some(made) = &self.world.made else { return };
        let ahead: Vec3 = -self.camera.view_matrix().row(2).truncate();
        self.workshop.weather.render(renderer, &made.plan, self.menu.time_of_day, self.camera.eye_position(), ahead);
    }

    /// Sends the ground to the renderer if it changed. Call it before the frame begins.
    pub(super) fn refresh_ground(&mut self, renderer: &mut Renderer) {
        let draft = self.editor.active && self.world.made.is_some();
        let back = !draft && !self.workshop.aside.is_empty();
        if back {
            for (k, mesh) in self.workshop.aside.drain(..) {
                self.workshop.meshes[k] = mesh;
            }
        }
        let Some(made) = &mut self.world.made else {
            if back {
                renderer.set_meshes(&self.workshop.meshes);
            }
            return;
        };
        let land = &mut made.land;
        if !draft {
            land.stale |= std::mem::take(&mut land.drafts);
        }
        if land.stale == 0 && !back || self.workshop.meshes.is_empty() || draft && self.workshop.due.is_some_and(|t| Instant::now() < t) {
            return;
        }
        let begun = Instant::now();
        if draft && self.workshop.aside.is_empty() {
            for k in only_elsewhere() {
                self.workshop.aside.push((k, std::mem::replace(&mut self.workshop.meshes[k], custom::placeholder())));
            }
        }
        let tiles: Vec<usize> = (0..land.size.tiles().pow(2)).filter(|k| land.stale & (1 << k) != 0).collect();
        let season = made.plan.season();
        let built = build_parallel(tiles.len(), |i| made.land.mesh(tiles[i], season, draft));
        for (k, mesh) in tiles.into_iter().zip(built) {
            self.workshop.meshes[custom_tile(k).0] = mesh;
            made.land.drafts |= (draft as u16) << k;
        }
        made.land.stale = 0;
        renderer.set_meshes(&self.workshop.meshes);
        let took = begun.elapsed();
        self.workshop.cost = took.as_secs_f32() * 1000.0;
        // A third of the time at most
        self.workshop.due = Some(Instant::now() + (took * 2).min(Duration::from_millis(600)));
    }

    /// Gain of the wind and of the storm on these maps.
    pub(super) fn weather_noise(&self) -> Option<(f32, f32)> {
        let plan = &self.world.made.as_ref()?.plan;
        let wind = (plan.wind().length() / 15.0).sqrt();
        let storm = match plan.weather() {
            Weather::Rain => 0.20 + 0.25 * plan.force(),
            Weather::Sand => 0.15 + 0.35 * plan.force(),
            Weather::Snow => 0.12 * plan.force(),
            _ => 0.0,
        };
        Some((0.10 + 0.40 * wind, storm))
    }
}

/// Large meshes that are never drawn on a map made in the editor: grounds and buildings of the others.
fn only_elsewhere() -> impl Iterator<Item = usize> {
    use super::ids::MeshId::*;
    let named = [
        Terrain, TerrainAlien, TerrainCity, TerrainWaste, TerrainRefinery, TerrainJungle, TerrainIce, TerrainLab, TerrainWaterLab, TerrainWall,
        TerrainTown, TerrainNormandy, TerrainChimera, TerrainProving, ColonyGround, FortressIsle, WaterLabSea, Masonry, HallTop, HallBase, Exchange, Tenement, Podium, Brownstone, Mothership,
    ];
    named.into_iter().map(|m| m as usize).chain(super::ids::MeshId::ALL_COUNT..super::models::foliage::first())
}

/// Where each hostile placed by hand looks, in the order they were placed.
fn made_yaws(world: &World) -> Vec<f32> {
    let marks = world.made.iter().flat_map(|m| &m.plan.marks);
    marks.filter(|m| matches!(m.kind.what, What::Foe(_) | What::Xeno(_) | What::Guard)).map(|m| m.yaw).collect()
}

/// Texts that the console shows about a map.
pub fn describe(made: &Made) -> String {
    let (deep, top) = made.land.heights.iter().fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
    let r = &made.recipe;
    format!(
        "map {} {} {} {} side={} arena={} heights={deep:.1}..{top:.1} water={} units={} winter={} middle={:.2}",
        made.slot + 1, r.size.label(), r.shape.label(), r.ground.label(), made.land.size.side(), made.land.size.arena() * 2.0, custom::wet(), made.plan.marks.len(), made.plan.season() == Season::Winter, terrain_height(0.0, 0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::editor::palette;

    #[test]
    fn what_the_editor_places_stays_in_the_list_of_meshes() {
        let out: Vec<usize> = only_elsewhere().collect();
        for kit in palette::all() {
            let prop = kit.build(Vec2::ZERO);
            assert!(!out.contains(&(prop.mesh as usize)), "{:?}", prop.mesh);
        }
    }

    /// A map goes to its file and back with its ground, objects, settings and units, and its units take their places.
    #[test]
    fn a_made_map_is_saved_opened_and_played() {
        let dir = std::env::temp_dir().join(format!("wiel_made_{}", std::process::id()));
        let mut game = Game::new(1280.0, 720.0);
        game.editor.dir = Some(dir.clone());
        game.create_made(2, Recipe::default());
        assert!(game.editor.active && game.world.map_id == MapId::Custom);
        let (editor, world) = (&mut game.editor, &mut game.world);
        let flat = terrain_height(30.0, 30.0);
        for _ in 0..60 {
            editor.sculpt(world, super::super::editor::tools::Tool::Raise, Vec2::splat(30.0), 1.0 / 60.0);
        }
        editor.end_stroke(world);
        let raised = terrain_height(30.0, 30.0);
        assert!(raised > flat + 0.5, "{flat} {raised}");
        editor.undo(world);
        assert!((terrain_height(30.0, 30.0) - flat).abs() < 0.06);
        editor.redo(world);
        assert!((terrain_height(30.0, 30.0) - raised).abs() < 0.06);
        for (name, x) in [("gunner", 4.0), ("rex", 25.0), ("warrior", -25.0), ("little_bird", -12.0)] {
            editor.place(world, super::super::custom::kind_named(name).unwrap(), Vec2::new(x, -8.0), 0.5);
        }
        editor.plan(world, |p| assert!(p.put_named("weather", "snow") && p.put_named("season", "winter")));
        editor.commit_plan(world);
        editor.save(world);
        game.leave_editor();
        game.open_made(2);
        let plan = &game.world.made.as_ref().unwrap().plan;
        assert!(plan.weather() == Weather::Snow && plan.season() == Season::Winter && plan.marks.len() == 4);
        assert!((terrain_height(30.0, 30.0) - raised).abs() < 0.06);
        assert_eq!((game.allies.allies.len(), game.zombies.at_home(CAMP), game.vehicles.list.len()), (1, 2, 1));
        // The one next to it was never made
        assert!(game.editor.recipe(2).is_some() && game.editor.recipe(3).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
