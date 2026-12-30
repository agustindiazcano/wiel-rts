//! Captured motion in the game: the `.clip` files of `assets/motion` (their format is in
//! `tools/motion/skeleton.py`) and what everybody on foot does with their body at each moment.
//!
//! The formulas of `legs.rs` and the clips say the same things (`Frame`): where the hips are, where each
//! sole steps and how the trunk turns. So they mix with the phase of the gait, which grows with the
//! meters walked. The length of the steps of a clip is stretched to the speed; a clip that would be
//! stretched too much gives way to the formulas. Aim, recoil, leaning and hands go on top (`soldier::pose`).
//!
//! Whoever has a `Moves` also remembers: a foot that is down stays in its place of the world even if the
//! body turns or stops, and sudden changes fade out (inertialization) instead of jumping.

use std::cell::Cell;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;

use glam::{Mat4, Quat, Vec2, Vec3};
use wiel_engine::characters::BONES;

use super::dice::shared;
use super::gait;
use super::legs::{self, Gait};
use super::models::soldier::THIGH;
use super::soldier::SoldierPose;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Motion {
    SwatIdle,
    SwatWalk,
    SwatBack,
    SwatLeft,
    SwatRight,
    CrouchIdle,
    CrouchWalk,
    CrouchBack,
    ZombieWalk,
    ManIdle,
    ManWalk,
    ManRun,
    WomanWalk,
    WomanRun,
    HurtWalk,
    HurtRun,
}

impl Motion {
    pub const ALL: [Self; 16] = [
        Self::SwatIdle, Self::SwatWalk, Self::SwatBack, Self::SwatLeft, Self::SwatRight, Self::CrouchIdle, Self::CrouchWalk, Self::CrouchBack, Self::ZombieWalk, Self::ManIdle, Self::ManWalk,
        Self::ManRun, Self::WomanWalk, Self::WomanRun, Self::HurtWalk, Self::HurtRun,
    ];
}

macro_rules! clips {
    ($($name:literal),*) => { [$(($name, include_bytes!(concat!("../../assets/motion/", $name, ".clip")) as &[u8])),*] };
}

/// In the order of `Motion`.
const FILES: [(&str, &[u8]); 16] = clips![
    "swat_idle", "swat_walk", "swat_back", "swat_left", "swat_right", "crouch_idle", "crouch_walk", "crouch_back", "zombie_walk", "man_idle", "man_walk", "man_run", "woman_walk", "woman_run",
    "hurt_walk", "hurt_run"
];

const HEADER: usize = 28;
const FRAME_BYTES: usize = 96;
const HIP_X: f32 = 0.098;

// Places of a `Frame`
const HIPS: usize = 0;
const FEET: usize = 3;
const FOOT: usize = 6;
const TRUNK: usize = 15;
const BODY: usize = 19;
const ARMS: usize = 27;
const SIZE: usize = 51;

/// Everything as numbers, so that mixing is one loop: hips (x, y, z); for the left and the right foot, how
/// far ahead along the way and to the side its heel is, pitch, height, heading and side of the knee (what
/// `target` gives is already seen from the body: z, x, pitch, height and the two headings);
/// and turns: trunk against its average, trunk, pelvis and arms (upper, hinge and forearm, right and left).
#[derive(Copy, Clone)]
struct Frame([f32; SIZE]);

impl Frame {
    fn quat(&self, at: usize) -> Quat {
        let q = &self.0[at..at + 4];
        Quat::from_xyzw(q[0], q[1], q[2], q[3]).normalize()
    }

    fn put(&mut self, at: usize, q: Quat) {
        self.0[at..at + 4].copy_from_slice(&q.to_array());
    }

    fn mix(&mut self, other: &Self, k: f32) {
        for (a, b) in self.0.iter_mut().zip(&other.0) {
            *a += (b - *a) * k;
        }
    }

    /// The length of the steps.
    fn stretch(&mut self, k: f32) {
        self.0[FEET] *= k;
        self.0[FEET + FOOT] *= k;
    }
}

pub struct Clip {
    pub name: &'static str,
    frames: Vec<Frame>,
    pub seconds: f32,
    /// Meters walked in a cycle, and which way.
    pub distance: f32,
    pub heading: f32,
}

