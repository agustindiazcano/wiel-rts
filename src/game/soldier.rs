//! Articulated marine shared by the player, the allied squad and the first-person arms.
//! Feet are auto-grounded, and both hands are solved onto the weapon with two-bone IK.

use glam::{Mat3, Mat4, Quat, Vec3};

use wiel_engine::characters::{Frame, BONES};
use crate::game::models::soldier::{BOOT, FOREARM, PALM, SHIN, THIGH, UPPER_ARM};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;
use crate::game::allies::Role;
use crate::game::ids::MeshId;
use crate::game::content::CharacterId;
use crate::game::clip::{self, Moves, Stance};
use crate::game::player::Stance as Posture;
use crate::game::{legs, tape};
use crate::game::weapons::{Detail, WeaponKind};

pub(super) const HIP_HEIGHT: f32 = THIGH + SHIN + BOOT;
/// Bladed stance: the support (left, +X) shoulder leads.
const TORSO_YAW: f32 = -0.42;
/// Joint offsets of the procedural soldier; textured characters bring their own.
pub(super) const FRAME: Frame = Frame { shoulder: Vec3::new(0.200, 0.435, -0.005), neck: Vec3::new(0.0, 0.565, 0.010) };
const CULL_RADIUS: f32 = 1.35;

/// Biological/voice gender of a human unit (used for outfits, names and voice pitch).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Gender {
    #[default]
    Male,
    Female,
}

/// Which set of body meshes a soldier wears. All outfits share one skeleton.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Outfit {
    Marine,
    /// Female marine in olive/camo uniform.
    MarineF,
    /// Police tactical officer in navy uniform.
    Officer,
    /// Female tactical police officer.
    OfficerF,
    /// Female combat medic.
    MedicF,
    // Civilians of the refinery.
    ScientistM,
    ScientistF,
    Worker,
    /// Enemy soldier in olive drab.
    Garrison,
    /// American infantry of 1944.
    Gi,
    /// German infantry of 1944.
    Wehrmacht,
    /// Marine in desert camouflage.
    MarineDesert,
    /// Police officer in her shirt and cap.
    Policewoman,
    /// Marine in woodland camouflage made with the studio.
    StudioMarine,
    /// Police officer with short sleeves made with the studio.
    StudioPolice,
    // The new marines (`tools/blender-lab/marines.py`): light, medium and heavy.
    ScoutM,
    RiflemanM,
    BreacherM,
    ScoutF,
    RiflemanF,
    BreacherF,
    // The same six with skin of another tone.
    ScoutM2,
    RiflemanM2,
    BreacherM2,
    ScoutF2,
    RiflemanF2,
    BreacherF2,
}

impl Outfit {
    pub const ALL: [Self; 27] = [
        Self::Officer,
        Self::OfficerF,
        Self::Marine,
        Self::MarineF,
        Self::MedicF,
        Self::Garrison,
        Self::Gi,
        Self::Wehrmacht,
        Self::ScientistM,
        Self::ScientistF,
        Self::Worker,
        Self::MarineDesert,
        Self::Policewoman,
        Self::StudioMarine,
        Self::StudioPolice,
        Self::ScoutM,
        Self::RiflemanM,
        Self::BreacherM,
        Self::ScoutF,
        Self::RiflemanF,
        Self::BreacherF,
        Self::ScoutM2,
        Self::RiflemanM2,
        Self::BreacherM2,
        Self::ScoutF2,
        Self::RiflemanF2,
        Self::BreacherF2,
    ];

    /// The new marines: three builds of the men, three of the women, and the same with another tone of skin.
    const RECRUITS: [Self; 12] = [
        Self::ScoutM,
        Self::RiflemanM,
        Self::BreacherM,
        Self::ScoutF,
        Self::RiflemanF,
        Self::BreacherF,
        Self::ScoutM2,
        Self::RiflemanM2,
        Self::BreacherM2,
        Self::ScoutF2,
        Self::RiflemanF2,
        Self::BreacherF2,
    ];

    /// New marine for somebody with this work. `seed` chooses among those that fit.
    pub fn recruit(gender: Gender, role: Role, seed: usize) -> Self {
        let build = match role {
            Role::Medic | Role::Smg => 0,
            Role::Rifleman => 1,
            Role::Gunner => 2,
        };
        Self::RECRUITS[seed % 2 * 6 + if gender == Gender::Female { 3 } else { 0 } + build]
    }

    pub fn is_recruit(self) -> bool {
        Self::RECRUITS.contains(&self)
    }

    /// `outfit recruit NUMBER` of the console, from 1 to 12.
    pub fn recruit_at(number: usize) -> Option<Self> {
        Self::RECRUITS.get(number.wrapping_sub(1)).copied()
    }

    /// Its joints as they are drawn now: with textures or without them.
    pub fn frame(self, renderer: &Renderer) -> Frame {
        renderer.character_frame(self.character()).unwrap_or(FRAME)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Officer => "TACTICAL OFFICER (M)",
            Self::OfficerF => "TACTICAL OFFICER (F)",
            Self::Marine => "MARINE (M)",
            Self::MarineF => "MARINE (F)",
            Self::MedicF => "COMBAT MEDIC (F)",
            Self::Garrison => "GARRISON TROOPER",
            Self::Gi => "1944 US INFANTRY (GI)",
            Self::Wehrmacht => "1944 WEHRMACHT",
            Self::ScientistM => "COLONY SCIENTIST (M)",
            Self::ScientistF => "COLONY SCIENTIST (F)",
            Self::Worker => "COLONY ENGINEER",
            Self::MarineDesert => "DESERT MARINE (M)",
            Self::Policewoman => "POLICE OFFICER (F)",
            Self::StudioMarine => "WOODLAND MARINE (M)",
            Self::StudioPolice => "POLICE OFFICER (M)",
            Self::ScoutM | Self::ScoutM2 => "SCOUT (M)",
            Self::RiflemanM | Self::RiflemanM2 => "RIFLEMAN (M)",
            Self::BreacherM | Self::BreacherM2 => "BREACHER (M)",
            Self::ScoutF | Self::ScoutF2 => "SCOUT (F)",
            Self::RiflemanF | Self::RiflemanF2 => "RIFLEMAN (F)",
            Self::BreacherF | Self::BreacherF2 => "BREACHER (F)",
        }
    }

    pub fn gender(self) -> Gender {
        match self {
            Self::MarineF | Self::OfficerF | Self::MedicF | Self::ScientistF | Self::Policewoman => Gender::Female,
            Self::ScoutF | Self::RiflemanF | Self::BreacherF | Self::ScoutF2 | Self::RiflemanF2 | Self::BreacherF2 => Gender::Female,
            _ => Gender::Male,
        }
    }

    /// Textured model of this outfit.
    fn character(self) -> CharacterId {
        match self {
            Self::Marine => CharacterId::Marine,
            Self::MarineF => CharacterId::MarineF,
            Self::Officer => CharacterId::Officer,
            Self::OfficerF => CharacterId::OfficerF,
            Self::MedicF => CharacterId::MedicF,
            Self::ScientistM => CharacterId::ScientistM,
            Self::ScientistF => CharacterId::ScientistF,
            Self::Worker => CharacterId::Worker,
            Self::Garrison => CharacterId::Garrison,
            Self::Gi => CharacterId::Gi,
            Self::Wehrmacht => CharacterId::Wehrmacht,
            Self::MarineDesert => CharacterId::MarineDesert,
            Self::Policewoman => CharacterId::Policewoman,
            Self::StudioMarine => CharacterId::StudioMarine,
            Self::StudioPolice => CharacterId::StudioPolice,
            Self::ScoutM => CharacterId::ScoutM,
            Self::RiflemanM => CharacterId::RiflemanM,
            Self::BreacherM => CharacterId::BreacherM,
            Self::ScoutF => CharacterId::ScoutF,
            Self::RiflemanF => CharacterId::RiflemanF,
            Self::BreacherF => CharacterId::BreacherF,
            Self::ScoutM2 => CharacterId::ScoutM2,
            Self::RiflemanM2 => CharacterId::RiflemanM2,
            Self::BreacherM2 => CharacterId::BreacherM2,
            Self::ScoutF2 => CharacterId::ScoutF2,
            Self::RiflemanF2 => CharacterId::RiflemanF2,
            Self::BreacherF2 => CharacterId::BreacherF2,
        }
    }

    /// Helmet and webbing worn over the uniform.
    fn kit(self) -> Option<[MeshId; 2]> {
        match self {
            Self::Gi => Some([MeshId::HelmetM1, MeshId::KitGi]),
            Self::Wehrmacht => Some([MeshId::HelmetStahl, MeshId::KitWehrmacht]),
            _ => None,
        }
    }

    /// Body, face and helmet.
    pub fn torso(self) -> [MeshId; 3] {
        match self {
            // Their helmet comes with the rest of the kit.
            Self::Gi | Self::Wehrmacht => [MeshId::HumanoidBody, MeshId::HumanoidFace, MeshId::HumanoidFace],
            Self::Officer => [MeshId::OfficerBody, MeshId::OfficerFace, MeshId::OfficerHelmet],
            // Civilians only have textured models: without BC textures they borrow the marine.
            _ => [MeshId::HumanoidBody, MeshId::HumanoidFace, MeshId::HumanoidHead],
        }
    }

    /// Left thigh, left shin, right thigh, right shin.
    pub fn legs(self) -> [MeshId; 4] {
        match self {
            Self::Officer => [MeshId::OfficerThighL, MeshId::OfficerShin, MeshId::OfficerThighR, MeshId::OfficerShin],
            _ => [MeshId::HumanoidThigh, MeshId::HumanoidShin, MeshId::HumanoidThigh, MeshId::HumanoidShin],
        }
    }

    /// Right upper arm, right forearm, left upper arm, left forearm.
    pub fn arms(self) -> [MeshId; 4] {
        match self {
            Self::Officer => [MeshId::OfficerUpperArmR, MeshId::OfficerForearmR, MeshId::OfficerUpperArmL, MeshId::OfficerForearmL],
            _ => [MeshId::HumanoidUpperArm, MeshId::HumanoidForearmR, MeshId::HumanoidUpperArm, MeshId::HumanoidForearm],
        }
    }

    /// Weapon model: the officer carries a black carbine as the assault rifle.
    pub fn weapon(self, weapon: WeaponKind) -> MeshId {
        match (self, weapon) {
            (Self::Officer | Self::OfficerF, WeaponKind::AssaultRifle) => MeshId::WeaponCarbine,
            _ => weapon.mesh(),
        }
    }

    /// Same as `arms`, with open hands where the outfit has them.
    fn bind_arms(self) -> [MeshId; 4] {
        match self {
            Self::Officer => [MeshId::OfficerUpperArmR, MeshId::OfficerForearmOpenR, MeshId::OfficerUpperArmL, MeshId::OfficerForearmOpenL],
            _ => self.arms(),
        }
    }
}

/// Shows somebody who was just posed to the recorder of `tape.rs`. Whoever is drawn `height` times as
/// tall is recorded with the size of everybody else, in a world that is smaller by as much.
fn film(p: &SoldierPose, s: &Skeleton, height: f32) {
    if !tape::on() {
        return;
    }
    tape::offer(p.ground, || {
        // Hands that let go of the weapon are not measured.
        let holds = p.shows_weapon() && p.haul.is_none() && p.offhand.is_none() && p.reload == 0.0;
        let at = |v: Vec3| s.weapon.transform_point3(v);
        let grips = holds.then(|| [at(RIGHT_GRIP), at(Vec3::from_array(p.weapon.support_local()))]);
        let ground = p.ground / height;
        let bones = s.palette().map(|m| Mat4::from_translation(ground - p.ground) * m);
        tape::Shot { ground, yaw: p.yaw, bones, grips: grips.map(|g| g.map(|v| v + ground - p.ground)) }
    });
}

/// Moves of the left hand.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Offhand {
    /// Slash that ends in a push.
    Knife,
    /// Throws a grenade, whatever its model.
    Throw(MeshId),
    /// Reaching down to scavenge supplies or handing a magazine to a teammate.
    Reach,
    /// Quick weapon swap transition.
    Swap,
}

