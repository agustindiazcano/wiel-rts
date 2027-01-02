//! Interactive controller for `ANIMATION LAB` (`MapId::AnimLab`):
//! - Center Hero Turntable featuring the brand-new code-sculpted **VANGUARD** cyber-tactical
//!   blade operator (7 full-body procedural animations, plasma katana slash arcs, curved
//!   crimson-lined spring-physics drapery cape & twin glowing scarves), toggleable (`M`) with
//!   the classic tactical outfits.
//! - North Runway: 7 live VANGUARD performers executing all 7 new animations simultaneously,
//!   flanked by classic soldier animations for side-by-side comparison.
//! - South lane: a formula and a captured clip walking side by side (`B` for the next one,
//!   console `pair NAME|off`).
//! - West Wing: all 11 outfits breathing and tracking the player with smooth head look-at.
//! - East Wing: 12 GPU-rigged creatures cycling locomotion & combat poses.

use std::fmt::Write;

use glam::Vec3;
use winit::keyboard::KeyCode;

use wiel_engine::font::StackText;
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::CreatureInstance;

use crate::game::anim::{head_look_at, SecondaryRig};
use crate::game::content::CreatureId;
use crate::game::ids::MeshId;
use crate::game::clip::{self, Motion};
use crate::game::gait;
use crate::game::creature_gait::{CreatureGait, GaitKind};
use crate::game::soldier::{submit_living, submit_on, Hauling, Offhand, Outfit, SoldierPose};
use crate::game::ui;
use crate::game::vanguard::{VanguardActor, VanguardAnim};
use crate::game::weapons::WeaponKind;
use crate::game::world::anim_lab::HERO_POS;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AnimClip {
    IdleBreath,
    Walk,
    Run,
    Sprint,
    CrouchAim,
    ProneCrawl,
    AdsBurst,
    Reload,
    KnifeSlash,
    GrenadeThrow,
    CornerLean,
    DodgeBank,
    WoundedLimp,
    HaulCarry,
}

impl AnimClip {
    pub const ALL: [Self; 14] = [
        Self::IdleBreath,
        Self::Walk,
        Self::Run,
        Self::Sprint,
        Self::CrouchAim,
        Self::ProneCrawl,
        Self::AdsBurst,
        Self::Reload,
        Self::KnifeSlash,
        Self::GrenadeThrow,
        Self::CornerLean,
        Self::DodgeBank,
        Self::WoundedLimp,
        Self::HaulCarry,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::IdleBreath => "IDLE BREATH & LOOK-AT",
            Self::Walk => "TACTICAL WALK",
            Self::Run => "COMBAT RUN",
            Self::Sprint => "FULL SPRINT",
            Self::CrouchAim => "CROUCH AIM",
            Self::ProneCrawl => "PRONE CRAWL",
            Self::AdsBurst => "ADS BURST RECOIL",
            Self::Reload => "TACTICAL RELOAD",
            Self::KnifeSlash => "KNIFE MELEE SLASH",
            Self::GrenadeThrow => "GRENADE THROW",
            Self::CornerLean => "CORNER LEAN PEEK",
            Self::DodgeBank => "LATERAL DODGE",
            Self::WoundedLimp => "WOUNDED LIMP",
            Self::HaulCarry => "HAUL & CARRY",
        }
    }
}

const WEAPONS: [Option<WeaponKind>; 9] = [
    Some(WeaponKind::AssaultRifle),
    Some(WeaponKind::Smg),
    Some(WeaponKind::M249),
    Some(WeaponKind::Shotgun),
    Some(WeaponKind::Sniper),
    Some(WeaponKind::Pistol),
    Some(WeaponKind::Flamethrower),
    Some(WeaponKind::MissileLauncher),
    None,
];

