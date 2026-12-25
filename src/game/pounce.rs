//! Predator pounce-and-pin attacks: agile aliens and beasts coil, leap ballistically onto a
//! soldier from afar, knock them to the ground, and maul them until teammates kill or shove the
//! attacker off.

use glam::{Vec2, Vec3};

use crate::game::models::terrain_height;
use crate::game::nav::Nav;
use crate::game::zombie::ZombieKind;

/// Distance range (meters) from which a predator can launch a pounce.
pub const RANGE: std::ops::Range<f32> = 4.5..10.8;
/// Seconds the predator coils/telegraphs before launching.
pub const COIL: f32 = 0.28;
/// Landing hit radius (meters) to successfully pin the target.
pub const CATCH: f32 = 1.65;
/// How far (meters) a pinned victim can be from its attacker, and one it coils at.
pub const HOLD: f32 = CATCH + 0.5;
pub const SIGHT: f32 = RANGE.end + 2.0;
/// Seconds between maul bites while pinning a victim.
pub const MAUL_BEAT: f32 = 0.55;
/// Seconds before the same predator can pounce again.
pub const COOLDOWN: f32 = 10.5;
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

/// Whether this creature species can perform a pounce-and-pin attack.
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

    /// Advances the coil stage; when finished, locks onto the updated target point and launches.
    pub fn step_coil(&mut self, dt: f32, from: Vec2, goal: Vec2) -> bool {
        self.t += dt;
        self.from = Vec3::new(from.x, terrain_height(from.x, from.y), from.y);
        self.to = Vec3::new(goal.x, terrain_height(goal.x, goal.y), goal.y);
        if self.t >= COIL {
            self.stage = Stage::Fly;
            self.t = 0.0;
            let d = from.distance(goal).max(1.0);
            self.dur = (d / 16.5).clamp(0.36, 0.62);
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

    pub fn yaw(&self) -> f32 {
        (self.to.x - self.from.x).atan2(self.to.z - self.from.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