impl Offhand {
    /// Hand position in weapon space at time `t`.
    fn path(self, t: f32) -> Vec3 {
        let s = t * t * (3.0 - 2.0 * t);
        match self {
            Self::Knife => Vec3::new(0.36, 0.12, 0.26).lerp(Vec3::new(-0.04, 0.10, 0.62), s),
            Self::Throw(_) => Vec3::new(0.30, 0.34, -0.12).lerp(Vec3::new(0.06, 0.20, 0.56), t * t),
            Self::Reach => Vec3::new(0.24, -0.05, 0.12).lerp(Vec3::new(0.08, -0.28, 0.58), (t * std::f32::consts::PI).sin().max(0.0)),
            Self::Swap => Vec3::new(0.18, -0.18, 0.05).lerp(Vec3::new(0.02, -0.04, 0.24), s),
        }
    }
}

/// What the arms are busy with, or who is carried.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Hauling {
    /// Both hands on a box in front, at this height over the feet. No weapon in sight.
    Load(f32),
    /// The left hand behind, on the vest of somebody that it drags.
    Drag,
    /// Somebody over the left shoulder, held by the legs.
    Shoulder,
    /// Limp over a shoulder: `ground` is the point that holds the hips, and `yaw` that of the carrier.
    Slung,
    /// Knocked flat on their back by a pouncing predator (0..1 blend), pushing upward defensively.
    Pinned(f32),
}

/// Where the hips of somebody slung rest, seen from the feet of the carrier.
const SHOULDER: Vec3 = Vec3::new(0.21, 1.56, -0.04);

/// The point that holds somebody over the shoulder of a carrier.
pub fn shoulder_of(feet: Vec3, yaw: f32) -> Vec3 {
    feet + Quat::from_rotation_y(yaw) * SHOULDER
}

/// Everything needed to pose one soldier for one frame (all angles in radians).
pub struct SoldierPose {
    pub ground: Vec3,
    pub yaw: f32,
    /// 0 idle, 1 full run.
    pub stride: f32,
    pub phase: f32,
    /// Travel direction relative to `yaw`: 0 forward, PI backpedal.
    pub move_angle: f32,
    pub lean: f32,
    pub recoil: f32,
    /// 0 when not reloading, else progress in (0, 1).
    pub reload: f32,
    pub death: f32,
    pub weapon: WeaponKind,
    /// Empty hands: 0 relaxed at the sides, 1 raised in panic.
    pub unarmed: Option<f32>,
    /// On a bench at `ground`, legs hanging. With empty hands, astride a motorcycle and holding its bar.
    pub seated: bool,
    /// 0 standing, 1 on one knee.
    pub crouch: f32,
    /// 0 standing, 1 lying on the belly.
    pub prone: f32,
    /// 0 from the hip, 1 aiming down the sights.
    pub sights: f32,
    /// Leaning out to a side: 1 all the way to the right, -1 to the left.
    pub tilt: f32,
    /// What the left hand does away from the weapon, and how far along it is (0 to 1).
    pub offhand: Option<(Offhand, f32)>,
    pub haul: Option<Hauling>,
    pub outfit: Outfit,
    pub tint: [f32; 4],
}

impl SoldierPose {
    fn shows_weapon(&self) -> bool {
        self.unarmed.is_none() && !matches!(self.haul, Some(Hauling::Load(_) | Hauling::Slung | Hauling::Pinned(_)))
    }
}

/// Weapon grip position relative to the soldier's ground point, before yaw.
fn grip_local(weapon: WeaponKind) -> Vec3 {
    match weapon {
        w if w.is_handgun() => Vec3::new(-0.055, 1.445, 0.45),
        WeaponKind::Flamethrower | WeaponKind::M249 | WeaponKind::Gatling | WeaponKind::SmartGun | WeaponKind::Bar | WeaponKind::Mg42 => Vec3::new(-0.135, 1.265, 0.26),
        // The tube rests on the shoulder
        WeaponKind::MissileLauncher | WeaponKind::Bazooka => Vec3::new(-0.185, 1.335, 0.23),
        _ => Vec3::new(-0.105, 1.385, 0.285),
    }
}

/// Where the right palm presses the grip, seen from the weapon.
const RIGHT_GRIP: Vec3 = Vec3::new(-0.012, -0.040, -0.026);

/// How far the weapon comes down with a knee on the ground, and its height lying down.
const KNEEL_DROP: f32 = 0.39;
const PRONE_GRIP: f32 = 0.30;

/// World-space muzzle of the idle aiming pose; the origin of tracers and hit tests.
pub fn muzzle_world(ground: Vec3, yaw: f32, weapon: WeaponKind) -> Vec3 {
    low_muzzle(ground, yaw, weapon, 0.0, 0.0)
}

/// `muzzle_world` of a soldier who kneels or lies down.
pub fn low_muzzle(ground: Vec3, yaw: f32, weapon: WeaponKind, crouch: f32, prone: f32) -> Vec3 {
    let [y, z] = weapon.muzzle_local();
    let mut grip = grip_local(weapon) - Vec3::Y * KNEEL_DROP * crouch;
    grip.y += (PRONE_GRIP - grip.y) * prone;
    ground + Quat::from_rotation_y(yaw) * (grip + Vec3::new(0.0, y, z))
}

/// Radians that the legs and the trunk tip when leaning all the way.
const LEGS_TIP: f32 = 0.13;
const TRUNK_TIP: f32 = 0.40;

/// `low_muzzle` of somebody who leans to a side.
pub fn leaning_muzzle(ground: Vec3, yaw: f32, weapon: WeaponKind, crouch: f32, prone: f32, tilt: f32) -> Vec3 {
    let tilt = tilt * (1.0 - prone);
    let at = Quat::from_rotation_y(yaw).inverse() * (low_muzzle(ground, yaw, weapon, crouch, prone) - ground);
    let waist = Vec3::Y * (HIP_HEIGHT - 0.43 * crouch);
    let at = waist + Quat::from_rotation_z(TRUNK_TIP * tilt) * (at - waist);
    ground + Quat::from_rotation_y(yaw) * Quat::from_rotation_z(LEGS_TIP * tilt) * at
}

/// Two-bone IK: elbow position for a chain `a -> elbow -> target`, bending toward `pole`.
/// Targets farther than `longest` are pulled back onto that sphere (returned as second value).
pub(super) fn solve_two_bone(a: Vec3, target: Vec3, l1: f32, l2: f32, pole: Vec3, longest: f32) -> (Vec3, Vec3) {
    let to = target - a;
    let dir = to.normalize_or(Vec3::Z);
    let d = to.length().clamp((l1 - l2).abs() + 0.01, longest);
    let along = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let height = (l1 * l1 - along * along).max(0.0).sqrt();
    let bend = (pole - dir * pole.dot(dir)).normalize_or(Vec3::NEG_Y);
    (a + dir * along + bend * height, a + dir * d)
}

/// Rotation whose -Y axis runs along `dir` and whose +Z axis leans toward `face`.
fn limb_basis(dir: Vec3, face: Vec3) -> Mat3 {
    let y = -dir.normalize_or(Vec3::NEG_Y);
    let z = (face - y * face.dot(y)).normalize_or(y.any_orthonormal_vector());
    Mat3::from_cols(y.cross(z), y, z)
}

pub(super) fn limb(origin: Vec3, dir: Vec3, face: Vec3) -> Mat4 {
    Mat4::from_translation(origin) * Mat4::from_mat3(limb_basis(dir, face))
}

/// Upper arm and forearm matrices reaching from `shoulder` to a palm contact point.
/// `palm` is the direction the palm presses toward. The third matrix is the forearm before its
/// wrist twist, aligned with the elbow hinge.
pub(super) fn arm(shoulder: Vec3, contact: Vec3, palm: Vec3, pole: Vec3) -> [Mat4; 3] {
    let longest = UPPER_ARM + FOREARM + PALM - 0.002;
    let solve = |under: Vec3| solve_two_bone(shoulder, contact - under * 0.030, UPPER_ARM, FOREARM + PALM, pole, longest);
    // The palm is square to the forearm, which is only known after solving it: each time gets closer.
    let (mut elbow, mut hand) = solve(palm);
    for _ in 0..2 {
        let along = (hand - elbow).normalize_or(Vec3::NEG_Y);
        (elbow, hand) = solve((palm - along * palm.dot(along)).normalize_or(palm));
    }
    [limb(shoulder, elbow - shoulder, pole), limb(elbow, hand - elbow, palm), limb(elbow, hand - elbow, pole)]
}

/// Both arms gripping a weapon: `[right upper, right fore, left upper, left fore]`, plus the
/// right and left elbow hinges.
fn arms(weapon_mat: &Mat4, weapon: WeaponKind, reload: f32, offhand: Option<(Offhand, f32)>, right_shoulder: Vec3, left_shoulder: Vec3, pump_z: f32) -> ([Mat4; 4], [Mat4; 2]) {
    let at = |p: Vec3| weapon_mat.transform_point3(p);
    let dir = |d: Vec3| weapon_mat.transform_vector3(d).normalize_or(d);
    // Right palm presses the grip from -X; the left cups the handguard from below.
    let [ru, rf, rh] = arm(right_shoulder, at(RIGHT_GRIP), dir(Vec3::X), dir(Vec3::new(-0.75, -1.0, -0.15)));
    let rel = crate::game::weapon_anim::reload_pose(weapon, reload);
    let mut left = rel.left_hand + Vec3::new(0.0, 0.0, if reload <= 0.001 { pump_z } else { 0.0 });
    if let Some((what, t)) = offhand {
        left = left.lerp(what.path(t), (t * std::f32::consts::PI).sin().max(0.0).sqrt());
    }
    let [lu, lf, lh] = arm(left_shoulder, at(left), dir(rel.left_palm.normalize_or(Vec3::Y)), dir(Vec3::new(0.70, -1.0, 0.0)));
    ([ru, rf, lu, lf], [rh, lh])
}

/// Arms without a weapon, in the same order as `arms`: they swing against the legs, or cover the head.
fn empty_arms(body: &Mat4, panic: f32, phase: f32, stride: f32, right_shoulder: Vec3, left_shoulder: Vec3) -> ([Mat4; 4], [Mat4; 2]) {
    let side = |s: f32, shoulder: Vec3| {
        let swing = -(phase.sin() * s) * 0.24 * stride;
        let hang = Vec3::new(s * 0.27, -0.06 + swing.abs() * 0.25, 0.05 + swing);
        let cover = Vec3::new(s * 0.13, 0.72 + 0.03 * (phase * 2.0 + s).sin(), 0.12);
        let at = body.transform_point3(hang.lerp(cover, panic));
        let palm = body.transform_vector3(Vec3::new(-s, 0.0, 0.0).lerp(Vec3::new(-s * 0.5, 0.2, -1.0), panic)).normalize_or(Vec3::X);
        let pole = body.transform_vector3(Vec3::new(s * (0.25 + panic), -0.3, -1.0 + 1.4 * panic)).normalize_or(Vec3::NEG_Z);
        arm(shoulder, at, palm, pole)
    };
    let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0, right_shoulder), side(1.0, left_shoulder));
    ([ru, rf, lu, lf], [rh, lh])
}

/// Which way the hips look: toward the travel (`travel` from the front, up to a right angle).
pub(super) fn hip_yaw(p: &SoldierPose, travel: f32, stride: f32) -> f32 {
    let gait = stride.min(1.0);
    let still = if p.unarmed.is_some() { 0.0 } else { TORSO_YAW * 0.55 * (1.0 - gait) };
    still + travel.clamp(-1.1, 1.1) * gait.max(0.85 * legs::planted(stride) * (1.0 - p.prone))
}

/// Position of the hip joint in the pelvis plane, shared with the reach preview.
pub(super) fn hip_attachment(yaw: f32, side: f32) -> Vec3 {
    Quat::from_rotation_y(yaw + side * 0.10) * Vec3::new(side * 0.098, 0.0, 0.0)
}

/// Leg chain for one side: returns thigh and shin matrices (hip-space) and the lowest sole height.
fn leg(side: f32, hip_yaw: f32, swing: f32, knee: f32) -> (Mat4, Mat4, f32) {
    let thigh = Mat4::from_rotation_y(hip_yaw + side * 0.10) * Mat4::from_translation(Vec3::new(side * 0.098, 0.0, 0.0)) * Mat4::from_rotation_z(side * 0.045) * Mat4::from_rotation_x(-swing);
    let shin = thigh * Mat4::from_translation(Vec3::new(0.0, -THIGH, 0.0)) * Mat4::from_rotation_x(knee);
    let sole = |z: f32| shin.transform_point3(Vec3::new(0.0, -(SHIN + BOOT), z)).y;
    (thigh, shin, sole(-0.07).min(sole(0.16)))
}

