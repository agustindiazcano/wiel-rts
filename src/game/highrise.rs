//! The buildings of BIG CITY for the player and the squad: orders to a roof, the way in, lifts and
//! doors. Where everything is belongs to `world/bigcity/inside.rs`.

use crate::game::ui;
use glam::{Vec2, Vec3};
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use winit::keyboard::KeyCode;

use super::sound::bank::Sfx;
use super::world::bigcity::inside::{Passage, Stop, Way};
use super::{Drive, Game, DOUBLE_CLICK};

/// Followers this close to the player get in the same lift.
const RIDE_ALONG: f32 = 8.0;
/// Seconds between two of them coming out of it.
const LIFT_GAP: f32 = 0.7;
/// Buttons per row of the panel of a lift.
const ROW: usize = 4;

/// The panel of a lift, and then the ride.
pub struct Elevator {
    site: usize,
    /// Stops: where it is and the one chosen.
    here: usize,
    pick: usize,
    /// Number being typed.
    typed: Option<u32>,
    /// Seconds left and in total once it goes.
    ride: Option<(f32, f32)>,
}

/// Name of a stop.
fn write_stop(text: &mut StackText<24>, stop: Stop) {
    use std::fmt::Write;
    let _ = match stop {
        Stop::Floor(0) => text.write_str("STREET"),
        Stop::Floor(n) => write!(text, "{n}"),
        Stop::Terrace => text.write_str("TERRACE"),
        Stop::Roof => text.write_str("ROOF"),
    };
}

impl Game {
    /// Makes the inside of the building where the player is about to go in, and drops the last one.
    pub(super) fn visit_buildings(&mut self, dt: f32) {
        if self.world.city.is_none() {
            self.player_climb = None;
            self.elevator = None;
            return;
        }
        self.ride(dt);
        if let Some((to, left)) = &mut self.player_climb {
            *left -= dt;
            if *left <= 0.0 {
                let to = *to;
                self.player_climb = None;
                self.player.stand_at(to);
            }
        }
        let feet = self.player.world_pos();
        let on_foot = self.player.aboard.is_none();
        if let Some(city) = self.world.city.as_mut().filter(|_| on_foot) {
            city.visit(feet);
        }
        self.open_ahead(dt);
        self.update_company(dt);
    }

    /// The leaves turn, and the squad opens the doors on its way.
    fn open_ahead(&mut self, dt: f32) {
        let feet = self.player.world_pos();
        let Some(city) = self.world.city.as_mut() else { return };
        city.tick(dt);
        for (i, a) in self.allies.allies.iter().enumerate().filter(|(_, a)| a.is_up() && a.seat.is_none() && a.climbing.is_none()) {
            if !city.shut_near(a.feet()) {
                continue;
            }
            let way = match a.order_pos {
                Some(p) => city.way(a.feet(), Vec3::new(p.x, 0.0, p.y), None),
                None => city.way(a.feet(), feet, Some(i)),
            };
            if let Some(Way::Toward(dir)) = way {
                if let Some(at) = city.push_door(a.feet(), dir) {
                    self.sound.play(Sfx::HitWood, at);
                }
            }
        }
    }

    fn passage(&self) -> Option<Passage> {
        self.world.city.as_ref().filter(|_| self.may_use())?.passage(self.player.world_pos())
    }

    /// Whether the player can use a door or a lift.
    fn may_use(&self) -> bool {
        self.player.alive && !self.player.airborne && self.player.aboard.is_none() && !self.camera.is_command() && self.player_climb.is_none() && self.elevator.is_none()
    }

    /// The door at hand, if the player looks at it more than at a lift: whether it is open.
    fn door_at_hand(&self) -> Option<bool> {
        let city = self.world.city.as_ref().filter(|_| self.may_use())?;
        let (feet, ahead) = (self.player.world_pos(), self.haul_ahead());
        let (far, open) = city.door(feet, ahead)?;
        self.passage().map_or(true, |w| far < w.worth(feet, ahead)).then_some(open)
    }

