//! The underground nest: tunnels, creep and the prisoners on its walls.

use super::*;

/// Seconds that each fate of the wall takes.
pub const INCUBATE: f32 = 13.0;
pub const INFILTRATE: f32 = 4.5;
pub const MAX_TUNNELS: usize = 5;

impl AmoebaGame {
    /// First unoccupied wall alcove (`0..MAX_WALL_SLOTS`).
    pub(super) fn free_wall_slot(&self) -> Option<usize> {
        (0..MAX_WALL_SLOTS).find(|&s| !self.humans.iter().any(|h| matches!(h.state, HumanState::Cocooned { slot, .. } if slot == s)))
    }

    /// Nearest tunnel mouth to `p`.
    pub(super) fn nearest_tunnel(&self, p: Vec2) -> Option<(usize, f32)> {
        self.tunnels.iter().enumerate().map(|(i, t)| (i, t.pos.distance(p))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// The mouth that the police and the army go for: one already found, or the closest. The first one, which leads to
    /// the Heart, is the last that they burn.
    pub(super) fn tunnel_to_purge(&self, p: Vec2) -> Option<usize> {
        let cost = |i: usize, t: &Tunnel| t.pos.distance(p) + if t.found { 0.0 } else { 60.0 } + if i == 0 && self.tunnels.len() > 1 { 90.0 } else { 0.0 };
        (0..self.tunnels.len()).min_by(|&a, &b| cost(a, &self.tunnels[a]).total_cmp(&cost(b, &self.tunnels[b])))
    }

    /// Digs the initial underground nest or adds a new surface tunnel mouth.
    pub fn dig_tunnel(&mut self, at: Vec2, sound: &mut Soundscape) -> bool {
        let first = !self.nest_built;
        let cost = if first { COST_NEST } else { COST_TUNNEL };
        if !first && self.tunnels.len() >= MAX_TUNNELS {
            self.push_notice("MAXIMUM 5 TUNNEL MOUTHS REACHED");
            return false;
        }
        if self.biomass < cost {
            self.push_notice(if first { "NEED 15 BIOMASS TO DIG UNDERGROUND NEST" } else { "NEED 18 BIOMASS TO DIG NEW TUNNEL MOUTH" });
            return false;
        }
        // Nobody digs under the water: the closest shore.
        let place = if lake_dist(at.x, at.y) < 1.05 { shore(at) } else { at };
        if self.tunnels.iter().any(|t| t.pos.distance(place) < 12.0) {
            self.push_notice("TOO CLOSE TO AN EXISTING TUNNEL MOUTH");
            return false;
        }
        self.biomass -= cost;
        self.nest_built = true;
        let label = if first {
            "LAKE NEST"
        } else if place.distance(BARN) < 18.0 {
            "BARN TUNNEL"
        } else if in_town(place) {
            "TOWN TUNNEL"
        } else {
            "VALLEY TUNNEL"
        };
        self.tunnels.push(Tunnel { pos: place, label, found: false, hp: TUNNEL_HP });
        self.creep.push(CreepPatch { pos: place, radius: 1.5, max_radius: 7.0 });
        sound.play(Sfx::Boom, Vec3::new(place.x, 0.0, place.y));
        self.push_notice(if first { "UNDERGROUND NEST BUILT! TAB: ENTER NEST | B: SPAWN UNITS" } else { "NEW TUNNEL MOUTH OPENED — CONNECTED TO UNDERGROUND NEST" });
        true
    }

    /// Glues human `h_idx` onto a free wall alcove inside the underground nest.
    pub fn cocoon_on_wall(&mut self, h_idx: usize, sound: &mut Soundscape) -> bool {
        let glued = self.glue(h_idx);
        if glued {
            sound.play(Sfx::XenoAttack, NEST_POS);
        }
        glued
    }

    pub(super) fn glue(&mut self, i: usize) -> bool {
        if i >= self.humans.len() {
            return false;
        }
        let Some(slot) = self.free_wall_slot() else {
            self.push_notice("ALL 8 NEST WALL SLOTS ARE FULL");
            return false;
        };
        let (at, yaw) = cocoon_slot(slot);
        let h = &mut self.humans[i];
        (h.pos, h.y, h.yaw) = (Vec2::new(at.x, at.z), at.y, yaw);
        h.state = HumanState::Cocooned { slot, mode: WallMode::Drain, timer: 0.0 };
        (h.foe, h.aware) = (None, 0.0);
        self.captured += 1;
        self.dna.human = true;
        self.raise(3.0);
        self.refresh_stage();
        self.push_notice("HUMAN GLUED TO NEST WALL! TAB TO INSPECT | B->6 CHANGE FATE");
        true
    }

    /// Cycles fate (`Drain` -> `Incubate` -> `Infiltrate`) for wall-cocooned humans.
    pub fn cycle_wall_mode(&mut self) {
        let mut switched = None;
        for h in &mut self.humans {
            if let HumanState::Cocooned { mode, timer, .. } = &mut h.state {
                *mode = mode.next();
                *timer = 0.0;
                switched = Some(*mode);
            }
        }
        let Some(m) = switched else { return self.push_notice("NO HUMANS GLUED TO THE NEST WALLS YET") };
        let mut msg = StackText::<96>::new();
        let _ = write!(msg, "WALL PRISONERS SET TO: {}", m.label());
        self.notice = msg;
        self.notice_timer = 3.5;
    }

    pub(super) fn update_nest_and_creep(&mut self, dt: f32) {
        for c in &mut self.creep {
            c.radius = (c.radius + 0.18 * dt).min(c.max_radius);
        }
        self.heat += dt;
        // Rest heals: on the creep, inside the nest, in the lake with aquatic DNA, and anywhere with that of the plants.
        let on_creep = self.layer == Layer::Nest || self.creep.iter().any(|c| c.pos.distance(self.pos) < c.radius);
        let in_lake = self.dna.aquatic && lake_dist(self.pos.x, self.pos.y) < 1.0;
        let rate = if on_creep { 5.0 } else { 0.0 } + if in_lake { 3.0 } else { 0.0 } + if self.dna.flora && self.heat > 4.0 { 1.2 } else { 0.0 };
        if self.hp > 0.0 {
            self.hp = (self.hp + rate * dt).min(self.max_hp);
        }

        let exit = self.nearest_tunnel(self.focus()).map_or(START, |(t, _)| self.tunnels[t].pos);
        for i in 0..self.humans.len() {
            let role = self.humans[i].role;
            let HumanState::Cocooned { mode, timer, .. } = &mut self.humans[i].state else { continue };
            *timer += dt;
            let (mode, time) = (*mode, *timer);
            match mode {
                WallMode::Drain => {
                    let gain = if role.armed() { 0.9 } else { 0.6 } * dt;
                    self.biomass += gain;
                    self.total_biomass += gain;
                }
                WallMode::Incubate if time >= INCUBATE => {
                    if let HumanState::Cocooned { timer, .. } = &mut self.humans[i].state {
                        *timer = 0.0;
                    }
                    if self.alive_units() >= self.swarm_cap() {
                        continue;
                    }
                    let kind = match role {
                        HumanRole::Soldier | HumanRole::Flamer => UnitKind::Brute,
                        HumanRole::Police => UnitKind::Abductor,
                        _ => UnitKind::Leaper,
                    };
                    self.add_unit(ChimeraUnit::new(kind, exit + Vec2::new(1.5, 0.8)));
                    self.cue(Sfx::XenoAttack, Vec3::new(exit.x, 0.5, exit.y), false);
                    self.push_notice("NEST WALL INCUBATED A NEW CHIMERA UNIT!");
                }
                WallMode::Infiltrate if time >= INFILTRATE => {
                    let h = &mut self.humans[i];
                    h.pos = exit + Vec2::new(0.0, 2.0);
                    h.y = amoeba_height(h.pos.x, h.pos.y).max(0.0);
                    h.hp = h.role.max_hp() * 1.3;
                    h.state = HumanState::Infected { covert: true, mutated: false, selected: true, order: Some(Order::Move(TOWN_CENTER)) };
                    self.turned += 1;
                    self.cue(Sfx::XenoAttack, Vec3::new(exit.x, 1.0, exit.y), false);
                }
                _ => {}
            }
        }
        self.police_at_the_mouth(dt);
    }

    /// The police that found a tunnel pull the prisoners out one by one.
    fn police_at_the_mouth(&mut self, dt: f32) {
        let at = self.tunnels.iter().find(|t| {
            t.found && self.humans.iter().any(|h| h.role == HumanRole::Police && h.sent && h.state == HumanState::Alive && h.foe.is_none() && h.pos.distance(t.pos) < 6.5)
        });
        let Some(mouth) = at.map(|t| t.pos).filter(|_| self.wall_victims() > 0) else {
            self.rescue = (self.rescue - dt * 0.5).max(0.0);
            return;
        };
        self.rescue += dt;
        if self.rescue < people::RESCUE {
            return;
        }
        self.rescue = 0.0;
        if let Some(h) = self.humans.iter_mut().find(|h| matches!(h.state, HumanState::Cocooned { .. })) {
            h.state = HumanState::Alive;
            h.hp = h.role.max_hp() * 0.6;
            h.pos = mouth + Vec2::new(1.6, 1.2);
            h.y = amoeba_height(h.pos.x, h.pos.y).max(0.0);
            self.freed += 1;
            self.raise(6.0);
            self.push_notice("THE POLICE PULLED A PRISONER OUT OF YOUR NEST");
        }
    }

    /// Fire in a tunnel mouth. The others fall; through the first one it gets to the Heart.
    pub(super) fn burn_tunnel(&mut self, t: usize, dt: f32) {
        let k = if self.dna.fireproof { 0.55 } else { 1.0 };
        self.tunnels[t].hp = (self.tunnels[t].hp - 9.0 * k * dt).max(0.0);
        if self.tunnels[t].hp > 0.0 {
            return;
        }
        if t > 0 {
            let at = self.tunnels.remove(t).pos;
            self.creep.retain(|c| c.pos.distance(at) > 1.0);
            self.cue(Sfx::Boom, Vec3::new(at.x, 0.0, at.y), false);
            self.push_notice("A TUNNEL MOUTH WAS PURGED");
        } else {
            self.heart_hp = (self.heart_hp - 11.0 * k * dt).max(0.0);
        }
    }
}

/// Closest dry ground to a place in the lake.
fn shore(p: Vec2) -> Vec2 {
    let out = (p - LAKE).normalize_or((BARN - LAKE).normalize_or(Vec2::X));
    let mut far = p.distance(LAKE);
    while lake_dist(LAKE.x + out.x * far, LAKE.y + out.y * far) < 1.08 && far < ARENA * 2.0 {
        far += 0.5;
    }
    LAKE + out * far
}

/// Whether a place is among the houses of the town.
pub fn in_town(p: Vec2) -> bool {
    CIVILIANS.iter().filter(|c| c.distance(p) < 30.0).count() >= 3
}
