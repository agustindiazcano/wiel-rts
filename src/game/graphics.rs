//! Graphics settings: 6 progressive presets (`TOASTER` through `OVERDRIVE`), 6 categorized tabs,
//! individual SOTA settings, automatic max-safe RAM caching (decoupled from GPU presets),
//! 10-second revert confirmation for display and extreme GPU settings, live per-pass GPU timings,
//! and `graphics.txt`.

use std::fmt::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use winit::keyboard::KeyCode;

use wiel_engine::font::StackText;
use wiel_engine::hud::Icon;
use wiel_engine::input::InputState;
use wiel_engine::memory::{CacheMode, MemoryBudget};
use wiel_engine::ocean::OceanConfig;
use wiel_engine::quality::{AaMode, CloudMode, ColorGrade, DofMode, FroxelMode, GiMode, LensFlareMode, Quality, ShockwaveMode, Tonemap};
use wiel_engine::renderer::Renderer;
use wiel_engine::types::GraphicsMode;

use crate::game::ids::MapId;
use crate::game::ui::{self, AMBER, DIM, FAINT, GREEN, INK};

/// Seconds before an unconfirmed extreme graphics change automatically reverts.
const CONFIRM_SECS: u64 = 10;

/// Window / fullscreen presentation mode.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum WindowMode {
    #[default]
    Windowed = 0,
    Borderless = 1,
    Fullscreen = 2,
}

impl WindowMode {
    fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Borderless,
            2 => Self::Fullscreen,
            _ => Self::Windowed,
        }
    }
}

/// Surface VSync / presentation mode.
#[repr(u32)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum VsyncMode {
    #[default]
    On = 0,
    Adaptive = 1,
    Off = 2,
}

impl VsyncMode {
    fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Adaptive,
            2 => Self::Off,
            _ => Self::On,
        }
    }
}

/// Selectable display resolutions (`(0, 0)` keeps the native / current window size).
pub const RESOLUTIONS: &[(u32, u32, &str)] = &[
    (0, 0, "NATIVE"),
    (960, 540, "960X540"),
    (1280, 720, "1280X720"),
    (1366, 768, "1366X768"),
    (1600, 900, "1600X900"),
    (1920, 1080, "1920X1080"),
    (2560, 1440, "2560X1440"),
    (3840, 2160, "3840X2160"),
];
const RESOLUTION_NAMES: &[&str] = &["NATIVE", "960X540", "1280X720", "1366X768", "1600X900", "1920X1080", "2560X1440", "3840X2160"];
const RESOLUTION_VALUES: &[f32] = &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Level {
    Toaster,
    /// Classic plain PHOTOREAL without advanced post-processing.
    Classic,
    /// Original v0.1.8 ULTRA preset preserved as a fast, crisp alternative.
    ClassicUltra,
    Low,
    Medium,
    High,
    Ultra,
    Overdrive,
    /// Any preset after changing an individual setting.
    Custom,
}

impl Level {
    /// All player-facing presets in `Esc -> GRAPHICS`: the classic modes followed by the 5 SOTA tiers.
    pub const ALL: [Self; 8] = [
        Self::Toaster,
        Self::Classic,
        Self::ClassicUltra,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Ultra,
        Self::Overdrive,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Toaster => "toaster",
            Self::Classic => "photoreal",
            Self::ClassicUltra => "classic_ultra",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
            Self::Overdrive => "overdrive",
            Self::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Toaster => "TOASTER (FASTEST)",
            Self::Classic => "PHOTOREAL (CLASSIC)",
            Self::ClassicUltra => "ULTRA (CLASSIC)",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Ultra => "ULTRA",
            Self::Overdrive => "OVERDRIVE (EXTREME)",
            Self::Custom => "CUSTOM",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "max" | "maximum" | "extreme" => Some(Self::Overdrive),
            "classic" | "photoreal" => Some(Self::Classic),
            "classic_ultra" | "ultra_classic" | "oldultra" => Some(Self::ClassicUltra),
            _ => Self::ALL.into_iter().chain([Self::Custom]).find(|l| l.name() == name),
        }
    }

    fn quality(self) -> Option<Quality> {
        match self {
            Self::Toaster | Self::Classic => Some(Quality::default()),
            Self::ClassicUltra => Some(Quality::classic_ultra()),
            Self::Low => Some(Quality::low()),
            Self::Medium => Some(Quality::medium()),
            Self::High => Some(Quality::high()),
            Self::Ultra => Some(Quality::ultra()),
            Self::Overdrive => Some(Quality::overdrive()),
            Self::Custom => None,
        }
    }
}

/// Categories (tabs) of `Esc -> SETTINGS -> GRAPHICS`.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Display,
    Quality,
    Lighting,
    Water,
    PostFx,
    Performance,
}

