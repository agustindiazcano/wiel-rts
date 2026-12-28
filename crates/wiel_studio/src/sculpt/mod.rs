//! `wiel_studio sculpt`: models written as JSON, made on the CPU alone. No GPU, no neural network.
//!
//! A file has `curves`, `fields` and `looks` with names, and `parts` that use them. A `kit` becomes a
//! `.glb` with the colors in its vertices and a plan of its doors, glass and wheels; a `person`, a textured
//! character of the engine (`.chr` and `.tex`) that can play every movement of the game.

pub mod atlas;
pub mod bvh;
pub mod cloth;
pub mod expr;
pub mod field;
pub mod font;
pub mod kit;
pub mod mesher;
pub mod paint;
pub mod person;
pub mod shapes;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use glam::{Mat4, Quat, Vec2, Vec3};
use serde::Deserialize;

use expr::{Curve, Program, Scope};
use field::{Field, Library, Shape, View};
use paint::{Look, LookIr};
use shapes::Mesh;

thread_local! {
    /// Threads that this one may use: fewer when several parts are made at once
    static THREADS: std::cell::Cell<usize> = std::cell::Cell::new(std::thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(1).clamp(1, 12));
}

/// Runs `f` for each number below `n` on several threads, and keeps the order.
pub fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = THREADS.get();
    let chunk = (n / (threads * 8)).max(1);
    if threads == 1 || n < 256 && chunk < 2 && n < threads {
        return (0..n).map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, Vec<T>)> = std::thread::scope(|s| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let from = next.fetch_add(chunk, Ordering::Relaxed);
                if from >= n {
                    return mine;
                }
                mine.push((from, (from..(from + chunk).min(n)).map(&f).collect()));
            }
        };
        let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        all.into_iter().flat_map(|t| t.join().expect("a thread of the sculptor failed")).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().flat_map(|d| d.1).collect()
}

/// Parts as they come out of the slow steps, by what they are made from: a second run only makes what changed.
pub struct Cache {
    folder: Option<std::path::PathBuf>,
    keys: Vec<u64>,
}

/// Changes when the same source gives another mesh.
const CACHE_VERSION: u32 = 1;

impl Cache {
    pub fn none() -> Self {
        Self { folder: None, keys: Vec::new() }
    }

    fn new(raw: &serde_json::Value, folder: &Path) -> Self {
        use std::hash::{Hash, Hasher};
        let shared = format!("{} {}", raw["curves"], raw["fields"]);
        let keys = raw["parts"].as_array().into_iter().flatten().map(|p| {
            let source = p["source"].to_string();
            let mut h = std::hash::DefaultHasher::new();
            CACHE_VERSION.hash(&mut h);
            source.hash(&mut h);
            p["faces"].to_string().hash(&mut h);
            p["error"].to_string().hash(&mut h);
            if source.contains("\"op\"") {
                shared.hash(&mut h);
            }
            h.finish()
        });
        Self { keys: keys.collect(), folder: Some(folder.join("cache")) }
    }

    fn read(&self, part: usize) -> Option<Vec<Mesh>> {
        let bytes = std::fs::read(self.folder.as_ref()?.join(format!("{:016x}", self.keys[part]))).ok()?;
        let words: Vec<u32> = bytes.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let (mut at, mut out) = (0, Vec::new());
        while at < words.len() {
            let (n, t) = (words[at] as usize, *words.get(at + 1)? as usize);
            let (points, tris) = words.get(at + 2..at + 2 + (n + t) * 3)?.split_at(n * 3);
            out.push(Mesh { points: points.chunks_exact(3).map(|p| Vec3::new(f32::from_bits(p[0]), f32::from_bits(p[1]), f32::from_bits(p[2]))).collect(), tris: tris.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect() });
            at += 2 + (n + t) * 3;
        }
        Some(out)
    }

