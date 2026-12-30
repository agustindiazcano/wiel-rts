//! Entering a room as a team: the soldiers line up at both sides of a door, one of them throws a
//! stun grenade in, and they go in by turns, each one to a different part of the room and watching a
//! different side of it. `O` lines them up and `O` again sends them in.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::font::draw_text_centered;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use crate::game::allies::AllyManager;
use crate::game::ids::MeshId;
use crate::game::munitions::Round;
use crate::game::nav::Nav;
use crate::game::player::Stance;
use crate::game::squad::Say;
use crate::game::world::town::{Door, Town};
use crate::game::world::World;
use crate::game::zombie::ZombieManager;
use crate::game::Game;

/// Most soldiers that go in through one door. The rest stay where they are.
pub const TEAM: usize = 6;
/// How far from the player, or from the cursor, a door is looked for.
const REACH: f32 = 14.0;
/// Between the middle of the wall and whoever waits against it, and between two of a file.
const OFF_WALL: f32 = 0.72;
const FILE: f32 = 0.85;
/// Seconds they wait for whoever is late to the door.
const LATE: f32 = 12.0;
/// From the order to the throw, to the bang, and to the first one through the door.
const THROW: f32 = 0.35;
const GO: f32 = 1.75;
/// Seconds between two soldiers.
const BEAT: f32 = 0.28;
/// Seconds without an enemy in sight that make a room clear, and when they give up on it.
const QUIET: f32 = 1.6;
const MOST: f32 = 45.0;
/// How far a room is looked at to the sides and to the back.
const WIDE: f32 = 7.0;
const DEEP: f32 = 10.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// On the way to the door.
    Stack,
    /// Everybody in line.
    Ready,
    /// The grenade flies, and then they go in.
    Breach,
    /// Inside, until nobody of the enemy is left.
    Clear,
}

/// Where a soldier goes once inside, and which way they look.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Sector {
    pub at: Vec3,
    pub watch: Vec2,
}

/// An entry under way.
#[derive(Copy, Clone, Debug)]
pub struct Entry {
    pub phase: Phase,
    pub door: usize,
    spot: Door,
    /// From the soldiers into the room.
    pub inward: Vec2,
    /// Place in line and place inside of each member; `who` are their indices, in the order in which they go in.
    who: [usize; TEAM],
    line: [Vec3; TEAM],
    n: usize,
    t: f32,
    quiet: f32,
    sent: usize,
    thrown: bool,
}

#[derive(Default)]
pub struct Entries {
    pub now: Option<Entry>,
    /// Doors whose room is clear.
    pub cleared: Vec<bool>,
    /// Seconds that the last message stays, and what it says.
    note: f32,
    /// Door that O would choose.
    near: Option<usize>,
}

impl Entries {
    pub fn reset(&mut self, world: &World) {
        (self.now, self.note, self.near) = (None, 0.0, None);
        self.cleared.clear();
        self.cleared.resize(world.town.as_ref().map_or(0, |t| t.doors.len()), false);
    }
}

fn flat(v: Vec2) -> Vec3 {
    Vec3::new(v.x, 0.0, v.y)
}

/// How far a wall is from `from` along `dir`.
fn free(world: &World, from: Vec3, dir: Vec2, most: f32) -> f32 {
    world.trace(from, flat(dir), most).map_or(most, |h| h.0)
}

/// The room behind a door: meters to the wall on the side of `inward.perp()`, on the other side and at the back.
pub fn room(world: &World, door: &Door, inward: Vec2) -> [f32; 3] {
    let from = door.at + flat(inward) * 0.9 + Vec3::Y * 1.9;
    let side = inward.perp();
    [free(world, from, side, WIDE), free(world, from, -side, WIDE), 0.9 + free(world, from, inward, DEEP)]
}

