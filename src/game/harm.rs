//! What the surroundings do to a body: wet, soaked in fuel, on fire, poisoned, breathing toxins and
//! irradiated; and the wounds of the legs, which never kill but leave whoever has them crawling.
//!
//! The same rules serve the player, the squad and the hostiles; what changes is their `Nature`.

/// What a body is made of, and so what harms it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Nature {
    Human,
    /// Walks without being alive: no poison or radiation stops it, but it burns well.
    Dead,
    Beast,
    /// Of the hive: acid for blood and no use for clean air.
    Alien,
    Machine,
}

impl Nature {
    fn burns(self) -> f32 {
        match self {
            Self::Human | Self::Beast | Self::Alien => 1.0,
            Self::Dead => 1.25,
            Self::Machine => 0.35,
        }
    }

    fn sickens(self) -> bool {
        matches!(self, Self::Human | Self::Beast)
    }
}

/// Conditions of a body. All of them go from 0 to 1 but `fire`, in seconds.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub wet: f32,
    /// Fuel on the skin and clothes.
    pub fuel: f32,
    pub fire: f32,
    pub poison: f32,
    pub toxin: f32,
    /// Acid-Spitter venom slow/curse timer (seconds): slows movement up to -42% and burns for ~3 s.
    pub venom: f32,
    pub rads: f32,
    /// Of icy water: it numbs, and in the end it hurts.
    pub cold: f32,
    /// How much what it stands in holds it back; 1 is water up to the chest.
    pub bog: f32,
    /// Breath spent underwater, from 0 (full lungs) to 1 (drowning).
    pub oxygen_spent: f32,
    /// Damage not dealt yet, and seconds until it is.
    owed: f32,
    beat: f32,
}

/// Swimming and diving parameters (from `swim.ts` specification).
pub const SWIM_DEPTH: f32 = 0.9;
pub const MAX_DIVE_DEPTH: f32 = 8.0;
#[allow(dead_code)]
pub const DIVE_SPEED: f32 = 2.4;
#[allow(dead_code)]
const BREATH_SECONDS: f32 = 18.0;
const BREATH_RECOVER_SECONDS: f32 = 4.0;
const DROWN: f32 = 12.0;

/// Damage per second of each condition at its worst, on somebody with 100 of health.
const FIRE: f32 = 9.0;
const POISON: f32 = 5.0;
const TOXIN: f32 = 8.0;
const RADS: f32 = 6.0;
const SHORT_CIRCUIT: f32 = 4.0;
const FROST: f32 = 5.0;
/// Colder than this, a body suffers. Whoever falls in has some eight seconds.
const NUMB: f32 = 0.6;
/// Fuel on the body makes the fire this much worse.
const FUELED: f32 = 1.8;
/// Dose that a body stands without harm.
pub const SAFE_DOSE: f32 = 0.35;
/// Wetter than this, a flame goes out before it takes hold.
const DAMP: f32 = 0.3;
/// Seconds between two hits of the same condition.
const BEAT: f32 = 0.5;

impl Status {
    pub fn is_clear(&self) -> bool {
        self.wet <= 0.0 && self.fuel <= 0.0 && self.fire <= 0.0 && self.poison <= 0.0 && self.toxin <= 0.0 && self.venom <= 0.0 && self.rads <= 0.0 && self.cold <= 0.0 && self.bog <= 0.0 && self.oxygen_spent <= 0.0 && self.owed <= 0.0
    }

    pub fn burning(&self) -> bool {
        self.fire > 0.0
    }

    /// Into the water, or under a splash of it: ordinary fire goes out while burning fuel floats.
    pub fn douse(&mut self, share: f32) {
        self.wet = self.wet.max(share);
        if !self.burning() { self.fuel = (self.fuel - share * 0.5).max(0.0); }
        self.poison = (self.poison - share * 0.3).max(0.0);
        if self.wet > DAMP && self.fuel < DAMP {
            self.fire = 0.0;
        }
    }

    /// Powder of an extinguisher: it also chokes fuel that burns, and leaves nobody wet.
    pub fn smother(&mut self) {
        (self.fire, self.fuel) = (0.0, 0.0);
    }

    /// In icy water for `dt` seconds.
    pub fn wade(&mut self, dt: f32) {
        self.douse(1.0);
        self.bog = 1.0;
        self.cold = (self.cold + dt * 0.075).min(1.0);
    }

