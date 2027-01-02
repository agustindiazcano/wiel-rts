//! Map editor: places, moves, turns, scales and removes what is on a map, and on the maps made here
//! also its ground, sky, weather, units and rules. The battle is stopped while it is open, so
//! colliders and paths are only rebuilt on the way out.
pub mod agent;
pub mod file;
pub mod palette;
mod panel;
mod pointer;
pub mod presence;
pub mod scene;
pub mod tools;
pub mod ui;

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use glam::{Vec2, Vec3};

use crate::game::crafted;
use crate::game::custom::{self, Kind, Made, Mark, Plan, Recipe};
use crate::game::mapfile::{Hold, Layer};
use crate::game::models::custom::{Area, Land, Patch};
use crate::game::models::terrain_height;
use crate::game::world::{Kit, StaticProp, World};
use file::Source;
use tools::Tool;
use ui::{Act, Widget};
use wiel_engine::font::draw_text_centered;
use wiel_engine::renderer::Renderer;

/// Radius of the brush, in meters.
const RADII: std::ops::RangeInclusive<f32> = 1.5..=60.0;
const POWERS: std::ops::RangeInclusive<f32> = 1.0..=9.0;
const NOTE_TIME: f32 = 5.0;
/// Steps that can be undone. Each one of the ground may keep a large patch.
const MOST_STEPS: usize = 400;

/// One step of the undo list: everything that one action changed.
#[derive(Default)]
struct Step {
    /// In the order they happened. Added ones are at the end of `World::props`.
    props: Vec<Change>,
    /// Ground, before and after.
    land: Option<(Patch, Patch)>,
    /// Settings and units, before and after.
    plan: Option<Box<(Plan, Plan)>>,
    /// Layer of the agent, before and after.
    agent: Option<(Arc<Layer>, Arc<Layer>)>,
}

/// Change of an object.
struct Change {
    index: usize,
    /// `None` when the change added the prop.
    before: Option<StaticProp>,
    after: StaticProp,
    source: Option<Source>,
}

/// Something that is selected.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    Prop(usize),
    /// Unit or effect, in the order of the plan.
    Mark(usize),
}

/// Left button held on something that is selected.
struct Grab {
    /// Mouse in pixels, and the ground under it.
    from: Vec2,
    at: Vec2,
    /// Where each thing was, in the order of `picks`.
    origins: Vec<Vec2>,
    /// The one under the mouse: it stays in line with the grid.
    lead: usize,
    moving: bool,
}

#[derive(Copy, Clone)]
pub(self) enum What {
    Kit(&'static Kit),
    Mark(&'static Kind),
}

/// Model or unit that follows the mouse until it is placed.
struct Brush {
    what: What,
    /// `None` until it is turned by hand.
    turn: Option<f32>,
    scale: f32,
}

impl Brush {
    fn name(&self) -> &'static str {
        match self.what {
            What::Kit(k) => k.name,
            What::Mark(k) => k.name,
        }
    }

    /// Away from the middle of the map, unless it is hostile or was turned.
    fn facing(&self, kind: &Kind, at: Vec2) -> f32 {
        let away = at.normalize_or(Vec2::Y) * if kind.hostile() { -1.0 } else { 1.0 };
        self.turn.unwrap_or(away.x.atan2(away.y))
    }
}

/// The brush on the ground, from the click until it is let go.
struct Stroke {
    before: Land,
    area: Option<Area>,
    /// Height where it began.
    level: f32,
}

/// Something that was copied.
enum Clip {
    Prop(StaticProp, Source),
    Mark(Mark),
}

/// Text that is being written.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Field {
    Search,
    Name,
    Brief,
}

/// What the panel shows instead of the tabs.
#[derive(Copy, Clone, Debug, PartialEq)]
enum Listing {
    None,
    Open,
    Import,
    New { slot: usize, recipe: Recipe },
}

/// What the editor cannot do by itself.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Request {
    Menu,
    Play,
    Open(usize),
    Create(usize, Recipe),
    /// Center the view there.
    Look(Vec2),
}

/// The view as it was before trying the map.
#[derive(Copy, Clone, Debug)]
pub struct Testing {
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
}

