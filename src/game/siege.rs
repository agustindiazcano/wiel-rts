//! HOSPITAL SIEGE: the convoy of the S.W.A.T. team drives up the avenue to the police line, the team
//! gets out of the back of the truck and clears the hospital. The gunmen inside wait in their rooms
//! and only know of whoever they see.

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::camera::TacticalCamera;
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use crate::game::allies::Role;
use crate::game::cinematic::CinematicEvent;
use crate::game::ids::{MapId, MeshId};
use crate::game::models::chassis::{self, Motion};
use crate::game::models::fleet::{SWAT_BAR, SWAT_DOOR, SWAT_HINGE};
use crate::game::models::traffic::LIGHT_BAR;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::track::{self, halt, pass, smooth, Knot};
use crate::game::weapons::WeaponKind;
use crate::game::world::siege::{gunmen, PARKED};
use crate::game::world::{draw_siren, Siren, SirenKind};
use crate::game::zombie::Post;
use crate::game::Game;

const T_STOP: f32 = 15.5;
const T_DEPLOY: f32 = 16.2;
const T_END: f32 = 22.5;
/// Where each shot starts.
const SHOTS: [f32; 5] = [0.0, 4.4, 8.0, 11.4, T_DEPLOY - 0.4];
/// Gold for clearing the hospital.
const REWARD: u32 = 1500;
/// Seconds that the last message stays.
const NOTE: f32 = 9.0;
/// Scale of the cruisers, like the ones that stand in the street.
const CAR: f32 = 1.10;
const TEAM: [Role; 6] = [Role::Smg, Role::Rifleman, Role::Smg, Role::Gunner, Role::Medic, Role::Rifleman];

/// The truck of the team, the cruiser ahead of it and the one behind.
const ROUTES: [&[Knot]; 3] = [
    &[pass(0.0, 3.2, 0.0, 140.0), pass(5.0, 3.2, 0.0, 98.0), pass(10.0, 3.1, 0.0, 57.0), pass(13.0, 2.4, 0.0, 38.5), halt(T_STOP, 1.6, 0.0, 29.6)],
    &[pass(0.0, 3.2, 0.0, 126.0), pass(5.0, 3.2, 0.0, 84.0), pass(9.0, 3.4, 0.0, 51.0), pass(11.6, 5.6, 0.0, 34.0), halt(13.8, 9.6, 0.0, 27.2)],
    &[pass(0.0, 3.2, 0.0, 153.0), pass(5.0, 3.2, 0.0, 111.0), pass(10.0, 2.6, 0.0, 70.0), pass(13.6, -3.6, 0.0, 44.0), halt(16.4, -6.8, 0.0, 33.6)],
];

/// Officers of the police line, behind their cars: place, heading and how low they are.
const LINE: [(f32, f32, f32, f32, WeaponKind); 12] = [
    (-15.4, 27.6, PI, 0.9, WeaponKind::AssaultRifle),
    (-12.8, 27.7, PI - 0.1, 0.0, WeaponKind::Pistol),
    (13.4, 27.8, PI, 0.0, WeaponKind::Shotgun),
    (16.6, 27.9, PI + 0.1, 0.9, WeaponKind::AssaultRifle),
    (-26.4, 28.8, PI - 0.5, 0.0, WeaponKind::Pistol),
    (26.8, 28.6, PI + 0.5, 0.8, WeaponKind::Shotgun),
    (-19.4, 23.9, PI - 0.3, 0.9, WeaponKind::AssaultRifle),
    (19.6, 23.9, PI + 0.3, 0.9, WeaponKind::AssaultRifle),
    (-40.8, 5.0, 1.6, 0.0, WeaponKind::Shotgun),
    (40.8, -4.4, -1.6, 0.0, WeaponKind::AssaultRifle),
    (-12.4, -28.6, 0.1, 0.0, WeaponKind::Shotgun),
    (13.4, -28.5, -0.1, 0.8, WeaponKind::AssaultRifle),
];
const PI: f32 = std::f32::consts::PI;

pub struct Siege {
    /// The camera belongs to the cinematic.
    pub active: bool,
    /// On this map.
    pub on: bool,
    t: f32,
    deployed: bool,
    /// Gunmen left when it was last counted, and how many there were.
    pub left: usize,
    total: usize,
    done: bool,
    note: f32,
    /// Turn of the wheels of each vehicle.
    roll: [f32; 3],
}

