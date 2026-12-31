//! Saved changes of a map: a text file with one change per line, over the map that the code generates.
//!
//! ```text
//! base 91c2...              models of the generated map, in order
//! delete 12
//! move 13 X Y Z TURN SCALE  position, and turn and scale compared with the original
//! add crate X Y Z TURN SCALE
//! copy 44 X Y Z TURN SCALE  another one like prop 44
//! ```
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

use glam::{Vec2, Vec3};

use super::palette::kit;
use crate::game::custom::{folder, owns, MOST_MAPS};
use crate::game::ids::MapId;
use crate::game::mapfile::Layer;
use crate::game::world::{Kit, StaticProp, World};

/// Where an added prop comes from.
#[derive(Copy, Clone)]
pub enum Source {
    Kit(&'static Kit),
    /// Copy of a prop of the generated map.
    Copy(usize),
}

#[derive(Default)]
pub struct Loaded {
    pub sources: Vec<Source>,
    pub applied: usize,
    /// Lines that no longer make sense.
    pub skipped: usize,
}

pub fn path(dir: &Path, map: MapId) -> PathBuf {
    dir.join(match map {
        MapId::EarthOutpost => "earth.txt",
        MapId::AlienHive => "lv426.txt",
        MapId::XenomorphPrime => "xenoprime.txt",
        MapId::NeonCity => "city.txt",
        MapId::Blackstorm => "blackstorm.txt",
        MapId::Refinery => "lv2.txt",
        MapId::Carrier => "carrier.txt",
        MapId::Jungle => "jungle.txt",
        MapId::Antarctica => "antarctica.txt",
        MapId::Fortress => "fortress.txt",
        MapId::Normandy => "dday.txt",
        MapId::PhysicsLab => "lab.txt",
        MapId::WaterLab => "waterlab.txt",
        MapId::WallStreet => "wallstreet.txt",
        // The editor does not open there: its objects are not in a list.
        MapId::BigCity => "bigcity.txt",
        MapId::EmptyCity => "emptycity.txt",
        // Only its props: the buildings are not in a list either.
        MapId::Town => "town.txt",
        MapId::Siege => "siege.txt",
        MapId::Redline => "redline.txt",
        MapId::StationTest => "station_test.txt",
        MapId::Desert => "desert.txt",
        MapId::Terraformation => "terraformation.txt",
        MapId::HiveWorld => "hiveworld.txt",
        MapId::Chimera => "chimera.txt",
        MapId::Leo => "leo.txt",
        MapId::ProvingGround => "proving.txt",
        MapId::Hollow => "hollow.txt",
        MapId::Vault => "vault.txt",
        MapId::GraphicsLab => "graphics_lab.txt",
        MapId::EffectsLab => "effects_lab.txt",
        MapId::SnowTown => "snow_town.txt",
        MapId::Amoeba => "amoeba.txt",
        MapId::AnimLab => "anim_lab.txt",
        MapId::ModelLab => "model_lab.txt",
        MapId::ModelShowcase => "model_showcase.txt",
        MapId::TextureLab => "texture_lab.txt",
        MapId::Custom => "custom.txt",
    })
}

/// Folder of one of the maps made in the editor.
pub fn folder_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("custom{}", slot + 1))
}

/// Places where there is a map, in order.
pub fn slots(dir: &Path) -> Vec<usize> {
    let slot = |e: std::fs::DirEntry| {
        let name = e.file_name().into_string().ok()?;
        let name = name.strip_prefix("custom")?;
        let digits = if e.path().join(folder::LAYER).exists() { name } else { name.strip_suffix(".txt")? };
        let n = digits.parse::<usize>().ok().filter(|n| (1..=MOST_MAPS).contains(n) && n.to_string() == digits)?;
        Some(n - 1)
    };
    let mut slots: Vec<usize> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(slot).collect();
    slots.sort_unstable();
    slots.dedup();
    slots
}

/// The first place with nothing in it.
pub fn free_slot(dir: &Path) -> Option<usize> {
    (0..MOST_MAPS).find(|&k| !folder_path(dir, k).exists() && !slot_path(dir, k).exists())
}

/// Reads the folder of a map, or `None` if it has none yet.
pub fn read_folder(dir: &Path, slot: usize) -> Option<Result<folder::Read, String>> {
    let at = folder_path(dir, slot);
    let text = match std::fs::read_to_string(at.join(folder::LAYER)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(Err(e.to_string())),
    };
    let bytes = |name| std::fs::read(at.join(name)).unwrap_or_default();
    Some(folder::read(slot, &text, &bytes(folder::HEIGHTS), &bytes(folder::PAINT)))
}