fn yaw_of_side(x: Vec3) -> f32 {
    (-x.z).atan2(x.x)
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

impl Clip {
    /// `usual`: turns of the trunk, the pelvis and the arms that say which sign to take.
    fn read(name: &'static str, data: &[u8], usual: Option<&[Quat; 8]>) -> Self {
        let u16_at = |i: usize| u16::from_le_bytes([data[i], data[i + 1]]);
        let f32_at = |i: usize| f32::from_le_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]);
        let count = u16_at(4) as usize;
        assert!(&data[..4] == b"WCL1" && count > 1 && data.len() == HEADER + count * FRAME_BYTES, "{name}: not a clip");
        let (distance, heading) = (f32_at(12), f32_at(16));
        let way = Vec3::new(heading.sin(), 0.0, heading.cos());
        let across = Vec3::new(way.z, 0.0, -way.x);
        // Nobody walks exactly to the front, to a side or to the back: that is not a turn of the feet
        let astray = heading - (heading / FRAC_PI_2).round() * FRAC_PI_2;
        let mut frames = Vec::with_capacity(count);
        for k in 0..count {
            let at = HEADER + k * FRAME_BYTES;
            let hips = Vec3::from_array([0, 2, 4].map(|i| u16_at(at + i) as i16 as f32 / 10000.0));
            let turn: [Quat; 15] = std::array::from_fn(|b| unpack([0, 2, 4].map(|i| u16_at(at + 6 + b * 6 + i))));
            let mut f = Frame([0.0; SIZE]);
            f.0[..3].copy_from_slice(&hips.to_array());
            for (foot, (side, thigh, shin, sole)) in [(1.0, 9, 10, 13), (-1.0, 11, 12, 14)].into_iter().enumerate() {
                let hip = hips + turn[2] * Vec3::new(side * HIP_X, 0.0, 0.0);
                let middle = hip + turn[thigh] * Vec3::new(0.0, -THIGH, 0.0) + turn[shin] * Vec3::new(0.0, -legs::SOLE, 0.0);
                let toe = turn[sole] * Vec3::Z;
                let course = yaw_of_side(turn[sole] * Vec3::X);
                let face = Vec3::new(course.sin(), 0.0, course.cos());
                let pitch = (-toe.y).atan2(toe.dot(face));
                let heel = legs::heel_of(middle, toe, face, pitch);
                let knee = wrap(yaw_of_side(turn[thigh] * Vec3::X) - course);
                f.0[FEET + foot * FOOT..][..FOOT].copy_from_slice(&[heel.dot(way), heel.dot(across), pitch, if heel.y < 0.002 { 0.0 } else { heel.y }, wrap(course - astray), knee]);
            }
            f.put(BODY, turn[0]);
            f.put(BODY + 4, turn[2]);
            for (i, bone) in [3, 4, 5, 6, 7, 8].into_iter().enumerate() {
                f.put(ARMS + 4 * i, turn[bone]);
            }
            frames.push(f);
        }
        // Mixing by numbers needs the same sign everywhere, in this clip and against the others
        let mut mean = Quat::from_xyzw(0.0, 0.0, 0.0, 0.0);
        for f in &mut frames {
            for (i, usual) in usual.into_iter().flatten().enumerate() {
                let q = f.quat(BODY + 4 * i);
                f.put(BODY + 4 * i, if q.dot(*usual) < 0.0 { -q } else { q });
            }
            mean = mean + f.quat(BODY);
        }
        let mean = mean.normalize().inverse();
        for f in &mut frames {
            let q = f.quat(BODY) * mean;
            f.put(TRUNK, if q.w < 0.0 { -q } else { q });
        }
        Self { name, frames, seconds: (count - 1) as f32 / u16_at(6) as f32, distance, heading }
    }

    /// At a phase of the gait: the left foot is halfway through its contact at PI.
    fn at(&self, phase: f32) -> Frame {
        let last = self.frames.len() - 1;
        let x = phase.rem_euclid(TAU) / TAU * last as f32;
        let i = (x as usize).min(last - 1);
        let (a, b, k) = (&self.frames[i], &self.frames[i + 1], x - i as f32);
        let mut f = *a;
        f.mix(b, k);
        for at in [FEET + 3, FEET + FOOT + 3] {
            // Between two frames, a foot is up as soon as it starts to move
            if a.0[at] == 0.0 {
                f.0[at] = b.0[at] * k.sqrt();
            } else if b.0[at] == 0.0 {
                f.0[at] = a.0[at] * (1.0 - k).sqrt();
            }
        }
        f
    }

    /// Stretched to walk `meters` per radian.
    fn walking(&self, phase: f32, meters: f32) -> Frame {
        let mut f = self.at(phase);
        if self.distance > 0.0 {
            f.stretch(meters * TAU / self.distance);
        }
        f
    }

    /// From 0 to 1, how well it stands being stretched to `meters` per radian.
    fn fits(&self, meters: f32) -> f32 {
        1.0 - smooth(((meters * TAU / self.distance).ln().abs() - 0.10) / 0.14)
    }
}

/// 48 bits: which component is missing (2 bits) and the other three, of 15 bits.
fn unpack(w: [u16; 3]) -> Quat {
    let word = w[0] as u64 | (w[1] as u64) << 16 | (w[2] as u64) << 32;
    let top = (word >> 45) as usize & 3;
    let mut q = [0.0f32; 4];
    let mut left = 1.0;
    for (k, shift) in [30, 15, 0].into_iter().enumerate() {
        let v = ((word >> shift & 32767) as f32 / 32767.0 * 2.0 - 1.0) * std::f32::consts::FRAC_1_SQRT_2;
        q[(top + k + 1) % 4] = v;
        left -= v * v;
    }
    q[top] = left.max(0.0).sqrt();
    Quat::from_array(q).normalize()
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn all() -> &'static [Clip] {
    static CLIPS: OnceLock<Vec<Clip>> = OnceLock::new();
    CLIPS.get_or_init(|| {
        let (name, data) = FILES[Motion::ManIdle as usize];
        let first = Clip::read(name, data, None).frames[0];
        let usual = std::array::from_fn(|i| first.quat(BODY + 4 * i));
        FILES.iter().map(|(name, data)| Clip::read(name, data, Some(&usual))).collect()
    })
}

pub fn get(m: Motion) -> &'static Clip {
    &all()[m as usize]
}

/// Reads the clips, so that the first frame does not wait for it.
pub fn load() {
    all();
}

shared!(on: AtomicBool = AtomicBool::new(true));
shared!(
    /// Seconds of game, as bits: what `Moves` measures its time with.
    clock: AtomicU32 = AtomicU32::new(0)
);

