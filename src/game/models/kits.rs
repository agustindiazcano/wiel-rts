//! Things that open and break: vehicles and a house with doors on hinges and panes of glass. The scripts
//! of `tools/blender-lab` (`kit.py`) and those of `tools/studio-models` (`Studio..`) write each one as a `.glb` with a node per part and a `.txt` that says
//! how they go together. `game/kits.rs` moves them. Their meshes are the last ones in the list of the renderer.

use std::sync::OnceLock;

use glam::{Mat4, Vec2, Vec3};
use wiel_engine::math::Aabb;
use wiel_engine::mesh::{MeshKind, MeshTraits};
use wiel_engine::types::{MeshData, MeshIndex};

use super::{blender, custom, foliage, STUDIO_SLOTS};

/// Sheet that is blended over what is behind it.
pub const MAT_GLASS: u8 = 24;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum KitId {
    Taxi,
    Ambulance,
    Firetruck,
    House,
    StudioTaxi,
    StudioAmbulance,
}

struct Source {
    name: &'static str,
    glb: &'static [u8],
    plan: &'static str,
}

macro_rules! source {
    ($name:literal, $file:literal) => {
        Source { name: $name, glb: include_bytes!(concat!("../../../assets/models/kits/", $file, ".glb")), plan: include_str!(concat!("../../../assets/models/kits/", $file, ".txt")) }
    };
}

const SOURCES: [Source; 6] = [
    source!("Taxi", "taxi"),
    source!("Ambulance", "ambulance"),
    source!("Firetruck", "firetruck"),
    source!("House", "house"),
    source!("StudioTaxi", "studio_taxi"),
    source!("StudioAmbulance", "studio_ambulance"),
];

/// What turns: a door, with its hinge.
pub struct Part {
    pub name: &'static str,
    pub mesh: usize,
    pub pivot: Vec3,
    pub axis: Vec3,
    /// Radians when it is open.
    pub swing: f32,
    pub yaw: f32,
}

pub struct Pane {
    pub mesh: usize,
    pub part: Option<usize>,
    pub local: Mat4,
}

/// Where to walk: a rectangle whose height changes along it.
#[derive(Copy, Clone, Debug)]
pub struct Floor {
    pub lo: Vec2,
    pub hi: Vec2,
    /// Height in the middle, and how much it rises per meter along x and z.
    pub mid: f32,
    pub slope: Vec2,
}

impl Floor {
    pub fn height(&self, p: Vec2) -> f32 {
        self.mid + (p.clamp(self.lo, self.hi) - (self.lo + self.hi) * 0.5).dot(self.slope)
    }

    pub fn holds(&self, p: Vec2, spare: f32) -> bool {
        p.cmpge(self.lo - spare).all() && p.cmple(self.hi + spare).all()
    }
}

pub struct Lamp {
    pub color: [f32; 3],
    pub at: Vec3,
    pub radius: f32,
}

pub struct Flash {
    pub mesh: usize,
    pub color: [f32; 3],
    pub at: Vec3,
}

#[derive(Default)]
pub struct Kit {
    pub bodies: Vec<usize>,
    pub pieces: Vec<(usize, Mat4)>,
    pub parts: Vec<Part>,
    pub panes: Vec<Pane>,
    pub wheels: Vec<(usize, Vec3)>,
    pub solids: Vec<(Option<usize>, Aabb)>,
    pub floors: Vec<Floor>,
    pub lamps: Vec<Lamp>,
    pub flashes: Vec<Flash>,
}

struct Library {
    kits: Vec<Kit>,
    /// Kit and node of each mesh.
    nodes: Vec<(usize, String)>,
    panes: Vec<bool>,
}

fn library() -> &'static Library {
    static ALL: OnceLock<Library> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = Library { kits: Vec::new(), nodes: Vec::new(), panes: Vec::new() };
        for (k, source) in SOURCES.iter().enumerate() {
            let kit = read(k, source, &mut all);
            all.kits.push(kit);
        }
        all
    })
}