/// Moves the folder of a map aside, so that another one takes its place. Nothing is deleted.
pub fn set_aside(dir: &Path, slot: usize) -> std::io::Result<()> {
    let at = folder_path(dir, slot);
    if !at.exists() {
        return Ok(());
    }
    let free = (1..).map(|n| at.with_extension(format!("bak{n}"))).find(|p| !p.exists());
    std::fs::rename(&at, free.expect("there is always another number"))
}

/// The models of the author on a map that was made here, with their numbers.
pub fn models(world: &World, sources: &[Source], layer: &Layer, numbers: &BTreeMap<usize, u32>) -> Vec<folder::Model> {
    let own = |(i, prop): (usize, &StaticProp)| {
        let Source::Kit(k) = sources.get(i.checked_sub(world.generated)?)? else { return None };
        if prop.is_removed() || layer.owns_prop(i) {
            return None;
        }
        let (at, was) = (prop.transform.position, k.build(prop.xz()));
        Some(folder::Model {
            id: folder::id(*numbers.get(&i)?),
            model: k.name.into(),
            pos: at.to_array(),
            turn: prop.yaw() - was.yaw(),
            scale: prop.transform.scale.max_element() / was.transform.scale.max_element(),
        })
    };
    world.props.iter().enumerate().filter_map(own).collect()
}

/// Puts a saved model on the map, and says which number it has.
pub fn put_model(m: &folder::Model, world: &mut World, sources: &mut Vec<Source>) -> Option<u32> {
    let number = folder::number(&m.id)?;
    let k = kit(&m.model)?;
    let [x, y, z] = m.pos;
    if [x, y, z, m.turn, m.scale].iter().any(|v| !v.is_finite() || v.abs() >= 5000.0) {
        return None;
    }
    world.props.push(posed(k.build(Vec2::new(x, z)), [x, y, z, m.turn, m.scale])?);
    sources.push(Source::Kit(k));
    Some(number)
}

/// Turns, sizes and moves a model as `pose` wrote it.
pub fn posed(mut prop: StaticProp, [x, y, z, turn, scale]: [f32; 5]) -> Option<StaticProp> {
    prop.turn(turn);
    if !(scale > 0.0 && prop.resize(scale)) {
        return None;
    }
    prop.shift(Vec3::new(x, y, z));
    Some(prop)
}

/// Older file of one of the maps made in the editor. It is read while the map has no folder, and never written.
pub fn slot_path(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("custom{}.txt", slot + 1))
}

/// File of the map that is loaded.
pub fn place(dir: &Path, world: &World) -> PathBuf {
    match &world.made {
        Some(m) => slot_path(dir, m.slot),
        None => path(dir, world.map_id),
    }
}

/// Changes when the generated map gains, loses or reorders props: indices then mean something else.
fn fingerprint(props: &[StaticProp]) -> u64 {
    props.iter().fold(0xcbf2_9ce4_8422_2325, |h, p| (h ^ (p.mesh as u64 + 1)).wrapping_mul(0x0100_0000_01b3))
}

fn pose(out: &mut String, prop: &StaticProp, original: &StaticProp) {
    let p = prop.transform.position;
    let turn = prop.yaw() - original.yaw();
    let scale = prop.transform.scale.max_element() / original.transform.scale.max_element();
    let _ = writeln!(out, " {} {} {} {turn} {scale}", p.x, p.y, p.z);
}

/// The whole map in one file, with what the agent put on it.
pub fn write(world: &World, sources: &[Source]) -> String {
    write_author(world, sources, &Layer::default())
}

/// Only what the author made: without the layer of the agent, which has its own file.
pub fn write_author(world: &World, sources: &[Source], layer: &Layer) -> String {
    let generated = World::generate(world.map_id);
    let original = &generated.props;
    let mut out = format!("# Wiel RTS map changes\nbase {:x}\n", fingerprint(original));
    if let Some(made) = &world.made {
        if layer.items.is_empty() {
            made.write(&mut out);
        } else {
            super::agent::without_agent(made, layer).write(&mut out);
            made.land.publish_all();
        }
    }
    for (i, (now, was)) in world.props.iter().zip(original).enumerate() {
        if generated.locked(i) || now.transform == was.transform {
            continue;
        }
        if now.is_removed() {
            let _ = writeln!(out, "delete {i}");
        } else {
            let _ = write!(out, "move {i}");
            pose(&mut out, now, was);
        }
    }
    for (k, (prop, source)) in world.props[original.len()..].iter().zip(sources).enumerate() {
        if prop.is_removed() || layer.owns_prop(original.len() + k) {
            continue;
        }
        match source {
            Source::Kit(k) => {
                let _ = write!(out, "add {}", k.name);
                pose(&mut out, prop, &k.build(prop.xz()));
            }
            Source::Copy(i) => {
                let _ = write!(out, "copy {i}");
                pose(&mut out, prop, &original[*i]);
            }
        }
    }
    out
}

