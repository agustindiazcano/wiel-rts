//! Writes a kit: a `.glb` with a node for each piece and its colors in the vertices, and a `.txt` with
//! how they go together (`src/game/models/kits.rs` of the game says what each line means).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use glam::{Mat3, Vec3};
use serde_json::json;

use super::bvh::Bvh;
use super::expr::slots;
use super::shapes::Mesh;
use super::{parallel, Detail, Model, Part};

/// How far a corner looks for what shades it, and how much it can darken.
const REACH: f32 = 0.45;
const DARK: f32 = 0.55;

/// Normals taken from the field itself: exact on smooth surfaces, and apart where it has an edge.
pub fn field_normals(part: &Part, smooth: f32) -> Vec<[Vec3; 3]> {
    let Detail::Field(f, cell) = &part.detail else { return part.mesh.corner_normals(smooth) };
    let m = &part.mesh;
    let turn = Mat3::from_mat4(part.inverse).transpose();
    let limit = smooth.to_radians().cos();
    // Asked a little to the inside of each triangle, where the edge does not mix both sides
    let raw: Vec<[Vec3; 3]> = parallel(m.tris.len(), |t| {
        let c = m.corners(t);
        let (mid, face) = ((c[0] + c[1] + c[2]) / 3.0, m.face(t).normalize_or_zero());
        c.map(|p| {
            let q = p + (mid - p).clamp_length_max(cell * 1.2) * 0.4;
            let n = (turn * f.normal(part.inverse.transform_point3(q), cell * 0.12)).normalize_or(face);
            if n.dot(face) > 0.3 || face == Vec3::ZERO { n } else { face }
        })
    });
    // On a smooth surface the point itself knows better
    let exact: Vec<Vec3> = parallel(m.points.len(), |i| (turn * f.normal(part.inverse.transform_point3(m.points[i]), cell * 0.12)).normalize_or(Vec3::Y));
    let around = m.around();
    let slot = |t: u32, i: u32| m.tris[t as usize].iter().position(|&k| k == i).unwrap();
    (0..m.tris.len())
        .map(|t| {
            let mut k = 0;
            m.tris[t].map(|i| {
                let mine = raw[t][k];
                k += 1;
                if exact[i as usize].dot(mine) > 0.98 {
                    return exact[i as usize];
                }
                around[i as usize].iter().map(|&o| raw[o as usize][slot(o, i)]).filter(|n| n.dot(mine) > limit).sum::<Vec3>().normalize_or(mine)
            })
        })
        .collect()
}

struct Piece {
    points: Vec<Vec3>,
    normals: Vec<Vec3>,
    colors: Vec<[u8; 4]>,
    indices: Vec<u32>,
}

/// What the materials of the importer cannot say travels as a number after the name of the node.
fn mark(material: &str) -> Option<u32> {
    Some(match material.split_once('.')?.1 {
        "glow" => 101,
        "glass" => 102,
        "chrome" => 103,
        "rubber" => 104,
        "gloss" => 105,
        _ => return None,
    })
}

fn named<'a>(plan: &'a [String], what: &str) -> HashSet<&'a str> {
    plan.iter().filter_map(|l| l.strip_prefix(what)?.split_whitespace().next()).collect()
}

fn full(name: &str, node: &str) -> String {
    if node.is_empty() { name.into() } else { format!("{name}_{node}") }
}

