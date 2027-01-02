# Classic Post-Processing & Lens Effects Plan

> **Scope**: Implement the remaining classic real-time post-processing and camera-lens effects in `wiel-engine` (`post.wgsl` + `Quality`) and expose every effect as an individual, zero-cost-when-off setting in `wiel-rts` (`Esc -> SETTINGS -> GRAPHICS -> POST-FX` and `graphics.txt`).
> **Core Rule**: `TOASTER` and `PHOTOREAL (CLASSIC)` remain untouched (0 extra passes, 0 extra VRAM, 0 extra frame time). Every effect defaults cleanly per preset (`LOW` through `OVERDRIVE`) and can be toggled or tuned independently in advanced graphics.

---

## 1. Current Baseline (Already Shipped)

`wiel-engine` (`v0.1.33`) and `src/game/graphics.rs` (`Tab::PostFx`) already provide:
- **HDR Pyramidal Bloom** (`bloom`: OFF / LOW / MEDIUM / HIGH) + **Film Halation** (`halation`)
- **Per-Object Motion Blur** (`blur` + `velocity` motion vectors)
- **TAA / FXAA + Contrast-Adaptive Sharpen** (`aa`, `sharpen`)
- **Tone Mapping** (`curve`: ACES, AgX, Neutral), **Color Grading** (`grade`), **Auto Exposure** (`autoexp`), Exposure, Display Gamma, Contrast, Saturation
- **Vignette** (`vignette`) and **Film Grain** (`grain`)
- **Scene/Lighting Passes**: Light Shafts (God Rays), SSILVB/SSAO + Contact Shadows, Rough SSR, Froxel Volumetric Fog, and underwater caustics.

---

## 2. Missing Classic Effects & Engine/Game Split

| # | Effect | Engine (`wiel-engine`) | Game (`wiel-rts`) | GPU Cost (`0..3`) | Target Presets |
|---|---|---|---|---|---|
| 1 | **Depth of Field (DOF / Bokeh)** | Half-res CoC + separable / 16-tap bokeh gather + near-field bleed in `post.wgsl`; focus distance + aperture in `Quality` / `SceneLook` | Auto-focus on ADS / binoculars / cinematics / Devonian close-up; manual toggle + strength in `POST-FX` | 2 | `HIGH` (subtle ADS/cine), `ULTRA`, `OVERDRIVE` |
| 2 | **Lens Flare & Anamorphic Streaks + Lens Dirt** | Screen-space sun & bright-light ghost/halo pass from bloom downsample mip + procedural lens-dirt mask | Sun visibility occlusion + explosion flare triggers; toggle & intensity in `POST-FX` | 1 | `MEDIUM`, `HIGH`, `ULTRA`, `OVERDRIVE` |
| 3 | **Chromatic Aberration** | Radial RGB channel offset at screen edges in final grade pass (0 extra render pass) | Subtle optical fringe + transient impact/explosion/damage impulse; slider in `POST-FX` | 0 | `HIGH` (low), `ULTRA`, `OVERDRIVE` |
| 4 | **Lens Water / Rain / Blood Droplets** | Screen-space animated refractive droplet normal + streak overlay in `post.wgsl` (`wet_lens`, `rain_lens`, `blood_lens`) | Triggered on surfacing/breaching in `DEVONIAN REEF` & universal swimming, heavy rain (`weather.rs`), and low-HP hits | 1 | `LOW`..`OVERDRIVE` (gameplay-driven, toggleable) |
| 5 | **Heat Haze & Underwater Refraction** | Depth-aware UV perturbation in `post.wgsl` (rising thermal shimmer over fire/explosions + subtle caustic refraction when `eye.y < water_y`) | Emit heat-haze spheres from fires, jet exhausts, and blasts; automatic underwater shimmer in `DEVONIAN REEF`, `WATER LAB`, `AMOEBA` | 1 | `MEDIUM`, `HIGH`, `ULTRA`, `OVERDRIVE` |
| 6 | **Radial / Shockwave Blur** | Radial velocity-free zoom blur + expanding ring refraction around a screen-space blast epicenter | Triggered by nearby explosions (`ordnance.rs`), heavy artillery (`OMAHA BEACH`), and sprint/breach bursts | 0 | `LOW`..`OVERDRIVE` (event-driven, toggleable) |
| 7 | **Optical Lens Distortion (Barrel)** | Mild radial UV warp in final composite pass (0 extra pass) | Enabled automatically for bodycam (`gear.rs`) and tactical visors; optional slider for cinematic view | 0 | Visor/bodycam only by default |
| 8 | **Anti-Banding Dithering** | Interleaved gradient noise (`1/255` luma dither) before sRGB output in `post.wgsl` | Always on in advanced presets (eliminates banding in dark night skies and deep water like `DEVONIAN REEF`) | 0 | `LOW`..`OVERDRIVE` |
| 9 | **FFT Convolution Bloom** | Compute radix-2 FFT aperture diffraction kernel (Phase 4 `OVERDRIVE` option) | Selectable as `BLOOM -> CONVOLUTION` for dedicated GPUs | 3 | `OVERDRIVE` |

---

## 3. Advanced Graphics Menu Exposure (`src/game/graphics.rs`)

