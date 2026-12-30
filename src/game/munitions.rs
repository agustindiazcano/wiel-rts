//! Hand grenades, 40 mm grenades and guided missiles of the player. They fly, bounce or home, and
//! `blasts` tells the game where they blew up.

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ballistics::Zone;
use crate::game::ids::MeshId;
use crate::game::items::ItemKind;
use crate::game::models::terrain_height;
use crate::game::ordnance::{glow, Ordnance};
use crate::game::world::{Surface, World};
use crate::game::zombie::{Haze, ZombieManager};

const MAX_LIVE: usize = 48;
const G: f32 = 14.0;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Round {
    /// Bounces until its fuse burns out.
    Hand,
    /// Thrown like the one before: a cloud that nobody sees through.
    Smoke,
    /// Thrown too: a flash that leaves whoever sees it without sight.
    Stun,
    /// 40 mm: bursts on what it touches.
    Shell,
    /// Turns toward a hostile close to its path.
    Missile,
    /// Bazooka: almost straight, and only as good as the aim.
    Rocket,
    /// Bolt of plasma: straight, and it burns what is close to where it lands.
    Plasma,
    /// Bounces like `Hand`; a flash and a bang that hurt nobody and leave everybody reeling.
    Flash,
    /// Heavy breaching charge: short lob, massive damage to doors and barricades.
    Breach,
}

impl Round {
    pub fn of(kind: ItemKind) -> Self {
        match kind {
            ItemKind::Smoke => Self::Smoke,
            ItemKind::Stun => Self::Stun,
            ItemKind::Flashbang => Self::Flash,
            ItemKind::BreachCharge => Self::Breach,
            _ => Self::Hand,
        }
    }

    /// It leaves a hand and bounces.
    fn thrown(self) -> bool {
        matches!(self, Self::Hand | Self::Smoke | Self::Stun | Self::Flash | Self::Breach)
    }

    pub fn speed(self) -> f32 {
        match self {
            Self::Hand | Self::Smoke | Self::Stun | Self::Flash => 17.0,
            Self::Breach => 11.0,
            Self::Shell => 38.0,
            Self::Missile => 24.0,
            Self::Rocket => 78.0,
            Self::Plasma => 82.0,
        }
    }

    fn fuse(self) -> f32 {
        match self {
            Self::Hand => 1.9,
            Self::Smoke => 1.7,
            Self::Stun => 1.5,
            Self::Flash => 1.0,
            Self::Breach => 2.2,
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
            Self::Flash => (8.0, 0.0, 0.0),
            Self::Breach => (4.5, 220.0, 0.85),
            Self::Shell => (4.2, 115.0, 0.5),
            Self::Missile => (6.2, 280.0, 1.0),
            Self::Rocket => (4.6, 260.0, 0.8),
            Self::Plasma => (1.9, 80.0, 0.0),
            Self::Smoke | Self::Stun => (0.0, 0.0, 0.0),
        }
    }

