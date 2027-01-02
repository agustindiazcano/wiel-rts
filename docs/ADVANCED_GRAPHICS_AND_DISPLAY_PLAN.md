# Advanced Graphics & Display Options Plan

> **Scope**: Expand `Esc -> SETTINGS -> GRAPHICS` into a full PC display & advanced graphics suite: window/fullscreen mode, resolution & monitor selection, VSync / frame-rate cap, FOV & image calibration, categorized advanced rendering tabs (Shadows, GI/AO, POM steps, Water, Atmosphere, Post-FX, Culling/Performance), live GPU/VRAM readout, and safe auto-revert confirmation.
> **Split**: Reusable `Quality` knobs, `PresentMode` / surface reconfiguration, POM step scaling, and GPU timing telemetry live in **`wiel-engine`**; window management (`winit`), `graphics.txt` persistence, categorized UI tabs, presets, and `gfx` console commands live in **`wiel-rts`**.

---

## 1. Current Baseline Audit (`src/game/graphics.rs`, `src/main.rs`)

- **Display**: Window launches maximized or fixed size via CLI; there is **no in-game resolution picker**, **no Windowed / Borderless / Exclusive Fullscreen toggle**, **no VSync / PresentMode toggle**, and **no FPS cap** (only `target_fps` dynamic resolution scaling).
- **UI Layout**: `graphics.rs` uses a single flat scrolling list of all settings (`SETTINGS`), which gets long as new SOTA options are added (`WaterRefraction`, `FroxelMode`, `WorldGI`, `POM steps`, `Wildlife`, etc.).
- **Safety**: `pending_confirm` already implements a 10-second revert dialog for extreme GPU presets (`OVERDRIVE` / `render_scale > 1.01`), which can be reused directly for display/resolution changes!

---

## 2. Display & Window Settings (`DISPLAY` Tab)

| Setting | Key (`graphics.txt`) | Values | Engine / Window Integration |
| --- | --- | --- | --- |
| **Display Mode** | `window_mode` | `WINDOWED`, `BORDERLESS`, `FULLSCREEN` | `winit::window::Window::set_fullscreen(None / Borderless / Exclusive)` |
| **Resolution** | `resolution` | Native monitor modes + standard list (`960×540`, `1280×720`, `1366×768`, `1600×900`, `1920×1080`, `2560×1440`, `3840×2160`, plus detected `monitor.video_modes()`) | `Window::request_inner_size` (Windowed) or `Exclusive(video_mode)` / render target scale (Borderless) + `Renderer::resize` |
| **Monitor** | `monitor` | `PRIMARY` + detected monitors (`MONITOR 1..N`) | `event_loop.available_monitors()` |
| **VSync / Present** | `vsync` | `ON (FIFO)`, `ADAPTIVE (MAILBOX)`, `OFF (IMMEDIATE)` | `Renderer::set_present_mode(wgpu::PresentMode)` — falls back gracefully to supported adapter modes |
| **FPS Limit** | `fps_limit` | `OFF`, `30`, `45`, `60`, `75`, `90`, `120`, `144`, `240` | Hybrid sleep + spin-wait frame pacer in `src/main.rs` (0 CPU overhead when `OFF`) |
| **Field of View** | `fov` | `55°` – `110°` (step `5°`, default `70°` / `75°`) | Applied to perspective camera in `Game::render` (separate or offset for 1st/3rd person) |
| **HUD Scale** | `hud_scale` | `75%` – `150%` (step `5%`) | Scales 2D UI & HUD layout metrics for 720p laptops through 4K monitors |

- **10-Second Safe Revert**: Changing `window_mode`, `resolution`, or `monitor` triggers the existing `KEEP THESE SETTINGS? (ESC: REVERT / ENTER: KEEP)` 10-second countdown so an unsupported fullscreen mode never soft-locks the user.

---

## 3. Categorized Advanced Graphics Tabs (`Esc -> SETTINGS -> GRAPHICS`)

Replace the single flat list with **6 clean tabs** (mouse click or `Q`/`E` / `Tab`) plus a persistent **Preset Header** (`TOASTER` → `OVERDRIVE` / `CUSTOM`) and a live **GPU / FPS / VRAM telemetry strip** at the bottom:

