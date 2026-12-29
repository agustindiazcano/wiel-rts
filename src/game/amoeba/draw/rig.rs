//! Creatures made of rigid pieces: a body and what moves on it. Every leg, arm and tentacle is placed by a
//! formula from how far the creature has walked, so nothing is kept from one frame to the next but `Step`.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ids::MeshId;

const fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Leg of the right side; its mirror is the other one. Lengths in meters, from the feet of the creature.
#[derive(Copy, Clone)]
pub struct Leg {
    hip: Vec3,
    foot: Vec3,
    /// Where the knee points.
    pole: Vec3,
    /// How much longer than the way from hip to foot the leg is: how bent it stands.
    spare: f32,
    thick: f32,
    /// Length of the foot.
    toes: f32,
    /// Share of the cycle that it goes ahead of the first one.
    beat: f32,
}

#[derive(Copy, Clone, PartialEq)]
pub enum Tool {
    Blade,
    Claw,
    Fist,
}

/// Arm of the right side, with its hand at rest and where it gets in a blow.
#[derive(Copy, Clone)]
pub struct Arm {
    shoulder: Vec3,
    hand: Vec3,
    reach: Vec3,
    pole: Vec3,
    spare: f32,
    thick: f32,
    tool: Tool,
    /// Size of the tool.
    size: f32,
    /// It walks on the hand too.
    walks: bool,
}

/// Tentacle of the right side, or the one in the middle if `root.x` is 0.
#[derive(Copy, Clone)]
pub struct Feeler {
    root: Vec3,
    dir: Vec3,
    links: u8,
    long: f32,
    thick: f32,
    /// Bend of each link upward, and how much it waves.
    curl: f32,
    sway: f32,
    /// It goes ahead in a blow.
    grabs: bool,
}

pub struct Build {
    pub body: MeshId,
    /// Tint of the pieces that all creatures share.
    pub flesh: [f32; 4],
    pub legs: &'static [Leg],
    pub arms: &'static [Arm],
    pub feelers: &'static [Feeler],
    /// Hinge and size of the lower jaw.
    pub jaw: Option<(Vec3, f32)>,
    /// Half of a step, how high the foot goes, and how much the body bounces.
    pub step: f32,
    pub lift: f32,
    pub bounce: f32,
    /// Height of the middle, around which it turns when it swims or lies dead.
    pub middle: f32,
    pub radius: f32,
}

pub const LARVA: Build = Build {
    body: MeshId::AmoebaBody,
    flesh: [0.42, 1.35, 1.40, 1.0],
    legs: &[],
    arms: &[],
    feelers: &[
        Feeler { root: v(0.0, 0.02, -0.48), dir: v(0.0, 0.0, -1.0), links: 6, long: 0.92, thick: 0.058, curl: 0.0, sway: 0.34, grabs: false },
        Feeler { root: v(-0.10, -0.02, -0.40), dir: v(-0.35, -0.10, -1.0), links: 5, long: 0.70, thick: 0.030, curl: 0.06, sway: 0.30, grabs: false },
        Feeler { root: v(-0.07, 0.07, -0.42), dir: v(-0.22, 0.28, -1.0), links: 5, long: 0.62, thick: 0.026, curl: -0.05, sway: 0.34, grabs: false },
        Feeler { root: v(-0.17, -0.07, 0.42), dir: v(-0.45, -0.35, 0.8), links: 4, long: 0.38, thick: 0.022, curl: -0.18, sway: 0.24, grabs: true },
    ],
    jaw: None,
    step: 0.2,
    lift: 0.0,
    bounce: 0.0,
    middle: 0.0,
    radius: 1.7,
};

