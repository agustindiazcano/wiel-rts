//! Scenes of THE VAULT: the drop out of the storm, the fall, and what is seen from the dropship as it
//! leaves. The ones in the air happen high over the map.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;
use wiel_engine::font::{draw_text, draw_text_centered};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use winit::keyboard::KeyCode;

use super::{Scene, Stage, FALL, SPLASH};
use crate::game::cinematic::draw_dropship;
use crate::game::exosuit::{self, standing, SuitPose};
use crate::game::ids::MeshId;
use crate::game::models::dropship::{BENCH_X, BENCH_Y, BENCH_Z, FLOOR, PILOT};
use crate::game::soldier::{self, Outfit, SoldierPose};
use crate::game::sound::bank::Sfx;
use crate::game::track::smooth;
use crate::game::world::vault::{BREAK, RAMP, SHIP, START};
use crate::game::Game;

/// Where each shot of the drop starts, and the moment when the suit touches the ground.
const COCKPIT: f32 = 6.5;
const SLUNG: f32 = 12.0;
const RELEASE: f32 = 17.0;
const CAVE: f32 = 20.0;
const TOUCH: f32 = 21.6;
const DROP_END: f32 = 24.0;
/// The same of the way out.
const CABIN: f32 = 6.0;
const FLASH: f32 = 13.5;
const BLAST: f32 = 14.8;
const ORBIT: f32 = 22.0;
const LEAVE_END: f32 = 36.0;
/// Sky of the storm belt, and the place in orbit.
const SKY: Vec3 = Vec3::new(0.0, 420.0, 0.0);
const SPACE: Vec3 = Vec3::new(0.0, 1200.0, 0.0);
/// Where the refinery was, seen from the sky.
const GROUND_ZERO: Vec3 = Vec3::new(30.0, 330.0, 330.0);

const SAVED: [&str; 5] = ["MARINES WHO CAME BACK WITH VEGA: NONE", "MARINES WHO CAME BACK WITH VEGA: 1", "MARINES WHO CAME BACK WITH VEGA: 2", "MARINES WHO CAME BACK WITH VEGA: 3", "MARINES WHO CAME BACK WITH VEGA: ALL"];

const REPORT: [&str; 7] = [
    "AFTER ACTION REPORT - LV-2 - CLASSIFIED",
    "THE VAULT: DESTROYED WITH THE REFINERY ABOVE IT",
    "HIVE QUEEN: CONFIRMED KILLED BY CPL. VEGA",
    "BREACHER SUIT JUNO: LOST. SURVEY TEAM: LOST",
    "ORIGIN OF THE HALL OF HANDS: UNKNOWN",
    "THE LIGHT THAT THE HANDS HELD WAS NOT FOUND",
    "END OF REPORT",
];

struct Ship {
    pos: Vec3,
    rot: Quat,
    thrust: f32,
    ramp: f32,
}

/// The dropship in the storm, that never flies straight.
fn in_storm(t: f32, yaw: f32) -> Ship {
    let sway = Vec3::new((t * 0.8).sin() * 0.7, (t * 1.1).sin() * 0.5 + (t * 5.3).sin() * 0.06, 0.0);
    Ship { pos: SKY + sway, rot: Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.06 + 0.02 * (t * 1.3).sin()) * Quat::from_rotation_z(0.07 * (t * 0.9).sin()), thrust: 1.0, ramp: 0.0 }
}

fn waiting(t: f32) -> Ship {
    Ship { pos: Vec3::new(SHIP.x, 0.12 + 0.05 * (t * 1.7).sin(), SHIP.y), rot: Quat::from_rotation_y(PI), thrust: 0.55, ramp: 1.0 }
}

