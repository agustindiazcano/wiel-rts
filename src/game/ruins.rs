//! Joins the walls that break (`world/town/breach.rs`) with the game: who does it, whom it hurts, the dust, the noise
//! and the rubble that flies (`debris.rs`).

use glam::{Vec2, Vec3};
use wiel_engine::math::Aabb;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::GraphicsMode;

use super::debris::Debris;
use super::models::town::panels::Stuff;
use super::sound::bank::Sfx;
use super::vehicles::VehicleKind;
use super::world::town::breach::{Broken, News};
use super::Game;

/// Damage of a bullet that reaches a wall already damaged.
const BULLET: f32 = 0.04;
/// Damage of a falling part to whoever is under it, for each kilo and meter per second, and the most that it does.
const CRUSH: f32 = 0.09;
const CRUSH_MAX: f32 = 420.0;
/// Meters that somebody falls without getting hurt, and damage for each one after them.
const SAFE_FALL: f32 = 1.2;
const PER_METER: f32 = 14.0;
/// Speed that a vehicle loses against a wall in one frame, from which the wall feels it.
const BUMP: f32 = 0.03;

#[derive(Default)]
pub struct Ruins {
    /// Explosions of this frame: walls break after they have sheltered whoever is behind.
    blasts: Vec<(Vec3, f32, f32)>,
    pub debris: Debris,
    /// Boxes that went away in the last frame, for whatever rests on them.
    pub lost: Vec<Aabb>,
    notes: Vec<Broken>,
    /// Speed of each vehicle in the last frame.
    speeds: Vec<f32>,
    /// Creak positions drained from `Town` this frame.
    creaks: Vec<Vec3>,
    /// Seconds until the next noise of something that lands.
    hush: f32,
    /// Accumulator for staggered building fire VFX (5 Hz).
    fire_fx: f32,
    clock: f32,
}

impl Ruins {
    pub fn reset(&mut self) {
        self.blasts.clear();
        self.lost.clear();
        self.notes.clear();
        self.speeds.clear();
        self.creaks.clear();
        self.fire_fx = 0.0;
        self.debris.clear();
    }

    pub fn blast(&mut self, at: Vec3, reach: f32, power: f32) {
        if self.blasts.len() < 32 {
            self.blasts.push((at, reach, power));
        }
    }

    pub fn render(&self, renderer: &mut Renderer, world: &super::world::World, time: f32) {
        self.debris.render(renderer);
        let Some(town) = &world.town else { return };
        let fires = town.fires();
        if fires.is_empty() {
            return;
        }
        // Push up to 4 nearest active building fire lights within the engine light budget.
        let eye = renderer.camera_pos();
        let mut best: [(f32, Vec3); 4] = [(f32::MAX, Vec3::ZERO); 4];
        for f in fires {
            let d2 = f.at.distance_squared(eye);
            if d2 > 80.0 * 80.0 {
                continue;
            }
            if d2 < best[3].0 {
                best[3] = (d2, f.at);
                let mut k = 3;
                while k > 0 && best[k].0 < best[k - 1].0 {
                    best.swap(k, k - 1);
                    k -= 1;
                }
            }
        }
        for (d2, at) in best {
            if d2 < f32::MAX {
                let flicker = 2.8 + 0.55 * (time * 10.5 + at.x * 1.7 + at.z).sin();
                renderer.push_point_light(at + Vec3::Y * 0.6, 12.0, [1.0, 0.45, 0.12], flicker);
            }
        }
    }
}

/// How hard something heavy hits a wall, for each meter per second. The others stop at it.
fn weight(kind: VehicleKind) -> f32 {
    use VehicleKind::*;
    match kind {
        Tank | MediumTank => 70.0,
        Dozer | Earthmover => 90.0,
        Apc => 42.0,
        Truck | Bus | SchoolBus => 24.0,
        _ => 0.0,
    }
}

impl Game {
    /// `building info|restore` of the console.
    pub fn tell_buildings(&self) {
        let Some(town) = &self.world.town else { return println!("[console] this map has no buildings that break") };
        let mut whole = 0;
        for (i, b) in town.buildings.iter().enumerate() {
            let r = town.report(i);
            if r.open == 0 && r.gone == 0 && r.fires == 0 {
                whole += 1;
                continue;
            }
            println!("[console] building {i} {:?} at {:.0} {:.0}: panels={} gone={} falling={} fires={} open_floors={:05b} rubble={:.2}", b.kind, b.at.x, b.at.y, r.panels, r.gone, r.falling, r.fires, r.open, r.heap);
        }
        println!("[console] buildings whole={whole} fires={}/{} pieces moving={} resting={}", town.fire_count(), super::world::town::fire::MAX_FIRES, self.ruins.debris.moving(), self.ruins.debris.resting());
    }

