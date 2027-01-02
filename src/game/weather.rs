//! Weather and clouds of the maps made in the editor. Nothing is kept per drop: the place of each one
//! follows from its number and the time, wrapped in a box around the camera.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::{InstanceRaw, Sprite, TimeOfDay};

use crate::game::custom::dials::{self, Dial};
use crate::game::custom::{Plan, Season, Set, Sky, SpaceStorm};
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

/// Glow around the sun, or the moon.
fn halo(renderer: &mut Renderer, plan: &Plan, hour: f32, eye: Vec3) {
    let k = plan.dial(Dial::Halo) * (1.0 - plan.dial(Dial::Clouds) * 0.7);
    let night = dials::phase(hour) == TimeOfDay::Night;
    if k <= 0.0 || plan.get(if night { Set::Moon } else { Set::Sun }) == 0 {
        return;
    }
    let look = plan.look(hour, 0.0, true, 0.0).lighting;
    let top = look.sun_color.iter().fold(0.05f32, |a, b| a.max(*b));
    let [r, g, b] = look.sun_color.map(|v| (v / top * 255.0) as u8);
    for (size, alpha) in [(26.0, 110.0), (60.0, 46.0), (120.0, 18.0)] {
        renderer.submit_sprite(Sprite { pos: (eye + look.sun_dir * 260.0).to_array(), size, color: [r, g, b, (alpha * k).min(255.0) as u8], turn: 0.0, heat: -(0.4 + 0.6 * k), erosion: 0.0 });
    }
}

/// What falls, and how fast, in m/s.
const FALLS: [(Dial, f32); 5] = [(Dial::Rain, 17.0), (Dial::Snow, 1.7), (Dial::Sand, 0.35), (Dial::Ash, 0.7), (Dial::Leaves, 1.1)];

#[derive(Default)]
pub struct WeatherShow {
    /// Meters that the wind has blown so far.
    drift: Vec3,
    /// Meters that each of `FALLS` has come down.
    fall: [f32; FALLS.len()],
    time: f32,
}

impl WeatherShow {
    pub fn update(&mut self, dt: f32, plan: &Plan) {
        self.time += dt;
        // Wrapped far away, before the numbers lose precision
        self.drift = (self.drift + plan.wind() * dt) % (CLOUDS * 36.0);
        for (fall, (_, speed)) in self.fall.iter_mut().zip(FALLS) {
            *fall = (*fall + dt * speed) % (BOX.y * 4096.0);
        }
    }

    /// `ahead` is where the camera looks.
    pub fn render(&self, renderer: &mut Renderer, plan: &Plan, hour: f32, eye: Vec3, ahead: Vec3, roofed: &dyn Fn(Vec3) -> bool) {
        let time = dials::phase(hour);
        self.clouds(renderer, plan, time, eye);
        halo(renderer, plan, hour, eye);
        let mist = plan.dial(Dial::Mist);
        let fog_range = plan.dial(Dial::FogRange);
        if mist > 0.0 || fog_range <= 20.0 {
            let light = [1.0, 0.62, 0.16][time as usize];
            let dense_force = mist.max(((20.0 - fog_range) / 19.0).clamp(0.0, 1.0));
            self.mist(
                renderer,
                eye + ahead * if fog_range <= 12.0 { 4.0 } else { 20.0 },
                dense_force,
                fog_range,
                plan.dial(Dial::MistSpeed),
                plan.dial(Dial::MistHeight),
                [0.70 * light, 0.75 * light, 0.80 * light, 1.0],
            );
        }
        if plan.sky() == Sky::Space && plan.space_storm() != SpaceStorm::Off {
            self.space_ion_arcs(renderer, plan.space_storm(), eye);
        }
        for (k, (dial, speed)) in FALLS.into_iter().enumerate() {
            let force = plan.dial(dial);
            if force > 0.0 {
                self.falling(renderer, plan, time, eye, ahead, (dial, force, speed, self.fall[k]), roofed);
            }
        }
    }

