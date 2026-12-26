//! The breacher exosuit of THE VAULT. While it is worn it takes the keyboard and the mouse: the player
//! below only walks where it says, and its hull takes the blows. Without hull there is no suit left.

use std::f32::consts::{PI, TAU};
use std::fmt::Write;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use crate::game::ids::MeshId;
use crate::game::models::exosuit::{HIPS, HIP_X, MUZZLE, SHOULDER, THIGH, UPPER_ARM};
use crate::game::munitions::Round;
use crate::game::player::Drive;
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::sound::bank::Sfx;
use crate::game::weapons::WeaponKind;
use crate::game::Game;

pub const HULL: f32 = 900.0;
const FUEL: f32 = 250.0;
const ROUNDS: u32 = 850;
const ROCKETS: u32 = 24;
const GAS: f32 = 100.0;
/// Meters that the eyes are higher than on foot.
const TALL: f32 = 0.92;

const SPIN_UP: f32 = 0.30;
const EVERY: f32 = 0.055;
const BULLET: f32 = 27.0;
const REACH: f32 = 85.0;
/// Seconds between two licks of the flame, what each one takes and burns, and how far it goes.
const LICK: f32 = 0.10;
const LICK_FUEL: f32 = 1.3;
const LICK_DAMAGE: f32 = 17.0;
const FLAME: f32 = 11.5;
const LAUNCH_EVERY: f32 = 0.75;
/// Hull that a second of welding gives back, and the gas that it takes.
const WELD: f32 = 60.0;
const WELD_GAS: f32 = 11.0;
/// From how far the pilot gets in, and the room that it takes while it is parked.
const BOARD: f32 = 2.8;
const BULK: f32 = 0.95;
/// Meters between two steps.
const PACE: f32 = 1.55;

/// Keys that the suit leaves to the rest of the game: the menu and the shop.
const PASSES: [KeyCode; 3] = [KeyCode::Escape, KeyCode::KeyB, KeyCode::Tab];

pub struct Exosuit {
    pub on: bool,
    pub fuel: f32,
    pub rounds: u32,
    pub rockets: u32,
    pub gas: f32,
    /// From 0 to 1, and where the barrels are.
    spin: f32,
    barrel: f32,
    next_round: f32,
    next_lick: f32,
    next_rocket: f32,
    kick: f32,
    welding: bool,
    flaming: bool,
    /// Meters walked since the last step, and which foot it was.
    walked: f32,
    left: bool,
    sway: f32,
    dir: Vec2,
    /// Where it stands while nobody wears it: place, yaw and hull.
    pub parked: Option<(Vec2, f32, f32)>,
    /// E, for whatever the mission wants of it.
    pub hand: bool,
    /// Input that the rest of the game sees while the suit is worn: only the view.
    blank: InputState,
}

impl Exosuit {
    pub fn new() -> Self {
        Self {
            on: false, fuel: FUEL, rounds: ROUNDS, rockets: ROCKETS, gas: GAS, spin: 0.0, barrel: 0.0, next_round: 0.0, next_lick: 0.0, next_rocket: 0.0,
            kick: 0.0, welding: false, flaming: false, walked: 0.0, left: false, sway: 0.0, dir: Vec2::ZERO, parked: None, hand: false, blank: InputState::new(),
        }
    }

    pub fn reset(&mut self) {
        let blank = std::mem::take(&mut self.blank);
        *self = Self { blank, ..Self::new() };
    }

    pub fn drive(&self) -> Drive {
        Drive { dir: self.dir, run: true, ..Drive::default() }
    }

    /// Takes the input of the game away, except for what turns the view and opens the menu and the shop.
    pub fn hide_input(&mut self, input: &mut InputState) {
        std::mem::swap(input, &mut self.blank);
        (input.mouse_delta, input.raw_mouse_delta) = (self.blank.mouse_delta, self.blank.raw_mouse_delta);
        for key in PASSES {
            if self.blank.is_key_just_pressed(key) {
                input.handle_key(key, true);
            }
        }
    }

