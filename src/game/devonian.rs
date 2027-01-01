//! Free swimming, reef wildlife and exploration in DEVONIAN REEF.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use wiel_engine::{
    camera::TacticalCamera, font::StackText, input::InputState, mesh::builder::hash2,
    renderer::Renderer, types::InstanceRaw,
};
use winit::keyboard::KeyCode;

use super::{
    ids::MeshId,
    models::devonian::height,
    ui,
    world::devonian::{ARENA, SITES, START},
};

const CEILING: f32 = -1.28;
const VISIT_RADIUS: f32 = 7.5;
const SCHOOL_CENTERS: [Vec2; 6] = [
    Vec2::new(-8.0, -6.0),
    Vec2::new(10.0, -2.0),
    Vec2::new(-22.0, 17.0),
    Vec2::new(19.0, 19.0),
    Vec2::new(1.0, 38.0),
    Vec2::new(-12.0, 50.0),
];

type Pose = (Vec3, Vec3);

pub struct Reef {
    pub position: Vec3,
    velocity: Vec3,
    heading: f32,
    tilt: f32,
    bank: f32,
    yaw: f32,
    pitch: f32,
    phase: f32,
    time: f32,
    snap: f32,
    visited: u8,
    follow_pose: Option<Pose>,
    crinoids: [(Vec3, f32, f32); 112],
}

impl Reef {
    pub fn new() -> Self {
        Self {
            position: START,
            velocity: Vec3::ZERO,
            heading: -0.36,
            tilt: 0.0,
            bank: 0.0,
            yaw: 0.08,
            pitch: 0.22,
            phase: 0.0,
            time: 0.0,
            snap: 0.0,
            visited: 0,
            follow_pose: None,
            crinoids: std::array::from_fn(|i| {
                let site = [SITES[0].0, SITES[1].0, SITES[2].0 + Vec2::new(10.0, -5.0)][if i < 30 {
                    0
                } else if i < 84 {
                    1
                } else {
                    2
                }];
                let a = hash2(i as i32, 3) * TAU;
                let r = hash2(i as i32, 4).sqrt() * 11.0;
                let p = site + Vec2::new(a.cos(), a.sin()) * r;
                (
                    Vec3::new(p.x, height(p.x, p.y) - 0.035, p.y),
                    a,
                    0.32 + hash2(i as i32, 9) * 0.95,
                )
            }),
        }
    }

    pub fn update(&mut self, dt: f32, input: &InputState, camera: &mut TacticalCamera) {
        self.time += dt;
        let mouse = if input.raw_mouse_delta != Vec2::ZERO {
            input.raw_mouse_delta
        } else {
            input.mouse_delta
        };
        self.yaw = (self.yaw - mouse.x * 0.0032).rem_euclid(TAU);
        self.pitch = (self.pitch + mouse.y * 0.0027).clamp(-0.79, 0.69);
        let axis =
            |plus, minus| (input.is_key_down(plus) as i8 - input.is_key_down(minus) as i8) as f32;
        let forward = Vec3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let right = forward.cross(Vec3::Y);
        let direction = (forward * axis(KeyCode::KeyW, KeyCode::KeyS)
            + right * axis(KeyCode::KeyD, KeyCode::KeyA)
            + Vec3::Y * axis(KeyCode::Space, KeyCode::ControlLeft))
        .normalize_or_zero();
        let speed = if input.is_key_down(KeyCode::ShiftLeft) {
            9.2
        } else {
            5.1
        };
        self.velocity = self
            .velocity
            .lerp(direction * speed, 1.0 - (-dt * 3.4).exp());
        self.position += self.velocity * dt;
        self.position.x = self.position.x.clamp(-ARENA, ARENA);
        self.position.z = self.position.z.clamp(-ARENA, ARENA);

        let horizontal = Vec2::new(self.velocity.x, self.velocity.z);
        let mut turn = 0.0;
        if horizontal.length_squared() > 0.08 {
            let desired = horizontal.x.atan2(horizontal.y);
            turn = (desired - self.heading + PI).rem_euclid(TAU) - PI;
            self.heading += turn * (1.0 - (-dt * 5.0).exp());
        }
        let floor = [-1.45, 0.0, 1.2]
            .into_iter()
            .map(|offset| {
                height(
                    self.position.x + self.heading.sin() * offset,
                    self.position.z + self.heading.cos() * offset,
                )
            })
            .fold(f32::NEG_INFINITY, f32::max)
            + 1.31;
        if self.position.y < floor || self.position.y > CEILING {
            self.position.y = self.position.y.clamp(floor, CEILING);
            self.velocity.y = 0.0;
        }
        let smoothing = 1.0 - (-dt * 5.0).exp();
        let tilt = -self
            .velocity
            .y
            .atan2(horizontal.length().max(2.7))
            .clamp(-0.46, 0.46);
        self.tilt += (tilt - self.tilt) * smoothing;
        self.bank += (turn.clamp(-0.34, 0.34) - self.bank) * smoothing;
        self.phase += (2.6 + self.velocity.length() * 0.87) * dt;
        self.snap = if input.left_just_pressed {
            0.37
        } else {
            (self.snap - dt).max(0.0)
        };

        for (i, (xz, _)) in SITES.iter().enumerate() {
            if xz.distance_squared(self.position.xz()) < VISIT_RADIUS.powi(2)
                && self.position.y < height(xz.x, xz.y) + 7.0
            {
                self.visited |= 1 << i;
            }
        }
        if camera.cinematic.is_none() || camera.cinematic == self.follow_pose {
            self.follow(camera);
        }
    }