/// Clips, or only the formulas (console: `clips on|off`).
pub fn enable(yes: bool) {
    on(|v| v.store(yes, Ordering::Relaxed));
}

pub fn enabled() -> bool {
    on(|v| v.load(Ordering::Relaxed)) && !legs::sliding()
}

/// Once per frame.
pub fn tick(dt: f32) {
    let then = (now() + dt).to_bits();
    clock(|v| v.store(then, Ordering::Relaxed));
}

pub(super) fn now() -> f32 {
    f32::from_bits(clock(|v| v.load(Ordering::Relaxed)))
}

/// One foot, seen from the ground under the body and with the body looking at +Z.
#[derive(Copy, Clone)]
pub struct Foot {
    /// Where its heel would be if it were flat; `y` is the height of its lowest end.
    pub heel: Vec3,
    pub pitch: f32,
    pub face: f32,
    /// Where the knee bends to.
    pub knee: f32,
}

/// What the body does before aiming, leaning and the like.
#[derive(Copy, Clone)]
pub struct Stance {
    pub hips: Vec3,
    /// Upper bound on the solved pelvis height during recovery, not a new pose.
    pub hip_limit: f32,
    /// Reserve a little knee flexion for the airborne foot, in metres of reach.
    pub swing_margin: f32,
    pub feet: [Foot; 2],
    /// Turn of the trunk with each step.
    pub trunk: Quat,
    /// Turns of the whole body for free hands (trunk, pelvis and arms) and how much they count.
    pub body: Quat,
    pub pelvis: Quat,
    pub arms: [Quat; 6],
    pub free: f32,
    /// Which way the hips look.
    pub turn: f32,
    /// How much of the legs is this; the rest are the poses that do not walk.
    pub legs: f32,
}

/// Which way somebody walks: the turn from the front, up to a little over a right angle, and whether backward.
fn course(move_angle: f32) -> (f32, bool) {
    let travel = wrap(move_angle);
    if travel.abs() > FRAC_PI_2 + 0.1 { (travel - PI.copysign(travel), true) } else { (travel, false) }
}

struct Target {
    frame: Frame,
    turn: f32,
    /// How much of it comes from clips, and how much the feet are planted.
    clip: f32,
    planted: f32,
}

/// What somebody with this pose does at this moment. `rest` are the seconds of the pose of who stands still.
fn target(p: &SoldierPose, stride: f32, only: Option<Motion>, rest: f32) -> Target {
    target_with(p, stride, only, rest, enabled())
}

fn target_with(p: &SoldierPose, stride: f32, only: Option<Motion>, rest: f32, clips: bool) -> Target {
    let (travel, back) = course(p.move_angle);
    let phase = if back { -p.phase } else { p.phase };
    let speed = gait::speed_of(stride);
    let meters = 1.0 / gait::cadence(speed);
    // A clip on its own keeps its steps
    let meters = only.map_or(meters, |m| get(m).distance / TAU);
    let g = Gait::at(speed);
    let mut f = Frame([0.0; SIZE]);
    f.0[HIPS + 1] = g.hips(phase) - legs::LOW_WALK * p.crouch;
    // A foot that goes sideways does not roll from heel to toe
    let mut turn = super::soldier::hip_yaw(p, travel, stride);
    if only.is_some_and(|m| get(m).distance == 0.0) {
        turn = 0.0;
    }
    let mut across = turn;
    let hips = turn;
    let roll = (travel - hips).cos().max(0.0);
    for (foot, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let s = g.step(phase + foot as f32 * PI, meters, p.crouch);
        f.0[FEET + foot * FOOT..][..FOOT].copy_from_slice(&[s.ahead, side * 0.080, s.pitch * roll, s.lift, side * 0.10, 0.0]);
    }
    f.put(TRUNK, Quat::from_rotation_z(-phase.cos() * 0.048 * stride) * Quat::from_rotation_y(phase.sin() * 0.093 * stride));
    let planted = legs::planted(stride);
    let mut clip = 0.0;
    if clips && planted > 0.0 || only.is_some() {
        let free = p.unarmed.is_some();
        let women = matches!(p.outfit, super::soldier::Outfit::MarineF | super::soldier::Outfit::OfficerF) || p.outfit.is_recruit() && p.outfit.gender() == super::soldier::Gender::Female;
        let (walk, run) = match only {
            Some(m) => (get(m), None),
            None if back => (get(Motion::SwatBack), None),
            None if !free => (get(Motion::SwatWalk), Some(get(Motion::ManRun))),
            // The run of the women only reaches 2.7 m/s
            None if women => (get(Motion::WomanWalk), Some(get(Motion::ManRun))),
            None => (get(Motion::ManWalk), Some(get(Motion::ManRun))),
        };
        let faster = if run.is_some() { smooth((speed - 1.9) / 1.0) } else { 0.0 };
        let mut c = walk.walking(p.phase, meters);
        let mut fit = walk.fits(meters);
        if let (Some(run), true) = (run, faster > 0.0) {
            c.mix(&run.walking(p.phase, meters), faster);
            fit += (run.fits(meters) - fit) * faster;
        }
        if back {
            // Its way is the opposite of the one on which the formulas measure
            for foot in 0..2 {
                c.0[FEET + foot * FOOT] *= -1.0;
                c.0[FEET + foot * FOOT + 1] *= -1.0;
            }
        }
        // Low, sideways and lying down there is no clip that is fast enough
        clip = if only.is_some() { 1.0 } else { fit * (1.0 - smooth(p.crouch * 2.0)) * (1.0 - p.prone) * smooth((1.35 - travel.abs()) / 0.5) };
        f.0[BODY..].copy_from_slice(&c.0[BODY..]);
        f.mix(&c, clip);
        if only.is_some_and(|m| matches!(m, Motion::SwatLeft | Motion::SwatRight)) {
            // The body looks ahead and the feet cross
            (turn, across) = (0.0, travel);
        }
    }
    // From the way to the body
    for foot in 0..2 {
        let at = FEET + foot * FOOT;
        let place = turned(Vec2::Y, travel) * f.0[at] + turned(Vec2::X, across) * f.0[at + 1];
        (f.0[at], f.0[at + 1]) = (place.y, place.x);
        f.0[at + 4] += turn;
        f.0[at + 5] += f.0[at + 4];
    }
    let sway = turned(Vec2::new(f.0[HIPS], f.0[HIPS + 2]), travel);
    (f.0[HIPS], f.0[HIPS + 2]) = (sway.x, sway.y);
    if clips && planted < 1.0 && only.is_none() {
        let m = get(if p.unarmed.is_some() { Motion::ManIdle } else { Motion::SwatIdle });
        let mut still = m.at(rest / m.seconds * TAU);
        for foot in 0..2 {
            let at = FEET + foot * FOOT;
            still.0[at + 5] += still.0[at + 4];
        }
        if clip == 0.0 {
            f.0[BODY..].copy_from_slice(&still.0[BODY..]);
        }
        f.mix(&still, 1.0 - planted);
        clip += (1.0 - clip) * (1.0 - planted);
    }
    Target { frame: f, turn, clip, planted }
}

