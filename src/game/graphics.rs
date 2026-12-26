//! Graphics settings: the presets, the page `Esc` -> `GRAPHICS` with every setting, and the file
//! that keeps them.

use std::fmt::Write;
use std::path::PathBuf;

use winit::keyboard::KeyCode;

use wiel_engine::font::{draw_text, draw_text_centered, measure_width, StackText};
use wiel_engine::input::InputState;
use wiel_engine::quality::{Quality, Tonemap};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::GraphicsMode;

use crate::game::ids::MapId;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Level {
    Toaster,
    /// The plain PHOTOREAL.
    Classic,
    Low,
    Medium,
    High,
    Ultra,
    Maximum,
    /// Any of the others after changing a setting.
    Custom,
}

impl Level {
    /// The ones that can be chosen.
    pub const ALL: [Self; 7] = [Self::Toaster, Self::Classic, Self::Low, Self::Medium, Self::High, Self::Ultra, Self::Maximum];

    pub fn name(self) -> &'static str {
        match self {
            Self::Toaster => "toaster",
            Self::Classic => "photoreal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
            Self::Maximum => "maximum",
            Self::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Toaster => "TOASTER (FASTEST)",
            Self::Classic => "PHOTOREAL (CLASSIC)",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Ultra => "ULTRA",
            Self::Maximum => "MAXIMUM",
            Self::Custom => "CUSTOM",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "max" => Some(Self::Maximum),
            "classic" => Some(Self::Classic),
            _ => Self::ALL.into_iter().chain([Self::Custom]).find(|l| l.name() == name),
        }
    }

    fn quality(self) -> Option<Quality> {
        match self {
            Self::Toaster | Self::Classic => Some(Quality::default()),
            Self::Low => Some(Quality::low()),
            Self::Medium => Some(Quality::medium()),
            Self::High => Some(Quality::high()),
            Self::Ultra => Some(Quality::ultra()),
            Self::Maximum => Some(Quality::maximum()),
            Self::Custom => None,
        }
    }
}

/// How a value reads on the screen.
#[derive(Copy, Clone)]
enum Unit {
    Percent,
    Switch,
    Meters,
    Number,
    Times,
    /// Frames per second, off at 0.
    Rate,
    Names(&'static [&'static str]),
}

struct Setting {
    /// In the file and in the console.
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    /// What it costs the GPU, from 0 to 3.
    cost: u8,
    unit: Unit,
    values: &'static [f32],
    get: fn(&Graphics) -> f32,
    set: fn(&mut Graphics, f32),
}

macro_rules! setting {
    ($key:literal, $label:literal, $cost:literal, $unit:expr, $values:expr, $field:ident: $ty:ty, $hint:literal) => {
        Setting { key: $key, label: $label, hint: $hint, cost: $cost, unit: $unit, values: &$values, get: |q| q.quality.$field as f32, set: |q, v| q.quality.$field = v as $ty }
    };
    ($key:literal, $label:literal, $cost:literal, $field:ident, $hint:literal) => {
        Setting { key: $key, label: $label, hint: $hint, cost: $cost, unit: Unit::Switch, values: &[0.0, 1.0], get: |q| q.quality.$field as u32 as f32, set: |q, v| q.quality.$field = v > 0.5 }
    };
}

const OFF_TO_MOST: Unit = Unit::Names(&["OFF", "LOW", "MEDIUM", "HIGH", "MAXIMUM"]);

