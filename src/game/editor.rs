//! Map editor: places, moves, turns, scales and removes the props of the current map. The battle
//! is stopped while it is open, so colliders and paths are only rebuilt on the way out.
pub mod file;
pub mod palette;
pub mod tools;

use std::path::PathBuf;

use glam::{Mat4, Vec2, Vec3};
use winit::keyboard::KeyCode;

use crate::game::custom::{kind_named, Kind, Made, Mark, Plan, Recipe, Set, SETTINGS, MOST_MARKS};
use crate::game::ids::MeshId;
use crate::game::models::custom::{Area, Land, Patch};
use crate::game::models::{raycast_ground, terrain_height};
use crate::game::world::{Kit, StaticProp, World};
use file::Source;
use tools::{heading, pages, slot, Slot, Tool, TABS};
use wiel_engine::font::{draw_text_centered, StackText};
use wiel_engine::input::InputState;
use wiel_engine::math::Ray;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::InstanceRaw;

/// Buttons in the bar of models.
pub const SLOTS: usize = 8;
const BAR_Y: f32 = 0.885;
const SLOT: Vec2 = Vec2::new(0.115, 0.050);
const SLOT_X: f32 = 0.5 - SLOT.x * SLOTS as f32 * 0.5;
const SLOT_Y: f32 = 0.930;
/// Row of tabs over the bar, on the maps made here.
const TAB_H: f32 = 0.034;
const TAB_W: f32 = SLOT.x * SLOTS as f32 / TABS.len() as f32;
/// Radius of the brush, in meters.
const RADII: std::ops::RangeInclusive<f32> = 2.0..=60.0;
const POWERS: std::ops::RangeInclusive<f32> = 1.0..=9.0;
/// Pixels that the mouse travels before a click becomes a drag.
const SLOP_PX: f32 = 6.0;
const TURN_SPEED: f32 = 1.6;
const REACH: f32 = 900.0;
const NOTE_TIME: f32 = 5.0;

/// One step of the undo list.
enum Step {
    Prop(Change),
    /// Ground, before and after.
    Land(Patch, Patch),
    /// Settings and units, before and after.
    Plan(Plan, Plan),
}

/// Change of an object.
struct Change {
    index: usize,
    /// `None` when the change added the prop.
    before: Option<StaticProp>,
    after: StaticProp,
    source: Option<Source>,
}

/// Left button held on the selected prop.
struct Grab {
    from: Vec2,
    /// From the point under the cursor to the pivot of the prop.
    offset: Vec2,
    moving: bool,
}

/// Model from the palette that follows the cursor.
struct Brush {
    kit: &'static Kit,
    turn: f32,
    scale: f32,
}

/// The brush on the ground, from the click until it is let go.
struct Stroke {
    before: Land,
    area: Option<Area>,
    /// Height where it began.
    level: f32,
}

/// Unit or effect that the mouse holds.
struct Hold {
    from: Vec2,
    offset: Vec2,
    moving: bool,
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
    pub selected: Option<usize>,
    /// Origin of the props after `World::generated`.
    sources: Vec<Source>,
    /// The file had lines that could not be used: the next save keeps a copy of it.
    keep_old: bool,
    done: Vec<Step>,
    undone: Vec<Step>,
    /// Prop being changed, as it was before.
    gesture: Option<(usize, StaticProp)>,
    grab: Option<Grab>,
    brush: Option<Brush>,
    page: usize,
    note: String,
    note_time: f32,
    tool: Option<Tool>,
    /// Unit to place with the next click.
    unit: Option<&'static Kind>,
    /// Unit or effect that is selected, in the order of the plan.
    pub marked: Option<usize>,
    hold: Option<Hold>,
    /// Settings as they were before what is being done.
    plan_before: Option<Plan>,
    stroke: Option<Stroke>,
    pub radius: f32,
    pub power: f32,
    /// Units moved or the ground under them changed: they have to be put in place again.
    pub replant: bool,
    lifts: Vec<(usize, f32)>,
    right_was: bool,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            active: false,
            dirty: false,
            warned: false,
            bounds: Vec::new(),
            dir: None,
            redraw: false,
            selected: None,
            sources: Vec::new(),
            keep_old: false,
            done: Vec::new(),
            undone: Vec::new(),
            gesture: None,
            grab: None,
            brush: None,
            page: 0,
            note: String::new(),
            note_time: 0.0,
            tool: None,
            unit: None,
            marked: None,
            hold: None,
            plan_before: None,
            stroke: None,
            radius: 9.0,
            power: 4.0,
            replant: false,
            lifts: Vec::new(),
            right_was: false,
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

