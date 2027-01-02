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
use wiel_engine::types::{InstanceRaw, Sprite};
use crate::game::ids::{MapId, MeshId};
use crate::game::allies::{AllyManager, Vital};
use crate::game::player::Player;
use crate::game::ui;
use crate::game::weapons::WeaponKind;
use crate::game::zombie::{ZombieKind, ZombieManager};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FootprintSurface {
    Snow,
    Sand,
    Mud,
}

#[cfg(test)]
fn is_footprint_decal(kind: DecalKind) -> bool {
    #[cfg(feature = "local-water-optics")]
    {
        matches!(kind, DecalKind::Footprint | DecalKind::FootprintLeft | DecalKind::FootprintRight)
    }
    #[cfg(not(feature = "local-water-optics"))]
    {
        kind == DecalKind::Footprint
    }
}

/// Distinct biological/mechanical fluid type for ballistic hits, arterial sprays, and explosions.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BloodKind {
    /// Bright oxygenated crimson arterial blood (soldiers, civilians, player).
    Human,
    /// Thick dark necrotic crimson-maroon blood (zombies, infected, beasts).
    Zombie,
    /// Pressurized glowing neon-green molecular acid (xenomorphs, hive bugs, alien growths).
    AlienAcid,
    /// Dark hydraulic oil & incandescent sparks (machines, androids, walkers).
    MachineOil,
}

impl BloodKind {
    pub fn of_hostile(kind: ZombieKind, xeno: bool) -> Self {
        if kind.is_machine() {
            Self::MachineOil
        } else if kind == ZombieKind::Soldier {
            Self::Human
        } else if xeno
            || matches!(
                kind,
                ZombieKind::Scarab
                    | ZombieKind::Mantis
                    | ZombieKind::Worm
                    | ZombieKind::Squid
                    | ZombieKind::Tyrant
                    | ZombieKind::Queen
                    | ZombieKind::Amalgam
                    | ZombieKind::Sower
                    | ZombieKind::Harpy
                    | ZombieKind::Lurker
                    | ZombieKind::Sac
                    | ZombieKind::Heart
            )
        {
            Self::AlienAcid
        } else {
            Self::Zombie
        }
    }
}

/// Velocity-stretched liquid blood/acid/oil droplet (`MeshId::BloodDrop` / `MeshId::AcidDrop`).
/// Splatters into a wet ground decal on impact instead of bouncing like a pebble.
#[derive(Copy, Clone, Debug)]
struct FluidDrop {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    life: f32,
    max_life: f32,
    color: [f32; 4],
    kind: BloodKind,
    gravity: f32,
    can_decal: bool,
}

/// Delayed ghost-damage bar state for an injured hostile (zero-alloc fixed ring in `Effects`).
#[derive(Copy, Clone, Debug, Default)]
struct GhostBar {
    id: usize,
    ghost: f32,
    last_hp: f32,
    hold: f32,
    flash: f32,
    ttl: f32,
}

/// Rhythmic arterial blood spurt (Enhanced Blood Textures-style heartbeat jet after heavy/fatal hits).
#[derive(Copy, Clone, Debug)]
struct ArterialSpurt {
    pos: Vec3,
    dir: Vec3,
    age: f32,
    life: f32,
    next_pulse: f32,
    kind: BloodKind,
}

/// EBT-style screen-space blood/acid droplet splashed onto the camera lens on heavy hits or close kills.
/// Placed around the screen periphery (never blocking the center crosshair) and slowly drips downward.
#[derive(Copy, Clone, Debug)]
struct ScreenBlood {
    x: f32,
    y: f32,
    size: f32,
    age: f32,
    life: f32,
    drip_speed: f32,
    kind: BloodKind,
    seed: u32,
}

/// Blazing W40k-style superheated Melta thermal beam rendered with concentric core, sheath,
/// and expanding heat-wave rings.
#[derive(Copy, Clone, Debug)]
struct ThermalBeam {
    start: Vec3,
    end: Vec3,
    age: f32,
    life: f32,
    radius: f32,
}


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

/// Short-lived dynamic point light (and optional heat shimmer) emitted when any weapon fires.
#[derive(Copy, Clone, Debug)]
struct MuzzleLight {
    pos: Vec3,
    vel: Vec3,
    radius: f32,
    color: [f32; 3],
    intensity: f32,
    life: f32,
    max_life: f32,
    heat: f32,
}

/// Soft billowing blackbody fire, gunsmoke wisp, or additive muzzle glow (`sprite.wgsl`).
#[derive(Copy, Clone, Debug)]
struct FlameSprite {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    grow: f32,
    age: f32,
    life: f32,
    color: [f32; 3],
    /// `> 0`: seconds of blackbody fire before cooling to smoke; `< 0`: additive glow strength `-fire`.
    fire: f32,
    turn: f32,
    spin: f32,
    dense: f32,
    buoyancy: f32,
    drag: f32,
}

#[derive(Copy, Clone, Default)]
struct FoliageBlast {
    pos: Vec3,
    age: f32,
    max_age: f32,
    max_radius: f32,
    strength: f32,
}

pub struct Effects {
    pub tracers: Vec<Tracer>,
    pub particles: Vec<Particle>,
    fluid_drops: Vec<FluidDrop>,
    spurts: Vec<ArterialSpurt>,
    screen_blood: Vec<ScreenBlood>,
    ghost_bars: [GhostBar; 32],
    player_hp_ghost: f32,
    player_hp_last: f32,
    player_hp_hold: f32,
    hud_clock: f32,
    beams: Vec<ThermalBeam>,
    decals: Vec<TimedDecal>,
    gpu_bursts: Vec<ParticleBurst>,
    muzzle_lights: Vec<MuzzleLight>,
    flames: Vec<FlameSprite>,
    foliage_blasts: [FoliageBlast; 4],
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
    /// Prevailing ambient wind vector (m/s XZ) applied to rising smoke, fire, and dust plumes.
    pub wind: Vec2,
}

impl Default for Effects {
    fn default() -> Self {
        Self::new()
    }
}

impl Effects {
    const MAX_PARTICLES: usize = 650;
    const MAX_FLUID_DROPS: usize = 512;
    const MAX_SPURTS: usize = 24;
    const MAX_SCREEN_BLOOD: usize = 28;
    const MAX_BEAMS: usize = 16;
    const MAX_TRACERS: usize = 320;
    const MAX_DECALS: usize = 512;
    const MAX_GPU_BURSTS: usize = 48;
    const MAX_MUZZLE_LIGHTS: usize = 24;
    const MAX_FLAME_SPRITES: usize = 340;

    pub fn new() -> Self {
        Self {
            tracers: Vec::with_capacity(Self::MAX_TRACERS),
            particles: Vec::with_capacity(Self::MAX_PARTICLES),
            fluid_drops: Vec::with_capacity(Self::MAX_FLUID_DROPS),
            spurts: Vec::with_capacity(Self::MAX_SPURTS),
            screen_blood: Vec::with_capacity(Self::MAX_SCREEN_BLOOD),
            ghost_bars: [GhostBar::default(); 32],
            player_hp_ghost: 1.0,
            player_hp_last: 1.0,
            player_hp_hold: 0.0,
            hud_clock: 0.0,
            beams: Vec::with_capacity(Self::MAX_BEAMS),
            decals: Vec::with_capacity(Self::MAX_DECALS),
            gpu_bursts: Vec::with_capacity(Self::MAX_GPU_BURSTS),
            muzzle_lights: Vec::with_capacity(Self::MAX_MUZZLE_LIGHTS),
            flames: Vec::with_capacity(Self::MAX_FLAME_SPRITES),
            foliage_blasts: [FoliageBlast::default(); 4],
            damage_vignette: 0.0,
            dazzle: 0.0,
            damage_dir: Vec2::ZERO,
            damage_dir_timer: 0.0,
            hit_marker: 0.0,
            kill_marker: 0.0,
            head_marker: 0.0,
            acid_blood: false,
            blast: (Vec3::ZERO, 0.0),
            wind: Vec2::new(1.15, 0.45),
        }
    }

    pub fn reset(&mut self) {
        self.tracers.clear();
        self.particles.clear();
        self.fluid_drops.clear();
        self.spurts.clear();
        self.screen_blood.clear();
        self.ghost_bars = [GhostBar::default(); 32];
        self.player_hp_ghost = 1.0;
        self.player_hp_last = 1.0;
        self.player_hp_hold = 0.0;
        self.hud_clock = 0.0;
        self.beams.clear();
        self.decals.clear();
        self.gpu_bursts.clear();
        self.muzzle_lights.clear();
        self.flames.clear();
        self.foliage_blasts = [FoliageBlast::default(); 4];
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
        if strength >= 0.14 {
            let count = ((strength * 6.0).round() as usize).clamp(2, 6);
            let kind = if self.acid_blood { BloodKind::AlienAcid } else { BloodKind::Human };
            self.spawn_screen_blood(count, strength, kind);
        }
    }

    /// Splashes EBT-style organic blood/acid droplets onto the camera lens periphery.
    pub fn spawn_screen_blood(&mut self, count: usize, strength: f32, kind: BloodKind) {
        let mut rng = crate::game::dice::dice();
        let s = strength.clamp(0.2, 1.0);
        for _ in 0..count {
            // Place around the periphery (radial ring 0.28..0.48 from center so crosshair stays clear)
            let ang = rng.gen_range(0.0..std::f32::consts::TAU);
            let rad = rng.gen_range(0.28..0.48);
            let x = (0.5 + ang.cos() * rad).clamp(0.04, 0.96);
            let y = (0.5 + ang.sin() * rad * 0.92).clamp(0.05, 0.88);
            let size = rng.gen_range(0.014..0.036) * (0.7 + 0.45 * s);
            let life = rng.gen_range(2.2..3.8);
            let drop = ScreenBlood {
                x,
                y,
                size,
                age: 0.0,
                life,
                drip_speed: rng.gen_range(0.008..0.026),
                kind,
                seed: rng.gen(),
            };
            if self.screen_blood.len() >= Self::MAX_SCREEN_BLOOD {
                self.screen_blood.swap_remove(0);
            }
            self.screen_blood.push(drop);
        }
    }

    /// Starts a brief rhythmic arterial spurt at `pos` along `dir` (EBT heartbeat blood jet).
    fn spawn_arterial_spurt(&mut self, pos: Vec3, dir: Vec3, life: f32, kind: BloodKind) {
        if kind == BloodKind::MachineOil {
            return;
        }
        let spurt = ArterialSpurt {
            pos,
            dir: dir.normalize_or(Vec3::Y),
            age: 0.0,
            life: life.clamp(0.35, 0.95),
            next_pulse: 0.08,
            kind,
        };
        if self.spurts.len() >= Self::MAX_SPURTS {
            self.spurts.swap_remove(0);
        }
        self.spurts.push(spurt);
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

    /// Directed plasma bolt tracer in glowing electric cyan.
    pub fn spawn_plasma_tracer(&mut self, start: Vec3, end: Vec3) {
        self.push_tracer(start, end, [0.24, 0.90, 1.0, 2.9]);
    }

    fn push_tracer(&mut self, start: Vec3, end: Vec3, color: [f32; 4]) {
        let life = (start.distance(end) / BULLET_SPEED).max(0.02);
        self.push_streak(start, end, color, life);
    }

    fn push_streak(&mut self, start: Vec3, end: Vec3, color: [f32; 4], life: f32) {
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

    fn push_muzzle_light(&mut self, light: MuzzleLight) {
        // Spatial coalescing: rapid-fire weapons at the same barrel refresh their slot instead of starving other shooters.
        if let Some(near) = self.muzzle_lights.iter_mut().find(|l| l.pos.distance_squared(light.pos) < 0.64) {
            if light.intensity >= near.intensity {
                near.pos = light.pos;
                near.vel = light.vel;
                near.color = light.color;
            }
            near.radius = near.radius.max(light.radius);
            near.intensity = near.intensity.max(light.intensity);
            near.life = near.life.max(light.life);
            near.max_life = near.max_life.max(light.max_life);
            near.heat = near.heat.max(light.heat);
            return;
        }
        if self.muzzle_lights.len() < Self::MAX_MUZZLE_LIGHTS {
            self.muzzle_lights.push(light);
        } else if let Some(weakest) = self
            .muzzle_lights
            .iter_mut()
            .min_by(|a, b| (a.intensity * (a.life / a.max_life)).total_cmp(&(b.intensity * (b.life / b.max_life))))
        {
            *weakest = light;
        }
    }

    fn push_flame_sprite(&mut self, sprite: FlameSprite) {
        if self.flames.len() < Self::MAX_FLAME_SPRITES {
            self.flames.push(sprite);
        } else if let Some(oldest) = self
            .flames
            .iter_mut()
            .max_by(|a, b| (a.age / a.life).total_cmp(&(b.age / b.life)))
        {
            *oldest = sprite;
        }
    }

    /// Full weapon-tailored muzzle flash: dynamic point light, additive glow halo,
    /// blackbody fire-to-gunsmoke puff, incandescent sparks, heat shimmer, and launcher backblast.
    pub fn spawn_weapon_muzzle(&mut self, muzzle_pos: Vec3, dir_3d: Vec3, weapon: WeaponKind) {
        let mut rng = crate::game::dice::dice();
        let fwd = dir_3d.normalize_or(Vec3::Z);
        let ref_up = if fwd.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let right = fwd.cross(ref_up).normalize_or(Vec3::X);
        let up = right.cross(fwd).normalize_or(Vec3::Y);
        let p = weapon.muzzle_profile();

        // 1. Transient dynamic point light (illuminates nearby walls, floors, weapon, and smoke).
        self.push_muzzle_light(MuzzleLight {
            pos: muzzle_pos + fwd * 0.16,
            vel: Vec3::ZERO,
            radius: p.light_radius,
            color: p.light_color,
            intensity: p.light_intensity * rng.gen_range(0.88..1.14),
            life: p.light_life,
            max_life: p.light_life,
            heat: p.heat_shimmer,
        });

        // 2. Short-lived additive volumetric glow halo at the muzzle.
        let glow_life = (p.light_life * 0.85).clamp(0.045, 0.11);
        self.push_flame_sprite(FlameSprite {
            pos: muzzle_pos + fwd * (p.flash_size * 0.45),
            vel: fwd * 0.8,
            size: p.glow_size * rng.gen_range(0.88..1.14),
            grow: p.glow_size * 1.4,
            age: 0.0,
            life: glow_life,
            color: [p.glow_color[0] as f32 / 255.0, p.glow_color[1] as f32 / 255.0, p.glow_color[2] as f32 / 255.0],
            fire: -p.glow_strength,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 4.0,
        });

        // 3. Blackbody fire puff that rapidly cools into rising cordite gunsmoke (`sprite.wgsl`).
        if p.fire_puff_size > 0.01 {
            let puff_life = rng.gen_range(0.28..0.52) + p.smoke_alpha * 0.35;
            let shade = rng.gen_range(0.26..0.40);
            self.push_flame_sprite(FlameSprite {
                pos: muzzle_pos + fwd * (p.flash_size * 0.7),
                vel: fwd * rng.gen_range(1.8..3.6) + right * rng.gen_range(-0.35..0.35) + up * rng.gen_range(0.1..0.45),
                size: p.fire_puff_size * rng.gen_range(0.85..1.18),
                grow: p.fire_puff_size * 1.85,
                age: 0.0,
                life: puff_life,
                color: [shade, shade * 0.98, shade * 0.95],
                fire: (p.light_life * 1.15).clamp(0.05, 0.14),
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-1.4..1.4),
                dense: p.smoke_alpha,
                buoyancy: 0.95,
                drag: 3.4,
            });
        }

        // 4. Rearward rocket / recoilless backblast for Bazooka and MissileLauncher.
        if p.backblast {
            let back = -fwd;
            let vent = muzzle_pos + back * 0.92;
            self.push_muzzle_light(MuzzleLight {
                pos: vent + back * 0.45,
                vel: back * 1.5,
                radius: p.light_radius * 0.85,
                color: [1.0, 0.56, 0.16],
                intensity: p.light_intensity * 0.90,
                life: 0.16,
                max_life: 0.16,
                heat: 0.85,
            });
            for k in 0..4 {
                let spread = right * rng.gen_range(-0.28..0.28) + up * rng.gen_range(-0.22..0.22);
                let jet = (back + spread).normalize_or(back);
                let shade = rng.gen_range(0.18..0.30);
                let life = rng.gen_range(0.55..0.95);
                self.push_flame_sprite(FlameSprite {
                    pos: vent + jet * (0.15 + k as f32 * 0.22),
                    vel: jet * rng.gen_range(5.5..10.5),
                    size: rng.gen_range(0.28..0.46),
                    grow: rng.gen_range(0.85..1.35),
                    age: 0.0,
                    life,
                    color: [shade, shade * 0.96, shade * 0.92],
                    fire: rng.gen_range(0.12..0.22),
                    turn: rng.gen_range(0.0..std::f32::consts::TAU),
                    spin: rng.gen_range(-2.2..2.2),
                    dense: 0.78,
                    buoyancy: 1.2,
                    drag: 3.2,
                });
            }
        }

        // 5. Incandescent muzzle spark flecks (works in both TOASTER and PHOTOREAL).
        let is_plasma = weapon == WeaponKind::Plasma;
        for _ in 0..p.sparks {
            let spread = right * rng.gen_range(-2.2..2.2) + up * rng.gen_range(-1.4..2.0);
            let spark_col = if is_plasma {
                [0.24, rng.gen_range(0.80..1.0), 1.0, 2.8]
            } else {
                [1.0, rng.gen_range(0.58..0.94), rng.gen_range(0.16..0.32), 2.4]
            };
            self.push_particle(Particle {
                pos: muzzle_pos + fwd * 0.06,
                vel: fwd * rng.gen_range(6.0..13.0) + spread,
                size: rng.gen_range(0.045..0.105) * (p.flash_size / 0.16).clamp(0.75, 1.5),
                life: rng.gen_range(0.04..0.095),
                max_life: 0.095,
                color: spark_col,
                gravity: if is_plasma { 0.8 } else { 3.5 },
                bounce: 0.0,
            });
        }

        // 6. GPU depth-colliding spark/ember burst for heavy, shotgun, sniper, launcher, and plasma weapons.
        if p.gpu_sparks > 0 {
            let gpu_col = if is_plasma {
                [0.35, 1.85, 2.6, 0.96]
            } else {
                [2.8, 1.45, 0.35, 0.95]
            };
            self.push_gpu_burst(ParticleBurst {
                pos: muzzle_pos + fwd * 0.12,
                vel: fwd * rng.gen_range(6.5..11.0),
                spread: 3.2,
                count: p.gpu_sparks as u32,
                color: gpu_col,
                size: 0.032,
                lifetime: rng.gen_range(0.22..0.42),
                gravity: if is_plasma { 2.0 } else { 11.5 },
                bounce: 0.40,
            });
        }
    }

    pub fn spawn_muzzle_flash(&mut self, muzzle_pos: Vec3, dir_xz: Vec2) {
        self.spawn_weapon_muzzle(muzzle_pos, Vec3::new(dir_xz.x, 0.0, dir_xz.y), WeaponKind::AssaultRifle);
    }

    /// Upgraded flamethrower stream built on the project's blackbody `Sprite` fire shader
    /// (`sprite.wgsl`), dynamic travelling firelight, heat shimmer, and buoyant embers.
    pub fn spawn_flame_jet(&mut self, origin: Vec3, dir_3d: Vec3) {
        let mut rng = crate::game::dice::dice();
        let fwd = dir_3d.normalize_or(Vec3::Z);
        let ref_up = if fwd.y.abs() > 0.92 { Vec3::X } else { Vec3::Y };
        let right = fwd.cross(ref_up).normalize_or(Vec3::X);
        let up = right.cross(fwd).normalize_or(Vec3::Y);

        // Flickering nozzle firelight + travelling mid-stream firelight.
        let flicker = rng.gen_range(0.84..1.18);
        self.push_muzzle_light(MuzzleLight {
            pos: origin + fwd * 0.45,
            vel: fwd * 2.5,
            radius: 11.5,
            color: [1.0, 0.56, 0.14],
            intensity: 3.6 * flicker,
            life: 0.15,
            max_life: 0.15,
            heat: 0.9,
        });
        self.push_muzzle_light(MuzzleLight {
            pos: origin + fwd * 2.6,
            vel: fwd * 7.5 + Vec3::Y * 0.9,
            radius: 9.5,
            color: [1.0, 0.46, 0.10],
            intensity: 2.8 * flicker,
            life: 0.24,
            max_life: 0.24,
            heat: 0.65,
        });

        // Hot additive core glow at the igniter nozzle.
        self.push_flame_sprite(FlameSprite {
            pos: origin + fwd * 0.22,
            vel: fwd * 2.0,
            size: rng.gen_range(0.45..0.68),
            grow: 0.9,
            age: 0.0,
            life: 0.09,
            color: [1.0, 0.62, 0.18],
            fire: -1.65,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 2.5,
        });

        // Billowing blackbody fire stream (`sprite.wgsl`: 6500K core -> orange -> crimson -> dark curling soot).
        for k in 0..4 {
            let cone_r = rng.gen_range(-0.15..0.15);
            let cone_u = rng.gen_range(-0.13..0.13);
            let jet_dir = (fwd + right * cone_r + up * cone_u).normalize_or(fwd);
            let speed = rng.gen_range(12.5..18.5);
            let life = rng.gen_range(0.42..0.68);
            let shade = rng.gen_range(0.06..0.12);
            self.push_flame_sprite(FlameSprite {
                pos: origin + jet_dir * (0.14 + k as f32 * 0.16),
                vel: jet_dir * speed,
                size: rng.gen_range(0.24..0.38),
                grow: rng.gen_range(1.15..1.75),
                age: 0.0,
                life,
                color: [shade; 3],
                // Burns white-hot for ~72% of life, then cools into dark rolling soot at the tip.
                fire: life * rng.gen_range(0.68..0.82),
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.6..2.6),
                dense: 0.92,
                buoyancy: rng.gen_range(2.6..4.4),
                drag: 1.9,
            });
        }

        // Crisp core embers / sparks for sharp silhouette in both TOASTER and PHOTOREAL.
        for _ in 0..2 {
            let cone_r = rng.gen_range(-0.18..0.18);
            let cone_u = rng.gen_range(-0.15..0.15);
            let jet_dir = (fwd + right * cone_r + up * cone_u).normalize_or(fwd);
            let max_life = rng.gen_range(0.24..0.44);
            self.push_particle(Particle {
                pos: origin + jet_dir * rng.gen_range(0.08..0.32),
                vel: jet_dir * rng.gen_range(11.5..18.5),
                size: rng.gen_range(0.08..0.14),
                life: max_life,
                max_life,
                color: [1.0, rng.gen_range(0.55..0.90), rng.gen_range(0.12..0.28), 2.9],
                gravity: rng.gen_range(-3.8..-1.8),
                bounce: 0.0,
            });
        }
    }

