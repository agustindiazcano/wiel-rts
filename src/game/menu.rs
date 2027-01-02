//! Main menu, pause menu and their pages. The rows are on the left and what the chosen one is about,
//! on the right.
use std::fmt::Write as _;

use winit::keyboard::KeyCode;

use wiel_engine::font::StackText;
use wiel_engine::hud::Icon;
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::TimeOfDay;
use crate::game::custom::Recipe;
use crate::game::front::Backdrop;
use crate::game::graphics::{Graphics, Level, Page};
use crate::game::ids::MapId;
use crate::game::mapcard;
use crate::game::senses::Tuning;
use crate::game::ui::{self, Tone};
use crate::game::CpuAssist;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Item {
    Resume,
    Restart,
    Maps,
    Amoeba,
    Made,
    Labs,
    Studio,
    Editor,
    Settings,
    Leave,
    Exit,
}

const PAUSE: [Item; 10] = [Item::Resume, Item::Restart, Item::Maps, Item::Made, Item::Labs, Item::Studio, Item::Editor, Item::Settings, Item::Leave, Item::Exit];
/// The main menu, before a battle.
const FRONT: [Item; 8] = [Item::Maps, Item::Amoeba, Item::Made, Item::Editor, Item::Labs, Item::Studio, Item::Settings, Item::Exit];
/// Row of the maps in the pause menu.
#[cfg(test)]
pub(super) const MAP_INDEX: usize = 2;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Setting {
    Graphics,
    Textures,
    #[cfg(feature = "cpu-assist")]
    Assist,
    Time,
    Sound,
    Music,
    Enemies,
    Back,
}

const SETTINGS: &[Setting] = &[
    Setting::Graphics,
    Setting::Textures,
    #[cfg(feature = "cpu-assist")]
    Setting::Assist,
    Setting::Time,
    Setting::Sound,
    Setting::Music,
    Setting::Enemies,
    Setting::Back,
];

const MAX_VOLUME: u8 = 10;

/// Column of the rows.
const NAV_X: f32 = 0.055;
const NAV_W: f32 = 0.300;
const PAGE_W: f32 = 0.385;
/// Rows of a page.
const ROW_Y: f32 = 0.205;
const ROW_H: f32 = 0.0445;
const ROW_STEP: f32 = 0.0505;
/// End of a row where its value is changed.
const VALUE_W: f32 = 0.165;

/// Maps on screen at once; the button to go back takes the last row.
const MAP_ROWS: usize = 12;
const MAP_COUNT: usize = MapId::COUNT;
const FILTERS: [&str; 5] = ["ALL", "MISSIONS", "SURVIVAL", "SANDBOX", "LABS"];

fn filter_rect(i: usize) -> [f32; 4] {
    let step = (PAGE_W + 0.004) / FILTERS.len() as f32;
    [NAV_X + i as f32 * step, 0.145, step - 0.004, 0.040]
}

fn group(map: MapId) -> usize {
    match mapcard::card(map).kind {
        "SURVIVAL" => 2,
        "FREE ROAM" | "TACTICAL" | "CONSTRUCTION" | "EXPEDITION" | "TRAINING" | "EXPERIMENTAL" => 3,
        "LAB" => 4,
        _ => 1,
    }
}
const BAR_X: f32 = NAV_X + PAGE_W + 0.006;
const BAR_W: f32 = 0.006;
const BAR_H: f32 = (MAP_ROWS - 1) as f32 * ROW_STEP + ROW_H;
/// What the right side tells.
const CARD: [f32; 4] = [0.520, 0.205, 0.425, 0.600];
/// Rows of the main menu: plain words over the picture, low on the left.
const FRONT_Y: f32 = 0.435;
const FRONT_STEP: f32 = 0.0455;
const FRONT_H: f32 = 0.0405;
const FRONT_TEXT: f32 = 0.0235;

/// List of maps, open over the menu.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MapList {
    /// Index in the filtered list. Back follows the last entry.
    pub selected: usize,
    filter: usize,
    entries: [MapId; MAP_COUNT],
    len: usize,
    /// First map on screen.
    top: usize,
    /// What the wheel turned and is not a whole row yet.
    turned: f32,
    /// The mouse holds the scroll bar.
    held: bool,
}

impl MapList {
    fn new(map: MapId) -> Self {
        let mut list = Self {
            selected: MapId::ALL.iter().position(|&m| m == map).unwrap_or(0),
            filter: 0, entries: MapId::ALL, len: MAP_COUNT, top: 0, turned: 0.0, held: false,
        };
        list.show();
        list
    }

    fn current(&self) -> Option<MapId> {
        self.entries[..self.len].get(self.selected).copied()
    }

    fn set_filter(&mut self, filter: usize) {
        let current = self.current();
        self.filter = filter;
        self.len = 0;
        for map in MapId::ALL {
            if filter == 0 || group(map) == filter {
                self.entries[self.len] = map;
                self.len += 1;
            }
        }
        self.selected = self.entries[..self.len].iter().position(|&m| Some(m) == current).unwrap_or(0);
        self.top = 0;
        self.held = false;
        self.turned = 0.0;
        self.show();
    }

    /// Scrolls until the selected map is on screen.
    fn show(&mut self) {
        if self.selected < self.len {
            self.top = self.top.clamp((self.selected + 1).saturating_sub(MAP_ROWS), self.selected.min(self.len.saturating_sub(MAP_ROWS)));
        }
    }

    /// Row of the screen -> place in the list.
    fn at_row(&self, row: usize) -> usize {
        if row < MAP_ROWS { self.top + row } else { self.len }
    }
}

/// Maps made in the editor, open over the menu.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Workshop {
    pub selected: usize,
    /// Maps in the list, and which of its pages is on screen.
    count: usize,
    page: usize,
    /// Map that was chosen in the list.
    slot: Option<usize>,
    /// The new map, while it is being chosen.
    draft: Option<Recipe>,
}

/// How the hostiles behave: the page ENEMIES.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Threat {
    pub senses: Tuning,
    /// One creature hunts the player by its senses.
    pub stalker: bool,
    /// Bites infect, and the dead get up.
    pub infection: bool,
}

impl Default for Threat {
    fn default() -> Self {
        Self { senses: Tuning::default(), stalker: false, infection: true }
    }
}

/// What a row shows besides its name.
#[derive(Copy, Clone, Debug, PartialEq)]
enum Look {
    /// It opens or does something.
    Plain,
    /// Left and right change its value.
    Choice,
    /// The same, with how full it is.
    Gauge(f32),
}

/// A row as it is drawn.
struct Line {
    label: StackText<64>,
    value: StackText<48>,
    look: Look,
    icon: Option<Icon>,
    tone: Tone,
}

impl Line {
    fn new(label: std::fmt::Arguments) -> Self {
        let mut line = Self { label: StackText::new(), value: StackText::new(), look: Look::Plain, icon: None, tone: Tone::Plain };
        let _ = line.label.write_fmt(label);
        line
    }

    fn value(mut self, look: Look, value: std::fmt::Arguments) -> Self {
        let _ = self.value.write_fmt(value);
        self.look = look;
        self
    }

    fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

const fn on_off(on: bool) -> &'static str {
    if on { "ON" } else { "OFF" }
}

impl Threat {
    /// Dials of the senses, switches, the defaults and BACK.
    const DIALS: usize = 5;
    const STALKER: usize = Self::DIALS;
    const INFECTION: usize = Self::STALKER + 1;
    const RESET: usize = Self::INFECTION + 1;
    const ROWS: usize = Self::RESET + 2;

    /// Changes row `k`. `false` if there is nothing to change there.
    fn turn(&mut self, k: usize, up: bool) -> bool {
        match k {
            _ if k < Self::DIALS => self.senses.step(k, up),
            Self::STALKER => self.stalker = !self.stalker,
            Self::INFECTION => self.infection = !self.infection,
            _ => return false,
        }
        true
    }

    /// Enter: the dials go around.
    fn press(&mut self, k: usize) {
        if k < Self::DIALS && self.senses.dials()[k] >= Tuning::MOST {
            self.senses.set(k, 0);
        } else if k == Self::RESET {
            *self = Self::default();
        } else {
            self.turn(k, true);
        }
    }