// East-side A/B lanes: identical models and translation, old formula at x-1.15,
// new gait at x+1.15. A slow start/stop and reverse make foot sliding obvious.
const CONTACT_LANES: [(CreatureId, f32, GaitKind); 4] = [
    (CreatureId::Rex, 1.0, GaitKind::Rex),
    (CreatureId::Raptor, 1.0, GaitKind::Raptor),
    (CreatureId::Xenomorph, 1.05, GaitKind::Alien),
    (CreatureId::Xenomorph, -0.95, GaitKind::Runner),
];

fn creature_lane_position(time: f32, lane: usize) -> (f32, f32) {
    let runner = lane == 3;
    let (half, travel, start, length) = if runner { (6.0, 4.5, 4.0, 24.0) } else { (8.0, 6.0, 8.0, 16.0) };
    let t = time.rem_euclid(half * 2.0);
    let reverse = t >= half;
    let local = t.rem_euclid(half);
    let u = ((local - 1.0) / travel).clamp(0.0, 1.0);
    let ease = u * u * (3.0 - 2.0 * u);
    (start + length * if reverse { 1.0 - ease } else { ease }, if reverse { std::f32::consts::PI } else { 0.0 })
}

const CREATURE_SHOWCASE: [(CreatureId, f32, [u8; 4]); 12] = [
    (CreatureId::Xenomorph, 1.05, [30, 36, 44, 0]),
    (CreatureId::Xenomorph, -0.95, [42, 34, 30, 0]), // Quadruped Runner
    (CreatureId::Infected, 1.0, [204, 218, 178, 0]),
    (CreatureId::Raptor, 1.0, [160, 176, 132, 0]),
    (CreatureId::Rex, 0.72, [152, 138, 116, 0]),
    (CreatureId::Android, 1.05, [215, 224, 232, 0]),
    (CreatureId::Juggernaut, 0.95, [188, 192, 198, 0]),
    (CreatureId::Sentinel, 0.92, [196, 184, 176, 0]),
    (CreatureId::Walker, 0.68, [178, 186, 192, 0]),
    (CreatureId::Scarab, 1.05, [168, 146, 118, 0]),
    (CreatureId::Mantis, 0.95, [150, 186, 132, 0]),
    (CreatureId::Amalgam, 0.98, [205, 162, 152, 0]),
];

pub struct AnimLab {
    pub active: bool,
    time: f32,
    pending_dt: f32,
    /// When true, center turntable displays the brand-new sculpted VANGUARD operator.
    hero_is_vanguard: bool,
    vanguard_idx: usize,
    clip_idx: usize,
    outfit_idx: usize,
    weapon_idx: usize,
    /// 0 = Calm, 1 = Breeze, 2 = Storm gust
    wind_level: u8,
    /// 0 = 1.0x, 1 = 0.5x, 2 = 0.25x, 3 = Paused
    speed_idx: u8,
    auto_spin: bool,
    show_cape: bool,
    hero_yaw: f32,
    hero_vanguard: VanguardActor,
    runway_vanguards: Vec<VanguardActor>,
    hero_rig: SecondaryRig,
    outfit_rigs: Vec<SecondaryRig>,
    /// The clip of the south lane.
    pair: Option<Motion>,
    creature_lanes: [CreatureGait; 4],
    legacy_lane_phase: [f32; 4],
    contact_focus: Option<(usize, u8)>,
}

/// Middle of the south lane, how far they walk and how far apart they are.
pub const LANE: Vec3 = Vec3::new(0.0, 0.0, 30.0);
const LANE_LENGTH: f32 = 10.0;
const LANE_GAP: f32 = 1.3;

