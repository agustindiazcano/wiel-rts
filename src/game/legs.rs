//! Legs whose feet stay where they step. `tools/motion/legs.py` has the same formulas, and the fit of
//! their numbers to the angles of people.
//!
//! The phase of a gait grows with the meters walked (`gait::cadence`), so where a planted foot is under
//! the body depends only on the phase: nothing has to be remembered of anybody.
//!
//! The boot has no bone: it goes with the shin. But the matrix of the shin may have a front that is not
//! square to its length, and that works as an ankle: the length follows the leg and the front, the sole.

use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, Ordering};

use glam::{Mat3, Mat4, Vec3};

use crate::game::dice::shared;
use crate::game::models::soldier::{BOOT, SHIN, THIGH};

/// How far the hips come down to walk crouched.
pub const LOW_WALK: f32 = 0.18;
/// From the knee to the sole, under the ankle.
pub const SOLE: f32 = SHIN + BOOT;
/// Ends of the sole, ahead of the ankle.
pub const HEEL: f32 = -0.07;
pub const TOE: f32 = 0.16;
pub const REACH: f32 = THIGH + SOLE - 0.002;

shared!(
    /// The legs from before slide over the ground: they stay only to compare (console: `legs sliding`).
    old_legs: AtomicBool = AtomicBool::new(false)
);

pub fn slide(on: bool) {
    old_legs(|v| v.store(on, Ordering::Relaxed));
}

pub fn sliding() -> bool {
    old_legs(|v| v.load(Ordering::Relaxed))
}

/// How much the feet hold the ground at this stride: all of it from a slow walk on.
pub fn planted(stride: f32) -> f32 {
    if sliding() { 0.0 } else { smooth((stride - 0.08) / 0.30) }
}

/// Numbers of a gait at one speed.
#[derive(Copy, Clone)]
pub struct Gait {
    /// Half of the way that the hips go over a planted foot, and where its heel is halfway through it.
    open: f32,
    middle: f32,
    /// Pitch of the sole: toe up at the landing, heel up when it leaves the ground and at its highest.
    strike: f32,
    push: f32,
    trail: f32,
    /// Parts of the flight: when the heel is highest, when the toe starts to come up and how long that takes.
    whip: f32,
    turn: f32,
    take: f32,
    /// Height of the sole in the air.
    lift: f32,
    early: f32,
    land: f32,
    /// How much of the speed of the ground the foot has when it lands.
    back: f32,
    /// Height of the hips and how much they go up over a planted foot (down in a run).
    hip: f32,
    bob: f32,
}

/// From a stroll to a sprint, at these meters per second. The numbers are those of `tools/motion/legs.py`.
const PACES: [f32; 7] = [0.8, 1.2, 1.5, 2.9, 3.55, 4.2, 5.45];
const GAITS: [Gait; 7] = [
    Gait { open: 0.455, middle: -0.153, strike: 0.242, push: 0.726, trail: 0.864, whip: 0.438, turn: 0.069, take: 0.815, lift: 0.024, early: 3.435, land: 0.131, back: 1.000, hip: 0.890, bob: 0.016 },
    Gait { open: 0.384, middle: -0.161, strike: 0.260, push: 0.848, trail: 1.043, whip: 0.425, turn: 0.058, take: 0.896, lift: 0.000, early: 2.209, land: 0.188, back: 0.937, hip: 0.889, bob: 0.016 },
    Gait { open: 0.420, middle: -0.158, strike: 0.272, push: 1.050, trail: 1.182, whip: 0.540, turn: 0.001, take: 0.924, lift: 0.000, early: 2.327, land: 0.214, back: 1.000, hip: 0.883, bob: 0.024 },
    Gait { open: 0.340, middle: -0.185, strike: 0.248, push: 0.827, trail: 1.492, whip: 0.629, turn: 0.127, take: 0.703, lift: 0.000, early: 2.100, land: 0.484, back: 1.000, hip: 0.895, bob: -0.012 },
    Gait { open: 0.350, middle: -0.175, strike: 0.327, push: 0.996, trail: 1.831, whip: 0.631, turn: 0.200, take: 0.654, lift: 0.070, early: 1.275, land: 0.416, back: 0.825, hip: 0.894, bob: -0.012 },
    Gait { open: 0.346, middle: -0.179, strike: 0.285, push: 0.888, trail: 1.652, whip: 0.664, turn: 0.191, take: 0.645, lift: 0.130, early: 1.638, land: 0.498, back: 0.950, hip: 0.894, bob: -0.012 },
    Gait { open: 0.340, middle: -0.118, strike: 0.196, push: 0.681, trail: 1.538, whip: 0.750, turn: 0.282, take: 0.500, lift: 0.278, early: 1.200, land: 0.330, back: 0.720, hip: 0.900, bob: -0.014 },
];