    /// Launch velocity from `from` to land on `to`; as far as it reaches when that is too much.
    pub fn lob(self, from: Vec3, to: Vec3) -> Vec3 {
        let flat = Vec2::new(to.x - from.x, to.z - from.z);
        let (d, h, dir) = (flat.length().max(0.5), to.y - from.y, flat.normalize_or(Vec2::Y));
        let (speed, angle) = match self {
            Self::Missile | Self::Rocket | Self::Plasma => return (to - from).normalize_or(Vec3::Z) * self.speed(),
            // An arm throws at one angle, harder or softer.
            Self::Hand | Self::Smoke | Self::Stun | Self::Flash | Self::Breach => {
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

/// Whether a hand grenade gets from `from` to `to` without hitting a wall on the way.
pub fn lob_clears(world: &World, from: Vec3, to: Vec3) -> bool {
    let mut vel = Round::Hand.lob(from, to);
    let mut at = from;
    let flat = Vec2::new(to.x - from.x, to.z - from.z).length();
    let steps = 12;
    let dt = flat / Vec2::new(vel.x, vel.z).length().max(0.1) / steps as f32;
    // The last bit does not matter: it lands there.
    for _ in 0..steps - 1 {
        let step = vel * dt;
        let d = step.length().max(1e-3);
        if world.trace(at, step / d, d).is_some() {
            return false;
        }
        at += step;
        vel.y -= G * dt;
    }
    true
}

#[derive(Copy, Clone, Debug)]
struct Munition {
    pos: Vec3,
    vel: Vec3,
    round: Round,
    fuse: f32,
    trail: f32,
    /// Thrown by the enemy.
    foe: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct Blast {
    pub pos: Vec3,
    pub round: Round,
    pub foe: bool,
}

/// Smoke that hides whoever is behind it.
#[derive(Copy, Clone, Debug)]
struct Cloud {
    at: Vec3,
    left: f32,
    puff: f32,
}

const CLOUD_RADIUS: f32 = 5.0;
const CLOUD_TIME: f32 = 18.0;
/// The last puffs thin out: by then it hides nobody.
const CLOUD_FADE: f32 = 4.0;
const MAX_CLOUDS: usize = 8;

pub struct Munitions {
    live: Vec<Munition>,
    clouds: Vec<Cloud>,
    /// What blew up in the last update.
    pub blasts: Vec<Blast>,
}

impl Default for Munitions {
    fn default() -> Self {
        Self { live: Vec::with_capacity(MAX_LIVE), clouds: Vec::with_capacity(MAX_CLOUDS), blasts: Vec::with_capacity(MAX_LIVE) }
    }
}

impl Munitions {
    pub fn clear(&mut self) {
        self.live.clear();
        self.clouds.clear();
        self.blasts.clear();
    }

    pub fn launch(&mut self, round: Round, pos: Vec3, vel: Vec3) {
        if self.live.len() < MAX_LIVE {
            self.live.push(Munition { pos, vel, round, fuse: round.fuse(), trail: 0.0, foe: false });
        }
    }

    /// The same, thrown by the enemy.
    pub fn launch_foe(&mut self, round: Round, pos: Vec3, vel: Vec3) {
        if self.live.len() < MAX_LIVE {
            self.live.push(Munition { pos, vel, round, fuse: round.fuse(), trail: 0.0, foe: true });
        }
    }

    /// The grenade of the enemy that is closest to `p`.
    pub fn danger(&self, p: Vec2) -> Option<Vec2> {
        let live = self.live.iter().filter(|m| m.foe && m.round == Round::Hand).map(|m| Vec2::new(m.pos.x, m.pos.z));
        live.min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)))
    }

    pub fn update(&mut self, dt: f32, world: &World, zombies: &ZombieManager, ordnance: &mut Ordnance, effects: &mut crate::game::effects::Effects) {
        self.blasts.clear();
        self.drift(dt, ordnance);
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
            } else if m.round == Round::Plasma {
                m.trail -= dt;
                if m.trail <= 0.0 {
                    m.trail = 0.016;
                    effects.spawn_plasma_trail(m.pos, m.vel);
                }
            } else {
                m.vel.y -= G * dt;
            }
            let step = m.vel.length() * dt;
            let dir = m.vel.normalize_or(Vec3::Y);
            let wall = world.trace(m.pos, dir, step).filter(|(_, s)| matches!(s, Surface::Wall)).map(|(t, _)| t);
            let mut done = m.fuse <= 0.0;
            if m.round.thrown() {
                // A floor inside a building is no wall: it bounces on it.
                let floor = world.rest(m.pos) + 0.04;
                let lands = m.vel.y < 0.0 && m.pos.y + m.vel.y * dt <= floor;
                if wall.is_some() && !(lands && floor > crate::game::models::terrain_height(m.pos.x, m.pos.z) + 0.1) {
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
                blasts.push(Blast { pos: m.pos, round: m.round, foe: m.foe });
            }
            !done
        });
    }

    /// A smoke grenade starts to burn. With too many of them, the oldest goes out.
    pub fn smoke(&mut self, at: Vec3) {
        if self.clouds.len() == MAX_CLOUDS {
            self.clouds.remove(0);
        }
        self.clouds.push(Cloud { at, left: CLOUD_TIME, puff: 0.0 });
    }

    fn drift(&mut self, dt: f32, ordnance: &mut Ordnance) {
        let mut rng = crate::game::dice::dice();
        self.clouds.retain_mut(|c| {
            c.left -= dt;
            c.puff -= dt;
            if c.puff <= 0.0 && c.left > CLOUD_FADE {
                let young = CLOUD_TIME - c.left < 1.5;
                c.puff = if young { 0.10 } else { 0.26 };
                let off = Vec2::from_angle(rng.gen_range(0.0..std::f32::consts::TAU)) * rng.gen_range(0.0..CLOUD_RADIUS * 0.75);
                ordnance.smoke(c.at + Vec3::new(off.x, rng.gen_range(0.6..1.6), off.y), Vec3::new(off.x * 0.12, 0.25, off.y * 0.12), 1.9, 5.5, 0.82);
            }
            c.left > 0.0
        });
    }