impl Siege {
    pub fn new() -> Self {
        Self { active: false, on: false, t: T_END, deployed: true, left: 0, total: 0, done: false, note: 0.0, roll: [0.0; 3] }
    }

    pub fn start(&mut self) {
        (self.active, self.t, self.deployed) = (true, 0.0, false);
    }

    /// Place, heading and speed of a vehicle.
    fn place(k: usize, t: f32) -> (Vec3, f32, f32) {
        let path = ROUTES[k];
        let end = path[path.len() - 1].t;
        let rest = PARKED[k].1;
        if t >= end {
            return (Vec3::new(PARKED[k].0.x, 0.0, PARKED[k].0.y), rest, 0.0);
        }
        let m = track::motion(path, t);
        let way = m.vel.x.atan2(m.vel.z);
        // Into the place where it stands, over the last meters
        let yaw = way + track::wrap(rest - way) * smooth(end - 1.6, end, t);
        (m.pos, yaw, m.pace())
    }

    fn update(&mut self, dt: f32, skip: bool, camera: &mut TacticalCamera) -> CinematicEvent {
        self.t = if skip { T_END } else { self.t + dt };
        for k in 0..3 {
            let (_, _, pace) = Self::place(k, self.t);
            self.roll[k] = (self.roll[k] + pace * dt / 0.45).rem_euclid(std::f32::consts::TAU);
        }
        let t = self.t;
        let (truck, _, _) = Self::place(0, t);
        let shot = SHOTS.iter().rposition(|s| *s <= t).unwrap_or(0);
        let k = smooth(SHOTS[shot], SHOTS.get(shot + 1).copied().unwrap_or(T_END), t);
        let (eye, look) = match shot {
            // Over the convoy: the hospital is at the end of the avenue
            0 => (truck + Vec3::new(-3.0 + 2.0 * k, 8.5 - 3.0 * k, 21.0 - 4.0 * k), truck + Vec3::new(-1.0, 1.0, -16.0)),
            // They go by close to the ground
            1 => (Vec3::new(-3.4, 0.9, 78.0), truck + Vec3::new(0.0, 1.3, 1.0)),
            // Beside the truck
            2 => (truck + Vec3::new(-6.2 + 1.2 * k, 1.7, -4.6 + 2.5 * k), truck + Vec3::new(0.0, 1.5, 0.2)),
            // From the police line, as they brake
            3 => (Vec3::new(-10.0 + 1.5 * k, 2.3, 21.4), truck + Vec3::new(0.5, 1.4, 0.0)),
            // The team gets out, and what they are about to enter
            _ => (Vec3::new(9.0 - 5.0 * k, 3.2 + 3.0 * k, 39.5 - 1.0 * k), Vec3::new(0.6, 1.6 + 0.8 * k, 32.0 - 21.0 * k)),
        };
        camera.cinematic = Some((eye, look));
        if !self.deployed && t >= T_DEPLOY {
            self.deployed = true;
            if !skip {
                return CinematicEvent::Deploy;
            }
        }
        if t >= T_END {
            self.active = false;
            camera.cinematic = None;
            return CinematicEvent::Finished;
        }
        CinematicEvent::None
    }

    pub fn player_hidden(&self) -> bool {
        self.active && self.t < T_DEPLOY
    }

    /// The truck and the force of its engine.
    pub fn engine(&self) -> Option<(Vec3, f32)> {
        self.active.then(|| {
            let (at, _, pace) = Self::place(0, self.t);
            (at, 0.35 + (pace / 12.0).min(0.65))
        })
    }

    /// The siren of the convoy, on the way.
    pub fn siren(&self) -> Option<Vec3> {
        (self.active && self.t < T_STOP).then(|| Self::place(1, self.t).0)
    }

    fn lights(k: usize, at: Vec3, yaw: f32) -> Siren {
        let rot = Quat::from_rotation_y(yaw);
        let bar = if k == 0 { SWAT_BAR } else { LIGHT_BAR * CAR };
        Siren { pos: at + rot * bar, rot, kind: SirenKind::Police, phase: k as f32 * 0.37 }
    }

