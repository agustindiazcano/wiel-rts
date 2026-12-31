//! Models that were made for one map, while it is edited or before: an agent sculpts one, the game takes it
//! and it can be placed at once, by the agent and by the author. They travel in the folder of the map, `models/`.
//!
//! The list of meshes of the renderer has `SLOTS` places for them. A model keeps its place while the map is open.
use std::path::Path;
use std::sync::Mutex;

use glam::Vec3;
use serde::{Deserialize, Serialize};
use wiel_engine::mesh::gltf::load_glb;
use wiel_engine::mesh::{optimize, MeshKind, MeshTraits, OptimizedMesh};
use wiel_engine::types::MeshData;

use super::dice::shared;
use super::ids::MeshId;
use super::models::blender;
use super::world::Kit;

/// How many a map can have.
pub const SLOTS: usize = 24;
/// The names on the map start with this, so that none is ever that of a model of the game.
pub const PREFIX: &str = "made_";
const INDEX: &str = "models.json";
const MOST_TRIANGLES: usize = 30_000;
const MOST_BYTES: usize = 8 << 20;
/// Meters of the longest side.
const SIZES: std::ops::RangeInclusive<f32> = 0.1..=60.0;

const PLACES: [MeshId; SLOTS] = [
    MeshId::Crafted0, MeshId::Crafted1, MeshId::Crafted2, MeshId::Crafted3, MeshId::Crafted4, MeshId::Crafted5, MeshId::Crafted6, MeshId::Crafted7,
    MeshId::Crafted8, MeshId::Crafted9, MeshId::Crafted10, MeshId::Crafted11, MeshId::Crafted12, MeshId::Crafted13, MeshId::Crafted14, MeshId::Crafted15,
    MeshId::Crafted16, MeshId::Crafted17, MeshId::Crafted18, MeshId::Crafted19, MeshId::Crafted20, MeshId::Crafted21, MeshId::Crafted22, MeshId::Crafted23,
];

/// What a model says besides its triangles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    /// Small letters, numbers and `_`, without `PREFIX`.
    pub name: String,
    /// What its button says.
    #[serde(default)]
    pub label: String,
    /// Box that nobody walks through, in meters. The whole model if missing; zeros for one that stops nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solid: Option<[f32; 3]>,
    /// Whether that box stops bullets too.
    #[serde(default = "yes")]
    pub stops_bullets: bool,
}

fn yes() -> bool {
    true
}

#[derive(Clone)]
struct Model {
    card: Card,
    kit: &'static Kit,
    glb: Vec<u8>,
    /// The file it was sculpted from, to change it later.
    recipe: Vec<u8>,
    /// Its mesh has to be sent to the renderer.
    fresh: bool,
}

shared! {
    /// Those of the map that is open.
    models: Mutex<Vec<Model>> = Mutex::new(Vec::new())
}

fn all<R>(f: impl FnOnce(&mut Vec<Model>) -> R) -> R {
    models(|m| f(&mut m.lock().unwrap_or_else(|e| e.into_inner())))
}

pub fn kits() -> Vec<&'static Kit> {
    all(|m| m.iter().map(|m| m.kit).collect())
}

pub fn kit(name: &str) -> Option<&'static Kit> {
    name.starts_with(PREFIX).then(|| all(|m| m.iter().map(|m| m.kit).find(|k| k.name == name)))?
}

/// Whether some model is not on the screen yet.
pub fn is_waiting() -> bool {
    all(|m| m.iter().any(|m| m.fresh))
}

/// The list of meshes was made again, without these.
pub fn send_again() {
    all(|m| m.iter_mut().for_each(|m| m.fresh = true));
}

/// Meshes that changed since the last time, with their places.
pub fn take_fresh() -> Vec<(MeshId, OptimizedMesh)> {
    let fresh: Vec<(MeshId, Vec<u8>)> = all(|m| m.iter_mut().filter_map(|m| std::mem::take(&mut m.fresh).then(|| (m.kit.mesh, m.glb.clone()))).collect());
    fresh.into_iter().filter_map(|(id, glb)| Some((id, optimize(read(&glb).ok()?, MeshTraits { kind: MeshKind::Thin, ..Default::default() })))).collect()
}