fn leaving(t: f32) -> Ship {
    if t < CABIN {
        let up = smooth(2.6, 7.5, t) * 20.0;
        return Ship { pos: Vec3::new(SHIP.x, 0.12 + up, SHIP.y - 0.4 * (t - 3.0).max(0.0).powi(2)), rot: Quat::from_rotation_y(PI) * Quat::from_rotation_x(0.12 * smooth(3.5, 6.0, t)), thrust: 0.6 + 0.4 * smooth(1.6, 3.0, t), ramp: 1.0 - smooth(2.0, 3.4, t) };
    }
    if t < ORBIT {
        let mut s = in_storm(t, PI);
        // The wave of the blast reaches it
        let hit = smooth(BLAST + 0.8, BLAST + 1.1, t) * (1.0 - smooth(BLAST + 1.2, ORBIT - 1.0, t));
        s.rot *= Quat::from_rotation_z(0.30 * hit * (t * 6.0).sin()) * Quat::from_rotation_x(0.18 * hit);
        return s;
    }
    let k = t - ORBIT;
    Ship { pos: SPACE + Vec3::new(-6.0 + 0.5 * k, 0.0, -10.0 + 1.6 * k), rot: Quat::from_rotation_y(0.35) * Quat::from_rotation_z(0.10), thrust: 0.8, ramp: 0.0 }
}

/// Height of the suit over the floor of the cave.
fn drop_height(t: f32) -> f32 {
    let k = ((TOUCH - t) / (TOUCH - CAVE)).clamp(0.0, 1.0);
    // The jets hold it at the end
    13.0 * k * (0.35 + 0.65 * k)
}

fn under(ship: &Ship) -> Vec3 {
    ship.pos + ship.rot * Vec3::new(0.0, -2.35, 0.2)
}

fn seated(ground: Vec3, yaw: f32) -> SoldierPose {
    SoldierPose { seated: true, ..standing(ground, yaw) }
}

impl Game {
    pub(super) fn play_scene(&mut self, scene: Scene) {
        self.vault.scene = Some((scene, 0.0));
        self.vault.line_left = if scene == Scene::Drop { self.vault.line_left } else { 0.0 };
        self.camera.sights = 0.0;
        self.place_vault_camera();
    }

    /// One frame of a scene, instead of the game.
    pub(in crate::game) fn update_vault_scene(&mut self, dt: f32) {
        let Some((scene, was)) = self.vault.scene else { return };
        let skip = self.input.is_key_just_pressed(KeyCode::Space) || self.input.is_key_just_pressed(KeyCode::Enter) || std::mem::take(&mut self.pending_skip);
        if self.vault.stage == Stage::Won {
            // The report stays until somebody has read it.
            if self.input.is_key_just_pressed(KeyCode::KeyR) {
                self.restart_mission();
            } else {
                self.vault.scene = Some((scene, was + dt));
                self.place_vault_camera();
            }
            self.elapsed += dt;
            self.effects.update(dt);
            self.input.end_frame();
            return;
        }
        let end = match scene {
            Scene::Drop => DROP_END,
            Scene::Fall => FALL,
            Scene::Leave => LEAVE_END,
        };
        self.elapsed += dt;
        self.vault.time += dt;
        let t = if skip { end } else { was + dt };
        self.vault.scene = Some((scene, t));
        if !skip {
            self.happen(scene, was, t);
        }
        if t >= end {
            if scene != Scene::Leave {
                self.vault.scene = None;
                self.camera.cinematic = None;
                self.camera.set_fps_eye(self.player.eye_world_pos());
            }
            if scene != Scene::Drop {
                self.advance_vault();
            }
        }
        self.ordnance.update(dt);
        self.effects.update(dt);
        self.camera.update(dt);
        if self.vault.scene.is_some() {
            self.place_vault_camera();
        }
        self.input.end_frame();
    }

