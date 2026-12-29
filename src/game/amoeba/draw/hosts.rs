//! People of the valley: healthy, dragged, glued to the wall of the nest, taken by the organism or dead.

use super::*;
use crate::game::soldier::Skeleton;
use crate::game::zombie::flesh::{HEAD, LEFT_ARM, LEFT_LEG, RIGHT_ARM, RIGHT_LEG};

/// Flesh of a mutated host, over the pale one that all creatures share.
const RAW: [f32; 4] = [1.05, 0.42, 0.40, 1.0];

/// Somebody standing still with empty hands.
fn standing(at: Vec3, yaw: f32, role: HumanRole, seed: usize) -> SoldierPose {
    SoldierPose {
        ground: at,
        yaw,
        stride: 0.0,
        phase: 0.0,
        move_angle: 0.0,
        lean: 0.0,
        recoil: 0.0,
        reload: 0.0,
        death: 0.0,
        weapon: role.weapon(),
        unarmed: Some(0.0),
        seated: false,
        crouch: 0.0,
        prone: 0.0,
        sights: 0.0,
        tilt: 0.0,
        offhand: None,
        haul: None,
        outfit: role.outfit(seed),
        tint: [1.0; 4],
    }
}

/// Somebody who died: `fall` goes from 0 to 1 while they drop, and `left` from 1 to 0 as they are eaten.
pub(super) fn render_dead(renderer: &mut Renderer, at: Vec3, yaw: f32, role: HumanRole, seed: usize, fall: f32, left: f32) {
    if left <= 0.12 {
        return;
    }
    let pose = SoldierPose { death: fall.max(0.01), ..standing(at, yaw, role, seed) };
    // The limbs go first
    let order = if seed % 2 == 0 { [LEFT_ARM, RIGHT_LEG, RIGHT_ARM, LEFT_LEG] } else { [RIGHT_LEG, LEFT_ARM, LEFT_LEG, RIGHT_ARM] };
    let lost = order.iter().zip([0.72, 0.54, 0.38, 0.24]).filter(|(_, limit)| left < *limit).fold(0, |bits, (b, _)| bits | b);
    let k = 0.55 + 0.45 * left;
    let skeleton = soldier::pose(&pose, &pose.outfit.frame(renderer));
    skeleton.submit(renderer, pose.outfit, [k, k * 0.86, k * 0.84, 1.0], None, lost);
}

/// What came out of a host: a maw instead of the head, a blade instead of an arm and tentacles in the back.
fn render_mutation(renderer: &mut Renderer, s: &Skeleton, yaw: f32, time: f32, strike: f32) {
    let hit = rig::blow(strike);
    let joints = s.joints();
    let center = joints[0];
    let turn = Quat::from_rotation_y(yaw);
    let (ahead, up, right) = (turn * Vec3::Z, Vec3::Y, turn * Vec3::NEG_X);
    let gape = 1.0 + 0.10 * (time * 5.0).sin() + 0.35 * hit;
    let maw = s.head * Mat4::from_rotation_x(0.42 - 0.3 * hit) * Mat4::from_scale(Vec3::new(1.15 * gape, 1.15, 1.15 * gape));
    renderer.submit(MeshId::AmoebaMaw, InstanceRaw::new(maw, [1.0; 4]), center, 1.4);
    renderer.submit(MeshId::AmoebaGrowth, InstanceRaw::new(s.body, [1.0; 4]), center, 1.4);
    // The arm: swollen down to the elbow, and the blade almost to the ground
    let (shoulder, elbow) = (joints[1], joints[5]);
    let out = shoulder + (elbow - shoulder).lerp(ahead * 0.30 + up * 0.05, hit) * 1.25;
    renderer.submit(MeshId::AmoebaLimb, InstanceRaw::new(rig::stretch(shoulder, out, right, 0.125), RAW), center, 1.6);
    let wrist = out + (ahead * (0.42 + 0.35 * hit) - up * (0.40 - 0.50 * hit)).normalize() * 0.30;
    renderer.submit(MeshId::AmoebaLimb, InstanceRaw::new(rig::stretch(out, wrist, right, 0.105), RAW), center, 1.6);
    let edge = (ahead * (0.55 + hit) - up * (0.75 - 0.75 * hit)).normalize();
    renderer.submit(MeshId::AmoebaBlade, InstanceRaw::new(rig::stretch(wrist, wrist + edge * 1.05, up, 1.05), RAW), center, 1.9);
    let back = s.body.transform_point3(Vec3::new(0.0, 0.36, -0.10));
    for (k, (side, rise)) in [(-1.0f32, 0.9f32), (1.0, 0.75), (-1.0, 0.15), (1.0, 0.05)].into_iter().enumerate() {
        let dir = right * side * 0.8 + up * rise - ahead * 0.45;
        rig::Arc {
            root: back + right * side * 0.07 - up * (0.10 * (k / 2) as f32),
            dir: dir.lerp(ahead + up * 0.2, hit * 0.7),
            side: (right * side).cross(up).normalize_or(ahead),
            links: 6,
            long: 1.05 - 0.12 * k as f32,
            thick: 0.040,
            curl: -0.22 * side,
            sway: 0.22,
            time: time * 2.6 + k as f32 * 1.9,
        }
        .each(|mesh, m| renderer.submit(mesh, InstanceRaw::new(m, RAW), center, 2.0));
    }
}

