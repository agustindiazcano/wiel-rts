//! Creatures cut at their joints, for their ragdolls (`ragdoll/form.rs`): aliens, raptors, machines and insects. The
//! pieces come from the same meshes as the living ones, whose shaders bend them (`anim_xeno.wgsl`, `anim_beast.wgsl`).

use glam::{Mat4, Quat, Vec3};
use wiel_engine::types::{MeshData, MeshIndex};

use super::{build, gore, kits};
use crate::game::ids::MeshId;
use crate::game::zombie::ZombieKind;

#[repr(usize)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Species {
    Alien,
    Raptor,
    Android,
    Juggernaut,
    Amalgam,
    Scarab,
    Mantis,
}

impl Species {
    pub const ALL: [Self; 7] = [Self::Alien, Self::Raptor, Self::Android, Self::Juggernaut, Self::Amalgam, Self::Scarab, Self::Mantis];

    pub fn of(kind: ZombieKind, alien: bool) -> Option<Self> {
        use ZombieKind::*;
        match kind {
            Shambler | Runner | Warrior | Brute if alien => Some(Self::Alien),
            Raptor => Some(Self::Raptor),
            Android => Some(Self::Android),
            Juggernaut => Some(Self::Juggernaut),
            Amalgam => Some(Self::Amalgam),
            Scarab => Some(Self::Scarab),
            Mantis => Some(Self::Mantis),
            _ => None,
        }
    }

    fn whole(self) -> MeshId {
        match self {
            Self::Alien => MeshId::XenomorphUnified,
            Self::Raptor => MeshId::Raptor,
            Self::Android => MeshId::Android,
            Self::Juggernaut => MeshId::Juggernaut,
            Self::Amalgam => MeshId::Amalgam,
            Self::Scarab => MeshId::Scarab,
            Self::Mantis => MeshId::Mantis,
        }
    }

    pub fn insect(self) -> bool {
        matches!(self, Self::Scarab | Self::Mantis)
    }

    /// Thickness over that of a person as tall as its bones.
    pub fn girth(self) -> f32 {
        match self {
            Self::Alien | Self::Android => 1.0,
            Self::Amalgam => 1.25,
            Self::Juggernaut | Self::Raptor => 1.5,
            Self::Scarab | Self::Mantis => 1.8,
        }
    }
}

/// Pieces of a creature: those of `Skeleton::moved` in their order, and the end of the tail.
pub const SLOTS: usize = 12;
pub const TAIL: usize = 2;
pub const TIP: usize = 11;

/// Where the pieces of a leg or an arm part, and which ones they are: the upper slot, or the one after it.
fn cut(at: Vec3, joint: Vec3, slot: usize, sideways: bool) -> usize {
    slot + if sideways { at.x.abs() > joint.x.abs() } else { at.y < joint.y } as usize
}

/// Slot of a triangle of `species`, from its part and its middle.
fn slot(species: Species, part: i8, at: Vec3) -> usize {
    let j = species.joints();
    // The odd parts are on the +X side, which is the left one.
    let limb = |k: usize, joint: usize| cut(at, j[joint], [3, 5, 7, 9][k], species.insect());
    match species {
        Species::Alien => match part {
            1 | 8 | 9 => 1,
            2 => limb(0, 5),
            3 => limb(1, 6),
            4 => limb(2, 9),
            5 => limb(3, 10),
            6 => TAIL,
            7 => TIP,
            _ => 0,
        },
        Species::Raptor => match part {
            1 => 1,
            2 => limb(2, 9),
            3 => limb(3, 10),
            4 => TAIL,
            5 => TIP,
            _ => 0,
        },
        Species::Android | Species::Juggernaut | Species::Amalgam => match part {
            33 => 1,
            34 => limb(0, 5),
            35 => limb(1, 6),
            36 => limb(2, 9),
            37 => limb(3, 10),
            _ => 0,
        },
        // Of the three pairs of legs, the one in the middle goes with the body. Its sides are changed: see `joints`.
        Species::Scarab | Species::Mantis => match part {
            81 => 1,
            82 => limb(1, 6),
            83 => limb(0, 5),
            86 => limb(3, 10),
            87 => limb(2, 9),
            90 => TAIL,
            _ => 0,
        },
    }
}