    /// What happens between two moments of a scene.
    fn happen(&mut self, scene: Scene, was: f32, t: f32) {
        let mut rng = rand::thread_rng();
        let passed = |at: f32| was < at && t >= at;
        match scene {
            Scene::Drop => {
                if t < RELEASE + 1.0 {
                    let ship = in_storm(t, 0.0);
                    self.trails(&ship);
                }
                if passed(2.2) || passed(9.4) || passed(14.6) {
                    self.sound.play(Sfx::Thunder, SKY);
                    self.camera.add_shake(0.12, 0.4);
                }
                if passed(RELEASE + 0.4) {
                    self.sound.play(Sfx::HitMetal, SKY);
                }
                let feet = Vec3::new(START.x, drop_height(t), START.y);
                if (CAVE..TOUCH).contains(&t) {
                    for s in [-0.7f32, 0.7] {
                        self.effects.spawn_flame_jet(feet + Vec3::new(s, 2.0, 0.6), Vec3::NEG_Y);
                    }
                }
                if passed(TOUCH) {
                    self.sound.play(Sfx::Boom, feet);
                    self.sound.play(Sfx::HitMetal, feet);
                    self.camera.add_shake(0.7, 0.5);
                    for k in 0..14 {
                        let out = Vec2::from_angle(k as f32 / 14.0 * TAU);
                        self.effects.spawn_dash_dust(START + out * 1.2, out);
                        self.ordnance.smoke(feet + Vec3::new(out.x, 0.3, out.y) * 1.4, Vec3::new(out.x, 0.4, out.y) * 3.0, 0.8, 1.8, 0.20);
                    }
                }
            }
            Scene::Fall => {
                let at = Vec3::new(40.0, 0.0, BREAK - 5.0);
                if was == 0.0 {
                    self.sound.play(Sfx::Thunder, at);
                    self.sound.play(Sfx::Boom, at);
                    self.camera.add_shake(0.8, 0.9);
                }
                if t < 0.8 {
                    let p = at + Vec3::new(rng.gen_range(-4.0..4.0), 0.4, rng.gen_range(-5.0..5.0));
                    self.ordnance.smoke(p, Vec3::Y * 2.0, 0.9, 1.2, 0.18);
                    self.effects.spawn_dirt(p);
                }
                if passed(SPLASH) {
                    self.sound.play(Sfx::Underwater, self.player.world_pos());
                    self.sound.play(Sfx::Boom, self.player.world_pos());
                    self.camera.add_shake(1.0, 0.6);
                }
            }
            Scene::Leave => {
                let ship = leaving(t);
                if t < ORBIT {
                    self.trails(&ship);
                }
                if t < 3.4 {
                    for _ in 0..2 {
                        let out = Vec2::from_angle(rng.gen_range(0.0..TAU));
                        self.effects.spawn_dash_dust(SHIP + out * 5.0, out);
                    }
                }
                if passed(BLAST) {
                    self.sound.play(Sfx::Boom, SKY);
                    self.sound.play(Sfx::Thunder, SKY);
                }
                if passed(BLAST + 0.9) {
                    self.camera.add_shake(0.9, 1.4);
                    self.sound.play(Sfx::Boom, SKY);
                }
            }
        }
    }

    fn trails(&mut self, ship: &Ship) {
        for x in [-5.1f32, 5.1] {
            self.effects.spawn_flame_jet(ship.pos + ship.rot * Vec3::new(x, 1.8, 0.0), ship.rot * Vec3::new(0.0, -0.75, -0.65));
        }
    }

    fn place_vault_camera(&mut self) {
        let Some((scene, t)) = self.vault.scene else { return };
        self.camera.far = 1500.0;
        self.camera.cinematic = Some(match scene {
            Scene::Drop => drop_shot(t),
            Scene::Fall => fall_shot(t),
            Scene::Leave => leave_shot(t),
        });
    }

