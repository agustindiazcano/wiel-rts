//! Farmers, civilians, police and soldiers, healthy or infected: what they see, what they do about it, the vehicles
//! that bring them, and the spores that turn them.

use super::*;
use crate::game::nav::Nav;
use crate::game::world::amoeba::vehicles::{draw_vehicle, Ride};
use crate::game::world::amoeba::{CONVOY_ROUTE, POLICE_ROUTE};

pub const MAX_CONVOY: usize = 12;
/// Meters from the body under control where people think at full pace.
const CLOSE: f32 = 60.0;
/// Meters at which somebody in the light can be made out.
const SIGHT: f32 = 28.0;
/// Seconds of running after which a witness gets to a phone.
const CALL: f32 = 9.0;
/// Seconds that the police need at a tunnel mouth to pull a prisoner out.
pub const RESCUE: f32 = 14.0;

/// A vehicle of the police or of the army: it comes along its route, stops and its people get out.
#[derive(Copy, Clone, Debug)]
pub struct Vehicle {
    pub kind: Ride,
    pub pos: Vec2,
    pub yaw: f32,
    /// Meters that its wheels have gone.
    pub rolled: f32,
    pub lights: bool,
    windshield_broken: bool,
    pub army: bool,
    /// Parked across the road, as a barricade.
    pub across: bool,
    /// Seconds until it sets off, meters done and those where it stops.
    wait: f32,
    along: f32,
    stop: f32,
    pub speed: f32,
    /// Who is still inside: police, soldiers and flamethrowers.
    pub crew: [u8; 3],
}

impl Vehicle {
    pub(super) fn new(kind: Ride, army: bool, wait: f32, share: f32, crew: [u8; 3]) -> Self {
        let route = Self::route(army);
        let (pos, yaw) = along(route, 0.0);
        Self { kind, pos, yaw, rolled: 0.0, lights: true, windshield_broken: false, army, across: false, wait, along: 0.0, stop: length(route) * share, speed: 0.0, crew }
    }

    fn route(army: bool) -> &'static [Vec2] {
        if army { &CONVOY_ROUTE } else { &POLICE_ROUTE }
    }

    /// Half of its width and of its length.
    pub fn half(&self) -> Vec2 {
        let h = self.kind.half();
        Vec2::new(h.x, h.z)
    }

    pub fn arrived(&self) -> bool {
        self.along >= self.stop - 0.05
    }

    /// Vehicles queued off the map share the route origin until departure.
    pub fn on_road(&self) -> bool {
        self.along > 0.0 || self.wait <= 0.0
    }

    pub fn hit_glass(&mut self, hit: Knock) -> Option<crate::game::kits::Crash> {
        if self.windshield_broken || !self.on_road() {
            return None;
        }
        let pos = Vec3::new(self.pos.x, amoeba_height(self.pos.x, self.pos.y).max(0.0), self.pos.y);
        let pane = self.kind.windshield(pos, self.yaw)?;
        let [u, v] = pane.sides;
        let (delta, radius) = match hit {
            Knock::Blow { at, radius } => (at - pane.at, radius),
            Knock::Shot { from, dir, reach } => {
                let n = u.cross(v);
                let dot = dir.dot(n);
                if dot.abs() < 1e-5 {
                    return None;
                }
                let t = (pane.at - from).dot(n) / dot;
                if !(0.0..=reach).contains(&t) {
                    return None;
                }
                (from + dir * t - pane.at, 0.015)
            }
        };
        let project = |s: Vec3| s * (delta.dot(s) / s.length_squared()).clamp(-1.0, 1.0);
        self.windshield_broken = delta.distance_squared(project(u) + project(v)) <= radius * radius;
        self.windshield_broken.then_some(pane)
    }
}