    pub fn render(&self, renderer: &mut Renderer, time: f32) {
        if !self.on {
            return;
        }
        for k in 0..3 {
            let (at, yaw, pace) = Self::place(k, self.t);
            let (mesh, scale) = if k == 0 { (MeshId::SwatTruck, 1.0) } else { (MeshId::PatrolCar, CAR) };
            let rot = Quat::from_rotation_y(yaw);
            let ahead = Self::place(k, self.t + 0.25).1;
            let motion = Motion { roll: self.roll[k], steer: if pace > 0.5 { track::wrap(ahead - yaw) * 1.5 } else { 0.0 }, ..Motion::default() };
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, at);
            chassis::draw(renderer, mesh, &m, [1.0; 4], at + Vec3::Y, 3.6, motion, false);
            draw_siren(renderer, &Self::lights(k, at, yaw), time, true);
            if k == 0 {
                // Rear doors: they open wide once it stops
                let open = 2.0 * smooth(T_STOP + 0.1, T_DEPLOY + 0.1, self.t);
                for s in [-1.0f32, 1.0] {
                    let hinge = m * Mat4::from_translation(SWAT_HINGE * Vec3::new(s, 1.0, 1.0)) * Mat4::from_rotation_y(s * -open);
                    let mut part = |x: f32, y: f32, size: Vec3, tint: [f32; 4]| {
                        let p = hinge * Mat4::from_translation(Vec3::new(-s * x, y, 0.0)) * Mat4::from_scale(size);
                        renderer.submit(MeshId::Box, InstanceRaw::new(p, tint), p.w_axis.truncate(), 1.2);
                    };
                    part(SWAT_DOOR.x * 0.5, 0.0, SWAT_DOOR, [0.030, 0.033, 0.042, 1.0]);
                    part(SWAT_DOOR.x * 0.5, 0.48, Vec3::new(0.40, 0.26, 0.075), [0.035, 0.048, 0.060, 1.0]);
                }
            }
            // Headlights, only on the way: the lights of a frame are few
            if self.active && k < 2 {
                renderer.push_point_light(at + rot * Vec3::new(0.0, 1.0, 6.0), 12.0, [1.0, 0.95, 0.82], 1.6);
            }
        }
        for (i, &(x, z, yaw, crouch, weapon)) in LINE.iter().enumerate() {
            let sway = (time * 0.7 + i as f32 * 1.9).sin();
            let pose = SoldierPose {
                ground: Vec3::new(x, 0.0, z),
                yaw: yaw + sway * 0.06,
                stride: 0.0, phase: 0.0, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0,
                weapon,
                unarmed: None,
                seated: false, crouch, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None, haul: None,
                outfit: Outfit::Officer,
                tint: [1.0; 4],
            };
            soldier::submit_soldier(renderer, &pose);
        }
    }

    /// Bars and captions of the cinematic. False without one.
    pub fn render_titles(&self, renderer: &mut Renderer) -> bool {
        if !self.active {
            return false;
        }
        let k = (self.t / 0.6).min((T_END - self.t) / 0.8).clamp(0.0, 1.0);
        let h = 0.11 * k;
        renderer.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
        renderer.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
        let title = match self.t {
            t if t < SHOTS[1] => "CENTRAL AVENUE  -  ALL UNITS TO MERCY HOSPITAL",
            t if t < SHOTS[3] => "GUNMEN HOLD BOTH FLOORS",
            t if t < SHOTS[4] => "THE POLICE HAVE CLOSED EVERY STREET",
            _ => "S.W.A.T. TEAM  -  CLEAR THE HOSPITAL ROOM BY ROOM",
        };
        draw_text_centered(renderer, title, 0.5, 1.0 - h + 0.03, 0.0105, 0.026, [0.70, 0.88, 1.0, k]);
        draw_text_centered(renderer, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * k]);
        true
    }
}

/// Place of soldier `k` of the team when they are out, behind the police line. The player is ahead of them.
fn muster(k: usize) -> Vec2 {
    Vec2::new(-4.6 + 1.3 * (k % 3) as f32, 24.8 + 1.5 * (k / 3) as f32)
}