    fn line(&self, k: usize) -> Line {
        const NAMES: [&str; Threat::DIALS] = ["SIGHT RANGE", "ANGLE OF VIEW", "HEARING", "MEMORY", "REACTION SPEED"];
        match k {
            _ if k < Self::DIALS => {
                let dial = self.senses.dials()[k];
                Line::new(format_args!("{}", NAMES[k])).value(Look::Gauge(dial as f32 / Tuning::MOST as f32), format_args!("{dial}%"))
            }
            Self::STALKER => Line::new(format_args!("STALKER")).value(Look::Choice, format_args!("{}", on_off(self.stalker))),
            Self::INFECTION => Line::new(format_args!("INFECTION BY BITES")).value(Look::Choice, format_args!("{}", on_off(self.infection))),
            Self::RESET => Line::new(format_args!("DEFAULTS")).icon(Icon::Restart),
            _ => Line::new(format_args!("BACK")).icon(Icon::Home),
        }
    }

    fn about(k: usize) -> &'static str {
        match k {
            0 => "How far the hostiles see. It matters in stealth (U) and to the stalker.",
            1 => "How wide they look. Outside of it they only notice you from the corner of the eye.",
            2 => "How far steps, shots and voices reach them.",
            3 => "How long they keep looking for somebody that they lost.",
            4 => "How fast they are sure of what they saw.",
            Self::STALKER => "One creature hunts you by its senses, and a director decides when it comes closer.",
            Self::INFECTION => "Bites infect. The fever rises until it is treated, and the dead get up.",
            Self::RESET => "Everything on this page as it was at first.",
            _ => "Back to the settings.",
        }
    }
}

/// Maps on each page of the list. NEW MAP, MORE MAPS and BACK go after them.
const MADE_ROWS: usize = 9;

/// Rows of a new map before CREATE.
const CHOICES: usize = 4;

impl Workshop {
    /// The list, on the page of its map `at`.
    fn list(count: usize, at: usize) -> Self {
        Self { selected: at % MADE_ROWS, count, page: at / MADE_ROWS, ..Default::default() }
    }

    fn pages(&self) -> usize {
        self.count.div_ceil(MADE_ROWS).max(1)
    }

    /// Maps on this page.
    fn here(&self) -> usize {
        (self.count - (self.page * MADE_ROWS).min(self.count)).min(MADE_ROWS)
    }

    /// Buttons, with BACK at the end.
    fn rows(&self) -> usize {
        match (self.slot, self.draft) {
            (None, _) => self.here() + 2 + (self.pages() > 1) as usize,
            (Some(_), None) => 4,
            (Some(_), Some(_)) => CHOICES + 2,
        }
    }

    /// Changes the choice under the cursor. `false` if it is not a choice.
    fn turn(&mut self, back: bool) -> bool {
        if self.slot.is_none() && self.pages() > 1 && self.selected == self.here() + 1 {
            let pages = self.pages();
            self.page = (self.page + if back { pages - 1 } else { 1 }) % pages;
            self.selected = self.here() + 1;
            return true;
        }
        let Some(r) = self.draft.as_mut().filter(|_| self.selected < CHOICES) else { return false };
        match self.selected {
            0 => r.size = r.size.next(back),
            1 => r.shape = r.shape.next(back),
            2 => r.ground = r.ground.next(back),
            _ => r.seed = (r.seed + if back { 98 } else { 0 }) % 99 + 1,
        }
        true
    }