    /// `building burn [INDEX]`: ignites a wooden panel on the given building or the nearest flammable one.
    pub fn burn_building(&mut self, index: Option<usize>) {
        let Some(town) = &mut self.world.town else { return println!("[console] this map has no buildings that break") };
        let pick = index.or_else(|| {
            let p = self.player.position;
            (0..town.buildings.len())
                .filter(|&i| super::models::town::panels::panels(town.buildings[i].kind).list.iter().any(|q| q.stuff.flammable()))
                .min_by(|&a, &b| town.buildings[a].at.distance_squared(p).total_cmp(&town.buildings[b].at.distance_squared(p)))
        });
        match pick {
            Some(i) if town.ignite_building(i) => println!("[console] building {i} ignited (fires={}/{})", town.fire_count(), super::world::town::fire::MAX_FIRES),
            Some(i) => println!("[console] building {i} has nothing flammable left or fire cap reached"),
            None => println!("[console] no flammable building found"),
        }
    }

    /// Every building as it was built.
    pub fn restore_buildings(&mut self) {
        self.ruins.reset();
        if let Some(town) = &mut self.world.town {
            town.restore();
            self.world_changed = true;
            self.nav.rebuild(&self.world);
        }
    }

    /// A blast that only the walls feel.
    pub fn break_wall(&mut self, at: Vec3, power: f32) {
        self.ordnance.burst(at, 0.8);
        self.sound.play(Sfx::Boom, at);
        self.ruins.blast(at, 4.6, power);
    }

    /// A bullet ends in a wall at `at`.
    pub(super) fn chip(&mut self, at: Vec3, damage: f32) {
        if let Some(town) = &mut self.world.town {
            town.nick(at, damage * BULLET);
        }
    }

    pub(super) fn update_ruins(&mut self) {
        let dt = (self.elapsed - self.ruins.clock).clamp(0.0, 0.1);
        self.ruins.clock = self.elapsed;
        if self.world.town.is_none() {
            self.ruins.blasts.clear();
            return;
        }
        self.ram_walls();
        self.weigh_floors(dt);
        self.ruins.hush -= dt;
        self.ruins.lost.clear();
        let wind = self.world.made.as_ref().map_or(Vec3::new(1.6, 0.0, 0.4), |m| m.plan.wind());
        let rain = self.world.made.as_ref().map_or(
            if self.world.map_id == super::ids::MapId::Blackstorm { 1.0 } else { 0.0 },
            |m| m.plan.dial(super::custom::dials::Dial::Rain),
        );
        let town = self.world.town.as_mut().expect("checked");
        for (at, reach, power) in self.ruins.blasts.drain(..) {
            town.blast(at, reach, power);
        }
        // Ground fire/water pools interact with nearby building panels.
        for q in &self.hazards.pools {
            if q.stuff == super::hazards::Stuff::Fire {
                town.heat_fire(q.at, q.reach() + 1.2, 0.35 * dt);
            } else if q.stuff == super::hazards::Stuff::Water {
                town.quench_fire(q.at, q.reach() + 1.0, 2.0 * dt);
            }
        }
        town.update_fires(dt, wind, rain);
        town.take_creaks(&mut self.ruins.creaks);
        if !self.ruins.creaks.is_empty() {
            if self.ruins.hush <= 0.0 {
                self.ruins.hush = 0.28;
                self.sound.play(Sfx::HitWood, self.ruins.creaks[0]);
            }
            self.ruins.creaks.clear();
        }
        // Staggered 5 Hz flame & smoke emitters for nearby active building fires.
        if !town.fires().is_empty() {
            self.ruins.fire_fx += dt;
            if self.ruins.fire_fx >= 0.20 {
                self.ruins.fire_fx = 0.0;
                let eye = self.camera.eye_position();
                for f in town.fires() {
                    if f.at.distance_squared(eye) > 120.0 * 120.0 {
                        continue;
                    }
                    self.ordnance.lick(f.at + Vec3::Y * 0.25, 0.95);
                    if f.fuel < 0.75 {
                        self.ordnance.smoke(f.at + Vec3::Y * 0.7, Vec3::new(wind.x * 0.35, 1.8, wind.z * 0.35), 0.75, 2.2, 0.16);
                    }
                }
            }
        } else {
            self.ruins.fire_fx = 0.0;
        }
        if town.has_news() {
            town.update_ruins(dt);
            let News { notes, lost, stale, changed } = town.news();
            self.ruins.notes.append(notes);
            self.ruins.lost.append(lost);
            for b in &self.ruins.lost {
                self.limp.disturb(b.min, b.max);
            }
            self.world_changed |= changed;
            if let Some((lo, hi)) = stale {
                self.nav.touch(&self.world, lo, hi);
                self.world.changes.note(lo, hi);
            }
            self.drop_people();
            self.tell_breaks();
            self.forget_rubble();
        }
        self.let_down(dt);
        self.ruins.debris.update(dt, &self.world);
    }

