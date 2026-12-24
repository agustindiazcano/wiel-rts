//! Weather and clouds of the maps made in the editor. Nothing is kept per drop: the place of each one
//! follows from its number and the time, wrapped in a box around the camera.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::{InstanceRaw, Sprite, TimeOfDay};

use crate::game::custom::{Clouds, Plan, Season, Set, Sky, Weather};
use crate::game::ids::MeshId;
use crate::game::models::terrain_height;

/// Box around the camera where it rains.
const BOX: Vec3 = Vec3::new(36.0, 22.0, 36.0);
/// Side of the square of clouds that follows the camera, and their height.
const CLOUDS: f32 = 1100.0;
const CEILING: f32 = 105.0;

/// Three numbers from 0 to 1 that belong to `k`.
fn dice(k: u32) -> Vec3 {
    let mut h = k.wrapping_mul(0x9E37_79B1) ^ 0x5BD1_E995;
    let mut roll = || {
        h ^= h >> 15;
        h = h.wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
        (h >> 8) as f32 / (1u32 << 24) as f32
    };
    Vec3::new(roll(), roll(), roll())
}

/// `p` moved by whole boxes of side `size` until it is around `center`.
fn wrap(p: Vec3, center: Vec3, size: Vec3) -> Vec3 {
    let d = p - center + size * 0.5;
    center + (d - (d / size).floor() * size) - size * 0.5
}

#[derive(Default)]
pub struct WeatherShow {
    /// Meters that the wind has blown so far.
    drift: Vec3,
    fall: f32,
    time: f32,
}

impl WeatherShow {
    pub fn update(&mut self, dt: f32, plan: &Plan) {
        self.time += dt;
        // Wrapped far away, before the numbers lose precision
        self.drift = (self.drift + plan.wind() * dt) % (CLOUDS * 36.0);
        self.fall = (self.fall + dt * speed(plan.weather())) % (BOX.y * 4096.0);
    }

