//! HIVE WORLD: the trip between the ship in orbit and the planet. Both are in the same world, one high
//! above the other; the dropship crosses space, falls through the air for some seconds and comes out
//! over the landing site. Going up through the clouds does the same the other way round.

use std::f32::consts::{PI, TAU};
use std::fmt::Write;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};

use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::lighting::SceneLook;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::fauna::Fauna;
use super::models::hive_world::{self, WATER};
use super::models::refinery::HANGAR;
use super::models::starship::{self, ALTITUDE, KEEL, ORIGIN, SPACE};
use super::ordnance::glow;
use super::world::hive_world::{footing, START};
use super::*;

/// Way from the hangar to the edge of the air, and sizes (sine) of the planet at both ends.
const WAY: f32 = 2400.0;
const PLANET: (f32, f32) = (0.36, 0.93);
/// Horizontal direction of the planet, where the sky of space paints it.
const TOWARD: Vec2 = Vec2::new(-0.316_227_77, 0.948_683_3);
const DOWNWARD: f32 = -0.34;
/// Seconds of the fall, and the one in which the view, white with heat, goes from one place to the other.
const ENTRY: f32 = 7.5;
const SWAP: f32 = 3.6;
/// Height over the planet at which ships appear, and from which they leave.
const ARRIVAL: f32 = 250.0;
pub const TOP: f32 = 330.0;
const BOUNTY: u32 = 600;
const ROCKS: usize = 70;

#[derive(Copy, Clone, Debug)]
struct Crossing {
    ship: usize,
    time: f32,
    /// Toward the planet.
    down: bool,
}

#[derive(Default)]
pub struct Voyage {
    pub on: bool,
    crossing: Option<Crossing>,
    /// The squad already set foot on the planet.
    pub landed: bool,
    fauna: Fauna,
    /// Position, size and turn of each asteroid.
    rocks: Vec<(Vec3, f32, f32)>,
}

/// Whether something at this height is out of the air, on the ship or around it.
pub fn in_space(p: Vec3) -> bool {
    p.y > SPACE
}

/// Whether `p` is in the hangar or on the deck behind it.
pub fn on_deck(p: Vec3) -> bool {
    in_space(p) && starship::over_deck(p.x, p.z) && (-1.0..HANGAR.1).contains(&starship::local(p).y)
}

/// How far along the way to the planet `p` is, from 0 to 1.
fn progress(p: Vec3) -> f32 {
    let from = Vec2::new(p.x, p.z) - ORIGIN - Vec2::Y * HANGAR.3;
    (from.dot(TOWARD) / WAY).clamp(0.0, 1.0)
}

/// Speed of a ship in space: calm next to the hangar and fast far from everything.
pub fn boost(p: Vec3) -> f32 {
    let l = starship::local(p);
    let gap = (l.abs() - Vec3::new(30.0, 40.0, 90.0)).max(Vec3::ZERO).length();
    1.0 + 2.6 * (gap / 260.0).min(1.0)
}

/// Limits of the space that can be flown.
pub fn confine(p: Vec3) -> Vec3 {
    p.clamp(Vec3::new(-2000.0, 1180.0, -1700.0), Vec3::new(1500.0, 1950.0, 2600.0))
}

impl Voyage {
    fn start(&mut self) {
        let planet = hive_world::world();
        if self.rocks.is_empty() {
            self.fauna = Fauna::new(planet);
            let mut n = 0u32;
            while self.rocks.len() < ROCKS {
                let h = |k: u32| wiel_engine::mesh::builder::hash2(n as i32, k as i32 + 700);
                // Around the way, not on it
                let along = 260.0 + 2100.0 * h(1);
                let side = (if h(2) > 0.5 { 1.0 } else { -1.0 }) * (70.0 + 520.0 * h(3) * h(3));
                let p = ORIGIN + TOWARD * along + TOWARD.perp() * side;
                self.rocks.push((Vec3::new(p.x, ALTITUDE - 190.0 + 420.0 * h(4), p.y), 4.0 + 38.0 * h(5).powi(3), h(6) * TAU));
                n += 1;
            }
        }
        (self.on, self.landed, self.crossing) = (true, false, None);
    }