/// Where number `k` goes: the first two to both sides of the door, the next two deeper along the walls,
/// the fifth one in front of the door, and the last one stays outside, looking back.
pub fn sector(world: &World, nav: &Nav, door: &Door, inward: Vec2, k: usize) -> Sector {
    let [a, b, deep] = room(world, door, inward);
    // The first one takes the larger side.
    let s = if (k % 2 == 0) == (a >= b) { 1.0 } else { -1.0 };
    let (side, wide) = (inward.perp() * s, if s > 0.0 { a } else { b });
    let (out, ahead, watch) = match k {
        0 | 1 => (wide.min(4.5) - 0.8, 1.15, inward - side * 0.75),
        2 | 3 => (wide.min(5.0) - 0.8, (deep * 0.55).clamp(1.6, 4.5), inward * 0.45 - side),
        4 => (0.6, 1.9, inward),
        _ => (-0.2, -1.6, -inward),
    };
    let inside = door.at + flat(inward) * if k == 5 { -1.2 } else { 1.1 };
    // The furniture may be there: closer to the door, then.
    let tries = [1.0f32, 0.8, 0.6, 0.4, 0.2, 0.0];
    let at = tries.into_iter().map(|f| door.at + flat(side) * out.max(0.0) * f + flat(inward) * (ahead * (0.5 + 0.5 * f)).abs().max(1.0) * ahead.signum()).find(|p| nav.is_free_at(*p) && nav.clear_to(inside, *p));
    Sector { at: at.unwrap_or(inside), watch: watch.normalize() }
}

/// Places in line at both sides of a door, the closest to it first on each side.
pub fn line(world: &World, nav: &Nav, door: &Door, inward: Vec2, out: &mut [Vec3; TEAM]) -> usize {
    let front = door.at - flat(inward) * 1.1;
    let mut n = 0;
    // Along the wall, and in a second and a third row where something is in the way
    for (row, k) in (0..3).flat_map(|row| (0..TEAM).map(move |k| (row, k))) {
        for s in [1.0f32, -1.0] {
            let side = flat(inward.perp()) * s * (door.half + 0.50 + FILE * k as f32);
            let back = flat(inward) * (OFF_WALL + 0.95 * row as f32);
            let p = door.at - back + side;
            let there = world.settle(Vec2::new(p.x, p.z), 0.40, p.y);
            let firm = there.distance(Vec2::new(p.x, p.z)) < 0.25;
            let apart = out[..n].iter().all(|q| Vec2::new(q.x, q.z).distance(there) > 0.7);
            if n < TEAM && firm && apart && nav.is_free_at(p) && nav.clear_to(front, door.at - flat(inward) * (OFF_WALL + 0.95 * row as f32).max(1.1) + side) {
                out[n] = Vec3::new(there.x, p.y, there.y);
                n += 1;
            }
        }
    }
    n
}

/// Living hostiles in the room behind the door.
pub fn hostiles(world: &World, zombies: &ZombieManager, door: &Door, inward: Vec2) -> usize {
    let [a, b, deep] = room(world, door, inward);
    let mut n = 0;
    zombies.for_each_within(Vec2::new(door.at.x, door.at.z), WIDE + DEEP, |i, _| {
        let to = zombies.feet(i) - door.at;
        let v = Vec2::new(to.x, to.z);
        let (u, w) = (v.dot(inward), v.dot(inward.perp()));
        n += (to.y.abs() < 1.6 && u > 0.0 && u < deep && w < a && w > -b) as usize;
    });
    n
}

impl Entry {
    pub(super) fn members<'a>(&'a self, allies: &'a AllyManager) -> impl Iterator<Item = usize> + 'a {
        self.who[..self.n].iter().copied().filter(|&i| allies.allies.get(i).is_some_and(|a| a.ready()))
    }

    pub fn soldiers(&self) -> &[usize] {
        &self.who[..self.n]
    }
}

impl Game {
    fn town_door(&self, k: usize) -> Option<Door> {
        self.world.town.as_ref().and_then(|t| t.doors.get(k)).copied()
    }