/// Applies saved changes to a freshly generated map.
pub fn apply(text: &str, world: &mut World) -> Loaded {
    let original = world.props.clone();
    let mut loaded = Loaded::default();
    let mut same_base = false;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let ["base", hash] = words[..] {
            same_base = hash == format!("{:x}", fingerprint(&original));
            continue;
        }
        if world.made.is_some() && owns(words[0]) {
            continue;
        }
        if change(&words, world, &original, same_base, &mut loaded.sources).is_some() {
            loaded.applied += 1;
        } else {
            loaded.skipped += 1;
        }
    }
    world.index_colliders();
    loaded
}

fn change(words: &[&str], world: &mut World, original: &[StaticProp], same_base: bool, sources: &mut Vec<Source>) -> Option<()> {
    let index = || words.get(1)?.parse().ok().filter(|&i: &usize| same_base && i < original.len() && !world.locked(i));
    let numbers = || {
        let mut n = [0.0f32; 5];
        if words.len() != 7 {
            return None;
        }
        for (n, w) in n.iter_mut().zip(&words[2..]) {
            *n = w.parse().ok().filter(|v: &f32| v.is_finite() && v.abs() < 5000.0)?;
        }
        Some(n)
    };
    let posed = |prop: StaticProp| posed(prop, numbers()?);
    match words[0] {
        "delete" => {
            let i = index()?;
            world.props[i].remove();
        }
        "move" => {
            let i = index()?;
            world.props[i] = posed(original[i].clone())?;
        }
        "add" => {
            let k = kit(words.get(1)?)?;
            let [x, _, z, ..] = numbers()?;
            world.props.push(posed(k.build(Vec2::new(x, z)))?);
            sources.push(Source::Kit(k));
        }
        "copy" => {
            // The original may be gone by now.
            let i: usize = words.get(1)?.parse().ok().filter(|&i| same_base && i < original.len())?;
            let mut prop = posed(original[i].clone())?;
            prop.dynamic = false;
            world.props.push(prop);
            sources.push(Source::Copy(i));
        }
        _ => return None,
    }
    Some(())
}

/// Replaces the file in one step, so a crash never leaves half a map. `keep_old` leaves a `.bak`.
pub fn store(path: &Path, text: &str, keep_old: bool) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    if keep_old && path.exists() {
        std::fs::copy(path, path.with_extension("bak"))?;
    }
    let temp = path.with_extension("tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path)
}

