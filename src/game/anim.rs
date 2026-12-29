//! Procedural secondary motion (spring-damper physics with body-capsule rest collision) and
//! living idle animation helpers — inspired by code-driven character rigging (spring coat/hair
//! dynamics & procedural breathing/look-at).

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ids::MeshId;
use crate::game::soldier::{Gender, Outfit, Skeleton};

/// One simulated node in a damped spring chain (coat tail, whip antenna, hair strand, strap).
#[derive(Copy, Clone, Debug)]
pub struct SpringNode {
    pub pos: Vec3,
    pub vel: Vec3,
}

impl SpringNode {
    pub fn at(pos: Vec3) -> Self {
        Self { pos, vel: Vec3::ZERO }
    }
}

/// Multi-segment spring-physics chain anchored to a bone, with gravity, wind and body-capsule
/// rest collision so cloth/hair swings freely and settles naturally against the torso.
#[derive(Clone, Debug)]
pub struct SpringChain<const N: usize> {
    pub nodes: [SpringNode; N],
    pub seg_len: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub gravity: f32,
    pub rest_dir: Vec3,
    initialized: bool,
}

impl<const N: usize> SpringChain<N> {
    pub fn new(seg_len: f32, stiffness: f32, damping: f32, gravity: f32, rest_dir: Vec3) -> Self {
        Self {
            nodes: [SpringNode::at(Vec3::ZERO); N],
            seg_len,
            stiffness,
            damping,
            gravity,
            rest_dir: rest_dir.normalize_or(Vec3::NEG_Y),
            initialized: false,
        }
    }

    pub fn reset(&mut self, root: Vec3, root_rot: Quat) {
        let dir = (root_rot * self.rest_dir).normalize_or(Vec3::NEG_Y);
        for i in 0..N {
            self.nodes[i] = SpringNode::at(root + dir * (self.seg_len * (i + 1) as f32));
        }
        self.initialized = true;
    }

