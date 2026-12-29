//! The open maps inside the game loop: the build mode, what turrets and workers do, the rooms that
//! can be entered, the hive and what the screen says about all of it.

use std::fmt::Write;

use glam::{Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;

use super::build::{collapse, Fire, Outcome, Role, Wish, PURSE};
use super::crew::{Job, DOZER_REACH, MOST as MOST_WORKERS};
use super::world::built::RoomKind;
use super::world::open::{ramp_foot, CAMP};
use super::*;

/// Gold for the queen.
const BOUNTY: u32 = 2500;
/// How far a bulldozer goes by itself to help.
const DOZER_ERRAND: f32 = 170.0;

impl Game {
    /// Sets up the camp, the workers and the hive. On the other maps, it clears them.
    pub(super) fn begin_outpost(&mut self) {
        let map = self.world.map_id;
        self.touchdown.settle();
        self.works.reset(map, &mut self.world, &mut self.nav);
        self.crew.reset(map);
        self.nests.reset(match map {
            MapId::Terraformation => Some(&crate::game::world::open::hive_mark),
            MapId::HiveWorld => Some(&|mark| crate::game::models::hive_world::world().mark(mark)),
            _ => None,
        });
        (self.build_hold, self.dozer_timer, self.service_timer) = (None, 0.0, 0.0);
        self.dozers.clear();
        if self.world.made.is_some() {
            return self.raise_structures();
        }
        if !map.has_works() {
            return;
        }
        self.player.gold += PURSE;
        if map == MapId::Terraformation {
            self.disembark();
        } else {
            self.player.position = CAMP;
            self.player.yaw = 0.0;
            self.allies.spawn_platoon(CAMP);
        }
        for a in &mut self.allies.allies {
            a.order_pos = None;
        }
    }

    /// The marines and the player walk out of the big ship.
    pub(super) fn disembark(&mut self) {
        let foot = ramp_foot();
        self.player.position = foot + Vec2::new(0.0, 5.0);
        self.player.yaw = 0.0;
        let first = self.allies.allies.len();
        self.allies.spawn_platoon(foot + Vec2::new(0.0, 6.0));
        for (k, a) in self.allies.allies[first..].iter_mut().enumerate() {
            let goal = a.pos;
            a.order(goal, goal);
            a.pos = foot + Vec2::new(if k % 2 == 0 { -1.1 } else { 1.1 }, 1.5 - (k / 2) as f32 * 0.9);
        }
    }

    /// Spot of the ground that the view points at.
    fn build_aim(&self) -> Option<Vec2> {
        let ray = if self.camera.is_fps() {
            wiel_engine::math::Ray { origin: self.camera.eye_position(), dir: self.camera.fps_forward() }
        } else {
            let m = self.input.mouse_pos;
            self.camera.screen_to_ray(m.x, m.y, self.screen_w, self.screen_h)
        };
        let mut y = terrain_height(self.player.position.x, self.player.position.y);
        let mut hit = None;
        for _ in 0..4 {
            let Some(p) = ray.intersect_ground_y(y) else { break };
            y = terrain_height(p.x, p.z);
            hit = Some(Vec2::new(p.x, p.z));
        }
        // Over the horizon: as far as the arm reaches.
        hit.or_else(|| Some(self.player.position + Vec2::new(ray.dir.x, ray.dir.z).normalize_or(Vec2::Y) * 20.0))
    }

    /// Structures of a map made in the editor.
    pub(super) fn raise_structures(&mut self) {
        let Some(made) = &self.world.made else { return };
        let building = made.plan.building();
        let sites: Vec<_> = made.plan.marks.iter().filter_map(|m| if let custom::What::Structure(r) = m.kind.what { Some((r, m.pos, m.quarter())) } else { None }).collect();
        self.works.raise(sites.into_iter(), building, &mut self.world);
        if self.editor.active {
            return;
        }
        self.works.settle(&mut self.world, &mut self.nav);
        if building {
            self.player.gold += PURSE;
        }
    }

    /// `K` starts and ends the construction; meanwhile the wheel and the left button are its own.
    pub(super) fn update_building(&mut self, dt: f32) {
        if !self.works.hired {
            return;
        }
        if self.input.is_key_just_pressed(KeyCode::KeyK) && self.player.alive {
            self.works.active = !self.works.active;
            self.sound.click();
        }
        if self.input.is_key_just_pressed(KeyCode::KeyO) && !self.nests.cleansed && self.zombies.call_wave() {
            self.sound.click();
        }
        if !self.player.alive || self.vehicles.driving.is_some() {
            self.works.active = false;
        }
        if !self.works.active {
            return;
        }
        let wish = Wish {
            notches: std::mem::take(&mut self.input.scroll_delta),
            turn: self.input.is_key_just_pressed(KeyCode::KeyR),
            press: std::mem::take(&mut self.input.left_just_pressed),
            hold: self.input.left_down,
            remove: self.input.is_key_just_pressed(KeyCode::Delete) || self.input.is_key_just_pressed(KeyCode::Backspace),
        };
        self.build_hold = Some(std::mem::take(&mut self.input.left_down));
        let aim = self.build_aim();
        let on_foot = (!self.camera.is_command()).then_some(self.player.position);
        match self.works.plan(dt, wish, aim, on_foot, &mut self.player.gold, &self.world) {
            Outcome::Nothing => {}
            Outcome::Placed => {
                self.sound.click();
                // There are no workers on the maps made in the editor.
                if self.world.made.is_some() {
                    self.works.labor(self.works.list.len() - 1, 1.0e4);
                }
                if let (Some(at), Some(open)) = (self.works.list.last().map(|s| s.at), &mut self.world.open) {
                    open.regrow(at);
                }
            }
            Outcome::Removed | Outcome::Refused => self.sound.click(),
        }
    }

    /// Sandbox: places a structure without the mouse, finished if `done`.
    pub fn build_at(&mut self, role: Role, at: Vec2, quarter: u8, done: bool) -> bool {
        if !self.works.allowed {
            return false;
        }
        self.works.place(role, at, quarter);
        if done {
            self.works.labor(self.works.list.len() - 1, 1.0e4);
        }
        true
    }

    /// Everything that happens on the open maps besides the soldiers and the waves.
    pub(super) fn update_outpost(&mut self, dt: f32) {
        if !self.works.allowed {
            return;
        }
        self.works.batter(&self.zombies.batter);
        self.zombies.batter.clear();
        for i in 0..self.works.ruins.len() {
            let at = self.works.ruins[i];
            collapse(&mut self.effects, at);
            self.sound.play(Sfx::Boom, at);
        }
        self.works.ruins.clear();

        let (player, allies, crew, cars) = (&self.player, &self.allies, &self.crew, &self.vehicles);
        self.works.update(dt, &mut self.zombies, &mut self.world, |p, r| {
            player.alive && player.position.distance(p) < r
                || allies.allies.iter().any(|a| a.is_up() && a.pos.distance_squared(p) < r * r)
                || crew.list.iter().any(|h| h.alive() && h.pos.distance_squared(p) < r * r)
                || cars.list.iter().any(|v| v.speed() > 0.5 && v.xz().distance(p) < r + 5.0)
        });
        for i in 0..self.works.volleys.len() {
            let v = self.works.volleys[i];
            self.fire_volley(v);
        }
        for i in 0..self.works.blasts.len() {
            let at = self.works.blasts[i];
            self.ordnance.burst(at, 0.7);
            self.detonate(at, 4.4, 190.0);
        }

        self.dozers.clear();
        self.dozers.extend(self.vehicles.list.iter().filter(|v| v.kind == VehicleKind::Earthmover).map(|v| v.xz()));
        self.crew.update(dt, &mut self.works, &self.world, &mut self.nav, &self.zombies, &self.dozers, self.player.position, &mut self.effects);
        self.send_dozers(dt);
        while let Some((role, at)) = self.works.finished.pop() {
            self.inaugurate(role, at);
        }
        self.world_changed |= self.works.settle(&mut self.world, &mut self.nav);
        if self.world.built.visit(self.player.position) {
            let p = self.player.position;
            self.nav.touch(&self.world, p - 26.0, p + 26.0);
        }
        self.serve_rooms(dt);

        if self.nests.update(self.player.position, &self.world, &mut self.zombies) {
            self.player.add_reward(BOUNTY, BOUNTY);
            self.zombies.hold = true;
            self.camera.add_shake(0.7, 0.8);
        }
    }

    /// Turrets of the armored vehicles, on every map.
    pub(super) fn fire_turrets(&mut self, dt: f32) {
        self.vehicles.guns(dt, &self.zombies, &self.world, &self.allies, self.player.world_pos(), &mut self.ally_shots_buf);
        for i in 0..self.vehicles.shells.len() {
            let crate::game::vehicles::Shell { from: muzzle, to: hit, blast } = self.vehicles.shells[i];
            let d = (hit - muzzle).normalize_or(Vec3::Z);
            self.effects.spawn_weapon_muzzle(muzzle, d, WeaponKind::Bazooka);
            self.effects.spawn_tracer(muzzle, hit, true);
            self.sound.play(Sfx::Boom, muzzle);
            self.ordnance.burst(hit, 0.6);
            self.detonate(hit, blast.0, blast.1);
        }
        self.vehicles.shells.clear();
    }

    fn fire_volley(&mut self, v: build::Volley) {
        match v.fire {
            Fire::Bullet(damage) => {
                let weapon = if damage > 40.0 { WeaponKind::Sniper } else { WeaponKind::M249 };
                self.ally_shots_buf.push(AllyShot { weapon, muzzle: v.muzzle, dir: v.dir, range: 72.0, damage });
            }
            Fire::Shell => {
                self.effects.spawn_weapon_muzzle(v.muzzle, v.dir, WeaponKind::Bazooka);
                self.effects.spawn_tracer(v.muzzle, v.target, true);
                self.ordnance.burst(v.target, 0.5);
                self.detonate(v.target, 3.6, 150.0);
            }
            Fire::Flame => {
                self.effects.spawn_flame_jet(v.muzzle, v.dir);
                let dir = Vec2::new(v.dir.x, v.dir.z).normalize_or(Vec2::Y);
                self.zombies.damage_in_cone(Vec2::new(v.muzzle.x, v.muzzle.z), 0.0, dir, 13.0, 0.86, 9.0, &mut self.flame_hits_buf);
                self.reward_hits();
            }
            Fire::Arc => {
                self.effects.spawn_weapon_muzzle(v.muzzle, v.dir, WeaponKind::Plasma);
                self.effects.spawn_plasma_tracer(v.muzzle, v.target);
                self.burn(v.target, 3.2, 62.0);
            }
            Fire::Missile => {
                self.effects.spawn_weapon_muzzle(v.muzzle, v.dir, WeaponKind::MissileLauncher);
                self.munitions.launch(Round::Missile, v.muzzle, (v.dir + Vec3::Y * 0.25).normalize() * Round::Missile.speed());
                self.sound.play(Sfx::Dash, v.muzzle);
            }
        }
    }

    /// Gold for whoever died among the last area hits.
    pub(super) fn reward_hits(&mut self) {
        for i in 0..self.flame_hits_buf.len() {
            let hit = self.flame_hits_buf[i];
            if hit.killed {
                let (g, xp) = Self::kill_reward(hit.kind);
                self.player.add_reward(g, xp);
                self.sound.hit(hit.pos, hit.kind, true, self.world.map_id, true);
            }
        }
    }

    /// Bulldozers without a driver go where something is being built.
    fn send_dozers(&mut self, dt: f32) {
        self.dozer_timer -= dt;
        if self.dozer_timer > 0.0 {
            return;
        }
        self.dozer_timer = 1.5;
        for i in 0..self.vehicles.list.len() {
            let v = &self.vehicles.list[i];
            if v.kind != VehicleKind::Earthmover || self.vehicles.driving == Some(i) || v.ordered() || v.selected {
                continue;
            }
            let at = v.xz();
            let pending = self.works.list.iter().filter(|s| !s.done() && s.gap(at) < DOZER_ERRAND);
            let Some(site) = pending.min_by(|a, b| a.gap(at).total_cmp(&b.gap(at))).copied() else { continue };
            if site.gap(at) > DOZER_REACH * 0.7 {
                let bench = site.bench(at);
                self.vehicles.send(i, bench + (bench - site.at).normalize_or(Vec2::Y) * 6.0, &self.world);
            }
        }
    }

    /// What a building brings when it is finished.
    fn inaugurate(&mut self, role: Role, at: Vec2) {
        let pos = Vec3::new(at.x, terrain_height(at.x, at.y) + 1.0, at.y);
        self.sound.play(Sfx::Reload, pos);
        self.world_changed = true;
        if role == Role::Barracks {
            let job = if self.works.future { Job::Android } else { Job::Engineer };
            let door = at + Vec2::new(0.0, 8.0);
            for k in 0..2 {
                if self.crew.workers() < MOST_WORKERS {
                    self.crew.hire(job, self.world.resolve_circle(door + Vec2::new(k as f32 * 1.6 - 0.8, 0.0), 0.5));
                }
            }
            for role in [allies::Role::Rifleman, allies::Role::Gunner, allies::Role::Medic] {
                self.allies.spawn_near(role, door, &self.world);
            }
        }
    }

    /// Rooms look after whoever is inside.
    fn serve_rooms(&mut self, dt: f32) {
        let Some(room) = self.world.built.visiting().copied() else {
            self.service_timer = 0.0;
            return;
        };
        self.service_timer += dt;
        match room.kind {
            RoomKind::Infirmary if self.player.alive => {
                self.player.hp = (self.player.hp + 14.0 * dt).min(self.player.max_hp);
                self.player.load = super::infection::cared(self.player.load, dt);
            }
            RoomKind::Armory if self.service_timer > 2.5 => {
                self.service_timer = 0.0;
                self.player.inventory.refill_active();
                self.player.inventory.add_grenades(1, Player::MAX_GRENADES);
                self.player.inventory.add_special(Player::MAX_SPECIAL);
                self.player.inventory.resupply(1);
            }
            RoomKind::Quarters | RoomKind::Home if self.player.alive => {
                self.player.hp = (self.player.hp + 4.0 * dt).min(self.player.max_hp);
            }
            _ => {}
        }
    }

    pub(super) fn grow_plants(&mut self, eye: Vec3) {
        if let Some(mut open) = self.world.open.take() {
            let world = &self.world;
            open.stream(eye, |p| {
                let mut solid = false;
                world.near(p, 0.8, |c| solid |= c.intersects_circle_xz(p, 0.8));
                solid
            });
            self.world.open = Some(open);
        }
    }

    pub(super) fn render_outpost(&self, renderer: &mut Renderer) {
        if self.world.map_id == MapId::Terraformation {
            self.touchdown.render(renderer);
        }
        if !self.touchdown.active {
            self.vehicles.render(renderer);
        }
        if self.works.allowed {
            self.works.render(renderer, self.elapsed);
            self.crew.render(renderer, self.elapsed);
        }
    }

    pub(super) fn render_outpost_hud(&self, renderer: &mut Renderer) {
        if !self.works.allowed || self.gear.camera.is_some() {
            return;
        }
        // How far each structure is
        for s in &self.works.list {
            let hurt = s.hp / s.role.plan().hp;
            if s.done() && hurt > 0.97 || s.at.distance_squared(self.player.position) > 70.0 * 70.0 {
                continue;
            }
            let top = s.ground() + Vec3::Y * (s.role.plan().size.y.min(3.4) + 0.7);
            if let Some(p) = self.camera.world_to_screen01(top) {
                let (value, color) = if s.done() { (hurt, [0.95, 0.35, 0.22, 0.95]) } else { (s.progress, [1.0, 0.76, 0.22, 0.95]) };
                renderer.submit_hud_rect(p.x - 0.021, p.y, 0.042, 0.007, [0.02, 0.03, 0.04, 0.75]);
                renderer.submit_hud_rect(p.x - 0.020, p.y + 0.0012, 0.040 * value.clamp(0.0, 1.0), 0.0046, color);
            }
        }
        if self.works.active {
            self.works.render_hud(renderer, self.player.gold);
        }
        if self.world.made.is_some() {
            return;
        }
        let mut text = StackText::<96>::new();
        let color = if self.nests.cleansed {
            let _ = write!(text, "THE QUEEN IS DEAD: THE HIVE IS CLEAR");
            [0.55, 1.0, 0.62, 0.95]
        } else if let Some(t) = self.zombies.countdown() {
            let _ = write!(text, "WAVE {} IN {:.0} S   O: CALL IT NOW{}", self.zombies.wave + 1, t.ceil(), if self.works.active { "" } else { "   K: BUILD" });
            [1.0, 0.86, 0.46, 0.95]
        } else {
            let _ = write!(text, "WAVE {}: {} LEFT", self.zombies.wave, self.zombies.remaining_in_wave());
            [1.0, 0.52, 0.40, 0.95]
        };
        crate::game::ui::plate(renderer, [0.29, 0.066, 0.42, 0.030], 0.9);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.073, 0.0070, 0.018, color);
        if self.world.map_id == MapId::Terraformation && self.world.in_hive(self.player.position) && !self.nests.cleansed {
            let mut text = StackText::<48>::new();
            let _ = write!(text, "HIVE: {} CREATURES", self.nests.left(&self.zombies));
            draw_text_centered(renderer, text.as_str(), 0.5, 0.155, 0.0068, 0.018, [1.0, 0.60, 0.30, 0.95]);
        }
        if let Some(room) = self.world.built.visiting() {
            let about = match room.kind {
                RoomKind::Infirmary => "INFIRMARY: HEALS YOU",
                RoomKind::Armory => "ARMORY: AMMO AND GRENADES",
                RoomKind::Quarters => "BARRACKS: REST",
                RoomKind::Bunker => "BUNKER: UNDER COVER",
                RoomKind::Lab => "LABORATORY",
                RoomKind::Home => "ABANDONED HOUSE",
            };
            draw_text_centered(renderer, about, 0.5, 0.88, 0.0070, 0.018, [0.62, 0.92, 1.0, 0.95]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.update(DT, 1280.0, 720.0);
        }
    }

    #[test]
    fn the_desert_starts_calm_and_the_first_wave_comes() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Desert);
        assert!(!game.cinematic_active() && game.allies.count() > 4 && game.player.gold >= PURSE);
        assert_eq!((game.zombies.alive_count(), game.zombies.wave), (0, 0));
        assert!(game.zombies.call_wave());
        game.god_mode = true;
        run(&mut game, 6.0);
        assert!(game.zombies.wave == 1 && game.zombies.alive_count() > 0);
        // They reach the camp and its guns.
        run(&mut game, 40.0);
        assert!(game.zombies.kills > 0, "nobody arrived");
        game.switch_map(MapId::EarthOutpost);
        assert!(!game.works.allowed && game.crew.list.is_empty() && game.zombies.wave == 1);
    }

    #[test]
    fn the_big_ship_lands_and_its_vehicles_can_be_driven() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Terraformation);
        assert!(game.cinematic_active() && game.allies.count() == 0);
        run(&mut game, 26.0);
        assert!(!game.cinematic_active() && game.allies.count() > 4);
        for kind in [VehicleKind::Dropship, VehicleKind::Apc, VehicleKind::Rover, VehicleKind::Earthmover] {
            assert!(game.vehicles.list.iter().any(|v| v.kind == kind), "{kind:?} is missing");
        }
        // The dropship takes off and flies away.
        let i = game.vehicles.list.iter().position(|v| v.kind == VehicleKind::Dropship).expect("checked above");
        game.vehicles.driving = Some(i);
        game.input.handle_key(KeyCode::Space, true);
        run(&mut game, 6.0);
        game.input.handle_key(KeyCode::KeyW, true);
        run(&mut game, 6.0);
        let v = &game.vehicles.list[i];
        assert!(v.pos.y > 25.0 && v.speed() > 30.0, "at {} with {} m/s", v.pos, v.speed());
    }

    #[test]
    fn hostiles_break_through_a_closed_ring() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Desert);
        game.zombies.hold = true;
        game.god_mode = true;
        game.allies.reset();
        game.works.list.clear();
        // Nobody repairs it.
        game.crew.list.clear();
        let c = Vec2::new(-60.0, 40.0);
        game.player.position = c;
        for k in -1..=1 {
            for s in [-1.0f32, 1.0] {
                game.build_at(Role::Fence, c + Vec2::new(k as f32 * 4.0, s * 6.0), 0, true);
                game.build_at(Role::Fence, c + Vec2::new(s * 6.0, k as f32 * 4.0), 1, true);
            }
        }
        run(&mut game, 0.2);
        let whole = game.works.list.len();
        for k in 0..6 {
            game.zombies.settle(c + Vec2::new(k as f32 - 3.0, 18.0), ZombieKind::Shambler, 0);
        }
        run(&mut game, 45.0);
        assert!(game.works.list.len() < whole, "the fence still stands");
    }
}