    pub fn follow(&mut self, camera: &mut TacticalCamera) {
        let (sin, cos) = self.yaw.sin_cos();
        let forward = Vec3::new(sin, 0.0, cos);
        let aim = self.position + forward * 1.95;
        let mut eye = self.position - forward * (6.6 * self.pitch.cos())
            + Vec3::Y * (0.36 + 6.6 * self.pitch.sin());
        eye.y = eye.y.clamp(height(eye.x, eye.z) + 1.0, -0.59);
        // Shorten the camera arm when a ridge interrupts the view.
        for i in 1..12 {
            let t = i as f32 / 12.0;
            let p = self.position.lerp(eye, t);
            if p.y < height(p.x, p.z) + 0.55 {
                eye = self.position.lerp(eye, (t - 0.083).max(0.17));
                break;
            }
        }
        self.follow_pose = Some((eye, aim));
        camera.cinematic = self.follow_pose;
        camera.mode = wiel_engine::camera::CameraMode::Tactical3rd;
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let root = Quat::from_rotation_y(self.heading)
            * Quat::from_rotation_x(self.tilt)
            * Quat::from_rotation_z(self.bank);
        let at = self.position + Vec3::Y * (self.phase * 0.51).sin() * 0.07;
        let fish = |r: &mut Renderer, mesh, offset, rotation, radius| {
            submit(
                r,
                mesh,
                at + root * offset,
                root * rotation,
                1.0,
                radius,
                [1.0; 4],
            );
        };
        fish(
            renderer,
            MeshId::DevonianArmor,
            Vec3::ZERO,
            Quat::IDENTITY,
            1.6,
        );
        let bite = (self.snap / 0.37 * PI).sin() * 0.51 + 0.07;
        fish(
            renderer,
            MeshId::DevonianJaw,
            Vec3::new(0.0, -0.24, 0.28),
            Quat::from_rotation_x(bite),
            1.12,
        );
        let beat = 0.13 + self.velocity.length().min(9.0) * 0.017;
        let spine = Quat::from_rotation_y(self.phase.sin() * beat);
        let trunk = Vec3::new(0.0, -0.025, -0.73);
        fish(renderer, MeshId::DevonianTrunk, trunk, spine, 1.74);
        fish(
            renderer,
            MeshId::DevonianTail,
            trunk + spine * Vec3::new(0.0, 0.0, -1.49),
            spine * Quat::from_rotation_y((self.phase - 0.93).sin() * beat * 1.9),
            1.6,
        );
        for side in [-1.0_f32, 1.0] {
            let fin = Quat::from_rotation_z(side * (0.07 + (self.phase * 0.87).sin() * 0.18));
            fish(
                renderer,
                MeshId::DevonianFin,
                Vec3::new(side * 0.45, -0.24, -0.28),
                fin * Quat::from_rotation_z(if side < 0.0 { PI } else { 0.0 }),
                1.45,
            );
        }
        self.schools(renderer);
        self.benthic_life(renderer);
        self.plankton(renderer);
    }