    /// Forgets the changes of the previous map and applies the saved ones of `world`, just generated.
    pub fn open_map(&mut self, world: &mut World) {
        (self.done, self.undone, self.sources) = (Vec::new(), Vec::new(), Vec::new());
        (self.gesture, self.grab, self.brush, self.selected) = (None, None, None, None);
        self.drop_tools();
        (self.plan_before, self.stroke, self.page) = (None, None, 0);
        (self.active, self.dirty, self.warned, self.keep_old) = (false, false, false, false);
        if world.city.is_some() {
            return;
        }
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
        self.commit_plan(world);
        let Some(path) = self.dir.as_ref().map(|d| file::place(d, world)) else {
            self.say("NO FOLDER FOR MAPS");
            return false;
        };
        match file::store(&path, &file::write(world, &self.sources), self.keep_old) {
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

    /// Reads the map made in `slot`, without its objects. An empty one is a new map.
    pub fn load_made(&mut self, slot: usize) -> World {
        let text = self.dir.as_ref().and_then(|d| std::fs::read_to_string(file::slot_path(d, slot)).ok());
        let read = text.and_then(|t| Made::read(slot, &t));
        let bad = read.as_ref().map_or(0, |r| r.1);
        if bad > 0 {
            self.say(format!("SAVED MAP: {bad} LINES COULD NOT BE READ"));
            println!("map {}: {bad} lines could not be read", slot + 1);
        }
        World::made(read.map_or_else(|| Made::new(slot, Recipe::default()), |r| r.0))
    }

    /// How the map in `slot` was created, if there is one.
    pub fn recipe(&self, slot: usize) -> Option<Recipe> {
        use std::io::Read;
        // It is at the beginning, and the rest may be long.
        let mut head = Vec::with_capacity(1024);
        std::fs::File::open(file::slot_path(self.dir.as_ref()?, slot)).ok()?.take(1024).read_to_end(&mut head).ok()?;
        crate::game::custom::recipe_of(&String::from_utf8_lossy(&head))
    }

    /// Ends what is being done, on the way out of the editor.
    pub fn close(&mut self, world: &mut World) {
        self.end_stroke(world);
        self.commit_plan(world);
        self.drop_tools();
        self.commit(world);
        (self.active, self.grab, self.brush, self.selected) = (false, None, None, None);
    }

    /// Changes the selected prop. Consecutive calls are one undo step until `commit`.
    pub fn change(&mut self, world: &mut World, f: impl FnOnce(&mut StaticProp)) {
        let Some(i) = self.selected else { return };
        if self.gesture.is_none() {
            self.gesture = Some((i, world.props[i].clone()));
            world.held = Some(i);
            self.redraw = true;
        }
        f(&mut world.props[i]);
    }

    pub fn commit(&mut self, world: &mut World) {
        let Some((index, before)) = self.gesture.take() else { return };
        world.held = None;
        self.redraw = true;
        let after = world.props[index].clone();
        if after.transform != before.transform {
            self.push(Step::Prop(Change { index, before: Some(before), after, source: None }));
        }
    }

    fn push(&mut self, step: Step) {
        self.done.push(step);
        self.undone.clear();
        (self.dirty, self.warned, self.redraw) = (true, false, true);
    }

    fn insert(&mut self, world: &mut World, prop: StaticProp, source: Source) {
        self.commit(world);
        let index = world.props.len();
        world.props.push(prop.clone());
        self.sources.push(source);
        self.selected = Some(index);
        self.push(Step::Prop(Change { index, before: None, after: prop, source: Some(source) }));
    }

    pub fn add(&mut self, world: &mut World, kit: &'static Kit, at: Vec2, turn: f32, scale: f32) {
        let mut prop = kit.build(at);
        prop.turn(turn);
        prop.resize(scale);
        self.insert(world, prop, Source::Kit(kit));
    }

    pub fn duplicate(&mut self, world: &mut World) {
        let Some(i) = self.selected else { return };
        let source = i.checked_sub(world.generated).map_or(Source::Copy(i), |k| self.sources[k]);
        let mut prop = world.props[i].clone();
        // Animated colors stay with the original sign.
        prop.dynamic = false;
        let step = prop.collider.map_or(prop.radius, |c| c.max.x - c.min.x + 0.2);
        prop.slide(prop.xz() + Vec2::X * step);
        self.insert(world, prop, source);
    }

    pub fn delete(&mut self, world: &mut World) {
        self.change(world, StaticProp::remove);
        self.commit(world);
        (self.selected, self.grab) = (None, None);
    }

    pub fn undo(&mut self, world: &mut World) {
        self.settle(world);
        let c = match self.done.pop() {
            None => return,
            Some(Step::Prop(c)) => c,
            Some(step) => {
                self.apply(world, &step, true);
                return self.undone.push(step);
            }
        };
        self.selected = match &c.before {
            Some(p) => {
                world.props[c.index] = p.clone();
                Some(c.index)
            }
            None => {
                // Later changes are already undone, so it is the last one.
                world.props.pop();
                self.sources.pop();
                None
            }
        };
        self.undone.push(Step::Prop(c));
        self.touched();
    }

    pub fn redo(&mut self, world: &mut World) {
        self.settle(world);
        let c = match self.undone.pop() {
            None => return,
            Some(Step::Prop(c)) => c,
            Some(step) => {
                self.apply(world, &step, false);
                return self.done.push(step);
            }
        };
        match c.source {
            Some(source) => {
                world.props.push(c.after.clone());
                self.sources.push(source);
            }
            None => world.props[c.index] = c.after.clone(),
        }
        self.selected = Some(c.index).filter(|_| !c.after.is_removed());
        self.done.push(Step::Prop(c));
        self.touched();
    }

    fn touched(&mut self) {
        (self.dirty, self.warned, self.redraw, self.grab) = (true, false, true, None);
    }

    /// Ends whatever is half done.
    fn settle(&mut self, world: &mut World) {
        self.end_stroke(world);
        self.commit_plan(world);
        self.commit(world);
    }

    /// Ground or settings of one side of a step.
    fn apply(&mut self, world: &mut World, step: &Step, back: bool) {
        match step {
            Step::Land(before, after) => {
                let patch = if back { before } else { after };
                let reach = self.reach_of(world, patch.area);
                world.reshape(&mut self.lifts, reach, |land| land.paste(patch));
            }
            Step::Plan(before, after) => self.set_plan(world, if back { before } else { after }.clone()),
            Step::Prop(_) => {}
        }
        (self.marked, self.selected, self.replant) = (None, None, true);
        self.touched();
    }

    fn set_plan(&mut self, world: &mut World, plan: Plan) {
        let Some(made) = &mut world.made else { return };
        if plan.season() != made.plan.season() {
            made.land.stale = u16::MAX;
        }
        made.plan = plan;
    }

    fn reach_of(&self, world: &World, area: Area) -> Option<(Vec2, Vec2)> {
        let land = &world.made.as_ref()?.land;
        let n = land.size.nodes();
        Some((land.spot(area.z0 * n + area.x0), land.spot(area.z1 * n + area.x1)))
    }

    fn drop_tools(&mut self) {
        (self.brush, self.tool, self.unit, self.hold, self.marked) = (None, None, None, None, None);
    }

    /// Changes the settings or the units. Consecutive calls are one step until `commit_plan`.
    pub fn plan(&mut self, world: &mut World, f: impl FnOnce(&mut Plan)) {
        let Some(made) = &world.made else { return };
        if self.plan_before.is_none() {
            self.plan_before = Some(made.plan.clone());
        }
        let mut plan = made.plan.clone();
        f(&mut plan);
        self.set_plan(world, plan);
        (self.replant, self.redraw) = (true, true);
    }

    pub fn commit_plan(&mut self, world: &World) {
        let Some((before, made)) = self.plan_before.take().zip(world.made.as_ref()) else { return };
        if before != made.plan {
            self.push(Step::Plan(before, made.plan.clone()));
        }
    }

    /// Places a unit or an effect. There is only one start.
    pub fn place(&mut self, world: &mut World, kind: &'static Kind, pos: Vec2, yaw: f32) -> bool {
        let Some(made) = &world.made else { return false };
        let first = made.plan.marks.iter().position(|m| m.kind.name == "start" && kind.name == "start");
        if made.plan.marks.len() >= MOST_MARKS && first.is_none() {
            self.say("THERE IS NO ROOM FOR MORE UNITS");
            return false;
        }
        let mark = Mark { kind, pos, yaw };
        self.plan(world, |p| match first {
            Some(k) => p.marks[k] = mark,
            None => p.marks.push(mark),
        });
        self.commit_plan(world);
        true
    }

    /// Whole-map tools, and those of a single click.
    pub fn stamp(&mut self, world: &mut World, tool: Tool, at: Vec2) {
        self.settle(world);
        let Some(made) = &world.made else { return };
        let whole = made.land.whole();
        let before = made.land.cut(whole);
        world.reshape(&mut self.lifts, None, |land| tool.stamp(land, at));
        let Some(made) = &world.made else { return };
        let after = made.land.cut(whole);
        self.push(Step::Land(before, after));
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
            self.push(Step::Land(stroke.before.cut(area), made.land.cut(area)));
            self.replant = true;
        }
    }

    /// Pointer over the map with the pages of a map made here. Returns whether the objects are left alone.
    fn update_tools(&mut self, world: &mut World, input: &InputState, ground: Option<Vec2>, on_bar: bool, dt: f32) -> bool {
        let held = |keys: &[KeyCode]| keys.iter().any(|&k| input.is_key_down(k));
        let grow = held(&[KeyCode::Equal, KeyCode::BracketRight, KeyCode::NumpadAdd]) as i32 - held(&[KeyCode::Minus, KeyCode::Slash, KeyCode::NumpadSubtract]) as i32;
        let turn = (held(&[KeyCode::KeyQ]) as i32 - held(&[KeyCode::KeyE]) as i32) as f32 * TURN_SPEED * dt;
        let click = input.left_just_pressed && !on_bar;
        if let Some(tool) = self.tool {
            if held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                self.power = (self.power + grow as f32 * 5.0 * dt).clamp(*POWERS.start(), *POWERS.end());
            } else {
                self.radius = (self.radius * (grow as f32 * 1.3 * dt).exp()).clamp(*RADII.start(), *RADII.end());
            }
            if let (Tool::Paint(_), true) = (tool, input.is_key_just_pressed(KeyCode::KeyF)) {
                self.stamp(world, tool, Vec2::ZERO);
            }
            match ground {
                Some(at) if tool == Tool::Sea => {
                    if click {
                        self.stamp(world, tool, at);
                    }
                }
                Some(at) if input.left_down && !on_bar && (self.stroke.is_some() || click) => self.sculpt(world, tool, at, dt),
                _ => self.end_stroke(world),
            }
            return true;
        }
        if let Some(kind) = self.unit {
            if let (Some(at), true) = (ground, click) {
                // Facing away from the middle of the map, unless it is hostile
                let away = at.normalize_or(Vec2::Y);
                let out = if kind.hostile() { -away } else { away };
                self.place(world, kind, at, out.x.atan2(out.y));
            }
            return true;
        }
        let Some(made) = &world.made else { return false };
        if let (Some(at), true) = (ground, click) {
            let near = |m: &Mark| m.pos.distance(at) - m.kind.reach();
            let best = (0..made.plan.marks.len()).min_by(|&a, &b| near(&made.plan.marks[a]).total_cmp(&near(&made.plan.marks[b])));
            self.marked = best.filter(|&k| near(&made.plan.marks[k]) < 0.0);
            self.hold = self.marked.map(|k| Hold { from: input.mouse_pos, offset: made.plan.marks[k].pos - at, moving: false });
            if self.marked.is_some() {
                self.commit(world);
                (self.selected, self.grab) = (None, None);
                return true;
            }
        }
        let Some(k) = self.marked else { return false };
        if !input.left_down {
            self.hold = None;
        }
        let mut busy = turn != 0.0;
        if turn != 0.0 {
            self.plan(world, |p| p.marks[k].yaw += turn);
        }
        if let (Some(h), Some(at)) = (&mut self.hold, ground) {
            h.moving |= input.mouse_pos.distance(h.from) > SLOP_PX;
            if h.moving {
                busy = true;
                let to = at + h.offset;
                self.plan(world, |p| p.marks[k].pos = to);
            }
        }
        if !busy {
            self.commit_plan(world);
        }
        true
    }