fn read(k: usize, source: &'static Source, all: &mut Library) -> Kit {
    let mut kit = Kit::default();
    let mut mesh = |name: &str, pane: bool| {
        let node = if name.is_empty() { source.name.to_string() } else { format!("{}_{name}", source.name) };
        all.nodes.iter().position(|n| n.0 == k && n.1 == node).unwrap_or_else(|| {
            all.nodes.push((k, node));
            all.panes.push(pane);
            all.nodes.len() - 1
        })
    };
    let lines: Vec<Vec<&'static str>> = source.plan.lines().map(|l| l.split_whitespace().collect()).collect();
    let n = |l: &[&str], i: usize| l[i].parse::<f32>().unwrap_or_else(|_| panic!("{}: {l:?}", source.name));
    let v = |l: &[&str], i: usize| Vec3::new(n(l, i), n(l, i + 1), n(l, i + 2));
    let place = |l: &[&str], i: usize| Mat4::from_translation(v(l, i)) * Mat4::from_rotation_y(n(l, i + 3).to_radians());
    kit.bodies.push(mesh("", false));
    for l in lines.iter().filter(|l| l[0] == "part") {
        let shared = l.get(9).copied();
        kit.parts.push(Part { name: l[1], mesh: mesh(shared.unwrap_or(l[1]), false), pivot: v(l, 2), axis: v(l, 5), swing: n(l, 8).to_radians(), yaw: if shared.is_some() { n(l, 10).to_radians() } else { 0.0 } });
    }
    let part = |kit: &Kit, name: &str| (name != "-").then(|| kit.parts.iter().position(|p| p.name == name).unwrap_or_else(|| panic!("{} has no part {name}", source.name)));
    for l in &lines {
        match l[0] {
            "part" => {}
            "body" => kit.bodies.push(mesh(l[1], false)),
            "piece" => kit.pieces.push((mesh(l[1], false), place(l, 2))),
            "pane" => {
                let shared = l.get(3).copied();
                let pane = Pane { mesh: mesh(shared.unwrap_or(l[1]), true), part: part(&kit, l[2]), local: if shared.is_some() { place(l, 4) } else { Mat4::IDENTITY } };
                kit.panes.push(pane);
            }
            "wheel" => kit.wheels.push((mesh(l[1], false), v(l, 2))),
            "solid" => kit.solids.push((part(&kit, l[1]), Aabb { min: v(l, 2), max: v(l, 5) })),
            "floor" => {
                let (lo, hi) = (Vec2::new(n(l, 1), n(l, 2)), Vec2::new(n(l, 3), n(l, 4)));
                let (a, b) = (n(l, 5), n(l, 6));
                let along = if l[7] == "x" { Vec2::X } else { Vec2::Y };
                kit.floors.push(Floor { lo, hi, mid: (a + b) * 0.5, slope: along * ((b - a) / (hi - lo).dot(along)) });
            }
            "lamp" => kit.lamps.push(Lamp { color: v(l, 1).into(), at: v(l, 4), radius: n(l, 7) }),
            "flash" => kit.flashes.push(Flash { mesh: mesh(l[1], false), color: v(l, 2).into(), at: v(l, 5) }),
            other => panic!("{}: what is `{other}`?", source.name),
        }
    }
    kit
}

pub fn kit(id: KitId) -> &'static Kit {
    &library().kits[id as usize]
}

/// How many meshes there are among all the kits.
pub fn count() -> usize {
    library().nodes.len()
}

/// Position of the first one in the list of the renderer.
pub fn first() -> usize {
    foliage::first() + foliage::count() + custom::MOST_TILES + STUDIO_SLOTS
}

pub fn index(mesh: usize) -> MeshIndex {
    MeshIndex(first() + mesh)
}

fn meshes() -> &'static [MeshData] {
    static ALL: OnceLock<Vec<MeshData>> = OnceLock::new();
    ALL.get_or_init(|| {
        let lib = library();
        let mut out = Vec::with_capacity(count());
        for (k, source) in SOURCES.iter().enumerate() {
            let names: Vec<&str> = lib.nodes.iter().filter(|n| n.0 == k).map(|n| n.1.as_str()).collect();
            out.extend(blender::load(&[source.glb], &names));
        }
        for (mesh, _) in out.iter_mut().zip(&lib.panes).filter(|(_, pane)| **pane) {
            for v in &mut mesh.vertices {
                v.color[3] = MAT_GLASS;
            }
        }
        out
    })
}

pub fn build(mesh: usize) -> MeshData {
    meshes()[mesh].clone()
}

pub fn traits(mesh: usize) -> MeshTraits {
    let pane = library().panes[mesh];
    MeshTraits { kind: if pane { MeshKind::Full } else { MeshKind::Thin }, casts_shadow: !pane, water: pane, ..Default::default() }
}

/// Middle and radius of each mesh.
pub fn bounds(mesh: usize) -> (Vec3, f32) {
    let (mid, size) = extent(mesh);
    (mid, size.length() * 0.5)
}

pub fn size(mesh: usize) -> Vec3 {
    extent(mesh).1
}

fn extent(mesh: usize) -> (Vec3, Vec3) {
    static ALL: OnceLock<Vec<(Vec3, Vec3)>> = OnceLock::new();
    ALL.get_or_init(|| {
        meshes()
            .iter()
            .map(|m| {
                let (lo, hi) = m.vertices.iter().fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())));
                ((lo + hi) * 0.5, hi - lo)
            })
            .collect()
    })[mesh]
}