All new settings live under **`Esc -> SETTINGS -> GRAPHICS -> POST-FX`** (`Tab::PostFx`) and persist in `graphics.txt` + sandbox console (`gfx <key> <value>`):

| Key (`graphics.txt` / console) | Menu Label | Unit / Values | Cost | Description |
|---|---|---|---|---|
| `dof` | `DEPTH OF FIELD` | `OFF / ADS / CINEMATIC / FULL` (`0..3`) | 2 | Bokeh background blur when aiming, in cinematics, or continuously |
| `dof_strength` | `DOF APERTURE` | `25%..150%` | 0 | Blur radius / shallow focus intensity |
| `lens_flare` | `LENS FLARE` | `OFF / SUBTLE / CINEMATIC / ANAMORPHIC` (`0..3`) | 1 | Optical sun ghosts, streaks and lens dirt on bright highlights |
| `chroma` | `CHROMATIC ABERRATION` | `0% / 25% / 50% / 100%` | 0 | Subtle RGB prism fringe at screen edges and blast impacts |
| `lens_drops` | `LENS DROPLETS` | `OFF / ON` | 1 | Water droplets on surfacing, rain streaks, and combat splatter |
| `heat_haze` | `HEAT & WATER HAZE` | `OFF / ON` | 1 | Thermal shimmer over fire/exhaust and gentle underwater refraction |
| `shockwave` | `IMPACT & SHOCKWAVE BLUR` | `OFF / LOW / HIGH` (`0..2`) | 0 | Radial blast blur and pressure-wave distortion near explosions |
| `lens_warp` | `VISOR LENS DISTORTION` | `OFF / ON` | 0 | Subtle barrel curvature on bodycam and tactical optics |
| `dither` | `ANTI-BANDING DITHER` | `OFF / ON` | 0 | Eliminates color banding in deep water and night skies |

---

## 4. Phased Implementation Plan

### Phase A — Zero-Pass Composite Effects (`wiel-engine` `v0.1.34`, ~0.1 ms on UHD 620)
1. **Anti-Banding Dithering**, **Chromatic Aberration**, **Optical Lens Distortion**, and **Radial / Shockwave Blur** inside the existing final composite pass of `post.wgsl` (`q5` / `q6` uniform slots).
2. Wire blast epicenter + intensity from `ordnance.rs` and bodycam warp from `gear.rs`.
3. Expose `chroma`, `shockwave`, `lens_warp`, and `dither` in `Tab::PostFx` (`src/game/graphics.rs`).

### Phase B — Environmental & Lens Optics (`wiel-engine` `v0.1.35`, ~0.4–0.8 ms on UHD 620)
1. **Lens Water / Rain / Blood Droplets**: procedural falling droplet normal/refraction shader in `post.wgsl`, driven by `SceneLook::lens_wetness` (spiked to `1.0` and decaying over 3.5 s whenever the camera exits water in `DEVONIAN REEF` or universal swim, or sustained in rain).
2. **Heat Haze & Underwater Refraction**: screen-space UV perturbation driven by underwater depth (`eye.y < water_y`) and up to 8 projected fire/blast heat emitters.
3. **Lens Flare & Anamorphic Streaks + Lens Dirt**: reuse the existing bloom quarter-res/eighth-res downsample chain so total cost stays under 0.4 ms.
4. Expose `lens_flare`, `lens_drops`, and `heat_haze` in `Tab::PostFx`.

### Phase C — Depth of Field & `OVERDRIVE` Convolution Bloom (`wiel-engine` `v0.1.36`)
1. **Bokeh Depth of Field (DOF)**: half-res Circle-of-Confusion (`Rgba16Float`), 16-tap Vogel-disk bokeh gather with near/far separation, and smooth edge composite in `post.wgsl`. Auto-focuses on raycast/aim point in ADS (`player.rs`), cinematic target, or Dunkleosteus in `DEVONIAN REEF`.
2. **FFT Convolution Bloom** (`OVERDRIVE` only, guarded by Windows TDR-safe dispatch sizing).
3. Expose `dof`, `dof_strength`, and `bloom -> CONVOLUTION` in `Tab::PostFx`.

---

## 5. Verification & Acceptance Criteria

- **Parity & Zero-Overhead Guard**: `TOASTER` and `PHOTOREAL (CLASSIC)` produce pixel-identical output and zero extra GPU time when all new effects are off.
- **Performance Budget (Intel UHD 620, 720p)**:
  - Phase A combined: `< 0.15 ms` GPU time.
  - Phase B combined: `< 0.85 ms` GPU time.
  - Phase C DOF (half-res): `< 1.40 ms` GPU time.
- **Headless Visual Tours**:
  - `sandbox/postfx_tour.txt` exercising each setting (`OFF` vs `ON` / `HIGH`) on `NEON SQUARE` (lens flare + chroma + halation), `DEVONIAN REEF` (underwater refraction + anti-banding + surfacing lens water drops), `EFFECTS LAB` (shockwave blur + heat haze), and `TOWN` (ADS Depth of Field).
- **Persistence**: Every new key round-trips cleanly through `graphics.txt` save/load unit tests in `src/game/graphics.rs`.