fn length(route: &[Vec2]) -> f32 {
    route.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Place and heading `far` meters along a route.
fn along(route: &[Vec2], mut far: f32) -> (Vec2, f32) {
    let mut last = (route[0], 0.0);
    for w in route.windows(2) {
        let (d, long) = (w[1] - w[0], w[0].distance(w[1]).max(0.01));
        let yaw = d.x.atan2(d.y);
        if far <= long {
            return (w[0] + d * (far / long), yaw);
        }
        far -= long;
        last = (w[1], yaw);
    }
    last
}

/// Pushes somebody out of the vehicles that are parked or coming.
fn out_of(cars: &[Vehicle], mut p: Vec2, radius: f32) -> Vec2 {
    for v in cars {
        if !v.on_road() {
            continue;
        }
        let (s, c) = v.yaw.sin_cos();
        let (ahead, side) = (Vec2::new(s, c), Vec2::new(c, -s));
        let (x, z) = ((p - v.pos).dot(side), (p - v.pos).dot(ahead));
        let half = v.half() + radius;
        let (dx, dz) = (half.x - x.abs(), half.y - z.abs());
        if dx > 0.0 && dz > 0.0 {
            p += if dx < dz { side * dx * x.signum() } else { ahead * dz * z.signum() };
        }
    }
    p
}

/// One step of somebody of the valley: walls, floors, vehicles and the shore. `dip` is how deep they go in the lake;
/// with 0 they do not go in.
#[allow(clippy::too_many_arguments)]
pub(super) fn stroll(world: &World, cars: &[Vehicle], pos: Vec2, y: f32, step: Vec2, radius: f32, dip: f32, dt: f32) -> (Vec2, f32) {
    let mut p = out_of(cars, world.settle(pos + step, radius, y), radius);
    let wet = |p: Vec2| lake_dist(p.x, p.y);
    if dip <= 0.0 && wet(p) < 1.02 && wet(p) < wet(pos) {
        p = pos;
    }
    let ground = amoeba_height(p.x, p.y);
    let y = if wet(p) < 1.0 { ground.max(-dip) } else { world.tread(p, y, dt).max(ground.min(y + 0.6)) };
    (p, y)
}

/// The same chance for the same moment and the same one, without anything to keep.
fn chance(a: f32, b: usize) -> f32 {
    ((a * 91.7 + b as f32 * 12.989).sin() * 43758.547).fract().abs()
}

/// How well a place is lit, from the night to a lamp.
fn lit(world: &World, p: Vec2) -> f32 {
    let lamp = |l: &crate::game::world::SpillLight| (1.0 - Vec2::new(l.pos.x, l.pos.z).distance(p) / l.radius.max(0.1)).max(0.0);
    (0.42 + world.spill_lights.iter().map(lamp).fold(0.0, f32::max) * 0.9).min(1.0)
}

impl AmoebaGame {
    /// Where somebody at `p` ends because of the vehicles of the police and the army.
    pub fn clear_of_vehicles(&self, p: Vec2, radius: f32) -> Vec2 {
        out_of(&self.convoy, p, radius)
    }

    /// How much a body shows by itself: 0 is not at all.
    fn shows(&self, body: Body) -> f32 {
        match body {
            Body::Alpha => {
                if self.layer == Layer::Nest {
                    return 0.0;
                }
                let size = [0.45, 0.65, 0.9, 1.1][(self.stage.clamp(1, 4) - 1) as usize];
                if lake_dist(self.pos.x, self.pos.y) < 1.0 {
                    // Under the water nobody sees it; the back out of it, little.
                    return if self.swim_y < -0.9 { 0.0 } else { size * 0.4 };
                }
                size * if self.vel.length() < 1.0 { 0.6 } else { 1.0 }
            }
            Body::Unit(i) => self.units.get(i).filter(|u| u.alive).map_or(0.0, |u| match u.kind {
                _ if lake_dist(u.pos.x, u.pos.y) < 1.0 => 0.2,
                UnitKind::Brute => 1.3,
                UnitKind::Abductor => 0.7,
                _ => 0.9,
            }),
            Body::Host(i) => match self.humans.get(i) {
                Some(Human { state: HumanState::Infected { mutated: true, .. }, .. }) => 1.0,
                // In disguise, only after giving itself away.
                Some(Human { state: HumanState::Infected { .. }, blown, .. }) if *blown > 0.0 => 0.9,
                _ => 0.0,
            },
        }
    }

    /// How fast somebody notices a body, in shares per second: distance, angle, light and what is in between.
    pub(super) fn notices(&self, world: &World, h: &Human, body: Body) -> f32 {
        let size = self.shows(body);
        let Some(feet) = self.body_feet(body).filter(|_| size > 0.0) else { return 0.0 };
        let way = Vec2::new(feet.x, feet.z) - h.pos;
        let d = way.length();
        let torch = h.role.armed() || h.role == HumanRole::Farmer && self.alert >= 25.0;
        let reach = SIGHT * if torch { 1.15 } else { 0.9 };
        if d > reach {
            return 0.0;
        }
        let front = way.normalize_or_zero().dot(Vec2::new(h.yaw.sin(), h.yaw.cos()));
        let angle = match front {
            f if f > 0.55 => 1.0,
            f if f > 0.0 => 0.45,
            // Behind the back, only the noise of what is close.
            _ if d < 3.5 => 0.35,
            _ => return 0.0,
        };
        let light = if torch && front > 0.85 && d < 17.0 { 1.0 } else { lit(world, Vec2::new(feet.x, feet.z)) };
        let near = 1.0 - d / (reach * (0.45 + 0.55 * light));
        if near <= 0.0 || !world.in_sight(Vec3::new(h.pos.x, h.y + 1.6, h.pos.y), feet + Vec3::Y * 0.6) {
            return 0.0;
        }
        size * angle * light * (0.35 + 2.6 * near)
    }

    /// Looks around: raises or lowers how sure they are, and says whom they see best.
    fn look(&mut self, world: &World, i: usize, gone: f32) {
        let h = self.humans[i];
        let mut best = (0.0f32, None);
        let mut see = |v: f32, b: Body| {
            if v > best.0 {
                best = (v, Some(b));
            }
        };
        see(self.notices(world, &h, Body::Alpha), Body::Alpha);
        for u in 0..self.units.len() {
            see(self.notices(world, &h, Body::Unit(u)), Body::Unit(u));
        }
        for j in 0..self.humans.len() {
            if j != i {
                see(self.notices(world, &h, Body::Host(j)), Body::Host(j));
            }
        }
        let wary = 1.0 + self.phase as u8 as f32 * 0.25;
        let me = &mut self.humans[i];
        match best {
            (v, Some(b)) => {
                me.aware = (me.aware + v * wary * gone).min(1.0);
                if me.aware >= 1.0 || me.foe.is_some() {
                    me.foe = Some(b);
                    if let Some(at) = self.body_feet(b) {
                        self.humans[i].last = Vec2::new(at.x, at.z);
                    }
                }
            }
            _ => {
                me.aware = (me.aware - 0.16 * gone).max(0.0);
                if me.aware < 0.35 {
                    me.foe = None;
                }
            }
        }
        let me = self.humans[i];
        if me.foe.is_some() && !me.alert_seen {
            self.humans[i].alert_seen = true;
            self.raise(if me.role.armed() { 5.0 } else { 2.5 });
        }
    }

    /// Somebody hears or feels a blow: they know at once.
    pub(super) fn startle(&mut self, at: Vec2, reach: f32, by: Body) {
        for h in &mut self.humans {
            if h.state == HumanState::Alive && h.pos.distance(at) < reach {
                h.aware = 1.0;
                h.last = at;
                h.foe = Some(by);
                h.think = h.think.min(0.1);
            }
        }
    }

    pub(super) fn update_people(&mut self, dt: f32, world: &World, nav: &mut Nav, ordnance: &mut Ordnance, sound: &mut Soundscape) {
        // The body under control gives itself away with each blow.
        if let Body::Host(i) = self.body() {
            if self.strike > 0.9 {
                if let Some(h) = self.humans.get_mut(i) {
                    h.blown = 6.0;
                }
            }
        }
        let center = self.focus();
        for i in 0..self.humans.len() {
            let h = &mut self.humans[i];
            h.fire_cd = (h.fire_cd - dt).max(0.0);
            h.blown = (h.blown - dt).max(0.0);
            h.stun = (h.stun - dt).max(0.0);
            h.think -= dt;
            let pace = if h.pos.distance(center) < CLOSE { 0.16 } else { 0.7 };
            let thinks = h.think <= 0.0;
            if thinks {
                h.think = pace;
            }
            match self.humans[i].state {
                HumanState::Infected { .. } if self.body() != Body::Host(i) => self.host_acts(dt, i, thinks, world, nav),
                HumanState::Alive if self.humans[i].stun > 0.0 => self.humans[i].speed = 0.0,
                HumanState::Alive => {
                    if thinks {
                        self.look(world, i, pace);
                    }
                    self.person_acts(dt, i, thinks, world, nav, ordnance, sound);
                }
                _ => {}
            }
        }
    }

    /// Walks somebody towards a place, by the streets and through the doors.
    #[allow(clippy::too_many_arguments)]
    fn walk(&mut self, i: usize, goal: Vec2, speed: f32, thinks: bool, world: &World, nav: &mut Nav, dt: f32) {
        let h = self.humans[i];
        // Only when it thinks: without a way, asking in every frame would look over the whole map each time.
        if thinks {
            let way = nav.steer_to(Vec3::new(h.pos.x, h.y, h.pos.y), Vec3::new(goal.x, amoeba_height(goal.x, goal.y).max(0.0), goal.y));
            if way != Vec2::ZERO {
                self.humans[i].steer = way;
            }
        }
        let steer = self.humans[i].steer;
        let (p, y) = stroll(world, &self.convoy, h.pos, h.y, steer * speed * dt, 0.42, 0.0, dt);
        let h = &mut self.humans[i];
        (h.pos, h.y) = (p, y);
        if steer != Vec2::ZERO {
            h.yaw = steer.x.atan2(steer.y);
        }
        h.speed = speed;
        h.phase += speed * 1.45 * dt;
    }

    #[allow(clippy::too_many_arguments)]
    fn person_acts(&mut self, dt: f32, i: usize, thinks: bool, world: &World, nav: &mut Nav, ordnance: &mut Ordnance, sound: &mut Soundscape) {
        let h = self.humans[i];
        let armed = h.role.armed() || h.role == HumanRole::Farmer && self.alert >= 25.0;
        // Whoever went down to the nest is out of reach.
        let down = |b: &Body| *b == Body::Alpha && self.layer == Layer::Nest;
        let foe = h.foe.filter(|b| !down(b)).and_then(|b| self.body_feet(b).map(|at| (b, at)));
        let Some((foe, at)) = foe else {
            self.humans[i].flight = 0.0;
            return self.goes_about(dt, i, armed, thinks, world, nav, ordnance);
        };
        let there = Vec2::new(at.x, at.z);
        if !armed {
            // Away, and to the phone if nobody stops them.
            let away = (h.pos - h.last).normalize_or(Vec2::Y);
            let edge = Vec2::splat(ARENA - 6.0);
            let goal = (h.pos + away * 16.0).clamp(-edge, edge);
            self.walk(i, goal, 4.6, thinks, world, nav, dt);
            self.humans[i].flight += dt;
            if h.flight < CALL && self.humans[i].flight >= CALL {
                self.raise(6.0);
                self.push_notice("A WITNESS CALLED THE POLICE");
            }
            return;
        }
        let d = there.distance(h.pos);
        let range = if h.role == HumanRole::Flamer { 9.5 } else { 23.0 };
        let eye = Vec3::new(h.pos.x, h.y + 1.45, h.pos.y);
        let mark = at + Vec3::Y * 0.7;
        let open = world.in_sight(eye, mark);
        if d > range * 0.85 || !open {
            self.walk(i, h.last, 3.7, thinks, world, nav, dt);
            return;
        }
        let me = &mut self.humans[i];
        me.yaw = (there - h.pos).x.atan2((there - h.pos).y);
        me.speed = 0.0;
        // Too close: a step back while it shoots.
        if d < 4.0 && h.role != HumanRole::Flamer {
            let back = (h.pos - there).normalize_or_zero() * 2.4 * dt;
            let (p, y) = stroll(world, &self.convoy, h.pos, h.y, back, 0.42, 0.0, dt);
            (self.humans[i].pos, self.humans[i].y) = (p, y);
        }
        if h.fire_cd > 0.0 {
            return;
        }
        let dir = (mark - eye).normalize_or_zero();
        let fire = h.role == HumanRole::Flamer;
        let (pause, damage) = match h.role {
            HumanRole::Flamer => (0.30, 7.5),
            HumanRole::Soldier => (0.42, 6.5),
            HumanRole::Police => (0.85, 11.0),
            _ => (1.6, 24.0),
        };
        self.humans[i].fire_cd = pause;
        let hit = if fire {
            for k in 1..=4 {
                ordnance.lick(eye + dir * (d * k as f32 * 0.25) - Vec3::Y * 0.3, 0.45 + 0.16 * k as f32);
            }
            sound.play(Sfx::Ignition, eye);
            true
        } else {
            sound.gunshot(h.role.weapon(), eye + dir * 0.6);
            ordnance.shell(eye + dir * 0.8, dir * 150.0, (d / 150.0).max(0.03), 0.22, [2.2, 1.7, 0.8]);
            self.knock(Knock::Shot { from: eye, dir, reach: d + 6.0 });
            chance(self.elapsed, i) < (1.05 - d / range * 0.6).clamp(0.15, 0.95)
        };
        if hit {
            self.hurt_body(foe, damage, fire);
        }
    }

    pub(super) fn hurt_body(&mut self, body: Body, damage: f32, fire: bool) {
        match body {
            Body::Alpha => self.hurt_alpha(damage, fire),
            Body::Unit(u) => self.hurt_unit(u, damage, fire),
            Body::Host(j) => {
                let damage = damage * self.exposure(fire);
                self.hurt_human(j, damage);
            }
        }
    }

    /// Nobody to run from nor to shoot at.
    #[allow(clippy::too_many_arguments)]
    fn goes_about(&mut self, dt: f32, i: usize, armed: bool, thinks: bool, world: &World, nav: &mut Nav, ordnance: &mut Ordnance) {
        let h = self.humans[i];
        let army = matches!(h.role, HumanRole::Soldier | HumanRole::Flamer);
        // What was half seen is looked at.
        if h.aware > 0.45 && armed && h.last.distance(h.pos) > 1.5 {
            return self.walk(i, h.last, 2.4, thinks, world, nav, dt);
        }
        // From one place to the next, with a while in each: a goal that never stops asks for a new way all the time.
        let turn = Vec2::from_angle((self.elapsed * 0.22 + i as f32 * 1.3).floor() * 1.9);
        let tunnel = self.tunnel_to_purge(h.pos);
        let goal = match tunnel {
            Some(t) if army || h.sent => {
                let t = self.tunnels[t];
                // They search closer and closer until somebody finds it.
                let doubt = if t.found { 0.0 } else { (26.0 - self.phase_time * if army { 0.55 } else { 0.22 }).max(3.5) };
                let post = if h.role == HumanRole::Flamer { 2.2 } else { 3.2 + (i % 3) as f32 };
                t.pos + turn * doubt.max(post)
            }
            _ if h.sent => TOWN_CENTER + turn * 9.0,
            _ => h.home + turn * 4.5,
        };
        if h.pos.distance(goal) > 1.8 {
            let speed = if army { 3.6 } else if h.sent { 2.9 } else { 1.5 };
            self.walk(i, goal, speed, thinks, world, nav, dt);
        } else {
            self.humans[i].speed = 0.0;
        }
        if let (true, Some(t)) = (army || h.sent, tunnel) {
            let t_pos = self.tunnels[t].pos;
            let d = t_pos.distance(h.pos);
            if !self.tunnels[t].found && d < 7.5 {
                self.tunnels[t].found = true;
                self.push_notice(if army { "THE ARMY FOUND A TUNNEL — KEEP THE FLAMETHROWERS AWAY" } else { "THE POLICE FOUND A TUNNEL — THEY WILL FREE YOUR PRISONERS" });
            }
            if h.role == HumanRole::Flamer && d < 5.0 {
                self.humans[i].yaw = (t_pos - h.pos).x.atan2((t_pos - h.pos).y);
                self.burn_tunnel(t, dt);
                if h.fire_cd <= 0.0 {
                    self.humans[i].fire_cd = 0.3;
                    ordnance.blaze(Vec3::new(t_pos.x, 0.4, t_pos.y), 0.75);
                    self.cue(Sfx::Ignition, Vec3::new(t_pos.x, 0.5, t_pos.y), false);
                }
            }
        }
    }

    /// Somebody of ours without the player inside: orders first, then hunger, then prey.
    fn host_acts(&mut self, dt: f32, i: usize, thinks: bool, world: &World, nav: &mut Nav) {
        let h = self.humans[i];
        let HumanState::Infected { covert, mutated, selected, order } = h.state else { return };
        let speed = if mutated { 6.2 } else { 3.4 };
        self.humans[i].speed = 0.0;
        let settle = |g: &mut Self, order: Option<Order>| g.humans[i].state = HumanState::Infected { covert, mutated, selected, order };
        let healthy = |g: &Self, j: usize| g.humans.get(j).is_some_and(|o| o.state == HumanState::Alive);
        let prey = match order {
            Some(Order::Attack(j) | Order::Capture(j)) if healthy(self, j) => Some(j),
            Some(Order::Attack(_) | Order::Capture(_)) => return settle(self, None),
            Some(Order::Move(goal)) => {
                if h.pos.distance(goal) > 1.3 {
                    return self.walk(i, goal, speed, thinks, world, nav, dt);
                }
                settle(self, None);
                // An infiltrator from the wall that got to the town does what it came for.
                if covert && goal == TOWN_CENTER {
                    self.erupt(i);
                }
                return;
            }
            Some(Order::Dig(goal)) => {
                if h.pos.distance(goal) > 1.6 {
                    return self.walk(i, goal, speed, thinks, world, nav, dt);
                }
                self.dig_asked = Some(goal);
                return settle(self, None);
            }
            Some(Order::Eat(id)) => {
                if !self.goes_to_eat(Body::Host(i), id, dt) {
                    match self.corpse_at(id).map(|k| self.corpses[k].pos) {
                        Some(at) => self.walk(i, Vec2::new(at.x, at.z), speed, thinks, world, nav, dt),
                        None => settle(self, None),
                    }
                }
                return;
            }
            None if mutated => (0..self.humans.len())
                .filter(|&j| self.humans[j].state == HumanState::Alive && self.humans[j].pos.distance(h.pos) < 18.0)
                .min_by(|&a, &b| self.humans[a].pos.distance(h.pos).total_cmp(&self.humans[b].pos.distance(h.pos))),
            None => None,
        };
        let Some(j) = prey else { return };
        let there = self.humans[j].pos;
        if there.distance(h.pos) > 1.6 {
            return self.walk(i, there, speed, thinks, world, nav, dt);
        }
        self.humans[i].yaw = (there - h.pos).x.atan2((there - h.pos).y);
        if h.fire_cd > 0.0 {
            return;
        }
        self.humans[i].fire_cd = 0.8;
        if covert {
            // A quiet touch from behind the disguise: one more of ours, and nobody knows.
            self.turn_human(j, true);
            return settle(self, None);
        }
        self.cue(Sfx::ZombieAttack, Vec3::new(there.x, h.y + 1.0, there.y), true);
        self.knock(Knock::Blow { at: Vec3::new(there.x, h.y + 1.1, there.y), radius: 1.1 });
        self.humans[j].hp -= 28.0 * self.fury();
        if self.humans[j].hp <= 0.0 {
            self.turn_human(j, false);
        }
    }

    /// Out of the disguise, in a cloud of spores.
    pub(super) fn erupt(&mut self, i: usize) {
        let Some(h) = self.humans.get_mut(i) else { return };
        let HumanState::Infected { covert: true, selected, .. } = h.state else { return };
        h.state = HumanState::Infected { covert: false, mutated: true, selected, order: None };
        h.hp = h.host_max();
        let (at, y) = (h.pos, h.y);
        self.puff_spores(at, 6.0, 8.0);
        self.raise(8.0);
        self.cue(Sfx::XenoAttack, Vec3::new(at.x, y + 1.0, at.y), true);
        self.startle(at, 9.0, Body::Host(i));
        self.push_notice("A HOST ERUPTED IN SPORES!");
    }

    pub(super) fn puff_spores(&mut self, pos: Vec2, radius: f32, life: f32) {
        if self.spores.len() < MAX_SPORES {
            self.spores.push(SporeCloud { pos, radius, life: life * if self.dna.flora { 1.4 } else { 1.0 } });
        }
    }

    pub(super) fn update_spores(&mut self, dt: f32) {
        for s in 0..self.spores.len() {
            self.spores[s].life -= dt;
            let cloud = self.spores[s];
            for i in 0..self.humans.len() {
                let h = &mut self.humans[i];
                // The army comes with masks, which hold most of it.
                if h.state == HumanState::Alive && h.pos.distance(cloud.pos) < cloud.radius {
                    h.hp -= if matches!(h.role, HumanRole::Soldier | HumanRole::Flamer) { 4.0 } else { 12.0 } * dt;
                    if h.hp <= 0.0 {
                        self.turn_human(i, false);
                    }
                }
            }
        }
        self.spores.retain(|s| s.life > 0.0);
    }

    pub(super) fn send(&mut self, v: Vehicle) {
        if self.convoy.len() < MAX_CONVOY {
            self.convoy.push(v);
        }
    }

    /// The vehicles come, park and let their people out one by one.
    pub(super) fn update_convoy(&mut self, dt: f32) {
        for k in 0..self.convoy.len() {
            let mut v = self.convoy[k];
            v.wait -= dt;
            if v.wait > 0.0 {
                self.convoy[k].wait = v.wait;
                continue;
            }
            let route = Vehicle::route(v.army);
            if !v.arrived() {
                // It slows down before its place and behind the one ahead.
                let ahead = self.convoy.iter().find(|o| {
                    o.army == v.army && o.along > v.along && o.along - v.along < v.half().y + o.half().y + 3.0 && o.pos.distance(v.pos) < 12.0
                });
                let want = if ahead.is_some() { 0.0 } else { ((v.stop - v.along) * 0.9).clamp(1.2, 13.0) };
                v.speed += (want - v.speed).clamp(-9.0 * dt, 5.0 * dt);
                let step = v.speed * dt;
                // Stuck behind one that has already parked: this is its place.
                if ahead.is_some_and(Vehicle::arrived) && v.speed < 0.05 {
                    v.stop = v.along;
                }
                v.along = (v.along + step).min(v.stop);
                (v.pos, v.yaw) = along(route, v.along);
                v.rolled += step;
                if v.arrived() {
                    v.speed = 0.0;
                    if !v.army {
                        // Across the road: nobody drives past.
                        v.across = true;
                        v.yaw += PI * 0.42;
                    }
                    v.wait = 0.5;
                }
            } else if v.crew != [0; 3] && self.humans.len() < MAX_HUMANS {
                let seat = v.crew.iter().position(|&n| n > 0).unwrap_or(0);
                v.crew[seat] -= 1;
                v.wait = 0.45;
                let left = v.crew.iter().sum::<u8>() as f32;
                let (s, c) = v.yaw.sin_cos();
                let side = if left as u32 % 2 == 0 { 1.0 } else { -1.0 };
                let p = v.pos + Vec2::new(c, -s) * side * (v.half().x + 0.7) + Vec2::new(s, c) * (left * 0.7 - 1.5);
                let role = [HumanRole::Police, HumanRole::Soldier, HumanRole::Flamer][seat];
                let mut h = Human::new(role, p, self.humans.len());
                (h.sent, h.alert_seen, h.yaw, h.home) = (true, true, v.yaw, TOWN_CENTER);
                self.humans.push(h);
            }
            self.convoy[k] = v;
        }
    }

    /// Vehicles of the police and the army, with their lights.
    pub(super) fn draw_convoy(&self, renderer: &mut Renderer) {
        for v in &self.convoy {
            if !v.on_road() {
                continue;
            }
            let y = amoeba_height(v.pos.x, v.pos.y).max(0.0);
            let at = Vec3::new(v.pos.x, y, v.pos.y);
            draw_vehicle(renderer, v.kind, at, v.yaw, v.rolled, v.lights, self.elapsed, v.windshield_broken);
            let ahead = Vec3::new(v.yaw.sin(), 0.0, v.yaw.cos());
            if v.across {
                // Barriers at both ends close the rest of the road.
                for side in [-1.0f32, 1.0] {
                    let p = at + ahead * side * (v.half().y + 1.5);
                    let m = Mat4::from_rotation_translation(Quat::from_rotation_y(v.yaw + PI * 0.5), p);
                    renderer.submit(MeshId::StripedBarrier, InstanceRaw::new(m, [1.0; 4]), p + Vec3::Y * 0.5, 1.6);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_moving_windshield_breaks_once_and_only_in_range() {
        let mut car = Vehicle::new(Ride::Patrol, false, 0.0, 0.8, [2, 0, 0]);
        car.pos = TOWN_CENTER;
        car.yaw = 1.2;
        let pos = Vec3::new(car.pos.x, 0.0, car.pos.y);
        let pane = car.kind.windshield(pos, car.yaw).unwrap();
        let n = pane.sides[0].cross(pane.sides[1]).normalize();
        let shot = |reach| Knock::Shot { from: pane.at + n * 4.0, dir: -n, reach };
        assert!(car.hit_glass(shot(3.0)).is_none());
        assert!(car.hit_glass(shot(5.0)).is_some());
        car.pos.x += 1.0;
        assert!(car.hit_glass(Knock::Blow { at: pane.at, radius: 3.0 }).is_none());
    }
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn nobody_sees_what_is_deep_in_the_lake_nor_a_host_that_behaves() {
        set_ground_profile(GroundProfile::Amoeba);
        let world = World::generate(MapId::Amoeba);
        let mut g = AmoebaGame::default();
        g.start(false);
        let mut h = g.humans[0];
        // In the open and in front, it is seen; behind the back and far, it is not
        g.pos = h.pos + Vec2::new(0.0, 7.0);
        g.vel = Vec2::new(4.0, 0.0);
        h.yaw = 0.0;
        assert!(g.notices(&world, &h, Body::Alpha) > 0.0);
        h.yaw = std::f32::consts::PI;
        assert_eq!(g.notices(&world, &h, Body::Alpha), 0.0);
        h.yaw = 0.0;
        // Under the water, right in front
        (g.pos, g.swim_y) = (LAKE, -3.0);
        (h.pos, h.y) = (LAKE - Vec2::new(0.0, 5.0), 0.0);
        assert_eq!(g.notices(&world, &h, Body::Alpha), 0.0);
        g.swim_y = -0.3;
        assert!(g.shows(Body::Alpha) > 0.0);
        // A host, until it gives itself away
        g.turn_human(1, true);
        h.pos = g.humans[1].pos - Vec2::new(0.0, 5.0);
        h.y = g.humans[1].y;
        assert_eq!(g.notices(&world, &h, Body::Host(1)), 0.0);
        g.humans[1].blown = 5.0;
        assert!(g.shows(Body::Host(1)) > 0.0);
    }
}
