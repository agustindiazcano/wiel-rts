//! Joins the maps made in the editor with the game: opening and creating them, putting their units in
//! place, their weather, and the meshes of a ground that changes while it is sculpted.

use std::time::{Duration, Instant};

use glam::{Vec2, Vec3};

use wiel_engine::memory::{CacheMode, MemoryBudget};
use wiel_engine::mesh::{build_parallel, OptimizedMesh};
use wiel_engine::renderer::Renderer;

use super::crafted;
use super::custom::{CivilianModel, CivilianMotion, Made, Recipe, Season, Waves, What, MOST_MAPS};
use super::custom::{dials, dials::Dial, Blaze, Gear, Kind};
use super::items::{Item, ItemKind};
use super::ids::MapId;
use super::models::{build_all_meshes, custom, custom_tile, terrain_height};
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
    civilian_clips: [Option<[f32; 3]>; 2],
    pub(super) civilian_time: f64,
    /// Map that `switch_map` opens.
    pub slot: usize,
    /// Every mesh of the game: the renderer takes the whole list when the ground changes. They are some 94 MiB that
    /// only maps made in the editor use, so a PC with little memory lets go of them on the others.
    pub(super) meshes: Vec<OptimizedMesh>,
    /// The list being made again, away from the frame: it takes several seconds.
    making: Option<std::thread::JoinHandle<Vec<OptimizedMesh>>>,
    /// Large ones of the other maps, out of the list while the ground is sculpted: it is sent whole with every change.
    aside: Vec<(usize, OptimizedMesh)>,
    pub weather: WeatherShow,
    /// When the ground may be sent again, so that sculpting does not take every frame.
    due: Option<Instant>,
    /// Hours that passed since the battle began, on a map where days pass.
    pub passed: f32,
    pub mission: Mission,
    /// Seconds until the nests and the fires act again.
    nest_time: f32,
    fire_time: f32,
    /// Milliseconds that the last change of the ground took.
    pub cost: f32,
}

impl Workshop {
    pub fn keep_meshes(&mut self, meshes: Vec<OptimizedMesh>) {
        self.meshes = meshes;
    }

    /// Whether every mesh is at hand. If not, somebody starts making them.
    pub(super) fn has_meshes(&mut self) -> bool {
        if self.meshes.is_empty() {
            let job = self.making.get_or_insert_with(|| std::thread::spawn(build_all_meshes));
            if !job.is_finished() {
                return false;
            }
            self.meshes = self.making.take().and_then(|job| job.join().ok()).unwrap_or_default();
            crafted::send_again();
        }
        !self.meshes.is_empty()
    }

    /// Frees the list and what was made of it.
    fn drop_meshes(&mut self) {
        self.meshes = Vec::new();
        self.making.take_if(|job| job.is_finished());
    }
}

/// Whether the memory of the meshes is worth more than the seconds of making them again.
fn is_short_of_memory(budget: &MemoryBudget) -> bool {
    budget.total_mb <= 8192 || budget.mode == CacheMode::Conservative
}

/// What has been done of a mission.
#[derive(Default)]
pub struct Mission {
    /// Spots that were reached, in the order of the plan.
    reached: Vec<bool>,
    pub done: bool,
    /// Seconds that the briefing stays on the screen.
    brief: f32,
}

/// Seconds between two bites of a fire.
const SCORCH: f32 = 0.5;
const BRIEFING: f32 = 12.0;
/// Button that ends the trial of a map, in fractions of the screen.
pub(super) const FINISH: [f32; 4] = [0.823, 0.092, 0.165, 0.040];

impl Game {
    pub fn open_made(&mut self, slot: usize) {
        self.workshop.slot = slot.min(MOST_MAPS - 1);
        self.switch_map(MapId::Custom);
    }

    /// Replaces the map in `slot` with a new one and opens the editor on it. The folder of a map that was there is kept as `.bak1`, `.bak2`...
    pub fn create_made(&mut self, slot: usize, recipe: Recipe) {
        use super::editor::file;
        let slot = slot.min(MOST_MAPS - 1);
        if let Some(dir) = &self.editor.dir {
            let files = super::custom::folder::write(&Made::new(slot, recipe), Vec::new(), 1);
            if let Err(e) = file::set_aside(dir, slot).and_then(|()| file::store_all(&file::folder_path(dir, slot), &files, false)) {
                println!("cannot write map {}: {e}", slot + 1);
                self.editor.say("THE NEW MAP COULD NOT BE WRITTEN");
                return;
            }
        }
        self.open_made(slot);
        self.enter_editor();
    }

    /// Looks at which maps are saved, for the menu.
    pub(super) fn list_made(&mut self) {
        self.menu.made = self.editor.made_maps();
        self.menu.free_slot = self.editor.free_slot();
        self.menu.made_here = self.world.made.as_ref().map(|m| m.slot);
        self.menu.trying = self.editor.testing.is_some() && !self.editor.active;
    }

