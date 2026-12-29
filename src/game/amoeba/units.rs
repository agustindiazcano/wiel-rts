//! The strains of the swarm: how they are made and what each one does by itself or when told to.

use super::people::stroll;
use super::*;
use crate::game::models::amoeba_farm::HALF;
use crate::game::world::amoeba::Window;
use crate::game::nav::Nav;

/// Meters from the body under control where they think at full pace.
const CLOSE: f32 = 60.0;
/// Share of its health under which a strain looks for something to eat, and the calm seconds that it needs.
const HUNGRY: f32 = 0.55;
const CALM: f32 = 3.0;

impl UnitKind {
    /// Meters at which each strain sees prey by itself.
    fn sense(self) -> f32 {
        match self {
            Self::Leaper => 20.0,
            Self::Abductor => 26.0,
            Self::Spitter => 18.0,
            Self::Brute => 22.0,
        }
    }

    /// Meters from which it strikes.
    pub fn reach(self) -> f32 {
        match self {
            Self::Spitter => 12.0,
            Self::Brute => 2.7,
            _ => 2.1,
        }
    }

    pub fn damage(self) -> f32 {
        match self {
            Self::Leaper => 20.0,
            Self::Abductor => 16.0,
            Self::Spitter => 14.0,
            Self::Brute => 40.0,
        }
    }
}

impl AmoebaGame {
    /// How much harder everybody of the swarm hits, by the DNA.
    pub fn fury(&self) -> f32 {
        if self.dna.beast { 1.3 } else { 1.0 }
    }

    /// Most units at once.
    pub fn swarm_cap(&self) -> usize {
        (10 + if self.dna.human { 10 } else { 0 } + self.wall_victims() * 2).min(MAX_UNITS)
    }

    pub fn unlocked(&self, kind: UnitKind) -> bool {
        match kind {
            UnitKind::Leaper => self.dna.frog || self.dna.aquatic,
            UnitKind::Abductor => self.dna.insect || self.dna.beast || self.dna.human,
            UnitKind::Spitter => self.dna.flora,
            UnitKind::Brute => self.dna.beast,
        }
    }

    /// Puts a new unit in the valley, in the place of a dead one if there is any.
    pub(super) fn add_unit(&mut self, unit: ChimeraUnit) {
        self.raised += 1;
        // The body under control and the orders point at units by index: a dead one can be replaced, not removed.
        let grave = (0..self.units.len()).find(|&i| !self.units[i].alive);
        match grave {
            Some(i) => self.units[i] = unit,
            None if self.units.len() < MAX_UNITS => self.units.push(unit),
            None => {}
        }
    }

    /// Spawns a chimera unit at the tunnel mouth closest to the player.
    pub fn spawn_unit(&mut self, kind: UnitKind, sound: &mut Soundscape) -> bool {
        if !self.nest_built {
            self.push_notice("DIG YOUR UNDERGROUND NEST FIRST (N)");
            return false;
        }
        if !self.unlocked(kind) {
            self.push_notice(match kind {
                UnitKind::Leaper => "EAT FISH OR FROGS FIRST (AQUATIC/FROG DNA)",
                UnitKind::Abductor => "EAT INSECTS OR THE FARM DOG FIRST (INSECT/BEAST DNA)",
                UnitKind::Spitter => "ABSORB LAKE PLANTS FIRST (FLORA DNA)",
                UnitKind::Brute => "DEVOUR COWS OR THE DOG FIRST (BEAST DNA)",
            });
            return false;
        }
        if self.biomass < kind.cost() {
            self.push_notice("NOT ENOUGH BIOMASS TO INCUBATE THIS STRAIN");
            return false;
        }
        if self.alive_units() >= self.swarm_cap() {
            self.push_notice("HIVE CAP REACHED — ABDUCT MORE HUMANS TO EXPAND");
            return false;
        }
        self.biomass -= kind.cost();
        let mouth = self.nearest_tunnel(self.focus()).map_or(self.pos, |(t, _)| self.tunnels[t].pos);
        let at = mouth + Vec2::from_angle(self.elapsed * 3.1) * 2.2;
        self.add_unit(ChimeraUnit { yaw: self.yaw, selected: true, ..ChimeraUnit::new(kind, at) });
        sound.play(Sfx::XenoAttack, Vec3::new(at.x, 0.5, at.y));
        self.push_notice(match kind {
            UnitKind::Leaper => "INCUBATED AMPHIBIOUS LEAPER",
            UnitKind::Abductor => "INCUBATED ABDUCTOR STALKER (CAPTURES HUMANS ALIVE)",
            UnitKind::Spitter => "INCUBATED SPORE SPITTER",
            UnitKind::Brute => "INCUBATED CHIMERA BRUTE",
        });
        true
    }

