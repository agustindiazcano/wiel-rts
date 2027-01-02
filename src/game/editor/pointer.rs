//! Mouse and keyboard of the map editor: the widgets, the tools on the ground and what is selected.
use glam::Vec2;
use winit::keyboard::KeyCode;

use super::palette::kit;
use super::panel::TABS;
use super::tools::Tool;
use super::ui::{covers, Act, FOOT, PANEL};
use super::{Brush, Editor, Field, Grab, Listing, Pick, Request, What, POWERS, RADII};
use crate::game::custom::dials::Dial;
use crate::game::custom::{kind_named, plain, rules, Gear, Mark, Recipe, Set, Waves, BRIEF, NAME};
use crate::game::models::raycast_ground;
use crate::game::workshop::{has_gear, has_gun, has_health};
use crate::game::world::World;
use wiel_engine::camera::TacticalCamera;
use wiel_engine::input::InputState;

/// Pixels that the mouse travels before a click becomes a drag.
const SLOP_PX: f32 = 6.0;
const TURN_SPEED: f32 = 1.6;
const EIGHTH: f32 = std::f32::consts::FRAC_PI_4;
const REACH: f32 = 900.0;
const GRID: f32 = 0.5;
const SCROLL_ROWS: f32 = 3.0;

const LETTERS: [(KeyCode, char); 41] = {
    use KeyCode::*;
    [
        (KeyA, 'A'), (KeyB, 'B'), (KeyC, 'C'), (KeyD, 'D'), (KeyE, 'E'), (KeyF, 'F'), (KeyG, 'G'), (KeyH, 'H'), (KeyI, 'I'), (KeyJ, 'J'), (KeyK, 'K'),
        (KeyL, 'L'), (KeyM, 'M'), (KeyN, 'N'), (KeyO, 'O'), (KeyP, 'P'), (KeyQ, 'Q'), (KeyR, 'R'), (KeyS, 'S'), (KeyT, 'T'), (KeyU, 'U'), (KeyV, 'V'),
        (KeyW, 'W'), (KeyX, 'X'), (KeyY, 'Y'), (KeyZ, 'Z'), (Digit0, '0'), (Digit1, '1'), (Digit2, '2'), (Digit3, '3'), (Digit4, '4'), (Digit5, '5'),
        (Digit6, '6'), (Digit7, '7'), (Digit8, '8'), (Digit9, '9'), (Space, ' '), (Period, '.'), (Minus, '-'), (NumpadSubtract, '-'), (NumpadDecimal, '.'),
    ]
};

/// Keys that are down, and what was just pressed.
struct Keys<'a>(&'a InputState);

impl Keys<'_> {
    fn held(&self, keys: &[KeyCode]) -> bool {
        keys.iter().any(|&k| self.0.is_key_down(k))
    }

    fn shift(&self) -> bool {
        self.held(&[KeyCode::ShiftLeft, KeyCode::ShiftRight])
    }

    fn ctrl(&self) -> bool {
        self.held(&[KeyCode::ControlLeft, KeyCode::ControlRight])
    }

    /// Q and E.
    fn turn(&self) -> f32 {
        self.held(&[KeyCode::KeyQ]) as i32 as f32 - self.held(&[KeyCode::KeyE]) as i32 as f32
    }

    /// Both the US and the Spanish places of + and -.
    fn grow(&self) -> f32 {
        let more = self.held(&[KeyCode::Equal, KeyCode::BracketRight, KeyCode::NumpadAdd]);
        more as i32 as f32 - self.held(&[KeyCode::Minus, KeyCode::Slash, KeyCode::NumpadSubtract]) as i32 as f32
    }
}

impl Editor {
    /// Keys are for a text, and not for the view or the map.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Whether the right button turns the view.
    pub fn orbits(&self, input: &InputState) -> bool {
        input.right_down && self.right_from.is_some() && !input.is_key_down(KeyCode::KeyR)
    }

    /// Escape leaves one thing at a time. `false` when there is nothing left but the menu.
    pub fn step_back(&mut self, world: &mut World) -> bool {
        if self.typing.is_some() {
            self.end_typing(world, false);
        } else if self.listing != Listing::None {
            (self.listing, self.scroll) = (Listing::None, 0.0);
        } else if self.tool.is_some() || self.brush.is_some() || !self.picks.is_empty() {
            self.commit(world);
            self.drop_tools();
        } else {
            return false;
        }
        self.layout(world);
        true
    }

    /// Ground under the mouse, inside the map.
    pub(super) fn aim(&self, world: &World, cam: &TacticalCamera, mouse: Vec2, screen: Vec2) -> Option<Vec2> {
        let limit = Vec2::splat(world.arena_half_size + 25.0);
        raycast_ground(&cam.screen_to_ray(mouse.x, mouse.y, screen.x, screen.y), REACH).map(|p| Vec2::new(p.x, p.z).clamp(-limit, limit))
    }

    pub(super) fn snapped(&self, p: Vec2) -> Vec2 {
        if self.snap { (p / GRID).round() * GRID } else { p }
    }

