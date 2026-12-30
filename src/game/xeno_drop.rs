//! XENOMORPH PRIME — "The Drop Ship" (Aliens 1986) combat drop cinematic:
//! 1. Orbital shot of the troopship over Xenomorph Prime
//! 2. Launch bay boarding: Colonial Marines + APC staged beside the UD-4L Dropship
//! 3. Bay release ("We're in the pipe, five by five"): plunges out of the warship into space
//! 4. Violent atmospheric entry ("Express elevator to hell, going down!"): reentry fire,
//!    turbulence shake, storm clouds & lightning flashes
//! 5. Low-altitude pass over the Xenomorph Prime hive canyon (Drones, Warriors & Queen below!)
//! 6. VTOL flare, 180-deg pivot, touchdown dust & ramp deployment

use std::f32::consts::PI;

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::camera::TacticalCamera;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{CreatureInstance, InstanceRaw};

use crate::game::cinematic::{draw_dropship, CinematicEvent};
use crate::game::content::CreatureId;
use crate::game::effects::Effects;
use crate::game::gait;
use crate::game::ids::MeshId;
use crate::game::models::machines::APC_GUN;
use crate::game::models::refinery::HANGAR;
use crate::game::models::terrain_height;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::weapons::WeaponKind;
use crate::game::world::xenoprime::{APC_AT, HANGAR_AT, PAD, PAD_YAW, RAMP};

/// Shot timeline (seconds).
const ORBIT: f32 = 0.0;
const BAY: f32 = 4.5;
const RELEASE: f32 = 10.5;
const ENTRY_CABIN: f32 = 15.5;
const ENTRY_STORM: f32 = 19.0;
const CANYON_PASS: f32 = 23.0;
const FLARE: f32 = 29.0;
const TOUCHDOWN: f32 = 33.0;
const RAMP_DOWN: f32 = 33.8;
const END: f32 = 38.0;

const CUTS: [f32; 7] = [BAY, RELEASE, ENTRY_CABIN, ENTRY_STORM, CANYON_PASS, FLARE, END];
const CRUISER_AT: Vec3 = Vec3::new(0.0, 1200.0, 0.0);
const BERTH_Z: f32 = 8.0;
const SQUAD: usize = 8;
const JOG: f32 = 3.8;

#[derive(Copy, Clone)]
struct Ship {
    pos: Vec3,
    rot: Quat,
    thrust: f32,
}

impl Ship {
    fn new(pos: Vec3, yaw: f32, pitch: f32, bank: f32, thrust: f32) -> Self {
        Self {
            pos,
            rot: Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(bank),
            thrust,
        }
    }
}

pub struct XenoDrop {
    pub active: bool,
    pub t: f32,
    deployed: bool,
    /// Brief lightning flash intensity (0..1.4) during the storm descent and hive pass.
    pub flash: f32,
}

