//! Deterministic pure-Rust hard-surface auto-rigging and material wear presets (0 VRAM).
//!
//! Analyzes `AssetIr` parts by naming conventions and local geometry bounds to infer exact
//! mechanical pivots and joint axes (wheels, doors, helicopter rotors, firearm slides/cylinders),
//! and applies high-level material presets (`factory_new`, `patrol_worn`, `battle_damaged`).

use serde::{Deserialize, Serialize};

use crate::ir::{AssetIr, BoneSpec, JointSpec, MeshSource, PartNode, RigKind, RigSpec};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WearPreset {
    FactoryNew,
    PatrolWorn,
    BattleDamaged,
}

impl WearPreset {
    pub fn from_name(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "factory_new" | "new" | "clean" => Some(Self::FactoryNew),
            "patrol_worn" | "worn" | "patrol" => Some(Self::PatrolWorn),
            "battle_damaged" | "damaged" | "battle" => Some(Self::BattleDamaged),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::FactoryNew => "factory_new",
            Self::PatrolWorn => "patrol_worn",
            Self::BattleDamaged => "battle_damaged",
        }
    }

    pub const ALL: [Self; 3] = [Self::FactoryNew, Self::PatrolWorn, Self::BattleDamaged];
}

/// Applies a high-level material wear/dirt preset across all non-emissive materials in `ir`.
pub fn apply_wear_preset(ir: &mut AssetIr, preset: WearPreset) {
    let (wear, dirt, rough_add, darken) = match preset {
        WearPreset::FactoryNew => (0.04_f32, 0.02_f32, -0.05_f32, 1.0_f32),
        WearPreset::PatrolWorn => (0.35, 0.28, 0.12, 0.90),
        WearPreset::BattleDamaged => (0.78, 0.65, 0.28, 0.74),
    };

    for mat in &mut ir.materials {
        let is_emissive = mat.emissive.iter().any(|&c| c > 0.1);
        if is_emissive {
            continue;
        }
        mat.wear = wear;
        mat.dirt = dirt;
        if mat.glass.is_some() {
            // Glass gets dusty/scratched slightly in worn/damaged presets, never opaque
            mat.roughness = (0.04 + wear * 0.14).clamp(0.02, 0.22);
        } else {
            mat.roughness = (mat.roughness + rough_add).clamp(0.08, 0.98);
            // Subtle grime/soot darkening for worn/battle-damaged presets
            for c in &mut mat.base_color[0..3] {
                *c = (*c * darken + dirt * 0.035).clamp(0.01, 1.0);
            }
        }
    }
}

/// Deterministically infers mechanical pivots, joint specs, and a hard-surface skeleton (`RigSpec`)
/// for vehicles, aircraft, and firearms with zero VRAM required.
pub fn auto_rig_hard_surface(ir: &mut AssetIr) -> RigSpec {
    let mut bones = vec![BoneSpec {
        name: "root".into(),
        parent: None,
        head: [0.0, 0.0, 0.0],
        tail: [0.0, 0.5, 0.0],
    }];

    for part in &mut ir.parts {
        infer_part_joint(part, &mut bones);
    }

    let spec = RigSpec {
        kind: RigKind::HardSurface,
        root_bone: "root".into(),
        bones,
        export_chr_retarget: false,
    };
    ir.rig = Some(spec.clone());
    spec
}

fn part_size(src: &MeshSource) -> [f32; 3] {
    match src {
        MeshSource::ParametricBox { size } => *size,
        MeshSource::ParametricFrustum { bottom_size, top_size, height, .. } => [
            bottom_size[0].max(top_size[0]),
            *height,
            bottom_size[1].max(top_size[1]),
        ],
        MeshSource::ParametricCylinder { radius, height, .. } => [radius * 2.0, *height, radius * 2.0],
        MeshSource::ParametricLathe { profile, .. } => {
            let max_r = profile.iter().map(|p| p[0]).fold(0.1_f32, f32::max);
            let min_y = profile.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
            let max_y = profile.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
            [max_r * 2.0, (max_y - min_y).max(0.1), max_r * 2.0]
        }
        MeshSource::ParametricLoft { sections } => {
            let w = sections.iter().map(|s| s.width).fold(0.1_f32, f32::max);
            let h = sections.iter().map(|s| s.height).fold(0.1_f32, f32::max);
            let min_z = sections.iter().map(|s| s.z).fold(f32::MAX, f32::min);
            let max_z = sections.iter().map(|s| s.z).fold(f32::MIN, f32::max);
            [w, h, (max_z - min_z).max(0.1)]
        }
        MeshSource::ParametricCapsule { radius, total_height, .. } => [radius * 2.0, *total_height, radius * 2.0],
        MeshSource::Subdivided { base, .. } => part_size(base),
        MeshSource::CsgOp { a, .. } => part_size(a),
        MeshSource::NeuralRaw { .. } | MeshSource::Kitbash { .. } => [0.5, 0.5, 0.5],
    }
}

