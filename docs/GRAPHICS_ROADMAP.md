# Next-Gen SOTA Graphics & Adaptive RAM Architecture Roadmap

> **Scope**: Architecture, research synthesis, and phased implementation plan for upgrading `wiel-engine` (`v0.1.8+`) and `wiel-rts` to a 6-preset SOTA real-time rendering pipeline — scaling cleanly from integrated GPUs (Intel UHD 620) to high-end dedicated GPUs (`OVERDRIVE`), paired with an Automatic Max-Safe RAM caching system decoupled from GPU presets.
> **Boundary (`AGENTS.md`)**: All reusable render passes, shaders, denoising, upscaling, and memory-budget primitives belong in `wiel-engine`. Game-specific presets UI, `graphics.txt`, per-map weather/wetness/water scatter, and world/entity cache sizing belong in `wiel-rts`.

---

## 1. Baseline Audit (`wiel-engine v0.1.8` + `wiel-rts`)

### What `ULTRA` / `MAXIMUM` Already Has
- **Pipeline**: Fragment-based forward HDR (`Rg11b10Ufloat` / `Rgba16Float`), depth prepass, checkerboard min/max half-res depth (`R32Float`), dynamic resolution `Governor` (`HOLD FRAME RATE`), 30 live settings in `src/game/graphics.rs`, `C` live compare against classic `PHOTOREAL`, and live GPU timer.
- **Shadows**: Near shadow map (`1024..4096`, `±42 m`, cached static + dynamic, `Depth16Unorm`), static far shadow map (`2048`, `±170 m`, 1-tap), `PCSS` (`8` blocker + `12` PCF taps), half-res 8-step screen-space contact shadows, and 2D scrolling `cloud_shade`.
- **AO & Indirect**: Half-res SAO (`6..24` taps) + Jimenez 2016 multi-bounce colored AO + specular AO; 2-color hemisphere ambient + constant ground bounce; `128x128` octahedral sky capture (`sky_image`, cached 24 frames) for specular IBL.
- **Reflections & Materials**: Half-res SSR (`8..40` steps, reading `last_frame`, fades out at roughness `0.22..0.42`), GGX BRDF + Karis split-sum env BRDF, 8-step POM on 7 materials (`12..34 m`), anti-tiling macro fetch + close micro-grain, flat-ground wetness (`geo_n.y > 0.6`), thin-leaf Beer-Lambert transmission, warm skin wrap-diffuse, procedural zero-geometry window interiors (`MAT_ROOM`), Beer-Lambert water + sine caustics, and optional `512x512` CC0 HD texture pack (`hd_pack.wtx`).
- **Atmosphere & Post**: Analytic height fog (`air()`), quarter-res sun light shafts (`8..24` steps, max `75 m`), 2-sample planar sky clouds, camera-only TAA (16 Halton jitter, Catmull-Rom history, variance clamp) + 4-tap CAS sharpen, 6-mip Karis/Jimenez bloom, camera-only motion blur, and `ACES` / `AgX` / `Neutral` tonemapping.

### Measured Baseline Cost (Intel UHD 620, 1920x1009, ms/frame)
`TOASTER`: 6.4–7.0 ms | `PHOTOREAL (CLASSIC)`: 10.5–15.2 ms | `LOW`: 12.9–14.6 ms | `MEDIUM`: 17.5–20.3 ms | `HIGH`: 24.8–28.6 ms | `ULTRA`: 36.6–43.1 ms | `MAXIMUM`: 47.4–53.5 ms.

