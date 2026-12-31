//! Reads the `.glb` files that the scripts of `tools/blender-lab` write.

use wiel_engine::types::*;

/// The materials of the importer have no light, rubber nor varnish: the scripts mark them with a part number.
fn material(part: i8) -> Option<u8> {
    Some(match part {
        101 => MAT_GLOW,
        102 | 105 => MAT_GLAZED_CERAMIC,
        103 => MAT_GUNMETAL,
        104 => MAT_MOLDED,
        _ => return None,
    })
}

pub fn mark_materials(m: &mut MeshData) {
    for v in &mut m.vertices {
        if let Some(mat) = material(v.normal[3]) {
            v.color[3] = mat;
            v.normal[3] = 0;
        }
    }
}

/// The nodes `names` of `files`, in that order.
pub fn load(files: &[&[u8]], names: &[&str]) -> Vec<MeshData> {
    let mut out: Vec<Option<MeshData>> = (0..names.len()).map(|_| None).collect();
    for file in files {
        wiel_engine::mesh::gltf::load_glb(file, |name| names.iter().position(|&n| n == name), &mut out).expect("embedded model of Blender is invalid");
    }
    out.into_iter()
        .zip(names)
        .map(|(m, name)| {
            let mut m = m.unwrap_or_else(|| panic!("{name} is missing"));
            mark_materials(&mut m);
            m
        })
        .collect()
}
