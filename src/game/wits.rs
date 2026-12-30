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
            Spitter => Wits::Beast,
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
        [0.0, 0.72, 0.25, 0.72][self as usize]
    }

    /// Tactical threat threshold (`0..=255`) above which this tier refuses to walk straight down
    /// a `Nav::clear` line and instead takes the weighted flanking flow field.
    pub fn courage(self) -> u8 {
        match self {
            Wits::Drone => 145,    // Mostly fearless, only spills around extreme meatgrinders
            Wits::Beast => 22,     // Agile predators immediately flank around view cones and fire lanes
            Wits::Tactical => 20,  // Soldiers/machines respect fire corridors and sightlines
            Wits::Hunter => 18,    // Stalker strongly avoids walking down the player's barrel
        }
    }
}

/// Half-Life 1 style condition bitmask flags set by the meso sensor pass.
pub const COND_UNDER_FIRE: u32 = 1 << 0;
pub const COND_IN_KILLZONE: u32 = 1 << 1;
pub const COND_ALLY_DIED_NEAR: u32 = 1 << 2;
pub const COND_WALL_AHEAD: u32 = 1 << 3;
pub const COND_PACK_REGROUP: u32 = 1 << 4;
pub const COND_EXPOSED_GAZE: u32 = 1 << 5;
pub const COND_CAN_BURROW: u32 = 1 << 6;
pub const COND_WOUNDED: u32 = 1 << 7;
pub const COND_CLOSE_COMBAT: u32 = 1 << 8;

/// High-level tactical schedule selected by Utility scoring when conditions interrupt.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum ScheduleId {
    /// Normal advance / chase / combat.
    #[default]
    Advance = 0,
    /// Brief tactical stop (0.35–0.85 s): brake, crouch/hiss, reassess route.
    PauseAndAssess = 1,
    /// Committed flanking arc using `Nav::hunt_flank` (locked 2.5–4.5 s to avoid oscillation).
    FlankCommit = 2,
    /// Pull back along negative threat gradient out of LOS/killzone.
    FallBack = 3,
    /// Hold in cover near a heavy wall while a Brute/heavy breacher punches through.
    WaitForBreach = 4,
    /// Subsurface burrow or vent flank behind the player's blind spot.
    SubsurfaceAmbush = 5,
}

impl ScheduleId {
    /// Condition bits that can interrupt this schedule early.
    #[inline]
    pub const fn interrupt_mask(self) -> u32 {
        match self {
            Self::Advance => COND_UNDER_FIRE | COND_IN_KILLZONE | COND_ALLY_DIED_NEAR | COND_PACK_REGROUP | COND_WALL_AHEAD | COND_CAN_BURROW | COND_EXPOSED_GAZE | COND_WOUNDED,
            Self::PauseAndAssess => COND_CLOSE_COMBAT | COND_PACK_REGROUP,
            Self::FlankCommit => COND_CLOSE_COMBAT | COND_PACK_REGROUP | COND_IN_KILLZONE | COND_WOUNDED | COND_CAN_BURROW,
            Self::FallBack => COND_CLOSE_COMBAT,
            Self::WaitForBreach => COND_CLOSE_COMBAT | COND_UNDER_FIRE,
            Self::SubsurfaceAmbush => COND_CLOSE_COMBAT,
        }
    }
}