pub const STALKER: Build = Build {
    body: MeshId::AmoebaStalker,
    flesh: [0.42, 0.64, 0.24, 1.0],
    legs: &[
        Leg { hip: v(-0.25, 0.50, 0.33), foot: v(-0.56, 0.0, 0.46), pole: v(-1.0, 0.8, -0.5), spare: 1.22, thick: 0.080, toes: 0.25, beat: 0.0 },
        Leg { hip: v(-0.20, 0.48, -0.58), foot: v(-0.52, 0.0, -0.50), pole: v(-1.0, 0.8, 0.6), spare: 1.25, thick: 0.088, toes: 0.26, beat: 0.5 },
    ],
    arms: &[],
    feelers: &[
        Feeler { root: v(0.0, 0.46, -0.80), dir: v(0.0, -0.12, -1.0), links: 7, long: 1.35, thick: 0.098, curl: 0.045, sway: 0.20, grabs: false },
        Feeler { root: v(-0.17, 0.62, 0.58), dir: v(-0.75, 0.55, 0.25), links: 5, long: 0.80, thick: 0.034, curl: -0.12, sway: 0.24, grabs: true },
    ],
    jaw: Some((v(0.0, 0.615, 0.74), 0.42)),
    step: 0.34,
    lift: 0.13,
    bounce: 0.02,
    middle: 0.5,
    radius: 2.2,
};

pub const PREDATOR: Build = Build {
    body: MeshId::AmoebaPredator,
    flesh: [0.62, 0.17, 0.16, 1.0],
    legs: &[Leg { hip: v(-0.25, 0.95, -0.72), foot: v(-0.44, 0.0, -0.72), pole: v(-0.3, 0.1, 1.0), spare: 1.16, thick: 0.150, toes: 0.40, beat: 0.5 }],
    arms: &[Arm { shoulder: v(-0.50, 1.30, 0.38), hand: v(-0.66, 0.10, 0.62), reach: v(-0.18, 1.20, 1.75), pole: v(-0.9, 0.5, -1.0), spare: 1.14, thick: 0.140, tool: Tool::Claw, size: 0.52, walks: true }],
    feelers: &[
        Feeler { root: v(-0.26, 1.58, 0.16), dir: v(-0.80, 0.85, -0.25), links: 7, long: 1.75, thick: 0.068, curl: -0.24, sway: 0.16, grabs: true },
        Feeler { root: v(-0.22, 1.42, -0.20), dir: v(-0.70, 0.70, -0.70), links: 7, long: 1.45, thick: 0.058, curl: -0.18, sway: 0.18, grabs: true },
        Feeler { root: v(0.0, 0.90, -0.90), dir: v(0.0, 0.05, -1.0), links: 7, long: 1.55, thick: 0.115, curl: 0.10, sway: 0.16, grabs: false },
    ],
    jaw: Some((v(0.0, 1.33, 1.00), 0.60)),
    step: 0.52,
    lift: 0.22,
    bounce: 0.05,
    middle: 1.1,
    radius: 3.0,
};