/// One foot: how far ahead of the hips its heel would be if the sole were flat, the pitch of the sole
/// (heel up) and the height of its lowest end.
#[derive(Copy, Clone, Debug)]
pub struct Step {
    pub ahead: f32,
    pub pitch: f32,
    pub lift: f32,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// From 0 up to 1 and back, without a corner at the end.
fn hump(x: f32) -> f32 {
    let s = (PI * x.min(1.0)).sin();
    if x > 0.5 { s * s } else { s }
}

impl Gait {
    pub fn at(speed: f32) -> Self {
        let speed = speed.clamp(PACES[0], PACES[PACES.len() - 1]);
        let i = PACES[1..PACES.len() - 1].iter().take_while(|p| speed >= **p).count();
        let k = (speed - PACES[i]) / (PACES[i + 1] - PACES[i]);
        let (a, b) = (&GAITS[i], &GAITS[i + 1]);
        let mix = |f: fn(&Gait) -> f32| f(a) + (f(b) - f(a)) * k;
        Self {
            open: mix(|g| g.open),
            middle: mix(|g| g.middle),
            strike: mix(|g| g.strike),
            push: mix(|g| g.push),
            trail: mix(|g| g.trail),
            whip: mix(|g| g.whip),
            turn: mix(|g| g.turn),
            take: mix(|g| g.take),
            lift: mix(|g| g.lift),
            early: mix(|g| g.early),
            land: mix(|g| g.land),
            back: mix(|g| g.back),
            hip: mix(|g| g.hip),
            bob: mix(|g| g.bob),
        }
    }

    pub fn hips(&self, phase: f32) -> f32 {
        self.hip + self.bob * (2.0 * phase).cos()
    }

    /// The left foot at `phase`, for `reach` meters walked per radian. PI is the middle of its contact.
    /// `crouch` (0 to 1) walks on the ball of the foot, with the feet a little farther behind.
    pub fn step(&self, phase: f32, reach: f32, crouch: f32) -> Step {
        let back = self.back + (1.0 - self.back) * crouch;
        let s = self.swing(phase, reach, back);
        Step { ahead: s.ahead - 0.07 * crouch, pitch: s.pitch + (0.65 + 0.4 * s.pitch.max(0.0) - s.pitch) * crouch, lift: s.lift }
    }