    pub fn update(&mut self, world: &mut World, input: &InputState, cam: &TacticalCamera, screen: Vec2, dt: f32) {
        self.tick(dt);
        let mouse = input.mouse_pos;
        let over = covers(mouse / screen);
        let ground = self.aim(world, cam, mouse, screen);
        self.watch_layer(world, dt);
        // It stays when the mouse leaves the map: whoever goes to write to the agent still means that place.
        self.pointed = ground.filter(|_| !over).or(self.pointed);
        let keys = Keys(input);
        if self.typing.is_some() {
            self.write(world, input, dt);
        } else {
            self.shortcuts(world, input, ground.filter(|_| !over));
        }
        self.press_widgets(world, input, mouse / screen);
        self.right_button(world, input, over, ground);
        let typing = self.typing.is_some();
        let click = input.left_just_pressed && !over;
        self.straight = keys.shift() && !typing;
        if self.sliding.is_some() {
            // The mouse belongs to a slider
        } else if self.tool.is_some() {
            self.use_tool(world, input, ground, over, dt);
        } else if self.brush.is_some() {
            self.use_brush(world, input, ground, click, dt);
        } else {
            self.use_hands(world, input, cam, screen, ground, click, dt);
        }
        self.layout(world);
    }

    fn shortcuts(&mut self, world: &mut World, input: &InputState, ground: Option<Vec2>) {
        let (keys, pressed) = (Keys(input), |k| input.is_key_just_pressed(k));
        if keys.ctrl() {
            let acts = [
                (KeyCode::KeyZ, if keys.shift() { Act::Redo } else { Act::Undo }), (KeyCode::KeyY, Act::Redo), (KeyCode::KeyS, Act::Save),
                (KeyCode::KeyC, Act::Copy), (KeyCode::KeyN, Act::New), (KeyCode::KeyO, Act::Open),
            ];
            if let Some((_, act)) = acts.into_iter().find(|a| pressed(a.0)) {
                self.act(world, act, false);
            } else if pressed(KeyCode::KeyV) {
                self.drop_hands();
                self.paste(world, ground);
            } else if pressed(KeyCode::KeyD) {
                self.duplicate(world);
            } else if pressed(KeyCode::KeyA) {
                self.act(world, Act::Deselect, false);
                self.picks.extend(self.everything(world));
            }
            return;
        }
        for (k, key) in [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5].into_iter().enumerate() {
            if pressed(key) && (k == 0 || world.made.is_some()) {
                self.act(world, Act::Tab(k), false);
            }
        }
        if pressed(KeyCode::Tab) {
            let n = if world.made.is_some() { TABS.len() } else { 1 };
            self.act(world, Act::Tab((self.tab + if keys.shift() { n - 1 } else { 1 }) % n), false);
        }
        if pressed(KeyCode::F5) {
            self.act(world, Act::Play, false);
        }
        if pressed(KeyCode::Delete) || pressed(KeyCode::Backspace) {
            self.delete(world);
        }
        if pressed(KeyCode::KeyG) {
            self.act(world, Act::Snap, false);
        }
        if pressed(KeyCode::KeyR) {
            self.act(world, Act::Turn, keys.shift());
        }
        if pressed(KeyCode::KeyF) {
            if self.tool.is_some() {
                self.act(world, Act::Fill, false);
            } else if !self.picks.is_empty() {
                let middle = self.picks.iter().map(|&p| self.place_of(world, p)).sum::<Vec2>() / self.picks.len() as f32;
                self.request = Some(Request::Look(middle));
            }
        }
    }

    /// Everything that can be selected.
    fn everything(&self, world: &World) -> Vec<Pick> {
        let marks = world.made.as_ref().map_or(0, |m| m.plan.marks.len());
        (0..world.props.len()).filter(|&i| !world.locked(i)).map(Pick::Prop).chain((0..marks).map(Pick::Mark)).collect()
    }

    fn drop_hands(&mut self) {
        (self.brush, self.tool, self.road_from) = (None, None, None);
    }

    /// Dragging turns the view; a click drops what is in hand. With R, everything looks at the mouse.
    fn right_button(&mut self, world: &mut World, input: &InputState, over: bool, ground: Option<Vec2>) {
        let was = std::mem::replace(&mut self.right_was, input.right_down);
        if input.right_down && !was && !over {
            self.right_from = Some(input.mouse_pos);
        }
        let Some(from) = self.right_from else { return };
        if input.right_down {
            let Some(at) = ground.filter(|_| input.is_key_down(KeyCode::KeyR) && self.typing.is_none()) else { return };
            let spots: Vec<Vec2> = self.picks.iter().map(|&p| self.place_of(world, p)).collect();
            let look = |n: usize| (at - spots[n]).try_normalize().map(|d| d.x.atan2(d.y));
            self.change(world, |n, p| {
                if let Some(yaw) = look(n) {
                    p.turn(yaw - p.yaw());
                }
            });
            self.change_marks(world, |n, m| m.yaw = look(n).unwrap_or(m.yaw));
            return;
        }
        self.right_from = None;
        // A click where the button went down, and not the end of a turn of the view
        if from.distance(input.mouse_pos) <= SLOP_PX && !input.is_key_down(KeyCode::KeyR) {
            self.commit(world);
            self.drop_tools();
        }
    }

    // ---- Widgets

