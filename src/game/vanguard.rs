//! VANGUARD brand-new character animator: 7 full-body procedural animations (Katana 3-Hit Combo,
//! Superhero Landing, Aerial Front Flip, Iaido Lightning Dash, Agile Ninja Sprint, Parry Guard &
//! Living Blade Flourish) with two-bone arm/leg IK, glowing cyan slash arcs, and real curved
//! spring-physics drapery cape + twin flowing scarf ribbons.

use std::f32::consts::{PI, TAU};

use glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::anim::{head_look_at, SpringChain, SpringNode};
use crate::game::ids::MeshId;
use crate::game::models::vanguard::{BOOT, FOREARM, HIP_HEIGHT, SHIN, THIGH, UPPER_ARM};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum VanguardAnim {
    KatanaCombo,
    HeroLanding,
    FrontFlip,
    IaidoDash,
    NinjaSprint,
    ParryGuard,
    HeroIdle,
}

impl VanguardAnim {
    pub const ALL: [Self; 7] = [
        Self::KatanaCombo,
        Self::HeroLanding,
        Self::FrontFlip,
        Self::IaidoDash,
        Self::NinjaSprint,
        Self::ParryGuard,
        Self::HeroIdle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::KatanaCombo => "KATANA 3-HIT COMBO (360 CLEAVE)",
            Self::HeroLanding => "SUPERHERO 3-POINT LANDING",
            Self::FrontFlip => "AERIAL FRONT FLIP / SOMERSAULT",
            Self::IaidoDash => "IAIDO LIGHTNING DRAW & SLASH",
            Self::NinjaSprint => "AGILE CYBER-NINJA SPRINT",
            Self::ParryGuard => "HIGH PARRY & DEFLECT GUARD",
            Self::HeroIdle => "LIVING HERO IDLE & BLADE FLOURISH",
        }
    }
}

/// Trail sample of the katana tip for glowing plasma slash arcs.
#[derive(Copy, Clone, Debug)]
struct TrailPoint {
    base: Vec3,
    tip: Vec3,
    alpha: f32,
}

pub struct VanguardActor {
    /// 5-segment curved crimson-lined drapery cape hanging from shoulders
    cape: SpringChain<5>,
    /// Left & right flowing cyber-scarf ribbons streaming from the collar
    scarf_l: SpringChain<5>,
    scarf_r: SpringChain<5>,
    trail: [TrailPoint; 10],
    trail_head: usize,
}

impl Default for VanguardActor {
    fn default() -> Self {
        Self::new()
    }
}

