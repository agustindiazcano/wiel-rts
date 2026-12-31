//! Predator pounce-and-pin attacks: agile aliens and beasts coil, leap ballistically onto a
//! soldier from afar, knock them to the ground, and maul them until teammates kill or shove the
//! attacker off. Some of the infected do it too, now and then.
//!
//! Whoever is under them struggles (`Grip`): the more there are on top, the heavier they are and the
//! harder the blow was, the longer it takes to throw them off.

use glam::{Vec2, Vec3};

use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::zombie::ZombieKind;

/// Distance range (meters) from which a predator can launch a pounce.
pub const RANGE: std::ops::Range<f32> = 4.2..12.2;
/// Seconds the predator coils/telegraphs before launching.
pub const COIL: f32 = 0.20;
/// Landing hit radius (meters) to successfully pin the target.
pub const CATCH: f32 = 1.65;
/// How far (meters) a pinned victim can be from its attacker, and one it coils at.
pub const HOLD: f32 = CATCH + 0.5;
pub const SIGHT: f32 = RANGE.end + 2.0;
/// Seconds between maul bites while pinning a victim.
pub const MAUL_BEAT: f32 = 0.55;
/// Seconds before the same predator can pounce again.
pub const COOLDOWN: f32 = 10.5;
/// Hostiles that fit on top of the same victim.
pub const MOST: usize = 3;
/// Chance that somebody who has the distance to leap does it, and seconds until it thinks about it again.
const RUNNER_ODDS: f32 = 0.35;
pub const RETHINK: f32 = 4.0;
/// Share of the odds that is left when somebody is already on top, or on its way.
pub const JOINING: f32 = 0.5;
/// Share of what the victim will walk during the flight that the leap foresees, and the most meters: whoever runs on
/// from far away or changes direction still dodges it.
const LEAD: f32 = 0.5;
const LEAD_MOST: f32 = 1.5;
/// Peak arc height (meters) over the line between takeoff and landing.
const ARC: f32 = 1.65;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Ready,
    /// Crouching and coiling before the leap (telegraph window to shoot or dodge).
    Coil,
    /// Airborne on a ballistic arc toward the target.
    Fly,
    /// On top of the knocked-down victim, mauling them continuously.
    Pin,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct Pounce {
    pub stage: Stage,
    pub target: u16,
    pub from: Vec3,
    pub to: Vec3,
    pub t: f32,
    pub dur: f32,
    pub cooldown: f32,
}

/// Chance that one of this species leaps when it has the distance: 0 for those that never do.
pub fn odds(kind: ZombieKind, xeno: bool, infects: bool, hunter: bool) -> f32 {
    match kind {
        _ if infects && kind != ZombieKind::Runner => 0.0,
        _ if capable(kind, xeno, hunter) => 1.0,
        ZombieKind::Runner if infects => RUNNER_ODDS,
        _ => 0.0,
    }
}

#[test]
fn only_infected_runners_pounce() {
    use ZombieKind::*;
    for kind in [Shambler, Warrior, Brute, Amalgam] {
        assert_eq!(odds(kind, false, true, false), 0.0);
    }
    assert!(odds(Runner, false, true, false) > 0.0);
    assert!(odds(Warrior, true, false, false) > 0.0);
}

/// Whether this creature species lives by its pounce-and-pin attack.
pub fn capable(kind: ZombieKind, xeno: bool, hunter: bool) -> bool {
    if hunter {
        return true;
    }
    if xeno && matches!(kind, ZombieKind::Runner | ZombieKind::Warrior) {
        return true;
    }
    matches!(kind, ZombieKind::Raptor | ZombieKind::Mantis)
}

impl Pounce {
    pub fn active(&self) -> bool {
        self.stage != Stage::Ready
    }

    pub fn is_pinning(&self) -> bool {
        self.stage == Stage::Pin
    }

    pub fn is_flying(&self) -> bool {
        self.stage == Stage::Fly
    }

    /// Cancels an active pounce (e.g., shot mid-air, shoved, or target gone).
    pub fn cancel(&mut self, cd: f32) {
        self.stage = Stage::Ready;
        self.target = u16::MAX;
        self.t = 0.0;
        self.cooldown = self.cooldown.max(cd);
    }