#[derive(Clone)]
pub struct Skeleton {
    pub weapon: Mat4,
    pub body: Mat4,
    pub head: Mat4,
    pub(super) legs: [Mat4; 4],
    arms: [Mat4; 4],
    /// Pelvis, which follows the legs instead of the torso.
    pub pelvis: Mat4,
    hinges: [Mat4; 2],
}

/// Pieces of a skeleton that move on their own in a ragdoll.
pub const PIECES: usize = 11;

impl Skeleton {
    /// Head; then right and left shoulder, hip, elbow, hand, knee and ankle: the points of a ragdoll.
    pub fn joints(&self) -> [Vec3; 13] {
        let at = |m: &Mat4, p: Vec3| m.transform_point3(p);
        let ([ru, rf, lu, lf], [lt, ls, rt, rs]) = (&self.arms, &self.legs);
        let (hand, ankle) = (Vec3::NEG_Y * (FOREARM + PALM * 0.6), Vec3::new(0.0, 0.06 - legs::SOLE, 0.03));
        let o = Vec3::ZERO;
        [at(&self.head, Vec3::new(0.0, 0.12, 0.02)), at(ru, o), at(lu, o), at(rt, o), at(lt, o), at(rf, o), at(lf, o), at(rf, hand), at(lf, hand), at(rs, o), at(ls, o), at(rs, ankle), at(ls, ankle)]
    }

    /// The same one with each piece moved: trunk, head, pelvis, right and left arm with its forearm, right and left leg with its shin.
    pub fn moved(&self, by: &[Mat4; PIECES]) -> Self {
        let [trunk, head, pelvis, ru, rf, lu, lf, rt, rs, lt, ls] = *by;
        let (arms, legs, hinges) = (&self.arms, &self.legs, &self.hinges);
        Self {
            weapon: rf * self.weapon,
            body: trunk * self.body,
            head: head * self.head,
            legs: [lt * legs[0], ls * legs[1], rt * legs[2], rs * legs[3]],
            arms: [ru * arms[0], rf * arms[1], lu * arms[2], lf * arms[3]],
            pelvis: pelvis * self.pelvis,
            hinges: [rf * hinges[0], lf * hinges[1]],
        }
    }

    /// Matrix of each piece, in the order of `moved`.
    pub fn pieces(&self) -> [Mat4; PIECES] {
        let ([lt, ls, rt, rs], [ru, rf, lu, lf]) = (self.legs, self.arms);
        [self.body, self.head, self.pelvis, ru, rf, lu, lf, rt, rs, lt, ls]
    }

    /// What the forearms hold comes `k` of the way from how `from` holds it to how `to` does.
    pub fn hold_like(&mut self, from: &Self, to: &Self, k: f32) {
        let mix = |fore: usize, a: Mat4, b: Mat4| {
            let ((sa, ra, ta), (sb, rb, tb)) = ((from.arms[fore].inverse() * a).to_scale_rotation_translation(), (to.arms[fore].inverse() * b).to_scale_rotation_translation());
            Mat4::from_scale_rotation_translation(sa.lerp(sb, k), ra.slerp(rb, k), ta.lerp(tb, k))
        };
        self.weapon = self.arms[1] * mix(1, from.weapon, to.weapon);
        self.hinges = [self.arms[1] * mix(1, from.hinges[0], to.hinges[0]), self.arms[3] * mix(3, from.hinges[1], to.hinges[1])];
    }

    /// Without the limbs of `lost` (bits of `zombie::flesh`): each one shrinks into its joint.
    fn without(mut self, lost: u8) -> Self {
        use crate::game::zombie::flesh::{HEAD, LEFT_ARM, LEFT_LEG, RIGHT_ARM, RIGHT_LEG};
        let ([_, left_shin, _, right_shin], [_, right_fore, _, left_fore]) = (&mut self.legs, &mut self.arms);
        for (bit, m) in [(LEFT_LEG, left_shin), (RIGHT_LEG, right_shin), (RIGHT_ARM, right_fore), (LEFT_ARM, left_fore), (HEAD, &mut self.head)] {
            if lost & bit != 0 {
                *m *= Mat4::from_scale(Vec3::splat(1e-3));
            }
        }
        self
    }

    /// Draws a soldier with these bones, with a weapon in the right hand or nothing.
    pub fn submit(&self, renderer: &mut Renderer, outfit: Outfit, tint: [f32; 4], weapon: Option<WeaponKind>, lost: u8) {
        if lost != 0 {
            return self.clone().without(lost).submit(renderer, outfit, tint, weapon, 0);
        }
        let center = self.pelvis.w_axis.truncate();
        if let Some(w) = weapon {
            renderer.submit(Detail::of(renderer).pick(outfit.weapon(w)), InstanceRaw::new(self.weapon, tint), center, CULL_RADIUS);
        }
        if let Some([helmet, webbing]) = outfit.kit() {
            renderer.submit(helmet, InstanceRaw::new(self.head, tint), center, CULL_RADIUS);
            renderer.submit(webbing, InstanceRaw::new(self.body, tint), center, CULL_RADIUS);
        }
        let id = outfit.character();
        if renderer.character_frame(id).is_some() {
            return renderer.submit_character(id, &self.palette(), tint, center, CULL_RADIUS);
        }
        let torso = outfit.torso().into_iter().zip([self.body, self.head, self.head]);
        for (mesh, m) in torso.chain(outfit.legs().into_iter().zip(self.legs)).chain(outfit.arms().into_iter().zip(self.arms)) {
            renderer.submit(mesh, InstanceRaw::new(m, tint), center, CULL_RADIUS);
        }
    }

    /// Matrices in the order of `characters::Bone`.
    pub fn palette(&self) -> [Mat4; BONES] {
        let ([ru, rf, lu, lf], [rh, lh], [lt, ls, rt, rs]) = (self.arms, self.hinges, self.legs);
        [self.body, self.head, self.pelvis, ru, rh, rf, lu, lh, lf, lt, ls, rt, rs]
    }
}

/// Somebody who stands with empty hands, to be knocked down.
pub fn dummy(ground: Vec3, yaw: f32, frame: &Frame) -> Skeleton {
    pose(&SoldierPose { ground, yaw, stride: 0.0, phase: 0.0, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0, weapon: WeaponKind::AssaultRifle, unarmed: Some(0.0), seated: false, crouch: 0.0, prone: 0.0, sights: 0.0, tilt: 0.0, offhand: None, haul: None, outfit: Outfit::Marine, tint: [1.0; 4] }, frame)
}

/// Hips on a shoulder, legs down in front of the carrier and the trunk and the arms down its back.
fn slung(p: &SoldierPose, frame: &Frame) -> Skeleton {
    let hips = Mat4::from_rotation_translation(Quat::from_rotation_y(p.yaw + std::f32::consts::PI) * Quat::from_rotation_x(1.52), p.ground);
    // The walk of the carrier shakes what hangs.
    let sway = p.phase.sin() * 0.06 * p.stride;
    let body = hips * Mat4::from_rotation_x(0.88 + sway);
    let (lt, ls, _) = leg(1.0, 0.0, 1.12 - sway, 0.38);
    let (rt, rs, _) = leg(-1.0, 0.0, 1.02 - sway, 0.30);
    let side = |s: f32| {
        let shoulder = body.transform_point3(Vec3::new(s * frame.shoulder.x, frame.shoulder.y, frame.shoulder.z));
        let out = body.transform_vector3(Vec3::X * s);
        arm(shoulder, shoulder + Vec3::new(0.0, -0.58, 0.0) + out * 0.05, -out, body.transform_vector3(Vec3::NEG_Z))
    };
    let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0), side(1.0));
    let head = body * Mat4::from_translation(frame.neck) * Mat4::from_rotation_x(0.35);
    Skeleton { weapon: body, body, head, legs: [hips * lt, hips * ls, hips * rt, hips * rs], arms: [ru, rf, lu, lf], pelvis: hips, hinges: [rh, lh] }
}

pub fn pose(p: &SoldierPose, frame: &Frame) -> Skeleton {
    pose_on(p, frame, &clip::stance(p))
}

