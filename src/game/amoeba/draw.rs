//! Draws everything that lives in the valley and in the nest.

pub(super) mod hosts;
pub(super) mod rig;
pub(super) mod hands;

use super::*;
use super::avatar::deep;
use super::fauna::ALIVE_RANGE;
use rig::{Build, Pose};
use wiel_engine::types::Sprite;

/// Bodies of the four forms of the Alpha, and their size.
pub(super) fn alpha_build(stage: u8) -> (&'static Build, f32) {
    match stage {
        0 | 1 => (&rig::LARVA, 1.0),
        2 => (&rig::STALKER, 1.0),
        3 => (&rig::PREDATOR, 0.96),
        _ => (&rig::APEX, 0.86),
    }
}

pub(super) fn strain_build(kind: UnitKind) -> (&'static Build, f32) {
    match kind {
        UnitKind::Leaper => (&rig::LEAPER, 1.12),
        UnitKind::Abductor => (&rig::ABDUCTOR, 0.95),
        UnitKind::Spitter => (&rig::SPITTER, 1.08),
        UnitKind::Brute => (&rig::BRUTE, 1.0),
    }
}

/// Where what is drawn is seen from.
#[derive(Copy, Clone)]
struct Sight {
    eye: Vec3,
    /// Meters from which nothing small is drawn.
    far: f32,
}

impl Sight {
    fn sees(&self, p: Vec3, far: f32) -> bool {
        p.distance_squared(self.eye) < (far * self.far).powi(2)
    }
}

const MARK_OURS: [f32; 4] = [0.20, 1.0, 0.45, 1.0];