    fn schools(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for (school, center) in SCHOOL_CENTERS.into_iter().enumerate() {
            if center.distance_squared(eye.xz()) > 70.0_f32.powi(2) {
                continue;
            }
            let n = school as i32;
            let a = self.time * (0.19 + n as f32 * 0.012) + n as f32 * 1.64;
            let course = |angle: f32| center + Vec2::new(angle.cos() * 8.0, angle.sin() * 6.0);
            for i in 0..25 {
                let offset = a - i as f32 * 0.034;
                let spot = course(offset)
                    + Vec2::new(hash2(i, n * 9) - 0.5, hash2(i, n * 11 + 5) - 0.5) * 4.8;
                let start = Vec3::new(
                    spot.x,
                    (height(spot.x, spot.y) + 1.9 + hash2(i, n + 36) * 3.8).min(-1.0),
                    spot.y,
                );
                let away = start - self.position;
                let scatter = (1.0 - away.length() / 5.3).clamp(0.0, 1.0);
                let at = start + away.normalize_or_zero() * scatter * 1.8;
                let travel = (course(offset + 0.025) - course(offset)).normalize_or_zero();
                let angle = travel.x.atan2(travel.y);
                let wave = self.time * (8.1 + hash2(i, n + 55) * 4.0) + i as f32;
                let rotation = Quat::from_rotation_y(angle + wave.sin() * 0.11);
                let size = 0.76 + hash2(i, n + 66) * 0.88;
                let col = if school % 2 == 0 {
                    [0.89, 1.06, 1.11, 1.0]
                } else {
                    [1.16, 0.94, 0.72, 1.0]
                };
                submit(renderer, MeshId::AmoebaFish, at, rotation, size, 0.55, col);
                if at.distance_squared(eye) < 29.0_f32.powi(2) {
                    let hinge = at + rotation * Vec3::new(0.0, 0.0, -0.235 * size);
                    submit(
                        renderer,
                        MeshId::AmoebaFishTail,
                        hinge,
                        rotation * Quat::from_rotation_y((wave - 0.9).sin() * 0.59),
                        size,
                        0.24,
                        col,
                    );
                }
            }
        }
    }

    fn benthic_life(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for (i, (at, a, scale)) in self.crinoids.into_iter().enumerate() {
            if at.distance_squared(eye) < 48.0_f32.powi(2) {
                let current = (self.time * 1.13 + 0.52 * i as f32).sin() * 0.095;
                let q = Quat::from_rotation_z(current) * Quat::from_rotation_y(a);
                submit(
                    renderer,
                    MeshId::DevonianCrinoid,
                    at,
                    q,
                    scale,
                    2.1,
                    [1.0; 4],
                );
            }
        }
        for i in 0..24 {
            let center = SITES[i as usize % 3].0;
            let a = hash2(i, 91) * TAU + self.time * (0.063 + hash2(i, 17) * 0.044);
            let r = 2.1 + hash2(i, 62) * 11.0;
            let p = center + Vec2::new(a.cos(), a.sin()) * r;
            let at = Vec3::new(p.x, height(p.x, p.y) + 0.017, p.y);
            if at.distance_squared(eye) < 37.0_f32.powi(2) {
                let tangent = a - (self.time * 7.0 + i as f32).sin() * 0.076;
                let gradient = Vec3::new(
                    height(p.x - 0.30, p.y) - height(p.x + 0.30, p.y),
                    0.60,
                    height(p.x, p.y - 0.30) - height(p.x, p.y + 0.30),
                )
                .normalize();
                let rotation =
                    Quat::from_rotation_arc(Vec3::Y, gradient) * Quat::from_rotation_y(-tangent);
                let scale = 0.34 + hash2(i, 52) * 0.33;
                submit(
                    renderer,
                    MeshId::DevonianTrilobite,
                    at,
                    rotation,
                    scale,
                    1.2,
                    [1.0; 4],
                );
            }
        }
        for i in 0..15 {
            let center = [SITES[2].0, Vec2::new(2.0, 13.0), Vec2::new(-4.0, -9.0)][i as usize % 3];
            let cycle = self.time * (0.22 + hash2(i, 12) * 0.06) + i as f32 * 2.399;
            let a = cycle + cycle.sin() * 0.098;
            let p = center + Vec2::new(a.sin() * 7.5, a.cos() * 4.8);
            let at = Vec3::new(
                p.x,
                (height(p.x, p.y) + 2.6 + hash2(i, 34) * 5.0 + (cycle * 2.2).sin() * 0.34)
                    .min(-1.4),
                p.y,
            );
            if at.distance_squared(eye) < 53.0_f32.powi(2) {
                // The shell follows the animal as it swims tentacles-first away from the wake.
                let yaw = (7.5 * a.cos()).atan2(-4.8 * a.sin());
                let q =
                    Quat::from_rotation_y(yaw) * Quat::from_rotation_x((cycle * 2.2).cos() * 0.20);
                submit(
                    renderer,
                    MeshId::DevonianAmmonoid,
                    at,
                    q,
                    0.55 + hash2(i, 24) * 0.43,
                    1.45,
                    [1.0; 4],
                );
            }
        }
    }

