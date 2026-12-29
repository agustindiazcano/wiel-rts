use std::fmt::Write as _;

use glam::{Mat4, Quat, Vec2, Vec3};
use rand::Rng;

use wiel_engine::camera::TacticalCamera;
use wiel_engine::decals::{Decal, DecalKind};
use wiel_engine::font::{draw_text, draw_text_centered, StackText};
use wiel_engine::hud::Icon;
use wiel_engine::particles::ParticleBurst;
use crate::game::models::{terrain_ceiling, terrain_height};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use crate::game::ids::{MapId, MeshId};
use crate::game::items::ItemKind;
use crate::game::allies::{AllyManager, Vital};
use crate::game::player::Player;
use crate::game::ui;
use crate::game::zombie::ZombieManager;


/// Flight of a bullet as it is seen: slower than the real one, so a burst reads as a string of
/// separate dashes. The hit itself is instant.
const BULLET_SPEED: f32 = 135.0;
const BULLET_LEN: f32 = 1.7;

#[derive(Clone, Debug)]
pub struct Tracer {
    pub start: Vec3,
    pub end: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub size: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [f32; 4],
    pub gravity: f32,
    pub bounce: f32,
}

#[derive(Copy, Clone, Debug)]
struct TimedDecal {
    decal: Decal,
    life: f32,
    max_life: f32,
}

pub struct Effects {
    pub tracers: Vec<Tracer>,
    pub particles: Vec<Particle>,
    decals: Vec<TimedDecal>,
    gpu_bursts: Vec<ParticleBurst>,
    pub damage_vignette: f32,
    /// Seconds of sight that a flash took from the player.
    pub dazzle: f32,
    /// World XZ direction from the player toward the latest incoming hit, and its fade timer (0..1).
    pub damage_dir: Vec2,
    pub damage_dir_timer: f32,
    pub hit_marker: f32,
    pub kill_marker: f32,
    pub head_marker: f32,
    /// Glowing green xenomorph acid instead of red blood (LV-426 map).
    pub acid_blood: bool,
    /// Light of the last explosion: place and strength.
    blast: (Vec3, f32),
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

impl Effects {
    const MAX_PARTICLES: usize = 650;
    const MAX_TRACERS: usize = 320;
    const MAX_DECALS: usize = 256;
    const MAX_GPU_BURSTS: usize = 32;

    pub fn new() -> Self {
        Self {
            tracers: Vec::with_capacity(Self::MAX_TRACERS),
            particles: Vec::with_capacity(Self::MAX_PARTICLES),
            decals: Vec::with_capacity(Self::MAX_DECALS),
            gpu_bursts: Vec::with_capacity(Self::MAX_GPU_BURSTS),
            damage_vignette: 0.0,
            dazzle: 0.0,
            damage_dir: Vec2::ZERO,
            damage_dir_timer: 0.0,
            hit_marker: 0.0,
            kill_marker: 0.0,
            head_marker: 0.0,
            acid_blood: false,
            blast: (Vec3::ZERO, 0.0),
        }
    }

    pub fn reset(&mut self) {
        self.tracers.clear();
        self.particles.clear();
        self.decals.clear();
        self.gpu_bursts.clear();
        self.damage_vignette = 0.0;
        self.dazzle = 0.0;
        self.damage_dir = Vec2::ZERO;
        self.damage_dir_timer = 0.0;
        self.hit_marker = 0.0;
        self.kill_marker = 0.0;
        self.head_marker = 0.0;
    }

    pub fn trigger_damage(&mut self, strength: f32) {
        self.damage_vignette = (self.damage_vignette + strength).min(1.0);
    }

    pub fn trigger_damage_from(&mut self, strength: f32, toward_source_xz: Vec2) {
        self.trigger_damage(strength);
        if toward_source_xz.length_squared() > 1e-4 {
            self.damage_dir = toward_source_xz.normalize();
            self.damage_dir_timer = 1.0;
        }
    }

    /// Ejects a small spinning brass casing particle to the right of the weapon.
    pub fn spawn_shell_casing(&mut self, origin: Vec3, right: Vec3) {
        let mut rng = crate::game::dice::dice();
        let vel = right * rng.gen_range(1.6..3.0)
            + Vec3::new(rng.gen_range(-0.4..0.4), rng.gen_range(1.2..2.2), rng.gen_range(-0.4..0.4));
        self.push_particle(Particle {
            pos: origin,
            vel,
            size: 0.028,
            life: 0.75,
            max_life: 0.75,
            color: [0.92, 0.74, 0.28, 1.0],
            gravity: 14.5,
            bounce: 0.42,
        });
    }

    pub fn trigger_hit_marker(&mut self, killed: bool, head: bool) {
        self.hit_marker = 1.0;
        if head {
            self.head_marker = 1.0;
        }
        if killed {
            self.kill_marker = 1.0;
        }
    }

    /// Green tracer of the garrison.
    pub fn spawn_enemy_tracer(&mut self, start: Vec3, end: Vec3) {
        self.push_tracer(start, end, [0.35, 1.0, 0.30, 2.4]);
    }

    pub fn spawn_tracer(&mut self, start: Vec3, end: Vec3, hot_hit: bool) {
        let color = if hot_hit {
            [1.0, 0.72, 0.22, 2.6]
        } else {
            [1.0, 0.88, 0.42, 2.1]
        };
        self.push_tracer(start, end, color);
    }

    fn push_tracer(&mut self, start: Vec3, end: Vec3, color: [f32; 4]) {
        let life = (start.distance(end) / BULLET_SPEED).max(0.02);
        let tracer = Tracer {
            start,
            end,
            life,
            max_life: life,
            color,
        };
        if self.tracers.len() < Self::MAX_TRACERS {
            self.tracers.push(tracer);
        } else if let Some(oldest) = self.tracers.iter_mut().min_by(|a, b| a.life.total_cmp(&b.life)) {
            // The one closest to its end.
            *oldest = tracer;
        }
    }

