use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text, draw_text_centered, measure_width, StackText};
use wiel_engine::input::InputState;
use wiel_engine::renderer::Renderer;
use wiel_engine::types::TimeOfDay;
use crate::game::custom::{Recipe, SLOTS};
use crate::game::graphics::{Graphics, Level, Page};
use crate::game::ids::MapId;
use crate::game::senses::Tuning;
use crate::game::CpuAssist;

const ITEM_COUNT: usize = 13 + cfg!(feature = "cpu-assist") as usize;
const EXIT_INDEX: usize = ITEM_COUNT - 1;
const TEXTURES_INDEX: usize = 2;
const ASSIST_INDEX: usize = if cfg!(feature = "cpu-assist") { 3 } else { usize::MAX };
const INDOORS_INDEX: usize = ITEM_COUNT - 10;
const TIME_INDEX: usize = ITEM_COUNT - 9;
const SOUND_INDEX: usize = ITEM_COUNT - 8;
const THREAT_INDEX: usize = ITEM_COUNT - 7;
pub(super) const MAP_INDEX: usize = ITEM_COUNT - 6;
const MADE_INDEX: usize = ITEM_COUNT - 5;
const LABS_INDEX: usize = ITEM_COUNT - 4;
const EDITOR_INDEX: usize = ITEM_COUNT - 3;
const RESTART_INDEX: usize = ITEM_COUNT - 2;
const MAX_VOLUME: u8 = 10;

const PANEL_W: f32 = 0.54;
const PANEL_H: f32 = 0.812;
const PANEL_X: f32 = 0.5 - PANEL_W * 0.5;
const PANEL_Y: f32 = 0.094;

const BTN_W: f32 = 0.46;
const BTN_H: f32 = if ITEM_COUNT == 14 { 0.0345 } else { 0.0365 };
const BTN_X: f32 = 0.5 - BTN_W * 0.5;
const BTN_START_Y: f32 = 0.205;
const BTN_STEP_Y: f32 = if ITEM_COUNT == 14 { 0.0402 } else { 0.0430 };

/// Maps on screen at once; the button to go back takes the last row.
const MAP_ROWS: usize = ITEM_COUNT - 1;
const MAP_COUNT: usize = MapId::COUNT;
const LAST_TOP: usize = MAP_COUNT - MAP_ROWS;
/// Position of BACK, after the maps.
const BACK: usize = MAP_COUNT;
const BAR_X: f32 = BTN_X + BTN_W + 0.008;
const BAR_W: f32 = 0.012;
const BAR_H: f32 = (MAP_ROWS - 1) as f32 * BTN_STEP_Y + BTN_H;

/// List of maps, open over the menu.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct MapList {
    /// Place in `MapId::ALL`, or `BACK`.
    pub selected: usize,
    /// First map on screen.
    top: usize,
    /// What the wheel turned and is not a whole row yet.
    turned: f32,
    /// The mouse holds the scroll bar.
    held: bool,
}

impl MapList {
    fn new(map: MapId) -> Self {
        let mut list = Self { selected: MapId::ALL.iter().position(|&m| m == map).unwrap_or(0), top: 0, turned: 0.0, held: false };
        list.show();
        list
    }

    /// Scrolls until the selected map is on screen.
    fn show(&mut self) {
        if self.selected < MAP_COUNT {
            self.top = self.top.clamp((self.selected + 1).saturating_sub(MAP_ROWS), self.selected.min(LAST_TOP));
        }
    }

    /// Row of the screen -> place in the list.
    fn at_row(&self, row: usize) -> usize {
        if row < MAP_ROWS { self.top + row } else { BACK }
    }
}

/// Maps made in the editor, open over the menu.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Workshop {
    pub selected: usize,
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

    fn label(&self, k: usize, out: &mut StackText<64>) {
        use std::fmt::Write;
        const NAMES: [&str; Threat::DIALS] = ["SIGHT RANGE", "ANGLE OF VIEW", "HEARING", "MEMORY", "REACTION SPEED"];
        let _ = match k {
            _ if k < Self::DIALS => write!(out, "{}: {}%", NAMES[k], self.senses.dials()[k]),
            Self::STALKER => write!(out, "STALKER: {}", if self.stalker { "ON" } else { "OFF" }),
            Self::INFECTION => write!(out, "INFECTION BY BITES: {}", if self.infection { "ON" } else { "OFF" }),
            Self::RESET => write!(out, "DEFAULTS"),
            _ => write!(out, "BACK"),
        };
    }
}

/// Rows of a new map before CREATE.
const CHOICES: usize = 4;