/// The same with what the body does on the way (`st`), from a clip or from somebody who remembers.
pub fn pose_on(p: &SoldierPose, frame: &Frame, st: &Stance) -> Skeleton {
    if p.haul == Some(Hauling::Slung) {
        return slung(p, frame);
    }
    let alive = 1.0 - p.death;
    let stride = p.stride * alive;
    let root = Mat4::from_rotation_translation(
        Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(-p.death * std::f32::consts::FRAC_PI_2),
        p.ground + Vec3::new(0.0, p.death * 0.26, 0.0),
    );
    // Leaning, the whole body tips a little from the feet, and the trunk much more from the hips.
    let tilt = p.tilt * alive * (1.0 - p.prone);
    let root = root * Mat4::from_rotation_z(LEGS_TIP * tilt);

    // Hips turn toward the travel direction; past 90 degrees the gait plays backwards instead.
    let mut travel = (p.move_angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let mut phase = p.phase;
    if travel.abs() > std::f32::consts::FRAC_PI_2 + 0.1 {
        travel -= std::f32::consts::PI.copysign(travel);
        phase = -phase;
    }
    let gait = stride.min(1.0);
    let torso_yaw = if p.unarmed.is_some() { 0.0 } else { TORSO_YAW };
    let hip_yaw = hip_yaw(p, travel, stride);
    let grounded = if p.seated || p.haul.is_some() || p.death > 0.0 || p.prone > 0.0 { 0.0 } else { st.legs };
    let leg_yaw = hip_yaw + (st.turn - hip_yaw) * grounded;

    // Recover the heel early in the swing, then extend the shin before contact.
    let run = ((stride - 0.52) * 1.65).clamp(0.0, 1.0);
    let swing = |ph: f32| (ph.sin() * 0.56 + 0.12 + 0.15 * ph.cos().max(0.0)) * stride;
    let knee = |ph: f32| {
        let recovery = (0.95 * ph.cos() - 0.31 * ph.sin()).max(0.0);
        (0.24 + (0.64 + 0.39 * run) * recovery * recovery) * stride
    };
    // Idle: staggered fighting stance with soft knees.
    let idle = 1.0 - gait;
    let (crouch, prone) = (p.crouch * alive, p.prone);
    // Kneeling folds the left leg in front and the right one behind; crawling keeps both straight.
    let fold = |swing: f32, knee: f32, thigh: f32, bend: f32, ph: f32| {
        // Leave the one-knee pose as soon as the soldier starts a low walk.
        let step = (gait * 2.4).min(1.0);
        let low_thigh = 0.82 + ph.sin() * 0.43 * gait + ph.cos().max(0.0) * 0.24 * gait;
        let low_knee = 1.48 + ph.cos().max(0.0) * 0.48 * gait;
        let rest = thigh + 0.5 * swing;
        let s = swing + (rest + step * (low_thigh - rest) - swing) * crouch;
        let rest = bend + 0.5 * knee;
        let k = knee + (rest + step * (low_knee - rest) - knee) * crouch;
        (s + (ph.sin() * 0.20 * stride - s) * prone, k + (0.08 + 0.25 * ph.cos().max(0.0) * stride - k) * prone)
    };
    let other = phase + std::f32::consts::PI;
    let (l_swing, l_knee) = fold(swing(phase) + 0.30 * idle, knee(phase) + 0.26 * idle, 1.40, 1.47, phase);
    let (r_swing, r_knee) = fold(swing(other) - 0.14 * idle, knee(other) + 0.12 * idle, 0.02, 1.54, other);
    let (lt, ls, l_low) = leg(1.0, leg_yaw * (1.0 - prone), l_swing, l_knee);
    let (rt, rs, r_low) = leg(-1.0, leg_yaw * (1.0 - prone), r_swing, r_knee);
    let (mut lt, mut ls, mut rt, mut rs) = (lt, ls, rt, rs);
    let mut hip_y = (-l_low.min(r_low)).clamp(0.60 - 0.18 * crouch, HIP_HEIGHT + 0.06);
    let pinned = match p.haul {
        Some(Hauling::Pinned(k)) => k.clamp(0.0, 1.0),
        _ => 0.0,
    };
    if p.seated {
        (lt, ls, _) = leg(1.0, 0.0, 1.42, 1.25);
        (rt, rs, _) = leg(-1.0, 0.0, 1.50, 1.38);
        hip_y = 0.13;
    }
    // On the way the feet stay where they step; standing still, lying down or dead the legs are those above.
    let on_foot = if p.seated || pinned > 0.0 { 0.0 } else { st.legs * alive * (1.0 - prone) };
    let sway_x = Vec3::new(st.hips.x, 0.0, st.hips.z) * on_foot;
    if on_foot > 0.0 {
        let hip_was = hip_y;
        hip_y += (st.hips.y - hip_y) * on_foot;
        // A leg that does not reach its foot on the ground brings the hips down
        let mut lowest = hip_y;
        for (foot, thigh) in st.feet.iter().zip([&lt, &rt]) {
            let (middle, _) = legs::sole(foot.heel, Vec3::new(foot.face.sin(), 0.0, foot.face.cos()), foot.pitch);
            let aside = middle - sway_x - thigh.w_axis.truncate();
            let most = middle.y + ((legs::REACH - 0.001).powi(2) - aside.x * aside.x - aside.z * aside.z).max(0.0).sqrt() + 4.0 * foot.heel.y;
            lowest = lowest.min(most);
        }
        hip_y += (lowest - hip_y).max(-0.12) * on_foot;
        hip_y = hip_y.min(st.hip_limit);
        let plant = |foot: &clip::Foot, thigh: &mut Mat4, shin: &mut Mat4| {
            let toward = |a: f32| Vec3::new(a.sin(), 0.0, a.cos());
            let (middle, toe) = legs::sole(foot.heel, toward(foot.face), foot.pitch);
            let still = shin.transform_point3(-Vec3::Y * legs::SOLE) + Vec3::Y * hip_was;
            let toe = shin.z_axis.truncate().lerp(toe, on_foot).normalize_or(toe);
            let air = ((foot.heel.y - 0.012) / 0.035).clamp(0.0, 1.0);
            let margin = st.swing_margin * air * air * (3.0 - 2.0 * air);
            let target = still.lerp(middle, on_foot) - Vec3::Y * hip_y - sway_x;
            (*thigh, *shin) = if margin > 0.0 {
                legs::reach_with_margin(thigh.w_axis.truncate(), target, toe, toward(foot.knee), margin)
            } else {
                legs::reach(thigh.w_axis.truncate(), target, toe, toward(foot.knee))
            };
        };
        plant(&st.feet[0], &mut lt, &mut ls);
        plant(&st.feet[1], &mut rt, &mut rs);
    }
    let drop = hip_y - HIP_HEIGHT;
    // Lying down the body reaches forward from the hips, belly on the ground;
    // if pinned by a predator, knocked supine onto the back struggling upward.
    hip_y += (0.17 - hip_y) * prone.max(pinned);
    let hips = root
        * Mat4::from_translation(Vec3::new(0.0, hip_y, -0.55 * prone + 0.35 * pinned) + sway_x)
        * Mat4::from_rotation_x(1.46 * prone - 1.48 * pinned);

    let jab = p.offhand.map_or(0.0, |(_, t)| (t * std::f32::consts::PI).sin().max(0.0));
    let swap_dip = match p.offhand {
        Some((Offhand::Swap, t)) => (t * std::f32::consts::PI).sin().max(0.0),
        _ => 0.0,
    };
    let lean = p.lean + 0.07 + 0.22 * jab + 0.10 * crouch - 0.34 * prone;
    // Shoulder rotation follows the opposite leg. Brace the stock when sighted or leaning out.
    let motion = stride * (1.0 - prone) * (1.0 - pinned) * (1.0 - 0.67 * p.sights) * (1.0 - 0.55 * tilt.abs());
    let brace = alive * (1.0 - prone) * (1.0 - pinned) * (1.0 - 0.67 * p.sights) * (1.0 - 0.55 * tilt.abs());
    let trunk = Quat::IDENTITY.slerp(st.trunk, brace.clamp(0.0, 1.0));
    let roll = -phase.cos() * 0.048 * motion;
    let kick = p.recoil * alive * (1.0 - 0.26 * crouch - 0.45 * prone);
    let lean = lean - 0.037 * kick + 0.025 * run * motion + tilt.abs() * 0.045;
    let waist = Vec3::Y * hip_y;
    let bend = Mat4::from_translation(waist) * Mat4::from_rotation_z(TRUNK_TIP * tilt) * Mat4::from_translation(-waist);
    let body = hips * Mat4::from_rotation_z(TRUNK_TIP * tilt) * Mat4::from_quat(trunk) * Mat4::from_rotation_y(torso_yaw * (1.0 - prone) * (1.0 - pinned)) * Mat4::from_rotation_x(lean * 0.9 * (1.0 - pinned));
    // With free hands the whole body can be that of a clip
    let free = match p.unarmed {
        Some(panic) if p.haul.is_none() && !p.seated && p.offhand.is_none() => st.free * on_foot * (1.0 - panic.clamp(0.0, 1.0)) * (1.0 - tilt.abs()),
        _ => 0.0,
    };
    let root_turn = Quat::from_mat4(&root);
    let body = if free > 0.0 {
        let own = Quat::from_mat4(&body);
        Mat4::from_rotation_translation(own.slerp(root_turn * st.body * Quat::from_rotation_x(p.lean * 0.5), free), body.w_axis.truncate())
    } else {
        body
    };
    let neck = body.transform_point3(frame.neck);
    let long_gun = !p.weapon.is_handgun() && p.unarmed.is_none();
    let aim = if p.unarmed.is_some() { 0.0 } else { p.sights.clamp(0.0, 1.0) * alive };
    let hip = 1.0 - aim;
    let head_rot = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(-p.death * std::f32::consts::FRAC_PI_2 - pinned * 1.1 + 0.06 + p.lean * 0.3 + 0.04 * aim) * Quat::from_rotation_z(if long_gun { 0.02 + 0.10 * aim } else { 0.0 } + 0.6 * (LEGS_TIP + TRUNK_TIP) * tilt);
    let head = Mat4::from_rotation_translation(head_rot, neck);

    let k = (p.reload * std::f32::consts::PI).sin().max(0.0);
    let fall = p.death * 0.35;
    // Hip-fire carries the gun slightly lower and wider; aiming pulls it into the shoulder and sightline.
    let hip_off = if p.weapon.is_handgun() {
        Vec3::new(-0.018, -0.055, 0.020) * hip
    } else if p.weapon.is_heavy() {
        Vec3::new(-0.022, -0.045, 0.020) * hip
    } else {
        Vec3::new(-0.026, -0.068, 0.026) * hip
    };
    let grip = grip_local(p.weapon) + hip_off + Vec3::new(0.0, drop * 0.85 - p.lean * 0.10 - k * 0.06 - swap_dip * 0.24 - fall, p.lean * 0.38 - p.recoil * 0.055 - swap_dip * 0.10 - fall * 0.2);
    let grip = grip + Vec3::new(-roll * 0.36, 0.016 * phase.sin() * phase.cos() * motion, -0.022 * tilt.abs());
    let grip = grip + Vec3::Y * (PRONE_GRIP - grip.y) * prone;
    let carry = ((stride - 0.58) * 1.4).clamp(0.0, 1.0) * hip * (1.0 - prone) * (1.0 - k) * alive;
    let weapon = root * bend * Mat4::from_translation(grip)
        * Mat4::from_rotation_x(carry * (0.24 + phase.sin() * 0.045)) * Mat4::from_rotation_x(-p.recoil * 0.035 - k * 0.38 + swap_dip * 0.55 + p.death * 0.7 + 0.05 * hip * (1.0 - prone)) * Mat4::from_rotation_z(k * 0.30 - swap_dip * 0.25 + roll * 0.65 - kick * 0.018);
    let shoulder = |s: f32| body.transform_point3(Vec3::new(s * frame.shoulder.x, frame.shoulder.y, frame.shoulder.z));
    let (mut arms, mut hinges) = match p.unarmed {
        Some(_) if p.seated => {
            let grip = |s: f32| root.transform_point3(Vec3::new(s * 0.33, 0.24, 0.50));
            let dir = |d: Vec3| root.transform_vector3(d).normalize_or(d);
            let side = |s: f32| arm(shoulder(s), grip(s), dir(Vec3::NEG_Y), dir(Vec3::new(s, -0.6, -0.3)));
            let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0), side(1.0));
            ([ru, rf, lu, lf], [rh, lh])
        }
        Some(panic) => empty_arms(&body, panic * alive, phase, stride, shoulder(-1.0), shoulder(1.0)),
        None => arms(&weapon, p.weapon, p.reload, p.offhand, shoulder(-1.0), shoulder(1.0), 0.0),
    };
    if free > 0.0 {
        for k in 0..2 {
            let turn = |own: Mat4, i: usize| Quat::from_mat4(&own).slerp(root_turn * st.arms[3 * k + i], free);
            let (upper, hinge, fore) = (turn(arms[2 * k], 0), turn(hinges[k], 1), turn(arms[2 * k + 1], 2));
            let at = arms[2 * k].w_axis.truncate();
            let elbow = at - upper * Vec3::Y * UPPER_ARM;
            (arms[2 * k], hinges[k], arms[2 * k + 1]) = (Mat4::from_rotation_translation(upper, at), Mat4::from_rotation_translation(hinge, elbow), Mat4::from_rotation_translation(fore, elbow));
        }
    }
    if let Some(busy) = p.haul {
        let mut hand = |s: f32, at: Vec3, palm: Vec3, pole: Vec3| {
            let dir = |d: Vec3| root.transform_vector3(d).normalize_or(d);
            let [upper, fore, hinge] = arm(shoulder(s), root.transform_point3(at), dir(palm), dir(pole));
            let k = if s < 0.0 { 0 } else { 1 };
            (arms[2 * k], arms[2 * k + 1], hinges[k]) = (upper, fore, hinge);
        };
        match busy {
            Hauling::Load(y) => {
                for s in [-1.0, 1.0] {
                    hand(s, Vec3::new(s * 0.34, y, 0.58), Vec3::Z, Vec3::new(s, -0.6, 0.0));
                }
            }
            Hauling::Drag => hand(1.0, Vec3::new(0.24, 0.66, -0.44), Vec3::NEG_Y, Vec3::new(0.6, 0.0, -1.0)),
            Hauling::Shoulder => hand(1.0, Vec3::new(0.20, 1.20, 0.30), Vec3::NEG_Z, Vec3::new(1.0, -0.5, 0.0)),
            Hauling::Slung => {}
            Hauling::Pinned(k) if k > 0.1 => {
                // Both hands raised upward pushing defensively against the predator on top.
                let push = (p.phase * 2.5).sin() * 0.08 * k;
                for s in [-1.0, 1.0] {
                    hand(s, Vec3::new(s * 0.22, 0.62 + push * s, 0.15), Vec3::Y, Vec3::new(s, 0.2, 0.8));
                }
            }
            Hauling::Pinned(_) => {}
        }
    }
    Skeleton { weapon, body, head, legs: [hips * lt, hips * ls, hips * rt, hips * rs], arms, pelvis: hips * Mat4::from_rotation_y(hip_yaw + (st.turn - hip_yaw) * on_foot) * Mat4::from_quat(Quat::IDENTITY.slerp(st.pelvis, free)), hinges }
}

/// Unarmed T-pose for model inspection: legs straight, arms along X, palms down.
/// Returns body, head, legs and arms in the order used by `Outfit`.
fn bind_pose(ground: Vec3, yaw: f32) -> (Mat4, Mat4, [Mat4; 4], [Mat4; 4]) {
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), ground);
    let hips = root * Mat4::from_translation(Vec3::Y * HIP_HEIGHT);
    let (lt, ls, _) = leg(1.0, 0.0, 0.0, 0.0);
    let (rt, rs, _) = leg(-1.0, 0.0, 0.0, 0.0);
    let arm = |s: f32| {
        let shoulder = Vec3::new(s * FRAME.shoulder.x, FRAME.shoulder.y, FRAME.shoulder.z);
        let dir = Vec3::X * s;
        [hips * limb(shoulder, dir, Vec3::new(0.0, 0.86, -0.50)), hips * limb(shoulder + dir * UPPER_ARM, dir, Vec3::NEG_Y)]
    };
    let ([ru, rf], [lu, lf]) = (arm(-1.0), arm(1.0));
    (hips, hips * Mat4::from_translation(FRAME.neck), [hips * lt, hips * ls, hips * rt, hips * rs], [ru, rf, lu, lf])
}

