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

/// Original authored Raptor; the feature can be omitted to recover old geometry.
/// The shared rig remains V6; this is not a V5 animation selector.
#[cfg(feature = "authored-raptor")]
pub fn raptor() -> MeshData {
    use wiel_engine::mesh::flat::tag_material;
    use wiel_engine::types::MAT_SKIN;
    static RAPTOR: OnceLock<MeshData> = OnceLock::new();
    RAPTOR.get_or_init(|| {
        let mut m = blender::load(&[include_bytes!("../../../assets/models/creatures/raptor.glb")], &["Raptor"]).remove(0);
        // A small warm iris only. All other skin remains matte under the existing shader.
        for v in &mut m.vertices {
            let [x,y,z] = v.position;
            if v.normal[3] == 1 && (x.abs()-0.104).hypot(y-1.455).hypot(z-1.035) <= 0.0201
                && v.color[0] > 115 && v.color[1] > 45 && v.color[2] < 60 {
                v.color[3] = MAT_GLOW;
            } else {
                v.color[3] = MAT_SKIN;
            }
        }
        let foot = tag_material(super::beasts::raptor_feet(), MAT_SKIN);
        let base = u16::try_from(m.vertices.len()).expect("Raptor vertex budget");
        m.vertices.extend(foot.vertices);
        m.indices.extend(foot.indices.into_iter().map(|i| i + base));
        m
    }).clone()
}

pub fn selected_raptor() -> MeshData {
    #[cfg(feature = "authored-raptor")]
    { raptor() }
    #[cfg(not(feature = "authored-raptor"))]
    { wiel_engine::mesh::flat::tag_material(super::beasts::raptor(), wiel_engine::types::MAT_SKIN) }
}

/// The alien from near (`false`) or from far away.
pub fn alien(far: bool) -> MeshData {
    all()[1 + far as usize].clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    /// Ordered, byte-equivalent vertex records: no dependency or layout padding.
    fn record(v: &wiel_engine::types::Vertex) -> ([u32;3], [i8;4], [u8;4]) {
        (v.position.map(f32::to_bits), v.normal, v.color)
    }

    #[test]
    fn raptor_legacy_foot_records() {
        use wiel_engine::mesh::flat::tag_material;
        use wiel_engine::types::MAT_SKIN;
        let old = tag_material(super::super::beasts::raptor(), MAT_SKIN);
        let foot = tag_material(super::super::beasts::raptor_feet(), MAT_SKIN);
        let triangles = |m: &MeshData| -> Vec<_> {
            m.indices.chunks_exact(3).map(|i| [
                record(&m.vertices[i[0] as usize]),record(&m.vertices[i[1] as usize]),record(&m.vertices[i[2] as usize])
            ]).collect()
        };
        let original = triangles(&old);
        let feet = triangles(&foot);
        assert!(!feet.is_empty());
        for t in &feet {
            assert_eq!(original.iter().filter(|q| *q == t).count(), feet.iter().filter(|q| *q == t).count());
        }
        #[cfg(feature = "authored-raptor")]
        {
            let actual = triangles(&raptor());
            assert_eq!(&actual[actual.len()-feet.len()..], &feet);
        }
        // A stable field-wise FNV-1a witness for the exact old full mesh, including
        // vertex order and index order. Compare this receipt against V5 independent
        // baseline before publication.
        let mut h = 0xcbf29ce484222325u64;
        let mut put = |bytes: &[u8]| for &b in bytes { h = (h ^ b as u64).wrapping_mul(0x100000001b3); };
        for v in &old.vertices {
            for p in v.position { put(&p.to_bits().to_le_bytes()); }
            put(&v.normal.map(|n| n as u8));
            put(&v.color);
        }
        for i in &old.indices { put(&i.to_le_bytes()); }
        println!("V5 Raptor field hash {h:016x}, old triangles {}, exact foot triangles {}",old.indices.len()/3,feet.len());
    }

    #[cfg(feature = "authored-raptor")]
    #[test]
    fn authored_raptor_visual_contract() {
        let mesh = raptor();
        assert!(mesh.indices.len()/3 <= 8000, "{}",mesh.indices.len()/3);
        let mut counts = [0usize;7];
        let mut bounds = [(Vec3::MAX,Vec3::MIN);7];
        let mut glow = 0;
        for v in &mesh.vertices {
            let part=v.normal[3] as usize;
            assert!(part < 7);
            let q=Vec3::from_array(v.position);
            assert!(q.is_finite());
            bounds[part].0=bounds[part].0.min(q);
            bounds[part].1=bounds[part].1.max(q);
            counts[part]+=1;
            if v.color[3]==MAT_GLOW {
                assert_eq!(part,1);
                assert!((q.x.abs()-0.104).hypot(q.y-1.455).hypot(q.z-1.035)<=0.0201);
                glow+=1;
            }
        }
        assert!(counts.iter().all(|&n| n>0));
        assert!(glow>0 && glow<100);
        // All neck/skull points behind the cervical overlap are handled by the
        // existing rigid head transform; V6's shared map starts before the skull.
        assert!(bounds[1].0.z>=0.75, "{:?}",bounds[1]);
        assert!(bounds[0].1.z>=0.98 && bounds[1].0.z<=0.85);
        let joints = [(0,[0.0,1.30,0.80]),(1,[0.0,1.38,0.91]),(2,[-0.23,0.20,-0.14]),(3,[0.23,0.20,-0.14]),(4,[0.0,1.00,-1.25]),(5,[0.0,1.00,-1.25]),(6,[0.1612,1.04,0.5168])];
        for (part,p) in joints {
            let q=Vec3::from_array(p);
            assert!(bounds[part].0.cmple(q).all() && bounds[part].1.cmpge(q).all(),"part {part} misses {q}");
        }
        let authored_end = mesh.indices.len() - super::super::beasts::raptor_feet().indices.len();
        for (i,t) in mesh.indices.chunks_exact(3).enumerate() {
            let a=&mesh.vertices[t[0] as usize]; let b=&mesh.vertices[t[1] as usize]; let c=&mesh.vertices[t[2] as usize];
            assert_eq!(a.normal[3],b.normal[3]); assert_eq!(a.normal[3],c.normal[3]);
            let cross=(Vec3::from_array(b.position)-Vec3::from_array(a.position)).cross(Vec3::from_array(c.position)-Vec3::from_array(a.position));
            assert!(cross.is_finite());
            // Exact retained legacy foot primitives are intentionally untouched.
            if i*3 < authored_end { assert!(cross.length_squared()>1e-18); }
        }
        println!("Raptor triangles {}, vertices {}, iris {}, per-part bounds {:?}",mesh.indices.len()/3,mesh.vertices.len(),glow,bounds);
    }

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