    fn press_widgets(&mut self, world: &mut World, input: &InputState, mouse: Vec2) {
        if let Some((act, at, size)) = self.sliding {
            if input.left_down {
                self.slide(world, act, ((mouse - at) / size).clamp(Vec2::ZERO, Vec2::ONE));
            } else {
                self.commit(world);
                self.sliding = None;
            }
            return;
        }
        if input.scroll_delta != 0.0 && mouse.x > PANEL {
            self.scroll -= input.scroll_delta.signum() * (input.scroll_delta.abs() * SCROLL_ROWS).ceil();
        }
        let right = input.right_down && !self.right_was;
        if !input.left_just_pressed && !right {
            return;
        }
        let under = self.widgets.iter().find(|w| w.has(mouse)).map(|w| (w.act, w.at, w.size, w.why, w.is_back(mouse.x)));
        // A click somewhere else ends a text
        let field = |act| match act {
            Act::Search => Some(Field::Search),
            Act::Name => Some(Field::Name),
            Act::Brief => Some(Field::Brief),
            _ => None,
        };
        if self.typing.is_some() && under.and_then(|u| field(u.0)) != self.typing {
            self.end_typing(world, true);
        }
        let Some((act, at, size, why, back)) = under.filter(|u| u.0 != Act::None) else { return };
        if !why.is_empty() {
            return self.say(why);
        }
        if act.slides() {
            if right {
                self.reset(world, act);
            } else {
                self.commit(world);
                self.sliding = Some((act, at, size));
                self.slide(world, act, ((mouse - at) / size).clamp(Vec2::ZERO, Vec2::ONE));
            }
        } else {
            self.act(world, act, right || back);
        }
    }

    /// Presses the first button whose text begins with `label`, for the sandbox.
    pub fn press(&mut self, world: &mut World, label: &str) -> bool {
        self.unrolled = true;
        self.layout(world);
        self.unrolled = false;
        let found = self.widgets.iter().find(|w| w.act != Act::None && w.why.is_empty() && !w.act.slides() && w.label.as_str().starts_with(label)).map(|w| w.act);
        if let Some(act) = found {
            self.act(world, act, false);
        }
        self.layout(world);
        found.is_some()
    }

    /// Middle of the first widget with that text.
    #[cfg(test)]
    pub fn button(&self, label: &str) -> Option<Vec2> {
        self.widgets.iter().find(|w| w.label.as_str() == label).map(|w| w.at + w.size * 0.5)
    }

    /// Loses what is not saved only the second time.
    fn risky(&mut self) -> bool {
        let first = self.dirty && !std::mem::replace(&mut self.warned, true);
        if first {
            self.say("THERE ARE CHANGES THAT ARE NOT SAVED: CLICK AGAIN TO LOSE THEM");
        }
        first
    }

    pub(super) fn act(&mut self, world: &mut World, act: Act, back: bool) {
        self.commit(world);
        // The right button only goes back through values.
        let turns = matches!(act, Act::Set(_) | Act::Gun | Act::Turn | Act::DraftSize | Act::DraftShape | Act::DraftGround | Act::DraftSeed);
        if back && !turns {
            return;
        }
        match act {
            Act::Menu => self.request = Some(Request::Menu),
            Act::Play => self.request = Some(Request::Play),
            Act::New => {
                let slot = self.free_slot();
                self.show(Listing::New { slot, recipe: Recipe { seed: slot as u32 + 1, ..Recipe::default() } });
            }
            Act::Open => {
                self.list_names();
                self.show(Listing::Open);
            }
            Act::Import => {
                self.list_files();
                self.show(Listing::Import);
            }
            Act::Back => self.show(Listing::None),
            Act::Save => drop(self.save(world)),
            Act::Export => drop(self.export(world)),
            Act::Undo => self.undo(world),
            Act::Redo => self.redo(world),
            Act::Copy => {
                self.copy(world);
                if !self.clips.is_empty() {
                    self.say("COPIED: CTRL+V PUTS IT WHERE THE MOUSE IS");
                }
            }
            Act::Paste => {
                self.drop_hands();
                self.paste(world, None);
            }
            Act::Turn => {
                let by = if back { -EIGHTH } else { EIGHTH };
                if let Some(b) = &mut self.brush {
                    b.turn = Some(b.turn.unwrap_or(0.0) + by);
                } else {
                    self.turn(world, by);
                    self.commit(world);
                }
            }
            Act::Follow => self.presence.follow = !self.presence.follow,
            Act::Agent => {
                let (_, allowed) = self.agent_may(world);
                self.allow_agent(world, !allowed);
            }
            Act::Delete => self.delete(world),
            Act::Grow | Act::Shrink => {
                let k = if act == Act::Grow { 1.1 } else { 1.0 / 1.1 };
                self.change(world, |_, p| {
                    p.resize(k);
                });
                self.commit(world);
            }
            Act::Deselect => self.drop_tools(),
            Act::Tab(k) => {
                self.show(Listing::None);
                if k != self.tab {
                    self.drop_hands();
                    self.search.clear();
                }
                self.tab = k;
            }
            Act::Group(id) => self.open[id] = !self.open[id],
            Act::Snap => self.snap = !self.snap,
            Act::Kit(name) => self.take(kit(name).map(What::Kit)),
            Act::Mark(name) => self.take(kind_named(name).map(What::Mark)),
            Act::Tool(t) if t.at_once() => self.stamp(world, t, Vec2::ZERO),
            Act::Tool(t) => {
                let same = self.tool == Some(t);
                self.drop_tools();
                self.tool = Some(t).filter(|_| !same);
            }
            Act::Fill => {
                if let Some(t @ Tool::Paint(_)) = self.tool {
                    self.stamp(world, t, Vec2::ZERO);
                }
            }
            Act::WaterScope => self.selected_water = None,
            Act::WaterNeon => self.water_neon = !self.water_neon,
            Act::Set(Set::WaterColor) => {
                if let Some(i) = self.selected_water.filter(|&k| world.made.as_ref().is_some_and(|m| k < m.plan.water.len())) {
                    self.edit(world, |p| {
                        let cur = p.water[i].palette as usize;
                        let all = crate::game::custom::water::Palette::ALL;
                        let next = (cur + if back { all.len() - 1 } else { 1 }) % all.len();
                        p.water[i].palette = all[next];
                        p.put(Set::WaterColor, next);
                    });
                } else {
                    self.edit(world, |p| p.turn(Set::WaterColor, back));
                }
            }
            Act::Set(set) => self.edit(world, |p| p.turn(set, back)),
            Act::Hour(h) => self.edit(world, |p| p.set_dial(Dial::Hour, h)),
            Act::Preset(k) => self.edit(world, |p| p.weather_preset(k)),
            Act::Restore(of_rules) => self.edit(world, |p| p.restore(of_rules)),
            Act::UseMix => self.edit(world, |p| p.put(Set::Waves, Waves::Mix as usize)),
            Act::Boss(k) => self.edit(world, |p| p.mix[k].boss = !p.mix[k].boss),
            Act::Gun => {
                self.change_gear(world, has_gun, |g| g.turn_gun(back));
                self.commit(world);
            }
            Act::Owner => {
                let owner = self.picks.iter().find_map(|pick| {
                    let Pick::Mark(index) = *pick else { return None };
                    let mark = world.made.as_ref()?.plan.marks.get(index)?;
                    mark.kind.can_assign_player().then_some(mark.owner.next(back))
                });
                if let Some(owner) = owner {
                    self.set_unit_owner(world, owner);
                }
            }
            Act::Name | Act::Search | Act::Brief => self.begin_typing(world, act),
            Act::Slot(k) => {
                if !self.risky() {
                    self.request = Some(Request::Open(k));
                }
            }
            Act::File(k) => {
                if !self.risky() {
                    let path = self.files[k].0.clone();
                    self.request = self.import(&path).map(Request::Open);
                }
            }
            Act::DraftSize | Act::DraftShape | Act::DraftGround | Act::DraftSeed => {
                if let Listing::New { recipe, .. } = &mut self.listing {
                    match act {
                        Act::DraftSize => recipe.size = recipe.size.next(back),
                        Act::DraftShape => recipe.shape = recipe.shape.next(back),
                        Act::DraftGround => recipe.ground = recipe.ground.next(back),
                        _ => recipe.seed = if back { recipe.seed.max(2) - 1 } else { recipe.seed % 999 + 1 },
                    }
                }
            }
            Act::Create => {
                if let (Listing::New { slot, recipe }, false) = (self.listing, self.risky()) {
                    self.request = Some(Request::Create(slot, recipe));
                }
            }
            _ => {}
        }
    }