    /// Blood of hostiles: acid on the maps with xenomorphs, necrotic crimson on zombies.
    pub fn spawn_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
        let kind = if self.acid_blood { BloodKind::AlienAcid } else { BloodKind::Zombie };
        self.spawn_blood_kind(pos, impact_dir_xz, is_kill, false, kind);
    }

    pub fn spawn_human_blood(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool) {
        self.spawn_blood_kind(pos, impact_dir_xz, is_kill, false, BloodKind::Human);
    }

    /// Full species-aware hit reaction (Human arterial blood, Zombie necrotic gore, Alien yellowish-green
    /// molecular acid, or Machine electric short-circuit arcs + sparks + oil leaks).
    pub fn spawn_hit_kind(&mut self, pos: Vec3, dir_xz: Vec2, is_kill: bool, headshot: bool, kind: BloodKind) {
        if kind == BloodKind::MachineOil {
            self.spawn_robot_damage(pos, dir_xz, is_kill);
        } else {
            self.spawn_blood_kind(pos, dir_xz, is_kill, headshot, kind);
        }
    }

    /// Electric short-circuit arcs, incandescent sparks ("chispas"), acrid smoke, and hydraulic oil
    /// leaks when a robot/machine takes damage or is destroyed.
    pub fn spawn_robot_damage(&mut self, pos: Vec3, dir_xz: Vec2, is_kill: bool) {
        let mut rng = crate::game::dice::dice();
        let out = Vec3::new(-dir_xz.x, 0.42, -dir_xz.y).normalize_or(Vec3::Y);
        let thru = Vec3::new(dir_xz.x, 0.25, dir_xz.y).normalize_or(Vec3::Y);

        // 1. Crackling electric-blue short-circuit dynamic light flash + additive arc halo
        self.push_muzzle_light(MuzzleLight {
            pos,
            vel: Vec3::ZERO,
            radius: if is_kill { 11.5 } else { 6.2 },
            color: [0.38, 0.80, 1.0],
            intensity: if is_kill { 4.4 } else { 2.4 },
            life: if is_kill { 0.30 } else { 0.14 },
            max_life: if is_kill { 0.30 } else { 0.14 },
            heat: if is_kill { 0.65 } else { 0.20 },
        });
        self.push_flame_sprite(FlameSprite {
            pos,
            vel: out * 0.6,
            size: if is_kill { 1.15 } else { 0.52 },
            grow: if is_kill { 3.2 } else { 1.6 },
            age: 0.0,
            life: if is_kill { 0.16 } else { 0.09 },
            color: [0.48, 0.88, 1.0],
            fire: if is_kill { -2.8 } else { -1.85 },
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 3.5,
        });

        // 2. Crackling electric-blue/white discharge arcs snapping outward
        let arcs = if is_kill { 14 } else { 6 };
        for _ in 0..arcs {
            let vel = (out * 0.4 + Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(-0.3..1.0), rng.gen_range(-1.0..1.0)))
                .normalize_or(Vec3::Y)
                * rng.gen_range(5.5..12.5);
            let life = rng.gen_range(0.08..0.20);
            self.push_fluid_drop(FluidDrop {
                pos: pos + Vec3::new(rng.gen_range(-0.12..0.12), rng.gen_range(-0.12..0.12), rng.gen_range(-0.12..0.12)),
                vel,
                size: rng.gen_range(0.032..0.068),
                life,
                max_life: life,
                color: [0.48, 0.88, 1.0, 3.6],
                kind: BloodKind::AlienAcid, // MAT_GLOW stretched electric arc
                gravity: 2.5,
                can_decal: false,
            });
        }

        // 3. Hot golden sparks ("chispas") shower (GPU compute + bouncing incandescent flecks)
        self.push_gpu_burst(ParticleBurst {
            pos,
            vel: out * 5.2 + Vec3::Y * 2.2,
            spread: if is_kill { 7.8 } else { 5.2 },
            count: if is_kill { 54 } else { 24 },
            color: [2.8, 1.55, 0.34, 0.98],
            size: 0.044,
            lifetime: if is_kill { 0.95 } else { 0.62 },
            gravity: 14.5,
            bounce: 0.68,
        });
        for _ in 0..if is_kill { 18 } else { 8 } {
            let vel = out * rng.gen_range(3.0..9.5)
                + Vec3::new(rng.gen_range(-4.5..4.5), rng.gen_range(1.2..6.8), rng.gen_range(-4.5..4.5));
            let life = rng.gen_range(0.18..0.46);
            self.push_particle(Particle {
                pos,
                vel,
                size: rng.gen_range(0.038..0.078),
                life,
                max_life: life,
                color: [1.0, rng.gen_range(0.66..0.95), 0.22, 2.8],
                gravity: 17.0,
                bounce: 0.58,
            });
        }

        // 4. Dark electrical smoke puffs (heavier billowing smoke on death)
        let smokes = if is_kill { 4 } else { 1 };
        for _ in 0..smokes {
            let shade = rng.gen_range(0.08..0.18);
            let life = if is_kill { rng.gen_range(0.75..1.35) } else { rng.gen_range(0.35..0.60) };
            self.push_flame_sprite(FlameSprite {
                pos: pos + Vec3::new(rng.gen_range(-0.2..0.2), rng.gen_range(0.0..0.3), rng.gen_range(-0.2..0.2)),
                vel: Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(1.2..2.8), rng.gen_range(-1.0..1.0)),
                size: if is_kill { rng.gen_range(0.38..0.65) } else { 0.22 },
                grow: if is_kill { 1.35 } else { 0.65 },
                age: 0.0,
                life,
                color: [shade, shade * 1.02, shade * 1.08],
                fire: if is_kill { life * 0.22 } else { 0.0 },
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.0..2.0),
                dense: 0.72,
                buoyancy: 1.8,
                drag: 2.6,
            });
        }

        // 5. Dark glossy hydraulic oil spray & oil pool decals on the floor!
        let oil_drops = if is_kill { 18 } else { 6 };
        for k in 0..oil_drops {
            let vel = thru * rng.gen_range(2.2..7.5)
                + Vec3::new(rng.gen_range(-3.0..3.0), rng.gen_range(1.0..4.8), rng.gen_range(-3.0..3.0));
            let life = rng.gen_range(0.32..0.78);
            self.push_fluid_drop(FluidDrop {
                pos,
                vel,
                size: rng.gen_range(0.055..if is_kill { 0.14 } else { 0.095 }),
                life,
                max_life: life,
                color: [0.025, 0.025, 0.032, 1.0],
                kind: BloodKind::MachineOil,
                gravity: 16.5,
                can_decal: k < if is_kill { 6 } else { 2 },
            });
        }
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 3.0 {
            self.push_decal(
                Decal {
                    pos: Vec3::new(pos.x, gy + 0.02, pos.z),
                    normal: Vec3::Y,
                    radius: if is_kill { rng.gen_range(0.95..1.45) } else { rng.gen_range(0.28..0.48) },
                    rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                    kind: DecalKind::Blood,
                    color: [0.03, 0.03, 0.04, 0.94],
                },
                55.0,
            );
        }
    }

    /// Projects a Skyrim/Fallout-style directional blood, yellowish-green alien acid, or dark oil
    /// splatter decal onto a wall or obstacle surface, plus a wet downward drip streak.
    pub fn splatter_wall(&mut self, pos: Vec3, normal: Vec3, radius: f32, kind: BloodKind) {
        let mut rng = crate::game::dice::dice();
        let (dkind, dcol) = match kind {
            BloodKind::AlienAcid => (DecalKind::Blood, [0.64, 0.92, 0.06, 0.95]),
            BloodKind::Zombie => (DecalKind::Blood, [0.24, 0.012, 0.015, 0.95]),
            BloodKind::Human => (DecalKind::Blood, [0.50, 0.022, 0.022, 0.94]),
            BloodKind::MachineOil => (DecalKind::Blood, [0.03, 0.03, 0.04, 0.93]),
        };
        self.push_decal(
            Decal {
                pos,
                normal: normal.normalize_or(Vec3::Y),
                radius,
                rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                kind: dkind,
                color: dcol,
            },
            55.0,
        );
        // Wet streak running down the wall face
        let drop_col = match kind {
            BloodKind::AlienAcid => [0.62, 0.88, 0.06, 1.0],
            BloodKind::Zombie => [0.30, 0.012, 0.016, 1.0],
            BloodKind::Human => [0.62, 0.024, 0.022, 1.0],
            BloodKind::MachineOil => [0.03, 0.03, 0.04, 1.0],
        };
        self.push_fluid_drop(FluidDrop {
            pos: pos + normal * 0.03,
            vel: normal * rng.gen_range(0.4..1.4) - Vec3::Y * rng.gen_range(0.8..2.2),
            size: rng.gen_range(0.045..0.085),
            life: 0.45,
            max_life: 0.45,
            color: drop_col,
            kind,
            gravity: 11.0,
            can_decal: true,
        });
    }

    /// Periodic bleeding trail drip for wounded zombies/aliens or electric sparks + oil drip for damaged robots.
    pub fn spawn_bleed_drip(&mut self, pos: Vec3, kind: BloodKind) {
        let mut rng = crate::game::dice::dice();
        if kind == BloodKind::MachineOil {
            // Damaged robot crackles with blue-white sparks and leaks dark oil!
            self.push_muzzle_light(MuzzleLight {
                pos: pos + Vec3::Y * 0.4,
                vel: Vec3::ZERO,
                radius: 4.2,
                color: [0.38, 0.80, 1.0],
                intensity: 1.5,
                life: 0.08,
                max_life: 0.08,
                heat: 0.0,
            });
            for _ in 0..3 {
                let vel = Vec3::new(rng.gen_range(-3.0..3.0), rng.gen_range(0.8..3.5), rng.gen_range(-3.0..3.0));
                self.push_particle(Particle {
                    pos: pos + Vec3::Y * 0.35,
                    vel,
                    size: rng.gen_range(0.028..0.055),
                    life: 0.24,
                    max_life: 0.24,
                    color: if rng.gen_bool(0.55) { [0.48, 0.88, 1.0, 3.0] } else { [1.0, 0.78, 0.24, 2.6] },
                    gravity: 15.0,
                    bounce: 0.55,
                });
            }
            self.push_fluid_drop(FluidDrop {
                pos: pos + Vec3::Y * 0.25,
                vel: Vec3::new(rng.gen_range(-0.6..0.6), -0.8, rng.gen_range(-0.6..0.6)),
                size: 0.065,
                life: 0.45,
                max_life: 0.45,
                color: [0.025, 0.025, 0.032, 1.0],
                kind: BloodKind::MachineOil,
                gravity: 14.0,
                can_decal: true,
            });
            return;
        }
        let acid = kind == BloodKind::AlienAcid;
        let col = if acid {
            [0.64, 0.90, 0.06, 1.0]
        } else if kind == BloodKind::Zombie {
            [0.32, 0.014, 0.016, 1.0]
        } else {
            [0.62, 0.024, 0.022, 1.0]
        };
        self.push_fluid_drop(FluidDrop {
            pos: pos + Vec3::new(rng.gen_range(-0.18..0.18), rng.gen_range(0.25..0.85), rng.gen_range(-0.18..0.18)),
            vel: Vec3::new(rng.gen_range(-0.9..0.9), rng.gen_range(-0.4..0.6), rng.gen_range(-0.9..0.9)),
            size: rng.gen_range(0.055..0.095),
            life: 0.55,
            max_life: 0.55,
            color: col,
            kind,
            gravity: 14.0,
            can_decal: true,
        });
        if acid && rng.gen_bool(0.45) {
            self.push_flame_sprite(FlameSprite {
                pos: pos + Vec3::Y * 0.2,
                vel: Vec3::new(rng.gen_range(-0.3..0.3), rng.gen_range(0.6..1.3), rng.gen_range(-0.3..0.3)),
                size: 0.18,
                grow: 0.42,
                age: 0.0,
                life: 0.45,
                color: [0.64, 0.96, 0.08],
                fire: 0.0,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-1.2..1.2),
                dense: 0.42,
                buoyancy: 1.1,
                drag: 2.5,
            });
        }
    }

    /// The trail of somebody who drags themselves, at `at`.
    pub fn smear(&mut self, at: Vec3) {
        let mut rng = crate::game::dice::dice();
        let decal = Decal { pos: at + Vec3::Y * 0.02, normal: Vec3::Y, radius: rng.gen_range(0.15..0.30), rotation: rng.gen_range(0.0..std::f32::consts::TAU), kind: DecalKind::Blood, color: [0.40, 0.022, 0.022, 0.86] };
        self.push_decal(decal, 40.0);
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

    fn push_fluid_drop(&mut self, drop: FluidDrop) {
        if self.fluid_drops.len() < Self::MAX_FLUID_DROPS {
            self.fluid_drops.push(drop);
        } else if let Some(oldest) = self.fluid_drops.iter_mut().min_by(|a, b| a.life.total_cmp(&b.life)) {
            *oldest = drop;
        }
    }

    fn push_beam(&mut self, beam: ThermalBeam) {
        if self.beams.len() < Self::MAX_BEAMS {
            self.beams.push(beam);
        } else if let Some(oldest) = self.beams.iter_mut().max_by(|a, b| (a.age / a.life).total_cmp(&(b.age / b.life))) {
            *oldest = beam;
        }
    }

    /// High-detail ballistic blood/acid impact: billowing mist/vapor clouds, velocity-stretched glossy
    /// arterial streaks (`BloodDrop`/`AcidDrop`), depth-colliding GPU droplet spray, directional
    /// exit-wound floor splatters, and dynamic corrosive green light for alien acid.
    pub fn spawn_blood_kind(&mut self, pos: Vec3, impact_dir_xz: Vec2, is_kill: bool, headshot: bool, kind: BloodKind) {
        let mut rng = crate::game::dice::dice();
        let acid = kind == BloodKind::AlienAcid;
        let zombie = kind == BloodKind::Zombie;
        let dir2 = impact_dir_xz.normalize_or(Vec2::Y);
        let fwd = Vec3::new(dir2.x, 0.22, dir2.y).normalize_or(Vec3::Y);
        let right = Vec3::new(-dir2.y, 0.0, dir2.x);
        let heavy = is_kill || headshot;

        // 1. Subtle soaked-into-ground decal underneath the 3D reflective liquid pool.
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 3.0 {
            let main_r = if heavy { rng.gen_range(0.55..0.95) } else { rng.gen_range(0.24..0.42) };
            let (dkind, dcol) = if acid {
                (DecalKind::Blood, [0.52, 0.78, 0.04, 0.72])
            } else if zombie {
                (DecalKind::Blood, [0.16, 0.007, 0.009, 0.62])
            } else {
                (DecalKind::Blood, [0.32, 0.011, 0.010, 0.60])
            };
            self.push_decal(
                Decal {
                    pos: Vec3::new(pos.x, gy + 0.02, pos.z),
                    normal: Vec3::Y,
                    radius: main_r,
                    rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                    kind: dkind,
                    color: dcol,
                },
                55.0,
            );
            // Satellite exit-wound splatter drops projected along impact direction
            let sats = if heavy { 4 } else { 2 };
            for s in 0..sats {
                let dist = rng.gen_range(0.45..2.15) + s as f32 * 0.35;
                let lat = rng.gen_range(-0.52..0.52);
                let sx = pos.x + dir2.x * dist + right.x * lat;
                let sz = pos.z + dir2.y * dist + right.z * lat;
                let sgy = terrain_height(sx, sz);
                if (sgy - gy).abs() < 1.2 {
                    self.push_decal(
                        Decal {
                            pos: Vec3::new(sx, sgy + 0.02, sz),
                            normal: Vec3::Y,
                            radius: rng.gen_range(0.20..0.48),
                            rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                            kind: dkind,
                            color: dcol,
                        },
                        50.0,
                    );
                }
            }
        }

        // 1b. Kinetic ballistic impact punch: brief additive flash halo + directional light streak
        // so every hit on enemies and allies visibly "lands" even from tactical distance.
        let (flash_col, streak_col) = if acid {
            ([0.76, 1.0, 0.16], [0.72, 1.0, 0.14, 2.5])
        } else if zombie {
            ([1.0, 0.34, 0.22], [1.0, 0.42, 0.24, 2.2])
        } else {
            ([1.0, 0.44, 0.26], [1.0, 0.56, 0.30, 2.3])
        };
        self.push_flame_sprite(FlameSprite {
            pos: pos + fwd * 0.04,
            vel: fwd * 1.1,
            size: if heavy { 0.34 } else { 0.22 },
            grow: if heavy { 1.8 } else { 1.2 },
            age: 0.0,
            life: if heavy { 0.075 } else { 0.052 },
            color: flash_col,
            fire: if heavy { -2.4 } else { -1.55 },
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 4.0,
        });
        let streak_len = if heavy { rng.gen_range(1.05..1.65) } else { rng.gen_range(0.60..1.05) };
        self.push_streak(pos - fwd * 0.06, pos + fwd * streak_len, streak_col, if heavy { 0.075 } else { 0.052 });
        if heavy {
            let side = if rng.gen_bool(0.5) { 1.0 } else { -1.0 };
            let deflect = (fwd * 0.8 + right * (side * 0.45) + Vec3::Y * 0.35).normalize_or(fwd);
            self.push_streak(pos, pos + deflect * rng.gen_range(0.85..1.40), streak_col, 0.068);
            if !acid {
                self.push_muzzle_light(MuzzleLight {
                    pos,
                    vel: Vec3::ZERO,
                    radius: 3.8,
                    color: flash_col,
                    intensity: 1.9,
                    life: 0.065,
                    max_life: 0.065,
                    heat: 0.0,
                });
            }
        }

        // 2. Crisp directional aerosol mist (compact so fine GPU blood droplets stay clearly readable).
        let mist_count = if heavy { 4 } else { 2 };
        for k in 0..mist_count {
            let mist_col = if acid {
                [rng.gen_range(0.56..0.76), rng.gen_range(0.88..1.0), rng.gen_range(0.04..0.12)]
            } else if zombie {
                [rng.gen_range(0.22..0.34), rng.gen_range(0.012..0.024), rng.gen_range(0.014..0.026)]
            } else {
                [rng.gen_range(0.48..0.66), rng.gen_range(0.015..0.032), rng.gen_range(0.015..0.030)]
            };
            let spread = right * rng.gen_range(-0.55..0.55) + Vec3::Y * rng.gen_range(-0.15..0.50);
            let life = if acid { rng.gen_range(0.40..0.72) } else { rng.gen_range(0.24..0.46) };
            self.push_flame_sprite(FlameSprite {
                pos: pos + fwd * (0.05 + k as f32 * 0.10) + spread * 0.18,
                vel: fwd * rng.gen_range(1.6..4.2) + spread * 1.4,
                size: rng.gen_range(0.12..0.22) * if heavy { 1.20 } else { 1.0 },
                grow: rng.gen_range(0.50..0.95),
                age: 0.0,
                life,
                color: mist_col,
                fire: 0.0,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.2..2.2),
                dense: if acid { 0.56 } else if heavy { 0.54 } else { 0.40 },
                buoyancy: if acid { 1.35 } else { -0.35 },
                drag: 4.6,
            });
        }

        // 3. Lightweight razor-thin arterial streaks (fewer & much finer CPU meshes; bulk of splash runs on GPU).
        let drop_count = if headshot { 6 } else if is_kill { 5 } else { 3 };
        for k in 0..drop_count {
            let exit = k * 10 < drop_count * 7;
            let vel = if exit {
                fwd * rng.gen_range(4.8..11.2)
                    + right * rng.gen_range(-2.2..2.2)
                    + Vec3::Y * rng.gen_range(0.5..3.4)
            } else {
                -fwd * rng.gen_range(1.2..3.4)
                    + right * rng.gen_range(-2.0..2.0)
                    + Vec3::Y * rng.gen_range(1.4..4.2)
            };
            let dark = rng.gen_range(0.52..1.05);
            let max_life = rng.gen_range(0.24..0.54);
            let col = if acid {
                [0.60 * dark, 0.90 * dark, 0.05 * dark, 1.0]
            } else if zombie {
                [0.24 * dark, 0.009 * dark, 0.012 * dark, 1.0]
            } else {
                [0.52 * dark, 0.014 * dark, 0.012 * dark, 1.0]
            };
            let sz = rng.gen_range(0.012..if heavy { 0.026 } else { 0.021 });
            self.push_fluid_drop(FluidDrop {
                pos: pos + Vec3::new(rng.gen_range(-0.06..0.06), rng.gen_range(-0.06..0.06), rng.gen_range(-0.06..0.06)),
                vel,
                size: sz,
                life: max_life,
                max_life,
                color: col,
                kind,
                gravity: if acid { 14.0 } else { 17.5 },
                can_decal: k < 3,
            });
        }

        // 4. Two-layer GPU compute blood particle splash (fast, crisp, fine droplets instead of big blobs):
        //    Layer A: tight high-velocity exit-wound directional jet; Layer B: fine atomized entry scatter.
        let gpu_col = if acid {
            [0.60, 0.90, 0.05, 0.96]
        } else if zombie {
            [0.26, 0.010, 0.014, 0.96]
        } else {
            [0.56, 0.016, 0.014, 0.96]
        };
        self.push_gpu_burst(ParticleBurst {
            pos: pos + fwd * 0.06,
            vel: fwd * 6.8 + Vec3::Y * 1.4,
            spread: if heavy { 2.8 } else { 2.1 },
            count: if heavy { 76 } else { 42 },
            color: gpu_col,
            size: if acid { 0.017 } else { 0.014 },
            lifetime: if heavy { 0.65 } else { 0.44 },
            gravity: 15.0,
            bounce: 0.08,
        });
        self.push_gpu_burst(ParticleBurst {
            pos,
            vel: -fwd * 1.6 + Vec3::Y * 1.8,
            spread: if heavy { 4.2 } else { 3.2 },
            count: if heavy { 44 } else { 24 },
            color: gpu_col,
            size: if acid { 0.013 } else { 0.011 },
            lifetime: if heavy { 0.50 } else { 0.34 },
            gravity: 11.5,
            bounce: 0.05,
        });

        // 5. EBT rhythmic arterial spurt on headshots and fatal hits
        if heavy {
            let spurt_dir = (fwd * 0.75 + Vec3::Y * 0.65).normalize_or(Vec3::Y);
            self.spawn_arterial_spurt(pos, spurt_dir, if headshot { 0.85 } else { 0.58 }, kind);
        }
    }

    /// Explosive visceral blood/acid detonation or robot electric-overload oil burst.
    pub fn spawn_gore_burst(&mut self, pos: Vec3, from: Vec3, scale: f32, kind: BloodKind) {
        if kind == BloodKind::MachineOil {
            let away = Vec2::new(pos.x - from.x, pos.z - from.z).normalize_or(Vec2::Y);
            self.spawn_robot_damage(pos, away, true);
            return;
        }
        let mut rng = crate::game::dice::dice();
        let acid = kind == BloodKind::AlienAcid;
        let zombie = kind == BloodKind::Zombie;
        let sc = scale.clamp(0.7, 2.2);
        let away = (pos - from).normalize_or(Vec3::Y);

        // 1. Billowing blood-mist / yellowish-green corrosive acid-steam detonation cloud
        for _ in 0..6 {
            let off = Vec3::new(rng.gen_range(-0.5..0.5), rng.gen_range(0.1..1.1), rng.gen_range(-0.5..0.5)) * sc;
            let mist_col = if acid {
                [rng.gen_range(0.58..0.78), rng.gen_range(0.88..1.0), rng.gen_range(0.04..0.12)]
            } else if zombie {
                [rng.gen_range(0.24..0.38), 0.016, 0.018]
            } else {
                [rng.gen_range(0.55..0.72), 0.024, 0.022]
            };
            let life = if acid { rng.gen_range(0.85..1.45) } else { rng.gen_range(0.55..1.05) };
            self.push_flame_sprite(FlameSprite {
                pos: pos + off,
                vel: away * rng.gen_range(1.5..4.5)
                    + Vec3::new(rng.gen_range(-2.2..2.2), rng.gen_range(0.6..2.8), rng.gen_range(-2.2..2.2)),
                size: rng.gen_range(0.45..0.85) * sc,
                grow: rng.gen_range(1.1..1.8) * sc,
                age: 0.0,
                life,
                color: mist_col,
                fire: 0.0,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.0..2.0),
                dense: if acid { 0.72 } else { 0.80 },
                buoyancy: if acid { 1.8 } else { -0.35 },
                drag: 2.8,
            });
        }

        // 2. Radial fountain of 30 velocity-stretched liquid streaks (non-glowing wet blood/acid)
        for k in 0..30 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(0.15..1.35), rng.gen_range(-1.0..1.0)).normalize_or(Vec3::Y);
            let vel = (dir * 0.7 + away * 0.3).normalize_or(Vec3::Y) * rng.gen_range(4.0..12.5);
            let dark = rng.gen_range(0.65..1.05);
            let max_life = rng.gen_range(0.45..1.05);
            let col = if acid {
                [0.64 * dark, 0.92 * dark, 0.06 * dark, 1.0]
            } else if zombie {
                [0.32 * dark, 0.013 * dark, 0.016 * dark, 1.0]
            } else {
                [0.64 * dark, 0.025 * dark, 0.022 * dark, 1.0]
            };
            self.push_fluid_drop(FluidDrop {
                pos: pos + Vec3::Y * rng.gen_range(0.2..1.1) * sc,
                vel,
                size: rng.gen_range(0.08..0.20) * sc.sqrt(),
                life: max_life,
                max_life,
                color: col,
                kind,
                gravity: if acid { 13.0 } else { 16.0 },
                can_decal: k < 8,
            });
        }

        // 3. Dense GPU fine spray burst (non-glowing)
        self.push_gpu_burst(ParticleBurst {
            pos: pos + Vec3::Y * 0.6 * sc,
            vel: away * 3.5 + Vec3::Y * 3.2,
            spread: 7.2 * sc.sqrt(),
            count: 56,
            color: if acid { [0.64, 0.92, 0.06, 0.96] } else if zombie { [0.32, 0.014, 0.016, 0.98] } else { [0.64, 0.024, 0.022, 0.96] },
            size: 0.048,
            lifetime: 0.95,
            gravity: 13.5,
            bounce: 0.12,
        });

        // 4. Staggered floor splatter ring decals
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 3.5 {
            let (dkind, dcol) = if acid {
                (DecalKind::Blood, [0.64, 0.92, 0.06, 0.96])
            } else if zombie {
                (DecalKind::Blood, [0.24, 0.012, 0.015, 0.96])
            } else {
                (DecalKind::Blood, [0.46, 0.020, 0.020, 0.95])
            };
            for k in 0..5 {
                let a = k as f32 / 5.0 * std::f32::consts::TAU + rng.gen_range(-0.3..0.3);
                let dist = if k == 0 { 0.0 } else { rng.gen_range(0.55..1.85) * sc };
                let sx = pos.x + a.cos() * dist;
                let sz = pos.z + a.sin() * dist;
                let sgy = terrain_height(sx, sz);
                if (sgy - gy).abs() < 1.2 {
                    self.push_decal(
                        Decal {
                            pos: Vec3::new(sx, sgy + 0.02, sz),
                            normal: Vec3::Y,
                            radius: if k == 0 { 1.15 * sc } else { rng.gen_range(0.32..0.68) * sc },
                            rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                            kind: dkind,
                            color: dcol,
                        },
                        55.0,
                    );
                }
            }
        }
    }

    /// A glossy wet blood/acid drop that falls from a flying gib.
    pub fn spawn_drop(&mut self, pos: Vec3, vel: Vec3, blood: [f32; 3]) {
        let acid = blood[1] > blood[0] * 1.15 && blood[1] > 0.3;
        let kind = if acid { BloodKind::AlienAcid } else { BloodKind::Zombie };
        let col = if acid {
            [0.64, 0.92, 0.06, 1.0]
        } else {
            let c = blood.map(|v| (v * 2.4).min(1.0));
            [c[0], c[1], c[2], 1.0]
        };
        self.push_fluid_drop(FluidDrop {
            pos,
            vel,
            size: 0.075,
            life: 0.55,
            max_life: 0.55,
            color: col,
            kind,
            gravity: 14.5,
            can_decal: true,
        });
    }

    /// Impact feedback: oil-and-sparks for machines, blood/acid for organics.
    pub fn spawn_hit(&mut self, pos: Vec3, dir_xz: Vec2, is_kill: bool, machine: bool) {
        let kind = if machine {
            BloodKind::MachineOil
        } else if self.acid_blood {
            BloodKind::AlienAcid
        } else {
            BloodKind::Zombie
        };
        self.spawn_hit_kind(pos, dir_xz, is_kill, false, kind);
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
        // Brief incandescent impact flash light + volumetric spark halo
        self.push_muzzle_light(MuzzleLight {
            pos,
            vel: Vec3::ZERO,
            radius: 3.8,
            color: [1.0, 0.72, 0.26],
            intensity: 1.45,
            life: 0.07,
            max_life: 0.07,
            heat: 0.0,
        });
        self.push_flame_sprite(FlameSprite {
            pos,
            vel: base * 0.6,
            size: 0.24,
            grow: 0.55,
            age: 0.0,
            life: 0.065,
            color: [1.0, 0.80, 0.36],
            fire: -1.35,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 4.0,
        });
        // Small dust/smoke puff kicked up by impact
        let shade = rng.gen_range(0.32..0.46);
        self.push_flame_sprite(FlameSprite {
            pos: pos + base * 0.06,
            vel: base * 1.4 + Vec3::Y * 0.5,
            size: 0.16,
            grow: 0.45,
            age: 0.0,
            life: rng.gen_range(0.28..0.48),
            color: [shade, shade * 0.96, shade * 0.90],
            fire: 0.0,
            turn: rng.gen_range(0.0..std::f32::consts::TAU),
            spin: rng.gen_range(-1.5..1.5),
            dense: 0.38,
            buoyancy: 0.6,
            drag: 3.5,
        });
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
            vel: base * 5.0,
            spread: 5.4,
            count: (count as u32 * 2 + 4).clamp(10, 42),
            color: [2.4, 1.35, 0.34, 0.96],
            size: 0.042,
            lifetime: 0.62,
            gravity: 14.5,
            bounce: 0.62,
        });
        for _ in 0..count {
            let vel = base * rng.gen_range(2.8..8.8)
                + Vec3::new(
                    rng.gen_range(-4.2..4.2),
                    rng.gen_range(1.5..6.4),
                    rng.gen_range(-4.2..4.2),
                );
            let max_life = rng.gen_range(0.16..0.40);
            let bright = rng.gen_bool(0.72);
            let color = if bright {
                [1.0, rng.gen_range(0.68..0.95), 0.25, 2.6]
            } else {
                [0.58, 0.54, 0.46, 1.0]
            };
            self.push_particle(Particle {
                pos,
                vel,
                size: if bright {
                    rng.gen_range(0.045..0.085)
                } else {
                    rng.gen_range(0.07..0.13)
                },
                life: max_life,
                max_life,
                color,
                gravity: 18.0,
                bounce: 0.48,
            });
        }
    }

    /// Surface-differentiated ballistic impact: metal ricochet sparks, wooden splinters & sawdust,
    /// or dense concrete/masonry dust plumes & rubble chips.
    pub fn spawn_surface_impact(
        &mut self,
        pos: Vec3,
        out_dir_xz: Vec2,
        material: crate::game::world::ImpactMaterial,
        count: usize,
    ) {
        use crate::game::world::ImpactMaterial;
        match material {
            ImpactMaterial::Metal => self.spawn_sparks(pos, out_dir_xz, count),
            ImpactMaterial::Wood => {
                let mut rng = crate::game::dice::dice();
                let base = Vec3::new(out_dir_xz.x, 0.38, out_dir_xz.y).normalize_or(Vec3::Y);
                // Dry sawdust puff (no incandescent orange flash on timber)
                self.push_flame_sprite(FlameSprite {
                    pos: pos + base * 0.05,
                    vel: base * 1.15 + Vec3::Y * 0.45,
                    size: 0.18,
                    grow: 0.58,
                    age: 0.0,
                    life: rng.gen_range(0.32..0.54),
                    color: [0.56, 0.43, 0.26],
                    fire: 0.0,
                    turn: rng.gen_range(0.0..std::f32::consts::TAU),
                    spin: rng.gen_range(-1.8..1.8),
                    dense: 0.44,
                    buoyancy: 0.35,
                    drag: 3.4,
                });
                self.push_decal(
                    Decal {
                        pos,
                        normal: Vec3::new(out_dir_xz.x, 0.35, out_dir_xz.y).normalize_or(Vec3::Y),
                        radius: rng.gen_range(0.11..0.20),
                        rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                        kind: DecalKind::BulletHole,
                        color: [0.24, 0.15, 0.08, 0.88],
                    },
                    24.0,
                );
                self.push_gpu_burst(ParticleBurst {
                    pos,
                    vel: base * 3.6,
                    spread: 3.8,
                    count: (count as u32 * 2 + 4).clamp(10, 28),
                    color: [0.58, 0.39, 0.20, 0.96],
                    size: 0.048,
                    lifetime: 0.68,
                    gravity: 13.5,
                    bounce: 0.18,
                });
                for _ in 0..count.min(6) {
                    let life = rng.gen_range(0.24..0.52);
                    let tint = rng.gen_range(0.78..1.18);
                    self.push_particle(Particle {
                        pos: pos + base * 0.04,
                        vel: base * rng.gen_range(1.8..5.4)
                            + Vec3::new(rng.gen_range(-2.6..2.6), rng.gen_range(0.8..3.8), rng.gen_range(-2.6..2.6)),
                        size: rng.gen_range(0.045..0.095),
                        life,
                        max_life: life,
                        color: [0.52 * tint, 0.35 * tint, 0.17 * tint, 0.95],
                        gravity: 14.0,
                        bounce: 0.16,
                    });
                }
            }
            ImpactMaterial::Wall => {
                let mut rng = crate::game::dice::dice();
                let base = Vec3::new(out_dir_xz.x, 0.36, out_dir_xz.y).normalize_or(Vec3::Y);
                // Two-stage pale concrete/masonry dust plume
                for k in 0..2 {
                    let shade = rng.gen_range(0.54..0.68);
                    let life = rng.gen_range(0.42..0.76) + k as f32 * 0.16;
                    self.push_flame_sprite(FlameSprite {
                        pos: pos + base * (0.05 + k as f32 * 0.08),
                        vel: base * (1.55 - k as f32 * 0.45) + Vec3::Y * (0.45 + k as f32 * 0.35),
                        size: 0.22 + k as f32 * 0.10,
                        grow: 0.78 + k as f32 * 0.35,
                        age: 0.0,
                        life,
                        color: [shade, shade * 0.98, shade * 0.94],
                        fire: 0.0,
                        turn: rng.gen_range(0.0..std::f32::consts::TAU),
                        spin: rng.gen_range(-1.4..1.4),
                        dense: 0.52 - k as f32 * 0.12,
                        buoyancy: 0.55,
                        drag: 2.9,
                    });
                }
                self.push_decal(
                    Decal {
                        pos,
                        normal: Vec3::new(out_dir_xz.x, 0.35, out_dir_xz.y).normalize_or(Vec3::Y),
                        radius: rng.gen_range(0.12..0.22),
                        rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                        kind: DecalKind::BulletHole,
                        color: [0.42, 0.40, 0.38, 0.90],
                    },
                    26.0,
                );
                self.push_gpu_burst(ParticleBurst {
                    pos,
                    vel: base * 3.8,
                    spread: 4.2,
                    count: (count as u32 * 2 + 4).clamp(10, 30),
                    color: [0.68, 0.66, 0.62, 0.95],
                    size: 0.050,
                    lifetime: 0.66,
                    gravity: 16.5,
                    bounce: 0.24,
                });
                for _ in 0..count.min(5) {
                    let life = rng.gen_range(0.22..0.48);
                    let g = rng.gen_range(0.46..0.68);
                    self.push_particle(Particle {
                        pos: pos + base * 0.04,
                        vel: base * rng.gen_range(1.6..5.0)
                            + Vec3::new(rng.gen_range(-2.8..2.8), rng.gen_range(0.6..3.6), rng.gen_range(-2.8..2.8)),
                        size: rng.gen_range(0.05..0.10),
                        life,
                        max_life: life,
                        color: [g, g * 0.98, g * 0.94, 0.94],
                        gravity: 17.5,
                        bounce: 0.25,
                    });
                }
            }
        }
    }

    pub fn spawn_smoke(&mut self, pos: Vec3, size: f32) {
        let mut rng = crate::game::dice::dice();
        let life = rng.gen_range(0.55..1.10);
        let g = rng.gen_range(0.24..0.42);
        self.push_flame_sprite(FlameSprite {
            pos,
            vel: Vec3::new(rng.gen_range(-0.6..0.6), rng.gen_range(0.4..1.3), rng.gen_range(-0.6..0.6)),
            size: size * rng.gen_range(0.9..1.45),
            grow: size * 1.4,
            age: 0.0,
            life,
            color: [g, g * 0.98, g * 0.96],
            fire: 0.0,
            turn: rng.gen_range(0.0..std::f32::consts::TAU),
            spin: rng.gen_range(-1.6..1.6),
            dense: 0.62,
            buoyancy: 0.85,
            drag: 2.2,
        });
    }

    /// Queues an expanding radial shockwave that whips and flattens nearby foliage.
    pub fn push_foliage_blast(&mut self, pos: Vec3, max_radius: f32, strength: f32) {
        if strength <= 0.01 || max_radius <= 0.25 {
            return;
        }
        let slot = self
            .foliage_blasts
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let ra = if a.max_age > 0.0 { (1.0 - a.age / a.max_age).max(0.0) * a.strength } else { -1.0 };
                let rb = if b.max_age > 0.0 { (1.0 - b.age / b.max_age).max(0.0) * b.strength } else { -1.0 };
                ra.total_cmp(&rb)
            })
            .map_or(0, |(i, _)| i);
        self.foliage_blasts[slot] = FoliageBlast {
            pos,
            age: 0.0,
            max_age: 0.55,
            max_radius,
            strength: strength.min(2.0),
        };
    }

    /// Volumetric blackbody fireball, shockwave flash, molten shrapnel and curling soot smoke.
    pub fn spawn_explosion(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        self.blast = (pos, 1.0);
        self.push_foliage_blast(pos, 10.5, 1.35);
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 3.5 && !crate::game::models::relief::digs(pos.x, pos.z) {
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
        // Crisp 65ms white-hot overpressure flash light + heat shimmer
        self.push_muzzle_light(MuzzleLight {
            pos: pos + Vec3::Y * 0.65,
            vel: Vec3::Y * 1.2,
            radius: 16.5,
            color: [1.0, 0.80, 0.42],
            intensity: 6.2,
            life: 0.22,
            max_life: 0.22,
            heat: 1.45,
        });
        // Additive flash core halo
        self.push_flame_sprite(FlameSprite {
            pos: pos + Vec3::Y * 0.45,
            vel: Vec3::Y * 0.5,
            size: 1.85,
            grow: 6.5,
            age: 0.0,
            life: 0.16,
            color: [1.0, 0.78, 0.34],
            fire: -3.2,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 2.5,
        });
        // Expanding additive overpressure shock-halo + radial kinetic light streaks
        self.push_flame_sprite(FlameSprite {
            pos: pos + Vec3::Y * 0.35,
            vel: Vec3::ZERO,
            size: 2.2,
            grow: 14.0,
            age: 0.0,
            life: 0.12,
            color: [1.0, 0.88, 0.56],
            fire: -2.4,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 1.5,
        });
        for k in 0..6 {
            let ang = k as f32 * (std::f32::consts::TAU / 6.0) + rng.gen_range(-0.22..0.22);
            let dir = Vec3::new(ang.cos(), rng.gen_range(0.08..0.48), ang.sin()).normalize_or(Vec3::X);
            let len = rng.gen_range(3.8..6.8);
            self.push_streak(
                pos + Vec3::Y * 0.35 + dir * 0.4,
                pos + Vec3::Y * 0.35 + dir * len,
                [1.0, 0.84, 0.44, 2.6],
                rng.gen_range(0.085..0.125),
            );
        }
        // Ground-hugging radial pressure/dust shockwave ring
        let ring_y = if (pos.y - gy).abs() < 4.0 { gy + 0.28 } else { pos.y };
        for k in 0..14 {
            let ang = k as f32 * (std::f32::consts::TAU / 14.0) + rng.gen_range(-0.12..0.12);
            let radial = Vec3::new(ang.cos(), 0.0, ang.sin());
            let shade = rng.gen_range(0.34..0.48);
            self.push_flame_sprite(FlameSprite {
                pos: Vec3::new(pos.x, ring_y, pos.z) + radial * 0.55,
                vel: radial * rng.gen_range(9.0..12.8) + Vec3::Y * rng.gen_range(0.25..0.85),
                size: rng.gen_range(0.38..0.56),
                grow: rng.gen_range(1.6..2.4),
                age: 0.0,
                life: rng.gen_range(0.38..0.58),
                color: [shade, shade * 0.94, shade * 0.85],
                fire: 0.0,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.2..2.2),
                dense: 0.56,
                buoyancy: 0.45,
                drag: 5.2,
            });
        }
        // Billowing blackbody fireballs cooling into dark rolling soot (no blocky diamond polygons!)
        for _ in 0..10 {
            let dir = Vec3::new(rng.gen_range(-1.0..1.0), rng.gen_range(0.15..1.1), rng.gen_range(-1.0..1.0)).normalize_or(Vec3::Y);
            let life = rng.gen_range(0.55..1.15);
            let shade = rng.gen_range(0.06..0.14);
            self.push_flame_sprite(FlameSprite {
                pos: pos + dir * rng.gen_range(0.15..0.65),
                vel: dir * rng.gen_range(2.2..6.8) + Vec3::Y * rng.gen_range(1.0..2.8),
                size: rng.gen_range(0.55..0.95),
                grow: rng.gen_range(1.5..2.6),
                age: 0.0,
                life,
                color: [shade; 3],
                fire: life * rng.gen_range(0.42..0.65),
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.4..2.4),
                dense: 0.92,
                buoyancy: 2.6,
                drag: 2.2,
            });
        }
        self.push_gpu_burst(ParticleBurst {
            pos: pos + Vec3::Y * 0.25,
            vel: Vec3::new(0.0, 6.0, 0.0),
            spread: 8.2,
            count: 56,
            color: [2.6, 1.2, 0.24, 0.98],
            size: 0.060,
            lifetime: 1.15,
            gravity: 12.5,
            bounce: 0.54,
        });
        // Secondary dark rubble & charred soil chunks lofted by the blast
        self.push_gpu_burst(ParticleBurst {
            pos: pos + Vec3::Y * 0.20,
            vel: Vec3::new(0.0, 7.2, 0.0),
            spread: 6.5,
            count: 28,
            color: [0.26, 0.24, 0.21, 0.96],
            size: 0.072,
            lifetime: 1.05,
            gravity: 16.5,
            bounce: 0.22,
        });
        self.spawn_sparks(pos, Vec2::ZERO, 14);
    }

    /// Where a bolt of plasma lands: blinding white-cyan ion flash, expanding shockwave halo,
    /// dynamic electric cyan point light & heat shimmer, scorched crater decal, ionized vapor plumes,
    /// velocity-stretched plasma arcs, and GPU spark shower.
    pub fn spawn_plasma(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        // 1. Intense dynamic electric-cyan point light + thermal distortion
        self.push_muzzle_light(MuzzleLight {
            pos: pos + Vec3::Y * 0.25,
            vel: Vec3::Y * 0.5,
            radius: 13.5,
            color: [0.22, 0.88, 1.0],
            intensity: 5.4,
            life: 0.34,
            max_life: 0.34,
            heat: 1.25,
        });
        // 2. Blinding white-hot core flash + expanding outer electric-cyan plasma shockwave halo
        self.push_flame_sprite(FlameSprite {
            pos: pos + Vec3::Y * 0.15,
            vel: Vec3::ZERO,
            size: 0.72,
            grow: 4.5,
            age: 0.0,
            life: 0.11,
            color: [0.85, 0.98, 1.0],
            fire: -3.6,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 2.0,
        });
        self.push_flame_sprite(FlameSprite {
            pos: pos + Vec3::Y * 0.20,
            vel: Vec3::Y * 0.4,
            size: 1.15,
            grow: 5.2,
            age: 0.0,
            life: 0.24,
            color: [0.16, 0.84, 1.0],
            fire: -2.5,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.2,
            drag: 2.4,
        });
        // 3. Superheated ionized vapor clouds rising from the scorched impact site
        for _ in 0..4 {
            let off = Vec3::new(rng.gen_range(-0.45..0.45), rng.gen_range(0.05..0.35), rng.gen_range(-0.45..0.45));
            let life = rng.gen_range(0.45..0.85);
            self.push_flame_sprite(FlameSprite {
                pos: pos + off,
                vel: off * 2.4 + Vec3::Y * rng.gen_range(1.6..3.6),
                size: rng.gen_range(0.32..0.55),
                grow: rng.gen_range(0.9..1.5),
                age: 0.0,
                life,
                color: [0.18, 0.64, 0.82],
                fire: 0.0,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.2..2.2),
                dense: 0.52,
                buoyancy: 2.2,
                drag: 2.6,
            });
        }
        // 4. Scorched plasma impact decal
        let gy = terrain_height(pos.x, pos.z);
        if (pos.y - gy).abs() < 2.8 {
            self.push_decal(
                Decal {
                    pos: Vec3::new(pos.x, gy + 0.02, pos.z),
                    normal: Vec3::Y,
                    radius: rng.gen_range(0.75..1.10),
                    rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                    kind: DecalKind::Scorch,
                    color: [0.18, 0.62, 1.0, 0.92],
                },
                30.0,
            );
        }
        // 5. High-energy GPU ion spark shower
        self.push_gpu_burst(ParticleBurst {
            pos: pos + Vec3::Y * 0.15,
            vel: Vec3::Y * 3.8,
            spread: 6.8,
            count: 42,
            color: [0.32, 1.95, 3.0, 0.98],
            size: 0.048,
            lifetime: 0.72,
            gravity: 9.5,
            bounce: 0.62,
        });
        // 6. Velocity-stretched crackling plasma arcs/globules flying outward
        for _ in 0..16 {
            let life = rng.gen_range(0.16..0.44);
            let vel = Vec3::new(rng.gen_range(-7.5..7.5), rng.gen_range(1.0..8.0), rng.gen_range(-7.5..7.5));
            self.push_fluid_drop(FluidDrop {
                pos: pos + Vec3::Y * 0.1,
                vel,
                size: rng.gen_range(0.045..0.105),
                life,
                max_life: life,
                color: [0.28, rng.gen_range(0.82..1.0), 1.0, 3.2],
                kind: BloodKind::AlienAcid, // uses MAT_GLOW teardrop mesh for glowing stretched plasma streaks
                gravity: 8.5,
                can_decal: false,
            });
        }
    }

    /// Ionized cyan vapor and crackling spark wake behind a plasma bolt in flight.
    pub fn spawn_plasma_trail(&mut self, pos: Vec3, vel: Vec3) {
        let mut rng = crate::game::dice::dice();
        let back = -vel.normalize_or(Vec3::Z);
        self.push_flame_sprite(FlameSprite {
            pos,
            vel: back * 1.5 + Vec3::new(rng.gen_range(-0.6..0.6), rng.gen_range(-0.4..0.8), rng.gen_range(-0.6..0.6)),
            size: rng.gen_range(0.18..0.28),
            grow: 0.65,
            age: 0.0,
            life: rng.gen_range(0.14..0.24),
            color: [0.22, 0.88, 1.0],
            fire: -1.35,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.4,
            drag: 4.5,
        });
        if rng.gen_bool(0.55) {
            self.push_particle(Particle {
                pos,
                vel: back * 2.5 + Vec3::new(rng.gen_range(-2.2..2.2), rng.gen_range(-1.5..2.0), rng.gen_range(-2.2..2.2)),
                size: rng.gen_range(0.032..0.062),
                life: 0.16,
                max_life: 0.16,
                color: [0.45, 0.96, 1.0, 3.0],
                gravity: 2.0,
                bounce: 0.0,
            });
        }
    }

    /// Blazing W40k-style Melta Gun superheated fusion discharge:
    /// blinding white-gold thermal beam + concentric molten orange sheath + expanding shockwave rings,
    /// intense heat shimmer, triple dynamic point lights, molten slag fountain, blackbody fire plumes,
    /// and a glowing molten scorch crater.
    pub fn spawn_melta_beam(&mut self, muzzle: Vec3, end: Vec3, dir: Vec3, melta_range: bool) {
        let mut rng = crate::game::dice::dice();
        let fwd = dir.normalize_or(Vec3::Z);
        let mid = muzzle.lerp(end, 0.5);
        let boost = if melta_range { 1.35 } else { 1.0 };

        // 1. Persistent animated thermal fusion beam (core + sheath + expanding shock rings)
        self.push_beam(ThermalBeam {
            start: muzzle,
            end,
            age: 0.0,
            life: 0.30,
            radius: if melta_range { 0.24 } else { 0.18 },
        });

        // 2. Blazing dynamic point lights & heavy heat distortion at muzzle, mid-beam, and impact!
        self.push_muzzle_light(MuzzleLight {
            pos: muzzle + fwd * 0.35,
            vel: fwd * 1.5,
            radius: 15.0 * boost,
            color: [1.0, 0.68, 0.20],
            intensity: 5.5 * boost,
            life: 0.28,
            max_life: 0.28,
            heat: 1.45,
        });
        self.push_muzzle_light(MuzzleLight {
            pos: mid,
            vel: Vec3::Y * 0.4,
            radius: 13.0 * boost,
            color: [1.0, 0.54, 0.12],
            intensity: 4.2 * boost,
            life: 0.24,
            max_life: 0.24,
            heat: 1.35,
        });
        self.push_muzzle_light(MuzzleLight {
            pos: end + Vec3::Y * 0.25,
            vel: Vec3::Y * 0.6,
            radius: 16.5 * boost,
            color: [1.0, 0.58, 0.14],
            intensity: 6.2 * boost,
            life: 0.42,
            max_life: 0.42,
            heat: 1.65,
        });

        // 3. Blinding additive flash halos at muzzle and impact point
        self.push_flame_sprite(FlameSprite {
            pos: muzzle + fwd * 0.25,
            vel: fwd * 2.5,
            size: 1.05 * boost,
            grow: 3.4,
            age: 0.0,
            life: 0.14,
            color: [1.0, 0.90, 0.55],
            fire: -3.2,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.0,
            drag: 2.5,
        });
        self.push_flame_sprite(FlameSprite {
            pos: end + Vec3::Y * 0.15,
            vel: Vec3::Y * 0.6,
            size: 1.45 * boost,
            grow: 6.0,
            age: 0.0,
            life: 0.22,
            color: [1.0, 0.72, 0.22],
            fire: -3.8,
            turn: 0.0,
            spin: 0.0,
            dense: 1.0,
            buoyancy: 0.4,
            drag: 2.2,
        });

        // 4. Superheated blackbody fire + curling thermal vapor along the beam and at the impact crater
        for k in 0..6 {
            let t = (k as f32 + 0.5) / 6.0;
            let p = muzzle.lerp(end, t);
            let shade = rng.gen_range(0.08..0.16);
            let life = rng.gen_range(0.45..0.82);
            self.push_flame_sprite(FlameSprite {
                pos: p + Vec3::new(rng.gen_range(-0.2..0.2), rng.gen_range(-0.15..0.2), rng.gen_range(-0.2..0.2)),
                vel: fwd * rng.gen_range(1.5..4.0) + Vec3::Y * rng.gen_range(1.4..3.2),
                size: rng.gen_range(0.32..0.54) * boost,
                grow: rng.gen_range(1.1..1.8),
                age: 0.0,
                life,
                color: [shade; 3],
                fire: life * 0.68,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.4..2.4),
                dense: 0.88,
                buoyancy: 2.8,
                drag: 2.4,
            });
        }
        // Impact fireball plumes
        for _ in 0..5 {
            let off = Vec3::new(rng.gen_range(-0.55..0.55), rng.gen_range(0.05..0.45), rng.gen_range(-0.55..0.55));
            let life = rng.gen_range(0.65..1.15);
            self.push_flame_sprite(FlameSprite {
                pos: end + off,
                vel: off * 3.2 - fwd * rng.gen_range(1.0..3.5) + Vec3::Y * rng.gen_range(2.2..5.0),
                size: rng.gen_range(0.45..0.78) * boost,
                grow: rng.gen_range(1.4..2.2),
                age: 0.0,
                life,
                color: [0.09, 0.08, 0.08],
                fire: life * 0.72,
                turn: rng.gen_range(0.0..std::f32::consts::TAU),
                spin: rng.gen_range(-2.5..2.5),
                dense: 0.92,
                buoyancy: 3.4,
                drag: 2.1,
            });
        }

        // 5. Glowing molten slag crater decal
        let gy = terrain_height(end.x, end.z);
        if (end.y - gy).abs() < 3.0 {
            self.push_decal(
                Decal {
                    pos: Vec3::new(end.x, gy + 0.025, end.z),
                    normal: Vec3::Y,
                    radius: rng.gen_range(1.15..1.65) * boost,
                    rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                    kind: DecalKind::Scorch,
                    color: [1.0, 0.42, 0.08, 0.96],
                },
                42.0,
            );
        }

        // 6. Massive incandescent molten slag shower (GPU compute sparks + stretched molten droplets)
        self.push_gpu_burst(ParticleBurst {
            pos: end + Vec3::Y * 0.2,
            vel: -fwd * 3.0 + Vec3::Y * 5.2,
            spread: 8.5 * boost,
            count: 64,
            color: [3.2, 1.45, 0.22, 0.98],
            size: 0.058,
            lifetime: 1.05,
            gravity: 13.0,
            bounce: 0.58,
        });
        for _ in 0..22 {
            let life = rng.gen_range(0.28..0.72);
            let vel = -fwd * rng.gen_range(1.5..6.5)
                + Vec3::new(rng.gen_range(-6.5..6.5), rng.gen_range(1.8..8.5), rng.gen_range(-6.5..6.5));
            self.push_fluid_drop(FluidDrop {
                pos: end + Vec3::Y * 0.12,
                vel,
                size: rng.gen_range(0.055..0.135),
                life,
                max_life: life,
                color: [1.0, rng.gen_range(0.48..0.88), 0.12, 3.2],
                kind: BloodKind::AlienAcid, // MAT_GLOW stretched incandescent slag globule
                gravity: 14.0,
                can_decal: false,
            });
        }
    }

    /// A bullet that reached the ground: earthen impact decal, billowing dust puff, and soil clods.
    pub fn spawn_dirt(&mut self, pos: Vec3) {
        let mut rng = crate::game::dice::dice();
        self.push_decal(
            Decal {
                pos: pos + Vec3::Y * 0.02,
                normal: Vec3::Y,
                radius: rng.gen_range(0.12..0.20),
                rotation: rng.gen_range(0.0..std::f32::consts::TAU),
                kind: DecalKind::BulletHole,
                color: [0.30, 0.25, 0.19, 0.84],
            },
            20.0,
        );
        self.push_flame_sprite(FlameSprite {
            pos: pos + Vec3::Y * 0.10,
            vel: Vec3::new(rng.gen_range(-0.35..0.35), rng.gen_range(1.2..2.2), rng.gen_range(-0.35..0.35)),
            size: 0.22,
            grow: 0.72,
            age: 0.0,
            life: rng.gen_range(0.36..0.62),
            color: [0.48, 0.42, 0.32],
            fire: 0.0,
            turn: rng.gen_range(0.0..std::f32::consts::TAU),
            spin: rng.gen_range(-1.5..1.5),
            dense: 0.46,
            buoyancy: 0.4,
            drag: 3.0,
        });
        self.push_gpu_burst(ParticleBurst {
            pos: pos + Vec3::Y * 0.06,
            vel: Vec3::new(0.0, 3.8, 0.0),
            spread: 2.8,
            count: 14,
            color: [0.42, 0.35, 0.25, 0.94],
            size: 0.052,
            lifetime: 0.58,
            gravity: 15.0,
            bounce: 0.08,
        });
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

    /// Stamps an alternating left/right boot impression decal onto soft natural ground or snow.
    pub fn spawn_footprint(&mut self, pos: Vec3, yaw: f32, right_foot: bool, snow: bool) {
        let surface = if snow { FootprintSurface::Snow } else { FootprintSurface::Mud };
        self.spawn_footprint_on(pos, yaw, right_foot, surface);
    }

    /// Stamps a surface-tinted alternating left/right boot impression decal (`±0.14 m` lateral offset)
    /// fading cleanly over 45–90 seconds.
    pub fn spawn_footprint_on(&mut self, pos: Vec3, yaw: f32, right_foot: bool, surface: FootprintSurface) {
        let side = if right_foot { 0.14 } else { -0.14 };
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let p = pos + right * side;
        let gy = terrain_height(p.x, p.z);
        let (color, life) = match surface {
            FootprintSurface::Snow => ([0.50, 0.62, 0.80, 0.58], 72.0),
            FootprintSurface::Sand => ([0.54, 0.42, 0.24, 0.52], 52.0),
            FootprintSurface::Mud => ([0.16, 0.12, 0.08, 0.62], 64.0),
        };
        #[cfg(feature = "local-water-optics")]
        let kind = if right_foot { DecalKind::FootprintRight } else { DecalKind::FootprintLeft };
        #[cfg(not(feature = "local-water-optics"))]
        let kind = DecalKind::Footprint;
        self.push_decal(
            Decal {
                pos: Vec3::new(p.x, gy + 0.02, p.z),
                normal: Vec3::Y,
                radius: 0.21,
                rotation: yaw,
                kind,
                color,
            },
            life,
        );
    }

    /// Stamps dual left/right tire tread impressions onto soft natural ground or snow.
    pub fn spawn_tire_track(&mut self, pos: Vec3, yaw: f32, half_width: f32, snow: bool, last_track_pos: &mut Option<Vec3>) {
        if last_track_pos.is_some_and(|last| pos.distance_squared(last) < 0.46 * 0.46) {
            return;
        }
        *last_track_pos = Some(pos);
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        let color = if snow { [0.54, 0.62, 0.74, 0.56] } else { [0.18, 0.15, 0.11, 0.54] };
        let w = half_width.clamp(0.45, 1.45);
        for s in [-1.0f32, 1.0] {
            let p = pos + right * (s * w);
            let gy = terrain_height(p.x, p.z);
            self.push_decal(
                Decal {
                    pos: Vec3::new(p.x, gy + 0.02, p.z),
                    normal: Vec3::Y,
                    radius: 0.36,
                    rotation: yaw,
                    kind: DecalKind::TireTrack,
                    color,
                },
                34.0,
            );
        }
    }

    /// Subtle ground-hugging dust puff kicked up by sprinting boots on natural/soft ground.
    pub fn spawn_step_dust(&mut self, pos: Vec3, vel_xz: Vec2) {
        let mut rng = crate::game::dice::dice();
        let back = -vel_xz.normalize_or_zero();
        let shade = rng.gen_range(0.42..0.54);
        self.push_flame_sprite(FlameSprite {
            pos: pos + Vec3::new(rng.gen_range(-0.12..0.12), 0.08, rng.gen_range(-0.12..0.12)),
            vel: Vec3::new(back.x * 0.75 + rng.gen_range(-0.25..0.25), rng.gen_range(0.35..0.75), back.y * 0.75 + rng.gen_range(-0.25..0.25)),
            size: rng.gen_range(0.12..0.18),
            grow: 0.48,
            age: 0.0,
            life: rng.gen_range(0.28..0.44),
            color: [shade, shade * 0.92, shade * 0.78],
            fire: 0.0,
            turn: rng.gen_range(0.0..std::f32::consts::TAU),
            spin: rng.gen_range(-1.8..1.8),
            dense: 0.28,
            buoyancy: 0.25,
            drag: 3.4,
        });
        for _ in 0..2 {
            let life = rng.gen_range(0.16..0.30);
            self.push_particle(Particle {
                pos: pos + Vec3::Y * 0.06,
                vel: Vec3::new(back.x * rng.gen_range(0.6..1.6) + rng.gen_range(-0.5..0.5), rng.gen_range(0.6..1.6), back.y * rng.gen_range(0.6..1.6) + rng.gen_range(-0.5..0.5)),
                size: rng.gen_range(0.035..0.065),
                life,
                max_life: life,
                color: [0.48, 0.42, 0.32, 0.80],
                gravity: 11.0,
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
        self.hud_clock += dt;
        self.blast.1 = (self.blast.1 - dt * 3.2).max(0.0);
        self.damage_vignette = (self.damage_vignette - dt * 1.9).max(0.0);
        self.dazzle = (self.dazzle - dt).max(0.0);
        self.damage_dir_timer = (self.damage_dir_timer - dt * 1.4).max(0.0);
        self.hit_marker = (self.hit_marker - dt * 7.0).max(0.0);
        self.kill_marker = (self.kill_marker - dt * 4.5).max(0.0);
        self.head_marker = (self.head_marker - dt * 1.8).max(0.0);

        // Drain delayed ghost-HP trails on enemies and player
        for g in &mut self.ghost_bars {
            if g.ttl <= 0.0 {
                continue;
            }
            g.ttl = (g.ttl - dt).max(0.0);
            g.flash = (g.flash - dt * 4.8).max(0.0);
            if g.hold > 0.0 {
                g.hold = (g.hold - dt).max(0.0);
            } else {
                g.ghost = (g.ghost - dt * 1.35).max(g.last_hp);
            }
        }
        if self.player_hp_hold > 0.0 {
            self.player_hp_hold = (self.player_hp_hold - dt).max(0.0);
        } else {
            self.player_hp_ghost = (self.player_hp_ghost - dt * 0.95).max(self.player_hp_last);
        }

        // Draw order does not matter, so the dead are swap-removed. The element moved
        // into slot `i` has not been stepped yet and is handled next.
        let mut i = 0;
        while i < self.muzzle_lights.len() {
            let l = &mut self.muzzle_lights[i];
            l.life -= dt;
            if l.life > 0.0 {
                l.pos += l.vel * dt;
                i += 1;
            } else {
                self.muzzle_lights.swap_remove(i);
            }
        }

        let mut i = 0;
        while i < self.flames.len() {
            let f = &mut self.flames[i];
            f.age += dt;
            if f.age < f.life {
                f.vel *= (1.0 - f.drag * dt).max(0.0);
                f.vel.y += f.buoyancy * dt;
                if f.fire >= 0.0 && f.buoyancy > 0.0 {
                    let gust = 0.85 + 0.30 * (self.hud_clock * 1.4 + f.pos.x * 0.17 + f.pos.z * 0.13).sin();
                    let w = self.wind * gust * (0.45 + 0.55 * (f.age / f.life));
                    f.vel.x += w.x * dt;
                    f.vel.z += w.y * dt;
                }
                f.pos += f.vel * dt;
                f.size += f.grow * dt;
                f.turn += f.spin * dt;
                i += 1;
            } else {
                self.flames.swap_remove(i);
            }
        }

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
        while i < self.beams.len() {
            self.beams[i].age += dt;
            if self.beams[i].age < self.beams[i].life {
                i += 1;
            } else {
                self.beams.swap_remove(i);
            }
        }

        // EBT rhythmic arterial spurts: pulse 3-4 bursts of glossy droplets on fatal/headshot wounds
        let mut spurt_drops = [(Vec3::ZERO, Vec3::ZERO, BloodKind::Human); 12];
        let mut n_spurt = 0usize;
        let mut i = 0;
        while i < self.spurts.len() {
            let sp = &mut self.spurts[i];
            sp.age += dt;
            if sp.age >= sp.life {
                self.spurts.swap_remove(i);
                continue;
            }
            sp.next_pulse -= dt;
            if sp.next_pulse <= 0.0 {
                sp.next_pulse = 0.22;
                let fade = (1.0 - sp.age / sp.life).clamp(0.25, 1.0);
                for _ in 0..3 {
                    if n_spurt < spurt_drops.len() {
                        spurt_drops[n_spurt] = (sp.pos, sp.dir * (3.6 * fade), sp.kind);
                        n_spurt += 1;
                    }
                }
            }
            i += 1;
        }
        if n_spurt > 0 {
            let mut rng = crate::game::dice::dice();
            for &(pos, base_vel, kind) in &spurt_drops[..n_spurt] {
                let dark = rng.gen_range(0.55..1.0);
                let col = match kind {
                    BloodKind::AlienAcid => [0.60 * dark, 0.90 * dark, 0.05 * dark, 1.0],
                    BloodKind::Zombie => [0.24 * dark, 0.009 * dark, 0.012 * dark, 1.0],
                    BloodKind::Human => [0.52 * dark, 0.014 * dark, 0.012 * dark, 1.0],
                    BloodKind::MachineOil => [0.025, 0.025, 0.032, 1.0],
                };
                let vel = base_vel + Vec3::new(rng.gen_range(-1.1..1.1), rng.gen_range(0.4..1.8), rng.gen_range(-1.1..1.1));
                let life = rng.gen_range(0.32..0.58);
                self.push_fluid_drop(FluidDrop {
                    pos,
                    vel,
                    size: rng.gen_range(0.016..0.032),
                    life,
                    max_life: life,
                    color: col,
                    kind,
                    gravity: 16.5,
                    can_decal: true,
                });
                self.push_gpu_burst(ParticleBurst {
                    pos,
                    vel: base_vel * 1.1,
                    spread: 1.8,
                    count: 14,
                    color: [col[0], col[1], col[2], 0.95],
                    size: 0.012,
                    lifetime: 0.36,
                    gravity: 15.0,
                    bounce: 0.05,
                });
            }
        }

        // Advance active radial foliage shockwaves.
        for fb in &mut self.foliage_blasts {
            if fb.max_age > 0.0 {
                fb.age += dt;
                if fb.age >= fb.max_age {
                    fb.max_age = 0.0;
                    fb.strength = 0.0;
                }
            }
        }

        // EBT screen blood droplets: slowly drip downward and fade out
        let mut i = 0;
        while i < self.screen_blood.len() {
            let sb = &mut self.screen_blood[i];
            sb.age += dt;
            if sb.age >= sb.life {
                self.screen_blood.swap_remove(i);
                continue;
            }
            // Drip accelerates slightly after initial splash, then slows as it dries
            let flow = (1.0 - sb.age / sb.life).clamp(0.0, 1.0);
            sb.y += sb.drip_speed * flow * dt;
            i += 1;
        }

        // Velocity-stretched fluid droplets: splatter into wet ground decals on impact!
        let mut splats = [(Vec3::ZERO, 0.0f32, BloodKind::Zombie); 8];
        let mut n_splats = 0usize;
        let mut i = 0;
        while i < self.fluid_drops.len() {
            let d = &mut self.fluid_drops[i];
            d.life -= dt;
            if d.life <= 0.0 {
                self.fluid_drops.swap_remove(i);
                continue;
            }
            d.vel.y -= d.gravity * dt;
            d.pos += d.vel * dt;
            let rest = d.size * 0.35;
            if d.pos.y < ceiling + rest {
                let ground = terrain_height(d.pos.x, d.pos.z) + rest;
                if d.pos.y < ground {
                    if d.can_decal && n_splats < splats.len() {
                        splats[n_splats] = (Vec3::new(d.pos.x, ground - rest + 0.02, d.pos.z), (d.size * 3.2).clamp(0.18, 0.52), d.kind);
                        n_splats += 1;
                    }
                    self.fluid_drops.swap_remove(i);
                    continue;
                }
            }
            i += 1;
        }
        for &(at, radius, kind) in &splats[..n_splats] {
            let (dkind, dcol) = match kind {
                BloodKind::AlienAcid => (DecalKind::Blood, [0.64, 0.92, 0.06, 0.94]),
                BloodKind::Zombie => (DecalKind::Blood, [0.24, 0.012, 0.015, 0.92]),
                BloodKind::MachineOil => (DecalKind::Blood, [0.03, 0.03, 0.04, 0.92]),
                BloodKind::Human => (DecalKind::Blood, [0.48, 0.022, 0.022, 0.90]),
            };
            self.push_decal(
                Decal {
                    pos: at,
                    normal: Vec3::Y,
                    radius,
                    rotation: (at.x * 7.3 + at.z * 5.1).rem_euclid(std::f32::consts::TAU),
                    kind: dkind,
                    color: dcol,
                },
                48.0,
            );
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
        for fb in &self.foliage_blasts {
            if fb.max_age > 0.0 {
                let t = (fb.age / fb.max_age).clamp(0.0, 1.0);
                let radius = fb.max_radius * (0.30 + 0.70 * t.sqrt());
                let power = fb.strength * (1.0 - t) * (1.0 - t);
                renderer.push_foliage_blast(fb.pos, radius, power);
            }
        }
        renderer.push_point_light(self.blast.0 + Vec3::Y * 0.6, 14.0, [1.0, 0.58, 0.24], 4.5 * self.blast.1);
        if self.blast.1 > 0.01 {
            renderer.push_heat_source(self.blast.0 + Vec3::Y * 0.8, 8.5, 1.5 * self.blast.1);
        }
        // Dynamic point lights & heat shimmer from every firing weapon
        for l in &self.muzzle_lights {
            let k = (l.life / l.max_life).clamp(0.0, 1.0);
            // Fast initial flash peak with smooth exponential-like falloff.
            let power = k * k;
            renderer.push_point_light(l.pos, l.radius, l.color, l.intensity * power);
            if l.heat > 0.01 {
                renderer.push_heat_source(l.pos, (l.radius * 0.28).clamp(1.2, 4.5), l.heat * k);
            }
        }
        // Billowing blackbody fire, gunsmoke wisps, and additive volumetric muzzle glow halos (`sprite.wgsl`)
        for f in &self.flames {
            let k = (f.age / f.life).clamp(0.0, 1.0);
            if f.fire < 0.0 {
                // Pure additive glow halo in the air
                let strength = (-f.fire) * (1.0 - k) * (1.0 - k);
                if strength > 0.01 {
                    let col = f.color.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
                    renderer.submit_sprite(Sprite {
                        pos: f.pos.to_array(),
                        size: f.size,
                        color: [col[0], col[1], col[2], 255],
                        turn: 0.0,
                        heat: -strength,
                        erosion: 0.0,
                    });
                }
            } else {
                // Blackbody fire cooling into 6-way lit smoke
                let grown = 0.55 + 0.45 * (f.age / 0.08).min(1.0);
                let heat = if f.fire > 0.0 && f.age < f.fire {
                    1.0 - 0.65 * (f.age / f.fire)
                } else if f.fire > 0.0 {
                    (0.35 - (f.age - f.fire) * 1.4).max(0.0)
                } else {
                    0.0
                };
                let color = f.color.map(|c| ((c + 0.18 * k).min(1.0) * 255.0) as u8);
                let fade = (1.0 - k) * (1.0 - k * 0.35);
                renderer.submit_sprite(Sprite {
                    pos: f.pos.to_array(),
                    size: f.size * grown * 1.65,
                    color: [color[0], color[1], color[2], (f.dense * fade.clamp(0.0, 1.0) * 255.0) as u8],
                    turn: f.turn,
                    heat,
                    erosion: k * k * 0.72,
                });
            }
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

        // Blazing Melta thermal fusion beams (concentric white-gold core + molten orange sheath + expanding thermal rings)
        for b in &self.beams {
            let delta = b.end - b.start;
            let len = delta.length();
            if len < 0.05 {
                continue;
            }
            let dir = delta / len;
            let rot = Quat::from_rotation_arc(Vec3::Z, dir);
            let k = (b.age / b.life).clamp(0.0, 1.0);
            let fade = (1.0 - k) * (1.0 - k * 0.45);
            let mid = b.start + delta * 0.5;

            // Inner blinding white-yellow thermal core
            let core_r = b.radius * (0.52 + 0.35 * (1.0 - k)) * (0.4 + 0.6 * fade);
            let m_core = Mat4::from_scale_rotation_translation(Vec3::new(core_r * 10.5, core_r * 10.5, len / 1.8), rot, mid);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m_core, [1.0, 0.96, 0.72, 1.1 + 3.4 * fade]), mid, len * 0.55 + 1.0);

            // Outer molten orange-crimson superheated plasma sheath
            let sheath_r = b.radius * (1.15 + 0.95 * k) * (0.35 + 0.65 * fade);
            let m_sheath = Mat4::from_scale_rotation_translation(Vec3::new(sheath_r * 11.5, sheath_r * 11.5, len / 1.8), rot, mid);
            renderer.submit(MeshId::Tracer, InstanceRaw::new(m_sheath, [1.0, 0.46, 0.08, 1.05 + 2.1 * fade]), mid, len * 0.55 + 1.0);

            // Expanding glowing thermal shockwave halos spaced along the beam
            let rings = ((len / 2.2) as usize).clamp(3, 8);
            for r in 0..rings {
                let frac = (r as f32 + 0.5) / rings as f32;
                let p = b.start.lerp(b.end, frac);
                let pulse = (0.45 + 1.35 * k) * (0.75 + 0.25 * (frac * 12.0 + b.age * 28.0).sin());
                renderer.submit_sprite(Sprite {
                    pos: p.to_array(),
                    size: b.radius * 3.8 * pulse,
                    color: [255, (185.0 - 75.0 * k) as u8, (65.0 - 45.0 * k).max(10.0) as u8, 255],
                    turn: 0.0,
                    heat: -(2.4 * fade),
                    erosion: 0.0,
                });
            }
        }

        // Velocity-stretched wet glossy blood & glowing corrosive acid fluid streaks
        for d in &self.fluid_drops {
            let frac = (d.life / d.max_life).clamp(0.0, 1.0);
            let speed = d.vel.length();
            let dir = if speed > 0.05 { d.vel / speed } else { Vec3::NEG_Y };
            let rot = Quat::from_rotation_arc(Vec3::Z, dir);
            let r = d.size * (0.55 + 0.45 * frac);
            let stretch = (1.0 + speed * 0.24).clamp(0.85, 4.4);
            let model = Mat4::from_scale_rotation_translation(Vec3::new(r, r, r * stretch), rot, d.pos);
            // Only HDR/emissive energy streaks (plasma arcs, molten melta slag, robot electric arcs) use MAT_GLOW.
            // Organic blood and yellowish-green alien acid use wet non-glowing MAT_RESIN (`BloodDrop`).
            let mesh = if d.color[3] > 1.0 { MeshId::AcidDrop } else { MeshId::BloodDrop };
            let col = if d.color[3] > 1.0 {
                [d.color[0], d.color[1], d.color[2], 1.1 + (d.color[3] - 1.0) * frac]
            } else {
                [d.color[0], d.color[1], d.color[2], d.color[3]]
            };
            renderer.submit(mesh, InstanceRaw::new(model, col), d.pos, r * stretch + 0.2);
        }

        // Particles (concrete sparks, dust, muzzle flecks, flames)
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

    /// Updates and returns `(ghost_ratio, hit_flash)` for enemy slot `id`.
    fn sample_ghost_bar(&mut self, id: usize, hp: f32) -> (f32, f32) {
        let hp = hp.clamp(0.0, 1.0);
        if let Some(g) = self.ghost_bars.iter_mut().find(|g| g.ttl > 0.0 && g.id == id) {
            if hp < g.last_hp - 0.005 {
                g.ghost = g.ghost.max(g.last_hp);
                g.hold = 0.22;
                g.flash = 1.0;
            } else if hp > g.last_hp + 0.05 {
                g.ghost = hp;
            }
            g.last_hp = hp;
            g.ttl = 2.0;
            return (g.ghost.max(hp), g.flash);
        }
        // Allocate into an expired slot, or evict the stalest one
        let slot = self
            .ghost_bars
            .iter_mut()
            .min_by(|a, b| a.ttl.total_cmp(&b.ttl))
            .expect("ghost_bars is non-empty");
        *slot = GhostBar { id, ghost: 1.0, last_hp: hp, hold: 0.22, flash: 1.0, ttl: 2.0 };
        (1.0, 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_hud(
        &mut self,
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
        // Track player HP ghost trail
        let cur_hp = (player.hp / player.max_hp.max(1.0)).clamp(0.0, 1.0);
        if cur_hp < self.player_hp_last - 0.005 {
            self.player_hp_ghost = self.player_hp_ghost.max(self.player_hp_last);
            self.player_hp_hold = 0.28;
        } else if cur_hp > self.player_hp_last + 0.005 {
            self.player_hp_ghost = self.player_hp_ghost.max(cur_hp);
        }
        self.player_hp_last = cur_hp;

        // 1. Diegetic visor-style world-space health bars above damaged hostiles
        let cam_pos = camera.eye_position();
        let draw_unit_bar = |r: &mut Renderer,
                             uv: Vec2,
                             dist: f32,
                             ratio: f32,
                             ghost: f32,
                             flash: f32,
                             ally: bool,
                             selected: bool,
                             downed: bool,
                             heavy: bool| {
            let punch = 1.0 + flash * 0.14;
            let scale = (22.0 / dist.max(6.0)).clamp(0.68, 1.32) * punch;
            let w = (if ally { 0.044 } else if heavy { 0.052 } else { 0.040 }) * scale;
            let h = (if ally { 0.0086 } else if heavy { 0.0092 } else { 0.0074 }) * scale;
            let pad_x = 0.0022 / aspect;
            let pad_y = 0.0024;
            let frame = [uv.x - w * 0.5 - pad_x, uv.y - h * 0.5 - pad_y, w + pad_x * 2.0, h + pad_y * 2.0];

            // Subtle holographic glow & recessed dark visor backing
            if flash > 0.15 {
                r.submit_hud_glow(frame, 0.014, [1.0, 0.90, 0.65, flash * 0.50]);
            } else if selected {
                r.submit_hud_glow(frame, 0.012, ui::fade(ui::AMBER, 0.42));
            } else if downed || heavy {
                r.submit_hud_glow(frame, 0.012, ui::fade(ui::RED, if downed { 0.48 } else { 0.34 }));
            }
            r.submit_hud_round(
                frame,
                0.0032,
                ui::hex(0x0B131A, if selected { 0.92 } else { 0.80 }),
                ui::hex(0x05090E, if selected { 0.95 } else { 0.86 }),
            );

            // Diegetic corner L-brackets (bright white-gold pulse on impact)
            let bracket_col = if flash > 0.25 {
                [1.0, 0.94, 0.72, 0.96]
            } else if downed {
                ui::RED
            } else if selected || heavy {
                ui::AMBER
            } else if ally {
                ui::fade(ui::CYAN, 0.72)
            } else {
                ui::fade(ui::RED, 0.62)
            };
            let bw = 0.0045 / aspect;
            let bt = 0.0014;
            r.submit_hud_rect(frame[0], frame[1], bw, bt, bracket_col);
            r.submit_hud_rect(frame[0] + frame[2] - bw, frame[1], bw, bt, bracket_col);
            r.submit_hud_rect(frame[0], frame[1] + frame[3] - bt, bw, bt, bracket_col);
            r.submit_hud_rect(frame[0] + frame[2] - bw, frame[1] + frame[3] - bt, bw, bt, bracket_col);

            // Dynamic health color ramp
            let ratio = ratio.clamp(0.0, 1.0);
            let ghost = ghost.clamp(ratio, 1.0);
            let fill_col = if flash > 0.55 {
                [1.0, 0.92, 0.78, 0.98]
            } else if downed {
                [1.0, 0.58, 0.14, 0.98]
            } else if ally {
                if ratio > 0.60 {
                    ui::GREEN
                } else if ratio > 0.30 {
                    ui::hex(0xFFCA66, 1.0)
                } else {
                    ui::RED
                }
            } else if heavy {
                [1.0, 0.24, 0.10, 0.98]
            } else if ratio > 0.55 {
                [0.98, 0.30, 0.18, 0.96]
            } else {
                [0.96, 0.12, 0.12, 0.98]
            };

            // 4 segmented visor cells (with Souls/XCOM-style delayed ghost damage trail)
            let segs = 4;
            let gap = 0.0016 / aspect;
            let seg_w = (w - gap * (segs - 1) as f32) / segs as f32;
            let x0 = uv.x - w * 0.5;
            let y0 = uv.y - h * 0.5;
            for s in 0..segs {
                let sx = x0 + s as f32 * (seg_w + gap);
                r.submit_hud_rect(sx, y0, seg_w, h, ui::fade(ui::INK, 0.14));
                let ghost_fill = (ghost * segs as f32 - s as f32).clamp(0.0, 1.0);
                if ghost_fill > 0.001 {
                    r.submit_hud_rect(sx, y0, seg_w * ghost_fill, h, [1.0, 0.88, 0.56, 0.86]);
                }
                let seg_fill = (ratio * segs as f32 - s as f32).clamp(0.0, 1.0);
                if seg_fill > 0.001 {
                    let fw = seg_w * seg_fill;
                    r.submit_hud_rect(sx, y0, fw, h, fill_col);
                    // Crisp bright top specular line
                    r.submit_hud_rect(sx, y0, fw, (h * 0.28).max(0.0012), ui::fade(ui::INK, 0.36));
                }
            }

            // Heavy-target twin side threat pips
            if heavy && !ally {
                let pip = 0.0026;
                r.submit_hud_rect(frame[0] - pip * 1.4 / aspect, uv.y - pip * 0.5, pip / aspect, pip, ui::AMBER);
                r.submit_hud_rect(frame[0] + frame[2] + pip * 0.4 / aspect, uv.y - pip * 0.5, pip / aspect, pip, ui::AMBER);
            }

            // Leading-edge bright tick pip for quick damage read
            if ratio > 0.03 && ratio < 0.98 {
                let tip_x = x0 + w * ratio - 0.0012 / aspect;
                r.submit_hud_rect(tip_x, y0 - 0.0008, 0.0018 / aspect, h + 0.0016, ui::fade(ui::INK, 0.92));
            }
        };

        zombies.for_each_damaged_hud(|id, head_pos, ratio, heavy| {
            let Some(uv) = camera.world_to_screen01(head_pos) else {
                return;
            };
            if !(0.02..=0.98).contains(&uv.x) || !(0.04..=0.94).contains(&uv.y) {
                return;
            }
            let dist = head_pos.distance(cam_pos);
            if dist > 68.0 {
                return;
            }
            let (ghost, flash) = self.sample_ghost_bar(id, ratio);
            draw_unit_bar(renderer, uv, dist, ratio, ghost, flash, false, false, false, heavy);
        });

        // 1a-ii. Diegetic Company-of-Heroes-style suppression indicator (`PINNED` / amber chevron)
        zombies.for_each_suppressed(|pos, sup| {
            let Some(uv) = camera.world_to_screen01(pos) else {
                return;
            };
            if !(0.03..=0.97).contains(&uv.x) || !(0.05..=0.93).contains(&uv.y) {
                return;
            }
            let dist = pos.distance(cam_pos);
            if dist > 62.0 {
                return;
            }
            let pinned = sup >= 0.72;
            let col = if pinned { [1.0, 0.24, 0.16, 0.96] } else { [1.0, 0.76, 0.22, 0.92] };
            let tag = if pinned { "PINNED" } else { "SUPP" };
            let ch = if pinned { 0.0125 } else { 0.0105 };
            let w = (if pinned { 0.048 } else { 0.036 }) / aspect;
            let h = ch + 0.006;
            renderer.submit_hud_round(
                [uv.x - w * 0.5, uv.y - h * 0.5, w, h],
                0.003,
                ui::hex(0x0A1016, 0.84),
                ui::hex(0x05090E, 0.90),
            );
            renderer.submit_hud_rect(uv.x - w * 0.5, uv.y - h * 0.5, w, 0.0014, col);
            draw_text_centered(renderer, tag, uv.x, uv.y - ch * 0.5, ch * 0.68 / aspect, ch, col);
        });

        // 1b. Diegetic visor-style world-space health bars above damaged, downed, or selected allies
        allies.for_each_bar(|head_pos, ratio, vital, selected| {
            let Some(uv) = camera.world_to_screen01(head_pos) else {
                return;
            };
            if !(0.02..=0.98).contains(&uv.x) || !(0.04..=0.94).contains(&uv.y) {
                return;
            }
            let dist = head_pos.distance(cam_pos);
            let downed = !matches!(vital, Vital::Up);
            draw_unit_bar(renderer, uv, dist, ratio, ratio, 0.0, true, selected, downed, false);

            if let Vital::Down(left) | Vital::Arrest(left) = vital {
                // Medical cross + countdown badge above downed soldier
                let cross = if matches!(vital, Vital::Arrest(_)) {
                    [0.96, 0.96, 1.0, 0.98]
                } else {
                    [1.0, 0.22, 0.16, 0.98]
                };
                let (s, y) = (0.020, uv.y - 0.028);
                renderer.submit_hud_round(
                    [uv.x - s * 0.72 / aspect, y - s * 0.72, s * 1.44 / aspect, s * 1.44],
                    s * 0.35,
                    ui::hex(0x0B131A, 0.88),
                    ui::hex(0x05090E, 0.92),
                );
                renderer.submit_hud_rect(uv.x - s * 0.45 / aspect, y - s * 0.15, s * 0.90 / aspect, s * 0.30, cross);
                renderer.submit_hud_rect(uv.x - s * 0.15 / aspect, y - s * 0.45, s * 0.30 / aspect, s * 0.90, cross);
                let mut t = StackText::<8>::new();
                let _ = write!(t, "{left:.0}S");
                draw_text(renderer, t.as_str(), uv.x + s * 0.85 / aspect, y - 0.007, 0.0095 / aspect, 0.0135, [1.0, 0.86, 0.62, 0.96]);
            }
        });

        // 2. Status of the player, top left
        let chest = if display == super::hud::Display::Suit && !camera.is_fps()
            && !camera.is_command() && player.alive && !player.riding
        {
            camera.world_to_screen01(player.world_pos().lerp(player.eye_world_pos(), 0.72))
        } else {
            None
        };
        super::combat_ui::instruments(renderer, player, allies.count(), menu_open,
            display, chest, camera.is_command(), camera.is_fps(),
            self.player_hp_ghost, self.damage_vignette);

        // 3. Top-right wave progress bar & wave pips (nobody attacks on the open sea)
        if !matches!(zombies.map_id, MapId::Carrier | MapId::ModelLab) {
            // The wave, or the pause before the next one
            let (w, x, y) = (0.165, 0.988 - 0.165, 0.016);
            let clear = ui::fade(ui::DARK, 0.0);
            let dark = ui::fade(ui::DARK, 0.68);
            renderer.submit_hud_gradient([x - 0.044, 0.0, w + 0.056, 0.092], [clear, dark, clear, clear]);
            let mut text = StackText::<24>::new();
            let _ = write!(text, "WAVE {}", zombies.wave);
            ui::text(renderer, text.as_str(), x + 0.012, y + 0.012, 0.0210, ui::INK);
            text.clear();
            let (share, color) = if zombies.wave_pause > 0.0 {
                let _ = write!(text, "INCOMING");
                (1.0 - (zombies.wave_pause / 2.6).clamp(0.0, 1.0), ui::GREEN)
            } else {
                let left = zombies.remaining_in_wave();
                let _ = write!(text, "{left} LEFT");
                (left as f32 / zombies.total_wave_zombies.max(1) as f32, ui::RED)
            };
            ui::right(renderer, text.as_str(), x + w - 0.012, y + 0.015, 0.017, color);
            ui::bar(renderer, [x + 0.012, y + 0.043, w - 0.024, 0.004], share, color);
        }

        // 4. Red screen vignette on player damage (plus rhythmic heartbeat low-HP pulse)
        let hp_ratio = (player.hp / player.max_hp.max(1.0)).clamp(0.0, 1.0);
        let low_hp_pulse = if player.alive && hp_ratio < 0.30 {
            let beat = 0.55 + 0.45 * (self.hud_clock * 7.5).sin().powi(2);
            ((1.0 - hp_ratio / 0.30) * 0.38 * beat).clamp(0.0, 0.38)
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

        // 4a. EBT-style screen-space blood/acid droplets around camera lens periphery
        if !menu_open && !self.screen_blood.is_empty() {
            for sb in &self.screen_blood {
                let t = (sb.age / sb.life).clamp(0.0, 1.0);
                let splash_in = (sb.age / 0.06).clamp(0.0, 1.0);
                let fade_out = ((1.0 - t) / 0.35).clamp(0.0, 1.0);
                let a = splash_in * fade_out * 0.86;
                if a <= 0.01 {
                    continue;
                }
                let (core, edge) = match sb.kind {
                    BloodKind::AlienAcid => ([0.44, 0.72, 0.04, a], [0.24, 0.42, 0.02, a * 0.85]),
                    BloodKind::MachineOil => ([0.015, 0.015, 0.020, a], [0.008, 0.008, 0.010, a * 0.85]),
                    BloodKind::Zombie => ([0.16, 0.006, 0.008, a], [0.07, 0.003, 0.004, a * 0.85]),
                    BloodKind::Human => ([0.34, 0.008, 0.007, a], [0.14, 0.004, 0.004, a * 0.85]),
                };
                let w = sb.size / aspect;
                let h = sb.size * (1.0 + 0.9 * t);
                let main_rect = [sb.x - w * 0.5, sb.y - sb.size * 0.5, w, h];
                renderer.submit_hud_glow(main_rect, sb.size * 0.7, [edge[0], edge[1], edge[2], a * 0.35]);
                renderer.submit_hud_round(main_rect, sb.size * 0.45, core, edge);
                // 2 organic satellite micro-droplets derived deterministically from seed
                for k in 0..2u32 {
                    let h1 = sb.seed.wrapping_mul(2654435761).wrapping_add(k * 97531);
                    let ang = (h1 & 0xFF) as f32 / 255.0 * std::f32::consts::TAU;
                    let dist = sb.size * (0.95 + ((h1 >> 8) & 0xFF) as f32 / 255.0 * 1.1);
                    let ms = sb.size * (0.28 + ((h1 >> 16) & 0xFF) as f32 / 255.0 * 0.24);
                    let sx = sb.x + ang.cos() * dist / aspect;
                    let sy = sb.y + ang.sin() * dist;
                    renderer.submit_hud_round([sx - ms * 0.5 / aspect, sy - ms * 0.5, ms / aspect, ms], ms * 0.5, core, edge);
                }
            }
        }

        // 4b. Directional damage chevron arc around center showing where the last hit came from
        if self.damage_dir_timer > 0.02 && player.alive {
            let cam_fwd = camera.forward_xz().normalize_or(Vec2::Y);
            let cam_right = camera.right_xz().normalize_or(Vec2::X);
            let local_x = self.damage_dir.dot(cam_right);
            let local_y = self.damage_dir.dot(cam_fwd);
            let angle = local_x.atan2(local_y);
            let punch = 1.0 + (self.damage_dir_timer - 0.7).max(0.0) * 0.5;
            let r = 0.112 * punch;
            let a = (self.damage_dir_timer * 0.92).clamp(0.0, 0.92);
            // 5-node curved crimson directional arc (brightest at center, tapering at wings)
            for k in -2i32..=2 {
                let da = angle + k as f32 * 0.11;
                let w_falloff = 1.0 - k.abs() as f32 * 0.28;
                let cx = 0.5 + da.sin() * r / aspect;
                let cy = 0.5 - da.cos() * r;
                let sz = (0.014 + 0.008 * w_falloff) * punch;
                let at = [cx - sz * 0.5 / aspect, cy - sz * 0.5, sz / aspect, sz];
                if k == 0 {
                    renderer.submit_hud_glow(at, 0.032, [1.0, 0.10, 0.08, a * 0.65]);
                }
                renderer.submit_hud_round(
                    at,
                    sz * 0.45,
                    [1.0, 0.24 * w_falloff, 0.16 * w_falloff, a * w_falloff],
                    [0.72, 0.05, 0.04, a * w_falloff],
                );
            }
        }

        // 5. The end of the battle
        if player.is_dead() {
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
        } else if !menu_open && player.alive && !player.grip.down() && !player.thrown.off() {
            // 6. Crisp dynamic crosshair: centered in FPS mode, at mouse cursor in 3rd-person
            let (mx, my) = if camera.is_fps() {
                (0.5, 0.5)
            } else {
                (
                    (mouse_pos.x / screen_w.max(1.0)).clamp(0.0, 1.0),
                    (mouse_pos.y / screen_h.max(1.0)).clamp(0.0, 1.0),
                )
            };
            if camera.is_command() {
                return;
            }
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

            // Dynamic diagonal X hitmarker (scales/punches on hit, gold on headshot, crimson on kill)
            let hm = self.hit_marker.max(self.kill_marker).max(self.head_marker * 0.85);
            if hm > 0.04 {
                let is_kill = self.kill_marker > 0.08;
                let is_head = self.head_marker > 0.12;
                let alpha = (hm * 1.4).clamp(0.0, 1.0);
                let (hcol, inner, span, steps) = if is_kill {
                    ([1.0, 0.18, 0.12, alpha], 0.008 + (1.0 - alpha) * 0.007, 0.015, 6)
                } else if is_head {
                    ([1.0, 0.84, 0.22, alpha], 0.007 + (1.0 - alpha) * 0.005, 0.013, 5)
                } else {
                    ([0.98, 0.99, 1.0, alpha], 0.006 + (1.0 - alpha) * 0.004, 0.010, 4)
                };
                if is_kill || is_head {
                    let gs = (inner + span) * 1.4;
                    renderer.submit_hud_glow(
                        [mx - gs / aspect, my - gs, gs * 2.0 / aspect, gs * 2.0],
                        0.022,
                        [hcol[0], hcol[1], hcol[2], alpha * 0.32],
                    );
                }
                let tick = 0.0026;
                let dark = ui::fade(ui::DARK, alpha * 0.85);
                for sx in [-1.0f32, 1.0] {
                    for sy in [-1.0f32, 1.0] {
                        for k in 0..steps {
                            let d = inner + (k as f32 / steps as f32) * span;
                            let px = mx + sx * d / aspect;
                            let py = my + sy * d;
                            renderer.submit_hud_rect(
                                px - tick * 0.7 / aspect,
                                py - tick * 0.7,
                                tick * 1.4 / aspect,
                                tick * 1.4,
                                dark,
                            );
                            renderer.submit_hud_rect(
                                px - tick * 0.5 / aspect,
                                py - tick * 0.5,
                                tick / aspect,
                                tick,
                                hcol,
                            );
                        }
                    }
                }
            }
            if self.head_marker > 0.02 {
                let a = self.head_marker.min(0.6) / 0.6;
                draw_text_centered(renderer, "HEADSHOT", mx, my + 0.040, 0.0085 / aspect * 1.4, 0.016, [1.0, 0.82, 0.24, a]);
            }
            // With the sights up they are the crosshair: only the dot stays.
            if player.sights > 0.6 {
                let d = 0.0040;
                renderer.submit_hud_round([mx - d / aspect, my - d, 2.0*d/aspect, 2.0*d], d, ui::DARK, ui::DARK);
                renderer.submit_hud_rect(mx - d * 0.5 / aspect, my - d * 0.5, d / aspect, d, [1.0, 0.16, 0.10, 0.95]);
                return;
            }
            // A fine dark keyline keeps the reticle visible against snow and flashes.
            let shadow = ui::fade(ui::DARK, 0.88);
            for sign in [-1.0f32, 1.0] {
                let arm = sign * (spread + len_y * 0.5);
                renderer.submit_hud_rect(mx + (arm - len_y * 0.5 - 0.0013) / aspect, my - th_y, len_x + th_x, th_y * 2.0, shadow);
                renderer.submit_hud_rect(mx - th_x, my + arm - len_y * 0.5 - 0.0013, th_x * 2.0, len_y + th_y, shadow);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_muzzle_emits_light_sprites_and_coalesces() {
        let mut fx = Effects::new();
        for w in WeaponKind::ALL {
            let pos = Vec3::new(w.index() as f32 * 3.0, 1.4, 0.0);
            fx.spawn_weapon_muzzle(pos, Vec3::Z, w);
        }
        assert!(!fx.muzzle_lights.is_empty() && fx.muzzle_lights.len() <= Effects::MAX_MUZZLE_LIGHTS);
        assert!(!fx.flames.is_empty() && fx.flames.len() <= Effects::MAX_FLAME_SPRITES);

        // Rapid fire at the same muzzle position coalesces into a single light slot.
        fx.reset();
        for _ in 0..12 {
            fx.spawn_weapon_muzzle(Vec3::new(1.0, 1.4, 2.0), Vec3::Z, WeaponKind::Gatling);
        }
        assert_eq!(fx.muzzle_lights.len(), 1);

        // Backblast weapons emit both muzzle and rearward lights + plumes.
        fx.reset();
        fx.spawn_weapon_muzzle(Vec3::new(0.0, 1.5, 0.0), Vec3::Z, WeaponKind::Bazooka);
        assert_eq!(fx.muzzle_lights.len(), 2);
        assert!(fx.flames.len() >= 5);

        // All transient lights and flame sprites decay cleanly to zero.
        for _ in 0..80 {
            fx.update(0.02);
        }
        assert!(fx.muzzle_lights.is_empty());
        assert!(fx.flames.is_empty());
    }

    #[test]
    fn flame_jet_emits_blackbody_sprites_and_travelling_lights() {
        let mut fx = Effects::new();
        fx.spawn_flame_jet(Vec3::new(0.0, 1.4, 0.0), Vec3::Z);
        assert_eq!(fx.muzzle_lights.len(), 2);
        assert!(fx.flames.len() >= 5);
        fx.update(0.05);
        assert!(fx.muzzle_lights.iter().any(|l| l.pos.z > 2.6));
    }

    #[test]
    fn species_blood_and_gore_bursts_emit_fluid_drops_mist_and_decals() {
        let mut fx = Effects::new();
        // Alien yellowish-green acid blood emits wet droplets, corrosive vapor mist, and decals (without glowing/shining).
        fx.spawn_blood_kind(Vec3::new(0.0, 1.2, 0.0), Vec2::Y, true, true, BloodKind::AlienAcid);
        assert!(!fx.fluid_drops.is_empty());
        assert!(fx.muzzle_lights.is_empty(), "alien blood should not emit light/shine");
        assert!(fx.flames.len() >= 3, "alien acid should emit non-glowing corrosive vapor mist");
        assert!(!fx.decals.is_empty());

        // Zombie explosion gore burst emits dense blood mist, 30+ fluid streaks, and splatter decals.
        fx.reset();
        fx.spawn_gore_burst(Vec3::new(2.0, 1.0, 2.0), Vec3::ZERO, 1.0, BloodKind::Zombie);
        assert!(fx.fluid_drops.len() >= 25);
        assert!(fx.flames.len() >= 6);
        assert!(fx.decals.len() >= 3);

        for _ in 0..120 {
            fx.update(0.02);
        }
        assert!(fx.fluid_drops.is_empty());
        assert!(fx.flames.is_empty());
    }

    #[test]
    fn ghost_hp_bar_holds_then_drains_and_flashes_on_hit() {
        let mut fx = Effects::new();
        let (ghost0, flash0) = fx.sample_ghost_bar(7, 0.6);
        assert!((ghost0 - 1.0).abs() < 1e-4 && flash0 > 0.9);
        // During hold window, ghost stays high while flash decays
        fx.update(0.10);
        let (ghost1, flash1) = fx.sample_ghost_bar(7, 0.6);
        assert!((ghost1 - 1.0).abs() < 1e-4 && flash1 < flash0);
        // After hold expires, ghost smoothly drains down toward 0.6
        for _ in 0..20 {
            fx.update(0.05);
        }
        let (ghost2, _) = fx.sample_ghost_bar(7, 0.6);
        assert!((ghost2 - 0.6).abs() < 0.02, "ghost bar should drain to current hp, got {ghost2}");
    }

    #[test]
    fn ebt_arterial_spurts_and_screen_blood_emit_and_decay_cleanly() {
        let mut fx = Effects::new();
        fx.spawn_blood_kind(Vec3::new(0.0, 1.2, 0.0), Vec2::Y, true, true, BloodKind::Human);
        assert!(!fx.spurts.is_empty(), "headshot kill should start an arterial spurt");
        fx.trigger_damage(0.5);
        assert!(!fx.screen_blood.is_empty(), "heavy player damage should splash screen blood");
        let y0 = fx.screen_blood[0].y;
        fx.update(0.25);
        assert!(fx.screen_blood[0].y > y0, "screen blood droplets should drip downward");
        for _ in 0..220 {
            fx.update(0.02);
        }
        assert!(fx.spurts.is_empty());
        assert!(fx.screen_blood.is_empty());
        assert!(fx.fluid_drops.is_empty());
    }

    #[test]
    fn plasma_and_melta_beam_emit_layered_effects_and_decay_cleanly() {
        let mut fx = Effects::new();
        fx.spawn_plasma(Vec3::new(0.0, 1.0, 8.0));
        assert!(!fx.muzzle_lights.is_empty());
        assert!(fx.flames.len() >= 6);
        assert!(!fx.fluid_drops.is_empty());

        fx.reset();
        fx.spawn_melta_beam(Vec3::new(0.0, 1.4, 0.0), Vec3::new(0.0, 1.2, 9.0), Vec3::Z, true);
        assert_eq!(fx.beams.len(), 1);
        assert_eq!(fx.muzzle_lights.len(), 3);
        assert!(fx.flames.len() >= 10);
        assert!(fx.fluid_drops.len() >= 18);

        for _ in 0..100 {
            fx.update(0.02);
        }
        assert!(fx.beams.is_empty());
        assert!(fx.muzzle_lights.is_empty());
    }

    #[test]
    fn surface_impacts_differentiate_metal_wood_and_concrete() {
        use crate::game::world::ImpactMaterial;

        let mut fx = Effects::new();
        let pos = Vec3::new(2.0, 1.2, 4.0);

        fx.spawn_surface_impact(pos, Vec2::NEG_Y, ImpactMaterial::Metal, 6);
        assert!(!fx.muzzle_lights.is_empty(), "metal impact should emit an incandescent spark flash");
        assert_eq!(fx.decals.len(), 1);
        assert_eq!(fx.gpu_bursts.len(), 1);

        fx.reset();
        fx.spawn_surface_impact(pos, Vec2::NEG_Y, ImpactMaterial::Wood, 6);
        assert!(fx.muzzle_lights.is_empty(), "wood impact must not emit metallic orange flash light");
        assert_eq!(fx.flames.len(), 1, "wood impact should emit a dry sawdust puff");
        assert_eq!(fx.decals.len(), 1);
        assert_eq!(fx.gpu_bursts.len(), 1);

        fx.reset();
        fx.spawn_surface_impact(pos, Vec2::NEG_Y, ImpactMaterial::Wall, 6);
        assert!(fx.muzzle_lights.is_empty(), "concrete wall impact must not emit metallic flash light");
        assert_eq!(fx.flames.len(), 2, "concrete impact should emit a two-stage dust plume");
        assert_eq!(fx.decals.len(), 1);
        assert_eq!(fx.gpu_bursts.len(), 1);
    }

    #[test]
    fn explosion_emits_overpressure_flash_and_shockwave_ring() {
        let mut fx = Effects::new();
        fx.spawn_explosion(Vec3::new(0.0, 0.5, 0.0));
        assert!(
            !fx.muzzle_lights.is_empty() && fx.muzzle_lights[0].radius >= 15.0,
            "explosion should emit a wide overpressure flash light (coalesced with spark flash)"
        );
        assert!(fx.flames.len() >= 24, "explosion should emit shockwave ring + fireballs");
        assert!(fx.gpu_bursts.len() >= 3, "explosion should emit embers, rubble, and sparks");
        for _ in 0..120 {
            fx.update(0.02);
        }
        assert!(fx.muzzle_lights.is_empty());
        assert!(fx.flames.is_empty());
    }

    #[test]
    fn soft_ground_footprints_require_player_movement() {
        use crate::game::{ids::MapId, Game};
        use winit::keyboard::KeyCode;

        let mut game = Game::new(960.0, 540.0);
        game.switch_map(MapId::Desert);
        game.skip_cinematic();
        game.player.position = Vec2::new(45.0, 45.0);
        assert!(game.world.soft_ground(game.player.position));
        game.player.walk_phase = std::f32::consts::PI - 0.01;
        game.step(0.016, 960.0, 540.0);
        assert!(game.player.walk_phase > std::f32::consts::PI);
        assert!(!game.effects.decals.iter().any(|d| is_footprint_decal(d.decal.kind)));

        game.input.handle_key(KeyCode::KeyW, true);
        for _ in 0..80 {
            game.step(0.016, 960.0, 540.0);
        }
        assert!(game.effects.decals.iter().any(|d| is_footprint_decal(d.decal.kind)));
    }

    #[test]
    fn footprint_left_right_offset_and_surface_tinting() {
        let mut fx = Effects::new();
        let origin = Vec3::new(10.0, 0.0, 10.0);
        fx.spawn_footprint_on(origin, 0.0, false, FootprintSurface::Snow);
        fx.spawn_footprint_on(origin, 0.0, true, FootprintSurface::Sand);
        fx.spawn_footprint_on(origin, 0.0, false, FootprintSurface::Mud);
        assert_eq!(fx.decals.len(), 3);

        let left_snow = &fx.decals[0];
        let right_sand = &fx.decals[1];
        let left_mud = &fx.decals[2];

        // Lateral offset ±0.14 m along right vector (+X when yaw == 0).
        assert!((left_snow.decal.pos.x - (origin.x - 0.14)).abs() < 1e-4);
        assert!((right_sand.decal.pos.x - (origin.x + 0.14)).abs() < 1e-4);
        assert!((left_snow.decal.rotation - 0.0).abs() < 1e-4);

        #[cfg(feature = "local-water-optics")]
        {
            assert_eq!(left_snow.decal.kind, DecalKind::FootprintLeft);
            assert_eq!(right_sand.decal.kind, DecalKind::FootprintRight);
            assert_eq!(left_mud.decal.kind, DecalKind::FootprintLeft);
        }
        #[cfg(not(feature = "local-water-optics"))]
        {
            assert_eq!(left_snow.decal.kind, DecalKind::Footprint);
            assert_eq!(right_sand.decal.kind, DecalKind::Footprint);
            assert_eq!(left_mud.decal.kind, DecalKind::Footprint);
        }

        // Cool blue in snow, warm ochre in sand, dark wet mud.
        assert!(left_snow.decal.color[2] > left_snow.decal.color[0]);
        assert!(right_sand.decal.color[0] > right_sand.decal.color[2]);
        let lum = |c: [f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        assert!(lum(left_mud.decal.color) < lum(right_sand.decal.color));
        assert!(lum(left_mud.decal.color) < lum(left_snow.decal.color));

        // Lifetimes fade cleanly over 45–90 s.
        for d in &fx.decals {
            assert!((45.0..=90.0).contains(&d.max_life), "life {} out of 45..=90 s", d.max_life);
        }
    }

    #[test]
    fn foliage_blasts_and_soft_ground_tracks_emit_and_decay() {
        let mut fx = Effects::new();
        fx.spawn_explosion(Vec3::new(4.0, 0.5, 4.0));
        assert!(fx.foliage_blasts.iter().any(|b| b.max_age > 0.0 && b.strength > 1.0));
        fx.spawn_footprint(Vec3::new(1.0, 0.0, 1.0), 0.4, true, false);
        assert!(fx.decals.iter().any(|d| is_footprint_decal(d.decal.kind)));
        let mut first_vehicle_track = None;
        fx.spawn_tire_track(Vec3::new(2.0, 0.0, 2.0), 0.0, 0.8, true, &mut first_vehicle_track);
        let tire_count = fx.decals.iter().filter(|d| d.decal.kind == DecalKind::TireTrack).count();
        assert_eq!(tire_count, 2);
        // Same position within spacing threshold does not spam duplicate tracks.
        let mut second_vehicle_track = None;
        fx.spawn_tire_track(Vec3::new(8.0, 0.0, 8.0), 0.0, 0.8, true, &mut second_vehicle_track);
        fx.spawn_tire_track(Vec3::new(2.1, 0.0, 2.0), 0.0, 0.8, true, &mut first_vehicle_track);
        assert_eq!(fx.decals.iter().filter(|d| d.decal.kind == DecalKind::TireTrack).count(), 4);
        for _ in 0..40 {
            fx.update(0.02);
        }
        assert!(fx.foliage_blasts.iter().all(|b| b.max_age == 0.0));
    }
}