    pub fn give_input_back(&mut self, input: &mut InputState) {
        PASSES.into_iter().for_each(|key| input.handle_key(key, false));
        input.end_frame();
        std::mem::swap(input, &mut self.blank);
        input.end_frame();
    }
}

/// How a suit stands somewhere.
#[derive(Copy, Clone, Debug)]
pub struct SuitPose {
    pub ground: Vec3,
    pub rot: Quat,
    /// Bent knees, from 0 to 1.
    pub crouch: f32,
    /// Legs that hang instead of standing.
    pub hang: bool,
    pub pilot: bool,
    /// Turn of the barrels.
    pub barrel: f32,
}

/// The whole suit, seen from outside.
pub fn draw(r: &mut Renderer, p: &SuitPose) {
    let mut part = |mesh: MeshId, m: Mat4, radius: f32| r.submit(mesh, InstanceRaw::new(m, [1.0; 4]), m.w_axis.truncate(), radius);
    let bend = if p.hang { 0.35 } else { 0.10 + 0.75 * p.crouch };
    // Knees that bend lower the hips; hanging, the legs go down from them.
    let shin = HIPS - THIGH;
    let hips = if p.hang { HIPS } else { THIGH * bend.cos() + shin * (bend * 0.8).cos() };
    let base = Mat4::from_rotation_translation(p.rot, p.ground) * Mat4::from_translation(Vec3::new(0.0, hips, -0.10 * bend));
    part(MeshId::SuitBody, base, 1.6);
    for s in [-1.0f32, 1.0] {
        let hip = base * Mat4::from_translation(Vec3::new(s * HIP_X, 0.0, 0.0)) * Mat4::from_rotation_x(-bend);
        part(MeshId::SuitThigh, hip, 0.7);
        part(MeshId::SuitShin, hip * Mat4::from_translation(Vec3::new(0.0, -THIGH, 0.0)) * Mat4::from_rotation_x(bend * if p.hang { 1.6 } else { 1.8 }), 1.0);
        let shoulder = base * Mat4::from_translation(SHOULDER * Vec3::new(s, 1.0, 1.0)) * Mat4::from_rotation_z(s * 0.10) * Mat4::from_rotation_x(0.25);
        part(MeshId::SuitArm, shoulder, 0.6);
        let elbow = shoulder * Mat4::from_translation(Vec3::new(0.0, -UPPER_ARM, 0.0)) * Mat4::from_rotation_x(if p.hang { 0.7 } else { -0.05 });
        if s < 0.0 {
            part(MeshId::SuitCannon, elbow, 0.8);
            part(MeshId::SuitBarrels, elbow * Mat4::from_rotation_z(p.barrel), 1.3);
        } else {
            part(MeshId::SuitTorch, elbow, 1.2);
        }
    }
    if p.pilot {
        let seat = base.transform_point3(Vec3::new(0.0, 0.30, -0.06));
        let ahead = p.rot * Vec3::Z;
        soldier::submit_soldier(r, &SoldierPose { seated: true, ..standing(seat, ahead.x.atan2(ahead.z)) });
    }
}

/// A marine with empty hands.
pub fn standing(ground: Vec3, yaw: f32) -> SoldierPose {
    SoldierPose {
        ground, yaw,
        stride: 0.0, phase: 0.0, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0,
        weapon: WeaponKind::Pistol,
        unarmed: Some(0.0),
        seated: false, crouch: 0.0, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None, haul: None,
        outfit: Outfit::Marine,
        tint: [1.0; 4],
    }
}

impl Game {
    /// The suit has the controls now.
    pub(super) fn suited(&self) -> bool {
        self.suit.on && self.player.alive && !self.cinematic_active() && !self.menu.open && !self.shop.open && !self.bag.open && !self.editor.active
    }

    /// The player gets into a suit that is new.
    pub(super) fn put_suit_on(&mut self) {
        self.suit.reset();
        self.suit.on = true;
        (self.player.hull, self.player.tall) = (HULL, TALL);
        self.player.land();
        self.shoulder_off();
    }

    pub(super) fn take_suit_off(&mut self) {
        self.suit.on = false;
        (self.player.hull, self.player.tall) = (0.0, 0.0);
    }