    /// Light of the storm belt while the scene is up there, with its lightning.
    pub(in crate::game) fn vault_storm(&self) -> Option<f32> {
        let (scene, t) = self.vault.scene?;
        let bolt = |at: f32| (1.0 - (t - at) / 0.35).clamp(0.0, 1.0) * (t >= at) as u32 as f32;
        match scene {
            Scene::Drop if t < CAVE => Some(0.8 * (bolt(2.1) + bolt(2.5) + bolt(9.3) + bolt(14.5))),
            Scene::Leave if t < ORBIT => Some(3.0 * smooth(FLASH, BLAST, t) * (1.0 - smooth(BLAST, BLAST + 2.5, t))),
            _ => None,
        }
    }

    /// Radius of the planet while the scene is in orbit.
    pub(in crate::game) fn vault_space(&self) -> Option<f32> {
        matches!(self.vault.scene, Some((Scene::Leave, t)) if t >= ORBIT).then_some(0.42)
    }

    /// The dropship and the power of its engines.
    pub(in crate::game) fn vault_engine(&self) -> Option<(Vec3, f32)> {
        match self.vault.scene {
            Some((Scene::Drop, t)) if t < CAVE => Some((in_storm(t, 0.0).pos, 0.9)),
            Some((Scene::Leave, t)) if t < ORBIT => Some((leaving(t).pos, leaving(t).thrust)),
            None if self.vault.on && self.vault.stage == Stage::Escape => Some((waiting(0.0).pos + Vec3::Y * 2.0, 0.55)),
            _ => None,
        }
    }

    pub(super) fn render_waiting_ship(&self, r: &mut Renderer) {
        let ship = waiting(self.elapsed);
        draw_dropship(r, ship.pos, ship.rot, ship.thrust, ship.ramp);
        r.push_point_light(Vec3::new(RAMP.x, 3.4, RAMP.y + 1.0), 13.0, [1.0, 0.86, 0.62], 2.6);
        // Somebody at the top of the ramp, calling
        let p = ship.pos + ship.rot * Vec3::new(0.95, FLOOR, -4.2);
        soldier::submit_soldier(r, &SoldierPose { unarmed: Some(0.55 + 0.35 * (self.elapsed * 5.0).sin()), ..standing(p, 0.0) });
    }

