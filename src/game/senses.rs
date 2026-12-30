//! What each unit sees and hears: range and angle of view by unit and weapon, how much somebody
//! shows, and how far each noise carries.

use glam::Vec2;

use crate::game::ids::MapId;
use crate::game::weapons::WeaponKind;
use crate::game::zombie::ZombieKind;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Senses {
    /// Meters at which it sees somebody standing in daylight.
    pub sight: f32,
    /// Half of its angle of view, in radians.
    pub half: f32,
    /// Share of the reach of a noise at which it hears it.
    pub hearing: f32,
    /// Seconds it goes on looking for somebody it lost.
    pub memory: f32,
}

const fn senses(sight: f32, degrees: f32, hearing: f32, memory: f32) -> Senses {
    Senses { sight, half: degrees * 0.5 * std::f32::consts::PI / 180.0, hearing, memory }
}

/// What the player can regulate, in percent of the table below. It only changes the hostiles: the
/// squad keeps its own eyes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Tuning {
    pub sight: u8,
    pub angle: u8,
    pub hearing: u8,
    pub memory: u8,
    /// How fast they realize what they see.
    pub reaction: u8,
}

impl Default for Tuning {
    fn default() -> Self {
        Self { sight: 100, angle: 100, hearing: 100, memory: 100, reaction: 100 }
    }
}

