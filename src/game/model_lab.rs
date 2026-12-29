//! MODEL LAB (`MapId::ModelLab`): the models that `tools/blender-lab` makes, moving. The marine of the
//! game and his replica do the same drills at the same time; the golem has its own ones; the police
//! car flashes, turns or drives around the yard next to the one of the game.

pub mod drill;
pub mod golem;

use std::f32::consts::{PI, TAU};
use std::fmt::Write;

use glam::{Mat4, Vec2, Vec3};
use wiel_engine::font::StackText;
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::{CreatureInstance, InstanceRaw};
use winit::keyboard::KeyCode;

use crate::game::content::{CharacterId, CreatureId};
use crate::game::ids::MeshId;
use crate::game::models::chassis;
use crate::game::models::model_lab::{AXLES, TRACK, WHEEL_R};
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::ui;
use crate::game::weapons::WeaponKind;
use crate::game::world::model_lab::{BEASTS, CARS, GOLEM, MARINES, RIFLE};
use drill::Drill;
use golem::GolemClip;

/// What the marines do: a drill with empty hands, or a pose of the game with the new rifle.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Act {
    Drill(Drill),
    Patrol,
    Aim,
    Kneel,
    TPose,
}

const ACTS: [(&str, Act); 12] = [
    ("SALUTE", Act::Drill(Drill::Salute)),
    ("AT EASE", Act::Drill(Drill::AtEase)),
    ("WALK", Act::Drill(Drill::Walk)),
    ("RUN", Act::Drill(Drill::Run)),
    ("JUMPING JACKS", Act::Drill(Drill::JumpingJacks)),
    ("PUSH-UPS", Act::Drill(Drill::PushUps)),
    ("BOXING", Act::Drill(Drill::Boxing)),
    ("DANCE", Act::Drill(Drill::Dance)),
    ("PATROL WITH THE AK", Act::Patrol),
    ("AIM AND FIRE THE AK", Act::Aim),
    ("KNEEL AND FIRE THE AK", Act::Kneel),
    ("T-POSE", Act::TPose),
];
const MEN: [CharacterId; 5] = [CharacterId::Marine, CharacterId::MarineDesert, CharacterId::StudioMarine, CharacterId::Policewoman, CharacterId::StudioPolice];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Patrol {
    Parked,
    Siren,
    Driving,
}

pub struct ModelLab {
    pub active: bool,
    time: f32,
    act: usize,
    golem: usize,
    car: Patrol,
    /// Meters run around the yard.
    road: f32,
    speed: usize,
    spin: bool,
    yaw: f32,
}

impl Default for ModelLab {
    fn default() -> Self {
        Self { active: false, time: 0.0, act: 0, golem: 0, car: Patrol::Siren, road: 0.0, speed: 0, spin: false, yaw: 0.0 }
    }
}

const SPEEDS: [(&str, f32); 4] = [("1.0X", 1.0), ("0.5X", 0.5), ("0.25X", 0.25), ("PAUSED", 0.0)];
/// The lap of the car: an oval around everything, at 9 m/s.
const LAP: Vec2 = Vec2::new(27.0, 30.0);

impl ModelLab {
    pub fn reset(&mut self, active: bool) {
        *self = Self { active, ..Self::default() };
    }

    pub fn update(&mut self, dt: f32, input: &InputState) {
        if !self.active {
            return;
        }
        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        if pressed(KeyCode::KeyN, KeyCode::BracketRight) {
            self.show(self.act + 1);
        }
        if pressed(KeyCode::KeyP, KeyCode::BracketLeft) {
            self.show(self.act + ACTS.len() - 1);
        }
        if input.is_key_just_pressed(KeyCode::KeyO) {
            self.move_golem(self.golem + 1);
        }
        if input.is_key_just_pressed(KeyCode::KeyU) {
            self.car = match self.car {
                Patrol::Parked => Patrol::Siren,
                Patrol::Siren => Patrol::Driving,
                Patrol::Driving => Patrol::Parked,
            };
        }
        if input.is_key_just_pressed(KeyCode::KeyK) {
            self.speed = (self.speed + 1) % SPEEDS.len();
        }
        if input.is_key_just_pressed(KeyCode::KeyH) {
            self.spin = !self.spin;
        }
        let dt = dt * SPEEDS[self.speed].1;
        self.time += dt;
        if self.spin {
            self.yaw = (self.yaw + dt * 0.8) % TAU;
        }
        if self.car == Patrol::Driving {
            self.road += dt * 9.0;
        }
    }

    /// Chooses what the marines do. For the keys and for the console.
    pub fn show(&mut self, act: usize) {
        self.act = act % ACTS.len();
        self.time = 0.0;
    }

    pub fn move_golem(&mut self, clip: usize) {
        self.golem = clip % GolemClip::ALL.len();
        self.time = 0.0;
    }