    /// Units and effects of the map in their places.
    pub(super) fn populate(&mut self) {
        self.storm.wild = None;
        self.world_changed |= self.world.raise_buildings();
        self.world.light_up();
        let Some(made) = &self.world.made else { return };
        self.storm.wild = made.plan.bolts();
        self.menu.time_of_day = made.plan.time();
        self.loot.reset();
        self.zombies.set_map(&self.world);
        self.allies.reset();
        self.vehicles.list.clear();
        let (start, yaw) = made.start();
        (self.player.position, self.player.yaw) = (self.world.resolve_circle(start, 0.42), yaw);
        let own = made.plan.marks.iter().find(|m| m.kind.what == What::Start).map_or(Gear::default(), |m| m.gear);
        if !self.editor.active {
            self.player.max_hp *= own.health as f32 / 100.0;
            self.player.hp = self.player.max_hp;
            equip(&mut self.player.inventory, own);
        }
        let mut squad = 0;
        for m in &made.plan.marks {
            let (at, yaw) = (m.pos, m.yaw);
            let civilian = if let What::Civilian(model, _) = m.kind.what { Some(model) } else { None };
            if self.editor.active && civilian.is_some() { continue; }
            if m.player_owned() {
                let role = if let What::Squad(role) = m.kind.what { role } else { super::allies::Role::Rifleman };
                self.allies.post(role, self.world.resolve_circle(at, 0.42), yaw);
                squad += 1;
                if let Some(a) = self.allies.allies.last_mut() {
                    a.civilian = civilian;
                    if m.gear != Gear::default() {
                        a.max_hp *= m.gear.health as f32 / 100.0;
                        a.hp = a.max_hp;
                        a.stow();
                        equip(&mut a.kit.inventory, m.gear);
                        if let Some(w) = m.gear.weapon() {
                            (a.weapon, a.ammo) = (w, a.kit.inventory.rounds(w));
                        }
                    }
                }
                continue;
            }
            if m.enemy_owned() && matches!(m.kind.what, What::Civilian(..) | What::Squad(_) | What::Guard) {
                self.zombies.station(self.world.resolve_circle(at, 0.42), yaw, m.gear.weapon().unwrap_or(WeaponKind::AssaultRifle), Post::Trench);
                self.zombies.set_last_civilian(civilian);
                self.zombies.toughen_last(m.gear.health as f32 / 100.0);
                continue;
            }
            match m.kind.what {
                What::Foe(kind) => self.zombies.settle(self.world.resolve_circle(at, 0.75), kind, CAMP),
                What::Loose(kind) => {
                    self.loot.drop(Vec3::new(at.x, terrain_height(at.x, at.y), at.y), Item::new(kind));
                }
                What::Xeno(kind) => self.zombies.settle_xeno(self.world.resolve_circle(at, 0.75), kind, CAMP),
                What::Ride(kind) => {
                    self.vehicles.park(kind, at, yaw);
                    if kind == super::vehicles::VehicleKind::Boat {
                        if let Some(boat) = self.vehicles.list.last_mut() {
                            let bed = terrain_height(at.x, at.y);
                            boat.pos.y = self.world.made.as_ref().and_then(|m| m.plan.water_at(at, bed)).map_or(bed, |s| s.level);
                        }
                    }
                }
                What::Squad(_) | What::Guard | What::Civilian(..) | What::Start | What::Entry | What::Blaze(_) | What::Lamp(_) | What::Structure(_) | What::Nest(_) | What::Goal | What::Whirlpool | What::Building(..) => {}
            }
            if m.enemy_owned() {
                self.zombies.toughen_last(m.gear.health as f32 / 100.0);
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
        self.zombies.turn_residents(&made_yaws(&self.world, self.editor.active));
        self.set_tables();
        let w = &mut self.workshop;
        (w.passed, w.nest_time, w.fire_time) = (0.0, 2.0, SCORCH);
        let goals = self.world.made.iter().flat_map(|m| &m.plan.marks).filter(|m| m.kind.what == What::Goal).count();
        w.mission = Mission { reached: vec![false; goals], done: false, brief: BRIEFING };
    }

    /// Hour of the day on a map made in the editor.
    pub(super) fn made_hour(&self) -> f32 {
        self.world.made.as_ref().map_or(12.0, |m| (m.plan.dial(Dial::Hour) + self.workshop.passed).rem_euclid(24.0))
    }

    /// Rules of a map made in the editor during the battle: hours, nests, fires and the mission.
    pub(super) fn update_rules(&mut self, dt: f32) {
        let Some(made) = &self.world.made else { return };
        let plan = &made.plan;
        self.workshop.passed += plan.dial(Dial::DayCycle) * dt / 60.0;
        self.menu.time_of_day = dials::phase(plan.dial(Dial::Hour) + self.workshop.passed);
        let w = &mut self.workshop;
        w.mission.brief = (w.mission.brief - dt).max(0.0);
        w.nest_time -= dt;
        if w.nest_time <= 0.0 && !w.mission.done {
            w.nest_time = plan.dial(Dial::NestGap);
            for m in &plan.marks {
                let What::Nest(kind) = m.kind.what else { continue };
                if self.zombies.alive_count() < plan.dial(Dial::MostAlive) as u32 {
                    self.zombies.hatch_stray(self.world.resolve_circle(m.pos, 0.75), self.player.position, kind);
                }
            }
        }
        w.fire_time -= dt;
        let scorch = plan.dial(Dial::FireDamage) * SCORCH;
        let mut burnt = 0.0;
        if w.fire_time <= 0.0 {
            w.fire_time = SCORCH;
            for m in &plan.marks {
                let r = match m.kind.what {
                    What::Blaze(Blaze::Fire) => 0.9,
                    What::Blaze(Blaze::Big) => 2.4,
                    _ => continue,
                };
                if scorch <= 0.0 {
                    break;
                }
                if self.player.alive && self.player.position.distance(m.pos) < r && self.vehicles.driving.is_none() {
                    burnt += scorch;
                }
                for i in 0..self.allies.allies.len() {
                    if self.allies.allies[i].pos.distance(m.pos) < r {
                        self.allies.hurt(i, scorch);
                    }
                }
                self.zombies.snag(m.pos, Vec2::splat(r), 0.0, scorch);
            }
        }
        let mission = &mut w.mission;
        if plan.mission() && !mission.done && self.player.alive {
            let spots = plan.marks.iter().filter(|m| m.kind.what == What::Goal);
            for (m, reached) in spots.zip(&mut mission.reached) {
                *reached |= m.pos.distance(self.player.position) < plan.dial(Dial::GoalSize);
            }
            let (asked, met) = goals(plan, &self.zombies, &mission.reached).fold((0, 0), |(a, m), g| (a + 1, m + (g.have >= g.need) as u32));
            if asked > 0 && asked == met {
                mission.done = true;
                (self.zombies.hold, self.zombies.to_spawn) = (true, 0);
                self.editor.say("MISSION COMPLETE");
            }
        }
        if burnt > 0.0 && !self.god_mode {
            self.player.take_damage(burnt);
            self.effects.trigger_damage(0.3);
        }
    }

    /// Says that the ground is on its way, over everything else.
    pub(super) fn render_ground_notice(&self, renderer: &mut Renderer) {
        if self.world.made.is_some() && self.workshop.making.is_some() {
            crate::game::ui::notice(renderer, "PREPARING THE GROUND", 0.45, 0.024, crate::game::ui::INK);
        }
    }

    /// Spots that the player still has to reach.
    pub(super) fn render_goals(&self, renderer: &mut Renderer) {
        let Some(made) = self.world.made.as_ref().filter(|m| m.plan.mission() && !self.editor.active) else { return };
        let spots = made.plan.marks.iter().filter(|m| m.kind.what == What::Goal);
        for (m, _) in spots.zip(&self.workshop.mission.reached).filter(|(_, r)| !**r) {
            super::editor::scene::ring(renderer, m.pos, made.plan.dial(Dial::GoalSize), m.kind.color());
            let mid = Vec3::new(m.pos.x, terrain_height(m.pos.x, m.pos.y).max(0.0) + 6.0, m.pos.y);
            let pole = glam::Mat4::from_scale_rotation_translation(Vec3::new(0.18, 12.0, 0.18), glam::Quat::IDENTITY, mid);
            renderer.submit(super::ids::MeshId::Particle, wiel_engine::types::InstanceRaw::new(pole, m.kind.color()), mid, 7.0);
        }
    }

    /// Whether `FINISH` is on the screen: the map is being tried and nothing covers it.
    pub(super) fn shows_finish(&self) -> bool {
        self.editor.testing.is_some() && !self.editor.active && !self.menu.open && !self.shop.open && !self.bag.open
    }

    /// Whether the mouse is over `FINISH`. While it is held to look around it points at nothing.
    pub(super) fn over_finish(&self) -> bool {
        let p = self.input.mouse_pos / self.screen_size();
        let [x, y, w, h] = FINISH;
        self.shows_finish() && !self.wants_cursor_lock() && (x..x + w).contains(&p.x) && (y..y + h).contains(&p.y)
    }

    /// Way back to the editor while the map is tried.
    pub(super) fn render_finish(&self, renderer: &mut Renderer) {
        if self.shows_finish() {
            crate::game::ui::button(renderer, FINISH, "FINISH   F5", 0.0165, crate::game::ui::Tone::Danger, self.over_finish());
        }
    }

    /// Briefing, and what is left of the mission.
    pub(super) fn render_made_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        use wiel_engine::font::{draw_text, draw_text_centered, StackText};
        let Some(made) = &self.world.made else { return };
        let (plan, mission) = (&made.plan, &self.workshop.mission);
        let a = mission.brief.min(1.0);
        if a > 0.0 && !plan.brief.is_empty() {
            let lines = super::editor::ui::wrap(&plan.brief, 52).count() as f32;
            crate::game::ui::plate(renderer, [0.26, 0.60, 0.48, 0.030 + lines * 0.026], a);
            for (k, line) in super::editor::ui::wrap(&plan.brief, 52).enumerate() {
                draw_text_centered(renderer, line, 0.5, 0.616 + k as f32 * 0.026, 0.0066, 0.0170, [0.95, 0.93, 0.80, a]);
            }
        }
        if !plan.mission() {
            return;
        }
        let list = || goals(plan, &self.zombies, &mission.reached);
        let n = list().count();
        if n == 0 {
            return;
        }
        crate::game::ui::plate(renderer, [0.012, 0.30, 0.19, 0.036 + n as f32 * 0.022], 0.9);
        let (title, color) = if mission.done { ("MISSION COMPLETE", [0.55, 1.0, 0.62, 1.0]) } else { ("MISSION", [1.0, 0.78, 0.30, 1.0]) };
        draw_text(renderer, title, 0.019, 0.308, 0.0060, 0.0155, color);
        for (k, g) in list().enumerate() {
            let mut text = StackText::<48>::new();
            let _ = write!(text, "{} {}/{}", g.what, g.have.min(g.need), g.need);
            let color = if g.have >= g.need { [0.55, 1.0, 0.62, 0.95] } else { [0.88, 0.88, 0.80, 0.95] };
            draw_text(renderer, text.as_str(), 0.019, 0.332 + k as f32 * 0.022, 0.0052, 0.0140, color);
        }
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
        } else if self.world.map_id == MapId::SnowTown {
            self.workshop.weather.update(dt, &FLURRY);
        }
    }

