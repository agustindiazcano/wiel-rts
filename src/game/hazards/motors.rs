//! Fire and the vehicles with wheels: what heats them, who gets out of one that burns, its blast and how it is put out.
use super::*;
use crate::game::vehicles::{self, Flare};

/// Radius and damage of a tank of fuel that goes off.
const TANK_BLAST: (f32, f32) = (6.5, 240.0);
/// Heat for each second over a fire, and next to another vehicle that burns.
const OVER_FIRE: f32 = 0.6;
const BESIDE: f32 = 0.26;
/// Reach of an extinguisher, and units of its hundred that it spends each second.
const SPRAY_REACH: f32 = 3.4;
const SPRAY_USE: f32 = 12.0;
/// Parked cars that one blast can move into the list of vehicles.
const ROUSED: usize = 4;

impl Game {
    /// Cars that stand parked around `at` become vehicles like the others, that can be hurt and burn.
    pub(in crate::game) fn rouse_parked(&mut self, at: Vec3, reach: f32) {
        for _ in 0..ROUSED {
            let Some(car) = vehicles::parked(&self.world, Vec2::new(at.x, at.z), reach).filter(|c| (c.pos.y - at.y).abs() < 3.0) else { return };
            if self.vehicles.take(&car, &mut self.world, &self.allies).is_none() {
                return;
            }
            self.world_changed = true;
        }
    }

    /// Something hot at `at` heats the vehicles up to `reach` meters from it.
    pub(in crate::game) fn warm_vehicles(&mut self, at: Vec3, reach: f32, heat: f32) {
        self.rouse_parked(at, reach);
        let p = Vec2::new(at.x, at.z);
        for v in self.vehicles.list.iter_mut().filter(|v| v.kind.rolls() && (v.pos.y - at.y).abs() < 3.0 && v.gap(p) <= reach) {
            v.warm(heat);
        }
    }

    /// A jet of flames of `reach` meters: it heats every vehicle that it touches on its way.
    pub(in crate::game) fn scorch_vehicles(&mut self, from: Vec3, dir: Vec3, reach: f32, heat: f32) {
        self.rouse_parked(from + dir * reach, 0.8);
        let steps = (reach / 0.6).ceil().max(1.0);
        for v in self.vehicles.list.iter_mut().filter(|v| v.kind.rolls()) {
            let touches = |k: usize| {
                let p = from + dir * reach * (k as f32 / steps);
                (-0.5..v.roof() + 0.5).contains(&(p.y - v.pos.y)) && v.gap(Vec2::new(p.x, p.z)) <= 0.4
            };
            if (0..=steps as usize).any(touches) {
                v.warm(heat);
            }
        }
    }

    pub(super) fn burn_vehicles(&mut self, dt: f32) {
        let (map, lick) = (self.world.map_id, self.hazards.lick);
        if lick && !self.hazards.pools.is_empty() {
            // One pool each time is enough to find the parked cars that stand in a fire
            self.hazards.turn = (self.hazards.turn + 1) % self.hazards.pools.len();
            let q = self.hazards.pools[self.hazards.turn];
            if q.stuff == Stuff::Fire {
                self.rouse_parked(q.at, q.reach());
            }
        }
        let eye = self.camera.eye_position();
        for i in 0..self.vehicles.list.len() {
            let car = self.vehicles.list[i];
            if !car.kind.rolls() {
                continue;
            }
            let on_floor = |q: &Pool| (q.at.y - car.pos.y).abs() < 1.5;
            let pools = &self.hazards.pools;
            if car.sunk > 0.0 || submerged(map, car.pos) || pools.iter().any(|q| q.stuff == Stuff::Water && on_floor(q) && q.xz().distance(car.xz()) + car.half_width() <= q.reach()) {
                if self.vehicles.list[i].quench() {
                    self.hazards.events.push(Event::Steam(car.pos + Vec3::Y));
                }
                continue;
            }
            let mut heat = 0.0;
            if !car.on_fire() && !car.blaze.burnt {
                if pools.iter().any(|q| q.stuff == Stuff::Fire && on_floor(q) && car.gap(q.xz()) <= q.reach()) {
                    heat += OVER_FIRE * dt;
                }
                if self.vehicles.list.iter().any(|v| v.on_fire() && (v.pos.y - car.pos.y).abs() < 2.0 && car.gap(v.xz()) < v.half_width() + 1.1) {
                    heat += BESIDE * dt;
                }
            }
            let v = &mut self.vehicles.list[i];
            v.warm(heat);
            let flare = v.burn(dt);
            let (v, speed) = (*v, v.speed());
            if v.on_fire() && (speed < 3.0 || flare == Flare::Blast) {
                self.bail_out(i, flare == Flare::Blast);
            } else if v.on_side_or_roof() && (v.kind.shows_driver() || speed < 3.0) {
                self.bail_out(i, v.kind.shows_driver());
            }
            let up = if car.overturned() { car.center() } else { car.pos + Vec3::Y * car.roof() * 0.6 };
            match flare {
                Flare::Lit => self.hazards.events.push(Event::Lit(up)),
                Flare::Blast => {
                    self.hazards.events.push(Event::Blast(up, TANK_BLAST.0, TANK_BLAST.1, 1.3));
                    self.hazards.deposit(Stuff::Fire, on_ground(car.xz()), 2.8, true);
                }
                Flare::Nothing => {}
            }
            if v.on_fire() {
                if let Some(town) = &mut self.world.town {
                    town.heat_fire(car.pos, 3.2, 0.14 * dt);
                }
            }
            if !lick || car.pos.distance_squared(eye) > 160.0 * 160.0 {
                continue;
            }
            let hood = car.pos + car.rotation() * Vec3::new(0.0, car.roof() * 0.62, car.spec().body.2 * 0.62);
            if v.on_fire() {
                self.ordnance.lick(hood, 0.8);
                // The flames go from the engine to the cabin
                if v.blaze.burnt || v.blaze.age.is_some_and(|a| a > 2.5) {
                    self.ordnance.blaze(up, 1.1);
                }
            } else if v.smokes() {
                self.ordnance.smoke(hood, Vec3::new(0.3, 1.3, 0.1), 0.35, 1.6, 0.16);
            }
        }
    }

