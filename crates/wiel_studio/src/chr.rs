//! Automatic retargeter from Studio humanoid Asset IR / SMPL / Mixamo / UniRig skeletons to
//! `wiel-engine`'s canonical 13-bone `.chr` skeleton (`BODY, HEAD, HIPS, RU, RFU, RF, LU, LFU,
//! LF, LT, LS, RT, RS`).

use std::path::Path;

use serde::Serialize;

use crate::ir::AssetIr;

/// Canonical 13-bone order of `wiel-engine` skinned characters (`.chr`).
pub const WIEL_13_BONES: [&str; 13] = [
    "BODY", "HEAD", "HIPS", "RU", "RFU", "RF", "LU", "LFU", "LF", "LT", "LS", "RT", "RS",
];

#[derive(Debug, Clone, Serialize)]
pub struct ChrBone {
    pub index: usize,
    pub name: &'static str,
    pub parent: Option<usize>,
    pub head: [f32; 3],
    pub tail: [f32; 3],
    pub mapped_source_part: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChrSkeletonExport {
    pub format: &'static str,
    pub asset_id: String,
    pub height_m: f32,
    pub bone_count: usize,
    pub bones: Vec<ChrBone>,
}

/// Retargets a humanoid `AssetIr` into `wiel-engine`'s 13-bone `.chr` rig scaled to `target_scale_m[1]`.
pub fn retarget_to_wiel_chr(ir: &AssetIr) -> ChrSkeletonExport {
    let h = ir.meta.target_scale_m[1].clamp(1.2, 2.3);
    let s = h / 1.75; // normalized to 1.75 m marine reference

    let find = |candidates: &[&str]| -> Option<String> {
        for cand in candidates {
            if let Some(p) = ir.parts.iter().find(|p| p.name.to_ascii_lowercase().contains(cand)) {
                return Some(p.name.clone());
            }
        }
        None
    };

    let layout: [(&'static str, Option<usize>, [f32; 3], [f32; 3], &[&str]); 13] = [
        ("BODY", Some(2), [0.0, 0.96 * s, 0.0], [0.0, 1.44 * s, 0.0], &["torso", "chest", "body"]),
        ("HEAD", Some(0), [0.0, 1.48 * s, 0.0], [0.0, 1.75 * s, 0.0], &["head", "helmet", "hat"]),
        ("HIPS", None, [0.0, 0.88 * s, 0.0], [0.0, 0.96 * s, 0.0], &["pelvis", "hips", "belt"]),
        ("RU", Some(0), [0.20 * s, 1.40 * s, 0.0], [0.22 * s, 1.12 * s, 0.0], &["arm_r", "upper_arm_r"]),
        ("RFU", Some(3), [0.22 * s, 1.12 * s, 0.0], [0.22 * s, 0.96 * s, 0.0], &["forearm_r", "arm_r"]),
        ("RF", Some(4), [0.22 * s, 0.96 * s, 0.0], [0.22 * s, 0.80 * s, 0.0], &["hand_r", "forearm_r"]),
        ("LU", Some(0), [-0.20 * s, 1.40 * s, 0.0], [-0.22 * s, 1.12 * s, 0.0], &["arm_l", "upper_arm_l"]),
        ("LFU", Some(6), [-0.22 * s, 1.12 * s, 0.0], [-0.22 * s, 0.96 * s, 0.0], &["forearm_l", "arm_l"]),
        ("LF", Some(7), [-0.22 * s, 0.96 * s, 0.0], [-0.22 * s, 0.80 * s, 0.0], &["hand_l", "forearm_l"]),
        ("LT", Some(2), [-0.10 * s, 0.88 * s, 0.0], [-0.10 * s, 0.46 * s, 0.0], &["thigh_l", "leg_l"]),
        ("LS", Some(9), [-0.10 * s, 0.46 * s, 0.0], [-0.10 * s, 0.0, 0.0], &["shin_l", "boot_l", "leg_l"]),
        ("RT", Some(2), [0.10 * s, 0.88 * s, 0.0], [0.10 * s, 0.46 * s, 0.0], &["thigh_r", "leg_r"]),
        ("RS", Some(11), [0.10 * s, 0.46 * s, 0.0], [0.10 * s, 0.0, 0.0], &["shin_r", "boot_r", "leg_r"]),
    ];

    let bones = layout
        .into_iter()
        .enumerate()
        .map(|(index, (name, parent, head, tail, cands))| ChrBone {
            index,
            name,
            parent,
            head,
            tail,
            mapped_source_part: find(cands),
        })
        .collect();

    ChrSkeletonExport {
        format: "wiel_chr_13bone_v1",
        asset_id: ir.meta.id.clone(),
        height_m: h,
        bone_count: WIEL_13_BONES.len(),
        bones,
    }
}

pub fn export_chr_json(ir: &AssetIr, out_path: &Path) -> Result<ChrSkeletonExport, String> {
    let export = retarget_to_wiel_chr(ir);
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create dir: {e}"))?;
        }
    }
    let text = serde_json::to_string_pretty(&export).map_err(|e| e.to_string())?;
    std::fs::write(out_path, text).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(export)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glb::sample_ir_for_bay;

    #[test]
    fn retargets_lapd_officer_to_canonical_13_bone_chr() {
        let ir = sample_ir_for_bay("lapd_officer_f");
        let chr = retarget_to_wiel_chr(&ir);
        assert_eq!(chr.bone_count, 13);
        assert_eq!(chr.bones[0].name, "BODY");
        assert_eq!(chr.bones[1].name, "HEAD");
        assert_eq!(chr.bones[12].name, "RS");
        assert!((chr.bones[1].tail[1] - 1.70).abs() < 0.02);
        assert!(chr.bones[0].mapped_source_part.is_some());
    }
}