impl AmoebaGame {
    /// Renders the meteorite intro, aquatic amoeba, wildlife, tunnels, creep, nest chamber entities,
    /// wall-glued abducted humans, chimera swarm and valley humans/military.
    pub fn render(&self, renderer: &mut Renderer, camera: &TacticalCamera) {
        if !self.active {
            return;
        }

        // From high above everything is farther than it looks from the ground
        let eye = camera.eye_position();
        let sight = Sight { eye, far: if self.rts { 1.0 + self.rts_zoom / 90.0 } else { 1.0 } };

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
                self.render_meteor_trail(renderer, eye, p, t, scale);
                renderer.push_point_light(p, 48.0, [1.0, 0.50, 0.16], 7.0);
            } else {
                // Expanding glowing water shockwave ring at impact (crisp & unobtrusive)
                let k = ((t - FALL_END) / (INTRO_END - FALL_END)).clamp(0.0, 1.0);
                let hit = Vec3::new(IMPACT.x, 0.16, IMPACT.y);
                for (late, tint) in [(0.0f32, 0.9f32), (0.16, 0.6), (0.32, 0.4)] {
                    let k = (k - late).max(0.0);
                    let r = 1.0 + k * 22.0;
                    let ring = Mat4::from_scale_rotation_translation(Vec3::new(r, 1.0, r), Quat::IDENTITY, hit + Vec3::Y * 0.02);
                    renderer.submit(MeshId::AmoebaRipple, InstanceRaw::new(ring, [0.55 * tint, 0.95 * tint, 0.95 * tint, 1.0]), hit, r);
                }
                glow(renderer, hit + Vec3::Y * (0.8 + k * 1.4), 2.4 * (1.0 - k * 0.5), [140, 240, 230], 0.42 * (1.0 - k));
            }
        }

        // Meteorite bioluminescent glow resting in the lake crater
        let crater = Vec3::new(IMPACT.x, amoeba_height(IMPACT.x, IMPACT.y) + 0.8, IMPACT.y);
        let pulse = 0.7 + 0.3 * (self.elapsed * 3.0).sin();
        renderer.push_point_light(crater + Vec3::Y * 0.8, 12.0, [0.16, 0.95, 0.76], 2.2 * pulse);

        // 2. The Alpha, or what the player sees of the body from inside
        if self.intro.map_or(true, |t| t > FALL_END + 0.6) && !(self.body() == Body::Alpha && self.body_hidden()) {
            self.render_alpha(renderer);
        }
        self.render_own_hands(renderer, camera);

        // Only the Alpha, the Heart and captives are visible underground.
        if self.nest_built && self.layer == Layer::Nest {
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
            self.render_people(renderer, &sight);
            return;
        }

        // 3. Animals and plants of the lake and the farm, and what is left of the dead
        self.render_wildlife(renderer, &sight);
        self.render_corpses(renderer, &sight);

        // 4. Render creep patches & tunnel mouths
        for c in &self.creep {
            let at = Vec3::new(c.pos.x, amoeba_height(c.pos.x, c.pos.y).max(0.0) + 0.10, c.pos.y);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(c.radius, 1.0, c.radius), Quat::from_rotation_y(c.pos.x), at);
            renderer.submit(MeshId::AmoebaCreep, InstanceRaw::new(m, [1.0; 4]), at, c.radius * 1.5);
        }
        for t in &self.tunnels {
            let at = Vec3::new(t.pos.x, amoeba_height(t.pos.x, t.pos.y).max(0.0), t.pos.y);
            // The original hive gate spans a road. Here the ribs hug a small burrow.
            let m = Mat4::from_scale_rotation_translation(Vec3::new(0.26, 0.11, 0.26), Quat::IDENTITY, at);
            renderer.submit(MeshId::HiveMouth, InstanceRaw::new(m, [0.68, 0.18, 0.28, 1.0]), at, 2.5);
            renderer.push_point_light(at + Vec3::Y * 0.9, 9.0, [0.22, 0.95, 0.72], 1.8 * pulse);
        }

        // 5. The swarm
        for (i, u) in self.units.iter().enumerate() {
            if u.alive && !(self.body() == Body::Unit(i) && self.body_hidden()) {
                self.render_unit(renderer, &sight, i, u);
            }
        }

        // 6. People: healthy, grabbed, on the wall of the nest or ours
        self.render_people(renderer, &sight);

        // 7. Police and army on wheels
        self.draw_convoy(renderer);

        // 8. Infectious spore clouds (crisp green mist without blinding billboards)
        for s in &self.spores {
            let at = Vec3::new(s.pos.x, 1.1, s.pos.y);
            glow(renderer, at, (s.radius * 0.45).min(2.2), [140, 245, 70], (s.life / 8.0).clamp(0.08, 0.30));
        }
    }

    /// Fire and then smoke behind the meteorite, in one tail that gets thinner. The puffs overlap, and they flow
    /// back along it as the rock goes on.
    fn render_meteor_trail(&self, renderer: &mut Renderer, eye: Vec3, rock: Vec3, t: f32, scale: f32) {
        let space = t < SPACE_END;
        let back = (self.meteor_pos((t - 0.05).max(if space { 0.0 } else { SPACE_END })) - self.meteor_pos(t + 0.05)).normalize_or(Vec3::Y);
        // In space the next moment is the one before the sky, which is another place
        let back = if space { Vec3::new(0.0, 0.2, -1.0).normalize() } else { back };
        let side = back.any_orthonormal_vector();
        let other = back.cross(side);
        let long = if space { 20.0 } else { 62.0 };
        const PUFFS: usize = 72;
        let flow = t * 9.0;
        // From the end to the rock, so that the fire stays over the smoke
        for k in (0..PUFFS).rev() {
            let s = (k as f32 + flow.fract()) / PUFFS as f32;
            // The number of the puff goes with it as it moves back
            let own = (k as f32 - flow.floor()) * 2.399;
            // Closer together near the rock, where they are hotter
            let along = scale * 0.55 + long * s * (0.35 + 0.65 * s);
            let wobble = scale * (0.12 + 0.55 * s);
            let at = rock + back * along + (side * own.sin() + other * (own * 1.31).cos()) * wobble;
            let size = scale * (1.15 - 0.62 * s) * (0.88 + 0.12 * (own * 3.7).sin());
            // Nothing covers the view when the tail goes by the camera
            let clear = ((at.distance(eye) - size * 1.5) / (size * 3.0)).clamp(0.0, 1.0);
            let heat = (1.0 - s * if space { 1.15 } else { 2.2 }).max(0.0);
            let shade = 14.0 + 96.0 * (s * 1.6).min(1.0);
            let alpha = 235.0 * (1.0 - s).powf(0.8) * clear;
            if alpha < 3.0 {
                continue;
            }
            renderer.submit_sprite(Sprite { pos: at.to_array(), size, color: [shade as u8, shade as u8, (shade * 1.04) as u8, alpha as u8], turn: own, heat, erosion: 0.08 + 0.36 * s });
        }
        glow(renderer, rock + back * scale * 0.9, scale * 2.4, [255, 96, 30], 0.20);
    }

    /// Sandbox: looks at the body under control from `angle` around its front.
    pub(super) fn frame_body(&self, [angle, height, distance]: [f32; 3], camera: &mut TacticalCamera) {
        let (tall, yaw) = match self.body() {
            Body::Alpha => (alpha_build(self.stage).0.middle, self.yaw),
            Body::Unit(i) => (strain_build(self.units[i].kind).0.middle, self.units[i].yaw),
            Body::Host(i) => (1.0, self.humans[i].yaw),
        };
        let look = self.controlled_world_pos() + Vec3::Y * tall * 0.9;
        let a = yaw + angle;
        camera.mode = wiel_engine::camera::CameraMode::Tactical3rd;
        camera.cinematic = Some((look + Vec3::new(a.sin() * distance, height, a.cos() * distance), look));
    }

    /// How the Alpha stands or swims now.
    fn alpha_pose(&self) -> (&'static Build, Pose) {
        let (build, scale) = alpha_build(self.stage);
        let p = self.alpha_world_pos();
        let nest = self.layer == Layer::Nest;
        let swims = !nest && self.swimming();
        let s = &self.steps.alpha;
        // The larva has no feet: its middle is its place. The others go down to the ground.
        let at = if swims || build.legs.is_empty() { p + Vec3::Y * if swims { 0.0 } else { 0.10 } } else { p - Vec3::Y * if nest { 0.4 } else { 0.25 } };
        let nose = -s.rise.atan2(s.speed.max(1.2)) * 0.85;
        let leaping = !nest && !swims && self.feet > amoeba_height(p.x, p.z) + 0.9 && s.rise.abs() > 1.5;
        let pose = Pose {
            at: if leaping { at + Vec3::Y * build.middle * scale } else { at },
            yaw: self.yaw,
            scale,
            time: self.elapsed,
            phase: s.phase,
            pace: s.speed / 3.0,
            strike: if self.body() == Body::Alpha { self.strike } else { 0.0 },
            swim: if swims { Some(nose.clamp(-1.1, 1.1)) } else { leaping.then_some(nose.clamp(-0.6, 0.6)) },
            dead: 0.0,
            tint: [1.0; 4],
            near: true,
        };
        (build, pose)
    }

    /// Place of the Alpha, also when the player is in another body.
    fn alpha_world_pos(&self) -> Vec3 {
        if self.layer == Layer::Nest {
            Vec3::new(self.nest_pos.x, NEST_POS.y + 0.4 + self.jump_y, self.nest_pos.y)
        } else if self.swimming() {
            Vec3::new(self.pos.x, self.swim_y, self.pos.y)
        } else {
            Vec3::new(self.pos.x, self.feet + 0.25, self.pos.y)
        }
    }

    fn render_alpha(&self, renderer: &mut Renderer) {
        let (build, pose) = self.alpha_pose();
        rig::draw(renderer, build, &pose);
        let light = match self.stage {
            0 | 1 => [0.18, 0.95, 0.82],
            2 => [0.62, 0.95, 0.30],
            3 => [1.0, 0.34, 0.16],
            _ => [1.0, 0.46, 0.18],
        };
        let tall = build.middle * pose.scale;
        renderer.push_point_light(pose.at + Vec3::Y * (tall + 0.7), 5.5 + 1.2 * self.stage as f32, light, 1.3);
        let swims = self.layer == Layer::Surface && self.swimming();
        if swims {
            self.render_ripples(renderer, pose.at, self.steps.alpha.speed, self.elapsed);
        }
        if self.rts && self.layer == Layer::Surface {
            let at = if swims { Vec3::new(pose.at.x, 0.04, pose.at.z) } else { pose.at + Vec3::Y * 0.06 };
            render_mark(renderer, at, 1.0 + 0.32 * self.stage as f32, [0.25, 0.75, 1.0, 1.0]);
        }
    }

    /// Threads of light on the water over somebody who swims close to the surface.
    fn render_ripples(&self, renderer: &mut Renderer, p: Vec3, speed: f32, time: f32) {
        let close = 1.0 - ((-p.y - 0.3) / 1.0).clamp(0.0, 1.0);
        if close <= 0.0 {
            return;
        }
        for k in 0..3 {
            let t = (time * (0.45 + 0.08 * speed.min(6.0)) + k as f32 / 3.0).fract();
            let r = 0.55 + t * (1.5 + 0.12 * speed.min(6.0));
            // Behind, they fade into the color of the water
            let light = close * (1.0 - t) * 0.20;
            if light < 0.03 {
                continue;
            }
            let at = Vec3::new(p.x, 0.035, p.z);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(r, 1.0, r), Quat::IDENTITY, at);
            renderer.submit(MeshId::AmoebaRipple, InstanceRaw::new(m, [light * 0.62, light, light, 1.0]), at, r);
        }
    }

    fn render_unit(&self, renderer: &mut Renderer, sight: &Sight, i: usize, u: &ChimeraUnit) {
        let at = Vec3::new(u.pos.x, u.y, u.pos.y);
        if !sight.sees(at, 190.0) {
            return;
        }
        let (build, scale) = strain_build(u.kind);
        let steps = self.steps.units.get(i).copied().unwrap_or_default();
        let mine = self.body() == Body::Unit(i);
        let wet = deep(u.pos) && u.y < -0.3;
        let leap = u.leap.map(|l| {
            let d = l.to - l.from;
            let up = d.y + (1.0 - 2.0 * l.t) * 3.0;
            (-up.atan2(d.x.hypot(d.z).max(0.5))).clamp(-0.8, 0.8)
        });
        let swim = leap.or(wet.then(|| (-steps.rise.atan2(steps.speed.max(1.2))).clamp(-1.0, 1.0)));
        let pose = Pose {
            at: if swim.is_some() { at + Vec3::Y * build.middle * scale } else { at },
            yaw: u.yaw,
            scale,
            time: self.elapsed + i as f32 * 1.37,
            phase: steps.phase,
            pace: steps.speed / 2.5,
            strike: if mine { self.strike } else { steps.strike },
            swim,
            dead: 0.0,
            // Hurt ones are darker
            tint: { let k = 0.62 + 0.38 * (u.hp / u.kind.max_hp()).clamp(0.0, 1.0); [k, k, k, 1.0] },
            near: sight.sees(at, 38.0),
        };
        rig::draw(renderer, build, &pose);
        if self.rts && u.selected {
            let y = if wet { 0.04 } else { u.y + 0.06 };
            render_mark(renderer, Vec3::new(at.x, y, at.z), if u.kind == UnitKind::Brute { 1.55 } else { 1.15 }, MARK_OURS);
        }
    }

    fn render_wildlife(&self, renderer: &mut Renderer, sight: &Sight) {
        for w in &self.wildlife {
            let at = Vec3::new(w.pos.x, w.y, w.pos.y);
            let far = match w.kind {
                WildlifeKind::Cow | WildlifeKind::Dog => ALIVE_RANGE,
                WildlifeKind::Fish => 55.0,
                _ => 45.0,
            };
            if w.alive && sight.sees(at, far) {
                draw_animal(renderer, w.kind, at, w.yaw, w.phase, w.pace, w.home.x, self.elapsed, 0.0);
            }
        }
    }

    fn render_corpses(&self, renderer: &mut Renderer, sight: &Sight) {
        for c in &self.corpses {
            if c.meat <= 0.0 || !sight.sees(c.pos, 90.0) {
                continue;
            }
            // It falls, and what is eaten goes down until only the bones are left
            let fall = (c.age * 2.4).clamp(0.0, 1.0);
            let left = c.meat.clamp(0.0, 1.0);
            let size = 0.55 + 0.45 * left.sqrt();
            let pale = 0.55 + 0.45 * left;
            // Length of the trunk, and where it lies from the place of the feet
            let (long, trunk) = match c.kind {
                CorpseKind::Human(role, seed) => {
                    hosts::render_dead(renderer, c.pos, c.yaw, role, seed, fall, left);
                    (0.85, Vec3::NEG_Z * 1.05)
                }
                CorpseKind::Animal(kind) => {
                    if left > 0.12 {
                        draw_animal(renderer, kind, c.pos, c.yaw, 0.0, 0.0, 0.0, 0.0, fall);
                    }
                    match kind {
                        WildlifeKind::Cow => (1.5, Vec3::NEG_X * 0.95),
                        WildlifeKind::Dog => (0.7, Vec3::NEG_X * 0.42),
                        _ => (0.25, Vec3::ZERO),
                    }
                }
                CorpseKind::Unit(kind) => {
                    let (build, scale) = strain_build(kind);
                    if left > 0.12 {
                        let pose = Pose { at: c.pos, yaw: c.yaw, scale: scale * size, time: 0.0, phase: 0.0, pace: 0.0, strike: 0.0, swim: None, dead: fall, tint: [pale * 0.8, pale * 0.8, pale * 0.8, 1.0], near: false };
                        rig::draw(renderer, build, &pose);
                    }
                    (build.middle.max(0.7) * 1.1, Vec3::ZERO)
                }
            };
            // The ribs come out of the trunk when a good part has been eaten
            let open = ((0.78 - left) / 0.45).clamp(0.0, 1.0);
            if open <= 0.0 {
                continue;
            }
            let at = c.pos + Quat::from_rotation_y(c.yaw) * trunk + Vec3::Y * 0.02;
            let wide = long * (0.65 + 0.35 * open);
            let m = Mat4::from_scale_rotation_translation(Vec3::new(wide, long * (0.25 + 0.65 * open), wide), Quat::from_rotation_y(c.yaw), at);
            renderer.submit(MeshId::AmoebaRibs, InstanceRaw::new(m, [1.0; 4]), at, long);
        }
    }
}