pub fn submit_bind_pose(renderer: &mut Renderer, ground: Vec3, yaw: f32, outfit: Outfit, tint: [f32; 4]) {
    let id = outfit.character();
    if let Some(bones) = renderer.character_bind_pose(id) {
        let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), ground);
        return renderer.submit_character(id, &bones.map(|b| root * b), tint, ground + Vec3::new(0.0, 0.9, 0.0), CULL_RADIUS);
    }
    let (body, head, legs, arms) = bind_pose(ground, yaw);
    let center = ground + Vec3::new(0.0, 0.9, 0.0);
    let meshes = outfit.torso().into_iter().chain(outfit.legs()).chain(outfit.bind_arms());
    for (mesh, m) in meshes.zip([body, head, head].into_iter().chain(legs).chain(arms)) {
        renderer.submit(mesh, InstanceRaw::new(m, tint), center, CULL_RADIUS);
    }
}

/// Knife or grenade in the left hand; `fore` is its forearm. The grenade leaves the hand halfway.
fn held(offhand: Option<(Offhand, f32)>, fore: Mat4) -> Option<(MeshId, Mat4)> {
    let mesh = match offhand? {
        (Offhand::Knife, _) => MeshId::CombatKnife,
        (Offhand::Throw(mesh), t) if t < 0.4 => mesh,
        _ => return None,
    };
    let hand = Mat4::from_translation(Vec3::new(0.0, -(FOREARM + PALM), 0.035)) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
    Some((mesh, fore * hand))
}

/// Magazine, shell, clip, or canister visibly held in the support hand during a reload.
fn held_reload_mag(weapon: WeaponKind, reload: f32, offhand: Option<(Offhand, f32)>, fore: Mat4) -> Option<(MeshId, Mat4)> {
    if offhand.is_some() || reload <= 0.001 || reload >= 0.999 {
        return None;
    }
    let (off, rot) = crate::game::weapon_anim::reload_pose(weapon, reload).mag_in_hand?;
    let hand = Mat4::from_translation(Vec3::new(off.x, -(FOREARM + PALM) + off.y, 0.03 + off.z))
        * Mat4::from_quat(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2 + rot.x) * Quat::from_rotation_y(rot.y) * Quat::from_rotation_z(rot.z));
    Some((weapon.mag_mesh(), fore * hand))
}

/// Like `submit_soldier`, for somebody who remembers how they were moving (submits previous-frame
/// skeletal & weapon transforms for per-object velocity vectors when available).
pub fn submit_moving(renderer: &mut Renderer, p: &SoldierPose, moves: &Moves) -> Mat4 {
    submit_on_with_moves(renderer, p, &moves.stance(p), 0, (0, 0.0), Some(moves))
}

/// Poses and submits a full third-person soldier. Returns the weapon matrix for muzzle effects.
pub fn submit_soldier(renderer: &mut Renderer, p: &SoldierPose) -> Mat4 {
    submit_maimed(renderer, p, 0, (0, 0.0))
}

/// Poses a soldier with living procedural breathing, idle weight-shift and head look-at `(yaw, pitch)`,
/// submits the character + weapon, and returns the full `Skeleton` so secondary spring rigs can attach.
pub fn submit_living(renderer: &mut Renderer, p: &SoldierPose, breath_t: f32, look: glam::Vec2) -> Skeleton {
    let id = p.outfit.character();
    let textured = renderer.character_frame(id);
    let gun = Detail::of(renderer).pick(p.outfit.weapon(p.weapon));
    let frame = textured.unwrap_or(FRAME);
    let mut s = pose(p, &frame);
    film(p, &s, 1.0);
    let alive = (1.0 - p.death).clamp(0.0, 1.0);
    let idle = (1.0 - p.stride.min(1.0)) * alive * (1.0 - p.prone);
    // Ribcage breathing cycle (~0.28 Hz) + subtle idle weight-shift (~0.19 Hz).
    let breath = (breath_t * 1.75).sin();
    let shift = (breath_t * 1.15).sin();
    let chest_pitch = -0.026 * breath * alive;
    let chest_roll = 0.024 * shift * idle;
    let chest_lift = Vec3::new(0.012 * shift * idle, 0.010 * breath * alive, 0.0);
    let breath_mat = Mat4::from_translation(chest_lift) * Mat4::from_rotation_z(chest_roll) * Mat4::from_rotation_x(chest_pitch);
    s.body = s.body * breath_mat;
    // Apply smooth head look-at (yaw + pitch) plus subtle breathing nod.
    let neck_pos = s.body.transform_point3(frame.neck);
    let base_head_rot = Quat::from_mat4(&s.head);
    let look_rot = Quat::from_rotation_y(look.x * alive) * Quat::from_rotation_x(look.y * alive + 0.015 * breath * idle);
    s.head = Mat4::from_rotation_translation(look_rot * base_head_rot, neck_pos);
    // Keep weapon gently breathing with the shoulders when idle.
    s.weapon = Mat4::from_translation(chest_lift * 0.85) * s.weapon * Mat4::from_rotation_x(chest_pitch * 0.65);

    let center = p.ground + Vec3::new(0.0, 0.9, 0.0);
    if let Some((mesh, m)) = held(p.offhand, s.arms[3]) {
        renderer.submit(mesh, InstanceRaw::new(m, [1.0; 4]), center, CULL_RADIUS);
    }
    if let Some([helmet, webbing]) = p.outfit.kit() {
        renderer.submit(helmet, InstanceRaw::new(s.head, p.tint), center, CULL_RADIUS);
        renderer.submit(webbing, InstanceRaw::new(s.body, p.tint), center, CULL_RADIUS);
    }
    if textured.is_some() {
        renderer.submit_character(id, &s.palette(), p.tint, center, CULL_RADIUS);
        if p.shows_weapon() {
            renderer.submit(gun, InstanceRaw::new(s.weapon, p.tint), center, CULL_RADIUS);
        }
        return s;
    }
    let mut part = |mesh: MeshId, model: Mat4| {
        renderer.submit(mesh, InstanceRaw::new(model, p.tint), center, CULL_RADIUS);
    };
    for (mesh, m) in p.outfit.torso().into_iter().zip([s.body, s.head, s.head]) {
        part(mesh, m);
    }
    for (mesh, m) in p.outfit.legs().into_iter().zip(s.legs) {
        part(mesh, m);
    }
    for (mesh, m) in p.outfit.arms().into_iter().zip(s.arms) {
        part(mesh, m);
    }
    if p.shows_weapon() {
        part(gun, s.weapon);
    }
    s
}

/// The same bones while a blow shakes them: the head on its neck, or the trunk with the arms and the weapon on the hips.
fn struck(s: &Skeleton, yaw: f32, (mark, far): (u8, f32)) -> Skeleton {
    use crate::game::zombie::jolt::*;
    let front = Quat::from_rotation_y(yaw);
    let about = |at: Vec3, bend: f32, twist: f32, side: f32| {
        let turn = front * Quat::from_euler(glam::EulerRot::YXZ, twist * far, bend * far, side * far) * front.inverse();
        Mat4::from_translation(at) * Mat4::from_quat(turn) * Mat4::from_translation(-at)
    };
    let (bend, twist, side, nod) = match mark {
        HEAD_BACK => (-0.10, 0.0, 0.0, -0.60),
        HEAD_AHEAD => (0.12, 0.0, 0.0, 0.55),
        LEFT_BACK => (-0.18, 0.42, 0.0, 0.16),
        RIGHT_BACK => (-0.18, -0.42, 0.0, 0.16),
        AHEAD => (0.30, 0.0, 0.0, -0.20),
        LEFT_LEG => (0.22, 0.0, -0.20, 0.0),
        _ => (0.22, 0.0, 0.20, 0.0),
    };
    let trunk = about(s.pelvis.w_axis.truncate(), bend, twist, side);
    let head = trunk * about(s.head.w_axis.truncate(), nod, 0.0, 0.0);
    let still = Mat4::IDENTITY;
    s.moved(&[trunk, head, still, trunk, trunk, trunk, trunk, still, still, still, still])
}

/// Same, without the limbs of `lost` (bits of `zombie::flesh`): each one shrinks into its joint.
/// `blow` is where the last one went (`zombie::jolt`) and how far the jerk is.
pub fn submit_maimed_moving(renderer: &mut Renderer, p: &SoldierPose, lost: u8, blow: (u8, f32), moves: &Moves) -> Mat4 {
    submit_on_with_moves(renderer, p, &moves.stance(p), lost, blow, Some(moves))
}

pub fn submit_maimed(renderer: &mut Renderer, p: &SoldierPose, lost: u8, blow: (u8, f32)) -> Mat4 {
    submit_on_with_moves(renderer, p, &clip::stance(p), lost, blow, None)
}

/// The shape of a marine in one flat color that glows, the same in every mode: where somebody would be.
pub fn submit_silhouette(renderer: &mut Renderer, p: &SoldierPose) {
    let s = pose(p, &FRAME);
    let center = p.ground + Vec3::Y * 0.9;
    let marine = Outfit::Marine;
    let torso = marine.torso().into_iter().zip([s.body, s.head, s.head]);
    for (mesh, m) in torso.chain(marine.legs().into_iter().zip(s.legs)).chain(marine.arms().into_iter().zip(s.arms)) {
        renderer.submit(mesh, InstanceRaw::new(m, p.tint), center, CULL_RADIUS);
    }
    renderer.submit(Detail::of(renderer).pick(marine.weapon(p.weapon)), InstanceRaw::new(s.weapon, p.tint), center, CULL_RADIUS);
}

pub fn submit_on(renderer: &mut Renderer, p: &SoldierPose, st: &Stance, lost: u8) -> Mat4 {
    submit_on_with_moves(renderer, p, st, lost, (0, 0.0), None)
}

fn submit_on_with_moves(renderer: &mut Renderer, p: &SoldierPose, st: &Stance, lost: u8, blow: (u8, f32), moves: Option<&Moves>) -> Mat4 {
    let id = p.outfit.character();
    let textured = renderer.character_frame(id);
    let gun = Detail::of(renderer).pick(p.outfit.weapon(p.weapon));
    let mut s = pose_on(p, &textured.unwrap_or(FRAME), st);
    film(p, &s, 1.0);
    if blow.0 != 0 && blow.1 > 0.0 {
        s = struck(&s, p.yaw, blow);
    }
    if lost != 0 {
        s = s.without(lost);
    }
    let bones = s.palette();
    let prev = moves.and_then(|mv| mv.swap_prev(bones, s.weapon));
    let center = p.ground + Vec3::new(0.0, 0.9, 0.0);
    if let Some((mesh, m)) = held(p.offhand, s.arms[3]) {
        if let Some((pb, _)) = prev {
            renderer.submit_moving(mesh, InstanceRaw::new(m, [1.0; 4]), pb[8], center, CULL_RADIUS);
        } else {
            renderer.submit(mesh, InstanceRaw::new(m, [1.0; 4]), center, CULL_RADIUS);
        }
    } else if p.shows_weapon() {
        if let Some((mesh, m)) = held_reload_mag(p.weapon, p.reload, p.offhand, s.arms[3]) {
            renderer.submit(mesh, InstanceRaw::new(m, p.tint), center, CULL_RADIUS);
        }
    }
    if let Some([helmet, webbing]) = p.outfit.kit() {
        if let Some((pb, _)) = prev {
            renderer.submit_moving(helmet, InstanceRaw::new(s.head, p.tint), pb[1], center, CULL_RADIUS);
            renderer.submit_moving(webbing, InstanceRaw::new(s.body, p.tint), pb[0], center, CULL_RADIUS);
        } else {
            renderer.submit(helmet, InstanceRaw::new(s.head, p.tint), center, CULL_RADIUS);
            renderer.submit(webbing, InstanceRaw::new(s.body, p.tint), center, CULL_RADIUS);
        }
    }
    if textured.is_some() {
        if let Some((pb, prev_w)) = prev {
            renderer.submit_character_moving(id, &bones, &pb, p.tint, center, CULL_RADIUS);
            if p.shows_weapon() {
                renderer.submit_moving(gun, InstanceRaw::new(s.weapon, p.tint), prev_w, center, CULL_RADIUS);
            }
        } else {
            renderer.submit_character(id, &bones, p.tint, center, CULL_RADIUS);
            if p.shows_weapon() {
                let instance = InstanceRaw::new(s.weapon, p.tint);
                renderer.submit(gun, instance, center, CULL_RADIUS);
            }
        }
        return s.weapon;
    }
    let mut part = |mesh: MeshId, model: Mat4, prev_model: Option<Mat4>| {
        if let Some(pm) = prev_model {
            renderer.submit_moving(mesh, InstanceRaw::new(model, p.tint), pm, center, CULL_RADIUS);
        } else {
            renderer.submit(mesh, InstanceRaw::new(model, p.tint), center, CULL_RADIUS);
        }
    };
    let prev_torso = prev.map(|(pb, _)| [pb[0], pb[1], pb[1]]);
    for (k, (mesh, m)) in p.outfit.torso().into_iter().zip([s.body, s.head, s.head]).enumerate() {
        part(mesh, m, prev_torso.map(|pt| pt[k]));
    }
    let prev_legs = prev.map(|(pb, _)| [pb[9], pb[10], pb[11], pb[12]]);
    for (k, (mesh, m)) in p.outfit.legs().into_iter().zip(s.legs).enumerate() {
        part(mesh, m, prev_legs.map(|pl| pl[k]));
    }
    let prev_arms = prev.map(|(pb, _)| [pb[3], pb[5], pb[6], pb[8]]);
    for (k, (mesh, m)) in p.outfit.arms().into_iter().zip(s.arms).enumerate() {
        part(mesh, m, prev_arms.map(|pa| pa[k]));
    }
    if p.shows_weapon() {
        part(gun, s.weapon, prev.map(|(_, pw)| pw));
    }
    s.weapon
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Hair {
    None,
    Short,
    Long,
    Cap,
}

/// Looks of somebody of the city: the colors of each part and what it wears.
#[derive(Copy, Clone, Debug)]
pub struct Look {
    pub shirt: [f32; 4],
    pub trousers: [f32; 4],
    pub skin: [f32; 4],
    pub hair: [f32; 4],
    pub cut: Hair,
    pub coat: bool,
    pub sleeves: bool,
    /// 1 is as tall as a marine.
    pub height: f32,
    pub wear: Wear,
}

/// Clothes of the street, or of the beach: barefoot and with bare legs.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Wear {
    Street,
    /// Shorts, and a shirt with short sleeves.
    Tee,
    Trunks,
    /// In one piece, the color of the shirt.
    Swimsuit,
}

