//! Bodies torn apart by an explosion: the pieces that fly, bounce and stay a while, and the blood they
//! leave. A fixed number of each: the oldest ones give way.

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::effects::{BloodKind, Effects};
use super::ids::{MapId, MeshId};
use super::soldier::Outfit;
use super::world::World;
use super::zombie::flesh::{Torn, HEAD, LEFT_ARM, LEFT_LEG, LIMBS, RIGHT_LEG};
use super::zombie::ZombieKind;
use super::Game;

const MOST: usize = 180;
const MOST_STAINS: usize = 220;
/// Seconds that they stay.
const STAYS: f32 = 28.0;
const STAIN_STAYS: f32 = 85.0;
const GRAVITY: f32 = 13.0;
/// EBT-inspired deep arterial crimson (fresh wet blood, oxidizes darker over time).
const RED: [f32; 3] = [0.16, 0.0025, 0.0025];
/// Thick dark coagulated necrotic burgundy-maroon.
const ZOMBIE_RED: [f32; 3] = [0.085, 0.002, 0.003];
const ACID: [f32; 3] = [0.32, 0.48, 0.03];
const OIL: [f32; 3] = [0.014, 0.014, 0.020];

#[derive(Copy, Clone, Debug)]
struct Gib {
    mesh: MeshId,
    pos: Vec3,
    vel: Vec3,
    rot: Quat,
    spin: Vec3,
    scale: f32,
    tint: [f32; 4],
    blood: [f32; 3],
    /// How far its middle is from the ground when it lies.
    half: f32,
    age: f32,
    /// Seconds until the next drop.
    drip: f32,
    still: bool,
}

#[derive(Copy, Clone, Debug)]
struct Stain {
    at: Vec3,
    size: f32,
    color: [f32; 3],
    age: f32,
    /// Seconds to seep/expand to full radius (slow ~3.2s for EBT death pools, fast ~0.25s for splatters).
    grow_secs: f32,
    /// Orientation on the ground plane.
    yaw: f32,
    /// Directional elongation along local +Z (1.0 = organic pool, >1.0 = directional impact splatter).
    stretch: f32,
    /// True for organic blood that darkens/oxidizes slightly as it dries.
    oxidizes: bool,
}

#[derive(Default)]
pub struct Gore {
    gibs: Vec<Gib>,
    stains: Vec<Stain>,
}

impl Gore {
    pub fn new() -> Self {
        Self { gibs: Vec::with_capacity(MOST), stains: Vec::with_capacity(MOST_STAINS) }
    }

    pub fn clear(&mut self) {
        self.gibs.clear();
        self.stains.clear();
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.gibs.len()
    }