impl VanguardActor {
    pub fn new() -> Self {
        Self {
            cape: SpringChain::new(0.22, 24.0, 4.4, 8.2, Vec3::new(0.0, -0.90, -0.44)),
            scarf_l: SpringChain::new(0.19, 20.0, 3.6, 5.2, Vec3::new(0.32, -0.62, -0.72)),
            scarf_r: SpringChain::new(0.19, 20.0, 3.6, 5.2, Vec3::new(-0.32, -0.62, -0.72)),
            trail: [TrailPoint { base: Vec3::ZERO, tip: Vec3::ZERO, alpha: 0.0 }; 10],
            trail_head: 0,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// Evaluates full-body animation, steps the curved spring-physics cape & twin scarves, and
    /// submits all 9 sculpted Vanguard meshes + glowing plasma slash arc + capsule shadow.
    #[allow(clippy::too_many_arguments)]
    pub fn update_and_render(
        &mut self,
        renderer: &mut Renderer,
        dt: f32,
        t: f32,
        ground: Vec3,
        base_yaw: f32,
        anim: VanguardAnim,
        wind: Vec3,
        show_cape: bool,
        camera_eye: Vec3,
    ) {
        let p = eval_anim(anim, t);

        // Root frame with aerial jump height, flip pitch, spin yaw, and lateral bank
        let root_rot = Quat::from_rotation_y(base_yaw + p.root_yaw)
            * Quat::from_rotation_x(p.root_pitch)
            * Quat::from_rotation_z(p.root_roll);
        let root_pos = ground + Quat::from_rotation_y(base_yaw) * p.root_off;
        let root = Mat4::from_rotation_translation(root_rot, root_pos);

        // Pelvis & torso with dynamic athletic hip drop, spine twist & breathing
        let hips = root * Mat4::from_translation(Vec3::new(0.0, p.hip_y, 0.0)) * Mat4::from_rotation_y(p.hip_yaw);
        let body = hips
            * Mat4::from_rotation_y(p.spine_yaw)
            * Mat4::from_rotation_x(p.spine_pitch)
            * Mat4::from_rotation_z(p.spine_roll);

        // Head with natural look-at toward the camera when not mid-flip
        let neck_pos = body.transform_point3(Vec3::new(0.0, 0.565, -0.005));
        let look = if p.allow_look {
            head_look_at(neck_pos, base_yaw + p.root_yaw + p.hip_yaw + p.spine_yaw, camera_eye, 14.0)
        } else {
            Vec2::ZERO
        };
        let head_rot = Quat::from_mat4(&body)
            * Quat::from_rotation_y(p.head_yaw + look.x)
            * Quat::from_rotation_x(p.head_pitch + look.y);
        let head = Mat4::from_rotation_translation(head_rot, neck_pos);

        // Two-bone leg IK or athletic angular leg solve
        let (lt, ls) = solve_leg(&hips, 1.0, p.l_thigh, p.l_knee, p.l_splay);
        let (rt, rs) = solve_leg(&hips, -1.0, p.r_thigh, p.r_knee, p.r_splay);

        // Two-bone arm IK reaching dynamically to choreographed hand targets in torso/root space
        let r_shoulder = body.transform_point3(Vec3::new(-0.215, 0.435, 0.0));
        let l_shoulder = body.transform_point3(Vec3::new(0.215, 0.435, 0.0));
        let r_hand_world = body.transform_point3(p.r_hand);
        let l_hand_world = body.transform_point3(p.l_hand);
        let r_pole = body.transform_vector3(Vec3::new(-0.85, -0.75, -0.45)).normalize_or(Vec3::NEG_Y);
        let l_pole = body.transform_vector3(Vec3::new(0.85, -0.75, -0.45)).normalize_or(Vec3::NEG_Y);
        let (ru, rf, r_end) = solve_arm(r_shoulder, r_hand_world, r_pole);
        let (lu, lf, _) = solve_arm(l_shoulder, l_hand_world, l_pole);

        // Katana anchored cleanly in right gauntlet hand with choreographed wrist pitch/yaw/roll
        let blade_rot = Quat::from_mat4(&body) * p.blade_rot;
        let blade = Mat4::from_rotation_translation(blade_rot, r_end);

        // Submit all 7 sculpted articulated body/blade meshes
        let center = root_pos + Vec3::Y * 1.0;
        let tint = [1.0; 4];
        let mut submit = |mesh: MeshId, m: Mat4| {
            renderer.submit(mesh, InstanceRaw::new(m, tint), center, 2.2);
        };
        submit(MeshId::VanguardBody, body);
        submit(MeshId::VanguardHead, head);
        submit(MeshId::VanguardUpperArm, ru);
        submit(MeshId::VanguardForearm, rf);
        submit(MeshId::VanguardUpperArm, lu);
        submit(MeshId::VanguardForearm, lf);
        submit(MeshId::VanguardThigh, lt);
        submit(MeshId::VanguardShin, ls);
        submit(MeshId::VanguardThigh, rt);
        submit(MeshId::VanguardShin, rs);
        submit(MeshId::VanguardBlade, blade);

        // Grounding analytical capsule shadow under feet + subtle cyan plasma light on blade
        renderer.push_capsule_shadow(Vec3::new(root_pos.x, ground.y + 0.65, root_pos.z), 0.52);
        let blade_mid = blade.transform_point3(Vec3::new(0.0, 0.02, 0.62));
        let blade_tip = blade.transform_point3(Vec3::new(0.0, 0.08, 1.15));
        let blade_base = blade.transform_point3(Vec3::new(0.0, 0.0, 0.08));
        renderer.push_point_light(blade_mid, 4.5, [0.14, 0.88, 1.0], 1.1 + 1.4 * p.slash_glow);

        // Glowing plasma slash arc ribbons when swinging fast!
        if dt > 0.0 {
            for tp in &mut self.trail {
                tp.alpha = (tp.alpha - dt * 5.2).max(0.0);
            }
            if p.slash_glow > 0.15 {
                self.trail[self.trail_head] = TrailPoint { base: blade_base, tip: blade_tip, alpha: p.slash_glow };
                self.trail_head = (self.trail_head + 1) % self.trail.len();
            }
        }
        render_slash_trail(renderer, &self.trail, center);

        // Step & render real curved sculpted drapery cape + twin flowing scarves on spring physics
        let body_rot = Quat::from_mat4(&body);
        let cape_root = body.transform_point3(Vec3::new(0.0, 0.48, -0.15));
        let sl_root = body.transform_point3(Vec3::new(0.09, 0.52, -0.11));
        let sr_root = body.transform_point3(Vec3::new(-0.09, 0.52, -0.11));
        if dt > 0.0 {
            let cap_top = body.transform_point3(Vec3::new(0.0, 0.34, 0.0));
            let cap_bot = hips.transform_point3(Vec3::new(0.0, -0.58, 0.0));
            let body_cap = Some((cap_bot, cap_top, 0.22));
            let total_wind = wind + root_rot * p.motion_wind;
            self.cape.step(dt, cape_root, body_rot, total_wind * 1.25, body_cap, ground.y);
            self.scarf_l.step(dt, sl_root, body_rot, total_wind * 1.65 + Vec3::Y * 0.8, body_cap, ground.y);
            self.scarf_r.step(dt, sr_root, body_rot, total_wind * 1.55 + Vec3::Y * 0.5, body_cap, ground.y);
        }
        if show_cape {
            let back_hint = (-body.z_axis.truncate()).normalize_or(Vec3::NEG_Z);
            draw_cloth_chain(renderer, MeshId::VanguardCapeSeg, cape_root, &self.cape.nodes, back_hint, 0.38, 0.72, center);
        }
        let side_hint = body.z_axis.truncate().normalize_or(Vec3::Z);
        draw_cloth_chain(renderer, MeshId::VanguardScarfSeg, sl_root, &self.scarf_l.nodes, side_hint, 0.11, 0.06, center);
        draw_cloth_chain(renderer, MeshId::VanguardScarfSeg, sr_root, &self.scarf_r.nodes, side_hint, 0.11, 0.06, center);
    }
}

struct AnimSample {
    root_off: Vec3,
    root_yaw: f32,
    root_pitch: f32,
    root_roll: f32,
    hip_y: f32,
    hip_yaw: f32,
    spine_yaw: f32,
    spine_pitch: f32,
    spine_roll: f32,
    head_yaw: f32,
    head_pitch: f32,
    l_thigh: f32,
    l_knee: f32,
    l_splay: f32,
    r_thigh: f32,
    r_knee: f32,
    r_splay: f32,
    r_hand: Vec3,
    l_hand: Vec3,
    blade_rot: Quat,
    slash_glow: f32,
    motion_wind: Vec3,
    allow_look: bool,
}

impl Default for AnimSample {
    fn default() -> Self {
        Self {
            root_off: Vec3::ZERO,
            root_yaw: 0.0,
            root_pitch: 0.0,
            root_roll: 0.0,
            hip_y: HIP_HEIGHT - 0.03,
            hip_yaw: 0.0,
            spine_yaw: 0.0,
            spine_pitch: 0.05,
            spine_roll: 0.0,
            head_yaw: 0.0,
            head_pitch: 0.0,
            l_thigh: 0.16,
            l_knee: 0.24,
            l_splay: 0.10,
            r_thigh: -0.14,
            r_knee: 0.18,
            r_splay: 0.10,
            r_hand: Vec3::new(-0.26, 0.18, 0.26),
            l_hand: Vec3::new(0.28, 0.12, 0.12),
            blade_rot: Quat::from_rotation_x(0.35),
            slash_glow: 0.0,
            motion_wind: Vec3::ZERO,
            allow_look: true,
        }
    }
}

fn ease(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn eval_anim(anim: VanguardAnim, t: f32) -> AnimSample {
    let mut s = AnimSample::default();
    match anim {
        VanguardAnim::KatanaCombo => {
            // 3.6-second dramatic 3-hit melee combo:
            // 0.0..1.0: Diagonal downward cleave (right -> low-left)
            // 1.0..2.0: Explosive reverse upward cross-slash (low-left -> high-right)
            // 2.0..3.6: 360-degree airborne spin + overhead power cleave + recover
            let c = t.rem_euclid(3.6);
            s.allow_look = false;
            if c < 1.0 {
                let k = ease((c - 0.18) / 0.42);
                s.hip_y = HIP_HEIGHT - 0.14 - 0.08 * (k * PI).sin();
                s.hip_yaw = -0.35 + 0.75 * k;
                s.spine_yaw = -0.55 + 1.25 * k;
                s.spine_pitch = 0.22 + 0.18 * (k * PI).sin();
                s.l_thigh = 0.58;
                s.l_knee = 0.72;
                s.r_thigh = -0.38;
                s.r_knee = 0.42;
                s.r_hand = Vec3::new(-0.34, 0.58, 0.16).lerp(Vec3::new(0.28, 0.08, 0.44), k);
                s.l_hand = Vec3::new(0.24, 0.22, 0.24).lerp(Vec3::new(0.36, 0.34, -0.14), k);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, 0.8 - 2.2 * k, -0.7 + 1.5 * k, 0.55);
                s.slash_glow = ((c - 0.18) / 0.42).clamp(0.0, 1.0) * (1.0 - ((c - 0.52) / 0.20).clamp(0.0, 1.0));
                s.motion_wind = Vec3::new(-6.0 * (k * PI).sin(), 1.5, -5.0);
            } else if c < 2.0 {
                let k = ease((c - 1.12) / 0.40);
                s.hip_y = HIP_HEIGHT - 0.16 + 0.08 * k;
                s.hip_yaw = 0.40 - 0.85 * k;
                s.spine_yaw = 0.70 - 1.45 * k;
                s.spine_pitch = 0.28 - 0.22 * k;
                s.l_thigh = 0.48;
                s.l_knee = 0.62;
                s.r_thigh = -0.25 + 0.45 * k;
                s.r_knee = 0.38;
                s.r_hand = Vec3::new(0.28, 0.08, 0.44).lerp(Vec3::new(-0.38, 0.58, 0.32), k);
                s.l_hand = Vec3::new(0.36, 0.34, -0.14).lerp(Vec3::new(0.24, 0.14, 0.22), k);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -1.4 + 2.5 * k, 0.8 - 1.7 * k, -0.65);
                s.slash_glow = ((c - 1.12) / 0.40).clamp(0.0, 1.0) * (1.0 - ((c - 1.48) / 0.22).clamp(0.0, 1.0));
                s.motion_wind = Vec3::new(7.5 * (k * PI).sin(), 2.5, -4.0);
            } else {
                // 360-degree leaping spin cleave!
                let spin = ease((c - 2.05) / 0.82);
                let arc = (spin * PI).sin().max(0.0);
                s.root_off = Vec3::new(0.0, arc * 0.72, 0.0);
                s.root_yaw = spin * TAU;
                s.hip_y = HIP_HEIGHT - 0.10 - 0.24 * (1.0 - arc) * ease((c - 2.75) / 0.25);
                s.spine_pitch = 0.15 + 0.38 * ease((c - 2.65) / 0.30);
                s.spine_yaw = -0.45 + 0.90 * ease((c - 2.60) / 0.35);
                s.l_thigh = 0.78 * arc + 0.62 * (1.0 - arc);
                s.l_knee = 1.15 * arc + 0.88 * (1.0 - arc);
                s.r_thigh = 0.35 * arc - 0.42 * (1.0 - arc);
                s.r_knee = 0.95 * arc + 0.65 * (1.0 - arc);
                let cleave = ease((c - 2.55) / 0.36);
                s.r_hand = Vec3::new(-0.18, 0.72, 0.10).lerp(Vec3::new(-0.08, -0.02, 0.52), cleave);
                s.l_hand = Vec3::new(0.18, 0.68, 0.14).lerp(Vec3::new(0.12, 0.04, 0.46), cleave);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, 0.0, -1.65 + 2.85 * cleave, 0.12);
                s.slash_glow = if c > 2.25 && c < 3.05 { 1.0 } else { 0.0 };
                s.motion_wind = Vec3::new(0.0, -7.5 * arc, -10.0 * arc);
            }
        }
        VanguardAnim::HeroLanding => {
            // 3.4s cycle: soaring leap -> dramatic superhero 3-point impact -> slow badass rise
            let c = t.rem_euclid(3.4);
            if c < 0.85 {
                // Airborne descent!
                let k = c / 0.85;
                let y = 2.65 * (1.0 - k * k);
                s.root_off = Vec3::new(0.0, y, 0.0);
                s.spine_pitch = 0.28 + 0.22 * k;
                s.l_thigh = 1.05;
                s.l_knee = 1.35;
                s.r_thigh = -0.20;
                s.r_knee = 0.55;
                s.r_hand = Vec3::new(-0.28, 0.54, 0.20);
                s.l_hand = Vec3::new(0.32, 0.46, 0.18);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -0.5, 0.4, 0.3);
                s.motion_wind = Vec3::new(0.0, 16.0, -4.0); // Cape whips straight UP while falling!
                s.allow_look = false;
            } else if c < 2.25 {
                // Iconic 3-point impact crouch: left knee bent forward, right knee down, left fist slams ground,
                // right hand sweeps katana wide behind!
                let slam = ease((c - 0.85) / 0.16);
                let shock = ((c - 0.85) * 18.0).sin() * (-(c - 0.85) * 5.0).exp();
                s.hip_y = HIP_HEIGHT - 0.46 + shock * 0.03;
                s.spine_pitch = 0.52 * slam;
                s.spine_yaw = -0.35 * slam;
                s.head_pitch = -0.38 * slam; // Chin up, eyes locked forward!
                s.l_thigh = 1.48;
                s.l_knee = 1.62;
                s.l_splay = 0.28;
                s.r_thigh = 0.05;
                s.r_knee = 1.65;
                s.r_splay = 0.22;
                s.l_hand = Vec3::new(0.24, -0.34, 0.42); // Fist planted on concrete!
                s.r_hand = Vec3::new(-0.44, 0.04, -0.22); // Blade swept dramatically back!
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -2.35, 0.15, -0.25);
                s.slash_glow = (1.0 - ((c - 0.85) / 0.45).clamp(0.0, 1.0)) * 0.9;
                s.motion_wind = Vec3::new(0.0, 5.0 * (1.0 - slam), -11.0 * (1.0 - slam));
            } else {
                // Confident rise into ready stance
                let rise = ease((c - 2.25) / 0.95);
                s.hip_y = (HIP_HEIGHT - 0.46) + 0.43 * rise;
                s.spine_pitch = 0.52 * (1.0 - rise) + 0.05 * rise;
                s.spine_yaw = -0.35 * (1.0 - rise);
                s.head_pitch = -0.38 * (1.0 - rise);
                s.l_thigh = 1.48 * (1.0 - rise) + 0.18 * rise;
                s.l_knee = 1.62 * (1.0 - rise) + 0.24 * rise;
                s.r_thigh = 0.05 * (1.0 - rise) - 0.16 * rise;
                s.r_knee = 1.65 * (1.0 - rise) + 0.18 * rise;
                s.l_hand = Vec3::new(0.24, -0.34, 0.42).lerp(Vec3::new(0.28, 0.12, 0.14), rise);
                s.r_hand = Vec3::new(-0.44, 0.04, -0.22).lerp(Vec3::new(-0.26, 0.18, 0.26), rise);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -2.35 + 2.35 * rise, 0.15 + 0.20 * rise, 0.0);
            }
        }
        VanguardAnim::FrontFlip => {
            // 2.2s parkour aerial front somersault with anticipation crouch, tight tuck, full 360 pitch & cushion!
            let c = t.rem_euclid(2.2);
            s.allow_look = false;
            if c < 0.35 {
                let k = ease(c / 0.35);
                s.hip_y = HIP_HEIGHT - 0.28 * k;
                s.spine_pitch = 0.42 * k;
                s.l_thigh = 0.85 * k;
                s.l_knee = 1.15 * k;
                s.r_thigh = 0.78 * k;
                s.r_knee = 1.10 * k;
                s.r_hand = Vec3::new(-0.30, 0.12, -0.24);
                s.l_hand = Vec3::new(0.30, 0.12, -0.24);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -2.8, 0.2, 0.0);
            } else if c < 1.35 {
                let k = (c - 0.35) / 1.0;
                let arc = (k * PI).sin();
                s.root_off = Vec3::new(0.0, arc * 1.95, 0.0);
                s.root_pitch = ease(k) * TAU;
                let tuck = (k * PI).sin();
                s.hip_y = HIP_HEIGHT - 0.12;
                s.spine_pitch = 0.55 * tuck;
                s.l_thigh = 1.65 * tuck + 0.25;
                s.l_knee = 1.95 * tuck + 0.35;
                s.r_thigh = 1.55 * tuck + 0.20;
                s.r_knee = 1.90 * tuck + 0.30;
                s.r_hand = Vec3::new(-0.24, 0.14, 0.34);
                s.l_hand = Vec3::new(0.24, 0.14, 0.34);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -1.6, 0.4, 0.4);
                s.motion_wind = Vec3::new(0.0, -9.0 * (k * PI).cos(), -12.0 * arc);
                s.slash_glow = arc * 0.65;
            } else {
                let k = ease((c - 1.35) / 0.55);
                let absorb = (1.0 - k) * (1.0 - k);
                s.hip_y = HIP_HEIGHT - 0.04 - 0.32 * absorb;
                s.spine_pitch = 0.06 + 0.44 * absorb;
                s.l_thigh = 0.20 + 0.85 * absorb;
                s.l_knee = 0.26 + 1.18 * absorb;
                s.r_thigh = -0.14 + 0.72 * absorb;
                s.r_knee = 0.20 + 1.05 * absorb;
                s.r_hand = Vec3::new(-0.34, 0.14, 0.22);
                s.l_hand = Vec3::new(0.32, 0.22, 0.16);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -0.4, 0.3, 0.2);
            }
        }
        VanguardAnim::IaidoDash => {
            // 3.0s anime iaido stance: deep coiled tension -> instant supersonic horizontal draw slash -> calm flick
            let c = t.rem_euclid(3.0);
            if c < 1.15 {
                let breathe = (c * 5.0).sin() * 0.015;
                s.hip_y = HIP_HEIGHT - 0.32 + breathe;
                s.hip_yaw = 0.42;
                s.spine_yaw = 0.35;
                s.spine_pitch = 0.46;
                s.l_thigh = 1.08;
                s.l_knee = 1.26;
                s.r_thigh = -0.52;
                s.r_knee = 0.68;
                // Both hands poised at left hip ready to draw!
                s.l_hand = Vec3::new(0.20, 0.02, 0.18);
                s.r_hand = Vec3::new(0.14, 0.06, 0.26);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, 2.85, 0.12, 0.0);
            } else if c < 1.55 {
                let k = ease((c - 1.15) / 0.22);
                s.root_off = Vec3::new(0.0, 0.06 * (k * PI).sin(), 0.75 * k);
                s.hip_y = HIP_HEIGHT - 0.26;
                s.hip_yaw = 0.42 - 1.10 * k;
                s.spine_yaw = 0.35 - 1.35 * k;
                s.spine_pitch = 0.46 - 0.12 * k;
                s.l_thigh = 0.95;
                s.l_knee = 1.10;
                s.r_thigh = -0.68;
                s.r_knee = 0.52;
                s.r_hand = Vec3::new(0.14, 0.06, 0.26).lerp(Vec3::new(-0.46, 0.26, 0.32), k);
                s.l_hand = Vec3::new(0.20, 0.02, 0.18).lerp(Vec3::new(0.32, 0.16, -0.18), k);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, 2.85 - 4.4 * k, 0.05, -0.85 * k);
                s.slash_glow = 1.0;
                s.motion_wind = Vec3::new(0.0, 1.5, -18.0);
                s.allow_look = false;
            } else {
                let settle = ease((c - 1.55) / 1.25);
                s.root_off = Vec3::new(0.0, 0.0, 0.75 * (1.0 - settle));
                s.hip_y = (HIP_HEIGHT - 0.26) + 0.22 * settle;
                s.hip_yaw = -0.68 * (1.0 - settle);
                s.spine_yaw = -1.00 * (1.0 - settle);
                s.spine_pitch = 0.34 * (1.0 - settle) + 0.06 * settle;
                s.l_thigh = 0.95 * (1.0 - settle) + 0.16 * settle;
                s.l_knee = 1.10 * (1.0 - settle) + 0.24 * settle;
                s.r_thigh = -0.68 * (1.0 - settle) - 0.14 * settle;
                s.r_knee = 0.52 * (1.0 - settle) + 0.18 * settle;
                s.r_hand = Vec3::new(-0.46, 0.26, 0.32).lerp(Vec3::new(-0.28, 0.14, 0.22), settle);
                s.l_hand = Vec3::new(0.32, 0.16, -0.18).lerp(Vec3::new(0.28, 0.12, 0.14), settle);
                s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -1.55 + 1.3 * settle, 0.25, -0.25 * (1.0 - settle));
            }
        }
        VanguardAnim::NinjaSprint => {
            // Fast aerodynamic forward-leaning cyber-sprint with blade trailing back & cape flying horizontal!
            let ph = t * 11.2;
            let bob = (ph * 2.0).sin().abs() * 0.075;
            s.hip_y = HIP_HEIGHT - 0.18 + bob;
            s.spine_pitch = 0.58;
            s.spine_yaw = ph.sin() * 0.22;
            s.spine_roll = -ph.cos() * 0.09;
            s.head_pitch = -0.44;
            s.l_thigh = ph.sin() * 0.92 + 0.22;
            s.l_knee = (0.35 + 1.15 * ph.cos().max(0.0)) * 0.95;
            s.r_thigh = (ph + PI).sin() * 0.92 + 0.22;
            s.r_knee = (0.35 + 1.15 * (ph + PI).cos().max(0.0)) * 0.95;
            // Right arm trails katana sleekly behind; left arm pumps for balance
            s.r_hand = Vec3::new(-0.32, 0.06, -0.32 + ph.sin() * 0.06);
            s.l_hand = Vec3::new(0.26, 0.16 + ph.cos() * 0.12, 0.24 - ph.sin() * 0.28);
            s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -2.75, 0.28, 0.15);
            s.motion_wind = Vec3::new(0.0, 2.0, -16.5);
            s.slash_glow = 0.30;
        }
        VanguardAnim::ParryGuard => {
            // High diagonal deflect stance with periodic crisp parry snaps!
            let snap = ((t * 1.6).fract() - 0.72).max(0.0) / 0.28;
            let kick = (snap * PI).sin();
            s.hip_y = HIP_HEIGHT - 0.15 - 0.05 * kick;
            s.hip_yaw = -0.32;
            s.spine_yaw = -0.24 + 0.26 * kick;
            s.spine_pitch = 0.14;
            s.l_thigh = 0.52;
            s.l_knee = 0.64;
            s.l_splay = 0.18;
            s.r_thigh = -0.34;
            s.r_knee = 0.44;
            s.r_splay = 0.18;
            // Two-handed diagonal parry block in front of chest/visor
            s.r_hand = Vec3::new(-0.14 + 0.12 * kick, 0.36 + 0.08 * kick, 0.38);
            s.l_hand = Vec3::new(-0.04 + 0.12 * kick, 0.28 + 0.06 * kick, 0.36);
            s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, 0.45 + 0.55 * kick, -0.62, 0.95 - 0.35 * kick);
            s.slash_glow = kick * 0.85;
        }
        VanguardAnim::HeroIdle => {
            // Living hero stance: deep breathing, subtle weight shift, smooth wrist blade flourish every 3.5 s!
            let breath = (t * 1.8).sin();
            let sway = (t * 0.95).sin();
            let flourish = ((t.rem_euclid(3.6) - 2.3) / 0.9).clamp(0.0, 1.0);
            let spin = ease(flourish) * TAU;
            s.hip_y = HIP_HEIGHT - 0.05 + 0.012 * breath;
            s.hip_yaw = -0.22 + 0.05 * sway;
            s.spine_yaw = -0.14 - 0.06 * sway;
            s.spine_pitch = 0.04 - 0.025 * breath;
            s.spine_roll = 0.03 * sway;
            s.l_thigh = 0.22;
            s.l_knee = 0.28;
            s.r_thigh = -0.18;
            s.r_knee = 0.22;
            s.r_hand = Vec3::new(-0.28, 0.16 + 0.04 * (flourish * PI).sin() + 0.015 * breath, 0.26);
            s.l_hand = Vec3::new(0.28, 0.08 + 0.015 * breath, 0.08 - 0.04 * sway);
            s.blade_rot = Quat::from_euler(glam::EulerRot::YXZ, -0.25, 0.35 + spin, 0.15);
            s.slash_glow = (flourish * PI).sin() * 0.65;
        }
    }
    s
}

