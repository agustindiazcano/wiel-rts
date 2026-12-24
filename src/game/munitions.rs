//! Hand grenades, 40 mm grenades and guided missiles of the player. They fly, bounce or home, and
//! `blasts` tells the game where they blew up.

use glam::{Mat4, Quat, Vec2, Vec3};

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ballistics::Zone;
use crate::game::ids::MeshId;
use crate::game::models::terrain_height;
use crate::game::ordnance::{glow, Ordnance};
use crate::game::world::{Surface, World};
use crate::game::zombie::ZombieManager;

const MAX_LIVE: usize = 48;
const G: f32 = 14.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Round {
    /// Bounces until its fuse burns out.
    Hand,
    /// 40 mm: bursts on what it touches.
    Shell,
    /// Turns toward a hostile close to its path.
    Missile,
    /// Bazooka: almost straight, and only as good as the aim.
    Rocket,
    /// Bolt of plasma: straight, and it burns what is close to where it lands.
    Plasma,
}

impl Round {
    pub fn speed(self) -> f32 {
        match self {
            Self::Hand => 17.0,
            Self::Shell => 38.0,
            Self::Missile => 24.0,
            Self::Rocket => 78.0,
            Self::Plasma => 82.0,
        }
    }

    fn fuse(self) -> f32 {
        match self {
            Self::Hand => 1.9,
            Self::Shell => 5.0,
            Self::Missile => 4.0,
            Self::Rocket => 3.5,
            Self::Plasma => 1.6,
        }
    }

    /// Radius and damage of the explosion, and size of its fireball.
    pub fn blast(self) -> (f32, f32, f32) {
        match self {
            Self::Hand => (5.0, 130.0, 0.6),
            Self::Shell => (4.2, 115.0, 0.5),
            Self::Missile => (6.2, 280.0, 1.0),
            Self::Rocket => (4.6, 260.0, 0.8),
            Self::Plasma => (1.9, 80.0, 0.0),
        }
    }

    /// Launch velocity from `from` to land on `to`; as far as it reaches when that is too much.
    pub fn lob(self, from: Vec3, to: Vec3) -> Vec3 {
        let flat = Vec2::new(to.x - from.x, to.z - from.z);
        let (d, h, dir) = (flat.length().max(0.5), to.y - from.y, flat.normalize_or(Vec2::Y));
        let (speed, angle) = match self {
            Self::Missile | Self::Rocket | Self::Plasma => return (to - from).normalize_or(Vec3::Z) * self.speed(),
            // An arm throws at one angle, harder or softer.
            Self::Hand => {
                let a = 0.70f32;
                let v2 = G * d * d / (2.0 * a.cos().powi(2) * (d * a.tan() - h).max(0.05));
                (v2.sqrt().min(self.speed()), a)
            }
            Self::Shell => {
                let v2 = self.speed().powi(2);
                let disc = v2 * v2 - G * (G * d * d + 2.0 * h * v2);
                (self.speed(), if disc > 0.0 { ((v2 - disc.sqrt()) / (G * d)).atan() } else { std::f32::consts::FRAC_PI_4 })
            }
        };
        Vec3::new(dir.x * angle.cos(), angle.sin(), dir.y * angle.cos()) * speed
    }
}

#[derive(Copy, Clone, Debug)]
struct Munition {
    pos: Vec3,
    vel: Vec3,
    round: Round,
    fuse: f32,
    trail: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct Blast {
    pub pos: Vec3,
    pub round: Round,
}

pub struct Munitions {
    live: Vec<Munition>,
    /// What blew up in the last update.
    pub blasts: Vec<Blast>,
}

impl Default for Munitions {
    fn default() -> Self {
        Self { live: Vec::with_capacity(MAX_LIVE), blasts: Vec::with_capacity(MAX_LIVE) }
    }
}

impl Munitions {
    pub fn clear(&mut self) {
        self.live.clear();
        self.blasts.clear();
    }

    pub fn launch(&mut self, round: Round, pos: Vec3, vel: Vec3) {
        if self.live.len() < MAX_LIVE {
            self.live.push(Munition { pos, vel, round, fuse: round.fuse(), trail: 0.0 });
        }
    }