    pub(super) fn render_vault_scene(&self, r: &mut Renderer) {
        let Some((scene, t)) = self.vault.scene else { return };
        match scene {
            Scene::Drop => {
                if t < CAVE {
                    let ship = in_storm(t, 0.0);
                    clouds(r, t * 34.0, 0.0);
                    draw_dropship(r, ship.pos, ship.rot, ship.thrust, 0.0);
                    crew(r, &ship, false);
                    let fallen = (t - RELEASE - 0.4).max(0.0);
                    let at = under(&ship) - Vec3::Y * (4.9 * fallen * fallen) + ship.rot * Vec3::NEG_Y * 1.0;
                    exosuit::draw(r, &SuitPose { ground: at, rot: ship.rot * Quat::from_rotation_x(0.12 * fallen), crouch: 0.0, hang: true, pilot: true, barrel: t });
                    r.push_point_light(at + ship.rot * Vec3::new(0.0, 2.2, 1.6), 5.0, [1.0, 0.92, 0.74], 1.6);
                    // Clamps of the belly
                    if fallen <= 0.0 {
                        for s in [-1.0f32, 1.0] {
                            let p = ship.pos + ship.rot * Vec3::new(s * 0.72, 0.62, -0.2);
                            r.submit(MeshId::Box, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.16, 1.9, 0.2), ship.rot, p), [0.12, 0.12, 0.13, 1.0]), p, 1.2);
                        }
                    }
                } else {
                    let land = smooth(TOUCH, TOUCH + 0.18, t) * (1.0 - 0.9 * smooth(TOUCH + 0.5, TOUCH + 1.5, t));
                    let at = Vec3::new(START.x, drop_height(t), START.y);
                    exosuit::draw(r, &SuitPose { ground: at, rot: Quat::from_rotation_y(PI), crouch: land, hang: t < TOUCH, pilot: true, barrel: 0.0 });
                    r.push_point_light(at + Vec3::new(0.0, 2.4, -1.8), 9.0, [1.0, 0.92, 0.74], 2.2);
                    // Daylight of the shaft that it came through
                    r.push_point_light(Vec3::new(START.x + 2.0, 11.0, START.y - 5.0), 26.0, [0.62, 1.0, 0.76], 4.2);
                }
            }
            Scene::Fall => {
                // The slab and rings of rock that go by
                let fall = 4.9 * t * t;
                let p = Vec3::new(40.0, -fall * 1.05 - 0.4, BREAK);
                r.submit(MeshId::VaultSlab, InstanceRaw::new(Mat4::from_translation(p) * Mat4::from_rotation_x(0.22 * t) * Mat4::from_rotation_z(0.12 * t), [1.0; 4]), p, 14.0);
                r.push_point_light(fall_shot(t).0 + Vec3::new(0.0, -2.0, -2.0), 12.0, [0.55, 0.95, 0.80], 2.4);
            }
            Scene::Leave => {
                let ship = leaving(t);
                if t < CABIN {
                    // Up the ramp in the last second
                    let k = smooth(0.0, 1.7, t);
                    let feet = Vec3::new(RAMP.x, FLOOR * smooth(0.45, 1.0, k), RAMP.y + 1.6 - 5.6 * k);
                    if t < 2.0 {
                        soldier::submit_soldier(r, &SoldierPose { stride: 0.95, phase: t * 9.0, lean: 0.14, unarmed: None, weapon: crate::game::weapons::WeaponKind::SmartGun, ..standing(feet, PI) });
                    }
                    r.push_point_light(Vec3::new(RAMP.x, 3.4, RAMP.y + 1.0), 13.0, [1.0, 0.86, 0.62], 2.6 * ship.ramp);
                } else if t < ORBIT {
                    clouds(r, -(t * 34.0), smooth(CABIN, CABIN + 0.1, t));
                    blast(r, t);
                }
                draw_dropship(r, ship.pos, ship.rot, ship.thrust, ship.ramp);
                crew(r, &ship, t < ORBIT);
            }
        }
    }

    /// Bars, captions and fades of a scene. False without one.
    pub(in crate::game) fn render_vault_titles(&self, r: &mut Renderer) -> bool {
        let Some((scene, t)) = self.vault.scene else { return false };
        let bars = |r: &mut Renderer, line: &str, k: f32| {
            let h = 0.11 * k;
            r.submit_hud_rect(0.0, 0.0, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            r.submit_hud_rect(0.0, 1.0 - h, 1.0, h, [0.0, 0.0, 0.0, 1.0]);
            draw_text_centered(r, line, 0.5, 1.0 - h + 0.036, 0.0076, 0.0200, [0.72, 0.95, 0.82, k]);
            draw_text_centered(r, "SPACE / ENTER: SKIP", 0.5, 0.035, 0.0068, 0.017, [0.70, 0.72, 0.66, 0.8 * k]);
        };
        let black = |r: &mut Renderer, a: f32| r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, a.clamp(0.0, 1.0)]);
        // Around a cut, a moment of black
        let cut = |at: f32| 1.0 - (t - at).abs() / 0.35;
        match scene {
            Scene::Drop => {
                black(r, (1.0 - t / 1.6).max(cut(CAVE)));
                let line = match t {
                    t if t < COCKPIT => "",
                    t if t < SLUNG => if t < COCKPIT + 2.7 { "LT. MORROW: THE SURVEY SHAFT IS RIGHT BELOW US. EIGHTY KNOTS OF WIND" } else { "LT. MORROW: FIND THE QUEEN. THE COMPANY WILL NOT WAIT FOR LONG" },
                    t if t < RELEASE => if t < SLUNG + 2.2 { "CPL. VEGA: JUNO IS GREEN. HULL - FUEL - EIGHT HUNDRED ROUNDS" } else { "CPL. VEGA: DROP ME LIEUTENANT" },
                    t if t < CAVE => "LT. MORROW: BREACHER AWAY",
                    _ => "",
                };
                bars(r, line, (t / 0.8).min((DROP_END - t) / 0.6).clamp(0.0, 1.0));
                if t < COCKPIT {
                    let a = ((t - 1.0) / 0.8).min((COCKPIT - 0.3 - t) / 0.7).clamp(0.0, 1.0);
                    draw_text_centered(r, "THE VAULT", 0.5, 0.300, 0.024, 0.060, [0.86, 0.95, 0.92, a]);
                    draw_text_centered(r, "LV-2 STORM BELT - 51 HOURS AFTER HOLLOW STATION", 0.5, 0.378, 0.0080, 0.020, [0.55, 0.88, 0.70, a]);
                }
            }
            Scene::Fall => {
                // Under the water, and then nothing
                let wet = smooth(SPLASH - 0.05, SPLASH + 0.05, t);
                r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.10, 0.34, 0.38, 0.86 * wet]);
                black(r, smooth(SPLASH + 0.5, SPLASH + 1.7, t));
                if self.vault.sank && t > SPLASH + 1.6 && (t * 3.0).fract() < 0.6 {
                    draw_text_centered(r, "JUNO: HULL BREACH - EJECT - EJECT", 0.5, 0.480, 0.0085, 0.022, [1.0, 0.30, 0.18, 0.95]);
                }
            }
            Scene::Leave => {
                let white = smooth(FLASH, BLAST, t) * (1.0 - smooth(BLAST + 0.1, BLAST + 1.6, t));
                r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [1.0, 0.97, 0.88, 0.94 * white]);
                black(r, cut(ORBIT));
                let line = match t {
                    t if t < CABIN => "LT. MORROW: RAMP IS COMING UP. HOLD ON TO SOMETHING",
                    t if t < 9.8 => "MARINE: WE HAD ALREADY SPLIT YOUR GOLD CORPORAL",
                    t if t < FLASH => "CPL. VEGA: THEN SPLIT IT AGAIN. SOMETHING WAS HELD IN THOSE HANDS",
                    t if t < ORBIT => "LT. MORROW: DO NOT LOOK BACK",
                    _ => "",
                };
                if self.vault.stage != Stage::Won {
                    bars(r, line, (t / 0.6).min((LEAVE_END - t) / 0.6).clamp(0.0, 1.0));
                }
                if t > ORBIT + 0.6 {
                    self.type_report(r, t - ORBIT - 0.6);
                }
                if self.vault.stage == Stage::Won {
                    draw_text_centered(r, "MISSION COMPLETE", 0.5, 0.110, 0.019, 0.048, [0.62, 1.0, 0.74, 1.0]);
                    draw_text_centered(r, "R: PLAY IT AGAIN   ESC: MENU", 0.5, 0.930, 0.0075, 0.019, [0.80, 0.84, 0.82, 0.9]);
                }
            }
        }
        true
    }

    /// The report, letter by letter.
    fn type_report(&self, r: &mut Renderer, t: f32) {
        let mut left = (t * 30.0) as usize;
        r.submit_hud_rect(0.050, 0.535, 0.460, 0.362, [0.01, 0.03, 0.03, 0.78 * (t * 2.0).min(1.0)]);
        let (last, rest) = REPORT.split_last().expect("a report");
        let lines = rest.iter().chain([&SAVED[self.vault.saved.min(4)], last]);
        for (k, line) in lines.enumerate() {
            let shown = left.min(line.len());
            let color = if k == 0 { [0.95, 0.82, 0.48, 0.96] } else { [0.62, 0.95, 0.76, 0.94] };
            draw_text(r, &line[..shown], 0.070, 0.560 + 0.042 * k as f32, 0.0072, 0.0190, color);
            if shown < line.len() {
                break;
            }
            left -= shown;
        }
    }

    pub(in crate::game) fn in_vault_scene(&self) -> bool {
        self.vault.active()
    }
}