    /// The battle is stopped in the editor, but the map is alive.
    pub(super) fn update_made_in_editor(&mut self, dt: f32) {
        if std::mem::take(&mut self.editor.replant) {
            self.populate();
            self.raise_structures();
        }
        // To place things inside a building, the floors over them are taken away.
        self.choose_storey();
        let Some(made) = &self.world.made else { return };
        self.menu.time_of_day = made.plan.time();
        self.storm.wild = made.plan.bolts();
        self.camera.far = self.far + self.haze_push();
        let at = Vec2::new(self.camera.target.x, self.camera.target.z);
        self.update_weather(dt);
        self.storm.update(dt, false, at, &mut self.camera);
        self.world.burn(dt, &mut self.ordnance);
        self.editor.step_water_neon(&self.world, self.camera.target, self.elapsed, &mut self.ordnance, &mut self.effects);
        self.ordnance.update(dt);
        self.effects.update(dt);
    }

    pub(super) fn render_weather(&self, renderer: &mut Renderer) {
        let ahead: Vec3 = -self.camera.view_matrix().row(2).truncate();
        if self.world.map_id == MapId::SnowTown {
            let roofed = |p: Vec3| self.world.town.as_ref().is_some_and(|t| t.inside(p).is_some());
            return self.workshop.weather.snowfall(renderer, &FLURRY, self.menu.time_of_day, self.camera.eye_position(), ahead, &roofed);
        }
        let Some(made) = &self.world.made else { return };
        self.workshop.weather.render(renderer, &made.plan, self.made_hour(), self.camera.eye_position(), ahead, &|p| self.world.town.as_ref().is_some_and(|t| t.inside(p).is_some()));
        self.render_goals(renderer);
    }