pub const APEX: Build = Build {
    body: MeshId::AmoebaApex,
    flesh: [0.40, 0.18, 0.56, 1.0],
    legs: &[
        Leg { hip: v(-0.36, 1.04, 0.16), foot: v(-1.12, 0.0, 0.98), pole: v(-0.7, 1.6, 0.5), spare: 1.42, thick: 0.125, toes: 0.36, beat: 0.0 },
        Leg { hip: v(-0.46, 1.06, -0.32), foot: v(-1.48, 0.0, -0.24), pole: v(-0.8, 1.6, 0.0), spare: 1.42, thick: 0.125, toes: 0.36, beat: 0.5 },
        Leg { hip: v(-0.44, 1.06, -0.82), foot: v(-1.20, 0.0, -1.42), pole: v(-0.7, 1.6, -0.5), spare: 1.42, thick: 0.125, toes: 0.36, beat: 0.0 },
    ],
    arms: &[
        Arm { shoulder: v(-0.72, 2.22, 0.16), hand: v(-0.98, 1.62, 0.92), reach: v(-0.22, 1.45, 1.85), pole: v(-1.0, 0.35, -0.7), spare: 1.36, thick: 0.150, tool: Tool::Blade, size: 1.35, walks: false },
        Arm { shoulder: v(-0.44, 1.76, 0.32), hand: v(-0.40, 1.38, 0.88), reach: v(-0.16, 1.40, 1.35), pole: v(-1.0, -0.4, -0.2), spare: 1.30, thick: 0.070, tool: Tool::Claw, size: 0.28, walks: false },
    ],
    feelers: &[
        Feeler { root: v(-0.34, 2.30, -0.14), dir: v(-0.95, 0.80, -0.55), links: 8, long: 2.35, thick: 0.088, curl: -0.18, sway: 0.13, grabs: true },
        Feeler { root: v(-0.30, 1.95, -0.22), dir: v(-0.90, 0.35, -0.85), links: 8, long: 2.10, thick: 0.078, curl: 0.08, sway: 0.16, grabs: true },
        Feeler { root: v(-0.20, 2.45, -0.06), dir: v(-0.45, 1.00, -0.75), links: 8, long: 2.05, thick: 0.066, curl: -0.10, sway: 0.15, grabs: true },
        Feeler { root: v(0.0, 1.06, -1.26), dir: v(0.0, 0.15, -1.0), links: 7, long: 1.60, thick: 0.105, curl: 0.14, sway: 0.14, grabs: false },
    ],
    jaw: Some((v(0.0, 2.72, 0.42), 0.40)),
    step: 0.46,
    lift: 0.30,
    bounce: 0.03,
    middle: 1.5,
    radius: 4.4,
};

pub const LEAPER: Build = Build {
    body: MeshId::AmoebaLeaper,
    flesh: [0.36, 1.25, 1.12, 1.0],
    legs: &[Leg { hip: v(-0.18, 0.55, -0.20), foot: v(-0.36, 0.0, -0.10), pole: v(-0.5, 0.5, 1.0), spare: 1.62, thick: 0.092, toes: 0.36, beat: 0.5 }],
    arms: &[Arm { shoulder: v(-0.17, 0.62, 0.22), hand: v(-0.30, 0.05, 0.46), reach: v(-0.10, 0.75, 1.05), pole: v(-1.0, 0.3, -0.8), spare: 1.22, thick: 0.048, tool: Tool::Claw, size: 0.22, walks: true }],
    feelers: &[Feeler { root: v(0.0, 0.48, -0.40), dir: v(0.0, 0.20, -1.0), links: 6, long: 0.95, thick: 0.060, curl: 0.10, sway: 0.24, grabs: false }],
    jaw: Some((v(0.0, 0.775, 0.44), 0.29)),
    step: 0.42,
    lift: 0.20,
    bounce: 0.10,
    middle: 0.6,
    radius: 1.5,
};

pub const ABDUCTOR: Build = Build {
    body: MeshId::AmoebaAbductor,
    flesh: [0.80, 0.42, 1.05, 1.0],
    legs: &[Leg { hip: v(-0.13, 0.97, -0.08), foot: v(-0.30, 0.0, 0.0), pole: v(-0.35, 0.2, -1.0), spare: 1.18, thick: 0.072, toes: 0.32, beat: 0.5 }],
    arms: &[Arm { shoulder: v(-0.30, 1.68, 0.04), hand: v(-0.36, 1.16, 0.62), reach: v(-0.12, 1.25, 1.35), pole: v(-1.0, 0.7, -0.4), spare: 1.48, thick: 0.052, tool: Tool::Blade, size: 0.62, walks: false }],
    feelers: &[
        Feeler { root: v(-0.22, 1.62, -0.10), dir: v(-0.90, 0.60, 0.10), links: 8, long: 1.75, thick: 0.050, curl: -0.30, sway: 0.13, grabs: true },
        Feeler { root: v(-0.17, 1.38, -0.12), dir: v(-0.95, 0.10, 0.05), links: 8, long: 1.60, thick: 0.045, curl: -0.16, sway: 0.16, grabs: true },
    ],
    jaw: None,
    step: 0.44,
    lift: 0.20,
    bounce: 0.04,
    middle: 1.2,
    radius: 2.4,
};