    /// The wounded on the ground do not follow it by themselves: they fall with it and end up on the heap.
    fn let_down(&mut self, dt: f32) {
        if !self.world.town.as_ref().is_some_and(|t| t.is_damaged()) {
            return;
        }
        for a in self.allies.allies.iter_mut().filter(|a| !a.is_up() && a.seat.is_none() && a.carried.is_none()) {
            a.lift = self.world.tread(a.pos, a.feet().y, dt) - super::models::terrain_height(a.pos.x, a.pos.y);
        }
    }

    /// Whoever stood on something that is gone falls, and is hurt by the height.
    fn drop_people(&mut self) {
        if self.ruins.lost.is_empty() {
            return;
        }
        let Some(town) = &self.world.town else { return };
        let lost = &self.ruins.lost;
        let hurt = |feet: Vec3| {
            let on = |c: &Aabb| (c.max.y - feet.y).abs() < 0.35 && feet.x >= c.min.x - 0.1 && feet.x <= c.max.x + 0.1 && feet.z >= c.min.z - 0.1 && feet.z <= c.max.z + 0.1;
            if feet.y - super::models::terrain_height(feet.x, feet.z) < SAFE_FALL || !lost.iter().any(on) {
                return 0.0;
            }
            (feet.y - town.floor(Vec2::new(feet.x, feet.z), feet.y) - SAFE_FALL).max(0.0) * PER_METER
        };
        for i in 0..self.zombies.count_all() {
            if self.zombies.is_alive(i) {
                let d = hurt(self.zombies.feet(i));
                if d > 0.0 {
                    self.zombies.hurt(i, d);
                }
            }
        }
        for i in 0..self.allies.allies.len() {
            let a = &self.allies.allies[i];
            if a.is_up() && a.seat.is_none() {
                let d = hurt(a.feet());
                if d > 0.0 {
                    self.allies.hurt(i, d);
                }
            }
        }
        if self.player.alive && self.player.aboard.is_none() && !self.god_mode {
            let d = hurt(self.player.world_pos());
            if d > 0.0 {
                self.wound_player(d, 0.5);
            }
        }
    }

    /// Dust, noise and pieces of what broke or came down, and whoever was under it.
    fn tell_breaks(&mut self) {
        let mut notes = std::mem::take(&mut self.ruins.notes);
        self.ruins.debris.set_mode(self.menu.graphics.mode() == GraphicsMode::Toaster);
        let share = self.ruins.debris.share();
        // A whole building at once: fewer of each, and all of it in the same cloud
        let many = notes.len() > 14;
        let mut puffs = 0;
        for (n, b) in notes.iter().enumerate() {
            let shade = if b.stuff == Stuff::Wood { 0.34 } else { 0.50 };
            let size = b.half.max_element().clamp(0.5, 1.6);
            if puffs < 22 && (!many || n % 2 == 0) && b.mass > 12.0 {
                puffs += 1;
                let up = if b.landed { 0.5 } else { 0.9 };
                let out = if b.landed { Vec3::new((n as f32 * 2.4).cos(), 0.0, (n as f32 * 2.4).sin()) * 1.5 } else { b.push * 0.28 };
                self.ordnance.smoke(b.at + Vec3::Y * 0.3, out + Vec3::Y * up, size * 0.95, if b.landed { 2.4 } else { 1.9 }, shade);
                if !b.landed {
                    self.ordnance.smoke(b.at - b.push * 0.12, b.push * 0.10 + Vec3::Y * 0.5, size * 0.75, 2.2, shade * 0.9);
                }
            }
            let pieces = if b.landed { (b.mass > 60.0) as usize * 2 } else if b.stuff == Stuff::Soft { 2 } else if many { share / 2 } else { share };
            let push = if b.landed { Vec3::Y * 1.2 } else { b.push };
            self.ruins.debris.throw(&self.world, b.at, b.half, b.stuff, b.mat, b.col, push, pieces);
            if b.landed {
                self.fall_on(b);
            }
        }
        let loudest = notes.iter().max_by(|a, b| a.mass.total_cmp(&b.mass));
        if let Some(b) = loudest.filter(|_| self.ruins.hush <= 0.0) {
            self.ruins.hush = 0.14;
            let sound = if b.landed && b.mass > 150.0 { Sfx::Boom } else if b.stuff == Stuff::Wood { Sfx::HitWood } else { Sfx::HitWall };
            self.sound.play(sound, b.at);
            if b.landed && b.mass > 150.0 {
                let near = 1.0 - (b.at.distance(self.player.world_pos()) / 28.0).min(1.0);
                self.camera.add_shake(0.35 * near, 0.25);
            }
        }
        notes.clear();
        self.ruins.notes = notes;
    }