/// Meters along a ray, in the axes of the mesh, to one of its triangles.
pub fn hit(mesh: usize, origin: Vec3, dir: Vec3) -> Option<f32> {
    let m = &meshes()[mesh];
    let mut best: Option<f32> = None;
    for t in m.indices.chunks_exact(3) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(m.vertices[i as usize].position));
        let (e, f) = (b - a, c - a);
        let p = dir.cross(f);
        let det = e.dot(p);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = origin - a;
        let (u, q) = (s.dot(p) / det, s.cross(e));
        let (w, d) = (dir.dot(q) / det, f.dot(q) / det);
        if u >= 0.0 && w >= 0.0 && u + w <= 1.0 && d > 0.0 && best.is_none_or(|b| d < b) {
            best = Some(d);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [KitId; 6] = [KitId::Taxi, KitId::Ambulance, KitId::Firetruck, KitId::House, KitId::StudioTaxi, KitId::StudioAmbulance];

    #[test]
    fn every_kit_has_doors_glass_and_its_real_size() {
        for (id, doors, panes, length) in [(KitId::Taxi, 4, 7, 5.5), (KitId::Ambulance, 5, 12, 7.1), (KitId::Firetruck, 6, 8, 9.6), (KitId::House, 9, 40, 13.6), (KitId::StudioTaxi, 4, 7, 5.5), (KitId::StudioAmbulance, 5, 12, 7.1)] {
            let k = kit(id);
            assert_eq!(k.parts.len(), doors, "{id:?}");
            assert!(k.panes.len() >= panes, "{id:?} has {} panes", k.panes.len());
            let (lo, hi) = k.bodies.iter().flat_map(|&m| &meshes()[m].vertices).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), v| (lo.min(v.position.into()), hi.max(v.position.into())));
            assert!((hi.z - lo.z - length).abs() < 0.4, "{id:?} is {} m long", hi.z - lo.z);
            assert!(k.solids.iter().any(|s| s.0.is_none()));
            for p in 0..doors {
                assert!(k.solids.iter().any(|s| s.0 == Some(p)) || id == KitId::Firetruck, "{id:?}: nothing stops people at {}", k.parts[p].name);
            }
        }
    }

    /// Doors turn around an edge, not around their middle, and the panes go with them.
    #[test]
    fn doors_turn_around_their_hinge() {
        for id in ALL {
            for p in &kit(id).parts {
                let (mid, radius) = bounds(p.mesh);
                let side = Vec2::new(mid.x, mid.z).length();
                assert!(side > radius * 0.25, "{id:?} {}: hinge {side} m from its middle", p.name);
            }
        }
    }

    #[test]
    fn meshes_fit_in_the_engine() {
        for (k, m) in meshes().iter().enumerate() {
            assert!(!m.indices.is_empty() && m.vertices.len() <= 65_535, "{}: {} vertices", library().nodes[k].1, m.vertices.len());
            assert!(m.vertices.iter().all(|v| v.normal[3] == 0), "{} keeps a mark", library().nodes[k].1);
        }
    }

    #[test]
    fn a_shot_finds_the_windshield() {
        for id in [KitId::Taxi, KitId::StudioTaxi] {
            let k = kit(id);
            let hits = k.panes.iter().filter(|p| hit(p.mesh, Vec3::new(0.2, 1.15, 4.0), Vec3::NEG_Z).is_some()).count();
            assert!(hits >= 2, "{id:?}: only {hits} panes from front to back");
            assert!(k.panes.iter().all(|p| p.part.is_some() || hit(p.mesh, Vec3::new(0.0, 5.0, 4.0), Vec3::NEG_Z).is_none()));
        }
    }

    /// The stairs of the house join both floors.
    #[test]
    fn stairs_reach_the_upper_floor() {
        let floors = &kit(KitId::House).floors;
        let mut feet = 0.0f32;
        let mut p = Vec2::new(2.05, 8.6);
        let mut walk = |to: Vec2, want: f32| {
            for _ in 0..200 {
                p += (to - p).clamp_length_max(0.1);
                feet = floors.iter().filter(|f| f.holds(p, 0.0)).map(|f| f.height(p)).filter(|h| *h <= feet + 0.45).fold(0.0, f32::max);
            }
            assert!((feet - want).abs() < 0.05, "at {p} the feet are at {feet}, not {want}");
        };
        walk(Vec2::new(2.05, 6.0), 0.58);
        walk(Vec2::new(2.6, 3.9), 0.60);
        walk(Vec2::new(4.4, 3.9), 0.60);
        walk(Vec2::new(4.4, -0.8), 3.50);
        walk(Vec2::new(2.0, 1.0), 3.50);
    }
}
