//! Who falls: the bones of a ragdoll and how they are drawn.

use glam::{Mat4, Quat, Vec3};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

use crate::game::ids::MeshId;
use crate::game::soldier::{self, Look, Outfit, Skeleton, PIECES};
use crate::game::weapons::WeaponKind;
use crate::game::zombie::flesh::{HEAD, LEFT_ARM, LEFT_LEG, RIGHT_ARM, RIGHT_LEG};

use super::LIMBS;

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
}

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

    /// Times the size of a person.
    pub fn size(&self) -> f32 {
        match self {
            Self::Soldier { .. } => 1.0,
            Self::Passerby { look, .. } => look.height,
            Self::Infected { size, .. } => *size,
        }
    }

    /// The points of the ragdoll: head, and right and left shoulder, hip, elbow, hand, knee and foot.
    pub fn joints(&self) -> [Vec3; LIMBS] {
        match self {
            Self::Soldier { bones, .. } | Self::Passerby { bones, .. } => bones.joints(),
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
            Self::Infected { parts, .. } => parts.iter_mut().zip(MOVER).for_each(|(m, k)| *m = by[k] * *m),
        }
        to
    }

    pub fn submit(&self, renderer: &mut Renderer) {
        match self {
            Self::Soldier { bones, outfit, tint, weapon, lost } => bones.submit(renderer, *outfit, *tint, *weapon, *lost),
            Self::Passerby { bones, look } => soldier::submit_figure(renderer, bones, bones.pelvis.w_axis.truncate() - Vec3::Y * 0.9, &Look { height: 1.0, ..*look }),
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