impl AmoebaGame {
    pub(super) fn render_people(&self, renderer: &mut Renderer, sight: &Sight) {
        for (i, h) in self.humans.iter().enumerate() {
            if matches!(h.state, HumanState::Cocooned { .. }) != (self.layer == Layer::Nest) {
                continue;
            }
            let at = Vec3::new(h.pos.x, h.y, h.pos.y);
            let mine = self.body() == Body::Host(i);
            match h.state {
                HumanState::Dead => {}
                HumanState::Cocooned { slot, mode, .. } => self.render_cocoon(renderer, sight, h, slot, mode),
                HumanState::Infected { covert, mutated, selected, .. } => {
                    if !sight.sees(at, 190.0) {
                        continue;
                    }
                    let strike = if mine { self.strike } else { ((h.fire_cd - 0.44) / 0.36).clamp(0.0, 1.0) };
                    if !(mine && self.body_hidden()) {
                        renderer.push_capsule_shadow(at + Vec3::Y * 0.72, 0.44);
                        let mut pose = SoldierPose { stride: (h.speed / 5.0).clamp(0.0, 1.0), phase: h.phase, ..standing(at, h.yaw, h.role, h.seed) };
                        if mutated {
                            pose.lean = 0.30 + 0.25 * rig::blow(strike);
                            pose.crouch = 0.12;
                            pose.tint = [0.80, 0.52, 0.50, 1.0];
                            let s = soldier::pose(&pose, &pose.outfit.frame(renderer));
                            s.submit(renderer, pose.outfit, pose.tint, None, HEAD | RIGHT_ARM);
                            render_mutation(renderer, &s, h.yaw, self.elapsed + i as f32 * 1.7, strike);
                        } else {
                            // In disguise nothing gives them away
                            if h.role.armed() {
                                pose.unarmed = None;
                                pose.recoil = if mine { self.strike * 0.6 } else { 0.0 };
                            }
                            soldier::submit_soldier(renderer, &pose);
                        }
                    }
                    if self.rts && (selected || (mine && covert)) {
                        let tint = if selected { MARK_OURS } else { [0.25, 0.75, 1.0, 1.0] };
                        render_mark(renderer, at + Vec3::Y * 0.06, 0.95, tint);
                    }
                }
                HumanState::Alive | HumanState::Grabbed(_) => {
                    if !sight.sees(at, 190.0) {
                        continue;
                    }
                    let grabbed = matches!(h.state, HumanState::Grabbed(_));
                    let limp = grabbed || h.stun > 0.0;
                    renderer.push_capsule_shadow(at + Vec3::Y * 0.72, 0.44);
                    let armed = h.role.armed() || (h.role == HumanRole::Farmer && self.alert >= 25.0);
                    let aims = armed && h.foe.is_some() && !limp;
                    let pose = SoldierPose {
                        stride: if limp { 0.0 } else { (h.speed / 4.5).clamp(0.0, 1.0) },
                        phase: h.phase,
                        lean: if limp { 0.45 } else { 0.0 },
                        death: if grabbed { 0.75 } else { 0.0 },
                        crouch: if h.stun > 0.0 && !grabbed { 0.8 } else { 0.0 },
                        sights: if aims { 1.0 } else { 0.0 },
                        // Those who run away have their hands up
                        unarmed: if armed && !limp { None } else { Some(if h.flight > 0.0 && !limp { 0.8 } else { 0.0 }) },
                        ..standing(at, h.yaw, h.role, h.seed)
                    };
                    soldier::submit_soldier(renderer, &pose);
                    // Flashlights sweep the dark valley
                    if h.role.armed() && !limp && sight.sees(at, 60.0) {
                        let fwd = Vec3::new(h.yaw.sin(), -0.18, h.yaw.cos()).normalize();
                        renderer.push_point_light(at + Vec3::Y * 1.4 + fwd * 3.0, 11.0, [0.95, 0.96, 1.0], 1.5);
                    }
                }
            }
        }
    }