/// Bytes of the `.glb`.
pub fn pack(model: &Model) -> Result<Vec<u8>, String> {
    let ir = &model.ir;
    let (panes, wheels) = (named(&ir.plan, "pane "), named(&ir.plan, "wheel "));
    // Glass does not shade, and each wheel is alone
    let mut groups: HashMap<&str, Mesh> = HashMap::new();
    let home = |node: &str| wheels.get(node).copied().unwrap_or("");
    for p in model.parts.iter().filter(|p| !panes.contains(p.node.as_str())) {
        groups.entry(home(&p.node)).or_default().join(&p.mesh);
    }
    let trees: HashMap<&str, Bvh> = groups.iter().map(|(k, m)| (*k, Bvh::new(m))).collect();

    let mut nodes: BTreeMap<(String, u32), BTreeMap<String, Piece>> = BTreeMap::new();
    for part in &model.parts {
        let info = &ir.parts[part.ir];
        let mut part = Part { mesh: part.mesh.clone(), detail: match &part.detail { Detail::Field(f, c) => Detail::Field(f.clone(), *c), _ => Detail::None }, inverse: part.inverse, look: part.look, ir: part.ir, node: part.node.clone(), relief: None };
        if info.dice > 0.0 {
            part.mesh = part.mesh.diced(info.dice);
        }
        let normals = field_normals(&part, info.smooth);
        let look = &model.looks[part.look];
        let paint = |p: Vec3, n: Vec3| look.at(&mut slots(p, n, part.inverse.transform_point3(p))).0;
        // Where two colors meet, each triangle keeps the one it has inside: they do not mix along it
        let inks: Vec<[Vec3; 3]> = parallel(part.mesh.tris.len(), |t| {
            let c = part.mesh.corners(t);
            let mid = (c[0] + c[1] + c[2]) / 3.0;
            std::array::from_fn(|k| {
                let (here, inside) = (paint(c[k], normals[t][k]), paint(c[k] + ((mid - c[k]) * 0.3).clamp_length_max(0.02), normals[t][k]));
                if (here - inside).abs().max_element() > 0.05 { inside } else { here }
            })
        });
        let mut seen: HashMap<(u32, [i32; 3], [i32; 3]), u32> = HashMap::new();
        let mut list: Vec<(Vec3, Vec3, Vec3)> = Vec::new();
        let mut indices = Vec::with_capacity(part.mesh.tris.len() * 3);
        for ((tri, n), ink) in part.mesh.tris.iter().zip(&normals).zip(&inks) {
            for k in 0..3 {
                let key = (tri[k], (n[k] * 60.0).round().as_ivec3().to_array(), (ink[k] * 30.0).round().as_ivec3().to_array());
                indices.push(*seen.entry(key).or_insert_with(|| {
                    list.push((part.mesh.points[tri[k] as usize], n[k], ink[k]));
                    list.len() as u32 - 1
                }));
            }
        }
        let tree = trees.get(home(&part.node)).filter(|_| info.ao > 0.0);
        let colors = parallel(list.len(), |i| {
            let (p, n, c) = list[i];
            let open = tree.map_or(1.0, |t| t.open(p + n * 0.002, n, REACH, 48));
            let c = (c * (1.0 - (1.0 - open) * DARK * info.ao) * 255.0).round().clamp(Vec3::ZERO, Vec3::splat(255.0));
            [c.x as u8, c.y as u8, c.z as u8, 255]
        });
        let pivot = ir.pivots.get(&part.node).map_or(Vec3::ZERO, |p| Vec3::from(*p));
        let to = nodes.entry((full(&ir.name, &part.node), mark(&info.material).unwrap_or(0))).or_default().entry(info.material.clone()).or_insert_with(|| Piece { points: vec![], normals: vec![], colors: vec![], indices: vec![] });
        let first = to.points.len() as u32;
        to.points.extend(list.iter().map(|v| v.0 - pivot));
        to.normals.extend(list.iter().map(|v| v.1));
        to.colors.extend(colors);
        to.indices.extend(indices.iter().map(|i| i + first));
    }

    let mut total: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for ((node, _), by) in &nodes {
        let t = total.entry(node).or_default();
        t.0 += by.values().map(|p| p.points.len()).sum::<usize>();
        t.1 += by.values().map(|p| p.indices.len() / 3).sum::<usize>();
    }
    for (node, (v, t)) in &total {
        eprintln!("[sculpt] {node}: {t} triangles, {v} vertices");
        if *v > 65_535 {
            return Err(format!("{node} has {v} vertices, and the engine takes 65535: give a part of it another node"));
        }
    }
    Ok(glb(ir, &nodes))
}

