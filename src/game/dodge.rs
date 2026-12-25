//! Lateral combat dodges and sidesteps for soldiers and agile creatures.

use glam::Vec2;

use crate::game::gait::Breath;
use crate::game::nav::Nav;

/// Breath spent by a soldier on a combat sidestep or dive.
pub const COST: f32 = 12.0;

/// Active lateral dodge impulse and cooldown.
#[derive(Copy, Clone, Debug, Default)]
pub struct Dodge {
    pub dir: Vec2,
    pub left: f32,
    pub total: f32,
    pub speed: f32,
    pub cooldown: f32,
}

impl Dodge {
    pub fn active(&self) -> bool {
        self.left > 0.0 && self.total > 0.0
    }

    /// Progress from 0 at start to 1 at end.
    pub fn progress(&self) -> f32 {
        if self.total > 0.0 {
            (1.0 - self.left / self.total).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Advances timers. While dodging, returns the instantaneous velocity burst.
    pub fn step(&mut self, dt: f32) -> Option<Vec2> {
        self.cooldown = (self.cooldown - dt).max(0.0);
        if self.left <= 0.0 {
            return None;
        }
        self.left = (self.left - dt).max(0.0);
        let t = self.progress();
        // Fast launch, smooth braking at the end of the sidestep.
        let curve = (t * std::f32::consts::PI).sin().max(0.0).powf(0.55).max(0.25);
        Some(self.dir * (self.speed * curve))
    }

    /// Attempts a lateral dodge perpendicular to `threat_dir` (which points toward the threat).
    /// `bias_along`: negative to angle slightly backward (infantry), positive to angle forward (beasts).
    #[allow(clippy::too_many_arguments)]
    pub fn trigger(
        &mut self,
        pos: Vec2,
        threat_dir: Vec2,
        sign: f32,
        bias_along: f32,
        speed: f32,
        duration: f32,
        cooldown: f32,
        breath: Option<&mut Breath>,
        nav: &Nav,
    ) -> bool {
        if self.left > 0.0 || self.cooldown > 0.0 {
            return false;
        }
        let fwd = threat_dir.normalize_or(Vec2::Y);
        let side = fwd.perp();
        let reach = (speed * duration * 0.78).max(1.4);
        let chosen = [sign, -sign].into_iter().find_map(|s| {
            let cand = (side * s + fwd * bias_along).normalize_or(side * s);
            nav.clear(pos, pos + cand * reach).then_some(cand)
        });
        let Some(dir) = chosen else { return false };
        if let Some(b) = breath {
            if !b.pay(COST) {
                return false;
            }
        }
        *self = Self { dir, left: duration, total: duration, speed, cooldown };
        true
    }

    /// Signed bank amount (-1 left, +1 right) relative to facing `yaw`, for body-tilt animation.
    pub fn bank(&self, yaw: f32) -> f32 {
        if !self.active() {
            return 0.0;
        }
        let right = Vec2::new(yaw.cos(), -yaw.sin());
        let env = (self.progress() * std::f32::consts::PI).sin();
        self.dir.dot(right).clamp(-1.0, 1.0) * env
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MapId;
    use crate::game::world::World;

    #[test]
    fn dodge_moves_perpendicular_and_respects_cooldown() {
        let world = World::generate(MapId::EarthOutpost);
        let nav = Nav::new(&world);
        let mut d = Dodge::default();
        let mut breath = Breath::default();
        assert!(d.trigger(Vec2::ZERO, Vec2::Y, 1.0, -0.15, 8.0, 0.36, 3.0, Some(&mut breath), &nav));
        assert!(d.active());
        assert!(breath.left < crate::game::gait::FULL);
        let mut moved = Vec2::ZERO;
        while let Some(v) = d.step(0.02) {
            moved += v * 0.02;
        }
        assert!(moved.x.abs() > 1.2, "did not move laterally: {moved}");
        assert!(!d.active());
        assert!(!d.trigger(Vec2::ZERO, Vec2::Y, 1.0, -0.15, 8.0, 0.36, 3.0, Some(&mut breath), &nav));
    }
}
