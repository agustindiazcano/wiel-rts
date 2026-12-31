//! The player inside a dropship: walks around the cabin and the cockpit, also in flight, sits with the
//! marines, takes the controls and works the ramp. Positions are relative to the ship, which moves them.

use glam::{Quat, Vec2, Vec3};
use winit::keyboard::KeyCode;

use wiel_engine::font::draw_text_centered;
use wiel_engine::renderer::Renderer;

use super::models::dropship::{ramp_height, BULKHEAD, DOORWAY, FLOOR, PILOT, SILL};
use super::vehicles::PILOT_EYE;
use super::*;

/// Foot of the ramp: farther back one is on the ground.
const FOOT: f32 = -7.65;
const PACE: f32 = 3.4;
/// How far a seat can be taken from.
const REACH: f32 = 1.5;
/// Front of the seats of the cockpit.
const FRONT: f32 = 2.30;
const CANNON: Vec3 = Vec3::new(1.7, 2.4, 8.2);

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Place {
    Standing,
    /// On a bench, by number.
    Bench(u8),
    Copilot,
}

#[derive(Copy, Clone, Debug)]
pub struct Cabin {
    pub ship: usize,
    /// Left of the middle, and ahead, in meters.
    pub at: Vec2,
    pub place: Place,
    /// The view before getting in, to go back to it.
    outside_view: bool,
}

/// Half of the width that can be walked on at `z`.
fn half(z: f32) -> f32 {
    match z {
        z if z > BULKHEAD + 0.25 => 1.30,
        z if z > BULKHEAD - 0.30 => DOORWAY - 0.24,
        z if z > -4.20 => 0.88,
        _ => 1.40,
    }
}

/// A step from `from` to `to`, kept inside the ship. The way out is only open with the ramp down.
fn step(from: Vec2, to: Vec2, open: bool) -> Vec2 {
    let mut p = Vec2::new(to.x, to.y.clamp(if open { FOOT - 0.4 } else { SILL + 0.45 }, FRONT));
    if p.x.abs() > half(p.y) {
        if from.x.abs() > half(p.y) {
            // Against a corner: slides around it toward the middle.
            let ahead = (p.y - from.y).abs();
            p = Vec2::new(from.x - from.x.signum() * ahead * 0.8, from.y);
        }
        p.x = p.x.clamp(-half(p.y), half(p.y));
    }
    p
}

/// Height of the floor at `z`.
fn floor(z: f32) -> f32 {
    if z < SILL { ramp_height(z).min(FLOOR) } else { FLOOR }
}

impl Game {
    pub(super) fn fire_dropship(&mut self, dt: f32) {
        let seat = self.cabin.filter(|c| c.place == Place::Copilot).map(|c| c.ship);
        let Some(i) = self.vehicles.driving.or(seat) else { return };
        let ship = &mut self.vehicles.list[i];
        if !ship.has_ramp() { return; }
        ship.cannon_delay = (ship.cannon_delay - dt).max(0.0);
        if ship.cannon_delay > 0.0 || ship.hp <= 0.0 || !self.player.alive || self.camera.is_command()
            || self.gear.camera.is_some() || !self.input.left_down || self.voyage.crossing() { return; }
        // The fixed cannon starts beyond the nose, clear of the ship's own hull.
        let rot = ship.rotation();
        let muzzle = ship.pos + rot * CANNON;
        let dir = rot * Vec3::Z;
        ship.cannon_delay = 0.10;
        let gun = super::weapons::WeaponKind::M249;
        self.sound.gunshot(gun, muzzle);
        self.shot_noise(gun, muzzle);
        self.fire_bullet(muzzle, muzzle, dir, 750.0, 60.0, Some(gun), true);
    }

