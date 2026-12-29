use crate::game::ids::{MapId, MeshId};
use crate::game::items::{ArmorKind, GrenadeKind, Item, ItemKind, Loadout, Pack, ToolKind};
use crate::game::munitions::Round;
use wiel_engine::renderer::Renderer;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum WeaponKind {
    Pistol = 0,
    Smg = 1,
    AssaultRifle = 2,
    Flamethrower = 3,
    M249 = 4,
    Shotgun = 5,
    GrenadeLauncher = 6,
    MissileLauncher = 7,
    Revolver = 8,
    Sniper = 9,
    /// Rotary machine gun: it has to spin up before it fires.
    Gatling = 10,
    Plasma = 11,
    /// Aims by itself at the hostile closest to where the player looks.
    SmartGun = 12,
    // Small arms of 1944.
    Colt = 13,
    Thompson = 14,
    Garand = 15,
    CarbineM1 = 16,
    Bar = 17,
    TrenchGun = 18,
    Bazooka = 19,
    Mg42 = 20,
    Springfield = 21,
    Kar98 = 22,
    Kar98Scope = 23,
    Mp40 = 24,
    Luger = 25,
    /// Warhammer 40k-inspired heavy thermal fusion Melta Gun: devastating short-range anti-armor beam.
    MeltaGun = 26,
}

/// Fire selector mode for a weapon.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FireMode {
    Auto,
    Burst,
    Semi,
}

impl FireMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "AUTO",
            Self::Burst => "BURST",
            Self::Semi => "SEMI",
        }
    }
}

/// Spread and damage in a posture, against standing.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Brace {
    pub spread: f32,
    pub damage: f32,
}

/// Per-weapon muzzle flash, dynamic lighting, smoke, and spark profile.
#[derive(Copy, Clone, Debug)]
pub struct MuzzleProfile {
    /// Core emissive color `[r, g, b, hdr_alpha]` for the 3D flash geometry.
    pub core_color: [f32; 4],
    /// Dynamic point light color `[r, g, b]`.
    pub light_color: [f32; 3],
    /// Additive glow halo tint `[r, g, b]` (0..255).
    pub glow_color: [u8; 3],
    /// Point light radius in meters.
    pub light_radius: f32,
    /// Peak point light intensity.
    pub light_intensity: f32,
    /// Point light decay time in seconds (typically 2-5 frames, 0.05..0.14 s).
    pub light_life: f32,
    /// Base 3D flash mesh scale in meters (third-person; scaled down slightly in FPS).
    pub flash_size: f32,
    /// Forward elongation of the central flash tongue relative to `flash_size`.
    pub flash_stretch: f32,
    /// Transverse star-petal spread relative to `flash_size` (0 = no side petals).
    pub petal_scale: f32,
    /// Volumetric glow halo radius in meters.
    pub glow_size: f32,
    /// Volumetric glow halo additive strength.
    pub glow_strength: f32,
    /// Blackbody fire-to-smoke puff scale in meters (0 = no soot/fire puff, e.g. Plasma).
    pub fire_puff_size: f32,
    /// Gunsmoke wisp opacity (0..1; 0 for Plasma).
    pub smoke_alpha: f32,
    /// Number of hot muzzle spark flecks (0..6).
    pub sparks: u8,
    /// GPU compute depth-colliding ember burst count (0 = skip for light weapons).
    pub gpu_sparks: u8,
    /// Heat shimmer distortion strength (0 = none).
    pub heat_shimmer: f32,
    /// Whether firing emits a rearward rocket/recoilless backblast plume.
    pub backblast: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct WeaponStats {
    pub name: &'static str,
    pub cost: u32,
    pub mag: u32,
    pub fire_interval: f32,
    pub damage: f32,
    pub spread: f32,
    pub reload_time: f32,
    pub range: f32,
    pub shake: f32,
    /// Climb and sideways drift of the view per shot, in radians.
    pub kick: [f32; 2],
    /// Vertical field of view in degrees while aiming down the sights.
    pub sight_fov: f32,
    /// Field of view of the second zoom, for a telescopic sight.
    pub zoom_fov: Option<f32>,
    pub is_flame: bool,
    /// Bullets per shot.
    pub pellets: u32,
    /// Launches this instead of bullets.
    pub round: Option<Round>,
}

impl WeaponKind {
    pub const COUNT: usize = 27;
    /// Weapons that the shop of a map sells.
    pub const SLOTS: usize = 14;

    pub const ALL: [WeaponKind; Self::COUNT] = [
        Self::Pistol,
        Self::Smg,
        Self::AssaultRifle,
        Self::Flamethrower,
        Self::M249,
        Self::Shotgun,
        Self::GrenadeLauncher,
        Self::MissileLauncher,
        Self::Revolver,
        Self::Sniper,
        Self::Gatling,
        Self::Plasma,
        Self::SmartGun,
        Self::Colt,
        Self::Thompson,
        Self::Garand,
        Self::CarbineM1,
        Self::Bar,
        Self::TrenchGun,
        Self::Bazooka,
        Self::Mg42,
        Self::Springfield,
        Self::Kar98,
        Self::Kar98Scope,
        Self::Mp40,
        Self::Luger,
        Self::MeltaGun,
    ];

    const MODERN: [WeaponKind; Self::SLOTS] = [
        Self::Pistol,
        Self::Smg,
        Self::AssaultRifle,
        Self::Flamethrower,
        Self::M249,
        Self::Shotgun,
        Self::GrenadeLauncher,
        Self::MissileLauncher,
        Self::Revolver,
        Self::Sniper,
        Self::Gatling,
        Self::Plasma,
        Self::SmartGun,
        Self::MeltaGun,
    ];

    const OF_1944: [WeaponKind; Self::SLOTS] = [
        Self::Colt,
        Self::Thompson,
        Self::Garand,
        Self::Flamethrower,
        Self::Bar,
        Self::TrenchGun,
        Self::CarbineM1,
        Self::Bazooka,
        Self::Mg42,
        Self::Springfield,
        Self::Kar98,
        Self::Mp40,
        Self::Luger,
        Self::Luger, // slot 13 is hidden in 1944 shop
    ];

    /// What the shop offers on `map`.
    pub fn arsenal(map: MapId) -> [WeaponKind; Self::SLOTS] {
        if map == MapId::Normandy { Self::OF_1944 } else { Self::MODERN }
    }

    pub fn is_1944(self) -> bool {
        self as usize >= Self::Colt as usize && self != Self::MeltaGun
    }

    /// True for the W40k-inspired short-range superheated thermal fusion beam weapon.
    pub fn is_melta(self) -> bool {
        self == Self::MeltaGun
    }