    /// Begins coiling toward `target` if cooldown is ready and path is clear.
    pub fn start(&mut self, from: Vec2, target: usize, goal: Vec2, nav: &Nav) -> bool {
        if self.stage != Stage::Ready || self.cooldown > 0.0 || target > u16::MAX as usize {
            return false;
        }
        let d = from.distance(goal);
        if !RANGE.contains(&d) || !nav.clear(from, goal) {
            return false;
        }
        self.stage = Stage::Coil;
        self.target = target as u16;
        self.from = Vec3::new(from.x, terrain_height(from.x, from.y), from.y);
        self.to = Vec3::new(goal.x, terrain_height(goal.x, goal.y), goal.y);
        self.t = 0.0;
        self.dur = (d / 16.5).clamp(0.36, 0.62);
        true
    }

    /// Coils toward `target` at `goal` whatever the odds.
    pub fn leap_on(&mut self, from: Vec2, target: usize, goal: Vec2) {
        let up = |p: Vec2| Vec3::new(p.x, terrain_height(p.x, p.y), p.y);
        *self = Self { stage: Stage::Coil, target: target as u16, from: up(from), to: up(goal), ..Self::default() };
    }

    /// Advances the coil stage; when finished, locks onto the updated target point and launches.
    pub fn step_coil(&mut self, dt: f32, from: Vec2, goal: Vec2) -> bool {
        self.t += dt;
        self.from = Vec3::new(from.x, terrain_height(from.x, from.y), from.y);
        let step = goal - Vec2::new(self.to.x, self.to.z);
        self.to = Vec3::new(goal.x, terrain_height(goal.x, goal.y), goal.y);
        if self.t >= COIL {
            self.stage = Stage::Fly;
            self.t = 0.0;
            let d = from.distance(goal).max(1.0);
            self.dur = (d / 16.5).clamp(0.36, 0.62);
            let goal = goal + (step / dt.max(1e-3) * self.dur * LEAD).clamp_length_max(LEAD_MOST);
            self.to = Vec3::new(goal.x, terrain_height(goal.x, goal.y), goal.y);
            return true;
        }
        false
    }

    /// Advances the ballistic leap. Returns `(world_feet, landed)`.
    pub fn step_fly(&mut self, dt: f32) -> (Vec3, bool) {
        self.t = (self.t + dt / self.dur.max(0.1)).min(1.0);
        let p = self.from.lerp(self.to, self.t);
        let arc = (self.t * std::f32::consts::PI).sin() * ARC;
        (Vec3::new(p.x, p.y + arc, p.z), self.t >= 1.0)
    }

    /// Transitions to pinning the victim.
    pub fn latch(&mut self) {
        self.stage = Stage::Pin;
        self.t = MAUL_BEAT * 0.6;
    }

    /// Advances the pinning maul timer. Returns true when a maul bite lands.
    pub fn step_pin(&mut self, dt: f32) -> bool {
        self.t += dt;
        if self.t >= MAUL_BEAT {
            self.t -= MAUL_BEAT;
            return true;
        }
        false
    }

    /// Meters per second of the leap.
    pub fn speed(&self) -> f32 {
        self.from.distance(self.to) / self.dur.max(0.1)
    }

    pub fn yaw(&self) -> f32 {
        (self.to.x - self.from.x).atan2(self.to.z - self.from.z)
    }
}

/// Seconds that it takes to throw off the first one, that each one adds, and kilos that add one more.
const FIRST: f32 = 1.0;
const EACH: f32 = 0.55;
const KILOS: f32 = 120.0;
/// Seconds that a blow of force 1 adds, on top and on the ground afterwards.
const BLOW: f32 = 0.5;
const SHORTEST: f32 = 1.4;
const LONGEST: f32 = 5.5;
/// Seconds on the ground once nobody is on top.
const DAZED: f32 = 0.45;
/// Seconds on its feet before somebody can be thrown down again.
const FIRM: f32 = 7.0;
/// How fast somebody struggles without a key, against a soldier of the squad, and seconds that each stroke of the key is worth.
const ALONE: f32 = 0.6;
const STROKE: f32 = 0.35;

/// Somebody that others threw down: who is on top and how the struggle goes.
#[derive(Copy, Clone, Debug, Default)]
pub struct Grip {
    /// Hostiles on top, and what they weigh.
    pub on: u8,
    pub kilos: f32,
    /// How hard the hardest of them landed: 1 for one of the infected at full speed.
    blow: f32,
    /// How far the struggle has gone, from 0 to 1.
    pub effort: f32,
    /// Seconds left on the ground with nobody on top, and on its feet until the next fall.
    rise: f32,
    firm: f32,
    /// How much it lies on its back, from 0 to 1.
    pub laid: f32,
}

impl Grip {
    /// Seconds of struggle against `on` hostiles of `kilos` in all.
    pub fn time(on: u8, kilos: f32, blow: f32) -> f32 {
        (FIRST + EACH * on as f32 + kilos / KILOS + BLOW * blow).clamp(SHORTEST, LONGEST)
    }