impl Tuning {
    pub const NAMES: [&'static str; 5] = ["sight", "angle", "hearing", "memory", "reaction"];
    pub const STEP: u8 = 25;
    /// Zero hearing means deaf; the others need something to work with.
    pub const LEAST: [u8; 5] = [25, 25, 0, 25, 25];
    pub const MOST: u8 = 200;

    pub fn dials(&self) -> [u8; 5] {
        [self.sight, self.angle, self.hearing, self.memory, self.reaction]
    }

    pub fn set(&mut self, k: usize, percent: u8) {
        let dial = match k {
            0 => &mut self.sight,
            1 => &mut self.angle,
            2 => &mut self.hearing,
            3 => &mut self.memory,
            _ => &mut self.reaction,
        };
        *dial = percent.clamp(Self::LEAST[k.min(4)], Self::MOST);
    }

    pub fn step(&mut self, k: usize, up: bool) {
        let now = self.dials()[k];
        self.set(k, if up { now.saturating_add(Self::STEP) } else { now.saturating_sub(Self::STEP) });
    }

    pub fn apply(&self, s: Senses) -> Senses {
        let part = |p: u8| p as f32 / 100.0;
        Senses {
            sight: s.sight * part(self.sight),
            half: (s.half * part(self.angle)).min(std::f32::consts::PI),
            hearing: s.hearing * part(self.hearing),
            memory: s.memory * part(self.memory),
        }
    }

    pub fn pace(&self) -> f32 {
        self.reaction as f32 / 100.0
    }
}

/// From this awareness on, a hostile suspects and goes to look.
pub const SUSPECT: f32 = 0.35;
/// Damage of a hit on somebody who suspects nothing: a bullet, and a blow.
pub const AMBUSH_SHOT: f32 = 2.0;
pub const AMBUSH_BLOW: f32 = 3.0;
/// The corner of the eye: radians beyond each side of the angle of view, and share of the range.
pub const CORNER: f32 = 0.61;
pub const CORNER_SIGHT: f32 = 0.45;
/// Share of the reach of a noise that is left behind a wall.
pub const MUFFLED: f32 = 0.5;

/// Closer than this, anybody is noticed.
pub const TOUCH: f32 = 1.9;

/// A soldier, on either side: the weapon decides how far they look.
pub fn soldier(weapon: WeaponKind) -> Senses {
    use WeaponKind::*;
    let (sight, degrees) = match weapon {
        Sniper | Springfield | Kar98Scope => (75.0, 70.0),
        M249 | Mg42 | Bar | SmartGun | Gatling => (42.0, 110.0),
        AssaultRifle | Garand | Kar98 | CarbineM1 | Plasma => (36.0, 120.0),
        Smg | Thompson | Mp40 | GrenadeLauncher | MissileLauncher | Bazooka => (30.0, 125.0),
        Pistol | Revolver | Colt | Luger | Shotgun | TrenchGun | Flamethrower | MeltaGun => (26.0, 130.0),
    };
    senses(sight, degrees, 1.0, 14.0)
}

/// The stalker hears like nobody else and does not forget soon.
pub const STALKER: Senses = senses(26.0, 130.0, 1.2, 18.0);

pub fn hostile(map: MapId, kind: ZombieKind, arm: WeaponKind) -> Senses {
    use ZombieKind::*;
    match kind {
        Soldier => soldier(arm),
        Shambler | Runner | Brute | Warrior if kind.is_xeno(map) => senses(23.0, 140.0, 0.85, 8.0),
        Spitter => senses(26.0, 140.0, 0.85, 9.0),
        // The infected see and hear little, and forget soon.
        Shambler | Warrior => senses(15.0, 95.0, 0.50, 5.0),
        Runner => senses(18.0, 100.0, 0.60, 6.0),
        Brute => senses(12.0, 85.0, 0.40, 5.0),
        Raptor => senses(30.0, 150.0, 1.0, 9.0),
        Rex => senses(32.0, 90.0, 0.9, 7.0),
        Squid => senses(14.0, 200.0, 0.7, 6.0),
        Android | Juggernaut => senses(30.0, 110.0, 0.8, 12.0),
        Sentinel | Walker => senses(42.0, 100.0, 0.8, 12.0),
        Scarab | Mantis | Worm => senses(17.0, 160.0, 0.9, 6.0),
        Amalgam | Sower => senses(18.0, 130.0, 0.7, 6.0),
        // The organism feels through everything it has grown.
        Harpy | Lurker | Sac | Heart => senses(34.0, 360.0, 1.0, 9.0),
        Tyrant | Queen => senses(28.0, 120.0, 0.9, 10.0),
    }
}

/// How much somebody shows: multiplies the range at which they are seen.
/// `dark` goes from 0 to 1; `lit`: with the flashlight on.
pub fn visibility(crouch: f32, prone: f32, speed: f32, dark: f32, lit: bool, fired: bool) -> f32 {
    let pose = 1.0 - 0.30 * crouch - 0.60 * prone;
    let moves = 0.85 + 0.05 * speed.min(9.0);
    let light = if lit { 1.0 + 0.6 * dark } else { 1.0 - 0.45 * dark };
    let seen = pose * moves * light;
    // The flash gives away whoever shoots.
    if fired { seen.max(1.1) } else { seen }
}

/// Reach of the steps of somebody, in meters.
pub fn footsteps(speed: f32, crouch: f32, prone: f32) -> f32 {
    if speed < 0.4 {
        return 0.0;
    }
    (speed * 1.9) * (1.0 - 0.45 * crouch - 0.55 * prone).max(0.3)
}

/// Reach of a shot, in meters.
pub fn loudness(weapon: WeaponKind) -> f32 {
    use WeaponKind::*;
    match weapon {
        Flamethrower => 18.0,
        Pistol | Colt | Luger => 34.0,
        Plasma => 38.0,
        Smg | Thompson | Mp40 => 42.0,
        Revolver | CarbineM1 => 48.0,
        AssaultRifle | Garand | Kar98 | Shotgun | TrenchGun | SmartGun => 56.0,
        M249 | Bar | Mg42 | GrenadeLauncher => 66.0,
        Sniper | Springfield | Kar98Scope | Gatling | MissileLauncher | Bazooka | MeltaGun => 76.0,
    }
}

pub const EXPLOSION: f32 = 95.0;

/// Something that was heard this frame.
#[derive(Copy, Clone, Debug)]
pub struct Noise {
    pub at: Vec2,
    pub reach: f32,
}

/// Whether `to`, `d` meters away, is inside the angle of view of somebody who looks along `ahead`.
pub fn in_view(s: &Senses, ahead: Vec2, to: Vec2, d: f32) -> bool {
    d < TOUCH || ahead.dot(to) >= d * s.half.min(std::f32::consts::PI).cos()
}

/// Share of the range of sight that is left toward `to`, `d` meters away: all of it inside the angle
/// of view, less out of the corner of the eye and nothing behind.
pub fn glance(s: &Senses, ahead: Vec2, to: Vec2, d: f32) -> f32 {
    let along = ahead.dot(to);
    if along >= d * s.half.min(std::f32::consts::PI).cos() {
        1.0
    } else if along >= d * (s.half + CORNER).min(std::f32::consts::PI).cos() {
        CORNER_SIGHT
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infantry_perceives_more_than_the_infected_and_a_scope_more_than_a_pistol() {
        let rifle = soldier(WeaponKind::AssaultRifle);
        for kind in [ZombieKind::Shambler, ZombieKind::Runner, ZombieKind::Brute, ZombieKind::Warrior] {
            let z = hostile(MapId::EarthOutpost, kind, WeaponKind::AssaultRifle);
            assert!(z.sight < rifle.sight && z.hearing < rifle.hearing && z.half < rifle.half && z.memory < rifle.memory, "{kind:?}");
        }
        assert!(soldier(WeaponKind::Sniper).sight > rifle.sight && rifle.sight > soldier(WeaponKind::Pistol).sight);
    }

    #[test]
    fn lying_still_in_the_dark_shows_least() {
        let run = visibility(0.0, 0.0, 9.0, 0.0, false, false);
        let crouched = visibility(1.0, 0.0, 3.0, 0.0, false, false);
        let prone = visibility(0.0, 1.0, 0.0, 0.0, false, false);
        let night = visibility(0.0, 1.0, 0.0, 1.0, false, false);
        assert!(run > crouched && crouched > prone && prone > night);
        assert!(visibility(0.0, 1.0, 0.0, 1.0, true, false) > prone);
        assert!(visibility(0.0, 1.0, 0.0, 1.0, false, true) >= 1.0);
        assert!(footsteps(9.0, 0.0, 0.0) > footsteps(3.0, 1.0, 0.0) && footsteps(3.0, 1.0, 0.0) > footsteps(1.3, 0.0, 1.0));
        assert_eq!(footsteps(0.0, 0.0, 0.0), 0.0);
    }

    #[test]
    fn the_corner_of_the_eye_sees_less_and_the_back_nothing() {
        let s = hostile(MapId::EarthOutpost, ZombieKind::Shambler, WeaponKind::AssaultRifle);
        let at = |degrees: f32| {
            let a = degrees.to_radians();
            glance(&s, Vec2::Y, Vec2::new(a.sin(), a.cos()) * 8.0, 8.0)
        };
        assert_eq!((at(0.0), at(-46.0), at(60.0), at(-80.0)), (1.0, 1.0, CORNER_SIGHT, CORNER_SIGHT));
        assert_eq!((at(90.0), at(180.0)), (0.0, 0.0));
    }

    #[test]
    fn the_dials_scale_the_senses_and_stay_in_range() {
        let base = soldier(WeaponKind::AssaultRifle);
        assert_eq!(Tuning::default().apply(base), base);
        let mut t = Tuning::default();
        (0..5).for_each(|k| t.set(k, 200));
        let s = t.apply(base);
        assert_eq!((s.sight, s.hearing, s.memory, t.pace()), (72.0, 2.0, 28.0, 2.0));
        assert!(s.half > base.half && s.half <= std::f32::consts::PI);
        for k in 0..5 {
            (0..20).for_each(|_| t.step(k, false));
            assert_eq!(t.dials()[k], Tuning::LEAST[k]);
            (0..20).for_each(|_| t.step(k, true));
            assert_eq!(t.dials()[k], Tuning::MOST);
        }
    }

    #[test]
    fn the_angle_of_view_has_a_back() {
        let s = soldier(WeaponKind::AssaultRifle);
        assert!(in_view(&s, Vec2::Y, Vec2::new(3.0, 10.0), 10.4));
        assert!(!in_view(&s, Vec2::Y, Vec2::new(0.0, -10.0), 10.0));
        assert!(in_view(&s, Vec2::Y, Vec2::new(0.0, -1.0), 1.0));
    }
}