    /// Door that the player means: the one under the cursor, or the closest one in front.
    fn door_meant(&self) -> Option<usize> {
        let town: &Town = self.world.town.as_ref()?;
        let (at, ahead) = if self.camera.is_command() {
            let ray = self.cursor_ray();
            let far = town.trace(ray.origin, ray.dir, 400.0).or_else(|| self.world.trace(ray.origin, ray.dir, 400.0).map(|h| h.0))?;
            let p = ray.origin + ray.dir * far;
            {
                use crate::game::models::town::STOREY;
                let ground = crate::game::models::terrain_height(p.x, p.z);
                (Vec3::new(p.x, ground + ((p.y - ground) / STOREY + 0.1).floor().max(0.0) * STOREY, p.z), Vec2::ZERO)
            }
        } else {
            let ahead = if self.camera.is_fps() { self.camera.forward_xz().normalize_or_zero() } else { self.player.forward_xz() };
            (self.player.world_pos(), ahead)
        };
        let reach = if self.camera.is_command() { 6.0 } else { REACH };
        let mut best = (f32::INFINITY, None);
        for (k, d) in town.doors.iter().enumerate() {
            let to = d.at - at;
            let far = Vec2::new(to.x, to.z).length();
            if to.y.abs() > 1.6 || far > reach {
                continue;
            }
            let turn = Vec2::new(to.x, to.z).normalize_or_zero().dot(ahead);
            let done = self.entry.cleared.get(k).is_some_and(|c| *c);
            let cost = far - 3.0 * turn + if done { 6.0 } else { 0.0 };
            if cost < best.0 {
                best = (cost, Some(k));
            }
        }
        best.1
    }

    /// Lines up the selected soldiers, or everybody if there are none, at door `k`. Returns how many.
    pub fn stack_up(&mut self, k: usize) -> usize {
        let Some(door) = self.town_door(k) else { return 0 };
        let all = self.allies.selected_count() == 0;
        let mut who = [0; TEAM];
        let ready = |a: &crate::game::allies::Ally| a.ready() && a.seat.is_none() && (all || a.selected);
        let (mut sum, mut n) = (Vec2::ZERO, 0.0);
        for a in self.allies.allies.iter().filter(|a| ready(a) && (a.lift - door.at.y).abs() < 1.6) {
            sum += a.pos;
            n += 1.0;
        }
        // On the side where they are, or the player when they go along.
        let from = if self.camera.is_command() && n > 0.0 { sum / n } else { self.player.position };
        let inward = if (from - Vec2::new(door.at.x, door.at.z)).dot(door.out) >= 0.0 { -door.out } else { door.out };
        let mut places = [Vec3::ZERO; TEAM];
        let room = line(&self.world, &self.nav, &door, inward, &mut places);
        let mut got = 0;
        for place in &places[..room] {
            let near = |i: usize| self.allies.allies[i].feet().distance_squared(*place);
            let next = (0..self.allies.allies.len()).filter(|i| ready(&self.allies.allies[*i]) && !who[..got].contains(i)).min_by(|a, b| near(*a).total_cmp(&near(*b)));
            let Some(i) = next else { break };
            who[got] = i;
            got += 1;
        }
        if got == 0 {
            return 0;
        }
        for (k, &i) in who[..got].iter().enumerate() {
            let a = &mut self.allies.allies[i];
            a.order_up(places[k]);
            // Toward the door, and the last ones back.
            a.watch = Some(if k >= 4 { -inward } else { (Vec2::new(door.at.x - places[k].x, door.at.z - places[k].z) + inward * 0.4).normalize_or(inward) });
        }
        let role = self.allies.allies[who[0]].role;
        self.allies.squad.say(role, Say::Stacking);
        self.entry.now = Some(Entry { phase: Phase::Stack, door: k, spot: door, inward, who, line: places, n: got, t: 0.0, quiet: 0.0, sent: 0, thrown: false });
        got
    }

    /// Sends in the ones who wait at a door.
    pub fn breach(&mut self) -> bool {
        let Some(e) = self.entry.now.as_mut().filter(|e| matches!(e.phase, Phase::Stack | Phase::Ready)) else { return false };
        (e.phase, e.t, e.sent, e.thrown) = (Phase::Breach, 0.0, 0, false);
        let e = *e;
        for i in e.who[..e.n].iter() {
            let a = &mut self.allies.allies[*i];
            (a.brain.manual, a.stance) = (false, Stance::Standing);
        }
        let first = e.members(&self.allies).next();
        if let Some(first) = first {
            let to = e.spot.at + flat(e.inward) * 3.0;
            self.allies.allies[first].stun = Some((to, 0.0));
            let role = self.allies.allies[first].role;
            self.allies.squad.say(role, Say::Breaching);
        }
        true
    }