fn drop_shot(t: f32) -> (Vec3, Vec3) {
    let ship = in_storm(t, 0.0);
    let on = |p: Vec3| ship.pos + ship.rot * p;
    if t < COCKPIT {
        let k = smooth(0.0, COCKPIT, t);
        return (SKY + Vec3::new(17.0 - 6.0 * k, 0.5 - 2.5 * k, 21.0 - 7.0 * k), ship.pos + Vec3::new(0.0, 0.6, 0.0));
    }
    if t < SLUNG {
        let k = (t - COCKPIT) / (SLUNG - COCKPIT);
        return (on(Vec3::new(-0.55 + 0.12 * k, FLOOR + 1.35, 4.05)), on(PILOT + Vec3::new(-0.05, 0.62, 0.0)));
    }
    if t < RELEASE {
        let k = smooth(SLUNG, RELEASE, t);
        let c = under(&ship);
        return (c + Vec3::new(1.9 - 1.2 * k, 1.6 - 0.2 * k, 4.6 - 1.2 * k), c + Vec3::new(0.0, 0.9, 0.2));
    }
    if t < CAVE {
        let fallen = (t - RELEASE - 0.4).max(0.0);
        return (on(Vec3::new(3.6, -0.4, 5.2)), under(&ship) - Vec3::Y * (3.6 * fallen * fallen));
    }
    let k = smooth(CAVE, DROP_END, t);
    let feet = Vec3::new(START.x, drop_height(t), START.y);
    (Vec3::new(5.6 - 1.4 * k, 1.1 + 0.8 * k, 65.8 + 0.6 * k), feet + Vec3::Y * 1.9)
}

