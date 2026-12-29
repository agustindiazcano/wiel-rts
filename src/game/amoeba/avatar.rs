//! What the player does with the body under control: moving, striking, devouring, abducting and possessing.

use super::*;

impl AmoebaGame {
    /// World position of the currently controlled body (Alpha Amoeba or possessed host).
    pub fn controlled_world_pos(&self) -> Vec3 {
        if self.layer == Layer::Nest {
            return Vec3::new(self.nest_pos.x, NEST_POS.y + 0.4 + self.jump_y, self.nest_pos.y);
        }
        if let Some(h_idx) = self.possessed {
            if let Some(h) = self.humans.get(h_idx) {
                return Vec3::new(h.pos.x, amoeba_height(h.pos.x, h.pos.y).max(0.0), h.pos.y);
            }
        }
        let ground = amoeba_height(self.pos.x, self.pos.y);
        let y = if lake_dist(self.pos.x, self.pos.y) < 0.96 {
            (-0.32f32).max(ground + 0.35) + self.jump_y
        } else {
            ground + 0.25 + self.jump_y
        };
        Vec3::new(self.pos.x, y, self.pos.y)
    }

    pub(super) fn surface_actor_pos(&self) -> Vec2 {
        self.possessed
            .and_then(|i| self.humans.get(i))
            .map(|h| h.pos)
            .unwrap_or(self.pos)
    }