    /// `E` or `Enter` at a lift or at the door of a roof, and `E` at any other door.
    pub(super) fn use_passage(&mut self) -> bool {
        // With the sights up, or against a wall, E leans.
        let e = self.input.is_key_just_pressed(KeyCode::KeyE) && !(self.camera.is_fps() && self.player.leans(&self.input));
        if e && self.door_at_hand().is_some() {
            let (feet, ahead) = (self.player.world_pos(), self.haul_ahead());
            if let Some(at) = self.world.city.as_mut().and_then(|c| c.use_door(feet, ahead)) {
                self.sound.play(Sfx::HitWood, at);
            }
            return true;
        }
        if !e && !self.input.is_key_just_pressed(KeyCode::Enter) {
            return false;
        }
        let Some(way) = self.passage() else { return false };
        if way.lift {
            self.call_lift(way.site);
        } else {
            self.go_through(&way);
        }
        true
    }

    // ----------------------------------------------------------------- the lift

    /// Opens the panel to choose a floor.
    pub fn call_lift(&mut self, site: usize) {
        let Some(city) = &self.world.city else { return };
        let here = city.stop_at(site, self.player.world_pos());
        self.elevator = Some(Elevator { site, here, pick: here, typed: None, ride: None });
        self.sound.click();
    }

    pub(super) fn choosing_floor(&self) -> bool {
        self.elevator.as_ref().is_some_and(|e| e.ride.is_none())
    }

    /// Rectangle of the button of a stop, in parts of the screen: numbers in rows from the bottom up,
    /// and the terrace and the roof over them, as wide as the panel.
    fn button(&self, site: usize, i: usize) -> Option<[f32; 4]> {
        let city = self.world.city.as_ref()?;
        let (w, h, x0, bottom) = (0.066, 0.050, 0.368, 0.780);
        let count = city.stop_count(site);
        let floors = (0..count).filter(|&k| matches!(city.stop(site, k), Some((Stop::Floor(_), _)))).count();
        let top = bottom - floors.div_ceil(ROW) as f32 * (h + 0.008);
        Some(match city.stop(site, i)?.0 {
            Stop::Floor(n) => [x0 + (n as usize % ROW) as f32 * w, bottom - (n as usize / ROW + 1) as f32 * (h + 0.008), w - 0.006, h],
            // The roof comes last, over the terrace
            stop => {
                let rows = if stop == Stop::Roof { count - floors } else { 1 };
                [x0, top - rows as f32 * (h + 0.012), w * ROW as f32 - 0.006, h]
            }
        })
    }