/// What the pilot sees as the floor goes.
fn fall_shot(t: f32) -> (Vec3, Vec3) {
    let fall = 4.9 * t.min(SPLASH + 0.2).powi(2);
    let eye = Vec3::new(40.0 + 0.3 * (t * 5.0).sin(), 2.5 - fall, BREAK - 2.4);
    let turn = smooth(0.1, 1.2, t);
    (eye, eye + Vec3::new(0.5 * (t * 2.0).sin(), 0.1 - 1.6 * turn, -1.6 + 0.9 * turn))
}

fn leave_shot(t: f32) -> (Vec3, Vec3) {
    let ship = leaving(t);
    let on = |p: Vec3| ship.pos + ship.rot * p;
    if t < CABIN {
        let k = smooth(0.0, CABIN, t);
        return (Vec3::new(-50.5 + 1.5 * k, 1.7 + 0.8 * k, -87.0), ship.pos + Vec3::new(0.0, 2.0, 3.0 * (1.0 - k)));
    }
    if t < FLASH - 1.2 {
        let k = smooth(CABIN, FLASH - 1.2, t);
        return (on(Vec3::new(0.10, FLOOR + 1.50, 1.1 - 0.5 * k)), on(Vec3::new(0.25, FLOOR + 0.85, -3.4)));
    }
    if t < ORBIT {
        let k = smooth(FLASH - 1.2, ORBIT, t);
        return (ship.pos + Vec3::new(-9.0 + 3.0 * k, 5.5, -24.0), ship.pos + Vec3::new(6.0, -5.0 + 3.0 * k, 40.0));
    }
    let k = t - ORBIT;
    (SPACE + Vec3::new(17.0, 5.5 + 0.05 * k, -20.0), SPACE + Vec3::new(0.0, -2.5, 16.0))
}