/// Rows of the page, after the preset.
static SETTINGS: [Setting; 31] = [
    setting!("scale", "RENDER SCALE", 3, Unit::Percent, [0.5, 0.6, 0.7, 0.75, 0.85, 1.0], render_scale: f32, "PIXELS DRAWN. SMOOTH EDGES REBUILDS WHAT IS LEFT OUT"),
    setting!("fps", "HOLD FRAME RATE", 0, Unit::Rate, [0.0, 30.0, 45.0, 60.0, 90.0, 120.0], target_fps: f32, "LOWERS THE RESOLUTION BY ITSELF WHEN THE GPU FALLS BEHIND"),
    setting!("taa", "SMOOTH EDGES (TAA)", 1, taa, "JOINS SEVERAL FRAMES: NO JAGGED EDGES NOR FLICKER"),
    setting!("sharpen", "SHARPEN", 0, Unit::Percent, [0.0, 0.2, 0.35, 0.4, 0.5, 0.6, 0.8, 1.0], sharpen: f32, "BRINGS OUT FINE DETAIL AFTER SMOOTHING"),
    setting!("shadows", "SHADOW RESOLUTION", 1, Unit::Number, [1024.0, 2048.0, 4096.0], shadow_size: u32, "TEXELS OF THE SHADOWS AROUND YOU"),
    setting!("softness", "SHADOW EDGES", 2, Unit::Names(&["SIMPLE", "SMOOTH", "SOFT"]), [0.0, 1.0, 2.0], shadow_filter: u32, "SOFT: THEY BLUR AWAY FROM WHAT CASTS THEM"),
    setting!("farshadows", "DISTANT SHADOWS", 1, far_shadows, "SHADOWS OF EVERYTHING STILL UP TO 170 M"),
    setting!("contact", "CONTACT SHADOWS", 1, contact_shadows, "SMALL SHADOWS WHERE THINGS TOUCH THE GROUND"),
    setting!("ao", "AMBIENT OCCLUSION", 2, OFF_TO_MOST, [0.0, 6.0, 9.0, 14.0, 24.0], ao_taps: u32, "DARKENS CORNERS AND CREVICES"),
    setting!("reflections", "REFLECTIONS", 2, OFF_TO_MOST, [0.0, 8.0, 14.0, 24.0, 40.0], reflections: u32, "THE SCENE ON WATER - METAL AND WET GROUND"),
    setting!("skylight", "LIGHT FROM THE SKY", 1, environment, "THE SKY AND ITS CLOUDS LIGHT AND REFLECT ON THINGS"),
    setting!("wet", "WET GROUND", 1, wet_surfaces, "PUDDLES WHERE IT RAINS AND ON SOME MAPS"),
    setting!("shafts", "LIGHT SHAFTS", 2, OFF_TO_MOST, [0.0, 8.0, 12.0, 18.0, 24.0], light_shafts: u32, "SUNLIGHT SEEN THROUGH THE AIR"),
    setting!("haze", "ATMOSPHERE", 0, height_fog, "HAZE NEAR THE GROUND AND DISTANCE WITH THE COLOR OF THE SKY"),
    setting!("clouds", "CLOUD SHADOWS", 0, cloud_shadows, "SHADOWS OF CLOUDS THAT DRIFT OVER THE LAND"),
    setting!("bloom", "BLOOM", 1, Unit::Names(&["OFF", "LOW", "MEDIUM", "HIGH"]), [0.0, 4.0, 5.0, 6.0], bloom_levels: u32, "GLOW AROUND BRIGHT LIGHTS"),
    setting!("relief", "SURFACE RELIEF", 2, parallax, "DEPTH ON THE GROUND AND THE WALLS NEAR YOU"),
    setting!("aniso", "TEXTURE FILTER", 1, Unit::Times, [1.0, 2.0, 4.0, 8.0, 16.0], anisotropy: u16, "SHARP GROUND WHEN SEEN AT AN ANGLE"),
    setting!("detail", "SURFACE DETAIL", 1, surface_detail, "GRAIN UP CLOSE AND GROUND THAT DOES NOT REPEAT FROM AFAR"),
    setting!("full", "FULL QUALITY DISTANCE", 3, Unit::Meters, [10.0, 18.0, 28.0, 45.0, 80.0, 140.0, 1000.0], detail_distance: f32, "BEYOND IT AND FROM THE COMMAND VIEW A LIGHTER SHADER TAKES OVER"),
    setting!("draw", "DRAW DISTANCE", 2, Unit::Percent, [0.5, 0.8, 1.0, 1.25, 1.6, 2.0, 2.5], draw_distance: f32, "HOW FAR SMALL THINGS ARE DRAWN. ENEMIES ALWAYS ARE"),
    setting!("mesh", "MODEL DETAIL", 1, Unit::Percent, [0.5, 0.7, 0.85, 1.0, 1.4, 2.0], mesh_detail: f32, "TRIANGLES OF THE MODELS IN THE DISTANCE"),
    Setting {
        key: "leaves", label: "DETAILED TREE LEAVES", cost: 3,
        unit: Unit::Names(&["OFF", "12 M", "20 M", "32 M"]), values: &[0.0, 12.0, 20.0, 32.0],
        hint: "DENSE LEAF CLUSTERS ON NEARBY JUNGLE TREES. OFF SAVES GPU TIME",
        get: |g| g.leaves, set: |g, v| g.leaves = if v < 6.0 { 0.0 } else if v < 16.0 { 12.0 } else if v < 26.0 { 20.0 } else { 32.0 },
    },
    setting!("grass", "GRASS DISTANCE", 2, Unit::Percent, [0.5, 0.8, 1.0, 1.25, 1.6, 2.2], foliage: f32, "HOW FAR GRASS AND PLANTS ARE DRAWN"),
    setting!("blur", "MOTION BLUR", 1, Unit::Percent, [0.0, 0.25, 0.4, 0.5, 0.75], motion_blur: f32, "TRAIL OF THE IMAGE WHEN THE CAMERA MOVES"),
    Setting {
        key: "curve",
        label: "TONE CURVE",
        hint: "ACES: CONTRAST. FILM: SOFT HIGHLIGHTS. NEUTRAL: TRUE COLORS",
        cost: 0,
        unit: Unit::Names(&["ACES", "FILM (AGX)", "NEUTRAL"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.quality.tonemap as u32 as f32,
        set: |q, v| {
            q.quality.tonemap = match v as u32 {
                0 => Tonemap::Aces,
                1 => Tonemap::Agx,
                _ => Tonemap::Neutral,
            }
        },
    },
    setting!("exposure", "EXPOSURE", 0, Unit::Percent, [0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.35, 1.5, 1.75], exposure: f32, "BRIGHTNESS OF THE IMAGE"),
    setting!("contrast", "CONTRAST", 0, Unit::Percent, [0.85, 0.9, 0.95, 1.0, 1.04, 1.08, 1.15, 1.25], contrast: f32, "DIFFERENCE BETWEEN LIGHT AND DARK"),
    setting!("color", "SATURATION", 0, Unit::Percent, [0.0, 0.5, 0.75, 0.9, 1.0, 1.06, 1.12, 1.25, 1.4], saturation: f32, "STRENGTH OF THE COLORS"),
    setting!("vignette", "VIGNETTE", 0, Unit::Percent, [0.0, 0.5, 1.0, 1.5, 2.0], vignette: f32, "DARKER CORNERS OF THE SCREEN"),
    setting!("grain", "FILM GRAIN", 0, Unit::Percent, [0.0, 0.25, 0.5, 1.0], grain: f32, "NOISE OF A FILM CAMERA"),
];

impl Setting {
    /// Place of the value closest to the current one.
    fn place(&self, q: &Graphics) -> usize {
        let now = (self.get)(q);
        let gap = |v: f32| (v - now).abs();
        (0..self.values.len()).min_by(|&a, &b| gap(self.values[a]).total_cmp(&gap(self.values[b]))).unwrap_or(0)
    }

    fn write(&self, q: &Graphics, out: &mut StackText<32>) {
        let v = (self.get)(q);
        let _ = match self.unit {
            Unit::Percent => write!(out, "{:.0}%", v * 100.0),
            Unit::Switch => write!(out, "{}", if v > 0.5 { "ON" } else { "OFF" }),
            Unit::Meters if v >= 1000.0 => write!(out, "EVERYTHING"),
            Unit::Meters => write!(out, "{v:.0} M"),
            Unit::Number => write!(out, "{v:.0}"),
            Unit::Times if v <= 1.0 => write!(out, "OFF"),
            Unit::Times => write!(out, "{v:.0}X"),
            Unit::Rate if v <= 0.0 => write!(out, "OFF"),
            Unit::Rate => write!(out, "{v:.0} FPS"),
            Unit::Names(names) => write!(out, "{}", names[self.place(q).min(names.len() - 1)]),
        };
    }
}

/// Preset, settings and BACK.
const ROWS: usize = SETTINGS.len() + 2;
const BACK: usize = ROWS - 1;
/// Rows on screen at once.
const SHOWN: usize = 17;

const X: f32 = 0.02;
const Y: f32 = 0.05;
const W: f32 = 0.43;
const H: f32 = 0.90;
const ROW_Y: f32 = 0.165;
const ROW_H: f32 = 0.036;
const VALUE_X: f32 = X + 0.225;
const VALUE_W: f32 = 0.165;

/// The page, while it is open. It leaves the right side of the screen free to see the changes.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Page {
    pub selected: usize,
    top: usize,
    scroll: f32,
    /// Shows the classic PHOTOREAL to compare.
    comparing: bool,
}

impl Page {
    fn show(&mut self) {
        self.top = self.top.clamp((self.selected + 1).saturating_sub(SHOWN), self.selected.min(ROWS - SHOWN));
    }
}

#[derive(Clone, Debug)]
pub struct Graphics {
    level: Level,
    quality: Quality,
    pub leaves: f32,
    /// Counts the changes, for the click and to know what is not saved.
    pub changes: u32,
    saved: u32,
    pub page: Option<Page>,
    /// Where the settings are kept. `None` in tests and scripts.
    pub file: Option<PathBuf>,
    /// Smoothed time of a frame in milliseconds.
    frame_ms: f32,
    last: Option<std::time::Instant>,
}

impl Default for Graphics {
    fn default() -> Self {
        Self { level: Level::Toaster, quality: Quality::default(), leaves: 0.0, changes: 0, saved: 0, page: None, file: None, frame_ms: 0.0, last: None }
    }
}

impl Graphics {
    pub fn level(&self) -> Level {
        self.level
    }

    pub fn quality(&self) -> &Quality {
        &self.quality
    }

    pub fn mode(&self) -> GraphicsMode {
        if self.level == Level::Toaster { GraphicsMode::Toaster } else { GraphicsMode::Photoreal }
    }

    pub fn choose(&mut self, level: Level) {
        if let Some(q) = level.quality() {
            // The rate to hold belongs to the screen and not to the look.
            let target_fps = if q.advanced { self.quality.target_fps } else { 0.0 };
            self.quality = Quality { target_fps, ..q };
            self.leaves = 0.0;
        }
        self.level = level;
        self.changes += 1;
    }

    /// Next preset, or the one before.
    pub fn step(&mut self, forward: bool) {
        let n = Level::ALL.len();
        let next = match Level::ALL.iter().position(|&l| l == self.level) {
            Some(i) => (i + if forward { 1 } else { n - 1 }) % n,
            None => Level::ALL.iter().position(|&l| l == Level::High).unwrap_or(0),
        };
        self.choose(Level::ALL[next]);
    }

    /// Changes one setting. The plain modes have none, so they become the closest preset that does.
    fn touch(&mut self) {
        if !self.quality.advanced {
            self.quality = if self.level == Level::Toaster { Quality::low() } else { Quality::high() };
        }
        self.level = Level::Custom;
        self.changes += 1;
    }

    fn turn(&mut self, setting: usize, up: bool, around: bool) {
        self.touch();
        let s = &SETTINGS[setting];
        let (i, n) = (s.place(self), s.values.len());
        let next = match (up, around) {
            (true, true) => (i + 1) % n,
            (true, false) => (i + 1).min(n - 1),
            _ => i.saturating_sub(1),
        };
        (s.set)(self, s.values[next]);
    }

    /// Sets one by its name in the file. `false` if there is no such setting.
    pub fn set(&mut self, key: &str, value: f32) -> bool {
        let Some(s) = SETTINGS.iter().find(|s| s.key == key).filter(|_| value.is_finite()) else { return false };
        self.touch();
        let (low, high) = (s.values[0], s.values[s.values.len() - 1]);
        (s.set)(self, value.clamp(low, high));
        true
    }

    /// The settings as they are kept in the file.
    pub fn text(&self) -> String {
        let mut out = format!("level {}\n", self.level.name());
        if self.level == Level::Custom {
            for s in &SETTINGS {
                let _ = writeln!(out, "{} {}", s.key, (s.get)(self));
            }
        } else if self.quality.target_fps > 0.0 {
            let _ = writeln!(out, "fps {}", self.quality.target_fps);
        }
        out
    }

    /// Reads what `text` writes. Lines that it does not know are left out.
    pub fn read(&mut self, text: &str) {
        let mut level = Level::Toaster;
        for (key, value) in text.lines().filter_map(|l| l.trim().split_once(' ')) {
            if key == "level" {
                level = Level::from_name(value.trim()).unwrap_or(level);
                self.choose(if level == Level::Custom { Level::High } else { level });
            } else if let Ok(v) = value.trim().parse() {
                if key == "fps" && level != Level::Custom {
                    self.quality.target_fps = if self.quality.advanced { f32::clamp(v, 0.0, 240.0) } else { 0.0 };
                } else {
                    self.set(key, v);
                }
            }
        }
    }

    /// Uses `file` from now on, and reads it if it is there.
    pub fn load(&mut self, file: PathBuf) {
        if let Ok(text) = std::fs::read_to_string(&file) {
            self.read(&text);
        }
        self.file = Some(file);
        self.saved = self.changes;
    }

    /// Writes what has changed since the last time.
    pub fn save(&mut self) {
        if self.saved == self.changes {
            return;
        }
        self.saved = self.changes;
        if let Some(file) = &self.file {
            if let Err(e) = std::fs::write(file, self.text()) {
                eprintln!("[graphics] cannot write {}: {e}", file.display());
            }
        }
    }

    /// Hands the settings to the renderer. Returns the mode to draw with.
    pub fn apply(&mut self, renderer: &mut Renderer, map: MapId, rain: f32) -> GraphicsMode {
        let now = std::time::Instant::now();
        if let Some(last) = self.last.replace(now) {
            let ms = (now - last).as_secs_f32() * 1000.0;
            self.frame_ms += (ms - self.frame_ms) * if self.frame_ms == 0.0 { 1.0 } else { 0.06 };
        }
        renderer.time_gpu(self.page.is_some());
        renderer.set_wetness(wetness(map).max(rain));
        if self.page.is_some_and(|p| p.comparing) {
            renderer.set_quality(Quality::default());
            return GraphicsMode::Photoreal;
        }
        renderer.set_quality(self.quality);
        self.mode()
    }

    pub fn update(&mut self, input: &InputState, mouse: (f32, f32)) {
        let Some(mut page) = self.page else { return };
        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        page.comparing = input.is_key_down(KeyCode::KeyC);
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            page.selected = (page.selected + ROWS - 1) % ROWS;
            page.show();
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            page.selected = (page.selected + 1) % ROWS;
            page.show();
        }
        let top = page.top;
        page.scroll -= input.scroll_delta;
        let rows = page.scroll.trunc();
        page.scroll -= rows;
        page.top = (page.top as f32 + rows).clamp(0.0, (ROWS - SHOWN) as f32) as usize;

        let mut change = match (pressed(KeyCode::ArrowLeft, KeyCode::KeyA), pressed(KeyCode::ArrowRight, KeyCode::KeyD)) {
            (true, _) => Some((false, false)),
            (_, true) => Some((true, false)),
            _ => None,
        };
        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);
        let row = ((mouse.1 - ROW_Y) / ROW_H).floor();
        if (X..X + W).contains(&mouse.0) && row >= 0.0 && (row as usize) < SHOWN {
            if input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed || page.top != top {
                page.selected = page.top + row as usize;
            }
            if input.left_just_pressed {
                // The left end of the value goes back
                let back = (VALUE_X..VALUE_X + 0.03).contains(&mouse.0);
                if back && page.selected != BACK {
                    change = Some((false, false));
                } else {
                    confirmed = true;
                }
            }
        }
        if confirmed && page.selected == BACK {
            self.page = None;
            return;
        }
        if let Some((up, around)) = change.or(confirmed.then_some((true, true))) {
            match page.selected {
                0 => self.step(up),
                BACK => {}
                k => self.turn(k - 1, up, around),
            }
        }
        self.page = Some(page);
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let Some(page) = self.page else { return };
        const AMBER: [f32; 4] = [0.95, 0.68, 0.22, 1.0];
        const GREEN: [f32; 4] = [0.64, 0.88, 0.44, 0.96];
        const TEXT: [f32; 4] = [0.80, 0.82, 0.72, 0.95];
        const DIM: [f32; 4] = [0.62, 0.64, 0.56, 0.90];
        renderer.submit_hud_rect(X - 0.0028, Y - 0.0048, W + 0.0056, H + 0.0096, [0.46, 0.49, 0.30, 0.95]);
        renderer.submit_hud_rect(X, Y, W, H, [0.07, 0.08, 0.07, 0.95]);
        renderer.submit_hud_rect(X, Y, W, 0.006, AMBER);
        draw_text_centered(renderer, "GRAPHICS", X + W * 0.5, Y + 0.022, 0.0125, 0.032, AMBER);

        let mut line = StackText::<64>::new();
        let (w, h) = renderer.drawn_size();
        let _ = write!(line, "{:.0} FPS  {:.1} MS", 1000.0 / self.frame_ms.max(0.01), self.frame_ms);
        if let Some(t) = renderer.gpu_timer.as_ref().filter(|t| t.total_ms() > 0.0) {
            let _ = write!(line, "  GPU {:.1} MS", t.total_ms());
        }
        let _ = write!(line, "  {w}X{h}");
        draw_text_centered(renderer, line.as_str(), X + W * 0.5, Y + 0.070, 0.0066, 0.0165, GREEN);
        renderer.submit_hud_rect(X + 0.02, ROW_Y - 0.012, W - 0.04, 0.003, [0.38, 0.40, 0.28, 0.65]);

        for (i, row) in (page.top..page.top + SHOWN).enumerate() {
            let y = ROW_Y + i as f32 * ROW_H;
            let selected = row == page.selected;
            let ty = y + (ROW_H - 0.0165) * 0.5;
            if selected {
                renderer.submit_hud_rect(X + 0.006, y + 0.002, W - 0.022, ROW_H - 0.004, [0.24, 0.25, 0.14, 0.96]);
                renderer.submit_hud_rect(X + 0.006, y + 0.002, 0.004, ROW_H - 0.004, AMBER);
            }
            let color = if selected { [0.98, 0.96, 0.88, 1.0] } else { TEXT };
            if row == BACK {
                draw_text(renderer, "BACK", X + 0.018, ty, 0.0070, 0.0165, color);
                continue;
            }
            let setting = row.checked_sub(1).map(|k| &SETTINGS[k]);
            draw_text(renderer, setting.map_or("PRESET", |s| s.label), X + 0.018, ty, 0.0070, 0.0165, if row == 0 { AMBER } else { color });
            let mut value = StackText::<32>::new();
            match setting {
                None => {
                    let _ = write!(value, "{}", self.level.label());
                }
                // The plain modes have none of this
                Some(_) if !self.quality.advanced => {
                    let _ = write!(value, "-");
                }
                Some(s) => {
                    s.write(self, &mut value);
                    // Where the value is among the possible ones
                    let n = s.values.len();
                    let step = VALUE_W / n as f32;
                    for k in 0..n {
                        let on = k <= s.place(self);
                        renderer.submit_hud_rect(VALUE_X + k as f32 * step, y + ROW_H - 0.0065, step - 0.002, 0.0028, if on { AMBER } else { [0.30, 0.32, 0.24, 0.8] });
                    }
                }
            }
            draw_text_centered(renderer, value.as_str(), VALUE_X + VALUE_W * 0.5, ty - 0.002, 0.0066, 0.0160, color);
            if selected {
                draw_text(renderer, "<", VALUE_X + 0.002, ty - 0.002, 0.0070, 0.0160, AMBER);
                draw_text(renderer, ">", VALUE_X + VALUE_W - 0.009, ty - 0.002, 0.0070, 0.0160, AMBER);
            }
            for k in 0..setting.map_or(0, |s| s.cost) {
                renderer.submit_hud_rect(X + W - 0.036 + k as f32 * 0.006, y + ROW_H * 0.34, 0.0042, ROW_H * 0.32, [0.90, 0.62 - 0.18 * k as f32, 0.20, 0.95]);
            }
        }
        let bar = SHOWN as f32 * ROW_H;
        renderer.submit_hud_rect(X + W - 0.011, ROW_Y, 0.005, bar, [0.16, 0.17, 0.14, 0.9]);
        renderer.submit_hud_rect(X + W - 0.011, ROW_Y + bar * page.top as f32 / ROWS as f32, 0.005, bar * SHOWN as f32 / ROWS as f32, AMBER);

        renderer.submit_hud_rect(X + 0.02, 0.793, W - 0.04, 0.003, [0.38, 0.40, 0.28, 0.65]);
        let hint = match page.selected {
            0 => match self.level {
                Level::Toaster => "FOR VERY SLOW PCS",
                Level::Classic => "PHOTOREAL AS IT WAS - WITHOUT THE NEW EFFECTS",
                Level::Low => "NEW LIGHT AT 60% OF THE PIXELS. INTEGRATED GRAPHICS",
                Level::Medium => "ADDS OCCLUSION AND CONTACT SHADOWS",
                Level::High => "BALANCED: REFLECTIONS AND DISTANT SHADOWS",
                Level::Ultra => "EVERY EFFECT. DEDICATED GRAPHICS CARD",
                Level::Maximum => "NO LIMITS: POWERFUL CARDS AND CAPTURES",
                Level::Custom => "YOUR OWN SETTINGS",
            },
            BACK => "THE SETTINGS ARE SAVED",
            k => SETTINGS[k - 1].hint,
        };
        let size = 0.0062f32.min((W - 0.03) / measure_width(hint, 1.0).max(1.0));
        draw_text_centered(renderer, hint, X + W * 0.5, 0.815, size, 0.0165, if page.comparing { AMBER } else { GREEN });
        draw_text_centered(renderer, "BARS ON THE RIGHT: COST FOR THE GPU", X + W * 0.5, 0.855, 0.0058, 0.0150, DIM);
        draw_text_centered(renderer, "HOLD C: COMPARE WITH CLASSIC  -  ARROWS CHANGE  -  ESC BACK", X + W * 0.5, 0.897, 0.0058, 0.0150, DIM);
        if page.comparing {
            draw_text_centered(renderer, "PHOTOREAL (CLASSIC)", 0.73, 0.06, 0.0110, 0.028, AMBER);
        }
    }
}