    pub(super) fn update_entry(&mut self, dt: f32) {
        self.entry.note = (self.entry.note - dt).max(0.0);
        if self.world.town.is_none() || self.lab.active || !self.player.alive {
            return;
        }
        self.entry.near = self.door_meant();
        if self.input.is_key_just_pressed(KeyCode::KeyO) {
            let waiting = self.entry.now.is_some_and(|e| matches!(e.phase, Phase::Stack | Phase::Ready));
            // Another door under the cursor changes the plan.
            let other = self.camera.is_command() && self.entry.near.is_some() && self.entry.near != self.entry.now.map(|e| e.door);
            if waiting && !other {
                self.breach();
            } else if let Some(k) = self.entry.near {
                self.stack_up(k);
            }
            self.sound.click();
        }
        let Some(mut e) = self.entry.now else { return };
        // Whoever got another order is not in it any more.
        let placed = |a: &crate::game::allies::Ally| a.order_pos.is_some() && a.watch.is_some();
        let left = e.members(&self.allies).filter(|&i| placed(&self.allies.allies[i])).count();
        if left == 0 {
            self.entry.now = None;
            return;
        }
        e.t += dt;
        match e.phase {
            Phase::Stack | Phase::Ready => {
                let mut there = true;
                for k in 0..e.n {
                    let Some(a) = self.allies.allies.get_mut(e.who[k]).filter(|a| a.ready() && placed(a)) else { continue };
                    let close = a.feet().distance(e.line[k]) < 0.6;
                    there &= close;
                    // The one next to the door kneels, and the one behind shoots over them.
                    if close && k < 2 && e.n > 2 && a.brain.target.is_none() {
                        (a.brain.manual, a.stance) = (true, Stance::Crouched);
                    }
                }
                if e.phase == Phase::Stack && (there || e.t > LATE) {
                    e.phase = Phase::Ready;
                    let role = self.allies.allies[e.who[0]].role;
                    self.allies.squad.say(role, Say::Stacked);
                }
            }
            Phase::Breach => {
                if !e.thrown && e.t >= THROW {
                    e.thrown = true;
                    let from = e.spot.at - flat(e.inward) * 0.30 + flat(e.inward.perp()) * 0.25 + Vec3::Y * 1.15;
                    self.munitions.launch(Round::Flash, from, flat(e.inward) * 4.6 + Vec3::Y * 1.2);
                    self.sound.swing(from);
                }
                while e.sent < e.n && e.t >= GO + BEAT * e.sent as f32 {
                    let (k, i) = (e.sent, e.who[e.sent]);
                    e.sent += 1;
                    let s = sector(&self.world, &self.nav, &e.spot, e.inward, k);
                    if let Some(a) = self.allies.allies.get_mut(i).filter(|a| a.ready() && placed(a)) {
                        a.order_up(s.at);
                        (a.run, a.watch) = (true, Some(s.watch));
                    }
                }
                if e.sent >= e.n {
                    (e.phase, e.t, e.quiet) = (Phase::Clear, 0.0, 0.0);
                }
            }
            Phase::Clear => {
                let left = hostiles(&self.world, &self.zombies, &e.spot, e.inward);
                e.quiet = if left == 0 { e.quiet + dt } else { 0.0 };
                if e.quiet > QUIET && e.t > 2.0 || e.t > MOST {
                    if left == 0 {
                        if let Some(c) = self.entry.cleared.get_mut(e.door) {
                            *c = true;
                        }
                        let who = e.members(&self.allies).next().map(|i| self.allies.allies[i].role);
                        if let Some(role) = who {
                            self.allies.squad.say(role, Say::RoomClear);
                        }
                        self.entry.note = 3.0;
                        self.sound.click();
                    }
                    self.entry.now = None;
                    return;
                }
            }
        }
        self.entry.now = Some(e);
    }