    fn fall_on(&mut self, b: &Broken) {
        let damage = (b.mass * -b.push.y * CRUSH).min(CRUSH_MAX);
        if damage < 5.0 {
            return;
        }
        let under = |p: Vec3| (p.x - b.at.x).abs() < b.half.x + 0.25 && (p.z - b.at.z).abs() < b.half.z + 0.25 && p.y > b.at.y - 0.9 && p.y < b.at.y + 2.0;
        for i in 0..self.zombies.count_all() {
            if self.zombies.is_alive(i) && under(self.zombies.feet(i)) {
                self.zombies.hurt(i, damage);
            }
        }
        for i in 0..self.allies.allies.len() {
            let a = &self.allies.allies[i];
            if a.is_up() && a.seat.is_none() && under(a.feet()) {
                self.allies.hurt(i, damage * 0.6);
            }
        }
        if self.player.alive && self.player.aboard.is_none() && !self.god_mode && under(self.player.world_pos()) {
            self.wound_player(damage * 0.6, 0.6);
        }
    }

    /// Loose pieces whose floor is gone, or that the heaps have covered.
    fn forget_rubble(&mut self) {
        let (Some(town), lost) = (&self.world.town, &self.ruins.lost) else { return };
        if lost.is_empty() {
            return;
        }
        let on = |p: Vec3| lost.iter().any(|c| p.cmpge(c.min - 0.3).all() && p.cmple(c.max + 0.4).all());
        self.ruins.debris.forget(|p| on(p) || p.y + 0.1 < town.heap(Vec2::new(p.x, p.z)));
    }

    /// Heavy loads (vehicles, Breacher Exosuit, heavy creatures) on upper wooden floors bow and break them.
    fn weigh_floors(&mut self, dt: f32) {
        let Some(town) = &mut self.world.town else { return };
        for v in &self.vehicles.list {
            if v.kind.rolls() && v.sunk == 0.0 && v.pos.y > 1.5 {
                town.weigh_floor(v.pos, v.kilos(), dt);
            }
        }
        if self.player.alive && self.player.aboard.is_none() && self.suit.on {
            let feet = self.player.world_pos();
            if feet.y > 1.5 {
                town.weigh_floor(feet, 900.0, dt);
            }
        }
        self.zombies.loads(|p, _, kilos| {
            if kilos >= 400.0 {
                // Only check elevated creatures on upper storeys.
                let feet_y = town.floor(p, 20.0);
                if feet_y > 1.5 {
                    town.weigh_floor(Vec3::new(p.x, feet_y, p.y), kilos, dt);
                }
            }
        });
    }

    /// Tanks, bulldozers and trucks go through the walls that they do not stop at.
    fn ram_walls(&mut self) {
        self.ruins.speeds.resize(self.vehicles.list.len(), 0.0);
        for i in 0..self.vehicles.list.len() {
            let v = &self.vehicles.list[i];
            let (now, before) = (v.speed(), self.ruins.speeds[i]);
            self.ruins.speeds[i] = now;
            let weight = weight(v.kind);
            if weight == 0.0 || before - now < BUMP {
                continue;
            }
            let (half, back, front) = v.spec().body;
            let ahead = Vec2::new(v.yaw.sin(), v.yaw.cos());
            // The wall may be behind, if it was going backward
            for (dir, reach) in [(ahead, front), (-ahead, back.abs())] {
                let nose = v.pos + Vec3::new(dir.x, 0.0, dir.y) * reach;
                if let Some(town) = &mut self.world.town {
                    town.ram(nose, dir, half, before, weight);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alloc_meter::{tally, Phase};
    use crate::game::allies::Role;
    use crate::game::ids::MapId;
    use crate::game::models::town::{Kind, STOREY};

    const DT: f32 = 1.0 / 60.0;

    fn village() -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Town);
        game.zombies.hold = true;
        game.zombies.to_spawn = 0;
        game.allies.reset();
        game.god_mode = true;
        game
    }

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.update(DT, 1280.0, 720.0);
        }
    }