    /// Sends the models that were made for this map, if there is a new one.
    pub(super) fn refresh_crafted(&mut self, renderer: &mut Renderer) {
        if self.world.made.is_none() || !crafted::is_waiting() || !self.workshop.has_meshes() {
            return;
        }
        for (id, mesh) in crafted::take_fresh() {
            let k = id as usize;
            if let Some((b, new)) = self.editor.bounds.get_mut(k).zip(super::editor::mesh_bounds(std::slice::from_ref(&mesh)).pop()) {
                *b = new;
            }
            self.workshop.meshes[k] = mesh;
        }
        renderer.set_meshes(&self.workshop.meshes);
        self.soil.lost();
        self.world_changed = true;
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
                self.soil.lost();
            }
            // MODEL SHOWCASE changes meshes of the list while it is open.
            if !self.model_showcase.active && is_short_of_memory(&self.menu.graphics.memory_budget()) {
                self.workshop.drop_meshes();
            }
            return;
        };
        let land = &mut made.land;
        if !draft {
            land.stale |= std::mem::take(&mut land.drafts);
        }
        if land.stale == 0 && !back || draft && self.workshop.due.is_some_and(|t| Instant::now() < t) {
            return;
        }
        if !self.workshop.has_meshes() {
            return;
        }
        let begun = Instant::now();
        if draft && self.workshop.aside.is_empty() {
            for k in only_elsewhere() {
                self.workshop.aside.push((k, std::mem::replace(&mut self.workshop.meshes[k], custom::placeholder())));
            }
        }
        let tiles: Vec<usize> = (0..land.size.tiles().pow(2)).filter(|k| land.stale & (1 << k) != 0).collect();
        let (season, snow) = (made.plan.season(), made.plan.snow_cover());
        let built = build_parallel(tiles.len(), |i| made.land.mesh(tiles[i], season, snow, draft));
        for (k, mesh) in tiles.into_iter().zip(built) {
            self.workshop.meshes[custom_tile(k).0] = mesh;
            made.land.drafts |= (draft as u16) << k;
        }
        made.land.stale = 0;
        renderer.set_meshes(&self.workshop.meshes);
        self.soil.lost();
        let took = begun.elapsed();
        self.workshop.cost = took.as_secs_f32() * 1000.0;
        // A third of the time at most
        self.workshop.due = Some(Instant::now() + (took * 2).min(Duration::from_millis(600)));
    }

    /// Gain of the wind and of the storm on these maps.
    pub(super) fn weather_noise(&self) -> Option<(f32, f32)> {
        let plan = &self.world.made.as_ref()?.plan;
        let wind = (plan.wind().length() / 15.0).sqrt();
        let level = |d: Dial, base: f32, more: f32| if plan.dial(d) > 0.0 { base * (plan.dial(d) * 4.0).min(1.0) + more * plan.dial(d) } else { 0.0 };
        let storm = level(Dial::Rain, 0.20, 0.25).max(level(Dial::Sand, 0.15, 0.35)).max(level(Dial::Snow, 0.0, 0.12));
        Some((0.10 + 0.40 * wind, storm))
    }
}

/// Snow and wind of SNOW TOWN.
static FLURRY: std::sync::LazyLock<super::custom::Plan> = std::sync::LazyLock::new(|| {
    let mut plan = super::custom::Plan::default();
    plan.set_dial(Dial::Snow, 0.55);
    plan
});

/// One thing that a mission asks for.
struct Goal {
    what: &'static str,
    have: u32,
    need: u32,
}