pub struct Editor {
    pub active: bool,
    /// Changes that are not in the file.
    pub dirty: bool,
    /// The player was told about unsaved changes and may now discard them.
    pub warned: bool,
    /// Box of each mesh in model space, to pick them exactly.
    pub bounds: Vec<(Vec3, Vec3)>,
    /// Folder of the saved maps. `None`: maps are neither read nor written.
    pub dir: Option<PathBuf>,
    /// The cached shadows have to be drawn again.
    pub redraw: bool,
    pub picks: Vec<Pick>,
    /// Origin of the props after `World::generated`.
    sources: Vec<Source>,
    /// Number of each model of the author, by its place in `World::props`. One that was undone keeps it for `redo`.
    numbers: BTreeMap<usize, u32>,
    next_number: u32,
    /// Ground under the mouse, for an agent that is told "here".
    pub pointed: Option<Vec2>,
    pub presence: presence::Presence,
    /// What the agent put on the map, and the last number given to one of its units.
    pub layer: Arc<Layer>,
    last_id: u32,
    /// Its file when it was last read or written, whether it had errors, and seconds until the next look.
    agent_stamp: Option<agent::Stamp>,
    agent_bad: bool,
    look_time: f32,
    /// The file had lines that could not be used: the next save keeps a copy of it.
    keep_old: bool,
    done: Vec<Step>,
    undone: Vec<Step>,
    /// Props that are being changed, as they were before.
    before: Vec<(usize, StaticProp)>,
    /// Settings and units as they were before what is being done.
    plan_before: Option<Plan>,
    clips: Vec<Clip>,
    grab: Option<Grab>,
    /// Corner where a box began, in pixels.
    boxed: Option<Vec2>,
    brush: Option<Brush>,
    tool: Option<Tool>,
    stroke: Option<Stroke>,
    /// End of the last road, to go on from there.
    road_from: Option<Vec2>,
    straight: bool,
    pub radius: f32,
    pub power: f32,
    pub snap: bool,
    /// Units moved or the ground under them changed: they have to be put in place again.
    pub replant: bool,
    lifts: Vec<(usize, f32)>,
    note: String,
    note_time: f32,
    widgets: Vec<Widget>,
    pub(self) tab: usize,
    /// Rows hidden over the top of the panel, and how many it has.
    scroll: f32,
    length: f32,
    /// Groups that are unfolded.
    open: [bool; panel::GROUPS],
    /// Every group and every row, for the tests.
    unrolled: bool,
    /// Widget that follows the mouse, with where it begins and how wide it is.
    sliding: Option<(Act, Vec2, Vec2)>,
    typing: Option<Field>,
    /// What was there before writing.
    old_text: String,
    /// Seconds that the backspace key has been down.
    erasing: f32,
    search: String,
    listing: Listing,
    /// Names of the maps that are saved, while they are listed.
    /// Maps made here and their names, while the list is open.
    names: Vec<(usize, String)>,
    files: Vec<(PathBuf, String)>,
    /// Where the right button went down on the map, in pixels.
    right_from: Option<Vec2>,
    right_was: bool,
    pub request: Option<Request>,
    /// The map is being tried: `F5` comes back here.
    pub testing: Option<Testing>,
    /// Local water body currently being edited live (`None` = global sea).
    pub selected_water: Option<usize>,
    /// Flying neon test orbs plunging in and out of the water while editing.
    pub water_neon: bool,
    water_neon_y: [f32; 6],
}

impl Default for Editor {
    fn default() -> Self {
        let mut open = [false; panel::GROUPS];
        // The first group of each tab, and all the units
        for k in [0, 5, 6, 7, 12, 13, 20, 21, 29, 32, 38].map(|k| k + palette::PAGE_COUNT) {
            open[k] = true;
        }
        open[0] = true;
        Self {
            active: false,
            dirty: false,
            warned: false,
            bounds: Vec::new(),
            dir: None,
            redraw: false,
            picks: Vec::new(),
            sources: Vec::new(),
            pointed: None,
            presence: Default::default(),
            layer: Arc::default(),
            last_id: 0,
            agent_stamp: None,
            agent_bad: false,
            look_time: 0.0,
            keep_old: false,
            done: Vec::new(),
            undone: Vec::new(),
            before: Vec::new(),
            plan_before: None,
            clips: Vec::new(),
            grab: None,
            boxed: None,
            brush: None,
            tool: None,
            stroke: None,
            road_from: None,
            straight: false,
            radius: 9.0,
            power: 4.0,
            snap: true,
            replant: false,
            lifts: Vec::new(),
            note: String::new(),
            note_time: 0.0,
            widgets: Vec::with_capacity(128),
            tab: 0,
            scroll: 0.0,
            length: 0.0,
            open,
            unrolled: false,
            sliding: None,
            typing: None,
            old_text: String::new(),
            erasing: 0.0,
            search: String::new(),
            listing: Listing::None,
            names: Vec::new(),
            numbers: BTreeMap::new(),
            next_number: 1,
            files: Vec::new(),
            right_from: None,
            right_was: false,
            request: None,
            testing: None,
            selected_water: None,
            water_neon: false,
            water_neon_y: [f32::NAN; 6],
        }
    }
}

/// Box of every mesh, in `MeshId` order.
pub fn mesh_bounds(meshes: &[wiel_engine::mesh::OptimizedMesh]) -> Vec<(Vec3, Vec3)> {
    meshes
        .iter()
        .map(|m| {
            m.vertices.iter().map(|v| Vec3::from(v.position)).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| (lo.min(p), hi.max(p)))
        })
        .collect()
}

impl Editor {
    pub fn say(&mut self, text: impl Into<String>) {
        self.note = text.into();
        self.note_time = NOTE_TIME;
    }

    /// The last object that is selected.
    pub fn selected(&self) -> Option<usize> {
        self.picks.iter().rev().find_map(|p| if let Pick::Prop(i) = p { Some(*i) } else { None })
    }

    /// Forgets the changes of the previous map and applies the saved ones of `world`, just generated.
    pub fn open_map(&mut self, world: &mut World) {
        (self.done, self.undone, self.sources) = (Vec::new(), Vec::new(), Vec::new());
        self.numbers.clear();
        self.next_number = 1;
        self.before.clear();
        self.drop_tools();
        (self.plan_before, self.stroke, self.testing) = (None, None, None);
        (self.active, self.dirty, self.warned, self.keep_old) = (false, false, false, false);
        (self.typing, self.listing, self.sliding, self.scroll) = (None, Listing::None, None, 0.0);
        if world.made.is_none() {
            // Units have no place on the other maps, and neither do copies of the previous ones.
            self.tab = 0;
        }
        self.clips.retain(|c| matches!(c, Clip::Prop(_, Source::Kit(_))) || world.made.is_some() && matches!(c, Clip::Mark(_)));
        self.layer = Arc::default();
        self.presence = Default::default();
        let folder = world.made.as_ref().zip(self.dir.as_ref()).map(|(m, d)| file::folder_path(d, m.slot));
        let bad_models = crafted::open(folder.as_deref());
        bad_models.iter().for_each(|why| println!("models of the map: {why}"));
        if world.city.is_some() {
            return;
        }
        self.read_author(world);
        self.open_layer(world);
        if !bad_models.is_empty() {
            // Saving would leave them out: what was there stays aside.
            self.keep_old = true;
            self.say(format!("{} MODELS OF THIS MAP COULD NOT BE READ", bad_models.len()));
        }
    }