    /// Whether the player is on foot next to the suit.
    fn beside_suit(&self) -> bool {
        self.player.alive && self.camera.is_fps() && self.suit.parked.is_some_and(|(at, ..)| at.distance(self.player.position) < BOARD)
            && !self.cinematic_active() && !self.menu.open && !self.shop.open && !self.bag.open && !self.editor.active
    }

    /// X gets in and out. True when it did: the key is not for anybody else.
    pub(super) fn board_suit(&mut self) -> bool {
        if !self.input.is_key_just_pressed(KeyCode::KeyX) {
            return false;
        }
        if self.suited() {
            self.leave_suit();
            return true;
        }
        let Some((at, yaw, hull)) = self.suit.parked.filter(|_| self.beside_suit()) else { return false };
        self.suit.parked = None;
        self.suit.on = true;
        self.player.stand_at(Vec3::new(at.x, 0.0, at.y));
        (self.player.velocity, self.player.yaw) = (Vec2::ZERO, yaw);
        (self.camera.fps_yaw, self.camera.fps_pitch) = (yaw, 0.0);
        (self.player.hull, self.player.tall) = (hull, TALL);
        self.shoulder_off();
        self.sound.play(Sfx::HitMetal, self.player.world_pos());
        self.camera.add_shake(0.12, 0.2);
        true
    }

    /// The pilot climbs down, in front of the suit if there is room.
    fn leave_suit(&mut self) {
        let (at, yaw) = (self.player.position, self.camera.fps_yaw);
        let eye = Vec3::new(at.x, 1.2, at.y);
        let place = [0.0, PI * 0.5, -PI * 0.5, PI].into_iter().find_map(|turn: f32| {
            let to = at + Vec2::new((yaw + turn).sin(), (yaw + turn).cos()) * 1.5;
            let free = self.world.resolve_circle(to, self.player.radius);
            (free.distance(to) < 0.3 && self.world.in_sight(eye, Vec3::new(free.x, 1.2, free.y))).then_some(free)
        });
        // Walls all around: it stays in.
        let Some(place) = place else { return };
        let hull = self.player.hull;
        self.take_suit_off();
        (self.suit.parked, self.suit.spin, self.suit.hand) = (Some((at, yaw, hull)), 0.0, false);
        (self.suit.welding, self.suit.flaming, self.suit.dir) = (false, false, Vec2::ZERO);
        self.player.stand_at(Vec3::new(place.x, 0.0, place.y));
        self.player.velocity = Vec2::ZERO;
        self.sound.play(Sfx::HitMetal, self.player.world_pos());
    }

    /// Nobody walks through the suit that is parked.
    pub(super) fn keep_off_suit(&mut self) {
        let Some((at, ..)) = self.suit.parked else { return };
        let away = self.player.position - at;
        if away.length() < BULK {
            let to = at + away.normalize_or(Vec2::Y) * BULK;
            self.player.position = self.world.resolve_circle(to, self.player.radius);
        }
    }

    /// From the view of the pilot: x to the right, y up and z ahead.
    fn cockpit_view(&self) -> Mat4 {
        let (eye, ahead, right) = (self.camera.eye_position(), self.camera.fps_forward(), self.camera.fps_right());
        // The meshes have their anatomical right on -X, like everything else.
        Mat4::from_cols((-right).extend(0.0), right.cross(ahead).extend(0.0), ahead.extend(0.0), eye.extend(1.0))
    }

    /// Forearms: `side` -1 the cannon, 1 the torch.
    fn forearm(&self, side: f32) -> Mat4 {
        let bob = (self.suit.walked / PACE * PI).sin();
        let foot = if self.suit.left { 1.0 } else { -1.0 };
        let kick = if side < 0.0 { self.suit.kick } else { 0.0 };
        let at = Vec3::new(side * 0.52, -0.40 - 0.022 * bob + 0.005 * self.suit.sway.sin(), 0.16 - 0.05 * kick);
        self.cockpit_view() * Mat4::from_translation(at) * Mat4::from_rotation_y(-side * 0.13 + 0.006 * foot * bob) * Mat4::from_rotation_x(-0.10 - 0.02 * kick)
    }