    pub fn crossing(&self) -> bool {
        self.crossing.is_some()
    }

    /// Heat around the ship, from 0 to 1.
    fn heat(&self) -> f32 {
        self.crossing.map_or(0.0, |c| if c.time < SWAP { (c.time / SWAP).powf(1.5) } else { (1.0 - (c.time - SWAP) / (ENTRY - SWAP)).max(0.0) })
    }

    /// Size of the planet in the sky seen from `eye`; nothing on the ground.
    pub fn space(&self, eye: Vec3) -> Option<f32> {
        (self.on && in_space(eye)).then(|| {
            let falling = self.crossing.filter(|c| c.down).map_or(0.0, |c| (c.time / SWAP).min(1.0) * 0.05);
            let k = progress(eye);
            PLANET.0 + (PLANET.1 - PLANET.0) * k * k + falling
        })
    }
}

impl Game {
    /// The marines wait in the hangar, behind their dropships.
    pub(super) fn begin_voyage(&mut self) {
        self.voyage.on = false;
        if self.world.map_id != MapId::HiveWorld {
            return;
        }
        self.voyage.start();
        self.zombies.hold = true;
        self.player.position = START;
        self.player.yaw = 0.0;
        // Looking at the dropships and, past them, at the planet
        (self.camera.yaw, self.camera.pitch) = (PI, 0.42);
        self.allies.spawn_platoon(START);
        for (k, a) in self.allies.allies.iter_mut().enumerate() {
            a.pos = START + Vec2::new((k % 5) as f32 * 1.7 - 3.4, 2.4 - (k / 5) as f32 * 1.7 * 2.0);
            a.order_pos = None;
        }
    }

    /// Before the vehicles move: starts and carries out the crossings.
    pub(super) fn update_voyage(&mut self, dt: f32) {
        if !self.voyage.on {
            return;
        }
        if self.voyage.crossing.is_none() {
            let climbs = self.input.is_key_down(KeyCode::Space) && !self.camera.is_command();
            self.voyage.crossing = self.vehicles.driving.and_then(|ship| {
                let at = self.vehicles.list[ship].pos;
                let down = in_space(at);
                (if down { progress(at) >= 1.0 } else { climbs && at.y > TOP - 1.0 }).then_some(Crossing { ship, time: 0.0, down })
            });
        }
        if let Some(mut c) = self.voyage.crossing {
            let before = c.time;
            c.time += dt;
            if before < SWAP && c.time >= SWAP {
                self.cross(c);
            }
            let car = &mut self.vehicles.list[c.ship];
            let ahead = Quat::from_rotation_y(car.yaw) * Vec3::Z;
            let sink = match (c.down, c.time < SWAP) {
                (true, true) => Vec3::new(TOWARD.x, DOWNWARD, TOWARD.y).normalize() * 190.0,
                (true, false) => ahead * 46.0 - Vec3::Y * 15.0,
                (false, true) => ahead * 20.0 + Vec3::Y * 30.0,
                (false, false) => ahead * 90.0,
            };
            // Over the ceiling the ship is held; the push only shows as speed.
            car.push(sink, dt);
            self.camera.add_shake(0.10 + 0.45 * self.voyage.heat(), 0.15);
            self.voyage.crossing = (c.time < ENTRY).then_some(c);
        }
        let up = in_space(self.player.world_pos());
        if !up && !self.voyage.landed && (self.player.aboard.is_none() || self.vehicles.driving.or(self.cabin.map(|c| c.ship)).is_some_and(|v| self.vehicles.list[v].docked(&self.world))) {
            self.voyage.landed = true;
        }
        self.zombies.hold = up || !self.voyage.landed || self.nests.cleansed;
        if !up && self.nests.update(self.player.position, &self.world, &mut self.zombies) {
            self.player.add_reward(BOUNTY, BOUNTY);
            self.camera.add_shake(0.7, 0.8);
        }
        if up && self.player.alive {
            self.tend(dt);
        }
    }