/// Triangles of a `.glb`: all of its nodes together.
fn read(glb: &[u8]) -> Result<MeshData, String> {
    if glb.len() > MOST_BYTES {
        return Err(format!("the model takes {} MB, and the most is {}", glb.len() >> 20, MOST_BYTES >> 20));
    }
    let mut out = [None];
    load_glb(glb, |_| Some(0), &mut out)?;
    let [mesh] = out;
    let mut mesh = mesh.filter(|m| !m.indices.is_empty()).ok_or("the model has no triangles")?;
    if mesh.indices.len() > MOST_TRIANGLES * 3 {
        return Err(format!("the model has {} triangles, and the most is {MOST_TRIANGLES}: use larger cells or fewer 'faces'", mesh.indices.len() / 3));
    }
    if mesh.indices.len() % 3 != 0 || mesh.indices.iter().any(|&i| i as usize >= mesh.vertices.len()) || mesh.vertices.iter().any(|v| v.position.iter().any(|c| !c.is_finite())) {
        return Err("the triangles of the model make no sense".into());
    }
    blender::mark_materials(&mut mesh);
    Ok(mesh)
}

pub fn check_name(name: &str) -> Result<(), String> {
    let fine = name.starts_with(|c: char| c.is_ascii_lowercase()) && name.len() <= 24 && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    // Windows keeps these names for itself
    let device = matches!(name, "con" | "prn" | "aux" | "nul") || name.len() == 4 && (name.starts_with("com") || name.starts_with("lpt"));
    if fine && !device { Ok(()) } else { Err(format!("'{name}' cannot be the name of a model: up to 24 small letters, numbers and _, and a letter first")) }
}

fn make_kit(card: &Card, mesh: &MeshData, place: MeshId) -> Result<Kit, String> {
    let (lo, hi) = mesh.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let size = hi - lo;
    if !SIZES.contains(&size.max_element()) {
        return Err(format!("the model is {:.2} x {:.2} x {:.2} meters: its longest side goes from {} to {}", size.x, size.y, size.z, SIZES.start(), SIZES.end()));
    }
    if card.solid.is_some_and(|s| s.iter().any(|v| !v.is_finite() || !(0.0..=*SIZES.end()).contains(v))) {
        return Err(format!("'solid' is [x, y, z] in meters, from 0 to {}", SIZES.end()));
    }
    // The box goes around the origin of the model, which is what the maps place.
    let whole = Vec3::new(lo.x.abs().max(hi.x.abs()) * 2.0, hi.y, lo.z.abs().max(hi.z.abs()) * 2.0);
    let solid = card.solid.map_or(whole, Vec3::from);
    let mid = (lo.y + hi.y) * 0.5;
    let radius = mesh.vertices.iter().map(|v| Vec3::from(v.position).distance(Vec3::Y * mid)).fold(0.0, f32::max);
    let label: String = if card.label.trim().is_empty() { &card.name } else { card.label.trim() }.to_ascii_uppercase().replace('_', " ");
    Ok(Kit {
        name: format!("{PREFIX}{}", card.name).leak(),
        label: label.chars().filter(|c| c.is_ascii_alphanumeric() || " :-()/.%<>+!&".contains(*c)).take(12).collect::<String>().leak(),
        mesh: place,
        scale: Vec3::ONE,
        color: [1.0; 4],
        solid: (solid.min_element() > 0.0).then_some(solid),
        stops_bullets: card.stops_bullets && solid.min_element() > 0.0,
        bounds: Some((mid, radius.max(0.35))),
    })
}