    fn delete_mark(&mut self, world: &mut World) -> bool {
        let Some(k) = self.marked.take() else { return false };
        self.plan(world, |p| {
            p.marks.remove(k);
        });
        self.commit_plan(world);
        self.hold = None;
        true
    }

    /// Height where the bar begins.
    fn bar_top(world: &World) -> f32 {
        if world.made.is_some() { BAR_Y - TAB_H } else { BAR_Y }
    }

    /// `ray` goes through the cursor, which is at `mouse` (0..1).
    pub fn update(&mut self, world: &mut World, input: &InputState, ray: &Ray, mouse: Vec2, dt: f32) {
        self.tick(dt);
        let pressed = |k| input.is_key_just_pressed(k);
        let held = |keys: &[KeyCode]| keys.iter().any(|&k| input.is_key_down(k));
        if held(&[KeyCode::ControlLeft, KeyCode::ControlRight]) {
            if pressed(KeyCode::KeyZ) {
                self.undo(world);
            } else if pressed(KeyCode::KeyY) {
                self.redo(world);
            } else if pressed(KeyCode::KeyD) {
                self.duplicate(world);
            } else if pressed(KeyCode::KeyS) {
                self.save(world);
            }
        }
        if pressed(KeyCode::Tab) {
            self.page = (self.page + 1) % pages(world.made.is_some());
        }
        if pressed(KeyCode::Delete) || pressed(KeyCode::Backspace) {
            if !self.delete_mark(world) {
                self.delete(world);
            }
        }
        let on_bar = mouse.y >= Self::bar_top(world);
        let right_click = input.right_down && !std::mem::replace(&mut self.right_was, input.right_down);
        if on_bar && right_click {
            self.click_bar(world, mouse, true);
        } else if input.right_down && !on_bar {
            self.end_stroke(world);
            (self.brush, self.tool, self.unit) = (None, None, None);
        }

        let limit = world.arena_half_size + 25.0;
        let ground = raycast_ground(ray, REACH).map(|p| Vec2::new(p.x, p.z).clamp(Vec2::splat(-limit), Vec2::splat(limit)));
        if input.left_just_pressed && on_bar {
            self.click_bar(world, mouse, false);
        }
        if world.made.is_some() && self.update_tools(world, input, ground, on_bar, dt) {
            return;
        }
        if input.left_just_pressed && on_bar {
            // Already seen to
        } else if input.left_just_pressed {
            if let Some(Brush { kit, turn, scale }) = self.brush {
                if let Some(at) = ground {
                    self.add(world, kit, at, turn, scale);
                }
            } else {
                self.commit(world);
                self.selected = world.pick_prop(ray, REACH, &self.bounds);
                self.grab = self.selected.zip(ground).map(|(i, at)| Grab { from: input.mouse_pos, offset: world.props[i].xz() - at, moving: false });
            }
        }
        if !input.left_down {
            self.grab = None;
        }

        let turn = (held(&[KeyCode::KeyQ]) as i32 - held(&[KeyCode::KeyE]) as i32) as f32 * TURN_SPEED * dt;
        // Both the US and the Spanish places of + and -.
        let grow = held(&[KeyCode::Equal, KeyCode::BracketRight, KeyCode::NumpadAdd]) as i32 - held(&[KeyCode::Minus, KeyCode::Slash, KeyCode::NumpadSubtract]) as i32;
        let scale = (grow as f32 * 0.8 * dt).exp();
        if let Some(b) = &mut self.brush {
            b.turn += turn;
            b.scale = (b.scale * scale).clamp(0.4, 3.0);
            return;
        }
        let mut busy = false;
        if let (Some(g), Some(at)) = (&mut self.grab, ground) {
            g.moving |= input.mouse_pos.distance(g.from) > SLOP_PX;
            if g.moving {
                let to = at + g.offset;
                self.change(world, |p| p.slide(to));
            }
        }
        busy |= self.grab.as_ref().is_some_and(|g| g.moving);
        if turn != 0.0 || grow != 0 {
            busy = true;
            self.change(world, |p| {
                p.turn(turn);
                p.resize(scale);
            });
        }
        if !busy {
            self.commit(world);
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.note_time = (self.note_time - dt).max(0.0);
    }

    fn click_bar(&mut self, world: &mut World, mouse: Vec2, back: bool) {
        self.settle(world);
        if mouse.y < BAR_Y {
            let tab = ((mouse.x - SLOT_X) / TAB_W).floor();
            if let Some(group) = TABS.get(tab as usize).filter(|_| tab >= 0.0) {
                self.drop_tools();
                self.page = tools::first_of(group);
            }
            return;
        }
        let k = (mouse.x - SLOT_X) / SLOT.x;
        if mouse.y < SLOT_Y || k < 0.0 {
            return;
        }
        let Some(slot) = slot(self.page, k as usize) else { return };
        if let Slot::Set(set) = slot {
            return self.turn_setting(world, set, back);
        }
        if back {
            return;
        }
        self.drop_tools();
        self.selected = None;
        match slot {
            Slot::Kit(kit) => self.brush = Some(Brush { kit, turn: 0.0, scale: 1.0 }),
            Slot::Tool(t) if t.at_once() => self.stamp(world, t, Vec2::ZERO),
            Slot::Tool(t) => self.tool = Some(t),
            Slot::Mark(name) => self.unit = kind_named(name),
            Slot::Set(_) => {}
        }
    }

    fn turn_setting(&mut self, world: &mut World, set: Set, back: bool) {
        self.plan(world, |p| p.turn(set, back));
        self.commit_plan(world);
    }

    /// Outline of the selected prop and preview of the model to place.
    pub fn render(&self, renderer: &mut Renderer, world: &World, ray: &Ray, mouse: Vec2) {
        if let Some(p) = self.selected.map(|i| &world.props[i]) {
            let (lo, hi) = self.bounds.get(p.mesh as usize).copied().unwrap_or((Vec3::splat(-0.5), Vec3::splat(0.5)));
            let t = &p.transform;
            let (size, mid) = ((hi - lo) * t.scale, (hi + lo) * 0.5 * t.scale);
            let thick = (p.radius * 0.012).clamp(0.02, 0.12);
            for axis in 0..3 {
                for corner in 0..4 {
                    let side = |bit: i32| if corner & bit == 0 { -0.5 } else { 0.5 };
                    let mut at = Vec3::ZERO;
                    at[(axis + 1) % 3] = side(1) * size[(axis + 1) % 3];
                    at[(axis + 2) % 3] = side(2) * size[(axis + 2) % 3];
                    let mut bar = Vec3::splat(thick);
                    bar[axis] = size[axis] + thick;
                    let at = t.position + t.rotation * (mid + at);
                    let m = Mat4::from_scale_rotation_translation(bar, t.rotation, at);
                    renderer.submit(MeshId::Box, InstanceRaw::new(m, [1.0, 0.72, 0.15, 2.2]), at, size[axis]);
                }
            }
        }
        let over = raycast_ground(ray, REACH).filter(|_| mouse.y < Self::bar_top(world));
        self.render_marks(renderer, world, over);
        if let (Some(b), Some(at)) = (&self.brush, over) {
            let mut p = b.kit.build(Vec2::new(at.x, at.z));
            p.turn(b.turn);
            p.resize(b.scale);
            renderer.submit(p.mesh, p.instance, p.center, p.radius);
        }
    }

    /// Feet of the units, and the circle of the brush over the ground.
    fn render_marks(&self, renderer: &mut Renderer, world: &World, over: Option<Vec3>) {
        let Some(made) = &world.made else { return };
        let ring = |renderer: &mut Renderer, p: Vec2, r: f32, color: [f32; 4]| {
            let n = ((r * 5.0) as usize).clamp(14, 72);
            let arc = std::f32::consts::TAU / n as f32;
            for k in 0..n {
                let d = Vec2::from_angle(k as f32 * arc);
                let q = p + d * r;
                let at = Vec3::new(q.x, terrain_height(q.x, q.y).max(0.0) + 0.12, q.y);
                let m = Mat4::from_scale_rotation_translation(Vec3::new(0.10 + r * 0.004, 0.10, r * arc * 0.62), glam::Quat::from_rotation_y(-(k as f32) * arc), at);
                renderer.submit(MeshId::Particle, InstanceRaw::new(m, color), at, r * arc);
            }
        };
        for (k, m) in made.plan.marks.iter().enumerate() {
            let on = self.marked == Some(k);
            let mut c = m.kind.color();
            if on {
                c = [1.0, 0.80, 0.20, 2.8];
            }
            ring(renderer, m.pos, m.kind.reach(), c);
            // Which way it looks
            let foot = Vec3::new(m.pos.x, terrain_height(m.pos.x, m.pos.y).max(0.0) + 0.12, m.pos.y);
            let rot = glam::Quat::from_rotation_y(m.yaw);
            let nose = foot + rot * Vec3::Z * (m.kind.reach() + 0.5);
            renderer.submit(MeshId::Particle, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.14, 0.10, 0.9), rot, nose), c), nose, 1.0);
            if !m.kind.shows() {
                let pole = foot + Vec3::Y * 1.6;
                renderer.submit(MeshId::Particle, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.12, 3.2, 0.12), rot, pole), c), pole, 2.0);
                let flag = foot + Vec3::Y * 2.8 + rot * Vec3::Z * 0.55;
                renderer.submit(MeshId::Particle, InstanceRaw::new(Mat4::from_scale_rotation_translation(Vec3::new(0.06, 0.7, 1.0), rot, flag), c), flag, 1.0);
            }
        }
        let Some(p) = over.map(|p| Vec2::new(p.x, p.z)) else { return };
        if let Some(t) = self.tool {
            let c = match t {
                Tool::Lake | Tool::River | Tool::Sea => [0.20, 0.62, 1.0, 2.4],
                Tool::Paint(g) => {
                    let [a, _] = g.tones();
                    [a[0] * 1.5 + 0.1, a[1] * 1.5 + 0.1, a[2] * 1.5 + 0.1, 2.0]
                }
                _ => [1.0, 0.72, 0.15, 2.4],
            };
            ring(renderer, p, if t == Tool::Sea { 3.0 } else { self.radius }, c);
        } else if let Some(k) = self.unit {
            ring(renderer, p, k.reach(), k.color());
        }
    }

    /// Bar of the maps made here: its tabs, and buttons that show the value of each setting.
    fn render_tabs(&self, renderer: &mut Renderer) {
        let top = BAR_Y - TAB_H;
        renderer.submit_hud_rect(0.0, top, 1.0, TAB_H, [0.05, 0.06, 0.05, 0.86]);
        for (k, tab) in TABS.iter().enumerate() {
            let on = heading(self.page).0 == *tab;
            let x = SLOT_X + TAB_W * k as f32;
            renderer.submit_hud_rect(x + 0.002, top + 0.004, TAB_W - 0.004, TAB_H - 0.006, if on { [0.40, 0.32, 0.10, 0.96] } else { [0.12, 0.14, 0.11, 0.95] });
            draw_text_centered(renderer, tab, x + TAB_W * 0.5, top + 0.010, 0.0062, 0.016, if on { [1.0; 4] } else { [0.80, 0.82, 0.72, 0.95] });
        }
    }

    pub fn render_hud(&self, renderer: &mut Renderer, world: &World) {
        use std::fmt::Write;
        let (amber, pale) = ([0.95, 0.68, 0.22, 1.0], [0.80, 0.82, 0.72, 0.95]);
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 0.088, [0.05, 0.06, 0.05, 0.82]);
        let mut title = StackText::<64>::new();
        let _ = match &world.made {
            Some(m) => write!(title, "MAP EDITOR   MY MAP {}{}", m.slot + 1, if self.dirty { "   UNSAVED" } else { "" }),
            None => write!(title, "MAP EDITOR   {}{}", world.map_id.label(), if self.dirty { "   UNSAVED" } else { "" }),
        };
        draw_text_centered(renderer, title.as_str(), 0.5, 0.012, 0.0085, 0.021, amber);
        let hint = if self.tool.is_some() {
            "HOLD THE LEFT BUTTON TO USE THE TOOL   +/- BRUSH SIZE   SHIFT +/- FORCE   RMB DROP TOOL"
        } else {
            "CLICK SELECT   DRAG MOVE   Q/E TURN   +/- SIZE   DEL REMOVE   RMB DROP MODEL"
        };
        draw_text_centered(renderer, hint, 0.5, 0.042, 0.0060, 0.0155, pale);
        draw_text_centered(renderer, "CTRL+D COPY   CTRL+Z UNDO   CTRL+Y REDO   CTRL+S SAVE   WASD/WHEEL/MMB CAMERA   ESC MENU", 0.5, 0.064, 0.0060, 0.0155, pale);

        renderer.submit_hud_rect(0.0, BAR_Y, 1.0, 1.0 - BAR_Y, [0.05, 0.06, 0.05, 0.86]);
        let made = world.made.as_ref();
        if made.is_some() {
            self.render_tabs(renderer);
        }
        let mut head = StackText::<96>::new();
        let _ = match self.tool {
            Some(Tool::Sea) => write!(head, "{}", Tool::Sea.hint()),
            Some(t) => write!(head, "{}   BRUSH {:.0} M   FORCE {:.0}", t.hint(), self.radius, self.power),
            None => {
                let page = heading(self.page).1;
                // Position among the pages with the same tab
                let alike = |k: &usize| heading(*k).0 == heading(self.page).0;
                let (n, of) = ((0..=self.page).filter(alike).count(), (0..pages(made.is_some())).filter(alike).count());
                if matches!(slot(self.page, 0), Some(Slot::Set(_))) {
                    write!(head, "{page}   CLICK: NEXT   RIGHT CLICK: PREVIOUS")
                } else if of > 1 {
                    write!(head, "{page}  {n}/{of}   TAB: NEXT")
                } else {
                    write!(head, "{page}")
                }
            }
        };
        draw_text_centered(renderer, head.as_str(), 0.5, 0.899, 0.0068, 0.0175, amber);
        for i in 0..SLOTS {
            let Some(slot) = slot(self.page, i) else { break };
            let x = SLOT_X + SLOT.x * i as f32;
            let (label, on) = match slot {
                Slot::Kit(kit) => (kit.label, self.brush.as_ref().is_some_and(|b| b.kit.name == kit.name)),
                Slot::Tool(t) => (t.label(), self.tool == Some(t)),
                Slot::Mark(name) => (kind_named(name).map_or("", |k| k.label), self.unit.is_some_and(|k| k.name == name)),
                Slot::Set(set) => (SETTINGS[set as usize].label, false),
            };
            renderer.submit_hud_rect(x + 0.003, SLOT_Y, SLOT.x - 0.006, SLOT.y, if on { [0.40, 0.32, 0.10, 0.96] } else { [0.15, 0.17, 0.13, 0.95] });
            let ink = if on { [1.0; 4] } else { pale };
            if let Slot::Tool(Tool::Paint(g)) = slot {
                let [a, _] = g.tones();
                let c = a.map(|v| v.powf(1.0 / 2.2));
                renderer.submit_hud_rect(x + 0.006, SLOT_Y + 0.036, SLOT.x - 0.012, 0.009, [c[0], c[1], c[2], 1.0]);
            }
            match (slot, made) {
                (Slot::Set(set), Some(m)) => {
                    draw_text_centered(renderer, label, x + SLOT.x * 0.5, SLOT_Y + 0.007, 0.0054, 0.014, ink);
                    draw_text_centered(renderer, m.plan.label(set), x + SLOT.x * 0.5, SLOT_Y + 0.028, 0.0062, 0.016, amber);
                }
                _ => draw_text_centered(renderer, label, x + SLOT.x * 0.5, SLOT_Y + 0.014, 0.0062, 0.016, ink),
            }
        }
    }

    /// Last message, also shown after leaving the editor.
    pub fn render_note(&self, renderer: &mut Renderer) {
        let a = self.note_time.min(1.0);
        if a > 0.0 {
            renderer.submit_hud_rect(0.0, 0.112, 1.0, 0.040, [0.05, 0.05, 0.04, 0.75 * a]);
            draw_text_centered(renderer, &self.note, 0.5, 0.122, 0.0075, 0.019, [1.0, 0.78, 0.30, a]);
        }
    }
}