    /// Keys and mouse on the panel. The game waits.
    pub(super) fn choose_floor(&mut self) {
        let Some(Elevator { site, here, mut pick, mut typed, .. }) = self.elevator else { return };
        let Some(city) = &self.world.city else { return };
        let count = city.stop_count(site);
        let hit = |k: KeyCode| self.input.is_key_just_pressed(k);
        let up = hit(KeyCode::KeyW) || hit(KeyCode::ArrowUp) || self.input.scroll_delta > 1e-4;
        let down = hit(KeyCode::KeyS) || hit(KeyCode::ArrowDown) || self.input.scroll_delta < -1e-4;
        let was = pick;
        if up {
            (pick, typed) = ((pick + 1).min(count - 1), None);
        }
        if down {
            (pick, typed) = (pick.saturating_sub(1), None);
        }
        if hit(KeyCode::KeyR) {
            // Straight to the roof
            let roof = (0..count).find(|&k| matches!(city.stop(site, k), Some((Stop::Roof, _))));
            (pick, typed) = (roof.unwrap_or(pick), None);
        }
        const DIGITS: [KeyCode; 10] = [KeyCode::Digit0, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
        let find = |n: u32| (0..count).find(|&k| city.stop(site, k).is_some_and(|s| s.0 == Stop::Floor(n)));
        for (d, _) in DIGITS.iter().enumerate().filter(|(_, k)| hit(**k)) {
            // Second figure of a number, or a new one
            let both = typed.filter(|&t| t > 0).map(|t| t * 10 + d as u32).filter(|&n| find(n).is_some());
            let n = both.unwrap_or(d as u32);
            if let Some(k) = find(n) {
                (pick, typed) = (k, Some(n));
            }
        }
        let mouse = self.input.mouse_pos / Vec2::new(self.screen_w, self.screen_h);
        let over = (0..count).find(|&k| self.button(site, k).is_some_and(|[x, y, w, h]| mouse.x >= x && mouse.x < x + w && mouse.y >= y && mouse.y < y + h));
        let click = over.filter(|_| self.input.left_just_pressed);
        pick = click.unwrap_or(pick);
        let go = click.is_some() || hit(KeyCode::KeyE) || hit(KeyCode::Enter);
        let rise = city.stop(site, pick).zip(city.stop(site, here)).map_or(0.0, |(a, b)| (a.1.to.y - b.1.to.y).abs());
        if go && pick == here {
            self.elevator = None;
        } else {
            let time = (1.3 + rise * 0.035).min(4.0);
            self.elevator = Some(Elevator { site, here, pick, typed, ride: go.then_some((time, time)) });
        }
        if go || pick != was {
            self.sound.click();
        }
    }

    /// Moves the lift, and lets everybody out where it stops.
    fn ride(&mut self, dt: f32) {
        let Some(e) = &mut self.elevator else { return };
        let Some((left, _)) = &mut e.ride else { return };
        *left -= dt;
        if *left > 0.0 && self.player.alive {
            return;
        }
        let (site, pick, alive) = (e.site, e.pick, self.player.alive);
        self.elevator = None;
        if let Some((_, way)) = self.world.city.as_ref().and_then(|c| c.stop(site, pick)).filter(|_| alive) {
            self.go_through(&way);
        }
    }

    fn render_lift(&self, renderer: &mut Renderer, e: &Elevator) {
        use std::fmt::Write;
        let Some(city) = &self.world.city else { return };
        let (pale, amber, green) = ([0.86, 0.88, 0.86, 1.0], [1.0, 0.66, 0.16, 1.0], [0.16, 0.86, 0.38, 1.0]);
        if let Some((left, total)) = e.ride {
            // The doors close, the numbers go by and they open again
            let dark = ((total - left) / 0.35).min(left / 0.35).clamp(0.0, 1.0);
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.015, 0.016, 0.018, dark * 0.97]);
            let t = 1.0 - left / total;
            let now = e.here as f32 + (e.pick as f32 - e.here as f32) * t * t * (3.0 - 2.0 * t);
            let mut text = StackText::<24>::new();
            if let Some((stop, _)) = city.stop(e.site, now.round() as usize) {
                write_stop(&mut text, stop);
            }
            draw_text_centered(renderer, text.as_str(), 0.5, 0.42, 0.030, 0.075, amber);
            draw_text_centered(renderer, if e.pick > e.here { "GOING UP" } else { "GOING DOWN" }, 0.5, 0.52, 0.0085, 0.021, [0.86, 0.88, 0.86, 0.8]);
            return;
        }
        let count = city.stop_count(e.site);
        let top = (0..count).filter_map(|k| self.button(e.site, k)).map(|b| b[1]).fold(1.0, f32::min);
        ui::veil(renderer);
        ui::panel(renderer, [0.350, top - 0.095, 0.300, 0.780 - top + 0.165]);
        draw_text_centered(renderer, "LIFT - CHOOSE A FLOOR", 0.5, top - 0.068, 0.0085, 0.022, amber);
        for k in 0..count {
            let (Some([x, y, w, h]), Some((stop, _))) = (self.button(e.site, k), city.stop(e.site, k)) else { continue };
            let roof = !matches!(stop, Stop::Floor(_));
            let chosen = k == e.pick;
            let back = match (chosen, roof) {
                (true, true) => green,
                (true, false) => amber,
                (false, true) => [0.05, 0.26, 0.13, 1.0],
                _ => [0.20, 0.22, 0.24, 1.0],
            };
            renderer.submit_hud_round([x, y, w, h], ui::R_SMALL, back, back);
            let ink = if chosen { [0.02, 0.02, 0.02, 1.0] } else if roof { green } else { pale };
            let mut text = StackText::<24>::new();
            write_stop(&mut text, stop);
            let size = if matches!(stop, Stop::Floor(n) if n > 0) { 0.011 } else if roof { 0.0125 } else { 0.0066 };
            draw_text_centered(renderer, text.as_str(), x + w * 0.5, y + (h - size * 2.4) * 0.5, size, size * 2.4, ink);
            if k == e.here {
                // Where the player is
                renderer.submit_hud_rect(x + 0.003, y + h - 0.007, w - 0.006, 0.004, [0.30, 0.75, 1.0, 1.0]);
            }
        }
        draw_text(renderer, "W/S OR NUMBER: FLOOR   R: ROOF", 0.366, 0.800, 0.0056, 0.0145, pale);
        let mut help = StackText::<64>::new();
        let _ = help.write_str("E: GO   ESC: LEAVE");
        draw_text(renderer, help.as_str(), 0.366, 0.822, 0.0056, 0.0145, pale);
    }

    fn go_through(&mut self, way: &Passage) {
        let from = self.player.world_pos();
        let Some(city) = &mut self.world.city else { return };
        city.pass(way);
        // Whoever is following and close gets in as well.
        let mut n = 0.0;
        for a in self.allies.allies.iter_mut().filter(|a| a.is_up() && a.seat.is_none() && a.climbing.is_none() && a.order_pos.is_none()) {
            if a.feet().distance(from) < RIDE_ALONG {
                n += 1.0;
                a.climbing = Some((way.to, 0.4 + n * LIFT_GAP));
            }
        }
        self.player.stand_at(way.to);
        self.player.velocity = Vec2::ZERO;
        self.camera.target = way.to + Vec3::Y * 0.9;
        self.camera.set_fps_eye(self.player.eye_world_pos());
        self.sound.click();
    }

    /// Roof under the cursor.
    pub(super) fn pick_roof(&self) -> Option<(usize, Vec3)> {
        self.world.city.as_ref()?.pick_deck(&self.cursor_ray(), 900.0)
    }

    /// Sends the selected soldiers, and the player's if `lead`, to the edge of a roof.
    pub(super) fn order_roof(&mut self, (site, at): (usize, Vec3), lead: bool) {
        let Some(city) = &self.world.city else { return };
        let n = self.allies.selected_count() as usize + lead as usize;
        self.posts.clear();
        city.spread(site, Vec2::new(at.x, at.z), n, &mut self.posts);
        let Some(&first) = self.posts.first() else { return };
        let g = Vec2::new(at.x, at.z);
        let again = self.last_order.0 < DOUBLE_CLICK && self.last_order.1.distance(g) < 3.0;
        self.last_order = (if again { f32::MAX } else { 0.0 }, g);
        self.allies.command_posts(&self.posts[lead as usize..]);
        if again {
            self.allies.command_run_selected();
        }
        if lead {
            (self.player_order, self.player_order_y, self.player_run) = (Some(Vec2::new(first.x, first.z)), first.y, again);
        }
        self.order_marker = first;
        self.order_marker_timer = 1.0;
    }

    /// Step of the player's soldier in the command view when the order leads through a building.
    /// `None`: it does not, or there is nothing to do here.
    pub(super) fn climb_to_order(&mut self) -> Option<Vec2> {
        let goal = self.player_order?;
        let from = self.player.world_pos();
        match self.world.city.as_ref()?.way(from, Vec3::new(goal.x, self.player_order_y, goal.y), None)? {
            Way::Stay => {
                self.player_order = None;
                Some(Vec2::ZERO)
            }
            Way::Toward(dir) => Some(dir),
            Way::Street(p) => Some(self.nav.steer(self.player.position, p)),
            Way::Climb(to, time) => {
                self.player_climb = Some((to, time));
                Some(Vec2::ZERO)
            }
        }
    }

    /// Nothing moves or fires while the player is on the way through a building.
    pub(super) fn held(&self) -> Option<Drive> {
        if self.suit.on && self.player.alive {
            return Some(self.suit.drive());
        }
        (self.player_climb.is_some() || self.elevator.is_some()).then(Drive::default)
    }

    pub(super) fn render_passage_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        if let Some(e) = &self.elevator {
            return self.render_lift(renderer, e);
        }
        let mut text = StackText::<64>::new();
        if let Some(open) = self.door_at_hand() {
            let _ = write!(text, "E: {} THE DOOR", if open { "CLOSE" } else { "OPEN" });
        } else if let Some(way) = self.passage() {
            let _ = write!(text, "E: {}", way.label);
        } else if self.player_climb.is_some() {
            let _ = write!(text, "ON THE STAIRS");
        } else {
            return;
        }
        ui::plate(renderer, [0.32, 0.105, 0.36, 0.040], 0.9);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.115, 0.0080, 0.020, [0.62, 0.92, 1.0, 0.95]);
    }

    // ----------------------------------------------------------------- sandbox

    /// Sandbox: the closest buildings, what is open and where the squad is.
    pub fn list_sites(&self, most: usize) {
        let Some(city) = &self.world.city else { return println!("[console] only on BIG CITY") };
        let p = self.player.position;
        let mut list: Vec<_> = (0..city.site_count()).map(|k| (city.site(k).door.distance(p), k)).collect();
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (d, k) in list.into_iter().take(most) {
            let s = city.site(k);
            let roof = s.deck.as_ref().map_or(-1.0, |d| d.y);
            println!("[console] site {k} {:?} {} door=({:.1},{:.1}) entrance=({:.1},{:.1}) floors={} roof={roof:.1} away={d:.0}", s.mesh, s.venue().map(|v| v.name()).or(s.trade()).unwrap_or("-"), s.door.x, s.door.y, s.entrance.x, s.entrance.y, s.levels());
        }
        match city.open_site() {
            Some((k, pieces, floors)) => println!("[console] open: site {k} pieces={pieces} floors={floors} people={}", self.company.count()),
            None => println!("[console] open: none"),
        }
        println!("[console] player {:?} at {:.1}", city.place_of(self.player.world_pos()), self.player.world_pos());
        for (i, a) in self.allies.allies.iter().enumerate() {
            println!("[console] ally {i} {:?} at {:.1} climbing={}", city.place_of(a.feet()), a.feet(), a.climbing.is_some());
        }
    }

    /// Sandbox: the selected soldiers go to the roof of a building.
    pub fn send_to_roof(&mut self, site: usize) -> bool {
        let Some(city) = self.world.city.as_ref().filter(|c| site < c.site_count()) else { return false };
        let s = city.site(site);
        let Some(y) = s.deck.as_ref().map(|d| d.y) else { return false };
        let at = s.door;
        self.order_roof((site, Vec3::new(at.x, y, at.y)), false);
        true
    }

    /// Sandbox: the public building with this name.
    pub fn named_site(&self, name: &str) -> Option<usize> {
        use super::ids::MeshId;
        use super::models::rooms::Quarters;
        let city = self.world.city.as_ref()?;
        let quarters = [("barracks", Quarters::Bunks), ("mess", Quarters::Mess), ("command", Quarters::Command), ("armory", Quarters::Armory)];
        if let Some((_, q)) = quarters.into_iter().find(|n| n.0 == name) {
            return (0..city.site_count()).find(|&k| city.site(k).quarters() == Some(q));
        }
        let mesh = [("police", MeshId::CityPolice), ("hospital", MeshId::CityHospital), ("mall", MeshId::CityMall)].into_iter().find(|n| n.0 == name)?.1;
        (0..city.site_count()).find(|&k| city.site(k).mesh == mesh)
    }

    /// Sandbox: the player appears on a floor of a building.
    pub fn enter_site(&mut self, site: usize, floor: usize) -> bool {
        let Some(way) = self.world.city.as_ref().and_then(|c| c.lift_to(site, floor)) else { return false };
        self.go_through(&way);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::{MapId, MeshId};
    use crate::game::world::bigcity::inside::Place;

    const DT: f32 = 0.05;

    fn big_city() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::BigCity);
        game.god_mode = true;
        game
    }

    fn press(game: &mut Game, key: KeyCode) {
        game.input.handle_key(key, true);
        game.step(DT, 1280.0, 720.0);
        game.input.handle_key(key, false);
        game.step(DT, 1280.0, 720.0);
    }

    #[test]
    fn the_lift_asks_for_a_floor_and_goes_there() {
        let mut game = big_city();
        game.allies.allies.clear();
        let site = closest(&game, MeshId::Masonry);
        assert!(game.enter_site(site, 0));
        step(&mut game, 0.2);
        let height = |game: &Game, k: usize| game.world.city.as_ref().unwrap().stop(site, k).unwrap().1.to.y;
        let lift = |game: &mut Game| {
            // Toward the shaft
            let way = game.passage().expect("a lift");
            assert!(way.lift);
            let to = way.mark - game.player.position;
            game.player.yaw = to.x.atan2(to.y);
            press(game, KeyCode::KeyE);
            assert!(game.choosing_floor());
        };
        lift(&mut game);
        // Nothing goes on until a floor is chosen, and Escape leaves
        press(&mut game, KeyCode::Escape);
        assert!(!game.choosing_floor() && !game.menu.open);
        lift(&mut game);
        press(&mut game, KeyCode::Digit6);
        press(&mut game, KeyCode::KeyE);
        assert!(!game.choosing_floor());
        step(&mut game, 5.0);
        assert!((game.player.world_pos().y - height(&game, 6)).abs() < 0.1, "at {}", game.player.world_pos());
        // And to the roof with one key
        let roof = game.world.city.as_ref().unwrap().stop_count(site) - 1;
        assert_eq!(game.world.city.as_ref().unwrap().stop(site, roof).unwrap().0, Stop::Roof);
        lift(&mut game);
        press(&mut game, KeyCode::KeyR);
        press(&mut game, KeyCode::Enter);
        step(&mut game, 5.0);
        assert_eq!(game.world.city.as_ref().unwrap().place_of(game.player.world_pos()), Place::Deck(site));
        // The lift is there to go down too
        press(&mut game, KeyCode::KeyE);
        assert!(game.choosing_floor());
        press(&mut game, KeyCode::Digit0);
        press(&mut game, KeyCode::KeyE);
        step(&mut game, 5.0);
        assert!((game.player.world_pos().y - height(&game, 0)).abs() < 0.1);
    }

    #[test]
    fn a_disco_is_full_until_somebody_shoots() {
        use crate::game::models::rooms::Venue;
        let mut game = big_city();
        let city = game.world.city.as_ref().unwrap();
        let count = |v: Venue| (0..city.site_count()).filter(|&k| city.site(k).venue() == Some(v)).count();
        println!("bars {}, discos {}, clubs {}", count(Venue::Bar), count(Venue::Disco), count(Venue::Club));
        assert!(Venue::ALL.iter().all(|&v| count(v) >= 3));
        let site = (0..city.site_count()).find(|&k| city.site(k).venue() == Some(Venue::Disco)).unwrap();
        game.enter_site(site, 0);
        step(&mut game, 1.0);
        assert!(game.company.count() >= 8 && game.company.dancing() > 0, "{} people", game.company.count());
        assert!(game.company.fear() < 0.01);
        let at = game.player.position;
        game.crowd.alarm(at, 40.0);
        step(&mut game, 1.0);
        assert!(game.company.fear() > 0.9);
        step(&mut game, 14.0);
        assert!(game.company.fear() < 0.1, "they go back to dancing");
        game.enter_site(site, 1);
        step(&mut game, 0.2);
        assert_eq!(game.company.dancing(), 0, "they stay on their floor");
    }

    fn step(game: &mut Game, seconds: f32) {
        (0..(seconds / DT) as usize).for_each(|_| game.step(DT, 1280.0, 720.0));
    }

    /// The closest building of a model to the player.
    fn closest(game: &Game, mesh: MeshId) -> usize {
        let city = game.world.city.as_ref().unwrap();
        let away = |k: &usize| city.site(*k).door.distance(game.player.position);
        (0..city.site_count()).filter(|&k| city.site(k).mesh == mesh).min_by(|a, b| away(a).total_cmp(&away(b))).unwrap()
    }

    fn places(game: &Game) -> Vec<Place> {
        let city = game.world.city.as_ref().unwrap();
        game.allies.allies.iter().map(|a| city.place_of(a.feet())).collect()
    }

    #[test]
    fn the_squad_takes_a_roof_holds_it_and_comes_down() {
        for mesh in [MeshId::Tenement, MeshId::SkylineSlab] {
            let mut game = big_city();
            let site = closest(&game, mesh);
            let start = game.world.city.as_ref().unwrap().site(site).entrance;
            game.player.position = start;
            game.allies.allies.iter_mut().for_each(|a| a.pos = game.world.resolve_circle(start + Vec2::from_angle(a.formation_angle) * 5.0, 0.42));
            game.allies.select_all();
            assert!(game.send_to_roof(site));
            let mut time = 0.0;
            while !places(&game).iter().all(|&p| p == Place::Deck(site)) {
                step(&mut game, 1.0);
                time += 1.0;
                assert!(time < 90.0, "{mesh:?}: {:?}", places(&game));
            }
            // They stay up there, apart from each other.
            step(&mut game, 12.0);
            assert!(places(&game).iter().all(|&p| p == Place::Deck(site)));
            assert!(game.world.city.as_ref().unwrap().open_site().map_or(true, |o| o.0 != site || o.1 > 0));
            for (i, a) in game.allies.allies.iter().enumerate() {
                assert!(a.order_pos.unwrap().distance(a.pos) < 0.8, "{mesh:?}: soldier {i} is not at its post");
                assert!(game.allies.allies[..i].iter().all(|b| b.pos.distance(a.pos) > 0.7));
            }
            // An order to the street brings them down.
            let goal = game.world.resolve_circle(start, 0.5);
            game.allies.command_move_selected(goal);
            step(&mut game, 45.0);
            // A place of the formation may be in the doorway, which is open with the player next to it.
            assert!(places(&game).iter().all(|&p| p != Place::Deck(site)), "{mesh:?}: {:?}", places(&game));
            assert!(game.allies.allies.iter().all(|a| a.lift.abs() < 0.3 && a.pos.distance(goal) < 14.0));
        }
    }

    #[test]
    fn soldiers_on_a_roof_shoot_down_and_nothing_bites_them() {
        let mut game = big_city();
        let site = closest(&game, MeshId::Tenement);
        let door = game.world.city.as_ref().unwrap().site(site).entrance;
        game.player.position = door;
        game.allies.select_all();
        game.send_to_roof(site);
        for a in &mut game.allies.allies {
            a.climbing = None;
        }
        let posts: Vec<Vec3> = game.posts.clone();
        game.allies.allies.iter_mut().zip(posts).for_each(|(a, p)| a.appear(p));
        // The player leaves them alone with the horde.
        game.player.position = game.world.resolve_circle(door + Vec2::splat(120.0), 0.42);
        game.zombies.debug_spawn(12, &game.world, door);
        // In the street in front, in view of the roof
        let ahead = crate::game::world::bigcity::to_street(door);
        let world = &game.world;
        game.zombies.gather(|i| world.resolve_circle(ahead + Vec2::from_angle(i as f32) * (2.0 + i as f32 * 0.5), 0.6));
        let before = game.zombies.alive_count();
        let health: f32 = game.allies.allies.iter().map(|a| a.hp).sum();
        step(&mut game, 20.0);
        assert!(game.zombies.alive_count() < before, "nobody was hit from the roof");
        assert!(game.allies.allies.iter().map(|a| a.hp).sum::<f32>() >= health - 0.01, "bitten on a roof");
        assert!(places(&game).iter().all(|&p| p == Place::Deck(site)));
    }

    #[test]
    fn the_squad_follows_the_player_up_to_the_highway_and_down() {
        use crate::game::models::viaduct::{Line, FOOT};
        let mut game = big_city();
        let count = |game: &Game, place: Place| places(game).iter().filter(|&&p| p == place).count();
        game.traffic.on = false;
        let at = |u: f32| Line::Beach.world(10.7, u);
        let foot = at(FOOT + 4.0);
        game.player.stand_at(Vec3::new(foot.x, 0.0, foot.y));
        for (i, a) in game.allies.allies.iter_mut().enumerate() {
            a.pos = at(FOOT + 7.0 + i as f32);
        }
        step(&mut game, 0.5);
        // On foot, a step at a time
        let mut u = FOOT + 4.0;
        while u > 70.0 {
            u -= 3.4 * DT;
            let feet = game.player.world_pos();
            let p = game.world.settle(at(u), 0.42, feet.y);
            let y = game.world.tread(p, feet.y, DT);
            assert!((y - feet.y).abs() < 0.12, "a step at {u}");
            game.player.stand_at(Vec3::new(p.x, y, p.y));
            game.step(DT, 1280.0, 720.0);
        }
        assert!(game.player.world_pos().y > 6.0);
        step(&mut game, 14.0);
        let all = game.allies.allies.len();
        assert_eq!(count(&game, Place::Highway), all, "{:?}", game.allies.allies.iter().map(|a| a.feet()).collect::<Vec<_>>());
        // And back to the street when the player is there
        let away = at(FOOT + 12.0);
        game.player.stand_at(Vec3::new(away.x, 0.0, away.y));
        step(&mut game, 30.0);
        assert_eq!(count(&game, Place::Street), all, "{:?}", game.allies.allies.iter().map(|a| a.feet()).collect::<Vec<_>>());
    }

    #[test]
    fn the_squad_follows_the_player_in_up_the_lift_and_out_again() {
        let mut game = big_city();
        let site = closest(&game, MeshId::Masonry);
        let (entrance, door) = {
            let s = game.world.city.as_ref().unwrap().site(site);
            (s.entrance, s.door)
        };
        game.player.position = entrance;
        for (i, a) in game.allies.allies.iter_mut().enumerate() {
            a.pos = game.world.resolve_circle(entrance + (entrance - door).normalize() * (1.5 + i as f32 * 0.9), 0.42);
        }
        step(&mut game, 0.5);
        // The door is closed: `E` opens it
        let ahead = (door - entrance).normalize();
        game.player.position = door - ahead * 1.2;
        game.player.yaw = ahead.x.atan2(ahead.y);
        press(&mut game, KeyCode::KeyE);
        assert_eq!(game.world.city.as_ref().unwrap().door(game.player.world_pos(), ahead).map(|d| d.1), Some(true));
        // Straight in, at a walk
        for _ in 0..200 {
            let feet = game.player.world_pos();
            let p = game.world.settle(game.player.position + ahead * 0.15, 0.46, feet.y);
            let y = game.world.tread(p, feet.y, DT);
            game.player.stand_at(Vec3::new(p.x, y, p.y));
            step(&mut game, DT * 1.5);
            if (p - door).dot(ahead) > 6.0 {
                break;
            }
        }
        assert_eq!(game.world.city.as_ref().unwrap().place_of(game.player.world_pos()), Place::Room);
        step(&mut game, 20.0);
        let within = |game: &Game| places(game).iter().filter(|&&p| p == Place::Room).count();
        assert!(within(&game) >= 3, "only {} went in: {:?}", within(&game), places(&game));
        // Everybody ends on the floor where the lift takes the player.
        assert!(game.enter_site(site, 5));
        step(&mut game, 40.0);
        let top = game.player.world_pos().y;
        let near = game.allies.allies.iter().filter(|a| (a.feet().y - top).abs() < 1.0).count();
        assert!(near == game.allies.allies.len(), "{near} on the floor of the player: {:?}", game.allies.allies.iter().map(|a| a.feet()).collect::<Vec<_>>());
        // The player goes far away: the inside is gone and nobody stays in it.
        game.player.stand_at(Vec3::new(entrance.x, 0.2, entrance.y));
        game.player.position = game.world.resolve_circle(entrance + Vec2::new(70.0, 0.0), 0.42);
        step(&mut game, 40.0);
        assert!(places(&game).iter().all(|&p| p == Place::Street), "{:?}", places(&game));
    }
}