### Key Gaps Identified
1. **No per-object velocity / motion vectors**: TAA and motion blur only track camera motion, causing ghosting on moving units/vehicles/foliage and preventing aggressive temporal denoising. No FXAA fallback when TAA is off.
2. **No Global Illumination / Skylighting / Local Reflections**: Open-sky `sky_image` illuminates and reflects even inside buildings, alleys, and under roofs; no indirect diffuse color bounce; SSR vanishes past roughness `0.42`.
3. **Local light limits**: Hard cap of **12** unrolled point lights, diffuse-only wrapped Lambert with crude fake specular, no inverse-square physical falloff, no fog scattering, no spotlights for ally flashlights, and no local shadows.
4. **Atmosphere & volumetric limits**: Heuristic sky gradient (no Rayleigh/Mie LUT), `cloud_shade` decoupled from sky clouds, unjittered quarter-res light shafts capped at `75 m` ignoring `far_shadow_map`, planar 2D clouds only, and `WeatherShow` wired only on editor custom maps.
5. **Material, foliage & water limits**: Single-scattering GGX (energy loss on rough metals), no geometric specular anti-aliasing, POM lacks self-shadowing, wetness lacks raindrop ripples and skips characters/vehicles and most maps, `vs_shadow` ignores wind sway, no grass collision, no decals, `512x512` uncompressed RGBA8 in VRAM, hardcoded tropical sea `SCATTER` color, and no depth-buffer shoreline foam.
6. **Memory underutilization**: Streaming/entity caps are tuned for minimal RAM even on 32 GB machines (`BIG CITY` interiors are discarded on exit; blocks/vegetation reload on the fly; static shadows rebuild every 4 m / 16 m; corpses capped at 36).

---

## 2. Research Synthesis: Minecraft, Skyrim & 2023–2026 SOTA Papers