/// What the mission of `plan` asks for, with how much of it is done.
fn goals<'a>(plan: &'a super::custom::Plan, zombies: &'a super::zombie::ZombieManager, reached: &'a [bool]) -> impl Iterator<Item = Goal> + 'a {
    let need = |d: Dial| plan.dial(d) as u32;
    let wave = need(Dial::GoalWave);
    // The wave that is being fought does not count until it is over.
    let cleared = if wave > 0 && zombies.cleared(wave) { wave } else { zombies.wave.saturating_sub(1).min(wave.saturating_sub(1)) };
    [
        Goal { what: "REACH THE SPOTS", have: reached.iter().filter(|r| **r).count() as u32, need: reached.len() as u32 },
        Goal { what: "KILL ENEMIES", have: zombies.kills, need: need(Dial::GoalKills) },
        Goal { what: "CLEAR WAVES", have: cleared, need: wave },
        Goal { what: "KILL BOSSES", have: zombies.bosses_down, need: need(Dial::GoalBosses) },
    ]
    .into_iter()
    .filter(|g| g.need > 0)
}

/// What the editor gives to one unit besides what its kind carries.
fn equip(inventory: &mut super::weapons::Inventory, gear: Gear) {
    if let Some(w) = gear.weapon() {
        inventory.unlock_and_equip(w);
    }
    let mag = ItemKind::mag_of(inventory.active);
    for (kind, n) in [(mag, gear.mags), (ItemKind::Grenade, gear.grenades), (ItemKind::Medkit, gear.medkits)] {
        for _ in 0..n {
            inventory.pack.add(Item::new(kind));
        }
    }
}

/// Whether health and equipment mean something for a kind.
pub fn has_health(kind: &Kind) -> bool {
    matches!(kind.what, What::Start | What::Squad(_) | What::Foe(_) | What::Xeno(_) | What::Guard)
}

pub fn has_gear(kind: &Kind) -> bool {
    matches!(kind.what, What::Start | What::Squad(_))
}

pub fn has_gun(kind: &Kind) -> bool {
    has_gear(kind) || kind.what == What::Guard
}

/// Large meshes that are never drawn on a map made in the editor: grounds and buildings of the others.
fn only_elsewhere() -> impl Iterator<Item = usize> {
    use super::ids::MeshId::*;
    let named = [
        Terrain, TerrainAlien, TerrainCity, TerrainWaste, TerrainRefinery, TerrainJungle, TerrainIce, TerrainLab, TerrainWaterLab, TerrainWall,
        TerrainTown, TerrainNormandy, TerrainChimera, TerrainProving, TerrainEffects, TerrainSnowTown, SnowTownIce, SnowTownDetail, IceCracks, IcePlate, GroundPatches, TerrainAmoeba, AmoebaWater, AmoebaCavern, AmoebaBarn, AmoebaRoads, AmoebaShore, AmoebaKelp, AmoebaReeds, AmoebaCorn, AmoebaWoods, AmoebaSilo, AmoebaPane, AmoebaShards, AmoebaSurface, AmoebaCreep, AmoebaBody, AmoebaFish, AmoebaFrog, AmoebaInsect, AmoebaDog, AmoebaCow, AmoebaCocoon, HollowFloor, HollowWalls, HollowCeiling, HollowDig, VaultFloor, VaultUpper, VaultLower, VaultHalls, VaultHall, VaultCeiling, VaultWater, VaultPipes, ColonyGround, FortressIsle, WaterLabSea, Masonry, HallTop, HallBase, Exchange, Tenement, Podium, Brownstone, Mothership, CityPolice, CityHospital, CityMall, CityBarracks,
    ];
    named.into_iter().map(|m| m as usize).chain(super::ids::MeshId::ALL_COUNT..super::ids::MeshId::ALL_COUNT + super::models::city_meshes::count())
}

/// Where each hostile placed by hand looks, in the order they were placed.
fn made_yaws(world: &World, editing: bool) -> Vec<f32> {
    let marks = world.made.iter().flat_map(|m| &m.plan.marks);
    marks.filter(|m| m.enemy_owned() && !(editing && matches!(m.kind.what, What::Civilian(..)))).map(|m| m.yaw).collect()
}