    /// Snow over a map of the game, but not under its roofs.
    pub fn snowfall(&self, renderer: &mut Renderer, plan: &Plan, time: TimeOfDay, eye: Vec3, ahead: Vec3, roofed: &dyn Fn(Vec3) -> bool) {
        self.falling(renderer, plan, time, eye, ahead, (Dial::Snow, plan.dial(Dial::Snow), FALLS[1].1, self.fall[1]), roofed);
    }

    /// One of the things that fall.
    #[allow(clippy::too_many_arguments)]
    fn falling(&self, renderer: &mut Renderer, plan: &Plan, time: TimeOfDay, eye: Vec3, ahead: Vec3, (what, force, speed, fallen): (Dial, f32, f32, f32), roofed: &dyn Fn(Vec3) -> bool) {
        let wind = plan.wind();
        let most = renderer.by_mode([420.0, 900.0]);
        let center = eye + ahead * BOX.x * 0.36;
        let light = [1.0, 0.62, 0.26][time as usize];
        let shade = |c: [f32; 3], k: f32| [c[0] * light * k, c[1] * light * k, c[2] * light * k, 1.0];
        let falling = Vec3::new(wind.x, -speed, wind.z);
        // The wind carries light things all the way; rain only a part of it.
        let carried = Vec3::new(self.drift.x, -fallen, self.drift.z);
        let mut drop = |k: u32, sway: f32, size: Vec3, rot: Quat, color: [f32; 4]| {
            let d = dice(k);
            let mut p = d * BOX + carried * Vec3::new(1.0, 0.85 + 0.3 * d.y, 1.0);
            p.x += (self.time * (0.7 + d.x) + d.z * 40.0).sin() * sway;
            p.z += (self.time * (0.6 + d.z) + d.x * 40.0).cos() * sway;
            let p = wrap(p, center, BOX);
            if p.distance_squared(eye) > 1.2 && p.y > 0.0 && !roofed(p) {
                renderer.submit(MeshId::Particle, InstanceRaw::new(Mat4::from_scale_rotation_translation(size, rot, p), color), p, size.max_element());
            }
        };
        match what {
            Dial::Rain => {
                let rot = Quat::from_rotation_arc(Vec3::Y, falling.normalize());
                for k in 0..(most * force) as u32 {
                    drop(k, 0.0, Vec3::new(0.018, 0.60 + 0.40 * force, 0.018), rot, shade([0.66, 0.74, 0.84], 1.25));
                }
            }
            Dial::Snow => {
                for k in 0..(most * force) as u32 {
                    let size = 0.035 + 0.035 * dice(k ^ 77).x;
                    drop(k, 0.45, Vec3::splat(size), Quat::IDENTITY, shade([0.95, 0.97, 1.0], 1.3));
                }
                let wind_force = plan.dial(Dial::Wind);
                if force >= 0.35 && wind_force >= 0.35 {
                    self.snow_drift(renderer, center, force, wind_force, shade([0.84, 0.90, 0.98], 1.15));
                }
            }
            Dial::Ash => {
                for k in 0..(most * force * 0.6) as u32 {
                    let glows = k % 9 == 0;
                    let color = if glows { [1.0, 0.36, 0.08, 2.4] } else { shade([0.26, 0.25, 0.25], 1.0) };
                    drop(k, 0.6, Vec3::splat(0.05), Quat::from_rotation_y(k as f32), color);
                }
            }
            Dial::Leaves => {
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
            Dial::Sand => {
                let rot = Quat::from_rotation_arc(Vec3::Z, wind.normalize_or(Vec3::X));
                for k in 0..(most * force * 0.6) as u32 {
                    drop(k, 0.3, Vec3::new(0.018, 0.018, 0.30 + 0.5 * force), rot, shade([0.78, 0.56, 0.32], 1.0));
                }
                self.dust(renderer, center, force, shade([0.70, 0.49, 0.28], 1.0));
            }
            _ => {}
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

    /// Blowing ground-drift snow whiteout sheet aligned with the wind.
    fn snow_drift(&self, renderer: &mut Renderer, center: Vec3, force: f32, wind_force: f32, color: [f32; 4]) {
        const SIDE: Vec3 = Vec3::new(84.0, 1.0, 84.0);
        let color = [0, 1, 2].map(|k| (color[k].min(1.0).powf(1.0 / 2.2) * 255.0) as u8);
        let whiteout = force >= 0.8 && wind_force >= 0.7;
        let count = (renderer.by_mode([48.0, 96.0]) * force * (0.4 + 0.6 * wind_force)) as u32;
        for k in 0..count {
            let d = dice(k ^ 6161);
            let mut p = wrap(Vec3::new(d.x * SIDE.x, 0.0, d.z * SIDE.z) + self.drift * (0.9 + 0.5 * d.y), Vec3::new(center.x, 0.0, center.z), SIDE);
            let edge = (Vec2::new(p.x - center.x, p.z - center.z).length() / (SIDE.x * 0.5)).min(1.0);
            let size = 4.5 + 6.5 * d.y;
            p.y = terrain_height(p.x, p.z).max(0.0) + size * 0.18 + 2.2 * d.z;
            let dist = p.distance(renderer.camera_pos());
            let near = if whiteout {
                ((dist - 0.8) / 2.5).clamp(0.0, 1.0)
            } else {
                ((dist - 3.5) / 7.5).clamp(0.0, 1.0)
            };
            let gust = 0.75 + 0.25 * (self.time * 1.4 + d.x * 9.0).sin();
            let alpha = ((1.0 - edge * edge) * near * gust * (38.0 + 58.0 * force * wind_force)).min(220.0) as u8;
            renderer.submit_sprite(Sprite { pos: p.to_array(), size, color: [color[0], color[1], color[2], alpha], turn: d.x * 6.0 + self.time * 0.22, heat: 0.0, erosion: 0.22 });
        }
    }

    /// Low banks that stay on the ground, thickest where it is low.
    /// Removes the 4..14 m near-fade hole when dense low-visibility fog (`fog_range <= 20 m`) is active.
    #[allow(clippy::too_many_arguments)]
    fn mist(&self, renderer: &mut Renderer, center: Vec3, force: f32, fog_range: f32, mist_speed: f32, mist_height: f32, color: [f32; 4]) {
        let dense = fog_range <= 20.0;
        let side_len = if dense { (fog_range * 4.5).clamp(18.0, 90.0) } else { 130.0 };
        let side = Vec3::new(side_len, 1.0, side_len);
        let color = [0, 1, 2].map(|k| (color[k].min(1.0).powf(1.0 / 2.2) * 255.0) as u8);
        let drift_scale = 0.25 * mist_speed.max(0.0);
        for k in 0..(renderer.by_mode([60.0, 130.0]) * (0.3 + 0.7 * force)) as u32 {
            let d = dice(k ^ 9091);
            let mut p = wrap(Vec3::new(d.x * side.x, 0.0, d.z * side.z) + self.drift * drift_scale, Vec3::new(center.x, 0.0, center.z), side);
            let edge = (Vec2::new(p.x - center.x, p.z - center.z).length() / (side.x * 0.5)).min(1.0);
            let size = if dense { (1.8 + 3.2 * d.y).min(fog_range * 0.85 + 1.2) } else { 7.0 + 6.0 * d.y };
            p.y = terrain_height(p.x, p.z).max(0.0) + (size * 0.28 + d.z * mist_height * 0.45).min(mist_height);
            let dist = p.distance(renderer.camera_pos());
            let near = if dense {
                ((dist - 0.35) / 1.25).clamp(0.0, 1.0)
            } else {
                ((dist - 4.0) / 10.0).clamp(0.0, 1.0)
            };
            let alpha = ((1.0 - edge * edge) * near * (24.0 + 66.0 * force)).min(210.0) as u8;
            renderer.submit_sprite(Sprite { pos: p.to_array(), size, color: [color[0], color[1], color[2], alpha], turn: d.x * 6.0 + self.time * 0.04 * mist_speed, heat: 0.0, erosion: 0.15 });
        }
    }

    /// High-altitude glowing plasma/ion arcs and charged dust motes during `Sky::Space` storms.
    fn space_ion_arcs(&self, renderer: &mut Renderer, mode: SpaceStorm, eye: Vec3) {
        let (arc_col, mote_col, count) = match mode {
            SpaceStorm::Off => return,
            SpaceStorm::Nebula => ([0.45, 0.35, 0.95, 2.2], [160u8, 140, 255], 16u32),
            SpaceStorm::IonStorm => ([0.22, 0.82, 1.0, 3.8], [110u8, 225, 255], 28u32),
            SpaceStorm::SolarFlare => ([1.0, 0.48, 0.16, 4.4], [255u8, 165, 95], 32u32),
        };
        // Drifting charged cosmic motes around the viewer.
        let mote_box = Vec3::new(48.0, 24.0, 48.0);
        for k in 0..count {
            let d = dice(k ^ 0x5A17);
            let p = wrap(d * mote_box + self.drift * 0.15 + Vec3::Y * (self.time * 0.4 * (d.y - 0.5)), eye, mote_box);
            let pulse = 0.5 + 0.5 * (self.time * 3.0 + d.x * 12.0).sin();
            renderer.submit_sprite(Sprite {
                pos: p.to_array(),
                size: 0.28 + 0.35 * d.z,
                color: [mote_col[0], mote_col[1], mote_col[2], (90.0 + 130.0 * pulse) as u8],
                turn: d.y * 6.28,
                heat: -1.4,
                erosion: 0.0,
            });
        }
        // High-altitude plasma/ion discharge arcs for IonStorm and SolarFlare.
        if matches!(mode, SpaceStorm::IonStorm | SpaceStorm::SolarFlare) {
            let slot = (self.time * 1.8) as u32;
            let phase = (self.time * 1.8).fract();
            if phase < 0.38 {
                let fade = 1.0 - phase / 0.38;
                let d = dice(slot ^ 0x104A);
                let ang = d.x * std::f32::consts::TAU;
                let dist = 55.0 + d.y * 75.0;
                let base = eye + Vec3::new(ang.cos() * dist, 38.0 + d.z * 32.0, ang.sin() * dist);
                let dir = Vec3::new(-ang.sin(), (d.z - 0.5) * 0.4, ang.cos()).normalize();
                let mut prev = base;
                for s in 1..=6u32 {
                    let j = dice(slot * 13 + s);
                    let next = base + dir * (s as f32 * 9.5) + (j - Vec3::splat(0.5)) * 7.5;
                    let seg = next - prev;
                    let len = seg.length().max(0.1);
                    let mid = (prev + next) * 0.5;
                    let rot = Quat::from_rotation_arc(Vec3::Y, seg / len);
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(0.28, len * 1.05, 0.28), rot, mid);
                    renderer.submit(MeshId::Box, InstanceRaw::new(m, [arc_col[0], arc_col[1], arc_col[2], arc_col[3] * fade]), mid, len);
                    prev = next;
                }
            }
        }
    }

    fn clouds(&self, renderer: &mut Renderer, plan: &Plan, time: TimeOfDay, eye: Vec3) {
        if plan.sky() == Sky::Space {
            return;
        }
        let (many, thick) = ((plan.dial(Dial::Clouds) * 84.0) as u32, plan.dial(Dial::CloudSize));
        let dark = if plan.sky() == Sky::Storm { 0.32 } else { 1.0 - 0.68 * (plan.dial(Dial::Rain) * 2.0).min(1.0) };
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
                let m = Mat4::from_scale_rotation_translation(Vec3::new(s * 1.7, s * 0.52 * thick, s * 1.2), Quat::from_rotation_y(e.z * 6.3), p);
                renderer.submit(MeshId::StormCloud, InstanceRaw::new(m, [color[0], color[1], color[2], 1.0]), p, s * 3.4);
            }
        }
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
