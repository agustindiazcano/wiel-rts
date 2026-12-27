//! Creatures that `tools/blender-lab/creatures.py` writes: the tyrannosaurus and the alien of the hives.
//! Their joints are written in that script and in `anim_beast.wgsl` and `anim_xeno.wgsl`.

use std::sync::OnceLock;

use wiel_engine::types::{MeshData, MAT_GLOW};

use super::blender;

const NAMES: [&str; 3] = ["Rex", "XenomorphUnified", "XenomorphLod"];
const FILES: [&[u8]; 3] = [
    include_bytes!("../../../assets/models/creatures/rex.glb"),
    include_bytes!("../../../assets/models/creatures/alien.glb"),
    include_bytes!("../../../assets/models/creatures/alien_far.glb"),
];

fn all() -> &'static [MeshData] {
    static ALL: OnceLock<Vec<MeshData>> = OnceLock::new();
    ALL.get_or_init(|| blender::load(&FILES, &NAMES))
}

pub fn rex() -> MeshData {
    let mut m = all()[0].clone();
    // The irises shine in the dark, as those of every beast
    for v in &mut m.vertices {
        let [x, y, z] = v.position;
        if (x.abs() - 0.082).hypot(y - 1.4555).hypot(z - 1.1955) < 0.0156 && v.color[0] > 100 {
            v.color[3] = MAT_GLOW;
        }
    }
    m
}

/// The alien from near (`false`) or from far away.
pub fn alien(far: bool) -> MeshData {
    all()[1 + far as usize].clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Each part surrounds the joint that its shader turns it around.
    #[test]
    fn joints_are_inside_their_parts() {
        let rex: [(i8, [f32; 3]); 6] = [(116, [0.0, 1.10, 0.62]), (117, [0.0, 1.36, 1.05]), (118, [0.0, 1.335, 1.06]), (119, [-0.195, 0.62, 0.20]), (120, [0.195, 0.62, 0.20]), (121, [0.12, 0.985, 0.665])];
        let alien: [(i8, [f32; 3]); 12] = [
            (0, [0.0, 0.76, 0.0]), (1, [0.0, 1.44, 0.02]), (2, [-0.30, 1.32, 0.04]), (3, [0.30, 1.32, 0.04]), (4, [-0.16, 0.76, -0.02]), (5, [0.16, 0.76, -0.02]),
            (6, [0.0, 0.78, -0.18]), (7, [0.0, 0.86, -1.15]), (8, [-0.052, 1.545, 0.285]), (9, [0.052, 1.545, 0.285]), (10, [-0.115, 1.12, 0.06]), (11, [0.115, 1.12, 0.06]),
        ];
        for (mesh, parts, budget) in [(&all()[0], &rex[..], 27_000), (&all()[1], &alien[..], 13_900), (&all()[2], &alien[..], 1_800)] {
            assert!(mesh.indices.len() / 3 <= budget, "{} triangles", mesh.indices.len() / 3);
            assert!(mesh.vertices.iter().all(|v| parts.iter().any(|p| p.0 == v.normal[3])));
            for &(part, joint) in parts {
                let (lo, hi) = mesh.vertices.iter().filter(|v| v.normal[3] == part).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())));
                let joint = Vec3::from_array(joint);
                assert!((lo - 0.02).cmple(joint).all() && (hi + 0.02).cmpge(joint).all(), "part {part}: {lo} .. {hi} misses {joint}");
            }
        }
    }
}