/// Mark on the ground under who is selected. It turns the light on over whatever color the ground has.
pub(super) fn render_mark(renderer: &mut Renderer, at: Vec3, r: f32, tint: [f32; 4]) {
    let m = Mat4::from_scale_rotation_translation(Vec3::new(r, 1.0, r), Quat::from_rotation_y(PI * 0.25), at);
    renderer.submit(MeshId::AmoebaMark, InstanceRaw::new(m, tint), at, r);
}

/// An animal or a plant at `at`; `dead` lays it on its side.
#[allow(clippy::too_many_arguments)]
fn draw_animal(renderer: &mut Renderer, kind: WildlifeKind, at: Vec3, yaw: f32, phase: f32, pace: f32, seed: f32, time: f32, dead: f32) {
    let vary = 1.0 + 0.14 * (seed * 7.3).sin();
    let mut put = |mesh: MeshId, m: Mat4, tint: [f32; 4], r: f32| renderer.submit(mesh, InstanceRaw::new(m, tint), at + Vec3::Y * 0.4, r);
    let lying = |tall: f32| Mat4::from_translation(at + Vec3::Y * tall * 0.30 * dead) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(dead * 1.5);
    match kind {
        WildlifeKind::Fish => {
            let beat = phase.sin() * (1.0 - dead);
            let m = Mat4::from_translation(at) * Mat4::from_rotation_y(yaw - beat * 0.10) * Mat4::from_rotation_z(dead * 1.6) * Mat4::from_scale(Vec3::splat(1.35 * vary));
            let tint = if (seed * 3.1).sin() > 0.3 { [1.15, 0.92, 0.70, 1.0] } else { [1.0; 4] };
            put(MeshId::AmoebaFish, m, tint, 1.0);
            put(MeshId::AmoebaFishTail, m * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.22)) * Mat4::from_rotation_y((phase - 0.9).sin() * 0.55 * (1.0 - dead)), tint, 1.0);
        }
        WildlifeKind::Frog => {
            let hop = phase.sin().max(0.0) * (1.0 - dead);
            let m = Mat4::from_translation(at) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(dead * 3.0) * Mat4::from_rotation_x(-(phase.cos()) * 0.55 * hop.min(1.0)) * Mat4::from_scale(Vec3::new(1.4, 1.4 * (1.0 - 0.12 * hop), 1.4 * (1.0 + 0.28 * hop)) * vary);
            put(MeshId::AmoebaFrog, m, [1.0; 4], 0.8);
        }
        WildlifeKind::Insect => {
            let m = Mat4::from_translation(at) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z((phase * 3.0).sin() * 0.18 + dead * 3.0) * Mat4::from_scale(Vec3::splat(1.3 * vary));
            put(MeshId::AmoebaInsect, m, [1.0; 4], 0.8);
        }
        WildlifeKind::Plant => {
            let breath = 1.0 + 0.05 * (time * 1.6 + seed).sin();
            let m = Mat4::from_translation(at + Vec3::Y * 0.10) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::new(0.75, 0.75 * breath, 0.75) * vary);
            put(MeshId::SporePod, m, [0.32, 0.95, 0.55, 1.0], 1.2);
        }
        WildlifeKind::Dog | WildlifeKind::Cow => {
            let cow = kind == WildlifeKind::Cow;
            let (body, leg, size, swing) = if cow { (MeshId::AmoebaCow, MeshId::AmoebaCowLeg, 1.05 * vary, 0.36) } else { (MeshId::AmoebaDog, MeshId::AmoebaDogLeg, 1.05, 0.46) };
            let m = lying(if cow { 1.0 } else { 0.5 }) * Mat4::from_scale(Vec3::splat(size));
            let bob = (phase * 2.0).sin() * 0.012 * pace;
            put(body, m * Mat4::from_translation(Vec3::Y * bob), [1.0; 4], 1.8);
            // Hips from the body: two ahead and two behind. They go by diagonals, as they do.
            let hips: [(f32, f32, f32); 2] = if cow { [(0.21, 0.78, 0.44), (0.22, 0.78, -0.58)] } else { [(0.105, 0.42, 0.195), (0.110, 0.42, -0.23)] };
            for (k, (x, y, z)) in hips.into_iter().enumerate() {
                for side in [1.0f32, -1.0] {
                    let beat = phase + if (k == 0) == (side > 0.0) { 0.0 } else { PI };
                    let bend = beat.sin() * swing * pace * (1.0 - dead) - dead * 0.35 * if k == 0 { 1.0 } else { -1.0 };
                    put(leg, m * Mat4::from_translation(Vec3::new(x * side, y, z)) * Mat4::from_rotation_x(bend), [1.0; 4], 1.8);
                }
            }
        }
    }
}