/// Without a vest the arms hang closer.
const PLAIN: Frame = Frame { shoulder: Vec3::new(0.176, 0.430, -0.005), ..FRAME };

/// How somebody rests with the legs ahead: sitting on the sand or lying back.
#[derive(Copy, Clone, Debug)]
pub struct Rest {
    /// Height of the hips over the ground.
    pub hip: f32,
    /// How far back the trunk tips, and the share of it that the head follows.
    pub back: f32,
    pub head: f32,
    /// Swing and bend of the left and of the right leg.
    pub legs: [[f32; 2]; 2],
    /// Left hand, seen from the ground under the hips. The right one is its mirror.
    pub hand: Vec3,
}

/// Somebody at `ground` on the way from standing (`k` = 0) to `rest` (1). `slope` is how much the ground goes down ahead.
pub fn resting(ground: Vec3, yaw: f32, slope: f32, k: f32, rest: &Rest) -> Skeleton {
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(slope * k), ground);
    let [[ls, lk], [rs, rk]] = rest.legs;
    let (lt, ls, l_low) = leg(1.0, 0.0, ls * k, lk * k);
    let (rt, rs, r_low) = leg(-1.0, 0.0, rs * k, rk * k);
    // The feet stay over the ground all the way down
    let hips = root * Mat4::from_translation(Vec3::Y * (HIP_HEIGHT + (rest.hip - HIP_HEIGHT) * k).max(-l_low.min(r_low)));
    let body = hips * Mat4::from_rotation_x(-rest.back * k);
    let head = body * Mat4::from_translation(PLAIN.neck) * Mat4::from_rotation_x(rest.back * k * (1.0 - rest.head));
    let side = |s: f32| {
        let shoulder = body.transform_point3(Vec3::new(s * PLAIN.shoulder.x, PLAIN.shoulder.y, PLAIN.shoulder.z));
        let at = Vec3::new(0.27, 0.86, 0.05).lerp(rest.hand, k);
        let dir = |d: Vec3| root.transform_vector3(d).normalize_or(d);
        arm(shoulder, root.transform_point3(Vec3::new(at.x * s, at.y, at.z)), dir(Vec3::new(-s, -k, 0.0)), dir(Vec3::new(s, 0.1, -0.7)))
    };
    let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0), side(1.0));
    Skeleton { weapon: body, body, head, legs: [hips * lt, hips * ls, hips * rt, hips * rs], arms: [ru, rf, lu, lf], pelvis: hips * Mat4::from_rotation_x(-rest.back * k * 0.5), hinges: [rh, lh] }
}

/// Somebody who swims the crawl at `surface`, a point of the surface of the water under the hips.
pub fn swimming(surface: Vec3, yaw: f32, phase: f32) -> Skeleton {
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), surface);
    let roll = 0.22 * phase.sin();
    let hips = root * Mat4::from_translation(Vec3::Y * -0.10) * Mat4::from_rotation_x(1.46);
    let kick = 0.20 * (phase * 3.0).sin();
    let (lt, ls, _) = leg(1.0, 0.0, kick, 0.16 - kick * 0.6);
    let (rt, rs, _) = leg(-1.0, 0.0, -kick, 0.16 + kick * 0.6);
    let body = hips * Mat4::from_rotation_y(roll);
    let head = body * Mat4::from_translation(PLAIN.neck) * Mat4::from_rotation_x(-0.75);
    let side = |s: f32| {
        let shoulder = body.transform_point3(Vec3::new(s * PLAIN.shoulder.x, PLAIN.shoulder.y, PLAIN.shoulder.z));
        // Ahead over the water and back under it
        let a = -phase + if s > 0.0 { 0.0 } else { std::f32::consts::PI };
        let dir = |d: Vec3| root.transform_vector3(d).normalize_or(d);
        arm(shoulder, shoulder + root.transform_vector3(Vec3::new(s * 0.08, 0.34 * a.sin(), 0.50 * a.cos())), dir(Vec3::NEG_Y), dir(Vec3::new(s, 0.7, 0.0)))
    };
    let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0), side(1.0));
    Skeleton { weapon: body, body, head, legs: [hips * lt, hips * ls, hips * rt, hips * rs], arms: [ru, rf, lu, lf], pelvis: hips, hinges: [rh, lh] }
}

/// Procedural swimming and diving skeleton for `Stance::SwimSurface` and `Stance::SwimDive`.
/// `swim_pitch` is the 3D swim velocity pitch in radians (`[-1.134, 1.134]`, positive = ascending).
pub fn pose_swim(p: &SoldierPose, frame: &Frame, stance: Posture, swim_pitch: f32) -> Skeleton {
    let alive = (1.0 - p.death).clamp(0.0, 1.0);
    let move_k = p.stride.clamp(0.0, 1.0) * alive;
    let root = Mat4::from_rotation_translation(Quat::from_rotation_y(p.yaw), p.ground);
    let dir_root = |d: Vec3| root.transform_vector3(d).normalize_or(d);

    let (hips, body, head, legs, arms, hinges) = match stance {
        Posture::SwimDive => {
            // Torso pitched along 3D swim velocity vector (horizontal FRAC_PI_2 +/- 65 deg = 1.134 rad).
            let dive_pitch = (std::f32::consts::FRAC_PI_2 - swim_pitch.clamp(-1.134, 1.134)) * alive;
            let hips = root * Mat4::from_translation(Vec3::new(0.0, 0.85, -0.25)) * Mat4::from_rotation_x(dive_pitch);
            let body = hips;
            let head = body * Mat4::from_translation(frame.neck) * Mat4::from_rotation_x(-0.45 * alive);

            // Synchronized breaststroke/flutter scissor kick.
            let kick_phase = p.phase + 0.6;
            let kick = kick_phase.sin() * (0.26 + 0.14 * move_k);
            let bend = 0.20 + 0.42 * (-kick_phase.cos()).max(0.0);
            let (lt, ls, _) = leg(1.0, 0.0, kick, bend + (-kick).max(0.0) * 0.35);
            let (rt, rs, _) = leg(-1.0, 0.0, -kick, bend + kick.max(0.0) * 0.35);

            // Smooth symmetric breaststroke arm pull aligned to torso trajectory.
            let reach = p.phase.cos() * 0.5 + 0.5;
            let sweep = p.phase.sin().max(0.0);
            let side = |s: f32| {
                let shoulder = body.transform_point3(Vec3::new(s * frame.shoulder.x, frame.shoulder.y, frame.shoulder.z));
                let local_hand = Vec3::new(
                    s * (0.14 + 0.38 * sweep),
                    frame.shoulder.y + 0.10 + 0.38 * reach - 0.22 * (1.0 - reach),
                    0.14 + 0.16 * reach,
                );
                let palm = body.transform_vector3(Vec3::new(-s * 0.4, -0.6, -0.7)).normalize_or(Vec3::NEG_Z);
                let pole = body.transform_vector3(Vec3::new(s, -0.2, -0.8)).normalize_or(Vec3::NEG_Z);
                arm(shoulder, body.transform_point3(local_hand), palm, pole)
            };
            let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0), side(1.0));
            (hips, body, head, [hips * lt, hips * ls, hips * rt, hips * rs], [ru, rf, lu, lf], [rh, lh])
        }
        _ => {
            // SwimSurface: ~10 deg forward when treading water, ~62 deg (55-70 deg) when moving.
            let torso_pitch = (0.175 + 0.905 * move_k) * alive;
            let roll = (p.phase.sin() * 0.24 * move_k) * alive;
            let hips = root
                * Mat4::from_translation(Vec3::new(0.0, 0.72 + 0.22 * move_k, -0.22 * move_k))
                * Mat4::from_rotation_x(torso_pitch);
            let body = hips * Mat4::from_rotation_y(roll);
            // Head stays level above the waterline regardless of torso forward pitch.
            let head_rot = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(0.06 * (1.0 - move_k) - 0.08 * move_k);
            let head = Mat4::from_rotation_translation(head_rot, body.transform_point3(frame.neck));

            // Flutter leg kick scaled by swim speed (gentle bicycle tread when stationary).
            let kick_amp = 0.18 + 0.26 * move_k;
            let kick_freq = 2.0 + 1.0 * move_k;
            let l_kick = (p.phase * kick_freq).sin() * kick_amp;
            let r_kick = -l_kick;
            let l_knee = 0.22 + 0.48 * (1.0 - move_k) + (-l_kick).max(0.0) * 0.65;
            let r_knee = 0.22 + 0.48 * (1.0 - move_k) + (-r_kick).max(0.0) * 0.65;
            let (lt, ls, _) = leg(1.0, 0.0, l_kick, l_knee);
            let (rt, rs, _) = leg(-1.0, 0.0, r_kick, r_knee);

            // Alternating freestyle sweep when moving; gentle breaststroke sculling when treading.
            let side = |s: f32| {
                let shoulder = body.transform_point3(Vec3::new(s * frame.shoulder.x, frame.shoulder.y, frame.shoulder.z));
                let a = -p.phase + if s > 0.0 { 0.0 } else { std::f32::consts::PI };
                let crawl = Vec3::new(s * (0.14 + 0.06 * a.cos().abs()), 0.30 * a.sin(), 0.48 * a.cos());
                let b = p.phase * 1.4;
                let tread = Vec3::new(s * (0.30 + 0.14 * b.sin()), -0.18 + 0.08 * b.cos(), 0.24 + 0.10 * b.cos());
                let target = shoulder + root.transform_vector3(tread.lerp(crawl, move_k));
                let pole = dir_root(Vec3::new(s, 0.45 * move_k - 0.35 * (1.0 - move_k), -0.3));
                arm(shoulder, target, dir_root(Vec3::NEG_Y), pole)
            };
            let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0), side(1.0));
            (hips, body, head, [hips * lt, hips * ls, hips * rt, hips * rs], [ru, rf, lu, lf], [rh, lh])
        }
    };

    // Weapon stowed across the back while swimming.
    let weapon = body * Mat4::from_translation(Vec3::new(0.0, 0.22, -0.20)) * Mat4::from_rotation_z(0.35);
    Skeleton { weapon, body, head, legs, arms, pelvis: hips, hinges }
}