impl Workshop {
    /// Buttons, with BACK at the end.
    fn rows(&self) -> usize {
        match (self.slot, self.draft) {
            (None, _) => SLOTS + 1,
            (Some(_), None) => 4,
            (Some(_), Some(_)) => CHOICES + 2,
        }
    }

    /// Changes the choice under the cursor. `false` if it is not a choice.
    fn turn(&mut self, back: bool) -> bool {
        let Some(r) = self.draft.as_mut().filter(|_| self.selected < CHOICES) else { return false };
        match self.selected {
            0 => r.size = r.size.next(back),
            1 => r.shape = r.shape.next(back),
            2 => r.ground = r.ground.next(back),
            _ => r.seed = (r.seed + if back { 98 } else { 0 }) % 99 + 1,
        }
        true
    }

    fn label(&self, row: usize, made: &[Option<Recipe>; SLOTS], names: &[String; SLOTS], out: &mut StackText<64>) {
        use std::fmt::Write;
        let _ = match (self.slot, self.draft) {
            _ if row + 1 == self.rows() => write!(out, "BACK"),
            (None, _) => match made[row] {
                Some(_) if !names[row].is_empty() => write!(out, "{}  {}", row + 1, names[row]),
                Some(r) => write!(out, "{}  {} {}, {}", row + 1, r.size.label(), r.shape.label(), r.ground.label()),
                None => write!(out, "{}  NEW MAP", row + 1),
            },
            (Some(_), None) => write!(out, "{}", ["PLAY", "EDIT", "START OVER WITH A NEW MAP"][row.min(2)]),
            (Some(_), Some(r)) => match row {
                0 => write!(out, "SIZE: {}  ({:.0} M)", r.size.label(), r.size.arena() * 2.0),
                1 => write!(out, "TERRAIN: {}", r.shape.label()),
                2 => write!(out, "GROUND: {}", r.ground.label()),
                3 => write!(out, "VARIANT: {}", r.seed),
                _ => write!(out, "CREATE AND EDIT"),
            },
        };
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
    Exit,
}

/// Tactical Escape pause & live graphics settings menu rendered inside the 1-draw-call HUD pass.
#[derive(Clone, Debug)]
pub struct PauseMenu {
    pub open: bool,
    pub selected: usize,
    /// Settings of the image, and their page.
    pub graphics: Graphics,
    /// Optional HD material texture pack. Off by default (uses procedural textures).
    pub hd_textures: bool,
    /// Closed places are played over the shoulder instead of from above.
    pub shoulder_indoors: bool,
    pub time_of_day: TimeOfDay,
    pub map_id: MapId,
    /// 0..=MAX_VOLUME.
    pub volume: u8,
    pub music_on: bool,
    pub muted: bool,
    /// The map editor is open.
    pub editing: bool,
    /// The list of maps, while it is open.
    pub maps: Option<MapList>,
    /// The maps made in the editor, while their list is open.
    pub workshop: Option<Workshop>,
    /// Row of the page ENEMIES, while it is open.
    pub enemies: Option<usize>,
    pub threat: Threat,
    /// What is saved in each place.
    pub made: [Option<Recipe>; SLOTS],
    /// Their names, empty for those without one.
    pub names: [String; SLOTS],
    /// The one that is loaded.
    pub made_here: Option<usize>,
    /// Shown in place of the hint until the menu opens again.
    pub warning: &'static str,
}

impl Default for PauseMenu {
    fn default() -> Self {
        Self::new()
    }
}

impl PauseMenu {
    pub fn new() -> Self {
        Self {
            open: false,
            selected: 0,
            graphics: Graphics::default(),
            hd_textures: std::env::args().any(|a| a == "--hd-textures"),
            shoulder_indoors: false,
            time_of_day: TimeOfDay::Day,
            map_id: MapId::EarthOutpost,
            volume: 7,
            music_on: true,
            muted: std::env::args().any(|a| a == "--mute"),
            editing: false,
            maps: None,
            workshop: None,
            enemies: None,
            threat: Threat::default(),
            made: [None; SLOTS],
            names: Default::default(),
            made_here: None,
            warning: "",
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

    /// Opens or closes the pause menu and resets selection to the top item. From the list of maps it
    /// goes back to the menu.
    pub fn toggle(&mut self) {
        self.warning = "";
        if let Some(w) = self.workshop.take().filter(|_| self.open) {
            self.workshop = Self::step_back(w);
            return;
        }
        if (self.maps.take().is_some() | self.enemies.take().is_some() | self.graphics.page.take().is_some()) && self.open {
            return;
        }
        self.open = !self.open;
        self.selected = 0;
    }

    /// What changes when the player moves around the menu, for the click.
    pub fn focus(&self) -> (usize, u8, bool, Option<usize>, Threat, u32, Option<usize>) {
        (self.selected, self.volume, self.muted, self.maps.map(|m| m.selected).or(self.workshop.map(|w| w.selected)).or(self.enemies), self.threat, self.graphics.changes, self.graphics.page.map(|p| p.selected))
    }

    /// Out of a page of the maps made here: to their list, or to the menu.
    fn step_back(w: Workshop) -> Option<Workshop> {
        w.slot.map(|slot| Workshop { selected: slot, ..Default::default() })
    }

    fn choose_made(&mut self, mut w: Workshop) -> MenuAction {
        if w.selected + 1 == w.rows() {
            self.workshop = Self::step_back(w);
            return MenuAction::None;
        }
        if w.turn(false) {
            self.workshop = Some(w);
            return MenuAction::None;
        }
        let new = |slot| Workshop { selected: 0, slot: Some(slot), draft: Some(Recipe { seed: slot as u32 + 1, ..Default::default() }) };
        let action = match (w.slot, w.draft) {
            (None, _) => {
                let slot = w.selected;
                self.workshop = Some(if self.made[slot].is_some() { Workshop { selected: 0, slot: Some(slot), draft: None } } else { new(slot) });
                return MenuAction::None;
            }
            (Some(slot), None) => match w.selected {
                0 => MenuAction::PlayMade(slot),
                1 => MenuAction::EditMade(slot),
                _ => {
                    self.workshop = Some(new(slot));
                    self.warning = "THE MAP THAT IS HERE WILL BE REPLACED";
                    return MenuAction::None;
                }
            },
            (Some(slot), Some(recipe)) => MenuAction::CreateMade(slot, recipe),
        };
        self.open = false;
        action
    }

    fn update_made(&mut self, mut w: Workshop, input: &InputState, mouse: (f32, f32)) -> MenuAction {
        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        let rows = w.rows();
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            w.selected = (w.selected + rows - 1) % rows;
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            w.selected = (w.selected + 1) % rows;
        }
        let (left, right) = (pressed(KeyCode::ArrowLeft, KeyCode::KeyA), pressed(KeyCode::ArrowRight, KeyCode::KeyD));
        if left || right {
            w.turn(left);
        }
        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);
        let over = (0..rows).find(|&i| {
            let (x, y, bw, bh) = Self::button_rect(i);
            mouse.0 >= x && mouse.0 <= x + bw && mouse.1 >= y && mouse.1 <= y + bh
        });
        if let Some(row) = over.filter(|_| input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed) {
            w.selected = row;
            confirmed |= input.left_just_pressed;
        }
        self.workshop = Some(w);
        if confirmed { self.choose_made(w) } else { MenuAction::None }
    }