    fn show(&mut self, listing: Listing) {
        if listing != Listing::None {
            self.drop_tools();
        }
        (self.listing, self.scroll) = (listing, 0.0);
    }

    fn take(&mut self, what: Option<What>) {
        let Some(what) = what else { return };
        let brush = Brush { what, turn: None, scale: 1.0 };
        // Once more on the same one lets it go
        let same = self.brush.as_ref().is_some_and(|b| b.name() == brush.name());
        self.drop_tools();
        self.brush = Some(brush).filter(|_| !same);
    }

    /// Changes the plan in one step.
    fn edit(&mut self, world: &mut World, f: impl FnOnce(&mut crate::game::custom::Plan)) {
        self.plan(world, f);
        self.commit(world);
    }

    fn change_gear(&mut self, world: &mut World, has: fn(&crate::game::custom::Kind) -> bool, mut f: impl FnMut(&mut Gear)) {
        self.change_marks(world, |_, m| {
            if has(m.kind) {
                f(&mut m.gear);
            }
        });
    }

    pub(crate) fn set_unit_owner(&mut self, world: &mut World, owner: crate::game::custom::UnitOwner) -> bool {
        let mut assigned = false;
        self.change_marks(world, |_, mark| {
            if mark.kind.can_assign_player() {
                mark.owner = owner;
                assigned = true;
            }
        });
        self.commit(world);
        assigned
    }

