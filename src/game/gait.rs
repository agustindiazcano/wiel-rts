//! Paces of whoever goes on foot, and the breath that a sprint takes. The player, the squad and the
//! hostile riflemen share them.

use std::f32::consts::TAU;

/// Meters per second of each pace. A run is a jog with the gear on; a sprint lasts what the breath does.
pub const WALK: f32 = 1.5;
pub const RUN: f32 = 3.55;
pub const SPRINT: f32 = 5.45;
pub const CROUCH: f32 = 1.45;
pub const CRAWL: f32 = 0.9;

/// AI turns the weapon along the shortest arc. Manual mouse input stays direct.
pub fn track(yaw: f32, goal: f32, sights: f32, dt: f32) -> f32 {
    let limit = (4.6 - 1.9 * sights) * dt;
    yaw + bearing_error(yaw, goal).clamp(-limit, limit)
}

fn bearing_error(yaw: f32, goal: f32) -> f32 {
    (goal - yaw + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5
}

pub fn lined_up(yaw: f32, goal: f32, speed: f32, sights: f32, aimed: bool) -> bool {
    speed <= RUN * 1.08
        && (!aimed || sights >= 0.8 && speed <= WALK * 1.25)
        && bearing_error(yaw, goal).abs() < if aimed { 0.04 } else { 0.15 }
}

/// Breath goes from 0 to this.
pub const FULL: f32 = 100.0;
/// Per second: what a sprint takes, and what comes back standing still, walking and running.
const SPENDS: f32 = 13.0;
const RESTS: [f32; 3] = [20.0, 13.0, 6.0];
/// Out of breath, nobody sprints again until this much is back, and they run slower meanwhile.
const RECOVERED: f32 = 30.0;
const WEARY: f32 = 0.82;

/// What is left to sprint with.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Breath {
    pub left: f32,
    /// It ran out and is not back yet.
    pub spent: bool,
}

impl Default for Breath {
    fn default() -> Self {
        Self { left: FULL, spent: false }
    }
}

impl Breath {
    pub fn can_sprint(&self) -> bool {
        !self.spent && self.left > 0.0
    }

    /// Takes a part of it at once, as a jump does. Returns whether there was enough.
    pub fn pay(&mut self, cost: f32) -> bool {
        let enough = self.left >= cost;
        if enough {
            self.left -= cost;
        }
        enough
    }

    /// Part of the running speed left.
    pub fn legs(&self) -> f32 {
        if self.spent { WEARY } else { 1.0 }
    }

    /// Goes at `speed` for a moment. `full` is how much it can hold.
    pub fn go(&mut self, dt: f32, speed: f32, full: f32) {
        if speed > RUN * 1.15 {
            self.left = (self.left - SPENDS * dt).max(0.0);
            self.spent |= self.left <= 0.0;
        } else {
            let rest = if speed < 0.4 { RESTS[0] } else if speed < WALK * 1.35 { RESTS[1] } else { RESTS[2] };
            self.left = (self.left + rest * dt).min(full);
            self.spent &= self.left < RECOVERED;
        }
    }
}

/// How wide the legs open: about half at a walk, 1 at a run.
pub fn stride(speed: f32) -> f32 {
    (speed / RUN).max(0.0).powf(0.6).min(1.3)
}

/// The speed that opens the legs so much: the opposite of `stride`.
pub fn speed_of(stride: f32) -> f32 {
    RUN * stride.max(0.0).powf(1.0 / 0.6)
}

/// Radians of the gait per meter: the steps get longer with the speed.
pub fn cadence(speed: f32) -> f32 {
    TAU / (0.8 + 0.5 * speed)
}

/// Radians of the gait per second at this speed.
pub fn pace(speed: f32) -> f32 {
    speed * cadence(speed)
}

/// How wide the legs open and radians per second of somebody who is `height` times as tall as a
/// soldier: at the same speed the short ones take more steps. Slower than a shuffle they stand still.
pub fn of_height(speed: f32, height: f32) -> (f32, f32) {
    let own = speed / height;
    if own < 0.2 { (0.0, 0.0) } else { (stride(own), pace(own)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combat_tracking_wraps_and_requires_a_settled_weapon() {
        let yaw = track(3.1, -3.1, 1.0, 0.05);
        assert!(lined_up(yaw, -3.1, WALK, 1.0, true));
        assert!(!lined_up(track(0.0, 1.0, 0.0, 0.05), 1.0, WALK, 0.0, false));
        assert!(!lined_up(yaw, yaw, WALK, 0.5, true));
        assert!(!lined_up(yaw, yaw, SPRINT, 0.0, false));
        assert!(lined_up(yaw, yaw, RUN, 0.0, false));
    }

    #[test]
    fn a_sprint_runs_out_and_comes_back_with_rest() {
        let mut b = Breath::default();
        let mut t = 0.0;
        while b.can_sprint() {
            b.go(0.05, SPRINT, FULL);
            t += 0.05;
        }
        assert!((5.0..12.0).contains(&t), "{t} s");
        assert!(b.legs() < 1.0);
        let rest = |speed: f32| {
            let (mut b, mut t) = (b, 0.0);
            while !b.can_sprint() {
                b.go(0.05, speed, FULL);
                t += 0.05;
            }
            t
        };
        assert!(rest(0.0) < rest(WALK) && rest(WALK) < rest(RUN), "{} {} {}", rest(0.0), rest(WALK), rest(RUN));
    }

    #[test]
    fn steps_get_longer_and_faster_with_the_speed() {
        for (slow, fast) in [(WALK, RUN), (RUN, SPRINT)] {
            assert!(stride(slow) < stride(fast) && cadence(slow) > cadence(fast));
            assert!(slow * cadence(slow) < fast * cadence(fast), "steps per second");
        }
        assert_eq!(stride(0.0), 0.0);
        for speed in [0.4, WALK, RUN, SPRINT] {
            assert!((speed_of(stride(speed)) - speed).abs() < 0.01);
        }
    }
}
