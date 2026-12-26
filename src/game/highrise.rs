//! The buildings of BIG CITY for the player and the squad: orders to a roof, the way in, lifts and
//! doors. Where everything is belongs to `world/bigcity/inside.rs`.

use glam::{Vec2, Vec3};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use winit::keyboard::KeyCode;

use super::world::bigcity::inside::{Passage, Way};
use super::{Drive, Game, DOUBLE_CLICK};

/// Followers this close to the player get in the same lift.
const RIDE_ALONG: f32 = 8.0;
/// Seconds between two of them coming out of it.
const LIFT_GAP: f32 = 0.7;

impl Game {
    /// Makes the inside of the building where the player is about to go in, and drops the last one.
    pub(super) fn visit_buildings(&mut self, dt: f32) {
        if self.world.city.is_none() {
            self.player_climb = None;
            return;
        }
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
    }

    fn passage(&self) -> Option<Passage> {
        let free = self.player.alive && !self.player.airborne && self.player.aboard.is_none() && !self.camera.is_command() && self.player_climb.is_none();
        self.world.city.as_ref().filter(|_| free)?.passage(self.player.world_pos())
    }

    /// `Enter` at a lift or at the door of a roof.
    pub(super) fn use_passage(&mut self) -> bool {
        if !self.input.is_key_just_pressed(KeyCode::Enter) {
            return false;
        }
        let Some(way) = self.passage() else { return false };
        self.go_through(&way);
        true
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
        self.player_climb.is_some().then(Drive::default)
    }

    pub(super) fn render_passage_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        let mut text = StackText::<64>::new();
        if let Some(way) = self.passage() {
            let _ = write!(text, "ENTER: {}", way.label);
        } else if self.player_climb.is_some() {
            let _ = write!(text, "ON THE STAIRS");
        } else {
            return;
        }
        renderer.submit_hud_rect(0.32, 0.105, 0.36, 0.040, [0.03, 0.05, 0.07, 0.55]);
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
            println!("[console] site {k} {:?} door=({:.1},{:.1}) entrance=({:.1},{:.1}) floors={} roof={roof:.1} away={d:.0}", s.mesh, s.door.x, s.door.y, s.entrance.x, s.entrance.y, s.levels());
        }
        match city.open_site() {
            Some((k, pieces, floors)) => println!("[console] open: site {k} pieces={pieces} floors={floors}"),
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
        // Straight in, at a walk
        let ahead = (door - entrance).normalize();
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
