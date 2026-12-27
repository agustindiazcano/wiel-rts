//! Movements of the golem of MODEL LAB: 14 stiff parts and the turns of their joints, as functions of
//! time. Whatever it does, its lowest point rests on the ground.

use glam::{Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use super::drill::{ease, hold};
use crate::game::ids::MeshId;
use crate::game::models::model_lab::GOLEM_JOINTS;

pub const PARTS: usize = 15;
const PELVIS: usize = 0;
const CHEST: usize = 1;
const HEAD: usize = 2;
/// Left limbs; the right ones are 3 further.
const ARM: usize = 3;
const FORE: usize = 4;
const FIST: usize = 5;
const THIGH: usize = 9;
const SHIN: usize = 10;
const FOOT: usize = 11;
const PARENT: [usize; PARTS] = [PELVIS, PELVIS, CHEST, CHEST, ARM, FORE, CHEST, ARM + 3, FORE + 3, PELVIS, THIGH, SHIN, PELVIS, THIGH + 3, SHIN + 3];
const MESHES: [MeshId; PARTS] = [
    MeshId::LabGolemPelvis, MeshId::LabGolemChest, MeshId::LabGolemHead, MeshId::LabGolemArmL, MeshId::LabGolemForeL, MeshId::LabGolemFistL, MeshId::LabGolemArmR, MeshId::LabGolemForeR,
    MeshId::LabGolemFistR, MeshId::LabGolemThighL, MeshId::LabGolemShinL, MeshId::LabGolemFootL, MeshId::LabGolemThighR, MeshId::LabGolemShinR, MeshId::LabGolemFootR,
];
/// Balls that fill the body, from the joint of their part: what can touch the ground.
const BALLS: [(usize, Vec3, f32); 9] = [
    (PELVIS, Vec3::new(0.0, 0.1, 0.0), 0.80), (CHEST, Vec3::new(0.0, 1.35, -0.05), 1.02), (HEAD, Vec3::new(0.0, 0.50, 0.0), 0.60),
    (FORE, Vec3::new(0.05, -0.5, 0.0), 0.55), (FORE + 3, Vec3::new(-0.05, -0.5, 0.0), 0.55), (FIST, Vec3::new(0.0, -0.40, 0.0), 0.44), (FIST + 3, Vec3::new(0.0, -0.40, 0.0), 0.44),
    (SHIN, Vec3::new(0.0, -0.2, 0.0), 0.45), (SHIN + 3, Vec3::new(0.0, -0.2, 0.0), 0.45),
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GolemClip {
    Awake,
    Walk,
    Smash,
    Punches,
    Throw,
    Rage,
    Fall,
}

impl GolemClip {
    pub const ALL: [Self; 7] = [Self::Awake, Self::Walk, Self::Smash, Self::Punches, Self::Throw, Self::Rage, Self::Fall];

    pub fn label(self) -> &'static str {
        match self {
            Self::Awake => "AWAKE",
            Self::Walk => "HEAVY WALK",
            Self::Smash => "GROUND SMASH",
            Self::Punches => "PUNCHES",
            Self::Throw => "ROCK THROW",
            Self::Rage => "RAGE",
            Self::Fall => "FALL AND GET UP",
        }
    }
}

/// Turns of the joints. Positive `x` of a limb takes it back; negative, forward.
struct Turns {
    root: Quat,
    turn: [Quat; PARTS],
    /// How much each foot stays flat on the ground, the left one first.
    flat: f32,
    /// The rock it carries: 0 lying in front, 1 in the hands, and its flight after leaving them.
    rock: Option<(f32, f32)>,
}

const THROW: f32 = 5.5;
const RELEASE: f32 = 3.25;

fn x(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
fn y(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
fn z(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}

fn turns(clip: GolemClip, t: f32) -> Turns {
    let mut turn = [Quat::IDENTITY; PARTS];
    let breath = (t * 1.3).sin();
    // Both sides at once: `s` is 1 at the left and -1 at the right.
    let mut arms = |lift: f32, open: f32, elbow: f32| {
        for (i, s) in [(0, 1.0), (3, -1.0)] {
            turn[ARM + i] = x(-lift) * z(s * open);
            turn[FORE + i] = x(-elbow);
        }
    };
    let mut out = Turns { root: Quat::IDENTITY, turn: [Quat::IDENTITY; PARTS], flat: 1.0, rock: None };
    let legs = |turn: &mut [Quat; PARTS], bend: f32, open: f32| {
        for (i, s) in [(0, 1.0), (3, -1.0)] {
            turn[THIGH + i] = x(-bend) * z(s * open);
            turn[SHIN + i] = x(bend * 1.75);
        }
    };
    match clip {
        GolemClip::Awake => {
            arms(0.05 + 0.03 * breath, 0.10, 0.22);
            turn[CHEST] = x(0.04 + 0.025 * breath);
            turn[HEAD] = y(0.65 * (t * 0.45).sin()) * x(0.05);
            legs(&mut turn, 0.06 + 0.015 * breath, 0.06);
        }
        GolemClip::Walk => {
            let ph = t * 2.7;
            for (i, k) in [(0, 0.0), (3, std::f32::consts::PI)] {
                let p = ph + k;
                turn[THIGH + i] = x(-0.12 - 0.42 * p.sin());
                turn[SHIN + i] = x(0.22 + 0.62 * p.cos().max(0.0).powi(2));
                turn[ARM + i] = x(0.38 * p.sin()) * z(if i == 0 { 0.14 } else { -0.14 });
                turn[FORE + i] = x(-0.35 - 0.20 * (-p.sin()).max(0.0));
            }
            turn[PELVIS] = y(-0.10 * ph.sin()) * z(0.045 * ph.cos());
            turn[CHEST] = y(0.22 * ph.sin()) * z(-0.09 * ph.cos()) * x(0.12);
            turn[HEAD] = y(-0.10 * ph.sin()) * x(0.02 + 0.03 * (2.0 * ph).cos());
        }
        GolemClip::Smash => {
            let c = t % 4.0;
            let up = hold(0.3, 1.35, 1.45, 2.0, c);
            let down = hold(1.45, 2.0, 2.45, 3.6, c);
            arms(0.05 + 2.75 * up + 0.72 * down, 0.10 - 0.06 * up, 0.25 + 0.45 * up - 0.10 * down);
            turn[CHEST] = x(0.04 - 0.30 * up + 0.62 * down);
            turn[PELVIS] = x(-0.08 * up + 0.34 * down);
            turn[HEAD] = x(0.10 * up - 0.45 * down);
            legs(&mut turn, 0.08 + 0.10 * up + 0.95 * down, 0.10 + 0.08 * down);
        }
        GolemClip::Punches => {
            let c = t % 3.2;
            let back = hold(0.0, 0.45, 0.50, 0.86, c);
            let right = hold(0.50, 0.86, 1.00, 1.42, c);
            let left = hold(1.55, 1.95, 2.08, 2.72, c);
            let load = hold(1.10, 1.50, 1.55, 1.95, c);
            arms(0.45, 0.16, 1.25);
            turn[ARM + 3] = x(-0.45 + 0.75 * back - 1.05 * right) * z(-0.16 - 0.25 * back);
            turn[FORE + 3] = x(-1.25 - 0.35 * back + 1.15 * right);
            // The left one comes from below, as an uppercut.
            turn[ARM] = x(-0.45 + 0.85 * load - 1.35 * left) * z(0.16);
            turn[FORE] = x(-1.25 + 0.55 * load - 0.45 * left);
            turn[CHEST] = y(-0.45 * back + 0.70 * right + 0.40 * load - 0.62 * left) * x(0.12 + 0.16 * right - 0.14 * left);
            turn[PELVIS] = y(-0.15 * back + 0.22 * right - 0.20 * left);
            turn[HEAD] = y(0.35 * back - 0.45 * right + 0.40 * left);
            legs(&mut turn, 0.22 + 0.14 * load + 0.06 * back, 0.14);
        }
        GolemClip::Throw => {
            let c = t % THROW;
            let grab = hold(0.2, 1.05, 1.35, 2.35, c);
            let lift = hold(1.35, 2.45, 2.92, 3.30, c);
            let cast = hold(2.92, 3.30, 3.55, 4.40, c);
            arms(0.10 + 1.05 * grab + 2.55 * lift + 1.25 * cast, 0.12 - 0.20 * grab - 0.16 * lift, 0.25 + 0.05 * grab + 0.35 * lift);
            turn[PELVIS] = x(0.50 * grab - 0.10 * lift + 0.10 * cast);
            turn[CHEST] = x(0.05 + 0.48 * grab - 0.34 * lift + 0.42 * cast);
            turn[HEAD] = x(-0.35 * grab + 0.05 * lift - 0.20 * cast);
            legs(&mut turn, 0.08 + 0.98 * grab + 0.10 * lift + 0.18 * cast, 0.12 + 0.08 * grab);
            out.rock = Some((ease(1.0, 1.35, c), (c - RELEASE).max(0.0)));
        }
        GolemClip::Rage => {
            let c = t % 5.0;
            let roar = hold(0.3, 1.0, 1.9, 2.4, c);
            let beat = hold(2.2, 2.6, 4.2, 4.8, c);
            let drum = (c * 9.0).sin();
            arms(0.15 + 0.35 * roar + 0.95 * beat, 0.14 + 0.95 * roar - 0.05 * beat, 0.30 + 0.85 * roar + 1.55 * beat);
            for (i, s) in [(0, 1.0f32), (3, -1.0)] {
                let hit = (0.5 + 0.5 * s * drum) * beat;
                turn[ARM + i] = y(-s * 0.55 * beat) * turn[ARM + i] * x(0.30 * hit);
                turn[FORE + i] *= x(0.38 * hit);
            }
            let shake = roar * (c * 34.0).sin() * 0.03;
            turn[CHEST] = x(0.04 - 0.34 * roar - 0.12 * beat) * y(shake + 0.10 * drum * beat);
            turn[HEAD] = x(-0.42 * roar - 0.12 * beat) * y(shake * 2.0);
            legs(&mut turn, 0.10 + 0.22 * roar + 0.10 * beat, 0.16);
        }
        GolemClip::Fall => {
            let c = t % 8.0;
            let stagger = hold(0.2, 0.7, 0.9, 1.4, c);
            // Falling gains speed; getting up goes through sitting.
            let k = ((c - 0.9) / 0.95).clamp(0.0, 1.0);
            let fallen = k * k * (1.0 - ease(4.2, 6.2, c));
            let bounce = hold(1.85, 1.95, 1.95, 2.15, c) * 0.07;
            let sit = hold(3.6, 4.8, 5.4, 6.8, c);
            arms(0.15 + 0.55 * stagger - 0.35 * fallen + 0.35 * sit, 0.14 + 0.75 * stagger + 0.60 * fallen - 0.35 * sit, 0.30 + 0.25 * stagger + 0.35 * sit);
            out.root = x(-(1.50 - bounce) * fallen - 0.10 * stagger);
            turn[CHEST] = x(0.04 - 0.14 * stagger + 0.75 * sit);
            turn[HEAD] = x(-0.18 * stagger + 0.20 * sit) * y(0.30 * sit * (c * 2.0).sin());
            legs(&mut turn, 0.08 + 0.18 * stagger + 0.25 * fallen + 1.05 * sit, 0.10 + 0.10 * fallen);
            out.flat = 1.0 - (fallen * 1.6).min(1.0);
        }
    }
    out.turn = turn;
    out
}

/// Where each part is, and the rock when there is one: its place and its size.
pub fn pose(clip: GolemClip, t: f32, ground: Mat4) -> ([Mat4; PARTS], Option<Mat4>) {
    let p = turns(clip, t);
    let mut at = [Mat4::IDENTITY; PARTS];
    for k in 0..PARTS {
        let mut turn = p.turn[k];
        if k == FOOT || k == FOOT + 3 {
            let leg = at[PARENT[k]].to_scale_rotation_translation().1;
            let toes = Quat::from_rotation_y(if k == FOOT { 0.14 } else { -0.14 });
            turn = Quat::IDENTITY.slerp(leg.inverse() * toes, p.flat);
        }
        at[k] = if k == PELVIS {
            Mat4::from_rotation_translation(p.root * turn, GOLEM_JOINTS[PELVIS])
        } else {
            at[PARENT[k]] * Mat4::from_rotation_translation(turn, GOLEM_JOINTS[k] - GOLEM_JOINTS[PARENT[k]])
        };
    }
    let mut low = f32::MAX;
    for (k, c, r) in BALLS {
        low = low.min(at[k].transform_point3(c).y - r);
    }
    for k in [FOOT, FOOT + 3] {
        for (a, b) in [(-0.35, -0.42), (0.35, -0.42), (-0.35, 0.95), (0.35, 0.95)] {
            low = low.min(at[k].transform_point3(Vec3::new(a, -0.42, b)).y);
        }
    }
    let world = ground * Mat4::from_translation(Vec3::Y * -low);
    let hands = |at: &[Mat4; PARTS]| (at[FIST].transform_point3(Vec3::new(-0.35, -0.55, 0.15)) + at[FIST + 3].transform_point3(Vec3::new(0.35, -0.55, 0.15))) * 0.5 - Vec3::Y * low;
    let rock = p.rock.and_then(|(held, flight)| {
        let lying = Vec3::new(0.0, 0.62, 2.35);
        let place = if flight > 0.0 {
            // Leaves from where the hands were, straight ahead.
            let from = hands(&released());
            from + Vec3::new(0.0, 3.0, 13.0) * flight - Vec3::Y * 4.9 * flight * flight
        } else {
            lying.lerp(hands(&at), held)
        };
        (place.y > -0.6).then(|| ground * Mat4::from_rotation_translation(Quat::from_rotation_x(flight * 3.0), place))
    });
    (at.map(|m| world * m), rock)
}

/// Parts in the instant in which the rock leaves the hands.
fn released() -> [Mat4; PARTS] {
    let p = turns(GolemClip::Throw, RELEASE);
    let mut at = [Mat4::IDENTITY; PARTS];
    at[PELVIS] = Mat4::from_rotation_translation(p.turn[PELVIS], GOLEM_JOINTS[PELVIS]);
    for k in 1..PARTS {
        at[k] = at[PARENT[k]] * Mat4::from_rotation_translation(p.turn[k], GOLEM_JOINTS[k] - GOLEM_JOINTS[PARENT[k]]);
    }
    at
}

pub fn draw(renderer: &mut Renderer, clip: GolemClip, t: f32, ground: Mat4) {
    let (parts, rock) = pose(clip, t, ground);
    let center = parts[CHEST].transform_point3(Vec3::ZERO);
    for (mesh, m) in MESHES.into_iter().zip(parts) {
        renderer.submit(mesh, InstanceRaw::new(m, [1.0; 4]), center, 5.0);
    }
    if let Some(m) = rock {
        let at = m.transform_point3(Vec3::ZERO);
        renderer.submit(MeshId::Boulder, InstanceRaw::new(m * Mat4::from_scale(Vec3::splat(ROCK)), [0.86, 0.80, 0.72, 1.0]), at, 1.2);
    }
}

/// Scale of `MeshId::Boulder` that makes a rock of about 0.65 m of radius.
const ROCK: f32 = 0.5;

#[cfg(test)]
mod tests {
    use super::*;

    /// In every clip it touches the ground, and nothing of it goes faster than 35 m/s.
    #[test]
    fn clips_are_smooth_and_rest_on_the_ground() {
        let peaks = GolemClip::ALL.map(|clip| {
            let (mut peak, mut last) = ((0.0f32, 0, 0.0f32), None::<[Mat4; PARTS]>);
            for k in 0..1800 {
                let t = k as f32 / 100.0;
                let (at, _) = pose(clip, t, Mat4::IDENTITY);
                let low = BALLS.iter().map(|&(k, c, r)| at[k].transform_point3(c).y - r).fold(f32::MAX, f32::min);
                assert!(low > -0.01, "{clip:?} sinks to {low} at {t}");
                assert!(at.iter().all(|m| m.is_finite() && m.w_axis.y < 9.0), "{clip:?} at {t}");
                for (i, (a, b)) in at.iter().zip(last.unwrap_or(at)).enumerate() {
                    let speed = a.w_axis.distance(b.w_axis) * 100.0;
                    if speed > peak.0 {
                        peak = (speed, i, t);
                    }
                }
                last = Some(at);
            }
            (clip, peak)
        });
        assert!(peaks.iter().all(|(_, p)| p.0 < 35.0), "speed, part and time: {peaks:?}");
    }
}