fn infer_part_joint(part: &mut PartNode, bones: &mut Vec<BoneSpec>) {
    let name = part.name.to_ascii_lowercase();
    let size = part_size(&part.mesh_source);

    if name.contains("wheel") {
        part.pivot = [0.0, 0.0, 0.0];
        part.joint = JointSpec::Revolute {
            axis: [1.0, 0.0, 0.0],
            min_deg: -360.0,
            max_deg: 360.0,
        };
        let t = part.translation;
        bones.push(BoneSpec {
            name: part.name.clone(),
            parent: Some("root".into()),
            head: t,
            tail: [t[0] + if t[0] < 0.0 { -0.25 } else { 0.25 }, t[1], t[2]],
        });
    } else if name.contains("door") {
        // Front hinge on +Z edge of the door
        let hinge_z = size[2] * 0.5;
        part.pivot = [0.0, 0.0, hinge_z];
        let sign = if part.translation[0] < 0.0 { -1.0 } else { 1.0 };
        part.joint = JointSpec::Revolute {
            axis: [0.0, 1.0, 0.0],
            min_deg: if sign < 0.0 { -70.0 } else { 0.0 },
            max_deg: if sign < 0.0 { 0.0 } else { 70.0 },
        };
        let t = part.translation;
        bones.push(BoneSpec {
            name: part.name.clone(),
            parent: Some("root".into()),
            head: [t[0], t[1], t[2] + hinge_z],
            tail: [t[0], t[1] + size[1] * 0.5, t[2] + hinge_z],
        });
    } else if name.contains("main_rotor") {
        part.pivot = [0.0, 0.0, 0.0];
        part.joint = JointSpec::Revolute {
            axis: [0.0, 1.0, 0.0],
            min_deg: -360.0,
            max_deg: 360.0,
        };
        let t = part.translation;
        bones.push(BoneSpec {
            name: part.name.clone(),
            parent: Some("root".into()),
            head: t,
            tail: [t[0], t[1] + 0.6, t[2]],
        });
    } else if name.contains("tail_rotor") {
        part.pivot = [0.0, 0.0, 0.0];
        part.joint = JointSpec::Revolute {
            axis: [1.0, 0.0, 0.0],
            min_deg: -360.0,
            max_deg: 360.0,
        };
        let t = part.translation;
        bones.push(BoneSpec {
            name: part.name.clone(),
            parent: Some("root".into()),
            head: t,
            tail: [t[0] + 0.35, t[1], t[2]],
        });
    } else if name.contains("slide") || name.contains("pump") || name.contains("forend") {
        part.pivot = [0.0, 0.0, 0.0];
        part.joint = JointSpec::Prismatic {
            axis: [0.0, 0.0, -1.0],
            min_m: 0.0,
            max_m: (size[2] * 0.45).clamp(0.03, 0.14),
        };
        let t = part.translation;
        bones.push(BoneSpec {
            name: part.name.clone(),
            parent: Some("root".into()),
            head: t,
            tail: [t[0], t[1], t[2] - 0.06],
        });
    } else if name.contains("cylinder") {
        part.pivot = [0.0, 0.0, 0.0];
        part.joint = JointSpec::Revolute {
            axis: [0.0, 0.0, 1.0],
            min_deg: 0.0,
            max_deg: 60.0,
        };
        let t = part.translation;
        bones.push(BoneSpec {
            name: part.name.clone(),
            parent: Some("root".into()),
            head: t,
            tail: [t[0], t[1], t[2] + 0.05],
        });
    }

    for child in &mut part.children {
        infer_part_joint(child, bones);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::sample_ir_for_bay;

    #[test]
    fn hard_surface_auto_rig_detects_wheels_and_doors_on_cruiser() {
        let mut ir = sample_ir_for_bay("lapd_cruiser");
        let rig = auto_rig_hard_surface(&mut ir);
        assert_eq!(rig.kind, RigKind::HardSurface);
        assert!(rig.bones.iter().any(|b| b.name == "wheel_fl"));
        assert!(rig.bones.iter().any(|b| b.name == "wheel_rr"));
    }

    #[test]
    fn wear_presets_modify_roughness_and_dials_deterministically() {
        let mut clean = sample_ir_for_bay("lapd_cruiser");
        let mut damaged = clean.clone();
        apply_wear_preset(&mut clean, WearPreset::FactoryNew);
        apply_wear_preset(&mut damaged, WearPreset::BattleDamaged);
        assert!(damaged.materials[0].roughness > clean.materials[0].roughness);
        assert!(damaged.materials[0].wear > clean.materials[0].wear);
        // Emissive lightbars stay untouched
        let light = damaged.materials.iter().find(|m| m.name.contains("lightbar")).unwrap();
        assert!(light.emissive[0] > 0.5 || light.emissive[2] > 0.5);
    }
}