impl Tab {
    pub const ALL: [Self; 6] = [
        Self::Display,
        Self::Quality,
        Self::Lighting,
        Self::Water,
        Self::PostFx,
        Self::Performance,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::Display => "DISPLAY",
            Self::Quality => "QUALITY",
            Self::Lighting => "LIGHTING",
            Self::Water => "WATER",
            Self::PostFx => "POST-FX",
            Self::Performance => "PERF",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Display => "DISPLAY",
            Self::Quality => "QUALITY & GEOMETRY",
            Self::Lighting => "LIGHTING & SHADOWS",
            Self::Water => "WATER & ATMOSPHERE",
            Self::PostFx => "POST-FX & COLOR",
            Self::Performance => "PERFORMANCE",
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

/// How a value reads on the screen.
#[derive(Copy, Clone)]
enum Unit {
    Percent,
    Switch,
    Meters,
    Degrees,
    Number,
    Times,
    /// Frames per second, off at 0.
    Rate,
    Names(&'static [&'static str]),
}

struct Setting {
    tab: Tab,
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
    ($tab:expr, $key:literal, $label:literal, $cost:literal, $unit:expr, $values:expr, $field:ident: $ty:ty, $hint:literal) => {
        Setting { tab: $tab, key: $key, label: $label, hint: $hint, cost: $cost, unit: $unit, values: &$values, get: |q| q.quality.$field as f32, set: |q, v| q.quality.$field = v as $ty }
    };
    ($tab:expr, $key:literal, $label:literal, $cost:literal, $field:ident, $hint:literal) => {
        Setting { tab: $tab, key: $key, label: $label, hint: $hint, cost: $cost, unit: Unit::Switch, values: &[0.0, 1.0], get: |q| q.quality.$field as u32 as f32, set: |q, v| q.quality.$field = v > 0.5 }
    };
}

/// All individual settings, organized across the 6 categorized tabs.
static SETTINGS: &[Setting] = &[
    // --- DISPLAY ---
    Setting {
        tab: Tab::Display,
        key: "window_mode",
        label: "DISPLAY MODE",
        hint: "WINDOWED - BORDERLESS FULLSCREEN OR EXCLUSIVE FULLSCREEN",
        cost: 0,
        unit: Unit::Names(&["WINDOWED", "BORDERLESS", "FULLSCREEN"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.window_mode as u32 as f32,
        set: |q, v| {
            let mode = WindowMode::from_u32(v as u32);
            if q.window_mode != mode {
                q.window_mode = mode;
                q.display_dirty = true;
            }
        },
    },
    Setting {
        tab: Tab::Display,
        key: "resolution",
        label: "RESOLUTION",
        hint: "WINDOW OR FULLSCREEN DISPLAY RESOLUTION (NATIVE KEEPS CURRENT)",
        cost: 0,
        unit: Unit::Names(RESOLUTION_NAMES),
        values: RESOLUTION_VALUES,
        get: |q| q.resolution as f32,
        set: |q, v| {
            let idx = (v as usize).min(RESOLUTIONS.len() - 1);
            if q.resolution != idx {
                q.resolution = idx;
                q.display_dirty = true;
            }
        },
    },
    Setting {
        tab: Tab::Display,
        key: "vsync",
        label: "VSYNC",
        hint: "ON (FIFO) PREVENTS TEARING. ADAPTIVE (MAILBOX). OFF (LOWEST LATENCY)",
        cost: 0,
        unit: Unit::Names(&["ON (FIFO)", "ADAPTIVE", "OFF"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.vsync as u32 as f32,
        set: |q, v| {
            let mode = VsyncMode::from_u32(v as u32);
            if q.vsync != mode {
                q.vsync = mode;
                q.display_dirty = true;
            }
        },
    },
    Setting {
        tab: Tab::Display,
        key: "fps_limit",
        label: "FPS LIMIT",
        hint: "CAPS MAXIMUM FRAME RATE TO REDUCE HEAT AND FAN NOISE (OFF = UNLIMITED)",
        cost: 0,
        unit: Unit::Rate,
        values: &[0.0, 30.0, 45.0, 60.0, 75.0, 90.0, 120.0, 144.0, 240.0],
        get: |q| q.fps_limit as f32,
        set: |q, v| q.fps_limit = v.max(0.0).round() as u32,
    },
    setting!(Tab::Display, "scale", "RENDER SCALE", 3, Unit::Percent, [0.5, 0.6, 0.65, 0.7, 0.8, 0.85, 1.0, 1.25, 1.5, 2.0], render_scale: f32, "PIXELS DRAWN. ABOVE 100% = SUPERSAMPLING (VERY HEAVY)"),
    setting!(Tab::Display, "fps", "HOLD FRAME RATE", 0, Unit::Rate, [0.0, 30.0, 45.0, 60.0, 90.0, 120.0], target_fps: f32, "SMART GOVERNOR: TRIMS HEAVY PASSES THEN RESOLUTION TO HOLD FPS"),
    Setting {
        tab: Tab::Display,
        key: "fov",
        label: "FIELD OF VIEW",
        hint: "CAMERA FIELD OF VIEW IN DEGREES (55 - 110)",
        cost: 0,
        unit: Unit::Degrees,
        values: &[55.0, 60.0, 65.0, 70.0, 75.0, 80.0, 85.0, 90.0, 95.0, 100.0, 105.0, 110.0],
        get: |q| q.fov,
        set: |q, v| q.fov = v.clamp(55.0, 110.0),
    },
    // --- QUALITY & GEOMETRY ---
    setting!(Tab::Quality, "aniso", "TEXTURE FILTER", 1, Unit::Times, [1.0, 2.0, 4.0, 8.0, 16.0], anisotropy: u16, "SHARP GROUND WHEN SEEN AT AN ANGLE"),
    setting!(Tab::Quality, "relief", "SURFACE RELIEF (POM)", 2, parallax, "PARALLAX OCCLUSION DEPTH ON GROUND AND WALLS NEAR YOU"),
    setting!(Tab::Quality, "pomsteps", "POM RAY STEPS", 1, Unit::Names(&["OFF", "LOW (8)", "HIGH (12)", "ULTRA (16)", "MAX (24)"]), [0.0, 8.0, 12.0, 16.0, 24.0], pom_steps: u32, "RAYMARCH SAMPLES FOR PARALLAX OCCLUSION RELIEF"),
    setting!(Tab::Quality, "pomshadow", "POM SELF-SHADOW", 1, pom_self_shadow, "HEIGHTFIELD SELF-SHADOWING ON ROCKS - BRICKS AND TRENCHES"),
    setting!(Tab::Quality, "detail", "SURFACE DETAIL", 1, surface_detail, "MACRO BREAKUP FROM AFAR AND FINE GRAIN UP CLOSE"),
    setting!(Tab::Quality, "hexblend", "HEX-TILING & BLEND", 1, terrain_blend, "STOCHASTIC ANTI-REPETITION ON TERRAIN AND SEAM SOFTENING"),
    setting!(Tab::Quality, "twins", "CLOSE MICRO-DETAIL", 1, shader_twins, "WGSL SHADER TWINS (< 8 M & ADS ZOOM): CLOTH WEAVE - PORES - GLINTS"),
    setting!(Tab::Quality, "mesh", "MODEL DETAIL", 1, Unit::Percent, [0.5, 0.75, 0.9, 1.3, 1.4, 1.8, 2.5], mesh_detail: f32, "TRIANGLES OF THE MODELS IN THE DISTANCE"),
    setting!(Tab::Quality, "draw", "DRAW DISTANCE", 2, Unit::Percent, [0.5, 0.85, 1.0, 1.5, 1.6, 2.2, 3.0], draw_distance: f32, "HOW FAR SMALL THINGS ARE DRAWN. ENEMIES ALWAYS ARE"),
    setting!(Tab::Quality, "full", "FULL QUALITY DISTANCE", 3, Unit::Meters, [10.0, 22.0, 36.0, 80.0, 200.0, 1000.0], detail_distance: f32, "BEYOND IT AND FROM COMMAND VIEW A LIGHTER SHADER TAKES OVER"),
    setting!(Tab::Quality, "grass", "GRASS DISTANCE", 2, Unit::Percent, [0.5, 0.85, 1.0, 1.5, 1.6, 2.0, 2.8], foliage: f32, "HOW FAR GRASS AND PLANTS ARE DRAWN"),
    setting!(Tab::Quality, "grasscoll", "GRASS COLLISION", 0, grass_collision, "GRASS BENDS AROUND SOLDIERS AND VEHICLES + WIND SWAY IN SHADOWS"),
    Setting {
        tab: Tab::Quality,
        key: "leaves", label: "DETAILED TREE LEAVES", cost: 3,
        unit: Unit::Names(&["OFF", "12 M", "20 M", "32 M"]), values: &[0.0, 12.0, 20.0, 32.0],
        hint: "DENSE LEAF CLUSTERS ON NEARBY JUNGLE TREES. OFF SAVES GPU TIME",
        get: |g| g.leaves, set: |g, v| g.leaves = if v < 6.0 { 0.0 } else if v < 16.0 { 12.0 } else if v < 26.0 { 20.0 } else { 32.0 },
    },
    setting!(Tab::Quality, "impostors", "OCTAHEDRAL IMPOSTORS", 0, impostors, "RAM-CACHED BILLBOARD IMPOSTORS FOR DISTANT TREES AND STORM CLOUDS"),
    // --- LIGHTING & SHADOWS ---
    setting!(Tab::Lighting, "shadows", "SHADOW RESOLUTION", 1, Unit::Number, [1024.0, 2048.0, 4096.0, 8192.0], shadow_size: u32, "TEXELS OF THE SHADOWS AROUND YOU"),
    setting!(Tab::Lighting, "softness", "SHADOW EDGES", 2, Unit::Names(&["SIMPLE", "SMOOTH", "SOFT (PCSS)"]), [0.0, 1.0, 2.0], shadow_filter: u32, "PCSS: SHARP CONTACT AND SOFT FAR PENUMBRAS WITH STBN"),
    setting!(Tab::Lighting, "farshadows", "DISTANT SHADOWS", 1, far_shadows, "SHADOWS OF EVERYTHING STILL UP TO 170 M"),
    setting!(Tab::Lighting, "contact", "CONTACT SHADOWS", 1, contact_shadows, "SCREEN-SPACE MICRO SHADOWS WHERE THINGS TOUCH THE GROUND"),
    setting!(Tab::Lighting, "capsules", "CAPSULE SHADOWS", 0, capsule_shadows, "SOFT ANALYTICAL GROUNDING SHADOWS UNDER UNITS AND VEHICLES"),
    Setting {
        tab: Tab::Lighting,
        key: "gi",
        label: "GLOBAL ILLUMINATION",
        hint: "SSILVB 32-BIT VISIBILITY BITMASK AO & 1-BOUNCE COLOR BOUNCE GI",
        cost: 2,
        unit: Unit::Names(&["OFF", "SSILVB AO", "SSILVB GI", "SSILVB HIGH"]),
        values: &[0.0, 1.0, 2.0, 3.0],
        get: |q| q.quality.gi_mode as u32 as f32,
        set: |q, v| {
            q.quality.gi_mode = match v as u32 {
                1 => GiMode::SsilvbAo,
                2 => GiMode::SsilvbHalf,
                3 => GiMode::SsilvbHigh,
                _ => GiMode::Off,
            };
        },
    },
    setting!(Tab::Lighting, "ao", "AMBIENT OCCLUSION", 2, Unit::Names(&["OFF", "LOW", "MEDIUM", "HIGH", "ULTRA", "OVERDRIVE"]), [0.0, 6.0, 9.0, 14.0, 24.0, 32.0], ao_taps: u32, "SAMPLES FOR SSILVB / HORIZON AO WITH MULTI-BOUNCE COLOR"),
    setting!(Tab::Lighting, "worldgi", "WORLD GI (SDF)", 2, world_gi, "COMPUTE SDF + SPATIAL-HASH RADIANCE CACHE FOR OFF-SCREEN BOUNCE (NO RT)"),
    setting!(Tab::Lighting, "skylighting", "SKYLIGHTING", 1, skylighting, "OCCLUDES SKY AMBIENT AND KEEPS ROOFED INTERIORS DARK AND DRY"),
    setting!(Tab::Lighting, "skylight", "LIGHT FROM THE SKY", 1, environment, "THE SKY AND ITS CLOUDS LIGHT AND REFLECT ON THINGS"),
    setting!(Tab::Lighting, "probes", "LOCAL PROBES", 0, local_probes, "STAGGERED LOCAL ENVIRONMENT PROBES FOR STREETS AND INTERIORS"),
    setting!(Tab::Lighting, "reflections", "REFLECTIONS (SSR)", 2, Unit::Names(&["OFF", "LOW", "MEDIUM", "HIGH", "ULTRA", "OVERDRIVE"]), [0.0, 8.0, 12.0, 24.0, 40.0, 64.0], reflections: u32, "SCREEN-SPACE REFLECTIONS ON WATER - METAL AND WET GROUND"),
    setting!(Tab::Lighting, "roughssr", "ROUGH SSR (MIP)", 1, rough_ssr, "MIP-CHAIN GLOSSY/SATIN REFLECTIONS WITH VIRTUAL MOTION VECTORS"),
    setting!(Tab::Lighting, "srs", "LOCAL LIGHTS (SRS)", 1, Unit::Names(&["CLASSIC (12)", "LOW (3)", "BALANCED (4)", "HIGH (6)", "ULTRA (8)"]), [0.0, 3.0, 4.0, 6.0, 8.0], srs_lights: u32, "16X16 STOCHASTIC TILED LIGHTING UP TO 128 DYNAMIC LIGHTS AT O(1) COST"),
    setting!(Tab::Lighting, "arealights", "LTC AREA LIGHTS", 1, area_lights, "PHYSICALLY BASED RECTANGULAR NEON - WINDOW AND FLUORESCENT LIGHTS"),
    setting!(Tab::Lighting, "smokeshadow", "SMOKE SHADOWS", 0, smoke_shadows, "SOFT ANALYTICAL SHADOWS CAST BY DENSE SMOKE PLUMES ONTO GROUND"),
    // --- WATER & ATMOSPHERE ---
    setting!(Tab::Water, "fftocean", "FFT OCEAN & CAUSTICS", 2, fft_ocean, "3-CASCADE JONSWAP/TMA GPU FFT WAVES - JACOBIAN FOAM AND RGB CAUSTICS"),
    setting!(Tab::Water, "waterrefraction", "WATER REFRACTION", 2, water_refraction, "BENDS THE CURRENT OPAQUE SCENE AT WATER SURFACES WITH AN OPTICAL PALETTE"),
    setting!(Tab::Water, "wet", "WET GROUND", 1, wet_surfaces, "PUDDLES AND POROSITY DARKENING ON WET MAPS AND RAIN"),
    setting!(Tab::Water, "ripples", "WET RIPPLES & SHEEN", 1, wet_ripples, "ANIMATED RAINDROP RINGS IN PUDDLES AND WET SHEEN ON UNITS"),
    Setting {
        tab: Tab::Water,
        key: "cloudmode",
        label: "VOLUMETRIC CLOUDS",
        hint: "NUBIS3 3D RAYMARCHED CUMULUS CLOUDS WITH DUAL-LOBE SILVER LINING",
        cost: 2,
        unit: Unit::Names(&["OFF", "FAST 2D", "VOLUMETRIC 3D", "VOLUMETRIC HIGH"]),
        values: &[0.0, 1.0, 2.0, 3.0],
        get: |q| q.quality.cloud_mode as u32 as f32,
        set: |q, v| {
            q.quality.cloud_mode = match v as u32 {
                1 => CloudMode::Fast2D,
                2 => CloudMode::VolumetricLow,
                3 => CloudMode::VolumetricHigh,
                _ => CloudMode::Off,
            };
        },
    },
    setting!(Tab::Water, "clouds", "CLOUD SHADOWS", 0, cloud_shadows, "DRIFTING CLOUD SHADOWS SYNCED WITH THE SKY DECK"),
    setting!(Tab::Water, "sky", "PHYSICAL SKY & AERIAL", 0, physical_sky, "RAYLEIGH/MIE ATMOSPHERE AND AERIAL PERSPECTIVE (NEAR FREE)"),
    setting!(Tab::Water, "haze", "ATMOSPHERE HAZE", 0, height_fog, "HEIGHT FOG AND HORIZON SCATTERING"),
    Setting {
        tab: Tab::Water,
        key: "volfog",
        label: "VOLUMETRIC FOG",
        hint: "3D FROXEL VOLUMETRIC FOG & SPOTLIGHTS WITH 6-NEIGHBOR VARIANCE CLIPPING",
        cost: 2,
        unit: Unit::Names(&["OFF", "FROXEL LOW", "FROXEL HIGH"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.quality.volumetric_fog as u32 as f32,
        set: |q, v| {
            q.quality.volumetric_fog = match v as u32 {
                1 => FroxelMode::Low,
                2 => FroxelMode::High,
                _ => FroxelMode::Off,
            };
        },
    },
    setting!(Tab::Water, "shafts", "LIGHT SHAFTS", 2, Unit::Names(&["OFF", "LOW", "MEDIUM", "HIGH", "OVERDRIVE"]), [0.0, 6.0, 12.0, 20.0, 32.0], light_shafts: u32, "STBN-JITTERED VOLUMETRIC SUNBEAMS THROUGH THE AIR"),
    setting!(Tab::Water, "smokesheets", "SIMULATED EXPLOSIONS", 1, smoke_sheets, "EXPLOSIONS AND FIRES FROM A GAS SIMULATION. OFF GOES BACK TO SOFT PUFFS"),
    setting!(Tab::Water, "snow", "SNOW AND ICE", 1, snow_ice, "WIND RIPPLES - GLINTS AND SNOW ON THE ROCKS. CRACKS AND BUBBLES INSIDE THE ICE"),
    // --- POST-FX & COLOR ---
    Setting {
        tab: Tab::PostFx,
        key: "aa",
        label: "ANTI-ALIASING",
        hint: "FXAA: FAST SINGLE PASS. TAA: SGSR2 TEMPORAL SMOOTHING + UPSCALING",
        cost: 1,
        unit: Unit::Names(&["OFF", "FXAA", "TAA"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.quality.aa as u32 as f32,
        set: |q, v| {
            q.quality.aa = match v as u32 {
                1 => AaMode::Fxaa,
                2 => AaMode::Taa,
                _ => AaMode::Off,
            };
            q.quality.taa = q.quality.aa == AaMode::Taa;
        },
    },
    setting!(Tab::PostFx, "velocity", "OBJECT VELOCITY", 0, object_velocity, "PER-OBJECT MOTION VECTORS FOR ZERO-GHOSTING TAA AND MOTION BLUR"),
    setting!(Tab::PostFx, "sharpen", "SHARPEN", 0, Unit::Percent, [0.0, 0.2, 0.25, 0.3, 0.35, 0.45, 0.55, 0.8, 1.0], sharpen: f32, "EDGE-AWARE CONTRAST SHARPENING"),
    Setting {
        tab: Tab::PostFx,
        key: "curve",
        label: "TONE CURVE",
        hint: "ACES: PUNCHY. FILM (AGX): NATURAL HIGHLIGHTS. NEUTRAL: TRUE COLORS",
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
    Setting {
        tab: Tab::PostFx,
        key: "grade",
        label: "COLOR GRADING",
        hint: "ZERO-COST ARTISTIC COLOR PROFILE",
        cost: 0,
        unit: Unit::Names(&["NEUTRAL", "TACTICAL", "FILMIC", "VIBRANT", "GRITTY"]),
        values: &[0.0, 1.0, 2.0, 3.0, 4.0],
        get: |q| q.quality.color_grade as u32 as f32,
        set: |q, v| {
            q.quality.color_grade = match v as u32 {
                1 => ColorGrade::Tactical,
                2 => ColorGrade::Filmic,
                3 => ColorGrade::Vibrant,
                4 => ColorGrade::Gritty,
                _ => ColorGrade::Neutral,
            }
        },
    },
    setting!(Tab::PostFx, "autoexp", "AUTO EXPOSURE", 0, auto_exposure, "LIFTS DARK INTERIORS AND TAMES BRIGHT GLARE AUTOMATICALLY"),
    setting!(Tab::PostFx, "exposure", "EXPOSURE", 0, Unit::Percent, [0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.35, 1.5, 1.75], exposure: f32, "BRIGHTNESS OF THE IMAGE"),
    setting!(Tab::PostFx, "gamma", "DISPLAY GAMMA", 0, Unit::Percent, [0.8, 0.85, 0.9, 0.95, 1.0, 1.05, 1.1, 1.15, 1.25], gamma: f32, "DISPLAY BRIGHTNESS CALIBRATION"),
    setting!(Tab::PostFx, "contrast", "CONTRAST", 0, Unit::Percent, [0.85, 0.9, 0.95, 1.0, 1.06, 1.08, 1.12, 1.2, 1.25], contrast: f32, "DIFFERENCE BETWEEN LIGHT AND DARK"),
    setting!(Tab::PostFx, "color", "SATURATION", 0, Unit::Percent, [0.0, 0.5, 0.75, 0.9, 1.0, 1.08, 1.12, 1.15, 1.25, 1.4], saturation: f32, "STRENGTH OF THE COLORS"),
    Setting {
        tab: Tab::PostFx,
        key: "bloom",
        label: "BLOOM",
        hint: "ENERGY-CONSERVING HDR GLOW (CONVOLUTION = OVERDRIVE FFT DIFFRACTION)",
        cost: 1,
        unit: Unit::Names(&["OFF", "LOW", "MEDIUM", "HIGH", "CONVOLUTION"]),
        values: &[0.0, 4.0, 5.0, 6.0, 7.0],
        get: |q| {
            if q.quality.bloom_convolution && q.quality.bloom_levels > 0 {
                7.0
            } else {
                q.quality.bloom_levels as f32
            }
        },
        set: |q, v| {
            if v >= 6.5 {
                q.quality.bloom_levels = 6;
                q.quality.bloom_convolution = true;
            } else {
                q.quality.bloom_levels = v as u32;
                q.quality.bloom_convolution = false;
            }
        },
    },
    setting!(Tab::PostFx, "halation", "FILM HALATION", 0, Unit::Percent, [0.0, 0.25, 0.35, 0.45, 0.55, 0.8], halation: f32, "WARM CINEMA BACK-SCATTER AROUND EXPLOSIONS AND NEON"),
    setting!(Tab::PostFx, "blur", "MOTION BLUR", 1, Unit::Percent, [0.0, 0.25, 0.35, 0.4, 0.5, 0.75], motion_blur: f32, "SHUTTER TRAIL WHEN THE CAMERA MOVES"),
    Setting {
        tab: Tab::PostFx,
        key: "dof",
        label: "DEPTH OF FIELD",
        hint: "BOKEH BACKGROUND BLUR WHEN AIMING - IN CINEMATICS OR CONTINUOUSLY",
        cost: 2,
        unit: Unit::Names(&["OFF", "ADS", "CINEMATIC", "FULL"]),
        values: &[0.0, 1.0, 2.0, 3.0],
        get: |q| q.quality.dof as u32 as f32,
        set: |q, v| {
            q.quality.dof = match v as u32 {
                1 => DofMode::Ads,
                2 => DofMode::Cinematic,
                3 => DofMode::Full,
                _ => DofMode::Off,
            };
        },
    },
    setting!(Tab::PostFx, "dof_strength", "DOF APERTURE", 0, Unit::Percent, [0.25, 0.5, 0.75, 1.0, 1.25, 1.5], dof_strength: f32, "DEPTH OF FIELD BLUR RADIUS AND SHALLOW FOCUS INTENSITY"),
    Setting {
        tab: Tab::PostFx,
        key: "lens_flare",
        label: "LENS FLARE",
        hint: "OPTICAL SUN GHOSTS - ANAMORPHIC STREAKS AND LENS DIRT",
        cost: 1,
        unit: Unit::Names(&["OFF", "SUBTLE", "CINEMATIC", "ANAMORPHIC"]),
        values: &[0.0, 1.0, 2.0, 3.0],
        get: |q| q.quality.lens_flare as u32 as f32,
        set: |q, v| {
            q.quality.lens_flare = match v as u32 {
                1 => LensFlareMode::Subtle,
                2 => LensFlareMode::Cinematic,
                3 => LensFlareMode::Anamorphic,
                _ => LensFlareMode::Off,
            };
        },
    },
    setting!(Tab::PostFx, "chroma", "CHROMATIC ABERRATION", 0, Unit::Percent, [0.0, 0.25, 0.5, 1.0], chroma: f32, "SUBTLE RGB PRISM FRINGE AT SCREEN EDGES AND BLAST IMPACTS"),
    setting!(Tab::PostFx, "lens_drops", "LENS DROPLETS", 1, lens_drops, "WATER DROPLETS ON SURFACING - RAIN STREAKS AND COMBAT SPLATTER"),
    setting!(Tab::PostFx, "heat_haze", "HEAT & WATER HAZE", 1, heat_haze, "THERMAL SHIMMER OVER FIRE - EXHAUST AND UNDERWATER REFRACTION"),
    Setting {
        tab: Tab::PostFx,
        key: "shockwave",
        label: "IMPACT & SHOCKWAVE BLUR",
        hint: "RADIAL BLAST BLUR AND PRESSURE-WAVE DISTORTION NEAR EXPLOSIONS",
        cost: 0,
        unit: Unit::Names(&["OFF", "LOW", "HIGH"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.quality.shockwave as u32 as f32,
        set: |q, v| {
            q.quality.shockwave = match v as u32 {
                1 => ShockwaveMode::Low,
                2 => ShockwaveMode::High,
                _ => ShockwaveMode::Off,
            };
        },
    },
    setting!(Tab::PostFx, "lens_warp", "VISOR LENS DISTORTION", 0, lens_warp, "SUBTLE BARREL CURVATURE ON BODYCAM AND TACTICAL OPTICS"),
    setting!(Tab::PostFx, "dither", "ANTI-BANDING DITHER", 0, dither, "ELIMINATES COLOR BANDING IN DEEP WATER AND NIGHT SKIES"),
    setting!(Tab::PostFx, "vignette", "VIGNETTE", 0, Unit::Percent, [0.0, 0.5, 0.8, 1.0, 1.5, 2.0], vignette: f32, "DARKER CORNERS OF THE SCREEN"),
    setting!(Tab::PostFx, "grain", "FILM GRAIN", 0, Unit::Percent, [0.0, 0.25, 0.5, 1.0], grain: f32, "NOISE OF A FILM CAMERA"),
    // --- PERFORMANCE ---
    Setting {
        tab: Tab::Performance,
        key: "gpucull",
        label: "GPU CULLING (HI-Z)",
        hint: "TWO-PASS HI-Z GPU OCCLUSION CULLING FOR DENSE CITIES (DECOUPLED)",
        cost: 0,
        unit: Unit::Switch,
        values: &[0.0, 1.0],
        get: |q| q.gpu_culling as u32 as f32,
        set: |q, v| q.gpu_culling = v > 0.5,
    },
    Setting {
        tab: Tab::Performance,
        key: "ramcache",
        label: "RAM CACHE",
        hint: "USES MAXIMUM SAFE RAM EVEN ON LOW/MEDIUM TO ELIMINATE STUTTERS",
        cost: 0,
        unit: Unit::Names(&["AUTO (MAX SAFE)", "CONSERVATIVE", "UNLIMITED"]),
        values: &[0.0, 1.0, 2.0],
        get: |q| q.quality.cache_mode as u32 as f32,
        set: |q, v| {
            let mode = CacheMode::from_u32(v as u32);
            q.quality.cache_mode = mode;
            q.budget = MemoryBudget::detect(mode);
        },
    },
    setting!(Tab::Performance, "gpuparticles", "GPU DEPTH PARTICLES", 1, gpu_particles, "COMPUTE SPARKS AND DEBRIS COLLIDING AGAINST SCENE DEPTH"),
    setting!(Tab::Performance, "decals", "SURFACE DECALS", 0, decals, "PROJECTED BULLET IMPACTS - SCORCHES - BLAST CRATERS AND BLOOD"),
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
            Unit::Degrees => write!(out, "{v:.0} DEG"),
            Unit::Number => write!(out, "{v:.0}"),
            Unit::Times if v <= 1.0 => write!(out, "OFF"),
            Unit::Times => write!(out, "{v:.0}X"),
            Unit::Rate if v <= 0.0 => write!(out, "OFF"),
            Unit::Rate => write!(out, "{v:.0} FPS"),
            Unit::Names(names) => write!(out, "{}", names[self.place(q).min(names.len() - 1)]),
        };
    }
}

/// Number of settings belonging to `tab`.
fn tab_setting_count(tab: Tab) -> usize {
    SETTINGS.iter().filter(|s| s.tab == tab).count()
}

/// Global index into `SETTINGS` for the `slot`-th setting of `tab`.
fn tab_setting_index(tab: Tab, slot: usize) -> Option<usize> {
    SETTINGS.iter().enumerate().filter(|(_, s)| s.tab == tab).nth(slot).map(|(i, _)| i)
}

/// Scrollable rows on screen at once (below the pinned preset header and 6-tab bar).
const SHOWN: usize = 14;

const X: f32 = 0.02;
const Y: f32 = 0.04;
const W: f32 = 0.45;
const H: f32 = 0.92;
const PRESET_Y: f32 = 0.118;
const PRESET_H: f32 = 0.034;
const TAB_Y: f32 = 0.160;
const TAB_H: f32 = 0.028;
const ROW_Y: f32 = 0.214;
const ROW_H: f32 = 0.0335;
const VALUE_X: f32 = X + 0.235;
const VALUE_W: f32 = 0.172;

fn tab_rect(i: usize) -> [f32; 4] {
    let gap = 0.003;
    let total = W - 0.036;
    let w = (total - gap * (Tab::ALL.len() - 1) as f32) / Tab::ALL.len() as f32;
    [X + 0.018 + i as f32 * (w + gap), TAB_Y, w, TAB_H]
}

fn in_rect(mouse: (f32, f32), [x, y, w, h]: [f32; 4]) -> bool {
    mouse.0 >= x && mouse.0 <= x + w && mouse.1 >= y && mouse.1 <= y + h
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ConfirmReason {
    ExtremeGpu,
    DisplayChange,
}

#[derive(Clone, Debug)]
struct PendingConfirm {
    prev_level: Level,
    prev_quality: Quality,
    prev_leaves: f32,
    prev_window_mode: WindowMode,
    prev_resolution: usize,
    reason: ConfirmReason,
    deadline: Instant,
}

/// The page, while it is open. It leaves the right side of the screen free to see the changes.
#[derive(Copy, Clone, Debug, PartialEq, Default)]
pub struct Page {
    pub tab: Tab,
    /// `0` = Preset header, `1..=tab_count` = settings in `self.tab`, `tab_count + 1` = BACK.
    pub selected: usize,
    /// First visible index in the scrollable list (`0..list_len`, where `0` is the first setting of `self.tab`).
    top: usize,
    scroll: f32,
    /// Shows the classic PHOTOREAL to compare.
    comparing: bool,
}

impl Page {
    /// Total navigable rows for the active tab (Preset + tab settings + BACK).
    pub fn row_count(&self) -> usize {
        tab_setting_count(self.tab) + 2
    }

    fn back_row(&self) -> usize {
        self.row_count() - 1
    }

    /// Number of rows inside the scrollable area (tab settings + BACK).
    fn list_len(&self) -> usize {
        tab_setting_count(self.tab) + 1
    }

    pub fn select_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.selected = self.selected.min(self.row_count() - 1);
            self.top = 0;
            self.scroll = 0.0;
            self.show();
        }
    }

    pub fn next_tab(&mut self) {
        self.select_tab(self.tab.next());
    }

    pub fn prev_tab(&mut self) {
        self.select_tab(self.tab.prev());
    }

    fn show(&mut self) {
        let max_top = self.list_len().saturating_sub(SHOWN);
        if self.selected == 0 {
            self.top = self.top.min(max_top);
            return;
        }
        let s = self.selected - 1;
        let min_top = (s + 1).saturating_sub(SHOWN);
        self.top = self.top.clamp(min_top, s.min(max_top));
    }
}

#[derive(Clone, Debug)]
pub struct Graphics {
    level: Level,
    quality: Quality,
    budget: MemoryBudget,
    pub gpu_culling: bool,
    pub leaves: f32,
    pub window_mode: WindowMode,
    pub resolution: usize,
    pub vsync: VsyncMode,
    pub fps_limit: u32,
    pub fov: f32,
    display_dirty: bool,
    /// Counts the changes, for the click and to know what is not saved.
    pub changes: u32,
    saved: u32,
    pub page: Option<Page>,
    pending_confirm: Option<PendingConfirm>,
    /// Where the settings are kept. `None` in tests and scripts.
    pub file: Option<PathBuf>,
    /// Smoothed time of a frame in milliseconds.
    frame_ms: f32,
    last: Option<Instant>,
}

impl Default for Graphics {
    fn default() -> Self {
        let budget = MemoryBudget::default();
        Self {
            level: Level::Toaster,
            quality: Quality::default(),
            budget,
            gpu_culling: false,
            leaves: 0.0,
            window_mode: WindowMode::Windowed,
            resolution: 0,
            vsync: VsyncMode::On,
            fps_limit: 0,
            fov: 70.0,
            display_dirty: false,
            changes: 0,
            saved: 0,
            page: None,
            pending_confirm: None,
            file: None,
            frame_ms: 0.0,
            last: None,
        }
    }
}

impl Graphics {
    pub fn level(&self) -> Level {
        self.level
    }

    #[cfg(test)]
    pub fn quality(&self) -> &Quality {
        &self.quality
    }

    /// Active automatic max-safe RAM cache budget (decoupled from GPU presets).
    pub fn memory_budget(&self) -> MemoryBudget {
        self.budget
    }

    pub fn mode(&self) -> GraphicsMode {
        if self.level == Level::Toaster { GraphicsMode::Toaster } else { GraphicsMode::Photoreal }
    }

    pub fn is_advanced(&self) -> bool {
        self.level != Level::Toaster && self.quality.advanced
    }

    /// Returns any pending display/window change so `main.rs` can apply it to `winit` & `Renderer`.
    pub fn take_display_change(&mut self) -> Option<(WindowMode, usize, VsyncMode)> {
        self.display_dirty.then(|| {
            self.display_dirty = false;
            (self.window_mode, self.resolution, self.vsync)
        })
    }

    fn is_extreme(level: Level, q: &Quality) -> bool {
        level == Level::Overdrive || (q.advanced && q.render_scale > 1.01)
    }

    fn needs_display_confirm(key: &str) -> bool {
        matches!(key, "window_mode" | "resolution")
    }

    fn snapshot_confirm(&self, reason: ConfirmReason) -> PendingConfirm {
        PendingConfirm {
            prev_level: self.level,
            prev_quality: self.quality,
            prev_leaves: self.leaves,
            prev_window_mode: self.window_mode,
            prev_resolution: self.resolution,
            reason,
            deadline: Instant::now() + Duration::from_secs(CONFIRM_SECS),
        }
    }

    /// Rough preset/settings VRAM footprint estimate in megabytes for the telemetry strip.
    pub fn estimated_vram_mb(&self) -> u32 {
        if self.level == Level::Toaster {
            return 160;
        }
        if !self.quality.advanced {
            return 260;
        }
        let q = &self.quality;
        let res_factor = match RESOLUTIONS.get(self.resolution).copied().unwrap_or((0, 0, "NATIVE")) {
            (w, h, _) if w >= 3840 && h >= 2160 => 2.25,
            (w, h, _) if w >= 2560 && h >= 1440 => 1.50,
            _ => 1.0,
        };
        let scale_mb = (q.render_scale * q.render_scale * 90.0 * res_factor).round() as u32;
        let shadow_mb = match q.shadow_size {
            0..=1024 => 16,
            1025..=2048 => 48,
            2049..=4096 => 160,
            _ => 560,
        };
        let gi_mb = match q.gi_mode {
            GiMode::Off => 0,
            GiMode::SsilvbAo => 32,
            GiMode::SsilvbHalf => 56,
            GiMode::SsilvbHigh => 96,
        };
        let fog_mb = match q.volumetric_fog {
            FroxelMode::Off => 0,
            FroxelMode::Low => 32,
            FroxelMode::High => 64,
        };
        let cloud_mb = match q.cloud_mode {
            CloudMode::VolumetricLow => 24,
            CloudMode::VolumetricHigh => 48,
            _ => 0,
        };
        320 + scale_mb
            + shadow_mb
            + gi_mb
            + fog_mb
            + cloud_mb
            + if q.world_gi { 64 } else { 0 }
            + if q.fft_ocean { 24 } else { 0 }
            + if q.reflections > 0 { 24 } else { 0 }
            + if q.far_shadows { 32 } else { 0 }
            + if q.impostors { 32 } else { 0 }
            + if q.dof != DofMode::Off { 12 } else { 0 }
            + if q.bloom_convolution { 8 } else { 0 }
    }

    pub fn choose(&mut self, level: Level) {
        if let Some(q) = level.quality() {
            // Frame rate target and RAM cache mode belong to the machine, not to the visual preset.
            let target_fps = if q.advanced { self.quality.target_fps } else { 0.0 };
            let cache_mode = self.quality.cache_mode;
            self.quality = Quality { target_fps, cache_mode, ..q };
            self.leaves = if level == Level::Overdrive { 32.0 } else { 0.0 };
        }
        self.level = level;
        self.changes += 1;
    }

    fn choose_interactive(&mut self, level: Level) {
        let prev_extreme = Self::is_extreme(self.level, &self.quality);
        let snap = self.snapshot_confirm(ConfirmReason::ExtremeGpu);
        self.choose(level);
        if Self::is_extreme(self.level, &self.quality) && !prev_extreme {
            self.pending_confirm = Some(snap);
        } else {
            self.pending_confirm = None;
        }
    }

    /// Next preset, or the one before.
    pub fn step(&mut self, forward: bool) {
        let n = Level::ALL.len();
        let next = match Level::ALL.iter().position(|&l| l == self.level) {
            Some(i) => (i + if forward { 1 } else { n - 1 }) % n,
            None => Level::ALL.iter().position(|&l| l == Level::High).unwrap_or(0),
        };
        if self.page.is_some() {
            self.choose_interactive(Level::ALL[next]);
        } else {
            self.choose(Level::ALL[next]);
        }
    }

    /// Changes one setting. The plain modes have none, so they become the closest preset that does.
    fn touch(&mut self) {
        if !self.quality.advanced {
            let cache_mode = self.quality.cache_mode;
            let base = if self.level == Level::Toaster { Quality::low() } else { Quality::high() };
            self.quality = Quality { cache_mode, ..base };
        }
        self.level = Level::Custom;
        self.changes += 1;
    }

    fn is_machine_setting(key: &str) -> bool {
        matches!(key, "ramcache" | "gpucull" | "window_mode" | "resolution" | "vsync" | "fps_limit" | "fov")
    }

    fn turn(&mut self, setting: usize, up: bool, around: bool) {
        let s = &SETTINGS[setting];
        let prev_extreme = Self::is_extreme(self.level, &self.quality);
        let prev_display = (self.window_mode, self.resolution);
        let snap_gpu = self.snapshot_confirm(ConfirmReason::ExtremeGpu);
        let snap_display = self.snapshot_confirm(ConfirmReason::DisplayChange);
        if Self::is_machine_setting(s.key) {
            // Machine/display settings are independent of GPU presets: keep current preset level untouched.
            let (i, n) = (s.place(self), s.values.len());
            let next = match (up, around) {
                (true, true) => (i + 1) % n,
                (true, false) => (i + 1).min(n - 1),
                _ => i.saturating_sub(1),
            };
            (s.set)(self, s.values[next]);
            self.changes += 1;
            if Self::needs_display_confirm(s.key) && (self.window_mode, self.resolution) != prev_display && self.page.is_some() {
                if let Some(p) = &mut self.pending_confirm {
                    p.deadline = Instant::now() + Duration::from_secs(CONFIRM_SECS);
                    p.reason = ConfirmReason::DisplayChange;
                } else {
                    self.pending_confirm = Some(snap_display);
                }
            }
            return;
        }
        self.touch();
        let (i, n) = (s.place(self), s.values.len());
        let next = match (up, around) {
            (true, true) => (i + 1) % n,
            (true, false) => (i + 1).min(n - 1),
            _ => i.saturating_sub(1),
        };
        (s.set)(self, s.values[next]);
        if Self::is_extreme(self.level, &self.quality) && !prev_extreme && self.page.is_some() {
            if let Some(p) = &mut self.pending_confirm {
                p.deadline = Instant::now() + Duration::from_secs(CONFIRM_SECS);
                p.reason = ConfirmReason::ExtremeGpu;
            } else {
                self.pending_confirm = Some(snap_gpu);
            }
        }
    }

    /// Sets one by its name in the file. `false` if there is no such setting.
    pub fn set(&mut self, key: &str, value: f32) -> bool {
        if !value.is_finite() {
            return false;
        }
        // Backwards compatibility for legacy `taa 0|1` lines in `graphics.txt` or scripts.
        if key == "taa" {
            self.touch();
            self.quality.aa = if value > 0.5 { AaMode::Taa } else { AaMode::Off };
            self.quality.taa = value > 0.5;
            return true;
        }
        // Backwards compatibility for legacy `heathaze 0|1` lines in `graphics.txt` or scripts.
        if key == "heathaze" {
            return self.set("heat_haze", value);
        }
        let Some(s) = SETTINGS.iter().find(|s| s.key == key) else { return false };
        if !Self::is_machine_setting(key) {
            self.touch();
        } else {
            self.changes += 1;
        }
        let (low, high) = (s.values[0], s.values[s.values.len() - 1]);
        (s.set)(self, value.clamp(low, high));
        true
    }

    /// The settings as they are kept in the file.
    pub fn text(&self) -> String {
        let mut out = format!("level {}\n", self.level.name());
        if self.level == Level::Custom {
            for s in SETTINGS {
                let _ = writeln!(out, "{} {}", s.key, (s.get)(self));
            }
        } else {
            if self.quality.target_fps > 0.0 {
                let _ = writeln!(out, "fps {}", self.quality.target_fps);
            }
            if self.quality.cache_mode != CacheMode::Auto {
                let _ = writeln!(out, "ramcache {}", self.quality.cache_mode as u32);
            }
            if self.gpu_culling {
                let _ = writeln!(out, "gpucull 1");
            }
            if self.window_mode != WindowMode::Windowed {
                let _ = writeln!(out, "window_mode {}", self.window_mode as u32);
            }
            if self.resolution != 0 {
                let _ = writeln!(out, "resolution {}", self.resolution);
            }
            if self.vsync != VsyncMode::On {
                let _ = writeln!(out, "vsync {}", self.vsync as u32);
            }
            if self.fps_limit != 0 {
                let _ = writeln!(out, "fps_limit {}", self.fps_limit);
            }
            if (self.fov - 70.0).abs() > 0.1 {
                let _ = writeln!(out, "fov {}", self.fov);
            }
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
                } else if key == "ramcache" && level != Level::Custom {
                    let mode = CacheMode::from_u32(v as u32);
                    self.quality.cache_mode = mode;
                    self.budget = MemoryBudget::detect(mode);
                } else if key == "gpucull" && level != Level::Custom {
                    self.gpu_culling = v > 0.5;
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

    /// Writes what has changed since the last time (never writes unconfirmed extreme settings).
    pub fn save(&mut self) {
        if self.pending_confirm.is_some() || self.saved == self.changes {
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
        let now = Instant::now();
        if let Some(last) = self.last.replace(now) {
            let ms = (now - last).as_secs_f32() * 1000.0;
            self.frame_ms += (ms - self.frame_ms) * if self.frame_ms == 0.0 { 1.0 } else { 0.06 };
        }
        // Auto-revert unconfirmed display or extreme GPU settings after 10 seconds so the player cannot get locked out.
        if self.pending_confirm.as_ref().is_some_and(|p| now >= p.deadline) {
            self.revert();
        }
        renderer.time_gpu(self.page.is_some());
        renderer.set_gpu_culling(self.gpu_culling);
        renderer.set_wetness(wetness(map).max(rain));
        renderer.set_snow_cover(matches!(map, MapId::Antarctica | MapId::EffectsLab | MapId::SnowTown) as u8 as f32);
        renderer.set_sea_scatter(sea_scatter(map));
        renderer.set_ocean_config(ocean_config(map));
        if self.page.is_some_and(|p| p.comparing) {
            renderer.set_quality(Quality { cache_mode: self.quality.cache_mode, ..Quality::default() });
            return GraphicsMode::Photoreal;
        }
        let mut scene_quality = self.quality;
        if map == MapId::Hollow {
            // Enclosed lighting uses fixed exposure. Local fixture halos replace full-screen bloom.
            scene_quality.auto_exposure = false;
            scene_quality.exposure *= 0.93;
            scene_quality.local_probes = false;
            scene_quality.bloom_levels = 0;
            scene_quality.bloom_convolution = false;
            // The post pass needs a real bloom texture for film halation.
            scene_quality.halation = 0.0;
        }
        renderer.set_quality(scene_quality);
        self.budget = renderer.memory_budget();
        self.mode()
    }

    /// Back to the settings from before the ones that wait for a yes. `false` if none do.
    pub fn revert(&mut self) -> bool {
        let Some(p) = self.pending_confirm.take() else { return false };
        (self.level, self.quality, self.leaves) = (p.prev_level, p.prev_quality, p.prev_leaves);
        if self.window_mode != p.prev_window_mode || self.resolution != p.prev_resolution {
            self.window_mode = p.prev_window_mode;
            self.resolution = p.prev_resolution;
            self.display_dirty = true;
        }
        self.changes += 1;
        true
    }

    pub fn update(&mut self, input: &InputState, mouse: (f32, f32)) {
        let Some(mut page) = self.page else { return };
        if let Some(pending) = &self.pending_confirm {
            if Instant::now() >= pending.deadline || input.is_key_just_pressed(KeyCode::Escape) {
                self.revert();
                return;
            }
            if input.is_key_just_pressed(KeyCode::Enter) || input.is_key_just_pressed(KeyCode::Space) {
                self.pending_confirm = None;
                return;
            }
            if input.left_just_pressed {
                match ui::answer_at(mouse) {
                    Some(0) => {
                        self.revert();
                        return;
                    }
                    Some(1) => {
                        self.pending_confirm = None;
                        return;
                    }
                    _ => {}
                }
            }
            return;
        }
        let pressed = |a: KeyCode, b: KeyCode| input.is_key_just_pressed(a) || input.is_key_just_pressed(b);
        page.comparing = input.is_key_down(KeyCode::KeyC);

        // Tab switching via Q/E, Tab / Shift+Tab, or mouse click on the 6-tab bar.
        if input.is_key_just_pressed(KeyCode::KeyQ) {
            page.prev_tab();
        } else if input.is_key_just_pressed(KeyCode::KeyE) {
            page.next_tab();
        } else if input.is_key_just_pressed(KeyCode::Tab) {
            if input.is_key_down(KeyCode::ShiftLeft) || input.is_key_down(KeyCode::ShiftRight) {
                page.prev_tab();
            } else {
                page.next_tab();
            }
        }
        if input.left_just_pressed {
            if let Some(i) = (0..Tab::ALL.len()).find(|&i| in_rect(mouse, tab_rect(i))) {
                page.select_tab(Tab::ALL[i]);
                self.page = Some(page);
                return;
            }
        }

        let rows = page.row_count();
        let back_row = page.back_row();
        if pressed(KeyCode::ArrowUp, KeyCode::KeyW) {
            page.selected = (page.selected + rows - 1) % rows;
            page.show();
        }
        if pressed(KeyCode::ArrowDown, KeyCode::KeyS) {
            page.selected = (page.selected + 1) % rows;
            page.show();
        }
        let max_top = page.list_len().saturating_sub(SHOWN);
        let top = page.top;
        page.scroll -= input.scroll_delta;
        let scroll_rows = page.scroll.trunc();
        page.scroll -= scroll_rows;
        page.top = (page.top as f32 + scroll_rows).clamp(0.0, max_top as f32) as usize;

        let mut change = match (pressed(KeyCode::ArrowLeft, KeyCode::KeyA), pressed(KeyCode::ArrowRight, KeyCode::KeyD)) {
            (true, _) => Some((false, false)),
            (_, true) => Some((true, false)),
            _ => None,
        };
        let mut confirmed = pressed(KeyCode::Enter, KeyCode::Space);

        // Pinned preset header hit-test.
        let preset_rect = [X + 0.008, PRESET_Y, W - 0.026, PRESET_H];
        if in_rect(mouse, preset_rect) {
            if input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed {
                page.selected = 0;
            }
            if input.left_just_pressed {
                if (VALUE_X..VALUE_X + 0.03).contains(&mouse.0) {
                    change = Some((false, false));
                } else {
                    confirmed = true;
                }
            }
        } else {
            let visible = page.list_len().min(SHOWN);
            let row = ((mouse.1 - ROW_Y) / ROW_H).floor();
            if (X..X + W).contains(&mouse.0) && row >= 0.0 && (row as usize) < visible {
                if input.mouse_delta.length_squared() > 0.0 || input.left_just_pressed || page.top != top {
                    page.selected = 1 + page.top + row as usize;
                }
                if input.left_just_pressed {
                    // The left end of the value goes back
                    let back = (VALUE_X..VALUE_X + 0.03).contains(&mouse.0);
                    if back && page.selected != back_row {
                        change = Some((false, false));
                    } else {
                        confirmed = true;
                    }
                }
            }
        }

        if confirmed && page.selected == back_row {
            self.page = None;
            return;
        }
        if let Some((up, around)) = change.or(confirmed.then_some((true, true))) {
            if page.selected == 0 {
                self.step(up);
            } else if page.selected != back_row {
                if let Some(idx) = tab_setting_index(page.tab, page.selected - 1) {
                    self.turn(idx, up, around);
                }
            }
        }
        self.page = Some(page);
    }

    pub fn render(&self, renderer: &mut Renderer) {
        let Some(page) = self.page else { return };
        ui::panel(renderer, [X, Y, W, H]);
        let left = X + 0.018;
        let end = X + W - 0.018;
        ui::text(renderer, "SETTINGS", left, Y + 0.012, 0.013, ui::CYAN);
        ui::heading(renderer, "GRAPHICS", left, Y + 0.032, 0.18, 0.038, INK);

        // Top-right live FPS and resolution summary
        let mut line = StackText::<96>::new();
        let fps = 1000.0 / self.frame_ms.max(0.01);
        let _ = write!(line, "{fps:.0} FPS");
        ui::right(renderer, line.as_str(), end, Y + 0.022, 0.0230, GREEN);
        line.clear();
        let (w, h) = renderer.drawn_size();
        let _ = write!(line, "{:.1} MS   {w}X{h}", self.frame_ms);
        ui::right(renderer, line.as_str(), end, Y + 0.049, 0.0140, DIM);

        // Persistent Preset Header (row 0)
        let preset_selected = page.selected == 0;
        let preset_rect = [X + 0.008, PRESET_Y, W - 0.026, PRESET_H];
        if preset_selected {
            let _ = ui::row(renderer, preset_rect, ui::Tone::Plain, true);
        } else {
            renderer.submit_hud_rect(preset_rect[0], preset_rect[1], preset_rect[2], preset_rect[3], ui::fade(ui::CYAN, 0.08));
        }
        let pty = PRESET_Y + (PRESET_H - 0.0165) * 0.5;
        ui::text_in(renderer, "PRESET", left, pty, VALUE_X - left - 0.006, 0.0165, AMBER);
        ui::center(renderer, self.level.label(), VALUE_X + VALUE_W * 0.5, pty - 0.001, 0.0155, AMBER);
        let arrow_col = if preset_selected { AMBER } else { ui::fade(AMBER, 0.55) };
        ui::text(renderer, "<", VALUE_X + 0.002, pty - 0.001, 0.0160, arrow_col);
        ui::right(renderer, ">", VALUE_X + VALUE_W - 0.002, pty - 0.001, 0.0160, arrow_col);

        // 6-Tab Category Bar
        for (i, &tab) in Tab::ALL.iter().enumerate() {
            ui::button(renderer, tab_rect(i), tab.short_label(), 0.0125, ui::Tone::Plain, tab == page.tab);
        }
        ui::section(renderer, page.tab.title(), left, 0.195, W - 0.036);

        // Scrollable Settings List for Active Tab + BACK
        let list_len = page.list_len();
        let tab_count = tab_setting_count(page.tab);
        let visible = list_len.min(SHOWN);
        for i in 0..visible {
            let slot = page.top + i;
            let row = 1 + slot;
            let y = ROW_Y + i as f32 * ROW_H;
            let selected = row == page.selected;
            let ty = y + (ROW_H - 0.0160) * 0.5;
            let mut color = INK;
            if selected {
                color = ui::row(renderer, [X + 0.008, y + 0.002, W - 0.026, ROW_H - 0.004], ui::Tone::Plain, true);
            } else if slot % 2 == 0 {
                renderer.submit_hud_rect(X + 0.008, y, W - 0.026, ROW_H, ui::fade(ui::CYAN, 0.045));
            }
            if slot == tab_count {
                ui::text(renderer, "BACK", left, ty, 0.0160, color);
                continue;
            }
            let Some(setting_idx) = tab_setting_index(page.tab, slot) else { continue };
            let s = &SETTINGS[setting_idx];
            ui::text_in(renderer, s.label, left, ty, VALUE_X - left - 0.006, 0.0158, color);
            let mut value = StackText::<32>::new();
            if !self.quality.advanced && !Self::is_machine_setting(s.key) {
                let _ = write!(value, "-");
            } else {
                s.write(self, &mut value);
                let n = s.values.len();
                let step = VALUE_W / n as f32;
                for k in 0..n {
                    let on = k <= s.place(self);
                    let tint = if selected { AMBER } else { ui::CYAN };
                    renderer.submit_hud_rect(VALUE_X + k as f32 * step, y + ROW_H - 0.0065, step - 0.002, 0.0025, if on { tint } else { ui::fade(FAINT, 0.40) });
                }
            }
            ui::center(renderer, value.as_str(), VALUE_X + VALUE_W * 0.5, ty - 0.002, 0.0150, color);
            if selected {
                ui::text(renderer, "<", VALUE_X + 0.002, ty - 0.002, 0.0155, AMBER);
                ui::right(renderer, ">", VALUE_X + VALUE_W - 0.002, ty - 0.002, 0.0155, AMBER);
            }
            for k in 0..s.cost {
                let heat = [1.0, 0.42 - 0.14 * k as f32, 0.05, 0.95];
                renderer.submit_hud_round([X + W - 0.038 + k as f32 * 0.006, y + ROW_H * 0.34, 0.0042, ROW_H * 0.32], 0.002, heat, heat);
            }
        }
        if list_len > SHOWN {
            let bar = SHOWN as f32 * ROW_H;
            let thumb = [X + W - 0.011, ROW_Y + bar * page.top as f32 / list_len as f32, 0.004, bar * SHOWN as f32 / list_len as f32];
            ui::well(renderer, [X + W - 0.011, ROW_Y, 0.004, bar]);
            renderer.submit_hud_round(thumb, 0.003, AMBER, AMBER);
        }

        // Hint & Cost Legend
        ui::line(renderer, left, 0.692, W - 0.036);
        let back_row = page.back_row();
        let hint = if page.selected == 0 {
            match self.level {
                Level::Toaster => "CLASSIC FAST MODE FOR VERY SLOW PCS (STILL USES FULL SAFE RAM)",
                Level::Classic => "CLASSIC PHOTOREAL: CRISP NATIVE LOOK WITHOUT ADVANCED POST-FX",
                Level::ClassicUltra => "ORIGINAL V0.1.8 ULTRA: FAST 100% NATIVE WITH 2D CLOUDS - SSR & PCSS",
                Level::Low => "100% NATIVE SOTA: PHYSICAL SKY - AGX - HEX-TILING (SCALE IS MANUAL)",
                Level::Medium => "100% NATIVE BALANCED: SSILVB AO - SKYLIGHTING - CAPSULES - SSR - TWINS",
                Level::High => "FORMER ULTRA UPGRADED: SSILVB GI - 3D CLOUDS - PCSS - HEAT HAZE",
                Level::Ultra => "NEXT-GEN AAA: 4096 SHADOWS - HIGH GI & 3D CLOUDS - LONG DISTANCES",
                Level::Overdrive => "PC DESTROYER: 150% SUPERSAMPLING - EXTREME PASSES - HIGH-END GPUS",
                Level::Custom => "YOUR OWN CUSTOM SETTINGS",
            }
        } else if page.selected == back_row {
            "THE SETTINGS ARE SAVED AUTOMATICALLY"
        } else {
            tab_setting_index(page.tab, page.selected - 1).map_or("", |idx| SETTINGS[idx].hint)
        };
        ui::paragraph(renderer, hint, left, 0.702, W - 0.036, 0.0145, if page.comparing { AMBER } else { GREEN });
        ui::text(renderer, "MARKS ON THE RIGHT: COST FOR THE GPU", left, 0.768, 0.0125, DIM);

        // Bottom Live Telemetry Strip (FPS / GPU ms / Preset VRAM Estimate / Memory)
        ui::well(renderer, [left, 0.790, W - 0.036, 0.098]);
        let tx = left + 0.010;
        let tw = W - 0.056;
        line.clear();
        let _ = write!(line, "{fps:.0} FPS  |  {:.1} MS  |  {w}X{h}  |  EST VRAM ~{} MB", self.frame_ms, self.estimated_vram_mb());
        ui::text_in(renderer, line.as_str(), tx, 0.800, tw, 0.0135, GREEN);
        line.clear();
        if let Some(t) = renderer.gpu_timer.as_ref().filter(|t| t.total_ms() > 0.0) {
            let (shd, ao, main, vol, post) = t.breakdown();
            let _ = write!(line, "GPU {:.1} MS: SHD {shd:.1}  AO {ao:.1}  MAIN {main:.1}  VOL {vol:.1}  POST {post:.1}", t.total_ms());
        } else {
            let _ = write!(line, "GPU PASS TIMINGS: LIVE TELEMETRY ACTIVE");
        }
        ui::text_in(renderer, line.as_str(), tx, 0.828, tw, 0.0130, ui::CYAN);
        line.clear();
        let _ = write!(
            line,
            "RAM CACHE: {:.1}/{:.1} GB  |  GAME {} MB  |  GPU {} MB",
            self.budget.target_mb as f32 / 1024.0,
            self.budget.total_mb as f32 / 1024.0,
            wiel_engine::memory::process_memory().private >> 20,
            renderer.memory_use().gpu() >> 20
        );
        ui::text_in(renderer, line.as_str(), tx, 0.856, tw, 0.0130, DIM);

        ui::keys(renderer, &[("Q/E/TAB", "TABS"), ("ARROWS", "CHANGE"), ("HOLD C", "COMPARE"), ("ESC", "BACK")], left, 0.914, 0.0125);
        if page.comparing {
            ui::notice(renderer, "PHOTOREAL (CLASSIC)", 0.060, 0.026, AMBER);
        }
        if let Some(p) = &self.pending_confirm {
            let left = p.deadline.saturating_duration_since(Instant::now()).as_secs() + 1;
            let mut msg = StackText::<96>::new();
            let _ = match p.reason {
                ConfirmReason::DisplayChange => write!(msg, "DISPLAY SETTINGS CHANGED. REVERTING AUTOMATICALLY IN {left} S."),
                ConfirmReason::ExtremeGpu => write!(msg, "THIS PRESET IS VERY HEAVY FOR THE GPU. IT GOES BACK BY ITSELF IN {left} S."),
            };
            ui::Dialog { icon: Icon::Warning, title: "KEEP THESE SETTINGS?", text: msg.as_str(), answers: ["ESC: REVERT", "ENTER: KEEP"], danger: false, chosen: 1 }.render(renderer);
        }
    }
}

/// How wet the ground of a map naturally is (plus live rain on top).
fn wetness(map: MapId) -> f32 {
    match map {
        MapId::NeonCity => 0.85,
        MapId::GraphicsLab => 0.72,
        MapId::Refinery => 0.55,
        MapId::AlienHive | MapId::XenomorphPrime | MapId::Blackstorm => 0.45,
        MapId::Jungle => 0.40,
        MapId::Fortress => 0.35,
        MapId::Normandy => 0.30,
        MapId::AnimLab => 0.28,
        MapId::ModelShowcase | MapId::TextureLab => 0.22,
        MapId::Amoeba => 0.25,
        _ => 0.0,
    }
}

/// Jerlov oceanographic deep-water scatter tint per map (linear RGB).
fn sea_scatter(map: MapId) -> Option<[f32; 3]> {
    match map {
        // Murky cold North Atlantic off Omaha Beach (not tropical).
        MapId::Normandy => Some([0.018, 0.046, 0.054]),
        // Silty emerald jungle river.
        MapId::Jungle => Some([0.015, 0.068, 0.036]),
        // Clear turquoise-emerald showcase river.
        MapId::GraphicsLab => Some([0.014, 0.072, 0.056]),
        // Icy deep polar slate.
        MapId::Antarctica => Some([0.012, 0.042, 0.072]),
        // Alien mineral sea.
        MapId::HiveWorld | MapId::Chimera | MapId::Terraformation => Some([0.022, 0.095, 0.088]),
        MapId::Amoeba => Some([0.010, 0.046, 0.046]),
        MapId::Devonian => Some([0.019, 0.052, 0.075]),
        _ => None,
    }
}

/// JONSWAP / TMA FFT ocean wave spectrum & coastal shoaling per map.
fn ocean_config(map: MapId) -> Option<OceanConfig> {
    match map {
        MapId::Carrier | MapId::Fortress => Some(OceanConfig::open_sea()),
        MapId::Normandy => Some(OceanConfig::coastal_shoaling()),
        MapId::BigCity | MapId::EmptyCity | MapId::GraphicsLab | MapId::Amoeba => Some(OceanConfig::calm_beach()),
        _ => None,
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
        assert_eq!(Level::ALL.len(), 8);
        for level in &Level::ALL[2..] {
            let mut g = Graphics::default();
            g.choose(*level);
            for s in SETTINGS {
                let v = (s.get)(&g);
                assert!(s.values.iter().any(|&x| (x - v).abs() < 1e-4), "{level:?}: {} = {v}", s.key);
                let mut copy = g.clone();
                (s.set)(&mut copy, v);
                assert_eq!((copy.quality, copy.leaves), (g.quality, g.leaves), "{}", s.key);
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
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!((g.level(), g.mode()), (Level::ClassicUltra, GraphicsMode::Photoreal));
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!((g.level(), g.mode()), (Level::Low, GraphicsMode::Photoreal));
        g.choose(Level::Ultra);
        let rows = g.page.unwrap().row_count();
        for k in 1..rows {
            key(&mut g, KeyCode::ArrowDown);
            let page = g.page.unwrap();
            assert_eq!(page.selected, k);
            assert!((page.top..page.top + SHOWN).contains(&(k - 1)));
        }
        key(&mut g, KeyCode::Enter);
        assert!(g.page.is_none());
        // Select RENDER SCALE on Display tab and step it down to 85%
        let scale_slot = (0..tab_setting_count(Tab::Display))
            .find(|&slot| tab_setting_index(Tab::Display, slot).is_some_and(|i| SETTINGS[i].key == "scale"))
            .unwrap();
        g.page = Some(Page { tab: Tab::Display, selected: 1 + scale_slot, ..Default::default() });
        key(&mut g, KeyCode::ArrowLeft);
        assert_eq!(g.level(), Level::Custom);
        assert_eq!(*g.quality(), Quality { render_scale: 0.85, ..Quality::ultra() });
        // A plain mode turns into one with settings
        g.choose(Level::Toaster);
        let aa_idx = SETTINGS.iter().position(|s| s.key == "aa").unwrap();
        g.turn(aa_idx, false, false);
        assert_eq!(g.quality().aa, AaMode::Fxaa);
    }

    #[test]
    fn every_setting_belongs_to_one_of_six_tabs() {
        assert_eq!(Tab::ALL.len(), 6);
        let mut seen = vec![0usize; SETTINGS.len()];
        let mut total = 0usize;
        for &tab in &Tab::ALL {
            let count = tab_setting_count(tab);
            assert!(count > 0, "tab {tab:?} should not be empty");
            total += count;
            for slot in 0..count {
                let idx = tab_setting_index(tab, slot).expect("slot must resolve");
                assert_eq!(SETTINGS[idx].tab, tab);
                seen[idx] += 1;
            }
            assert!(tab_setting_index(tab, count).is_none());
        }
        assert_eq!(total, SETTINGS.len());
        assert!(seen.iter().all(|&c| c == 1), "every setting must appear in exactly one tab");
    }

    #[test]
    fn tab_switching_wraps_and_clamps_row_selection() {
        let mut page = Page::default();
        assert_eq!(page.tab, Tab::Display);
        // Wrap backwards from Display -> Performance
        page.prev_tab();
        assert_eq!(page.tab, Tab::Performance);
        // Wrap forwards from Performance -> Display
        page.next_tab();
        assert_eq!(page.tab, Tab::Display);
        // Switch to Lighting (tallest tab), select last row, then switch to Performance (shortest tab)
        page.select_tab(Tab::Lighting);
        page.selected = page.row_count() - 1;
        page.show();
        assert!(page.selected > tab_setting_count(Tab::Performance) + 1);
        page.select_tab(Tab::Performance);
        assert_eq!(page.selected, page.row_count() - 1);
        assert_eq!(page.top, 0);

        // Keyboard Q / E / Tab / Shift+Tab navigation through Graphics::update
        let mut g = Graphics { page: Some(Page::default()), ..Default::default() };
        key(&mut g, KeyCode::KeyE);
        assert_eq!(g.page.unwrap().tab, Tab::Quality);
        key(&mut g, KeyCode::KeyQ);
        assert_eq!(g.page.unwrap().tab, Tab::Display);
        key(&mut g, KeyCode::Tab);
        assert_eq!(g.page.unwrap().tab, Tab::Quality);
        let mut shift_tab = InputState::default();
        shift_tab.handle_key(KeyCode::ShiftLeft, true);
        shift_tab.handle_key(KeyCode::Tab, true);
        g.update(&shift_tab, (0.9, 0.9));
        assert_eq!(g.page.unwrap().tab, Tab::Display);
    }

    #[test]
    fn display_mode_and_resolution_trigger_revert_dialog_and_revert_cleanly() {
        let mut g = Graphics { page: Some(Page { tab: Tab::Display, selected: 1, ..Default::default() }), ..Default::default() };
        // Row 1 on Display tab is DISPLAY MODE
        assert_eq!(SETTINGS[tab_setting_index(Tab::Display, 0).unwrap()].key, "window_mode");
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!(g.window_mode, WindowMode::Borderless);
        assert!(g.pending_confirm.is_some());
        assert_eq!(g.take_display_change(), Some((WindowMode::Borderless, 0, VsyncMode::On)));
        // Escape reverts cleanly and marks display_dirty again
        key(&mut g, KeyCode::Escape);
        assert_eq!(g.window_mode, WindowMode::Windowed);
        assert!(g.pending_confirm.is_none());
        assert_eq!(g.take_display_change(), Some((WindowMode::Windowed, 0, VsyncMode::On)));

        // Row 2 on Display tab is RESOLUTION
        g.page = Some(Page { tab: Tab::Display, selected: 2, ..Default::default() });
        assert_eq!(SETTINGS[tab_setting_index(Tab::Display, 1).unwrap()].key, "resolution");
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!(g.resolution, 1);
        assert!(g.pending_confirm.is_some());
        // Simulate countdown expiry -> auto-reverts cleanly
        g.pending_confirm.as_mut().unwrap().deadline = Instant::now() - Duration::from_secs(1);
        g.update(&InputState::default(), (0.9, 0.9));
        assert_eq!(g.resolution, 0);
        assert!(g.pending_confirm.is_none());

        // Confirming with Enter keeps the new display mode
        g.page = Some(Page { tab: Tab::Display, selected: 1, ..Default::default() });
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!(g.window_mode, WindowMode::Borderless);
        assert!(g.pending_confirm.is_some());
        key(&mut g, KeyCode::Enter);
        assert_eq!(g.window_mode, WindowMode::Borderless);
        assert!(g.pending_confirm.is_none());

        // Clicking KEEP button on the dialog also confirms
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!(g.window_mode, WindowMode::Fullscreen);
        assert!(g.pending_confirm.is_some());
        let [bx, by, bw, bh] = ui::ANSWERS[1];
        let mut click = InputState::default();
        click.handle_mouse_button(winit::event::MouseButton::Left, true);
        g.update(&click, (bx + bw * 0.5, by + bh * 0.5));
        assert_eq!(g.window_mode, WindowMode::Fullscreen);
        assert!(g.pending_confirm.is_none());
    }

    #[test]
    fn overdrive_requests_confirmation_and_reverts_on_escape() {
        let mut g = Graphics { page: Some(Page::default()), ..Default::default() };
        g.choose(Level::Ultra);
        key(&mut g, KeyCode::ArrowRight);
        assert_eq!(g.level(), Level::Overdrive);
        assert!(g.pending_confirm.is_some());
        key(&mut g, KeyCode::Escape);
        assert_eq!(g.level(), Level::Ultra);
        assert!(g.pending_confirm.is_none());
    }

    #[test]
    fn the_file_brings_back_the_same_settings() {
        let mut g = Graphics::default();
        for level in Level::ALL {
            g.choose(level);
            let mut other = Graphics::default();
            other.read(&g.text());
            assert_eq!((other.level(), other.quality(), other.leaves), (g.level(), g.quality(), g.leaves));
        }
        g.choose(Level::Medium);
        assert!(g.set("fps", 60.0) && g.set("grass", 2.8) && g.set("curve", 1.0) && g.set("leaves", 20.0) && !g.set("nothing", 1.0));
        let mut other = Graphics::default();
        other.read(&g.text());
        assert_eq!((other.level(), other.quality(), other.leaves), (g.level(), g.quality(), g.leaves));
        // Legacy `level maximum` maps cleanly to `Overdrive`
        let mut legacy = Graphics::default();
        legacy.read("level maximum\n");
        assert_eq!(legacy.level(), Level::Overdrive);
        // Broken files do no harm
        other.read("level nothing\nscale NaN\nscale 90\ngarbage\n\nao x\n");
        assert_eq!(other.quality().render_scale, 2.0);
    }

    #[test]
    fn display_and_resolution_settings_persist_without_breaking_toaster() {
        let mut g = Graphics::default();
        g.choose(Level::Toaster);
        assert!(g.set("window_mode", 1.0));
        assert!(g.set("resolution", 5.0));
        assert!(g.set("vsync", 2.0));
        assert!(g.set("fps_limit", 60.0));
        assert_eq!(g.level(), Level::Toaster);
        assert_eq!(g.take_display_change(), Some((WindowMode::Borderless, 5, VsyncMode::Off)));
        let mut reloaded = Graphics::default();
        reloaded.read(&g.text());
        assert_eq!(reloaded.level(), Level::Toaster);
        assert_eq!((reloaded.window_mode, reloaded.resolution, reloaded.vsync, reloaded.fps_limit), (WindowMode::Borderless, 5, VsyncMode::Off, 60));
    }

    #[test]
    fn classic_postfx_settings_round_trip_and_preserve_presets() {
        for level in [Level::Toaster, Level::Classic] {
            let mut g = Graphics::default();
            g.choose(level);
            let q = g.quality();
            assert_eq!(q.dof, DofMode::Off, "{level:?}");
            assert_eq!(q.lens_flare, LensFlareMode::Off, "{level:?}");
            assert_eq!(q.chroma, 0.0, "{level:?}");
            assert!(!q.lens_drops, "{level:?}");
            assert!(!q.heat_haze, "{level:?}");
            assert_eq!(q.shockwave, ShockwaveMode::Off, "{level:?}");
            assert!(!q.lens_warp, "{level:?}");
            assert!(!q.dither, "{level:?}");
            assert!(!q.bloom_convolution, "{level:?}");
        }

        let mut g = Graphics::default();
        g.choose(Level::High);
        assert!(g.set("dof", 3.0));
        assert!(g.set("dof_strength", 1.25));
        assert!(g.set("lens_flare", 3.0));
        assert!(g.set("chroma", 1.0));
        assert!(g.set("lens_drops", 1.0));
        assert!(g.set("heat_haze", 1.0));
        assert!(g.set("shockwave", 2.0));
        assert!(g.set("lens_warp", 1.0));
        assert!(g.set("dither", 1.0));
        assert!(g.set("bloom", 7.0));

        let q = g.quality();
        assert_eq!(q.dof, DofMode::Full);
        assert_eq!(q.dof_strength, 1.25);
        assert_eq!(q.lens_flare, LensFlareMode::Anamorphic);
        assert_eq!(q.chroma, 1.0);
        assert!(q.lens_drops);
        assert!(q.heat_haze);
        assert_eq!(q.shockwave, ShockwaveMode::High);
        assert!(q.lens_warp);
        assert!(q.dither);
        assert!(q.bloom_convolution);
        assert_eq!(q.bloom_levels, 6);

        let mut reloaded = Graphics::default();
        reloaded.read(&g.text());
        assert_eq!(reloaded.level(), Level::Custom);
        assert_eq!(reloaded.quality(), g.quality());

        // Legacy `heathaze` alias forwards to `heat_haze`
        assert!(reloaded.set("heathaze", 0.0));
        assert!(!reloaded.quality().heat_haze);
        assert!(reloaded.set("heathaze", 1.0));
        assert!(reloaded.quality().heat_haze);
    }
}
