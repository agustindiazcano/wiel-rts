//! The strains of the swarm: how they are made and what they do by themselves.

use super::*;

impl AmoebaGame {
    /// Spawns a chimera unit from the nest/nearest tunnel mouth.
    pub fn spawn_unit(&mut self, kind: UnitKind, sound: &mut Soundscape) -> bool {
        if !self.nest_built {
            self.push_notice("DIG YOUR UNDERGROUND NEST FIRST (N OR B -> 1)");
            return false;
        }
        let unlocked = match kind {
            UnitKind::Leaper => self.dna.frog || self.dna.aquatic,
            UnitKind::Abductor => self.dna.insect || self.dna.beast || self.dna.human,
            UnitKind::Spitter => self.dna.flora,
            UnitKind::Brute => self.dna.beast,
        };
        if !unlocked {
            let need = match kind {
                UnitKind::Leaper => "EAT FISH OR FROGS FIRST (AQUATIC/FROG DNA)",
                UnitKind::Abductor => "EAT INSECTS OR FARM DOG FIRST (INSECT/BEAST DNA)",
                UnitKind::Spitter => "ABSORB LAKE PLANTS FIRST (FLORA DNA)",
                UnitKind::Brute => "DEVOUR COWS OR DOG FIRST (BEAST DNA)",
            };
            self.push_notice(need);
            return false;
        }
        let cost = kind.cost();
        if self.biomass < cost {
            self.push_notice("NOT ENOUGH BIOMASS TO INCUBATE THIS STRAIN");
            return false;
        }
        let pop_cap = 10 + if self.dna.human { 10 } else { 0 } + self.wall_victims() * 2;
        if self.alive_units() >= pop_cap {
            self.push_notice("HIVE CAP REACHED — ABDUCT MORE HUMANS TO EXPAND");
            return false;
        }
        self.biomass -= cost;
        let spawn_at = self
            .tunnels
            .last()
            .map(|t| t.pos + Vec2::from_angle(self.elapsed * 3.1) * 2.2)
            .unwrap_or(self.pos);
        self.units.push(ChimeraUnit {
            kind,
            pos: spawn_at,
            yaw: self.yaw,
            hp: kind.max_hp(),
            phase: 0.0,
            alive: true,
            selected: true,
            order: None,
            capture_mode: kind == UnitKind::Abductor,
            carrying: None,
            attack_cd: 0.0,
        });
        sound.play(Sfx::XenoAttack, Vec3::new(spawn_at.x, 0.5, spawn_at.y));
        self.push_notice(match kind {
            UnitKind::Leaper => "INCUBATED AMPHIBIOUS LEAPER",
            UnitKind::Abductor => "INCUBATED ABDUCTOR STALKER (CAPTURES HUMANS ALIVE)",
            UnitKind::Spitter => "INCUBATED SPORE SPITTER",
            UnitKind::Brute => "INCUBATED CHIMERA BRUTE",
        });
        true
    }

    pub(super) fn update_units(&mut self, dt: f32, world: &World, sound: &mut Soundscape) {
        let mut cocoon_queue = [(0usize, 0usize); MAX_WALL_SLOTS];
        let mut cocoon_n = 0usize;
        for ui in 0..self.units.len() {
            if !self.units[ui].alive {
                continue;
            }
            self.units[ui].attack_cd = (self.units[ui].attack_cd - dt).max(0.0);
            let kind = self.units[ui].kind;
            let spd = kind.speed();

            // If carrying an abducted human, haul them straight to the nearest tunnel mouth!
            if let Some(h_idx) = self.units[ui].carrying {
                if let Some((t_idx, dist)) = self.nearest_tunnel(self.units[ui].pos) {
                    let goal = self.tunnels[t_idx].pos;
                    let d = goal - self.units[ui].pos;
                    let step = d.normalize_or_zero() * (spd * 0.78) * dt;
                    self.units[ui].pos = world.resolve_circle(self.units[ui].pos + step, 0.5);
                    self.units[ui].yaw = d.x.atan2(d.y);
                    self.units[ui].phase += spd * 1.4 * dt;
                    if let Some(h) = self.humans.get_mut(h_idx) {
                        h.pos = self.units[ui].pos - d.normalize_or_zero() * 0.9;
                    }
                    if dist < 2.8 && cocoon_n < MAX_WALL_SLOTS {
                        cocoon_queue[cocoon_n] = (ui, h_idx);
                        cocoon_n += 1;
                    }
                }
                continue;
            }

            // Pick target: nearest alive human within aggro range or order goal
            let upos = self.units[ui].pos;
            let target_h = self
                .humans
                .iter()
                .enumerate()
                .filter(|(_, h)| h.state == HumanState::Alive && h.pos.distance(upos) < 22.0)
                .min_by(|a, b| a.1.pos.distance(upos).total_cmp(&b.1.pos.distance(upos)))
                .map(|(i, h)| (i, h.pos));

            if let Some((h_idx, hpos)) = target_h {
                let d = hpos - upos;
                let dist = d.length();
                if dist > 1.8 {
                    let move_spd = if kind == UnitKind::Spitter && dist < 11.0 { 0.0 } else { spd };
                    if move_spd > 0.0 {
                        self.units[ui].pos = world.resolve_circle(upos + d.normalize_or_zero() * move_spd * dt, 0.5);
                        self.units[ui].phase += move_spd * 1.5 * dt;
                    }
                    self.units[ui].yaw = d.x.atan2(d.y);
                }
                if self.units[ui].attack_cd <= 0.0 {
                    if kind == UnitKind::Spitter && dist < 12.5 {
                        self.units[ui].attack_cd = 2.6;
                        self.spores.push(SporeCloud { pos: hpos, radius: 4.5, life: 6.5 });
                        self.humans[h_idx].hp -= 16.0;
                        self.alert = (self.alert + 2.5).min(100.0);
                    } else if dist < 2.3 {
                        self.units[ui].attack_cd = 0.85;
                        // Capture alive if Abductor / capture_mode and wall slot available!
                        if self.units[ui].capture_mode && self.nest_built && self.free_wall_slot().is_some() {
                            self.humans[h_idx].state = HumanState::Grabbed(Some(ui));
                            self.units[ui].carrying = Some(h_idx);
                            self.alert = (self.alert + 3.0).min(100.0);
                            sound.play(Sfx::XenoAttack, Vec3::new(hpos.x, 0.9, hpos.y));
                        } else {
                            let dmg = match kind {
                                UnitKind::Brute => 36.0,
                                UnitKind::Abductor => 22.0,
                                _ => 18.0,
                            };
                            self.humans[h_idx].hp -= dmg;
                            self.alert = (self.alert + 4.5).min(100.0);
                            if self.humans[h_idx].hp <= 0.0 {
                                self.humans[h_idx].state = HumanState::Dead;
                                self.biomass += 12.0;
                                self.total_biomass += 12.0;
                                self.dna.human = true;
                            }
                        }
                    }
                }
            } else if let Some(goal) = self.units[ui].order {
                let d = goal - upos;
                if d.length() > 1.4 {
                    self.units[ui].pos = world.resolve_circle(upos + d.normalize_or_zero() * spd * dt, 0.5);
                    self.units[ui].yaw = d.x.atan2(d.y);
                    self.units[ui].phase += spd * 1.5 * dt;
                } else {
                    self.units[ui].order = None;
                }
            }
        }
        for &(ui, h_idx) in &cocoon_queue[..cocoon_n] {
            self.units[ui].carrying = None;
            self.cocoon_on_wall(h_idx, sound);
        }
    }
}