    /// The infirmary and the armory of the ship look after whoever is inside.
    fn tend(&mut self, dt: f32) {
        let l = self.player.position - ORIGIN;
        let Some((_, room)) = starship::rooms().into_iter().find(|(c, _)| (l - *c).abs().max_element() < 6.4) else { return };
        match room {
            starship::Room::Infirmary => self.player.hp = (self.player.hp + 14.0 * dt).min(self.player.max_hp),
            starship::Room::Armory if (self.elapsed / 2.5) as u32 != ((self.elapsed - dt) / 2.5) as u32 => {
                self.player.inventory.refill_active();
                self.player.inventory.add_grenades(1, Player::MAX_GRENADES);
                self.player.inventory.add_special(Player::MAX_SPECIAL);
                self.player.inventory.resupply(1);
            }
            _ => {}
        }
    }

    /// Takes the ship, with everybody in it, to the other end of the crossing.
    fn cross(&mut self, c: Crossing) {
        let (from, turn) = (self.vehicles.list[c.ship].pos, self.vehicles.list[c.ship].yaw);
        let (to, yaw) = if c.down {
            // From the side that the hive leaves free, so the first thing in sight is the site and the hive behind it
            let side = -hive_world::world().hive.normalize();
            let p = side * 330.0;
            (Vec3::new(p.x, ARRIVAL, p.y), (-side.x).atan2(-side.y))
        } else {
            let p = ORIGIN + TOWARD * WAY * 0.72;
            (Vec3::new(p.x, ALTITUDE + 6.0, p.y), (-TOWARD.x).atan2(-TOWARD.y))
        };
        self.vehicles.list[c.ship].warp(to, yaw);
        self.camera.target += to - from;
        self.camera.fps_yaw += yaw - turn;
        self.camera.yaw += yaw - turn;
        self.world_changed = true;
        // Whoever did not come stays where they are instead of looking for a way.
        for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none()) {
            a.boarding = None;
            a.order(a.pos, a.pos);
        }
        if !c.down {
            self.zombies.clear_wild();
        }
    }

    /// Sandbox: puts the first dropship, with the player at its controls, somewhere on the trip.
    pub fn jump_voyage(&mut self, place: &str, n: usize) -> bool {
        if !self.voyage.on {
            return false;
        }
        let v = self.ship_inside().unwrap_or(0);
        let planet = hive_world::world();
        let (to, yaw) = match place {
            "hangar" => (Vec3::new(ORIGIN.x - 11.0, ALTITUDE, ORIGIN.y + 1.0), 0.0),
            "space" => {
                let p = ORIGIN + TOWARD * WAY * (n as f32 / 100.0) + Vec2::Y * HANGAR.3;
                (Vec3::new(p.x, ALTITUDE + 4.0, p.y), TOWARD.x.atan2(TOWARD.y))
            }
            "site" => {
                let p = planet.sites[n.min(2)].0;
                (Vec3::new(p.x, terrain_height(p.x, p.y), p.y), 0.0)
            }
            "sky" => (Vec3::new(0.0, ARRIVAL, 0.0), 0.0),
            _ => return false,
        };
        self.voyage.crossing = None;
        if let Some(fleet) = &mut self.vehicles.six_dof { fleet.clear(); }
        self.vehicles.list[v].warp(to, yaw);
        self.world_changed = true;
        if self.cabin.is_none() && self.vehicles.driving.is_none() {
            self.drive_vehicle(v);
        }
        self.camera.target = to;
        self.camera.fps_yaw = yaw;
        true
    }

    /// The command view does not leave the deck while the player is on the ship.
    pub(super) fn keep_view_on_deck(&mut self) {
        if !self.voyage.on || !self.camera.is_command() || !in_space(self.player.world_pos()) {
            return;
        }
        let flying = self.ship_inside().is_some_and(|v| !self.vehicles.list[v].docked(&self.world));
        if flying {
            self.toggle_command();
            return;
        }
        let t = footing(Vec2::new(self.camera.target.x, self.camera.target.z), 0.0);
        self.camera.target = Vec3::new(t.x, ALTITUDE + 0.9, t.y);
    }

    /// Light of the place: no haze in space, more reach from high up.
    pub(super) fn tint_voyage(&self, eye: Vec3, look: &mut SceneLook) {
        if !self.voyage.on || in_space(eye) {
            return;
        }
        let high = eye.y.max(0.0) * 1.3;
        look.lighting.fog_start += high;
        look.lighting.fog_end += high;
        let heat = self.voyage.heat();
        for (c, hot) in look.lighting.sun_color.iter_mut().zip([0.9, 0.35, 0.10]) {
            *c += hot * heat;
        }
    }

    pub(super) fn render_voyage(&self, renderer: &mut Renderer) {
        if !self.voyage.on {
            return;
        }
        let eye = renderer.camera_pos();
        let plain = |m: Mat4| InstanceRaw::new(m, [1.0; 4]);
        if in_space(eye) {
            let at = Vec3::new(ORIGIN.x, ALTITUDE, ORIGIN.y);
            let l = starship::local(eye);
            let inside = l.z < HANGAR.3 && l.x.abs() < 24.5 && l.y < HANGAR.1 && l.y > -1.0;
            // The hangar and the deck, only from where they can be seen
            if l.z < 700.0 {
                renderer.submit_uncullable(MeshId::ShipBay, plain(Mat4::from_translation(at)));
            }
            let open = self.world.roof_hidden || inside;
            if open || l.x.abs() < 30.0 && l.z > 0.0 && l.z < 200.0 {
                renderer.submit_static(MeshId::ShipDeck, plain(Mat4::from_translation(at)), at - Vec3::Z * 50.0, 36.0);
            }
            if !open {
                renderer.submit(MeshId::ShipHull, plain(Mat4::from_translation(at)), at - Vec3::Z * 27.0, 70.0);
                renderer.submit(MeshId::Mothership, plain(Mat4::from_translation(at + KEEL)), at + KEEL, 100.0);
            }
            for &(p, size, turn) in &self.voyage.rocks {
                let rot = Quat::from_euler(EulerRot::YXZ, turn + self.elapsed * 0.03, turn * 2.0, self.elapsed * 0.02);
                renderer.submit(MeshId::Asteroid, plain(Mat4::from_scale_rotation_translation(Vec3::new(1.0, 0.75 + 0.05 * turn, 1.1) * size, rot, p)), p, size * 1.5);
            }
        } else {
            let planet = hive_world::world();
            renderer.submit_uncullable(MeshId::AlienRiver, plain(Mat4::IDENTITY));
            self.voyage.fauna.render(renderer, planet, self.elapsed);
            self.render_splash(renderer);
        }
        // Air on fire around the nose
        let heat = self.voyage.heat();
        if let Some(c) = self.voyage.crossing.filter(|_| heat > 0.02) {
            let car = &self.vehicles.list[c.ship];
            for k in 0..14 {
                let a = k as f32 * 2.399;
                let flicker = (self.elapsed * (17.0 + k as f32) + a).sin() * 0.5 + 0.5;
                let back = ((self.elapsed * 2.3 + k as f32 * 0.37) % 1.0) * 9.0;
                let p = car.pos + car.rotation() * Vec3::new(a.cos() * (1.2 + back * 0.32), 1.4 + a.sin() * (0.9 + back * 0.22), 9.6 - back);
                glow(renderer, p, (1.6 + 2.4 * flicker) * (0.5 + heat), [255, 120 + (70.0 * flicker) as u8, 50], heat * (0.5 + 0.5 * flicker));
            }
            renderer.push_point_light(car.pos + car.rotation() * Vec3::new(0.0, 2.2, 10.0), 22.0, [1.0, 0.45, 0.16], 5.0 * heat);
        }
    }

    /// Ring around whoever wades through a river.
    fn render_splash(&self, renderer: &mut Renderer) {
        let color = hive_world::world().palette.glow;
        let feet = self.player.aboard.is_none().then(|| self.player.world_pos());
        for p in self.allies.allies.iter().filter(|a| a.stand.is_none()).map(|a| Vec3::new(a.pos.x, terrain_height(a.pos.x, a.pos.y), a.pos.y)).chain(feet) {
            if p.y < WATER - 0.1 {
                glow(renderer, Vec3::new(p.x, WATER + 0.05, p.z), 0.9, color.map(|c| (c * 255.0) as u8), 0.22);
            }
        }
    }

    /// Marker with a name and how far it is. Whatever is out of the view sticks to its edge.
    fn mark_place(&self, renderer: &mut Renderer, name: &str, at: Vec3, meters: f32, color: [f32; 4]) {
        let Some(p) = self.camera.world_to_screen01(at) else { return };
        if !(0.03..0.97).contains(&p.x) || !(0.20..0.82).contains(&p.y) {
            return;
        }
        let mut text = StackText::<48>::new();
        let _ = if meters >= 1000.0 { write!(text, "{name} {:.1} KM", meters / 1000.0) } else { write!(text, "{name} {meters:.0} M") };
        renderer.submit_hud_rect(p.x - 0.0035, p.y - 0.006, 0.007, 0.012, color);
        draw_text_centered(renderer, text.as_str(), p.x, p.y - 0.030, 0.0058, 0.015, color);
    }

    pub(super) fn render_voyage_hud(&self, renderer: &mut Renderer) {
        if !self.voyage.on || self.gear.camera.is_some() {
            return;
        }
        if let Some(c) = self.voyage.crossing {
            // White with heat around the change of place
            let veil = (1.0 - (c.time - SWAP).abs() / 1.3).clamp(0.0, 1.0);
            let tint = self.voyage.heat() * 0.22;
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [1.0, 0.62 + 0.3 * veil, 0.34 + 0.5 * veil, (veil * veil * (3.0 - 2.0 * veil)).max(tint)]);
            let title = if c.down { "ENTERING THE ATMOSPHERE" } else { "LEAVING THE ATMOSPHERE" };
            if (c.time * 3.0) as u32 % 3 != 2 {
                draw_text_centered(renderer, title, 0.5, 0.20, 0.0115, 0.030, [1.0, 0.93, 0.80, 1.0]);
            }
            return;
        }
        let at = self.player.world_pos();
        let planet = hive_world::world();
        let (cold, warm) = ([0.62, 0.92, 1.0, 0.95], [1.0, 0.70, 0.36, 0.95]);
        let ship = self.ship_inside();
        let aloft = ship.is_some_and(|v| !self.vehicles.list[v].docked(&self.world));
        let mut text = StackText::<112>::new();
        let mut color = cold;
        if in_space(at) {
            if aloft {
                if self.vehicles.six_dof.is_some() && self.vehicles.driving.is_some() && !on_deck(at) {
                    let _ = write!(text, "6-DOF   ");
                }
                let far = (1.0 - progress(at)) * WAY;
                let eye = self.camera.eye_position();
                self.mark_place(renderer, planet.name(), eye + Vec3::new(TOWARD.x * 0.94, DOWNWARD, TOWARD.y * 0.94) * 900.0, far * 10.0, cold);
                let mouth = Vec3::new(ORIGIN.x, ALTITUDE + 6.0, ORIGIN.y + HANGAR.3);
                if starship::local(at).z > HANGAR.3 + 12.0 {
                    self.mark_place(renderer, "HANGAR", mouth, mouth.distance(at), warm);
                }
                let _ = write!(text, "FLY TO {}: {:.0} KM", planet.name(), far * 0.01);
            } else if ship.is_some() {
                let _ = write!(text, "TAKE THE CONTROLS AND FLY OUT OF THE HANGAR");
            } else {
                let _ = write!(text, "BOARD A DROPSHIP WITH YOUR SQUAD   Z: SQUAD ABOARD   X: PILOT");
            }
        } else if aloft || !self.voyage.landed {
            for (n, (p, _)) in planet.sites.iter().enumerate() {
                let p = Vec3::new(p.x, 2.0, p.y);
                self.mark_place(renderer, ["LANDING SITE A", "LANDING SITE B", "LANDING SITE C"][n], p, p.distance(at), cold);
            }
            let hive = Vec3::new(planet.hive.x, 9.0, planet.hive.y);
            self.mark_place(renderer, "HIVE", hive, hive.distance(at), warm);
            let _ = write!(text, "{}   SHIFT: LAND   SPACE OVER {TOP:.0} M: BACK TO ORBIT", planet.name());
        } else {
            let (mouth, _) = planet.mouths[0];
            if !self.nests.cleansed && !self.world.in_hive(self.player.position) && mouth.distance(self.player.position) > 30.0 {
                self.mark_place(renderer, "HIVE", Vec3::new(mouth.x, 5.0, mouth.y), mouth.distance(self.player.position), warm);
            }
            if let Some(v) = self.vehicles.list.iter().filter(|v| v.has_ramp() && !in_space(v.pos)).min_by(|a, b| a.pos.distance_squared(at).total_cmp(&b.pos.distance_squared(at))) {
                let gap = v.pos.distance(at);
                if gap > 30.0 {
                    self.mark_place(renderer, "DROPSHIP", v.pos + Vec3::Y * 5.0, gap, cold);
                }
            }
            if self.nests.cleansed {
                color = [0.55, 1.0, 0.62, 0.95];
                let _ = write!(text, "THE QUEEN IS DEAD: RETURN TO THE SHIP");
            } else if self.world.in_hive(self.player.position) {
                color = warm;
                let _ = write!(text, "HIVE: {} CREATURES", self.nests.left(&self.zombies));
            } else if let Some(t) = self.zombies.countdown() {
                let _ = write!(text, "{}   SWARM {} IN {:.0} S", planet.name(), self.zombies.wave + 1, t.ceil());
            } else {
                color = warm;
                let _ = write!(text, "SWARM {}: {} LEFT", self.zombies.wave, self.zombies.remaining_in_wave());
            }
        }
        // The command view has its own title there
        let y = if self.camera.is_command() { 0.112 } else { 0.066 };
        crate::game::ui::plate(renderer, [0.25, y, 0.50, 0.030], 0.9);
        draw_text_centered(renderer, text.as_str(), 0.5, y + 0.007, 0.0070, 0.018, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn aboard_ship() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::HiveWorld);
        game.god_mode = true;
        game.step(DT, 1280.0, 720.0);
        game
    }

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.step(DT, 1280.0, 720.0);
        }
    }

    fn held(game: &mut Game, key: KeyCode, seconds: f32) {
        game.input.handle_key(key, true);
        run(game, seconds);
        game.input.handle_key(key, false);
    }

    #[test]
    fn dropship_cannon_fires_in_space_and_respects_cooldown() {
        let mut game = aboard_ship();
        game.take_controls(0);
        assert!(game.jump_voyage("space", 40));
        game.input.left_down = true;
        game.step(0.016, 1280.0, 720.0);
        assert!(!game.effects.tracers.is_empty());
        let delay = game.vehicles.list[0].cannon_delay;
        assert!(delay > 0.0);
        game.step(0.016, 1280.0, 720.0);
        assert!(game.vehicles.list[0].cannon_delay < delay);
    }

    #[test]
    fn manual_space_flight_rotates_and_warp_clears_spin() {
        let mut game = aboard_ship();
        game.take_controls(0);
        assert!(game.jump_voyage("space", 40));
        game.vehicles.six_dof = Some(wiel_engine::physics::space::SpaceFleet::with_capacity(1));
        let start = game.vehicles.list[0].pos;
        held(&mut game, KeyCode::ArrowLeft, 0.4);
        assert!(game.vehicles.list[0].roll.abs() > 0.05);
        held(&mut game, KeyCode::ArrowUp, 0.4);
        let ship = &game.vehicles.list[0];
        assert!(ship.rotation().mul_vec3(Vec3::Z).y > 0.05);
        assert!(ship.pos.distance(start) > 1.0);
        assert!(game.jump_voyage("sky", 0));
        assert!(game.vehicles.six_dof.as_ref().unwrap().is_empty());
    }

    #[test]
    fn the_squad_flies_from_the_hangar_to_the_planet_and_back() {
        let mut game = aboard_ship();
        assert_eq!((game.allies.count(), game.vehicles.list.len()), (10, 2));
        assert!((game.player.world_pos().y - ALTITUDE).abs() < 0.1 && game.zombies.hold);
        assert_eq!(game.vehicles.call(0, &mut game.allies), 10);
        run(&mut game, 20.0);
        assert_eq!(game.vehicles.aboard(0, &game.allies), 10);
        // Out through the mouth
        game.take_controls(0);
        held(&mut game, KeyCode::Space, 6.0);
        let l = starship::local(game.vehicles.list[0].pos);
        assert!(l.y > 3.0 && l.y < HANGAR.1, "in the hangar at {l}");
        game.input.handle_key(KeyCode::KeyW, true);
        run(&mut game, 6.0);
        assert!(starship::local(game.vehicles.list[0].pos).z > HANGAR.3 + 30.0, "still inside");
        game.vehicles.list[0].yaw = TOWARD.x.atan2(TOWARD.y);
        let mut steps = 0;
        while in_space(game.vehicles.list[0].pos) && steps < 60 * 30 {
            game.step(DT, 1280.0, 720.0);
            steps += 1;
        }
        game.input.handle_key(KeyCode::KeyW, false);
        assert!(steps < 45 * 30, "{steps} steps in space");
        run(&mut game, ENTRY);
        assert!(!game.voyage.crossing() && game.vehicles.list[0].pos.y > 60.0);
        assert!(game.allies.allies.iter().all(|a| a.stand.is_some_and(|p| p.y > 60.0 && p.y < 400.0)));
        // Down where it is level
        game.jump_voyage("sky", 0);
        held(&mut game, KeyCode::ShiftLeft, 30.0);
        assert!(game.vehicles.list[0].docked(&game.world) && game.vehicles.list[0].is_open() && game.voyage.landed);
        assert!(!game.zombies.hold);
        assert!(game.vehicles.unload(0, &mut game.allies, &game.world));
        run(&mut game, 14.0);
        assert_eq!(game.vehicles.aboard(0, &game.allies), 0);
        assert!(game.allies.allies.iter().all(|a| a.pos.length() < 60.0));
        // Up again
        held(&mut game, KeyCode::Space, 32.0);
        run(&mut game, ENTRY + 1.0);
        assert!(in_space(game.vehicles.list[0].pos) && game.zombies.hold);
    }

    #[test]
    fn the_planet_grows_until_the_air_begins() {
        let mut game = aboard_ship();
        let mut last = 0.0;
        for n in [0, 30, 60, 99] {
            assert!(game.jump_voyage("space", n));
            let size = game.voyage.space(game.vehicles.list[0].pos).expect("in space");
            assert!(size > last && size < 0.98);
            last = size;
        }
        game.jump_voyage("site", 0);
        assert!(game.voyage.space(game.vehicles.list[0].pos).is_none());
        let back = PI - (TOWARD.x.atan2(TOWARD.y) - (-TOWARD.x).atan2(-TOWARD.y)).abs();
        assert!(back.abs() < 1e-3);
    }

    #[test]
    fn walking_around_the_ship_never_leaves_it() {
        let mut game = aboard_ship();
        for (k, key) in [KeyCode::KeyW, KeyCode::KeyD, KeyCode::KeyS, KeyCode::KeyA].into_iter().cycle().take(12).enumerate() {
            held(&mut game, key, 1.5 + k as f32 * 0.3);
            let p = game.player.world_pos();
            assert!(p.y > ALTITUDE - 0.1 && p.y < ALTITUDE + 3.0, "fell to {p}");
        }
    }
}
