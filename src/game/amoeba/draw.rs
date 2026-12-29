//! Draws everything that lives in the valley and in the nest.

use super::*;

impl AmoebaGame {
    /// Renders the meteorite intro, aquatic amoeba, wildlife, tunnels, creep, nest chamber entities,
    /// wall-glued abducted humans, chimera swarm and valley humans/military.
    pub fn render(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }

        // 1. Meteorite falling from space -> sky -> lake impact
        if let Some(t) = self.intro {
            if t < SPACE_END {
                for &(p, size, turn) in &self.space_rocks {
                    let rot = Quat::from_euler(EulerRot::YXZ, turn + self.elapsed * 0.05, turn, 0.0);
                    let m = Mat4::from_scale_rotation_translation(Vec3::splat(size), rot, p);
                    renderer.submit(MeshId::Asteroid, InstanceRaw::new(m, [0.7, 0.72, 0.78, 1.0]), p, size * 1.5);
                }
            }
            if t < FALL_END + 0.3 {
                let p = self.meteor_pos(t);
                let rot = Quat::from_euler(EulerRot::YXZ, t * 2.8, t * 1.9, t * 1.1);
                let scale = if t < SPACE_END { 2.4 } else { 1.7 };
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, p);
                renderer.submit(MeshId::Asteroid, InstanceRaw::new(m, [1.2, 0.55, 0.25, 1.0]), p, scale * 2.0);
                // Fiery plasma head & glowing trail
                for k in 0..10 {
                    let back = k as f32 * if t < SPACE_END { 2.4 } else { 3.5 };
                    let trail_dir = if t < SPACE_END { Vec3::new(0.0, 0.2, -1.0) } else { Vec3::new(0.65, 0.95, 0.45).normalize() };
                    let q = p + trail_dir * back;
                    let fade = 1.0 - k as f32 / 10.0;
                    glow(renderer, q, (2.2 + 2.8 * (1.0 - fade)) * (0.6 + 0.4 * (t * 14.0 + k as f32).sin().abs()), [255, (140.0 * fade + 60.0) as u8, (60.0 * fade) as u8], 0.85 * fade);
                }
                renderer.push_point_light(p, 48.0, [1.0, 0.50, 0.16], 7.0);
            } else {
                // Expanding glowing water shockwave ring at impact (crisp & unobtrusive)
                let k = ((t - FALL_END) / (INTRO_END - FALL_END)).clamp(0.0, 1.0);
                let hit = Vec3::new(IMPACT.x, 0.16, IMPACT.y);
                let ring = Mat4::from_scale_rotation_translation(Vec3::new(2.0 + k * 14.0, 0.10, 2.0 + k * 14.0), Quat::IDENTITY, hit);
                renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.35, 1.2, 1.1, (1.0 - k) * 0.8]), hit, 16.0);
                glow(renderer, hit + Vec3::Y * (0.8 + k * 1.4), 2.4 * (1.0 - k * 0.5), [140, 240, 230], 0.42 * (1.0 - k));
            }
        }

        // Meteorite bioluminescent glow resting in the lake crater
        let crater = Vec3::new(IMPACT.x, amoeba_height(IMPACT.x, IMPACT.y) + 0.8, IMPACT.y);
        let pulse = 0.7 + 0.3 * (self.elapsed * 3.0).sin();
        renderer.push_point_light(crater + Vec3::Y * 0.8, 12.0, [0.16, 0.95, 0.76], 2.2 * pulse);

        // 2. Render Alpha Amoeba avatar (pulsing multi-lobe aquatic/chimera organism!)
        if self.possessed.is_none() && self.intro.map_or(true, |t| t > FALL_END + 0.6) {
            self.render_alpha_amoeba(renderer);
        }

        // 3. Render sculpted lake & farm wildlife (fish, frogs, insects, flora, dog, cows)
        for w in &self.wildlife {
            if !w.alive {
                continue;
            }
            let ground = amoeba_height(w.pos.x, w.pos.y);
            let (y, mesh, scale, tint) = match w.kind {
                WildlifeKind::Fish => ((-0.42f32).max(ground + 0.35), MeshId::AmoebaFish, Vec3::splat(1.25), [1.0; 4]),
                WildlifeKind::Frog => (ground.max(-0.04) + (w.phase.sin().max(0.0)) * 0.48, MeshId::AmoebaFrog, Vec3::splat(1.35), [1.0; 4]),
                WildlifeKind::Insect => (ground.max(0.0) + 0.65 + (w.phase.sin()) * 0.24, MeshId::AmoebaInsect, Vec3::splat(1.3), [1.0; 4]),
                WildlifeKind::Plant => (ground.max(-0.05) + 0.10, MeshId::SporePod, Vec3::splat(0.75), [0.32, 0.95, 0.55, 1.0]),
                WildlifeKind::Dog => (ground, MeshId::AmoebaDog, Vec3::splat(1.05), [1.0; 4]),
                WildlifeKind::Cow => (ground, MeshId::AmoebaCow, Vec3::splat(1.05), [1.0; 4]),
            };
            let at = Vec3::new(w.pos.x, y, w.pos.y);
            let wobble = if w.kind == WildlifeKind::Fish { (w.phase * 1.4).sin() * 0.16 } else { 0.0 };
            let m = Mat4::from_scale_rotation_translation(scale, Quat::from_rotation_y(w.yaw + wobble), at);
            renderer.submit(mesh, InstanceRaw::new(m, tint), at + Vec3::Y * 0.4, scale.max_element() * 1.6);
        }

        // 4. Render creep patches & tunnel mouths
        for c in &self.creep {
            let at = Vec3::new(c.pos.x, amoeba_height(c.pos.x, c.pos.y).max(0.0) + 0.05, c.pos.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(c.radius, 0.35, c.radius), Quat::IDENTITY, at);
            renderer.submit(MeshId::Creep, InstanceRaw::new(m, [0.55, 0.16, 0.24, 1.0]), at, c.radius + 1.0);
        }
        for t in &self.tunnels {
            let at = Vec3::new(t.pos.x, amoeba_height(t.pos.x, t.pos.y).max(0.0), t.pos.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(1.35), Quat::IDENTITY, at);
            renderer.submit(MeshId::HiveMouth, InstanceRaw::new(m, [0.68, 0.18, 0.28, 1.0]), at, 2.5);
            renderer.push_point_light(at + Vec3::Y * 0.9, 9.0, [0.22, 0.95, 0.72], 1.8 * pulse);
        }

        // 5. Underground Nest internals: beating Heart, growing Biomass Pool & ambient cavern glow
        if self.nest_built {
            let heart_at = NEST_POS + Vec3::Y * 0.45;
            renderer.submit_creature(
                CreatureId::ChimeraHeart,
                CreatureInstance { pos_scale: [heart_at.x, heart_at.y, heart_at.z, 0.58], anim_params: [0.0, self.elapsed * 2.2, 0.0], color: [242, 62, 90, 0] },
                heart_at + Vec3::Y * 1.0,
                2.2,
            );
            // Biomass accumulator sac beside the Heart (physically grows with stored biomass!)
            let sac_scale = (0.36 + (self.biomass / 140.0).min(0.45)) * (1.0 + 0.05 * (self.elapsed * 3.5).sin());
            let sac_at = NEST_POS + Vec3::new(3.8, 0.25, 2.4);
            renderer.submit_creature(
                CreatureId::BroodSac,
                CreatureInstance { pos_scale: [sac_at.x, sac_at.y, sac_at.z, sac_scale], anim_params: [0.4, self.elapsed * 1.8, 0.0], color: [56, 242, 165, 0] },
                sac_at + Vec3::Y * sac_scale,
                1.8 * sac_scale,
            );
            renderer.push_point_light(NEST_POS + Vec3::Y * 4.5, 24.0, [0.95, 0.32, 0.42], 3.0 * pulse);
            renderer.push_point_light(sac_at + Vec3::Y * 2.0, 15.0, [0.18, 0.95, 0.74], 2.2);
        }

        // 6. Render Chimera Units (GPU-animated creatures + RTS selection rings)
        for u in &self.units {
            if !u.alive {
                continue;
            }
            let y = amoeba_height(u.pos.x, u.pos.y).max(-0.25);
            let at = Vec3::new(u.pos.x, y, u.pos.y);
            let scale = match u.kind {
                UnitKind::Leaper => 0.95,
                UnitKind::Abductor => 1.05,
                UnitKind::Spitter => 1.0,
                UnitKind::Brute => 1.35,
            };
            renderer.submit_creature(
                u.kind.creature(),
                CreatureInstance { pos_scale: [at.x, at.y, at.z, scale], anim_params: [u.yaw, u.phase, 0.0], color: u.kind.tint() },
                at + Vec3::Y * scale,
                1.8 * scale,
            );
            if u.selected && self.rts {
                let ring = Mat4::from_scale_rotation_translation(Vec3::new(1.15, 0.05, 1.15), Quat::IDENTITY, at + Vec3::Y * 0.08);
                renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.22, 1.3, 0.72, 1.0]), at, 1.4);
            }
        }

        // 7. Render Humans (alive, grabbed, wall-cocooned in nest, or infected/mutated!)
        for (i, h) in self.humans.iter().enumerate() {
            match h.state {
                HumanState::Dead => continue,
                HumanState::Cocooned { slot, mode, .. } => {
                    // Glued upright to the curved underground cavern wall wrapped in organic resin!
                    let (pos, yaw) = cocoon_slot(slot);
                    let pose = SoldierPose {
                        ground: pos - Vec3::Y * 0.95,
                        yaw,
                        stride: 0.0,
                        phase: 0.0,
                        move_angle: 0.0,
                        lean: -0.15,
                        recoil: 0.0,
                        reload: 0.0,
                        death: 0.0,
                        weapon: h.role.weapon(),
                        unarmed: Some(0.9),
                        seated: false,
                        crouch: 0.0,
                        prone: 0.0,
                        sights: 0.0,
                        tilt: 0.0,
                        offhand: None,
                        haul: None,
                        outfit: h.role.outfit(h.seed),
                        tint: [0.85, 0.78, 0.76, 1.0],
                    };
                    soldier::submit_soldier(renderer, &pose);
                    // Sculpted organic resin cocoon shell gluing the victim upright to the cavern wall
                    let resin_col = match mode {
                        WallMode::Drain => [0.22, 0.95, 0.45, 1.0],
                        WallMode::Incubate => [1.0, 0.65, 0.18, 1.0],
                        WallMode::Infiltrate => [0.24, 0.85, 1.0, 1.0],
                    };
                    let rm = Mat4::from_scale_rotation_translation(Vec3::ONE, Quat::from_rotation_y(yaw), pos);
                    renderer.submit(MeshId::AmoebaCocoon, InstanceRaw::new(rm, [1.0; 4]), pos, 1.6);
                    let egg_at = pos + Vec3::new(yaw.sin() * 0.85, -0.85, yaw.cos() * 0.85);
                    let em = Mat4::from_scale_rotation_translation(Vec3::splat(0.50 + 0.05 * (self.elapsed * 3.0 + slot as f32).sin()), Quat::IDENTITY, egg_at);
                    renderer.submit(MeshId::AlienEgg, InstanceRaw::new(em, resin_col), egg_at, 1.0);
                    renderer.push_point_light(pos + Vec3::new(yaw.sin() * 1.2, 0.4, yaw.cos() * 1.2), 6.0, [resin_col[0], resin_col[1], resin_col[2]], 1.6);
                }
                HumanState::Infected { covert, mutated, selected, .. } => {
                    let y = amoeba_height(h.pos.x, h.pos.y).max(0.0);
                    let at = Vec3::new(h.pos.x, y, h.pos.y);
                    let tint = if mutated { [0.95, 0.32, 0.38, 1.0] } else { [0.85, 0.95, 0.88, 1.0] };
                    let pose = SoldierPose {
                        ground: at,
                        yaw: h.yaw,
                        stride: (h.speed / 5.0).clamp(0.0, 1.0),
                        phase: h.phase,
                        move_angle: 0.0,
                        lean: if mutated { 0.28 } else { 0.0 },
                        recoil: 0.0,
                        reload: 0.0,
                        death: 0.0,
                        weapon: h.role.weapon(),
                        unarmed: if mutated || !h.role.armed() { Some(0.0) } else { None },
                        seated: false,
                        crouch: 0.0,
                        prone: 0.0,
                        sights: 0.0,
                        tilt: 0.0,
                        offhand: None,
                        haul: None,
                        outfit: h.role.outfit(h.seed),
                        tint,
                    };
                    soldier::submit_soldier(renderer, &pose);
                    if mutated {
                        // Bursting organic chimera tendrils & glowing dorsal mass on mutated host!
                        let tm = Mat4::from_scale_rotation_translation(Vec3::splat(0.85), Quat::from_rotation_y(h.yaw), at + Vec3::Y * 1.25);
                        renderer.submit(MeshId::HiveTendrils, InstanceRaw::new(tm, [0.95, 0.22, 0.34, 1.0]), at + Vec3::Y * 1.2, 1.5);
                        glow(renderer, at + Vec3::Y * 1.6, 0.7, [190, 255, 80], 0.55);
                    } else if covert && self.possessed == Some(i) {
                        let ring = Mat4::from_scale_rotation_translation(Vec3::new(0.85, 0.04, 0.85), Quat::IDENTITY, at + Vec3::Y * 0.06);
                        renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.25, 0.95, 1.2, 0.8]), at, 1.0);
                    }
                    if selected && self.rts {
                        let ring = Mat4::from_scale_rotation_translation(Vec3::new(1.0, 0.05, 1.0), Quat::IDENTITY, at + Vec3::Y * 0.08);
                        renderer.submit(MeshId::Cylinder, InstanceRaw::new(ring, [0.25, 1.25, 0.65, 1.0]), at, 1.2);
                    }
                }
                HumanState::Alive | HumanState::Grabbed(_) => {
                    let y = amoeba_height(h.pos.x, h.pos.y).max(0.0);
                    let grabbed = matches!(h.state, HumanState::Grabbed(_));
                    let at = Vec3::new(h.pos.x, y, h.pos.y);
                    let pose = SoldierPose {
                        ground: at,
                        yaw: h.yaw,
                        stride: if grabbed { 0.0 } else { (h.speed / 4.5).clamp(0.0, 1.0) },
                        phase: h.phase,
                        move_angle: 0.0,
                        lean: if grabbed { 0.45 } else { 0.0 },
                        recoil: 0.0,
                        reload: 0.0,
                        death: if grabbed { 0.75 } else { 0.0 },
                        weapon: h.role.weapon(),
                        unarmed: if h.role.armed() || (h.role == HumanRole::Farmer && self.alert >= 25.0) { None } else { Some(0.0) },
                        seated: false,
                        crouch: 0.0,
                        prone: 0.0,
                        sights: 0.0,
                        tilt: 0.0,
                        offhand: None,
                        haul: None,
                        outfit: h.role.outfit(h.seed),
                        tint: [1.0; 4],
                    };
                    soldier::submit_soldier(renderer, &pose);
                    // Police & military flashlights sweep the dark valley!
                    if h.role.armed() && !grabbed {
                        let fwd = Vec3::new(h.yaw.sin(), -0.18, h.yaw.cos()).normalize();
                        renderer.push_point_light(at + Vec3::Y * 1.4 + fwd * 3.0, 11.0, [0.95, 0.96, 1.0], 1.5);
                    }
                }
            }
        }

        // 8. Military convoy truck parked at north road once military arrives
        if let Some(tp) = self.truck_pos {
            let at = Vec3::new(tp.x, 0.0, tp.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::ONE, Quat::from_rotation_y(PI), at);
            renderer.submit(MeshId::Truck, InstanceRaw::new(m, [0.42, 0.48, 0.36, 1.0]), at + Vec3::Y * 1.5, 5.5);
            renderer.push_point_light(at + Vec3::new(0.0, 1.5, -5.0), 18.0, [1.0, 0.95, 0.80], 2.5);
        }

        // 9. Infectious spore clouds (crisp green mist without blinding billboards)
        for s in &self.spores {
            let at = Vec3::new(s.pos.x, 1.1, s.pos.y);
            glow(renderer, at, (s.radius * 0.45).min(2.2), [140, 245, 70], (s.life / 8.0).clamp(0.08, 0.30));
        }
    }

    pub(super) fn render_alpha_amoeba(&self, renderer: &mut Renderer) {
        let p = self.controlled_world_pos();
        let stage_scale = match self.stage {
            1 => 0.95,
            2 => 1.32,
            _ => 1.72,
        };
        let t = self.elapsed;
        let in_water = self.layer == Layer::Surface && lake_dist(self.pos.x, self.pos.y) < 0.98;
        let pulse = 1.0 + 0.08 * (t * 4.2).sin();
        let swim_wiggle = (t * 5.2).sin() * (0.08 + 0.10 * (self.vel.length() / 6.0).min(1.0));

        // Sculpted aquatic/amphibious chimera organism mesh
        let core_scale = Vec3::new(pulse, 1.0 / pulse.sqrt(), 1.0 + 0.05 * (t * 4.2).cos()) * stage_scale;
        let m = Mat4::from_scale_rotation_translation(core_scale, Quat::from_rotation_y(self.yaw + swim_wiggle), p);
        let core_col = if self.stage == 1 {
            [0.85, 1.05, 1.05, 1.0]
        } else if self.stage == 2 {
            [0.95, 1.05, 0.85, 1.0]
        } else {
            [1.18, 0.72, 0.78, 1.0]
        };
        renderer.submit(MeshId::AmoebaBody, InstanceRaw::new(m, core_col), p + Vec3::Y * 0.3, stage_scale * 1.4);

        // Subtle glowing bioluminescent aura & water surface ripple
        glow(renderer, p + Vec3::Y * (0.28 * stage_scale), 0.55 * stage_scale, [110, 255, 220], 0.32);
        renderer.push_point_light(p + Vec3::Y * 0.9, 8.5 * stage_scale, [0.18, 0.95, 0.82], 2.0);
        if in_water {
            let ripple = 0.8 + (t * 1.5).fract() * 1.6;
            let rm = Mat4::from_scale_rotation_translation(Vec3::new(ripple, 0.03, ripple), Quat::IDENTITY, Vec3::new(p.x, 0.03, p.z));
            renderer.submit(MeshId::Cylinder, InstanceRaw::new(rm, [0.30, 0.95, 0.92, 0.45 * (1.0 - (t * 1.5).fract())]), p, ripple);
        }
    }
}