    /// Moves a slider to `at`, from 0 to 1 on both axes.
    fn slide(&mut self, world: &mut World, act: Act, at: Vec2) {
        let k = at.x;
        let from = |r: std::ops::RangeInclusive<f32>, k: f32| r.start() + (r.end() - r.start()) * k;
        let few = (k * Gear::MOST as f32).round() as u8;
        match act {
            Act::Scroll => {
                let seen = (1.0 - super::ui::BAR - super::ui::TABS_H) / super::ui::ROW;
                self.scroll = (at.y * self.length - seen * 0.5).max(0.0);
            }
            Act::Radius => self.radius = (from(RADII, k * k) * 2.0).round() / 2.0,
            Act::Power => self.power = from(POWERS, k).round(),
            Act::Dial(d) => {
                let g = d.gauge();
                let v = d.snap(g.min + (g.max - g.min) * k);
                if let Some(i) = self.selected_water.filter(|&idx| {
                    matches!(
                        d,
                        Dial::WaterClarity
                            | Dial::WaterReflection
                            | Dial::WaterRefraction
                            | Dial::WaterRed
                            | Dial::WaterGreen
                            | Dial::WaterBlue
                    ) && world.made.as_ref().is_some_and(|m| idx < m.plan.water.len())
                }) {
                    self.plan(world, |p| match d {
                        Dial::WaterClarity => p.water[i].clarity = v,
                        Dial::WaterReflection => p.water[i].reflection = v,
                        Dial::WaterRefraction => p.water[i].refraction = v,
                        Dial::WaterRed => p.water[i].rgb[0] = v,
                        Dial::WaterGreen => p.water[i].rgb[1] = v,
                        Dial::WaterBlue => p.water[i].rgb[2] = v,
                        _ => {}
                    });
                } else if world.made.as_ref().is_some_and(|m| m.plan.dial(d) != v) {
                    self.plan(world, |p| p.set_dial(d, v));
                }
            }
            Act::LocalWaterWaves => {
                if let Some(i) = self.selected_water.filter(|&idx| world.made.as_ref().is_some_and(|m| idx < m.plan.water.len())) {
                    let v = ((k * 2.0) * 20.0).round() / 20.0;
                    self.plan(world, |p| p.water[i].waves = v.clamp(0.0, 2.0));
                }
            }
            Act::Weight(n) => self.plan(world, |p| p.mix[n].weight = (k * rules::MOST_WEIGHT as f32).round() as u8),
            Act::From(n) => self.plan(world, |p| p.mix[n].from = 1 + (k * (rules::LAST_FROM - 1) as f32).round() as u8),
            Act::Health => {
                let (lo, hi) = (*Gear::HEALTH.start() as f32, *Gear::HEALTH.end() as f32);
                // Finer where most of them are
                let health = ((lo + (hi - lo) * k * k) / 5.0).round() as u16 * 5;
                self.change_gear(world, has_health, |g| g.health = health);
            }
            Act::Mags => self.change_gear(world, has_gear, |g| g.mags = few),
            Act::Grenades => self.change_gear(world, has_gear, |g| g.grenades = few),
            Act::Medkits => self.change_gear(world, has_gear, |g| g.medkits = few),
            _ => {}
        }
    }

    /// Right click on a slider: the value it had at first.
    fn reset(&mut self, world: &mut World, act: Act) {
        let new = rules::new_mix();
        match act {
            Act::Radius => self.radius = 9.0,
            Act::Power => self.power = 4.0,
            Act::Dial(d) => {
                if let Some(i) = self.selected_water.filter(|&idx| {
                    matches!(
                        d,
                        Dial::WaterClarity
                            | Dial::WaterReflection
                            | Dial::WaterRefraction
                            | Dial::WaterRed
                            | Dial::WaterGreen
                            | Dial::WaterBlue
                    ) && world.made.as_ref().is_some_and(|m| idx < m.plan.water.len())
                }) {
                    self.plan(world, |p| match d {
                        Dial::WaterClarity => p.water[i].clarity = d.gauge().start,
                        Dial::WaterReflection => p.water[i].reflection = d.gauge().start,
                        Dial::WaterRefraction => p.water[i].refraction = d.gauge().start,
                        Dial::WaterRed => p.water[i].rgb[0] = d.gauge().start,
                        Dial::WaterGreen => p.water[i].rgb[1] = d.gauge().start,
                        Dial::WaterBlue => p.water[i].rgb[2] = d.gauge().start,
                        _ => {}
                    });
                } else {
                    self.plan(world, |p| p.set_dial(d, d.gauge().start));
                }
            }
            Act::LocalWaterWaves => {
                if let Some(i) = self.selected_water.filter(|&idx| world.made.as_ref().is_some_and(|m| idx < m.plan.water.len())) {
                    self.plan(world, |p| p.water[i].waves = 1.0);
                }
            }
            Act::Weight(n) => self.plan(world, |p| p.mix[n].weight = new[n].weight),
            Act::From(n) => self.plan(world, |p| p.mix[n].from = new[n].from),
            Act::Health => self.change_gear(world, has_health, |g| g.health = 100),
            Act::Mags | Act::Grenades | Act::Medkits => self.slide(world, act, Vec2::ZERO),
            _ => {}
        }
        self.commit(world);
    }

    // ---- Texts

    fn begin_typing(&mut self, world: &World, act: Act) {
        let plan = world.made.as_ref().map(|m| &m.plan);
        let (field, text) = match act {
            Act::Search => (Field::Search, self.search.clone()),
            Act::Name => (Field::Name, plan.map_or(String::new(), |p| p.name.clone())),
            _ => (Field::Brief, plan.map_or(String::new(), |p| p.brief.clone())),
        };
        if self.typing != Some(field) {
            (self.typing, self.old_text, self.erasing) = (Some(field), text, 0.0);
        }
    }

    pub(super) fn end_typing(&mut self, world: &mut World, keep: bool) {
        let Some(field) = self.typing.take() else { return };
        let old = std::mem::take(&mut self.old_text);
        match field {
            Field::Search if !keep => self.search.clear(),
            Field::Search => {}
            Field::Name | Field::Brief => {
                let done = |s: &str, most| if keep { plain(s, most) } else { old.clone() };
                self.plan(world, |p| if field == Field::Name { p.name = done(&p.name, NAME) } else { p.brief = done(&p.brief, BRIEF) });
                self.commit(world);
            }
        }
    }