    fn house(game: &Game) -> (usize, Vec2) {
        let list = &game.world.town.as_ref().unwrap().buildings;
        let i = list.iter().position(|b| b.kind == Kind::HouseA && b.turn == 0).unwrap();
        (i, list[i].at)
    }

    /// Charges in the corners and in the middle of the ground floor.
    fn tear_down(game: &mut Game, at: Vec2) {
        for (x, z) in [(-5.5, -5.0), (5.5, -5.0), (-5.5, 5.0), (5.5, 5.0), (0.0, 0.0), (0.0, 5.5), (0.0, -5.5), (5.5, 0.0), (-5.5, 0.0)] {
            game.ruins.blast(Vec3::new(at.x + x, 1.2, at.y + z), 5.0, 1500.0);
        }
    }

    #[test]
    fn whoever_is_up_there_comes_down_and_gets_hurt() {
        let mut game = village();
        let (i, at) = house(&game);
        let up = Vec3::new(at.x + 3.0, 2.0 * STOREY, at.y + 3.0);
        for _ in 0..2 {
            game.allies.spawn_near(Role::Rifleman, at, &game.world);
        }
        let n = game.allies.allies.len();
        for (k, a) in game.allies.allies.iter_mut().enumerate() {
            a.pos = Vec2::new(up.x - k as f32 * 1.5, up.z);
            a.lift = 2.0 * STOREY;
            a.order(a.pos, a.pos);
        }
        game.player.stand_at(up + Vec3::new(1.0, 0.0, 1.0));
        run(&mut game, 0.2);
        assert!((game.player.world_pos().y - up.y).abs() < 0.1 && game.allies.allies.iter().all(|a| (a.lift - up.y).abs() < 0.1));
        let before: Vec<f32> = game.allies.allies.iter().map(|a| a.hp).collect();
        tear_down(&mut game, at);
        run(&mut game, 7.0);
        let town = game.world.town.as_ref().unwrap();
        let r = town.report(i);
        assert!(r.gone == r.panels && r.falling == 0 && r.heap > 0.6, "{r:?}");
        let feet = game.player.world_pos();
        assert!(feet.y < 1.7 && (feet.y - town.heap(Vec2::new(feet.x, feet.z))).abs() < 0.1, "the player is at {feet}");
        for k in 0..n {
            let a = &game.allies.allies[k];
            assert!(a.hp < before[k] && a.feet().y < 1.7, "soldier {k}: {} of {} at {}", a.hp, before[k], a.feet());
        }
        // And everything comes back
        game.restart();
        assert!(!game.world.town.as_ref().unwrap().is_damaged() && game.ruins.debris.resting() == 0);
    }

    #[test]
    fn a_falling_house_crushes_who_is_inside() {
        let mut game = village();
        let (_, at) = house(&game);
        game.player.stand_at(Vec3::new(at.x, 0.0, at.y + 30.0));
        // They stand in a row 6 m ahead of the place that is given
        game.zombies.lineup(at + Vec2::new(0.5, -4.0));
        run(&mut game, 0.1);
        let there = (0..game.zombies.count_all()).filter(|&i| game.zombies.is_alive(i)).count();
        tear_down(&mut game, at);
        run(&mut game, 5.0);
        let left = (0..game.zombies.count_all()).filter(|&i| game.zombies.is_alive(i)).count();
        assert!(there >= 4 && left < there, "{left} of {there}");
    }