    /// The squad gets out of vehicle `v`. The player is warned and only leaves it by force when it blows up.
    fn bail_out(&mut self, v: usize, blown: bool) {
        for i in 0..self.allies.allies.len() {
            let a = &mut self.allies.allies[i];
            if a.boarding == Some(v as u8) {
                a.boarding = None;
                a.order_pos = None;
            }
            if a.seat.is_some_and(|s| s.0 as usize == v) {
                self.vehicles.discharge(i, &mut self.allies, &self.world);
            }
        }
        if blown && self.vehicles.driving == Some(v) {
            let p = self.vehicles.exit(v, 0, &self.world);
            let lift = self.vehicles.exit_lift(v, p, &self.world);
            self.player.stand_at(Vec3::new(p.x, terrain_height(p.x, p.y) + lift, p.y));
            self.leave_vehicle();
        }
    }

    /// An extinguisher working at `from` for `dt` seconds: vehicles, fires on the ground and people around.
    /// Returns whether there was something to put out.
    pub(in crate::game) fn extinguish(&mut self, from: Vec3, dt: f32) -> bool {
        let p = Vec2::new(from.x, from.z);
        let mut worked = false;
        let burning = |v: &&mut vehicles::Vehicle| v.on_fire() && (v.pos.y - from.y).abs() < 3.0 && v.gap(p) < SPRAY_REACH;
        if let Some(v) = self.vehicles.list.iter_mut().filter(burning).min_by(|a, b| a.gap(p).total_cmp(&b.gap(p))) {
            worked = true;
            if v.spray(dt) {
                self.sound.play(Sfx::Dash, v.pos + Vec3::Y);
            }
        }
        for q in self.hazards.pools.iter_mut().filter(|q| q.stuff == Stuff::Fire && q.left.is_finite() && (q.at.y - from.y).abs() < 2.0) {
            if q.xz().distance(p) < q.reach() + SPRAY_REACH {
                q.left -= dt * 6.0;
                worked = true;
            }
        }
        if self.player.harm.status.burning() && self.player.position.distance(p) < SPRAY_REACH {
            self.player.harm.status.smother();
            worked = true;
        }
        for a in self.allies.allies.iter_mut().filter(|a| a.harm.status.burning() && a.pos.distance(p) < SPRAY_REACH) {
            a.harm.status.smother();
            worked = true;
        }
        if let Some(town) = &mut self.world.town {
            if town.quench_fire(from, SPRAY_REACH + 1.5, dt * 1.4) {
                worked = true;
            }
        }
        worked
    }