impl Species {
    /// Points of the ragdoll in the mesh as it is modeled: head, and right and left shoulder, hip, elbow, hand, knee
    /// and foot. Insects have the right ones on the +X side: seen so, their knees bend up, as they do.
    pub fn joints(self) -> [Vec3; 13] {
        let v = Vec3::new;
        let pairs = |head: Vec3, half: [Vec3; 6]| {
            let mut out = [head; 13];
            for (k, p) in half.into_iter().enumerate() {
                (out[1 + 2 * k], out[2 + 2 * k]) = (v(-p.x, p.y, p.z), p);
            }
            out
        };
        // Shoulder, hip, elbow, hand, knee and foot of the left side.
        match self {
            Self::Alien => pairs(v(0.0, 1.58, 0.16), [v(0.30, 1.32, 0.04), v(0.16, 0.76, -0.02), v(0.362, 1.01, -0.03), v(0.34, 0.62, 0.05), v(0.20, 0.45, 0.17), v(0.20, 0.07, -0.02)]),
            Self::Raptor => pairs(v(0.0, 1.24, 1.06), [v(0.20, 1.18, 0.60), v(0.20, 0.98, 0.0), v(0.21, 0.96, 0.70), v(0.21, 0.88, 0.88), v(0.25, 0.58, 0.22), v(0.23, 0.10, -0.04)]),
            Self::Android | Self::Juggernaut | Self::Amalgam => pairs(v(0.0, 1.74, 0.04), [v(0.27, 1.48, 0.0), v(0.11, 0.95, 0.0), v(0.29, 1.20, 0.0), v(0.29, 0.88, 0.06), v(0.12, 0.52, 0.02), v(0.12, 0.07, 0.02)]),
            Self::Scarab | Self::Mantis => {
                let leg = if self == Self::Mantis { 1.1 } else { 0.2 };
                let (knee, foot) = (|z: f32| v(-0.62 - 0.10 * leg, 0.70 + 0.34 * leg, z), |z: f32| v(-1.0 - 0.16 * leg, 0.06, z));
                pairs(v(0.0, 0.76, 0.80), [v(-0.30, 0.62, 0.42), v(-0.30, 0.62, -0.38), knee(0.62), foot(0.85), knee(-0.61), foot(-0.88)])
            }
        }
    }

    /// Root of the tail, where it bends and its end, for those that have one.
    pub fn tail(self) -> Option<[Vec3; 3]> {
        match self {
            Self::Alien => Some([Vec3::new(0.0, 0.78, -0.18), Vec3::new(0.0, 0.86, -1.15), Vec3::new(0.0, 1.15, -2.40)]),
            Self::Raptor => Some([Vec3::new(0.0, 1.02, -0.36), Vec3::new(0.0, 1.0, -1.25), Vec3::new(0.0, 0.96, -2.25)]),
            _ => None,
        }
    }

    /// Matrix of each piece of somebody who stands still, as its shader does, over its place: in the order of
    /// `Skeleton::moved`. `bent` is how crouched it is, and `quad` says that it goes on four legs.
    pub fn stand(self, bent: f32, quad: bool) -> [Mat4; 11] {
        let j = self.joints();
        let turn = |at: Vec3, a: f32| Mat4::from_translation(at) * Mat4::from_quat(Quat::from_rotation_x(a)) * Mat4::from_translation(-at);
        let mid = |a: usize, b: usize| (j[a] + j[b]) * 0.5;
        let (lean, head, arm, fore) = match self {
            Self::Alien if quad => (1.18, -0.82, -1.18, 0.0),
            Self::Alien => (0.24, -0.14, -0.85, 0.0),
            Self::Android | Self::Juggernaut | Self::Amalgam => (0.07, 0.0, 0.0, -0.38),
            _ => (0.0, 0.0, 0.0, 0.0),
        };
        // Whoever gets up has the knees bent.
        let (knee, down) = if self.insect() { (0.0, 0.25 * bent) } else { (1.1 * bent + if quad { 0.9 } else { 0.0 }, 0.28 * bent + if quad { 0.28 } else { 0.0 }) };
        let low = Mat4::from_translation(Vec3::NEG_Y * down);
        let trunk = low * turn(mid(3, 4), lean + 0.35 * bent * !self.insect() as u32 as f32);
        let neck = mid(1, 2);
        let arms = |k: usize| {
            let upper = trunk * turn(j[1 + k], arm);
            [upper, upper * turn(j[5 + k], fore)]
        };
        let legs = |k: usize| {
            let thigh = low * turn(j[3 + k], -0.55 * knee);
            [thigh, thigh * turn(j[9 + k], knee)]
        };
        let ([ru, rf], [lu, lf], [rt, rs], [lt, ls]) = (arms(0), arms(1), legs(0), legs(1));
        // The tail stays level whatever the trunk does.
        let pelvis = match self.tail() {
            Some([root, ..]) => Mat4::from_translation(trunk.transform_point3(root) - root),
            None => trunk,
        };
        [trunk, trunk * turn(neck, head), pelvis, ru, rf, lu, lf, rt, rs, lt, ls]
    }
}