    fn plankton(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        let cell = (eye.xz() / 3.2).floor().as_ivec2();
        for z in cell.y - 4..=cell.y + 4 {
            for x in cell.x - 4..=cell.x + 4 {
                let p = Vec2::new(x as f32 + hash2(x, z), z as f32 + hash2(z, x + 31)) * 3.2;
                let low = height(p.x, p.y);
                let k = (hash2(x + 17, z + 14) + self.time * 0.028).fract();
                let at = Vec3::new(
                    p.x + (self.time * 0.44 + z as f32).sin() * 0.55,
                    low + (-low - 0.62) * k,
                    p.y,
                );
                let fade = ((eye.distance(at) - 1.7) / 3.0).clamp(0.0, 1.0)
                    * ((16.0 - eye.distance(at)) / 6.0).clamp(0.0, 1.0)
                    * (k * 9.0).min((1.0 - k) * 9.0).min(1.0);
                if fade > 0.01 {
                    submit(
                        renderer,
                        MeshId::Particle,
                        at,
                        Quat::IDENTITY,
                        (0.025 + hash2(x, z + 65) * 0.035) * fade,
                        1.0,
                        [0.31, 0.55, 0.51, 1.0],
                    );
                }
            }
        }
    }

    pub fn hud(&self, renderer: &mut Renderer) {
        let mut line = StackText::<80>::new();
        let w = (0.55 / renderer.hud_aspect()).clamp(0.28, 0.50);
        ui::panel(renderer, [0.021, 0.035, w, 0.133]);
        ui::text(renderer, "DEVONIAN REEF", 0.033, 0.049, 0.026, ui::INK);
        use std::fmt::Write;
        let _ = write!(line, "DUNKLEOSTEUS / {:.1} M DEEP", -self.position.y);
        ui::text_in(
            renderer,
            line.as_str(),
            0.033,
            0.091,
            w - 0.023,
            0.018,
            ui::CYAN,
        );
        line = StackText::new();
        if let Some((_, (at, label))) = SITES
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visited & (1 << i) == 0)
            .min_by(|(_, (a, _)), (_, (b, _))| {
                self.position
                    .xz()
                    .distance_squared(*a)
                    .total_cmp(&self.position.xz().distance_squared(*b))
            })
        {
            let delta = *at - self.position.xz();
            let relative = (delta.x.atan2(delta.y) - self.yaw + PI).rem_euclid(TAU) - PI;
            let side = if relative.abs() < 0.23 {
                "AHEAD"
            } else if relative < 0.0 {
                "RIGHT"
            } else {
                "LEFT"
            };
            let _ = write!(line, "{} / {:.0} M / {}", label, delta.length(), side);
        } else {
            let _ = write!(line, "REEF SURVEY COMPLETE");
        }
        ui::text_in(
            renderer,
            line.as_str(),
            0.033,
            0.124,
            w - 0.023,
            0.017,
            ui::GREEN,
        );
        ui::center(
            renderer,
            "WASD SWIM   SPACE RISE   CTRL DIVE   SHIFT BURST   LMB SNAP",
            0.5,
            0.943,
            0.018,
            ui::INK,
        );
    }

    pub fn console(&mut self, parts: &[&str], camera: &mut TacticalCamera) {
        match parts.get(1).copied() {
            Some("info") | None => println!(
                "[console] devonian at {:.2} {:.2} {:.2}, speed {:.2}, sites {}/{}",
                self.position.x,
                self.position.y,
                self.position.z,
                self.velocity.length(),
                self.visited.count_ones(),
                SITES.len()
            ),
            Some("follow") => self.follow(camera),
            Some("site") => {
                let Some((at, label)) = parts
                    .get(2)
                    .and_then(|v| v.parse::<usize>().ok())
                    .and_then(|i| SITES.get(i))
                else {
                    println!("[console] usage: devonian site 0-2");
                    return;
                };
                self.position = Vec3::new(at.x, (height(at.x, at.y) + 3.1).min(CEILING), at.y);
                self.velocity = Vec3::ZERO;
                self.follow(camera);
                println!("[console] devonian survey site {label}");
            }
            _ => println!("[console] usage: devonian info|follow|site 0-2"),
        }
    }
}