/// Takes a model, or another version of one that is there. Its kit stays in memory until the game closes: it is
/// small, and what is on the map points to it.
pub fn add(card: Card, glb: Vec<u8>, recipe: Vec<u8>) -> Result<&'static Kit, String> {
    check_name(&card.name)?;
    let mesh = read(&glb)?;
    all(|m| {
        let there = m.iter().position(|m| m.card.name == card.name);
        let k = there.unwrap_or(m.len());
        // Those that were taken away left their places
        let place = there.map(|k| m[k].kit.mesh).or_else(|| PLACES.into_iter().find(|p| m.iter().all(|m| m.kit.mesh != *p)));
        let place = place.ok_or(format!("the map has {SLOTS} models already, which is the most: remove one that is not used"))?;
        let kit: &'static Kit = Box::leak(Box::new(make_kit(&card, &mesh, place)?));
        let model = Model { card, kit, glb, recipe, fresh: true };
        if k < m.len() { m[k] = model } else { m.push(model) }
        Ok(kit)
    })
}

/// Takes a model away. Nothing on the map may use it.
pub fn remove(name: &str) -> bool {
    all(|m| {
        let n = m.len();
        m.retain(|m| m.kit.name != name);
        m.len() < n
    })
}

/// Forgets the models of the map before and reads those in the folder of this one. Says which could not be read.
pub fn open(folder: Option<&Path>) -> Vec<String> {
    all(Vec::clear);
    let Some(dir) = folder.map(|f| f.join("models")) else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(dir.join(INDEX)) else { return Vec::new() };
    let cards: Vec<serde_json::Value> = match serde_json::from_str(&text) {
        Ok(cards) => cards,
        Err(e) => return vec![format!("{INDEX}: {e}")],
    };
    let one = |v: serde_json::Value| {
        let card: Card = serde_json::from_value(v).map_err(|e| format!("{INDEX}: {e}"))?;
        // Before it is part of a path
        check_name(&card.name)?;
        let glb = std::fs::read(dir.join(format!("{}.glb", card.name))).map_err(|e| format!("{}: {e}", card.name))?;
        let recipe = std::fs::read(dir.join(format!("{}.json", card.name))).unwrap_or_default();
        let name = card.name.clone();
        add(card, glb, recipe).map_err(|e| format!("{name}: {e}"))
    };
    cards.into_iter().filter_map(|v| one(v).err()).collect()
}