impl Default for XenoDrop {
    fn default() -> Self {
        Self::new()
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn landed_ship() -> Ship {
    let y = terrain_height(PAD.x, PAD.y);
    Ship::new(Vec3::new(PAD.x, y, PAD.y), PAD_YAW, 0.0, 0.0, 0.0)
}

impl XenoDrop {
    pub fn new() -> Self {
        Self { active: false, t: 0.0, deployed: false, flash: 0.0 }
    }

    pub fn start(&mut self) {
        *self = Self { active: true, t: 0.0, deployed: false, flash: 0.0 };
    }

    pub fn settle(&mut self) {
        self.active = false;
        self.flash = 0.0;
    }

    /// Jump directly to second `t` (sandbox `seek` command for recording shots).
    pub fn seek(&mut self, t: f32, camera: &mut TacticalCamera) {
        self.active = true;
        self.t = t.clamp(0.0, END - 0.05);
        self.deployed = self.t >= RAMP_DOWN;
        self.flash = Self::bolt(self.t);
        camera.cinematic = Some(self.shot());
    }

    /// Planet disc angular size while the scene is in orbit/reentry.
    pub fn space(&self) -> Option<f32> {
        let t = self.t;
        (self.active && t < ENTRY_STORM).then(|| match t {
            t if t < RELEASE => 0.42,
            t if t < ENTRY_CABIN => 0.46 + 0.36 * smooth((t - RELEASE) / (ENTRY_CABIN - RELEASE)),
            t => 0.82 + 0.16 * smooth((t - ENTRY_CABIN) / (ENTRY_STORM - ENTRY_CABIN)),
        })
    }

    /// Reentry atmospheric heating intensity (0..1) for cabin glow & shake.
    pub fn heat(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        if (ENTRY_CABIN..ENTRY_STORM).contains(&self.t) {
            let k = (self.t - ENTRY_CABIN) / (ENTRY_STORM - ENTRY_CABIN);
            (k * PI).sin().powf(0.6)
        } else if (ENTRY_STORM..CANYON_PASS).contains(&self.t) {
            let k = (self.t - ENTRY_STORM) / (CANYON_PASS - ENTRY_STORM);
            (1.0 - k).powi(2) * 0.55
        } else {
            0.0
        }
    }

    /// Lightning flash envelope during atmospheric storm entry & hive pass.
    fn bolt(t: f32) -> f32 {
        let spikes = [19.8f32, 21.4, 22.3, 25.6, 28.1];
        let mut best = 0.0f32;
        for s in spikes {
            let d = (t - s).abs();
            if d < 0.24 {
                best = best.max((1.0 - d / 0.24).powi(2) * 1.35);
            }
        }
        best
    }

    fn ship(&self) -> Ship {
        let t = self.t;
        if !self.active || t >= TOUCHDOWN {
            let thrust = if self.active { (1.0 - (t - TOUCHDOWN) / 1.4).clamp(0.0, 1.0) } else { 0.0 };
            return Ship { thrust, ..landed_ship() };
        }
        if t < RELEASE {
            let warm = 0.65 * smooth((t - RELEASE + 2.4) / 2.4);
            return Ship::new(HANGAR_AT + Vec3::new(0.0, 0.0, BERTH_Z), 0.0, 0.0, 0.0, warm);
        }
        if t < ENTRY_CABIN {
            // Bay release: lifts, noses down, drops hard out of the hangar deck into space!
            let k = (t - RELEASE) / (ENTRY_CABIN - RELEASE);
            if k < 0.45 {
                let u = k / 0.45;
                let lift = 2.4 * smooth(u * 1.4) - 6.5 * (u - 0.45).max(0.0).powi(2);
                let run = 48.0 * u * u;
                let pitch = 0.34 * smooth((u - 0.25) / 0.75);
                return Ship::new(HANGAR_AT + Vec3::new(0.0, lift, BERTH_Z + run), 0.0, pitch, 0.0, 0.75 + 0.25 * u);
            }
            let u = (k - 0.45) / 0.55;
            let pos = CRUISER_AT + Vec3::new(-4.0, -16.0 - 28.0 * u, 26.0 + 78.0 * u);
            return Ship::new(pos, 0.04 * (t * 2.1).sin(), 0.26 + 0.14 * u, 0.12 * (t * 1.8).sin(), 1.0);
        }
        if t < ENTRY_STORM {
            // Express elevator to hell: violent reentry dive with high-frequency hull buffeting!
            let k = t - ENTRY_CABIN;
            let jolt = Vec3::new((t * 43.0).sin(), (t * 59.0).cos(), 0.0) * 0.16;
            let pos = CRUISER_AT + Vec3::new(-6.0 + 2.5 * (t * 1.4).sin(), -52.0 - 18.0 * k, 115.0 + 24.0 * k) + jolt;
            return Ship::new(pos, 0.08 * (t * 2.3).sin(), 0.42 + 0.06 * (t * 19.0).sin(), 0.18 * (t * 3.1).cos(), 1.0);
        }
        if t < CANYON_PASS {
            // Diving through dark storm clouds toward Xenomorph Prime.
            let k = (t - ENTRY_STORM) / (CANYON_PASS - ENTRY_STORM);
            let jolt = Vec3::new((t * 37.0).sin(), (t * 47.0).cos(), 0.0) * 0.10 * (1.0 - k * 0.5);
            let pos = Vec3::new(-48.0 + 36.0 * k, 128.0 - 76.0 * k, -195.0 + 95.0 * k) + jolt;
            return Ship::new(pos, 0.36 - 0.18 * k, 0.30 * (1.0 - k * 0.4), -0.26 * (1.0 - k * 0.5), 1.0);
        }
        if t < FLARE {
            // Low-altitude canyon run swooping over the Hive Citadel & Xenomorphs before banking back to LZ Alpha!
            let k = (t - CANYON_PASS) / (FLARE - CANYON_PASS);
            let a = -0.95 + k * 2.15;
            let pos = Vec3::new(a.sin() * 44.0 - 8.0, 36.0 - 17.0 * smooth(k) + 2.5 * (t * 1.7).sin(), -95.0 + 115.0 * k);
            let next_a = a + 0.04;
            let next_pos = Vec3::new(next_a.sin() * 44.0 - 8.0, 36.0 - 17.0 * smooth(k + 0.02), -95.0 + 115.0 * (k + 0.02));
            let dir = (next_pos - pos).normalize_or(Vec3::Z);
            return Ship::new(pos, dir.x.atan2(dir.z), 0.14 * (1.0 - k), -0.34 * (k * PI).sin(), 0.95);
        }
        // VTOL flare, 180-degree pivot onto landing heading (PI), and vertical descent onto LZ Alpha.
        let k = (t - FLARE) / (TOUCHDOWN - FLARE);
        let landed = landed_ship().pos;
        let hover = landed + Vec3::Y * 13.0;
        if k < 0.45 {
            let u = smooth(k / 0.45);
            let from = Vec3::new(34.0, 24.0, 22.0);
            let pos = from.lerp(hover, u);
            let dir = (hover - from).normalize_or(Vec3::NEG_Z);
            let approach_yaw = dir.x.atan2(dir.z);
            let mut delta = PAD_YAW - approach_yaw;
            while delta > PI { delta -= std::f32::consts::TAU; }
            while delta < -PI { delta += std::f32::consts::TAU; }
            let yaw = approach_yaw + delta * smooth((u - 0.35) / 0.65);
            return Ship::new(pos, yaw, -0.18 * (u * PI).sin(), 0.16 * (1.0 - u), 1.0);
        }
        let u = smooth((k - 0.45) / 0.55);
        let pos = landed + Vec3::Y * (13.0 * (1.0 - u));
        Ship::new(pos, PAD_YAW, -0.06 * (u * PI).sin(), 0.0, 1.0)
    }

    pub fn engine(&self) -> (Vec3, f32) {
        let s = self.ship();
        (s.pos, s.thrust)
    }

    pub fn airborne(&self) -> bool {
        self.active && self.t > RELEASE && self.t < TOUCHDOWN
    }

    pub fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera, effects: &mut Effects) -> CinematicEvent {
        if !self.active {
            return CinematicEvent::None;
        }
        let before = self.t;
        self.t = if skip { END } else { self.t + dt };
        let t = self.t;
        self.flash = if skip { 0.0 } else { Self::bolt(t) };

        if t < END && !skip {
            self.plumes(effects);
        }
        // Violent reentry turbulence shake!
        if (ENTRY_CABIN..CANYON_PASS).contains(&t) && !skip {
            let h = self.heat();
            camera.add_shake(0.14 + 0.32 * h, 0.12);
        }
        // Heavy touchdown impact shake!
        if before < TOUCHDOWN && t >= TOUCHDOWN && !skip {
            camera.add_shake(0.68, 0.42);
        }
        if !self.deployed && t >= RAMP_DOWN {
            self.deployed = true;
            camera.cinematic = Some(self.shot());
            return CinematicEvent::Deploy;
        }
        if t >= END {
            self.active = false;
            self.flash = 0.0;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        camera.cinematic = Some(self.shot());
        CinematicEvent::None
    }

    fn plumes(&self, effects: &mut Effects) {
        let s = self.ship();
        if s.thrust < 0.25 {
            return;
        }
        let vertical = self.t < RELEASE + 1.4 || self.t >= FLARE + 1.5;
        for sx in [-5.1f32, 5.1] {
            let port = s.pos + s.rot * Vec3::new(sx, 1.9, 0.0);
            let dir = if vertical { Vec3::NEG_Y } else { s.rot * Vec3::new(0.0, -0.18, -1.0) };
            effects.spawn_flame_jet(port, dir);
        }
        // Atmospheric reentry plasma fire streaming past the nose & leading edges!
        if (ENTRY_CABIN..ENTRY_STORM + 1.5).contains(&self.t) {
            for sx in [-2.2f32, 0.0, 2.2] {
                let nose = s.pos + s.rot * Vec3::new(sx, 1.8, 6.2);
                effects.spawn_flame_jet(nose, s.rot * Vec3::new(sx * 0.12, 0.22, -1.0));
            }
        }
        // VTOL rotor-wash ash clouds on touchdown!
        if (FLARE + 1.6..TOUCHDOWN + 0.5).contains(&self.t) {
            let alt = s.pos.y - terrain_height(PAD.x, PAD.y);
            if alt < 10.5 {
                for k in 0..4 {
                    let out = Vec2::from_angle(self.t * 8.1 + k as f32 * 1.57);
                    effects.spawn_dash_dust(PAD + out * (3.2 + (1.0 - alt / 10.5) * 4.8), out);
                }
            }
        }
    }

    fn shot(&self) -> (Vec3, Vec3) {
        let t = self.t;
        let span = |a: f32, b: f32| smooth((t - a) / (b - a));
        let s = self.ship();
        if t < BAY {
            // Shot 1: USS Sulaco hanging in dark orbit over Xenomorph Prime.
            let k = (t - ORBIT) / (BAY - ORBIT);
            let eye = CRUISER_AT + Vec3::new(66.0 - 16.0 * k, 20.0 - 6.0 * k, -92.0 + 28.0 * k);
            return (eye, CRUISER_AT + Vec3::new(-8.0, -10.0, 18.0));
        }
        if t < RELEASE {
            // Shot 2: Inside Drop Bay 02 — low dramatic push past the APC & boarding Colonial Marines!
            let k = span(BAY, RELEASE);
            let eye = HANGAR_AT + Vec3::new(6.8 - 4.2 * k, 3.6 - 1.2 * k, -16.0 + 7.5 * k);
            return (eye, HANGAR_AT + Vec3::new(-0.5, 2.2, BERTH_Z - 1.0));
        }
        if t < ENTRY_CABIN {
            // Shot 3: Bay release -> exterior drop chase!
            let k = (t - RELEASE) / (ENTRY_CABIN - RELEASE);
            if k < 0.45 {
                let u = smooth(k / 0.45);
                let eye = HANGAR_AT + Vec3::new(4.2 - 1.5 * u, 3.8 + 1.4 * u, -10.0 + 8.0 * u);
                return (eye, s.pos + Vec3::Y * 2.2);
            }
            let u = smooth((k - 0.45) / 0.55);
            let eye = s.pos + Vec3::new(15.0 - 5.0 * u, 6.5 - 2.0 * u, -24.0 + 4.0 * u);
            return (eye, s.pos + Vec3::new(0.0, 0.5, 12.0));
        }
        if t < ENTRY_STORM {
            // Shot 4A: Tight wing/cockpit-side reentry camera ("Express elevator to hell!")
            let k = span(ENTRY_CABIN, ENTRY_STORM);
            let shake = Vec3::new((t * 47.0).sin() * 0.22, (t * 61.0).cos() * 0.18, 0.0);
            let eye = s.pos + s.rot * Vec3::new(6.4 - 1.8 * k, 3.1 - 0.4 * k, 9.2 - 2.8 * k) + shake;
            return (eye, s.pos + s.rot * Vec3::new(0.0, 2.4, 2.2));
        }
        if t < CANYON_PASS {
            // Shot 4B: Banking exterior chase diving through dark storm clouds & lightning!
            let k = span(ENTRY_STORM, CANYON_PASS);
            let eye = s.pos + Vec3::new(-18.0 + 8.0 * k, 7.5 - 2.5 * k, -26.0 + 6.0 * k);
            return (eye, s.pos + Vec3::new(4.0, -4.0 * k, 18.0));
        }
        if t < FLARE {
            // Shot 5: Sweeping cinematic shot over the rain-slicked Colony Operations complex & Hive Citadel
            // while classic Xenomorphs and the towering Queen prowl below!
            let k = span(CANYON_PASS, FLARE);
            if k < 0.52 {
                let u = k / 0.52;
                let eye = s.pos + Vec3::new(14.0 - 4.0 * u, 5.2, -21.0);
                return (eye, Vec3::new(0.0, 5.0, 12.0).lerp(s.pos + Vec3::new(0.0, -4.0, 14.0), 0.45));
            }
            let u = (k - 0.52) / 0.48;
            let eye = Vec3::new(-10.0 + 5.5 * u, terrain_height(-10.0, 32.0) + 3.0, 30.0 + 3.5 * u);
            let look_xeno = Vec3::new(1.5, terrain_height(1.5, 48.0) + 3.4, 48.0);
            return (eye, look_xeno.lerp(s.pos + Vec3::Y * 1.5, 0.42));
        }
        if t < TOUCHDOWN {
            // Shot 6A: Low dramatic LZ Alpha ground shot as the dropship flares, pivots & slams down!
            let k = span(FLARE, TOUCHDOWN);
            let y = terrain_height(10.5, PAD.y + 13.0);
            let eye = Vec3::new(11.5 - 2.2 * k, y + 2.2 + 1.4 * k, PAD.y + 14.5);
            return (eye, s.pos + Vec3::Y * 2.4);
        }
        // Shot 6B: Ramp drops, marines & APC deploy into Xenomorph Prime!
        let k = span(TOUCHDOWN, END);
        let ry = terrain_height(RAMP.x, RAMP.y);
        let ramp = Vec3::new(RAMP.x, ry, RAMP.y);
        (ramp + Vec3::new(8.2 - 2.5 * k, 3.2 + 2.8 * k, 12.8 + 2.4 * k), ramp + Vec3::new(0.0, 1.4, 2.5 + 3.0 * k))
    }

    pub fn marines_visible(&self) -> bool {
        !self.active || self.t >= RAMP_DOWN
    }

    pub fn letterbox(&self) -> f32 {
        if self.active { (self.t / 0.55).min((END - self.t) / 0.85).clamp(0.0, 1.0) } else { 0.0 }
    }

    pub fn fade(&self) -> f32 {
        if !self.active {
            return 0.0;
        }
        let near = CUTS.iter().map(|c| (self.t - c).abs()).fold(self.t, f32::min);
        (1.0 - near / 0.30).clamp(0.0, 1.0)
    }

    pub fn caption(&self) -> &'static str {
        match self.t {
            t if t < BAY => "USS SULACO  -  XENOMORPH PRIME ORBIT",
            t if t < RELEASE => "DROP BAY 02  -  LOCK AND LOAD",
            t if t < ENTRY_CABIN => "\"WE'RE IN THE PIPE, FIVE BY FIVE\"",
            t if t < ENTRY_STORM => "\"EXPRESS ELEVATOR TO HELL, GOING DOWN!\"",
            t if t < CANYON_PASS => "ATMOSPHERIC ENTRY  -  STORM DECK",
            t if t < FLARE => "XENOMORPH PRIME  -  HIVE SECTOR",
            _ => "LZ ALPHA  -  COLONIAL MARINES DEPLOY",
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let s = self.ship();
        let since = |t0: f32, long: f32| smooth((self.t - t0) / long);
        let ramp = if !self.active {
            1.0
        } else if self.t < RELEASE {
            1.0 - since(RELEASE - 1.3, 1.0)
        } else {
            since(TOUCHDOWN, RAMP_DOWN - TOUCHDOWN)
        };
        draw_dropship(renderer, s.pos, s.rot, s.thrust, ramp);

        if !self.active {
            return;
        }
        let t = self.t;

        // Orbital Mothership (USS Sulaco stand-in) during orbit & bay drop.
        if t < BAY || (RELEASE + 1.8..ENTRY_STORM).contains(&t) {
            renderer.submit(
                MeshId::Mothership,
                InstanceRaw::new(Mat4::from_translation(CRUISER_AT), [0.82, 0.88, 0.96, 1.0]),
                CRUISER_AT,
                110.0,
            );
        }

        // Hangar bay lighting, staged armored APC, and boarding Colonial Marines.
        if (BAY..RELEASE + 2.2).contains(&t) {
            for (x, z) in [(-9.5f32, -7.0f32), (9.5, -7.0), (-9.5, 13.0), (9.5, 13.0)] {
                renderer.push_point_light(HANGAR_AT + Vec3::new(x, HANGAR.1 - 3.2, z), 26.0, [0.72, 0.88, 1.0], 2.5);
            }
            // Pulsing red/amber drop-bay warning strobe.
            let pulse = (t * 6.0).sin() * 0.5 + 0.5;
            renderer.push_point_light(HANGAR_AT + Vec3::new(0.0, 5.8, BERTH_Z - 6.0), 18.0, [1.0, 0.24, 0.12], 1.2 + 2.4 * pulse);

            // Staged armored APC inside Drop Bay 02 beside the ramp!
            let apc_pos = HANGAR_AT + Vec3::new(6.4, 0.0, BERTH_Z - 6.5);
            let apc_rot = Quat::from_rotation_y(-0.35);
            renderer.submit(MeshId::Apc, InstanceRaw::new(Mat4::from_rotation_translation(apc_rot, apc_pos), [0.76, 0.82, 0.80, 1.0]), apc_pos + Vec3::Y * 1.4, 4.5);
            let turret_pos = apc_pos + apc_rot * APC_GUN;
            renderer.submit(MeshId::ApcTurret, InstanceRaw::new(Mat4::from_rotation_translation(apc_rot, turret_pos), [0.76, 0.82, 0.80, 1.0]), turret_pos, 2.0);
        }
        if (BAY..RELEASE).contains(&t) {
            for i in 0..SQUAD {
                self.render_boarding(renderer, i);
            }
        }

        // Reentry heat glow & storm cloud deck during atmospheric descent!
        if (ENTRY_CABIN..CANYON_PASS).contains(&t) {
            let h = self.heat();
            if h > 0.05 {
                renderer.push_point_light(s.pos + s.rot * Vec3::new(0.0, 2.0, 7.0), 28.0, [1.0, 0.45, 0.12], 5.0 * h);
                renderer.push_point_light(s.pos + s.rot * Vec3::new(0.0, 2.4, 2.5), 14.0, [1.0, 0.18, 0.08], 2.5 * ((t * 9.0).sin() * 0.5 + 0.5));
            }
            // Swirling storm clouds rushing past during atmospheric entry!
            if t >= ENTRY_STORM {
                for k in 0..14 {
                    let a = k as f32 * 2.13;
                    let off = Vec3::new(a.cos() * (22.0 + (k % 3) as f32 * 14.0), -8.0 + (k % 5) as f32 * 5.0, ((k as f32 * 19.0 - t * 38.0).rem_euclid(140.0)) - 60.0);
                    let p = s.pos + off;
                    let sc = Vec3::new(14.0 + (k % 3) as f32 * 4.0, 4.5, 14.0);
                    let shade = 0.22 + 0.55 * self.flash;
                    renderer.submit(
                        MeshId::StormCloud,
                        InstanceRaw::new(Mat4::from_scale_rotation_translation(sc, Quat::from_rotation_y(a), p), [shade * 0.72, shade * 0.90, shade * 0.96, 0.92]),
                        p,
                        22.0,
                    );
                }
            }
        }

        // During the low-altitude canyon pass & landing, show classic Xenomorphs & the Queen prowling the hive!
        if t >= CANYON_PASS {
            self.render_hive_preview(renderer);
        }

        // Deployed APC at LZ Alpha once the dropship touches down (replaced by live drivable APC on Deploy).
        if (TOUCHDOWN..RAMP_DOWN).contains(&t) {
            let y = terrain_height(APC_AT.x, APC_AT.y);
            let p = Vec3::new(APC_AT.x, y, APC_AT.y);
            renderer.submit(MeshId::Apc, InstanceRaw::new(Mat4::from_translation(p), [0.76, 0.82, 0.80, 1.0]), p + Vec3::Y * 1.4, 4.5);
            renderer.submit(MeshId::ApcTurret, InstanceRaw::new(Mat4::from_translation(p + APC_GUN), [0.76, 0.82, 0.80, 1.0]), p + APC_GUN, 2.0);
        }
    }

    /// Classic Xenomorph Warriors, Drones & the towering Xenomorph Queen stalking the Hive Citadel during the canyon pass!
    fn render_hive_preview(&self, renderer: &mut Renderer) {
        let t = self.t;
        // Towering Xenomorph Queen standing before the Hive Mouth (+Z)!
        let q_pos = Vec2::new(1.5, 48.0);
        let qy = terrain_height(q_pos.x, q_pos.y);
        let q_inst = CreatureInstance {
            pos_scale: [q_pos.x, qy, q_pos.y, 2.35],
            anim_params: [PI + (t * 0.9).sin() * 0.18, t * 2.4, 0.0],
            color: [34, 42, 48, 0],
        };
        renderer.submit_creature(CreatureId::XenoPrimeQueen, q_inst, Vec3::new(q_pos.x, qy + 3.0, q_pos.y), 6.0);

        // Escort pack of ridged Xenomorph Warriors & smooth-dome Drones advancing down the Rib-Arch avenue!
        const PACK: [(f32, f32, bool, f32); 8] = [
            (-5.5, 39.0, true, 1.22),
            (6.2, 38.0, true, 1.20),
            (-9.2, 33.0, false, 1.06),
            (9.8, 32.0, false, 1.04),
            (-3.2, 42.5, true, -1.04), // quadruped Runner crouch!
            (4.5, 41.5, true, -1.02),
            (-13.5, 45.0, true, 1.38),
            (13.0, 44.0, false, 1.12),
        ];
        for (k, &(x, z, warrior, sc)) in PACK.iter().enumerate() {
            let walk = (t - CANYON_PASS).max(0.0);
            let pz = z - walk * 0.95;
            let py = terrain_height(x, pz);
            let inst = CreatureInstance {
                pos_scale: [x, py, pz, sc],
                anim_params: [PI + ((t + k as f32) * 0.8).sin() * 0.25, t * 6.5 + k as f32 * 1.3, 0.0],
                color: if warrior { [28, 34, 40, 0] } else { [24, 30, 36, 0] },
            };
            let id = if warrior { CreatureId::XenoPrimeWarrior } else { CreatureId::XenoPrimeDrone };
            renderer.submit_creature(id, inst, Vec3::new(x, py + 1.2, pz), 2.8);
        }
    }

    fn render_boarding(&self, renderer: &mut Renderer, i: usize) {
        const KIT: [WeaponKind; 4] = [WeaponKind::AssaultRifle, WeaponKind::SmartGun, WeaponKind::Flamethrower, WeaponKind::Shotgun];
        let col = if i % 2 == 0 { -0.82 } else { 0.82 };
        let start = Vec2::new(col * 1.8, -6.5 - (i / 2) as f32 * 1.4);
        let foot = Vec2::new(col, BERTH_Z - 8.2);
        let inside = Vec2::new(col, BERTH_Z - 3.0);
        let leave = BAY + 0.5 + 0.42 * i as f32;
        let walked = (self.t - leave).max(0.0) * JOG;
        let (first, second) = (start.distance(foot), foot.distance(inside));
        if walked >= first + second {
            return;
        }
        let p = if walked < first { start.lerp(foot, walked / first) } else { foot.lerp(inside, (walked - first) / second) };
        let dir = if walked < first { foot - start } else { inside - foot };
        let y = ((p.y - (BERTH_Z - 7.6)) / 2.6).clamp(0.0, 1.0) * 1.42;
        let moving = walked > 0.0;
        let facing = dir.x.atan2(dir.y);
        soldier::submit_soldier(
            renderer,
            &SoldierPose {
                ground: HANGAR_AT + Vec3::new(p.x, y, p.y),
                yaw: facing * smooth((self.t - leave + 0.4) / 0.4),
                stride: if moving { gait::stride(JOG) } else { 0.0 },
                phase: walked * gait::cadence(JOG) + i as f32,
                move_angle: 0.0,
                lean: if moving { 0.10 } else { 0.0 },
                recoil: 0.0,
                reload: 0.0,
                death: 0.0,
                weapon: KIT[i % KIT.len()],
                unarmed: None,
                sights: 0.0,
                seated: false,
                crouch: 0.0,
                prone: 0.0,
                tilt: 0.0,
                offhand: None,
                haul: None,
                outfit: Outfit::Marine,
                tint: [0.84, 0.94, 1.06, 1.0],
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn xeno_drop_reaches_deploy_and_finishes_cleanly() {
        set_ground_profile(GroundProfile::XenoPrime);
        let mut drop = XenoDrop::new();
        let mut cam = TacticalCamera::new(1280.0 / 720.0);
        let mut fx = Effects::new();
        drop.start();
        let (mut deployed, mut finished) = (false, false);
        for _ in 0..2500 {
            match drop.update(1.0 / 60.0, false, &mut cam, &mut fx) {
                CinematicEvent::Deploy => deployed = true,
                CinematicEvent::Finished => {
                    finished = true;
                    break;
                }
                CinematicEvent::None => {}
            }
        }
        assert!(deployed && finished && !drop.active);
        assert!(drop.ship().pos.distance(landed_ship().pos) < 1e-3);
    }
}