pub fn count() -> usize {
    Species::ALL.len() * SLOTS
}

/// Mesh of a piece. Those of a creature without it are empty.
pub fn mesh(species: Species, slot: usize) -> MeshIndex {
    MeshIndex(kits::first() + kits::count() + species as usize * SLOTS + slot)
}

/// The pieces that `species` has, by bits.
pub fn has(species: Species) -> u16 {
    match species {
        Species::Alien => 0xFFF,
        Species::Raptor => 0b1111_1000_0111,
        Species::Android | Species::Juggernaut | Species::Amalgam => 0b0111_1111_1011,
        Species::Scarab | Species::Mantis => 0b0111_1111_1111,
    }
}

pub fn piece(k: usize) -> MeshData {
    let (species, n) = (Species::ALL[k / SLOTS], k % SLOTS);
    let whole = if species == Species::Alien { super::creatures::alien(false) } else { build(species.whole() as usize) };
    if has(species) >> n & 1 == 0 {
        // Nobody draws it, but every slot of the renderer holds something.
        return gore::cut(&whole, |i, _| i == 0);
    }
    gore::cut(&whole, |_, t| {
        let at = t.iter().map(|v| Vec3::from_array(v.position)).sum::<Vec3>() / 3.0;
        slot(species, t[0].normal[3], at) == n
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All the pieces of a creature are all of it, and each one is around the joints that it hangs from.
    #[test]
    fn the_pieces_of_a_creature_are_all_of_it() {
        for species in Species::ALL {
            let whole = if species == Species::Alien { super::super::creatures::alien(false) } else { build(species.whole() as usize) };
            let mut left = whole.indices.len();
            let j = species.joints();
            for n in (0..SLOTS).filter(|n| has(species) >> n & 1 != 0) {
                let m = piece(species as usize * SLOTS + n);
                assert!(m.indices.len() > 30, "{species:?} {n}: {} triangles", m.indices.len() / 3);
                left -= m.indices.len();
                let joint = match n {
                    3 | 4 => j[5],
                    5 | 6 => j[6],
                    7 | 8 => j[9],
                    9 | 10 => j[10],
                    _ => continue,
                };
                let near = m.vertices.iter().map(|v| Vec3::from_array(v.position).distance(joint)).fold(f32::MAX, f32::min);
                assert!(near < 0.16, "{species:?} {n} begins at {near} m of its joint");
            }
            assert_eq!(left, 0, "{species:?}");
        }
    }

    #[test]
    fn they_stand_on_the_ground() {
        for species in Species::ALL {
            for (bent, quad) in [(0.0, false), (1.0, false), (0.0, species == Species::Alien)] {
                let (bones, j) = (species.stand(bent, quad), species.joints());
                let foot = bones[8].transform_point3(j[11]);
                assert!((-0.35..0.35).contains(&foot.y), "{species:?} {bent} {quad}: a foot at {foot}");
                assert!(bones[4].transform_point3(j[5]).distance(bones[3].transform_point3(j[5])) < 1e-4);
            }
        }
    }
}