    /// Underwater swimming/diving at `depth` meters below the surface for `dt` seconds.
    /// Above `SWIM_DEPTH`, lungs refill; deeper than `SWIM_DEPTH`, breath drains toward drowning.
    pub fn submerge(&mut self, dt: f32, depth: f32) {
        let clamped = depth.clamp(0.0, MAX_DIVE_DEPTH);
        if clamped > 0.15 {
            self.douse(1.0);
        }
        if clamped >= SWIM_DEPTH {
            self.oxygen_spent = (self.oxygen_spent + dt / BREATH_SECONDS).min(1.0);
        } else {
            self.oxygen_spent = (self.oxygen_spent - dt / BREATH_RECOVER_SECONDS).max(0.0);
        }
    }

    /// Remaining breath fraction from 1 (full) to 0 (drowning).
    pub fn breath(&self) -> f32 {
        (1.0 - self.oxygen_spent).clamp(0.0, 1.0)
    }

    pub fn soak(&mut self, share: f32) {
        self.fuel = (self.fuel + share).min(1.0);
        // Fuel floats: whoever is covered in it is no longer safe for being wet.
        self.wet = (self.wet - share * 0.5).max(0.0);
        if self.burning() {
            self.ignite();
        }
    }

    /// A flame touches the body. Returns whether it catches fire now.
    pub fn ignite(&mut self) -> bool {
        if self.wet > DAMP && self.fuel < DAMP {
            self.wet -= 0.25;
            return false;
        }
        let new = self.fire <= 0.0;
        self.wet = 0.0;
        self.fire = self.fire.max(4.0 + 7.0 * self.fuel);
        new
    }

    /// Medicine: whatever is in the blood goes away.
    pub fn cure(&mut self, share: f32) {
        for v in [&mut self.poison, &mut self.toxin, &mut self.rads] {
            *v = (*v - share).max(0.0);
        }
        self.venom = (self.venom - share * 3.0).max(0.0);
    }

    /// How fast somebody can still move, from 0 to 1.
    pub fn pace(&self) -> f32 {
        let venom_slow = 0.42 * (self.venom / 3.0).clamp(0.0, 1.0);
        let sick = (1.0 - 0.30 * self.toxin - 0.15 * self.poison - venom_slow - 0.20 * ((self.rads - SAFE_DOSE) / (1.0 - SAFE_DOSE)).max(0.0)).max(0.28);
        sick * (1.0 - 0.58 * self.bog) * (1.0 - 0.35 * self.cold)
    }

    /// Goes on for `dt` seconds. Returns the damage to deal now, in hits half a second apart.
    pub fn tick(&mut self, dt: f32, nature: Nature) -> f32 {
        if self.is_clear() {
            return 0.0;
        }
        let mut rate = 0.0;
        if self.burning() {
            rate += FIRE * (1.0 + FUELED * self.fuel) * nature.burns();
            self.fire = (self.fire - dt).max(0.0);
            self.fuel = (self.fuel - dt * 0.12).max(0.0);
        }
        if nature.sickens() {
            rate += POISON * self.poison + TOXIN * self.toxin;
            if self.venom > 0.0 {
                rate += 6.0;
            }
            rate += RADS * ((self.rads - SAFE_DOSE) / (1.0 - SAFE_DOSE)).max(0.0);
            rate += FROST * ((self.cold - NUMB) / (1.0 - NUMB)).max(0.0);
            if self.oxygen_spent >= 1.0 {
                rate += DROWN;
            }
        }
        if nature == Nature::Machine {
            rate += SHORT_CIRCUIT * self.wet;
        }
        self.wet = (self.wet - dt / 20.0).max(0.0);
        self.fuel = (self.fuel - dt / 60.0).max(0.0);
        self.poison = (self.poison - dt / 12.0).max(0.0);
        self.toxin = (self.toxin - dt / 4.0).max(0.0);
        self.venom = (self.venom - dt).max(0.0);
        self.rads = (self.rads - dt / 240.0).max(0.0);
        self.cold = (self.cold - dt / 25.0 * (1.0 - self.bog)).max(0.0);
        self.bog = (self.bog - dt * 4.0).max(0.0);
        self.owed += rate * dt;
        self.beat -= dt;
        if self.beat > 0.0 || self.owed <= 0.0 {
            return 0.0;
        }
        self.beat = BEAT;
        std::mem::take(&mut self.owed)
    }
}

/// Share of the health that wounds in the legs cannot take away.
const LEFT: f32 = 0.12;
/// Share of the health that the legs stand before they give way.
const LEGS: f32 = 0.42;
/// Seconds after a hit in the legs until they start to mend by themselves, and seconds that the
/// whole of `LEGS` takes.
const SORE: f32 = 4.0;
const REST: f32 = 18.0;

/// What a body has gone through.
#[derive(Copy, Clone, Debug, Default)]
pub struct Harm {
    pub status: Status,
    /// Damage to the legs: from 1 on they no longer hold the body.
    pub legs: f32,
    /// Seconds until they start to mend by themselves.
    sore: f32,
}