    /// Reads the controls, walks, fires and welds.
    pub(super) fn work_suit(&mut self, dt: f32) {
        let key = |k| self.input.is_key_down(k);
        let (ahead, right) = (self.camera.forward_xz(), self.camera.right_xz());
        let axis = |plus: [KeyCode; 2], minus: [KeyCode; 2]| plus.into_iter().any(key) as i32 as f32 - minus.into_iter().any(key) as i32 as f32;
        let dir = ahead * axis([KeyCode::KeyW, KeyCode::ArrowUp], [KeyCode::KeyS, KeyCode::ArrowDown]) + right * axis([KeyCode::KeyD, KeyCode::ArrowRight], [KeyCode::KeyA, KeyCode::ArrowLeft]);
        let (fire, burn) = (self.input.left_down, self.input.right_down);
        let launch = self.input.is_key_just_pressed(KeyCode::KeyG) || self.input.is_key_just_pressed(KeyCode::KeyF) || self.input.middle_down;
        let weld = key(KeyCode::KeyR);
        let hand = key(KeyCode::KeyE);

        // Sent somewhere from the console, it finds its way.
        let walk = self.crossing.map(|to| self.nav.steer(self.player.position, to));
        let speed = self.player.velocity.length();
        let s = &mut self.suit;
        s.hand = hand;
        // The test of the map walks by itself.
        s.dir = walk.unwrap_or(dir.normalize_or_zero());
        s.sway = (s.sway + dt * 1.4) % TAU;
        s.kick = (s.kick - dt * 9.0).max(0.0);
        s.next_round -= dt;
        s.next_lick -= dt;
        s.next_rocket -= dt;
        s.welding = weld && !fire && !burn && s.gas > 0.0 && self.player.hull < HULL;
        s.flaming = burn && s.fuel > 0.0;
        s.spin = if fire && s.rounds > 0 { (s.spin + dt / SPIN_UP).min(1.0) } else { (s.spin - dt * 1.2).max(0.0) };
        s.barrel = (s.barrel + s.spin * 30.0 * dt) % TAU;
        s.walked += speed * dt;
        let step = s.walked >= PACE;
        if step {
            s.walked -= PACE;
            s.left = !s.left;
        }
        if step {
            let at = self.player.world_pos();
            self.sound.play(Sfx::StepMetal, at);
            self.camera.add_shake(0.035, 0.10);
        }

        let (eye, view) = (self.camera.eye_position(), self.camera.fps_forward());
        if fire && self.suit.spin >= 1.0 {
            let arm = self.forearm(-1.0);
            let muzzle = arm.transform_point3(Vec3::new(0.0, 0.09, MUZZLE + 0.05));
            let mut any = None;
            // A slow frame fires what it should have fired.
            while self.suit.next_round <= 0.0 && self.suit.rounds > 0 {
                self.suit.next_round += EVERY;
                self.suit.rounds -= 1;
                self.suit.kick = 1.0;
                let off = || rand::thread_rng().gen_range(-0.013..0.013f32);
                let dir = (view + self.camera.fps_right() * off() + Vec3::Y * off()).normalize();
                if let Some(hit) = self.fire_bullet(muzzle, eye + view * 0.8, dir, REACH, BULLET * self.player.damage_multiplier(), None) {
                    any = Some(any.unwrap_or(false) || hit.killed);
                }
                self.sound.gunshot(WeaponKind::Gatling, muzzle);
                self.camera.add_shake(0.05, 0.06);
                self.muzzle_light_timer = 0.085;
            }
            if let Some(killed) = any {
                self.effects.trigger_hit_marker(killed, false);
            }
        }
        self.suit.next_round = self.suit.next_round.max(-EVERY);
        if self.suit.flaming && self.suit.next_lick <= 0.0 {
            self.suit.next_lick = LICK;
            self.suit.fuel = (self.suit.fuel - LICK_FUEL).max(0.0);
            let muzzle = self.forearm(1.0).transform_point3(Vec3::new(0.0, 0.05, 1.12));
            self.sound.gunshot(WeaponKind::Flamethrower, muzzle);
            self.muzzle_light_timer = 0.14;
            let to = (eye + view * FLAME - muzzle).normalize_or(view);
            self.flame(muzzle, to, FLAME, LICK_DAMAGE);
        }
        if launch && self.suit.next_rocket <= 0.0 && self.suit.rockets > 0 {
            self.suit.next_rocket = LAUNCH_EVERY;
            self.suit.rockets -= 1;
            let from = self.cockpit_view().transform_point3(Vec3::new(0.62, 0.30, 0.9));
            let reach = self.world.trace(eye, view, 90.0).map_or(90.0, |h| h.0).max(4.0);
            // Out of the wall that the launcher may touch
            let from = if self.world.in_sight(eye, from) { from } else { eye + view * 0.6 };
            let way = (eye + view * reach - from).normalize_or(view);
            self.munitions.launch(Round::Rocket, from, way * Round::Rocket.speed());
            self.sound.play(Sfx::Rocket, from);
            self.camera.add_shake(0.25, 0.15);
        }
        if self.suit.welding {
            self.suit.gas = (self.suit.gas - WELD_GAS * dt).max(0.0);
            self.player.hull = (self.player.hull + WELD * dt).min(HULL);
            if rand::thread_rng().gen_bool((dt as f64 * 14.0).min(1.0)) {
                let at = self.cockpit_view().transform_point3(Vec3::new(0.34, -0.30, 0.75));
                self.effects.spawn_sparks(at, -Vec2::new(view.x, view.z).normalize_or(Vec2::Y), 3);
                self.sound.play(Sfx::Click, at);
            }
        }
    }