/// A vector on the ground (x, z) turned toward the left.
fn turned(v: Vec2, a: f32) -> Vec2 {
    let (sin, cos) = a.sin_cos();
    Vec2::new(v.x * cos + v.y * sin, v.y * cos - v.x * sin)
}

fn show(p: &SoldierPose, t: &Target, f: &Frame, clips: bool) -> Stance {
    let feet = [0, 1].map(|foot| {
        let v = &f.0[FEET + foot * FOOT..][..FOOT];
        // It is on the ground or over it, but it never skims it
        let up = if v[3] < 0.0003 { 0.0 } else { v[3].max(0.012) };
        Foot { heel: Vec3::new(v[1], up, v[0]), pitch: v[2], face: v[4], knee: v[5] }
    });
    let stand = if clips { 1.0 - p.crouch } else { 0.0 };
    let free = if p.unarmed.is_some() { t.clip } else { 0.0 };
    let turn_of = |i: usize| if free > 0.0 { f.quat(BODY + 4 * i) } else { Quat::IDENTITY };
    Stance {
        hips: Vec3::from_slice(&f.0[..3]),
        hip_limit: f32::INFINITY,
        swing_margin: 0.0,
        feet,
        trunk: f.quat(TRUNK),
        body: turn_of(0),
        pelvis: turn_of(1),
        arms: std::array::from_fn(|i| turn_of(i + 2)),
        free,
        turn: t.turn,
        legs: t.planted + (1.0 - t.planted) * stand,
    }
}

/// For whoever is not remembered: it depends only on the pose.
pub fn stance(p: &SoldierPose) -> Stance {
    let t = target(p, p.stride, None, now() + p.ground.x + p.ground.z);
    show(p, &t, &t.frame, enabled())
}

/// Only the formulas, even with the clips on (ANIMATION LAB).
pub fn formula(p: &SoldierPose) -> Stance {
    let t = target_with(p, p.stride, None, 0.0, false);
    show(p, &t, &t.frame, false)
}

/// The same with one clip as it was captured, whatever the speed (ANIMATION LAB).
pub fn playing(p: &SoldierPose, m: Motion) -> Stance {
    let t = target_with(p, p.stride, Some(m), 0.0, true);
    let mut s = show(p, &t, &t.frame, true);
    s.legs = 1.0;
    s
}

/// How far a foot that is down may be from where the body wants it before it takes a step.
const FAR: f32 = 0.17;
const TWIST: f32 = 0.65;
const STEP_TIME: f32 = 0.28;

#[derive(Copy, Clone)]
struct Hold {
    /// Place and heading in the world while it is down.
    held: bool,
    at: Vec2,
    face: f32,
    /// What is left of the difference with where the body wants it.
    off: Vec2,
    twist: f32,
    /// Seconds left of a small step to catch up.
    step: f32,
    /// Previous desired heel in world axes, relative to the root.
    was: Vec2,
    wanted_face: f32,
}

#[derive(Copy, Clone)]
struct Memory {
    time: f32,
    ground: Vec2,
    scale: f32,
    on_foot: bool,
    pelvis: f32,
    hip_height: f32,
    fast_velocity: Vec2,
    slow_velocity: Vec2,
    stride: f32,
    rest: f32,
    key: u8,
    shown: Frame,
    speed: [f32; SIZE],
    off: [f32; SIZE],
    drift: [f32; SIZE],
    feet: [Hold; 2],
}

#[derive(Copy, Clone)]
struct PrevPose {
    time: f32,
    bones: [Mat4; BONES],
    weapon: Mat4,
}

/// Memory of how somebody moves. It lives with them and takes no heap; it is changed while drawing.
#[derive(Clone)]
pub struct Moves(Cell<Memory>, Cell<Option<PrevPose>>);