    /// A victim on the wall: limp, wrapped in resin up to the chest and breathing under it.
    fn render_cocoon(&self, renderer: &mut Renderer, sight: &Sight, h: &Human, slot: usize, mode: WallMode) {
        let (pos, yaw) = cocoon_slot(slot);
        if !sight.sees(pos, 80.0) {
            return;
        }
        let breath = (self.elapsed * 1.5 + slot as f32 * 1.3).sin();
        let pose = SoldierPose {
            lean: 0.10 + 0.04 * breath,
            unarmed: Some(0.35),
            tint: [0.82, 0.74, 0.72, 1.0],
            ..standing(pos - Vec3::Y * 0.95, yaw, h.role, h.seed)
        };
        soldier::submit_soldier(renderer, &pose);
        let light: [f32; 3] = match mode {
            WallMode::Drain => [0.22, 0.95, 0.45],
            WallMode::Incubate => [1.0, 0.65, 0.18],
            WallMode::Infiltrate => [0.24, 0.85, 1.0],
        };
        let turn = Quat::from_rotation_y(yaw);
        let m = Mat4::from_scale_rotation_translation(Vec3::new(1.0 + 0.015 * breath, 1.0, 1.0 + 0.03 * breath), turn, pos);
        renderer.submit(MeshId::AmoebaCocoon, InstanceRaw::new(m, [1.0; 4]), pos, 1.6);
        // Veins that hold them, from the wall to the chest
        for side in [-1.0f32, 1.0] {
            rig::Arc {
                root: pos + turn * Vec3::new(side * 0.62, 0.75, -0.25),
                dir: turn * Vec3::new(-side * 0.55, -0.55, 0.75),
                side: turn * Vec3::new(0.0, side, 0.0),
                links: 5,
                long: 0.95,
                thick: 0.045,
                curl: -0.24,
                sway: 0.05,
                time: self.elapsed * 1.3 + slot as f32,
            }
            .each(|mesh, m| renderer.submit(mesh, InstanceRaw::new(m, RAW), pos, 1.6));
        }
        let egg = pos + turn * Vec3::new(0.0, -0.85, 0.85);
        let m = Mat4::from_scale_rotation_translation(Vec3::splat(0.50 + 0.05 * (self.elapsed * 3.0 + slot as f32).sin()), Quat::IDENTITY, egg);
        renderer.submit(MeshId::AlienEgg, InstanceRaw::new(m, [light[0], light[1], light[2], 1.0]), egg, 1.0);
        renderer.push_point_light(pos + turn * Vec3::new(0.0, 0.4, 1.2), 6.0, light, 1.6);
    }
}