impl Default for AnimLab {
    fn default() -> Self {
        Self {
            active: false,
            time: 0.0,
            pending_dt: 0.0,
            hero_is_vanguard: true,
            vanguard_idx: 0, // KATANA 3-HIT COMBO right on spawn!
            clip_idx: 0,
            outfit_idx: 1,
            weapon_idx: 0,
            wind_level: 1,
            speed_idx: 0,
            auto_spin: false,
            show_cape: true,
            hero_yaw: 0.0,
            hero_vanguard: VanguardActor::new(),
            runway_vanguards: (0..VanguardAnim::ALL.len()).map(|_| VanguardActor::new()).collect(),
            hero_rig: SecondaryRig::new(),
            outfit_rigs: (0..Outfit::ALL.len()).map(|_| SecondaryRig::new()).collect(),
            pair: Some(Motion::SwatWalk),
            legacy_lane_phase: [0.0; 4],
            contact_focus: None,
            creature_lanes: std::array::from_fn(|k| CreatureGait::new(glam::Vec2::new(25.0 + k as f32 * 5.0, creature_lane_position(0.0, k).0), 0.0)),
        }
    }
}

impl AnimLab {
    pub fn reset(&mut self, active: bool) {
        self.active = active;
        self.time = 0.0;
        self.pending_dt = 0.0;
        self.hero_yaw = 0.0;
        self.legacy_lane_phase = [0.0; 4];
        self.contact_focus = None;
        self.creature_lanes = std::array::from_fn(|k| CreatureGait::new(glam::Vec2::new(25.0 + k as f32 * 5.0, creature_lane_position(0.0, k).0), 0.0));
        self.hero_vanguard.reset();
        for v in &mut self.runway_vanguards {
            v.reset();
        }
        self.hero_rig = SecondaryRig::new();
        for r in &mut self.outfit_rigs {
            *r = SecondaryRig::new();
        }
    }

    fn time_scale(&self) -> f32 {
        match self.speed_idx {
            1 => 0.5,
            2 => 0.25,
            3 => 0.0,
            _ => 1.0,
        }
    }

    fn wind_vec(&self) -> Vec3 {
        let base = match self.wind_level {
            0 => 0.6,
            1 => 4.2,
            _ => 12.5,
        };
        let gust = 0.72 + 0.45 * (self.time * 1.9).sin() + 0.25 * (self.time * 4.3).cos();
        Vec3::new(base * gust, 0.35 * base * (self.time * 2.7).sin(), -0.55 * base * gust)
    }