1. **`DISPLAY`**: Display Mode, Resolution, Monitor, VSync, FPS Limit, Render Scale (`50%..200%` + quick labels `PERF 67% / BALANCED 75% / QUALITY 85% / NATIVE 100% / SUPER 150%`), Dynamic Target FPS, FOV, HUD Scale.
2. **`QUALITY & GEOMETRY`**: Texture Pack (`PROCEDURAL` / `HD PACK`), Anisotropic Filtering (`1×..16×`), POM Relief (`OFF / LOW 8 / MED 12 / HIGH 16 / ULTRA 24` steps), POM Self-Shadowing, Surface Detail / Hex-Tiling, Shader Twins (`< 8 m` micro-detail), Mesh Detail, Draw Distance, Detail Distance, Foliage Density, Octahedral Impostors, Wildlife Density.
3. **`LIGHTING & SHADOWS`**: Shadow Resolution (`1024..8192`), Shadow Filter (`HARD / PCF / PCSS`), Far Shadows (`170 m` 2×2 PCF), Contact Shadows, Capsule Shadows, GI & AO Mode (`OFF / SSILVB AO / SSILVB HALF / SSILVB HIGH`), World SDF GI, Skylighting, Local Env Probes, Reflections (`OFF..64 steps`), Rough SSR, SRS Local Lights Budget, LTC Area Lights, Smoke Shadows.
4. **`WATER & ATMOSPHERE`**: FFT Ocean (`ON/OFF`), Water Refraction (`ON/OFF`), Wet Surfaces, Rain Ripples, Cloud Mode (`OFF / 2D / VOLUMETRIC LOW / VOLUMETRIC HIGH`), Cloud Shadows, Physical Sky, Height Fog, Volumetric Froxel Fog (`OFF / LOW / HIGH`), Light Shafts (`0..32`), Heat Haze, Smoke Sheets, Snow & Ice Shaders.
5. **`POST-FX & COLOR`**: Anti-Aliasing (`OFF / FXAA / TAA`), Per-Object Velocity, Sharpen (Post-Tonemap CAS `0..100%`), Tonemap (`AgX / ACES / NEUTRAL`), Color Grade (`NEUTRAL / TACTICAL / FILMIC / VIBRANT / GRITTY`), Auto-Exposure (`ON/OFF`), Exposure, Brightness/Gamma, Contrast, Saturation, Bloom Levels (`0..6`), Halation, Motion Blur, Vignette, Film Grain.
6. **`PERFORMANCE`**: GPU Occlusion Culling (`HI-Z`), CPU Occlusion Assist (`OFF / AUTO / ON`), RAM Cache Policy (`AUTO / LOW / HIGH`), GPU Particles, Combat Decals, Live GPU Pass Timings overlay toggle (`F3` / HUD mini-graph).

---

## 4. Engine Additions Required (`wiel-engine`)

1. **`Renderer::set_present_mode(&mut self, mode: wgpu::PresentMode)`**: queries `surface_caps.present_modes`, picks the requested mode (or nearest supported fallback), and reconfigures the surface cleanly.
2. **`Quality::pom_steps: u32`** (`0 / 8 / 12 / 16 / 24`): scales `parallax_occlusion_uv` step count by preset (`8` Medium, `12` High, `16` Ultra, `24` Overdrive) and exposes it in the `QUALITY` tab.
3. **`Quality::gamma: f32`** (`0.75..1.35`, default `1.0`): wired into `post.wgsl` final grading pass for display brightness calibration.
4. **Live Cost Estimator**: expose per-preset / per-setting estimated VRAM and GPU ms delta in the Graphics UI so players on integrated GPUs (e.g. Intel UHD 620) immediately see the impact of each toggle.

---

## 5. Sequenced Rollout

1. **Phase 1 (Display & Window Controls)**: Add `window_mode`, `resolution`, `monitor`, `vsync` (`Renderer::set_present_mode`), `fps_limit`, and `fov` with `graphics.txt` persistence and 10-second auto-revert confirmation.
2. **Phase 2 (Categorized 6-Tab Graphics UI)**: Refactor `graphics.rs::Page` into 6 clean tabs with mouse + keyboard navigation, Hold-`C` live A/B compare, and bottom FPS/GPU/VRAM readout.
3. **Phase 3 (Advanced Engine Knobs)**: Add `Quality::pom_steps` (preset-scaled POM) and `Quality::gamma` in `wiel-engine`, wire into `QUALITY` / `POST-FX` tabs, and verify headless `gfx` console parity + save/reload roundtrip.