    /// The door chosen and the place of each one, on the floor.
    pub(super) fn render_entry(&self, renderer: &mut Renderer) {
        if self.menu.open || self.cinematic_active() || self.hide_hud {
            return;
        }
        let mark = |renderer: &mut Renderer, at: Vec3, size: Vec3, dir: Vec2, color: [f32; 4]| {
            let m = Mat4::from_scale_rotation_translation(size, Quat::from_rotation_y(dir.x.atan2(dir.y)), at + Vec3::Y * 0.05);
            renderer.submit(MeshId::Box, InstanceRaw::new(m, color), at, 1.2);
        };
        if let Some(e) = &self.entry.now {
            let color = match e.phase {
                Phase::Stack => [0.25, 0.75, 1.5, 1.9],
                Phase::Ready => [0.25, 1.35, 0.45, 1.9],
                _ => [1.5, 0.75, 0.15, 1.9],
            };
            mark(renderer, e.spot.at, Vec3::new(e.spot.half * 2.0, 0.03, 0.12), e.inward, color);
            if matches!(e.phase, Phase::Stack | Phase::Ready) {
                for p in &e.line[..e.n] {
                    mark(renderer, *p, Vec3::new(0.34, 0.02, 0.34), e.inward, color);
                }
            }
        } else if let Some(d) = self.entry.near.and_then(|k| self.town_door(k)).filter(|_| self.camera.is_command() && self.allies.selected_count() > 0) {
            mark(renderer, d.at, Vec3::new(d.half * 2.0, 0.03, 0.12), d.out, [0.25, 0.75, 1.5, 1.4]);
        }
    }

    pub(super) fn render_entry_hud(&self, renderer: &mut Renderer) {
        let near = self.entry.near.filter(|_| self.allies.allies.iter().any(|a| a.ready()));
        let close = near.and_then(|k| self.town_door(k)).is_some_and(|d| self.camera.is_command() && self.allies.selected_count() > 0 || d.at.distance(self.player.world_pos()) < 7.0);
        let done = near.is_some_and(|k| self.entry.cleared.get(k).is_some_and(|c| *c));
        let (text, color) = match self.entry.now.map(|e| e.phase) {
            Some(Phase::Stack) => ("STACKING UP AT THE DOOR", [0.62, 0.86, 1.0, 0.95]),
            Some(Phase::Ready) => ("TEAM READY   O: BREACH AND CLEAR", [0.55, 1.0, 0.62, 0.98]),
            Some(Phase::Breach) => ("BREACHING", [1.0, 0.78, 0.35, 0.98]),
            Some(Phase::Clear) => ("CLEARING THE ROOM", [1.0, 0.78, 0.35, 0.95]),
            None if self.entry.note > 0.0 => ("ROOM CLEAR", [0.55, 1.0, 0.62, self.entry.note.min(1.0)]),
            None if close && !done => ("O: STACK UP AT THIS DOOR", [0.80, 0.88, 0.95, 0.80]),
            None => return,
        };
        let aspect = (self.screen_size().x / self.screen_size().y).max(0.5);
        let h = 0.0165;
        draw_text_centered(renderer, text, 0.5, 0.740, h * 0.72 / aspect, h, color);
    }