    /// `modellab act N|golem N|at SECONDS|turn DEGREES|play|car parked|siren|drive` of the console.
    pub fn command(&mut self, what: &str, value: &str) -> bool {
        let n = value.parse::<f32>().unwrap_or(0.0).max(0.0);
        match (what, value) {
            ("act", _) => self.show(n as usize),
            ("golem", _) => self.move_golem(n as usize),
            ("at", _) => (self.time, self.speed) = (n, 3),
            ("turn", _) => self.yaw = n.to_radians(),
            ("play", _) => self.speed = 0,
            ("car", "parked") => self.car = Patrol::Parked,
            ("car", "siren") => self.car = Patrol::Siren,
            ("car", "drive") => (self.car, self.road) = (Patrol::Driving, 0.0),
            _ => return false,
        }
        true
    }

    pub fn render(&self, renderer: &mut Renderer) {
        if !self.active {
            return;
        }
        for (id, at) in MEN.into_iter().zip(MARINES) {
            self.draw_marine(renderer, id, at);
        }
        golem::draw(renderer, GolemClip::ALL[self.golem], self.time, Mat4::from_translation(GOLEM) * Mat4::from_rotation_y(self.yaw));
        // The rifle, three times its size, always turning.
        let turn = Mat4::from_translation(RIFLE) * Mat4::from_rotation_y(self.time * 0.6 + self.yaw) * Mat4::from_rotation_z(0.12) * Mat4::from_scale(Vec3::splat(2.6));
        renderer.submit(MeshId::LabRifle, InstanceRaw::new(turn * Mat4::from_translation(Vec3::new(0.0, 0.03, -0.08)), [1.0; 4]), RIFLE, 1.4);
        self.draw_cars(renderer);
        // They walk, and now and then attack.
        let state = if self.time % 13.0 > 9.5 { -2.05 } else { 0.0 };
        for (id, at, scale, pace, color) in [(CreatureId::Rex, BEASTS[0], 2.3, 2.3, [235, 240, 224, 0]), (CreatureId::Xenomorph, BEASTS[1], 1.35, 4.2, [24, 27, 30, 0])] {
            let inst = CreatureInstance { pos_scale: [at.x, at.y, at.z, scale], anim_params: [0.35 * -at.x.signum() + self.yaw, self.time * pace, state], color };
            renderer.submit_creature(id, inst, at + Vec3::Y * scale, 2.8 * scale);
        }
    }

    fn draw_marine(&self, renderer: &mut Renderer, id: CharacterId, at: Vec3) {
        let (Some(frame), Some(bind)) = (renderer.character_frame(id), renderer.character_bind_pose(id)) else { return };
        let (t, center) = (self.time, at + Vec3::Y * 0.9);
        let root = Mat4::from_translation(at) * Mat4::from_rotation_y(self.yaw);
        let act = ACTS[self.act].1;
        renderer.push_capsule_shadow(at + Vec3::Y * 0.72, 0.42);
        let armed = |stride: f32, phase: f32, crouch: f32, sights: f32, recoil: f32| SoldierPose {
            ground: at,
            yaw: self.yaw,
            stride,
            phase,
            move_angle: 0.0,
            lean: 0.0,
            recoil,
            reload: 0.0,
            death: 0.0,
            weapon: WeaponKind::AssaultRifle,
            unarmed: None,
            seated: false,
            crouch,
            prone: 0.0,
            sights,
            tilt: 0.0,
            offhand: None,
            haul: None,
            outfit: Outfit::Marine,
            tint: [1.0; 4],
        };
        // Bursts of four shots, ten per second.
        let (burst, shot) = (t % 1.6, (t * 10.0).fract());
        let firing = burst < 0.4;
        let recoil = if firing { (1.0 - shot * 1.8).max(0.0) } else { 0.0 };
        let p = match act {
            Act::Drill(drill) => {
                let bones = drill::bones(&drill.pose(t), &frame, root);
                return renderer.submit_character(id, &bones, [1.0; 4], center, 1.5);
            }
            Act::TPose => return renderer.submit_character(id, &bind.map(|b| root * b), [1.0; 4], center, 1.5),
            Act::Patrol => armed(0.45, t * 5.2, 0.0, 0.3, 0.0),
            Act::Aim => armed(0.0, 0.0, 0.0, 1.0, recoil),
            Act::Kneel => armed(0.0, 0.0, 1.0, 1.0, recoil),
        };
        let s = soldier::pose(&p, &frame);
        renderer.submit_character(id, &s.palette(), [1.0; 4], center, 1.5);
        // The grip of the AK goes where the hand holds the carbine.
        let gun = s.weapon * Mat4::from_translation(Vec3::new(0.0, 0.066, 0.010));
        renderer.submit(MeshId::LabRifle, InstanceRaw::new(gun, [1.0; 4]), center, 1.5);
        if act != Act::Patrol && firing && shot < 0.4 {
            renderer.push_point_light(gun.transform_point3(Vec3::new(0.0, 0.0, 0.66)), 2.6, [1.0, 0.72, 0.35], 0.5);
        }
    }