    /// Eats if the corpse is at hand. False while there is a way to go.
    pub(super) fn goes_to_eat(&mut self, body: Body, id: u32, dt: f32) -> bool {
        self.eat_corpse(body, id, dt)
    }

    pub(super) fn update_units(&mut self, dt: f32, world: &World, nav: &mut Nav) {
        let center = self.focus();
        for i in 0..self.units.len() {
            if !self.units[i].alive {
                continue;
            }
            let u = &mut self.units[i];
            u.attack_cd = (u.attack_cd - dt).max(0.0);
            u.heat += dt;
            u.think -= dt;
            if self.body() == Body::Unit(i) {
                self.units[i].leap = None;
                continue;
            }
            let pace = if self.units[i].pos.distance(center) < CLOSE { 0.22 } else { 0.8 };
            let thinks = self.units[i].think <= 0.0;
            if thinks {
                self.units[i].think = pace;
            }
            if self.flies(i, dt) {
                continue;
            }
            // On the creep of the nest they heal slowly.
            let u = self.units[i];
            if u.heat > CALM && self.creep.iter().any(|c| c.pos.distance(u.pos) < c.radius) {
                self.units[i].hp = (u.hp + 2.5 * dt).min(u.kind.max_hp());
            }
            if let Some(h) = u.carrying {
                self.hauls(i, h, thinks, world, nav, dt);
            } else if u.order.is_some() {
                self.obeys(i, thinks, world, nav, dt);
            } else {
                self.prowls(i, thinks, world, nav, dt);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn strides(&mut self, i: usize, goal: Vec3, speed: f32, thinks: bool, world: &World, nav: &mut Nav, dt: f32) {
        let u = self.units[i];
        let feet = Vec3::new(u.pos.x, u.y, u.pos.y);
        if thinks || u.steer == Vec2::ZERO {
            let way = nav.steer_to(feet, goal);
            if way != Vec2::ZERO {
                self.units[i].steer = way;
            }
        }
        let steer = self.units[i].steer;
        // Leapers dive; the rest swims at the surface. All of them are slower, but for the leaper.
        let wet = lake_dist(u.pos.x, u.pos.y) < 1.0;
        let (dip, slow) = if u.kind == UnitKind::Leaper { (1.6, 1.15) } else { (0.25, 0.6) };
        let speed = speed * if wet { slow } else { 1.0 };
        let radius = if u.kind == UnitKind::Brute { 0.6 } else { 0.42 };
        let (mut p, y) = stroll(world, &self.convoy, u.pos, u.y, steer * speed * dt, radius, dip, dt);
        // They do not stand inside each other.
        for (j, o) in self.units.iter().enumerate() {
            let gap = p - o.pos;
            if j != i && o.alive && (o.y - y).abs() < 1.5 && gap.length_squared() < 0.9 {
                p += gap.normalize_or(Vec2::from_angle(i as f32)) * 0.8 * dt;
            }
        }
        let u = &mut self.units[i];
        (u.pos, u.y) = (p, y);
        if steer != Vec2::ZERO {
            u.yaw = steer.x.atan2(steer.y);
        }
        u.phase += speed * 1.5 * dt;
    }

    fn healthy(&self, h: usize) -> bool {
        self.humans.get(h).is_some_and(|h| h.state == HumanState::Alive)
    }

    /// Orders win over instincts.
    fn obeys(&mut self, i: usize, thinks: bool, world: &World, nav: &mut Nav, dt: f32) {
        let u = self.units[i];
        let speed = u.kind.speed();
        let ground = |p: Vec2| Vec3::new(p.x, amoeba_height(p.x, p.y).max(-0.25), p.y);
        match u.order {
            Some(Order::Move(goal)) if u.pos.distance(goal) > 1.4 => self.strides(i, ground(goal), speed, thinks, world, nav, dt),
            Some(Order::Dig(goal)) if u.pos.distance(goal) > 1.6 => self.strides(i, ground(goal), speed, thinks, world, nav, dt),
            Some(Order::Dig(goal)) => {
                self.dig_asked = Some(goal);
                self.units[i].order = None;
            }
            Some(Order::Attack(h)) if self.healthy(h) => self.hunts(i, h, false, thinks, world, nav, dt),
            Some(Order::Capture(h)) if self.healthy(h) => self.hunts(i, h, true, thinks, world, nav, dt),
            Some(Order::Eat(id)) => match self.corpse_at(id) {
                Some(k) => {
                    let at = self.corpses[k].pos;
                    if !self.goes_to_eat(Body::Unit(i), id, dt) {
                        self.strides(i, at, speed, thinks, world, nav, dt);
                    }
                }
                None => self.units[i].order = None,
            },
            _ => self.units[i].order = None,
        }
    }

    /// Without orders: eat when hurt and in peace, and otherwise the prey that its kind likes.
    fn prowls(&mut self, i: usize, thinks: bool, world: &World, nav: &mut Nav, dt: f32) {
        let u = self.units[i];
        let feet = Vec3::new(u.pos.x, u.y, u.pos.y);
        if u.heat < CALM {
            self.units[i].meal = None;
        } else if thinks && u.meal.is_none() && u.hp < u.kind.max_hp() * HUNGRY {
            self.units[i].meal = self.nearest_corpse(feet, 45.0).map(|(id, _)| id);
        }
        if let Some(id) = self.units[i].meal {
            // Until it is whole again, not only over the limit.
            match self.corpse_at(id) {
                Some(k) if u.hp < u.kind.max_hp() * 0.98 => {
                    let at = self.corpses[k].pos;
                    if !self.goes_to_eat(Body::Unit(i), id, dt) {
                        self.strides(i, at, u.kind.speed(), thinks, world, nav, dt);
                    }
                    return;
                }
                _ => self.units[i].meal = None,
            }
        }
        if thinks || u.target.is_some_and(|h| !self.healthy(h)) {
            self.units[i].target = self.picks(&u);
        }
        if let Some(h) = self.units[i].target {
            self.hunts(i, h, u.capture_mode, thinks, world, nav, dt);
        }
    }

    /// The prey of each strain: the abductor wants whoever is alone, the brute whoever shoots, the others the closest.
    fn picks(&self, u: &ChimeraUnit) -> Option<usize> {
        let sense = u.kind.sense();
        let mut best = (f32::INFINITY, None);
        for (j, h) in self.humans.iter().enumerate() {
            let d = h.pos.distance(u.pos);
            if h.state != HumanState::Alive || d > sense {
                continue;
            }
            let mut cost = d;
            match u.kind {
                UnitKind::Abductor => {
                    let guards = self.humans.iter().filter(|o| o.state == HumanState::Alive && o.role.armed() && o.pos.distance(h.pos) < 12.0).count();
                    cost += guards as f32 * 14.0;
                }
                UnitKind::Brute if h.role.armed() => cost -= 8.0,
                _ => {}
            }
            // They do not all go for the same one.
            cost += self.units.iter().filter(|o| o.alive && o.target == Some(j)).count() as f32 * 2.0;
            if cost < best.0 {
                best = (cost, Some(j));
            }
        }
        best.1
    }

    /// Goes for somebody with the tactics of its strain.
    #[allow(clippy::too_many_arguments)]
    fn hunts(&mut self, i: usize, h: usize, alive: bool, thinks: bool, world: &World, nav: &mut Nav, dt: f32) {
        let (u, prey) = (self.units[i], self.humans[h]);
        let there = Vec3::new(prey.pos.x, prey.y, prey.pos.y);
        let d = prey.pos.distance(u.pos);
        let level = (prey.y - u.y).abs() < 1.6;
        let speed = u.kind.speed();
        let grabs = alive && u.kind != UnitKind::Spitter && self.nest_built && self.free_wall_slot().is_some();
        match u.kind {
            // It keeps its distance and shoots only at what it sees.
            UnitKind::Spitter => {
                let open = world.in_sight(Vec3::new(u.pos.x, u.y + 1.2, u.pos.y), there + Vec3::Y);
                if d < 6.0 && open {
                    let back = u.pos + (u.pos - prey.pos).normalize_or(Vec2::Y) * 6.0;
                    self.strides(i, Vec3::new(back.x, u.y, back.y), speed, thinks, world, nav, dt);
                } else if d > UnitKind::Spitter.reach() * 0.9 || !open {
                    return self.strides(i, there, speed, thinks, world, nav, dt);
                }
                self.units[i].yaw = (prey.pos - u.pos).x.atan2((prey.pos - u.pos).y);
                if self.units[i].attack_cd <= 0.0 {
                    self.units[i].attack_cd = 2.6;
                    self.puff_spores(prey.pos, 4.2, 6.0);
                    self.cue(Sfx::XenoIdle, Vec3::new(u.pos.x, u.y + 1.2, u.pos.y), false);
                    self.knock(Knock::Blow { at: there + Vec3::Y * 1.2, radius: 1.6 });
                    self.wounds(i, h, UnitKind::Spitter.damage());
                }
                return;
            }
            // Out of the dark over its prey: through a window if the prey is inside.
            UnitKind::Leaper if u.attack_cd <= 0.0 && d > 2.6 && thinks => {
                if let Some((to, glass)) = window_to(world, Vec3::new(u.pos.x, u.y, u.pos.y), there, 9.0) {
                    return self.leaps(i, to, glass);
                }
                let far = if self.dna.frog { 9.0 } else { 6.5 };
                if d < far && level && world.in_sight(Vec3::new(u.pos.x, u.y + 0.8, u.pos.y), there + Vec3::Y * 0.8) {
                    let short = prey.pos - (prey.pos - u.pos).normalize_or_zero() * 1.1;
                    return self.leaps(i, Vec3::new(short.x, prey.y, short.y), None);
                }
            }
            // It goes through the glass of the ground floor as if it was not there.
            UnitKind::Brute if u.attack_cd <= 0.0 && thinks => {
                if let Some((to, glass)) = window_to(world, Vec3::new(u.pos.x, u.y, u.pos.y), there, 4.5).filter(|_| prey.y < 1.5) {
                    return self.leaps(i, to, glass);
                }
            }
            _ => {}
        }
        if d > u.kind.reach() * 0.85 || !level {
            // The brute charges the last meters; the abductor goes around towards the back.
            let charge = u.kind == UnitKind::Brute && d < 13.0 && u.heat < 20.0;
            let back = prey.pos - Vec2::new(prey.yaw.sin(), prey.yaw.cos()) * 1.4;
            let goal = if u.kind == UnitKind::Abductor && d > 3.0 && prey.foe.is_none() { Vec3::new(back.x, prey.y, back.y) } else { there };
            return self.strides(i, goal, speed * if charge { 1.7 } else { 1.0 }, thinks, world, nav, dt);
        }
        self.units[i].yaw = (prey.pos - u.pos).x.atan2((prey.pos - u.pos).y);
        if u.attack_cd > 0.0 {
            return;
        }
        self.units[i].attack_cd = if u.kind == UnitKind::Brute { 1.2 } else { 0.8 };
        let chest = there + Vec3::Y * 1.1;
        self.cue(if u.kind == UnitKind::Brute { Sfx::BeastAttack } else { Sfx::XenoAttack }, chest, true);
        // Its blows reach the glass around.
        self.knock(Knock::Blow { at: chest, radius: if u.kind == UnitKind::Brute { 2.6 } else { 1.2 } });
        if grabs {
            self.humans[h].state = HumanState::Grabbed(Some(i));
            self.units[i].carrying = Some(h);
            self.raise(2.0);
            return;
        }
        if u.kind == UnitKind::Brute {
            // Everybody around is thrown back.
            for j in 0..self.humans.len() {
                let gap = self.humans[j].pos - prey.pos;
                if j != h && self.healthy(j) && gap.length() < 2.4 {
                    (self.humans[j].pos, _) = stroll(world, &self.convoy, self.humans[j].pos, self.humans[j].y, gap.normalize_or(Vec2::X) * 1.2, 0.42, 0.0, dt);
                    self.humans[j].stun = 0.9;
                    self.wounds(i, j, u.kind.damage() * 0.4);
                }
            }
        }
        self.wounds(i, h, u.kind.damage());
    }

    fn wounds(&mut self, i: usize, h: usize, points: f32) {
        let at = self.humans[h].pos;
        self.raise(1.2);
        self.hurt_human(h, points * self.fury());
        self.startle(at, 7.0, Body::Unit(i));
    }

    /// Drags a prisoner to the closest mouth and glues them to the wall.
    #[allow(clippy::too_many_arguments)]
    fn hauls(&mut self, i: usize, h: usize, thinks: bool, world: &World, nav: &mut Nav, dt: f32) {
        let u = self.units[i];
        let held = self.humans.get(h).is_some_and(|p| p.state == HumanState::Grabbed(Some(i)));
        let Some((t, d)) = self.nearest_tunnel(u.pos).filter(|_| held) else {
            self.units[i].carrying = None;
            return;
        };
        let mouth = self.tunnels[t].pos;
        self.strides(i, Vec3::new(mouth.x, amoeba_height(mouth.x, mouth.y).max(0.0), mouth.y), u.kind.speed() * 0.78, thinks, world, nav, dt);
        let u = self.units[i];
        let p = &mut self.humans[h];
        p.pos = u.pos - Vec2::new(u.yaw.sin(), u.yaw.cos()) * 0.9;
        (p.y, p.yaw) = (u.y, u.yaw);
        if d < 2.8 {
            self.units[i].carrying = None;
            if !self.glue(h) {
                self.hurt_human(h, f32::INFINITY);
            }
            if matches!(self.units[i].order, Some(Order::Capture(_))) {
                self.units[i].order = None;
            }
        }
    }

    fn leaps(&mut self, i: usize, to: Vec3, glass: Option<Vec3>) {
        let u = &mut self.units[i];
        let from = Vec3::new(u.pos.x, u.y, u.pos.y);
        u.leap = Some(Leap { from, to, t: 0.0, glass });
        u.yaw = (to.x - from.x).atan2(to.z - from.z);
        self.cue(Sfx::XenoAttack, from + Vec3::Y, false);
    }

    /// In the middle of a jump: true while it lasts.
    fn flies(&mut self, i: usize, dt: f32) -> bool {
        let Some(mut l) = self.units[i].leap else { return false };
        let long = l.from.distance(l.to).max(1.0);
        l.t = (l.t + dt * 11.0 / long).min(1.0);
        let at = l.from.lerp(l.to, l.t) + Vec3::Y * (l.t * (1.0 - l.t) * long * 0.7);
        if let Some(g) = l.glass {
            let done = (g - l.from).dot(l.to - l.from) / (l.to - l.from).length_squared().max(0.01);
            if l.t >= done.clamp(0.0, 1.0) {
                self.knock(Knock::Blow { at: g, radius: 1.8 });
                self.cue(Sfx::Glass, g, false);
                l.glass = None;
            }
        }
        let u = &mut self.units[i];
        (u.pos, u.y) = (Vec2::new(at.x, at.z), at.y);
        u.phase += 9.0 * dt;
        u.leap = (l.t < 1.0).then_some(l);
        if l.t < 1.0 {
            return true;
        }
        u.y = l.to.y;
        u.attack_cd = 0.9;
        // It lands on whoever is there.
        let (p, y, kind) = (u.pos, u.y, u.kind);
        let under = (0..self.humans.len()).find(|&j| self.healthy(j) && self.humans[j].pos.distance(p) < 2.2 && (self.humans[j].y - y).abs() < 1.6);
        if let Some(j) = under {
            self.humans[j].stun = 1.4;
            self.cue(Sfx::HitFlesh, Vec3::new(p.x, y + 0.8, p.y), true);
            self.wounds(i, j, kind.damage() * 1.4);
        }
        true
    }
}

/// Where to land to get in through a window, whole or broken, next to prey that is inside, and its glass if it is whole.
pub(super) fn window_to(world: &World, from: Vec3, prey: Vec3, far: f32) -> Option<(Vec3, Option<Vec3>)> {
    let barn = |p: Vec3| (p.x - BARN.x).abs() < HALF.x && (p.z - BARN.y).abs() < HALF.z;
    let indoors = |p: Vec3| barn(p) || world.town.as_ref().is_some_and(|t| t.inside(p).is_some());
    if !indoors(prey) || indoors(from) {
        return None;
    }
    // The one of the storey of the prey.
    let by = Vec3::new(from.x, prey.y + 1.4, from.z);
    let fits = |w: &Window| {
        let out = Vec3::new(w.out.x, 0.0, w.out.y);
        (w.inside.y - prey.y).abs() < 1.6 && (from - w.at).dot(out) > 0.0 && (prey - w.at).dot(out) < 0.0 && from.distance(w.inside) < far && prey.distance(w.inside) < 14.0
    };
    let whole = world.closest_window(by, far, false).filter(fits);
    let open = world.closest_window(by, far, true).filter(fits);
    let w = match (whole, open) {
        (Some(a), Some(b)) => if a.at.distance_squared(by) < b.at.distance_squared(by) { a } else { b },
        (a, b) => a.or(b)?,
    };
    Some((w.inside, (!w.broken).then_some(w.at)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn a_brute_goes_in_through_a_window_and_breaks_it() {
        set_ground_profile(GroundProfile::Amoeba);
        let mut world = World::generate(MapId::Amoeba);
        let mut nav = Nav::new(&world);
        let mut g = AmoebaGame::default();
        g.start(false);
        let w = world.closest_window(Vec3::new(BARN.x + HALF.x + 1.0, 1.0, BARN.y), 6.0, false).unwrap();
        g.humans.truncate(1);
        g.humans[0].pos = Vec2::new(w.inside.x - 1.5, w.inside.z);
        g.humans[0].y = w.inside.y;
        let mut u = ChimeraUnit::new(UnitKind::Brute, Vec2::new(w.outside.x + 0.6, w.outside.z));
        u.order = Some(Order::Attack(0));
        g.add_unit(u);
        for _ in 0..60 {
            nav.begin_frame();
            g.update_units(0.05, &world, &mut nav);
            for k in g.knocks.drain(..) {
                if let Knock::Blow { at, radius } = k {
                    world.blast_windows(at, radius, |_| {});
                }
            }
        }
        assert_eq!(world.closest_window(w.at, 0.1, true).map(|o| o.at), Some(w.at));
        assert!(g.units[0].pos.x < w.at.x && g.humans[0].hp < HumanRole::Farmer.max_hp(), "{:?}", g.units[0]);
    }
}