    fn write(&mut self, world: &mut World, input: &InputState, dt: f32) {
        let Some(field) = self.typing else { return };
        if input.is_key_just_pressed(KeyCode::Enter) || input.is_key_just_pressed(KeyCode::NumpadEnter) || input.is_key_just_pressed(KeyCode::Tab) {
            return self.end_typing(world, true);
        }
        let shift = Keys(input).shift();
        let typed = LETTERS.iter().filter(|(k, _)| input.is_key_just_pressed(*k)).map(|(_, c)| match c {
            '1' if shift => '!',
            '.' if shift => ':',
            '7' if shift => '/',
            c => *c,
        });
        let mut erase = input.is_key_just_pressed(KeyCode::Backspace) as u32;
        if input.is_key_down(KeyCode::Backspace) {
            // Held down, it goes on by itself
            self.erasing += dt;
            while self.erasing > 0.45 {
                self.erasing -= 0.04;
                erase += 1;
            }
        } else {
            self.erasing = 0.0;
        }
        let most = match field {
            Field::Search => 16,
            Field::Name => NAME,
            Field::Brief => BRIEF,
        };
        let change = |text: &mut String| {
            text.truncate(text.len().saturating_sub(erase as usize));
            text.extend(typed);
            text.truncate(most);
        };
        match field {
            Field::Search => {
                change(&mut self.search);
                self.scroll = 0.0;
            }
            Field::Name => self.plan(world, |p| change(&mut p.name)),
            Field::Brief => self.plan(world, |p| change(&mut p.brief)),
        }
    }

    // ---- The map

    fn use_tool(&mut self, world: &mut World, input: &InputState, ground: Option<Vec2>, over: bool, dt: f32) {
        let Some(tool) = self.tool else { return };
        let keys = Keys(input);
        let grow = if self.typing.is_some() { 0.0 } else { keys.grow() };
        if keys.shift() {
            self.power = (self.power + grow * 5.0 * dt).clamp(*POWERS.start(), *POWERS.end());
        } else {
            self.radius = (self.radius * (grow * 1.3 * dt).exp()).clamp(*RADII.start(), *RADII.end());
        }
        let click = input.left_just_pressed && !over;
        match (tool, ground) {
            (tool, Some(at)) if tool.local_water() && click => {
                self.edit_water(world, tool, at, None);
            }
            (tool, _) if tool.local_water() => {}
            (Tool::Sea, Some(at)) if click => self.stamp(world, tool, at),
            (Tool::Sea, _) => {}
            (Tool::Road(_), Some(at)) if input.left_down && !over && (self.stroke.is_some() || click) => {
                // Not a hole between two positions of the mouse
                let last = if click { self.road_from.filter(|_| keys.shift()).unwrap_or(at) } else { self.road_from.unwrap_or(at) };
                self.pave(world, tool, last, at);
                self.road_from = Some(at);
            }
            (_, Some(at)) if input.left_down && !over && (self.stroke.is_some() || click) => self.sculpt(world, tool, at, dt),
            _ => self.end_stroke(world),
        }
    }

    /// Stretch of road from `a` to `b`.
    pub fn pave(&mut self, world: &mut World, tool: Tool, a: Vec2, b: Vec2) {
        let n = (a.distance(b) / (self.radius * 0.35)).ceil().clamp(1.0, 600.0) as usize;
        for k in 1..=n {
            self.sculpt(world, tool, a.lerp(b, k as f32 / n as f32), 1.0 / 60.0);
        }
    }

    fn use_brush(&mut self, world: &mut World, input: &InputState, ground: Option<Vec2>, click: bool, dt: f32) {
        let snapped = ground.map(|at| self.snapped(at));
        let Some(b) = &mut self.brush else { return };
        let (keys, typing) = (Keys(input), self.typing.is_some());
        if !typing && keys.turn() != 0.0 {
            b.turn = Some(b.turn.unwrap_or(0.0) + keys.turn() * TURN_SPEED * dt);
        }
        if !typing {
            b.scale = (b.scale * (keys.grow() * 0.8 * dt).exp()).clamp(0.4, 3.0);
        }
        let Some(at) = snapped.filter(|_| click) else { return };
        match b.what {
            What::Kit(kit) => {
                let (turn, scale) = (b.turn.unwrap_or(0.0), b.scale);
                self.add(world, kit, at, turn, scale);
            }
            What::Mark(kind) => {
                let yaw = b.facing(kind, at);
                self.place(world, kind, at, yaw);
            }
        }
        // What was placed is not selected: the next click places another one
        self.picks.clear();
    }

    /// What is under the mouse: units first, since they are smaller than what surrounds them.
    fn pick(&self, world: &World, cam: &TacticalCamera, mouse: Vec2, screen: Vec2, ground: Option<Vec2>) -> Option<Pick> {
        if let Some((made, at)) = world.made.as_ref().zip(ground) {
            let gap = |m: &Mark| m.pos.distance(at) - m.kind.reach();
            let near = made.plan.marks.iter().enumerate().filter(|(_, m)| m.plot().is_none()).map(|(k, m)| (k, gap(m))).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = near.filter(|n| n.1 < 0.0) {
                return Some(Pick::Mark(k));
            }
        }
        // Then a model or a building, the one that is in front.
        let ray = cam.screen_to_ray(mouse.x, mouse.y, screen.x, screen.y);
        let wall = world.town.as_ref().and_then(|t| t.struck(&ray, REACH));
        if let Some(i) = world.pick_prop(&ray, wall.map_or(REACH, |w| w.0), &self.bounds) {
            return Some(Pick::Prop(i));
        }
        let marks = &world.made.as_ref()?.plan.marks;
        marks.iter().enumerate().filter(|(_, m)| m.plot().is_some()).nth(wall?.1).map(|(k, _)| Pick::Mark(k))
    }