/// Pilot, and in the way out also the squad and whoever came back.
fn crew(r: &mut Renderer, ship: &Ship, full: bool) {
    let ahead = ship.rot * Vec3::Z;
    let yaw = ahead.x.atan2(ahead.z);
    soldier::submit_soldier(r, &SoldierPose { outfit: Outfit::MarineF, ..seated(ship.pos + ship.rot * PILOT, yaw) });
    if !full {
        return;
    }
    for (k, z) in BENCH_Z.into_iter().enumerate().skip(1) {
        for s in [-1.0f32, 1.0] {
            if k == 1 && s < 0.0 {
                continue;
            }
            // Facing each other, and one of them a hand up
            let greets = if k == 2 && s > 0.0 { 0.55 } else { 0.0 };
            soldier::submit_soldier(r, &SoldierPose { unarmed: Some(greets), ..seated(ship.pos + ship.rot * Vec3::new(s * BENCH_X, BENCH_Y, z), yaw - s * PI * 0.5) });
        }
    }
}

/// Rags of the storm that go by at `run` meters. `gap`: how much they leave the middle free.
fn clouds(r: &mut Renderer, run: f32, gap: f32) {
    for k in 0..46 {
        let h = |n: f32| ((k as f32 + 1.0) * n).sin() * 43758.547 % 1.0;
        let (a, b, c) = (h(12.9898).abs(), h(78.233).abs(), h(37.719).abs());
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let near = k % 5 == 0;
        let x = side * (if near { 26.0 } else { 45.0 } + 75.0 * gap + 150.0 * a * a);
        let z = (c * 640.0 - run * if near { 1.6 } else { 1.0 }).rem_euclid(640.0) - 280.0;
        let p = SKY + Vec3::new(x, -46.0 + 70.0 * b - 34.0 * gap, z);
        let s = 11.0 + 26.0 * b;
        let g = 0.5 + 0.5 * c;
        let m = Mat4::from_scale_rotation_translation(Vec3::new(s * 1.7, s * 0.55, s * 1.3), Quat::from_rotation_y(a * TAU), p);
        r.submit(MeshId::StormCloud, InstanceRaw::new(m, [0.10 * g, 0.20 * g, 0.14 * g, 1.0]), p, s * 2.2);
    }
}

/// The reactor of the refinery: a ball of fire, its stalk and the ring that opens around them.
fn blast(r: &mut Renderer, t: f32) {
    let k = t - BLAST;
    if k < 0.0 {
        return;
    }
    let grow = 1.0 - (-k * 0.55).exp();
    let heat = (-k * 0.16).exp();
    let ball = |r: &mut Renderer, p: Vec3, s: Vec3, c: [f32; 4]| r.submit(MeshId::StormCloud, InstanceRaw::new(Mat4::from_scale_rotation_translation(s, Quat::from_rotation_y(p.x), p), c), p, s.max_element() * 2.2);
    let top = GROUND_ZERO + Vec3::Y * (20.0 + 120.0 * grow);
    for j in 0..9 {
        let a = j as f32 * 2.399 + k * 0.05;
        let out = 42.0 * grow * if j == 0 { 0.0 } else { 1.0 };
        let p = top + Vec3::new(a.cos() * out, 9.0 * (a * 2.0).sin(), a.sin() * out);
        ball(r, p, Vec3::new(38.0, 25.0, 38.0) * (0.25 + 0.75 * grow), [2.2 * heat, 0.80 * heat, 0.22 * heat, 1.0 + 1.6 * heat]);
    }
    for j in 0..7 {
        let y = j as f32 / 7.0;
        let wide = 15.0 + 16.0 * (1.0 - y).powi(3);
        ball(r, GROUND_ZERO.lerp(top, y), Vec3::new(wide, 22.0, wide) * (0.3 + 0.7 * grow), [1.5 * heat, 0.50 * heat, 0.15 * heat, 1.0 + 1.0 * heat]);
    }
    for j in 0..20 {
        let a = j as f32 / 20.0 * TAU;
        let p = GROUND_ZERO + Vec3::new(a.cos(), 0.0, a.sin()) * (30.0 + 46.0 * k);
        ball(r, p, Vec3::new(24.0, 8.0 + 3.0 * k, 24.0), [0.75 * heat, 0.42 * heat, 0.20 * heat, 1.0]);
    }
}