    pub fn update(&mut self, dt: f32, input: &InputState) {
        if !self.active {
            return;
        }
        if input.is_key_just_pressed(KeyCode::KeyM) {
            self.hero_is_vanguard = !self.hero_is_vanguard;
        }
        if input.is_key_just_pressed(KeyCode::KeyN) || input.is_key_just_pressed(KeyCode::BracketRight) {
            if self.hero_is_vanguard {
                self.vanguard_idx = (self.vanguard_idx + 1) % VanguardAnim::ALL.len();
            } else {
                self.clip_idx = (self.clip_idx + 1) % AnimClip::ALL.len();
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyP) || input.is_key_just_pressed(KeyCode::BracketLeft) {
            if self.hero_is_vanguard {
                self.vanguard_idx = (self.vanguard_idx + VanguardAnim::ALL.len() - 1) % VanguardAnim::ALL.len();
            } else {
                self.clip_idx = (self.clip_idx + AnimClip::ALL.len() - 1) % AnimClip::ALL.len();
            }
        }
        if input.is_key_just_pressed(KeyCode::KeyB) {
            self.pair = Some(self.pair.map_or(Motion::SwatIdle, |m| Motion::ALL[(m as usize + 1) % Motion::ALL.len()]));
        }
        if input.is_key_just_pressed(KeyCode::KeyO) {
            self.outfit_idx = (self.outfit_idx + 1) % Outfit::ALL.len();
        }
        if input.is_key_just_pressed(KeyCode::KeyU) {
            self.weapon_idx = (self.weapon_idx + 1) % WEAPONS.len();
        }
        if input.is_key_just_pressed(KeyCode::KeyJ) {
            self.wind_level = (self.wind_level + 1) % 3;
        }
        if input.is_key_just_pressed(KeyCode::KeyK) {
            self.speed_idx = (self.speed_idx + 1) % 4;
        }
        if input.is_key_just_pressed(KeyCode::KeyH) {
            self.auto_spin = !self.auto_spin;
        }
        if input.is_key_just_pressed(KeyCode::KeyL) {
            self.show_cape = !self.show_cape;
        }

        let sim_dt = dt * self.time_scale();
        let old_time = self.time;
        self.time += sim_dt;
        for (k, &(_, scale, kind)) in CONTACT_LANES.iter().enumerate() {
            let (old_z, _) = creature_lane_position(old_time, k);
            let (z, facing) = creature_lane_position(self.time, k);
            self.creature_lanes[k].tick(glam::Vec2::new(25.0 + k as f32 * 5.0, z), scale, sim_dt, kind, true, facing);
            let speed = (z - old_z).abs() / sim_dt.max(0.0001);
            self.legacy_lane_phase[k] += sim_dt * speed.max(0.5) * [1.1, 2.6, 2.05, 2.55][k];
        }
        self.pending_dt = (self.pending_dt + sim_dt).min(0.05);
        if self.auto_spin {
            self.hero_yaw = (self.hero_yaw + sim_dt * 0.85) % std::f32::consts::TAU;
        }
    }

    /// Chooses the clip of the south lane by its name.
    pub fn choose_pair(&mut self, name: &str) -> bool {
        self.pair = Motion::ALL.into_iter().find(|m| clip::get(*m).name == name);
        self.time = 0.0;
        self.pair.is_some() || name == "off"
    }

    /// The formula at the back and the clip in front, both at the speed at which it was captured.
    fn render_pair(&self, renderer: &mut Renderer, m: Motion) {
        let c = clip::get(m);
        let speed = c.distance / c.seconds;
        let walked = (self.time * speed) % LANE_LENGTH;
        let armed = matches!(m, Motion::SwatIdle | Motion::SwatWalk | Motion::SwatBack | Motion::SwatLeft | Motion::SwatRight | Motion::CrouchIdle | Motion::CrouchWalk | Motion::CrouchBack);
        let low = matches!(m, Motion::CrouchIdle | Motion::CrouchWalk | Motion::CrouchBack) as u8 as f32;
        // They cross the lane toward +X whichever way they look
        let way = (c.heading / std::f32::consts::FRAC_PI_2).round() * std::f32::consts::FRAC_PI_2;
        for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
            let ground = LANE + Vec3::new(walked - 0.5 * LANE_LENGTH - if k == 0 { 1.3 } else { 0.0 }, 0.0, side * 0.5 * LANE_GAP);
            let phase = if k == 0 { walked * gait::cadence(speed) } else if speed > 0.0 { walked * std::f32::consts::TAU / c.distance } else { self.time / c.seconds * std::f32::consts::TAU };
            let p = SoldierPose { stride: gait::stride(speed), phase, move_angle: way, crouch: low, ..Self::build_pose(AnimClip::Reload, 0.0, ground, std::f32::consts::FRAC_PI_2 - way, Outfit::Officer, armed.then_some(WeaponKind::AssaultRifle)) };
            let st = if k == 0 { clip::formula(&p) } else { clip::playing(&p, m) };
            submit_on(renderer, &p, &st, 0);
            renderer.push_capsule_shadow(ground + Vec3::Y * 0.72, 0.46);
        }
    }