pub const SPITTER: Build = Build {
    body: MeshId::AmoebaSpitter,
    flesh: [0.72, 1.05, 0.36, 1.0],
    legs: &[
        Leg { hip: v(-0.30, 0.60, 0.20), foot: v(-0.56, 0.0, 0.34), pole: v(-1.0, 1.0, 0.2), spare: 1.24, thick: 0.092, toes: 0.25, beat: 0.0 },
        Leg { hip: v(-0.32, 0.58, -0.38), foot: v(-0.60, 0.0, -0.52), pole: v(-1.0, 1.0, -0.3), spare: 1.24, thick: 0.100, toes: 0.25, beat: 0.5 },
    ],
    arms: &[],
    feelers: &[Feeler { root: v(-0.14, 0.72, 0.60), dir: v(-0.60, -0.10, 0.75), links: 5, long: 0.62, thick: 0.030, curl: -0.12, sway: 0.24, grabs: true }],
    jaw: None,
    step: 0.24,
    lift: 0.10,
    bounce: 0.04,
    middle: 0.8,
    radius: 1.8,
};

pub const BRUTE: Build = Build {
    body: MeshId::AmoebaBrute,
    flesh: [1.25, 0.56, 0.46, 1.0],
    legs: &[Leg { hip: v(-0.28, 0.92, -0.18), foot: v(-0.42, 0.0, -0.20), pole: v(-0.4, 0.1, 1.0), spare: 1.12, thick: 0.185, toes: 0.44, beat: 0.5 }],
    arms: &[Arm { shoulder: v(-0.88, 1.84, 0.04), hand: v(-0.98, 0.26, 0.52), reach: v(-0.24, 1.25, 1.45), pole: v(-1.0, 0.2, -0.8), spare: 1.10, thick: 0.225, tool: Tool::Fist, size: 0.27, walks: true }],
    feelers: &[],
    jaw: Some((v(0.0, 1.985, 0.40), 0.33)),
    step: 0.42,
    lift: 0.17,
    bounce: 0.06,
    middle: 1.3,
    radius: 2.8,
};

/// How somebody has been moving, to know which foot is ahead.
#[derive(Copy, Clone, Debug, Default)]
pub struct Step {
    last: Vec3,
    /// Angle of the cycle of steps.
    pub phase: f32,
    /// Meters per second over the ground, and up; smoothed.
    pub speed: f32,
    pub rise: f32,
    /// Blow under way: 1 when it starts, 0 when it is over.
    pub strike: f32,
    cool: f32,
}

impl Step {
    /// `cool` is the time left until the next blow: when it goes up, one has just been given.
    pub fn follow(&mut self, at: Vec3, half_step: f32, cool: f32, dt: f32) {
        let d = at - self.last;
        self.last = at;
        self.strike = if cool > self.cool + 0.05 { 1.0 } else { (self.strike - dt * 2.8).max(0.0) };
        self.cool = cool;
        if dt <= 0.0 {
            return;
        }
        // Farther than this in a frame is another place, or another creature with the same index.
        let gone = d.x.hypot(d.z);
        let (gone, up) = if gone > 2.0 { (0.0, 0.0) } else { (gone, d.y) };
        let k = 1.0 - (-9.0 * dt).exp();
        self.speed += (gone / dt - self.speed) * k;
        self.rise += (up / dt - self.rise) * k;
        self.phase = (self.phase + gone * PI / (2.0 * half_step).max(0.05)).rem_euclid(TAU);
    }
}

/// How a creature is this frame.
#[derive(Copy, Clone)]
pub struct Pose {
    /// Feet, or the middle of who swims.
    pub at: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub time: f32,
    pub phase: f32,
    /// 0 still, 1 at full pace.
    pub pace: f32,
    pub strike: f32,
    /// In the water without touching the bottom, or in the middle of a leap: tilt ahead, in radians.
    pub swim: Option<f32>,
    /// 0 alive, 1 on its side.
    pub dead: f32,
    pub tint: [f32; 4],
    /// Tentacles with all their links.
    pub near: bool,
}