/// Texts that the console shows about a map.
pub fn describe(made: &Made) -> String {
    let (deep, top) = made.land.heights.iter().fold((f32::MAX, f32::MIN), |(a, b), &h| (a.min(h), b.max(h)));
    let r = &made.recipe;
    format!(
        "map {} {} {} {} side={} arena={} heights={deep:.1}..{top:.1} water={} units={} winter={} middle={:.2}",
        made.slot + 1, r.size.label(), r.shape.label(), r.ground.label(), made.land.size.side(), made.land.size.arena() * 2.0, !made.plan.water.is_empty() || (made.plan.global_water() && custom::wet()), made.plan.marks.len(), made.plan.season() == Season::Winter, terrain_height(0.0, 0.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::custom::folder;
    use crate::game::editor::{palette, Pick};

    #[test]
    fn what_the_editor_places_stays_in_the_list_of_meshes() {
        let out: Vec<usize> = only_elsewhere().collect();
        for kit in palette::all() {
            let prop = kit.build(Vec2::ZERO);
            assert!(!out.contains(&(prop.mesh as usize)), "{:?}", prop.mesh);
        }
        for kind in super::super::models::town::KINDS {
            assert!(super::super::models::town::plan(kind).models.iter().all(|(_, m)| !out.contains(&(m.mesh as usize))), "{kind:?}");
        }
    }

    #[test]
    fn only_a_pc_with_little_memory_lets_go_of_the_meshes() {
        let budget = |mode, total| MemoryBudget::from_system_mb(mode, total, total / 2);
        assert!(is_short_of_memory(&budget(CacheMode::Auto, 8_192)));
        assert!(!is_short_of_memory(&budget(CacheMode::Auto, 16_384)));
        assert!(!is_short_of_memory(&budget(CacheMode::Unlimited, 32_768)));
        assert!(is_short_of_memory(&budget(CacheMode::Conservative, 32_768)));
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
        editor.commit(world);
        editor.save(world);
        game.leave_editor();
        game.open_made(2);
        let plan = &game.world.made.as_ref().unwrap().plan;
        assert!(plan.dial(Dial::Snow) == 0.6 && plan.dial(Dial::Rain) == 0.0 && plan.season() == Season::Winter && plan.marks.len() == 4);
        assert!((terrain_height(30.0, 30.0) - raised).abs() < 0.06);
        assert_eq!((game.allies.allies.len(), game.zombies.at_home(CAMP), game.vehicles.list.len()), (1, 2, 1));
        // The one next to it was never made
        assert!(game.editor.summary(2).is_some() && game.editor.summary(3).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    /// Waves, bosses, nests, structures, equipment, fires and goals do what the editor says.
    #[test]
    fn a_mission_is_played_until_its_goals_are_met() {
        let mut game = Game::new(1280.0, 720.0);
        game.create_made(0, Recipe { size: super::super::custom::Size::Small, shape: super::super::custom::Shape::Flat, ..Recipe::default() });
        let named = |n: &str| super::super::custom::kind_named(n).unwrap();
        let (editor, world) = (&mut game.editor, &mut game.world);
        for (name, at) in [("start", Vec2::ZERO), ("rifleman", Vec2::new(3.0, 0.0)), ("rex", Vec2::new(40.0, -40.0)), ("build_wall", Vec2::new(0.0, -12.0)), ("item_medkit", Vec2::new(2.0, 3.0)), ("nest_runner", Vec2::new(-40.0, 40.0)), ("goal", Vec2::new(10.0, 10.0)), ("fire", Vec2::new(-6.0, 0.0)), ("entry", Vec2::new(45.0, 45.0))] {
            assert!(editor.place(world, named(name), at, 0.0), "{name}");
        }
        editor.plan(world, |p| {
            for (name, v) in [("mode", "mission"), ("enemy_waves", "own_mix"), ("first_wave", "3"), ("boss_every", "1"), ("goal_bosses", "1"), ("spawn_gap", "0.05"), ("nest_gap", "2")] {
                assert!(p.put_named(name, v), "{name}");
            }
            p.marks[1].gear = Gear { health: 200, gun: WeaponKind::Sniper.index() as u8 + 1, ..Gear::default() };
            p.marks[2].gear.health = 300;
        });
        editor.commit(world);
        game.leave_editor();
        game.god_mode = true;
        let a = &game.allies.allies[0];
        assert!(a.weapon == WeaponKind::Sniper && a.max_hp > 150.0 && a.ammo > 0);
        assert!(game.works.list.len() == 1 && !game.works.hired && !game.world.built.blocks.is_empty() && !game.loot.list.is_empty());
        let run = |game: &mut Game, seconds: f32| (0..(seconds * 30.0) as usize).for_each(|_| game.step(1.0 / 30.0, 1280.0, 720.0));
        run(&mut game, 5.0);
        // The one placed by hand, three of the wave with its boss, and at least one out of the nest
        assert!(game.zombies.alive_count() + game.zombies.kills >= 6, "{} alive", game.zombies.alive_count());
        assert!(!game.workshop.mission.done);
        game.player.position = Vec2::new(10.0, 10.0);
        run(&mut game, 0.2);
        assert!(!game.workshop.mission.done && game.workshop.mission.reached == [true]);
        for _ in 0..40 {
            let mut hits = Vec::new();
            for i in (0..game.zombies.alive_count() as usize).rev() {
                let at = game.zombies.feet(i);
                game.zombies.blast(at + Vec3::Y, 3.0, 5000.0, &game.world, &mut hits);
            }
            run(&mut game, 0.1);
        }
        assert!(game.zombies.bosses_down >= 1 && game.workshop.mission.done, "{} bosses", game.zombies.bosses_down);
    }

    /// A map of before opens the same, its file is never touched, and saving it makes its folder.
    #[test]
    fn older_files_open_and_stay_as_they_are() {
        use super::super::editor::file;
        let dir = std::env::temp_dir().join(format!("wiel_older_{}", std::process::id()));
        let mut game = Game::new(1280.0, 720.0);
        game.editor.dir = Some(dir.clone());
        let mut made = Made::new(11, Recipe { size: super::super::custom::Size::Small, ..Recipe::default() });
        made.plan.name = "OLD ONE".into();
        for (name, x) in [("start", 0.0), ("gunner", 4.0)] {
            made.plan.marks.push(super::super::custom::Mark::new(super::super::custom::kind_named(name).unwrap(), Vec2::new(x, -8.0), 0.5));
        }
        let mut text = String::from("base cbf29ce484222325\n");
        made.write(&mut text);
        text.push_str("add crate 5.5 0.4 6.25 0.3 1.2\n");
        let old = file::slot_path(&dir, 11);
        file::store(&old, &text, false).unwrap();

        assert_eq!(game.editor.made_maps().iter().map(|m| (m.0, m.2.as_str())).collect::<Vec<_>>(), [(11, "OLD ONE")]);
        game.open_made(11);
        let state = |g: &Game| (g.world.made.as_ref().unwrap().plan.clone(), g.world.made.as_ref().unwrap().land.heights.clone(), g.world.props[0].transform);
        let before = state(&game);
        assert!(before.0.marks.len() == 2 && game.world.props.len() == 1);
        game.enter_editor();
        assert!(game.editor.save(&mut game.world));
        let layer = file::folder_path(&dir, 11).join(folder::LAYER);
        let saved = std::fs::read_to_string(&layer).unwrap();
        game.open_made(11);
        let after = state(&game);
        assert!(before.0 == after.0 && before.1 == after.1 && before.2 == after.2);
        // Ids stay through saving, moving and deleting, and nobody gets the one of another
        game.enter_editor();
        let crate_id = game.editor.own_id(&game.world, Pick::Prop(0)).unwrap();
        assert!(saved.contains(&format!("\"{crate_id}\"")));
        game.editor.add(&mut game.world, palette::kit("rock").unwrap(), Vec2::new(-9.0, 9.0), 0.0, 1.0);
        let rock_id = game.editor.own_id(&game.world, Pick::Prop(1)).unwrap();
        game.editor.undo(&mut game.world);
        game.editor.redo(&mut game.world);
        assert_eq!(game.editor.own_id(&game.world, Pick::Prop(1)).as_ref(), Some(&rock_id));
        game.editor.save(&mut game.world);
        game.open_made(11);
        game.enter_editor();
        assert_eq!((game.editor.own_id(&game.world, Pick::Prop(0)), game.editor.own_id(&game.world, Pick::Prop(1))), (Some(crate_id.clone()), Some(rock_id.clone())));
        game.editor.select(&mut game.world, 1);
        game.editor.delete(&mut game.world);
        game.editor.save(&mut game.world);
        game.open_made(11);
        game.enter_editor();
        game.editor.add(&mut game.world, palette::kit("rock").unwrap(), Vec2::new(-9.0, 9.0), 0.0, 1.0);
        assert!(![Some(crate_id), Some(rock_id)].contains(&game.editor.own_id(&game.world, Pick::Prop(1))));

        // Another map in its place keeps the folder, and a new one goes to a place of its own
        assert_eq!(game.editor.free_slot(), 0);
        game.create_made(11, Recipe::default());
        assert!(game.world.props.is_empty() && file::folder_path(&dir, 11).with_extension("bak1").join(folder::LAYER).exists());
        assert_eq!(game.editor.made_maps().len(), 1);
        assert!(std::fs::read_to_string(&old).unwrap() == text);

        // A damaged file is not lost when the map is saved over it
        std::fs::write(&layer, "{ half a file").unwrap();
        game.open_made(11);
        game.enter_editor();
        assert!(game.editor.made_maps().len() == 1 && game.editor.save(&mut game.world));
        assert_eq!(std::fs::read_to_string(layer.with_file_name("human_layer.json.bak")).unwrap(), "{ half a file");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_map_is_shared_and_opened_from_the_folder() {
        let dir = std::env::temp_dir().join(format!("wiel_shared_{}", std::process::id()));
        let mut game = Game::new(1280.0, 720.0);
        game.editor.dir = Some(dir.clone());
        game.create_made(0, Recipe::default());
        let (editor, world) = (&mut game.editor, &mut game.world);
        editor.plan(world, |p| p.name = "TWO HILLS".into());
        editor.add(world, palette::kit("crate").unwrap(), Vec2::new(5.0, 5.0), 0.0, 1.0);
        let path = editor.export(world).unwrap();
        assert!(path.ends_with("shared/two_hills.txt"));
        let slot = editor.import(&path).unwrap();
        assert_eq!((slot, editor.summary(1).map(|m| m.1).as_deref(), editor.summary(2)), (1, Some("TWO HILLS"), None));
        game.open_made(slot);
        assert_eq!(game.world.props.len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}

// Slots 0..48 are shared by the studio and texture gallery.
const FIRST_CIVILIAN_SLOT: usize = 48;
const CIVILIAN_ASSETS: [&[u8]; 2] = [
    include_bytes!("../../assets/characters/civilian.glb"),
    include_bytes!("../../assets/characters/civilian-female.glb"),
];

impl CivilianModel {
    fn asset_index(self) -> usize {
        match self {
            Self::Man => 0,
            Self::Woman => 1,
        }
    }
}

impl CivilianMotion {
    fn clip_index(self) -> usize {
        match self {
            Self::Idle => 0,
            Self::Walk => 1,
            Self::Run => 2,
        }
    }

    fn for_speed(speed: f32) -> Self {
        if speed < 0.18 { Self::Idle }
        else if speed < 3.0 { Self::Walk }
        else { Self::Run }
    }
}

impl Workshop {
    pub(super) fn draw_moving_civilian(&self, renderer: &mut Renderer, civilian: CivilianModel, feet: Vec3, yaw: f32, speed: f32) -> bool {
        self.draw_civilian(renderer, civilian, CivilianMotion::for_speed(speed), feet, yaw, 0.0)
    }

    fn draw_civilian(&self, renderer: &mut Renderer, civilian: CivilianModel, motion: CivilianMotion, feet: Vec3, yaw: f32, offset: f32) -> bool {
        let index = civilian.asset_index();
        let Some(durations) = self.civilian_clips[index] else { return false };
        let center = feet + Vec3::Y * 0.95;
        let model = glam::Mat4::from_rotation_translation(glam::Quat::from_rotation_y(yaw), feet);
        let clip = motion.clip_index();
        let duration = f64::from(durations[clip]);
        let phase = (self.civilian_time + f64::from(offset)).rem_euclid(duration) as f32;
        renderer.submit_pbr_asset(FIRST_CIVILIAN_SLOT + index, model, [1.0; 4], Some(phase), clip, center, 1.2);
        true
    }
}

impl Game {
    pub(super) fn prepare_civilian(&mut self, renderer: &mut Renderer) {
        let mut needed = [false; CIVILIAN_ASSETS.len()];
        if let Some(map) = self.world.made.as_ref() {
            for mark in &map.plan.marks {
                if let What::Civilian(model, _) = mark.kind.what {
                    needed[model.asset_index()] = true;
                }
            }
        }
        for (index, (needed, bytes)) in needed.into_iter().zip(CIVILIAN_ASSETS).enumerate() {
            let clips = &mut self.workshop.civilian_clips[index];
            if needed == clips.is_some() { continue; }
            let asset = needed.then(|| wiel_engine::pbr_asset::PbrAssetData::from_glb(bytes).expect("embedded civilian"));
            *clips = asset.as_ref().map(|asset| std::array::from_fn(|clip| asset.animations[clip].duration));
            renderer.set_pbr_asset(FIRST_CIVILIAN_SLOT + index, asset.as_ref());
        }
    }

    pub(super) fn draw_civilians(&self, renderer: &mut Renderer, eye: Vec3) {
        if self.workshop.civilian_clips.iter().all(Option::is_none) { return; }
        let Some(map) = &self.world.made else { return };
        for mark in &map.plan.marks {
            let What::Civilian(civilian, motion) = mark.kind.what else { continue };
            if !self.editor.active && !mark.owner.is_default() { continue; }
            let p = mark.pos;
            let feet = Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
            let center = feet + Vec3::Y * 0.95;
            if eye.distance_squared(center) > 160.0 * 160.0 { continue; }
            self.workshop.draw_civilian(renderer, civilian, motion, feet, mark.yaw, p.x * 0.73 + p.y * 0.31);
        }
    }
}

#[test]
fn civilian_has_a_looping_skeleton_and_round_trips() {
    for bytes in CIVILIAN_ASSETS {
        let asset = wiel_engine::pbr_asset::PbrAssetData::from_glb(bytes).unwrap();
        assert_eq!(asset.skin.as_ref().unwrap().joints.len(), 15);
        assert!(asset.has_textures());
        assert_eq!(asset.animations.len(), 3);
        for (index, (clip, name)) in asset.animations.iter().zip(["Idle", "Walk", "Run"]).enumerate() {
            assert_eq!(clip.name, name);
            let pose = |t| asset.evaluate_joints(index, Some(t));
            assert_ne!(pose(0.0), pose(clip.duration * 0.35));
            assert_eq!(pose(0.0), pose(clip.duration));
        }
        assert!(asset.bounds_min.y.abs() < 0.001);
    }
    let (mut made, bad) = Made::read(0, "made small flat grass 1\nmark civilian 1 2 0.5\nmark civilian_female_run 2 3 1.5 owner=enemy").unwrap();
    assert_eq!(bad, 0);
    made.plan.marks[0].own = 1;
    made.plan.marks[1].own = 2;
    let mut saved = String::new();
    made.write(&mut saved);
    let reopened = Made::read(0, &saved).unwrap().0;
    assert_eq!(reopened.plan.marks[0].kind.what, What::Civilian(CivilianModel::Man, CivilianMotion::Idle));
    assert_eq!(reopened.plan.marks[0].yaw, 0.5);
    assert_eq!(reopened.plan.marks[1].kind.what, What::Civilian(CivilianModel::Woman, CivilianMotion::Run));
    assert!(reopened.plan.marks[1].enemy_owned());
    use super::custom::folder;
    let files = folder::write(&made, Vec::new(), 3);
    let part = |name| files.iter().find(|(part, _)| *part == name).unwrap().1.as_slice();
    let header = std::str::from_utf8(part(folder::LAYER)).unwrap();
    let reopened = folder::read(0, header, part(folder::HEIGHTS), part(folder::PAINT)).unwrap();
    assert!(reopened.bad == 0 && reopened.made.plan.marks == made.plan.marks);
}

#[test]
fn civilian_ownership_selects_gameplay_side_and_transfers_control() {
    use super::custom::{kind_named, Ground, Shape, Size, UnitOwner};

    let mut game = Game::new(1280.0, 720.0);
    game.create_made(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 });
    let (editor, world) = (&mut game.editor, &mut game.world);
    editor.plan(world, |plan| assert!(plan.put_named("enemy_waves", "off")));
    editor.place(world, kind_named("civilian_female").unwrap(), Vec2::new(8.0, 2.0), 0.0);
    assert!(editor.set_unit_owner(world, UnitOwner::Player));
    editor.place(world, kind_named("civilian").unwrap(), Vec2::new(-8.0, 2.0), 0.0);
    assert!(editor.set_unit_owner(world, UnitOwner::Enemy));
    editor.place(world, kind_named("civilian_run").unwrap(), Vec2::new(0.0, 7.0), 0.0);
    game.leave_editor();
    assert_eq!((game.allies.allies.len(), game.zombies.alive_count()), (1, 1));
    assert_eq!(game.allies.allies[0].civilian, Some(CivilianModel::Woman));
    game.player_selected = false;
    game.allies.select_all();
    game.take_control(true);
    assert_eq!(game.player.civilian, Some(CivilianModel::Woman));
    assert_eq!(game.allies.allies[0].civilian, None);
}