    /// Puts the new version of a model wherever the old one is, with its place, turn and size.
    pub fn refit(&mut self, world: &mut World, kit: &'static Kit) -> usize {
        self.commit(world);
        let mut n = 0;
        for (k, source) in self.sources.iter_mut().enumerate() {
            let i = world.generated + k;
            let Source::Kit(old) = *source else { continue };
            if old.name != kit.name {
                continue;
            }
            *source = Source::Kit(kit);
            let Some(prop) = world.props.get_mut(i).filter(|p| !p.is_removed()) else { continue };
            let t = prop.transform;
            if let Some(new) = file::posed(kit.build(prop.xz()), [t.position.x, t.position.y, t.position.z, prop.yaw(), t.scale.max_element()]) {
                *prop = new;
                n += 1;
            }
        }
        world.index_colliders();
        self.dirty = true;
        n
    }

    /// Whether the model `name` was placed since the map was opened. If it is not there now, `Ctrl+Z` could bring it back.
    pub fn uses(&self, name: &str) -> bool {
        let is = |s: &Source| matches!(s, Source::Kit(kit) if kit.name == name);
        self.sources.iter().any(is) || self.clips.iter().any(|c| matches!(c, Clip::Prop(_, s) if is(s)))
    }

    /// Applies what the author saved.
    fn read_author(&mut self, world: &mut World) {
        let folder = world.made.as_ref().map(|m| m.slot).zip(self.dir.as_ref()).and_then(|(slot, d)| file::read_folder(d, slot));
        if let Some(read) = folder {
            return self.read_folder(world, read);
        }
        self.read_text(world);
        self.number(world);
    }

    /// Models of a map that has a folder. Its ground, settings and units are already there: see `load_made`.
    fn read_folder(&mut self, world: &mut World, read: Result<custom::folder::Read, String>) {
        let mut bad = 1;
        if let Ok(read) = read {
            (bad, self.next_number) = (read.bad, read.next_id.max(1));
            for m in &read.models {
                match file::put_model(m, world, &mut self.sources) {
                    Some(n) => drop(self.numbers.insert(world.props.len() - 1, n)),
                    None => bad += 1,
                }
            }
            println!("map {}: {} models", world.made.as_ref().map_or(0, |m| m.slot + 1), self.sources.len());
        }
        self.keep_old = bad > 0;
        if bad > 0 {
            self.say(format!("SAVED MAP: {bad} THINGS COULD NOT BE READ"));
        }
        world.index_colliders();
        self.number(world);
    }

    /// Gives a number to whatever of the author has none, or has the one of something else.
    fn number(&mut self, world: &mut World) {
        let Some(made) = &mut world.made else { return };
        let mut used: HashSet<u32> = HashSet::new();
        let most = made.plan.marks.iter().map(|m| m.own).chain(self.numbers.values().copied()).max().unwrap_or(0);
        let mut next = self.next_number.max(most + 1);
        let mut fresh = |n: &mut u32| {
            if *n == 0 || !used.insert(*n) {
                *n = next;
                used.insert(next);
                next += 1;
            }
        };
        // Neither the agent nor what is gone takes numbers: the file of the author would change by itself.
        let theirs: HashSet<usize> = self.layer.items.iter().filter_map(|t| if let Hold::Prop(i) = t.hold { Some(i) } else { None }).collect();
        for i in (world.generated..world.props.len()).filter(|i| !theirs.contains(i) && !world.props[*i].is_removed()) {
            fresh(self.numbers.entry(i).or_default());
        }
        made.plan.marks.iter_mut().filter(|m| !self.layer.owns_mark(m.id)).for_each(|m| fresh(&mut m.own));
        self.next_number = next;
    }

    /// Id of a model or a unit of the author, as the file has it.
    pub fn own_id(&self, world: &World, pick: Pick) -> Option<String> {
        let n = match pick {
            Pick::Prop(i) => *self.numbers.get(&i)?,
            Pick::Mark(k) => world.made.as_ref()?.plan.marks.get(k)?.own,
        };
        (n > 0 && world.made.is_some()).then(|| custom::folder::id(n))
    }

