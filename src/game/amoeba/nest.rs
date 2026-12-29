//! The underground nest: tunnels, creep and the prisoners on its walls.

use super::*;

impl AmoebaGame {
    /// First unoccupied wall alcove (`0..MAX_WALL_SLOTS`).
    pub(super) fn free_wall_slot(&self) -> Option<usize> {
        (0..MAX_WALL_SLOTS).find(|&s| {
            !self
                .humans
                .iter()
                .any(|h| matches!(h.state, HumanState::Cocooned { slot, .. } if slot == s))
        })
    }

    /// Nearest tunnel mouth to `p`.
    pub(super) fn nearest_tunnel(&self, p: Vec2) -> Option<(usize, f32)> {
        self.tunnels
            .iter()
            .enumerate()
            .map(|(i, t)| (i, t.pos.distance(p)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Digs the initial underground nest or adds a new surface tunnel mouth.
    pub fn dig_tunnel(&mut self, at: Vec2, sound: &mut Soundscape) -> bool {
        if !self.nest_built {
            if self.biomass < COST_NEST {
                self.push_notice("NEED 15 BIOMASS TO DIG UNDERGROUND NEST");
                return false;
            }
            self.biomass -= COST_NEST;
            self.nest_built = true;
            let place = if lake_dist(at.x, at.y) < 0.85 {
                LAKE + (BARN - LAKE).normalize_or(Vec2::X) * 23.5
            } else {
                at
            };
            self.tunnels.push(Tunnel { pos: place, label: "LAKE NEST" });
            self.creep.push(CreepPatch { pos: place, radius: 1.5, max_radius: 7.0 });
            sound.play(Sfx::Boom, Vec3::new(place.x, 0.0, place.y));
            self.push_notice("UNDERGROUND NEST BUILT! TAB: ENTER NEST | B: SPAWN UNITS");
            return true;
        }
        if self.tunnels.len() >= 5 {
            self.push_notice("MAXIMUM 5 TUNNEL MOUTHS REACHED");
            return false;
        }
        if self.biomass < COST_TUNNEL {
            self.push_notice("NEED 18 BIOMASS TO DIG NEW TUNNEL MOUTH");
            return false;
        }
        if self.tunnels.iter().any(|t| t.pos.distance(at) < 12.0) {
            self.push_notice("TOO CLOSE TO AN EXISTING TUNNEL MOUTH");
            return false;
        }
        self.biomass -= COST_TUNNEL;
        let label = if at.distance(BARN) < 15.0 {
            "BARN TUNNEL"
        } else if at.y > 28.0 {
            "TOWN TUNNEL"
        } else {
            "VALLEY TUNNEL"
        };
        self.tunnels.push(Tunnel { pos: at, label });
        self.creep.push(CreepPatch { pos: at, radius: 1.4, max_radius: 6.5 });
        sound.play(Sfx::Boom, Vec3::new(at.x, 0.0, at.y));
        self.push_notice("NEW TUNNEL MOUTH OPENED — CONNECTED TO UNDERGROUND NEST");
        true
    }

    /// Glues human `h_idx` onto a free wall alcove inside the underground nest.
    pub fn cocoon_on_wall(&mut self, h_idx: usize, sound: &mut Soundscape) -> bool {
        let Some(slot) = self.free_wall_slot() else {
            self.push_notice("ALL 8 NEST WALL SLOTS ARE FULL");
            return false;
        };
        if let Some(h) = self.humans.get_mut(h_idx) {
            let (slot_pos, slot_yaw) = cocoon_slot(slot);
            h.pos = Vec2::new(slot_pos.x, slot_pos.z);
            h.yaw = slot_yaw;
            h.state = HumanState::Cocooned { slot, mode: WallMode::Drain, timer: 0.0 };
            self.dna.human = true;
            self.alert = (self.alert + 4.0).min(100.0);
            self.refresh_stage();
            sound.play(Sfx::XenoAttack, slot_pos);
            self.push_notice("HUMAN GLUED TO NEST WALL! TAB TO INSPECT | B->6 CHANGE FATE");
            true
        } else {
            false
        }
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
        if let Some(m) = switched {
            let mut msg = StackText::<96>::new();
            let _ = write!(msg, "WALL PRISONERS SET TO: {}", m.label());
            self.notice = msg;
            self.notice_timer = 3.5;
        } else {
            self.push_notice("NO HUMANS GLUED TO THE NEST WALLS YET");
        }
    }

    pub(super) fn update_nest_and_creep(&mut self, dt: f32, sound: &mut Soundscape) {
        // Slowly expand creep patches around tunnels
        for c in &mut self.creep {
            c.radius = (c.radius + 0.18 * dt).min(c.max_radius);
        }
        // Passive regen on creep or inside nest
        let on_creep = self.layer == Layer::Nest || self.creep.iter().any(|c| c.pos.distance(self.pos) < c.radius);
        if on_creep && self.hp < self.max_hp {
            self.hp = (self.hp + 5.0 * dt).min(self.max_hp);
        }

        // Process abducted humans glued to the cavern walls (fixed stack buffer: 0 heap allocs)
        let mut to_spawn = [(UnitKind::Leaper, Vec2::ZERO); MAX_WALL_SLOTS];
        let mut spawn_n = 0usize;
        let exit = self.tunnels.last().map(|t| t.pos).unwrap_or(START);
        for h in &mut self.humans {
            let HumanState::Cocooned { mode, timer, .. } = &mut h.state else { continue };
            *timer += dt;
            match *mode {
                WallMode::Drain => {
                    let rate = if h.role.armed() { 2.8 } else { 2.2 };
                    self.biomass += rate * dt;
                    self.total_biomass += rate * dt;
                }
                WallMode::Incubate => {
                    if *timer >= 13.0 {
                        *timer = 0.0;
                        let kind = match h.role {
                            HumanRole::Soldier | HumanRole::Flamer => UnitKind::Brute,
                            HumanRole::Police => UnitKind::Abductor,
                            _ => UnitKind::Leaper,
                        };
                        if spawn_n < MAX_WALL_SLOTS {
                            to_spawn[spawn_n] = (kind, exit + Vec2::new(1.5, 0.8));
                            spawn_n += 1;
                        }
                    }
                }
                WallMode::Infiltrate => {
                    if *timer >= 4.5 {
                        // Release host back onto the surface as a covert infected infiltrator!
                        h.pos = exit + Vec2::new(0.0, 2.0);
                        h.hp = h.role.max_hp() * 1.3;
                        h.state = HumanState::Infected {
                            covert: true,
                            mutated: false,
                            selected: true,
                            order: Some(TOWN_CENTER),
                        };
                        sound.play(Sfx::XenoAttack, Vec3::new(h.pos.x, 1.0, h.pos.y));
                    }
                }
            }
        }
        for &(kind, at) in &to_spawn[..spawn_n] {
            self.units.push(ChimeraUnit {
                kind,
                pos: at,
                yaw: 0.0,
                hp: kind.max_hp(),
                phase: 0.0,
                alive: true,
                selected: false,
                order: None,
                capture_mode: kind == UnitKind::Abductor,
                carrying: None,
                attack_cd: 0.0,
            });
            sound.play(Sfx::XenoAttack, Vec3::new(at.x, 0.5, at.y));
            self.push_notice("NEST WALL INCUBATED A NEW CHIMERA UNIT!");
        }
        self.refresh_stage();
    }
}
