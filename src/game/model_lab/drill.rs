//! Movements of the two marines of MODEL LAB, as functions of time. A pose only says where the hips,
//! the hands and the feet are: elbows and knees are solved. Any character of the engine can take it,
//! so the original and his replica do exactly the same.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::{Mat4, Quat, Vec3};
use wiel_engine::characters::{Frame, BONES};

use crate::game::models::soldier::{BOOT, SHIN, THIGH};
use crate::game::soldier::{arm, limb, solve_two_bone, HIP_HEIGHT};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Drill {
    Salute,
    AtEase,
    Walk,
    Run,
    JumpingJacks,
    PushUps,
    Boxing,
    Dance,
}

/// In the axes of the marine: his feet at the origin, looking at +Z, with his left at +X.
/// Hands and feet come with the right one first.
pub struct Pose {
    pub hips: Vec3,
    pub pelvis: Quat,
    pub chest: Quat,
    pub head: Quat,
    pub hands: [Hand; 2],
    /// Middle of the sole and the way the toes point.
    pub feet: [(Vec3, Vec3); 2],
}

#[derive(Copy, Clone)]
pub struct Hand {
    pub at: Vec3,
    pub palm: Vec3,
    /// Where the elbow goes.
    pub elbow: Vec3,
}

const SIDE: [f32; 2] = [-1.0, 1.0];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// 0 before `a`, 1 after `b`.
pub fn ease(a: f32, b: f32, t: f32) -> f32 {
    let k = ((t - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Goes up from `a` to `b`, stays, and comes down from `c` to `d`.
pub fn hold(a: f32, b: f32, c: f32, d: f32, t: f32) -> f32 {
    ease(a, b, t) * (1.0 - ease(c, d, t))
}

fn blend(a: Hand, b: Hand, k: f32) -> Hand {
    Hand { at: a.at.lerp(b.at, k), palm: a.palm.lerp(b.palm, k), elbow: a.elbow.lerp(b.elbow, k) }
}

/// Standing still, breathing.
fn standing(t: f32) -> Pose {
    let breath = (t * 1.7).sin();
    let relaxed = |s: f32| Hand { at: v(s * 0.275, 0.865 + 0.004 * breath, 0.045), palm: v(-s, 0.0, 0.1), elbow: v(s * 0.35, 0.0, -1.0) };
    Pose {
        hips: v(0.0, HIP_HEIGHT - 0.012, 0.0),
        pelvis: Quat::IDENTITY,
        chest: Quat::from_rotation_x(-0.012 * breath),
        head: Quat::IDENTITY,
        hands: SIDE.map(relaxed),
        feet: SIDE.map(|s| (v(s * 0.115, 0.0, 0.0), v(s * 0.22, 0.0, 1.0))),
    }
}

/// One foot walking in place: on the ground it goes back, in the air it comes forward.
fn step(phase: f32, reach: f32, lift: f32, ground: f32) -> (f32, f32) {
    let k = (phase / TAU).rem_euclid(1.0);
    if k < ground {
        (reach * (1.0 - 2.0 * k / ground), 0.0)
    } else {
        let a = (k - ground) / (1.0 - ground);
        (-reach * (a * PI).cos(), lift * (a * PI).sin())
    }
}

fn walking(t: f32, run: f32) -> Pose {
    let mix = |a: f32, b: f32| a + (b - a) * run;
    let phase = t * mix(5.4, 9.6);
    let mut p = standing(t);
    let lean = mix(0.04, 0.20);
    let sway = phase.sin();
    p.hips = v(0.014 * phase.cos(), HIP_HEIGHT - mix(0.035, 0.075) + mix(0.016, 0.040) * (2.0 * phase).cos(), 0.0);
    p.pelvis = Quat::from_rotation_y(-0.12 * sway) * Quat::from_rotation_x(lean * 0.4);
    p.chest = Quat::from_rotation_y(mix(0.14, 0.24) * sway) * Quat::from_rotation_x(lean);
    p.head = Quat::from_rotation_x(lean * 0.3);
    for (i, s) in SIDE.into_iter().enumerate() {
        let (z, y) = step(phase + if i == 0 { 0.0 } else { PI }, mix(0.27, 0.36), mix(0.10, 0.30), mix(0.60, 0.42));
        p.feet[i] = (v(s * mix(0.095, 0.075), y, z), v(s * 0.10, 0.0, 1.0));
        // Each arm goes with the other leg.
        let k = if i == 0 { -1.0 } else { 1.0 } * phase.cos();
        let (slow, fast) = (v(s * 0.29, 0.90 + 0.05 * k.max(0.0), 0.06 + 0.22 * k), v(s * (0.25 - 0.06 * k), 1.15 + 0.17 * k, 0.14 + 0.24 * k));
        p.hands[i].at = slow.lerp(fast, run);
        p.hands[i].elbow = v(s * 0.3, -0.2 * run, -1.0);
    }
    p
}

impl Drill {
    pub fn pose(self, t: f32) -> Pose {
        match self {
            Self::Salute => {
                let mut p = standing(t);
                let t = t % 5.0;
                let k = hold(0.6, 1.05, 3.4, 3.9, t);
                p.feet = SIDE.map(|s| (v(s * 0.075, 0.0, 0.0), v(s * 0.30, 0.0, 1.0)));
                let brow = Hand { at: v(-0.135, 1.700, 0.150), palm: v(0.15, -0.75, 0.55), elbow: v(-1.0, -0.15, 0.10) };
                // The hand goes up by the front, not through the vest.
                p.hands[0] = blend(p.hands[0], brow, k);
                p.hands[0].at += v(-0.10, 0.0, 0.16) * (k * (1.0 - k) * 4.0);
                p.chest = Quat::from_rotation_x(-0.05 * k) * p.chest;
                p.head = Quat::from_rotation_x(-0.04 * k);
                p
            }
            Self::AtEase => {
                let mut p = standing(t);
                let shift = (t * 0.55).sin();
                p.hips += v(0.045 * shift, -0.012, 0.0);
                p.pelvis = Quat::from_rotation_z(-0.05 * shift);
                p.chest = Quat::from_rotation_z(0.035 * shift) * p.chest;
                p.feet = SIDE.map(|s| (v(s * 0.19, 0.0, 0.0), v(s * 0.30, 0.0, 1.0)));
                p.head = Quat::from_rotation_y(0.75 * (t * 0.42).sin() * ease(0.2, 0.8, (t * 0.42).sin().abs())) * Quat::from_rotation_x(0.10 * (t * 0.9).sin());
                // Hands together at the belt.
                p.hands = SIDE.map(|s| Hand { at: v(s * 0.045, 1.025, 0.245), palm: v(-s * 0.2, 0.2, -1.0), elbow: v(s, -0.35, -0.55) });
                p
            }
            Self::Walk => walking(t, 0.0),
            Self::Run => walking(t, 1.0),
            Self::JumpingJacks => {
                let phase = t * 5.6;
                let open = 0.5 - 0.5 * phase.cos();
                let air = phase.sin().abs().powf(1.4) * 0.11;
                let mut p = standing(t);
                p.hips = v(0.0, HIP_HEIGHT - 0.045 - 0.055 * open + air, 0.0);
                p.feet = SIDE.map(|s| (v(s * (0.09 + 0.26 * open), air, 0.0), v(s * 0.25, 0.0, 1.0)));
                let a = 0.22 + 2.55 * open;
                p.hands = SIDE.map(|s| Hand { at: v(s * (0.21 + 0.57 * a.sin()), p.hips.y + 0.533 - 0.57 * a.cos(), 0.06), palm: v(s * a.cos(), a.sin(), 0.0) * -1.0, elbow: v(s * a.cos(), a.sin(), -0.3) });
                p
            }
            Self::PushUps => {
                // The body is a board that turns around the toes.
                let up = 0.5 + 0.5 * (t * 2.6).cos();
                let tilt = 0.085 + 0.185 * up;
                let turn = FRAC_PI_2 - tilt;
                let along = v(0.0, tilt.sin(), tilt.cos());
                let toes = v(0.0, 0.165, -0.95);
                let hips = toes + along * (HIP_HEIGHT - 0.004);
                let body = Quat::from_rotation_x(turn);
                let shoulder = hips + along * 0.533;
                Pose {
                    hips,
                    pelvis: body,
                    chest: body,
                    head: Quat::from_rotation_x(turn - 0.55),
                    hands: SIDE.map(|s| Hand { at: v(s * 0.29, 0.085, shoulder.z + 0.01), palm: v(-s * 0.4, 0.0, -1.0), elbow: v(s, 0.25, -0.9) }),
                    feet: SIDE.map(|s| (v(s * 0.09, toes.y, toes.z), v(0.0, -1.0, 0.0))),
                }
            }
            Self::Boxing => {
                let c = (t * 1.05) % 3.0;
                let bounce = (t * 7.0).sin();
                let jab = hold(0.10, 0.22, 0.26, 0.44, c) + hold(0.52, 0.64, 0.68, 0.86, c);
                let cross = hold(0.95, 1.10, 1.16, 1.42, c);
                let hook = hold(1.62, 1.82, 1.88, 2.15, c);
                let duck = hold(2.25, 2.45, 2.55, 2.85, c);
                let mut p = standing(t);
                let turn = -0.42 - 0.35 * jab + 0.85 * cross - 0.75 * hook;
                p.hips = v(0.06 * duck * (c * 8.0).sin(), HIP_HEIGHT - 0.075 + 0.010 * bounce - 0.16 * duck, 0.05 * cross);
                p.pelvis = Quat::from_rotation_y(turn * 0.55);
                p.chest = Quat::from_rotation_y(turn) * Quat::from_rotation_x(0.12 + 0.10 * cross + 0.25 * duck);
                p.head = Quat::from_rotation_y(turn * 0.15) * Quat::from_rotation_x(0.10 + 0.12 * duck);
                p.feet = [(v(-0.16, 0.0, -0.20), v(-0.75, 0.0, 1.0)), (v(0.13, 0.0, 0.20), v(-0.12, 0.0, 1.0))];
                let y = p.hips.y + 0.57;
                let guard = |s: f32| Hand { at: v(s * 0.105, y, 0.265), palm: v(-s, 0.0, 0.0), elbow: v(s * 0.35, -1.0, 0.0) };
                let hit = |s: f32, reach: f32| Hand { at: v(s * 0.02, y + 0.02, reach), palm: v(0.0, -1.0, 0.0), elbow: v(s, -0.35, 0.0) };
                p.hands = [blend(guard(-1.0), hit(-1.0, 0.70), cross), blend(blend(guard(1.0), hit(1.0, 0.68), jab), Hand { at: v(-0.12, y + 0.03, 0.42), palm: v(-0.2, -0.9, -0.4), elbow: v(1.0, 0.35, 0.2) }, hook)];
                p
            }
            Self::Dance => {
                let beat = t * 4.2;
                let (s1, s2) = (beat.sin(), (beat * 2.0).sin());
                let mut p = standing(t);
                p.hips = v(0.085 * s1, HIP_HEIGHT - 0.085 - 0.030 * s2, 0.015 * (beat * 2.0).cos());
                p.pelvis = Quat::from_rotation_y(0.28 * s1) * Quat::from_rotation_z(-0.13 * s1);
                p.chest = Quat::from_rotation_y(-0.22 * s1) * Quat::from_rotation_z(0.11 * s1) * Quat::from_rotation_x(0.06);
                p.head = Quat::from_rotation_y(0.20 * s1) * Quat::from_rotation_x(0.10 * s2);
                for (i, s) in SIDE.into_iter().enumerate() {
                    // The foot without weight lifts its heel... and the whole boot with it.
                    let free = (-s * s1).max(0.0);
                    p.feet[i] = (v(s * 0.17, 0.07 * free * free, 0.05 * free), v(s * 0.35, 0.0, 1.0));
                    let roll = beat * 2.0 + if i == 0 { 0.0 } else { PI };
                    let high = 0.5 + 0.5 * (beat * 0.25).sin();
                    p.hands[i] = Hand { at: v(s * (0.20 + 0.16 * high) + 0.05 * s1, 1.17 + 0.42 * high + 0.075 * roll.sin(), 0.30 + 0.075 * roll.cos()), palm: v(-s, 0.2, 0.2), elbow: v(s, -0.7, -0.2) };
                }
                p
            }
        }
    }
}

/// Bones of a character in this pose, in the order of `characters::Bone`.
pub fn bones(p: &Pose, frame: &Frame, root: Mat4) -> [Mat4; BONES] {
    let body = root * Mat4::from_rotation_translation(p.chest, p.hips);
    let pelvis = root * Mat4::from_rotation_translation(p.pelvis, p.hips);
    let head = root * Mat4::from_rotation_translation(p.head, root.inverse().transform_point3(body.transform_point3(frame.neck)));
    let at = |q: Vec3| root.transform_point3(q);
    let dir = |d: Vec3| root.transform_vector3(d).normalize_or(Vec3::Z);
    let mut arms = [[Mat4::IDENTITY; 3]; 2];
    let mut legs = [[Mat4::IDENTITY; 2]; 2];
    for (i, s) in SIDE.into_iter().enumerate() {
        let h = p.hands[i];
        let shoulder = body.transform_point3(Vec3::new(s * frame.shoulder.x, frame.shoulder.y, frame.shoulder.z));
        arms[i] = arm(shoulder, at(h.at), dir(h.palm), dir(h.elbow));
        let (sole, toes) = (at(p.feet[i].0), dir(p.feet[i].1));
        let hip = pelvis.transform_point3(Vec3::new(s * 0.098, 0.0, 0.0));
        let (knee, heel) = solve_two_bone(hip, sole, THIGH, SHIN + BOOT, toes, THIGH + SHIN + BOOT - 0.002);
        legs[i] = [limb(hip, knee - hip, toes), limb(knee, heel - knee, toes)];
    }
    let ([[ru, rf, rh], [lu, lf, lh]], [[rt, rs], [lt, ls]]) = (arms, legs);
    [body, head, pelvis, ru, rh, rf, lu, lh, lf, lt, ls, rt, rs]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Drill; 8] = [Drill::Salute, Drill::AtEase, Drill::Walk, Drill::Run, Drill::JumpingJacks, Drill::PushUps, Drill::Boxing, Drill::Dance];

    fn frame() -> Frame {
        Frame { shoulder: Vec3::new(0.2104, 0.5329, -0.0254), neck: Vec3::new(0.0, 0.6588, -0.002) }
    }

    /// Nobody sinks in the ground, nothing jumps between two frames and the feet reach their place.
    #[test]
    fn drills_are_smooth_and_stay_over_the_ground() {
        for drill in ALL {
            let mut last: Option<[Mat4; BONES]> = None;
            for k in 0..1500 {
                let t = k as f32 / 100.0;
                let b = bones(&drill.pose(t), &frame(), Mat4::IDENTITY);
                for (i, m) in b.iter().enumerate() {
                    assert!(m.is_finite(), "{drill:?} bone {i} at {t}");
                }
                for shin in [b[10], b[12]] {
                    let sole = shin.transform_point3(Vec3::new(0.0, -(SHIN + BOOT), 0.0));
                    assert!(sole.y > -0.02, "{drill:?}: a sole at {} at {t}", sole.y);
                }
                if let Some(old) = last {
                    for i in [5, 8, 10, 12] {
                        let tip = Vec3::new(0.0, -0.3, 0.0);
                        let d = b[i].transform_point3(tip).distance(old[i].transform_point3(tip));
                        assert!(d < 0.14, "{drill:?}: bone {i} jumps {d} at {t}");
                    }
                }
                last = Some(b);
            }
        }
    }
}