    /// Show the bore line even when the pilot looks away from the nose.
    pub(super) fn cannon_sight(&self, renderer: &mut Renderer) {
        if self.camera.is_command() || self.gear.camera.is_some() || !self.player.alive { return; }
        let seat = self.cabin.filter(|c| c.place == Place::Copilot).map(|c| c.ship);
        let Some(i) = self.vehicles.driving.or(seat) else { return };
        let ship = &self.vehicles.list[i];
        if !ship.has_ramp() || ship.hp <= 0.0 || self.voyage.crossing() { return; }
        let line = ship.pos + ship.rotation() * (CANNON + Vec3::Z * 180.0);
        let Some(p) = self.camera.world_to_screen01(line) else { return };
        if !(0.04..0.96).contains(&p.x) || !(0.12..0.87).contains(&p.y) { return; }
        let firing = ship.cannon_delay > 0.0;
        let color = if firing { [1.0, 0.66, 0.18, 1.0] } else { [0.45, 1.0, 0.85, 0.95] };
        for x in [p.x - 0.018, p.x + 0.016] {
            renderer.submit_hud_rect(x, p.y - 0.011, 0.002, 0.022, color);
        }
        draw_text_centered(renderer, if firing { "FIRING" } else { "CANNON" }, p.x, p.y + 0.024, 0.005, 0.013, color);
    }

    /// Ship that the player is in, on foot or at the controls.
    pub fn ship_inside(&self) -> Option<usize> {
        self.cabin.map(|c| c.ship).or(self.vehicles.driving.filter(|&v| self.vehicles.list[v].has_ramp()))
    }

