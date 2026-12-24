//! Peaceful animals of HIVE WORLD. Where each one is comes only from the time, so they cost nothing
//! until they are drawn: jellies that drift, flocks that circle and grazers that crawl by the rivers.

use std::f32::consts::TAU;

use glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::ids::MeshId;
use super::models::hive_world::{Planet, HALF, ROOFS};

/// How far each kind is drawn.
const SIGHT: f32 = 190.0;
const FLOCK: usize = 7;

struct Grazer {
    home: Vec2,
    range: f32,
    pace: f32,
    phase: f32,
    size: f32,
}

#[derive(Default)]
pub struct Fauna {
    drifters: Vec<Grazer>,
    flocks: Vec<Grazer>,
    crawlers: Vec<Grazer>,
}

impl Fauna {
    pub fn new(planet: &Planet) -> Self {
        let mut rng = StdRng::seed_from_u64(planet.seed as u64 ^ 0xA9_1A15);
        let mut herd = |count: usize, range: (f32, f32), pace: f32, size: (f32, f32), fits: &dyn Fn(Vec2) -> bool| {
            let mut out = Vec::with_capacity(count);
            for _ in 0..count * 30 {
                let home = Vec2::new(rng.gen_range(-HALF..HALF), rng.gen_range(-HALF..HALF)) * 0.92;
                if out.len() < count && fits(home) {
                    out.push(Grazer { home, range: rng.gen_range(range.0..range.1), pace: pace * rng.gen_range(0.7..1.3), phase: rng.gen_range(0.0..TAU), size: rng.gen_range(size.0..size.1) });
                }
            }
            out
        };
        let far = |p: Vec2, d: f32| p.distance(planet.hive) > d;
        Self {
            // Half of them follow the rivers
            drifters: herd(110, (6.0, 16.0), 0.35, (0.6, 1.5), &|p| planet.shore(p) < 26.0 || p.x as i32 % 9 == 0),
            flocks: herd(16, (26.0, 60.0), 9.0, (0.8, 1.4), &|_| true),
            crawlers: herd(60, (5.0, 11.0), 0.45, (0.7, 1.5), &|p| (13.0..60.0).contains(&planet.shore(p)) && far(p, 170.0)),
        }
    }