    fn build_pose(clip: AnimClip, t: f32, ground: Vec3, yaw: f32, outfit: Outfit, weapon: Option<WeaponKind>) -> SoldierPose {
        let mut p = SoldierPose {
            ground,
            yaw,
            stride: 0.0,
            phase: 0.0,
            move_angle: 0.0,
            lean: 0.0,
            recoil: 0.0,
            reload: 0.0,
            death: 0.0,
            weapon: weapon.unwrap_or(WeaponKind::AssaultRifle),
            unarmed: weapon.is_none().then_some(0.0),
            seated: false,
            crouch: 0.0,
            prone: 0.0,
            sights: 0.0,
            tilt: 0.0,
            offhand: None,
            haul: None,
            outfit,
            tint: [1.0; 4],
        };
        match clip {
            AnimClip::IdleBreath => p.sights = 0.25,
            AnimClip::Walk => {
                p.stride = gait::stride(gait::WALK);
                p.phase = t * gait::pace(gait::WALK);
                p.sights = 0.85;
            }
            AnimClip::Run => {
                p.stride = gait::stride(gait::RUN);
                p.phase = t * gait::pace(gait::RUN);
                p.lean = 0.08;
            }
            AnimClip::Sprint => {
                p.stride = gait::stride(gait::SPRINT);
                p.phase = t * gait::pace(gait::SPRINT);
                p.lean = 0.16;
            }
            AnimClip::CrouchAim => {
                p.crouch = 1.0;
                p.sights = 1.0;
            }
            AnimClip::ProneCrawl => {
                p.prone = 1.0;
                p.stride = 0.55;
                p.phase = t * 4.4;
            }
            AnimClip::AdsBurst => {
                p.sights = 1.0;
                let burst = (t * 7.5).fract();
                let window = ((t * 1.1).sin() > -0.15) as i32 as f32;
                p.recoil = (1.0 - burst * 2.4).max(0.0) * window;
            }
            AnimClip::Reload => p.reload = (t * 0.62).fract(),
            AnimClip::KnifeSlash => {
                p.offhand = Some((Offhand::Knife, (t * 1.15).fract()));
                p.lean = 0.12;
            }
            AnimClip::GrenadeThrow => {
                p.offhand = Some((Offhand::Throw(MeshId::HandGrenade), (t * 0.72).fract()));
            }
            AnimClip::CornerLean => {
                p.tilt = (t * 1.45).sin();
                p.sights = 1.0;
            }
            AnimClip::DodgeBank => {
                let s = (t * 1.8).sin();
                p.stride = 0.95;
                p.phase = t * 8.5;
                p.move_angle = if s >= 0.0 { std::f32::consts::FRAC_PI_2 } else { -std::f32::consts::FRAC_PI_2 };
                p.tilt = s * 0.75;
                p.crouch = 0.35 * s.abs();
            }
            AnimClip::WoundedLimp => {
                p.stride = 0.52;
                p.phase = t * 4.1;
                p.lean = 0.18 + 0.08 * (t * 4.1).sin().max(0.0);
                p.tilt = -0.26 - 0.14 * (t * 4.1).sin().max(0.0);
                p.crouch = 0.22;
            }
            AnimClip::HaulCarry => {
                p.stride = 0.42;
                p.phase = t * 4.6;
                p.haul = Some(Hauling::Load(0.92));
            }
        }
        p
    }

    /// Focus on one comparison track. A single take uses its center so matched
    /// camera poses produce an unoccluded, pixel-aligned side-by-side recording.
    pub(super) fn focus_contact(&mut self, lane: Option<usize>, mode: u8) {
        self.contact_focus = lane.filter(|&k| k < CONTACT_LANES.len()).map(|k| (k, mode.min(2)));
    }

    fn render_contact_lanes(&self, renderer: &mut Renderer) {
        for (k, &(id, scale, _)) in CONTACT_LANES.iter().enumerate() {
            if self.contact_focus.is_some_and(|(lane, _)| lane != k) { continue; }
            let (z, yaw) = creature_lane_position(self.time, k);
            let center = 25.0 + k as f32 * 5.0;
            let mode = self.contact_focus.map_or(0, |(_, m)| m);
            for (take, offset, phase) in [(1, -1.15, self.legacy_lane_phase[k]),
                (2, 1.15, self.creature_lanes[k].packed())] {
                if mode != 0 && mode != take { continue; }
                let x = center + if mode == 0 { offset } else { 0.0 };
                let ground = Vec3::new(x, 0.0, z);
                let inst = CreatureInstance { pos_scale: [ground.x, ground.y, ground.z, scale],
                    anim_params: [yaw, phase, if take == 2 { self.creature_lanes[k].dynamics() } else { 0.0 }], color: [210, 180, 155, 0] };
                renderer.submit_creature(id, inst, ground + Vec3::Y, 3.2 * scale.abs());
            }
        }
    }