    /// Puts the player on foot inside ship `v`, at `at`.
    pub fn enter_cabin(&mut self, v: usize, at: Vec2) {
        let outside_view = self.vehicles.driving.is_none() && !self.camera.is_fps() && !self.camera.is_command();
        self.cabin = Some(Cabin { ship: v, at, place: Place::Standing, outside_view });
        self.player.mount(false);
        self.player_order = None;
        if outside_view {
            self.camera.toggle_mode(self.player.eye_world_pos(), self.player.yaw);
        }
        // The rest of the squad stays instead of trying to follow through the hull.
        for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.boarding.is_none() && a.order_pos.is_none()) {
            a.order(a.pos, a.pos);
        }
        self.place_in_cabin();
    }

    fn leave_cabin(&mut self, to: Vec2) {
        let Some(c) = self.cabin.take() else { return };
        self.player.aboard = None;
        self.player.position = to;
        self.vehicles.taken = None;
        if c.outside_view && self.camera.is_fps() {
            self.camera.yaw = self.camera.fps_yaw + std::f32::consts::PI;
            self.camera.toggle_mode(self.player.eye_world_pos(), self.player.yaw);
        }
        for a in self.allies.allies.iter_mut().filter(|a| a.seat.is_none() && a.boarding.is_none()) {
            a.order_pos = None;
        }
    }

    /// Eyes and feet follow the ship.
    fn place_in_cabin(&mut self) {
        let Some(c) = self.cabin else { return };
        let car = &self.vehicles.list[c.ship];
        let local = match c.place {
            Place::Standing => Vec3::new(c.at.x, floor(c.at.y), c.at.y),
            Place::Bench(k) => car.seats()[k as usize] + Vec3::new(-0.10 * car.seats()[k as usize].x.signum(), 0.76 - 1.52, 0.0),
            Place::Copilot => PILOT_EYE * Vec3::new(-1.0, 1.0, 1.0) - Vec3::Y * 1.52,
        };
        let mut feet = car.pos + car.rotation() * local;
        if c.place == Place::Standing && c.at.y < SILL {
            feet.y = feet.y.max(terrain_height(feet.x, feet.z));
        }
        self.player.aboard = Some(feet);
        self.player.position = Vec2::new(feet.x, feet.z);
    }

    /// Bench seat at hand that nobody has.
    fn seat_at_hand(&self, c: &Cabin) -> Option<u8> {
        let car = &self.vehicles.list[c.ship];
        let taken = |k: usize| self.allies.allies.iter().any(|a| a.seat == Some((c.ship as u8, k as u8)));
        let gap = |k: usize| Vec2::new(car.seats()[k].x, car.seats()[k].z).distance(c.at);
        (0..car.seats().len()).filter(|&k| !taken(k) && gap(k) < REACH).min_by(|&a, &b| gap(a).total_cmp(&gap(b))).map(|k| k as u8)
    }

    /// The pilot's chair (`true`) or the copilot's, whichever is closer, for who stands in the cockpit.
    fn chair_at_hand(c: &Cabin) -> Option<bool> {
        (c.at.y > BULKHEAD + 0.25).then_some(c.at.x > -0.15 * PILOT.x)
    }

    /// Steps on and off the ramp, walks, sits and works the ramp. `turned` is what the ship turned in
    /// this frame. Returns whether the player is inside, on foot or seated.
    pub(super) fn update_cabin(&mut self, dt: f32, turned: f32) -> bool {
        if !self.player.alive || self.vehicles.list.is_empty() {
            self.cabin = None;
            (self.vehicles.inside, self.vehicles.stepping, self.vehicles.taken) = (None, None, None);
            return false;
        }
        let ours = !self.camera.is_command() && self.gear.camera.is_none();
        // Somebody walks up a ramp
        if self.cabin.is_none() && self.vehicles.driving.is_none() && self.player.aboard.is_none() && !self.player.airborne {
            let feet = self.player.world_pos();
            let found = self.vehicles.list.iter().enumerate().find_map(|(i, v)| {
                let l = Quat::from_rotation_y(-v.yaw) * (feet - v.pos);
                (v.has_ramp() && v.is_open() && v.docked(&self.world) && l.x.abs() < 1.5 && l.z > FOOT && l.z < -5.0 && l.y.abs() < 1.6).then_some((i, Vec2::new(l.x, l.z)))
            });
            if let Some((i, at)) = found {
                self.enter_cabin(i, at);
            }
        }
        if let Some(v) = self.ship_inside().filter(|_| ours) {
            if self.input.is_key_just_pressed(KeyCode::KeyR) && self.vehicles.list[v].docked(&self.world) {
                self.vehicles.list[v].ramp_down = !self.vehicles.list[v].ramp_down;
                self.sound.play(Sfx::Reload, self.vehicles.list[v].pos);
            }
        }
        let act = ours && self.input.is_key_just_pressed(KeyCode::KeyF);
        // Up from the controls. In the air the ship stays where it is.
        if let Some(v) = self.vehicles.driving.filter(|&v| act && self.vehicles.list[v].has_ramp()) {
            self.vehicles.driving = None;
            self.enter_cabin(v, Vec2::new(0.0, FRONT - 0.2));
        } else if let Some(mut c) = self.cabin {
            self.camera.fps_yaw += turned;
            self.player.yaw = self.camera.fps_yaw;
            let mut fly = false;
            if act {
                match c.place {
                    Place::Bench(k) => {
                        let z = self.vehicles.list[c.ship].seats()[k as usize].z;
                        (c.place, c.at) = (Place::Standing, Vec2::new(0.4 * c.at.x.signum(), z));
                    }
                    Place::Copilot => (c.place, c.at) = (Place::Standing, Vec2::new(-0.2, FRONT - 0.2)),
                    Place::Standing => match (Self::chair_at_hand(&c), self.seat_at_hand(&c)) {
                        (Some(true), _) => fly = true,
                        (Some(false), _) => c.place = Place::Copilot,
                        (None, Some(k)) => {
                            let seat = self.vehicles.list[c.ship].seats()[k as usize];
                            (c.place, c.at) = (Place::Bench(k), Vec2::new(seat.x, seat.z));
                            // Facing the other bench
                            self.camera.fps_yaw = self.vehicles.list[c.ship].yaw - seat.x.signum() * std::f32::consts::FRAC_PI_2;
                            self.camera.fps_pitch = 0.0;
                        }
                        _ => {}
                    },
                }
            }
            let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| {
                let down = |keys: [KeyCode; 2]| keys.iter().any(|&k| self.input.is_key_down(k)) as i32 as f32;
                down(plus) - down(minus)
            };
            let (ahead, left) = (axis([KeyCode::KeyW, KeyCode::ArrowUp], [KeyCode::KeyS, KeyCode::ArrowDown]), axis([KeyCode::KeyA, KeyCode::ArrowLeft], [KeyCode::KeyD, KeyCode::ArrowRight]));
            let mut walked = Vec2::ZERO;
            if ours && c.place == Place::Standing && (ahead != 0.0 || left != 0.0) {
                let facing = if self.camera.is_fps() { self.camera.fps_yaw } else { self.camera.yaw + std::f32::consts::PI };
                let run = if self.input.is_key_down(KeyCode::ShiftLeft) { 1.5 } else { 1.0 };
                walked = (Vec2::new(facing.sin(), facing.cos()) * ahead + Vec2::new(facing.cos(), -facing.sin()) * left).normalize() * PACE * run;
                let car = &self.vehicles.list[c.ship];
                let l = Quat::from_rotation_y(-car.yaw) * Vec3::new(walked.x, 0.0, walked.y) * dt;
                let open = car.is_open() && car.docked(&self.world) || c.at.y < SILL + 0.3;
                c.at = step(c.at, c.at + Vec2::new(l.x, l.z), open);
            }
            self.player.pace(dt, walked);
            self.cabin = Some(c);
            self.vehicles.taken = if let Place::Bench(k) = c.place { Some((c.ship as u8, k)) } else { None };
            if fly {
                self.take_controls(c.ship);
            } else if c.at.y < FOOT && c.place == Place::Standing {
                let car = &self.vehicles.list[c.ship];
                let out = car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(c.at.x, 0.0, c.at.y - 0.25);
                self.leave_cabin(self.world.resolve_circle(Vec2::new(out.x, out.z), self.player.radius));
            } else {
                self.place_in_cabin();
            }
        }
        let ship = self.ship_inside();
        self.vehicles.inside = ship.filter(|_| self.camera.is_fps());
        self.vehicles.stepping = self.cabin.filter(|c| c.at.y < SILL + 0.4).map(|c| c.ship);
        for (i, v) in self.vehicles.list.iter_mut().enumerate() {
            v.steady = Some(i) == self.vehicles.inside;
        }
        self.cabin.is_some()
    }

    /// From the cabin to the pilot's chair, with the view that the player had.
    pub fn take_controls(&mut self, v: usize) {
        self.cabin = None;
        self.vehicles.taken = None;
        self.drive_vehicle(v);
        self.camera.fps_pitch = -0.06;
        let helm = self.vehicles.list[v].helm();
        self.player.aboard = Some(helm);
        self.player.position = Vec2::new(helm.x, helm.z);
    }

    /// Whether the player's own body is out of sight: seated, only the cabin is seen.
    pub(super) fn sits_inside(&self) -> bool {
        self.cabin.is_some_and(|c| c.place != Place::Standing)
    }

    /// What the keys do inside the ship.
    pub(super) fn render_cabin_hud(&self, renderer: &mut Renderer) {
        let Some(c) = self.cabin.filter(|_| !self.camera.is_command()) else { return };
        let car = &self.vehicles.list[c.ship];
        let hint = match c.place {
            Place::Standing => match (Self::chair_at_hand(&c), self.seat_at_hand(&c)) {
                (Some(true), _) => "F: TAKE THE CONTROLS",
                (Some(false), _) => "F: SIT IN THE COPILOT SEAT",
                (None, Some(_)) => "F: SIT DOWN",
                _ => "",
            },
            Place::Copilot => "LMB: FIRE   F: STAND UP",
            _ => "F: STAND UP",
        };
        if !hint.is_empty() {
            crate::game::ui::plate(renderer, [0.34, 0.60, 0.32, 0.036], 0.9);
            draw_text_centered(renderer, hint, 0.5, 0.608, 0.0076, 0.019, [0.62, 0.92, 1.0, 0.95]);
        }
        let mut text = wiel_engine::font::StackText::<96>::new();
        let ramp = if car.ramp >= 1.0 { "OPEN" } else if car.ramp <= 0.0 { "CLOSED" } else { "MOVING" };
        let _ = std::fmt::Write::write_fmt(&mut text, format_args!("ABOARD {}/{}   RAMP {ramp}", self.vehicles.aboard(c.ship, &self.allies), car.seats().len()));
        crate::game::ui::plate(renderer, [0.30, 0.105, 0.40, 0.040], 0.9);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
        crate::game::ui::keys_over(renderer, &[("WASD", "WALK"), ("F", "SEATS AND CONTROLS"), ("R", "RAMP"), ("Z", "SQUAD ON / OFF")], 0.5, 0.928, 0.0140);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    fn landed() -> (Game, usize) {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Terraformation);
        game.pending_skip = true;
        game.step(DT, 1280.0, 720.0);
        game.zombies.hold = true;
        game.god_mode = true;
        game.allies.allies.truncate(10);
        let v = game.vehicles.list.iter().position(|v| v.has_ramp()).expect("dropship of the map");
        // The squad, in line behind it
        let car = game.vehicles.list[v];
        for (k, a) in game.allies.allies.iter_mut().enumerate() {
            let p = car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(k as f32 * 0.8 - 4.0, 0.0, -12.0);
            a.pos = Vec2::new(p.x, p.z);
        }
        (game, v)
    }

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.step(DT, 1280.0, 720.0);
        }
    }

    fn tap(game: &mut Game, key: KeyCode) {
        game.input.handle_key(key, true);
        game.step(DT, 1280.0, 720.0);
        game.input.handle_key(key, false);
    }

    /// Puts the player at the foot of the ramp and walks up looking at the cockpit.
    fn walk_in(game: &mut Game, v: usize) {
        let car = game.vehicles.list[v];
        let foot = car.pos + Quat::from_rotation_y(car.yaw) * Vec3::new(0.0, 0.0, -8.4);
        game.player.position = Vec2::new(foot.x, foot.z);
        game.player.yaw = car.yaw;
        game.camera.toggle_mode(game.player.eye_world_pos(), car.yaw);
        game.input.handle_key(KeyCode::KeyW, true);
        run(game, 4.5);
        game.input.handle_key(KeyCode::KeyW, false);
    }

    #[test]
    fn the_whole_cabin_can_be_walked_and_nothing_else() {
        let mut p = Vec2::new(0.6, FOOT);
        for _ in 0..400 {
            p = step(p, p + Vec2::new(0.0, 0.05), true);
        }
        assert!(p.y > FRONT - 0.01, "stuck at {p}");
        for k in 0..2000 {
            let to = p + Vec2::from_angle(k as f32 * 2.4) * 0.12;
            p = step(p, to, false);
            assert!(p.x.abs() <= half(p.y) + 1e-3 && p.y >= SILL && p.y <= FRONT, "{p}");
        }
    }

    #[test]
    fn copilot_can_fire_but_a_passenger_cannot() {
        let (mut game, v) = landed();
        game.enter_cabin(v, Vec2::new(-0.4, 2.2));
        game.input.left_down = true;
        game.fire_dropship(DT);
        assert_eq!(game.vehicles.list[v].cannon_delay, 0.0);
        game.cabin.as_mut().unwrap().place = Place::Copilot;
        game.fire_dropship(DT);
        assert!(game.vehicles.list[v].cannon_delay > 0.0);
        assert!(!game.effects.tracers.is_empty());
    }

    #[test]
    fn walks_up_the_ramp_sits_and_takes_the_controls() {
        let (mut game, v) = landed();
        walk_in(&mut game, v);
        let c = game.cabin.expect("inside the ship");
        assert!(c.ship == v && c.at.y > 2.0, "at {}", c.at);
        assert!((game.player.world_pos().y - game.vehicles.list[v].pos.y - FLOOR).abs() < 0.02);
        // Back to the benches
        game.cabin.as_mut().expect("inside").at = Vec2::new(0.5, -1.0);
        tap(&mut game, KeyCode::KeyF);
        assert!(matches!(game.cabin.map(|c| c.place), Some(Place::Bench(_))));
        // Marines do not take that seat
        game.vehicles.call(v, &mut game.allies);
        assert_eq!(game.allies.allies.iter().filter(|a| a.boarding.is_some()).count(), 9);
        tap(&mut game, KeyCode::KeyF);
        assert_eq!(game.cabin.map(|c| c.place), Some(Place::Standing));
        game.cabin.as_mut().expect("inside").at = Vec2::new(0.4, 2.2);
        tap(&mut game, KeyCode::KeyF);
        assert!(game.vehicles.driving == Some(v) && game.cabin.is_none());
        let eye = game.player.eye_world_pos();
        assert!(eye.distance(game.vehicles.list[v].eye()) < 0.01);
    }

    #[test]
    fn the_ramp_closes_before_the_take_off_and_opens_after_landing() {
        let (mut game, v) = landed();
        let ground = game.vehicles.list[v].pos.y;
        game.drive_vehicle(v);
        game.input.handle_key(KeyCode::Space, true);
        for _ in 0..240 {
            game.step(DT, 1280.0, 720.0);
            let car = &game.vehicles.list[v];
            assert!(car.pos.y - ground < 0.1 || car.ramp <= 0.0, "flies with the ramp at {}", car.ramp);
        }
        game.input.handle_key(KeyCode::Space, false);
        assert!(game.vehicles.list[v].pos.y > ground + 8.0);
        // On foot in the air: the ship waits, the ramp cannot be opened and nobody falls
        tap(&mut game, KeyCode::KeyF);
        assert!(game.cabin.is_some());
        tap(&mut game, KeyCode::KeyR);
        game.input.handle_key(KeyCode::KeyS, true);
        run(&mut game, 5.0);
        game.input.handle_key(KeyCode::KeyS, false);
        assert!(game.vehicles.list[v].ramp <= 0.0 && game.cabin.is_some_and(|c| c.at.y > SILL));
        assert!(game.player.world_pos().y > ground + 8.0);
        game.take_controls(v);
        game.input.handle_key(KeyCode::ShiftLeft, true);
        run(&mut game, 14.0);
        game.input.handle_key(KeyCode::ShiftLeft, false);
        let car = &game.vehicles.list[v];
        assert!(car.docked(&game.world) && car.is_open(), "at {} with the ramp at {}", car.pos, car.ramp);
    }

    #[test]
    fn ten_marines_walk_to_their_seats_and_back_out() {
        let (mut game, v) = landed();
        assert_eq!(game.allies.count(), 10);
        let car = game.vehicles.list[v];
        assert_eq!(game.vehicles.call(v, &mut game.allies), 10);
        run(&mut game, 22.0);
        assert_eq!(game.vehicles.aboard(v, &game.allies), 10);
        assert!(game.allies.allies.iter().all(|a| a.gait == 0.0 && a.ride == allies::Ride::Sitting));
        assert!(game.vehicles.unload(v, &mut game.allies, &game.world));
        run(&mut game, 16.0);
        assert_eq!(game.vehicles.aboard(v, &game.allies), 0);
        for a in &game.allies.allies {
            assert!(a.stand.is_none() && a.pos.distance(car.xz()) > 6.0, "{} is still on the ship", a.pos);
        }
    }
}
