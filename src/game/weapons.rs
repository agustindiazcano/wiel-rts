use crate::game::ids::MeshId;
use crate::game::munitions::Round;

#[repr(usize)]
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
    pub visual_scale: [f32; 3],
    pub visual_color: [f32; 4],
}

impl WeaponKind {
    pub const COUNT: usize = 10;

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
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    /// Held with both hands on the grip instead of against the shoulder.
    pub fn is_handgun(self) -> bool {
        matches!(self, Self::Pistol | Self::Revolver)
    }

    /// Where the support hand goes to put in new rounds.
    pub fn reload_local(self) -> [f32; 3] {
        match self {
            Self::Revolver => [0.030, 0.010, 0.040],
            Self::Sniper => [0.0, -0.100, 0.110],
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
        }
    }

    /// Where the support palm touches the weapon.
    pub fn support_local(self) -> [f32; 3] {
        match self {
            Self::Pistol => [0.022, -0.060, 0.0],
            Self::Smg => [0.0, 0.020, 0.21],
            Self::AssaultRifle => [0.0, 0.035, 0.25],
            Self::Flamethrower => [0.0, -0.040, 0.30],
            Self::M249 => [0.0, 0.010, 0.28],
            Self::Shotgun => [0.0, 0.002, 0.27],
            Self::GrenadeLauncher => [0.0, -0.030, 0.26],
            Self::MissileLauncher => [0.0, -0.010, 0.17],
            Self::Revolver => [0.022, -0.060, 0.0],
            Self::Sniper => [0.0, 0.004, 0.26],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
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
                visual_scale: [1.0, 1.0, 1.0],
                visual_color: [1.0, 1.0, 1.0, 1.0],
            },
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct Inventory {
    pub owned: [bool; WeaponKind::COUNT],
    pub ammo: [u32; WeaponKind::COUNT],
    pub active: WeaponKind,
}

impl Inventory {
    pub fn new() -> Self {
        let mut owned = [false; WeaponKind::COUNT];
        owned[WeaponKind::Pistol.index()] = true;

        let mut ammo = [0u32; WeaponKind::COUNT];
        for w in WeaponKind::ALL {
            ammo[w.index()] = w.stats().mag;
        }

        Self {
            owned,
            ammo,
            active: WeaponKind::Pistol,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn is_owned(&self, w: WeaponKind) -> bool {
        self.owned[w.index()]
    }

    pub fn unlock_and_equip(&mut self, w: WeaponKind) {
        let idx = w.index();
        self.owned[idx] = true;
        self.ammo[idx] = w.stats().mag;
        self.active = w;
    }

    pub fn equip(&mut self, w: WeaponKind) -> bool {
        if self.is_owned(w) {
            self.active = w;
            true
        } else {
            false
        }
    }

    pub fn active_stats(&self) -> WeaponStats {
        self.active.stats()
    }

    pub fn active_ammo(&self) -> u32 {
        self.ammo[self.active.index()]
    }

    pub fn consume_ammo(&mut self) -> bool {
        let idx = self.active.index();
        if self.ammo[idx] > 0 {
            self.ammo[idx] -= 1;
            true
        } else {
            false
        }
    }

    pub fn refill_active(&mut self) {
        let idx = self.active.index();
        self.ammo[idx] = self.active.stats().mag;
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self::new()
    }
}