fn solve_leg(hips: &Mat4, side: f32, swing: f32, knee: f32, splay: f32) -> (Mat4, Mat4) {
    let thigh = *hips
        * Mat4::from_translation(Vec3::new(side * 0.105, 0.0, 0.0))
        * Mat4::from_rotation_y(side * splay)
        * Mat4::from_rotation_z(side * 0.04)
        * Mat4::from_rotation_x(-swing);
    let shin = thigh * Mat4::from_translation(Vec3::new(0.0, -THIGH, 0.0)) * Mat4::from_rotation_x(knee);
    (thigh, shin)
}

fn solve_arm(shoulder: Vec3, target: Vec3, pole: Vec3) -> (Mat4, Mat4, Vec3) {
    let to = target - shoulder;
    let dir = to.normalize_or(Vec3::Z);
    let l1 = UPPER_ARM;
    let l2 = FOREARM + 0.05;
    let d = to.length().clamp((l1 - l2).abs() + 0.01, l1 + l2 - 0.002);
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let height = (l1 * l1 - along * along).max(0.0).sqrt();
    let bend = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
    let elbow = shoulder + dir * along + bend * height;
    let hand = shoulder + dir * d;
    (limb_mat(shoulder, elbow - shoulder, pole), limb_mat(elbow, hand - elbow, pole), hand)
}