    pub(super) fn render_suit(&self, r: &mut Renderer) {
        if let Some((at, yaw, _)) = self.suit.parked {
            let ground = Vec3::new(at.x, 0.0, at.y);
            draw(r, &SuitPose { ground, rot: Quat::from_rotation_y(yaw), crouch: 0.35, hang: false, pilot: false, barrel: self.suit.barrel });
        }
        if !self.suited() && !(self.suit.on && self.player.alive && self.menu.open) || !self.camera.is_fps() {
            return;
        }
        let view = self.cockpit_view();
        let bob = 0.010 * (self.suit.walked / PACE * PI).sin();
        let at = self.camera.eye_position();
        let mut part = |mesh: MeshId, m: Mat4| r.submit(mesh, InstanceRaw::new(m, [1.0; 4]), at, 2.0);
        part(MeshId::SuitCockpit, view * Mat4::from_translation(Vec3::new(0.0, bob, 0.0)));
        let cannon = self.forearm(-1.0);
        part(MeshId::SuitCannon, cannon);
        part(MeshId::SuitBarrels, cannon * Mat4::from_rotation_z(self.suit.barrel));
        part(MeshId::SuitTorch, self.forearm(1.0));
        // Lamps of the shoulders, and the light of the dash
        r.push_point_light(at + self.camera.fps_forward() * 2.5 + Vec3::Y * 0.6, 9.0, [1.0, 0.94, 0.80], 0.9);
        r.push_point_light(at - Vec3::Y * 0.1, 1.6, [0.35, 0.95, 0.75], 0.55);
    }