    fn line(&self, row: usize, menu: &PauseMenu) -> Line {
        let choice = |name: &str, value: std::fmt::Arguments| Line::new(format_args!("{name}")).value(Look::Choice, value);
        match (self.slot, self.draft) {
            _ if row + 1 == self.rows() => Line::new(format_args!("BACK")).icon(Icon::Home),
            (None, _) => {
                if row == self.here() {
                    return Line::new(format_args!("NEW MAP")).icon(Icon::Pencil);
                }
                if row > self.here() {
                    return Line::new(format_args!("MORE MAPS")).value(Look::Choice, format_args!("{} / {}", self.page + 1, self.pages()));
                }
                let Some((slot, r, name)) = menu.made.get(self.page * MADE_ROWS + row) else { return Line::new(format_args!("")) };
                let line = if name.is_empty() {
                    Line::new(format_args!("{}  {} {}, {}", slot + 1, r.size.label(), r.shape.label(), r.ground.label()))
                } else {
                    Line::new(format_args!("{}  {name}", slot + 1))
                };
                if menu.made_here == Some(*slot) {
                    line.value(Look::Plain, format_args!("HERE")).tone(Tone::Active)
                } else {
                    line
                }
            }
            (Some(_), None) => match row {
                0 => Line::new(format_args!("PLAY")).icon(Icon::Play),
                1 => Line::new(format_args!("EDIT")).icon(Icon::Pencil),
                _ => Line::new(format_args!("START OVER WITH A NEW MAP")).icon(Icon::Warning).tone(Tone::Danger),
            },
            (Some(_), Some(r)) => match row {
                0 => choice("SIZE", format_args!("{} ({:.0} M)", r.size.label(), r.size.arena() * 2.0)),
                1 => choice("TERRAIN", format_args!("{}", r.shape.label())),
                2 => choice("GROUND", format_args!("{}", r.ground.label())),
                3 => choice("VARIANT", format_args!("{}", r.seed)),
                _ => Line::new(format_args!("CREATE AND EDIT")).icon(Icon::Check),
            },
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    None,
    Resume,
    Restart,
    ChangeMap(MapId),
    /// One of the maps made in the editor.
    PlayMade(usize),
    EditMade(usize),
    /// A new map in that place.
    CreateMade(usize, Recipe),
    CycleAssist { forward: bool },
    /// Opens or closes the map editor.
    ToggleEditor,
    /// Launches standalone `wiel_studio` in the background.
    LaunchStudio,
    /// To the main menu.
    Leave,
    Exit,
}

/// Dialog over the menu, with what happens if the answer is yes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    action: MenuAction,
    /// It would lose the changes of the editor.
    unsaved: bool,
    yes: bool,
}

/// Main menu, pause menu and settings, rendered inside the 1-draw-call HUD pass.
#[derive(Clone, Debug)]
pub struct PauseMenu {
    pub open: bool,
    /// It is the main menu: there is no battle to go back to.
    pub front: bool,
    pub selected: usize,
    /// Row of the page SETTINGS, while it is open.
    pub settings: Option<usize>,
    /// Settings of the image, and their page.
    pub graphics: Graphics,
    /// Optional HD material texture pack. Off by default (uses procedural textures).
    pub hd_textures: bool,
    pub time_of_day: TimeOfDay,
    pub map_id: MapId,
    /// 0..=MAX_VOLUME.
    pub volume: u8,
    pub music_on: bool,
    pub muted: bool,
    /// The map editor is open.
    pub editing: bool,
    /// A map of the editor is being tried.
    pub trying: bool,
    /// The list of maps, while it is open.
    pub maps: Option<MapList>,
    /// The maps made in the editor, while their list is open.
    pub workshop: Option<Workshop>,
    /// Row of the page ENEMIES, while it is open.
    pub enemies: Option<usize>,
    pub threat: Threat,
    /// The maps made here: place, how it was created, and name if it has one.
    pub made: Vec<(usize, Recipe, String)>,
    /// Place of the next one.
    pub free_slot: usize,
    /// The one that is loaded.
    pub made_here: Option<usize>,
    /// Shown over the keys until the menu opens again.
    pub warning: &'static str,
    /// Waiting for a yes or a no.
    pub ask: Option<Ask>,
    /// Seconds that it has been open, for what moves in it.
    pub time: f32,
    /// The picture behind the main menu.
    pub backdrop: Backdrop,
    /// How lit each row of the main menu is, following the cursor, from 0 to 1.
    glow: [f32; FRONT.len()],
    /// `time` when `glow` last moved.
    glow_at: f32,
}

impl Default for PauseMenu {
    fn default() -> Self {
        Self::new()
    }
}

/// Rows of the page on view.
struct Rows {
    count: usize,
    selected: usize,
}

impl PauseMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            front: false,
            selected: 0,
            settings: None,
            graphics: Graphics::default(),
            hd_textures: std::env::args().any(|a| a == "--hd-textures"),
            time_of_day: TimeOfDay::Day,
            map_id: MapId::EarthOutpost,
            volume: 7,
            music_on: true,
            muted: std::env::args().any(|a| a == "--mute"),
            editing: false,
            trying: false,
            maps: None,
            workshop: None,
            enemies: None,
            threat: Threat::default(),
            made: Vec::new(),
            free_slot: 0,
            made_here: None,
            warning: "",
            ask: None,
            time: 0.0,
            backdrop: Backdrop::first(),
            glow: [0.0; FRONT.len()],
            glow_at: 0.0,
        }
    }

    /// Output level of the sound. Squared, because loudness is not linear.
    pub fn gain(&self) -> f32 {
        let v = self.volume as f32 / MAX_VOLUME as f32;
        if self.muted { 0.0 } else { v * v }
    }

    fn change_volume(&mut self, up: bool) {
        self.muted = false;
        self.volume = if up { (self.volume + 1).min(MAX_VOLUME) } else { self.volume.saturating_sub(1) };
    }

    fn items(&self) -> &'static [Item] {
        if self.front { &FRONT } else { &PAUSE }
    }

    /// Leaves every page and dialog.
    pub fn close_pages(&mut self) {
        (self.maps, self.workshop, self.enemies, self.settings, self.ask) = (None, None, None, None, None);
        self.graphics.revert();
        self.graphics.page = None;
    }

    /// Escape: closes the dialog, or goes back one page, or opens and closes the menu. The main menu
    /// asks before leaving the game.
    pub fn toggle(&mut self) {
        self.warning = "";
        if self.open {
            if self.ask.take().is_some() || self.graphics.revert() {
                return;
            }
            if let Some(w) = self.workshop.take() {
                self.workshop = self.step_back(w);
                return;
            }
            // Graphics and enemies are over the settings
            if self.maps.take().is_some() || self.enemies.take().is_some() || self.graphics.page.take().is_some() || self.settings.take().is_some() {
                return;
            }
            if self.front {
                self.ask(MenuAction::Exit, false);
                return;
            }
        }
        self.close_pages();
        self.open = !self.open;
        self.selected = 0;
        self.time = 0.0;
    }

    /// What changes when the player moves around the menu, for the click.
    pub fn focus(&self) -> impl PartialEq {
        (
            (self.selected, self.volume, self.muted, self.music_on, self.settings, self.enemies),
            (self.maps.map(|m| (m.filter, m.selected)), self.workshop, self.threat, self.ask, self.graphics.changes, self.graphics.page.map(|p| (p.tab, p.selected))),
        )
    }

    /// Opens a dialog. `unsaved`: the action would lose the changes of the editor.
    pub fn ask(&mut self, action: MenuAction, unsaved: bool) {
        self.open = true;
        // With something to lose, the answer at hand is the one that keeps it
        self.ask = Some(Ask { action, unsaved, yes: !unsaved });
    }

    fn update_ask(&mut self, mut ask: Ask, input: &InputState, mouse: (f32, f32)) -> MenuAction {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|&k| input.is_key_just_pressed(k));
        if pressed(&[KeyCode::ArrowLeft, KeyCode::KeyA]) {
            ask.yes = false;
        }
        if pressed(&[KeyCode::ArrowRight, KeyCode::KeyD]) {
            ask.yes = true;
        }
        let mut confirmed = pressed(&[KeyCode::Enter, KeyCode::Space]);
        if let Some(k) = ui::answer_at(mouse).filter(|_| input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed) {
            ask.yes = k == 1;
            confirmed |= input.left_just_pressed;
        }
        self.ask = Some(ask).filter(|_| !confirmed);
        if !(confirmed && ask.yes) {
            return MenuAction::None;
        }
        if ask.action != MenuAction::Exit {
            self.open = false;
        }
        ask.action
    }

    /// Out of a page of the maps made here: to their list, or to the menu.
    fn step_back(&self, w: Workshop) -> Option<Workshop> {
        // A new one was not in the list: NEW MAP is after the last one.
        w.slot.map(|slot| match self.made.iter().position(|m| m.0 == slot) {
            Some(at) => Workshop::list(self.made.len(), at),
            None => {
                let mut list = Workshop::list(self.made.len(), self.made.len().saturating_sub(1));
                list.selected = list.here();
                list
            }
        })
    }

    fn choose_made(&mut self, mut w: Workshop) -> MenuAction {
        if w.selected + 1 == w.rows() {
            self.workshop = self.step_back(w);
            return MenuAction::None;
        }
        if w.turn(false) {
            self.workshop = Some(w);
            return MenuAction::None;
        }
        let new = |slot| Workshop { slot: Some(slot), draft: Some(Recipe { seed: slot as u32 % 99 + 1, ..Default::default() }), ..Default::default() };
        let action = match (w.slot, w.draft) {
            (None, _) => {
                let there = (w.selected < w.here()).then(|| self.made.get(w.page * MADE_ROWS + w.selected)).flatten();
                self.workshop = Some(there.map_or_else(|| new(self.free_slot), |m| Workshop { slot: Some(m.0), ..Default::default() }));
                return MenuAction::None;
            }
            (Some(slot), None) => match w.selected {
                0 => MenuAction::PlayMade(slot),
                1 => MenuAction::EditMade(slot),
                _ => {
                    self.workshop = Some(new(slot));
                    self.warning = "IT TAKES THE PLACE OF THIS MAP, WHICH IS KEPT IN A .BAK FOLDER";
                    return MenuAction::None;
                }
            },
            (Some(slot), Some(recipe)) => MenuAction::CreateMade(slot, recipe),
        };
        self.open = false;
        action
    }

    fn choose_map(&mut self, list: MapList) -> MenuAction {
        match list.current() {
            Some(map) => {
                self.open = false;
                MenuAction::ChangeMap(map)
            }
            None => {
                self.maps = None;
                MenuAction::None
            }
        }
    }

    fn update_maps(&mut self, mut list: MapList, input: &InputState, mouse: (f32, f32)) -> MenuAction {
        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        let (mx, my) = mouse;
        let inside = |[x, y, w, h]: [f32; 4]| mx >= x && mx <= x + w && my >= y && my <= y + h;
        let filters = FILTERS.len();
        let filter = if pressed(KeyCode::ArrowLeft, KeyCode::KeyA) {
            Some((list.filter + filters - 1) % filters)
        } else if pressed(KeyCode::ArrowRight, KeyCode::KeyD) {
            Some((list.filter + 1) % filters)
        } else {
            (0..filters).find(|&i| input.left_just_pressed && inside(filter_rect(i)))
        };
        if let Some(i) = filter {
            list.set_filter(i);
            self.maps = Some(list);
            return MenuAction::None;
        }
        let count = list.len + 1;
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            list.selected = (list.selected + count - 1) % count;
            list.show();
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            list.selected = (list.selected + 1) % count;
            list.show();
        }

        let last_top = list.len.saturating_sub(MAP_ROWS);
        let top = list.top;
        list.turned -= input.scroll_delta;
        let rows = list.turned.trunc();
        list.turned -= rows;
        list.top = (list.top as f32 + rows).clamp(0.0, last_top as f32) as usize;
        // The bar: it goes where the mouse takes it
        list.held = last_top > 0 && input.left_down && (list.held || input.left_just_pressed && inside([BAR_X - 0.004, ROW_Y, BAR_W + 0.010, BAR_H]));
        if list.held {
            let thumb = BAR_H * MAP_ROWS as f32 / list.len as f32;
            let along = (my - ROW_Y - thumb * 0.5) / (BAR_H - thumb);
            list.top = (along.clamp(0.0, 1.0) * last_top as f32).round() as usize;
        }
        let scrolled = list.top != top;
        if scrolled && list.selected < list.len {
            list.selected = list.selected.clamp(list.top, list.top + MAP_ROWS - 1);
        }

        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);
        if let Some(row) = (0..=MAP_ROWS.min(list.len)).find(|&i| !list.held && inside(Self::page_rect(i))) {
            if input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed || scrolled {
                list.selected = list.at_row(row);
            }
            confirmed |= input.left_just_pressed;
        }
        self.maps = Some(list);
        if confirmed { self.choose_map(list) } else { MenuAction::None }
    }

    /// Row `i` of a page.
    #[inline]
    fn page_rect(i: usize) -> [f32; 4] {
        [NAV_X, ROW_Y + i as f32 * ROW_STEP, PAGE_W, ROW_H]
    }

    /// Row `i` of what is on view.
    fn rect(&self, i: usize) -> [f32; 4] {
        if self.on_page() {
            Self::page_rect(i)
        } else if self.front {
            [NAV_X, FRONT_Y + i as f32 * FRONT_STEP, NAV_W, FRONT_H]
        } else {
            [NAV_X, 0.255 + i as f32 * 0.0545, NAV_W, 0.0480]
        }
    }

    fn on_page(&self) -> bool {
        self.maps.is_some() || self.workshop.is_some() || self.enemies.is_some() || self.settings.is_some()
    }

    /// Everything but the list of maps, which scrolls.
    fn rows(&self) -> Rows {
        if let Some(w) = &self.workshop {
            Rows { count: w.rows(), selected: w.selected }
        } else if let Some(k) = self.enemies {
            Rows { count: Threat::ROWS, selected: k }
        } else if let Some(k) = self.settings {
            Rows { count: SETTINGS.len(), selected: k }
        } else {
            Rows { count: self.items().len(), selected: self.selected }
        }
    }

    fn select(&mut self, k: usize) {
        if let Some(w) = &mut self.workshop {
            w.selected = k;
        } else if let Some(row) = &mut self.enemies {
            *row = k;
        } else if let Some(row) = &mut self.settings {
            *row = k;
        } else {
            self.selected = k;
        }
    }

    /// Left and right on the row under the cursor. `None` if there is nothing to change.
    fn turn(&mut self, k: usize, up: bool) -> Option<MenuAction> {
        if let Some(w) = &mut self.workshop {
            return w.turn(!up).then_some(MenuAction::None);
        }
        if self.enemies.is_some() {
            return self.threat.turn(k, up).then_some(MenuAction::None);
        }
        match SETTINGS[self.settings?] {
            Setting::Graphics => self.graphics.step(up),
            Setting::Textures => self.hd_textures = !self.hd_textures,
            #[cfg(feature = "cpu-assist")]
            Setting::Assist => return Some(MenuAction::CycleAssist { forward: up }),
            Setting::Time => self.time_of_day = if up { self.time_of_day.next() } else { self.time_of_day.prev() },
            Setting::Sound => self.change_volume(up),
            Setting::Music => self.music_on = !self.music_on,
            Setting::Enemies | Setting::Back => return None,
        }
        Some(MenuAction::None)
    }

    /// Enter or a click on the row under the cursor.
    fn press(&mut self, k: usize) -> MenuAction {
        self.warning = "";
        if let Some(w) = self.workshop {
            return self.choose_made(w);
        }
        if self.enemies.is_some() {
            if k + 1 == Threat::ROWS {
                self.enemies = None;
            } else {
                self.threat.press(k);
            }
            return MenuAction::None;
        }
        if self.settings.is_some() {
            match SETTINGS[k] {
                Setting::Graphics => self.graphics.page = Some(Page::default()),
                Setting::Sound => self.muted = !self.muted,
                Setting::Enemies => self.enemies = Some(0),
                Setting::Back => self.settings = None,
                _ => return self.turn(k, true).unwrap_or(MenuAction::None),
            }
            return MenuAction::None;
        }
        match self.items()[k] {
            Item::Resume => {
                self.open = false;
                MenuAction::Resume
            }
            // Out of the editor nothing is lost without a warning of its own
            Item::Restart if self.editing => {
                self.open = false;
                MenuAction::Restart
            }
            Item::Leave if self.editing => MenuAction::Leave,
            Item::Exit if self.editing => MenuAction::Exit,
            Item::Restart => {
                self.ask(MenuAction::Restart, false);
                MenuAction::None
            }
            Item::Leave => {
                self.ask(MenuAction::Leave, false);
                MenuAction::None
            }
            Item::Exit => {
                self.ask(MenuAction::Exit, false);
                MenuAction::None
            }
            Item::Maps => {
                self.maps = Some(MapList::new(if self.front { MapId::Refinery } else { self.map_id }));
                MenuAction::None
            }
            Item::Amoeba => {
                self.open = false;
                MenuAction::ChangeMap(MapId::Amoeba)
            }
            Item::Made => {
                self.workshop = Some(Workshop::list(self.made.len(), 0));
                MenuAction::None
            }
            Item::Labs => {
                self.open = false;
                MenuAction::ChangeMap(if self.map_id == MapId::PhysicsLab { MapId::WaterLab } else { MapId::PhysicsLab })
            }
            Item::Studio => MenuAction::LaunchStudio,
            Item::Editor => MenuAction::ToggleEditor,
            Item::Settings => {
                self.settings = Some(0);
                MenuAction::None
            }
        }
    }

    pub fn update(&mut self, input: &InputState, screen_w: f32, screen_h: f32) -> MenuAction {
        if !self.open {
            return MenuAction::None;
        }
        let mouse = (input.mouse_pos.x / screen_w.max(1.0), input.mouse_pos.y / screen_h.max(1.0));
        self.light_rows();
        if let Some(ask) = self.ask {
            return self.update_ask(ask, input, mouse);
        }
        if let Some(list) = self.maps {
            return self.update_maps(list, input, mouse);
        }
        if self.graphics.page.is_some() {
            self.graphics.update(input, mouse);
            return MenuAction::None;
        }
        if input.is_key_just_pressed(KeyCode::KeyM) {
            self.music_on = !self.music_on;
        }

        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        let Rows { count, mut selected } = self.rows();
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            selected = (selected + count - 1) % count;
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            selected = (selected + 1) % count;
        }
        let mut change = match (pressed(KeyCode::ArrowLeft, KeyCode::KeyA), pressed(KeyCode::ArrowRight, KeyCode::KeyD)) {
            (true, _) => Some(false),
            (_, true) => Some(true),
            _ => None,
        };
        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);
        let over = (0..count).find(|&i| {
            let [x, y, w, h] = self.rect(i);
            mouse.0 >= x && mouse.0 <= x + w && mouse.1 >= y && mouse.1 <= y + h
        });
        if let Some(k) = over.filter(|_| input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed) {
            selected = k;
            if input.left_just_pressed {
                // The arrows at both ends of the value
                let from = NAV_X + PAGE_W - VALUE_W;
                match mouse.0 {
                    x if self.on_page() && (from..from + 0.028).contains(&x) => change = Some(false),
                    x if self.on_page() && x > NAV_X + PAGE_W - 0.028 => change = Some(true),
                    _ => confirmed = true,
                }
            }
        }
        self.select(selected);
        if let Some(up) = change {
            match self.turn(selected, up) {
                Some(action) => return action,
                // A click on the end of a row without a value is a click on the row
                None => confirmed |= input.left_just_pressed,
            }
        }
        if confirmed { self.press(selected) } else { MenuAction::None }
    }

    fn item_line(&self, item: Item) -> Line {
        let named = |name: &str, icon| Line::new(format_args!("{name}")).icon(icon);
        match item {
            Item::Resume => named("RESUME", Icon::Play),
            Item::Restart if self.editing => named("LEAVE THE EDITOR AND PLAY", Icon::Restart),
            Item::Restart => named(if matches!(self.map_id, MapId::Fortress | MapId::Normandy) { "RESTART MISSION" } else { "RESTART BATTLE" }, Icon::Restart),
            Item::Maps => named(if self.front { "PLAY" } else { "SELECT MAP" }, if self.front { Icon::Play } else { Icon::Map }),
            Item::Amoeba => named("CHIMERA OUTBREAK", Icon::Skull).tone(Tone::Active),
            Item::Made => named("MY MAPS", Icon::Folder),
            Item::Labs => named("LABS", Icon::Flask),
            Item::Studio => named("3D STUDIO", Icon::Chip),
            Item::Editor => named(if self.editing { "EXIT EDITOR" } else if self.trying { "FINISH TEST" } else { "MAP EDITOR" }, Icon::Pencil),
            Item::Settings => named("SETTINGS", Icon::Gear),
            Item::Leave => named("MAIN MENU", Icon::Home),
            Item::Exit => named("EXIT GAME", Icon::Exit).tone(Tone::Danger),
        }
    }

    fn item_about(&self, item: Item) -> &'static str {
        match item {
            Item::Resume => "Back to the battle.",
            Item::Restart if self.editing => "Tries the map from its start.",
            Item::Restart if matches!(self.map_id, MapId::Fortress | MapId::Normandy) => "The assault from its first shot.",
            Item::Restart => "The same map from the first wave.",
            Item::Maps => "Every map, from the outposts to the open worlds.",
            Item::Amoeba => "Play as the alien organism: fall from space into a lake, devour wildlife, dig an underground nest, abduct humans and take the town.",
            Item::Made => "Create, edit or play a custom map.",
            Item::Labs => match self.map_id {
                MapId::PhysicsLab => "Here: physics. Choose again for the water.",
                MapId::WaterLab => "Here: water. Choose again for the physics.",
                _ => "Experiments with physics and with water.",
            },
            Item::Studio => "Open Wiel 3D Studio to build and test models.",
            Item::Editor if self.front => "Open the map editor to build terrain, place units, props and custom scenes.",
            Item::Editor if self.editing => "Back to the battle, with the changes.",
            Item::Editor if self.trying => "Back to the editor, with the map as it was.",
            Item::Editor if self.map_id.is_big_city() => "It does not work in BIG CITY: its blocks load as you move.",
            Item::Editor if self.map_id == MapId::HiveWorld => "It does not work on HIVE WORLD.",
            Item::Editor if self.map_id.has_works() => "Here you build during the battle: press K.",
            Item::Editor => "Move, copy, add and paint what is on this map.",
            Item::Settings => "Graphics, sound, time of day and enemies.",
            Item::Leave => "Leaves this battle.",
            Item::Exit => "Closes the game.",
        }
    }

    fn setting_line(&self, k: usize, cpu_assist: CpuAssist) -> Line {
        let named = |name: &str, icon| Line::new(format_args!("{name}")).icon(icon);
        #[cfg(not(feature = "cpu-assist"))]
        let _ = cpu_assist;
        match SETTINGS[k] {
            Setting::Graphics => named("GRAPHICS", Icon::Image).value(Look::Choice, format_args!("{}", self.graphics.level().label())),
            Setting::Textures => named("TEXTURES", Icon::Image).value(Look::Choice, format_args!("{}", if self.hd_textures { "HD PACK" } else { "PROCEDURAL" })),
            #[cfg(feature = "cpu-assist")]
            Setting::Assist => named("CPU ASSIST", Icon::Chip).value(
                Look::Choice,
                format_args!("{}", match cpu_assist {
                    CpuAssist::Off => "OFF",
                    CpuAssist::Auto => "AUTO",
                    CpuAssist::On => "ON",
                }),
            ),
            Setting::Time => named("TIME OF DAY", Icon::Sun).value(
                Look::Choice,
                format_args!("{}", match self.time_of_day {
                    TimeOfDay::Day => "DAY",
                    TimeOfDay::Sunset => "SUNSET",
                    TimeOfDay::Night => "NIGHT",
                }),
            ),
            Setting::Sound if self.muted => named("SOUND", Icon::Speaker).value(Look::Gauge(0.0), format_args!("OFF")),
            Setting::Sound => named("SOUND", Icon::Speaker).value(Look::Gauge(self.volume as f32 / MAX_VOLUME as f32), format_args!("{}%", self.volume * 10)),
            Setting::Music => named("MUSIC", Icon::Speaker).value(Look::Choice, format_args!("{}", on_off(self.music_on))),
            Setting::Enemies => named("ENEMIES", Icon::Skull),
            Setting::Back => named("BACK", Icon::Home),
        }
    }

    fn setting_about(&self, k: usize) -> &'static str {
        match SETTINGS[k] {
            Setting::Graphics => match self.graphics.level() {
                Level::Toaster => "The fast renderer, for slow computers. Enter opens every setting.",
                Level::Classic => "Materials, relief and glow, without the advanced renderer. Enter opens every setting.",
                _ => "The advanced renderer: new light, occlusion and reflections. Enter opens every setting.",
            },
            Setting::Textures => "Materials made by the game, or a pack of photographed ones in high definition.",
            #[cfg(feature = "cpu-assist")]
            Setting::Assist => "The processor finds what is hidden, so that the graphics card draws less. AUTO keeps it only if it helps.",
            Setting::Time => "Light of the map: day, sunset or night.",
            Setting::Sound => "Volume of everything. Enter turns it off and on.",
            Setting::Music => "The M key does the same from anywhere in the menu.",
            Setting::Enemies => "Their senses, the stalker and the infection.",
            Setting::Back => "Back to the menu.",
        }
    }

    pub fn render(&self, renderer: &mut Renderer, cpu_assist: CpuAssist) {
        if !self.open {
            return;
        }
        // This page leaves part of the scene in sight.
        if self.graphics.page.is_some() {
            self.graphics.render(renderer);
            return;
        }
        let r = renderer;
        if self.front {
            // Black over the picture when it opens and at its cuts; the menu stays
            let black = self.backdrop.fade();
            if black > 1e-3 {
                r.submit_hud_rect(0.0, 0.0, 1.0, 1.0, [0.0, 0.0, 0.0, black]);
            }
        }
        if self.front && !self.on_page() {
            ui::shade(r);
        } else {
            ui::curtain(r, 1.0);
        }
        if !self.front && !self.on_page() {
            let [_, first, _, _] = self.rect(0);
            let [_, last, _, height] = self.rect(self.items().len() - 1);
            ui::panel(r, [NAV_X - 0.012, first - 0.055, NAV_W + 0.024, last + height - first + 0.071]);
            ui::section(r, "FIELD COMMAND", NAV_X, first - 0.034, NAV_W);
        }
        self.render_title(r);

        if let Some(m) = self.maps {
            self.render_maps(r, m);
        } else if self.front && !self.on_page() {
            self.render_front(r);
        } else {
            let Rows { count, selected } = self.rows();
            for i in 0..count {
                let line = if let Some(w) = &self.workshop {
                    w.line(i, self)
                } else if self.enemies.is_some() {
                    self.threat.line(i)
                } else if self.settings.is_some() {
                    self.setting_line(i, cpu_assist)
                } else {
                    self.item_line(self.items()[i])
                };
                draw_line(r, self.rect(i), &line, i == selected);
            }
            self.render_side(r, selected);
        }

        if !self.warning.is_empty() {
            let w = ui::width(r, self.warning, 0.0165) + 0.045;
            ui::plate(r, [NAV_X, 0.876, w, 0.036], 1.0);
            let tall = 0.020;
            r.submit_hud_icon(Icon::Warning, [NAV_X + 0.008, 0.884, tall / r.hud_aspect(), tall], ui::AMBER);
            ui::text(r, self.warning, NAV_X + 0.028, 0.886, 0.0165, ui::AMBER);
        }
        let hints: &[(&str, &str)] = if self.maps.is_some() {
            &[("ENTER", "PLAY"), ("A/D", "FILTER"), ("W/S", "CHOOSE"), ("WHEEL", "SCROLL"), ("ESC", "BACK")]
        } else if self.on_page() {
            &[("ENTER", "CONFIRM"), ("W/S", "CHOOSE"), ("A/D", "CHANGE"), ("ESC", "BACK")]
        } else if self.front {
            &[("ENTER", "CONFIRM"), ("W/S", "CHOOSE"), ("M", "MUSIC"), ("ESC", "EXIT")]
        } else {
            &[("ENTER", "CONFIRM"), ("W/S", "CHOOSE"), ("M", "MUSIC"), ("ESC", "RESUME")]
        };
        if self.front && !self.on_page() {
            ui::keys(r, hints, NAV_X, 0.944, 0.0140);
            ui::right(r, self.backdrop.scene().caption, 0.945, 0.914, 0.0135, ui::fade(ui::INK, 0.80));
            ui::right(r, "WIEL ENGINE", 0.945, 0.944, 0.0140, ui::DIM);
        } else {
            r.submit_hud_rect(0.0, 0.922, 1.0, 0.078, ui::fade(ui::DARK, 0.90));
            ui::keys(r, hints, NAV_X, 0.954, 0.0150);
            ui::right(r, if self.music_on { "MUSIC ON" } else { "MUSIC OFF" }, 0.945, 0.954, 0.0150, ui::CYAN);
        }

        if let Some(ask) = self.ask {
            let (icon, title, text, yes) = match ask.action {
                _ if ask.unsaved => (Icon::Warning, "UNSAVED CHANGES", "The changes of this map since it was saved will be lost.", "DISCARD"),
                MenuAction::Exit => (Icon::Exit, "EXIT THE GAME?", if self.front { "See you soon, soldier." } else { "This battle is not saved." }, "EXIT"),
                MenuAction::Leave => (Icon::Home, "BACK TO THE MAIN MENU?", "This battle is not saved.", "LEAVE"),
                _ => (Icon::Restart, "START AGAIN?", "The battle goes back to its beginning.", "RESTART"),
            };
            ui::Dialog { icon, title, text, answers: ["CANCEL", yes], danger: ask.unsaved || ask.action == MenuAction::Exit, chosen: ask.yes as usize }.render(r);
        }
    }

    fn render_title(&self, r: &mut Renderer) {
        if self.front && !self.on_page() {
            // A line that grows when the menu opens, after the picture starts to show
            let k = 1.0 - (1.0 - ((self.time - 0.35) / 1.1).clamp(0.0, 1.0)).powi(3);
            ui::game_brand(r, NAV_X, 0.215, k);
            return;
        }
        if let Some(m) = self.maps {
            let mut total = StackText::<32>::new();
            let _ = write!(total, "{:02} MAPS", m.len);
            ui::heading(r, "SELECT MAP", NAV_X, 0.061, PAGE_W*0.72, 0.060, ui::INK);
            ui::right(r, total.as_str(), NAV_X + PAGE_W, 0.098, 0.017, ui::CYAN);
            return;
        }
        let (small, title) = match (self.front, &self.workshop) {
            (_, Some(Workshop { draft: Some(_), .. })) => ("MY MAPS", "NEW MAP"),
            (_, Some(_)) => ("PLAY", "MY MAPS"),
            _ if self.enemies.is_some() => ("SETTINGS", "ENEMIES"),
            _ if self.settings.is_some() => (ui::GAME_TITLE, "SETTINGS"),
            _ => (ui::GAME_TITLE, if self.editing { "MAP EDITOR" } else { "PAUSED" }),
        };
        ui::text(r, small, NAV_X, 0.080, 0.0170, ui::CYAN);
        ui::heading(r, title, NAV_X, 0.108, PAGE_W, 0.053, ui::INK);
        ui::line(r, NAV_X, 0.183, PAGE_W);
    }

    fn render_maps(&self, r: &mut Renderer, m: MapList) {
        for (i, label) in FILTERS.iter().enumerate() {
            let rect = filter_rect(i);
            let size = 0.015_f32.min(0.015 * (rect[2] - 0.011) / ui::width(r, label, 0.015));
            ui::button(r, rect, label, size, Tone::Plain, m.filter == i);
        }
        for i in 0..=MAP_ROWS.min(m.len) {
            let k = m.at_row(i);
            let line = match m.entries[..m.len].get(k) {
                None => Line::new(format_args!("BACK")).icon(Icon::Home),
                Some(&map) if map == self.map_id && !self.front => Line::new(format_args!("{}", map.label())).value(Look::Plain, format_args!("HERE")).tone(Tone::Active),
                Some(map) => Line::new(format_args!("{}", map.label())).value(Look::Plain, format_args!("{}", mapcard::card(*map).kind)),
            };
            draw_line(r, Self::page_rect(i), &line, k == m.selected);
        }
        if m.len > MAP_ROWS {
            ui::well(r, [BAR_X, ROW_Y, BAR_W, BAR_H]);
            let size = BAR_H / m.len as f32;
            let color = if m.held { ui::AMBER } else { ui::CYAN };
            r.submit_hud_round([BAR_X, ROW_Y + m.top as f32 * size, BAR_W, MAP_ROWS as f32 * size], 0.005, color, color);
        }
        if let Some(map) = m.current() {
            self.render_map(r, map);
        }
    }

    /// Moves the light of the rows of the main menu toward the one under the cursor.
    fn light_rows(&mut self) {
        let dt = (self.time - self.glow_at).clamp(0.0, 0.1);
        self.glow_at = self.time;
        let k = 1.0 - (-dt * 14.0).exp();
        let lit = (self.front && !self.on_page()).then_some(self.selected);
        for (i, g) in self.glow.iter_mut().enumerate() {
            *g += (if lit == Some(i) { 1.0 } else { 0.0 } - *g) * k;
        }
    }

    /// The rows of the main menu: words over the picture, the chosen one lit and a little ahead.
    fn render_front(&self, r: &mut Renderer) {
        for (i, &item) in self.items().iter().enumerate() {
            // One after another when the menu opens
            let show = ((self.time - 0.75 - i as f32 * 0.07) / 0.45).clamp(0.0, 1.0);
            let show = show * show * (3.0 - 2.0 * show);
            if show <= 1e-3 {
                continue;
            }
            let lit = if i == self.selected { self.glow[i].max(0.35) } else { self.glow[i] };
            let line = self.item_line(item);
            let accent = match line.tone {
                Tone::Danger => ui::RED,
                _ => ui::AMBER,
            };
            let [x, y, w, h] = self.rect(i);
            // A band of light that fades toward the picture, and a mark at the start
            if lit > 1e-3 {
                let (bright, clear) = (ui::fade(accent, 0.16 * lit * show), ui::fade(accent, 0.0));
                r.submit_hud_gradient([x, y, w * (0.55 + 0.45 * lit), h], [bright, clear, bright, clear]);
                r.submit_hud_round([x, y + h * (0.5 - 0.30 * lit), 0.0032, h * 0.60 * lit], 0.002, ui::fade(accent, show), ui::fade(accent, show));
            }
            let rest = match line.tone {
                Tone::Danger => ui::hex(0xD9A39B, 1.0),
                _ => ui::hex(0xC9D3DB, 1.0),
            };
            let ink = mix(rest, ui::INK, lit);
            let ink = ui::fade(ink, (0.72 + 0.28 * lit) * show);
            let ty = y + (h - FRONT_TEXT) * 0.5;
            ui::text(r, line.label.as_str(), x + 0.018 + 0.010 * lit - 0.012 * (1.0 - show), ty, FRONT_TEXT, ink);
            if line.tone == Tone::Active {
                // What is new is told apart without a box
                let at = x + 0.018 + 0.010 * lit + ui::width(r, line.label.as_str(), FRONT_TEXT) + 0.012;
                r.submit_hud_round([at, y + h * 0.5 - 0.0045, 0.009 / r.hud_aspect(), 0.009], 0.0045, ui::fade(ui::GREEN, show), ui::fade(ui::GREEN, show));
            }
        }
        // What the chosen one is about, under the rows
        let k = self.selected.min(self.items().len() - 1);
        let [_, y, _, h] = self.rect(self.items().len() - 1);
        let show = ((self.time - 1.4) / 0.6).clamp(0.0, 1.0);
        ui::text(r, self.item_about(self.items()[k]), NAV_X + 0.018, y + h + 0.022, 0.0170, ui::fade(ui::DIM, 0.85 * show));
    }

    /// Picture of a map with its name and what happens there.
    fn render_map(&self, r: &mut Renderer, map: MapId) {
        let [x, y, w, h] = CARD;
        ui::section(r, if self.maps.is_some() { "MISSION BRIEF" } else { "CURRENT MAP" }, x, y - 0.036, w);
        ui::panel(r, CARD);
        let picture = [x + 0.006, y + 0.012, w - 0.012, h * 0.62];
        mapcard::picture(r, picture, map, self.time);
        viewfinder(r, [x + 0.015, y + 0.028, w - 0.030, picture[3] - 0.13]);
        let c = mapcard::card(map);
        let left = x + 0.022;
        let tag = ui::width(r, c.kind, 0.0145) + 0.016;
        let foot = picture[1] + picture[3];
        r.submit_hud_round([left, foot - 0.094, tag, 0.027], 0.005, ui::AMBER, ui::AMBER);
        let ink = ui::letter(r, 0.0145);
        wiel_engine::font::draw_text(r, c.kind, left + 0.008, foot - 0.0875, ink, 0.0145, ui::DARK);
        ui::text_in(r, map.label(), left, foot - 0.050, w - 0.044, 0.036, ui::INK);
        ui::paragraph(r, c.about, left, foot + 0.034, w - 0.044, 0.0200, ui::DIM);
        if self.map_id == map && !self.front {
            ui::right(r, "YOU ARE HERE", x + w - 0.022, y + h - 0.040, 0.0150, ui::GREEN);
        }
    }

    /// What the row under the cursor is about.
    fn render_side(&self, r: &mut Renderer, k: usize) {
        if self.workshop.is_some() {
            if let Some(w) = self.workshop.filter(|w| w.draft.is_some()) {
                let about = ["How big the battlefield is.", "Its relief: it can be sculpted afterwards.", "What covers it. The editor paints the rest.", "Another drawing with the same rules."];
                return Self::note(r, about.get(w.selected).copied().unwrap_or("The editor opens on the new map."));
            }
            return Self::note(r, "The maps that you make. Each one has its own folder, next to the game.");
        }
        if self.enemies.is_some() {
            return Self::note(r, Threat::about(k));
        }
        if self.settings.is_some() {
            return Self::note(r, self.setting_about(k));
        }
        let about = self.item_about(self.items()[k]);
        if self.front {
            // Under the rows, so nothing covers the squad
            let [_, y, _, h] = self.rect(self.items().len() - 1);
            ui::paragraph(r, about, NAV_X, y + h + 0.038, 0.388, 0.0175, ui::INK);
            return;
        }
        // Where the battle is
        self.render_map(r, self.map_id);
        ui::text_in(r, about, NAV_X, 0.830, 0.890, 0.0175, ui::INK);
    }

    fn note(r: &mut Renderer, about: &str) {
        let [x, y, w, _] = CARD;
        ui::panel(r, [x, y, w, 0.200]);
        ui::section(r, "DETAILS", x + 0.024, y + 0.024, w - 0.048);
        ui::paragraph(r, about, x + 0.024, y + 0.065, w - 0.048, 0.0200, ui::INK);
    }
}