/// From `a` to `b` with a piece that is 1 long along +Z. `up` says where its back goes.
pub fn stretch(a: Vec3, b: Vec3, up: Vec3, thick: f32) -> Mat4 {
    let d = b - a;
    let z = d / d.length().max(1e-4);
    let x = up.cross(z).try_normalize().unwrap_or_else(|| Vec3::X.cross(z).try_normalize().unwrap_or(Vec3::Y));
    Mat4::from_cols((x * thick).extend(0.0), (z.cross(x) * thick).extend(0.0), d.extend(0.0), a.extend(1.0))
}

/// Middle joint of a limb of two equal bones that go from `a` to `b`.
pub fn elbow(a: Vec3, b: Vec3, bone: f32, pole: Vec3) -> Vec3 {
    let d = b - a;
    let side = (pole - d * (pole.dot(d) / d.length_squared().max(1e-6))).normalize_or(Vec3::Y);
    a + d * 0.5 + side * (bone * bone - d.length_squared() * 0.25).max(0.0).sqrt()
}

fn mirrored(p: Vec3, side: f32) -> Vec3 {
    Vec3::new(p.x * side, p.y, p.z)
}

/// Where a foot is in its step: along, from 1 to -1, and up. Half of the time it stays on the ground and goes back.
pub fn tread(phase: f32) -> (f32, f32) {
    let t = phase.rem_euclid(TAU) / TAU;
    if t < 0.5 {
        (1.0 - 4.0 * t, 0.0)
    } else {
        let k = (t - 0.5) * 2.0;
        (-(k * PI).cos(), (k * PI).sin())
    }
}

/// A tentacle: where it comes out, how it bends and how it waves.
#[derive(Copy, Clone)]
pub struct Arc {
    pub root: Vec3,
    pub dir: Vec3,
    /// Axis around which it curls.
    pub side: Vec3,
    pub links: usize,
    pub long: f32,
    pub thick: f32,
    pub curl: f32,
    pub sway: f32,
    pub time: f32,
}

impl Arc {
    /// Each link follows the last one. `put` gets the piece and its place.
    pub fn each(&self, mut put: impl FnMut(MeshId, Mat4)) {
        let (mut p, mut d) = (self.root, self.dir.normalize_or(Vec3::Y));
        let step = self.long / self.links as f32;
        for k in 0..self.links {
            let s = k as f32 / self.links as f32;
            let wave = self.time - k as f32 * 0.85;
            let up = d.cross(self.side).normalize_or(Vec3::Y);
            d = Quat::from_axis_angle(self.side, self.curl + self.sway * 0.6 * (wave * 0.83).cos() * (0.4 + s)) * Quat::from_axis_angle(up, self.sway * wave.sin() * (0.4 + s)) * d;
            let q = p + d * step;
            put(if k + 1 == self.links { MeshId::AmoebaTip } else { MeshId::AmoebaLink }, stretch(p, q, up, self.thick * (1.0 - 0.80 * s)));
            p = q;
        }
    }
}

pub fn tinted(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2], 1.0]
}

/// From the time left of a blow (1 to 0) to how far ahead it is: fast out, slower back.
pub fn blow(left: f32) -> f32 {
    let done = 1.0 - left.clamp(0.0, 1.0);
    if left <= 0.0 {
        0.0
    } else if done < 0.25 {
        (done / 0.25 * PI * 0.5).sin()
    } else {
        ((1.0 - (done - 0.25) / 0.75) * PI * 0.5).sin().powi(2)
    }
}

