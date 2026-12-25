//! How clever each hostile is: what it does with what its senses tell it. The senses say how far it
//! perceives, and this says how it chases, how it searches and whom it warns.

use glam::Vec2;

use crate::game::zombie::ZombieKind;

/// From the least to the most clever.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wits {
    /// Goes straight to what it noticed and stays there until it forgets.
    Drone,
    /// Closes in from the sides, follows somebody it lost and looks around the place.
    Beast,
    /// Works out where somebody was going, splits the search with the others and warns them.
    Tactical,
    /// Only the stalker: hunts alone, with a director that paces it.
    Hunter,
}

impl Wits {
    pub const ALL: [Wits; 4] = [Wits::Drone, Wits::Beast, Wits::Tactical, Wits::Hunter];

    pub fn of(kind: ZombieKind, xeno: bool) -> Wits {
        use ZombieKind::*;
        match kind {
            Shambler | Runner | Brute | Warrior if xeno => Wits::Beast,
            Shambler | Runner | Brute | Warrior | Scarab | Worm | Amalgam | Sower | Sac | Heart => Wits::Drone,
            Raptor | Rex | Squid | Mantis | Tyrant | Queen | Harpy | Lurker => Wits::Beast,
            Soldier | Android | Juggernaut | Sentinel | Walker => Wits::Tactical,
        }
    }

    pub fn name(self) -> &'static str {
        ["drone", "beast", "tactical", "hunter"][self as usize]
    }

    /// Meters at which it warns those as clever as itself.
    pub fn call(self) -> f32 {
        [8.0, 14.0, 20.0, 0.0][self as usize]
    }

    /// Seconds of the way of somebody it lost that it works out.
    pub fn foresight(self) -> f32 {
        [0.0, 0.6, 1.5, 1.5][self as usize]
    }

    /// How far from the last place it goes on searching, in meters.
    pub fn sweep(self) -> f32 {
        [0.0, 5.0, 12.0, 9.0][self as usize]
    }

    /// Angle between its way and the straight one when it closes in, in radians.
    pub fn flank(self) -> f32 {
        [0.0, 0.6, 0.0, 0.0][self as usize]
    }
}

/// Fastest somebody on foot goes: a longer jump between two looks is somebody else.
const FASTEST: f32 = 12.0;

/// Where somebody seen at `at`, who went along `heading` in m/s, will be after `seconds`.
pub fn foresee(at: Vec2, heading: Vec2, seconds: f32) -> Vec2 {
    if heading.length_squared() > FASTEST * FASTEST { at } else { at + heading * seconds }
}

/// Place to look at after `looked` seconds of searching around `lead`: a turn that widens up to
/// `reach`. Each `seed` begins on another side.
pub fn sweep(lead: Vec2, looked: f32, reach: f32, seed: f32) -> Vec2 {
    let turn = (looked.max(0.0) / 2.5).floor();
    lead + Vec2::from_angle(seed + turn * 2.4) * (turn * reach / 3.0).min(reach)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_level_and_none_is_the_hunter() {
        use ZombieKind::*;
        for (kind, xeno, wits) in [
            (Shambler, false, Wits::Drone),
            (Brute, false, Wits::Drone),
            (Scarab, false, Wits::Drone),
            (Runner, true, Wits::Beast),
            (Raptor, false, Wits::Beast),
            (Queen, true, Wits::Beast),
            (Soldier, false, Wits::Tactical),
            (Android, false, Wits::Tactical),
            (Amalgam, false, Wits::Drone),
            (Lurker, false, Wits::Beast),
        ] {
            assert_eq!(Wits::of(kind, xeno), wits, "{kind:?}");
        }
        for k in [Shambler, Runner, Brute, Warrior, Raptor, Rex, Squid, Android, Juggernaut, Sentinel, Walker, Soldier, Scarab, Mantis, Worm, Tyrant, Queen, Amalgam, Sower, Harpy, Lurker, Sac, Heart] {
            assert!([false, true].iter().all(|&x| Wits::of(k, x) < Wits::Hunter), "{k:?}");
        }
    }

    #[test]
    fn the_cleverer_foresee_and_search_farther() {
        let [drone, beast, tactical, _] = Wits::ALL;
        assert!(drone.foresight() == 0.0 && beast.foresight() < tactical.foresight());
        assert!(drone.sweep() == 0.0 && beast.sweep() < tactical.sweep());
        assert!(drone.call() < beast.call() && beast.call() < tactical.call());
    }

    #[test]
    fn a_search_widens_up_to_its_reach_and_two_seeds_split_it() {
        let lead = Vec2::new(3.0, -2.0);
        assert_eq!(sweep(lead, 1.0, 12.0, 0.0), lead);
        assert_eq!(sweep(lead, 9.0, 0.0, 1.0), lead);
        assert!(sweep(lead, 2.6, 12.0, 0.0).distance(lead) < sweep(lead, 5.1, 12.0, 0.0).distance(lead));
        assert!((sweep(lead, 200.0, 12.0, 0.0).distance(lead) - 12.0).abs() < 1e-3);
        assert!(sweep(lead, 10.1, 12.0, 0.0).distance(sweep(lead, 10.1, 12.0, 2.4)) > 5.0);
    }

    #[test]
    fn a_jump_to_somebody_else_is_not_a_heading() {
        assert_eq!(foresee(Vec2::ZERO, Vec2::X * 5.0, 1.5), Vec2::X * 7.5);
        assert_eq!(foresee(Vec2::ONE, Vec2::X * 60.0, 1.5), Vec2::ONE);
    }
}