/// How wet the ground of a map always is.
fn wetness(map: MapId) -> f32 {
    match map {
        MapId::NeonCity => 0.85,
        MapId::Refinery => 0.55,
        MapId::AlienHive | MapId::Blackstorm => 0.45,
        _ => 0.0,
    }
}

/// Reach of the grass and the plants: `values` for TOASTER and PHOTOREAL.
pub fn plant_reach(renderer: &Renderer, values: [f32; 2]) -> f32 {
    renderer.by_mode(values) * if renderer.is_advanced() { renderer.quality().foliage } else { 1.0 }
}

/// The same for objects.
pub fn object_reach(renderer: &Renderer, values: [f32; 2]) -> f32 {
    renderer.by_mode(values) * if renderer.is_advanced() { renderer.quality().draw_distance } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(g: &mut Graphics, code: KeyCode) {
        let mut input = InputState::default();
        input.handle_key(code, true);
        g.update(&input, (0.9, 0.9));
    }

    #[test]
    fn every_preset_is_among_the_values_of_the_page() {
        for level in &Level::ALL[2..] {
            let mut g = Graphics::default();
            g.choose(*level);
            for s in &SETTINGS {
                let v = (s.get)(&g);
                assert!(s.values.iter().any(|&x| (x - v).abs() < 1e-4), "{level:?}: {} = {v}", s.key);
                let before = (g.quality, g.leaves);
                (s.set)(&mut g, v);
                assert_eq!((g.quality, g.leaves), before, "{}", s.key);
            }
        }
        for (i, s) in SETTINGS.iter().enumerate() {
            assert!(s.values.windows(2).all(|w| w[0] < w[1]), "{}", s.key);
            assert!(SETTINGS[..i].iter().all(|o| o.key != s.key));
            if let Unit::Names(names) = s.unit {
                assert_eq!(names.len(), s.values.len(), "{}", s.key);
            }
        }
    }

    #[test]
    fn the_page_changes_a_preset_into_custom_and_the_arrows_reach_every_row() {
        let mut g = Graphics { page: Some(Page::default()), ..Default::default() };
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!((g.level(), g.mode()), (Level::Classic, GraphicsMode::Photoreal));
        g.choose(Level::Ultra);
        for k in 1..ROWS {
            key(&mut g, KeyCode::ArrowDown);
            let page = g.page.unwrap();
            assert_eq!(page.selected, k);
            assert!((page.top..page.top + SHOWN).contains(&k));
        }
        key(&mut g, KeyCode::Enter);
        assert!(g.page.is_none());
        g.page = Some(Page { selected: 1, ..Default::default() });
        key(&mut g, KeyCode::ArrowLeft);
        assert_eq!(g.level(), Level::Custom);
        assert_eq!(*g.quality(), Quality { render_scale: 0.85, ..Quality::ultra() });
        // A plain mode turns into one with settings
        g.choose(Level::Toaster);
        g.turn(2, false, false);
        assert_eq!(*g.quality(), Quality { taa: false, ..Quality::low() });
    }

    #[test]
    fn the_file_brings_back_the_same_settings() {
        let mut g = Graphics::default();
        for level in Level::ALL {
            g.choose(level);
            let mut other = Graphics::default();
            other.read(&g.text());
            assert_eq!((other.level(), other.quality()), (g.level(), g.quality()));
        }
        g.choose(Level::Medium);
        assert!(g.set("fps", 60.0) && g.set("grass", 2.2) && g.set("curve", 1.0) && !g.set("nothing", 1.0));
        let mut other = Graphics::default();
        other.read(&g.text());
        assert_eq!((other.level(), other.quality()), (g.level(), g.quality()));
        assert!(g.set("leaves", 20.0));
        other.read(&g.text());
        assert_eq!(other.leaves, 20.0);
        other.choose(Level::Low);
        assert_eq!(other.leaves, 0.0);
        // Broken files do no harm
        other.read("level nothing\nscale NaN\nscale 90\ngarbage\n\nao x\n");
        assert_eq!(other.quality().render_scale, 1.0);
    }
}