    fn swing(&self, phase: f32, reach: f32, back: f32) -> Step {
        let half = (self.open / reach).min(0.62 * PI);
        let s = (phase - PI + half).rem_euclid(TAU) - half;
        if s <= half {
            let x = (s + half) / (2.0 * half);
            let up = ((x - 0.55) / 0.45).max(0.0);
            return Step { ahead: self.middle - s * reach, pitch: self.push * up * up - self.strike * (1.0 - smooth(x / 0.22)), lift: 0.0 };
        }
        // In the air: it leaves with the speed of the ground and lands with part of it
        let air = TAU - 2.0 * half;
        let u = ((s - half) / air).min(1.0);
        let (ends, w) = (half * reach, reach * air);
        let u3 = u * u * u;
        let ahead = -ends - w * u + (2.0 * ends + w) * u3 * (u * (6.0 * u - 15.0) + 10.0) + w * (1.0 - back) * u3 * (u * (7.0 - 3.0 * u) - 4.0);
        let pitch = self.push + (self.trail - self.push) * hump(u / self.whip) - (self.push + self.strike) * smooth((u - self.turn) / self.take);
        let n = self.early;
        let hump = (n + 1.0) * ((n + 1.0) / n * (1.0 - u)).powf(n);
        Step { ahead: self.middle + ahead, pitch, lift: u * (self.lift * hump + self.land * (1.0 - u)) }
    }
}

/// Middle of the sole, under the ankle, and the direction of its toe. `heel` is where the heel would be
/// if it were flat and `face`, where the foot looks at on the ground.
pub fn sole(heel: Vec3, face: Vec3, pitch: f32) -> (Vec3, Vec3) {
    let (sin, cos) = pitch.sin_cos();
    let toe = face * cos - Vec3::Y * sin;
    // It stands on the toe with the heel up, and on the heel with the toe up
    (if pitch > 0.0 { heel + face * (TOE - HEEL) - toe * TOE } else { heel - toe * HEEL }, toe)
}

/// The other way around: where the heel would be if a sole with its middle here were flat.
pub fn heel_of(middle: Vec3, toe: Vec3, face: Vec3, pitch: f32) -> Vec3 {
    if pitch > 0.0 { middle + toe * TOE - face * (TOE - HEEL) } else { middle + toe * HEEL }
}

/// Thigh and shin from the hip to the middle of a sole. The knee bends toward `face`.
pub fn reach(hip: Vec3, middle: Vec3, toe: Vec3, face: Vec3) -> (Mat4, Mat4) {
    reach_with_margin(hip, middle, toe, face, 0.0)
}

pub(super) fn reach_with_margin(hip: Vec3, middle: Vec3, toe: Vec3, face: Vec3, margin: f32) -> (Mat4, Mat4) {
    let (knee, end) = super::soldier::solve_two_bone(hip, middle, THIGH, SOLE, face, REACH - margin);
    let thigh = super::soldier::limb(hip, knee - hip, face);
    let up = (knee - end) / SOLE;
    let side = up.cross(toe).normalize_or(thigh.x_axis.truncate());
    (thigh, Mat4::from_translation(knee) * Mat4::from_mat3(Mat3::from_cols(side, up, toe)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::gait;

    /// While a foot is down it goes back under the body exactly as much as the body goes ahead.
    #[test]
    fn a_planted_foot_stays_where_it_stepped() {
        for speed in [0.6, 1.0, gait::WALK, 2.4, gait::RUN, gait::SPRINT] {
            let (g, reach) = (Gait::at(speed), 1.0 / gait::cadence(speed));
            let mut last: Option<f32> = None;
            let mut down = 0;
            for i in 0..400 {
                let phase = i as f32 * TAU / 400.0;
                let s = g.step(phase, reach, 0.0);
                assert!(s.lift >= 0.0);
                let at = (s.lift == 0.0).then_some(s.ahead + phase * reach);
                if let (Some(a), Some(b)) = (last, at) {
                    assert!((a - b).abs() < 1e-4, "{speed} m/s: {} m", a - b);
                    down += 1;
                }
                last = at;
            }
            let part = down as f32 / 400.0;
            assert!(if speed <= gait::WALK { part > 0.5 } else { part > 0.15 && part < 0.6 }, "{speed} m/s: down {part}");
        }
    }

    #[test]
    fn steps_have_no_jumps() {
        for speed in [0.8, gait::WALK, gait::RUN, gait::SPRINT] {
            let (g, reach) = (Gait::at(speed), 1.0 / gait::cadence(speed));
            for i in 0..2000 {
                let [a, b] = [i, i + 1].map(|k| g.step(k as f32 * TAU / 2000.0, reach, 0.0));
                assert!((a.ahead - b.ahead).abs() < 0.012 && (a.pitch - b.pitch).abs() < 0.03 && (a.lift - b.lift).abs() < 0.008, "{speed} m/s at {i}: {a:?} {b:?}");
            }
        }
    }

    #[test]
    fn a_leg_ends_on_its_sole() {
        let face = Vec3::new(0.2, 0.0, 1.0).normalize();
        for pitch in [-0.3, 0.0, 0.7] {
            let (middle, toe) = sole(Vec3::new(0.1, 0.0, 0.15), face, pitch);
            let (thigh, shin) = reach(Vec3::new(0.1, 0.88, 0.0), middle, toe, face);
            let ends = [HEEL, TOE].map(|z| shin.transform_point3(Vec3::new(0.0, -SOLE, z)).y);
            assert!(ends[0].min(ends[1]).abs() < 1e-3, "{ends:?}");
            assert!(shin.w_axis.truncate().distance(thigh.transform_point3(-Vec3::Y * THIGH)) < 1e-4);
            assert!(shin.determinant() > 0.8, "no turned faces");
        }
    }
}