    pub(super) fn update_avatar_controls(
        &mut self,
        dt: f32,
        input: &InputState,
        camera: &TacticalCamera,
        world: &World,
        sound: &mut Soundscape,
    ) {
        let mut dir = Vec2::ZERO;
        let fwd = camera.forward_xz().normalize_or(Vec2::Y);
        let right = Vec2::new(-fwd.y, fwd.x);
        if input.is_key_down(KeyCode::KeyW) || input.is_key_down(KeyCode::ArrowUp) {
            dir += fwd;
        }
        if input.is_key_down(KeyCode::KeyS) || input.is_key_down(KeyCode::ArrowDown) {
            dir -= fwd;
        }
        if input.is_key_down(KeyCode::KeyD) || input.is_key_down(KeyCode::ArrowRight) {
            dir += right;
        }
        if input.is_key_down(KeyCode::KeyA) || input.is_key_down(KeyCode::ArrowLeft) {
            dir -= right;
        }
        let move_dir = dir.normalize_or_zero();

        // Jump / frog leap
        if input.is_key_just_pressed(KeyCode::Space) && self.jump_y <= 0.01 {
            self.jump_vy = if self.dna.frog { 9.6 } else { 5.4 };
            sound.play(Sfx::StepWater, self.controlled_world_pos());
        }
        self.jump_vy -= 18.0 * dt;
        self.jump_y = (self.jump_y + self.jump_vy * dt).max(0.0);
        if self.jump_y <= 0.0 {
            self.jump_vy = 0.0;
        }

        // Layer: Inside Underground Nest
        if self.layer == Layer::Nest {
            let spd = 6.5;
            self.nest_pos += move_dir * spd * dt;
            let rel = self.nest_pos - Vec2::new(NEST_POS.x, NEST_POS.z);
            if rel.length() > NEST_RADIUS - 2.2 {
                self.nest_pos = Vec2::new(NEST_POS.x, NEST_POS.z) + rel.normalize() * (NEST_RADIUS - 2.2);
            }
            if move_dir.length_squared() > 0.01 {
                self.yaw = move_dir.x.atan2(move_dir.y);
            }
            // Press E near a wall prisoner to cycle their fate, or near center exit to return to surface
            if input.is_key_just_pressed(KeyCode::KeyE) {
                let near_victim = self.humans.iter_mut().find(|h| {
                    matches!(h.state, HumanState::Cocooned { .. }) && h.pos.distance(self.nest_pos) < 3.4
                });
                if let Some(h) = near_victim {
                    if let HumanState::Cocooned { mode, timer, .. } = &mut h.state {
                        *mode = mode.next();
                        *timer = 0.0;
                        let mut msg = StackText::<96>::new();
                        let _ = write!(msg, "WALL PRISONER SET TO: {}", mode.label());
                        self.notice = msg;
                        self.notice_timer = 3.2;
                    }
                } else {
                    self.layer = Layer::Surface;
                    self.push_notice("EMERGED TO VALLEY SURFACE");
                }
            }
            return;
        }

        // Layer: Surface — either possessing an infected human OR controlling Alpha Amoeba
        if let Some(h_idx) = self.possessed {
            if let Some(h) = self.humans.get_mut(h_idx) {
                if let HumanState::Infected { covert, mutated, .. } = h.state {
                    let spd = if mutated { 7.6 } else { 4.8 };
                    let next = world.resolve_circle(h.pos + move_dir * spd * dt, 0.45);
                    h.pos = next.clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0));
                    h.speed = move_dir.length() * spd;
                    if move_dir.length_squared() > 0.01 {
                        h.yaw = move_dir.x.atan2(move_dir.y);
                        h.phase += spd * 1.4 * dt;
                    }
                    // Press F to erupt from covert disguise into Mutated Infected Form!
                    if input.is_key_just_pressed(KeyCode::KeyF) && covert && !mutated {
                        h.state = HumanState::Infected { covert: false, mutated: true, selected: true, order: None };
                        h.hp = h.role.max_hp() * 1.65;
                        let hp = h.pos;
                        self.spores.push(SporeCloud { pos: hp, radius: 5.5, life: 7.0 });
                        self.alert = (self.alert + 10.0).min(100.0);
                        sound.play(Sfx::XenoAttack, Vec3::new(hp.x, 1.0, hp.y));
                        self.push_notice("MUTATED INFECTED FORM UNLEASHED!");
                        return;
                    }
                    if input.is_key_just_pressed(KeyCode::KeyE) || input.left_just_pressed {
                        let at = h.pos;
                        self.avatar_strike(at, mutated, sound);
                    }
                    return;
                }
            }
            self.possessed = None;
        }

        // Alpha Amoeba movement (fast swimmer in lake, grows faster on land as it evolves!)
        let in_water = lake_dist(self.pos.x, self.pos.y) < 0.98;
        let base_speed = if in_water {
            if self.dna.aquatic { 8.4 } else { 6.2 }
        } else {
            match self.stage {
                1 => 4.4,
                2 => 6.4,
                _ => 7.6,
            }
        };
        let drag_slow = if self.dragging.is_some() { 0.72 } else { 1.0 };
        let sprint = if input.is_key_down(KeyCode::ShiftLeft) { 1.28 } else { 1.0 };
        let target_vel = move_dir * (base_speed * drag_slow * sprint);
        self.vel += (target_vel - self.vel) * (10.0 * dt).min(1.0);
        let next = world.resolve_circle(self.pos + self.vel * dt, 0.55);
        self.pos = next.clamp(Vec2::splat(-ARENA + 2.0), Vec2::splat(ARENA - 2.0));
        if self.vel.length_squared() > 0.12 {
            self.yaw = self.vel.x.atan2(self.vel.y);
        }

        // Keep dragged human behind Alpha Amoeba & deposit into tunnel mouth when close!
        if let Some(h_idx) = self.dragging {
            let drag_pos = self.pos - Vec2::new(self.yaw.sin(), self.yaw.cos()) * 1.1;
            if let Some(h) = self.humans.get_mut(h_idx) {
                h.pos = drag_pos;
                h.yaw = self.yaw;
            }
            if let Some((_, dist)) = self.nearest_tunnel(self.pos) {
                if dist < 3.4 {
                    self.dragging = None;
                    self.cocoon_on_wall(h_idx, sound);
                }
            }
        }

        // E key: devour wildlife, grab/abduct human, drop into tunnel, or enter nest!
        if input.is_key_just_pressed(KeyCode::KeyE) || input.left_just_pressed {
            self.try_devour_or_abduct(sound, input.is_key_just_pressed(KeyCode::KeyE));
        }
        // F key: infect & possess a nearby human (or jump into an existing infected host!)
        if input.is_key_just_pressed(KeyCode::KeyF) {
            self.try_possess_nearby(sound);
        }
    }

    pub(super) fn avatar_strike(&mut self, at: Vec2, mutated: bool, sound: &mut Soundscape) {
        let dmg = if mutated { 42.0 } else { 22.0 };
        let reach = if mutated { 3.2 } else { 2.4 };
        for i in 0..self.humans.len() {
            if self.possessed == Some(i) {
                continue;
            }
            if self.humans[i].state == HumanState::Alive && self.humans[i].pos.distance(at) < reach {
                self.humans[i].hp -= dmg;
                self.alert = (self.alert + 6.0).min(100.0);
                sound.play(Sfx::XenoAttack, Vec3::new(at.x, 1.0, at.y));
                if self.humans[i].hp <= 0.0 {
                    // Turn fallen victim into an infected ally!
                    self.humans[i].state = HumanState::Infected {
                        covert: false,
                        mutated: true,
                        selected: true,
                        order: None,
                    };
                    self.humans[i].hp = self.humans[i].role.max_hp() * 1.3;
                    self.biomass += 10.0;
                    self.total_biomass += 10.0;
                    self.dna.human = true;
                    self.refresh_stage();
                    self.push_notice("ENEMY CONVERTED INTO MUTATED INFECTED!");
                }
                break;
            }
        }
    }

    pub(super) fn try_devour_or_abduct(&mut self, sound: &mut Soundscape, pressed_e: bool) {
        let p = self.pos;
        // 1. If already dragging, E drops or cocoons at nearest tunnel
        if let Some(h_idx) = self.dragging {
            if pressed_e {
                if let Some((_, d)) = self.nearest_tunnel(p) {
                    if d < 4.5 {
                        self.dragging = None;
                        self.cocoon_on_wall(h_idx, sound);
                        return;
                    }
                }
                if let Some(h) = self.humans.get_mut(h_idx) {
                    h.state = HumanState::Alive;
                }
                self.dragging = None;
                self.push_notice("RELEASED CAPTIVE");
            }
            return;
        }

        // 2. Devour nearby wildlife or flora!
        let mut best_w = None;
        for (i, w) in self.wildlife.iter().enumerate() {
            if w.alive && w.pos.distance(p) < 3.2 {
                best_w = Some(i);
                break;
            }
        }
        if let Some(i) = best_w {
            let w = &mut self.wildlife[i];
            w.alive = false;
            w.respawn = 24.0;
            let gain = w.kind.biomass();
            let kind = w.kind;
            let wp = w.pos;
            self.biomass += gain;
            self.total_biomass += gain;
            self.hp = (self.hp + gain * 1.2).min(self.max_hp);
            match kind {
                WildlifeKind::Fish => self.dna.aquatic = true,
                WildlifeKind::Frog => self.dna.frog = true,
                WildlifeKind::Insect => self.dna.insect = true,
                WildlifeKind::Plant => self.dna.flora = true,
                WildlifeKind::Dog | WildlifeKind::Cow => self.dna.beast = true,
            }
            sound.play(Sfx::StepWater, Vec3::new(wp.x, 0.2, wp.y));
            let mut msg = StackText::<96>::new();
            let _ = write!(msg, "DEVOURED {} (+{gain:.0} BIOMASS)", kind.label());
            self.notice = msg;
            self.notice_timer = 2.6;
            self.refresh_stage();
            return;
        }

        // 3. Ambush / abduct a nearby human (if nest built and pressed E, grab alive to glue to wall!)
        let mut best_h = None;
        for (i, h) in self.humans.iter().enumerate() {
            if h.state == HumanState::Alive && h.pos.distance(p) < 3.4 {
                best_h = Some(i);
                break;
            }
        }
        if let Some(h_idx) = best_h {
            if pressed_e && self.nest_built && self.free_wall_slot().is_some() {
                self.humans[h_idx].state = HumanState::Grabbed(None);
                self.dragging = Some(h_idx);
                self.alert = (self.alert + 3.0).min(100.0);
                sound.play(Sfx::XenoAttack, Vec3::new(p.x, 0.8, p.y));
                self.push_notice("ABDUCTING HUMAN! DRAG TO A TUNNEL MOUTH TO GLUE ON NEST WALL");
                return;
            }
            // Otherwise melee strike / devour
            let dmg = 26.0 + self.stage as f32 * 14.0;
            self.humans[h_idx].hp -= dmg;
            self.alert = (self.alert + 7.5).min(100.0);
            sound.play(Sfx::XenoAttack, Vec3::new(p.x, 0.8, p.y));
            if self.humans[h_idx].hp <= 0.0 {
                self.humans[h_idx].state = HumanState::Dead;
                self.biomass += 18.0;
                self.total_biomass += 18.0;
                self.dna.human = true;
                self.hp = (self.hp + 25.0).min(self.max_hp);
                self.refresh_stage();
                self.push_notice("CONSUMED HUMAN (+18 BIOMASS, HUMAN DNA ABSORBED)");
            }
            return;
        }

        // 4. Enter Underground Nest when standing on a tunnel mouth
        if pressed_e && self.nest_built {
            if let Some((_, d)) = self.nearest_tunnel(p) {
                if d < 3.6 {
                    self.layer = Layer::Nest;
                    self.push_notice("ENTERED UNDERGROUND NEST — E NEAR WALL TO CHANGE PRISONER FATE");
                }
            }
        }
    }

    pub(super) fn try_possess_nearby(&mut self, sound: &mut Soundscape) {
        let p = self.pos;
        // 1. Jump into an already infected human nearby
        if let Some((i, _)) = self
            .humans
            .iter()
            .enumerate()
            .filter(|(_, h)| matches!(h.state, HumanState::Infected { .. }) && h.pos.distance(p) < 8.0)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
        {
            self.possessed = Some(i);
            self.push_notice("POSSESSED INFECTED HOST — F TO MUTATE | R TO RETURN TO AMOEBA");
            return;
        }
        // 2. Infect & possess an alive human within close ambush range
        if let Some((i, _)) = self
            .humans
            .iter()
            .enumerate()
            .filter(|(_, h)| h.state == HumanState::Alive && h.pos.distance(p) < 3.8)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
        {
            self.humans[i].state = HumanState::Infected {
                covert: true,
                mutated: false,
                selected: true,
                order: None,
            };
            self.humans[i].hp = self.humans[i].role.max_hp() * 1.25;
            self.dna.human = true;
            self.possessed = Some(i);
            self.refresh_stage();
            sound.play(Sfx::XenoAttack, Vec3::new(p.x, 1.0, p.y));
            self.push_notice("HOST INFECTED & POSSESSED! WALK COVERTLY OR PRESS F TO MUTATE");
        } else {
            self.push_notice("MOVE CLOSE TO A HUMAN TO INFECT & POSSESS (F)");
        }
    }
}