/// Replaces several files that go together. All of them are written before the first one is replaced.
pub fn store_all(dir: &Path, files: &[(&str, Vec<u8>)], keep_old: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in files {
        std::fs::write(dir.join(format!("{name}.tmp")), bytes)?;
    }
    for (name, _) in files {
        let path = dir.join(name);
        if keep_old && path.exists() {
            std::fs::copy(&path, dir.join(format!("{name}.bak")))?;
        }
        std::fs::rename(dir.join(format!("{name}.tmp")), &path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::editor::Editor;
    use crate::game::models::{set_ground_profile, GroundProfile};

    const MAPS: [(MapId, GroundProfile); 25] = [
        (MapId::EarthOutpost, GroundProfile::Rolling),
        (MapId::AlienHive, GroundProfile::Rolling),
        (MapId::XenomorphPrime, GroundProfile::XenoPrime),
        (MapId::NeonCity, GroundProfile::City),
        (MapId::Blackstorm, GroundProfile::Rolling),
        (MapId::Refinery, GroundProfile::Refinery),
        (MapId::Carrier, GroundProfile::Carrier),
        (MapId::Jungle, GroundProfile::Jungle),
        (MapId::Antarctica, GroundProfile::Antarctica),
        (MapId::Fortress, GroundProfile::Fortress),
        (MapId::Normandy, GroundProfile::Normandy),
        (MapId::PhysicsLab, GroundProfile::Lab),
        (MapId::WaterLab, GroundProfile::WaterLab),
        (MapId::WallStreet, GroundProfile::WallStreet),
        (MapId::Town, GroundProfile::Town),
        (MapId::Siege, GroundProfile::Town),
        (MapId::Redline, GroundProfile::Redline),
        (MapId::Hollow, GroundProfile::Town),
        (MapId::Vault, GroundProfile::Town),
        (MapId::StationTest, GroundProfile::Rolling),
        (MapId::Chimera, GroundProfile::Chimera),
        (MapId::Leo, GroundProfile::Leo),
        (MapId::ProvingGround, GroundProfile::Proving),
        (MapId::EffectsLab, GroundProfile::Effects),
        (MapId::SnowTown, GroundProfile::SnowTown),
    ];

    fn same(a: &World, b: &World) {
        let left: Vec<_> = a.props.iter().enumerate().filter(|(i, p)| *i < a.generated || !p.is_removed()).map(|p| p.1).collect();
        assert_eq!(left.len(), b.props.len());
        for (p, q) in left.into_iter().zip(&b.props) {
            assert_eq!((p.mesh, p.is_removed(), p.blocks_bullets), (q.mesh, q.is_removed(), q.blocks_bullets));
            if p.is_removed() {
                continue;
            }
            let (s, t) = (&p.transform, &q.transform);
            assert!(s.position.distance(t.position) < 1e-3 && s.scale.distance(t.scale) < 1e-3 && s.rotation.dot(t.rotation).abs() > 0.99999, "{s:?} {t:?}");
            assert_eq!(p.collider.is_some(), q.collider.is_some());
            if let (Some(c), Some(d)) = (p.collider, q.collider) {
                assert!(c.min.distance(d.min) < 5e-3 && c.max.distance(d.max) < 5e-3, "{:?} {c:?} {d:?}", p.mesh);
            }
        }
    }

    /// Edits every map, undoes it all, redoes it, and reads back what was written.
    #[test]
    fn undo_restores_and_saved_maps_come_back_the_same() {
        for (map, ground) in MAPS {
            set_ground_profile(ground);
            let mut world = World::generate(map);
            let mut ed = Editor::default();
            let free: Vec<usize> = (0..world.props.len()).filter(|&i| !world.locked(i)).step_by(if world.props.len() < 30 { 1 } else { 3 }).take(60).collect();
            assert!(free.len() > 5, "{map:?}");
            for (k, &i) in free.iter().enumerate() {
                ed.select(&mut world, i);
                match k % 4 {
                    0 => ed.delete(&mut world),
                    1 => ed.change(&mut world, |_, p| p.slide(Vec2::new(3.0 + k as f32, -7.0))),
                    2 => ed.change(&mut world, |_, p| {
                        p.turn(0.7 + k as f32);
                        p.resize(1.3);
                    }),
                    _ => ed.duplicate(&mut world),
                }
                ed.commit(&mut world);
            }
            for (k, kit) in crate::game::editor::palette::all().enumerate() {
                ed.add(&mut world, kit, Vec2::new(k as f32 - 12.0, 9.0), k as f32 * 0.4, 1.2);
                if k % 5 == 0 {
                    ed.delete(&mut world);
                }
            }
            let text = write(&world, &ed.sources);
            let mut read = World::generate(map);
            let loaded = apply(&text, &mut read);
            assert_eq!(loaded.skipped, 0, "{map:?}");
            assert!(loaded.applied > 20);
            same(&world, &read);

            let steps = ed.done.len();
            (0..steps).for_each(|_| ed.undo(&mut world));
            let fresh = World::generate(map);
            assert_eq!(world.props.len(), fresh.props.len());
            for (p, q) in world.props.iter().zip(&fresh.props) {
                assert!(p.transform == q.transform && p.collider == q.collider && p.radius == q.radius && p.center == q.center);
            }
            assert_eq!(write(&world, &ed.sources).lines().count(), 2, "an untouched map has no changes");
            (0..steps).for_each(|_| ed.redo(&mut world));
            assert_eq!(write(&world, &ed.sources), text);
        }
    }

    #[test]
    fn damaged_files_and_other_versions_do_not_break_the_map() {
        let mut world = World::generate(MapId::EarthOutpost);
        let n = world.props.len();
        let text = "base 123\ndelete 5\nmove 6 1 2 3 0 1\nadd crate 5 0 5 0 1\nadd crate NaN 0 5 0 1\nadd crate 5 0 5 0 0\nadd nothing 1 1 1 0 1\nwhat\ncopy\nadd rock 1 1";
        let loaded = apply(text, &mut world);
        assert_eq!((loaded.applied, loaded.skipped), (1, 8));
        assert_eq!(world.props.len(), n + 1);
        assert!(!world.props[5].is_removed());
    }

    #[test]
    fn storing_keeps_the_old_file_when_asked() {
        let dir = std::env::temp_dir().join(format!("wiel_rts_maps_{}", std::process::id()));
        let file = path(&dir, MapId::Jungle);
        store(&file, "one", true).unwrap();
        store(&file, "two", true).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "two");
        assert_eq!(std::fs::read_to_string(file.with_extension("bak")).unwrap(), "one");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