/// Poses and submits a swimming or diving soldier with optional motion-vector history.
pub fn submit_swimming(renderer: &mut Renderer, p: &SoldierPose, stance: Posture, swim_pitch: f32, moves: Option<&Moves>) -> Mat4 {
    let id = p.outfit.character();
    let textured = renderer.character_frame(id);
    let s = pose_swim(p, &textured.unwrap_or(FRAME), stance, swim_pitch);
    film(p, &s, 1.0);
    let bones = s.palette();
    let prev = moves.and_then(|mv| mv.swap_prev(bones, s.weapon));
    let center = p.ground + Vec3::new(0.0, 0.85, 0.0);
    if let Some([helmet, webbing]) = p.outfit.kit() {
        if let Some((pb, _)) = prev {
            renderer.submit_moving(helmet, InstanceRaw::new(s.head, p.tint), pb[1], center, CULL_RADIUS);
            renderer.submit_moving(webbing, InstanceRaw::new(s.body, p.tint), pb[0], center, CULL_RADIUS);
        } else {
            renderer.submit(helmet, InstanceRaw::new(s.head, p.tint), center, CULL_RADIUS);
            renderer.submit(webbing, InstanceRaw::new(s.body, p.tint), center, CULL_RADIUS);
        }
    }
    if textured.is_some() {
        if let Some((pb, _)) = prev {
            renderer.submit_character_moving(id, &bones, &pb, p.tint, center, CULL_RADIUS);
        } else {
            renderer.submit_character(id, &bones, p.tint, center, CULL_RADIUS);
        }
        return s.weapon;
    }
    let mut part = |mesh: MeshId, model: Mat4, prev_model: Option<Mat4>| {
        if let Some(pm) = prev_model {
            renderer.submit_moving(mesh, InstanceRaw::new(model, p.tint), pm, center, CULL_RADIUS);
        } else {
            renderer.submit(mesh, InstanceRaw::new(model, p.tint), center, CULL_RADIUS);
        }
    };
    let prev_torso = prev.map(|(pb, _)| [pb[0], pb[1], pb[1]]);
    for (k, (mesh, m)) in p.outfit.torso().into_iter().zip([s.body, s.head, s.head]).enumerate() {
        part(mesh, m, prev_torso.map(|pt| pt[k]));
    }
    let prev_legs = prev.map(|(pb, _)| [pb[9], pb[10], pb[11], pb[12]]);
    for (k, (mesh, m)) in p.outfit.legs().into_iter().zip(s.legs).enumerate() {
        part(mesh, m, prev_legs.map(|pl| pl[k]));
    }
    let prev_arms = prev.map(|(pb, _)| [pb[3], pb[5], pb[6], pb[8]]);
    for (k, (mesh, m)) in p.outfit.arms().into_iter().zip(s.arms).enumerate() {
        part(mesh, m, prev_arms.map(|pa| pa[k]));
    }
    s.weapon
}

/// The bones of somebody in plain clothes.
pub fn plain(p: &SoldierPose) -> Skeleton {
    pose(p, &PLAIN)
}

/// Somebody in plain clothes, with the skeleton of a soldier.
pub fn submit_passerby(renderer: &mut Renderer, p: &SoldierPose, look: &Look) {
    let s = plain(p);
    film(p, &s, look.height);
    submit_figure(renderer, &s, p.ground, look);
}

/// The same dressed skeleton, with contact and transition memory at its own scale.
pub fn submit_passerby_moving(renderer: &mut Renderer, p: &SoldierPose, look: &Look, moves: &Moves) {
    let s = pose_on(p, &PLAIN, &moves.stance_scaled(p, look.height));
    film(p, &s, look.height);
    submit_figure(renderer, &s, p.ground, look);
}

/// The clothes and the body of `look` over the bones of somebody at `ground`.
pub fn submit_figure(renderer: &mut Renderer, s: &Skeleton, ground: Vec3, look: &Look) {
    let size = Mat4::from_translation(ground) * Mat4::from_scale(Vec3::splat(look.height)) * Mat4::from_translation(-ground);
    let center = ground + Vec3::new(0.0, 0.9, 0.0);
    let mut part = |mesh: MeshId, m: Mat4, tint: [f32; 4]| renderer.submit(mesh, InstanceRaw::new(size * m, tint), center, CULL_RADIUS);
    let bare = matches!(look.wear, Wear::Trunks | Wear::Swimsuit);
    part(if bare { MeshId::BareTorso } else if look.coat { MeshId::CivicCoat } else { MeshId::CivicTorso }, s.body, if bare { look.skin } else { look.shirt });
    if look.wear == Wear::Swimsuit {
        part(MeshId::Swimsuit, s.body, look.shirt);
    }
    // Without a shirt over them, the shorts cover the end of the trunk of whoever sits
    let pelvis = if look.wear == Wear::Trunks { s.pelvis * Mat4::from_scale_rotation_translation(Vec3::new(1.08, 1.0, 1.10), Quat::IDENTITY, Vec3::Y * -0.045) } else { s.pelvis };
    part(MeshId::CivicHips, pelvis, if look.wear == Wear::Swimsuit { look.shirt } else { look.trousers });
    part(MeshId::CivicHead, s.head, look.skin);
    match look.cut {
        Hair::None => {}
        Hair::Short => part(MeshId::CivicHairShort, s.head, look.hair),
        Hair::Long => part(MeshId::CivicHairLong, s.head, look.hair),
        Hair::Cap => part(MeshId::CivicCap, s.head, look.trousers),
    }
    for k in 0..2 {
        part(MeshId::CivicUpperArm, s.arms[2 * k], if bare { look.skin } else { look.shirt });
        part(MeshId::CivicForearm, s.arms[2 * k + 1], if look.sleeves { look.shirt } else { look.skin });
        part(MeshId::CivicHand, s.arms[2 * k + 1], look.skin);
        if look.wear == Wear::Street {
            part(MeshId::CivicThigh, s.legs[2 * k], look.trousers);
            part(MeshId::CivicShin, s.legs[2 * k + 1], look.trousers);
            continue;
        }
        part(MeshId::CivicThigh, s.legs[2 * k], look.skin);
        part(MeshId::BareShin, s.legs[2 * k + 1], look.skin);
        if look.wear != Wear::Swimsuit {
            part(MeshId::Shorts, s.legs[2 * k], look.trousers);
        }
    }
}

/// First-person arms and weapon. `view` maps (-right, up, forward) eye space to world space and
/// `weapon_local` places the weapon in that same space.
#[allow(clippy::too_many_arguments)]
pub fn submit_viewmodel(renderer: &mut Renderer, view: Mat4, weapon_local: Mat4, weapon: WeaponKind, reload: f32, pump_z: f32, offhand: Option<(Offhand, f32)>, outfit: Outfit, tint: [f32; 4]) -> Mat4 {
    let (arms, hinges) = arms(&weapon_local, weapon, reload, offhand, Vec3::new(-0.23, -0.34, 0.02), Vec3::new(0.13, -0.40, 0.14), pump_z);
    if let Some((mesh, m)) = held(offhand, arms[3]) {
        renderer.submit_uncullable(mesh, InstanceRaw::new(view * m, [1.0; 4]));
    } else if let Some((mesh, m)) = held_reload_mag(weapon, reload, offhand, arms[3]) {
        renderer.submit_uncullable(mesh, InstanceRaw::new(view * m, tint));
    }
    let id = outfit.character();
    let textured = renderer.character_frame(id).is_some();
    if textured {
        // Only arm triangles are drawn, so the torso bones can stay at the origin.
        let still = Mat4::IDENTITY;
        let s = Skeleton { weapon: still, body: still, head: still, legs: [still; 4], arms, pelvis: still, hinges };
        renderer.submit_character_arms(id, &s.palette().map(|m| view * m), tint);
    }
    for (mesh, m) in outfit.arms().into_iter().zip(arms).filter(|_| !textured) {
        renderer.submit_uncullable(mesh, InstanceRaw::new(view * m, tint));
    }
    let world = view * weapon_local;
    let gun = Detail::of(renderer).pick(outfit.weapon(weapon));
    renderer.submit_uncullable(gun, InstanceRaw::new(world, tint));
    world
}

/// First-person arms with nothing in the hands. `hands` are the palms, right and left, in the space of `view`
/// (-right, up, forward).
pub fn submit_bare_hands(renderer: &mut Renderer, view: Mat4, hands: [Vec3; 2], outfit: Outfit, tint: [f32; 4]) {
    let side = |s: f32, at: Vec3| arm(Vec3::new(s * 0.21, -0.36, 0.02), at, Vec3::new(-s * 0.55, -1.0, 0.0).normalize(), Vec3::new(s * 0.80, -1.0, -0.15));
    let ([ru, rf, rh], [lu, lf, lh]) = (side(-1.0, hands[0]), side(1.0, hands[1]));
    let arms = [ru, rf, lu, lf];
    let id = outfit.character();
    if renderer.character_frame(id).is_some() {
        let still = Mat4::IDENTITY;
        let s = Skeleton { weapon: still, body: still, head: still, legs: [still; 4], arms, pelvis: still, hinges: [rh, lh] };
        renderer.submit_character_arms(id, &s.palette().map(|m| view * m), tint);
        return;
    }
    for (mesh, m) in outfit.bind_arms().into_iter().zip(arms) {
        renderer.submit_uncullable(mesh, InstanceRaw::new(view * m, tint));
    }
}

/// Barrels of the rotary gun held at `weapon_mat`, turned by `angle`.
pub fn submit_barrels(renderer: &mut Renderer, weapon_mat: Mat4, angle: f32, fps: bool) {
    let m = weapon_mat * Mat4::from_translation(Vec3::Y * crate::game::models::heavy::BARREL_AXIS) * Mat4::from_rotation_z(angle);
    let instance = InstanceRaw::new(m, [1.0; 4]);
    if fps {
        renderer.submit_uncullable(MeshId::GatlingBarrels, instance);
    } else {
        renderer.submit(MeshId::GatlingBarrels, instance, m.w_axis.truncate(), 1.2);
    }
}

/// Multi-plane volumetric muzzle flash (central hot tongue + crossed flash-hider star petals)
/// tailored to each weapon's [`MuzzleProfile`](crate::game::weapons::MuzzleProfile).
pub fn submit_muzzle_flash(renderer: &mut Renderer, weapon_mat: Mat4, weapon: WeaponKind, strength: f32, fps: bool) {
    let k = strength.clamp(0.0, 1.0);
    if k <= 0.05 {
        return;
    }
    let p = weapon.muzzle_profile();
    let [y, z] = weapon.muzzle_local();
    let scale_k = if fps { 0.62 } else { 1.0 };
    let size = p.flash_size * scale_k * (0.45 + 0.65 * k);
    let spin = k * 5.7 + weapon.index() as f32 * 0.73;
    let origin = weapon_mat * Mat4::from_translation(Vec3::new(0.0, y, z + size * 0.45));
    let world_pos = origin.w_axis.truncate();

    // Hot white-tinted inner core + weapon-colored outer flash tongue.
    let outer = [p.core_color[0], p.core_color[1], p.core_color[2], p.core_color[3] * (0.65 + 0.35 * k)];
    let core = [
        (p.core_color[0] + 0.35).min(1.0),
        (p.core_color[1] + 0.35).min(1.0),
        (p.core_color[2] + 0.45).min(1.0),
        (p.core_color[3] + 0.65) * (0.7 + 0.3 * k),
    ];

    let mut emit = |m: Mat4, color: [f32; 4]| {
        let inst = InstanceRaw::new(m, color);
        if fps {
            renderer.submit_uncullable(MeshId::Particle, inst);
        } else {
            renderer.submit(MeshId::Particle, inst, world_pos, size * 3.0 + 0.6);
        }
    };

    // 1. Forward elongated central flash tongue.
    let tongue = origin
        * Mat4::from_translation(Vec3::new(0.0, 0.0, size * p.flash_stretch * 0.28))
        * Mat4::from_rotation_z(spin)
        * Mat4::from_scale(Vec3::new(size * 0.78, size * 0.78, size * p.flash_stretch));
    emit(tongue, outer);

    // 2. Incandescent inner core right at the muzzle crown.
    let inner = origin
        * Mat4::from_rotation_z(-spin * 0.7)
        * Mat4::from_scale(Vec3::new(size * 0.52, size * 0.52, size * (p.flash_stretch * 0.55)));
    emit(inner, core);

    // 3. Crossed transverse flash-hider star petals (orthogonal X/Y planes for 3D volume at any angle).
    if p.petal_scale > 0.1 {
        let spread = size * p.petal_scale;
        let thick = size * 0.26;
        let depth = size * 0.42;
        let p1 = origin
            * Mat4::from_rotation_z(spin)
            * Mat4::from_scale(Vec3::new(spread * 1.45, thick, depth));
        let p2 = origin
            * Mat4::from_rotation_z(spin + std::f32::consts::FRAC_PI_2)
            * Mat4::from_scale(Vec3::new(spread * 1.45, thick, depth));
        emit(p1, outer);
        emit(p2, outer);
    }
}