    /// Place of the car, how much its wheels have turned and how much they steer.
    fn road(&self) -> (Mat4, f32, f32) {
        if self.car != Patrol::Driving {
            return (Mat4::from_translation(CARS[0]) * Mat4::from_rotation_y(-0.9 + self.yaw), 0.0, if self.spin { 0.0 } else { 0.35 });
        }
        let a = self.road / ((LAP.x + LAP.y) * 0.5);
        let (at, ahead) = (Vec3::new(LAP.x * a.cos(), 0.0, LAP.y * a.sin()), Vec2::new(-LAP.x * a.sin(), LAP.y * a.cos()));
        (Mat4::from_translation(at) * Mat4::from_rotation_y(ahead.x.atan2(ahead.y)), self.road / WHEEL_R, -0.10)
    }

    fn draw_cars(&self, renderer: &mut Renderer) {
        let (m, roll, steer) = self.road();
        let center = m.transform_point3(Vec3::Y * 0.7);
        let mut put = |mesh: MeshId, m: Mat4, tint: [f32; 4]| renderer.submit(mesh, InstanceRaw::new(m, tint), center, 3.2);
        put(MeshId::LabCar, m, [1.0; 4]);
        for (k, z) in AXLES.into_iter().enumerate() {
            for s in [-1.0f32, 1.0] {
                let lead = if k == 0 { steer } else { 0.0 };
                // The wheel looks to the left: the right one is turned around, and rolls the other way.
                let (face, roll) = if s > 0.0 { (0.0, roll) } else { (PI, -roll) };
                put(MeshId::LabWheel, m * Mat4::from_translation(Vec3::new(s * TRACK, WHEEL_R, z)) * Mat4::from_rotation_y(lead + face) * Mat4::from_rotation_x(roll), [1.0; 4]);
            }
        }
        // Three flashes at one side and three at the other.
        let beat = (self.time * 1.7).fract() * 2.0;
        let flash = (beat.fract() * 6.0) as u32 % 2 == 0;
        let on = [flash && beat < 1.0, flash && beat >= 1.0].map(|on| on && self.car != Patrol::Parked);
        let (red, blue) = (if on[0] { 1.6 } else { 0.10 }, if on[1] { 1.6 } else { 0.10 });
        put(MeshId::LabCarRed, m, [red, red, red, 1.0]);
        put(MeshId::LabCarBlue, m, [blue, blue, blue, 1.0]);
        for (lit, side, color) in [(on[0], -0.4, [1.0, 0.10, 0.06]), (on[1], 0.4, [0.10, 0.25, 1.0])] {
            if lit {
                renderer.push_point_light(m.transform_point3(Vec3::new(side, 1.95, -0.1)), 11.0, color, 3.2);
            }
        }
        let other = Mat4::from_translation(CARS[1]) * Mat4::from_rotation_y(0.9 + self.yaw);
        chassis::draw(renderer, MeshId::PatrolCar, &other, [1.0; 4], CARS[1] + Vec3::Y * 0.7, 3.2, chassis::Motion::default(), false);
    }

    pub fn render_hud(&self, renderer: &mut Renderer) {
        let rect = [0.16, 0.815, 0.68, 0.115];
        ui::panel(renderer, rect);
        let mut top = StackText::<96>::new();
        let _ = write!(top, "PEOPLE: {}   GOLEM: {}", ACTS[self.act].0, GolemClip::ALL[self.golem].label());
        ui::text_in(renderer, top.as_str(), rect[0] + 0.016, rect[1] + 0.014, rect[2] - 0.032, 0.0175, ui::AMBER);
        let mut mid = StackText::<96>::new();
        let car = match self.car {
            Patrol::Parked => "PARKED",
            Patrol::Siren => "SIREN",
            Patrol::Driving => "DRIVING",
        };
        let _ = write!(mid, "SPEED: {}   TURNTABLE: {}   POLICE CAR: {car}", SPEEDS[self.speed].0, if self.spin { "ON" } else { "OFF" });
        ui::text_in(renderer, mid.as_str(), rect[0] + 0.016, rect[1] + 0.047, rect[2] - 0.032, 0.0145, ui::INK);
        ui::text_in(renderer, "N / P: PEOPLE   O: GOLEM   U: POLICE CAR   K: SPEED   H: TURNTABLE   E: DOORS   L: NEW GLASS", rect[0] + 0.016, rect[1] + 0.079, rect[2] - 0.032, 0.0124, ui::DIM);
    }
}
