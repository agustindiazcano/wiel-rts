//! Weapons of PHOTOREAL, traced over photographs of the real ones by `tools/blender-lab/arsenal.py`.
//! Grip at the origin, barrel along +Z, right side = -X; their muzzles are those of `WeaponKind`.

use wiel_engine::types::MeshData;

use super::blender;

/// In the order of `WeaponKind` and of `MeshId` from `ArmPistol`.
const FILES: [(&str, &[u8]); 26] = [
    ("ArmPistol", include_bytes!("../../../assets/models/arsenal/ArmPistol.glb")),
    ("ArmSmg", include_bytes!("../../../assets/models/arsenal/ArmSmg.glb")),
    ("ArmRifle", include_bytes!("../../../assets/models/arsenal/ArmRifle.glb")),
    ("ArmFlamer", include_bytes!("../../../assets/models/arsenal/ArmFlamer.glb")),
    ("ArmM249", include_bytes!("../../../assets/models/arsenal/ArmM249.glb")),
    ("ArmShotgun", include_bytes!("../../../assets/models/arsenal/ArmShotgun.glb")),
    ("ArmLauncher", include_bytes!("../../../assets/models/arsenal/ArmLauncher.glb")),
    ("ArmMissile", include_bytes!("../../../assets/models/arsenal/ArmMissile.glb")),
    ("ArmRevolver", include_bytes!("../../../assets/models/arsenal/ArmRevolver.glb")),
    ("ArmSniper", include_bytes!("../../../assets/models/arsenal/ArmSniper.glb")),
    ("ArmGatling", include_bytes!("../../../assets/models/arsenal/ArmGatling.glb")),
    ("ArmPlasma", include_bytes!("../../../assets/models/arsenal/ArmPlasma.glb")),
    ("ArmSmart", include_bytes!("../../../assets/models/arsenal/ArmSmart.glb")),
    ("ArmColt", include_bytes!("../../../assets/models/arsenal/ArmColt.glb")),
    ("ArmThompson", include_bytes!("../../../assets/models/arsenal/ArmThompson.glb")),
    ("ArmGarand", include_bytes!("../../../assets/models/arsenal/ArmGarand.glb")),
    ("ArmCarbineM1", include_bytes!("../../../assets/models/arsenal/ArmCarbineM1.glb")),
    ("ArmBar", include_bytes!("../../../assets/models/arsenal/ArmBar.glb")),
    ("ArmTrenchGun", include_bytes!("../../../assets/models/arsenal/ArmTrenchGun.glb")),
    ("ArmBazooka", include_bytes!("../../../assets/models/arsenal/ArmBazooka.glb")),
    ("ArmMg42", include_bytes!("../../../assets/models/arsenal/ArmMg42.glb")),
    ("ArmSpringfield", include_bytes!("../../../assets/models/arsenal/ArmSpringfield.glb")),
    ("ArmKar98", include_bytes!("../../../assets/models/arsenal/ArmKar98.glb")),
    ("ArmKar98Scope", include_bytes!("../../../assets/models/arsenal/ArmKar98Scope.glb")),
    ("ArmMp40", include_bytes!("../../../assets/models/arsenal/ArmMp40.glb")),
    ("ArmLuger", include_bytes!("../../../assets/models/arsenal/ArmLuger.glb")),
];

pub fn weapon(k: usize) -> MeshData {
    let (name, file) = FILES[k];
    blender::load(&[file], &[name]).remove(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::ids::MeshId;
    use crate::game::weapons::{Detail, WeaponKind};

    #[test]
    fn traced_weapons_match_the_anchors_and_their_budget() {
        for (i, k) in WeaponKind::ALL.into_iter().take(FILES.len()).enumerate() {
            assert_eq!(Detail::FINE.pick(k.mesh()) as usize, MeshId::ArmPistol as usize + i, "{k:?}");
            let m = weapon(i);
            let tris = m.indices.len() / 3;
            println!("{k:?}: {tris} tris");
            assert!((2_500..21_000).contains(&tris), "{k:?} {tris}");
            let near = |z: f32, d: f32| m.vertices.iter().map(|v| v.position).filter(move |p| (p[2] - z).abs() < d);
            // The flash comes out of the barrel
            let [y, z] = k.muzzle_local();
            let front = m.vertices.iter().map(|v| v.position[2]).fold(f32::MIN, f32::max);
            assert!((front - z).abs() < 0.006, "{k:?}: ends at {front}, muzzle at {z}");
            let (low, high) = near(front, 0.012).fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            assert!(low < y && high > y, "{k:?}: mouth between {low} and {high}, muzzle at {y}");
            // Something to hold at the origin, and nothing over the sights but the sights
            assert!(near(0.0, 0.05).any(|p| p[1] < -0.02), "{k:?} has no grip");
            let sight = Detail::FINE.sight_height(k, k.mesh());
            let top = m.vertices.iter().map(|v| v.position[1]).fold(f32::MIN, f32::max);
            assert!(sight < top + 0.012 && sight > top - 0.045, "{k:?}: sights at {sight}, top at {top}");
            // The left palm is on it
            if !k.is_handgun() {
                let [_, py, pz] = k.support_local();
                assert!(near(pz, 0.06).any(|p| (p[1] - py).abs() < 0.03), "{k:?}: nothing at the left hand");
            }
        }
    }
}