    #[allow(clippy::too_many_arguments)]
    fn throw(&mut self, mesh: MeshId, pos: Vec3, yaw: f32, from: Vec3, scale: f32, tint: [f32; 4], blood: [f32; 3], half: f32) {
        let mut rng = crate::game::dice::dice();
        let mut any = |k: f32| Vec3::new(rng.gen_range(-k..k), rng.gen_range(-k..k), rng.gen_range(-k..k));
        // The closer, the harder.
        let away = pos - from;
        let push = 9.0 / (0.8 + away.length()).max(1.0);
        let vel = away.normalize_or(Vec3::Y) * push + any(1.8) + Vec3::Y * (3.0 + 0.35 * push);
        let gib = Gib { mesh, pos, vel, rot: Quat::from_rotation_y(yaw), spin: any(11.0), scale, tint, blood, half: half * scale, age: 0.0, drip: 0.0, still: false };
        if self.gibs.len() < MOST {
            self.gibs.push(gib);
        } else if let Some(old) = self.gibs.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age)) {
            *old = gib;
        }
    }

    pub fn stain(&mut self, at: Vec3, size: f32, color: [f32; 3]) {
        self.push_stain(at, size, color, 1.4, at.x * 5.0 + at.z * 3.1, 1.0, color == RED || color == ZOMBIE_RED);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_stain(&mut self, at: Vec3, size: f32, color: [f32; 3], grow_secs: f32, yaw: f32, stretch: f32, oxidizes: bool) {
        let min_d2 = if stretch > 2.0 { 0.018 } else { 0.10 };
        if self.stains.iter().any(|s| s.at.distance_squared(at) < min_d2 && s.size >= size * 0.9) {
            return;
        }
        let stain = Stain { at, size, color, age: 0.0, grow_secs: grow_secs.max(0.05), yaw, stretch, oxidizes };
        if self.stains.len() < MOST_STAINS {
            self.stains.push(stain);
        } else if let Some(old) = self.stains.iter_mut().max_by(|a, b| a.age.total_cmp(&b.age)) {
            *old = stain;
        }
    }

    fn kind_color(kind: BloodKind) -> [f32; 3] {
        match kind {
            BloodKind::Human => RED,
            BloodKind::Zombie => ZOMBIE_RED,
            BloodKind::AlienAcid => ACID,
            BloodKind::MachineOil => OIL,
        }
    }

    /// Leaves an expanding wet glossy pool on the floor matching the creature/robot fluid type.
    pub fn stain_kind(&mut self, at: Vec3, size: f32, kind: BloodKind) {
        let oxidizes = matches!(kind, BloodKind::Human | BloodKind::Zombie);
        self.push_stain(at, size, Self::kind_color(kind), 1.2, at.x * 5.0 + at.z * 3.1, 1.0, oxidizes);
    }

    /// EBT-style slowly expanding death pool that seeps outward under a fallen body over ~3.2 s.
    pub fn stain_pool(&mut self, at: Vec3, size: f32, kind: BloodKind) {
        let oxidizes = matches!(kind, BloodKind::Human | BloodKind::Zombie);
        self.push_stain(at, size, Self::kind_color(kind), 3.2, at.x * 7.3 + at.z * 4.1, 1.06, oxidizes);
    }

    /// Directional high-velocity impact splatter elongated along `dir_xz`.
    pub fn stain_splatter(&mut self, at: Vec3, size: f32, dir_xz: Vec2, kind: BloodKind) {
        let d = dir_xz.normalize_or(Vec2::Y);
        let yaw = d.x.atan2(d.y);
        let oxidizes = matches!(kind, BloodKind::Human | BloodKind::Zombie);
        self.push_stain(at, size, Self::kind_color(kind), 0.28, yaw, 1.68, oxidizes);
    }

    /// Continuous smeared blood trail left by a crawling wounded soldier or a dragged body.
    /// Tightly overlapped, heavily elongated glossy streak aligned along `dir_xz`.
    pub fn stain_drag(&mut self, at: Vec3, dir_xz: Vec2, kind: BloodKind) {
        let d = dir_xz.normalize_or(Vec2::Y);
        let yaw = d.x.atan2(d.y);
        let oxidizes = matches!(kind, BloodKind::Human | BloodKind::Zombie);
        self.push_stain(at, 0.26, Self::kind_color(kind), 0.08, yaw, 3.1, oxidizes);
    }

    /// Somebody in uniform, whole.
    pub fn soldier(&mut self, feet: Vec3, yaw: f32, from: Vec3, outfit: Outfit) {
        let turn = Quat::from_rotation_y(yaw);
        let at = |x: f32, y: f32| feet + turn * Vec3::new(x, y, 0.0);
        let white = [0.82, 0.74, 0.72, 1.0];
        let [torso, head, face] = outfit.torso();
        let legs = outfit.legs();
        let arms = outfit.arms();
        self.throw(torso, at(0.0, 1.0), yaw, from, 1.0, white, RED, 0.14);
        for mesh in [head, face] {
            self.throw(mesh, at(0.0, 1.6), yaw, from, 1.0, white, RED, 0.11);
        }
        for k in 0..2 {
            let s = if k == 0 { 1.0 } else { -1.0 };
            self.throw(legs[2 * k], at(s * 0.1, 0.9), yaw, from, 1.0, white, RED, 0.08);
            self.throw(legs[2 * k + 1], at(s * 0.1, 0.5), yaw, from, 1.0, white, RED, 0.08);
            self.throw(arms[2 * k], at(-s * 0.25, 1.4), yaw, from, 1.0, white, RED, 0.06);
            self.throw(arms[2 * k + 1], at(-s * 0.3, 1.1), yaw, from, 1.0, white, RED, 0.06);
        }
        self.guts(feet, yaw, from, 1.0, 4, RED);
    }

    fn guts(&mut self, feet: Vec3, yaw: f32, from: Vec3, scale: f32, n: usize, blood: [f32; 3]) {
        let mut rng = crate::game::dice::dice();
        let [r, g, b] = blood.map(|c| c * 2.6);
        for _ in 0..n {
            let at = feet + Vec3::new(rng.gen_range(-0.25..0.25), rng.gen_range(0.7..1.4), rng.gen_range(-0.25..0.25)) * scale;
            self.throw(MeshId::Meat, at, yaw + rng.gen_range(0.0..6.0), from, scale * rng.gen_range(0.6..1.2), [r, g, b, 1.0], blood, 0.05);
        }
        self.stain(feet, 1.1 * scale, blood);
    }

    /// What is left of a machine: shrapnel and a slick dark oil pool.
    pub fn wreck(&mut self, feet: Vec3, yaw: f32) {
        for k in 0..7 {
            let at = feet + Vec3::new((k % 3) as f32 * 0.2 - 0.2, 0.3 + 0.12 * k as f32, 0.1);
            self.throw(MeshId::Shrapnel, at, yaw + k as f32, feet, 0.8 + 0.1 * (k % 4) as f32, [0.55, 0.60, 0.45, 1.0], OIL, 0.05);
        }
        self.stain(feet, 1.2, OIL);
    }

    /// Whatever an explosion took from a hostile.
    pub fn hostile(&mut self, t: &Torn, map: MapId) {
        use ZombieKind::*;
        let turn = Quat::from_rotation_y(t.yaw);
        let at = |x: f32, y: f32| t.feet + turn * Vec3::new(x, y, 0.0) * t.scale;
        if t.kind == Soldier {
            let outfit = if map == MapId::Normandy { Outfit::Wehrmacht } else { Outfit::Garrison };
            if t.whole {
                return self.soldier(t.feet, t.yaw, t.from, outfit);
            }
            for bit in LIMBS.into_iter().filter(|b| t.limbs & b != 0) {
                let left = bit == LEFT_LEG || bit == LEFT_ARM;
                let s = if left { 1.0 } else { -1.0 };
                let (mesh, y) = match bit {
                    HEAD => (outfit.torso()[1], 1.6),
                    b if b & (LEFT_LEG | RIGHT_LEG) != 0 => (outfit.legs()[1], 0.45),
                    _ => (outfit.arms()[1], 1.1),
                };
                self.throw(mesh, at(if bit == HEAD { 0.0 } else { s * 0.15 }, y), t.yaw, t.from, 1.0, [0.85, 0.78, 0.76, 1.0], RED, 0.07);
            }
            return self.stain(t.feet, 0.7, RED);
        }
        if t.kind.is_machine() {
            for k in 0..if t.whole { 9 } else { 3 } {
                self.throw(MeshId::Shrapnel, at((k % 3) as f32 * 0.2 - 0.2, 0.5 + 0.15 * k as f32), t.yaw + k as f32, t.from, t.scale * (0.8 + 0.1 * (k % 4) as f32), [0.9, 0.92, 0.96, 1.0], OIL, 0.05);
            }
            self.stain(t.feet, if t.whole { 1.35 * t.scale } else { 0.75 * t.scale }, OIL);
            return;
        }
        let human = t.kind.beast().is_none() && !t.xeno;
        let blood = match BloodKind::of_hostile(t.kind, t.xeno) {
            BloodKind::AlienAcid => ACID,
            BloodKind::Human => RED,
            BloodKind::MachineOil => OIL,
            BloodKind::Zombie => ZOMBIE_RED,
        };
        if t.kind.beast().is_some() {
            // Nothing of theirs comes apart in whole pieces.
            return self.guts(t.feet, t.yaw, t.from, t.scale.clamp(0.8, 2.2), if t.whole { 12 } else { 3 }, blood);
        }
        let tint = if t.xeno { [0.13, 0.15, 0.17, 1.0] } else { [0.78, 0.76, 0.64, 1.0] };
        for bit in LIMBS.into_iter().filter(|b| t.whole || t.limbs & b != 0) {
            let s = if bit == LEFT_LEG || bit == LEFT_ARM { 1.0 } else { -1.0 };
            let limb: &[(MeshId, f32, f32)] = match (bit, human) {
                (HEAD, true) => &[(MeshId::DeadHead, 0.0, 1.6)],
                (HEAD, false) => &[(MeshId::XenoHead, 0.0, 1.5)],
                (b, true) if b & (LEFT_LEG | RIGHT_LEG) != 0 => &[(MeshId::DeadShin, 0.1, 0.45), (MeshId::DeadThigh, 0.1, 0.9)],
                (b, false) if b & (LEFT_LEG | RIGHT_LEG) != 0 => &[(MeshId::XenoLeg, 0.16, 0.5)],
                (_, true) => &[(MeshId::DeadForearm, 0.2, 1.1), (MeshId::DeadArm, 0.2, 1.4)],
                (_, false) => &[(MeshId::XenoArm, 0.3, 1.2)],
            };
            // On a living one only the end of the limb is gone.
            for &(mesh, x, y) in limb.iter().take(if t.whole { 2 } else { 1 }) {
                self.throw(mesh, at(s * x, y), t.yaw, t.from, t.scale, tint, blood, 0.07);
            }
        }
        if t.whole {
            self.throw(if human { MeshId::DeadTorso } else { MeshId::XenoTorso }, at(0.0, 1.0), t.yaw, t.from, t.scale, tint, blood, 0.15);
            if !human {
                self.throw(MeshId::XenoTail, at(0.0, 0.8), t.yaw, t.from, t.scale, tint, blood, 0.06);
            }
            self.guts(t.feet, t.yaw, t.from, t.scale, 4, blood);
        } else {
            self.stain(t.feet, 0.7 * t.scale, blood);
        }
    }

    pub fn update(&mut self, dt: f32, world: &World, effects: &mut Effects) {
        for s in &mut self.stains {
            s.age += dt;
        }
        self.stains.retain(|s| s.age < STAIN_STAYS);
        let mut marks = [(Vec3::ZERO, 0.0, RED); 6];
        let mut n = 0;
        for g in &mut self.gibs {
            g.age += dt;
            if g.still {
                continue;
            }
            g.vel.y -= GRAVITY * dt;
            let mut to = g.pos + g.vel * dt;
            // Walls stop them; what is low enough they fly over.
            let flat = Vec2::new(to.x, to.z);
            let free = world.resolve_circle_above(flat, 0.08, to.y - g.half);
            if free.distance_squared(flat) > 1e-6 {
                (to.x, to.z) = free.into();
                (g.vel.x, g.vel.z) = (-g.vel.x * 0.3, -g.vel.z * 0.3);
            }
            let floor = world.support(Vec2::new(to.x, to.z), g.pos.y + 0.1);
            if to.y - g.half < floor {
                to.y = floor + g.half;
                if g.vel.y < -3.0 && n < marks.len() {
                    marks[n] = (Vec3::new(to.x, floor, to.z), 0.24 + 0.5 * g.half, g.blood);
                    n += 1;
                }
                g.vel = Vec3::new(g.vel.x * 0.55, -g.vel.y * 0.28, g.vel.z * 0.55);
                g.spin *= 0.5;
                if g.vel.length_squared() < 0.5 {
                    g.still = true;
                }
            }
            g.pos = to;
            g.rot = (Quat::from_scaled_axis(g.spin * dt) * g.rot).normalize();
            g.drip -= dt;
            if g.drip <= 0.0 && g.age < 1.2 {
                g.drip = 0.07;
                if g.blood == OIL {
                    effects.spawn_smoke(g.pos, 0.12);
                } else {
                    effects.spawn_drop(g.pos, g.vel * 0.3, g.blood);
                }
            }
        }
        for &(at, size, color) in &marks[..n] {
            self.stain(at, size, color);
        }
        self.gibs.retain(|g| g.age < STAYS);
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let eye = renderer.camera_pos();
        for (k, s) in self.stains.iter().enumerate() {
            if s.at.distance_squared(eye) > 90.0 * 90.0 {
                continue;
            }
            // Smooth cubic ease-out seeping expansion (EBT expanding blood pools)
            let g = (s.age / s.grow_secs).clamp(0.0, 1.0);
            let seep = 0.24 + 0.76 * (1.0 - (1.0 - g).powi(3));
            let fade = ((STAIN_STAYS - s.age) / 6.0).clamp(0.0, 1.0);
            let r = s.size * seep * fade;
            // Organic blood oxidizes and darkens slightly as it dries (10..48s)
            let dry = if s.oxidizes {
                let d = ((s.age - 10.0) / 38.0).clamp(0.0, 1.0);
                1.0 - 0.44 * d
            } else {
                1.0
            };
            let at = s.at + Vec3::Y * (0.004 + 0.0005 * (k % 16) as f32);
            let sx = r / s.stretch.sqrt();
            let sz = r * s.stretch.sqrt();
            let m = Mat4::from_scale_rotation_translation(Vec3::new(sx, 1.0, sz), Quat::from_rotation_y(s.yaw), at);
            let col = [s.color[0] * dry, s.color[1] * dry, s.color[2] * dry, 1.0];
            renderer.submit(MeshId::Puddle, InstanceRaw::new(m, col), at, sz + 0.2);
        }
        for g in &self.gibs {
            if g.pos.distance_squared(eye) > 110.0 * 110.0 {
                continue;
            }
            // At the end they sink.
            let sink = (g.age - STAYS + 2.0).max(0.0) * 0.12;
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(g.scale), g.rot, g.pos - Vec3::Y * sink);
            renderer.submit(g.mesh, InstanceRaw::new(m, g.tint), g.pos, 1.1 * g.scale);
        }
    }
}

impl Game {
    /// Shows what the last explosion did to the bodies of the hostiles.
    pub(super) fn show_torn(&mut self) {
        for k in 0..self.zombies.torn.len() {
            let t = self.zombies.torn[k];
            self.gore.hostile(&t, self.world.map_id);
            let kind = BloodKind::of_hostile(t.kind, t.xeno);
            self.effects.spawn_gore_burst(t.feet + Vec3::Y * 0.6 * t.scale, t.from, t.scale, kind);
        }
        self.zombies.torn.clear();
    }
}