fn submit(
    renderer: &mut Renderer,
    mesh: MeshId,
    at: Vec3,
    rotation: Quat,
    scale: f32,
    radius: f32,
    color: [f32; 4],
) {
    let model = Mat4::from_scale_rotation_translation(Vec3::splat(scale), rotation, at);
    renderer.submit(mesh, InstanceRaw::new(model, color), at, radius * scale);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ids::MapId, Game};

    #[test]
    fn devonian_swimmer_uses_depth_limits_and_pauses_with_the_menu() {
        let mut game = Game::new(1280.0, 720.0);
        game.switch_map(MapId::Devonian);
        assert!(game.wants_cursor_lock());
        assert_eq!(game.devonian.position, START);
        game.input.handle_key(KeyCode::KeyW, true);
        for _ in 0..35 {
            game.update(0.02, 1280.0, 720.0);
        }
        assert!(game.devonian.position.z > START.z + 2.0);
        game.input.handle_key(KeyCode::KeyW, false);
        game.input.handle_key(KeyCode::Space, true);
        for _ in 0..85 {
            game.update(0.02, 1280.0, 720.0);
        }
        assert_eq!(game.devonian.position.y, CEILING);
        game.input.handle_key(KeyCode::Space, false);
        game.input.handle_key(KeyCode::ControlLeft, true);
        for _ in 0..150 {
            game.update(0.02, 1280.0, 720.0);
        }
        let p = game.devonian.position;
        assert!(p.y < START.y && p.y >= height(p.x, p.z) + 1.30);
        game.input.handle_key(KeyCode::Escape, true);
        game.update(0.02, 1280.0, 720.0);
        game.input.handle_key(KeyCode::Escape, false);
        assert!(game.menu.open && !game.wants_cursor_lock());
        game.update(0.02, 1280.0, 720.0);
        assert_eq!(game.devonian.position, p);
        game.restart();
        assert_eq!(game.devonian.position, START);
        game.switch_map(MapId::EarthOutpost);
        assert!(game.camera.cinematic.is_none());
    }

    #[test]
    fn devonian_survey_counts_each_site_once_and_requires_a_dive() {
        let mut reef = Reef::new();
        let mut camera = TacticalCamera::new(16.0 / 9.0);
        let input = InputState::new();
        let (channel, _) = SITES[2];
        reef.position = Vec3::new(channel.x, CEILING, channel.y);
        reef.update(0.02, &input, &mut camera);
        assert_eq!(reef.visited, 0);
        for (p, _) in SITES {
            reef.position = Vec3::new(p.x, height(p.x, p.y) + 2.5, p.y);
            for _ in 0..2 {
                reef.update(0.02, &input, &mut camera);
            }
        }
        assert_eq!(reef.visited.count_ones(), 3);
    }
}
