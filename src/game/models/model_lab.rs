//! Models of MODEL LAB: the `.glb` files that `tools/blender-lab` writes, and the signs of the map.
//! How they were made and looked at is in `docs/VGPU.md`.

use std::sync::OnceLock;

use glam::Vec3;
use wiel_engine::mesh::builder::*;
use wiel_engine::mesh::grid::grid;
use wiel_engine::types::*;

use super::lettering;

/// Nodes of the files, in the order of `MeshId` from `LabRifle`.
const NAMES: [&str; 21] = [
    "LabRifle", "LabCar", "LabWheel", "LabCarRed", "LabCarBlue", "LabHuman", "LabGolem0", "LabGolem1", "LabGolem2", "LabGolem3", "LabGolem4", "LabGolem5", "LabGolem6", "LabGolem7",
    "LabGolem8", "LabGolem9", "LabGolem10", "LabGolem11", "LabGolem12", "LabGolem13", "LabGolem14",
];
const FILES: [&[u8]; 4] = [
    include_bytes!("../../../assets/models/lab/ak47.glb"),
    include_bytes!("../../../assets/models/lab/police_car.glb"),
    include_bytes!("../../../assets/models/lab/human.glb"),
    include_bytes!("../../../assets/models/lab/golem.glb"),
];
/// Joints of the golem at rest, in the order of its parts (`J` in `golem.py`).
pub const GOLEM_JOINTS: [Vec3; 15] = {
    const fn v(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3::new(x, y, z)
    }
    [
        v(0.0, 2.75, 0.0), v(0.0, 3.15, 0.0), v(0.0, 5.45, 0.22),
        v(1.62, 4.85, 0.0), v(1.95, 3.45, 0.0), v(2.02, 2.15, 0.12),
        v(-1.62, 4.85, 0.0), v(-1.95, 3.45, 0.0), v(-2.02, 2.15, 0.12),
        v(0.66, 2.70, 0.0), v(0.72, 1.55, 0.04), v(0.74, 0.42, 0.0),
        v(-0.66, 2.70, 0.0), v(-0.72, 1.55, 0.04), v(-0.74, 0.42, 0.0),
    ]
};
/// Places of the wheels of the police car: the front axle, the rear one and half of the track.
pub const AXLES: [f32; 2] = [1.70, -1.21];
pub const TRACK: f32 = 0.80;
pub const WHEEL_R: f32 = 0.345;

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

pub fn imported(k: usize) -> MeshData {
    static ALL: OnceLock<Vec<MeshData>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut out: Vec<Option<MeshData>> = (0..NAMES.len()).map(|_| None).collect();
        for file in FILES {
            wiel_engine::mesh::gltf::load_glb(file, |name| NAMES.iter().position(|&n| n == name), &mut out).expect("embedded model of MODEL LAB is invalid");
        }
        out.into_iter()
            .zip(NAMES)
            .map(|(m, name)| {
                let mut m = m.unwrap_or_else(|| panic!("{name} is missing"));
                for v in &mut m.vertices {
                    if let Some(mat) = material(v.normal[3]) {
                        v.color[3] = mat;
                        v.normal[3] = 0;
                    }
                }
                m
            })
            .collect()
    })[k]
        .clone()
}

/// What each sign says: its text, the middle of its base, the way it looks and the height of a letter.
pub const SIGNS: [(&str, Vec3, f32, f32); 7] = [
    ("ORIGINAL", Vec3::new(-1.35, 0.0, 1.32), 0.0, 0.13),
    ("REPLICA", Vec3::new(1.35, 0.0, 1.32), 0.0, 0.13),
    ("GOLEM", Vec3::new(0.0, 0.0, -10.9), 0.0, 0.42),
    ("AK 47", Vec3::new(6.5, 0.0, -2.9), -0.55, 0.16),
    ("HUMAN FORM", Vec3::new(-6.5, 0.0, -2.9), 0.55, 0.16),
    ("REPLICA CAR", Vec3::new(9.6, 0.0, 7.0), -1.57, 0.20),
    ("ORIGINAL CAR", Vec3::new(-9.6, 0.0, 7.0), 1.57, 0.20),
];