    /// Steps the chain forward by `dt`, colliding against an optional vertical body capsule
    /// `(cap_a, cap_b, radius)` so coat panels & hair rest naturally against the character.
    pub fn step(
        &mut self,
        dt: f32,
        root: Vec3,
        root_rot: Quat,
        wind: Vec3,
        capsule: Option<(Vec3, Vec3, f32)>,
        floor_y: f32,
    ) {
        let dt = dt.clamp(1e-4, 0.033);
        if !self.initialized || self.nodes[0].pos.distance_squared(root) > 9.0 {
            self.reset(root, root_rot);
            return;
        }
        let dir = (root_rot * self.rest_dir).normalize_or(Vec3::NEG_Y);
        let drag = (-self.damping * dt).exp();
        let mut parent = root;
        for i in 0..N {
            let target = parent + dir * self.seg_len;
            let node = &mut self.nodes[i];
            let spring_acc = (target - node.pos) * self.stiffness;
            let grav = Vec3::new(0.0, -self.gravity, 0.0);
            // Tip catches slightly more wind than root.
            let wind_force = wind * (0.45 + 0.55 * (i as f32 / N.max(1) as f32));
            node.vel = (node.vel + (spring_acc + grav + wind_force) * dt) * drag;
            node.pos += node.vel * dt;

            // Distance constraint keeps segments inextensible like real cloth/antenna/hair.
            let delta = node.pos - parent;
            let len = delta.length();
            if len > 1e-5 {
                let corrected = parent + delta * (self.seg_len / len);
                node.vel += (corrected - node.pos) * (0.35 / dt);
                node.pos = corrected;
            }

            // Body-capsule collision: cloth & hair rest cleanly on torso/hips without clipping.
            if let Some((a, b, r)) = capsule {
                let ab = b - a;
                let t = if ab.length_squared() > 1e-6 {
                    ((node.pos - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let closest = a + ab * t;
                let push = node.pos - closest;
                let dist = push.length();
                if dist < r {
                    let normal = if dist > 1e-4 { push / dist } else { Vec3::Z };
                    node.pos = closest + normal * r;
                    let into = node.vel.dot(normal);
                    if into < 0.0 {
                        node.vel -= normal * into * 1.15;
                    }
                }
            }

            if node.pos.y < floor_y + 0.03 {
                node.pos.y = floor_y + 0.03;
                node.vel.y = node.vel.y.max(0.0);
            }
            parent = node.pos;
        }
    }
}

/// Full secondary spring-physics rig attached to a character:
/// - 3-panel tactical coat/duster (back + left + right) resting against legs/hips
/// - 3-segment flexible whip radio antenna rising from the pack
/// - 3-segment ponytail hair chain (shown on female outfits)
/// - 2-segment rifle/pack lanyard strap
#[derive(Clone, Debug)]
pub struct SecondaryRig {
    pub coat_back: SpringChain<4>,
    pub coat_left: SpringChain<3>,
    pub coat_right: SpringChain<3>,
    pub antenna: SpringChain<3>,
    pub hair: SpringChain<3>,
    pub strap: SpringChain<2>,
}

impl Default for SecondaryRig {
    fn default() -> Self {
        Self::new()
    }
}

impl SecondaryRig {
    pub fn new() -> Self {
        Self {
            coat_back: SpringChain::new(0.155, 28.0, 5.2, 8.8, Vec3::new(0.0, -0.94, -0.34)),
            coat_left: SpringChain::new(0.150, 30.0, 5.4, 8.8, Vec3::new(0.30, -0.92, -0.22)),
            coat_right: SpringChain::new(0.150, 30.0, 5.4, 8.8, Vec3::new(-0.30, -0.92, -0.22)),
            antenna: SpringChain::new(0.22, 135.0, 5.8, 0.8, Vec3::new(0.08, 0.98, -0.14)),
            hair: SpringChain::new(0.115, 42.0, 6.0, 7.6, Vec3::new(0.0, -0.88, -0.47)),
            strap: SpringChain::new(0.13, 38.0, 6.2, 9.2, Vec3::new(-0.18, -0.95, 0.25)),
        }
    }

    pub fn update(&mut self, dt: f32, skel: &Skeleton, ground_y: f32, wind: Vec3) {
        let body_rot = Quat::from_mat4(&skel.body);
        let head_rot = Quat::from_mat4(&skel.head);
        let pelvis_rot = Quat::from_mat4(&skel.pelvis);

        // Capsule approximating hips + thighs so the coat rests against the body without clipping.
        let cap_top = skel.body.transform_point3(Vec3::new(0.0, 0.22, 0.0));
        let cap_bot = skel.pelvis.transform_point3(Vec3::new(0.0, -0.52, 0.02));
        let body_cap = Some((cap_bot, cap_top, 0.21));
        let head_cap = Some((
            skel.body.transform_point3(Vec3::new(0.0, 0.36, 0.0)),
            skel.head.transform_point3(Vec3::new(0.0, 0.14, 0.0)),
            0.14,
        ));

        let back_root = skel.pelvis.transform_point3(Vec3::new(0.0, 0.04, -0.16));
        let left_root = skel.pelvis.transform_point3(Vec3::new(0.16, 0.04, -0.07));
        let right_root = skel.pelvis.transform_point3(Vec3::new(-0.16, 0.04, -0.07));
        let ant_root = skel.body.transform_point3(Vec3::new(0.16, 0.44, -0.15));
        let hair_root = skel.head.transform_point3(Vec3::new(0.0, 0.07, -0.13));
        let strap_root = skel.body.transform_point3(Vec3::new(-0.14, 0.32, 0.13));

        self.coat_back.step(dt, back_root, pelvis_rot, wind * 1.15, body_cap, ground_y);
        self.coat_left.step(dt, left_root, pelvis_rot, wind, body_cap, ground_y);
        self.coat_right.step(dt, right_root, pelvis_rot, wind, body_cap, ground_y);
        self.antenna.step(dt, ant_root, body_rot, wind * 1.6, None, ground_y);
        self.hair.step(dt, hair_root, head_rot, wind * 1.25, head_cap, ground_y);
        self.strap.step(dt, strap_root, body_rot, wind * 0.7, body_cap, ground_y);
    }

    /// Renders all spring-driven attachments (tactical coat panels, whip antenna, lanyard, and
    /// ponytail for female outfits).
    pub fn render(&self, renderer: &mut Renderer, skel: &Skeleton, outfit: Outfit, show_coat: bool) {
        let center = skel.pelvis.w_axis.truncate();
        let (coat_col, trim_col) = match outfit {
            Outfit::Officer | Outfit::OfficerF => ([0.11, 0.15, 0.24, 1.0], [0.22, 0.28, 0.42, 1.0]),
            Outfit::MedicF => ([0.20, 0.28, 0.26, 1.0], [0.85, 0.24, 0.20, 1.0]),
            Outfit::Garrison | Outfit::Gi => ([0.26, 0.30, 0.21, 1.0], [0.34, 0.36, 0.26, 1.0]),
            Outfit::Wehrmacht => ([0.26, 0.28, 0.27, 1.0], [0.18, 0.20, 0.20, 1.0]),
            Outfit::ScientistM | Outfit::ScientistF => ([0.82, 0.84, 0.86, 1.0], [0.68, 0.72, 0.76, 1.0]),
            _ => ([0.20, 0.24, 0.22, 1.0], [0.34, 0.38, 0.32, 1.0]),
        };

        if show_coat {
            let back_root = skel.pelvis.transform_point3(Vec3::new(0.0, 0.04, -0.16));
            let left_root = skel.pelvis.transform_point3(Vec3::new(0.16, 0.04, -0.07));
            let right_root = skel.pelvis.transform_point3(Vec3::new(-0.16, 0.04, -0.07));
            let fwd = (skel.pelvis.z_axis.truncate()).normalize_or(Vec3::Z);
            draw_ribbon(renderer, back_root, &self.coat_back.nodes, fwd, 0.24, 0.34, 0.026, coat_col, trim_col, center);
            draw_ribbon(renderer, left_root, &self.coat_left.nodes, skel.pelvis.x_axis.truncate(), 0.16, 0.22, 0.022, coat_col, trim_col, center);
            draw_ribbon(renderer, right_root, &self.coat_right.nodes, -skel.pelvis.x_axis.truncate(), 0.16, 0.22, 0.022, coat_col, trim_col, center);
        }

        // Flexible whip radio antenna
        let ant_root = skel.body.transform_point3(Vec3::new(0.16, 0.44, -0.15));
        draw_rod(renderer, ant_root, &self.antenna.nodes, 0.014, 0.006, [0.14, 0.15, 0.17, 1.0], center);
        // Glowing red tip beacon on whip antenna so spring wave motion is super readable
        if let Some(tip) = self.antenna.nodes.last() {
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(0.032), Quat::IDENTITY, tip.pos);
            renderer.submit(MeshId::Box, InstanceRaw::new(m, [1.8, 0.32, 0.16, 1.0]), center, 1.5);
        }

        // Tactical lanyard strap
        let strap_root = skel.body.transform_point3(Vec3::new(-0.14, 0.32, 0.13));
        draw_rod(renderer, strap_root, &self.strap.nodes, 0.018, 0.014, [0.16, 0.14, 0.12, 1.0], center);

        // Female outfits get a spring-driven ponytail
        if outfit.gender() == Gender::Female {
            let hair_root = skel.head.transform_point3(Vec3::new(0.0, 0.07, -0.13));
            let hair_col = match outfit {
                Outfit::OfficerF => [0.10, 0.08, 0.07, 1.0],
                Outfit::MedicF => [0.34, 0.18, 0.10, 1.0],
                Outfit::ScientistF => [0.46, 0.34, 0.18, 1.0],
                _ => [0.18, 0.12, 0.08, 1.0],
            };
            draw_rod(renderer, hair_root, &self.hair.nodes, 0.048, 0.022, hair_col, center);
        }
    }
}

fn segment_basis(dir: Vec3, normal_hint: Vec3) -> Mat3 {
    let y = dir.normalize_or(Vec3::Y);
    let z = (normal_hint - y * normal_hint.dot(y)).normalize_or(y.any_orthonormal_vector());
    let x = y.cross(z).normalize_or(Vec3::X);
    Mat3::from_cols(x, y, z)
}

fn draw_ribbon<const N: usize>(
    renderer: &mut Renderer,
    root: Vec3,
    nodes: &[SpringNode; N],
    normal_hint: Vec3,
    w_start: f32,
    w_end: f32,
    thick: f32,
    base_col: [f32; 4],
    hem_col: [f32; 4],
    center: Vec3,
) {
    let mut prev = root;
    for (i, node) in nodes.iter().enumerate() {
        let delta = node.pos - prev;
        let len = delta.length().max(0.02);
        let t = (i + 1) as f32 / N as f32;
        let width = w_start + (w_end - w_start) * t;
        let mid = (prev + node.pos) * 0.5;
        let rot = Quat::from_mat3(&segment_basis(delta, normal_hint));
        let col = if i + 1 == N { hem_col } else { base_col };
        let m = Mat4::from_scale_rotation_translation(Vec3::new(width, len * 1.08, thick), rot, mid);
        renderer.submit(MeshId::Box, InstanceRaw::new(m, col), center, 1.6);
        prev = node.pos;
    }
}

fn draw_rod<const N: usize>(
    renderer: &mut Renderer,
    root: Vec3,
    nodes: &[SpringNode; N],
    r_start: f32,
    r_end: f32,
    col: [f32; 4],
    center: Vec3,
) {
    let mut prev = root;
    for (i, node) in nodes.iter().enumerate() {
        let delta = node.pos - prev;
        let len = delta.length().max(0.02);
        let t = (i + 1) as f32 / N as f32;
        let r = r_start + (r_end - r_start) * t;
        let mid = (prev + node.pos) * 0.5;
        let rot = Quat::from_mat3(&segment_basis(delta, Vec3::Z));
        let m = Mat4::from_scale_rotation_translation(Vec3::new(r * 2.0, len * 1.06, r * 2.0), rot, mid);
        renderer.submit(MeshId::Cylinder, InstanceRaw::new(m, col), center, 1.6);
        prev = node.pos;
    }
}

/// Computes living idle breathing + gentle tactical head look-at `(look_yaw, look_pitch)`
/// toward `focus` (e.g., player or camera) when standing within `max_dist`.
pub fn head_look_at(head_pos: Vec3, body_yaw: f32, focus: Vec3, max_dist: f32) -> Vec2 {
    let to = focus - head_pos;
    let d2 = to.length_squared();
    if d2 < 0.25 || d2 > max_dist * max_dist {
        return Vec2::ZERO;
    }
    let desired_yaw = to.x.atan2(to.z);
    let rel_yaw = (desired_yaw - body_yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    // Fade smoothly if the target is behind the character's shoulders.
    let front = (1.0 - ((rel_yaw.abs() - 0.95) / 0.65).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let horiz = Vec2::new(to.x, to.z).length().max(0.1);
    let pitch = (-to.y.atan2(horiz)).clamp(-0.35, 0.35) * front;
    Vec2::new(rel_yaw.clamp(-0.68, 0.68) * front, pitch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_chain_respects_body_capsule_and_floor() {
        let mut chain = SpringChain::<3>::new(0.15, 35.0, 5.0, 9.8, Vec3::NEG_Y);
        let root = Vec3::new(0.0, 1.0, -0.2);
        let cap = Some((Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.0, 1.2, 0.0), 0.22));
        chain.reset(root, Quat::IDENTITY);
        for _ in 0..90 {
            // Strong forward wind pushes cloth toward the capsule; it must stay outside radius.
            chain.step(1.0 / 60.0, root, Quat::IDENTITY, Vec3::new(0.0, 0.0, 12.0), cap, 0.0);
        }
        for n in &chain.nodes {
            assert!(n.pos.y >= 0.02);
            let radial = Vec2::new(n.pos.x, n.pos.z).length();
            assert!(radial >= 0.215, "clipped into body capsule: {radial}");
        }
    }
}
