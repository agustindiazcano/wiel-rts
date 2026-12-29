//! Farmers, civilians, police and soldiers, healthy or infected, and the spores that turn them.

use super::*;

impl AmoebaGame {
    pub(super) fn update_humans_and_military(
        &mut self,
        dt: f32,
        world: &World,
        ordnance: &mut Ordnance,
        sound: &mut Soundscape,
    ) {
        let player_visible = self.layer == Layer::Surface
            && self.possessed.is_none()
            && lake_dist(self.pos.x, self.pos.y) > 0.90;
        let fire_mult = if self.dna.fireproof { 0.40 } else { 1.0 };

        for i in 0..self.humans.len() {
            match self.humans[i].state {
                HumanState::Dead | HumanState::Grabbed(_) | HumanState::Cocooned { .. } => continue,
                HumanState::Infected { covert, mutated, order, .. } => {
                    if self.possessed == Some(i) {
                        continue;
                    }
                    // AI for unpossessed infected humans: follow RTS order or hunt nearby humans if mutated!
                    let hpos = self.humans[i].pos;
                    let spd = if mutated { 6.2 } else { 3.4 };
                    if mutated {
                        let foe = (0..self.humans.len())
                            .filter(|&j| j != i && self.humans[j].state == HumanState::Alive && self.humans[j].pos.distance(hpos) < 18.0)
                            .min_by(|&a, &b| self.humans[a].pos.distance(hpos).total_cmp(&self.humans[b].pos.distance(hpos)));
                        if let Some(j) = foe {
                            let d = self.humans[j].pos - hpos;
                            if d.length() > 1.6 {
                                self.humans[i].pos = world.resolve_circle(hpos + d.normalize_or_zero() * spd * dt, 0.45);
                                self.humans[i].yaw = d.x.atan2(d.y);
                                self.humans[i].phase += spd * 1.4 * dt;
                                self.humans[i].speed = spd;
                            } else {
                                self.humans[i].fire_cd -= dt;
                                if self.humans[i].fire_cd <= 0.0 {
                                    self.humans[i].fire_cd = 0.8;
                                    self.humans[j].hp -= 28.0;
                                    self.alert = (self.alert + 3.0).min(100.0);
                                    if self.humans[j].hp <= 0.0 {
                                        self.humans[j].state = HumanState::Infected {
                                            covert: false,
                                            mutated: true,
                                            selected: false,
                                            order: None,
                                        };
                                        self.humans[j].hp = self.humans[j].role.max_hp();
                                        self.biomass += 8.0;
                                        self.total_biomass += 8.0;
                                    }
                                }
                            }
                            continue;
                        }
                    }
                    if let Some(goal) = order {
                        let d = goal - hpos;
                        if d.length() > 1.2 {
                            self.humans[i].pos = world.resolve_circle(hpos + d.normalize_or_zero() * spd * dt, 0.45);
                            self.humans[i].yaw = d.x.atan2(d.y);
                            self.humans[i].phase += spd * 1.4 * dt;
                            self.humans[i].speed = spd;
                        } else if covert {
                            // Released infiltrator arrived in town: erupt in spores!
                            self.humans[i].state = HumanState::Infected {
                                covert: false,
                                mutated: true,
                                selected: false,
                                order: None,
                            };
                            self.spores.push(SporeCloud { pos: hpos, radius: 6.0, life: 8.0 });
                            self.alert = (self.alert + 10.0).min(100.0);
                            sound.play(Sfx::XenoAttack, Vec3::new(hpos.x, 1.0, hpos.y));
                            self.push_notice("INFILTRATOR ERUPTED IN TOWN!");
                        }
                    } else {
                        self.humans[i].speed = 0.0;
                    }
                    continue;
                }
                HumanState::Alive => {}
            }

            // Alive human AI: detect threats, flee (civilians) or engage (police/military/alert farmer)
            let hpos = self.humans[i].pos;
            let role = self.humans[i].role;
            self.humans[i].fire_cd = (self.humans[i].fire_cd - dt).max(0.0);

            // Nearest overt monster threat (Alpha Amoeba on land, chimera unit, or mutated infected)
            let mut threat: Option<(Vec2, f32, i32)> = None; // (pos, dist, target_code: -1=player, >=0=unit)
            if player_visible {
                let d = self.pos.distance(hpos);
                if d < 24.0 {
                    threat = Some((self.pos, d, -1));
                }
            }
            for (ui, u) in self.units.iter().enumerate() {
                if !u.alive {
                    continue;
                }
                let d = u.pos.distance(hpos);
                if d < 26.0 && threat.map_or(true, |t| d < t.1) {
                    threat = Some((u.pos, d, ui as i32));
                }
            }
            for (j, other) in self.humans.iter().enumerate() {
                if j != i && matches!(other.state, HumanState::Infected { mutated: true, .. }) {
                    let d = other.pos.distance(hpos);
                    if d < 24.0 && threat.map_or(true, |t| d < t.1) {
                        threat = Some((other.pos, d, 1000 + j as i32));
                    }
                }
            }

            if let Some((tpos, dist, code)) = threat {
                if !self.humans[i].alert_seen {
                    self.humans[i].alert_seen = true;
                    self.alert = (self.alert + 6.5).min(100.0);
                }
                let armed = role.armed() || (role == HumanRole::Farmer && self.alert >= 25.0);
                if !armed {
                    // Civilian flees away from monster toward town center
                    let away = (hpos - tpos).normalize_or(Vec2::Y);
                    let next = world.resolve_circle(hpos + away * 4.4 * dt, 0.45);
                    self.humans[i].pos = next.clamp(Vec2::splat(-ARENA + 3.0), Vec2::splat(ARENA - 3.0));
                    self.humans[i].yaw = away.x.atan2(away.y);
                    self.humans[i].speed = 4.4;
                    self.humans[i].phase += 6.2 * dt;
                } else {
                    // Armed defender aims & fires!
                    let to = (tpos - hpos).normalize_or_zero();
                    self.humans[i].yaw = to.x.atan2(to.y);
                    self.humans[i].speed = 0.0;
                    let range = if role == HumanRole::Flamer { 11.5 } else { 22.0 };
                    if dist > range * 0.85 {
                        self.humans[i].pos = world.resolve_circle(hpos + to * 3.4 * dt, 0.45);
                        self.humans[i].speed = 3.4;
                        self.humans[i].phase += 4.8 * dt;
                    }
                    if dist <= range && self.humans[i].fire_cd <= 0.0 {
                        self.humans[i].fire_cd = match role {
                            HumanRole::Flamer => 0.35,
                            HumanRole::Soldier => 0.55,
                            _ => 0.95,
                        };
                        let dmg = match role {
                            HumanRole::Flamer => 14.0 * fire_mult,
                            HumanRole::Soldier => 12.0,
                            _ => 10.0,
                        };
                        if role == HumanRole::Flamer {
                            let flame_at = Vec3::new(tpos.x, 0.5, tpos.y);
                            ordnance.blaze(flame_at, 0.65);
                            sound.play(Sfx::Ignition, flame_at);
                        } else {
                            sound.play(Sfx::Rifle, Vec3::new(hpos.x, 1.4, hpos.y));
                        }
                        if code == -1 {
                            self.hp = (self.hp - dmg).max(0.0);
                        } else if code >= 1000 {
                            let j = (code - 1000) as usize;
                            self.humans[j].hp -= dmg;
                            if self.humans[j].hp <= 0.0 {
                                self.humans[j].state = HumanState::Dead;
                                if self.possessed == Some(j) {
                                    self.possessed = None;
                                }
                            }
                        } else if let Some(u) = self.units.get_mut(code as usize) {
                            u.hp -= dmg;
                            if u.hp <= 0.0 {
                                u.alive = false;
                                if let Some(h_idx) = u.carrying.take() {
                                    if let Some(ch) = self.humans.get_mut(h_idx) {
                                        ch.state = HumanState::Alive;
                                    }
                                }
                            }
                        }
                    }
                }
            } else {
                // Patrol / search behavior when no immediate threat is visible
                let goal = if matches!(role, HumanRole::Soldier | HumanRole::Flamer) {
                    // Military advances toward nearest tunnel mouth (or barn/lake) to purge the outbreak!
                    self.nearest_tunnel(hpos)
                        .map(|(ti, _)| self.tunnels[ti].pos)
                        .unwrap_or(BARN)
                } else if role == HumanRole::Police && self.police_dispatched {
                    BARN + Vec2::new((self.elapsed * 0.4 + i as f32).cos() * 7.0, (self.elapsed * 0.4 + i as f32).sin() * 7.0)
                } else {
                    let a = self.elapsed * 0.22 + i as f32 * 1.3;
                    self.humans[i].home + Vec2::new(a.cos() * 4.5, a.sin() * 4.5)
                };
                let d = goal - hpos;
                if d.length() > 2.2 {
                    let spd = if matches!(role, HumanRole::Soldier | HumanRole::Flamer) { 3.5 } else { 1.8 };
                    let next = world.resolve_circle(hpos + d.normalize_or_zero() * spd * dt, 0.45);
                    if lake_dist(next.x, next.y) > 1.02 {
                        self.humans[i].pos = next;
                        self.humans[i].yaw = d.x.atan2(d.y);
                        self.humans[i].speed = spd;
                        self.humans[i].phase += spd * 1.5 * dt;
                    }
                } else {
                    self.humans[i].speed = 0.0;
                    // Flamethrowers standing on a tunnel mouth scorch the tunnel and hurt the nest Heart!
                    if role == HumanRole::Flamer && self.nest_built {
                        if let Some((ti, dist)) = self.nearest_tunnel(hpos) {
                            if dist < 4.5 {
                                let tp = self.tunnels[ti].pos;
                                ordnance.blaze(Vec3::new(tp.x, 0.4, tp.y), 0.75);
                                self.heart_hp = (self.heart_hp - 12.0 * dt).max(0.0);
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn update_spores(&mut self, dt: f32) {
        for s in &mut self.spores {
            s.life -= dt;
            for h in &mut self.humans {
                if h.state == HumanState::Alive && h.pos.distance(s.pos) < s.radius {
                    h.hp -= 12.0 * dt;
                    if h.hp <= 0.0 {
                        h.state = HumanState::Infected {
                            covert: false,
                            mutated: true,
                            selected: false,
                            order: None,
                        };
                        h.hp = h.role.max_hp();
                        self.biomass += 8.0;
                        self.total_biomass += 8.0;
                        self.dna.human = true;
                    }
                }
            }
        }
        self.spores.retain(|s| s.life > 0.0);
    }
}