    pub fn spawn_muzzle_flash(&mut self, muzzle_pos: Vec3, dir_xz: Vec2) {
        let mut rng = crate::game::dice::dice();
        let fwd = Vec3::new(dir_xz.x, 0.0, dir_xz.y);
        for _ in 0..4 {
            let spread = Vec3::new(
                rng.gen_range(-2.2..2.2),
                rng.gen_range(-1.2..2.0),
                rng.gen_range(-2.2..2.2),
            );
            self.push_particle(Particle {
                pos: muzzle_pos,
                vel: fwd * rng.gen_range(5.0..11.0) + spread,
                size: rng.gen_range(0.06..0.13),
                life: rng.gen_range(0.04..0.085),
                max_life: 0.085,
                color: [1.0, rng.gen_range(0.55..0.92), 0.18, 2.2],
                gravity: 2.0,
                bounce: 0.0,
            });
        }
    }

    pub fn spawn_flame_jet(&mut self, origin: Vec3, dir_3d: Vec3) {
        let mut rng = crate::game::dice::dice();
        let fwd = dir_3d.normalize_or(Vec3::Z);
        let ref_up = if fwd.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let right = fwd.cross(ref_up).normalize_or(Vec3::X);
        let up = right.cross(fwd).normalize_or(Vec3::Y);

        for _ in 0..5 {
            let cone_r = rng.gen_range(-0.19..0.19);
            let cone_u = rng.gen_range(-0.16..0.16);
            let jet_dir = (fwd + right * cone_r + up * cone_u).normalize_or(fwd);
            let speed = rng.gen_range(10.5..17.5);
            let max_life = rng.gen_range(0.24..0.46);
            let g = rng.gen_range(0.32..0.88);
            let b = if g > 0.65 {
                rng.gen_range(0.14..0.28)
            } else {
                rng.gen_range(0.03..0.12)
            };
            self.push_particle(Particle {
                pos: origin + jet_dir * rng.gen_range(0.0..0.28),
                vel: jet_dir * speed,
                size: rng.gen_range(0.14..0.24),
                life: max_life,
                max_life,
                color: [1.0, g, b, 2.8],
                // Negative gravity gives thermal buoyancy so flames lift slightly and expand.
                gravity: rng.gen_range(-4.5..-2.0),
                bounce: 0.0,
            });
        }
    }

    /// Blood of hostiles: acid on the maps with xenomorphs.
    pub fn spawn_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
        self.splash(pos, impact_dir_xz, is_kill, self.acid_blood);
    }