fn limb_mat(origin: Vec3, dir: Vec3, face: Vec3) -> Mat4 {
    let y = -dir.normalize_or(Vec3::NEG_Y);
    let z = (face - y * face.dot(y)).normalize_or(y.any_orthonormal_vector());
    Mat4::from_translation(origin) * Mat4::from_mat3(Mat3::from_cols(y.cross(z), y, z))
}

fn draw_cloth_chain<const N: usize>(
    renderer: &mut Renderer,
    mesh: MeshId,
    root: Vec3,
    nodes: &[SpringNode; N],
    normal_hint: Vec3,
    w_start: f32,
    w_end: f32,
    center: Vec3,
) {
    let mut prev = root;
    for (i, node) in nodes.iter().enumerate() {
        let delta = node.pos - prev;
        let len = delta.length().max(0.02);
        let t = (i + 1) as f32 / N as f32;
        let width = w_start + (w_end - w_start) * t;
        let mid = (prev + node.pos) * 0.5;
        let y = delta.normalize_or(Vec3::NEG_Y);
        let z = (normal_hint - y * normal_hint.dot(y)).normalize_or(y.any_orthonormal_vector());
        let x = y.cross(z).normalize_or(Vec3::X);
        let rot = Quat::from_mat3(&Mat3::from_cols(x, y, z));
        let m = Mat4::from_scale_rotation_translation(Vec3::new(width, len * 1.12, width * 0.55), rot, mid);
        renderer.submit(mesh, InstanceRaw::new(m, [1.0; 4]), center, 2.4);
        prev = node.pos;
    }
}

fn render_slash_trail(renderer: &mut Renderer, trail: &[TrailPoint; 10], center: Vec3) {
    for tp in trail {
        if tp.alpha <= 0.04 {
            continue;
        }
        let delta = tp.tip - tp.base;
        let len = delta.length();
        if len < 0.05 {
            continue;
        }
        let mid = (tp.base + tp.tip) * 0.5;
        let rot = Quat::from_rotation_arc(Vec3::Z, delta / len);
        let m = Mat4::from_scale_rotation_translation(Vec3::new(0.32 * tp.alpha, 0.32 * tp.alpha, len * 0.56), rot, mid);
        renderer.submit(MeshId::Tracer, InstanceRaw::new(m, [0.16, 0.92, 1.0, 2.2 * tp.alpha]), center, 2.5);
    }
}