impl Default for Moves {
    fn default() -> Self {
        let foot = Hold { held: false, at: Vec2::ZERO, face: 0.0, off: Vec2::ZERO, twist: 0.0, step: 0.0, was: Vec2::ZERO, wanted_face: 0.0 };
        Self(
            Cell::new(Memory { time: -1.0, ground: Vec2::ZERO, scale: 1.0, on_foot: false, pelvis: 0.0, hip_height: 0.0, fast_velocity: Vec2::ZERO, slow_velocity: Vec2::ZERO, stride: 0.0, rest: 0.0, key: 0, shown: Frame([0.0; SIZE]), speed: [0.0; SIZE], off: [0.0; SIZE], drift: [0.0; SIZE], feet: [foot; 2] }),
            Cell::new(None),
        )
    }
}

/// Seconds that a difference takes to go down to about a third.
const FADE: f32 = 0.075;

impl Moves {
    /// Stores the current frame's skeletal palette & weapon transform and returns the previous frame's
    /// pair when consecutive (within 0.25 s and without a teleport), for per-object TAA velocity vectors.
    pub fn swap_prev(&self, bones: [Mat4; BONES], weapon: Mat4) -> Option<([Mat4; BONES], Mat4)> {
        let time = now();
        let prev = self.1.replace(Some(PrevPose { time, bones, weapon }))?;
        let dt = time - prev.time;
        if !(0.0..0.25).contains(&dt) {
            return None;
        }
        let curr_hip = bones[2].w_axis.truncate();
        let prev_hip = prev.bones[2].w_axis.truncate();
        (curr_hip.distance_squared(prev_hip) < 9.0).then_some((prev.bones, prev.weapon))
    }

    /// Discontinuous pose/visibility changes start a new history.
    pub fn reset(&self) {
        let m = self.0.get();
        if m.time >= 0.0 {
            self.0.set(Moves::default().0.get());
            self.1.set(None);
        }
    }

    pub fn stance(&self, p: &SoldierPose) -> Stance {
        self.stance_scaled(p, 1.0)
    }

    /// Clothes can scale the whole skeleton about the root. Lock feet in that skeleton's units.
    pub fn stance_scaled(&self, p: &SoldierPose, scale: f32) -> Stance {
        self.stance_scaled_at(p, now(), scale)
    }

    #[cfg(test)]
    fn stance_at(&self, p: &SoldierPose, time: f32) -> Stance {
        self.stance_scaled_at(p, time, 1.0)
    }

    /// At a second of the game.
    fn stance_scaled_at(&self, p: &SoldierPose, time: f32, scale: f32) -> Stance {
        let mut m = self.0.get();
        let dt = time - m.time;
        let ground = Vec2::new(p.ground.x, p.ground.z) / scale;
        let ordinary = !p.seated && p.death == 0.0 && p.prone == 0.0 && p.haul.is_none();
        let fresh = m.time < 0.0 || !(0.0..0.25).contains(&dt) || ground.distance(m.ground) > 1.0
            || scale != m.scale || ordinary != m.on_foot;
        if fresh {
            m = Moves::default().0.get();
            (m.stride, m.rest) = (p.stride, (p.ground.x * 7.3 + p.ground.z * 3.1).rem_euclid(3.0));
        } else if dt > 0.0 {
            m.stride += (p.stride - m.stride).clamp(-dt / 0.22, dt / 0.16);
            m.rest += dt;
            let v = ((ground - m.ground) / dt).clamp_length_max(10.0);
            m.fast_velocity = m.fast_velocity.lerp(v, 1.0 - (-dt / 0.065).exp());
            m.slow_velocity = m.slow_velocity.lerp(v, 1.0 - (-dt / 0.19).exp());
        }
        let t = target(p, m.stride, None, m.rest);
        let key = course(p.move_angle).1 as u8 | (p.unarmed.is_some() as u8) << 1 | (enabled() as u8) << 2;
        let mut f = t.frame;
        if !fresh && dt > 0.0 {
            // Inertialization: at a sudden change, what was shown goes on and its difference fades out
            if key != m.key {
                for i in 0..SIZE {
                    m.off[i] = m.shown.0[i] - f.0[i];
                    m.drift[i] = m.speed[i].clamp(-3.0, 3.0);
                }
            }
            let y = 1.0 / FADE;
            let e = (-y * dt).exp();
            for i in 0..SIZE {
                let push = (m.drift[i] + y * m.off[i]) * dt;
                m.off[i] = e * (m.off[i] + push);
                m.drift[i] = e * (m.drift[i] - y * push);
                m.speed[i] = (f.0[i] + m.off[i] - m.shown.0[i]) / dt;
            }
        }
        if !fresh {
            for i in 0..SIZE {
                f.0[i] += m.off[i];
            }
        }
        if fresh || dt > 0.0 {
            (m.key, m.shown) = (key, f);
        }
        let mut s = show(p, &t, &f, enabled());
        let on_foot = ordinary && s.legs > 0.99;
        let wanted_pelvis = p.yaw + s.turn;
        if fresh || !on_foot {
            m.pelvis = wanted_pelvis;
        } else if dt > 0.0 {
            // The pelvis follows the heading, while the weapon and head still track it immediately.
            let delta = wrap(wanted_pelvis - m.pelvis);
            m.pelvis = wanted_pelvis - (delta * (-dt / 0.095).exp()).clamp(-1.30, 1.30);
        }
        if on_foot {
            s.turn = wrap(m.pelvis - p.yaw);
            // A small, transient lean of the centre of mass into acceleration and braking.
            // IK solves the legs around this displacement; it does not move the root or the gun.
            let balance = turned((m.fast_velocity - m.slow_velocity) * 0.016, -p.yaw)
                .clamp_length_max(0.032) * (1.0 - 0.65 * p.crouch) * (1.0 - 0.8 * p.tilt.abs());
            s.hips += Vec3::new(balance.x, 0.0, balance.y);
        }
        self.hold(&mut m, &mut s, p, ground, dt, fresh || !on_foot);
        if on_foot {
            // Estimate the same reach ceiling as pose_on, in unscaled skeleton coordinates.
            // A bent leg absorbs a turn better than a nearly straight one. Only lower the pelvis
            // when a correction step is active, then let it rise continuously as the foot catches up.
            let change = m.fast_velocity - m.slow_velocity;
            let recovering = m.feet.iter().any(|h| h.step > 0.0 || h.off.length_squared() > 0.07 * 0.07);
            let recovery = if recovering { 1.0 } else { smooth((change.length() - 0.4) / 1.5) };
            let margin = 0.001 + 0.021 * recovery;
            // A near-straight knee is an ill-conditioned two-bone solve. Leave a small
            // reserve in the airborne leg; at contact the original full reach is restored.
            // A sprint already has a deliberately extended flight pose; do not shorten it.
            let sprint = smooth((gait::speed_of(m.stride) - gait::RUN - 0.30) / 0.80);
            s.swing_margin = (0.018 + 0.008 * recovery) * (1.0 - sprint);
            let sway = Vec3::new(s.hips.x, 0.0, s.hips.z);
            let mut ceiling = s.hips.y;
            for (k, foot) in s.feet.iter().enumerate() {
                let base = super::soldier::hip_attachment(s.turn, if k == 0 { 1.0 } else { -1.0 });
                let (middle, _) = legs::sole(foot.heel, Vec3::new(foot.face.sin(), 0.0, foot.face.cos()), foot.pitch);
                let aside = middle - sway - base;
                let reach = ((legs::REACH - margin).powi(2) - aside.x * aside.x - aside.z * aside.z).max(0.0).sqrt();
                ceiling = ceiling.min(middle.y + reach + 4.0 * (1.0 - recovery) * foot.heel.y);
            }
            let height = ceiling.max(s.hips.y - 0.12);
            let rise = if change.dot(m.fast_velocity) < 0.0 || recovering { 0.70 } else { 1.10 };
            m.hip_height = if fresh { height } else { height.min(m.hip_height + rise * dt) };
            s.hip_limit = m.hip_height;
        } else {
            m.hip_height = s.hips.y;
        }
        (m.time, m.ground, m.scale, m.on_foot) = (time, ground, scale, ordinary);
        if fresh || dt > 0.0 {
            self.0.set(m);
        }
        s
    }