    /// State of the entry, for the sandbox.
    pub fn report_entry(&self) {
        let Some(town) = &self.world.town else { return println!("[console] this map has no doors") };
        match &self.entry.now {
            Some(e) => {
                println!("[console] entry {:?} at door {} ({:.1}, {:.1}, {:.1}) with {} soldiers, {} hostiles inside", e.phase, e.door, e.spot.at.x, e.spot.at.y, e.spot.at.z, e.n, hostiles(&self.world, &self.zombies, &e.spot, e.inward));
                for &i in e.soldiers() {
                    let a = &self.allies.allies[i];
                    println!("[console]   ally {i} at {:.1} {:.1} {:.1} goal {:?} {:?}", a.pos.x, a.lift, a.pos.y, a.order_pos, a.brain.goal);
                }
            }
            None => println!("[console] entry none, {} of {} doors cleared, closest {:?}", self.entry.cleared.iter().filter(|c| **c).count(), town.doors.len(), self.entry.near),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::town::Kind;
    use crate::game::weapons::WeaponKind;

    fn town(n: usize) -> Game {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Town);
        game.zombies.reset();
        (game.zombies.to_spawn, game.zombies.hold) = (0, true);
        game.allies.allies.truncate(n);
        game
    }

    fn run(game: &mut Game, seconds: f32, mut until: impl FnMut(&Game) -> bool) -> bool {
        for _ in 0..(seconds / 0.02) as usize {
            game.god_mode = true;
            game.step(0.02, 1280.0, 720.0);
            if until(game) {
                return true;
            }
        }
        false
    }

    /// Doors of the hospital, by floor.
    fn doors(game: &Game, y: f32) -> Vec<usize> {
        let t = game.world.town.as_ref().unwrap();
        let b = t.buildings.iter().position(|b| b.kind == Kind::Hospital).unwrap();
        (0..t.doors.len()).filter(|&k| t.doors[k].building as usize == b && (t.doors[k].at.y - y).abs() < 0.5).collect()
    }

    #[test]
    fn every_door_has_room_for_a_team_and_places_inside() {
        let game = town(4);
        let t = game.world.town.as_ref().unwrap();
        assert!(t.doors.len() > 60);
        let (mut good, mut all) = (0, 0);
        for d in &t.doors {
            for inward in [d.out, -d.out] {
                all += 1;
                let mut places = [Vec3::ZERO; TEAM];
                let n = line(&game.world, &game.nav, d, inward, &mut places);
                good += (n >= 2) as usize;
                let s: Vec<Sector> = (0..4).map(|k| sector(&game.world, &game.nav, d, inward, k)).collect();
                for q in &s {
                    // Inside the room, not in the doorway nor in a wall
                    let u = Vec2::new(q.at.x - d.at.x, q.at.z - d.at.z).dot(inward);
                    assert!(u > 0.4, "{d:?} {q:?}");
                    assert!((q.watch.length() - 1.0).abs() < 1e-3);
                }
            }
        }
        assert!(good * 10 >= all * 9, "only {good} of {all} sides of a door");
    }

    #[test]
    fn a_team_lines_up_goes_in_and_clears_the_room() {
        let mut game = town(4);
        let door = doors(&game, 0.0)[0];
        let d = game.town_door(door).unwrap();
        // In the street, in front of the main door
        let start = Vec2::new(d.at.x, d.at.z) + d.out * 7.0;
        game.player.position = start;
        for (k, a) in game.allies.allies.iter_mut().enumerate() {
            (a.pos, a.lift) = (start + Vec2::new(k as f32 * 0.9 - 1.5, 0.5), 0.0);
        }
        let room = d.at - flat(d.out) * 4.0;
        for s in [-2.5f32, 2.5] {
            let at = room + flat(d.out.perp()) * s;
            let at = game.world.settle(Vec2::new(at.x, at.z), 0.45, 0.0);
            game.zombies.guard(Vec3::new(at.x, 0.0, at.y), d.out.x.atan2(d.out.y), WeaponKind::AssaultRifle);
        }
        assert_eq!(game.stack_up(door), 4);
        assert!(run(&mut game, 14.0, |g| g.entry.now.unwrap().phase == Phase::Ready), "never ready");
        let e = game.entry.now.unwrap();
        for (k, &i) in e.soldiers().iter().enumerate() {
            assert!(game.allies.allies[i].feet().distance(e.line[k]) < 0.8, "{k} is not in line");
        }
        assert!(game.breach());
        assert!(run(&mut game, 40.0, |g| g.entry.now.is_none()), "never done");
        assert!(game.entry.cleared[door] && game.zombies.alive_count() == 0);
        // Everybody is inside, apart, and they do not all look the same way.
        let inside = game.allies.allies.iter().filter(|a| a.is_up() && (a.pos - Vec2::new(d.at.x, d.at.z)).dot(-d.out) > 0.5).count();
        assert!(inside >= 3, "only {inside} inside");
        let ahead: Vec<Vec2> = game.allies.allies.iter().map(|a| a.forward_xz()).collect();
        assert!(ahead.iter().any(|a| ahead.iter().any(|b| a.dot(*b) < 0.5)));
    }

    #[test]
    fn a_guard_only_knows_of_whoever_it_sees() {
        let mut game = town(0);
        let d = game.town_door(doors(&game, 0.0)[0]).unwrap();
        let at = d.at - flat(d.out) * 4.0;
        game.zombies.guard(at, 0.0, WeaponKind::AssaultRifle);
        // Behind the building
        game.player.position = Vec2::new(at.x, at.z) - d.out * 25.0;
        run(&mut game, 3.0, |_| false);
        assert!(game.zombies.shots.is_empty() && game.zombies.position(0).distance(Vec2::new(at.x, at.z)) < 0.3);
        game.player.position = Vec2::new(d.at.x, d.at.z) + d.out * 5.0;
        assert!(run(&mut game, 4.0, |g| !g.zombies.shots.is_empty()), "it did not shoot");
    }
}