    #[test]
    fn a_tank_drives_through_a_house_and_a_car_does_not() {
        for (kind, through) in [(VehicleKind::Tank, true), (VehicleKind::Hatchback, false)] {
            let mut game = village();
            let (i, at) = house(&game);
            game.vehicles.list.clear();
            game.vehicles.park(kind, Vec2::new(at.x + 2.8, at.y + 14.0), std::f32::consts::PI);
            game.player.stand_at(Vec3::new(at.x + 2.8, 0.0, at.y + 18.0));
            game.vehicles.driving = Some(0);
            game.input.handle_key(winit::keyboard::KeyCode::KeyW, true);
            run(&mut game, 5.0);
            let r = game.world.town.as_ref().unwrap().report(i);
            assert_eq!(r.gone > 0, through, "{kind:?} at {}: {r:?}", game.vehicles.list[0].pos);
        }
    }

    /// The pieces fly, stop, and from then on nothing asks for memory nor moves.
    #[test]
    fn ruins_at_rest_cost_nothing() {
        let mut game = village();
        let (i, at) = house(&game);
        game.player.stand_at(Vec3::new(at.x + 9.0, 0.0, at.y + 12.0));
        game.ruins.blast(Vec3::new(at.x + 5.8, 1.2, at.y + 4.4), 4.6, 400.0);
        run(&mut game, 0.3);
        assert!(game.ruins.debris.moving() >= 4 && game.world.town.as_ref().unwrap().report(i).gone > 0);
        run(&mut game, 8.0);
        let (moving, resting) = (game.ruins.debris.moving(), game.ruins.debris.resting());
        assert!(moving == 0 && resting >= 4, "{moving} moving and {resting} resting");
        assert!(!game.world.town.as_ref().unwrap().has_news());
        let count = || tally()[Phase::Update as usize].count;
        let dirty = (0..120).filter(|_| {
            let before = count();
            for _ in 0..20 {
                game.update_ruins();
            }
            count() != before
        });
        assert_eq!(dirty.count(), 0);
    }

    #[test]
    fn heavy_load_sags_and_breaks_wooden_upper_floor() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::SnowTown);
        game.zombies.hold = true;
        game.zombies.to_spawn = 0;
        game.allies.reset();
        game.god_mode = true;
        let (bi, slab_world) = {
            let town = game.world.town.as_ref().unwrap();
            let mut found = None;
            for (i, b) in town.buildings.iter().enumerate() {
                let p = crate::game::models::town::panels::panels(b.kind);
                if let Some(q) = p.list.iter().find(|q| q.is_slab() && q.stuff == Stuff::Wood && q.beam && q.storey >= 1 && q.hi.y > 1.8) {
                    let mid = b.place(Vec3::new((q.lo.x + q.hi.x) * 0.5, q.hi.y, (q.lo.z + q.hi.z) * 0.5));
                    found = Some((i, mid));
                    break;
                }
            }
            found.expect("SNOW TOWN has an upper wooden floor slab")
        };
        // Simulate a 1,500 kg vehicle sitting on the upper wooden floor slab.
        let mut broke = false;
        for _ in 0..360 {
            if game.world.town.as_mut().unwrap().weigh_floor(slab_world, 1500.0, DT) {
                broke = true;
                break;
            }
        }
        assert!(broke, "heavy vehicle weight must break through an upper wooden floor slab");
        assert!(game.world.town.as_ref().unwrap().report(bi).gone >= 1);
    }

    #[test]
    fn flamethrower_ignites_wooden_house_and_extinguisher_puts_it_out() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::SnowTown);
        game.zombies.hold = true;
        game.zombies.to_spawn = 0;
        game.allies.reset();
        game.god_mode = true;
        let wall_pt = {
            let town = game.world.town.as_ref().unwrap();
            let mut pt = None;
            for b in &town.buildings {
                let p = crate::game::models::town::panels::panels(b.kind);
                if let Some(q) = p.list.iter().find(|q| q.outer && q.stuff == Stuff::Wood && q.storey == 0) {
                    pt = Some(b.place(q.middle()));
                    break;
                }
            }
            pt.expect("SNOW TOWN has wooden exterior walls")
        };
        let from = wall_pt + Vec3::new(0.0, 0.0, 3.5);
        let dir = (wall_pt - from).normalize();
        for _ in 0..20 {
            game.flame(from, dir, 6.0, 1.0);
        }
        assert!(game.world.town.as_ref().unwrap().fire_count() > 0, "flamethrower must ignite wooden wall");
        let fire_at = game.world.town.as_ref().unwrap().fires()[0].at;
        assert!(game.extinguish(fire_at, 2.0));
        assert_eq!(game.world.town.as_ref().unwrap().fire_count(), 0, "extinguisher must put out building fire");
    }
}