    fn write(&self, part: usize, meshes: &[&Mesh]) {
        let Some(folder) = &self.folder else { return };
        let mut out = Vec::new();
        for m in meshes {
            out.extend((m.points.len() as u32).to_le_bytes());
            out.extend((m.tris.len() as u32).to_le_bytes());
            m.points.iter().flat_map(|p| p.to_array()).for_each(|v| out.extend(v.to_le_bytes()));
            m.tris.iter().flatten().for_each(|v| out.extend(v.to_le_bytes()));
        }
        // Without it, the next run is only slower
        let _ = std::fs::create_dir_all(folder).and_then(|_| std::fs::write(folder.join(format!("{:016x}", self.keys[part])), out));
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SculptIr {
    pub name: String,
    pub kind: Kind,
    #[serde(default)]
    pub curves: BTreeMap<String, Vec<[f32; 2]>>,
    /// In order: each one can use those before it
    #[serde(default)]
    pub fields: Vec<(String, Shape)>,
    #[serde(default)]
    pub looks: BTreeMap<String, LookIr>,
    pub parts: Vec<PartIr>,
    /// Kits: lines of the plan, and where the origin of each node is
    #[serde(default)]
    pub plan: Vec<String>,
    #[serde(default)]
    pub pivots: BTreeMap<String, [f32; 3]>,
    /// People: place of the left shoulder and of the neck from the hips
    #[serde(default)]
    pub shoulder: [f32; 3],
    #[serde(default)]
    pub neck: [f32; 3],
    #[serde(default = "texture_size")]
    pub size: usize,
}

fn texture_size() -> usize {
    2048
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Kit,
    Person,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartIr {
    pub source: Source,
    pub look: String,
    /// Triangles that are wanted; 0 leaves only what `error` asks for
    #[serde(default)]
    pub faces: usize,
    #[serde(default = "fine_error")]
    pub error: f32,
    /// Where it goes: column by column
    #[serde(default)]
    pub matrix: Option<[f32; 16]>,
    #[serde(default)]
    pub at: [f32; 3],
    #[serde(default)]
    pub turn: [f32; 3],
    /// Also on the other side of x = 0
    #[serde(default)]
    pub mirror: bool,
    #[serde(default = "crease")]
    pub smooth: f32,
    /// How much the corners darken
    #[serde(default = "whole")]
    pub ao: f32,

    /// Kits: node, node of its mirror, material (`paint.gloss`), and longest edge
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub twin: Option<String>,
    #[serde(default = "plain")]
    pub material: String,
    #[serde(default)]
    pub dice: f32,

    /// People: what moves it, sheet of the texture, size on it, and a formula of its small relief
    #[serde(default)]
    pub rig: String,
    #[serde(default = "second")]
    pub layer: usize,
    #[serde(default = "whole")]
    pub dense: f32,
    #[serde(default)]
    pub relief: Option<String>,
}

fn fine_error() -> f32 {
    0.0015
}
fn crease() -> f32 {
    40.0
}
fn whole() -> f32 {
    1.0
}
fn plain() -> String {
    "plain".into()
}
fn second() -> usize {
    1
}
fn yes() -> bool {
    true
}
fn far() -> f32 {
    4.0
}
fn five() -> f32 {
    0.05
}
fn three_mm() -> f32 {
    0.003
}
fn twelve() -> usize {
    12
}
fn two() -> usize {
    2
}
fn none() -> String {
    "0".into()
}

#[derive(Debug, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case", deny_unknown_fields)]
pub enum Source {
    /// A distance field, in cells of `cell` meters
    Field { shape: Shape, cell: f32, #[serde(default = "yes")] sharp: bool, #[serde(default = "far")] reach: f32 },
    /// A garment that falls on a body
    Cloth {
        cloth: Shape,
        body: Shape,
        #[serde(default = "none")]
        pin: String,
        #[serde(default = "none")]
        open: String,
        slack: [String; 3],
        cell: f32,
        steps: usize,
        #[serde(default = "five")]
        bend: f32,
        out: f32,
    },
    /// Triangles of an `.obj` file
    Mesh { file: String, #[serde(default = "whole")] scale: f32, #[serde(default)] at: [f32; 3] },
    Box { size: [f32; 3], #[serde(default)] round: f32, #[serde(default = "two")] segments: usize },
    /// Pairs of how far along the axis and radius
    Lathe { profile: Vec<[f32; 2]>, a: [f32; 3], b: [f32; 3], #[serde(default = "twelve")] sides: usize },
    Tube { points: Vec<[f32; 3]>, r: f32, #[serde(default = "twelve")] sides: usize, #[serde(default = "two")] steps: usize },
    Prism { outline: Vec<[f32; 2]>, view: View, a: f32, b: f32, #[serde(default)] corner: f32 },
    /// Flat drawings stuck to a shape
    Decal { outlines: Vec<Vec<[f32; 2]>>, view: View, on: Shape, #[serde(default)] corner: f32, #[serde(default = "three_mm")] lift: f32, #[serde(default = "five")] step: f32, #[serde(default = "far")] eye: f32 },
    /// Bands along lines, stuck to a shape
    Line { paths: Vec<Vec<[f32; 2]>>, wide: f32, #[serde(default)] closed: bool, view: View, on: Shape, #[serde(default)] corner: f32, #[serde(default = "three_mm")] lift: f32, #[serde(default = "five")] step: f32, #[serde(default = "far")] eye: f32 },
    /// Letters; without `on` they are flat, at z = 0, looking to +Z
    Text { words: String, tall: f32, #[serde(default)] at: [f32; 2], #[serde(default = "whole")] wide: f32, #[serde(default)] flip: bool, #[serde(default = "front")] view: View, #[serde(default)] on: Option<Shape>, #[serde(default = "three_mm")] lift: f32, #[serde(default = "far")] eye: f32 },
}

fn front() -> View {
    View::Front
}

/// What the surface of a part is taken from, when it is finer than its triangles.
pub enum Detail {
    None,
    Field(Arc<Field>, f32),
    Fine(Arc<cloth::Fine>),
}

/// A part that is already a mesh, in its place.
pub struct Part {
    pub mesh: Mesh,
    pub detail: Detail,
    /// To the axes of the part
    pub inverse: Mat4,
    pub look: usize,
    pub ir: usize,
    pub node: String,
    pub relief: Option<Arc<Program>>,
}

pub struct Model {
    pub ir: SculptIr,
    pub parts: Vec<Part>,
    pub looks: Vec<Look>,
}

fn triangles(outlines: &[Vec<Vec2>]) -> (Vec<Vec2>, Vec<[u32; 3]>) {
    let (mut points, mut tris) = (Vec::new(), Vec::new());
    for o in outlines {
        let n = points.len() as u32;
        tris.extend(shapes::filled(o).into_iter().map(|t| t.map(|i| i + n)));
        points.extend(o);
    }
    (points, tris)
}

fn flat(points: &[[f32; 2]], corner: f32) -> Vec<Vec2> {
    shapes::rounded(&points.iter().map(|p| Vec2::from(*p)).collect::<Vec<_>>(), corner, 4)
}

fn build(p: &PartIr, lib: &Library, cache: &Cache, i: usize) -> Result<(Mesh, Detail), String> {
    let v = |a: &[f32; 3]| Vec3::from(*a);
    let field = |s: &Shape| Field::new(s, lib);
    let program = |t: &str| Program::parse(t, &lib.curves, &mut Scope::default());
    let plain = |m: Mesh| (m, Detail::None);
    Ok(match &p.source {
        Source::Field { shape, cell, sharp, reach } => {
            let f = field(shape)?;
            let few = cache.read(i).and_then(|mut m| m.pop()).unwrap_or_else(|| {
                let few = mesher::fewer(&mesher::mesh(&f, *cell, *sharp, *reach), p.faces, p.error);
                cache.write(i, &[&few]);
                few
            });
            (few, Detail::Field(Arc::new(f), *cell))
        }
        Source::Cloth { cloth, body, pin, open, slack, cell, steps, bend, out } => {
            let g = cloth::Garment { cloth: field(cloth)?, body: field(body)?, pin: program(pin)?, open: program(open)?, slack: [program(&slack[0])?, program(&slack[1])?, program(&slack[2])?], cell: *cell, steps: *steps, bend: *bend, out: *out };
            let [m, few] = cache.read(i).and_then(|m| m.try_into().ok()).unwrap_or_else(|| {
                let m = cloth::drape(&g);
                let few = mesher::fewer(&m, p.faces, p.error);
                cache.write(i, &[&m, &few]);
                [m, few]
            });
            let few = cloth::hemmed(&few, 0.012);
            (few, Detail::Fine(Arc::new(cloth::Fine::new(&m, 0.006, 0.55, 30))))
        }
        Source::Mesh { file, scale, at } => {
            let m = shapes::read_obj(&lib.folder.join(file), *scale, v(at))?.welded(1e-6);
            let few = cache.read(i).and_then(|mut m| m.pop()).unwrap_or_else(|| {
                let few = mesher::fewer(&m, p.faces, p.error);
                cache.write(i, &[&few]);
                few
            });
            (few, Detail::Fine(Arc::new(cloth::Fine::new(&m, 0.0022, 0.42, 26))))
        }
        Source::Box { size, round, segments } => plain(shapes::boxed(v(size), *round, *segments)),
        Source::Lathe { profile, a, b, sides } => plain(shapes::lathe(profile, v(a), v(b), *sides)),
        Source::Tube { points, r, sides, steps } => plain(shapes::tube(&field::curved(&points.iter().map(v).collect::<Vec<_>>(), *steps), *r, *sides)),
        Source::Prism { outline, view, a, b, corner } => plain(shapes::prism(&flat(outline, *corner), *view, *a, *b)),
        Source::Decal { outlines, view, on, corner, lift, step, eye } => {
            let (points, tris) = triangles(&outlines.iter().map(|o| flat(o, *corner)).collect::<Vec<_>>());
            plain(shapes::project(&points, &tris, *view, &field(on)?, *lift, *step, *eye))
        }
        Source::Line { paths, wide, closed, view, on, corner, lift, step, eye } => {
            let f = field(on)?;
            let mut m = Mesh::default();
            for path in paths {
                let path = if *closed { flat(path, *corner) } else { path.iter().map(|p| Vec2::from(*p)).collect() };
                let (points, tris) = shapes::band(&path, *wide, *closed, *step);
                m.join(&shapes::project(&points, &tris, *view, &f, *lift, *step, *eye));
            }
            plain(m)
        }
        Source::Text { words, tall, at, wide, flip, view, on, lift, eye } => {
            // A text is read from its own side
            let side = if matches!(view, View::Side | View::Back) != *flip { -1.0 } else { 1.0 };
            let (mut points, tris) = triangles(&font::outlines(words, *tall));
            points.iter_mut().for_each(|p| *p = Vec2::new(p.x * wide * side, p.y) + Vec2::from(*at));
            match on {
                Some(s) => plain(shapes::project(&points, &tris, *view, &field(s)?, *lift, 0.08, *eye)),
                None => {
                    let mut m = Mesh { points: points.iter().map(|p| p.extend(0.0)).collect(), tris };
                    for t in 0..m.tris.len() {
                        if m.face(t).z < 0.0 {
                            m.tris[t].swap(1, 2);
                        }
                    }
                    plain(m)
                }
            }
        }
    })
}

pub fn read(path: &Path) -> Result<Model, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let ir: SculptIr = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let folder = path.parent().unwrap_or(Path::new("."));
    let cache = Cache::new(&serde_json::from_str(&text).map_err(|e| e.to_string())?, folder);
    model(ir, folder, &cache)
}

/// Builds every part. `folder` is where the files that it names are.
pub fn model(ir: SculptIr, folder: &Path, cache: &Cache) -> Result<Model, String> {
    let mut lib = Library { folder: folder.into(), ..Default::default() };
    lib.curves = ir.curves.iter().map(|(n, k)| (n.clone(), Curve::new(k))).collect();
    for (name, shape) in &ir.fields {
        let began = std::time::Instant::now();
        let f = Field::new(shape, &lib).map_err(|e| format!("field `{name}`: {e}"))?;
        if began.elapsed().as_secs_f32() > 0.5 {
            eprintln!("[sculpt] field `{name}` in {:.1} s", began.elapsed().as_secs_f32());
        }
        lib.fields.insert(name.clone(), Arc::new(f));
    }
    let names: Vec<&String> = ir.looks.keys().collect();
    let looks = ir.looks.iter().map(|(n, l)| Look::new(l, &lib).map_err(|e| format!("look `{n}`: {e}"))).collect::<Result<Vec<_>, _>>()?;
    // Several parts at once: the slow ones do not wait for each other
    let next = AtomicUsize::new(0);
    let share = THREADS.get().div_ceil(3).max(1);
    let mut built: Vec<Option<Result<(Mesh, Detail), String>>> = ir.parts.iter().map(|_| None).collect();
    std::thread::scope(|s| {
        let work = || {
            THREADS.set(share);
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(p) = ir.parts.get(i) else { return mine };
                let began = std::time::Instant::now();
                let made = build(p, &lib, cache, i);
                if began.elapsed().as_secs_f32() > 3.0 {
                    eprintln!("[sculpt] part {i} ({}) took {:.1} s", p.look, began.elapsed().as_secs_f32());
                }
                mine.push((i, made));
            }
        };
        let all: Vec<_> = (0..3).map(|_| s.spawn(work)).collect();
        for t in all {
            t.join().expect("a thread of the sculptor failed").into_iter().for_each(|(i, m)| built[i] = Some(m));
        }
    });
    let mut parts = Vec::new();
    for (i, (p, made)) in ir.parts.iter().zip(built).enumerate() {
        let tell = |e: String| format!("part {i} ({}): {e}", p.look);
        let look = names.iter().position(|n| **n == p.look).ok_or_else(|| tell("nobody knows its look".into()))?;
        let (mesh, detail) = made.expect("every part was made").map_err(tell)?;
        if mesh.tris.is_empty() {
            return Err(tell("it is empty".into()));
        }
        let m = p.matrix.map_or_else(|| Mat4::from_rotation_translation(Quat::from_mat3(&field::turned(p.turn)), p.at.into()), |m| Mat4::from_cols_array(&m));
        let relief = p.relief.as_ref().map(|t| Program::parse(t, &lib.curves, &mut Scope::default()).map(Arc::new)).transpose().map_err(tell)?;
        let mut put = |m: Mat4, detail: Detail, node: &str| parts.push(Part { mesh: mesh.moved(m), detail, inverse: m.inverse(), look, ir: i, node: node.into(), relief: relief.clone() });
        if p.mirror {
            let same = match &detail {
                Detail::None => Detail::None,
                Detail::Field(f, c) => Detail::Field(f.clone(), *c),
                Detail::Fine(f) => Detail::Fine(f.clone()),
            };
            put(Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)) * m, same, p.twin.as_deref().unwrap_or(&p.node));
        }
        put(m, detail, &p.node);
    }
    Ok(Model { ir, parts, looks })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_keep_the_order() {
        assert_eq!(parallel(1000, |i| i * 2), (0..1000).map(|i| i * 2).collect::<Vec<_>>());
        assert!(parallel(0, |i| i).is_empty());
    }

    #[test]
    fn a_wrong_file_says_what_is_wrong() {
        let read = |parts: &str| model(serde_json::from_str(&format!(r##"{{"name":"T","kind":"kit","looks":{{"a":{{"base":"#FFFFFF"}}}},"parts":[{parts}]}}"##)).unwrap(), Path::new("."), &Cache::none()).err().unwrap();
        assert!(read(r#"{"source":{"from":"box","size":[1,1,1]},"look":"b"}"#).contains("look"));
        assert!(read(r#"{"source":{"from":"field","cell":0.1,"shape":{"op":"use","name":"door"}},"look":"a"}"#).contains("door"));
    }
}