fn viewfinder(r: &mut Renderer, [x, y, w, h]: [f32; 4]) {
    let color = ui::fade(ui::CYAN, 0.78);
    let aspect = r.hud_aspect();
    for i in [0.0, 1.0] {
        for j in [0.0, 1.0] {
            r.submit_hud_rect(x + i * (w - 0.030 / aspect), y + j * (h - 0.003), 0.030 / aspect, 0.003, color);
            r.submit_hud_rect(x + i * (w - 0.003 / aspect), y + j * (h - 0.030), 0.003 / aspect, 0.030, color);
        }
    }
}

fn mix(a: wiel_engine::hud::Color, b: wiel_engine::hud::Color, k: f32) -> wiel_engine::hud::Color {
    let k = k.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, a[3] + (b[3] - a[3]) * k]
}

fn draw_line(r: &mut Renderer, rect: [f32; 4], line: &Line, selected: bool) {
    let [x, y, w, h] = rect;
    let ink = ui::row(r, rect, line.tone, selected);
    let size = (h * 0.40).min(0.0215);
    let ty = y + (h - size) * 0.5;
    let mut at = x + 0.016;
    if let Some(icon) = line.icon {
        let tall = size * 1.15;
        let color = match line.tone {
            Tone::Danger => ui::RED,
            _ if selected => ui::AMBER,
            _ => ui::CYAN,
        };
        r.submit_hud_icon(icon, [at, y + (h - tall) * 0.5, tall / r.hud_aspect(), tall], color);
        at += 0.024;
    }
    let end = x + w - 0.014;
    let value = line.value.as_str();
    match line.look {
        Look::Plain => {
            let small = size * 0.80;
            let room = end - at - if value.is_empty() { 0.0 } else { ui::width(r, value, small) + 0.012 };
            ui::heading(r, line.label.as_str(), at, ty, room, size, ink);
            ui::right(r, value, end, y + (h - small) * 0.5, small, if line.tone == Tone::Active { ui::GREEN } else if selected { ui::AMBER } else { ui::DIM });
        }
        Look::Choice | Look::Gauge(_) => {
            let from = x + w - VALUE_W;
            ui::text_in(r, line.label.as_str(), at, ty, from - at - 0.006, size, ink);
            let small = size * 0.92;
            let arrows = if selected { ui::AMBER } else { ui::fade(ui::FAINT, 0.7) };
            let sy = y + (h - small) * 0.5;
            ui::text(r, "<", from + 0.008, sy, small, arrows);
            ui::right(r, ">", end, sy, small, arrows);
            let (color, middle) = (if selected { ui::INK } else { ui::DIM }, (from + 0.008 + end) * 0.5);
            if let Look::Gauge(k) = line.look {
                ui::bar(r, [from + 0.026, y + h * 0.5 - 0.0045, 0.070, 0.009], k, if selected { ui::AMBER } else { ui::FAINT });
                ui::right(r, value, end - 0.014, sy, small, color);
            } else {
                ui::center(r, value, middle, sy, small, color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(menu: &mut PauseMenu, input: &mut InputState) -> MenuAction {
        let action = menu.update(input, 1000.0, 1000.0);
        input.end_frame();
        action
    }

    fn key(menu: &mut PauseMenu, code: KeyCode) -> MenuAction {
        let mut input = InputState::default();
        input.handle_key(code, true);
        frame(menu, &mut input)
    }

    fn click(menu: &mut PauseMenu, x: f32, y: f32) -> MenuAction {
        let mut input = InputState::default();
        input.handle_cursor_moved(1000.0 * x, 1000.0 * y);
        input.handle_mouse_button(winit::event::MouseButton::Left, true);
        frame(menu, &mut input)
    }

    fn open_at(item: Item) -> PauseMenu {
        let mut menu = PauseMenu::new();
        menu.toggle();
        menu.selected = PAUSE.iter().position(|&i| i == item).unwrap();
        menu
    }

    fn open_setting(setting: Setting) -> PauseMenu {
        let mut menu = open_at(Item::Settings);
        key(&mut menu, KeyCode::Enter);
        menu.settings = SETTINGS.iter().position(|&s| s == setting);
        menu
    }

    #[cfg(feature = "cpu-assist")]
    #[test]
    fn cpu_assist_cycles_both_ways_without_closing_the_menu() {
        let mut menu = open_setting(Setting::Assist);
        let mut mode = CpuAssist::default();
        assert_eq!(mode, CpuAssist::Off);
        for (code, expected) in [
            (KeyCode::Enter, CpuAssist::Auto),
            (KeyCode::ArrowRight, CpuAssist::On),
            (KeyCode::Space, CpuAssist::Off),
            (KeyCode::ArrowLeft, CpuAssist::On),
            (KeyCode::KeyA, CpuAssist::Auto),
            (KeyCode::ArrowLeft, CpuAssist::Off),
        ] {
            let MenuAction::CycleAssist { forward } = key(&mut menu, code) else {
                panic!("Expected a CPU assist change");
            };
            mode = mode.cycle(forward);
            assert_eq!(mode, expected);
            assert!(menu.open);
        }
    }

    fn open_list() -> PauseMenu {
        let mut menu = open_at(Item::Maps);
        assert_eq!(menu.selected, MAP_INDEX);
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::None);
        assert!(menu.open && menu.maps.is_some());
        menu
    }

    #[test]
    fn every_map_is_in_the_list_and_the_arrows_reach_it() {
        for (k, &map) in MapId::ALL.iter().enumerate() {
            // Custom keeps its saved scene ID but is listed separately.
            assert_eq!(map as usize, MapId::ALL.iter().chain([&MapId::Custom]).filter(|&&m| (m as usize) < map as usize).count());
            let mut menu = open_list();
            for _ in 0..k {
                key(&mut menu, KeyCode::ArrowDown);
            }
            let list = menu.maps.unwrap();
            assert!((list.top..list.top + MAP_ROWS).contains(&list.selected));
            assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::ChangeMap(map));
        }
    }

    #[test]
    fn filters_cover_each_map_once_and_keep_the_selected_map_when_cleared() {
        let mut menu = open_list();
        let mut seen = [0; MAP_COUNT];
        for i in 1..FILTERS.len() {
            let [x, y, w, h] = filter_rect(i);
            assert_eq!(click(&mut menu, x + w * 0.5, y + h * 0.5), MenuAction::None);
            let list = menu.maps.unwrap();
            assert_eq!(list.filter, i);
            assert!(list.len > 0);
            for &map in &list.entries[..list.len] {
                seen[MapId::ALL.iter().position(|&m| m == map).unwrap()] += 1;
            }
        }
        assert_eq!(seen, [1; MAP_COUNT]);
        let lab = menu.maps.unwrap().current().unwrap();
        key(&mut menu, KeyCode::KeyD);
        assert_eq!(menu.maps.unwrap().filter, 0);
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::ChangeMap(lab));
    }

    #[test]
    fn back_follows_filtered_rows_and_cannot_launch_a_stale_entry() {
        let mut menu = open_list();
        key(&mut menu, KeyCode::KeyA);
        let list = menu.maps.unwrap();
        assert_eq!(list.filter, FILTERS.len() - 1);
        assert!(list.len < MAP_ROWS);
        let [x, y, w, h] = PauseMenu::page_rect(list.len);
        assert_eq!(click(&mut menu, x + w * 0.5, y + h * 0.5), MenuAction::None);
        assert!(menu.maps.is_none() && menu.open);
    }

    #[test]
    fn the_wheel_and_the_bar_reach_the_last_map() {
        let last_row = 1000.0 * (ROW_Y + (MAP_ROWS - 1) as f32 * ROW_STEP + ROW_H * 0.5);
        let click = |menu: &mut PauseMenu, input: &mut InputState| {
            input.handle_cursor_moved(200.0, last_row);
            input.handle_mouse_button(winit::event::MouseButton::Left, true);
            frame(menu, input)
        };
        let (mut menu, mut input) = (open_list(), InputState::default());
        for _ in 0..((MAP_COUNT - MAP_ROWS) * 2 + 4) {
            input.handle_scroll(-0.5);
            assert_eq!(frame(&mut menu, &mut input), MenuAction::None);
        }
        assert_eq!(click(&mut menu, &mut input), MenuAction::ChangeMap(MapId::WaterLab));

        let (mut menu, mut input) = (open_list(), InputState::default());
        input.handle_cursor_moved(1000.0 * (BAR_X + BAR_W * 0.5), 1000.0 * (ROW_Y + 0.01));
        input.handle_mouse_button(winit::event::MouseButton::Left, true);
        frame(&mut menu, &mut input);
        input.handle_cursor_moved(500.0, 990.0);
        assert_eq!(frame(&mut menu, &mut input), MenuAction::None);
        assert_eq!(menu.maps.unwrap().top, MAP_COUNT - MAP_ROWS);
        input.handle_mouse_button(winit::event::MouseButton::Left, false);
        frame(&mut menu, &mut input);
        assert_eq!(click(&mut menu, &mut input), MenuAction::ChangeMap(MapId::WaterLab));
    }

    #[test]
    fn a_new_map_is_chosen_and_a_saved_one_is_played_or_replaced() {
        let mut menu = open_at(Item::Made);
        menu.free_slot = 1;
        key(&mut menu, KeyCode::Enter);
        key(&mut menu, KeyCode::Enter);
        // Size, then terrain backwards
        key(&mut menu, KeyCode::ArrowRight);
        key(&mut menu, KeyCode::ArrowDown);
        key(&mut menu, KeyCode::ArrowLeft);
        let first = Recipe { seed: 2, ..Default::default() };
        let wanted = Recipe { size: first.size.next(false), shape: first.shape.next(true), ..first };
        for _ in 0..3 {
            key(&mut menu, KeyCode::ArrowDown);
        }
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::CreateMade(1, wanted));
        assert!(!menu.open);

        menu.made = vec![(0, first, String::new()), (1, wanted, "HERE".into())];
        menu.workshop = None;
        menu.toggle();
        menu.workshop = Some(Workshop::list(2, 1));
        key(&mut menu, KeyCode::Enter);
        // Escape goes back page by page
        menu.toggle();
        assert_eq!(menu.workshop, Some(Workshop::list(2, 1)));
        key(&mut menu, KeyCode::Enter);
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::PlayMade(1));
        for w in [Workshop::default(), Workshop::list(50, 20), Workshop { slot: Some(0), ..Default::default() }, Workshop { slot: Some(0), draft: Some(first), ..Default::default() }] {
            assert!(w.rows() <= MAP_ROWS);
        }

        // More maps than a page holds: the last one can be reached and played
        menu.made = (0..20).map(|k| (k * 2, first, String::new())).collect();
        menu.toggle();
        menu.workshop = Some(Workshop::list(20, 0));
        for _ in 0..MADE_ROWS + 1 {
            key(&mut menu, KeyCode::ArrowDown);
        }
        key(&mut menu, KeyCode::ArrowLeft);
        assert_eq!(menu.workshop.map(|w| (w.page, w.here(), w.selected)), Some((2, 2, 3)));
        key(&mut menu, KeyCode::ArrowUp);
        key(&mut menu, KeyCode::ArrowUp);
        key(&mut menu, KeyCode::Enter);
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::PlayMade(38));
    }

    #[test]
    fn the_senses_of_the_enemies_are_set_from_their_page() {
        let mut menu = open_setting(Setting::Enemies);
        key(&mut menu, KeyCode::Enter);
        assert_eq!(menu.enemies, Some(0));
        key(&mut menu, KeyCode::ArrowRight);
        key(&mut menu, KeyCode::ArrowDown);
        key(&mut menu, KeyCode::ArrowLeft);
        assert_eq!(menu.threat.senses, Tuning { sight: 125, angle: 75, ..Tuning::default() });
        // Enter goes up, and from the top around to the least
        menu.threat.senses.angle = Tuning::MOST;
        key(&mut menu, KeyCode::Enter);
        assert_eq!(menu.threat.senses.angle, Tuning::LEAST[1]);
        menu.enemies = Some(Threat::RESET);
        key(&mut menu, KeyCode::Enter);
        assert_eq!(menu.threat, Threat::default());
        key(&mut menu, KeyCode::ArrowDown);
        key(&mut menu, KeyCode::Enter);
        assert!(menu.open && menu.enemies.is_none() && menu.settings.is_some());
        menu.enemies = Some(2);
        menu.toggle();
        assert!(menu.open && menu.enemies.is_none());
    }

    #[test]
    fn escape_and_back_return_to_the_menu() {
        let mut menu = open_list();
        menu.toggle();
        assert!(menu.open && menu.maps.is_none());
        let mut menu = open_list();
        key(&mut menu, KeyCode::ArrowUp);
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::None);
        assert!(menu.open && menu.maps.is_none() && menu.selected == MAP_INDEX);
        menu.toggle();
        assert!(!menu.open);
    }

    #[test]
    fn leaving_a_battle_asks_first() {
        for (item, action) in [(Item::Restart, MenuAction::Restart), (Item::Leave, MenuAction::Leave), (Item::Exit, MenuAction::Exit)] {
            let mut menu = open_at(item);
            assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::None);
            assert!(menu.ask.is_some());
            // No, with the keys and with Escape
            key(&mut menu, KeyCode::ArrowLeft);
            assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::None);
            assert!(menu.open && menu.ask.is_none());
            key(&mut menu, KeyCode::Enter);
            menu.toggle();
            assert!(menu.open && menu.ask.is_none());
            key(&mut menu, KeyCode::Enter);
            let [x, y, w, h] = ui::ANSWERS[1];
            assert_eq!(click(&mut menu, x + w * 0.5, y + h * 0.5), action);
        }
    }

    #[test]
    fn the_main_menu_stays_open_until_a_map_is_chosen() {
        let mut menu = PauseMenu::new();
        (menu.open, menu.front) = (true, true);
        menu.toggle();
        assert!(menu.open && menu.ask.is_some_and(|a| a.action == MenuAction::Exit));
        menu.toggle();
        assert!(menu.open && menu.ask.is_none());
        key(&mut menu, KeyCode::Enter);
        assert!(menu.maps.is_some());
        assert!(matches!(key(&mut menu, KeyCode::Enter), MenuAction::ChangeMap(_)));
    }

    #[test]
    fn a_click_on_the_arrows_of_a_value_changes_it_both_ways() {
        let mut menu = open_setting(Setting::Sound);
        let k = menu.settings.unwrap();
        let y = ROW_Y + k as f32 * ROW_STEP + ROW_H * 0.5;
        click(&mut menu, NAV_X + PAGE_W - VALUE_W + 0.01, y);
        assert_eq!(menu.volume, 6);
        click(&mut menu, NAV_X + PAGE_W - 0.01, y);
        assert_eq!(menu.volume, 7);
        click(&mut menu, NAV_X + 0.05, y);
        assert!(menu.muted);
        // Without a value, the whole row is the button
        let back = ROW_Y + (SETTINGS.len() - 1) as f32 * ROW_STEP + ROW_H * 0.5;
        click(&mut menu, NAV_X + PAGE_W - 0.01, back);
        assert!(menu.settings.is_none() && menu.open);
    }

    #[test]
    fn the_rows_stay_on_the_screen() {
        let mut menu = PauseMenu::new();
        for front in [false, true] {
            menu.front = front;
            let [_, y, _, h] = menu.rect(menu.items().len() - 1);
            assert!(y + h < 0.82);
        }
        let [_, y, _, h] = PauseMenu::page_rect(MAP_ROWS);
        assert!(y + h < 0.87);
    }
}