/// The files of `models/`, with the list of them at the end. Empty if the map has none and never had.
pub fn files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    all(|m| {
        let mut out = Vec::new();
        for m in m.iter() {
            out.push((format!("{}.glb", m.card.name), m.glb.clone()));
            if !m.recipe.is_empty() {
                out.push((format!("{}.json", m.card.name), m.recipe.clone()));
            }
        }
        if !m.is_empty() || folder.join("models").join(INDEX).exists() {
            let cards: Vec<&Card> = m.iter().map(|m| &m.card).collect();
            let mut text = serde_json::to_vec_pretty(&cards).expect("only numbers and words");
            text.push(b'\n');
            out.push((INDEX.into(), text));
        }
        out
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A box of 2 x 1 x 4 meters that `wiel_studio sculpt` made.
    pub const PLANK: &[u8] = include_bytes!("../../sandbox/agent/plank.glb");

    pub fn card(name: &str) -> Card {
        Card { name: name.into(), label: String::new(), solid: None, stops_bullets: true }
    }

    #[test]
    fn a_model_can_be_placed_changed_and_removed() {
        let k = add(card("plank"), PLANK.to_vec(), Vec::new()).unwrap();
        assert_eq!((k.name, k.label, k.mesh), ("made_plank", "PLANK", MeshId::Crafted0));
        assert!(k.solid.unwrap().distance(Vec3::new(2.0, 1.0, 4.0)) < 0.01, "{:?}", k.solid);
        assert!(crate::game::editor::palette::kit("made_plank").is_some());
        assert_eq!(take_fresh().len(), 1);
        assert!(!is_waiting());
        let second = add(card("other"), PLANK.to_vec(), Vec::new()).unwrap();
        assert_eq!(second.mesh, MeshId::Crafted1);
        let flat = add(Card { solid: Some([0.0; 3]), ..card("plank") }, PLANK.to_vec(), Vec::new()).unwrap();
        assert_eq!((flat.mesh, flat.solid), (MeshId::Crafted0, None));
        assert!(remove("made_plank") && !remove("made_plank"));
        assert_eq!(add(card("third"), PLANK.to_vec(), Vec::new()).unwrap().mesh, MeshId::Crafted0);
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for name in ["", "../up", "Upper", "a b", "9a", "nul", "com1", &"a".repeat(25)] {
            assert!(add(card(name), PLANK.to_vec(), Vec::new()).is_err(), "{name}");
        }
        assert!(add(card("a"), b"glTF".to_vec(), Vec::new()).is_err());
        assert!(add(Card { solid: Some([f32::NAN, 1.0, 1.0]), ..card("a") }, PLANK.to_vec(), Vec::new()).is_err());
        assert!(kits().is_empty());
        for k in 0..SLOTS {
            add(card(&format!("m{k}")), PLANK.to_vec(), Vec::new()).unwrap();
        }
        assert!(add(card("one_more"), PLANK.to_vec(), Vec::new()).unwrap_err().contains("24"));
    }

    /// It is saved with the map, comes back with it and stays out of the others. A new version changes what is placed.
    #[test]
    fn models_travel_with_their_map() {
        use crate::game::custom::Recipe;
        use crate::game::Game;
        use serde_json::json;
        let dir = std::env::temp_dir().join(format!("wiel_crafted_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut game = Game::new(1280.0, 720.0);
        game.use_map_folder(dir.clone());
        game.create_made(0, Recipe::default());
        let glb = |_: &str| Ok((PLANK.to_vec(), b"{}".to_vec()));
        assert_eq!(game.change_models(json!({ "name": "plank", "label": "a plank" }), glb).unwrap()["prefab"], "made_plank");
        game.obey("apply", json!({ "upsert": [{ "id": "p", "type": "prop", "prefab": "made_plank", "pos": [12, 0, 9], "yaw_deg": 90, "scale": 1.5 }] })).unwrap();
        let own = kit("made_plank").unwrap();
        let (editor, world) = (&mut game.editor, &mut game.world);
        editor.add(world, own, glam::Vec2::new(-12.0, 9.0), 0.4, 1.0);
        let placed = |game: &Game| game.world.props.iter().filter(|p| p.mesh == MeshId::Crafted0 && !p.is_removed()).map(|p| (p.transform.position, p.yaw(), p.transform.scale.x, p.collider.is_some())).collect::<Vec<_>>();
        let before = placed(&game);
        assert_eq!(before.len(), 2);
        assert!(game.change_models(json!({ "remove": "made_plank" }), glb).is_err(), "it is on the map");
        // The other version stops nobody, and everything else stays as it was
        assert_eq!(game.change_models(json!({ "name": "plank", "solid": [0, 0, 0] }), glb).unwrap()["changed_on_the_map"], 2);
        let after = placed(&game);
        assert!(after.iter().all(|p| !p.3));
        assert!(before.iter().zip(&after).all(|(a, b)| a.0.distance(b.0) < 0.01 && (a.1 - b.1).abs() < 0.01 && (a.2 - b.2).abs() < 0.01), "{before:?} {after:?}");
        assert!(game.editor.save(&mut game.world));
        assert!(dir.join("custom1/models/plank.json").exists());

        game.create_made(1, Recipe::default());
        assert!(kits().is_empty(), "another map does not have it");
        game.open_made(0);
        let mut back = placed(&game);
        let mut wanted = after;
        for list in [&mut back, &mut wanted] {
            list.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
        }
        assert_eq!(back.len(), 2);
        assert!(back.iter().zip(&wanted).all(|(a, b)| a.0.distance(b.0) < 0.05 && !a.3), "{back:?} {wanted:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