    /// Where the smoke is thick enough to hide somebody.
    pub fn haze(&self, out: &mut Vec<Haze>) {
        for c in self.clouds.iter().filter(|c| c.left > CLOUD_FADE * 0.5) {
            // It takes a moment to grow.
            let grown = ((CLOUD_TIME - c.left) / 1.5).min(1.0);
            out.push(Haze { at: Vec2::new(c.at.x, c.at.z), radius: CLOUD_RADIUS * grown });
        }
    }

    pub fn render(&self, renderer: &mut Renderer) {
        for m in &self.live {
            let dir = m.vel.normalize_or(Vec3::Z);
            if m.round == Round::Plasma {
                // Multi-layered superheated plasma projectile: blinding white core + electric cyan sheath + ionized glow + heat shimmer
                let rot = Quat::from_rotation_arc(Vec3::Z, dir);
                let core = Mat4::from_scale_rotation_translation(Vec3::new(0.065, 0.065, 0.72), rot, m.pos);
                renderer.submit(MeshId::AcidDrop, InstanceRaw::new(core, [0.82, 0.98, 1.0, 3.8]), m.pos, 0.9);
                let sheath = Mat4::from_scale_rotation_translation(Vec3::new(0.14, 0.14, 0.92), rot, m.pos - dir * 0.10);
                renderer.submit(MeshId::AcidDrop, InstanceRaw::new(sheath, [0.16, 0.82, 1.0, 2.8]), m.pos, 1.1);
                glow(renderer, m.pos, 0.95, [60, 210, 255], 3.2);
                glow(renderer, m.pos + dir * 0.14, 0.42, [220, 250, 255], 4.2);
                renderer.push_point_light(m.pos, 11.0, [0.22, 0.85, 1.0], 3.2);
                renderer.push_heat_source(m.pos, 2.2, 0.65);
                continue;
            }
            let (mesh, scale, rot) = match m.round {
                Round::Hand | Round::Smoke | Round::Stun | Round::Flash | Round::Breach => (match m.round {
                    Round::Smoke => MeshId::SmokeGrenade,
                    Round::Stun | Round::Flash => MeshId::StunGrenade,
                    _ => MeshId::HandGrenade,
                }, if m.round == Round::Breach { 1.6 } else { 1.3 }, Quat::from_rotation_y(m.fuse * 5.0) * Quat::from_rotation_x(m.fuse * 11.0)),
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
    fn smoke_hides_and_then_clears() {
        set_ground_profile(GroundProfile::WallStreet);
        let world = World::generate(MapId::WallStreet);
        let (foes, mut smoke, mut fx) = (ZombieManager::new(), Ordnance::default(), crate::game::effects::Effects::new());
        let mut m = Munitions::default();
        m.smoke(Vec3::new(1.0, 0.0, -24.0));
        let mut observer = ZombieManager::new();
        let mut thick = 0;
        for _ in 0..(CLOUD_TIME * 60.0) as usize + 2 {
            m.update(1.0 / 60.0, &world, &foes, &mut smoke, &mut fx);
            observer.haze.clear();
            m.haze(&mut observer.haze);
            if observer.haze.iter().any(|h| h.radius > 4.0) {
                assert!(observer.hazy(Vec2::new(-9.0,-24.0), Vec2::new(9.0,-24.0)));
                assert!(!observer.hazy(Vec2::new(-9.0,-4.0), Vec2::new(9.0,-4.0)));
                thick += 1;
            }
        }
        assert!(thick > 60 * 12 && observer.haze.is_empty(), "{thick}");
        for _ in 0..20 {
            m.smoke(Vec3::ZERO);
        }
        assert_eq!(m.clouds.len(), MAX_CLOUDS);
    }

    #[test]
    fn rounds_land_where_they_are_aimed() {
        set_ground_profile(GroundProfile::WallStreet);
        let world = World::generate(MapId::WallStreet);
        let foes = ZombieManager::new();
        let from = Vec3::new(0.0, 1.4, -14.0);
        for (round, target) in [(Round::Shell, Vec3::new(2.0, 0.1, -38.0)), (Round::Missile, Vec3::new(0.0, 0.1, -40.0)), (Round::Hand, Vec3::new(1.0, 0.1, -24.0)), (Round::Plasma, Vec3::new(1.0, 0.1, -36.0))] {
            let (mut m, mut smoke, mut fx) = (Munitions::default(), Ordnance::default(), crate::game::effects::Effects::new());
            m.launch(round, from, round.lob(from, target));
            let mut end = None;
            for _ in 0..400 {
                m.update(1.0 / 60.0, &world, &foes, &mut smoke, &mut fx);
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
