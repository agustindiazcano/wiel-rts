//! Map editor: places, moves, turns, scales and removes the props of the current map. The battle
//! is stopped while it is open, so colliders and paths are only rebuilt on the way out.
pub mod file;
pub mod palette;

use std::path::PathBuf;

use glam::{Mat4, Vec2, Vec3};
use winit::keyboard::KeyCode;

use crate::game::ids::MeshId;
use crate::game::models::raycast_ground;
use crate::game::world::{Kit, StaticProp, World};
use file::Source;
use palette::PAGES;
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
/// Pixels that the mouse travels before a click becomes a drag.
const SLOP_PX: f32 = 6.0;
const TURN_SPEED: f32 = 1.6;
const REACH: f32 = 900.0;
const NOTE_TIME: f32 = 5.0;

/// One step of the undo list.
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

#[derive(Default)]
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
    done: Vec<Change>,
    undone: Vec<Change>,
    /// Prop being changed, as it was before.
    gesture: Option<(usize, StaticProp)>,
    grab: Option<Grab>,
    brush: Option<Brush>,
    page: usize,
    note: String,
    note_time: f32,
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
        (self.active, self.dirty, self.warned, self.keep_old) = (false, false, false, false);
        if world.city.is_some() {
            return;
        }
        let Some(path) = self.dir.as_ref().map(|d| file::path(d, world.map_id)) else { return };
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
        let Some(path) = self.dir.as_ref().map(|d| file::path(d, world.map_id)) else {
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

    /// Ends what is being done, on the way out of the editor.
    pub fn close(&mut self, world: &mut World) {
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
            self.push(Change { index, before: Some(before), after, source: None });
        }
    }

    fn push(&mut self, change: Change) {
        self.done.push(change);
        self.undone.clear();
        (self.dirty, self.warned, self.redraw) = (true, false, true);
    }

    fn insert(&mut self, world: &mut World, prop: StaticProp, source: Source) {
        self.commit(world);
        let index = world.props.len();
        world.props.push(prop.clone());
        self.sources.push(source);
        self.selected = Some(index);
        self.push(Change { index, before: None, after: prop, source: Some(source) });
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
        self.commit(world);
        let Some(c) = self.done.pop() else { return };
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
        self.undone.push(c);
        self.touched();
    }

    pub fn redo(&mut self, world: &mut World) {
        self.commit(world);
        let Some(c) = self.undone.pop() else { return };
        match c.source {
            Some(source) => {
                world.props.push(c.after.clone());
                self.sources.push(source);
            }
            None => world.props[c.index] = c.after.clone(),
        }
        self.selected = Some(c.index).filter(|_| !c.after.is_removed());
        self.done.push(c);
        self.touched();
    }

    fn touched(&mut self) {
        (self.dirty, self.warned, self.redraw, self.grab) = (true, false, true, None);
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
            self.page = (self.page + 1) % PAGES.len();
        }
        if pressed(KeyCode::Delete) || pressed(KeyCode::Backspace) {
            self.delete(world);
        }
        if input.right_down {
            self.brush = None;
        }

        let limit = world.arena_half_size + 25.0;
        let ground = raycast_ground(ray, REACH).map(|p| Vec2::new(p.x, p.z).clamp(Vec2::splat(-limit), Vec2::splat(limit)));
        let on_bar = mouse.y >= BAR_Y;
        if input.left_just_pressed && on_bar {
            self.click_bar(world, mouse);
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

    fn click_bar(&mut self, world: &mut World, mouse: Vec2) {
        self.commit(world);
        let slot = (mouse.x - SLOT_X) / SLOT.x;
        if mouse.y < SLOT_Y || slot < 0.0 {
            return;
        }
        if let Some(kit) = PAGES[self.page].1.get(slot as usize) {
            self.selected = None;
            self.brush = Some(Brush { kit, turn: 0.0, scale: 1.0 });
        }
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
        if let (Some(b), Some(at), true) = (&self.brush, raycast_ground(ray, REACH), mouse.y < BAR_Y) {
            let mut p = b.kit.build(Vec2::new(at.x, at.z));
            p.turn(b.turn);
            p.resize(b.scale);
            renderer.submit(p.mesh, p.instance, p.center, p.radius);
        }
    }

    pub fn render_hud(&self, renderer: &mut Renderer, world: &World) {
        use std::fmt::Write;
        let (amber, pale) = ([0.95, 0.68, 0.22, 1.0], [0.80, 0.82, 0.72, 0.95]);
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 0.088, [0.05, 0.06, 0.05, 0.82]);
        let mut title = StackText::<64>::new();
        let _ = write!(title, "MAP EDITOR   {}{}", world.map_id.label(), if self.dirty { "   UNSAVED" } else { "" });
        draw_text_centered(renderer, title.as_str(), 0.5, 0.012, 0.0085, 0.021, amber);
        draw_text_centered(renderer, "CLICK SELECT   DRAG MOVE   Q/E TURN   +/- SIZE   DEL REMOVE   RMB DROP MODEL", 0.5, 0.042, 0.0060, 0.0155, pale);
        draw_text_centered(renderer, "CTRL+D COPY   CTRL+Z UNDO   CTRL+Y REDO   CTRL+S SAVE   WASD/WHEEL/MMB CAMERA   ESC MENU", 0.5, 0.064, 0.0060, 0.0155, pale);

        renderer.submit_hud_rect(0.0, BAR_Y, 1.0, 1.0 - BAR_Y, [0.05, 0.06, 0.05, 0.86]);
        let (page, kits) = PAGES[self.page];
        let mut head = StackText::<48>::new();
        let _ = write!(head, "{page}  {}/{}   TAB: NEXT", self.page + 1, PAGES.len());
        draw_text_centered(renderer, head.as_str(), 0.5, 0.899, 0.0068, 0.0175, amber);
        for (i, kit) in kits.iter().enumerate() {
            let x = SLOT_X + SLOT.x * i as f32;
            let on = self.brush.as_ref().is_some_and(|b| b.kit.name == kit.name);
            renderer.submit_hud_rect(x + 0.003, SLOT_Y, SLOT.x - 0.006, SLOT.y, if on { [0.40, 0.32, 0.10, 0.96] } else { [0.15, 0.17, 0.13, 0.95] });
            draw_text_centered(renderer, kit.label, x + SLOT.x * 0.5, SLOT_Y + 0.017, 0.0062, 0.016, if on { [1.0; 4] } else { pale });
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