/// Flat yard of dark concrete, with a line every 4 m.
pub fn floor() -> MeshData {
    grid(112.0, MAT_CONCRETE, |_, _| 0.0, |x, _, z, _| {
        let on = |v: f32| (v.round() as i32).rem_euclid(4) == 0;
        let base = srgb(0.36, 0.35, 0.34);
        let c = if on(x) || on(z) { lerp_rgb(base, srgb(0.52, 0.47, 0.38), 0.45) } else { base };
        mul_rgb(c, 0.88 + 0.24 * fbm3(Vec3::new(x * 0.22, 0.0, z * 0.22), 3))
    })
}

/// Every sign of the map in a single mesh: a plate that leans back, with its letters.
pub fn signs() -> MeshData {
    let mut b = MeshBuilder::new(MAT_GUNMETAL);
    for (text, at, yaw, h) in SIGNS {
        let turn = glam::Quat::from_rotation_y(yaw);
        let (r, up) = (turn * Vec3::X, turn * Vec3::new(0.0, 0.90, -0.436));
        let n = r.cross(up);
        let (w, tall) = ((text.len() as f32 * 6.0 + 3.0) * h / 14.0, h * 1.7);
        let base = at + Vec3::Y * 0.02;
        let p = |x: f32, y: f32, z: f32| base + r * (x * w) + up * (y * tall) + n * z;
        b.mat(MAT_GUNMETAL);
        let dark = [0.035, 0.032, 0.030];
        b.quad([p(-1.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(1.0, 1.0, 0.0), p(-1.0, 1.0, 0.0)], dark, n);
        b.quad([p(1.0, 0.0, -0.06), p(-1.0, 0.0, -0.06), p(-1.0, 1.0, -0.06), p(1.0, 1.0, -0.06)], dark, -n);
        for s in [-1.0f32, 1.0] {
            let q = [p(s, 0.0, 0.0), p(s, 0.0, -0.06), p(s, 1.0, -0.06), p(s, 1.0, 0.0)];
            b.quad(if s > 0.0 { q } else { [q[1], q[0], q[3], q[2]] }, dark, r * s);
        }
        b.quad([p(-1.0, 1.0, 0.0), p(1.0, 1.0, 0.0), p(1.0, 1.0, -0.06), p(-1.0, 1.0, -0.06)], [0.30, 0.20, 0.07], up);
        b.mat(MAT_GLOW);
        lettering::text(&mut b, text, p(0.0, 0.21, 0.006), r, up, h, [1.0, 0.72, 0.30]);
    }
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(m: &MeshData) -> (Vec3, Vec3) {
        m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())))
    }

    /// Sizes of the photographs: the rifle 0.87 m, the car 5.4 m, the statue 1.95 m over its plinth.
    #[test]
    fn imported_models_have_their_real_size() {
        for k in 0..NAMES.len() {
            let m = imported(k);
            assert!(m.vertices.iter().all(|v| v.normal[3] == 0), "{} keeps a mark", NAMES[k]);
        }
        let (lo, hi) = bounds(&imported(0));
        assert!((hi.z - lo.z - 0.87).abs() < 0.02, "rifle {}", hi.z - lo.z);
        let (lo, hi) = bounds(&imported(1));
        assert!((5.3..5.8).contains(&(hi.z - lo.z)) && lo.y > 0.1, "car {lo} {hi}");
        let (lo, hi) = bounds(&imported(2));
        assert!((hi.y - WHEEL_R).abs() < 0.01 && (lo + hi).length() < 0.05, "wheel {lo} {hi}");
        let (lo, hi) = bounds(&imported(5));
        assert!(lo.y.abs() < 0.03 && (1.85..2.1).contains(&hi.y), "statue {lo} {hi}");
    }

    /// Put together at their joints, the parts of the golem stand on the ground.
    #[test]
    fn golem_stands_on_its_feet() {
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for (k, at) in GOLEM_JOINTS.into_iter().enumerate() {
            let (a, b) = bounds(&imported(6 + k));
            (lo, hi) = (lo.min(a + at), hi.max(b + at));
        }
        assert!(lo.y.abs() < 0.05 && (6.4..6.9).contains(&hi.y), "{lo} {hi}");
        assert!((lo.x + hi.x).abs() < 0.05);
    }
}