    fn read_text(&mut self, world: &mut World) {
        let Some(path) = self.dir.as_ref().map(|d| file::place(d, world)) else { return };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                let loaded = file::apply(&text, world);
                self.sources = loaded.sources;
                self.keep_old = loaded.skipped > 0;
                if loaded.skipped > 0 {
                    self.say(format!("SAVED MAP: {} CHANGES COULD NOT BE APPLIED", loaded.skipped));
                }
                println!("map changes from {}: {} applied, {} skipped", path.display(), loaded.applied, loaded.skipped);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                self.keep_old = true;
                self.say("SAVED MAP COULD NOT BE READ");
                println!("cannot read {}: {e}", path.display());
            }
        }
    }

    pub fn save(&mut self, world: &mut World) -> bool {
        self.commit(world);
        let Some(dir) = self.dir.clone() else {
            self.say("NO FOLDER FOR MAPS");
            return false;
        };
        // Whoever changed the file of the layer since the last look does not lose it.
        self.reload_layer(world);
        let slot = world.made.as_ref().map(|m| m.slot);
        let path = slot.map_or_else(|| file::place(&dir, world), |s| file::folder_path(&dir, s));
        let stored = if slot.is_some() {
            self.number(world);
            // The models first: the map names them.
            let models = crafted::files(&path);
            let models: Vec<(&str, Vec<u8>)> = models.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
            let stored = if models.is_empty() { Ok(()) } else { file::store_all(&path.join("models"), &models, self.keep_old) };
            stored.and_then(|()| file::store_all(&path, &self.folder_files(world), self.keep_old))
        } else {
            file::store(&path, &file::write_author(world, &self.sources, &self.layer), self.keep_old)
        };
        let stored = stored.and_then(|()| self.save_layer(world));
        match stored {
            Ok(()) => {
                (self.dirty, self.warned, self.keep_old) = (false, false, false);
                self.say("MAP SAVED");
                println!("map saved in {}", path.display());
                true
            }
            Err(e) => {
                self.say("THE MAP COULD NOT BE SAVED");
                println!("cannot write {}: {e}", path.display());
                false
            }
        }
    }

    /// What the author made, as the files of its folder.
    fn folder_files(&self, world: &World) -> Vec<(&'static str, Vec<u8>)> {
        let Some(made) = &world.made else { return Vec::new() };
        let mut models = file::models(world, &self.sources, &self.layer, &self.numbers);
        if self.layer.items.is_empty() {
            return custom::folder::write(made, models, self.next_number);
        }
        // On the ground of the author: the layer moves them again when the map opens.
        let ground = |m: &custom::folder::Model| palette::kit(&m.model).map_or(0.0, |k| crate::game::world::base_of(k.mesh, Vec2::new(m.pos[0], m.pos[2])));
        let whole: Vec<f32> = models.iter().map(ground).collect();
        let author = agent::without_agent(made, &self.layer);
        author.land.publish_all();
        for (m, was) in models.iter_mut().zip(whole) {
            let now = ground(m);
            if (now - was).abs() > 1e-4 {
                m.pos[1] += now - was;
            }
        }
        let files = custom::folder::write(&author, models, self.next_number);
        made.land.publish_all();
        files
    }

    /// Reads the map made in `slot`, without its objects. An empty one is a new map.
    pub fn load_made(&mut self, slot: usize) -> World {
        match self.dir.as_ref().and_then(|d| file::read_folder(d, slot)) {
            Some(Ok(read)) => return World::made(read.made),
            Some(Err(why)) => {
                println!("map {}: {why}", slot + 1);
                return World::made(Made::new(slot, Recipe::default()));
            }
            None => {}
        }
        let text = self.dir.as_ref().and_then(|d| std::fs::read_to_string(file::slot_path(d, slot)).ok());
        let read = text.and_then(|t| Made::read(slot, &t));
        let bad = read.as_ref().map_or(0, |r| r.1);
        if bad > 0 {
            self.say(format!("SAVED MAP: {bad} LINES COULD NOT BE READ"));
            println!("map {}: {bad} lines could not be read", slot + 1);
        }
        World::made(read.map_or_else(|| Made::new(slot, Recipe::default()), |r| r.0))
    }

    /// How the map in `slot` was created and its name, empty if it has none, or `None` if there is no map.
    pub fn summary(&self, slot: usize) -> Option<(Recipe, String)> {
        let dir = self.dir.as_ref()?;
        if let Ok(text) = std::fs::read_to_string(file::folder_path(dir, slot).join(custom::folder::LAYER)) {
            // One that cannot be read is in the list too: it is there, and opening it says what is wrong.
            return Some(custom::folder::summary(&text).unwrap_or((Recipe::default(), "CANNOT BE READ".into())));
        }
        let text = std::fs::read_to_string(file::slot_path(dir, slot)).ok()?;
        Some((custom::recipe_of(&text)?, custom::name_of(&text)))
    }

    /// Every map made here.
    pub fn made_maps(&self) -> Vec<(usize, Recipe, String)> {
        let slots = self.dir.as_ref().map_or(Vec::new(), |d| file::slots(d));
        slots.into_iter().filter_map(|k| self.summary(k).map(|(recipe, name)| (k, recipe, name))).collect()
    }

    /// Where a new map goes.
    pub fn free_slot(&self) -> usize {
        self.dir.as_ref().and_then(|d| file::free_slot(d)).unwrap_or(0)
    }

    fn list_names(&mut self) {
        self.names = self.made_maps().into_iter().map(|(k, _, name)| (k, name)).collect();
    }

    fn list_files(&mut self) {
        self.files.clear();
        let Some(dir) = &self.dir else { return };
        let Ok(entries) = std::fs::read_dir(dir.join("shared")) else { return };
        for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "txt")) {
            // Only what can be opened
            let Some(text) = std::fs::read_to_string(&path).ok().filter(|t| Made::read(0, t).is_some()) else { continue };
            let name = custom::name_of(&text);
            let stem = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().replace('_', " "));
            self.files.push((path, custom::plain(if name.is_empty() { &stem } else { &name }, 40)));
        }
        self.files.sort();
    }

    /// Leaves a copy of the map in `maps/shared`, with its name.
    pub fn export(&mut self, world: &mut World) -> Option<PathBuf> {
        self.commit(world);
        let (dir, made) = (self.dir.as_ref()?.join("shared"), world.made.as_ref()?);
        let name = if made.plan.name.is_empty() { format!("MAP {}", made.slot + 1) } else { made.plan.name.clone() };
        // Safe on every system
        let stem: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
        let path = dir.join(format!("{stem}.txt"));
        // One of the same name may be somebody else's: it stays as a .bak
        match file::store(&path, &file::write(world, &self.sources), true) {
            Ok(()) => {
                self.say(format!("COPIED TO MAPS/SHARED/{}.TXT", stem.to_uppercase().replace('_', " ")));
                println!("map exported to {}", path.display());
                Some(path)
            }
            Err(e) => {
                self.say("THE MAP COULD NOT BE EXPORTED");
                println!("cannot write {}: {e}", path.display());
                None
            }
        }
    }

    /// Copies a shared map to the first empty place, and returns which one.
    pub fn import(&mut self, path: &std::path::Path) -> Option<usize> {
        let Some(slot) = self.dir.as_ref().and_then(|d| file::free_slot(d)) else {
            self.say("NO EMPTY PLACE FOR ANOTHER MAP");
            return None;
        };
        let text = std::fs::read_to_string(path).ok().filter(|t| Made::read(slot, t).is_some());
        let stored = text.zip(self.dir.as_ref()).is_some_and(|(t, d)| file::store(&file::slot_path(d, slot), &t, false).is_ok());
        if !stored {
            self.say("THAT MAP COULD NOT BE READ");
        }
        stored.then_some(slot)
    }

    /// Ends what is being done, on the way out of the editor.
    pub fn close(&mut self, world: &mut World) {
        self.end_typing(world, true);
        self.commit(world);
        self.drop_tools();
        (self.active, self.listing, self.sliding) = (false, Listing::None, None);
    }

    fn drop_tools(&mut self) {
        (self.brush, self.tool, self.grab, self.boxed, self.road_from) = (None, None, None, None, None);
        self.picks.clear();
    }

    /// Selects one object, or nothing if it cannot be changed.
    pub fn select(&mut self, world: &mut World, i: usize) {
        self.commit(world);
        self.picks.clear();
        if i < world.props.len() && !world.locked(i) {
            self.picks.push(Pick::Prop(i));
        }
    }

    fn place_of(&self, world: &World, pick: Pick) -> Vec2 {
        match pick {
            Pick::Prop(i) => world.props[i].xz(),
            Pick::Mark(k) => world.made.as_ref().and_then(|m| m.plan.marks.get(k)).map_or(Vec2::ZERO, |m| m.pos),
        }
    }

    /// Changes the selected objects. Consecutive calls are one undo step until `commit`.
    pub fn change(&mut self, world: &mut World, mut f: impl FnMut(usize, &mut StaticProp)) {
        for (n, pick) in self.picks.iter().enumerate() {
            let Pick::Prop(i) = *pick else { continue };
            if !world.held.contains(&i) {
                self.before.push((i, world.props[i].clone()));
                world.held.push(i);
                self.redraw = true;
            }
            f(n, &mut world.props[i]);
        }
    }

    /// Changes the selected units and effects, like `change`.
    fn change_marks(&mut self, world: &mut World, mut f: impl FnMut(usize, &mut Mark)) {
        if !self.picks.iter().any(|p| matches!(p, Pick::Mark(_))) {
            return;
        }
        let picks = std::mem::take(&mut self.picks);
        self.plan(world, |plan| {
            for (n, pick) in picks.iter().enumerate() {
                if let Pick::Mark(k) = pick {
                    if let Some(m) = plan.marks.get_mut(*k) {
                        f(n, m);
                    }
                }
            }
        });
        self.picks = picks;
    }

    /// Makes one undo step of what changed since the last one.
    pub fn commit(&mut self, world: &mut World) {
        self.end_stroke(world);
        let mut step = Step::default();
        if !self.before.is_empty() {
            world.held.clear();
            self.redraw = true;
            for (index, before) in self.before.drain(..) {
                let after = world.props[index].clone();
                if after.transform != before.transform {
                    step.props.push(Change { index, before: Some(before), after, source: None });
                }
            }
        }
        if let Some((before, made)) = self.plan_before.take().zip(world.made.as_ref()) {
            if before != made.plan {
                step.plan = Some(Box::new((before, made.plan.clone())));
            }
        }
        if !step.props.is_empty() || step.plan.is_some() {
            self.push(step);
        }
    }

    fn push(&mut self, step: Step) {
        if self.done.len() >= MOST_STEPS {
            self.done.remove(0);
        }
        self.done.push(step);
        self.undone.clear();
        (self.dirty, self.warned, self.redraw) = (true, false, true);
    }

    /// Adds all of this as one step, and selects it.
    fn insert(&mut self, world: &mut World, props: Vec<(StaticProp, Source)>, marks: Vec<Mark>) {
        self.commit(world);
        self.picks.clear();
        let mut step = Step::default();
        for (prop, source) in props {
            let index = world.props.len();
            world.props.push(prop.clone());
            self.sources.push(source);
            self.numbers.insert(index, self.next_number);
            self.next_number += 1;
            self.picks.push(Pick::Prop(index));
            step.props.push(Change { index, before: None, after: prop, source: Some(source) });
        }
        if let Some(before) = world.made.as_ref().filter(|_| !marks.is_empty()).map(|m| m.plan.clone()) {
            let mut plan = before.clone();
            for mut mark in marks {
                mark.own = self.next_number;
                self.next_number += 1;
                // There is only one start.
                if let Some(k) = plan.marks.iter().position(|m| m.kind.name == "start" && mark.kind.name == "start") {
                    plan.marks[k] = mark;
                    self.picks.push(Pick::Mark(k));
                } else {
                    self.picks.push(Pick::Mark(plan.marks.len()));
                    plan.marks.push(mark);
                }
            }
            if plan != before {
                self.set_plan(world, plan.clone());
                Self::level_with(&mut step, world);
                step.plan = Some(Box::new((before, plan)));
                self.replant = true;
            }
        }
        if !step.props.is_empty() || step.plan.is_some() {
            self.push(step);
        }
    }

    pub fn add(&mut self, world: &mut World, kit: &'static Kit, at: Vec2, turn: f32, scale: f32) {
        let mut prop = kit.build(at);
        prop.turn(turn);
        prop.resize(scale);
        self.insert(world, vec![(prop, Source::Kit(kit))], Vec::new());
    }

    /// Places a unit or an effect.
    pub fn place(&mut self, world: &mut World, kind: &'static Kind, pos: Vec2, yaw: f32) -> bool {
        self.insert(world, Vec::new(), vec![Mark::new(kind, pos, yaw)]);
        !self.picks.is_empty()
    }

    pub fn copy(&mut self, world: &World) {
        if self.picks.is_empty() {
            return;
        }
        self.clips.clear();
        for &pick in &self.picks {
            match pick {
                Pick::Prop(i) => {
                    let mut prop = world.props[i].clone();
                    // Animated colors stay with the original sign.
                    prop.dynamic = false;
                    self.clips.push(Clip::Prop(prop, i.checked_sub(world.generated).map_or(Source::Copy(i), |k| self.sources[k])));
                }
                Pick::Mark(k) => self.clips.extend(world.made.as_ref().and_then(|m| m.plan.marks.get(k)).filter(|m| m.kind.name != "start").map(|m| Clip::Mark(Mark { id: 0, ..*m }))),
            }
        }
    }

    /// Puts what was copied around `at`, or a step to the side of where it was.
    pub fn paste(&mut self, world: &mut World, at: Option<Vec2>) {
        let spot = |c: &Clip| match c {
            Clip::Prop(p, _) => p.xz(),
            Clip::Mark(m) => m.pos,
        };
        if self.clips.is_empty() {
            return;
        }
        let middle = self.clips.iter().map(spot).sum::<Vec2>() / self.clips.len() as f32;
        let aside = match (&self.clips[0], self.clips.len()) {
            (Clip::Prop(p, _), 1) => p.collider.map_or(p.radius, |c| c.max.x - c.min.x + 0.2),
            _ => 2.0,
        };
        let by = at.map_or(Vec2::X * aside, |p| self.snapped(p - middle));
        let (mut props, mut marks) = (Vec::new(), Vec::new());
        for c in &self.clips {
            match c {
                Clip::Prop(p, source) => {
                    let mut p = p.clone();
                    p.slide(p.xz() + by);
                    props.push((p, *source));
                }
                Clip::Mark(m) => marks.push(Mark { pos: m.pos + by, ..*m }),
            }
        }
        self.insert(world, props, marks);
    }

    pub fn duplicate(&mut self, world: &mut World) {
        if !self.picks.is_empty() {
            self.commit(world);
            let clips = std::mem::take(&mut self.clips);
            self.copy(world);
            self.paste(world, None);
            self.clips = clips;
        }
    }

    pub fn delete(&mut self, world: &mut World) {
        self.commit(world);
        self.change(world, |_, p| p.remove());
        let mut gone: Vec<usize> = self.picks.iter().filter_map(|p| if let Pick::Mark(k) = p { Some(*k) } else { None }).collect();
        if !gone.is_empty() {
            gone.sort_unstable_by(|a, b| b.cmp(a));
            self.plan(world, |p| {
                for &k in &gone {
                    p.marks.remove(k);
                }
            });
        }
        self.commit(world);
        self.picks.clear();
        self.grab = None;
    }

    /// Turns what is selected around its middle.
    pub fn turn(&mut self, world: &mut World, angle: f32) {
        if self.picks.is_empty() {
            return;
        }
        let spots: Vec<Vec2> = self.picks.iter().map(|&p| self.place_of(world, p)).collect();
        let middle = spots.iter().sum::<Vec2>() / spots.len() as f32;
        let (sin, cos) = angle.sin_cos();
        let to = |n: usize| {
            let d = spots[n] - middle;
            middle + Vec2::new(d.x * cos + d.y * sin, d.y * cos - d.x * sin)
        };
        let alone = spots.len() == 1;
        self.change(world, |n, p| {
            p.turn(angle);
            if !alone {
                p.slide(to(n));
            }
        });
        self.change_marks(world, |n, m| {
            m.yaw += angle;
            if !alone {
                m.pos = to(n);
            }
        });
    }

    pub fn undo(&mut self, world: &mut World) {
        self.commit(world);
        let Some(step) = self.done.pop() else { return };
        self.picks.clear();
        // The ground first: it takes along whatever stands on it, and each object has the height of its own side.
        self.apply(world, &step, true);
        for c in step.props.iter().rev() {
            match &c.before {
                Some(p) => {
                    world.props[c.index] = p.clone();
                    self.picks.push(Pick::Prop(c.index));
                }
                None => {
                    // Later changes are already undone, so it is the last one.
                    world.props.pop();
                    self.sources.pop();
                }
            }
        }
        self.end_apply(&step);
        self.undone.push(step);
    }

    pub fn redo(&mut self, world: &mut World) {
        self.commit(world);
        let Some(step) = self.undone.pop() else { return };
        self.picks.clear();
        self.apply(world, &step, false);
        for c in &step.props {
            match c.source {
                Some(source) => {
                    world.props.push(c.after.clone());
                    self.sources.push(source);
                }
                None => world.props[c.index] = c.after.clone(),
            }
            if !c.after.is_removed() {
                self.picks.push(Pick::Prop(c.index));
            }
        }
        self.end_apply(&step);
        self.done.push(step);
    }

    /// Ground and settings of one side of a step.
    fn apply(&mut self, world: &mut World, step: &Step, back: bool) {
        if let Some((before, after)) = &step.land {
            let patch = if back { before } else { after };
            let reach = self.reach_of(world, patch.area);
            world.reshape(&mut self.lifts, reach, |land| land.paste(patch));
            self.replant = true;
        }
        if let Some(plans) = &step.plan {
            self.set_plan(world, if back { plans.0.clone() } else { plans.1.clone() });
            self.replant = true;
        }
        if let Some((before, after)) = &step.agent {
            self.layer = if back { before } else { after }.clone();
        }
        (self.dirty, self.warned, self.redraw, self.grab) = (true, false, true, None);
    }

    /// A patch may bring back hundreds of things: they are not left selected.
    fn end_apply(&mut self, step: &Step) {
        if step.agent.is_some() {
            self.picks.clear();
        }
    }

    fn set_plan(&mut self, world: &mut World, plan: Plan) {
        let Some(made) = &mut world.made else { return };
        if plan.season() != made.plan.season() || plan.snow_cover() != made.plan.snow_cover() {
            made.land.stale = u16::MAX;
        }
        made.plan = plan;
        self.redraw |= world.raise_buildings();
    }

    /// What this step placed is where the ground of a new building left it.
    fn level_with(step: &mut Step, world: &World) {
        for c in &mut step.props {
            c.after = world.props[c.index].clone();
        }
    }

    fn reach_of(&self, world: &World, area: Area) -> Option<(Vec2, Vec2)> {
        let land = &world.made.as_ref()?.land;
        let n = land.size.nodes();
        Some((land.spot(area.z0 * n + area.x0), land.spot(area.z1 * n + area.x1)))
    }

    /// Changes the settings or the units. Consecutive calls are one step until `commit`.
    pub fn plan(&mut self, world: &mut World, f: impl FnOnce(&mut Plan)) {
        let Some(made) = &world.made else { return };
        if self.plan_before.is_none() {
            self.plan_before = Some(made.plan.clone());
        }
        let mut plan = made.plan.clone();
        f(&mut plan);
        if plan.marks != made.plan.marks {
            (self.replant, self.redraw) = (true, true);
        }
        self.set_plan(world, plan);
    }

    /// Selects the highest local water body covering `at`, or returns `None`.
    pub fn select_water_at(&mut self, world: &World, at: Vec2) -> Option<usize> {
        let made = world.made.as_deref()?;
        let found = made.plan.water.iter().enumerate()
            .filter(|(_, b)| b.covers(at))
            .max_by(|(_, a), (_, b)| a.level.total_cmp(&b.level))
            .map(|(i, _)| i);
        self.selected_water = found;
        found
    }

    /// Computes the 6 flying neon test orb positions & HDR colors around the active water target.
    pub fn water_neon_positions(&self, world: &World, target: Vec3, time: f32) -> [(Vec3, [f32; 3], f32); 6] {
        const COLORS: [[f32; 3]; 6] = [
            [0.12, 0.96, 1.00], // cyan
            [1.00, 0.14, 0.86], // magenta
            [0.24, 1.00, 0.34], // electric lime
            [1.00, 0.78, 0.14], // warm gold
            [0.64, 0.24, 1.00], // violet
            [1.00, 0.34, 0.18], // coral
        ];
        let (center_xz, level, orbit_r) = self.selected_water
            .and_then(|i| world.made.as_deref()?.plan.water.get(i))
            .map(|b| (Vec2::from(b.center), b.level, (b.radius * 0.52).clamp(2.2, 7.5)))
            .unwrap_or_else(|| (Vec2::new(target.x, target.z), 0.0, 5.5));
        std::array::from_fn(|i| {
            let phase = i as f32 * (std::f32::consts::TAU / 6.0);
            let angle = time * (0.55 + (i % 3) as f32 * 0.11) + phase;
            let radial = orbit_r * (0.65 + 0.35 * (time * 0.7 + phase * 2.0).sin());
            let x = center_xz.x + angle.cos() * radial;
            let z = center_xz.y + angle.sin() * radial;
            let dive = (time * (1.85 + (i % 2) as f32 * 0.35) + phase * 1.3).sin();
            let y = level + dive * 2.2 - 0.15;
            (Vec3::new(x, y, z), COLORS[i], level)
        })
    }

    /// Emits water contact impacts whenever a flying neon orb crosses the waterline.
    pub fn step_water_neon(
        &mut self,
        world: &World,
        target: Vec3,
        time: f32,
        ordnance: &mut super::ordnance::Ordnance,
        effects: &mut super::effects::Effects,
    ) {
        if !self.water_neon {
            self.water_neon_y = [f32::NAN; 6];
            return;
        }
        let orbs = self.water_neon_positions(world, target, time);
        for (i, (pos, _, level)) in orbs.into_iter().enumerate() {
            let prev = self.water_neon_y[i];
            if prev.is_finite() && (prev - level) * (pos.y - level) <= 0.0 {
                super::water_contact::impact(ordnance, effects, Vec3::new(pos.x, level, pos.z), 0.55);
            }
            self.water_neon_y[i] = pos.y;
        }
    }

    /// Place or edit one water body as a single undo step.
    pub fn edit_water(&mut self, world: &mut World, tool: Tool, at: Vec2, dimensions: Option<(f32, f32)>) -> bool {
        use super::custom::{dials::Dial, water::{Body, Palette, MAX_BODIES}, Set};
        if tool == Tool::SelectLocalWater {
            return self.select_water_at(world, at).is_some();
        }
        self.commit(world);
        let Some(made) = &world.made else { return false };
        let half = made.land.size.side() * 0.5;
        let palette = Palette::ALL[made.plan.get(Set::WaterColor)];
        let clarity = made.plan.dial(Dial::WaterClarity);
        let reflection = made.plan.dial(Dial::WaterReflection);
        let refraction = made.plan.dial(Dial::WaterRefraction);
        let mut bodies = made.plan.water.clone();
        let next_selected;
        if tool == Tool::LocalWater {
            let (level, radius) = dimensions.unwrap_or_else(|| (terrain_height(at.x, at.y) + 0.5, self.radius));
            let mut body = Body::new(at.to_array(), radius, level, palette);
            body.clarity = clarity;
            body.reflection = reflection;
            body.refraction = refraction;
            if !body.valid(half) || bodies.len() >= MAX_BODIES {
                return false;
            }
            bodies.push(body);
            next_selected = Some(bodies.len() - 1);
        } else {
            let Some((i, b)) = bodies.iter_mut().enumerate().filter(|(_, b)| b.covers(at))
                .max_by(|(_, a), (_, b)| a.level.total_cmp(&b.level)) else { return false };
            match tool {
                Tool::RemoveLocalWater => {
                    bodies.remove(i);
                    next_selected = None;
                }
                Tool::LocalWaterColor => {
                    b.palette = palette;
                    next_selected = Some(i);
                }
                Tool::LocalWaterUp | Tool::LocalWaterDown => {
                    b.level += if tool == Tool::LocalWaterUp { 0.5 } else { -0.5 };
                    if !b.valid(half) {
                        return false;
                    }
                    next_selected = Some(i);
                }
                _ => return false,
            }
        }
        self.plan(world, |plan| plan.water = bodies);
        self.commit(world);
        self.selected_water = next_selected;
        true
    }

    /// Whole-map tools, and those of a single click.
    pub fn stamp(&mut self, world: &mut World, tool: Tool, at: Vec2) {
        self.commit(world);
        let Some(made) = &world.made else { return };
        let whole = made.land.whole();
        let before = made.land.cut(whole);
        world.reshape(&mut self.lifts, None, |land| tool.stamp(land, at));
        let Some(made) = &world.made else { return };
        let after = made.land.cut(whole);
        self.push(Step { land: Some((before, after)), ..Step::default() });
        self.replant = true;
    }

    /// One moment of the brush at `p`. All of them until `end_stroke` are one step.
    pub fn sculpt(&mut self, world: &mut World, tool: Tool, p: Vec2, dt: f32) {
        let Some(made) = &world.made else { return };
        let level = terrain_height(p.x, p.y);
        let stroke = self.stroke.get_or_insert_with(|| Stroke { before: made.land.clone(), area: None, level });
        let (radius, amount, level) = (self.radius, self.power * 2.2 * dt, stroke.level);
        let mut area = None;
        world.reshape(&mut self.lifts, tool.reach(radius).map(|r| (p - r, p + r)), |land| area = tool.dab(land, p, radius, amount, level));
        stroke.area = match (stroke.area, area) {
            (Some(a), Some(b)) => Some(a.join(b)),
            (a, b) => a.or(b),
        };
    }

    pub fn end_stroke(&mut self, world: &World) {
        let Some((stroke, made)) = self.stroke.take().zip(world.made.as_ref()) else { return };
        if let Some(area) = stroke.area {
            self.push(Step { land: Some((stroke.before.cut(area), made.land.cut(area))), ..Step::default() });
            self.replant = true;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.note_time = (self.note_time - dt).max(0.0);
    }

    /// Last message, also shown after leaving the editor.
    pub fn render_note(&self, renderer: &mut Renderer) {
        let a = self.note_time.min(1.0);
        if a > 0.0 {
            // Over the map while editing; under the compass and the line of the trial while playing
            let (middle, y) = if self.active { (ui::PANEL * 0.5, 0.052) } else { (0.5, 0.132) };
            let w = wiel_engine::font::measure_width(&self.note, 0.0066) + 0.03;
            crate::game::ui::plate(renderer, [middle - w * 0.5, y, w, 0.036], a);
            draw_text_centered(renderer, &self.note, middle, y + 0.010, 0.0066, 0.0170, [1.0, 0.78, 0.30, a]);
        }
    }
}