    fn use_hands(&mut self, world: &mut World, input: &InputState, cam: &TacticalCamera, screen: Vec2, ground: Option<Vec2>, click: bool, dt: f32) {
        let (keys, mouse) = (Keys(input), input.mouse_pos);
        if click {
            self.commit(world);
            let hit = self.pick(world, cam, mouse, screen, ground);
            let had = hit.is_some_and(|h| self.picks.contains(&h));
            match hit {
                Some(h) if keys.shift() && had => self.picks.retain(|p| *p != h),
                Some(h) => {
                    if !keys.shift() && !had {
                        self.picks.clear();
                    }
                    if !had {
                        self.picks.push(h);
                    }
                    if let Some(at) = ground {
                        let origins = self.picks.iter().map(|&p| self.place_of(world, p)).collect();
                        let lead = self.picks.iter().position(|p| *p == h).unwrap_or(0);
                        self.grab = Some(Grab { from: mouse, at, origins, lead, moving: false });
                    }
                }
                None => {
                    if !keys.shift() {
                        self.picks.clear();
                    }
                    self.boxed = Some(mouse);
                }
            }
        }
        if !input.left_down {
            if let Some(from) = self.boxed.take().filter(|p| p.distance(mouse) > SLOP_PX) {
                self.pick_box(world, cam, from.min(mouse) / screen, from.max(mouse) / screen);
            }
            if let Some(g) = self.grab.take().filter(|g| !g.moving && !keys.shift()) {
                // A click on one of several leaves only that one
                if let Some(&p) = self.picks.get(g.lead) {
                    self.picks = vec![p];
                }
            }
        }
        let mut busy = input.right_down;
        if let (Some(g), Some(at)) = (&mut self.grab, ground) {
            g.moving |= mouse.distance(g.from) > SLOP_PX;
            if g.moving && !covers(mouse / screen) {
                let g = self.grab.take().expect("just seen");
                let lead = g.origins[g.lead];
                let by = self.snapped(lead + at - g.at) - lead;
                self.change(world, |n, p| p.slide(g.origins[n] + by));
                self.change_marks(world, |n, m| m.pos = g.origins[n] + by);
                self.grab = Some(g);
            }
            busy = true;
        }
        if self.typing.is_none() && !keys.ctrl() {
            let (turn, grow) = (keys.turn(), keys.grow());
            if turn != 0.0 {
                busy = true;
                self.turn(world, turn * TURN_SPEED * dt);
            }
            if grow != 0.0 {
                busy = true;
                let k = (grow * 0.8 * dt).exp();
                self.change(world, |_, p| {
                    p.resize(k);
                });
            }
        }
        if !busy && self.typing.is_none() {
            self.commit(world);
        }
    }