    /// Number of the keyboard that takes this weapon out. The special ones share the key of the one
    /// they grew from: pressing it again changes between both.
    pub fn digit(self) -> usize {
        match self {
            Self::SmartGun => 3,
            Self::Plasma | Self::MeltaGun => 4,
            Self::Gatling => 5,
            Self::Colt | Self::Luger => 1,
            Self::Thompson | Self::Mp40 => 2,
            Self::Garand | Self::Kar98 => 3,
            Self::Bar => 5,
            Self::TrenchGun => 6,
            Self::CarbineM1 => 7,
            Self::Bazooka => 8,
            Self::Mg42 => 9,
            Self::Springfield | Self::Kar98Scope => 0,
            _ => (self.index() + 1) % 10,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Neither flames, thermal beams, nor anything that explodes.
    pub fn fires_bullets(self) -> bool {
        let stats = self.stats();
        stats.round.is_none() && !stats.is_flame && !self.is_melta()
    }

    /// Held with both hands on the grip instead of against the shoulder.
    pub fn is_handgun(self) -> bool {
        matches!(self, Self::Pistol | Self::Revolver | Self::Colt | Self::Luger)
    }

    /// Where the support hand goes to put in new rounds.
    pub fn reload_local(self) -> [f32; 3] {
        match self {
            Self::Revolver => [0.030, 0.010, 0.040],
            Self::Sniper => [0.0, -0.100, 0.110],
            Self::Gatling => [0.050, -0.128, 0.090],
            Self::SmartGun => [0.026, -0.100, 0.110],
            Self::MeltaGun => [0.0, -0.090, 0.180],
            _ => [0.0, -0.130, 0.090],
        }
    }

    /// Dedicated procedural model for this weapon.
    pub fn mesh(self) -> MeshId {
        match self {
            Self::Pistol => MeshId::WeaponPistol,
            Self::Smg => MeshId::WeaponSmg,
            Self::AssaultRifle => MeshId::WeaponRifle,
            Self::Flamethrower => MeshId::WeaponFlamer,
            Self::M249 => MeshId::WeaponM249,
            Self::Shotgun => MeshId::WeaponShotgun,
            Self::GrenadeLauncher => MeshId::WeaponLauncher,
            Self::MissileLauncher => MeshId::WeaponMissile,
            Self::Revolver => MeshId::WeaponRevolver,
            Self::Sniper => MeshId::WeaponSniper,
            Self::Gatling => MeshId::WeaponGatling,
            Self::Plasma => MeshId::WeaponPlasma,
            Self::SmartGun => MeshId::WeaponSmart,
            Self::Colt => MeshId::WeaponColt,
            Self::Thompson => MeshId::WeaponThompson,
            Self::Garand => MeshId::WeaponGarand,
            Self::CarbineM1 => MeshId::WeaponCarbineM1,
            Self::Bar => MeshId::WeaponBar,
            Self::TrenchGun => MeshId::WeaponTrenchGun,
            Self::Bazooka => MeshId::WeaponBazooka,
            Self::Mg42 => MeshId::WeaponMg42,
            Self::Springfield => MeshId::WeaponSpringfield,
            Self::Kar98 => MeshId::WeaponKar98,
            Self::Kar98Scope => MeshId::WeaponKar98Scope,
            Self::Mp40 => MeshId::WeaponMp40,
            Self::Luger => MeshId::WeaponLuger,
            Self::MeltaGun => MeshId::WeaponMelta,
        }
    }

    /// Muzzle `[y, z]` in weapon-local space (grip at origin, barrel along +Z).
    pub fn muzzle_local(self) -> [f32; 2] {
        match self {
            Self::Pistol => [0.035, 0.17],
            Self::Smg => [0.05, 0.46],
            Self::AssaultRifle => [0.065, 0.62],
            Self::Flamethrower => [0.03, 0.80],
            Self::M249 => [0.05, 0.78],
            Self::Shotgun => [0.062, 0.72],
            Self::GrenadeLauncher => [0.060, 0.42],
            Self::MissileLauncher => [0.150, 0.56],
            Self::Revolver => [0.048, 0.21],
            Self::Sniper => [0.055, 0.86],
            Self::Gatling => [0.030, 0.86],
            Self::Plasma => [0.050, 0.70],
            Self::SmartGun => [0.045, 0.80],
            Self::Colt => [0.035, 0.17],
            Self::Thompson => [0.052, 0.50],
            Self::Garand => [0.055, 0.76],
            Self::CarbineM1 => [0.053, 0.62],
            Self::Bar => [0.058, 0.84],
            Self::TrenchGun => [0.058, 0.70],
            Self::Bazooka => [0.140, 0.70],
            Self::Mg42 => [0.060, 0.88],
            Self::Springfield => [0.055, 0.80],
            Self::Kar98 => [0.055, 0.76],
            Self::Kar98Scope => [0.055, 0.76],
            Self::Mp40 => [0.056, 0.48],
            Self::Luger => [0.038, 0.19],
            Self::MeltaGun => [0.052, 0.72],
        }
    }

    /// Muzzle flash geometry, blackbody fire/smoke puff, spark, and dynamic lighting profile.
    pub fn muzzle_profile(self) -> MuzzleProfile {
        match self {
            // Compact handguns
            Self::Pistol | Self::Colt | Self::Luger => MuzzleProfile {
                core_color: [1.0, 0.86, 0.36, 2.3],
                light_color: [1.0, 0.72, 0.32],
                glow_color: [255, 198, 102],
                light_radius: 5.5,
                light_intensity: 2.1,
                light_life: 0.060,
                flash_size: 0.11,
                flash_stretch: 1.5,
                petal_scale: 0.75,
                glow_size: 0.34,
                glow_strength: 0.95,
                fire_puff_size: 0.11,
                smoke_alpha: 0.24,
                sparks: 2,
                gpu_sparks: 0,
                heat_shimmer: 0.0,
                backblast: false,
            },
            // Heavy magnum revolver: bright cylinder + muzzle bark
            Self::Revolver => MuzzleProfile {
                core_color: [1.0, 0.82, 0.28, 2.7],
                light_color: [1.0, 0.68, 0.26],
                glow_color: [255, 184, 86],
                light_radius: 7.0,
                light_intensity: 2.9,
                light_life: 0.075,
                flash_size: 0.15,
                flash_stretch: 1.6,
                petal_scale: 1.25,
                glow_size: 0.48,
                glow_strength: 1.35,
                fire_puff_size: 0.16,
                smoke_alpha: 0.34,
                sparks: 4,
                gpu_sparks: 6,
                heat_shimmer: 0.15,
                backblast: false,
            },
            // SMGs: crisp high-cadence flash, light smoke so full-auto stays clear
            Self::Smg | Self::Thompson | Self::Mp40 => MuzzleProfile {
                core_color: [1.0, 0.88, 0.38, 2.4],
                light_color: [1.0, 0.74, 0.32],
                glow_color: [255, 204, 112],
                light_radius: 6.5,
                light_intensity: 2.4,
                light_life: 0.055,
                flash_size: 0.13,
                flash_stretch: 1.75,
                petal_scale: 0.95,
                glow_size: 0.42,
                glow_strength: 1.10,
                fire_puff_size: 0.12,
                smoke_alpha: 0.20,
                sparks: 2,
                gpu_sparks: 0,
                heat_shimmer: 0.0,
                backblast: false,
            },
            // Assault rifles, carbines, and battle rifles
            Self::AssaultRifle | Self::CarbineM1 | Self::Garand | Self::Kar98 => MuzzleProfile {
                core_color: [1.0, 0.86, 0.32, 2.6],
                light_color: [1.0, 0.70, 0.28],
                glow_color: [255, 192, 92],
                light_radius: 8.5,
                light_intensity: 3.1,
                light_life: 0.072,
                flash_size: 0.16,
                flash_stretch: 1.95,
                petal_scale: 1.20,
                glow_size: 0.56,
                glow_strength: 1.40,
                fire_puff_size: 0.17,
                smoke_alpha: 0.30,
                sparks: 3,
                gpu_sparks: 4,
                heat_shimmer: 0.15,
                backblast: false,
            },
            // Belt-fed LMGs, BAR, SmartGun, and rotary Gatling
            Self::M249 | Self::Bar | Self::Mg42 | Self::SmartGun | Self::Gatling => MuzzleProfile {
                core_color: [1.0, 0.90, 0.40, 2.9],
                light_color: [1.0, 0.72, 0.28],
                glow_color: [255, 196, 98],
                light_radius: 10.0,
                light_intensity: 3.7,
                light_life: 0.078,
                flash_size: 0.20,
                flash_stretch: 2.15,
                petal_scale: 1.40,
                glow_size: 0.70,
                glow_strength: 1.65,
                fire_puff_size: 0.20,
                smoke_alpha: 0.32,
                sparks: 4,
                gpu_sparks: 6,
                heat_shimmer: 0.28,
                backblast: false,
            },
            // Shotguns: wide booming fireball + dense smoke + hot embers
            Self::Shotgun | Self::TrenchGun => MuzzleProfile {
                core_color: [1.0, 0.74, 0.22, 3.0],
                light_color: [1.0, 0.62, 0.20],
                glow_color: [255, 168, 68],
                light_radius: 9.8,
                light_intensity: 4.0,
                light_life: 0.095,
                flash_size: 0.23,
                flash_stretch: 1.45,
                petal_scale: 1.65,
                glow_size: 0.82,
                glow_strength: 1.90,
                fire_puff_size: 0.28,
                smoke_alpha: 0.48,
                sparks: 6,
                gpu_sparks: 12,
                heat_shimmer: 0.35,
                backblast: false,
            },
            // Scoped high-velocity sniper rifles: fierce muzzle brake blast
            Self::Sniper | Self::Springfield | Self::Kar98Scope => MuzzleProfile {
                core_color: [1.0, 0.94, 0.56, 3.1],
                light_color: [1.0, 0.78, 0.38],
                glow_color: [255, 214, 128],
                light_radius: 11.2,
                light_intensity: 4.2,
                light_life: 0.090,
                flash_size: 0.21,
                flash_stretch: 2.35,
                petal_scale: 1.70,
                glow_size: 0.76,
                glow_strength: 1.80,
                fire_puff_size: 0.24,
                smoke_alpha: 0.44,
                sparks: 5,
                gpu_sparks: 8,
                heat_shimmer: 0.35,
                backblast: false,
            },
            // 40 mm grenade launcher: deep propellant puff + warm flash
            Self::GrenadeLauncher => MuzzleProfile {
                core_color: [1.0, 0.70, 0.22, 2.7],
                light_color: [1.0, 0.60, 0.22],
                glow_color: [255, 165, 72],
                light_radius: 10.5,
                light_intensity: 3.8,
                light_life: 0.110,
                flash_size: 0.22,
                flash_stretch: 1.40,
                petal_scale: 1.25,
                glow_size: 0.78,
                glow_strength: 1.70,
                fire_puff_size: 0.34,
                smoke_alpha: 0.56,
                sparks: 5,
                gpu_sparks: 10,
                heat_shimmer: 0.45,
                backblast: false,
            },
            // Guided missile launcher & WW2 bazooka: rocket ignition + rearward backblast
            Self::MissileLauncher | Self::Bazooka => MuzzleProfile {
                core_color: [1.0, 0.66, 0.18, 3.2],
                light_color: [1.0, 0.58, 0.18],
                glow_color: [255, 158, 62],
                light_radius: 14.0,
                light_intensity: 4.8,
                light_life: 0.135,
                flash_size: 0.28,
                flash_stretch: 1.65,
                petal_scale: 1.55,
                glow_size: 1.15,
                glow_strength: 2.20,
                fire_puff_size: 0.42,
                smoke_alpha: 0.65,
                sparks: 6,
                gpu_sparks: 14,
                heat_shimmer: 0.75,
                backblast: true,
            },
            // Directed plasma rifle: electric cyan discharge, ion sparks, zero soot
            Self::Plasma => MuzzleProfile {
                core_color: [0.28, 0.92, 1.0, 3.1],
                light_color: [0.22, 0.85, 1.0],
                glow_color: [72, 224, 255],
                light_radius: 10.5,
                light_intensity: 4.0,
                light_life: 0.095,
                flash_size: 0.19,
                flash_stretch: 2.10,
                petal_scale: 1.35,
                glow_size: 0.78,
                glow_strength: 2.05,
                fire_puff_size: 0.0,
                smoke_alpha: 0.0,
                sparks: 4,
                gpu_sparks: 10,
                heat_shimmer: 0.30,
                backblast: false,
            },
            // Flamethrower: roaring blackbody nozzle flame + warm flickering light
            Self::Flamethrower => MuzzleProfile {
                core_color: [1.0, 0.56, 0.12, 3.0],
                light_color: [1.0, 0.54, 0.14],
                glow_color: [255, 146, 48],
                light_radius: 12.0,
                light_intensity: 3.8,
                light_life: 0.145,
                flash_size: 0.25,
                flash_stretch: 1.90,
                petal_scale: 1.15,
                glow_size: 0.95,
                glow_strength: 1.85,
                fire_puff_size: 0.30,
                smoke_alpha: 0.42,
                sparks: 4,
                gpu_sparks: 8,
                heat_shimmer: 0.85,
                backblast: false,
            },
            // Warhammer 40k-inspired Melta Gun: blinding sub-atomic thermal fusion flare + heat shimmer
            Self::MeltaGun => MuzzleProfile {
                core_color: [1.0, 0.88, 0.42, 3.8],
                light_color: [1.0, 0.64, 0.16],
                glow_color: [255, 186, 62],
                light_radius: 15.0,
                light_intensity: 5.2,
                light_life: 0.15,
                flash_size: 0.28,
                flash_stretch: 2.25,
                petal_scale: 1.80,
                glow_size: 1.25,
                glow_strength: 2.60,
                fire_puff_size: 0.36,
                smoke_alpha: 0.48,
                sparks: 6,
                gpu_sparks: 16,
                heat_shimmer: 1.25,
                backblast: false,
            },
        }
    }

    /// Its magazine, belt or rounds on the ground.
    pub fn mag_mesh(self) -> MeshId {
        match self {
            Self::Pistol | Self::Colt | Self::Luger => MeshId::MagPistol,
            Self::Smg | Self::Thompson | Self::Mp40 | Self::CarbineM1 => MeshId::MagSmg,
            Self::AssaultRifle | Self::Bar | Self::Sniper => MeshId::MagRifle,
            Self::M249 | Self::SmartGun => MeshId::MagBelt,
            Self::Gatling | Self::Mg42 => MeshId::AmmoCan,
            Self::Shotgun | Self::TrenchGun => MeshId::MagShells,
            Self::GrenadeLauncher => MeshId::MagGrenades,
            Self::MissileLauncher | Self::Bazooka => MeshId::GuidedMissile,
            Self::Revolver | Self::Garand | Self::Springfield | Self::Kar98 | Self::Kar98Scope => MeshId::MagClip,
            Self::Plasma => MeshId::MagCell,
            Self::Flamethrower | Self::MeltaGun => MeshId::MagTank,
        }
    }

    /// Height of the sight line above the grip.
    pub fn sight_height(self) -> f32 {
        match self {
            Self::Pistol => 0.066,
            Self::Smg => 0.119,
            Self::AssaultRifle => 0.131,
            Self::Flamethrower => 0.150,
            Self::M249 => 0.153,
            Self::Shotgun => 0.092,
            Self::GrenadeLauncher => 0.153,
            Self::MissileLauncher => 0.247,
            Self::Revolver => 0.076,
            Self::Sniper => 0.118,
            Self::Gatling => 0.190,
            Self::Plasma => 0.150,
            Self::SmartGun => 0.185,
            Self::Colt => 0.062,
            Self::Thompson => 0.098,
            Self::Garand => 0.088,
            Self::CarbineM1 => 0.084,
            Self::Bar => 0.098,
            Self::TrenchGun => 0.092,
            Self::Bazooka => 0.195,
            Self::Mg42 => 0.122,
            Self::Springfield => 0.108,
            Self::Kar98 => 0.082,
            Self::Kar98Scope => 0.108,
            Self::Mp40 => 0.094,
            Self::Luger => 0.060,
            Self::MeltaGun => 0.145,
        }
    }

    /// Shots per burst and pause between bursts of an AI soldier.
    pub fn burst(self) -> (u32, f32) {
        match self {
            Self::Pistol => (2, 0.55),
            Self::Smg => (7, 0.60),
            Self::AssaultRifle => (4, 0.50),
            Self::Flamethrower => (12, 0.50),
            Self::M249 => (14, 0.85),
            Self::Shotgun => (1, 0.95),
            Self::GrenadeLauncher => (1, 2.2),
            Self::MissileLauncher => (1, 4.0),
            Self::Revolver => (2, 0.80),
            Self::Sniper => (1, 1.60),
            Self::Gatling => (30, 0.90),
            Self::Plasma => (3, 0.80),
            Self::SmartGun => (12, 0.55),
            Self::Colt => (2, 0.55),
            Self::Thompson => (6, 0.60),
            Self::Garand => (2, 0.70),
            Self::CarbineM1 => (3, 0.60),
            Self::Bar => (6, 0.75),
            Self::TrenchGun => (1, 0.95),
            Self::Bazooka => (1, 5.00),
            Self::Mg42 => (14, 0.80),
            Self::Springfield => (1, 1.70),
            Self::Kar98 => (1, 1.60),
            Self::Kar98Scope => (1, 1.80),
            Self::Mp40 => (6, 0.60),
            Self::Luger => (2, 0.55),
            Self::MeltaGun => (1, 1.40),
        }
    }

    /// Fed by a belt or a big magazine, and too heavy to hold still on foot.
    pub fn is_heavy(self) -> bool {
        matches!(self, Self::M249 | Self::Mg42 | Self::Bar | Self::SmartGun | Self::Gatling)
    }

    pub fn is_scoped(self) -> bool {
        matches!(self, Self::Sniper | Self::Springfield | Self::Kar98Scope)
    }

    /// True for tube-fed shotguns that reload one shell at a time.
    pub fn is_shell_fed(self) -> bool {
        matches!(self, Self::Shotgun | Self::TrenchGun)
    }

    /// True for magazine-fed closed-bolt firearms that can keep one round chambered on a tactical reload.
    pub fn has_chamber(self) -> bool {
        self.fires_bullets()
            && !self.is_shell_fed()
            && !matches!(
                self,
                Self::Revolver | Self::M249 | Self::Mg42 | Self::Gatling | Self::SmartGun | Self::Garand | Self::Kar98 | Self::Kar98Scope | Self::Springfield
            )
    }

    /// Available fire modes for the weapon (first entry is the default).
    pub fn fire_modes(self) -> &'static [FireMode] {
        match self {
            Self::AssaultRifle => &[FireMode::Auto, FireMode::Burst, FireMode::Semi],
            Self::Smg | Self::Thompson | Self::Mp40 => &[FireMode::Auto, FireMode::Semi],
            Self::Bar | Self::M249 | Self::Mg42 | Self::Gatling | Self::SmartGun | Self::Flamethrower => &[FireMode::Auto],
            _ => &[FireMode::Semi],
        }
    }

    /// Speed (1/s) at which a soldier raises this weapon to the sights.
    pub fn ads_speed(self) -> f32 {
        if self.is_handgun() {
            5.0
        } else if matches!(self, Self::Smg | Self::Thompson | Self::Mp40 | Self::CarbineM1) {
            3.8
        } else if self.is_heavy() || self.is_scoped() || self.stats().round.is_some() {
            1.9
        } else {
            2.85
        }
    }

    pub fn update_sights(self, sights: f32, raise: bool, dt: f32) -> f32 {
        (sights + self.ads_speed() * dt * if raise { 1.0 } else { -1.35 }).clamp(0.0, 1.0)
    }

    /// Distance in meters below which AI soldiers prefer fast hip-fire instead of slowing to aim.
    pub fn hip_range(self) -> f32 {
        if self.is_scoped() {
            4.5
        } else if self.is_handgun() || matches!(self, Self::Shotgun | Self::TrenchGun) {
            8.0
        } else if matches!(self, Self::Smg | Self::Thompson | Self::Mp40) {
            7.0
        } else if self.is_heavy() {
            6.5
        } else {
            5.5
        }
    }

    /// `(step_per_shot, recovery_per_sec)` for player recoil bloom.
    pub fn recoil_profile(self) -> (f32, f32) {
        if self.is_handgun() {
            (0.22, 3.6)
        } else if matches!(self, Self::Smg | Self::Thompson | Self::Mp40) {
            (0.14, 3.4)
        } else if matches!(self, Self::Shotgun | Self::TrenchGun) {
            (0.55, 2.2)
        } else if self.is_scoped() || matches!(self, Self::Kar98 | Self::Garand) {
            (0.45, 2.5)
        } else if self.is_heavy() {
            (0.16, 2.1)
        } else {
            (0.20, 3.0)
        }
    }

    /// Damage multiplier at `dist` meters: full damage up to effective range, tapering at the edge.
    pub fn falloff_damage(self, dist: f32) -> f32 {
        if self.is_scoped() || matches!(self, Self::Plasma | Self::GrenadeLauncher | Self::MissileLauncher | Self::Bazooka | Self::Flamethrower) {
            return 1.0;
        }
        let max_r = self.stats().range.max(1.0);
        let start = if self.stats().pellets > 1 {
            max_r * 0.35
        } else if self.is_handgun() || matches!(self, Self::Smg | Self::Thompson | Self::Mp40) {
            max_r * 0.48
        } else {
            max_r * 0.62
        };
        if dist <= start {
            1.0
        } else {
            let t = ((dist - start) / (max_r - start).max(1.0)).clamp(0.0, 1.0);
            1.0 - 0.42 * t
        }
    }

    /// What a posture does for whoever shoots this weapon. The full gain needs the body still:
    /// walking or crawling leaves only the steadier hold.
    pub fn brace(self, crouch: f32, prone: f32, speed: f32) -> Brace {
        // Spread left and damage, kneeling and lying down
        let (kneel, lie) = if self.is_scoped() {
            ([0.45, 1.12], [0.15, 1.25])
        } else if self.is_heavy() {
            ([0.55, 1.08], [0.28, 1.18])
        } else if self.is_handgun() || self.stats().pellets > 1 || self.stats().is_flame {
            ([0.70, 1.0], [0.50, 1.0])
        } else {
            ([0.65, 1.04], [0.42, 1.08])
        };
        let still = 1.0 - (speed / 1.2).clamp(0.0, 1.0);
        let mix = |moving: f32, still_: f32| moving + (still_ - moving) * still;
        let (crouch, prone) = (crouch.clamp(0.0, 1.0), prone.clamp(0.0, 1.0));
        Brace {
            spread: 1.0 - (1.0 - mix(0.70, kneel[0])) * crouch - (1.0 - mix(0.50, lie[0])) * prone,
            damage: 1.0 + (mix(1.0, kneel[1]) - 1.0) * crouch + (mix(1.0, lie[1]) - 1.0) * prone,
        }
    }

    /// Where the support palm touches the weapon.
    pub fn support_local(self) -> [f32; 3] {
        match self {
            Self::Pistol => [0.022, -0.060, 0.0],
            Self::Smg => [0.0, 0.022, 0.26],
            Self::AssaultRifle => [0.0, 0.035, 0.25],
            Self::Flamethrower => [0.0, -0.040, 0.30],
            Self::M249 => [0.0, -0.016, 0.28],
            Self::Shotgun => [0.0, 0.002, 0.27],
            Self::GrenadeLauncher => [0.0, -0.030, 0.26],
            Self::MissileLauncher => [0.0, -0.010, 0.17],
            Self::Revolver => [0.022, -0.060, 0.0],
            Self::Sniper => [0.0, 0.010, 0.26],
            Self::Gatling => [0.0, -0.070, 0.24],
            Self::Plasma => [0.0, 0.008, 0.25],
            Self::SmartGun => [0.0, -0.050, 0.29],
            Self::Colt => [0.022, -0.060, 0.00],
            Self::Thompson => [0.000, 0.008, 0.22],
            Self::Garand => [0.000, 0.012, 0.26],
            Self::CarbineM1 => [0.000, 0.012, 0.24],
            Self::Bar => [0.000, -0.016, 0.28],
            Self::TrenchGun => [0.000, 0.002, 0.27],
            Self::Bazooka => [0.000, -0.010, 0.17],
            Self::Mg42 => [0.000, 0.030, 0.24],
            Self::Springfield => [0.000, 0.015, 0.26],
            Self::Kar98 => [0.000, 0.008, 0.26],
            Self::Kar98Scope => [0.000, 0.008, 0.26],
            Self::Mp40 => [0.000, 0.006, 0.18],
            Self::Luger => [0.022, -0.060, 0.00],
            Self::MeltaGun => [0.000, -0.015, 0.27],
        }
    }

    pub fn stats(self) -> WeaponStats {
        match self {
            Self::Pistol => WeaponStats {
                name: "PISTOL",
                cost: 0,
                mag: 15,
                fire_interval: 0.21,
                damage: 28.0,
                spread: 0.022,
                reload_time: 0.95,
                range: 36.0,
                shake: 0.09,
                kick: [0.020, 0.006],
                sight_fov: 52.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Smg => WeaponStats {
                name: "SMG",
                cost: 100,
                mag: 35,
                fire_interval: 0.068,
                damage: 19.0,
                spread: 0.045,
                reload_time: 1.15,
                range: 34.0,
                shake: 0.08,
                kick: [0.0095, 0.0060],
                sight_fov: 50.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::AssaultRifle => WeaponStats {
                name: "ASSAULT RIFLE",
                cost: 220,
                mag: 30,
                fire_interval: 0.105,
                damage: 34.0,
                spread: 0.030,
                reload_time: 1.35,
                range: 48.0,
                shake: 0.12,
                kick: [0.0140, 0.0055],
                sight_fov: 42.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Flamethrower => WeaponStats {
                name: "FLAMETHROWER",
                cost: 340,
                mag: 80,
                fire_interval: 0.048,
                damage: 16.0,
                spread: 0.12,
                reload_time: 1.85,
                range: 11.5,
                shake: 0.05,
                kick: [0.0, 0.0],
                sight_fov: 60.0,
                zoom_fov: None,
                is_flame: true,
                pellets: 1,
                round: None,
            },
            Self::M249 => WeaponStats {
                name: "M249 SAW",
                cost: 500,
                mag: 100,
                fire_interval: 0.072,
                damage: 38.0,
                spread: 0.046,
                reload_time: 2.25,
                range: 52.0,
                shake: 0.15,
                kick: [0.0150, 0.0095],
                sight_fov: 48.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Shotgun => WeaponStats {
                name: "SHOTGUN",
                cost: 160,
                mag: 8,
                fire_interval: 0.72,
                damage: 15.0,
                spread: 0.075,
                reload_time: 1.9,
                range: 24.0,
                shake: 0.26,
                kick: [0.060, 0.012],
                sight_fov: 56.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 9,
                round: None,
            },
            Self::GrenadeLauncher => WeaponStats {
                name: "GRENADE LAUNCHER",
                cost: 420,
                mag: 6,
                fire_interval: 0.55,
                damage: 115.0,
                spread: 0.01,
                reload_time: 2.6,
                range: 60.0,
                shake: 0.2,
                kick: [0.040, 0.010],
                sight_fov: 52.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: Some(Round::Shell),
            },
            Self::MissileLauncher => WeaponStats {
                name: "MISSILE LAUNCHER",
                cost: 650,
                mag: 1,
                fire_interval: 0.6,
                damage: 280.0,
                spread: 0.004,
                reload_time: 2.4,
                range: 120.0,
                shake: 0.42,
                kick: [0.050, 0.012],
                sight_fov: 40.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: Some(Round::Missile),
            },
            Self::Revolver => WeaponStats {
                name: "REVOLVER",
                cost: 140,
                mag: 6,
                fire_interval: 0.42,
                damage: 78.0,
                spread: 0.02,
                reload_time: 1.8,
                range: 46.0,
                shake: 0.22,
                kick: [0.052, 0.012],
                sight_fov: 50.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Sniper => WeaponStats {
                name: "SNIPER RIFLE",
                cost: 480,
                mag: 5,
                fire_interval: 1.25,
                damage: 240.0,
                spread: 0.05,
                reload_time: 2.5,
                range: 220.0,
                shake: 0.34,
                kick: [0.055, 0.01],
                sight_fov: 17.5,
                zoom_fov: Some(7.0),
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Gatling => WeaponStats {
                name: "GATLING",
                cost: 900,
                mag: 400,
                fire_interval: 0.032,
                damage: 24.0,
                spread: 0.05,
                reload_time: 4.0,
                range: 58.0,
                shake: 0.1,
                kick: [0.0050, 0.0050],
                sight_fov: 54.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Plasma => WeaponStats {
                name: "PLASMA RIFLE",
                cost: 780,
                mag: 24,
                fire_interval: 0.24,
                damage: 80.0,
                spread: 0.008,
                reload_time: 1.9,
                range: 110.0,
                shake: 0.16,
                kick: [0.0220, 0.0060],
                sight_fov: 44.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: Some(Round::Plasma),
            },
            Self::SmartGun => WeaponStats {
                name: "SMART GUN",
                cost: 850,
                mag: 150,
                fire_interval: 0.062,
                damage: 27.0,
                spread: 0.014,
                reload_time: 2.8,
                range: 72.0,
                shake: 0.07,
                kick: [0.0035, 0.0030],
                sight_fov: 50.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Colt => WeaponStats {
                name: "M1911 COLT",
                cost: 0,
                mag: 7,
                fire_interval: 0.19,
                damage: 40.0,
                spread: 0.021,
                reload_time: 1.05,
                range: 38.0,
                shake: 0.11,
                kick: [0.026, 0.007],
                sight_fov: 52.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Thompson => WeaponStats {
                name: "M1A1 THOMPSON",
                cost: 120,
                mag: 30,
                fire_interval: 0.086,
                damage: 26.0,
                spread: 0.04,
                reload_time: 1.45,
                range: 42.0,
                shake: 0.1,
                kick: [0.012, 0.0065],
                sight_fov: 50.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Garand => WeaponStats {
                name: "M1 GARAND",
                cost: 0,
                mag: 8,
                fire_interval: 0.24,
                damage: 68.0,
                spread: 0.016,
                reload_time: 1.35,
                range: 130.0,
                shake: 0.18,
                kick: [0.03, 0.007],
                sight_fov: 36.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::CarbineM1 => WeaponStats {
                name: "M1 CARBINE",
                cost: 140,
                mag: 15,
                fire_interval: 0.15,
                damage: 42.0,
                spread: 0.02,
                reload_time: 1.25,
                range: 90.0,
                shake: 0.11,
                kick: [0.017, 0.006],
                sight_fov: 42.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Bar => WeaponStats {
                name: "BAR M1918",
                cost: 320,
                mag: 20,
                fire_interval: 0.115,
                damage: 56.0,
                spread: 0.026,
                reload_time: 1.9,
                range: 120.0,
                shake: 0.17,
                kick: [0.02, 0.0085],
                sight_fov: 42.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::TrenchGun => WeaponStats {
                name: "M1897 TRENCH GUN",
                cost: 180,
                mag: 6,
                fire_interval: 0.62,
                damage: 17.0,
                spread: 0.07,
                reload_time: 2.1,
                range: 28.0,
                shake: 0.27,
                kick: [0.06, 0.012],
                sight_fov: 56.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 9,
                round: None,
            },
            Self::Bazooka => WeaponStats {
                name: "M1A1 BAZOOKA",
                cost: 480,
                mag: 1,
                fire_interval: 0.6,
                damage: 260.0,
                spread: 0.005,
                reload_time: 2.8,
                range: 160.0,
                shake: 0.4,
                kick: [0.045, 0.01],
                sight_fov: 42.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: Some(Round::Rocket),
            },
            Self::Mg42 => WeaponStats {
                name: "MG 42 (CAPTURED)",
                cost: 600,
                mag: 75,
                fire_interval: 0.05,
                damage: 42.0,
                spread: 0.04,
                reload_time: 3.0,
                range: 130.0,
                shake: 0.17,
                kick: [0.0135, 0.009],
                sight_fov: 48.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Springfield => WeaponStats {
                name: "M1903 SPRINGFIELD",
                cost: 420,
                mag: 5,
                fire_interval: 1.2,
                damage: 230.0,
                spread: 0.045,
                reload_time: 2.5,
                range: 240.0,
                shake: 0.33,
                kick: [0.052, 0.01],
                sight_fov: 17.5,
                zoom_fov: Some(7.0),
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Kar98 => WeaponStats {
                name: "KAR98K (CAPTURED)",
                cost: 90,
                mag: 5,
                fire_interval: 1.05,
                damage: 130.0,
                spread: 0.014,
                reload_time: 2.2,
                range: 170.0,
                shake: 0.28,
                kick: [0.045, 0.009],
                sight_fov: 34.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Kar98Scope => WeaponStats {
                name: "KAR98K ZF39",
                cost: 420,
                mag: 5,
                fire_interval: 1.2,
                damage: 230.0,
                spread: 0.045,
                reload_time: 2.5,
                range: 240.0,
                shake: 0.33,
                kick: [0.052, 0.01],
                sight_fov: 17.5,
                zoom_fov: Some(7.0),
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Mp40 => WeaponStats {
                name: "MP 40 (CAPTURED)",
                cost: 110,
                mag: 32,
                fire_interval: 0.115,
                damage: 27.0,
                spread: 0.034,
                reload_time: 1.35,
                range: 40.0,
                shake: 0.09,
                kick: [0.0095, 0.005],
                sight_fov: 50.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::Luger => WeaponStats {
                name: "LUGER P08",
                cost: 60,
                mag: 8,
                fire_interval: 0.18,
                damage: 34.0,
                spread: 0.018,
                reload_time: 1.0,
                range: 38.0,
                shake: 0.09,
                kick: [0.021, 0.006],
                sight_fov: 52.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
            Self::MeltaGun => WeaponStats {
                name: "MELTA GUN",
                cost: 950,
                mag: 6,
                fire_interval: 0.85,
                damage: 210.0,
                spread: 0.012,
                reload_time: 2.35,
                range: 18.0,
                shake: 0.38,
                kick: [0.055, 0.012],
                sight_fov: 48.0,
                zoom_fov: None,
                is_flame: false,
                pellets: 1,
                round: None,
            },
        }
    }
}

/// Which model of a weapon the graphics in use draw.
#[derive(Copy, Clone, Debug)]
pub struct Detail(bool);

impl Detail {
    #[cfg(test)]
    pub const FINE: Self = Self(true);

    pub fn of(renderer: &Renderer) -> Self {
        Self(renderer.by_mode([0.0, 1.0]) > 0.5)
    }

    /// Every weapon has a model traced over photographs for PHOTOREAL; TOASTER keeps the simple ones.
    pub fn pick(self, mesh: MeshId) -> MeshId {
        if !self.0 {
            return mesh;
        }
        match mesh {
            MeshId::WeaponPistol => MeshId::ArmPistol,
            MeshId::WeaponSmg => MeshId::ArmSmg,
            MeshId::WeaponRifle | MeshId::WeaponCarbine => MeshId::ArmRifle,
            MeshId::WeaponFlamer => MeshId::ArmFlamer,
            MeshId::WeaponM249 => MeshId::ArmM249,
            MeshId::WeaponShotgun => MeshId::ArmShotgun,
            MeshId::WeaponLauncher => MeshId::ArmLauncher,
            MeshId::WeaponMissile => MeshId::ArmMissile,
            MeshId::WeaponRevolver => MeshId::ArmRevolver,
            MeshId::WeaponSniper => MeshId::ArmSniper,
            MeshId::WeaponGatling => MeshId::ArmGatling,
            MeshId::WeaponPlasma => MeshId::ArmPlasma,
            MeshId::WeaponSmart => MeshId::ArmSmart,
            MeshId::WeaponColt => MeshId::ArmColt,
            MeshId::WeaponThompson => MeshId::ArmThompson,
            MeshId::WeaponGarand => MeshId::ArmGarand,
            MeshId::WeaponCarbineM1 => MeshId::ArmCarbineM1,
            MeshId::WeaponBar => MeshId::ArmBar,
            MeshId::WeaponTrenchGun => MeshId::ArmTrenchGun,
            MeshId::WeaponBazooka => MeshId::ArmBazooka,
            MeshId::WeaponMg42 => MeshId::ArmMg42,
            MeshId::WeaponSpringfield => MeshId::ArmSpringfield,
            MeshId::WeaponKar98 => MeshId::ArmKar98,
            MeshId::WeaponKar98Scope => MeshId::ArmKar98Scope,
            MeshId::WeaponMp40 => MeshId::ArmMp40,
            MeshId::WeaponLuger => MeshId::ArmLuger,
            _ => mesh,
        }
    }

    /// Height of the sight line over the grip, of the model that is drawn.
    pub fn sight_height(self, weapon: WeaponKind, mesh: MeshId) -> f32 {
        if !self.0 {
            return if mesh == MeshId::WeaponCarbine { 0.139 } else { weapon.sight_height() };
        }
        match weapon {
            WeaponKind::Pistol => 0.049,
            WeaponKind::Smg => 0.134,
            WeaponKind::AssaultRifle => 0.134,
            WeaponKind::Flamethrower => 0.152,
            WeaponKind::M249 => 0.139,
            WeaponKind::Shotgun => 0.108,
            WeaponKind::GrenadeLauncher => 0.161,
            WeaponKind::MissileLauncher => 0.305,
            WeaponKind::Revolver => 0.071,
            WeaponKind::Sniper => 0.116,
            WeaponKind::Gatling => 0.206,
            WeaponKind::Plasma => 0.130,
            WeaponKind::SmartGun => 0.141,
            WeaponKind::Colt => 0.056,
            WeaponKind::Thompson => 0.081,
            WeaponKind::Garand => 0.080,
            WeaponKind::CarbineM1 => 0.071,
            WeaponKind::Bar => 0.087,
            WeaponKind::TrenchGun => 0.083,
            WeaponKind::Bazooka => 0.203,
            WeaponKind::Mg42 => 0.125,
            WeaponKind::Springfield => 0.084,
            WeaponKind::Kar98 => 0.081,
            WeaponKind::Kar98Scope => 0.080,
            WeaponKind::Mp40 => 0.083,
            WeaponKind::Luger => 0.055,
            WeaponKind::MeltaGun => 0.145,
        }
    }
}

/// What a unit carries and which of its weapons is in its hands.
#[derive(Copy, Clone, Debug)]
pub struct Inventory {
    pub pack: Pack,
    pub active: WeaponKind,
    pub loadout: Loadout,
}

impl Inventory {
    /// Magazines that come with a new weapon, and those that the free supplies fill up to.
    pub const SPARE_MAGS: u32 = 3;
    pub const FULL_MAGS: u32 = 8;

    /// A pistol and what everybody carries.
    pub fn new() -> Self {
        let mut inv = Self { pack: Pack::default(), active: WeaponKind::Pistol, loadout: Loadout::default() };
        inv.unlock_and_equip(WeaponKind::Pistol);
        inv.stock(WeaponKind::Pistol, 3);
        inv.add_common();
        inv
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// `weapon` in the hands, with the handgun of its time on the belt.
    pub fn with(weapon: WeaponKind) -> Self {
        let handgun = if weapon.is_1944() { WeaponKind::Colt } else { WeaponKind::Pistol };
        let mut inv = Self { pack: Pack::default(), active: handgun, loadout: Loadout::default() };
        inv.unlock_and_equip(weapon);
        inv.stock(weapon, 2);
        if weapon != handgun {
            inv.pack.add(Item::new(ItemKind::Weapon(handgun)));
            inv.loadout.auto_slot_weapon(handgun);
            inv.stock(handgun, 2);
        }
        inv.add_common();
        inv
    }

    fn add_common(&mut self) {
        for kind in [ItemKind::Grenade, ItemKind::Grenade, ItemKind::Grenade, ItemKind::Bandage, ItemKind::Bandage] {
            self.pack.add(Item::new(kind));
        }
        // Nobody had stun grenades in 1944.
        self.pack.add(Item::new(if self.active.is_1944() { ItemKind::Smoke } else { ItemKind::Stun }));
        self.pack.add(Item::new(ItemKind::Smoke));
    }

    pub fn is_owned(&self, w: WeaponKind) -> bool {
        self.pack.find(ItemKind::Weapon(w)).is_some()
    }

    /// Weapon `w` loaded and in the hands, with spare magazines if they fit. In a full backpack it
    /// takes the place of something else.
    pub fn unlock_and_equip(&mut self, w: WeaponKind) {
        let kind = ItemKind::Weapon(w);
        if !self.is_owned(w) {
            while !self.pack.add(Item::new(kind)) {
                // The biggest thing that is not a weapon goes first.
                let area = |i: &Item| i.kind.size().0 as u32 * i.kind.size().1 as u32;
                let least = self.pack.items().iter().enumerate().max_by_key(|(_, i)| (!i.kind.is_weapon(), area(i)));
                let Some((k, _)) = least else { return };
                self.pack.remove(k);
            }
            self.stock(w, Self::SPARE_MAGS);
        }
        if self.active != w && self.is_owned(self.active) {
            self.loadout.last_weapon = Some(self.active);
        }
        self.active = w;
        self.loadout.active_tool = None;
        self.loadout.auto_slot_weapon(w);
        self.refill_active();
    }

    pub fn equip(&mut self, w: WeaponKind) -> bool {
        let owned = self.is_owned(w);
        if owned {
            if self.active != w {
                self.loadout.last_weapon = Some(self.active);
            }
            self.active = w;
            self.loadout.active_tool = None;
        }
        owned
    }

    /// Equips a tool from the backpack (clears active firing until a weapon is selected).
    pub fn equip_tool(&mut self, t: ToolKind) -> bool {
        if self.pack.find(t.item_kind()).is_some() {
            self.loadout.active_tool = Some(t);
            true
        } else {
            false
        }
    }

    /// Quick-swaps to `last_weapon` or the next configured weapon in the loadout.
    pub fn quick_swap(&mut self) -> Option<WeaponKind> {
        if self.loadout.active_tool.take().is_some() {
            return Some(self.active);
        }
        if let Some(prev) = self.loadout.last_weapon {
            if prev != self.active && self.is_owned(prev) {
                self.equip(prev);
                return Some(prev);
            }
        }
        // Cycle through configured weapon slots
        let slots = self.loadout.weapons;
        let pos = slots.iter().position(|&s| s == Some(self.active)).unwrap_or(0);
        for offset in 1..=slots.len() {
            if let Some(w) = slots[(pos + offset) % slots.len()] {
                if w != self.active && self.is_owned(w) {
                    self.equip(w);
                    return Some(w);
                }
            }
        }
        None
    }

    /// Equips armor from backpack item index `k`, returning any previous armor to the backpack.
    pub fn equip_armor_from_pack(&mut self, k: usize) -> bool {
        let Some(item) = self.pack.items().get(k).copied() else { return false };
        let ItemKind::Armor(kind) = item.kind else { return false };
        self.pack.remove(k);
        if let Some((old_kind, old_dur)) = self.loadout.armor.take() {
            if old_dur > 0.5 {
                let _ = self.pack.add(Item::with(ItemKind::Armor(old_kind), old_dur.round() as u16));
            }
        }
        self.loadout.armor = Some((kind, item.count as f32));
        true
    }

    /// Unequips current armor back into the backpack if there is room.
    pub fn unequip_armor(&mut self) -> bool {
        let Some((kind, dur)) = self.loadout.armor else { return false };
        let item = Item::with(ItemKind::Armor(kind), (dur.round() as u16).max(1));
        if self.pack.add(item) {
            self.loadout.armor = None;
            true
        } else {
            false
        }
    }

    /// Equips a fresh armor piece directly (used by shop / test setups).
    pub fn wear_armor(&mut self, kind: ArmorKind) {
        self.loadout.armor = Some((kind, kind.max_durability() as f32));
    }

    /// Total weight including worn armor.
    pub fn total_weight(&self) -> f32 {
        self.pack.weight() + self.loadout.armor_weight()
    }

    pub fn grenades_of(&self, g: GrenadeKind) -> u32 {
        self.pack.count(g.item_kind())
    }

    /// Takes out a weapon of key `digit`; the next one of that key if one is already in hand.
    pub fn choose(&self, digit: usize) -> Option<WeaponKind> {
        let mut mine = WeaponKind::ALL.into_iter().filter(|w| w.digit() == digit && self.is_owned(*w));
        if self.active.digit() == digit && self.is_owned(self.active) {
            let next = mine.clone().find(|w| w.index() > self.active.index());
            return next.or_else(|| mine.next());
        }
        mine.next()
    }

    /// Weapon for a soldier that nobody controls: the squad only fires bullets.
    pub fn best_for_squad(&self) -> Option<WeaponKind> {
        use WeaponKind::*;
        const BEST: [WeaponKind; 20] = [
            M249, AssaultRifle, Smg, Shotgun, Sniper, Mg42, Bar, Garand, Thompson, CarbineM1, Springfield, Kar98Scope, TrenchGun, Kar98, Mp40,
            Gatling, Revolver, Pistol, Colt, Luger,
        ];
        if self.is_owned(self.active) && self.active.fires_bullets() {
            return Some(self.active);
        }
        BEST.into_iter().find(|&w| self.is_owned(w))
    }

    /// The first weapon with something to fire, in the backpack too.
    pub fn loaded_weapon(&self) -> Option<WeaponKind> {
        WeaponKind::ALL.into_iter().filter(|&w| self.rounds(w) > 0 || self.is_owned(w) && self.pack.best_mag(w).is_some()).max_by(|a, b| a.stats().damage.total_cmp(&b.stats().damage))
    }

    pub fn active_stats(&self) -> WeaponStats {
        self.active.stats()
    }

    /// Rounds loaded in weapon `w`, 0 if it is not here.
    pub fn rounds(&self, w: WeaponKind) -> u32 {
        self.pack.find(ItemKind::Weapon(w)).map_or(0, |k| self.pack.items()[k].count as u32)
    }

    pub fn load(&mut self, w: WeaponKind, rounds: u32) {
        if let Some(k) = self.pack.find(ItemKind::Weapon(w)) {
            self.pack.item_mut(k).count = rounds as u16;
        }
    }

    pub fn active_ammo(&self) -> u32 {
        self.rounds(self.active)
    }

    pub fn consume_ammo(&mut self) -> bool {
        let left = self.active_ammo();
        if left > 0 {
            self.load(self.active, left - 1);
        }
        left > 0
    }

    pub fn refill_active(&mut self) {
        self.load(self.active, self.active.stats().mag);
    }

    /// Magazines left for the weapon in hand.
    pub fn mags(&self) -> u32 {
        self.pack.count(ItemKind::mag_of(self.active))
    }

    /// Whether there is a magazine with more rounds than the one in the weapon.
    pub fn can_reload(&self) -> bool {
        self.pack.best_mag(self.active).is_some_and(|k| self.pack.items()[k].count as u32 > self.active_ammo())
    }

    /// Changes the magazine for the fullest one. What was left in the old one stays in the backpack.
    pub fn reload(&mut self) {
        if !self.can_reload() {
            return;
        }
        if let Some(k) = self.pack.best_mag(self.active) {
            let old = self.active_ammo() as u16;
            let fresh = self.pack.items()[k].count;
            if old > 0 {
                self.pack.item_mut(k).count = old;
            } else {
                self.pack.remove(k);
            }
            self.load(self.active, fresh as u32);
        }
    }

    /// Transfers a single shell from a spare box into a tube-fed shotgun. Returns true if a shell was loaded.
    pub fn load_one_shell(&mut self) -> bool {
        let cap = self.active.stats().mag;
        let cur = self.active_ammo();
        if cur >= cap {
            return false;
        }
        let Some(k) = self.pack.best_mag(self.active) else { return false };
        let spare = self.pack.items()[k].count;
        if spare <= 1 {
            self.pack.remove(k);
        } else {
            self.pack.item_mut(k).count = spare - 1;
        }
        self.load(self.active, cur + 1);
        true
    }

    /// Adds up to `n` full magazines for `w`. Returns how many fit.
    pub fn stock(&mut self, w: WeaponKind, n: u32) -> u32 {
        (0..n).take_while(|_| self.pack.add(Item::new(ItemKind::mag_of(w)))).count() as u32
    }

    /// Free supplies: magazines for the weapon in hand, up to `FULL_MAGS`.
    pub fn resupply(&mut self, n: u32) {
        self.stock(self.active, n.min(Self::FULL_MAGS.saturating_sub(self.mags())));
    }

    pub fn grenades(&self) -> u32 {
        self.pack.count(ItemKind::Grenade)
    }

    /// Adds a grenade that does not wound, of the kind it has fewer of, up to `most` of each.
    pub fn add_special(&mut self, most: u32) {
        let count = |k| self.pack.count(k);
        let kind = if count(ItemKind::Smoke) <= count(ItemKind::Stun) || self.active.is_1944() { ItemKind::Smoke } else { ItemKind::Stun };
        if count(kind) < most {
            self.pack.add(Item::new(kind));
        }
    }

    /// Adds up to `n` grenades without going over `most`. Returns how many it added.
    pub fn add_grenades(&mut self, n: u32, most: u32) -> u32 {
        let n = n.min(most.saturating_sub(self.grenades()));
        (0..n).take_while(|_| self.pack.add(Item::new(ItemKind::Grenade))).count() as u32
    }

    /// Takes out one thrown item of that kind.
    pub fn use_grenade(&mut self, kind: ItemKind) -> bool {
        let k = self.pack.find(kind);
        if let Some(k) = k {
            self.pack.remove(k);
        }
        k.is_some()
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reloading_spends_magazines_and_keeps_the_rounds_left() {
        let mut inv = Inventory::new();
        assert_eq!((inv.active_ammo(), inv.mags()), (15, 6));
        assert!(!inv.can_reload(), "with a full magazine");
        for _ in 0..5 {
            assert!(inv.consume_ammo());
        }
        inv.reload();
        assert_eq!((inv.active_ammo(), inv.mags()), (15, 6), "the one with 10 rounds stays");
        let mut fired = 0;
        loop {
            while inv.consume_ammo() {
                fired += 1;
            }
            if !inv.can_reload() {
                break;
            }
            inv.reload();
        }
        assert_eq!(fired, 15 * 6 + 10, "no round is lost or made up");
        assert_eq!((inv.active_ammo(), inv.mags()), (0, 0));
        inv.reload();
        assert_eq!(inv.active_ammo(), 0);
    }

    #[test]
    fn every_loadout_is_whole_and_light_enough() {
        for w in WeaponKind::ALL {
            let inv = Inventory::with(w);
            assert!(inv.active == w && inv.active_ammo() == w.stats().mag && inv.grenades() == 3 && inv.mags() >= 2, "{w:?} {} {}", inv.grenades(), inv.mags());
        }
        for w in [WeaponKind::M249, WeaponKind::AssaultRifle, WeaponKind::Smg, WeaponKind::Garand, WeaponKind::Bar] {
            assert!(Inventory::with(w).pack.weight() < crate::game::items::CARRY, "{w:?}");
        }
    }

    #[test]
    fn a_weapon_always_finds_a_place() {
        let mut inv = Inventory::new();
        for w in WeaponKind::ALL {
            inv.unlock_and_equip(w);
            assert!(inv.is_owned(w) && inv.active == w && inv.active_ammo() == w.stats().mag);
        }
    }

    #[test]
    fn every_weapon_has_muzzle_profile_and_lighting() {
        for w in WeaponKind::ALL {
            let p = w.muzzle_profile();
            assert!(p.light_radius >= 4.0 && p.light_intensity >= 1.5 && p.light_life >= 0.04, "{w:?} light: {p:?}");
            assert!(p.flash_size > 0.05 && p.glow_size > 0.1 && p.glow_strength > 0.5, "{w:?} flash: {p:?}");
        }
        assert!(WeaponKind::Plasma.muzzle_profile().light_color[2] > WeaponKind::Plasma.muzzle_profile().light_color[0]);
        assert!(WeaponKind::Bazooka.muzzle_profile().backblast);
        assert!(WeaponKind::MissileLauncher.muzzle_profile().backblast);
        assert!(!WeaponKind::Pistol.muzzle_profile().backblast);
    }
}