    pub fn spawn_human_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
        self.splash(pos, impact_dir_xz, is_kill, false);
    }

    fn push_decal(&mut self, decal: Decal, life: f32) {
        let entry = TimedDecal { decal, life, max_life: life.max(0.5) };
        if self.decals.len() < Self::MAX_DECALS {
            self.decals.push(entry);
        } else if let Some(oldest) = self.decals.iter_mut().min_by(|a, b| a.life.total_cmp(&b.life)) {
            *oldest = entry;
        }
    }

    fn push_gpu_burst(&mut self, burst: ParticleBurst) {
        if self.gpu_bursts.len() < Self::MAX_GPU_BURSTS {
            self.gpu_bursts.push(burst);
        }
    }

    fn splash(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool, acid: bool) {
        let mut rng = crate::game::dice::dice();
        let count = if is_kill { 16 } else { 7 };
        let base_dir = Vec3::new(impact_dir_xz.x, 0.25, impact_dir_xz.y);
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 2.6 {
            self.push_decal(
                Decal {
                    pos: Vec3::new(pos.x, gy + 0.02, pos.z),
                    normal: Vec3::Y,
                    radius: if is_kill { rng.gen_range(0.55..0.95) } else { rng.gen_range(0.28..0.48) },
                    rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                    kind: if acid { DecalKind::Acid } else { DecalKind::Blood },
                    color: if acid { [0.38, 1.0, 0.14, 0.92] } else { [0.42, 0.025, 0.025, 0.90] },
                },
                32.0,
            );
        }

        for _ in 0..count {
            let vel = base_dir * rng.gen_range(2.0..7.5)
                + Vec3::new(
                    rng.gen_range(-3.5..3.5),
                    rng.gen_range(1.2..5.5),
                    rng.gen_range(-3.5..3.5),
                );
            let dark = rng.gen_range(0.45..1.0);
            let max_life = rng.gen_range(0.32..0.78);
            self.push_particle(Particle {
                pos,
                vel,
                size: rng.gen_range(0.07..if is_kill { 0.19 } else { 0.14 }),
                life: max_life,
                max_life,
                color: if acid {
                    // HDR alpha > 1.0 => emissive acid that blooms in PHOTOREAL mode
                    [0.42 * dark, 1.0 * dark, 0.12 * dark, 1.7]
                } else {
                    [0.68 * dark, 0.04 * dark, 0.04 * dark, 1.0]
                },
                gravity: 16.5,
                bounce: 0.22,
            });
        }
    }

    /// A drop that falls from something in the air.
    pub fn spawn_drop(&mut self, pos: Vec3, vel: Vec3, blood: [f32; 3]) {
        let color = blood.map(|c| (c * 3.2).min(1.0));
        self.push_particle(Particle { pos, vel, size: 0.07, life: 0.5, max_life: 0.5, color: [color[0], color[1], color[2], 1.0], gravity: 14.0, bounce: 0.1 });
    }

    /// Impact feedback: oil-and-sparks for machines, blood for organics.
    pub fn spawn_hit(&mut self, pos: Vec3, dir_xz: Vec2, is_kill: bool, machine: bool) {
        if machine {
            self.spawn_sparks(pos, -dir_xz, if is_kill { 18 } else { 8 });
        } else {
            self.spawn_blood(pos, dir_xz, is_kill);
        }
    }

    /// A pane of glass falls in pieces; `sides` go from its middle to its edges.
    pub fn spawn_shards(&mut self, mid: Vec3, sides: [Vec3; 2]) {
        let mut rng = crate::game::dice::dice();
        let out = sides[0].cross(sides[1]).normalize_or(Vec3::Z);
        let area = sides[0].length() * sides[1].length() * 4.0;
        for _ in 0..(24.0 + area * 45.0).min(80.0) as usize {
            let max_life = rng.gen_range(0.7..1.5);
            let k = rng.gen_range(0.75..1.25);
            self.push_particle(Particle {
                pos: mid + sides[0] * rng.gen_range(-0.95..0.95) + sides[1] * rng.gen_range(-0.95..0.95),
                vel: out * rng.gen_range(-1.6..1.6) + Vec3::new(rng.gen_range(-0.7..0.7), rng.gen_range(-0.5..1.2), rng.gen_range(-0.7..0.7)),
                size: rng.gen_range(0.012..0.045),
                life: max_life,
                max_life,
                color: [0.74 * k, 0.88 * k, 0.86 * k, 0.9],
                gravity: 9.8,
                bounce: 0.25,
            });
        }
    }

    pub fn spawn_sparks(&mut self, pos: Vec3, out_dir_xz: Vec2, count: usize) {
        let mut rng = crate::game::dice::dice();
        let base = Vec3::new(out_dir_xz.x, 0.45, out_dir_xz.y);
        self.push_decal(
            Decal {
                pos,
                normal: Vec3::new(out_dir_xz.x, 0.35, out_dir_xz.y).normalize_or(Vec3::Y),
                radius: rng.gen_range(0.10..0.19),
                rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                kind: DecalKind::BulletHole,
                color: [0.35, 0.33, 0.30, 0.85],
            },
            22.0,
        );
        self.push_gpu_burst(ParticleBurst {
            pos,
            vel: base * 4.5,
            spread: 4.8,
            count: (count as u32 * 2).clamp(6, 36),
            color: [1.8, 1.15, 0.32, 0.95],
            size: 0.045,
            lifetime: 0.55,
            gravity: 14.5,
            bounce: 0.58,
        });
        for _ in 0..count {
            let vel = base * rng.gen_range(2.5..8.0)
                + Vec3::new(
                    rng.gen_range(-4.0..4.0),
                    rng.gen_range(1.5..6.0),
                    rng.gen_range(-4.0..4.0),
                );
            let max_life = rng.gen_range(0.16..0.38);
            let bright = rng.gen_bool(0.65);
            let color = if bright {
                [1.0, rng.gen_range(0.68..0.95), 0.25, 2.3]
            } else {
                [0.58, 0.54, 0.46, 1.0]
            };
            self.push_particle(Particle {
                pos,
                vel,
                size: if bright {
                    rng.gen_range(0.05..0.09)
                } else {
                    rng.gen_range(0.08..0.14)
                },
                life: max_life,
                max_life,
                color,
                gravity: 18.0,
                bounce: 0.45,
            });
        }
    }

    pub fn spawn_smoke(&mut self, pos: Vec3, size: f32) {
        let mut rng = crate::game::dice::dice();
        let life = rng.gen_range(0.35..0.75);
        let g = rng.gen_range(0.34..0.52);
        self.push_particle(Particle {
            pos,
            vel: Vec3::new(rng.gen_range(-0.5..0.5), rng.gen_range(0.2..0.9), rng.gen_range(-0.5..0.5)),
            size: size * rng.gen_range(0.8..1.4),
            life,
            max_life: life,
            color: [g, g, g * 1.02, 0.8],
            gravity: -0.8,
            bounce: 0.0,
        });
    }

    /// Fireball, shrapnel and smoke.
    pub fn spawn_explosion(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        self.blast = (pos, 1.0);
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 3.5 {
            self.push_decal(
                Decal {
                    pos: Vec3::new(pos.x, gy + 0.03, pos.z),
                    normal: Vec3::Y,
                    radius: rng.gen_range(1.6..2.4),
                    rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                    kind: DecalKind::Crater,
                    color: [0.18, 0.16, 0.14, 0.95],
                },
                55.0,
            );
        }
        self.push_gpu_burst(ParticleBurst {
            pos: pos + Vec3::Y * 0.25,
            vel: Vec3::new(0.0, 5.5, 0.0),
            spread: 7.5,
            count: 48,
            color: [2.4, 1.1, 0.22, 0.98],
            size: 0.065,
            lifetime: 1.1,
            gravity: 12.0,
            bounce: 0.52,
        });
        for _ in 0..26 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-0.1..1.0), rng.gen_range(-1.0..1.0)).normalize_or(Vec3::Y);
            let life = rng.gen_range(0.18..0.45);
            self.push_particle(Particle {
                pos: pos + dir * 0.2,
                vel: dir * rng.gen_range(3.0..11.0),
                size: rng.gen_range(0.22..0.50),
                life,
                max_life: life,
                color: [1.0, rng.gen_range(0.32..0.78), 0.10, 2.8],
                gravity: -1.5,
                bounce: 0.0,
            });
        }
        for _ in 0..14 {
            self.spawn_smoke(pos + Vec3::new(rng.gen_range(-1.2..1.2), rng.gen_range(0.1..1.4), rng.gen_range(-1.2..1.2)), 0.42);
        }
        self.spawn_sparks(pos, Vec2::ZERO, 12);
    }

    /// Where a bolt of plasma lands.
    pub fn spawn_plasma(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        self.push_decal(
            Decal {
                pos,
                normal: Vec3::Y,
                radius: 0.55,
                rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                kind: DecalKind::Scorch,
                color: [0.22, 0.55, 0.95, 0.85],
            },
            24.0,
        );
        self.push_gpu_burst(ParticleBurst {
            pos,
            vel: Vec3::Y * 2.5,
            spread: 5.2,
            count: 24,
            color: [0.35, 1.6, 2.6, 0.95],
            size: 0.05,
            lifetime: 0.55,
            gravity: 9.0,
            bounce: 0.55,
        });
        for _ in 0..14 {
            let life = rng.gen_range(0.14..0.36);
            self.push_particle(Particle {
                pos,
                vel: Vec3::new(rng.gen_range(-6.0..6.0), rng.gen_range(-0.5..6.5), rng.gen_range(-6.0..6.0)),
                size: rng.gen_range(0.05..0.13),
                life,
                max_life: life,
                color: [0.20, rng.gen_range(0.65..0.95), 1.0, 2.8],
                gravity: 7.0,
                bounce: 0.3,
            });
        }
    }

    /// A bullet that reached the ground.
    pub fn spawn_dirt(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        self.push_decal(
            Decal {
                pos: pos + Vec3::Y * 0.02,
                normal: Vec3::Y,
                radius: rng.gen_range(0.11..0.18),
                rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                kind: DecalKind::BulletHole,
                color: [0.32, 0.28, 0.22, 0.80],
            },
            20.0,
        );
        for _ in 0..4 {
            let life = rng.gen_range(0.18..0.40);
            self.push_particle(Particle {
                pos: pos + Vec3::Y * 0.05,
                vel: Vec3::new(rng.gen_range(-0.9..0.9), rng.gen_range(1.4..3.8), rng.gen_range(-0.9..0.9)),
                size: rng.gen_range(0.06..0.13),
                life,
                max_life: life,
                color: [0.50, 0.45, 0.36, 0.85],
                gravity: 9.0,
                bounce: 0.0,
            });
        }
    }

    pub fn spawn_dash_dust(&mut self, pos_xz: Vec2, move_dir_xz: Vec2) {
        let mut rng = crate::game::dice::dice();
        let y = terrain_height(pos_xz.x, pos_xz.y) + 0.12;
        for _ in 0..6 {
            let max_life = rng.gen_range(0.22..0.42);
            self.push_particle(Particle {
                pos: Vec3::new(
                    pos_xz.x + rng.gen_range(-0.25..0.25),
                    y,
                    pos_xz.y + rng.gen_range(-0.25..0.25),
                ),
                vel: Vec3::new(
                    -move_dir_xz.x * rng.gen_range(1.0..3.5) + rng.gen_range(-1.4..1.4),
                    rng.gen_range(0.8..2.6),
                    -move_dir_xz.y * rng.gen_range(1.0..3.5) + rng.gen_range(-1.4..1.4),
                ),
                size: rng.gen_range(0.14..0.26),
                life: max_life,
                max_life,
                color: [0.56, 0.52, 0.42, 0.85],
                gravity: 3.5,
                bounce: 0.1,
            });
        }
    }

    /// Snow carried by the wind around `center`. The flakes land or fade in two seconds.
    pub fn blow_snow(&mut self, center: Vec3) {
        // Leaves most of the particles to the fight.
        if self.particles.len() > Self::MAX_PARTICLES / 2 {
            return;
        }
        let mut rng = crate::game::dice::dice();
        for _ in 0..2 {
            let mut around = |r: f32| rng.gen_range(-r..r);
            let pos = center + Vec3::new(around(16.0) - 6.0, 5.0 + around(4.0), around(16.0));
            let vel = Vec3::new(7.0 + around(1.5), -2.4 + around(0.6), 1.5 + around(1.0));
            self.push_particle(Particle { pos, vel, size: 0.045, life: 2.0, max_life: 2.0, color: [0.92, 0.95, 1.0, 0.9], gravity: 0.0, bounce: 0.0 });
        }
    }

    /// Water thrown up by a hull or a rotor.
    pub fn spawn_spray(&mut self, pos: Vec3, vel: Vec3, size: f32) {
        let mut rng = crate::game::dice::dice();
        for _ in 0..2 {
            let mut around = || rng.gen_range(-0.5..0.5_f32);
            let (jitter, kick) = (Vec3::new(around(), 0.0, around()) * size, Vec3::new(around(), around(), around()) * 1.6);
            let max_life = 0.55 + 0.3 * around();
            self.push_particle(Particle { pos: pos + jitter, vel: vel + kick, size: size * 0.42, life: max_life, max_life, color: [0.82, 0.90, 0.94, 0.8], gravity: 6.0, bounce: 0.0 });
        }
    }

    fn push_particle(&mut self, p: Particle) {
        if self.particles.len() >= Self::MAX_PARTICLES {
            self.particles.swap_remove(0);
        }
        self.particles.push(p);
    }

    pub fn update(&mut self, dt: f32) {
        let ceiling = terrain_ceiling();
        self.blast.1 = (self.blast.1 - dt * 3.2).max(0.0);
        self.damage_vignette = (self.damage_vignette - dt * 1.9).max(0.0);
        self.dazzle = (self.dazzle - dt).max(0.0);
        self.damage_dir_timer = (self.damage_dir_timer - dt * 1.4).max(0.0);
        self.hit_marker = (self.hit_marker - dt * 7.0).max(0.0);
        self.kill_marker = (self.kill_marker - dt * 4.5).max(0.0);
        self.head_marker = (self.head_marker - dt * 1.8).max(0.0);

        // Draw order does not matter, so the dead are swap-removed. The element moved
        // into slot `i` has not been stepped yet and is handled next.
        let mut i = 0;
        while i < self.decals.len() {
            self.decals[i].life -= dt;
            if self.decals[i].life > 0.0 {
                i += 1;
            } else {
                self.decals.swap_remove(i);
            }
        }

        let mut i = 0;
        while i < self.tracers.len() {
            self.tracers[i].life -= dt;
            if self.tracers[i].life > 0.0 {
                i += 1;
            } else {
                self.tracers.swap_remove(i);
            }
        }

        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
                continue;
            }
            i += 1;
            p.vel.y -= p.gravity * dt;
            p.pos += p.vel * dt;

            let rest = p.size * 0.4;
            // Nothing this high can touch the ground.
            if p.pos.y >= ceiling + rest {
                continue;
            }
            let ground = terrain_height(p.pos.x, p.pos.z) + rest;
            if p.pos.y < ground {
                p.pos.y = ground;
                if p.bounce > 0.0 && p.vel.y.abs() > 0.8 {
                    p.vel.y = -p.vel.y * p.bounce;
                    p.vel.x *= 0.65;
                    p.vel.z *= 0.65;
                } else {
                    p.vel = Vec3::ZERO;
                }
            }
        }
    }

    pub fn render(&mut self, renderer: &mut Renderer) {
        for d in &self.decals {
            let fade = (d.life / (d.max_life * 0.22).max(0.5)).clamp(0.0, 1.0);
            let mut dec = d.decal;
            dec.color[3] *= fade;
            renderer.push_decal(dec);
        }
        for b in self.gpu_bursts.drain(..) {
            renderer.push_particle_burst(b);
        }
        renderer.push_point_light(self.blast.0 + Vec3::Y * 0.6, 14.0, [1.0, 0.58, 0.24], 4.5 * self.blast.1);
        if self.blast.1 > 0.01 {
            renderer.push_heat_source(self.blast.0 + Vec3::Y * 0.8, 8.5, 1.5 * self.blast.1);
        }
        // Rounds in flight
        for t in &self.tracers {
            let delta = t.end - t.start;
            let len = delta.length();
            if len < 0.05 {
                continue;
            }
            let dir = delta / len;
            let pos = t.start + delta * (1.0 - (t.life / t.max_life).clamp(0.0, 1.0));
            // Seen from far away they grow a little, or they would flicker between pixels.
            let far = 1.0 + pos.distance(renderer.camera_pos()) * 0.010;
            // Tracer mesh spans -0.9..+0.9 along Z with base radius ~0.046.
            let model = Mat4::from_scale_rotation_translation(Vec3::new(0.62 * far, 0.62 * far, BULLET_LEN / 1.8), Quat::from_rotation_arc(Vec3::Z, dir), pos);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(model, t.color), pos, BULLET_LEN + far);
        }

        // Particles (blood, concrete sparks, dust, muzzle flecks, flames)
        for p in &self.particles {
            let frac = (p.life / p.max_life).clamp(0.0, 1.0);
            let s = if p.gravity < 0.0 {
                // Buoyant flame particles expand gently as they shoot forward.
                p.size * (0.75 + (1.0 - frac) * 1.55)
            } else {
                p.size * (0.45 + 0.55 * frac)
            };
            let model = Mat4::from_scale_rotation_translation(Vec3::splat(s), Quat::IDENTITY, p.pos);
            let col = if p.color[3] > 1.0 {
                [p.color[0], p.color[1], p.color[2], 1.1 + (p.color[3] - 1.0) * frac]
            } else {
                [p.color[0], p.color[1], p.color[2], p.color[3] * frac]
            };
            renderer.submit(
                MeshId::Particle,
                InstanceRaw::new(model, col),
                p.pos,
                s + 0.25,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// Health, breath, weapon and belongings.
    fn status_card(&self, r: &mut Renderer, player: &Player, squad: u32, hp: f32, brief: bool, display: super::hud::Display, chest: Option<Vec2>) {
        use super::hud::Display;
        let aspect = r.hud_aspect();
        let (x, w) = (0.012, 0.213);
        let (left, inner) = (x + 0.011, w - 0.022);
        let loadout = &player.inventory.loadout;
        let armor = loadout.armor.map_or(0.0, |_| 0.022);
        let tool = loadout.active_tool.map_or(0.0, |_| 0.022);
        let mut y = 0.016;
        let wrist = !brief && display == Display::Wrist;
        let height = if brief { 0.050 } else if wrist { 0.210 + tool } else { 0.133 };
        let glass = [x, y, w, height + armor];
        let tint = match display {
            Display::Wrist => ui::hex(0x224447,0.95),
            Display::Suit => ui::hex(0x383469,0.93),
            Display::Tactical => ui::hex(0x17213D,0.94),
        };
        r.submit_hud_round(glass,0.023,tint,ui::fade(ui::DARK,0.94));
        r.submit_hud_ring(glass,0.023,ui::fade(ui::CYAN,0.42));
        if !brief {
            let label = match display {
                Display::Tactical => "TACTICAL",
                Display::Suit => "SUIT",
                Display::Wrist => "WRIST",
            };
            ui::text(r, label, left, y + 0.010, 0.014, ui::CYAN);
            ui::right(r, "F8", left + inner, y + 0.010, 0.014, ui::DIM);
            y += 0.025;
        }
        y += 0.012;

        let mut text = StackText::<64>::new();
        let long = inner - 0.052;
        let hurt = if hp > 0.55 { ui::GREEN } else if hp > 0.25 { ui::AMBER } else { ui::RED };
        let icon = |r: &mut Renderer, icon, y: f32, color| r.submit_hud_icon(icon, [left, y - 0.001, 0.018 / aspect, 0.018], color);
        icon(r, Icon::Heart, y, hurt);
        ui::segments(r, [left + 0.017, y + 0.003, long, 0.011], 10, hp, hurt);
        let _ = write!(text, "{:.0}", player.hp.max(0.0).ceil());
        ui::right(r, text.as_str(), left + inner, y - 0.001, 0.0190, ui::INK);
        y += 0.022;
        if let Some((_, left_of_it)) = loadout.armor {
            icon(r, Icon::Shield, y, ui::CYAN);
            ui::bar(r, [left + 0.017, y + 0.004, long, 0.008], loadout.armor_ratio(), ui::CYAN);
            text.clear();
            let _ = write!(text, "{left_of_it:.0}");
            ui::right(r, text.as_str(), left + inner, y, 0.0165, ui::CYAN);
            y += armor;
        }
        // Red until there is enough breath to sprint again
        let breath = (player.breath.left / player.max_stamina).clamp(0.0, 1.0);
        ui::bar(r, [left + 0.017, y, long * 0.76, 0.005], breath, if player.breath.spent { ui::RED } else { ui::INK });
        let dash = 1.0 - (player.dash_cooldown / Player::DASH_COOLDOWN).clamp(0.0, 1.0);
        ui::bar(r, [left + 0.017 + long * 0.79, y, long * 0.21, 0.005], dash, if dash > 0.999 { ui::AMBER } else { ui::FAINT });
        if brief {
            return;
        }

        // Keep resources with vitals when the weapon moves to a separate instrument.
        let resources_y = y + 0.014;
        let projected = display.projection(chest, w);
        // The command shortcuts start at y = 0.84, even without a squad.
        let origin = projected.unwrap_or(Vec2::new(x, 0.745 - tool));
        let left = if wrist {
            y += 0.021;
            left
        } else {
            y = origin.y + 0.012;
            let weapon = [origin.x, origin.y, w, 0.079 + tool];
            r.submit_hud_round(weapon,0.020,tint,ui::fade(ui::DARK,0.95));
            r.submit_hud_ring(weapon,0.020,ui::fade(ui::CYAN,0.48));
            if projected.is_some() {
                r.submit_hud_rect(origin.x - 0.021, origin.y + 0.034, 0.021, 0.003, ui::CYAN);
                r.submit_hud_rect(origin.x, origin.y, 0.002, 0.079 + tool, ui::CYAN);
            }
            origin.x + 0.011
        };
        let few = player.ammo <= (player.max_ammo / 5).max(3).min(player.max_ammo);
        text.clear();
        let _ = write!(text, "{}", player.ammo);
        let big = ui::width(r, text.as_str(), 0.034);
        text.clear();
        let _ = write!(text, "/{}", player.max_ammo);
        let small = ui::width(r, text.as_str(), 0.0170);
        ui::right(r, text.as_str(), left + inner, y + 0.0145, 0.0170, ui::DIM);
        text.clear();
        let _ = write!(text, "{}", player.ammo);
        ui::text(r, text.as_str(), left + inner - small - big - 0.002, y, 0.034, if few { ui::RED } else { ui::INK });
        let room = inner - small - big - 0.012;
        ui::text_in(r, player.inventory.active_stats().name, left, y, room, 0.0180, ui::INK);
        text.clear();
        let _ = match player.inventory.mags() {
            _ if player.is_reloading() => write!(text, "RELOADING"),
            _ if player.holding_breath => write!(text, "STEADY"),
            0 => write!(text, "{}  NO MAGS", player.fire_mode.label()),
            n => write!(text, "{}  +{n} MAGS", player.fire_mode.label()),
        };
        ui::text_in(r, text.as_str(), left, y + 0.0235, room, 0.0135, if player.is_reloading() { ui::AMBER } else { ui::DIM });
        y += 0.046;
        if player.is_reloading() {
            ui::bar(r, [left, y, inner, 0.008], player.reload_progress(), ui::AMBER);
        } else if (1..=32).contains(&player.max_ammo) {
            let step = inner / player.max_ammo as f32;
            for i in 0..player.max_ammo {
                let color = if i >= player.ammo { ui::fade(ui::FAINT, 0.35) } else if few { ui::RED } else { ui::AMBER };
                r.submit_hud_rect(left + i as f32 * step, y, step - (step * 0.28).min(0.0018), 0.008, color);
            }
        } else {
            ui::bar(r, [left, y, inner, 0.008], player.ammo as f32 / player.max_ammo.max(1) as f32, if few { ui::RED } else { ui::AMBER });
        }
        y += 0.019;
        if let Some(tool) = loadout.active_tool {
            text.clear();
            let _ = write!(text, "TOOL: {} (LMB/E)", tool.short());
            ui::text(r, text.as_str(), left, y, 0.0145, ui::CYAN);
            y += 0.022;
        }

        // Belongings
        let left = x + 0.011;
        if !wrist {
            y = resources_y;
        }
        ui::line(r, left, y, inner);
        y += 0.011;
        let thrown = match player.ready {
            ItemKind::Smoke => "SMOKE",
            ItemKind::Stun => "STUN",
            _ => "GRENADES",
        };
        let each = [
            ("GOLD", player.gold, ui::AMBER),
            ("SQUAD", squad, ui::GREEN),
            (thrown, player.inventory.pack.count(player.ready), ui::INK),
            ("LEVEL", player.level, ui::CYAN),
        ];
        for (k, (name, value, color)) in each.into_iter().enumerate() {
            let middle = left + inner * (k as f32 + 0.5) / 4.0;
            text.clear();
            let _ = write!(text, "{value}");
            ui::center(r, text.as_str(), middle, y, 0.0185, color);
            // Narrow screens have less room for a name
            let size = 0.013f32.min(0.013 * (inner * 0.25 - 0.003) / ui::width(r, name, 0.013));
            ui::center(r, name, middle, y + 0.0245, size, ui::DIM);
        }
        let share = player.xp as f32 / player.xp_to_next.max(1) as f32;
        ui::bar(r, [left + inner * 0.77, y + 0.0400, inner * 0.21, 0.003], share, ui::CYAN);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_hud(
        &self,
        renderer: &mut Renderer,
        display: super::hud::Display,
        camera: &TacticalCamera,
        player: &Player,
        zombies: &ZombieManager,
        allies: &AllyManager,
        mouse_pos: Vec2,
        screen_w: f32,
        screen_h: f32,
        menu_open: bool,
    ) {
        let aspect = (screen_w / screen_h.max(1.0)).max(0.5);

        // 1. World-space mini health bars above damaged alive zombies
        zombies.for_each_damaged(|head_pos, ratio| {
            let Some(uv) = camera.world_to_screen01(head_pos) else {
                return;
            };
            if !(0.0..=1.0).contains(&uv.x) || !(0.0..=1.0).contains(&uv.y) {
                return;
            }
            let w = 0.028;
            let h = 0.0055;
            renderer.submit_hud_rect(
                uv.x - w * 0.5 - 0.001,
                uv.y - h * 0.5 - 0.001,
                w + 0.002,
                h + 0.002,
                [0.05, 0.05, 0.05, 0.78],
            );
            renderer.submit_hud_rect(
                uv.x - w * 0.5,
                uv.y - h * 0.5,
                w * ratio,
                h,
                [0.92, 0.20, 0.16, 0.92],
            );
        });

        // 1b. World-space green mini health bars above damaged allies
        allies.for_each_damaged(|head_pos, ratio, vital| {
            let Some(uv) = camera.world_to_screen01(head_pos) else {
                return;
            };
            if !(0.0..=1.0).contains(&uv.x) || !(0.0..=1.0).contains(&uv.y) {
                return;
            }
            let w = 0.028;
            let h = 0.0055;
            renderer.submit_hud_rect(
                uv.x - w * 0.5 - 0.001,
                uv.y - h * 0.5 - 0.001,
                w + 0.002,
                h + 0.002,
                [0.04, 0.06, 0.04, 0.78],
            );
            renderer.submit_hud_rect(
                uv.x - w * 0.5,
                uv.y - h * 0.5,
                w * ratio.clamp(0.0, 1.0),
                h,
                if vital == Vital::Up { [0.26, 0.88, 0.36, 0.94] } else { [0.98, 0.66, 0.16, 0.96] },
            );
            if let Vital::Down(left) | Vital::Arrest(left) = vital {
                // Red cross, white when the heart stopped, and the seconds left.
                let cross = if matches!(vital, Vital::Arrest(_)) { [0.96, 0.96, 1.0, 0.95] } else { [1.0, 0.16, 0.12, 0.95] };
                let (s, y) = (0.020, uv.y - 0.026);
                renderer.submit_hud_rect(uv.x - s * 0.5 / aspect, y - s * 0.17, s / aspect, s * 0.34, cross);
                renderer.submit_hud_rect(uv.x - s * 0.17 / aspect, y - s * 0.5, s * 0.34 / aspect, s, cross);
                let mut t = StackText::<8>::new();
                let _ = write!(t, "{left:.0}");
                draw_text(renderer, t.as_str(), uv.x + s * 0.8 / aspect, y - 0.007, 0.010 / aspect, 0.014, [1.0, 0.86, 0.62, 0.95]);
            }
        });

        // 2. Status of the player, top left
        let hp_ratio = (player.hp / player.max_hp).clamp(0.0, 1.0);
        let chest = if display == super::hud::Display::Suit && !camera.is_fps()
            && !camera.is_command() && player.alive && !player.riding
        {
            camera.world_to_screen01(player.world_pos().lerp(player.eye_world_pos(), 0.72))
        } else {
            None
        };
        self.status_card(renderer, player, allies.count(), hp_ratio, menu_open, display, chest);
        if !menu_open {
            // Command view RTS squad roster strip (bottom, above key hints)
            if camera.is_command() && !allies.allies.is_empty() {
                let shown = allies.allies.len().min(12);
                let card_w = 0.068;
                let gap = 0.005;
                let total_w = shown as f32 * card_w + (shown.saturating_sub(1)) as f32 * gap;
                let start_x = 0.5 - total_w * 0.5;
                let card_y = 0.885;
                let card_h = 0.056;
                let ch = 0.0125;
                let cw = (ch * 5.2 / 7.0) / aspect;
                for (k, a) in allies.allies.iter().take(shown).enumerate() {
                    let x = start_x + k as f32 * (card_w + gap);
                    let rect = [x, card_y, card_w, card_h];
                    ui::plate(renderer, rect, 1.0);
                    if a.selected || !a.is_up() {
                        let color = if a.is_up() { ui::GREEN } else { ui::RED };
                        renderer.submit_hud_round(rect, ui::R_SMALL, ui::fade(color, 0.20), ui::fade(color, 0.08));
                        renderer.submit_hud_ring(rect, ui::R_SMALL, ui::fade(color, 0.85));
                    }
                    let role = match a.role {
                        crate::game::allies::Role::Rifleman => "RFL",
                        crate::game::allies::Role::Smg => "SMG",
                        crate::game::allies::Role::Gunner => "MG",
                        crate::game::allies::Role::Medic => "MED",
                    };
                    let state = if !a.is_up() {
                        "DWN"
                    } else if a.reload > 0.0 {
                        "RLD"
                    } else if a.brain.supporting {
                        "SUP"
                    } else if a.brain.hold {
                        "STAY"
                    } else if a.brain.goal == crate::game::squad::Goal::Advance {
                        "ADV"
                    } else if a.sights > 0.5 {
                        "AIM"
                    } else if a.brain.goal == crate::game::squad::Goal::Cover {
                        "COV"
                    } else {
                        "HIP"
                    };
                    let mut tag = StackText::<16>::new();
                    let _ = write!(tag, "{role} {state}");
                    draw_text(renderer, tag.as_str(), x + 0.003, card_y + 0.006, cw, ch, [0.92, 0.95, 0.88, 0.95]);
                    let mut sub = StackText::<16>::new();
                    if a.roe != crate::game::allies::Roe::Hold {
                        let _ = write!(sub, "{} ", a.fire_posture.label().get(..3).unwrap_or("AUT"));
                    }
                    let _ = write!(sub, "{}", a.roe.label());
                    draw_text(renderer, sub.as_str(), x + 0.003, card_y + 0.025, (cw * 0.94).min(0.0048), ch * 0.94, [0.68, 0.84, 0.78, 0.9]);
                    let hp = (a.hp / a.max_hp.max(1.0)).clamp(0.0, 1.0);
                    let color = if !a.is_up() { ui::RED } else if hp > 0.5 { ui::GREEN } else { ui::AMBER };
                    ui::bar(renderer, [x + 0.004, card_y + card_h - 0.012, card_w - 0.008, 0.006], hp, color);
                }
            }

            // What the keys do, at the bottom
            if camera.is_command() {
                let list = [("V", "EXIT"), ("LMB", "SELECT"), ("RMB", "MOVE"), ("SHIFT+RMB", "QUEUE"), ("ALT+RMB", "ADVANCE"), ("T", "AIM/HIP"), ("R", "FIRE ORDERS"), ("H", "STAY"), ("X/Z", "STANCE")];
                ui::keys_over(renderer, &list, 0.5, 0.965, 0.0125);
            } else {
                let list = [("C", "VIEW"), ("V", "COMMAND"), ("B", "SHOP"), ("Q", "LOADOUT"), ("I", "BAG"), ("G", "GRENADE"), ("F", "MELEE"), ("X/Z", "STANCE"), ("U", "STEALTH"), ("ESC", "MENU")];
                ui::keys_over(renderer, &list, 0.5, 0.965, 0.0125);
            }
        }

        // 3. Top-right wave progress bar & wave pips (nobody attacks on the open sea)
        if !matches!(zombies.map_id, MapId::Carrier | MapId::ModelLab) {
            // The wave, or the pause before the next one
            let (w, x, y) = (0.165, 0.988 - 0.165, 0.016);
            ui::plate(renderer, [x, y, w, 0.066], 1.0);
            let mut text = StackText::<24>::new();
            let _ = write!(text, "WAVE {}", zombies.wave);
            ui::text(renderer, text.as_str(), x + 0.012, y + 0.011, 0.0190, ui::INK);
            text.clear();
            let (share, color) = if zombies.wave_pause > 0.0 {
                let _ = write!(text, "INCOMING");
                (1.0 - (zombies.wave_pause / 2.6).clamp(0.0, 1.0), ui::GREEN)
            } else {
                let left = zombies.remaining_in_wave();
                let _ = write!(text, "{left} LEFT");
                (left as f32 / zombies.total_wave_zombies.max(1) as f32, ui::RED)
            };
            ui::right(renderer, text.as_str(), x + w - 0.012, y + 0.0135, 0.0150, color);
            ui::bar(renderer, [x + 0.012, y + 0.043, w - 0.024, 0.009], share, color);
        }

        // 4. Red screen vignette on player damage (or subtle low-HP pulse)
        let low_hp_pulse = if player.alive && hp_ratio < 0.30 {
            ((1.0 - hp_ratio / 0.30) * 0.32).clamp(0.0, 0.32)
        } else {
            0.0
        };
        if self.dazzle > 0.0 {
            renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [1.0, 1.0, 0.97, (self.dazzle / 1.2).min(1.0)]);
        }
        let vig = self.damage_vignette.max(low_hp_pulse);
        if vig > 0.01 {
            // It fades toward the middle of the screen
            let deep = 0.14 + vig * 0.22;
            let wide = deep / aspect;
            let (red, none) = ([0.85, 0.05, 0.04, vig * 0.62], [0.85, 0.05, 0.04, 0.0]);
            renderer.submit_hud_gradient([0.0, 0.0, 1.0, deep], [red, red, none, none]);
            renderer.submit_hud_gradient([0.0, 1.0 - deep, 1.0, deep], [none, none, red, red]);
            renderer.submit_hud_gradient([0.0, 0.0, wide, 1.0], [red, none, red, none]);
            renderer.submit_hud_gradient([1.0 - wide, 0.0, wide, 1.0], [none, red, none, red]);
        }

        // 4b. Directional damage arc around center showing where the last hit came from
        if self.damage_dir_timer > 0.02 && player.alive {
            let cam_fwd = camera.forward_xz().normalize_or(Vec2::Y);
            let cam_right = camera.right_xz().normalize_or(Vec2::X);
            let local_x = self.damage_dir.dot(cam_right);
            let local_y = self.damage_dir.dot(cam_fwd);
            let angle = local_x.atan2(local_y);
            let r = 0.095;
            let cx = 0.5 + angle.sin() * r / aspect;
            let cy = 0.5 - angle.cos() * r;
            let a = (self.damage_dir_timer * 0.85).clamp(0.0, 0.85);
            let sz = 0.020;
            let at = [cx - sz * 0.5 / aspect, cy - sz * 0.5, sz / aspect, sz];
            renderer.submit_hud_glow(at, 0.030, [1.0, 0.16, 0.12, a * 0.6]);
            renderer.submit_hud_round(at, sz * 0.5, [1.0, 0.30, 0.22, a], [1.0, 0.12, 0.08, a]);
        }

        // 5. The end of the battle
        if !player.alive {
            if !menu_open {
                renderer.submit_hud_gradient([0.0, 0.0, 1.0, 1.0], [[0.030, 0.002, 0.002, 0.55], [0.030, 0.002, 0.002, 0.55], [0.004, 0.001, 0.001, 0.88], [0.004, 0.001, 0.001, 0.88]]);
                let size = 0.070;
                renderer.submit_hud_icon(Icon::Skull, [0.5 - size * 0.5 / aspect, 0.330, size / aspect, size], ui::RED);
                ui::center(renderer, "KILLED IN ACTION", 0.5, 0.425, 0.060, ui::INK);
                let mut text = StackText::<48>::new();
                let _ = write!(text, "WAVE {}   -   {} KILLS   -   LEVEL {}", zombies.wave, zombies.kills, player.level);
                ui::center(renderer, text.as_str(), 0.5, 0.503, 0.0200, ui::DIM);
                ui::keys_centered(renderer, &[("R", "FIGHT AGAIN"), ("ESC", "MENU")], 0.5, 0.560, 0.0170);
            }
        } else if !menu_open {
            // 6. Crisp dynamic crosshair: centered in FPS mode, at mouse cursor in 3rd-person
            let (mx, my) = if camera.is_fps() {
                (0.5, 0.5)
            } else {
                (
                    (mouse_pos.x / screen_w.max(1.0)).clamp(0.0, 1.0),
                    (mouse_pos.y / screen_h.max(1.0)).clamp(0.0, 1.0),
                )
            };
            let spread = (0.005 + player.last_spread * 0.48).clamp(0.004, 0.065);
            let len_y = 0.011;
            let len_x = len_y / aspect;
            let gap_x = spread / aspect;
            let gap_y = spread;
            let th_y = 0.0026;
            let th_x = th_y / aspect;

            let col = if self.kill_marker > 0.1 {
                [1.0, 0.26, 0.18, 0.98]
            } else if self.hit_marker > 0.1 {
                [1.0, 0.86, 0.24, 0.98]
            } else if player.is_reloading() {
                [0.95, 0.74, 0.24, 0.82]
            } else {
                [0.96, 0.98, 0.90, 0.92]
            };

            if self.head_marker > 0.02 {
                let a = self.head_marker.min(0.6) / 0.6;
                draw_text_centered(renderer, "HEADSHOT", mx, my + 0.040, 0.0085 / aspect * 1.4, 0.016, [1.0, 0.42, 0.22, a]);
            }
            // With the sights up they are the crosshair: only the dot stays.
            if player.sights > 0.6 {
                let d = 0.0040;
                renderer.submit_hud_rect(mx - d * 0.5 / aspect, my - d * 0.5, d / aspect, d, [1.0, 0.16, 0.10, 0.95]);
                return;
            }
            // Horizontal arms
            renderer.submit_hud_rect(mx - gap_x - len_x, my - th_y * 0.5, len_x, th_y, col);
            renderer.submit_hud_rect(mx + gap_x, my - th_y * 0.5, len_x, th_y, col);
            // Vertical arms
            renderer.submit_hud_rect(mx - th_x * 0.5, my - gap_y - len_y, th_x, len_y, col);
            renderer.submit_hud_rect(mx - th_x * 0.5, my + gap_y, th_x, len_y, col);
            // Center dot
            renderer.submit_hud_rect(
                mx - th_x * 0.5,
                my - th_y * 0.5,
                th_x,
                th_y,
                [1.0, 0.35, 0.20, 0.92],
            );
        }
    }
}