    pub fn render(&self, renderer: &mut Renderer, planet: &Planet, time: f32) {
        let eye = renderer.camera_pos();
        let reach = SIGHT * renderer.by_mode([0.7, 1.0]);
        let seen = |p: Vec3| p.distance_squared(eye) < reach * reach;
        let flat = Vec2::new(eye.x, eye.z);
        let near = |g: &&Grazer| g.home.distance_squared(flat) < (reach + g.range) * (reach + g.range);
        for g in self.drifters.iter().filter(near) {
            let t = time * g.pace;
            let p = g.home + Vec2::new((t * 0.31 + g.phase).sin(), (t * 0.23 + g.phase * 2.0).cos()) * g.range;
            let floor = planet.height(p.x, p.y).max(if planet.in_hive(p) { ROOFS } else { 0.0 });
            // It rises when it closes and sinks slowly while it opens.
            let beat = (time * 1.5 + g.phase).sin();
            let at = Vec3::new(p.x, floor + 6.5 + 3.5 * (g.phase * 3.0).sin() + 0.5 * (time * 1.5 + g.phase - 0.9).sin(), p.y);
            if seen(at) {
                let size = Vec3::new(1.0 + 0.10 * beat, 1.0 - 0.14 * beat, 1.0 + 0.10 * beat) * g.size;
                let m = Mat4::from_scale_rotation_translation(size, Quat::from_euler(EulerRot::YXZ, g.phase, 0.10 * (time * 0.7 + g.phase).sin(), 0.10 * (time * 0.6).cos()), at);
                renderer.submit(MeshId::Drifter, InstanceRaw::new(m, [1.0; 4]), at, 3.8 * g.size);
            }
        }
        for (n, g) in self.flocks.iter().enumerate().filter(|(_, g)| near(g)) {
            let turn = if n % 2 == 0 { 1.0 } else { -1.0 };
            for k in 0..FLOCK {
                // In a wedge behind the first one
                let (back, side) = ((k as f32 / 2.0).ceil(), if k % 2 == 0 { 1.0 } else { -1.0 });
                let r = g.range + side * back * 2.6;
                let a = g.phase + turn * (time * g.pace - back * 3.0) / g.range;
                let p = g.home + Vec2::from_angle(a) * r;
                let at = Vec3::new(p.x, 24.0 + 9.0 * (g.phase * 5.0).sin() + 1.8 * (time * 0.5 + k as f32).sin(), p.y);
                if !seen(at) {
                    continue;
                }
                let ahead = Vec2::from_angle(a + turn * TAU * 0.25);
                let rot = Quat::from_euler(EulerRot::YXZ, ahead.x.atan2(ahead.y), 0.0, 0.28 * turn);
                let body = Mat4::from_scale_rotation_translation(Vec3::splat(g.size), rot, at);
                renderer.submit(MeshId::Skimmer, InstanceRaw::new(body, [1.0; 4]), at, 3.2 * g.size);
                // Some strokes and then it glides
                let glide = (time * 0.45 + g.phase + k as f32 * 0.7).sin().max(0.0);
                let flap = 0.12 + 0.55 * glide * (time * 7.5 + k as f32 * 1.9).sin();
                for s in [1.0f32, -1.0] {
                    // The right wing is the left one turned over, so it never shows its back faces.
                    let root = Mat4::from_translation(Vec3::new(0.26 * s, 0.05, 0.25));
                    let side = if s > 0.0 { Mat4::from_rotation_z(flap) } else { Mat4::from_rotation_z(std::f32::consts::PI - flap) };
                    renderer.submit(MeshId::SkimmerWing, InstanceRaw::new(body * root * side, [1.0; 4]), at, 3.4 * g.size);
                }
            }
        }
        for g in self.crawlers.iter().filter(near) {
            let (at, yaw, pitch) = g.crawl(planet, time);
            if seen(at) {
                // The foot stretches and shrinks as it moves.
                let wave = 0.045 * (time * 2.2 + g.phase).sin();
                let size = Vec3::new(1.0 - wave * 0.5, 1.0 - wave * 0.5, 1.0 + wave) * g.size;
                let m = Mat4::from_scale_rotation_translation(size, Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0), at);
                renderer.submit(MeshId::Crawler, InstanceRaw::new(m, [1.0; 4]), at + Vec3::Y * 0.7 * g.size, 2.6 * g.size);
            }
        }
    }
}

impl Grazer {
    /// Slowly around its home, on the ground.
    fn crawl(&self, planet: &Planet, time: f32) -> (Vec3, f32, f32) {
        let a = self.phase + time * self.pace / self.range;
        let spot = |a: f32| {
            let p = self.home + Vec2::from_angle(a) * self.range * (1.0 + 0.2 * (a * 3.0).sin());
            Vec3::new(p.x, planet.height(p.x, p.y), p.y)
        };
        let (at, next) = (spot(a), spot(a + 1.0 / self.range));
        let d = next - at;
        (at, d.x.atan2(d.z), -d.y.atan2(Vec2::new(d.x, d.z).length()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grazers_stay_on_dry_ground() {
        let planet = Planet::new(3);
        let fauna = Fauna::new(&planet);
        assert!(fauna.crawlers.len() > 30 && fauna.drifters.len() > 60 && fauna.flocks.len() == 16);
        for g in &fauna.crawlers {
            for k in 0..60 {
                let (at, _, pitch) = g.crawl(&planet, k as f32 * 7.0);
                assert!(planet.shore(Vec2::new(at.x, at.z)) > -0.5 && pitch.abs() < 0.8, "at {at}");
            }
        }
    }
}