    /// The player holds the extinguisher and presses: it spends what it holds.
    pub(in crate::game) fn spray_extinguisher(&mut self, dt: f32) {
        let pack = &mut self.player.inventory.pack;
        let Some(k) = pack.find(ItemKind::Extinguisher) else { return };
        let left = pack.items()[k].count;
        if left == 0 {
            return self.engineer.say("THE EXTINGUISHER IS EMPTY");
        }
        self.hazards.spent += SPRAY_USE * dt;
        if self.hazards.spent >= 1.0 {
            let units = self.hazards.spent as u16;
            self.hazards.spent -= units as f32;
            pack.item_mut(k).count = left.saturating_sub(units);
        }
        let feet = self.player.world_pos();
        if self.hazards.lick {
            let ahead = Vec3::new(self.player.yaw.sin(), 0.0, self.player.yaw.cos());
            self.ordnance.mist(feet + Vec3::Y * 1.1 + ahead * 0.7, ahead * 5.0, 0.22, 0.7);
        }
        self.extinguish(feet, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::items::{Item, ToolKind};

    const DT: f32 = 1.0 / 40.0;

    /// The first saloon of PROVING STATION, with nobody attacking.
    fn yard() -> (Game, usize) {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::StationTest);
        game.god_mode = true;
        let car = game.vehicles.list.iter().position(|v| v.saloon()).expect("there is a saloon");
        (game, car)
    }

    fn run(game: &mut Game, seconds: f32) {
        for _ in 0..(seconds / DT) as usize {
            game.step(DT, 1280.0, 720.0);
            game.input.end_frame();
            game.zombies.reset();
        }
    }

    #[test]
    fn whoever_is_inside_gets_out_and_the_blast_leaves_a_wreck_and_a_fire() {
        let (mut game, car) = yard();
        let at = game.vehicles.list[car].xz();
        game.player.position = at + Vec2::new(1.8, 0.0);
        assert!(game.take_wheels(4.0) && game.vehicles.driving == Some(car));
        game.allies.allies[0].seat = Some((car as u8, 1));
        game.vehicles.list[car].ignite();
        run(&mut game, 1.0);
        assert!(game.allies.allies[0].seat.is_none(), "the squad does not wait");
        assert_eq!(game.vehicles.driving, Some(car), "the player decides");
        run(&mut game, 12.0);
        assert!(game.vehicles.driving.is_none() && game.player.aboard.is_none());
        assert!(game.vehicles.list[car].blaze.burnt && game.vehicles.list[car].hp == 0.0);
        assert!(game.hazards.count(Stuff::Fire) > 0);
    }

    #[test]
    fn fire_on_the_ground_lights_a_car_and_water_puts_it_out() {
        let (mut game, car) = yard();
        let at = game.vehicles.list[car].pos;
        game.hazards.spill(Stuff::Fuel, at, 2.0);
        game.hazards.torch(Vec2::new(at.x, at.z), 1.0, &game.world);
        run(&mut game, 3.5);
        assert!(game.vehicles.list[car].on_fire());
        game.hazards.pools.clear();
        game.hazards.spill(Stuff::Water, at, 4.0);
        run(&mut game, 0.2);
        assert!(!game.vehicles.list[car].on_fire());
        run(&mut game, 13.0);
        assert!(game.vehicles.list[car].hp > 0.0, "it was saved");
    }

    #[test]
    fn an_extinguisher_spends_what_it_holds() {
        let (mut game, car) = yard();
        game.player.position = game.vehicles.list[car].xz() + Vec2::new(2.2, 0.0);
        game.player.inventory.pack = Default::default();
        assert!(game.player.inventory.pack.add(Item::new(ItemKind::Extinguisher)));
        game.player.inventory.equip_tool(ToolKind::Extinguisher);
        game.vehicles.list[car].ignite();
        run(&mut game, 1.0);
        game.input.left_down = true;
        run(&mut game, 3.0);
        game.input.left_down = false;
        assert!(!game.vehicles.list[car].on_fire() && game.vehicles.list[car].hp > 0.0);
        let left = game.player.inventory.pack.items()[0].count;
        assert!((55..75).contains(&left), "{left}");
    }

    #[test]
    fn a_flamethrower_lights_a_car_in_some_two_seconds() {
        let (mut game, car) = yard();
        let at = game.vehicles.list[car].pos;
        let from = at + Vec3::new(4.5, 1.2, 0.0);
        let mut t = 0.0;
        while !game.vehicles.list[car].on_fire() && t < 6.0 {
            game.flame(from, Vec3::new(-1.0, -0.05, 0.0).normalize(), 9.0, 1.0);
            game.vehicles.list[car].burn(0.048);
            t += 0.048;
        }
        assert!((1.5..3.0).contains(&t), "{t}");
    }

    #[test]
    fn a_car_of_the_map_burns_like_the_others() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::WallStreet);
        let before = game.vehicles.list.len();
        let mut spot = None;
        game.world.for_each_parked(Vec2::ZERO, 400.0, |p| spot = spot.or(Some(p.pos)));
        let at = spot.expect("there are parked cars");
        game.warm_vehicles(at, 1.0, 1.0);
        assert!(game.vehicles.list.len() > before && game.vehicles.list[before..].iter().any(|v| v.on_fire()));
    }
}