    /// Selects everything whose middle is inside a box of the screen.
    fn pick_box(&mut self, world: &World, cam: &TacticalCamera, lo: Vec2, hi: Vec2) {
        let hi = hi.min(Vec2::new(PANEL, 1.0 - FOOT));
        let inside = |p: glam::Vec3| cam.world_to_screen01(p).is_some_and(|s| s.cmpge(lo).all() && s.cmple(hi).all());
        for pick in self.everything(world) {
            let at = match pick {
                Pick::Prop(i) => world.props[i].center,
                Pick::Mark(_) => {
                    let p = self.place_of(world, pick);
                    glam::Vec3::new(p.x, crate::game::models::terrain_height(p.x, p.y).max(0.0), p.y)
                }
            };
            if inside(at) && !self.picks.contains(&pick) {
                self.picks.push(pick);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::palette;
    use crate::game::custom::{dials, Ground, Made, Shape, Size, KINDS, SETTINGS};
    use crate::game::models::{set_ground_profile, GroundProfile};

    fn made() -> World {
        set_ground_profile(GroundProfile::Custom);
        World::made(Made::new(0, Recipe { size: Size::Small, shape: Shape::Flat, ground: Ground::Grass, seed: 1 }))
    }

    #[test]
    fn everything_has_a_button_and_no_text_is_too_long() {
        let mut world = made();
        let mut editor = Editor { active: true, unrolled: true, ..Editor::default() };
        editor.place(&mut world, kind_named("rifleman").unwrap(), Vec2::ZERO, 0.0);
        let mut acts = Vec::new();
        for tab in 0..TABS.len() {
            editor.tab = tab;
            editor.layout(&world);
            for w in &editor.widgets {
                acts.push(w.act);
                let room = w.size.x * if matches!(w.look, super::super::ui::Look::Choice) { 0.44 } else { 1.0 };
                let long = wiel_engine::font::measure_width(w.label.as_str(), 0.0049) + wiel_engine::font::measure_width(w.value.as_str(), 0.0049) * !matches!(w.look, super::super::ui::Look::Choice) as i32 as f32;
                assert!(long <= room, "{} {} does not fit in tab {tab}", w.label.as_str(), w.value.as_str());
            }
        }
        for k in &KINDS {
            assert!(acts.contains(&Act::Mark(k.name)), "{}", k.name);
        }
        for k in palette::all() {
            assert!(acts.contains(&Act::Kit(k.name)), "{}", k.name);
        }
        for d in Dial::ALL {
            assert!(acts.contains(&Act::Dial(*d)), "{d:?}");
        }
        for g in Ground::ALL {
            assert!(acts.contains(&Act::Tool(Tool::Paint(g))), "{}", g.label());
        }
        let sets = acts.iter().filter(|a| matches!(a, Act::Set(_))).count();
        assert!(sets == SETTINGS.len() && (0..dials::PRESETS.len()).all(|k| acts.contains(&Act::Preset(k))));
        assert!((0..rules::FOES.len()).all(|k| acts.contains(&Act::Weight(k)) && acts.contains(&Act::Boss(k)) && acts.contains(&Act::From(k))));
        assert!([Act::Owner, Act::Health, Act::Gun, Act::Mags, Act::Grenades, Act::Medkits, Act::Brief, Act::Name].iter().all(|a| acts.contains(a)));
    }

    #[test]
    fn civilian_player_choice_can_be_undone() {
        use crate::game::custom::UnitOwner;

        let mut world = made();
        let mut editor = Editor { active: true, ..Editor::default() };
        editor.place(&mut world, kind_named("civilian_female").unwrap(), Vec2::ZERO, 0.0);
        let owner = |world: &World| world.made.as_ref().unwrap().plan.marks[0].owner;
        assert_eq!(owner(&world), UnitOwner::Default);
        editor.act(&mut world, Act::Owner, false);
        assert_eq!(owner(&world), UnitOwner::Player);
        editor.act(&mut world, Act::Owner, false);
        assert_eq!(owner(&world), UnitOwner::Enemy);
        editor.undo(&mut world);
        assert_eq!(owner(&world), UnitOwner::Player);
    }

    /// One undo for each action, whatever it was about.
    #[test]
    fn a_group_moves_turns_and_comes_back_in_one_step() {
        let mut world = made();
        let mut e = Editor { active: true, ..Editor::default() };
        e.add(&mut world, kit("crate").unwrap(), Vec2::new(4.0, 0.0), 0.0, 1.0);
        e.place(&mut world, kind_named("rifleman").unwrap(), Vec2::new(-4.0, 0.0), 0.0);
        e.picks = e.everything(&world);
        assert_eq!(e.picks.len(), 2);
        e.turn(&mut world, std::f32::consts::FRAC_PI_2);
        e.commit(&mut world);
        let at = |w: &World| (w.props[0].xz(), w.made.as_ref().unwrap().plan.marks[0].pos);
        let (a, b) = at(&world);
        assert!(a.distance(Vec2::new(0.0, -4.0)) < 1e-3 && b.distance(Vec2::new(0.0, 4.0)) < 1e-3, "{a} {b}");
        e.undo(&mut world);
        assert!(at(&world).0.distance(Vec2::new(4.0, 0.0)) < 1e-4 && at(&world).1 == Vec2::new(-4.0, 0.0));
        e.redo(&mut world);
        e.picks = e.everything(&world);
        e.copy(&world);
        e.paste(&mut world, Some(Vec2::new(20.0, 20.0)));
        assert_eq!((world.props.len(), world.made.as_ref().unwrap().plan.marks.len(), e.picks.len()), (2, 2, 2));
        e.delete(&mut world);
        assert!(world.props[1].is_removed() && world.made.as_ref().unwrap().plan.marks.len() == 1);
        for _ in 0..5 {
            e.undo(&mut world);
        }
        assert!(world.props.is_empty() && world.made.as_ref().unwrap().plan.marks.is_empty() && e.done.is_empty());
        for _ in 0..5 {
            e.redo(&mut world);
        }
        assert!(world.props.len() == 2 && e.undone.is_empty());
    }

    #[test]
    fn names_are_written_with_the_keyboard() {
        let mut world = made();
        let mut e = Editor { active: true, ..Editor::default() };
        e.act(&mut world, Act::Name, false);
        for key in [KeyCode::KeyH, KeyCode::KeyI, KeyCode::Space, KeyCode::Digit4, KeyCode::KeyX, KeyCode::Backspace, KeyCode::Enter] {
            let mut input = InputState::new();
            input.handle_key(key, true);
            e.write(&mut world, &input, 0.016);
        }
        assert!(world.made.as_ref().unwrap().plan.name == "HI 4" && !e.is_typing());
        e.undo(&mut world);
        assert!(world.made.as_ref().unwrap().plan.name.is_empty());
        e.act(&mut world, Act::Brief, false);
        let mut input = InputState::new();
        input.handle_key(KeyCode::KeyA, true);
        e.write(&mut world, &input, 0.016);
        assert!(e.step_back(&mut world) && world.made.as_ref().unwrap().plan.brief.is_empty());
    }

    #[test]
    fn roads_are_painted_and_removed() {
        let mut world = made();
        let mut e = Editor { active: true, radius: 4.0, ..Editor::default() };
        let road = Tool::Road(Ground::Asphalt);
        e.pave(&mut world, road, Vec2::new(-20.0, 0.0), Vec2::new(20.0, 10.0));
        e.commit(&mut world);
        let paved = |w: &World| w.made.as_ref().unwrap().land.paint.iter().filter(|g| **g == Ground::Asphalt).count();
        assert!(paved(&world) > 20);
        e.stamp(&mut world, Tool::NoRoads(Ground::Asphalt, Ground::Grass), Vec2::ZERO);
        assert_eq!(paved(&world), 0);
        e.undo(&mut world);
        assert!(paved(&world) > 20);
    }
}