impl Game {
    /// Everything of the map in its place, without the cinematic.
    pub(super) fn begin_siege(&mut self) {
        self.siege = Siege::new();
        self.siege.on = self.world.map_id == MapId::Siege;
        if !self.siege.on {
            return;
        }
        (self.zombies.hold, self.zombies.to_spawn) = (true, 0);
        for (k, (at, yaw)) in gunmen().enumerate() {
            let arm = match k % 5 {
                1 | 4 => WeaponKind::Smg,
                3 => WeaponKind::Shotgun,
                _ => WeaponKind::AssaultRifle,
            };
            self.zombies.guard(at, yaw, arm);
        }
        self.siege.total = self.zombies.manned(Post::Guard);
        self.siege.left = self.siege.total;
        self.deploy_swat();
    }

    /// The team gets out of the back of the truck.
    fn deploy_swat(&mut self) {
        self.player.position = Vec2::new(-2.0, 23.4);
        self.player.yaw = PI;
        for (k, role) in TEAM.into_iter().enumerate() {
            let out = self.siege.active;
            let door = Vec2::new(1.9 + if k % 2 == 0 { -0.5 } else { 0.5 }, 34.0 + 0.75 * (k / 2) as f32);
            self.allies.post(role, if out { door } else { muster(k) }, PI);
            if let Some(a) = self.allies.allies.last_mut().filter(|_| out) {
                a.order(muster(k), muster(k));
            }
        }
    }

    pub(super) fn update_siege_opening(&mut self, dt: f32) {
        let skip = self.input.is_key_just_pressed(KeyCode::Space) || self.input.is_key_just_pressed(KeyCode::Enter) || std::mem::take(&mut self.pending_skip);
        self.elapsed += dt;
        match self.siege.update(dt, skip, &mut self.camera) {
            CinematicEvent::Deploy => self.deploy_swat(),
            CinematicEvent::Finished => {
                if self.allies.count() == 0 {
                    self.deploy_swat();
                }
                for a in &mut self.allies.allies {
                    a.order_pos = None;
                }
                self.camera.target = self.player.world_pos() + Vec3::new(0.0, 0.9, 0.0);
                self.camera.yaw = 0.0;
            }
            CinematicEvent::None => {}
        }
        let leader = self.leader();
        self.allies.update(dt, leader, &self.world, &self.zombies, &mut self.nav, &mut self.ally_shots_buf);
        self.effects.update(dt);
        self.camera.update(dt);
        self.input.end_frame();
    }

    pub(super) fn update_siege(&mut self, dt: f32) {
        if !self.siege.on {
            return;
        }
        self.siege.note = (self.siege.note - dt).max(0.0);
        self.siege.left = self.zombies.manned(Post::Guard);
        if self.siege.left == 0 && !self.siege.done {
            (self.siege.done, self.siege.note) = (true, NOTE);
            self.player.gold += REWARD;
            self.sound.click();
        }
    }

    pub(super) fn render_siege_hud(&self, renderer: &mut Renderer) {
        use std::fmt::Write;
        if !self.siege.on {
            return;
        }
        if self.siege.done {
            let a = (self.siege.note / 1.0).min(1.0);
            if a > 0.0 {
                draw_text_centered(renderer, "HOSPITAL SECURE", 0.5, 0.20, 0.018, 0.045, [0.62, 1.0, 0.70, a]);
                draw_text_centered(renderer, "EVERY ROOM IS CLEAR", 0.5, 0.255, 0.0085, 0.021, [0.80, 0.86, 0.90, a]);
            }
            return;
        }
        let mut text = StackText::<64>::new();
        let _ = write!(text, "CLEAR THE HOSPITAL: {} OF {} GUNMEN LEFT", self.siege.left, self.siege.total);
        draw_text_centered(renderer, text.as_str(), 0.5, 0.092, 0.0075, 0.018, [0.80, 0.90, 1.0, 0.95]);
    }

    /// Console: jumps within the cinematic.
    pub fn seek_siege(&mut self, t: f32) {
        if self.siege.active {
            self.siege.t = t.clamp(0.0, T_END - 0.05);
        }
    }

    pub fn report_siege(&self) {
        println!("[console] siege: {} of {} gunmen left{}", self.siege.left, self.siege.total, if self.siege.done { ", hospital secure" } else { "" });
    }
}