#[cfg(test)]
mod tests {
    use crate::game::gait;
    use super::*;

    fn test_pose(weapon: WeaponKind, stride: f32, phase: f32) -> SoldierPose {
        SoldierPose { ground: Vec3::ZERO, yaw: 0.0, stride, phase, move_angle: 0.0, lean: 0.0, recoil: 0.0, reload: 0.0, death: 0.0, weapon, unarmed: None, seated: false, crouch: 0.0, prone: 0.0, sights: 1.0, tilt: 0.0, offhand: None, haul: None, outfit: Outfit::Officer, tint: [1.0; 4] }
    }

    #[test]
    fn two_bone_ik_preserves_bone_lengths() {
        for t in [Vec3::new(0.2, 0.1, 0.4), Vec3::new(0.0, -0.05, 0.12), Vec3::new(2.0, 0.0, 0.0)] {
            let (e, h) = solve_two_bone(Vec3::ZERO, t, 0.29, 0.33, Vec3::new(-0.4, -1.0, 0.0), 0.618);
            assert!((e.length() - 0.29).abs() < 1e-3);
            assert!((h.distance(e) - 0.33).abs() < 1e-3);
        }
    }

    #[test]
    fn hands_reach_every_weapon() {
        for w in WeaponKind::ALL {
            let s = pose(&test_pose(w, 0.0, 0.0), &FRAME);
            let palm = |m: Mat4| m.transform_point3(Vec3::new(0.0, -(FOREARM + PALM), 0.030));
            let left = s.weapon.transform_point3(Vec3::from_array(w.support_local()));
            let right = s.weapon.transform_point3(Vec3::new(-0.012, -0.040, -0.026));
            assert!(palm(s.arms[1]).distance(right) < 0.03, "{w:?} right {}", palm(s.arms[1]).distance(right));
            assert!(palm(s.arms[3]).distance(left) < 0.03, "{w:?} left {}", palm(s.arms[3]).distance(left));
        }
    }

    /// The T-pose stands on the ground, spans the bone lengths and has no mirrored limbs
    /// (a negative determinant would flip the triangle winding).
    #[test]
    fn bind_pose_is_a_t_pose() {
        let (_, _, legs, arms) = bind_pose(Vec3::ZERO, 0.0);
        let sole = legs[1].transform_point3(Vec3::new(0.0, -(SHIN + BOOT), 0.0));
        assert!(sole.y.abs() < 0.01, "sole at {}", sole.y);
        for (fore, side) in [(arms[1], -1.0), (arms[3], 1.0)] {
            let palm = fore.transform_point3(Vec3::new(0.0, -(FOREARM + PALM), 0.0));
            let reach = side * (FRAME.shoulder.x + UPPER_ARM + FOREARM + PALM);
            assert!(palm.distance(Vec3::new(reach, HIP_HEIGHT + FRAME.shoulder.y, FRAME.shoulder.z)) < 1e-3);
        }
        assert!(legs.iter().chain(&arms).all(|m| m.determinant() > 0.99));
    }

    /// A walk always has a foot down. A run flies for a moment, but not much, and no sole goes under the ground.
    #[test]
    fn feet_stay_on_the_ground_through_the_gait() {
        for (speed, flies) in [(0.0, 0.02), (0.8, 0.02), (gait::WALK, 0.02), (gait::RUN, 0.13), (gait::SPRINT, 0.22)] {
            let stride = gait::stride(speed);
            let mut landed = 0;
            for i in 0..64 {
                let s = pose(&test_pose(WeaponKind::AssaultRifle, stride, i as f32 * 0.1), &FRAME);
                let sole = |m: Mat4| [legs::HEEL, legs::TOE].map(|z| m.transform_point3(Vec3::new(0.0, -legs::SOLE, z)).y).into_iter().fold(f32::MAX, f32::min);
                let low = sole(s.legs[1]).min(sole(s.legs[3]));
                assert!(low > -0.005 && low < flies, "{speed} m/s step {i}: sole at {low}");
                landed += (low < 0.005) as u32;
            }
            assert!(landed > 24, "{speed} m/s: on the ground in {landed} of 64");
        }
    }

    /// Walking anywhere while aiming ahead, whoever is planted does not move over the ground.
    #[test]
    fn planted_feet_do_not_slide() {
        for (speed, crouch) in [(gait::WALK, 0.0), (gait::CROUCH, 1.0), (gait::RUN, 0.0), (gait::SPRINT, 0.0)] {
            for way in [0.0f32, 0.8, 1.57, 2.4, 3.14, -1.0] {
                let at = |i: i32| {
                    let phase = i as f32 * 0.02;
                    let walked = phase / gait::cadence(speed);
                    let p = SoldierPose { ground: Vec3::new(way.sin(), 0.0, way.cos()) * walked, move_angle: way, crouch, ..test_pose(WeaponKind::AssaultRifle, gait::stride(speed), phase) };
                    let s = pose(&p, &FRAME);
                    [s.legs[1], s.legs[3]].map(|m| [legs::HEEL, legs::TOE].map(|z| m.transform_point3(Vec3::new(0.0, -legs::SOLE, z))))
                };
                for i in 0..314 {
                    for (a, b) in at(i).into_iter().zip(at(i + 1)) {
                        let slip = (0..2).filter(|&k| a[k].y < 0.001 && b[k].y < 0.001).map(|k| a[k].distance(b[k])).fold(f32::MAX, f32::min);
                        assert!(slip == f32::MAX || slip < 0.0015, "{speed} m/s to {way}, step {i}: {slip} m");
                    }
                }
            }
        }
    }

    #[test]
    fn low_walk_alternates_support_and_recoil_moves_the_stock() {
        let mut p = test_pose(WeaponKind::AssaultRifle, 0.55, 0.0);
        p.crouch = 1.0;
        let first = pose(&p, &FRAME);
        p.phase = std::f32::consts::PI;
        let second = pose(&p, &FRAME);
        let ankle = |m: Mat4| m.transform_point3(-Vec3::Y * SHIN).y;
        assert!(ankle(first.legs[1]) > ankle(first.legs[3]) + 0.03);
        assert!(ankle(second.legs[3]) > ankle(second.legs[1]) + 0.03);
        p.recoil = 1.0;
        let fired = pose(&p, &FRAME);
        assert!(fired.weapon.w_axis.z < second.weapon.w_axis.z - 0.04);
        assert!(fired.body.z_axis.y > second.body.z_axis.y);
    }

    #[test]
    fn muzzle_matches_idle_weapon_matrix() {
        for w in WeaponKind::ALL {
            let s = pose(&test_pose(w, 0.0, 0.0), &FRAME);
            let [y, z] = w.muzzle_local();
            assert!(s.weapon.transform_point3(Vec3::new(0.0, y, z)).distance(muzzle_world(Vec3::ZERO, 0.0, w)) < 0.08);
        }
    }

    #[test]
    fn somebody_slung_hangs_on_both_sides_of_the_shoulder() {
        for yaw in [0.0f32, 1.3] {
            let at = shoulder_of(Vec3::ZERO, yaw);
            let s = pose(&SoldierPose { ground: at, yaw, haul: Some(Hauling::Slung), ..test_pose(WeaponKind::Smg, 0.0, 0.0) }, &FRAME);
            // Seen from the carrier
            let local = |m: Mat4, p: Vec3| Quat::from_rotation_y(-yaw) * m.transform_point3(p);
            let head = local(s.head, Vec3::Y * 0.15);
            assert!(head.z < -0.3 && head.y < 1.35 && head.y > 0.5, "head at {head}");
            for shin in [s.legs[1], s.legs[3]] {
                let foot = local(shin, Vec3::new(0.0, -(SHIN + BOOT), 0.0));
                assert!(foot.z > 0.2 && foot.y < 1.1 && foot.y > 0.3, "foot at {foot}");
            }
            for fore in [s.arms[1], s.arms[3]] {
                assert!(local(fore, Vec3::new(0.0, -(FOREARM + PALM), 0.0)).y > 0.05);
            }
        }
    }

    #[test]
    fn busy_hands_reach_what_they_hold() {
        let hand = |haul, k: usize| pose(&SoldierPose { haul: Some(haul), ..test_pose(WeaponKind::AssaultRifle, 0.0, 0.0) }, &FRAME).arms[k].transform_point3(Vec3::new(0.0, -(FOREARM + PALM), 0.0));
        for k in [1, 3] {
            let at = hand(Hauling::Load(1.0), k);
            assert!(at.z > 0.4 && (at.y - 1.0).abs() < 0.12, "{at}");
        }
        assert!(hand(Hauling::Drag, 3).z < -0.2);
        let legs = hand(Hauling::Shoulder, 3);
        assert!(legs.z > 0.2 && legs.y > 1.0, "{legs}");
    }

    #[test]
    fn low_stances_keep_the_muzzle_and_the_ground() {
        for w in WeaponKind::ALL {
            for (crouch, prone, top) in [(1.0, 0.0, 1.45), (0.0, 1.0, 0.75)] {
                let s = pose(&SoldierPose { crouch, prone, ..test_pose(w, 0.0, 0.0) }, &FRAME);
                let [y, z] = w.muzzle_local();
                let muzzle = s.weapon.transform_point3(Vec3::new(0.0, y, z));
                assert!(muzzle.distance(low_muzzle(Vec3::ZERO, 0.0, w, crouch, prone)) < 0.10, "{w:?} {crouch} {prone}: {muzzle}");
                let head = s.head.transform_point3(Vec3::Y * 0.25).y;
                assert!(head < top, "head at {head}");
                for leg in s.legs {
                    assert!(leg.w_axis.y > 0.02, "joint at {}", leg.w_axis.y);
                }
            }
        }
    }

    #[test]
    fn swim_surface_and_dive_produce_valid_distinct_limbs() {
        let tread = pose_swim(&test_pose(WeaponKind::AssaultRifle, 0.0, 0.5), &FRAME, Posture::SwimSurface, 0.0);
        let surface_move = pose_swim(&test_pose(WeaponKind::AssaultRifle, 0.9, 0.5), &FRAME, Posture::SwimSurface, 0.0);
        let dive_down = pose_swim(&test_pose(WeaponKind::AssaultRifle, 0.9, 0.5), &FRAME, Posture::SwimDive, -0.75);
        let dive_up = pose_swim(&test_pose(WeaponKind::AssaultRifle, 0.9, 0.5), &FRAME, Posture::SwimDive, 0.75);

        // Every limb matrix must be a valid right-handed rigid transform (no mirroring/NaN).
        for skel in [&tread, &surface_move, &dive_down, &dive_up] {
            for m in skel.palette() {
                assert!(m.is_finite(), "non-finite bone matrix");
                assert!(m.determinant() > 0.99, "mirrored/scaled bone det={}", m.determinant());
            }
        }

        // Moving on surface pitches torso much further forward than treading water (~62 deg vs ~10 deg).
        assert!(
            surface_move.body.y_axis.z > tread.body.y_axis.z + 0.45,
            "expected moving SwimSurface torso forward pitch > treading: move={} tread={}",
            surface_move.body.y_axis.z,
            tread.body.y_axis.z
        );

        // Head stays nearly upright/level above waterline on surface even while torso pitches forward.
        assert!(surface_move.head.y_axis.y > 0.95, "head should remain level above water, got {}", surface_move.head.y_axis.y);

        // SwimDive pitches torso distinctly along 3D dive velocity (nose-down vs nose-up).
        assert!(
            dive_down.body.y_axis.y < dive_up.body.y_axis.y - 0.5,
            "expected SwimDive pitch to follow 3D velocity: down={} up={}",
            dive_down.body.y_axis.y,
            dive_up.body.y_axis.y
        );

        // SwimSurface (alternating crawl) and SwimDive (symmetric breaststroke) produce distinct arm poses.
        let r_surf = surface_move.arms[1].w_axis.truncate();
        let l_surf = surface_move.arms[3].w_axis.truncate();
        let r_dive = dive_down.arms[1].w_axis.truncate();
        let l_dive = dive_down.arms[3].w_axis.truncate();
        assert!(
            (r_surf.z - l_surf.z).abs() > 0.15,
            "expected alternating freestyle arms on surface: r={r_surf} l={l_surf}"
        );
        assert!(
            (r_dive.z - l_dive.z).abs() < 0.05,
            "expected symmetric breaststroke arms in dive: r={r_dive} l={l_dive}"
        );
        assert!(r_surf.distance(r_dive) > 0.15, "expected distinct surface vs dive arm transforms");
    }
}
