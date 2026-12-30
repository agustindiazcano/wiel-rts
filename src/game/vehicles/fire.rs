//! Vehicles that catch fire: how hot each one is, how long it burns and when its tank goes off. Who heats them, who gets
//! out and what the blast does is in `hazards/motors.rs`.
use rand::Rng;

use super::*;

/// Seconds from the first flames to the blast.
pub const FUSE: std::ops::Range<f32> = 8.0..12.0;
/// Seconds that it burns without fuel, and those that a wreck burns after its blast.
const DRY: f32 = 20.0;
const AFTER: f32 = 14.0;
/// With less than this in the tank there is nothing to blow up.
const DREGS: f32 = 0.03;
/// Heat that it loses each second. It catches fire at 1.
const COOLS: f32 = 0.12;
/// Seconds of an extinguisher that put out one that just caught fire, and one that burns whole.
const SPRAY: (f32, f32) = (1.6, 4.0);
/// Share of the fire that comes back each second when nobody sprays it.
const REKINDLES: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default)]
pub struct Blaze {
    heat: f32,
    /// Seconds burning.
    pub age: Option<f32>,
    fuse: f32,
    /// Share of the fire that was put out.
    out: f32,
    /// How black it is, from 0 to 1.
    pub char: f32,
    /// Nothing is left to burn.
    pub burnt: bool,
}

/// What a fire did in this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flare {
    Nothing,
    Lit,
    Blast,
}

impl Vehicle {
    pub fn on_fire(&self) -> bool {
        self.blaze.age.is_some()
    }

    /// Seconds until its tank goes off, if it burns and has fuel.
    pub fn until_blast(&self) -> Option<f32> {
        self.blaze.age.filter(|_| !self.blaze.burnt && self.fuel > DREGS).map(|age| (self.blaze.fuse - age).max(0.0))
    }

    /// Something hot next to it. With 1 it catches fire; armor stands five times as much.
    pub fn warm(&mut self, heat: f32) {
        if !self.kind.rolls() || self.blaze.burnt || self.on_fire() || self.sunk > 0.0 {
            return;
        }
        let armor = matches!(self.kind, VehicleKind::Tank | VehicleKind::MediumTank | VehicleKind::Apc);
        self.blaze.heat += heat * if armor { 0.2 } else { 1.0 };
        if self.blaze.heat >= 1.0 {
            self.ignite();
        }
    }

    pub fn ignite(&mut self) {
        if !self.kind.rolls() || self.blaze.burnt || self.on_fire() || self.sunk > 0.0 {
            return;
        }
        let char = self.blaze.char;
        self.blaze = Blaze { age: Some(0.0), fuse: crate::game::dice::dice().gen_range(FUSE), char, ..Blaze::default() };
    }

    /// Water all over it: the fire goes out at once. Returns whether there was one.
    pub fn quench(&mut self) -> bool {
        self.blaze.heat = 0.0;
        self.blaze.out = 0.0;
        self.blaze.age.take().is_some()
    }

    /// Seconds of an extinguisher. Returns whether the fire went out with them.
    pub fn spray(&mut self, seconds: f32) -> bool {
        self.blaze.heat = (self.blaze.heat - seconds).max(0.0);
        let Some(age) = self.blaze.age else { return false };
        let whole = SPRAY.0 + (SPRAY.1 - SPRAY.0) * (age / FUSE.start).min(1.0);
        // `burn` takes back `REKINDLES` each second: while somebody sprays, nothing is lost
        self.blaze.out += seconds * (1.0 / whole + REKINDLES);
        self.blaze.out >= 1.0 && self.quench()
    }

