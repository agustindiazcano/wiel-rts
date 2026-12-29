//! Who falls: the bones of a ragdoll and how they are drawn.

use glam::{Mat3, Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ids::MeshId;
use crate::game::models::remains::{self, Species};
use crate::game::soldier::{self, Look, Outfit, Skeleton, PIECES};
use crate::game::weapons::WeaponKind;
use crate::game::zombie::flesh::{HEAD, LEFT_ARM, LEFT_LEG, RIGHT_ARM, RIGHT_LEG};

use super::{LIMBS, L_ARM, L_ELBOW, L_HIP, L_KNEE, R_ARM, R_ELBOW, R_HIP, R_KNEE};

/// Parts of an infected, in the order of `anim_zombie.wgsl`: the even limbs are on the left, the +X side.
const PARTS: usize = 10;

#[derive(Clone)]
pub enum Form {
    Soldier {
        bones: Skeleton,
        outfit: Outfit,
        tint: [f32; 4],
        weapon: Option<WeaponKind>,
        /// Limbs that are gone: bits of `zombie::flesh`.
        lost: u8,
    },
    /// Somebody of the street, whose bones already have their height.
    Passerby { bones: Skeleton, look: Look },
    Infected { parts: [Mat4; PARTS], tint: [f32; 4], lost: u8, size: f32 },
    /// Aliens, beasts, machines and insects: a matrix for each piece, in the order of `Skeleton::moved`.
    Creature { bones: [Mat4; PIECES], species: Species, tint: [f32; 4], lost: u8, size: f32 },
}

/// How a creature stands when it dies or falls.
#[derive(Copy, Clone, Debug)]
pub struct Beast {
    pub species: Species,
    pub feet: Vec3,
    pub yaw: f32,
    pub size: f32,
    /// How crouched it is, from 0 to 1.
    pub bent: f32,
    /// On four legs.
    pub quad: bool,
    pub lost: u8,
    pub tint: [f32; 4],
}

/// Of each piece of `remains`, the limb of `zombie::flesh` that takes it away.
const GONE: [u8; remains::SLOTS] = [0, HEAD, 0, 0, RIGHT_ARM, 0, LEFT_ARM, 0, RIGHT_LEG, 0, LEFT_LEG, 0];

/// Turns the part of a tail between `from` and `to` about `from`: over `floor`, and on it the less it is `held` (0 to 1).
fn droop(from: Vec3, to: Vec3, away: Vec3, floor: f32, held: f32) -> Mat4 {
    let (d, long) = (to - from, from.distance(to));
    let low = floor - from.y;
    let y = (d.y.min(low) * (1.0 - held) + d.y * held).max(low).clamp(-0.98 * long, 0.98 * long);
    // One that points up falls away from the body.
    let flat = (Vec3::new(d.x, 0.0, d.z) + away * (0.3 * long * (1.0 - held))).normalize_or(away);
    let to = flat * (long * long - y * y).max(0.0).sqrt() + Vec3::Y * y;
    let turn = Quat::from_rotation_arc(d.normalize_or(Vec3::X), to.normalize_or(Vec3::X));
    Mat4::from_translation(from) * Mat4::from_quat(turn) * Mat4::from_translation(-from)
}

/// The pieces of a creature, with its tail: the ragdoll does not know it, so it goes with the hips and falls to the
/// ground when they do.
fn with_tail(bones: &[Mat4; PIECES], species: Species, size: f32) -> [Mat4; remains::SLOTS] {
    let mut at = [Mat4::IDENTITY; remains::SLOTS];
    at[..PIECES].copy_from_slice(bones);
    if let Some(points) = species.tail() {
        let joints = species.joints();
        let floor = joints.iter().enumerate().fold(f32::MAX, |y, (k, p)| y.min(bones[BONE[k]].transform_point3(*p).y));
        let [root, bend, end] = points.map(|p| bones[remains::TAIL].transform_point3(p));
        let held = (((root.y - floor) / (points[0].y * size) - 0.35) / 0.3).clamp(0.0, 1.0);
        let chest = bones[0].transform_point3((joints[1] + joints[2]) * 0.5);
        let away = Vec3::new(root.x - chest.x, 0.0, root.z - chest.z).normalize_or(Vec3::X);
        let first = droop(root, bend, away, floor + 0.05 * size, held);
        let (bend, end) = (first.transform_point3(bend), first.transform_point3(end));
        at[remains::TAIL] = first * bones[remains::TAIL];
        at[remains::TIP] = droop(bend, end, away, floor + 0.03 * size, held) * at[remains::TAIL];
    }
    at
}

/// Draws a creature.
fn submit_creature(renderer: &mut Renderer, bones: &[Mat4; PIECES], species: Species, tint: [f32; 4], lost: u8, size: f32) {
    let at = with_tail(bones, species, size);
    let center = at[0].transform_point3((species.joints()[3] + species.joints()[1]) * 0.5);
    let has = remains::has(species);
    for (slot, m) in at.iter().enumerate() {
        if has >> slot & 1 != 0 && lost & GONE[slot] == 0 {
            renderer.submit(remains::mesh(species, slot), InstanceRaw::new(*m, tint), center, 2.8 * size);
        }
    }
}

/// The piece that each point of the ragdoll belongs to.
const BONE: [usize; LIMBS] = [1, 3, 5, 7, 9, 4, 6, 4, 6, 8, 10, 8, 10];

/// How an infected stands or crawls when it dies: what its shader does with somebody who no longer walks.
#[derive(Copy, Clone, Debug)]
pub struct Corpse {
    pub feet: Vec3,
    pub yaw: f32,
    pub size: f32,
    /// 0 on its feet, 1 on the ground.
    pub crawl: f32,
    /// 1 stretched on its face: at the end of the fall of its shader, and when it is let go from a shoulder.
    pub flat: f32,
    pub lost: u8,
    pub tint: [f32; 4],
}

/// A turn about the X axis around `at`.
fn turn(at: Vec3, angle: f32) -> Mat4 {
    Mat4::from_translation(at) * Mat4::from_quat(Quat::from_rotation_x(angle)) * Mat4::from_translation(-at)
}

const HIP: Vec3 = Vec3::new(0.0, 0.92, 0.0);

/// Matrix of each part, from the mesh as it is modeled to the world. The angles are those of `anim_zombie.wgsl`.
fn infected_parts(c: &Corpse) -> [Mat4; PARTS] {
    let root = Mat4::from_scale_rotation_translation(Vec3::splat(c.size), Quat::from_rotation_y(c.yaw), c.feet);
    let root = root * Mat4::from_translation(Vec3::Y * (-0.05 * c.flat)) * turn(Vec3::Y * 0.12, 1.48 * c.flat);
    let whole = root * Mat4::from_translation(Vec3::Y * (-0.76 * c.crawl)) * turn(HIP, 1.44 * c.crawl);
    let trunk = whole * turn(HIP, 0.20 * (1.0 - c.crawl));
    std::array::from_fn(|part| {
        let side = if part % 2 == 0 { 1.0 } else { -1.0 };
        let shoulder = || trunk * turn(Vec3::new(side * 0.19, 1.42, 0.0), (-0.98 + side * 0.26) * (1.0 - c.crawl) - 2.25 * c.crawl);
        let thigh = || whole * Mat4::from_translation(Vec3::Y * -0.012) * turn(Vec3::new(side * 0.10, 0.92, 0.0), -0.12 * (1.0 - 0.7 * c.crawl));
        match part {
            0 => trunk,
            1 => trunk * turn(Vec3::new(0.0, 1.46, 0.0), -0.10),
            2 | 3 => shoulder(),
            4 | 5 => thigh(),
            6 | 7 => thigh() * turn(Vec3::new(side * 0.105, 0.49, 0.0), 0.16),
            _ => shoulder() * turn(Vec3::new(side * 0.205, 1.13, 0.0), -0.42 - 0.18 * side),
        }
    })
}

/// Mesh of each part, where its middle is in the whole one and the bit of `zombie::flesh` that says it is gone.
const PIECE: [(MeshId, Vec3, u8); PARTS] = [
    (MeshId::DeadTorso, Vec3::new(0.0, 1.18, 0.0), 0),
    (MeshId::DeadHead, Vec3::new(0.0, 1.60, 0.03), HEAD),
    (MeshId::DeadArm, Vec3::new(0.20, 1.27, 0.0), 0),
    (MeshId::DeadArmRight, Vec3::new(-0.20, 1.27, 0.0), 0),
    (MeshId::DeadThigh, Vec3::new(0.10, 0.70, 0.0), 0),
    (MeshId::DeadThighRight, Vec3::new(-0.10, 0.70, 0.0), 0),
    (MeshId::DeadShin, Vec3::new(0.105, 0.28, 0.0), LEFT_LEG),
    (MeshId::DeadShinRight, Vec3::new(-0.105, 0.28, 0.0), RIGHT_LEG),
    (MeshId::DeadForearm, Vec3::new(0.205, 0.98, 0.0), LEFT_ARM),
    (MeshId::DeadForearmRight, Vec3::new(-0.205, 0.98, 0.0), RIGHT_ARM),
];

/// Which piece of `Skeleton::moved` takes each part.
const MOVER: [usize; PARTS] = [0, 1, 5, 3, 9, 7, 10, 8, 6, 4];

impl Form {
    pub fn soldier(bones: Skeleton, outfit: Outfit, tint: [f32; 4]) -> Self {
        Self::Soldier { bones, outfit, tint, weapon: None, lost: 0 }
    }

    /// Bones made for somebody as tall as a marine, who stands at `ground`.
    pub fn passerby(bones: Skeleton, ground: Vec3, look: Look) -> Self {
        let size = Mat4::from_translation(ground) * Mat4::from_scale(Vec3::splat(look.height)) * Mat4::from_translation(-ground);
        Self::Passerby { bones: bones.moved(&[size; PIECES]), look }
    }

    pub fn infected(c: &Corpse) -> Self {
        Self::Infected { parts: infected_parts(c), tint: c.tint, lost: c.lost, size: c.size }
    }

    pub fn creature(b: &Beast) -> Self {
        let root = Mat4::from_scale_rotation_translation(Vec3::splat(b.size), Quat::from_rotation_y(b.yaw), b.feet);
        Self::Creature { bones: b.species.stand(b.bent, b.quad).map(|m| root * m), species: b.species, tint: b.tint, lost: b.lost, size: b.size }
    }

    /// It has its belly to the ground even on its feet, so it always looks where its head is.
    pub fn sprawls(&self) -> bool {
        matches!(self, Self::Creature { species, .. } if species.insect())
    }

    /// Times the size of a person.
    pub fn size(&self) -> f32 {
        match self {
            Self::Soldier { .. } => 1.0,
            Self::Passerby { look, .. } => look.height,
            Self::Infected { size, .. } => *size,
            Self::Creature { species, size, .. } => species.girth() * size,
        }
    }

    /// The points of the ragdoll: head, and right and left shoulder, hip, elbow, hand, knee and foot.
    pub fn joints(&self) -> [Vec3; LIMBS] {
        match self {
            Self::Soldier { bones, .. } | Self::Passerby { bones, .. } => bones.joints(),
            Self::Creature { bones, species, .. } => {
                let at = species.joints();
                std::array::from_fn(|k| bones[BONE[k]].transform_point3(at[k]))
            }
            Self::Infected { parts, .. } => {
                let at = |part: usize, x: f32, y: f32, z: f32| parts[part].transform_point3(Vec3::new(x, y, z));
                [
                    at(1, 0.0, 1.60, 0.03),
                    at(3, -0.19, 1.42, 0.0), at(2, 0.19, 1.42, 0.0),
                    at(5, -0.10, 0.92, 0.0), at(4, 0.10, 0.92, 0.0),
                    at(9, -0.205, 1.13, 0.0), at(8, 0.205, 1.13, 0.0),
                    at(9, -0.205, 0.83, 0.0), at(8, 0.205, 0.83, 0.0),
                    at(7, -0.105, 0.49, 0.0), at(6, 0.105, 0.49, 0.0),
                    at(7, -0.105, 0.06, 0.03), at(6, 0.105, 0.06, 0.03),
                ]
            }
        }
    }

    /// The same one with each piece moved, in the order of `Skeleton::moved`.
    pub fn moved(&self, by: &[Mat4; PIECES]) -> Self {
        let mut to = self.clone();
        match &mut to {
            Self::Soldier { bones, .. } | Self::Passerby { bones, .. } => *bones = bones.moved(by),
            Self::Creature { bones, .. } => bones.iter_mut().zip(by).for_each(|(m, by)| *m = *by * *m),
            Self::Infected { parts, .. } => parts.iter_mut().zip(MOVER).for_each(|(m, k)| *m = by[k] * *m),
        }
        to
    }

    /// Matrix of each piece, in the order of `Skeleton::moved`.
    fn pieces(&self) -> [Mat4; PIECES] {
        match self {
            Self::Soldier { bones, .. } | Self::Passerby { bones, .. } => bones.pieces(),
            Self::Creature { bones, .. } => *bones,
            Self::Infected { parts, .. } => std::array::from_fn(|p| parts[MOVER.iter().position(|m| *m == p).unwrap_or(0)]),
        }
    }

    /// Kilos.
    pub fn weight(&self) -> f32 {
        match self {
            Self::Soldier { .. } => 90.0,
            Self::Passerby { look, .. } => 75.0 * look.height.powi(3),
            Self::Infected { size, .. } => 70.0 * size.powi(3),
            Self::Creature { species, size, .. } => size.powi(3) * match species {
                Species::Scarab => 40.0,
                Species::Raptor | Species::Alien => 75.0,
                Species::Android => 120.0,
                Species::Amalgam => 140.0,
                Species::Mantis => 170.0,
                Species::Juggernaut => 380.0,
            },
        }
    }

    pub fn set_tint(&mut self, to: [f32; 4]) {
        if let Self::Soldier { tint, .. } | Self::Infected { tint, .. } | Self::Creature { tint, .. } = self {
            *tint = to;
        }
    }

    /// `k` of the way from this pose to that of `to`, who has the same body: each limb turns about the joint that holds
    /// it, so nothing comes apart. The lowest point goes from the ground of one to that of the other.
    pub fn toward(&self, to: &Self, k: f32) -> Self {
        let (a, b, ja, jb) = (self.pieces(), to.pieces(), self.joints(), to.joints());
        let mid = |p: usize, q: usize, j: &[Vec3; LIMBS]| (j[p] + j[q]) * 0.5;
        // Of each piece, what holds it and where: trunk, head, pelvis, arms and legs.
        let holds: [(usize, Vec3, Vec3); PIECES] = [
            (0, mid(R_HIP, L_HIP, &ja), mid(R_HIP, L_HIP, &jb)), (0, mid(R_ARM, L_ARM, &ja), mid(R_ARM, L_ARM, &jb)), (0, mid(R_HIP, L_HIP, &ja), mid(R_HIP, L_HIP, &jb)),
            (0, ja[R_ARM], jb[R_ARM]), (3, ja[R_ELBOW], jb[R_ELBOW]), (0, ja[L_ARM], jb[L_ARM]), (5, ja[L_ELBOW], jb[L_ELBOW]),
            (2, ja[R_HIP], jb[R_HIP]), (7, ja[R_KNEE], jb[R_KNEE]), (2, ja[L_HIP], jb[L_HIP]), (9, ja[L_KNEE], jb[L_KNEE]),
        ];
        let mut now = [Mat4::IDENTITY; PIECES];
        for (p, &(parent, pa, pb)) in holds.iter().enumerate() {
            let ((_, ra, _), (_, rb, _)) = (a[p].to_scale_rotation_translation(), b[p].to_scale_rotation_translation());
            let at = |m: &Mat4, v: Vec3| m.inverse().transform_point3(v);
            let pivot = if p == 0 { pa.lerp(pb, k) } else { now[parent].transform_point3(at(&a[parent], pa).lerp(at(&b[parent], pb), k)) };
            // Turned from how it is, so that its shape stays.
            let turned = Mat4::from_quat((ra.slerp(rb, k) * ra.inverse()).normalize()) * Mat4::from_mat3(Mat3::from_mat4(a[p]));
            now[p] = Mat4::from_translation(pivot - turned.transform_point3(at(&a[p], pa).lerp(at(&b[p], pb), k))) * turned;
        }
        let lowest = |j: &[Vec3; LIMBS]| j.iter().fold(f32::MAX, |y, p| y.min(p.y));
        let by: [Mat4; PIECES] = std::array::from_fn(|p| now[p] * a[p].inverse());
        let mut out = self.moved(&by);
        let sunk = lowest(&ja) + (lowest(&jb) - lowest(&ja)) * k - lowest(&out.joints());
        if sunk > 0.0 {
            out = out.moved(&[Mat4::from_translation(Vec3::Y * sunk); PIECES]);
        }
        match (&mut out, self, to) {
            (Self::Soldier { bones, .. }, Self::Soldier { bones: a, .. }, Self::Soldier { bones: b, .. }) | (Self::Passerby { bones, .. }, Self::Passerby { bones: a, .. }, Self::Passerby { bones: b, .. }) => bones.hold_like(a, b, k),
            _ => {}
        }
        out
    }

    pub fn submit(&self, renderer: &mut Renderer) {
        match self {
            Self::Soldier { bones, outfit, tint, weapon, lost } => bones.submit(renderer, *outfit, *tint, *weapon, *lost),
            Self::Passerby { bones, look } => soldier::submit_figure(renderer, bones, bones.pelvis.w_axis.truncate() - Vec3::Y * 0.9, &Look { height: 1.0, ..*look }),
            Self::Creature { bones, species, tint, lost, size } => submit_creature(renderer, bones, *species, *tint, *lost, *size),
            Self::Infected { parts, tint, lost, size } => {
                let center = parts[0].transform_point3(PIECE[0].1);
                for ((mesh, at, bit), m) in PIECE.into_iter().zip(parts) {
                    if lost & bit == 0 {
                        renderer.submit(mesh, InstanceRaw::new(*m * Mat4::from_translation(at), *tint), center, 1.35 * size);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Its joints join: each part begins where the one that holds it ends, on its feet and on the ground.
    #[test]
    fn the_parts_of_an_infected_hold_together() {
        for crawl in [0.0, 1.0] {
            let parts = infected_parts(&Corpse { feet: Vec3::new(3.0, 1.0, -2.0), yaw: 0.8, size: 1.3, crawl, flat: 0.0, lost: 0, tint: [1.0; 4] });
            let gap = |a: usize, b: usize, at: Vec3| parts[a].transform_point3(at).distance(parts[b].transform_point3(at));
            for (a, b, at) in [
                (0, 1, Vec3::new(0.0, 1.46, 0.0)), (0, 2, Vec3::new(0.19, 1.42, 0.0)), (0, 3, Vec3::new(-0.19, 1.42, 0.0)), (2, 8, Vec3::new(0.205, 1.13, 0.0)),
                (3, 9, Vec3::new(-0.205, 1.13, 0.0)), (4, 6, Vec3::new(0.105, 0.49, 0.0)), (5, 7, Vec3::new(-0.105, 0.49, 0.0)), (0, 4, HIP), (0, 5, HIP),
            ] {
                assert!(gap(a, b, at) < 0.03, "{a} and {b} are {} m apart", gap(a, b, at));
            }
            let form = Form::Infected { parts, tint: [1.0; 4], lost: 0, size: 1.3 };
            let low = form.joints().iter().fold(f32::MAX, |y, p| y.min(p.y)) - 1.0;
            // The arms of whoever crawls go into the ground, as in the shader.
            assert!((-0.25..0.35).contains(&low), "crawl {crawl}: its lowest point is at {low}");
        }
    }

    /// Whoever gets up leaves from how it lies, ends on its feet and does not come apart on the way.
    /// On its feet a creature carries its tail; lying, in any position, all of it is near the ground and in one piece.
    #[test]
    fn tails_lie_down_with_the_body() {
        for species in [Species::Alien, Species::Raptor] {
            let points = species.tail().unwrap();
            let bones = species.stand(0.0, false);
            let up = with_tail(&bones, species, 1.0);
            assert!(up[remains::TIP].transform_point3(points[2]).distance(bones[remains::TAIL].transform_point3(points[2])) < 1e-3);
            for k in 0..16 {
                let over = Mat4::from_translation(Vec3::Y * 0.25) * Mat4::from_quat(Quat::from_rotation_z(k as f32 * 0.4) * Quat::from_rotation_x(1.5)) * Mat4::from_translation(-points[0]);
                let lying = bones.map(|m| over * m);
                let floor = species.joints().iter().enumerate().fold(f32::MAX, |y, (k, p)| y.min(lying[BONE[k]].transform_point3(*p).y));
                let at = with_tail(&lying, species, 1.0);
                let (bend, same) = (at[remains::TAIL].transform_point3(points[1]), at[remains::TIP].transform_point3(points[1]));
                assert!(bend.distance(same) < 1e-3 && (at[remains::TAIL].transform_point3(points[0]).distance(lying[remains::TAIL].transform_point3(points[0]))) < 1e-3);
                let root = lying[remains::TAIL].transform_point3(points[0]).y - floor;
                let end = at[remains::TIP].transform_point3(points[2]).y - floor;
                assert!(root > 0.35 * points[0].y || (-0.02..0.3).contains(&end), "{species:?} {k}: the end at {end}, the root at {root}");
            }
        }
    }

    #[test]
    fn a_pose_goes_to_another_without_coming_apart() {
        use super::super::HEAD as SKULL;
        let marine = |ground: Vec3, yaw: f32| Form::soldier(soldier::dummy(ground, yaw, &soldier::FRAME), Outfit::Marine, [1.0; 4]);
        let dead = |ground: Vec3, yaw: f32| Form::infected(&Corpse { feet: ground, yaw, size: 1.2, crawl: 0.0, flat: 0.0, lost: 0, tint: [1.0; 4] });
        for make in [&marine as &dyn Fn(Vec3, f32) -> Form, &dead] {
            let to = make(Vec3::new(2.0, 1.0, 0.5), 2.0);
            let lying = Mat4::from_translation(Vec3::new(1.5, 0.1, 0.0)) * Mat4::from_rotation_x(-1.5);
            let from = make(Vec3::ZERO, 0.3).moved(&[lying; PIECES]);
            for k in [0.0, 0.3, 0.6, 1.0] {
                let now = from.toward(&to, k).joints();
                for (p, q) in [(R_ARM, R_ELBOW), (L_HIP, L_KNEE), (R_ARM, L_ARM), (SKULL, L_ARM)] {
                    let (long, was) = (now[p].distance(now[q]), to.joints()[p].distance(to.joints()[q]));
                    assert!((long - was).abs() < 0.06, "at {k}, {p} and {q} are {long} m apart, not {was}");
                }
                for (end, form) in [(0.0, &from), (1.0, &to)] {
                    let off: Vec<f32> = now.iter().zip(form.joints()).map(|(a, b)| a.distance(b)).collect();
                    assert!(k != end || off.iter().all(|d| *d < 0.03), "at {k}: {off:?}");
                }
            }
        }
    }

    /// Moved by nothing, it stays; moved by the same everywhere, its joints go with it.
    #[test]
    fn a_form_moves_with_its_pieces() {
        let c = Corpse { feet: Vec3::ZERO, yaw: 0.0, size: 1.0, crawl: 0.0, flat: 0.0, lost: 0, tint: [1.0; 4] };
        for form in [Form::infected(&c), Form::soldier(soldier::dummy(Vec3::ZERO, 0.3, &soldier::FRAME), Outfit::Marine, [1.0; 4])] {
            let by = Mat4::from_translation(Vec3::new(1.0, 2.0, 3.0));
            let to = form.moved(&[by; PIECES]).joints();
            for (a, b) in form.joints().iter().zip(to) {
                assert!((*a + Vec3::new(1.0, 2.0, 3.0)).distance(b) < 1e-4);
            }
        }
    }
}