    /// Steps spring-physics cloth & renders VANGUARD + all showcase performers.
    pub fn render(&mut self, renderer: &mut Renderer, camera_eye: Vec3) {
        if !self.active {
            return;
        }
        let sim_dt = std::mem::take(&mut self.pending_dt);
        self.render_contact_lanes(renderer);
        if self.contact_focus.is_some() { return; }
        let wind = self.wind_vec();

        // 1. Center Hero Turntable: brand-new sculpted VANGUARD (or toggleable classic outfit via M)
        if self.hero_is_vanguard {
            let anim = VanguardAnim::ALL[self.vanguard_idx];
            self.hero_vanguard.update_and_render(
                renderer,
                sim_dt,
                self.time,
                HERO_POS,
                self.hero_yaw,
                anim,
                wind,
                self.show_cape,
                camera_eye,
            );
        } else {
            let hero_outfit = Outfit::ALL[self.outfit_idx];
            let hero_clip = AnimClip::ALL[self.clip_idx];
            let hero_pose = Self::build_pose(hero_clip, self.time, HERO_POS, self.hero_yaw, hero_outfit, WEAPONS[self.weapon_idx]);
            let hero_look = head_look_at(HERO_POS + Vec3::Y * 1.55, self.hero_yaw, camera_eye, 14.0);
            let hero_skel = submit_living(renderer, &hero_pose, self.time, hero_look);
            renderer.push_capsule_shadow(HERO_POS + Vec3::Y * 0.72, 0.46);
            if sim_dt > 0.0 {
                self.hero_rig.update(sim_dt, &hero_skel, HERO_POS.y, wind);
            }
            self.hero_rig.render(renderer, &hero_skel, hero_outfit, false);
        }

        if let Some(m) = self.pair {
            self.render_pair(renderer, m);
        }

        // 2. North Runway (center 7 plinths): 7 live VANGUARD models performing ALL 7 new animations simultaneously!
        for (k, &anim) in VanguardAnim::ALL.iter().enumerate() {
            let x = -9.0 + k as f32 * 3.0;
            let ground = Vec3::new(x, 0.18, -9.5);
            self.runway_vanguards[k].update_and_render(
                renderer,
                sim_dt,
                self.time + k as f32 * 0.45,
                ground,
                0.0,
                anim,
                wind,
                self.show_cape,
                camera_eye,
            );
        }
        // Flanking classic soldier poses on the outer plinths for side-by-side comparison
        let side_clips = [
            (-16.5, AnimClip::AdsBurst, Outfit::Officer),
            (-13.5, AnimClip::Reload, Outfit::Marine),
            (12.0, AnimClip::CornerLean, Outfit::OfficerF),
            (15.0, AnimClip::KnifeSlash, Outfit::MarineF),
        ];
        for (i, &(x, clip, outfit)) in side_clips.iter().enumerate() {
            let ground = Vec3::new(x, 0.18, -9.5);
            let p = Self::build_pose(clip, self.time + i as f32 * 0.5, ground, 0.0, outfit, Some(WeaponKind::AssaultRifle));
            let look = head_look_at(ground + Vec3::Y * 1.55, 0.0, camera_eye, 9.0);
            submit_living(renderer, &p, self.time + i as f32 * 0.7, look);
        }

        // 3. West Wing: the first 15 outfits breathing & looking at the player as you walk past
        for (k, &outfit) in Outfit::ALL.iter().take(15).enumerate() {
            let ground = Vec3::new(-15.5, 0.14, -4.5 + k as f32 * 2.0);
            let yaw = std::f32::consts::FRAC_PI_2;
            let p = Self::build_pose(AnimClip::IdleBreath, self.time + k as f32 * 0.5, ground, yaw, outfit, Some(WeaponKind::AssaultRifle));
            let look = head_look_at(ground + Vec3::Y * 1.55, yaw, camera_eye, 10.0);
            let skel = submit_living(renderer, &p, self.time + k as f32 * 0.9, look);
            if sim_dt > 0.0 {
                self.outfit_rigs[k].update(sim_dt, &skel, ground.y, wind);
            }
            self.outfit_rigs[k].render(renderer, &skel, outfit, false);
        }

        // 4. East Wing: 12 GPU-animated creatures cycling locomotion & combat poses
        for (k, &(creature, scale, color)) in CREATURE_SHOWCASE.iter().enumerate() {
            let x = if k < 6 { 14.5 } else { 19.5 };
            let z = -4.0 + (k % 6) as f32 * 3.6;
            let ground = Vec3::new(x, 0.14, z);
            let phase = self.time * 5.8 + k as f32 * 1.1;
            let cycle = ((self.time * 0.35 + k as f32 * 0.4) as i32) % 4;
            let anim_z = match (creature, cycle) {
                (CreatureId::Xenomorph | CreatureId::Infected, 1) => -0.6,
                (CreatureId::Xenomorph | CreatureId::Infected, 2) => -2.5,
                (CreatureId::Xenomorph | CreatureId::Infected, 3) => -3.5,
                _ => 0.0,
            };
            let inst = CreatureInstance {
                pos_scale: [ground.x, ground.y, ground.z, scale],
                anim_params: [-std::f32::consts::FRAC_PI_2, phase, anim_z],
                color,
            };
            renderer.submit_creature(creature, inst, ground + Vec3::Y * 1.1, 2.6 * scale.abs());
        }

    }