    /// `ahead` is where the camera looks.
    pub fn render(&self, renderer: &mut Renderer, plan: &Plan, time: TimeOfDay, eye: Vec3, ahead: Vec3) {
        self.clouds(renderer, plan, time, eye);
        let (weather, force, wind) = (plan.weather(), plan.force(), plan.wind());
        let most = renderer.by_mode([420.0, 900.0]);
        let center = eye + ahead * BOX.x * 0.36;
        let light = [1.0, 0.62, 0.26][time as usize];
        let shade = |c: [f32; 3], k: f32| [c[0] * light * k, c[1] * light * k, c[2] * light * k, 1.0];
        let falling = Vec3::new(wind.x, -speed(weather), wind.z);
        // The wind carries light things all the way; rain only a part of it.
        let carried = Vec3::new(self.drift.x, -self.fall, self.drift.z);
        let mut drop = |k: u32, sway: f32, size: Vec3, rot: Quat, color: [f32; 4]| {
            let d = dice(k);
            let mut p = d * BOX + carried * Vec3::new(1.0, 0.85 + 0.3 * d.y, 1.0);
            p.x += (self.time * (0.7 + d.x) + d.z * 40.0).sin() * sway;
            p.z += (self.time * (0.6 + d.z) + d.x * 40.0).cos() * sway;
            let p = wrap(p, center, BOX);
            if p.distance_squared(eye) > 1.2 && p.y > 0.0 {
                renderer.submit(MeshId::Particle, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, rot, p), color), p, size.max_element());
            }
        };
        match weather {
            Weather::Dry => {}
            Weather::Rain => {
                let rot = Quat::from_rotation_arc(Vec3::Y, falling.normalize());
                for k in 0..(most * force) as u32 {
                    drop(k, 0.0, Vec3::new(0.018, 0.60 + 0.40 * force, 0.018), rot, shade([0.66, 0.74, 0.84], 1.25));
                }
            }
            Weather::Snow => {
                for k in 0..(most * force) as u32 {
                    let size = 0.035 + 0.035 * dice(k ^ 77).x;
                    drop(k, 0.45, Vec3::splat(size), Quat::IDENTITY, shade([0.95, 0.97, 1.0], 1.3));
                }
            }
            Weather::Ash => {
                for k in 0..(most * force * 0.6) as u32 {
                    let glows = k % 9 == 0;
                    let color = if glows { [1.0, 0.36, 0.08, 2.4] } else { shade([0.26, 0.25, 0.25], 1.0) };
                    drop(k, 0.6, Vec3::splat(0.05), Quat::from_rotation_y(k as f32), color);
                }
            }
            Weather::Leaves => {
                for k in 0..(most * force * 0.28) as u32 {
                    let d = dice(k ^ 991);
                    let color = match plan.season() {
                        Season::Spring => [0.95, 0.66, 0.74],
                        Season::Summer => [0.30, 0.42, 0.14],
                        _ => [0.72, 0.22 + 0.30 * d.x, 0.06],
                    };
                    let spin = self.time * (1.0 + 2.5 * d.y);
                    drop(k, 0.9, Vec3::new(0.13, 0.012, 0.09), Quat::from_euler(glam::EulerRot::XYZ, spin, d.z * 6.0, spin * 0.7), shade(color, 1.0));
                }
            }
            Weather::Sand => {
                let rot = Quat::from_rotation_arc(Vec3::Z, wind.normalize_or(Vec3::X));
                for k in 0..(most * force * 0.6) as u32 {
                    drop(k, 0.3, Vec3::new(0.018, 0.018, 0.30 + 0.5 * force), rot, shade([0.78, 0.56, 0.32], 1.0));
                }
                self.dust(renderer, center, force, shade([0.70, 0.49, 0.28], 1.0));
            }
        }
    }

    /// Curtains of sand that roll over the ground.
    fn dust(&self, renderer: &mut Renderer, center: Vec3, force: f32, color: [f32; 4]) {
        const SIDE: Vec3 = Vec3::new(96.0, 1.0, 96.0);
        let color = [0, 1, 2].map(|k| (color[k].min(1.0).powf(1.0 / 2.2) * 255.0) as u8);
        for k in 0..(renderer.by_mode([46.0, 90.0]) * force) as u32 {
            let d = dice(k ^ 4242);
            let mut p = wrap(Vec3::new(d.x * SIDE.x, 0.0, d.z * SIDE.z) + self.drift * (0.8 + 0.4 * d.y), Vec3::new(center.x, 0.0, center.z), SIDE);
            let edge = (Vec2::new(p.x - center.x, p.z - center.z).length() / (SIDE.x * 0.5)).min(1.0);
            let size = 5.0 + 7.0 * d.y;
            p.y = terrain_height(p.x, p.z).max(0.0) + size * 0.22 + 3.0 * d.z;
            let near = ((p.distance(renderer.camera_pos()) - 5.0) / 9.0).clamp(0.0, 1.0);
            renderer.submit_sprite(Sprite { pos: p.to_array(), size, color: [color[0], color[1], color[2], ((1.0 - edge * edge) * near * (34.0 + 40.0 * force)) as u8], turn: d.x * 6.0 + self.time * 0.15, heat: 0.0, erosion: 0.25 });
        }
    }

    fn clouds(&self, renderer: &mut Renderer, plan: &Plan, time: TimeOfDay, eye: Vec3) {
        if plan.sky() == Sky::Space {
            return;
        }
        let many = match Clouds::ALL[plan.get(Set::Clouds)] {
            Clouds::None => 0,
            Clouds::Few => 14,
            Clouds::Many => 40,
            Clouds::Covered => 84,
        };
        let dark = if plan.sky() == Sky::Storm || plan.weather() == Weather::Rain { 0.32 } else { 1.0 };
        let color = [[1.0, 1.0, 1.04], [1.0, 0.66, 0.52], [0.075, 0.085, 0.12]][time as usize].map(|c: f32| c * dark);
        let side = Vec3::new(CLOUDS, 1.0, CLOUDS);
        let middle = Vec3::new(eye.x, 0.0, eye.z);
        for k in 0..many {
            let d = dice(k ^ 31337);
            let at = wrap(Vec3::new(d.x * CLOUDS, 0.0, d.z * CLOUDS) + self.drift, middle, side);
            // They grow out of nothing at the border instead of jumping in.
            let edge = (at - middle).abs().max_element() / (CLOUDS * 0.5);
            let grown = ((1.0 - edge) * 6.0).clamp(0.0, 1.0);
            if grown <= 0.0 {
                continue;
            }
            let base = 8.0 + 12.0 * d.y;
            for puff in 0..3 {
                let e = dice(k * 7 + puff + 555);
                let p = at + Vec3::new((e.x - 0.5) * base * 4.2, CEILING + d.y * 26.0 + (e.y - 0.5) * base * 0.4, (e.z - 0.5) * base * 2.6);
                let s = base * (0.6 + 0.5 * e.y) * grown;
                let m = Mat4::from_scale_rotation_translation(Vec3::new(s * 1.7, s * 0.52, s * 1.2), Quat::from_rotation_y(e.z * 6.3), p);
                renderer.submit(MeshId::StormCloud, InstanceRaw::new(m, [color[0], color[1], color[2], 1.0]), p, s * 3.4);
            }
        }
    }
}

/// How fast it falls, in m/s.
fn speed(w: Weather) -> f32 {
    match w {
        Weather::Rain => 17.0,
        Weather::Snow => 1.7,
        Weather::Ash => 0.7,
        Weather::Leaves => 1.1,
        Weather::Sand => 0.35,
        Weather::Dry => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_falls_stays_around_the_camera() {
        for k in 0..500 {
            let center = Vec3::new(311.0, 7.0, -250.0);
            let p = wrap(dice(k) * BOX + Vec3::new(k as f32 * 13.7, -900.0, 4.0), center, BOX);
            assert!((p - center).abs().cmple(BOX * 0.5 + 1e-2).all(), "{p}");
            assert!(dice(k).cmpge(Vec3::ZERO).all() && dice(k).cmplt(Vec3::ONE).all());
        }
    }
}