impl Harm {
    pub fn crippled(&self) -> bool {
        self.legs >= 1.0
    }

    /// A hit in the legs. Returns the health that is left: it never kills.
    pub fn hit_legs(&mut self, hp: f32, max: f32, damage: f32) -> f32 {
        self.legs = (self.legs + damage / (max * LEGS).max(0.01)).min(1.6);
        self.sore = SORE;
        (hp - damage).max(hp.min(max * LEFT))
    }

    /// Wounds or poison that do not heal by themselves in a moment.
    pub fn needs_care(&self) -> bool {
        self.legs > 0.25 || self.status.poison > 0.1 || self.status.toxin > 0.3 || self.status.venom > 0.2 || self.status.rads > SAFE_DOSE
    }

    /// The player has no patience for splints: out of trouble the legs hold again in seconds.
    pub fn rest(&mut self, dt: f32) {
        self.sore = (self.sore - dt).max(0.0);
        if self.sore <= 0.0 {
            self.mend(dt / REST);
        }
    }

    /// Seconds of rest until the legs hold the body.
    pub fn until_up(&self) -> f32 {
        if self.crippled() { self.sore + (self.legs - 1.0) * REST } else { 0.0 }
    }

    /// Splints and rest.
    pub fn mend(&mut self, share: f32) {
        self.legs = (self.legs - share).max(0.0);
    }
}

/// Speed multiplier for a unit walking on a terrain slope (`slope_along_move > 0` is uphill).
pub fn slope_speed_mult(slope_along_move: f32) -> f32 {
    if slope_along_move > 0.0 {
        (1.0 - 0.65 * slope_along_move).clamp(0.55, 1.0)
    } else {
        (1.0 - 0.28 * slope_along_move).clamp(1.0, 1.18)
    }
}

/// Acceleration and speed for a grounded step. Sample a meter ahead so the
/// grade is independent of frame rate and the unit's gait.
pub fn footing(map: super::ids::MapId, p: glam::Vec2, lift: f32, motion: glam::Vec2) -> (f32, f32) {
    use super::{ids::MapId, models::{self, relief, terrain_height}};
    if lift.abs() > 0.05 {
        return (1.0, 1.0);
    }
    let surface = match map {
        MapId::SnowTown if relief::on_ice(p.x, p.y) && !relief::is_hole(p.x, p.y) => GroundSurface::Ice,
        MapId::Antarctica if models::antarctica::lake(p.x, p.y) < 1.0 => GroundSurface::Ice,
        _ if relief::change(p.x, p.y) < -0.6 => GroundSurface::Mud,
        MapId::SnowTown | MapId::Antarctica => GroundSurface::Snow,
        MapId::Desert => GroundSurface::Sand,
        MapId::Normandy if p.y < models::normandy::waterline(p.x) + 55.0 => GroundSurface::Sand,
        MapId::BigCity | MapId::EmptyCity if models::bigcity::on_sand(p) => GroundSurface::Sand,
        _ => GroundSurface::Dry,
    };
    let (grip, pace) = surface.traction();
    if motion.length_squared() < 1e-6 || matches!(map, MapId::BigCity | MapId::EmptyCity | MapId::PhysicsLab | MapId::WaterLab | MapId::Town) {
        return (grip, pace);
    }
    let next = p + motion.normalize();
    let slope = terrain_height(next.x, next.y) - terrain_height(p.x, p.y);
    // Ignore gentle undulations that would otherwise change formation timing
    // on nearly level ground. Apply the response continuously past a 5% grade.
    let grade = slope.signum() * (slope.abs() - 0.05).max(0.0);
    (grip, pace * slope_speed_mult(grade))
}

/// Surface traction multipliers `(acceleration_mult, top_speed_mult)` for ground materials.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GroundSurface {
    Dry,
    Snow,
    Mud,
    Sand,
    Ice,
}