    pub fn render_hud(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }
        // Positioned cleanly above the bottom key-hint strip.
        let rect = [0.14, 0.815, 0.72, 0.115];
        ui::panel(renderer, rect);
        let speed = match self.speed_idx {
            1 => "0.5X",
            2 => "0.25X",
            3 => "PAUSED",
            _ => "1.0X",
        };
        let wind = match self.wind_level {
            0 => "CALM",
            1 => "BREEZE",
            _ => "STORM",
        };
        let mut top = StackText::<96>::new();
        if self.hero_is_vanguard {
            let clip = VanguardAnim::ALL[self.vanguard_idx].label();
            let _ = write!(top, "VANGUARD (NEW MODEL)  |  {clip}");
        } else {
            let clip = AnimClip::ALL[self.clip_idx].label();
            let outfit = Outfit::ALL[self.outfit_idx].label();
            let _ = write!(top, "CLASSIC MODEL: {outfit}  |  {clip}");
        }
        ui::text_in(renderer, top.as_str(), rect[0] + 0.016, rect[1] + 0.014, rect[2] - 0.032, 0.0175, ui::AMBER);

        let mut mid = StackText::<128>::new();
        let cape = if self.show_cape { "ON" } else { "OFF" };
        let spin = if self.auto_spin { "ON" } else { "OFF" };
        let _ = write!(mid, "SPEED: {speed}   WIND: {wind}   SPRING CAPE: {cape}   SPIN: {spin}   LANE: {}", self.pair.map_or("OFF", |m| clip::get(m).name));
        ui::text_in(renderer, mid.as_str(), rect[0] + 0.016, rect[1] + 0.047, rect[2] - 0.032, 0.0145, ui::INK);

        ui::text_in(
            renderer,
            "[N/P] ANIMATION   [B] LANE   [M] VANGUARD/CLASSIC   [J] WIND   [K] SLOW-MO   [L] CAPE   [H] SPIN   [O/U] OUTFIT/WEAPON",
            rect[0] + 0.016,
            rect[1] + 0.079,
            rect[2] - 0.032,
            0.0124,
            ui::DIM,
        );
    }
}