/// Draws a whole creature.
pub fn draw(r: &mut Renderer, b: &Build, p: &Pose) {
    let swims = p.swim.is_some();
    let t = p.time;
    let gait = p.pace.clamp(0.0, 1.0) * (1.0 - p.dead);
    let hit = blow(p.strike);
    let breath = (t * 1.9).sin() * 0.012 * (1.0 - p.dead);
    let bob = (p.phase * 2.0).sin() * b.bounce * gait + breath;
    let middle = Vec3::Y * b.middle;
    // Who swims or dies turns around its middle; the dead ends on its side, close to the ground.
    let down = p.dead * p.dead * (3.0 - 2.0 * p.dead);
    let turn = Quat::from_rotation_y(p.yaw + if swims { (t * 4.4).sin() * 0.06 } else { 0.0 })
        * Quat::from_rotation_x(p.swim.unwrap_or(0.0))
        * Quat::from_rotation_z(down * 1.45);
    let place = if swims { p.at } else { p.at + middle * p.scale * (1.0 - down * 0.62) };
    let root = Mat4::from_translation(place) * Mat4::from_quat(turn) * Mat4::from_scale(Vec3::splat(p.scale)) * Mat4::from_translation(-middle);
    let center = place;
    let radius = b.radius * p.scale;
    // The trunk goes into the blow and follows the steps; the feet stay where they are.
    let trunk = root
        * Mat4::from_translation(middle + Vec3::new(0.0, bob, hit * 0.16 * b.middle.max(0.4)))
        * Mat4::from_rotation_z(p.phase.sin() * 0.035 * gait)
        * Mat4::from_rotation_y(p.phase.cos() * 0.05 * gait)
        * Mat4::from_rotation_x(hit * 0.16 - (t * 0.9).sin() * 0.012)
        * Mat4::from_translation(-middle);
    let flesh = tinted(b.flesh, p.tint);
    if !swims {
        // Soft shadow under it, which joins it to the ground
        r.push_capsule_shadow(p.at + Vec3::Y * (0.25 + b.middle * p.scale * 0.45 * (1.0 - down)), (b.middle * p.scale * 0.55).clamp(0.35, 0.95));
    }
    r.submit(b.body, InstanceRaw::new(trunk, p.tint), center, radius);
    if let Some((hinge, size)) = b.jaw {
        let open = 0.16 + 0.06 * (t * 1.7).sin() * (1.0 - p.dead) + hit * 0.62 + p.dead * 0.35;
        let m = trunk * Mat4::from_translation(hinge) * Mat4::from_rotation_x(open) * Mat4::from_scale(Vec3::splat(size));
        r.submit(MeshId::AmoebaJaw, InstanceRaw::new(m, flesh), center, radius);
    }
    let size = p.scale;
    let dir = |m: &Mat4, d: Vec3| m.transform_vector3(d).normalize_or(Vec3::Y);
    let up_axis = dir(&root, Vec3::Y);
    let front = dir(&root, Vec3::Z);
    for side in [1.0f32, -1.0] {
        let half = if side > 0.0 { 0.0 } else { PI };
        for l in b.legs {
            let (hip, rest) = (mirrored(l.hip, side), mirrored(l.foot, side));
            let bone = (rest - hip).length() * 0.5 * l.spare;
            let (along, up) = tread(p.phase + half + l.beat * TAU);
            let mut foot = rest + Vec3::new(0.0, up * b.lift * gait, along * b.step * gait);
            if swims {
                // The legs trail and paddle
                let paddle = (t * 5.0 + half + l.beat * TAU).sin();
                foot = Vec3::new(hip.x + (rest.x - hip.x) * 0.8, hip.y * 0.70 + paddle * 0.10, hip.z - hip.y * 0.62 + paddle * 0.22);
            }
            foot = foot.lerp(Vec3::new(hip.x + (rest.x - hip.x) * 1.4, hip.y * 0.55, hip.z + hip.y * 0.40), down);
            let (a, c) = (trunk.transform_point3(hip), root.transform_point3(foot));
            let pole = dir(&root, mirrored(l.pole, side));
            let c = a + (c - a).clamp_length_max(bone * 1.98 * size);
            let knee = elbow(a, c, bone * size, pole);
            r.submit(MeshId::AmoebaLimb, InstanceRaw::new(stretch(a, knee, pole, l.thick * size), flesh), center, radius);
            r.submit(MeshId::AmoebaLimb, InstanceRaw::new(stretch(knee, c, -pole, l.thick * 0.72 * size), flesh), center, radius);
            let toe = Quat::from_rotation_x(if swims { 1.1 } else { up * 0.5 * gait });
            let ahead = Quat::from_rotation_y((rest.x - hip.x).atan2(1.2) * 0.7);
            let m = Mat4::from_translation(c) * Mat4::from_quat(turn * ahead * toe) * Mat4::from_scale(Vec3::splat(l.toes * size));
            r.submit(MeshId::AmoebaFoot, InstanceRaw::new(m, flesh), center, radius);
        }
        for (k, l) in b.arms.iter().enumerate() {
            let (shoulder, rest) = (mirrored(l.shoulder, side), mirrored(l.hand, side));
            let bone = (rest - shoulder).length() * 0.5 * l.spare;
            // One arm goes a little ahead of the other
            let mine = blow((p.strike * 1.25 - if side > 0.0 { 0.0 } else { 0.25 }).clamp(0.0, 1.0));
            let mut hand = rest;
            if swims {
                hand = shoulder + Vec3::new((rest.x - shoulder.x) * 1.2, -0.25 * bone, (t * 5.0 + half).sin() * bone * 0.6 - bone * 0.7);
            } else if l.walks {
                let (along, up) = tread(p.phase + half);
                hand += Vec3::new(0.0, up * b.lift * gait, along * b.step * gait);
            } else {
                hand += Vec3::new(0.0, (t * 1.6 + half + k as f32).sin() * 0.035, (p.phase + half).sin() * 0.10 * gait);
            }
            hand = hand.lerp(mirrored(l.reach, side), mine);
            hand = hand.lerp(shoulder + Vec3::new(side * -bone * 0.5, -bone * 0.8, bone * 0.7), down);
            let on_ground = l.walks && !swims && mine < 0.3;
            let a = trunk.transform_point3(shoulder);
            let c = if on_ground { root.transform_point3(hand) } else { trunk.transform_point3(hand) };
            let c = a + (c - a).clamp_length_max(bone * 1.98 * size);
            let pole = dir(&trunk, mirrored(l.pole, side));
            let joint = elbow(a, c, bone * size, pole);
            r.submit(MeshId::AmoebaLimb, InstanceRaw::new(stretch(a, joint, pole, l.thick * size), flesh), center, radius);
            r.submit(MeshId::AmoebaLimb, InstanceRaw::new(stretch(joint, c, pole, l.thick * 0.84 * size), flesh), center, radius);
            let s = l.size * size;
            let fore = (c - joint).normalize_or(Vec3::Z);
            let (mesh, m) = match l.tool {
                // Folded like a mantis, and straight in the blow
                Tool::Blade => {
                    let d = (front * (0.55 + mine) + up_axis * (-0.75 + mine * 0.55)).normalize_or(front);
                    (MeshId::AmoebaBlade, stretch(c, c + d * s, up_axis, s))
                }
                Tool::Claw if on_ground => (MeshId::AmoebaFoot, Mat4::from_translation(c - up_axis * hand.y.clamp(0.0, 0.10) * size) * Mat4::from_quat(turn) * Mat4::from_scale(Vec3::splat(s))),
                Tool::Claw => (MeshId::AmoebaFoot, stretch(c, c + fore.lerp(front, 0.6).normalize_or(front) * s, up_axis, s)),
                Tool::Fist => (MeshId::AmoebaFist, Mat4::from_translation(c) * Mat4::from_quat(turn * Quat::from_rotation_x(if on_ground { 0.35 } else { 0.0 })) * Mat4::from_scale(Vec3::splat(s))),
            };
            r.submit(mesh, InstanceRaw::new(m, flesh), center, radius);
        }
        for (k, f) in b.feelers.iter().enumerate() {
            if side < 0.0 && f.root.x == 0.0 {
                continue;
            }
            let rest = mirrored(f.dir, side).normalize();
            let to = if f.grabs { rest.lerp(Vec3::new(rest.x * 0.35, 0.05, 1.0), hit * 0.85) } else { rest };
            let back = if swims && !(f.grabs && hit > 0.05) { Vec3::new(to.x * 0.6, to.y * 0.35, to.z.min(-0.2) - 0.7) } else { to };
            let links = if p.near { f.links as usize } else { (f.links as usize / 2).max(2) };
            let curl = if f.grabs { f.curl * (1.0 - hit * 0.8) } else { f.curl };
            let alive = 1.0 - p.dead;
            let fast = if swims { 5.2 } else { 2.0 };
            Arc {
                root: trunk.transform_point3(mirrored(f.root, side)),
                dir: dir(&trunk, back.lerp(Vec3::new(to.x, -0.35, to.z), down)),
                side: dir(&trunk, if f.root.x == 0.0 { Vec3::X } else { Vec3::new(rest.z, 0.0, -rest.x).normalize_or(Vec3::X) }),
                links,
                long: f.long * size,
                thick: f.thick * size,
                curl: curl * f.links as f32 / links as f32,
                sway: f.sway * (0.35 + 0.65 * alive),
                time: t * fast * alive + k as f32 * 1.7 + half * 0.6,
            }
            .each(|mesh, m| r.submit(mesh, InstanceRaw::new(m, flesh), center, radius));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [&Build; 8] = [&LARVA, &STALKER, &PREDATOR, &APEX, &LEAPER, &ABDUCTOR, &SPITTER, &BRUTE];

    #[test]
    fn a_foot_on_the_ground_goes_back_as_much_as_the_body_goes_ahead() {
        for b in ALL.iter().filter(|b| !b.legs.is_empty()) {
            let mut s = Step::default();
            let (dt, speed) = (1.0 / 60.0, 3.0);
            let mut x = 0.0;
            let mut held: Option<f32> = None;
            for _ in 0..240 {
                x += speed * dt;
                s.follow(Vec3::new(0.0, 0.0, x), b.step, 0.0, dt);
                let (along, up) = tread(s.phase);
                if up > 0.0 {
                    held = None;
                    continue;
                }
                let foot = x + along * b.step;
                let from = *held.get_or_insert(foot);
                assert!((foot - from).abs() < 0.03, "{:?} slides {}", b.body as usize, foot - from);
            }
        }
    }

    #[test]
    fn a_blow_goes_out_and_comes_back() {
        assert_eq!(blow(0.0), 0.0);
        assert!(blow(0.75) > 0.99);
        assert!(blow(0.98) < blow(0.85) && blow(0.1) < blow(0.5));
        let mut s = Step::default();
        s.follow(Vec3::ZERO, 0.4, 0.0, 0.016);
        s.follow(Vec3::ZERO, 0.4, 0.85, 0.016);
        assert_eq!(s.strike, 1.0);
        for _ in 0..60 {
            s.follow(Vec3::ZERO, 0.4, 0.0, 0.016);
        }
        assert_eq!(s.strike, 0.0);
    }

    #[test]
    fn bones_keep_their_length_and_pieces_their_ends() {
        let (a, b) = (Vec3::new(0.2, 1.0, 0.0), Vec3::new(0.5, 0.0, 0.3));
        let k = elbow(a, b, 0.8, Vec3::Z);
        assert!((k.distance(a) - 0.8).abs() < 1e-4 && (k.distance(b) - 0.8).abs() < 1e-4 && k.z > 0.15);
        let m = stretch(a, b, Vec3::Y, 0.1);
        assert!(m.transform_point3(Vec3::ZERO).distance(a) < 1e-5 && m.transform_point3(Vec3::Z).distance(b) < 1e-5);
        assert!(m.determinant() > 0.0, "a mirrored piece shows its inside");
    }
}