/// Fast zero-allocation Utility scorer: picks the best tactical schedule for a hostile given
/// its `Wits`, current condition bitmask `cond`, and per-unit personality `bias` (`0.0..1.0`).
pub fn choose_schedule(wits: Wits, cond: u32, bias: f32) -> ScheduleId {
    if (cond & COND_CLOSE_COMBAT) != 0 {
        return ScheduleId::Advance;
    }
    let has = |bit: u32| (cond & bit) != 0;

    let mut best_id = ScheduleId::Advance;
    let mut best_score = match wits {
        Wits::Drone => 0.55,
        Wits::Beast => 0.35,
        Wits::Tactical => 0.30,
        Wits::Hunter => 0.32,
    };

    // 1. FallBack: strong when pack is regrouping, or wounded/under fire in a killzone.
    if wits != Wits::Drone {
        let mut s = 0.0f32;
        if has(COND_PACK_REGROUP) {
            s += 0.92;
        }
        if has(COND_IN_KILLZONE) && has(COND_WOUNDED) {
            s += 0.90;
        } else if has(COND_UNDER_FIRE) && has(COND_WOUNDED) {
            s += 0.74;
        }
        if has(COND_UNDER_FIRE) && has(COND_ALLY_DIED_NEAR) {
            s += 0.62;
        }
        if s > best_score {
            best_score = s;
            best_id = ScheduleId::FallBack;
        }
    }

    // 2. SubsurfaceAmbush: Dead Space-style dig/vent when eligible and under pressure or exposed.
    if has(COND_CAN_BURROW) {
        let mut s = 0.44 + bias * 0.20;
        if has(COND_UNDER_FIRE) || has(COND_IN_KILLZONE) {
            s += 0.40;
        }
        if has(COND_EXPOSED_GAZE) {
            s += 0.26;
        }
        if s > best_score {
            best_score = s;
            best_id = ScheduleId::SubsurfaceAmbush;
        }
    }

    // 3. FlankCommit: route around killzone / view cone via dual-side weighted flow fields.
    {
        let mut s = match wits {
            Wits::Drone => if has(COND_IN_KILLZONE) && has(COND_ALLY_DIED_NEAR) { 0.62 } else { 0.0 },
            Wits::Beast => 0.20 + bias * 0.14,
            Wits::Tactical => 0.18 + bias * 0.12,
            Wits::Hunter => 0.26,
        };
        if has(COND_IN_KILLZONE) {
            s += 0.36;
        }
        if has(COND_EXPOSED_GAZE) {
            s += 0.34;
        }
        if has(COND_UNDER_FIRE) {
            s += 0.22;
        }
        if s > best_score {
            best_score = s;
            best_id = ScheduleId::FlankCommit;
        }
    }

    // 4. PauseAndAssess: quick crouch/evasive sidestep when a buddy dies nearby or first taking fire.
    if wits != Wits::Drone && (has(COND_ALLY_DIED_NEAR) || (has(COND_UNDER_FIRE) && !has(COND_IN_KILLZONE) && !has(COND_WOUNDED))) {
        let s = 0.48 + bias * 0.24 + if has(COND_ALLY_DIED_NEAR) { 0.24 } else { 0.0 };
        if s > best_score {
            best_score = s;
            best_id = ScheduleId::PauseAndAssess;
        }
    }

    // 5. WaitForBreach: light unit facing a wall too tough for it.
    if has(COND_WALL_AHEAD) && wits != Wits::Drone {
        let s = 0.68;
        if s > best_score {
            best_id = ScheduleId::WaitForBreach;
        }
    }

    best_id
}

/// Material breach power (`0..=255`) of a hostile kind, compared against `Nav::wall_cost`.
pub fn breach_power(kind: ZombieKind, xeno: bool) -> u8 {
    use ZombieKind::*;
    match kind {
        Brute | Tyrant | Rex | Juggernaut | Walker | Queen => 255, // Can smash concrete/gates
        Warrior | Mantis | Amalgam | Raptor | Squid | Spitter => 120,         // Brick/wood doors/fences
        Shambler | Runner if xeno => 120,
        Shambler | Runner | Scarab | Worm | Sower | Lurker | Harpy => 45, // Wood/wire/windows
        Soldier | Android | Sentinel => 115,                        // Breaches doors/barricades
        Sac | Heart => 0,
    }
}

/// Multiplier applied to barrier/wall battering DPS based on hostile strength.
pub fn breach_dps_mult(kind: ZombieKind) -> f32 {
    use ZombieKind::*;
    match kind {
        Brute | Tyrant | Rex | Juggernaut | Walker | Queen => 3.2,
        Warrior | Mantis | Amalgam | Raptor => 1.6,
        Soldier | Android | Sentinel => 1.1,
        _ => 0.85,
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

    #[test]
    fn utility_schedules_and_breach_power_differentiate_wits() {
        assert_eq!(choose_schedule(Wits::Beast, COND_PACK_REGROUP, 0.5), ScheduleId::FallBack);
        assert_eq!(choose_schedule(Wits::Tactical, COND_PACK_REGROUP, 0.5), ScheduleId::FallBack);
        assert_eq!(choose_schedule(Wits::Drone, COND_PACK_REGROUP, 0.5), ScheduleId::Advance);
        assert_eq!(choose_schedule(Wits::Beast, COND_ALLY_DIED_NEAR, 0.5), ScheduleId::PauseAndAssess);
        assert_eq!(choose_schedule(Wits::Tactical, COND_PACK_REGROUP | COND_CLOSE_COMBAT, 0.5), ScheduleId::Advance);
        assert_eq!(choose_schedule(Wits::Beast, COND_CAN_BURROW | COND_UNDER_FIRE, 0.5), ScheduleId::SubsurfaceAmbush);
        assert!(breach_power(ZombieKind::Brute, false) >= 200);
        assert!(breach_power(ZombieKind::Shambler, false) < 110);
    }
}