    /// Off its feet.
    pub fn down(&self) -> bool {
        self.on > 0 || self.rise > 0.0
    }

    /// Nobody can throw it down for now.
    pub fn firm(&self) -> bool {
        self.firm > 0.0
    }

    /// Back on its feet: nobody throws it down for a while.
    pub fn brace(&mut self) {
        self.firm = FIRM;
    }

    /// Somebody lands on top with this force.
    pub fn land(&mut self, blow: f32) {
        self.blow = self.blow.max(blow);
    }

    /// Goes on for `dt` with `on` hostiles on top. `strokes` are those of the player, who has to use a key.
    /// Returns whether it throws them off now.
    pub fn step(&mut self, dt: f32, on: usize, kilos: f32, strokes: Option<u32>) -> bool {
        (self.on, self.kilos) = (on.min(u8::MAX as usize) as u8, kilos);
        let to = self.down() as u32 as f32;
        self.laid += (to - self.laid).clamp(-3.5 * dt, 7.0 * dt);
        if on == 0 {
            let was = self.rise;
            (self.rise, self.firm) = ((self.rise - dt).max(0.0), (self.firm - dt).max(0.0));
            if was > 0.0 && self.rise <= 0.0 {
                (self.blow, self.effort) = (0.0, 0.0);
            }
            return false;
        }
        (self.rise, self.firm) = (DAZED + BLOW * self.blow.min(1.5), FIRM);
        let work = strokes.map_or(dt, |n| dt * ALONE + STROKE * n as f32);
        self.effort += work / Self::time(self.on, kilos, self.blow);
        if self.effort < 1.0 {
            return false;
        }
        self.on = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn struggle(on: usize, kilos: f32, strokes: impl Fn(usize) -> Option<u32>) -> f32 {
        let mut g = Grip::default();
        g.land(1.0);
        let n = (0..2000).find(|&t| g.step(0.01, on, kilos, strokes(t))).expect("never free");
        n as f32 * 0.01
    }

    #[test]
    fn more_and_heavier_attackers_take_longer_to_throw_off() {
        let squad = |on, kilos| struggle(on, kilos, |_| None);
        assert!(squad(1, 58.0) < squad(2, 116.0) && squad(2, 116.0) < squad(3, 174.0));
        assert!(squad(1, 58.0) < squad(1, 170.0));
        assert!((SHORTEST..LONGEST + 0.05).contains(&squad(3, 900.0)));
        // Who hits the key five times a second gets up in less than half the time.
        let (still, busy) = (struggle(1, 58.0, |_| Some(0)), struggle(1, 58.0, |t| Some((t % 20 == 0) as u32)));
        assert!(busy < still * 0.5, "{busy} against {still}");
    }

    #[test]
    fn once_free_it_gets_up_and_stands_firm() {
        let mut g = Grip::default();
        g.land(1.0);
        g.step(0.1, 1, 60.0, None);
        assert!(g.down() && g.firm());
        let up = (0..500).find(|_| !{ g.step(0.01, 0, 0.0, None); g.down() }).unwrap();
        assert!((60..140).contains(&up), "{up}");
        assert!(g.firm());
        (0..800).for_each(|_| { g.step(0.01, 0, 0.0, None); });
        assert!(!g.firm() && g.laid == 0.0);
    }

    use crate::game::ids::MapId;
    use crate::game::world::World;

    #[test]
    fn pounce_coils_flies_in_an_arc_and_pins() {
        let world = World::generate(MapId::EarthOutpost);
        let nav = Nav::new(&world);
        let mut p = Pounce::default();
        assert!(p.start(Vec2::new(0.0, 0.0), 0, Vec2::new(0.0, 7.0), &nav));
        assert_eq!(p.stage, Stage::Coil);
        let mut launched = false;
        for _ in 0..20 {
            if p.step_coil(0.02, Vec2::ZERO, Vec2::new(0.0, 7.0)) {
                launched = true;
                break;
            }
        }
        assert!(launched && p.is_flying());
        let mut peak = 0.0f32;
        loop {
            let (pos, landed) = p.step_fly(0.02);
            peak = peak.max(pos.y - terrain_height(pos.x, pos.z));
            if landed {
                break;
            }
        }
        assert!(peak > 1.2, "arc too flat: {peak}");
        p.latch();
        assert!(p.is_pinning());
        let bites: usize = (0..60).filter(|_| p.step_pin(0.02)).count();
        assert!(bites >= 2, "expected maul bites, got {bites}");
    }
}