    fn update_enemies(&mut self, mut row: usize, input: &InputState, mouse: (f32, f32)) {
        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            row = (row + Threat::ROWS - 1) % Threat::ROWS;
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            row = (row + 1) % Threat::ROWS;
        }
        let (left, right) = (pressed(KeyCode::ArrowLeft, KeyCode::KeyA), pressed(KeyCode::ArrowRight, KeyCode::KeyD));
        if left || right {
            self.threat.turn(row, right);
        }
        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);
        let over = (0..Threat::ROWS).find(|&i| {
            let (x, y, w, h) = Self::button_rect(i);
            mouse.0 >= x && mouse.0 <= x + w && mouse.1 >= y && mouse.1 <= y + h
        });
        if let Some(k) = over.filter(|_| input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed) {
            row = k;
            confirmed |= input.left_just_pressed;
        }
        self.enemies = Some(row).filter(|_| !(confirmed && row + 1 == Threat::ROWS));
        if confirmed && self.enemies.is_some() {
            self.threat.press(row);
        }
    }

    fn choose_map(&mut self, list: MapList) -> MenuAction {
        match MapId::ALL.get(list.selected) {
            Some(&map) => {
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
        let count = MAP_COUNT + 1;
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            list.selected = (list.selected + count - 1) % count;
            list.show();
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            list.selected = (list.selected + 1) % count;
            list.show();
        }

        let (mx, my) = mouse;
        let inside = |(x, y, w, h): (f32, f32, f32, f32)| mx >= x && mx <= x + w && my >= y && my <= y + h;
        let top = list.top;
        list.turned -= input.scroll_delta;
        let rows = list.turned.trunc();
        list.turned -= rows;
        list.top = (list.top as f32 + rows).clamp(0.0, LAST_TOP as f32) as usize;
        // The bar: it goes where the mouse takes it
        list.held = input.left_down && (list.held || input.left_just_pressed && inside((BAR_X - 0.004, BTN_START_Y, BAR_W + 0.008, BAR_H)));
        if list.held {
            let thumb = BAR_H * MAP_ROWS as f32 / MAP_COUNT as f32;
            let along = (my - BTN_START_Y - thumb * 0.5) / (BAR_H - thumb);
            list.top = (along.clamp(0.0, 1.0) * LAST_TOP as f32).round() as usize;
        }
        let scrolled = list.top != top;
        if scrolled && list.selected < MAP_COUNT {
            list.selected = list.selected.clamp(list.top, list.top + MAP_ROWS - 1);
        }

        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);
        if let Some(row) = (0..ITEM_COUNT).find(|&i| !list.held && inside(Self::button_rect(i))) {
            if input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed || scrolled {
                list.selected = list.at_row(row);
            }
            confirmed |= input.left_just_pressed;
        }
        self.maps = Some(list);
        if confirmed { self.choose_map(list) } else { MenuAction::None }
    }

    #[inline]
    fn button_rect(index: usize) -> (f32, f32, f32, f32) {
        (BTN_X, BTN_START_Y + index as f32 * BTN_STEP_Y, BTN_W, BTN_H)
    }

    #[inline]
    fn activate(&mut self, index: usize) -> MenuAction {
        match index {
            0 => {
                self.open = false;
                MenuAction::Resume
            }
            1 => {
                self.graphics.page = Some(Page::default());
                self.warning = "";
                MenuAction::None
            }
            TEXTURES_INDEX => {
                self.hd_textures = !self.hd_textures;
                MenuAction::None
            }
            INDOORS_INDEX => {
                self.shoulder_indoors = !self.shoulder_indoors;
                MenuAction::None
            }
            ASSIST_INDEX => MenuAction::CycleAssist { forward: true },
            TIME_INDEX => {
                self.time_of_day = self.time_of_day.next();
                MenuAction::None
            }
            SOUND_INDEX => {
                self.muted = !self.muted;
                MenuAction::None
            }
            THREAT_INDEX => {
                self.enemies = Some(0);
                self.warning = "";
                MenuAction::None
            }
            MAP_INDEX => {
                self.maps = Some(MapList::new(self.map_id));
                self.warning = "";
                MenuAction::None
            }
            MADE_INDEX => {
                self.workshop = Some(Workshop::default());
                self.warning = "";
                MenuAction::None
            }
            LABS_INDEX => {
                self.map_id = if self.map_id == MapId::PhysicsLab { MapId::WaterLab } else { MapId::PhysicsLab };
                self.open = false;
                MenuAction::ChangeMap(self.map_id)
            }
            EDITOR_INDEX => MenuAction::ToggleEditor,
            RESTART_INDEX => {
                self.open = false;
                MenuAction::Restart
            }
            EXIT_INDEX => MenuAction::Exit,
            _ => MenuAction::None,
        }
    }

    fn item_label(&self, index: usize, cpu_assist: CpuAssist) -> &'static str {
        match index {
            0 => "RESUME GAME",
            1 => match self.graphics.level() {
                Level::Toaster => "GRAPHICS: TOASTER  (ENTER: ALL)",
                Level::Classic => "GRAPHICS: PHOTOREAL  (ENTER: ALL)",
                Level::Low => "GRAPHICS: LOW  (ENTER: ALL)",
                Level::Medium => "GRAPHICS: MEDIUM  (ENTER: ALL)",
                Level::High => "GRAPHICS: HIGH  (ENTER: ALL)",
                Level::Ultra => "GRAPHICS: ULTRA  (ENTER: ALL)",
                Level::Maximum => "GRAPHICS: MAXIMUM  (ENTER: ALL)",
                Level::Custom => "GRAPHICS: CUSTOM  (ENTER: ALL)",
            },
            TEXTURES_INDEX => {
                if self.hd_textures {
                    "TEXTURES: HD PACK (CC0)"
                } else {
                    "TEXTURES: DEFAULT (PROCEDURAL)"
                }
            }
            ASSIST_INDEX => match cpu_assist {
                CpuAssist::Off => "CPU ASSIST: OFF",
                CpuAssist::Auto => "CPU ASSIST: AUTO",
                CpuAssist::On => "CPU ASSIST: ON",
            },
            INDOORS_INDEX if self.shoulder_indoors => "VIEW INDOORS: OVER THE SHOULDER",
            INDOORS_INDEX => "VIEW INDOORS: FROM ABOVE",
            TIME_INDEX => match self.time_of_day {
                TimeOfDay::Day => "TIME OF DAY: DAY",
                TimeOfDay::Sunset => "TIME OF DAY: SUNSET",
                TimeOfDay::Night => "TIME OF DAY: NIGHT",
            },
            SOUND_INDEX if self.muted => "SOUND: OFF  (ENTER: ON)",
            SOUND_INDEX => [
                "SOUND: 0%",
                "SOUND: 10%  (ENTER: OFF)",
                "SOUND: 20%  (ENTER: OFF)",
                "SOUND: 30%  (ENTER: OFF)",
                "SOUND: 40%  (ENTER: OFF)",
                "SOUND: 50%  (ENTER: OFF)",
                "SOUND: 60%  (ENTER: OFF)",
                "SOUND: 70%  (ENTER: OFF)",
                "SOUND: 80%  (ENTER: OFF)",
                "SOUND: 90%  (ENTER: OFF)",
                "SOUND: 100%  (ENTER: OFF)",
            ][self.volume.min(MAX_VOLUME) as usize],
            THREAT_INDEX => "ENEMIES: SENSES AND INFECTION",
            MAP_INDEX => "SELECT MAP",
            MADE_INDEX => "MY MAPS: CREATE AND PLAY",
            LABS_INDEX => match self.map_id {
                MapId::PhysicsLab => "LABS: PHYSICS  (NEXT: WATER)",
                MapId::WaterLab => "LABS: WATER  (NEXT: PHYSICS)",
                _ => "LABS: PHYSICS AND WATER",
            },
            EDITOR_INDEX if self.editing => "EXIT EDITOR",
            EDITOR_INDEX if self.map_id.is_big_city() => "MAP EDITOR: NOT IN BIG CITY",
            EDITOR_INDEX if self.map_id == MapId::HiveWorld => "MAP EDITOR: NOT ON HIVE WORLD",
            EDITOR_INDEX if self.map_id.has_works() => "MAP EDITOR: HERE YOU BUILD WITH K",
            EDITOR_INDEX => "MAP EDITOR",
            RESTART_INDEX if matches!(self.map_id, MapId::Fortress | MapId::Normandy) => "RESTART MISSION  (CINEMATIC)",
            RESTART_INDEX => "RESTART BATTLE",
            EXIT_INDEX => "EXIT GAME",
            _ => "",
        }
    }

    pub fn update(&mut self, input: &InputState, screen_w: f32, screen_h: f32) -> MenuAction {
        if !self.open {
            return MenuAction::None;
        }

        let mouse = (input.mouse_pos.x / screen_w.max(1.0), input.mouse_pos.y / screen_h.max(1.0));
        if let Some(list) = self.maps {
            return self.update_maps(list, input, mouse);
        }
        if let Some(w) = self.workshop {
            return self.update_made(w, input, mouse);
        }
        if self.graphics.page.is_some() {
            self.graphics.update(input, mouse);
            return MenuAction::None;
        }
        if let Some(row) = self.enemies {
            self.update_enemies(row, input, mouse);
            return MenuAction::None;
        }

        if input.is_key_just_pressed(KeyCode::KeyM) { self.music_on = !self.music_on; }

        // Keyboard vertical navigation
        if input.is_key_just_pressed(KeyCode::ArrowUp) || input.is_key_just_pressed(KeyCode::KeyW) {
            self.selected = (self.selected + ITEM_COUNT - 1) % ITEM_COUNT;
        }
        if input.is_key_just_pressed(KeyCode::ArrowDown) || input.is_key_just_pressed(KeyCode::KeyS)
        {
            self.selected = (self.selected + 1) % ITEM_COUNT;
        }

        // Keyboard horizontal option cycling
        let left =
            input.is_key_just_pressed(KeyCode::ArrowLeft) || input.is_key_just_pressed(KeyCode::KeyA);
        let right = input.is_key_just_pressed(KeyCode::ArrowRight)
            || input.is_key_just_pressed(KeyCode::KeyD);
        if left || right {
            match self.selected {
                1 => self.graphics.step(right),
                TEXTURES_INDEX => self.hd_textures = !self.hd_textures,
                INDOORS_INDEX => self.shoulder_indoors = !self.shoulder_indoors,
                ASSIST_INDEX => return MenuAction::CycleAssist { forward: right },
                TIME_INDEX => {
                    self.time_of_day = if left {
                        self.time_of_day.prev()
                    } else {
                        self.time_of_day.next()
                    };
                }
                SOUND_INDEX => self.change_volume(right),
                _ => {}
            }
        }

        // Keyboard confirm
        if input.is_key_just_pressed(KeyCode::Enter) || input.is_key_just_pressed(KeyCode::Space) {
            return self.activate(self.selected);
        }

        // Mouse hover & click navigation
        let (mx, my) = mouse;
        let mouse_moved = input.mouse_delta.length_squared() > 0.0;

        for i in 0..ITEM_COUNT {
            let (bx, by, bw, bh) = Self::button_rect(i);
            if mx >= bx && mx <= bx + bw && my >= by && my <= by + bh {
                if mouse_moved || input.left_just_pressed {
                    self.selected = i;
                }
                if input.left_just_pressed {
                    return self.activate(i);
                }
                break;
            }
        }

        MenuAction::None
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

        // Palette (olive / tactical amber / crisp dark steel)
        let backdrop = [0.03, 0.04, 0.05, 0.68];
        let panel_bg = [0.07, 0.08, 0.07, 0.94];
        let panel_inner = [0.09, 0.10, 0.09, 0.92];
        let border_olive = [0.46, 0.49, 0.30, 0.95];
        let accent_amber = [0.95, 0.68, 0.22, 1.0];
        let accent_red = [0.88, 0.26, 0.22, 1.0];
        let divider = [0.38, 0.40, 0.28, 0.65];

        // Fullscreen translucent backdrop over the paused 3D scene
        renderer.submit_hud_rect(0.0, 0.0, 1.0, 1.0, backdrop);

        // Main panel frame + subtle border
        let border_x = 0.0028;
        let border_y = 0.0048;
        renderer.submit_hud_rect(
            PANEL_X - border_x,
            PANEL_Y - border_y,
            PANEL_W + border_x * 2.0,
            PANEL_H + border_y * 2.0,
            border_olive,
        );
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, PANEL_H, panel_bg);
        // Subtle recessed inner band for title header
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, 0.100, panel_inner);
        // Top amber accent strip
        renderer.submit_hud_rect(PANEL_X, PANEL_Y, PANEL_W, 0.006, accent_amber);

        // Corner tactical brackets
        let corner_w = 0.018;
        let corner_h = 0.030;
        let ct_x = 0.003;
        let ct_y = 0.005;
        let right = PANEL_X + PANEL_W;
        let bottom = PANEL_Y + PANEL_H;
        // Top-left
        renderer.submit_hud_rect(PANEL_X - border_x, PANEL_Y - border_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, PANEL_Y - border_y, ct_x, corner_h, accent_amber);
        // Top-right
        renderer.submit_hud_rect(right + border_x - corner_w, PANEL_Y - border_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(right + border_x - ct_x, PANEL_Y - border_y, ct_x, corner_h, accent_amber);
        // Bottom-left
        renderer.submit_hud_rect(PANEL_X - border_x, bottom + border_y - ct_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(PANEL_X - border_x, bottom + border_y - corner_h, ct_x, corner_h, accent_amber);
        // Bottom-right
        renderer.submit_hud_rect(right + border_x - corner_w, bottom + border_y - ct_y, corner_w, ct_y, accent_amber);
        renderer.submit_hud_rect(right + border_x - ct_x, bottom + border_y - corner_h, ct_x, corner_h, accent_amber);

        // Title & subtitle
        draw_text_centered(
            renderer,
            "WIEL RTS",
            0.5,
            0.112,
            0.0155,
            0.038,
            accent_amber,
        );
        draw_text_centered(
            renderer,
            if self.maps.is_some() { "SELECT MAP" } else if self.workshop.is_some() { "MY MAPS" } else if self.enemies.is_some() { "ENEMIES" } else { "PAUSE & GRAPHICS SETTINGS" },
            0.5,
            0.162,
            0.0080,
            0.019,
            [0.74, 0.77, 0.64, 0.95],
        );

        // Header divider
        renderer.submit_hud_rect(PANEL_X + 0.03, 0.198, PANEL_W - 0.06, 0.003, divider);

        // Interactive tactical buttons
        let btn_char_w = 0.0080;
        let btn_char_h = 0.0205;
        let page = self.workshop.is_some() || self.enemies.is_some();
        for i in 0..self.workshop.map_or(if self.enemies.is_some() { Threat::ROWS } else { ITEM_COUNT }, |w| w.rows()) {
            let (bx, by, bw, bh) = Self::button_rect(i);
            let place = self.maps.map(|m| (m, m.at_row(i)));
            let is_selected = self.workshop.map(|w| w.selected).or(self.enemies).map_or(place.map_or(i == self.selected, |(m, k)| k == m.selected), |k| k == i);
            let is_exit = i == EXIT_INDEX && place.is_none() && !page;

            let bg = if is_selected {
                if is_exit {
                    [0.34, 0.11, 0.10, 0.96]
                } else {
                    [0.24, 0.25, 0.14, 0.96]
                }
            } else if is_exit {
                [0.14, 0.08, 0.08, 0.85]
            } else {
                [0.11, 0.12, 0.10, 0.86]
            };

            let edge = if is_selected {
                if is_exit { accent_red } else { accent_amber }
            } else if is_exit {
                [0.52, 0.20, 0.18, 0.75]
            } else {
                [0.34, 0.37, 0.24, 0.72]
            };

            let text_color = if is_selected {
                [0.98, 0.96, 0.88, 1.0]
            } else if is_exit {
                [0.92, 0.56, 0.52, 0.95]
            } else {
                [0.80, 0.82, 0.72, 0.92]
            };

            // Button outline + fill
            renderer.submit_hud_rect(bx - 0.0018, by - 0.0030, bw + 0.0036, bh + 0.0060, edge);
            renderer.submit_hud_rect(bx, by, bw, bh, bg);

            // Crisp side highlight bar when selected
            if is_selected {
                renderer.submit_hud_rect(bx, by, 0.007, bh, edge);
                renderer.submit_hud_rect(bx + bw - 0.007, by, 0.007, bh, edge);
            } else if is_exit {
                renderer.submit_hud_rect(bx, by, 0.004, bh, accent_red);
            }

            let map = place.and_then(|(_, k)| MapId::ALL.get(k));
            let mut text = StackText::<64>::new();
            if let Some(w) = self.workshop {
                w.label(i, &self.made, &self.names, &mut text);
            } else if self.enemies.is_some() {
                self.threat.label(i, &mut text);
            }
            let label = match (place, map) {
                _ if page => text.as_str(),
                (_, Some(m)) => m.label(),
                (Some(_), None) => "BACK",
                _ => self.item_label(i, cpu_assist),
            };
            // The map that is loaded, at the right of the button
            let listed = self.workshop.map(|w| w.slot.is_none() && self.made_here == Some(i));
            let tag = match map {
                _ if listed == Some(true) => "HERE",
                _ if listed.is_some() => "",
                Some(&m) if m == self.map_id => "HERE",
                None if i == MAP_INDEX && !page => self.map_id.label(),
                _ => "",
            };
            let tag_w = measure_width(tag, 0.0062);
            draw_text(renderer, tag, bx + bw - 0.016 - tag_w, by + (bh - 0.016) * 0.5, 0.0062, 0.016, [0.64, 0.88, 0.44, 0.96]);
            let text_y = by + (bh - btn_char_h) * 0.5;
            draw_text_centered(renderer, label, 0.5, text_y, btn_char_w, btn_char_h, text_color);

            if is_selected {
                let half_w = measure_width(label, btn_char_w) * 0.5;
                let pad = btn_char_w * 1.6;
                draw_text_centered(
                    renderer,
                    ">",
                    0.5 - half_w - pad,
                    text_y,
                    btn_char_w,
                    btn_char_h,
                    edge,
                );
                draw_text_centered(
                    renderer,
                    "<",
                    0.5 + half_w + pad,
                    text_y,
                    btn_char_w,
                    btn_char_h,
                    edge,
                );
            }
        }

        if let Some(m) = self.maps {
            let size = BAR_H / MAP_COUNT as f32;
            renderer.submit_hud_rect(BAR_X, BTN_START_Y, BAR_W, BAR_H, [0.11, 0.12, 0.10, 0.90]);
            let color = if m.held { accent_amber } else { border_olive };
            renderer.submit_hud_rect(BAR_X, BTN_START_Y + m.top as f32 * size, BAR_W, MAP_ROWS as f32 * size, color);
        }

        // Footer divider
        renderer.submit_hud_rect(PANEL_X + 0.03, 0.772, PANEL_W - 0.06, 0.003, divider);

        // Live hint explaining active graphics mode
        let (mode_hint, mode_color) = match self.graphics.level() {
            Level::Toaster => ("OPTIMAL BARE-METAL FORWARD RENDERER", [0.64, 0.88, 0.44, 0.96]),
            Level::Classic => ("PBR + PARALLAX + HDR BLOOM", [0.96, 0.68, 0.28, 0.96]),
            _ => ("NEW LIGHT + OCCLUSION + REFLECTIONS", [0.96, 0.68, 0.28, 0.96]),
        };
        let (mode_hint, mode_color) = if self.enemies.is_some() { ("SENSES MATTER IN STEALTH (U) AND TO THE STALKER", [0.64, 0.88, 0.44, 0.96]) } else { (mode_hint, mode_color) };
        let mode_hint = if self.selected == SOUND_INDEX && !page && self.maps.is_none() {
            if self.music_on { "MUSIC ON    M TO MUTE MUSIC" } else { "MUSIC OFF    M TO PLAY MUSIC" }
        } else { mode_hint };
        let (mode_hint, mode_color) = if self.warning.is_empty() { (mode_hint, mode_color) } else { (self.warning, accent_red) };
        draw_text_centered(renderer, mode_hint, 0.5, 0.810, 0.0074, 0.0185, mode_color);

        // Bottom control hint
        draw_text_centered(
            renderer,
            if self.maps.is_some() { "ESC BACK  -  WHEEL/ARROWS SCROLL  -  ENTER PLAY" } else if page { "ESC BACK  -  LEFT/RIGHT CHANGE  -  ENTER CONFIRM" } else { "ESC RESUME  -  ARROWS/MOUSE SELECT  -  ENTER CONFIRM" },
            0.5,
            0.858,
            0.0068,
            0.017,
            [0.62, 0.64, 0.56, 0.90],
        );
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

    #[cfg(feature = "cpu-assist")]
    #[test]
    fn cpu_assist_cycles_both_ways_without_closing_the_menu() {
        let mut menu = PauseMenu::new();
        menu.toggle();
        menu.selected = ASSIST_INDEX;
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
        let mut menu = PauseMenu::new();
        menu.toggle();
        menu.selected = MAP_INDEX;
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::None);
        assert!(menu.open && menu.maps.is_some());
        menu
    }

    #[test]
    fn every_map_is_in_the_list_and_the_arrows_reach_it() {
        for (k, &map) in MapId::ALL.iter().enumerate() {
            // Without gaps nor repeated ones: none was left out of the ring
            assert_eq!(map as usize, MapId::ALL.iter().filter(|&&m| (m as usize) < map as usize).count());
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
    fn the_wheel_and_the_bar_reach_the_last_map() {
        let last_row = 1000.0 * (BTN_START_Y + (MAP_ROWS - 1) as f32 * BTN_STEP_Y + BTN_H * 0.5);
        let click = |menu: &mut PauseMenu, input: &mut InputState| {
            input.handle_cursor_moved(500.0, last_row);
            input.handle_mouse_button(winit::event::MouseButton::Left, true);
            frame(menu, input)
        };
        let (mut menu, mut input) = (open_list(), InputState::default());
        for _ in 0..40 {
            input.handle_scroll(-0.5);
            assert_eq!(frame(&mut menu, &mut input), MenuAction::None);
        }
        assert_eq!(click(&mut menu, &mut input), MenuAction::ChangeMap(MapId::WaterLab));

        let (mut menu, mut input) = (open_list(), InputState::default());
        input.handle_cursor_moved(1000.0 * (BAR_X + BAR_W * 0.5), 1000.0 * (BTN_START_Y + 0.01));
        input.handle_mouse_button(winit::event::MouseButton::Left, true);
        frame(&mut menu, &mut input);
        input.handle_cursor_moved(500.0, 990.0);
        assert_eq!(frame(&mut menu, &mut input), MenuAction::None);
        assert_eq!(menu.maps.unwrap().top, LAST_TOP);
        input.handle_mouse_button(winit::event::MouseButton::Left, false);
        frame(&mut menu, &mut input);
        assert_eq!(click(&mut menu, &mut input), MenuAction::ChangeMap(MapId::WaterLab));
    }

    #[test]
    fn a_new_map_is_chosen_and_a_saved_one_is_played_or_replaced() {
        let mut menu = PauseMenu::new();
        menu.toggle();
        menu.selected = MADE_INDEX;
        key(&mut menu, KeyCode::Enter);
        key(&mut menu, KeyCode::ArrowDown);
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

        menu.made[1] = Some(wanted);
        menu.workshop = None;
        menu.toggle();
        menu.workshop = Some(Workshop { selected: 1, ..Default::default() });
        key(&mut menu, KeyCode::Enter);
        // Escape goes back page by page
        menu.toggle();
        assert_eq!(menu.workshop, Some(Workshop { selected: 1, ..Default::default() }));
        key(&mut menu, KeyCode::Enter);
        assert_eq!(key(&mut menu, KeyCode::Enter), MenuAction::PlayMade(1));
        for w in [Workshop::default(), Workshop { slot: Some(0), ..Default::default() }, Workshop { slot: Some(0), draft: Some(first), selected: 0 }] {
            assert!(w.rows() <= ITEM_COUNT);
        }
    }

    #[test]
    fn the_senses_of_the_enemies_are_set_from_their_page() {
        let mut menu = PauseMenu::new();
        menu.toggle();
        menu.selected = THREAT_INDEX;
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
        assert!(menu.open && menu.enemies.is_none());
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
}