    /// Burns for `dt` seconds.
    pub fn burn(&mut self, dt: f32) -> Flare {
        let Some(age) = self.blaze.age else {
            self.blaze.heat = (self.blaze.heat - COOLS * dt).max(0.0);
            return Flare::Nothing;
        };
        self.blaze.age = Some(age + dt);
        // Whoever stops spraying halfway finds it as before
        self.blaze.out = (self.blaze.out - REKINDLES * dt).max(0.0);
        if self.blaze.burnt {
            if age + dt > AFTER {
                self.quench();
            }
            return Flare::Nothing;
        }
        self.blaze.char = self.blaze.char.max(0.7 * (age / FUSE.end).min(1.0));
        self.hp = (self.hp - self.max_hp * dt / FUSE.end).max(0.0);
        self.faults.engine = (self.faults.engine + 110.0 * dt / 5.0).min(110.0);
        (self.order, self.power) = (None, 0.0);
        let full = self.fuel > DREGS;
        if age >= if full { self.blaze.fuse } else { DRY } {
            (self.fuel, self.hp, self.faults.glass) = (0.0, 0.0, 63);
            if crate::game::models::chassis::of(self.look.0).is_some_and(|c| c.belt.is_none()) {
                // The tires burn too
                self.faults.flats = 63;
            }
            self.blaze = Blaze { age: full.then_some(0.0), char: 1.0, burnt: true, ..Blaze::default() };
            return if full { Flare::Blast } else { Flare::Nothing };
        }
        if age == 0.0 { Flare::Lit } else { Flare::Nothing }
    }

    /// Smoke comes out of a hull this broken.
    pub fn smokes(&self) -> bool {
        self.kind.rolls() && !self.on_fire() && !self.blaze.burnt && (self.hp < self.max_hp * 0.3 || self.blaze.heat > 0.4)
    }

    /// Its color with the soot.
    pub(super) fn sooty(&self, tint: [f32; 4]) -> [f32; 4] {
        const SOOT: [f32; 4] = [0.14, 0.12, 0.11, 1.0];
        let k = if self.hp <= 0.0 { 1.0 } else { self.blaze.char };
        if k == 0.0 { tint } else { std::array::from_fn(|c| tint[c] + (SOOT[c] - tint[c]) * k) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn car(fuel: f32) -> Vehicle {
        let mut v = Vehicle::new(VehicleKind::Car, Vec2::ZERO, 0.0);
        v.fuel = fuel;
        v
    }

    /// Seconds until its blast, if there is one in a minute.
    fn blast(v: &mut Vehicle) -> Option<f32> {
        (0..3600).find(|_| v.burn(DT) == Flare::Blast).map(|k| k as f32 * DT)
    }

    #[test]
    fn with_fuel_it_blows_up_between_eight_and_twelve_seconds() {
        for _ in 0..40 {
            let mut v = car(0.5);
            v.ignite();
            let t = blast(&mut v).expect("it has fuel");
            assert!((7.9..12.1).contains(&t), "{t}");
            assert!(v.blaze.burnt && v.hp == 0.0 && v.fuel == 0.0);
            assert_eq!(blast(&mut v), None, "only once");
            assert!(!v.on_fire());
            v.warm(9.0);
            assert!(!v.on_fire(), "nothing is left to burn");
        }
    }

    #[test]
    fn without_fuel_it_burns_out() {
        let mut v = car(0.0);
        v.ignite();
        assert_eq!(v.until_blast(), None);
        assert_eq!(blast(&mut v), None);
        assert!(v.blaze.burnt && !v.on_fire());
    }

    #[test]
    fn heat_adds_up_goes_away_and_armor_stands_more() {
        let mut v = car(1.0);
        v.warm(0.9);
        for _ in 0..240 {
            v.burn(DT);
        }
        v.warm(0.4);
        assert!(!v.on_fire(), "it had time to cool");
        v.warm(0.6);
        assert!(v.on_fire());
        let mut tank = Vehicle::new(VehicleKind::Tank, Vec2::ZERO, 0.0);
        tank.warm(3.0);
        assert!(!tank.on_fire());
        tank.warm(2.5);
        assert!(tank.on_fire());
    }

    #[test]
    fn an_extinguisher_saves_it_and_then_it_can_be_repaired() {
        let mut v = car(1.0);
        v.ignite();
        for _ in 0..120 {
            v.burn(DT);
        }
        assert!(!v.needs_repair(), "not while it burns");
        let mut t = 0.0;
        while !v.spray(DT) {
            assert_eq!(v.burn(DT), Flare::Nothing);
            t += DT;
        }
        assert!((1.6..5.0).contains(&t), "{t}");
        assert_eq!(blast(&mut v), None);
        assert!(v.hp > 0.0 && v.needs_repair());
    }

    #[test]
    fn a_hull_that_breaks_catches_fire() {
        let mut cars = Vehicles::default();
        cars.leave(MeshId::Saloon, Vec2::ZERO, 0.0);
        let at = cars.list[0].pos;
        cars.blast(at, 6.0, 300.0);
        assert!(cars.list[0].hp == 0.0 && cars.list[0].on_fire());
    }
}