    /// Feet that are down stay in their place of the world.
    fn hold(&self, m: &mut Memory, s: &mut Stance, p: &SoldierPose, ground: Vec2, dt: f32, fresh: bool) {
        let (sin, cos) = p.yaw.sin_cos();
        let out = |v: Vec2| turned(v, p.yaw);
        let back = |v: Vec2| Vec2::new(v.x * cos - v.y * sin, v.y * cos + v.x * sin);
        // Lying down, dead or in the middle of something else, the feet are not on the ground
        let on_foot = s.legs > 0.99 && !p.seated && p.death == 0.0 && p.prone == 0.0 && p.haul.is_none();
        let busy = [m.feet[0].step > 0.0, m.feet[1].step > 0.0];
        for k in 0..2 {
            let (foot, h) = (&mut s.feet[k], &mut m.feet[k]);
            let local = Vec2::new(foot.heel.x, foot.heel.z);
            let relative = out(local);
            let want = ground + relative;
            let face = p.yaw + foot.face;
            if fresh || !on_foot {
                *h = Hold { held: foot.heel.y < 0.004, at: want, face, off: Vec2::ZERO, twist: 0.0, step: 0.0, was: relative, wanted_face: face };
                continue;
            }
            // A jump of what the body wants (a new direction) is not a jump of the foot
            if dt > 0.0 {
                if relative.distance(h.was) > (3.0 + 5.0 * m.stride) * dt {
                    h.off += h.was - relative;
                }
                let turn = wrap(face - h.wanted_face);
                if turn.abs() > 9.0 * dt {
                    h.twist = wrap(h.twist - turn);
                }
                (h.was, h.wanted_face) = (relative, face);
            }
            let down = foot.heel.y < 0.004;
            if h.step > 0.0 {
                // A small step to catch up
                let left = (h.step - dt).max(0.0);
                // It goes up, moves and comes down: near the ground it does not advance
                let part = |t: f32| smooth((t / STEP_TIME - 0.15) / 0.70);
                let k = part(left) / part(h.step).max(1e-3);
                (h.off, h.twist, h.step) = (h.off * k, h.twist * k, left);
                foot.heel.y = foot.heel.y.max(0.055 * (PI * left / STEP_TIME).sin());
                // It holds the ground from the moment it lands
                h.held = left == 0.0 && down;
                (h.at, h.face) = (want + h.off, face + h.twist);
            } else if down {
                if !h.held {
                    (h.held, h.at, h.face) = (true, want + h.off, face + h.twist);
                }
                (h.off, h.twist) = (h.at - want, wrap(h.face - face));
                let far = (h.off.length() / FAR).max(h.twist.abs() / TWIST);
                if far > 1.0 && (!busy[1 - k] || far > 2.0) {
                    (h.held, h.step) = (false, STEP_TIME);
                }
            } else {
                h.held = false;
                let e = (-dt / 0.13).exp();
                (h.off, h.twist) = (h.off * e, h.twist * e);
            }
            let at = back(want + h.off - ground);
            (foot.heel.x, foot.heel.z) = (at.x, at.y);
            foot.face += h.twist;
            foot.knee += 0.5 * h.twist;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::soldier::{pose, pose_on, Outfit, Skeleton};
    use crate::game::weapons::WeaponKind;
    use wiel_engine::characters::Frame as Joints;

    const JOINTS: Joints = Joints { shoulder: Vec3::new(0.200, 0.435, -0.005), neck: Vec3::new(0.0, 0.565, 0.010) };

    fn walker(speed: f32, walked: f32, way: f32) -> SoldierPose {
        SoldierPose {
            ground: Vec3::new(way.sin(), 0.0, way.cos()) * walked, yaw: 0.0, stride: gait::stride(speed), phase: walked * gait::cadence(speed), move_angle: way, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0,
            weapon: WeaponKind::AssaultRifle, unarmed: None, seated: false, crouch: 0.0, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None, haul: None, outfit: Outfit::Officer, tint: [1.0; 4],
        }
    }

    fn soles(s: &Skeleton) -> [[Vec3; 2]; 2] {
        [s.legs[1], s.legs[3]].map(|m| [legs::HEEL, legs::TOE].map(|z| m.transform_point3(Vec3::new(0.0, -legs::SOLE, z))))
    }

    /// The most that an end of a sole moves while it is down, between two moments.
    fn slip(a: &Skeleton, b: &Skeleton) -> f32 {
        let (a, b) = (soles(a), soles(b));
        (0..2).map(|k| (0..2).filter(|&e| a[k][e].y < 0.002 && b[k][e].y < 0.002).map(|e| a[k][e].distance(b[k][e])).fold(f32::MAX, f32::min)).filter(|d| *d < f32::MAX).fold(0.0, f32::max)
    }

    #[test]
    fn every_clip_is_read_and_closes() {
        for m in Motion::ALL {
            let c = get(m);
            assert_eq!(c.name, FILES[m as usize].0);
            let (a, b) = (c.at(0.0), c.at(TAU - 1e-4));
            for i in 0..SIZE {
                assert!((a.0[i] - b.0[i]).abs() < 0.02 || i % FOOT == 3 && c.distance > 0.0, "{}: number {i} goes from {} to {}", c.name, a.0[i], b.0[i]);
                assert!(a.0[i].is_finite());
            }
            assert!((0.6..1.0).contains(&a.0[HIPS + 1]), "{}: hips at {}", c.name, a.0[HIPS + 1]);
        }
    }

    #[test]
    fn the_feet_of_the_clips_do_not_slide_at_the_speeds_of_the_game() {
        for (speed, way) in [(1.15, 0.0), (gait::WALK, 0.0), (gait::WALK, 0.6), (gait::RUN, 0.0), (gait::RUN, -0.5)] {
            let at = |i: i32| pose(&walker(speed, i as f32 * 0.005, way), &JOINTS);
            for i in 0..600 {
                let d = slip(&at(i), &at(i + 1));
                assert!(d < 0.0015, "{speed} m/s to {way}, step {i}: {d} m");
            }
        }
    }

    /// Cost of a pose by turns: `cargo test --profile iter pose_cost -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn pose_cost() {
        let moves: Vec<Moves> = (0..200).map(|_| Moves::default()).collect();
        let mut best = [f64::MAX; 3];
        for turn in 0..200 {
            let time = turn as f32 / 60.0;
            for (k, best) in best.iter_mut().enumerate() {
                let start = std::time::Instant::now();
                for (i, m) in moves.iter().enumerate() {
                    let p = walker(gait::WALK, i as f32 * 0.03 + time * gait::WALK, 0.0);
                    let st = match k {
                        0 => formula(&p),
                        1 => stance(&p),
                        _ => m.stance_at(&p, time),
                    };
                    std::hint::black_box(pose_on(&p, &JOINTS, &st));
                }
                *best = best.min(start.elapsed().as_secs_f64() * 1e6 / moves.len() as f64);
            }
        }
        println!("microseconds per person: formulas {:.2}, clips {:.2}, clips with memory {:.2}", best[0], best[1], best[2]);
    }

    /// A civilian is scaled about its root after posing. Compare actual world soles against
    /// the unscaled reference for the same normalized stride and direction.
    #[test]
    fn scaled_people_keep_the_same_contacts() {
        for scale in [0.82, 1.0, 1.18] {
            let reference = Moves::default();
            let scaled = Moves::default();
            for i in 0..180 {
                let time = i as f32 / 60.0;
                let p = SoldierPose { unarmed: Some(0.0), ..walker(gait::WALK, time * gait::WALK, 0.4) };
                let q = SoldierPose { ground: p.ground * scale, ..p };
                let a = pose_on(&p, &JOINTS, &reference.stance_at(&p, time));
                let b = pose_on(&q, &JOINTS, &scaled.stance_scaled_at(&q, time, scale));
                for (a, b) in soles(&a).into_iter().flatten().zip(soles(&b).into_iter().flatten()) {
                    assert!(a.distance(q.ground / scale + (b - q.ground)) < 0.001);
                }
            }
        }
    }

    /// The old crowd path was stateless. A sudden stop must no longer pull a planted shoe
    /// along with the root as the idle clip takes over.
    #[test]
    fn civilian_stopping_keeps_contacts_better_than_the_stateless_pose() {
        let memory = Moves::default();
        let mut prev: Option<(Skeleton, Skeleton)> = None;
        let mut phase = 0.0;
        let mut walked = 0.0;
        let mut worst = [0.0f32; 2];
        let dt = 1.0 / 60.0;
        for i in 0..180 {
            let speed = if i < 90 { gait::WALK } else { (gait::WALK - (i - 90) as f32 * 0.30).max(0.0) };
            walked += speed * dt;
            phase += gait::pace(speed) * dt;
            let p = SoldierPose { phase, unarmed: Some(0.0), ..walker(speed, walked, 0.0) };
            let a = pose(&p, &JOINTS);
            let b = pose_on(&p, &JOINTS, &memory.stance_at(&p, i as f32 * dt));
            if let Some((last_a, last_b)) = &prev {
                worst[0] = worst[0].max(slip(last_a, &a));
                worst[1] = worst[1].max(slip(last_b, &b));
            }
            prev = Some((a, b));
        }
        println!("civilian stop, maximum contact slip: stateless {:.2} mm, remembered {:.2} mm", worst[0] * 1000.0, worst[1] * 1000.0);
        assert!(worst[1] < worst[0] && worst[1] < 0.012, "{worst:?}");
    }

    #[test]
    fn repeated_draw_and_special_pose_do_not_reuse_stale_steps() {
        let m = Moves::default();
        for i in 0..80 {
            let time = i as f32 / 60.0;
            let mut p = walker(gait::WALK, time * gait::WALK, 0.0);
            if i >= 50 { p.yaw = FRAC_PI_2; }
            let a = pose_on(&p, &JOINTS, &m.stance_at(&p, time));
            let b = pose_on(&p, &JOINTS, &m.stance_at(&p, time));
            for (a, b) in soles(&a).into_iter().flatten().zip(soles(&b).into_iter().flatten()) {
                assert!(a.distance(b) < 0.0001, "duplicate at frame {i}");
            }
            let direct = pose(&p, &JOINTS);
            // The body can redistribute weight, but the gun's heading stays immediate.
            assert!(a.weapon.z_axis.distance(direct.weapon.z_axis) < 1e-5);
        }
        let mut p = walker(0.0, 2.0, 0.0);
        p.seated = true;
        let a = pose_on(&p, &JOINTS, &m.stance_at(&p, 80.0 / 60.0));
        let b = pose(&p, &JOINTS);
        for (a, b) in soles(&a).into_iter().flatten().zip(soles(&b).into_iter().flatten()) {
            assert!(a.distance(b) < 0.0001);
        }
        p.seated = false;
        p.ground += Vec3::X * 50.0;
        let a = pose_on(&p, &JOINTS, &m.stance_at(&p, 81.0 / 60.0));
        let b = pose_on(&p, &JOINTS, &Moves::default().stance_at(&p, 81.0 / 60.0));
        for (a, b) in soles(&a).into_iter().flatten().zip(soles(&b).into_iter().flatten()) {
            assert!(a.distance(b) < 0.0001);
        }
    }

    /// Walking, turning at once to a side and stopping: whoever remembers keeps the feet where they stepped.
    #[test]
    fn whoever_remembers_turns_without_sliding() {
        let moves = Moves::default();
        let (mut at, mut phase, mut speed, mut worst) = (Vec3::ZERO, 0.0, 0.0f32, 0.0f32);
        let dt = 1.0 / 60.0;
        let mut last: Option<Skeleton> = None;
        let mut peak = 0.0f32;
        let mut corner = 0.0f32;
        for i in 0..360 {
            let (yaw, wanted) = if i < 90 { (0.0, gait::WALK) } else if i < 200 { (FRAC_PI_2, gait::WALK) } else { (FRAC_PI_2 + (i - 200) as f32 * 0.012, 0.0) };
            speed += (wanted - speed).clamp(-0.15, 0.15);
            at += Vec3::new(f32::sin(yaw), 0.0, f32::cos(yaw)) * speed * dt;
            phase += gait::pace(speed) * dt;
            let p = SoldierPose { ground: at, yaw, phase, ..walker(speed, 0.0, 0.0) };
            let s = pose_on(&p, &JOINTS, &moves.stance_at(&p, i as f32 * dt));
            if let Some(last) = &last {
                let d = slip(last, &s);
                for k in [0, 2] {
                    let angle = |p: &Skeleton| p.legs[k].y_axis.truncate().angle_between(p.legs[k + 1].y_axis.truncate());
                    let rate = (angle(last) - angle(&s)).abs().to_degrees() / dt;
                    peak = peak.max(rate);
                    if (85..105).contains(&i) { corner = corner.max(rate); }
                }
                if d > 0.002 {
                    println!("frame {i}: {:.1} mm, hips {:.3}, {:.3?} to {:.3?}, held {:?}", d * 1000.0, s.legs[0].w_axis.y, soles(last), soles(&s), moves.0.get().feet.map(|h| (h.held, h.step, h.off, h.twist)));
                }
                worst = worst.max(d);
            }
            last = Some(s);
        }
        println!("turn audit: peak knee {peak:.1} deg/s, corner {corner:.1} deg/s, worst slip {:.2} mm", worst * 1000.0);
        assert!(worst < 0.012, "a planted foot moved {worst} m in a frame");
        assert!(peak < 1100.0 && corner < 1100.0, "knee speed {peak:.1}, corner {corner:.1} degrees/s");
    }
}