### Lessons from Low-Spec Visual Leaders
- **Minecraft Shaders** (*Complementary Unbound/Reimagined*, *Photon*, *Bliss*, *BSL*, *MakeUp - Ultra Fast*, *Sildur's*, *Distant Horizons*, *LabPBR*):
  - Near-zero-cost visual multipliers carry `LOW` presets even when heavy passes are off: physical Rayleigh/Mie sky LUT + aerial perspective, filmic tonemapping (`AgX`) + warm/cool ambient split, Beer-Lambert depth tint + Fresnel sky reflection on water, and wetness gloss/porosity darkening.
  - Quarter/half-res raymarching with blue-noise jitter and 4–8 frame temporal accumulation cuts volumetric cloud/fog/AO cost by 4x–16x.
- **Skyrim Modern Stack** (*Community Shaders*, *Cathedral/Azurite Weathers*, *VRAMr*, *PGPatcher*):
  - Modular opt-in architecture + live per-feature millisecond profiler (`F10`) delivers ~85–90% of ENB quality at a fraction of the FPS cost.
  - Frame-amortized **Skylighting** (world-space sky visibility gating ambient light, reflections, and rain wetness under roofs) and staggered **Dynamic Cubemaps** keep frame times flat.
  - **Terrain Blending**, **Grass Collision**, **Wetness Effects** (with ripples and occlusion), and **BC7-compressed** textures beat brute-force uncompressed 4K assets.

### Selected 2023–2026 SOTA Real-Time Rendering Papers
Every technique below runs on standard Vulkan/DX12/`wgpu` pipelines **without requiring dedicated hardware ray-tracing cores** (RT hardware remains optional future work):

| Technique | Source / Paper | Why It Wins for Wiel Engine | Target Tier |
|---|---|---|---|
| **Geometric Specular Anti-Aliasing** | Tokuyoshi / Kaplanyan (*JCGT*) | ~3 ALU lines using `dpdx(N)`/`dpdy(N)` to widen GGX roughness; kills shimmering specular fireflies on guns, cars, and wet roads even at 65% scale. | `LOW`+ (Phase 1) |
| **Multi-Scattering GGX** | Turquin / Karis | ~3 ALU ops reusing our existing Karis `(scale, bias)` env BRDF (`E = scale + bias`); fixes energy loss on rough metals, armor, and concrete. | `LOW`+ (Phase 1) |
| **Hex-Tiling** | Mikkelsen / Heitz-Neyret | Breaks grid repetition on huge open terrains (`RED MESA`, `TERRAFORMATION`, `OMAHA BEACH`, `HIVE WORLD`) with zero extra VRAM. | `LOW`+ (Phase 1) |
| **Hashed Alpha Testing** | Wyman & McGuire (2024–2025) | Eliminates distant foliage/fence disappearance under mipmapping with zero OIT sorting; converges cleanly under STBN + TAA. | `LOW`+ (Phase 1) |
| **Spatiotemporal Blue Noise (STBN)** | NVIDIA / EA (2022–2024) | Compact `64x64x64` (~256 KB) 3D mask blue-noise distributed across space *and* time; makes 1–2 SPP PCSS, SSILVB, clouds, and shafts converge 2x–4x faster without flicker. | `LOW`+ (Phase 1) |
| **Smart Governor (`LUT-Opt`)** | SIGGRAPH 2024–2025 | Sub-0.1 ms lookup table trims least-perceptible costs (volumetric steps → SSR → SSILVB) before dropping `render_scale` under load spikes. | `LOW`+ (Phase 1) |
| **SGSR 2-Style Temporal Upscaling** | Qualcomm *SGSR 2* (2024) | Mobile/iGPU-oriented TAAU (depth-disocclusion rejection, Lanczos-like kernel, luma clamping, integrated sharpen); makes 65–80% scale look near-native. | `LOW`+ (Phase 2) |
| **Two-Pass Hi-Z GPU Occlusion Culling** | Modern Vulkan/`wgpu` GPU-driven pipelines | Builds Hi-Z mip pyramid from existing depth prepass to cull occluded `BIG CITY` / `TOWN` blocks & props directly on GPU (`multi_draw_indexed_indirect`) with zero popping. | `LOW`+ (Phase 2) |
| **SSILVB (Visibility Bitmask AO+GI)** | Therrien, Levesque & Gilet (2023, *arXiv:2301.11376*) | Uses a 32-bit `u32` horizon bitmask (`countOneBits`) with finite surface thickness; solves **AO + Directional AO + Bent Normals + 1-bounce SSGI** in a single pass with **zero dark halos** on thin objects (rifles, limbs, fences, foliage). | `MEDIUM`+ (Phase 2) |
| **SVGF / ReBLUR-Style Denoiser + Virtual Reflection Motion Vectors** | NVIDIA NRD / *JCGT* 2025–2026 fast à-trous | Separate diffuse & specular variance-guided à-trous passes + virtual reflection hit-distance motion vectors clean 1-SPP SSILVB, rough SSR, and SDF GI in ~1–2 ms without wet-street smearing. | `HIGH`+ (Phase 2) |
| **Nubis3 SDF Volumetric Clouds + Froxel Volumetric Fog** | Guerrilla Games (SIGGRAPH 2023–2024) / Frostbite / idTech 8 | SDF empty-space skipping + 8-frame amortized multi-scattering (~0.1–0.2 ms) for clouds; exponential-depth froxel fog (`160x90x64`) with **6-neighbor variance clipping** and shared irradiance for smoke/particles. | `HIGH`+ (Phase 2) |
| **Stochastic Tile-Based Lighting (SRS) + ReSTIR-Sampled Shadow Maps** | SIGGRAPH 2025 (*HypeHype* / *MegaLights*); Eurographics 2025 (Zhang et al.) | Fixed O(1) per-pixel shading for dozens/hundreds of local dynamic lights from iGPU to RTX; dynamic ReSTIR shadow map selection for top contributing local lights on `OVERDRIVE`. | `MEDIUM`+ (Phase 3/4) |
| **Two-Level Radiance Cache + Sparse SDF GI (GI-1.0 / Brixelizer)** | AMD GPUOpen (2024–2025, MIT) | Software compute-shader world-space spatial-hash radiance cache + sparse SDF bricks; eliminates off-screen SSILVB loss and works on non-RT GPUs while leveraging large RAM. | `ULTRA`+ (Phase 3/4) |
| **Octahedral Impostors** | Ryan Brucks / Epic | Pre-bakes distant trees, `BLACKSTORM` clouds, and far props into RAM-cached octahedral atlases; turns 500–800 triangles into 1 quad with directional lighting & parallax. | `LOW`+ (Phase 3) |
| **Radiance Cascades (Screen-Space / Sparse 3D)** | Alexander Sannikov (2024–2025) | Deterministic, noise-free, zero-ghosting multi-bounce GI option for high-bandwidth GPUs on `OVERDRIVE`. | `OVERDRIVE` (Phase 4) |

### Additional SOTA: Lights, Shadows, Water, VFX & Optical Glow (2023–2026)

| Domain | Technique | Source / Standard | Concrete Visual & Perf Gain | Target Tier |
|---|---|---|---|---|
| **Lights** | **Linearly Transformed Cosines (LTC) Area Lights** | Heitz et al. + line/disk/rect extensions (*JCGT*) | Tiny `64x64` LUT gives physically exact glossy specular & diffuse for neon billboards (`NEON SQUARE`), window strips (`BIG CITY`), fluorescent ceilings, fires, and plasma beams inside tiled bounds. | `HIGH`+ (Phase 3) |
| **Lights** | **Volumetric Spotlights + Anisotropic Rain/Fog Scatter** | Frostbite / *Alan Wake 2* / Henyey-Greenstein phase | Flashlights, vehicle headlights, helicopter searchlights, and sirens inject into the froxel fog; rain streaks and mist sample the same froxel volume via 1 trilinear lookup for visible light beams through rain/smoke. | `ULTRA`+ (Phase 2/3) |
| **Shadows** | **Micro-Shadowing** | Frostbite / Hable / UE5 | 2–3 WGSL ALU ops from existing cavity AO (`mat_normal_height.b`) + `N·L`; grounds rivets, bricks, craters, and cloth folds at near-zero cost. | `LOW`+ (Phase 1) |
| **Shadows** | **Analytical Capsule Shadows** | AAA character/vehicle grounding | Ultra-cheap soft analytical ambient/directional shadows under limbs, soldiers, and vehicles indoors and past shadow-cascade range. | `MEDIUM`+ (Phase 2) |
| **Shadows** | **SIGMA-Style Shadow Denoiser** | NVIDIA NRD *SIGMA* | Edge-stopping spatiotemporal shadow denoiser preserving crisp contact edges and foliage translucency so 4–8 tap STBN-jittered PCSS matches 64-tap smoothness. | `HIGH`+ (Phase 2) |
| **Shadows** | **Translucent / Volumetric Smoke Shadows** | Deep / Translucent Shadow Maps (TSM) | Dense smoke grenades, mortar clouds, and explosions cast real soft tinted shadows onto terrain and units. | `ULTRA`+ (Phase 3) |
| **Water** | **JONSWAP & TMA Multi-Scale FFT Ocean + Jacobian Foam** | Oceanographic spectra + 3–4 GPU FFT cascades | Deep ocean swells (**JONSWAP**) + shallow coastal shoaling (**TMA**, e.g., `OMAHA BEACH`), zero tiling repetition, and dynamic whitecaps from negative Jacobian folding (`det(J) < 0`) with persistent washout streaks. | `HIGH`+ (Phase 3/4) |
| **Water** | **Wave-Crest SSS + Jerlov Spectral Optics + Chromatic Caustics** | Monzón et al. (2024) / projected refracted caustics | Emerald/teal translucency through thin backlit wave crests, per-map Jerlov water classes (murky Normandy vs deep carrier sea vs jungle river vs alien sea), and projected RGB-dispersed underwater caustics + interactive wakes. | `LOW`+ (Phase 1/3) |
| **VFX** | **Blackbody Radiation (`K -> RGB`)** | Planck LUT physical fire shading | Maps fire, explosions, flamethrowers, barrels, and VTOL exhausts from Kelvin temperature (`1000 K` soot -> crimson -> orange -> `6500 K+` HDR white-yellow core) at near-zero cost. | `LOW`+ (Phase 1) |
| **VFX** | **6-Way Lightmapped Smoke + Heat Haze + GPU Depth/SDF Particles** | UE5 Niagara / Unity VFX Graph / EmberGen | 6 orthogonal lighting channels (`±X, ±Y, ±Z`) give smoke grenades and explosion plumes full 3D directional lighting from sun + muzzle flashes + backlit scatter; GPU sparks/rain collide with depth buffer & SDFs; post-pass heat distortion around fires/explosions/jets. | `MEDIUM`+ (Phase 2/3) |
| **Glow / Optics** | **Energy-Conserving PBR Bloom + Film Halation + Diffraction Glare & FFT Bloom** | Froyok *OMBRE* / UE5 / cinematic optics | Calibrated HDR energy-conserving bloom (no muddy white clipping), reddish film emulsion **halation** around extreme highlights (`LOW`+), occlusion-aware anamorphic glare & spectral lens ghosts (`HIGH`/`ULTRA`), and optional **FFT Convolution Bloom** with aperture starbursts on `OVERDRIVE`. | `LOW`+ (Phase 1/3/4) |
| **Materials** | **Hybrid Physical-Process Procedural Baking + Distance-Attenuated WGSL Shader Twins** | Clean-room Rust+WGSL synthesis (inspired by physical material synthesis & AAA detail maps) | Synthesizes physical-process PBR textures (`512`/`1024`/`2048` BC7/BC5, RAM + disk cached, scaled by `MemoryBudget`, ~0 ms runtime cost) for distant/mid views, blended smoothly into zoom/ADS-aware **WGSL Shader Twins** at `< 6–8 m` (0% ALU beyond 8 m; infinite close-up detail for terrain, weapons, alien chitin/resin, plus cloth ripstop weave & skin pores over skinned characters). Zero external dependencies. | `LOW`+ baking / `MEDIUM`+ Twins (Phase 1/3) |

*(Intentionally excluded for now: heavy neural transformer renderers such as RenderFormer and proprietary Tensor-Core-only denoisers that hurt determinism and cross-vendor compatibility.)*

---

## 3. Target 6-Preset Ladder

`Esc -> GRAPHICS` exposes exactly **6 presets** (plus `CUSTOM` whenever any setting is edited). `PHOTOREAL (CLASSIC)` remains available via `gfx photoreal`, legacy tests, and holding `C` in the graphics page to A/B compare.

| Feature / Setting | `TOASTER` | `LOW` | `MEDIUM` | `HIGH` *(upgraded ex-Ultra)* | `ULTRA` *(AAA)* | `OVERDRIVE` *(PC Destroyer)* |
|---|---|---|---|---|---|---|
| **Render Scale** | 100% | 65% | 80% | 100% | 100% | **150%** *(up to 200%)* |
| **AA / Upscaling** | OFF | SGSR2-TAA *(or FXAA)* | SGSR2-TAA | SGSR2-TAA + Velocity | SGSR2-TAA + Velocity | **SSAA + TAA + Velocity** |
| **GPU Culling + Governor** | Classic | Hi-Z + LUT-Opt | Hi-Z + LUT-Opt | Hi-Z + LUT-Opt | Hi-Z + LUT-Opt | Hi-Z (uncapped) |
| **Specular AA + Multi-GGX** | Classic | ON | ON | ON | ON | ON |
| **Physical Sky LUT + Aerial** | Classic | ON | ON | ON | ON | ON (high prec.) |
| **Tonemap + AutoExp + LUT** | ACES | AgX + AutoExp | AgX + AutoExp | AgX + AutoExp | AgX + AutoExp | AgX + AutoExp |
| **Local Lights (SRS + LTC)** | 12 simple | 16 GGX (`1/d^2`) | Stochastic Tile (32) | SRS (64) + LTC + Fog | SRS + LTC + Vol. Spot | **ReSTIR Shadow Maps** |
| **Shadows (Near/Far/Micro/Soft)** | 1024 / 4-tap | 1024 + Micro-Sh. | + Capsule + 9-tap | 2048 + SIGMA PCSS | **4096 / CSM / Transl.** | **8192 / CSM / 64t + Transl.** |
| **Contact Shadows** | OFF | OFF | ON (half) | ON (half) | ON (full) | ON (full) |
| **Skylighting** | OFF | OFF | ON (coarse) | ON (medium) | ON (fine) | ON (real-time) |
| **AO / GI + Denoiser** | OFF | OFF | SSILVB AO (half) | SSILVB GI + SVGF | **SSILVB + SDF Cache (GI-1.0)** | **Full SDF GI / RC + ReBLUR** |
| **Water (Spectrum/Foam/Optics)** | Classic | Jerlov + Wave SSS | + Depth Foam | 2-Casc. FFT + Caustics | **3-Casc. JONSWAP/TMA + Jac.** | **4-Casc. FFT + Planar + Wakes** |
| **Reflections** | OFF | Sky IBL | SSR 12 + Sky | SSR 24 + Rough + VirtMV | **SSR 36 + Local Cube** | **SSR 96 + Planar Water** |
| **Clouds (Nubis3) + Shadows** | 2D simple | 2D synced | 2D synced | Nubis3 SDF (1/4+STBN) | **Nubis3 SDF (1/2+STBN)** | **Nubis3 SDF (Full-Res)** |
| **Shafts / Froxel Fog** | OFF | OFF | STBN 6 steps | Froxel 1/4 + VarClip | **Froxel 1/2 + Vol. Spot/Rain** | **Froxel Full-Res** |
| **VFX (Fire/Smoke/Particles)** | Classic | Blackbody Fire | + 6-Way Smoke | + Heat Haze / Soft | **+ GPU Depth Particles** | **+ SDF Collisions / Dense** |
| **Glow / Optics** | OFF | PBR Bloom + Halation | PBR Bloom + Halation | + Anamorphic Glare | **+ Spectral Lens Ghosts** | **FFT Convolution Bloom** |
| **Wetness** | OFF | Gloss only | Puddles | Puddles + Ripples | **+ Units & Vehicles** | **+ Full Runoff** |
| **Relief (POM) + Blend + Hex** | OFF | Blend + Hex | Parallax + Hex | POM 8 + Hex | **POM 16 + Self-Sh.** | **POM 48 + Self-Sh.** |
| **Hybrid Materials (BC7 + Twins)** | 512 basic | **BC7 1K–2K (RAM)** | **+ Shader Twins (`<6 m`)** | **+ Char/Weapon Twins (`<8 m`)** | **+ Full Twins + Glints** | **2K–4K + Twins + ADS Zoom** |
| **Foliage / Impostors / SSS** | Classic | Hashed Alpha + Impostors | 100% / Grass Coll. | 150% / Decals | **200% / Full SSS** | **350% / Per-blade Sh.** |
| **Bokeh Depth of Field** | OFF | OFF | OFF | OFF | OFF *(opt-in)* | **ON (Cinematic)** |
| **RAM Cache (`AUTO MAX SAFE`)** | **Max safe** | **Max safe** | **Max safe** | **Max safe** | **Max safe** | **Max safe** |

### Safety Guardrails for `OVERDRIVE`
- **10-Second Revert Confirmation**: Switching to `OVERDRIVE` or setting `render_scale > 1.0` triggers a 10-second confirmation timer (`Enter` = Keep, `Esc` or timeout = Revert); `graphics.txt` is never written until confirmed.
- **Windows TDR Protection**: Heavy passes are split cleanly across render/compute dispatches so individual submissions stay well under Windows' 2-second GPU TDR timeout even on integrated GPUs.
- **Live Per-Pass GPU Profiler**: `Esc -> GRAPHICS` displays live ms per pass (`SHD / AO-GI / MAIN / VOL / POST`) and active `RAM CACHE` budget.

---

## 4. Automatic Max-Safe RAM Architecture (Decoupled from GPU Presets)

RAM caching is **independent of the graphics preset**: running `TOASTER`, `LOW`, or `MEDIUM` on a 32 GB PC still uses the maximum safe RAM budget because caching eliminates stutters and CPU/GPU rebuilds without adding shader cost.

- **Auto-detection (`wiel-engine/src/memory.rs`)**: Queries OS physical total and available RAM at startup (`GlobalMemoryStatusEx` on Windows, `/proc/meminfo` on Linux) with zero heavy dependencies.
- **Safe Ceiling Policy**: Targets **~55–65% of available RAM**, always reserving **at least 4–6 GB free** for the OS and background processes so Windows never pages to disk:
  - **32 GB PC**: automatically unlocks **~16–20 GB** cache budget across all presets.
  - **16 GB PC**: ~7–9 GB budget.
  - **8 GB PC**: ~2.5–3.5 GB budget.
- **User Override**: `RAM CACHE` setting in `Esc -> GRAPHICS`: `AUTO (MAX SAFE)` *(default)* / `CONSERVATIVE` / `UNLIMITED`.
- **Where the RAM Is Invested**:
  1. **Zero-stutter world residency**: LRU retention of visited `BIG CITY` blocks & building interiors (`world/bigcity.rs`, `inside.rs`) and open-map vegetation chunks (`world/open.rs`) without unloading while under budget.
  2. **Cross-map asset cache**: Keep generated meshes, decoded audio, octahedral impostor atlases, and textures cached across map switches for near-instant loading.
  3. **Larger GPU/CPU caches**: Multi-cell static shadow cache atlas (avoids re-rendering every 4 m / 16 m), cached Skylighting / SDF / Local Cubemap probes, and cached `Nav` flow-fields.
  4. **Compressed HD & procedural-synthesized textures (`BC7`/`BC5` 1K–2K)**: Direct GPU-compressed uploads (`WTX2` or disk-cached physical-process procedural bakes from `textures.rs`) stay resident even on `LOW`, giving 4x sharpness at the same memory bandwidth while keeping the self-contained executable tiny.
  5. **Persistent battlefield pools**: Scale corpse, loot bag, shell casing, crater, decal, and wreck caps with `MemoryBudget` while keeping frustum/Hi-Z culling so GPU cost stays bounded.

---

## 5. Phased Implementation Plan

### Phase 0 — Environment Sync & Baseline
- Fast-forward `../engine-test` from `v0.1.3` (`a565b33`) to `v0.1.8` (`1fdd573`) and branch `feat/nextgen-graphics`.
- Verify local override build: `cargo build --profile iter --config "patch.'https://github.com/agustindiazcano/wiel-engine'.wiel_engine.path='../engine-test'"`.
- Record baseline UHD 620 frame times (`sandbox/bench_graphics.txt`) and screenshots (`sandbox/graphics_shots.py`).

### Phase 1 — Adaptive RAM + 6 Presets + Near-Free Tier 1 SOTA
- **Engine**: `src/memory.rs` (`MemoryBudget`, OS RAM detection, BC7/BC5 support, multi-cell shadow cache & cross-map asset cache); `src/quality.rs` (6 presets `low..overdrive`, `render_scale` up to `2.0`, `LUT-Opt` smart `Governor`, per-pass `GpuTimer` breakdown); `src/textures.rs` (**Hybrid physical-process procedural PBR synthesis** baked to `512`/`1024`/`2048` BC7/BC5 by `MemoryBudget` with disk cache, clean-room Rust/WGSL); WGSL upgrades: **Tokuyoshi Specular AA**, **Turquin Multi-Scattering GGX**, **Micro-Shadowing**, **Hex-Tiling**, **Hashed Alpha Testing**, **Distance-Attenuated WGSL Shader Twins** (`< 6–8 m` smooth fade + ADS/FOV zoom scaling for world, weapons, alien chitin/resin, and ripstop cloth/skin micro-detail on skinned characters; skipped past 8 m for 0% distant ALU cost), **STBN (`64x64x64`)**, **Rayleigh/Mie Sky LUT + Aerial Perspective + synced cloud shadows**, **Auto-Exposure + Color Grading LUT + AgX default**, **FXAA**, **GGX + `1/d^2` point lights**, **Terrain Blending**, **Jerlov water optics + wave-crest SSS**, **Blackbody fire/explosion radiation**, **Energy-conserving PBR Bloom + Film Halation**, and **Wetness ripples + unit/vehicle wetness**.
- **Game**: Refactor `src/game/graphics.rs` to 6 presets + 10-second revert confirmation + per-pass ms & RAM HUD; connect `MemoryBudget` to `BIG CITY` blocks/interiors, `world/open.rs`, `zombie/bodies.rs`, `loot.rs`; enable weather/wetness on official maps and per-map Jerlov `sea_scatter` in `src/game/lighting.rs`.

### Phase 2 — Velocity Vectors + SGSR 2 Upscaling + Hi-Z Culling + SSILVB/SIGMA + Nubis3, Froxel Fog & 6-Way VFX
- **Engine**: Object velocity buffer (`Rg16Float`, `prev_model` across static/character/creature shaders); **SGSR 2-style** temporal upscaling in `fs_resolve`; **Two-Pass Hi-Z GPU Occlusion Culling** (`multi_draw_indexed_indirect`); frame-amortized **Skylighting** grid; **SSILVB** (`u32` visibility bitmask AO + Bent Normals + 1-bounce SSGI) + **SVGF/ReBLUR** variance-guided denoiser with virtual reflection motion vectors + **SIGMA-style shadow denoiser** + **Analytical Capsule Shadows**; **Nubis3-style SDF volumetric clouds** + **Froxel volumetric fog** with 6-neighbor variance clipping, volumetric spotlights (Henyey-Greenstein rain/fog scatter), and particle irradiance sharing; **6-Way Lightmapped smoke/explosion sprites** + post-pass **Heat Haze / Shockwave Distortion**.
- **Game**: Submit previous-frame transforms for moving units/vehicles/drones and expose new toggles in `SETTINGS`.

### Phase 3 — Stochastic Lighting (SRS + LTC), World SDF GI (GI-1.0), FFT Ocean, Rough SSR, Impostors & Materials
- **Engine**: **Stochastic Tile-Based Lighting (SRS)** + **LTC Area Lights** (`64x64` LUT) with spotlight support and local contact shadows; **GI-1.0 / Brixelizer-style** two-level spatial-hash radiance cache + sparse SDF bricks (compute shaders, no RT cores); **Translucent Smoke Shadow Layer**; **Rough SSR mip-chain** + staggered **Dynamic Local Cubemaps**; **Anamorphic Glare & Occlusion-Aware Spectral Lens Ghosts**; **3-Cascade JONSWAP/TMA FFT Ocean** with **Jacobian folding foam**, depth-buffer shoreline foam, screen refraction, and **projected RGB chromatic caustics**; **GPU Particles with depth-buffer/SDF collisions** & curl-noise turbulence; **POM self-shadowing**; character metallic/AO/SSS + vehicle clearcoat; **Grass Collision** + wind in `vs_shadow`; **Octahedral Impostors** baked into RAM; projected **Decals** pool; `WTX2` 1K–2K BC7/BC5 texture packs.
- **Game**: Pass nearby actor positions for grass collision, wire impostor bake list for trees/`BLACKSTORM` clouds, emit combat decals/craters, and expand `SETTINGS`.

### Phase 4 — `OVERDRIVE` Preset ("PC Destroyer")
- **Engine**: Supersampling `1.25x..2.0x` with Lanczos downscale; `8192x8192` shadow maps + 3–4 cascade CSM + 64-tap PCSS + **ReSTIR-Sampled Shadow Maps** for local lights; full-res **SDF GI / Radiance Cascades** + ReBLUR; full-res Nubis3 clouds & froxel fog; **4-Cascade JONSWAP/TMA FFT Ocean + Planar Water Reflections + Interactive Wakes**; 32–64-step POM self-shadowing; **FFT Convolution Bloom** (aperture diffraction starbursts) + cinematic **Bokeh Depth of Field**; TDR-safe dispatch splitting.
- **Game**: Unlock top ranges in `SETTINGS`, verify 10-second revert at `< 2 FPS`, and benchmark on both Intel UHD 620 and dedicated GPUs.

---

## 6. Verification & Release Protocol (Per Phase)
1. **Unit & Parity Tests**: `cargo test` in `wiel-engine` and `cargo test --profile iter` in `wiel-rts`; verify `TOASTER` and `PHOTOREAL (CLASSIC)` remain visually and performance-identical to `v0.1.8`.
2. **Visual & Performance Regression**: Run `sandbox/graphics_shots.py` and `sandbox/bench_graphics.txt` (`--release --novsync`) on `EARTH`, `NEON SQUARE`, `BIG CITY`, `TOWN`, `OMAHA BEACH`, and `TERRAFORMATION`.
3. **Publish**: Tag `wiel-engine` (`v0.1.9`, `v0.1.10`, …), bump `tag` in `wiel-rts/Cargo.toml` (never commit local path `Cargo.lock`), and update `docs/GRAPHICS.md`, `PENDING.md`, and `LASTCONTEXT.md`.