    pub(super) fn render_suit_hud(&self, r: &mut Renderer) {
        if self.beside_suit() {
            r.submit_hud_rect(0.5 - 0.100, 0.601, 0.200, 0.036, [0.01, 0.04, 0.03, 0.74]);
            draw_text_centered(r, "X: GET INTO THE EXOSUIT", 0.5, 0.610, 0.0075, 0.019, [0.62, 1.0, 0.82, 0.98]);
        }
        if !self.suited() {
            return;
        }
        let s = &self.suit;
        let aspect = (self.screen_w / self.screen_h).max(0.5);
        let (h, w) = (0.0165, 0.0165 * 0.66 / aspect);
        let hull = (self.player.hull / HULL).clamp(0.0, 1.0);
        let blink = (self.elapsed * 6.0).sin() > 0.0;
        let bar = |r: &mut Renderer, x: f32, y: f32, long: f32, part: f32, color: [f32; 4]| {
            r.submit_hud_rect(x - 0.002, y - 0.003, long + 0.004, 0.018, [0.02, 0.05, 0.04, 0.66]);
            // Segments, as on the dash
            let n = 24;
            let lit = (part * n as f32).ceil() as i32;
            for k in 0..lit.min(n) {
                r.submit_hud_rect(x + long * k as f32 / n as f32, y, long / n as f32 * 0.72, 0.012, color);
            }
        };
        let green = [0.36, 0.96, 0.66, 0.92];
        let color = if hull > 0.5 { green } else if hull > 0.25 { [0.98, 0.76, 0.24, 0.94] } else { [1.0, 0.26, 0.16, if blink { 1.0 } else { 0.55 }] };
        let (x, y) = (0.030, 0.800);
        r.submit_hud_rect(x - 0.012, y - 0.036, 0.194, 0.108, [0.01, 0.04, 0.03, 0.72]);
        r.submit_hud_rect(0.788, y - 0.066, 0.106, 0.096, [0.01, 0.04, 0.03, 0.72]);
        r.submit_hud_rect(0.5 - 0.230, 0.950, 0.460, 0.028, [0.01, 0.04, 0.03, 0.66]);
        draw_text(r, "HULL", x, y - 0.026, w, h, color);
        bar(r, x, y, 0.17, hull, color);
        draw_text(r, "WELDING GAS", x, y + 0.026, w * 0.85, h * 0.85, [0.62, 0.86, 1.0, 0.9]);
        bar(r, x, y + 0.046, 0.17, s.gas / GAS, [0.42, 0.74, 1.0, 0.85]);

        let x = 0.800;
        let mut text = StackText::<24>::new();
        let _ = write!(text, "CANNON {:>4}", s.rounds);
        let low = |n: f32| if n <= 0.0 { [1.0, 0.26, 0.16, 0.95] } else if n < 0.2 { [0.98, 0.76, 0.24, 0.95] } else { green };
        draw_text(r, text.as_str(), x, y - 0.056, w * 1.2, h * 1.2, low(s.rounds as f32 / ROUNDS as f32));
        let mut text = StackText::<24>::new();
        let _ = write!(text, "FLAME {:>5.0}", s.fuel);
        draw_text(r, text.as_str(), x, y - 0.026, w * 1.2, h * 1.2, low(s.fuel / FUEL));
        let mut text = StackText::<24>::new();
        let _ = write!(text, "ROCKETS {:>3}", s.rockets);
        draw_text(r, text.as_str(), x, y + 0.004, w * 1.2, h * 1.2, low(s.rockets as f32 / ROCKETS as f32));

        // Sight: a ring of four marks that opens while it fires
        let open = 0.018 + 0.012 * s.spin;
        let c = [0.62, 1.0, 0.82, 0.90];
        for k in [-1.0f32, 1.0] {
            r.submit_hud_rect(0.5 + (k * open - 0.004) / aspect * 1.0, 0.5 - 0.001, 0.008 / aspect, 0.002, c);
            r.submit_hud_rect(0.5 - 0.001 / aspect, 0.5 + k * open - 0.004, 0.002 / aspect, 0.008, c);
        }
        r.submit_hud_rect(0.5 - 0.0015 / aspect, 0.4985, 0.003 / aspect, 0.003, c);

        if s.welding {
            draw_text_centered(r, "WELDING THE HULL", 0.5, 0.700, w * 1.1, h * 1.1, [0.62, 0.86, 1.0, 0.95]);
        } else if hull < 0.35 && blink {
            draw_text_centered(r, if s.gas > 0.0 { "HULL FAILING - HOLD R TO WELD" } else { "HULL FAILING" }, 0.5, 0.700, w * 1.2, h * 1.2, [1.0, 0.36, 0.22, 0.95]);
        }
        draw_text_centered(r, "LMB: CANNON   RMB: FLAME   G: ROCKET   R: WELD   E: USE   X: GET OUT   B: SHOP", 0.5, 0.958, 0.0056, 0.0140, [0.60, 0.80, 0.72, 0.75]);
    }
}