    pub fn update(&mut self, dt: f32, world: &World, zombies: &ZombieManager, ordnance: &mut Ordnance) {
        self.blasts.clear();
        let blasts = &mut self.blasts;
        self.live.retain_mut(|m| {
            m.fuse -= dt;
            if m.round == Round::Missile {
                let dir = m.vel.normalize_or(Vec3::Z);
                let ahead = m.pos + dir * 9.0;
                let foe = zombies.find_nearest_alive(Vec2::new(ahead.x, ahead.z), 7.5).map(|i| (zombies.aim_point(i, Zone::Torso) - m.pos).normalize_or(dir));
                let goal = foe.filter(|to| to.dot(dir) > 0.7).unwrap_or(dir);
                let speed = (m.vel.length() + 70.0 * dt).min(62.0);
                m.vel = dir.lerp(goal, 1.0 - (-6.0 * dt).exp()).normalize_or(dir) * speed;
                m.trail -= dt;
                if m.trail <= 0.0 {
                    m.trail = 0.03;
                    ordnance.smoke(m.pos - dir * 0.4, -dir * 3.0, 0.30, 1.3, 0.70);
                }
            } else if m.round == Round::Rocket {
                m.vel.y -= G * 0.12 * dt;
                m.trail -= dt;
                if m.trail <= 0.0 {
                    m.trail = 0.02;
                    let back = -m.vel.normalize_or(Vec3::Z);
                    ordnance.smoke(m.pos + back * 0.5, back * 2.0, 0.22, 0.9, 0.62);
                }
            } else if m.round != Round::Plasma {
                m.vel.y -= G * dt;
            }
            let step = m.vel.length() * dt;
            let dir = m.vel.normalize_or(Vec3::Y);
            let wall = world.trace(m.pos, dir, step).filter(|(_, s)| matches!(s, Surface::Wall)).map(|(t, _)| t);
            let mut done = m.fuse <= 0.0;
            if m.round == Round::Hand {
                // A floor inside a building is no wall: it bounces on it.
                let floor = world.rest(m.pos) + 0.04;
                let lands = m.vel.y < 0.0 && m.pos.y + m.vel.y * dt <= floor;
                if wall.is_some() && !(lands && floor > 0.1) {
                    m.vel = Vec3::new(m.vel.x * -0.35, m.vel.y * 0.6, m.vel.z * -0.35);
                } else {
                    m.pos += m.vel * dt;
                }
                let floor = if world.town.is_some() { floor } else { terrain_height(m.pos.x, m.pos.z) + 0.04 };
                if m.pos.y <= floor {
                    m.pos.y = floor;
                    m.vel = Vec3::new(m.vel.x * 0.55, m.vel.y.abs() * 0.32, m.vel.z * 0.55);
                }
            } else {
                let reach = wall.unwrap_or(step);
                let foe = zombies.trace(m.pos, dir, reach).map(|(_, _, t)| t);
                m.pos += dir * foe.unwrap_or(reach);
                let floor = terrain_height(m.pos.x, m.pos.z);
                done |= wall.is_some() || foe.is_some() || m.pos.y <= floor + 0.05;
                m.pos.y = m.pos.y.max(floor + 0.05);
            }
            if done {
                blasts.push(Blast { pos: m.pos, round: m.round });
            }
            !done
        });
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for m in &self.live {
            let dir = m.vel.normalize_or(Vec3::Z);
            if m.round == Round::Plasma {
                let bolt = Mat4::from_scale_rotation_translation(Vec3::new(0.09, 0.09, 0.62), Quat::from_rotation_arc(Vec3::Z, dir), m.pos);
                renderer.submit(MeshId::Particle, InstanceRaw::new(bolt, [0.25, 0.85, 1.0, 3.2]), m.pos, 0.8);
                glow(renderer, m.pos, 0.55, [60, 190, 255], 2.4);
                renderer.push_point_light(m.pos, 7.0, [0.25, 0.75, 1.0], 1.9);
                continue;
            }
            let (mesh, scale, rot) = match m.round {
                Round::Hand => (MeshId::HandGrenade, 1.3, Quat::from_rotation_y(m.fuse * 5.0) * Quat::from_rotation_x(m.fuse * 11.0)),
                Round::Shell => (MeshId::HandGrenade, 1.0, Quat::from_rotation_arc(Vec3::Z, dir)),
                Round::Missile | Round::Rocket | Round::Plasma => (MeshId::GuidedMissile, if m.round == Round::Rocket { 0.6 } else { 1.0 }, Quat::from_rotation_arc(Vec3::Z, dir)),
            };
            renderer.submit(mesh, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::splat(scale), rot, m.pos), [1.0; 4]), m.pos, 0.5);
            if matches!(m.round, Round::Missile | Round::Rocket) {
                let tail = m.pos - dir * 0.35;
                glow(renderer, tail, 0.8, [255, 170, 80], 2.0);
                renderer.push_point_light(tail, 9.0, [1.0, 0.62, 0.28], 2.2);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::models::{set_ground_profile, GroundProfile};

    #[test]
    fn rounds_land_where_they_are_aimed() {
        set_ground_profile(GroundProfile::WallStreet);
        let world = World::generate(MapId::WallStreet);
        let foes = ZombieManager::new();
        let from = Vec3::new(0.0, 1.4, -14.0);
        for (round, target) in [(Round::Shell, Vec3::new(2.0, 0.1, -38.0)), (Round::Missile, Vec3::new(0.0, 0.1, -40.0)), (Round::Hand, Vec3::new(1.0, 0.1, -24.0)), (Round::Plasma, Vec3::new(1.0, 0.1, -36.0))] {
            let (mut m, mut smoke) = (Munitions::default(), Ordnance::default());
            m.launch(round, from, round.lob(from, target));
            let mut end = None;
            for _ in 0..400 {
                m.update(1.0 / 60.0, &world, &foes, &mut smoke);
                if let Some(b) = m.blasts.first() {
                    end = Some(b.pos);
                    break;
                }
            }
            let end = end.expect("never bursts");
            // A hand grenade rolls on after it lands.
            let slack = if round == Round::Hand { 5.0 } else { 1.5 };
            assert!(end.distance(target) < slack, "{round:?} ended at {end}");
            assert!(m.live.is_empty());
        }
    }
}