fn glb(ir: &super::SculptIr, nodes: &BTreeMap<(String, u32), BTreeMap<String, Piece>>) -> Vec<u8> {
    let (mut blob, mut views, mut accessors, mut materials) = (Vec::<u8>::new(), Vec::new(), Vec::new(), Vec::<String>::new());
    let mut add = |bytes: &[u8], count: usize, kind: &str, component: u32, target: u32, extra: serde_json::Value| {
        while blob.len() % 4 != 0 {
            blob.push(0);
        }
        views.push(json!({"buffer": 0, "byteOffset": blob.len(), "byteLength": bytes.len(), "target": target}));
        blob.extend_from_slice(bytes);
        let mut a = json!({"bufferView": views.len() - 1, "componentType": component, "count": count, "type": kind});
        for (k, v) in extra.as_object().into_iter().flatten() {
            a[k] = v.clone();
        }
        accessors.push(a);
        accessors.len() - 1
    };
    let (mut meshes, mut list) = (Vec::new(), Vec::new());
    for ((node, mark), by) in nodes {
        let mut prims = Vec::new();
        for (material, p) in by {
            let id = materials.iter().position(|m| m == material).unwrap_or_else(|| {
                materials.push(material.clone());
                materials.len() - 1
            });
            let (lo, hi) = p.points.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
            let n = p.points.len();
            prims.push(json!({
                "attributes": {
                    "POSITION": add(bytemuck::cast_slice(&p.points.iter().map(|p| p.to_array()).collect::<Vec<_>>()), n, "VEC3", 5126, 34962, json!({"min": lo.to_array(), "max": hi.to_array()})),
                    "NORMAL": add(bytemuck::cast_slice(&p.normals.iter().map(|p| p.to_array()).collect::<Vec<_>>()), n, "VEC3", 5126, 34962, json!({})),
                    "COLOR_0": add(bytemuck::cast_slice(&p.colors), n, "VEC4", 5121, 34962, json!({"normalized": true})),
                },
                "indices": add(bytemuck::cast_slice(&p.indices), p.indices.len(), "SCALAR", 5125, 34963, json!({})),
                "material": id,
            }));
        }
        meshes.push(json!({"primitives": prims}));
        let short = node.strip_prefix(&format!("{}_", ir.name)).unwrap_or("");
        let at = ir.pivots.get(short).copied().unwrap_or_default();
        let name = if *mark > 0 { format!("{node}.part{mark}") } else { node.clone() };
        list.push(json!({"name": name, "mesh": meshes.len() - 1, "translation": at}));
    }
    let doc = json!({
        "asset": {"version": "2.0", "generator": "wiel_studio sculpt"},
        "scene": 0, "scenes": [{"nodes": (0..list.len()).collect::<Vec<_>>()}], "nodes": list, "meshes": meshes,
        "materials": materials.iter().map(|m| json!({"name": m})).collect::<Vec<_>>(),
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": blob.len().next_multiple_of(4)}],
    });
    let mut text = serde_json::to_vec(&doc).expect("a glTF header is always valid JSON");
    text.resize(text.len().next_multiple_of(4), b' ');
    blob.resize(blob.len().next_multiple_of(4), 0);
    let mut out = Vec::with_capacity(28 + text.len() + blob.len());
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend((28 + text.len() as u32 + blob.len() as u32).to_le_bytes());
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(text);
    out.extend((blob.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(blob);
    out
}

/// `folder/<file>.glb` and `folder/<file>.txt`.
pub fn write(model: &Model, folder: &Path, file: &str) -> Result<(), String> {
    let bytes = pack(model)?;
    let put = |ext: &str, b: &[u8]| std::fs::write(folder.join(format!("{file}.{ext}")), b).map_err(|e| format!("{file}.{ext}: {e}"));
    put("glb", &bytes)?;
    put("txt", (model.ir.plan.join("\n") + "\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kit_is_a_valid_glb_with_its_nodes() {
        let ir = serde_json::from_str(
            r##"{"name":"T","kind":"kit","looks":{"red":{"base":"#FF0000"}},"pivots":{"DoorL":[1,0,0]},
            "plan":["part DoorL 1 0 0 0 1 0 60"],
            "parts":[{"source":{"from":"field","cell":0.05,"shape":{"op":"ball","at":[0,1,0],"r":0.5}},"look":"red","material":"paint.gloss"},
                     {"source":{"from":"box","size":[0.1,1,1]},"at":[1,1,0],"look":"red","node":"DoorL","twin":"DoorR","mirror":true}]}"##,
        )
        .unwrap();
        let bytes = pack(&super::super::model(ir, Path::new("."), &super::super::Cache::none()).unwrap()).unwrap();
        let glb = gltf::Gltf::from_slice(&bytes).unwrap();
        let mut names: Vec<_> = glb.nodes().map(|n| n.name().unwrap().to_string()).collect();
        names.sort();
        assert_eq!(names, ["T.part105", "T_DoorL", "T_DoorR"]);
        let blob = glb.blob.as_deref().unwrap();
        for n in glb.nodes() {
            for p in n.mesh().unwrap().primitives() {
                let r = p.reader(|_| Some(blob));
                let normals: Vec<_> = r.read_normals().unwrap().map(Vec3::from).collect();
                assert!(normals.iter().all(|n| (n.length() - 1.0).abs() < 0.01));
                if n.name() == Some("T.part105") {
                    for (p, n) in r.read_positions().unwrap().map(Vec3::from).zip(&normals) {
                        let out = p - Vec3::Y;
                        assert!((out.length() - 0.5).abs() < 0.01 && out.normalize().dot(*n) > 0.99, "{p} looks to {n}");
                    }
                }
            }
        }
    }
}