impl GroundSurface {
    pub fn traction(self) -> (f32, f32) {
        match self {
            Self::Dry => (1.0, 1.0),
            Self::Snow => (0.65, 0.86),
            Self::Mud => (0.55, 0.72),
            Self::Sand => (0.75, 0.90),
            Self::Ice => (0.18, 0.95),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Damage that a status does until it is over.
    fn whole(mut s: Status, nature: Nature) -> f32 {
        (0..60 * 60).map(|_| s.tick(1.0 / 60.0, nature)).sum()
    }

    fn lit(wet: f32, fuel: f32) -> Status {
        let mut s = Status { wet, fuel, ..Status::default() };
        s.ignite();
        s
    }

    #[test]
    fn fuel_feeds_the_fire_and_water_stops_it() {
        let (dry, soaked, wet) = (whole(lit(0.0, 0.0), Nature::Human), whole(lit(0.0, 1.0), Nature::Human), whole(lit(1.0, 0.0), Nature::Human));
        assert!((30.0..45.0).contains(&dry), "{dry}");
        assert!(soaked > dry * 3.0, "{soaked} against {dry}");
        assert_eq!(wet, 0.0);
        let mut s = lit(0.0, 1.0);
        s.douse(1.0);
        assert!(s.burning());
        let mut ordinary = lit(0.0, 0.0);
        ordinary.douse(1.0);
        assert!(!ordinary.burning());
        // Fuel over wet clothes burns all the same
        assert!(lit(1.0, 0.8).burning());
    }

    #[test]
    fn each_nature_suffers_from_its_own() {
        let sick = Status { poison: 1.0, toxin: 1.0, rads: 1.0, ..Status::default() };
        assert!(whole(sick, Nature::Human) > 40.0);
        for n in [Nature::Dead, Nature::Alien, Nature::Machine] {
            assert_eq!(whole(sick, n), 0.0, "{n:?}");
        }
        assert!(whole(Status { wet: 1.0, ..Status::default() }, Nature::Machine) > 20.0);
        // Under the safe dose nothing happens
        assert_eq!(whole(Status { rads: SAFE_DOSE * 0.9, ..Status::default() }, Nature::Human), 0.0);
        assert!(sick.pace() < 0.5);
    }

    #[test]
    fn icy_water_slows_first_and_hurts_later() {
        let mut s = Status::default();
        let mut wade = |seconds: usize, nature| (0..seconds * 60).map(|_| { s.wade(1.0 / 60.0); s.tick(1.0 / 60.0, nature) }).sum::<f32>();
        assert_eq!(wade(6, Nature::Human), 0.0);
        assert!((20.0..60.0).contains(&wade(14, Nature::Human)));
        assert!(s.pace() < 0.35);
        // Out of it, it warms up
        whole(s, Nature::Human);
        for _ in 0..30 * 60 {
            s.tick(1.0 / 60.0, Nature::Dead);
        }
        assert!(s.is_clear() && s.pace() == 1.0);
    }

    #[test]
    fn legs_give_way_but_never_kill() {
        let (mut h, mut hp) = (Harm::default(), 100.0);
        for _ in 0..50 {
            hp = h.hit_legs(hp, 100.0, 11.0);
        }
        assert!(h.crippled() && (11.0..13.0).contains(&hp));
        // Somebody almost dead does not get better from a shot in the leg
        assert_eq!(Harm::default().hit_legs(5.0, 100.0, 30.0), 5.0);
        h.mend(2.0);
        assert!(!h.crippled());
    }

    #[test]
    fn drowning_drains_breath_and_hurts_at_zero() {
        let mut s = Status::default();
        // Shallow water: no breath loss.
        for _ in 0..120 {
            s.submerge(1.0 / 60.0, 0.5);
        }
        assert_eq!(s.breath(), 1.0);
        // Deep water (> SWIM_DEPTH) for 20 seconds: breath reaches 0 and deals drowning damage.
        let mut dmg = 0.0;
        for _ in 0..20 * 60 {
            s.submerge(1.0 / 60.0, 3.0);
            dmg += s.tick(1.0 / 60.0, Nature::Human);
        }
        assert_eq!(s.breath(), 0.0);
        assert!(dmg > 15.0, "expected drowning damage, got {dmg}");
        // Back at the surface: lungs recover cleanly.
        for _ in 0..5 * 60 {
            s.submerge(1.0 / 60.0, 0.2);
        }
        assert!((s.breath() - 1.0).abs() < 1e-3);
    }

    #[test]
    fn footing_respects_ice_and_raised_floors() {
        use crate::game::ids::MapId;
        use glam::Vec2;
        let lake = Vec2::new(34.0, 24.0);
        assert_eq!(footing(MapId::Antarctica, lake, 0.0, Vec2::ZERO), GroundSurface::Ice.traction());
        assert_eq!(footing(MapId::Antarctica, lake, 3.0, Vec2::X), (1.0, 1.0));
        assert_eq!(footing(MapId::Desert, lake, 0.0, Vec2::ZERO), GroundSurface::Sand.traction());
    }

    #[test]
    fn slopes_and_surface_traction_behave_monotonically() {
        assert!(slope_speed_mult(0.4) < 1.0 && slope_speed_mult(0.4) >= 0.55);
        assert!(slope_speed_mult(-0.4) > 1.0 && slope_speed_mult(-0.4) <= 1.18);
        assert_eq!(slope_speed_mult(0.0), 1.0);
        assert!(GroundSurface::Ice.traction().0 < GroundSurface::Dry.traction().0);
        assert!(GroundSurface::Mud.traction().1 < GroundSurface::Dry.traction().1);
    }
}
