# Texture Design — Structure, Index, Water Parity and Advancement Plan

> **Status**: design documentation and work plan. No code changes in this document.
> **Scope**: how game textures and water surfaces are built, where each piece lives,
> the full texture index, and what is needed to bring every water style to parity.
> **Ownership rule**: renderer and shader changes belong to Wiel Engine; the game owns
> editor controls, saved bodies, ground brushes, library content and validation tours.
> See [WATER_RENDERING.md](WATER_RENDERING.md) for the engine/game split on water.

Related: [TEXTURES.md](TEXTURES.md) (HD pack analysis and inventory),
[WATER_RENDERING.md](WATER_RENDERING.md) (renderer-side water plan),
[GRAPHICS.md](GRAPHICS.md), [MAP_AGENT.md](MAP_AGENT.md).
Incoming research, triaged in section 14, not yet adopted:
[visual SOTA audit + index](../visual-sota/00_INDICE_Y_AUDITORIA_WIEL_RTS.md)
(clouds, terrain/biome textures, water optics, interactive fluids, budgets),
Spanish vegetation drafts in `../vegetation/` (architecture, asset catalog,
multi-biome brush, research plan).
Adopted patch specs (section 14.3): [03 patch sections](03_TEXTURE_DESIGN_PATCH_SECTIONS.md)
(P7 revision, tiered research policy, P8-0 gate, P5/P6 decoupling, session
protocol, §§1–7 upgrades) and [04 VFX/weather/wetness SOTA](04_VFX_PARTICLES_WEATHER_WETNESS_SOTA.md)
(unified wetness, rain, snow, explosions, debris).

## 1. Rendering facts every texture must respect

1. Static meshes, terrain, buildings, vehicles, weapons, props and creatures share one
   compact 20-byte `Vertex` with `position`, `normal` (`i8` + `part_id`) and `color`
   (`rgb` linear vertex color + `a = material_id`). They carry **no explicit UVs**.
   The engine computes object-space box-projected UVs scaled per material
   (`material_params(mat_id).x`, tiles per meter). See [TEXTURES.md](TEXTURES.md).
2. Detail comes from two `512x512` material texture arrays with 10 mip levels and
   `MAT_COUNT = 19` layers: `mat_albedo_rough` (`rgb` albedo modulation centered at
   `0.5`, so `final_albedo = vertex_color * instance_tint * tex.rgb * 2.0`; `a` = roughness)
   and `mat_normal_height` (`rg` = tangent-space normal XY, `b` = cavity AO,
   `a` = height for Parallax Occlusion Mapping in PHOTOREAL). `TOASTER` samples one
   array; `PHOTOREAL` samples both plus POM. All 19 layers are procedurally
   synthesized in Rust at startup by default.
3. **Neutral albedo rule**: material textures must modulate around `0.5` (`128/255`),
   never bake absolute colors, because vertex colors carry each map's palette
   (one shared `MAT_PAINT` serves red fire trucks, yellow taxis and olive tanks).
4. The HD pack (`assets/textures/hd_pack.wtx`, 18 layers, `WTX1`/BC3 embedded) is
   optional and OFF by default; it replaces the procedural layers live through
   `Renderer::set_texture_pack`. Layer 18, `MAT_RIPPLE`, is the mathematical wave
   train for water shaders and stays procedural (HD pack covers layers 0–17 only).
5. The only meshes with explicit UVs and image textures are the 5 Rocketbox
   characters (2048px color, 1024px normal/roughness) with a `models textured|procedural`
   switch. Everything else follows rules 1–4.

## 2. Ground brush system (what the editor paints)

Ground painting is **vertex-color code**, not sampled images. The authoritative
definitions are the `Ground` enum in `src/game/custom.rs`, and `material()`,
`tones()` and `color()` in `src/game/models/custom.rs`.

- 26 brushes, indices 0–25, paint letters `a`–`z` (`letter = 'a' + index`, one letter
  per node row in `paint` lines; on disk `paint.r8` stores one byte per node in
  `Ground` order). Lava never mixes with neighbors.
- `LIBRARY_GROUND_START = 16` (`src/game/custom.rs`): indices 0–15 are classic
  terrain, 16–25 are the procedural/Banana Pro library brushes.
- Brush vertex blending (`Land::vertex`): each node spreads over its neighbors with
  weights `[1, 2, 1]`; up to two dominant materials become the mesh material slots.
- Macro look (`color()`): classic brushes lerp their two tones by low/high-frequency
  `fbm` plus season/rock/snow/shore treatment (natural grounds only). Library
  brushes (`index >= 16`) add ridged organic/biomechanical veining, with special
  cases for `BiolumBasalt` (glow), `CarapaceWave`/`BronzeRibs` (sine wave + vein),
  and a generic vein blend for the rest. Classic `Alien` (index 15) has **no** vein
  branch: its look is two purple/teal tones plus the shared `MAT_RESIN` detail.
- New alien-like grounds default the map sky to `ALIEN` (`Made::new`).
- TEXTURE LAB shows the split honestly: north rows are PBR library swatch monoliths,
  the south strip (`z = +6`) renders all 26 `Ground` pads as flat tinted boxes (no
  PBR), and the far south gallery shows the 18 engine `MAT_*` cubes. Judge relief
  and gloss on the north monoliths or in-game, never on the south pads.

## 3. Image library pipeline (what the script generates)

- `tools/textures/image_proc_gen.py`: analyses each reference image into DNA
  (`palette_rgb` 6 stops, `mean/std_rgb`, `dominant_freq` 2–16 cycles/tile,
  `anisotropy` 0–0.92 with `angle_rad`, `contrast`, `glossiness` from the highlight
  tail), then synthesizes seamless 512px textures in `spectral` (FFT
  magnitude + randomized phase, toroidal warp), `organic` (domain-warped ridged
  multifractal + Voronoi pores + directional ribs when `anisotropy > 0.18` + wet
  highlights when `glossiness > 0.30`), or `hybrid` (0.62 spectral + 0.38 organic).
- `derive_pbr_maps()`: height from luminance macro + high-passed detail with an
  S-curve, tileable Sobel normals, two-radius cavity AO, roughness glossy-on-crests
  (`rough_hi = 0.92 - glossiness * 0.42`, narrowed by 0.32), neutral albedo, and a
  packed ORM. Outputs per entry: `albedo`, `albedo_neutral`, `normal`, `height`,
  `roughness`, `ao`, `orm` PNGs plus a UV-mapped showcase `glb`, a `library.json`
  entry and a `contact_sheet.png` row.
- `tools/textures/pack_textures.py`: packs the 18 HD layers from Poly Haven CC0
  scans (`tools/textures/raw/polyhaven`), scan-recipe patches in `tools/textures/scans.py`
  (currently `02_wood`, `04_plain`, `15_twill`), or Nano Banana overrides dropped as
  `tools/textures/raw/banana/{name}.png` (that folder is currently empty, so Banana
  overrides are unavailable until PNGs are dropped in). Sources are recorded in
  `assets/textures/SOURCES.md`.
- Current library content: 10 base surfaces × 3 kinds = 30 `glb` entries
  (`pbr/` holds the 10 `banana_pro` sets, `procedural/` the 10 `spectral` + 10
  `organic` sets, `MAX_SWATCHES = 48` in `src/game/texture_lab.rs`).

## 4. Master texture index

### 4.1 Editor grounds (26 brushes, `src/game/custom.rs`, letters `a`–`z`)

| # | Letter | Label | Material | Family |
|---|---|---|---|---|
| 0 | a | GRASS | terrain | classic |
| 1 | b | DRY GRASS | terrain | classic |
| 2 | c | FOREST | terrain | classic |
| 3 | d | DIRT | terrain | classic |
| 4 | e | MUD | terrain | classic |
| 5 | f | SAND | terrain | classic |
| 6 | g | RED SAND | terrain | classic |
| 7 | h | GRAVEL | rock | classic |
| 8 | i | ROCK | rock | classic |
| 9 | j | SNOW | plain | classic |
| 10 | k | ICE | plain | classic |
| 11 | l | CONCRETE | concrete | classic |
| 12 | m | ASPHALT | concrete | classic |
| 13 | n | ASH | terrain | classic |
| 14 | o | LAVA | glow, unmixed | classic |
| 15 | p | ALIEN | resin | classic |
| 16 | q | EMERALD MEMBRANE | resin | library |
| 17 | r | HIVE BONE | rock | library |
| 18 | s | CARAPACE WAVE | resin | library |
| 19 | t | BIOMECH TENDON | resin | library |
| 20 | u | BIOLUM BASALT | rock | library |
| 21 | v | CORRODED CRUST | rock | library |
| 22 | w | BRONZE RIBS | resin | library |
| 23 | x | REPTILE FLESH | resin | library |
| 24 | y | CRIMSON VISCERA | resin | library |
| 25 | z | PALE TISSUE | plain | library |

Tones: `tones()` in `src/game/models/custom.rs`. Material mapping: `material()` in the
same file (`GigerBone`/`CorrodedCrust`/`BiolumBasalt` go to rock, `PaleTissue` to
plain, the rest of the library to resin).

### 4.2 Engine material layers (TEXTURE LAB gallery, `src/game/texture_lab.rs`)

18 cubes: TERRAIN, STONE, WOOD, CLOTH, PLAIN, PAINT, CONCRETE, FOLIAGE, RESIN, SKIN,
GUNMETAL, BARK, ROCK, CAMO, CHITIN, TWILL, MOLDED, ANODIZED, plus procedural
`MAT_RIPPLE` (water wave train, layer 18, never in the HD pack). Full per-layer
usage and sources: [TEXTURES.md](TEXTURES.md) and `assets/textures/SOURCES.md`.

### 4.3 Image library slots (30 entries, `assets/textures/library/`)

10 bases (`01` emerald membrane, `02` giger bone, `03` carapace waves,
`04` biomech tendons, `05` biolum basalt, `06` corroded crust, `07` bronze ribs,
`08` reptile flesh, `09` crimson viscera, `10` pale tissue) × 3 kinds
(`banana_pro`, `spectral`, `organic`). Manifest: `library.json`
(`version`, `tex_size: 512`, `count: 30`, per-entry `id/name/source_file/kind/tones`,
map paths, `glb`, `dna`). Preview: `contact_sheet.png`. Tours:
`sandbox/texture_lab_tour.txt` (overview, banana/spectral/organic rows, POM closeup,
editor grounds, materials), `sandbox/textures_tour.txt` (HD pack A/B).

### 4.4 Tools and data files

| Path | Role |
|---|---|
| `tools/textures/image_proc_gen.py` | DNA analysis + spectral/organic/hybrid synthesis + PBR derivation + manifest/sheet |
| `tools/textures/pack_textures.py` | HD pack builder (`WTX1` embedded, `WTX2` export, `--layers`, scan + banana inputs) |
| `tools/textures/fetch_cc0.py` | CC0 source downloads (see [TEXTURES.md](TEXTURES.md)) |
| `tools/textures/scans.py` | Patched scan recipes (`02_wood`, `04_plain`, `15_twill`) |
| `tools/textures/bc7.py` | Block compression helpers |
| `tools/textures/raw/` | Inputs (`polyhaven/`, scan patches; `banana/` = Banana Pro drop folder) |
| `assets/textures/hd_pack.wtx` | Embedded 18-layer HD pack (OFF by default) |
| `assets/textures/SOURCES.md` | Per-layer provenance (CC0 vs Banana) |
| `src/game/textures.rs` | Lazy embedded pack parsing + validity test (expects 18 layers) |
| `src/game/texture_lab.rs` | Lab map: swatch loading, pads, material cubes, HUD labels |

## 5. Water systems (all types in one place)

### 5.1 The three WATER LAB formulas (`src/game/lab/water.rs`)

`Style::Standard` (default): JONSWAP wind-sea spectrum around a 20 m peak, waves
that roll orbitally under the surface, balanced whirlpool, engine optics. `Style::Golden`
("DIAZ-CANO AREA"): golden-angle directions leaning +Z, sharper/faster Hooke crests
(`hooke = 0.65`, `silk = 0.273`), golden spiral whirlpool with a central geyser, `area`
reflection optics. `Style::Sapito` ("DIAZ-CANO SAPITO"): same water as Golden with the
`sapito` reflection. `restyle()` preserves current, level, wind and freeze across
switches; `advance()`/`sample()` move the surface and return height, up-normal and
flow; `shape()` feeds the C17 kernels. Compare them with `sandbox/water_styles_tour.txt`
(standard, golden and sapito from identical cameras) and drive them with
`lab waves H | current X Z | whirl on|off | style standard|golden|sapito`.

### 5.2 Custom-map seas (`src/game/custom/dials.rs`, `src/game/custom.rs`)

`PATTERNS` (5): SWELL, WIND SEA, GOLDEN, FIBONACCI, RANDOM. `LOOKS` (3): STANDARD,
GOLDEN, SAPITO. `SeaStyle { pattern, optics }` builds the engine `Sea` per map;
older named settings map through `from_old()`. So every made map already has
5 × 3 = 15 spectral/optics combinations plus wave-height, length, speed, crest and
whirlpool dials.

### 5.3 Local bodies and the global sea (`src/game/custom/water.rs`)

`Palette` (6): CLEAR, TROPICAL, ATLANTIC, TURBID, GLACIAL, MINERAL, each with a
scatter color and a visibility depth (5–36 m); under `local-water-optics` each maps
to an engine `WaterPalette` (extinction, scatter, crest SSS, foam tint, turbidity,
refraction — see the preset table in [WATER_RENDERING.md](WATER_RENDERING.md)).
`Body { center, radius 1.5–60 m, level, palette }`, up to 128 per map; global sea
is CLEAR water below y = 0 unless disabled. Editor/console surface: `make water
place|raise|lower|color|remove|info|at`, `make sea`, undoable, saved per map and
reloaded by `local_water_tour.txt`.

### 5.4 Materials and rendering tiers

Water planes and shorelines across maps use `MAT_WATER`; the carrier deck uses a
`MAT_SEABED` plane; frozen lakes use `MAT_ICE`/`MAT_GLASS`. Refraction against the
current opaque HDR frame with a full-resolution depth guard runs on High/Ultra for
opt-in palettes (local `local-water-optics` engine patch); Toaster, Photoreal
Classic and OpenGL use the premultiplied blend fallback. First-person underwater
still uses map fog. Pending engine-side work (see [WATER_RENDERING.md](WATER_RENDERING.md)
and PENDING "Water rendering"): publish the renderer API pin, measure refraction cost
on a fixed route, extend surface-exit/sky integration, then wakes, splashes and
wetness as a separate stage.

## 6. Can the image technique be used for water?

Partly. The boundary is analytic surface vs. sampled detail:

| Surface | Image technique applies? | How |
|---|---|---|
| Water surface itself | No | It is an FFT/analytic wave field plus optics palettes, not a sampled albedo texture. Its "bump map" equivalent is FFT gradient normals, height displacement, unresolved normal variance fed into roughness, and foam/SSS terms — all shader-side in the engine. |
| Seabed and shore | Yes | Same PBR pipeline as terrain (`MAT_TERRAIN`, sand/rock scans, neutral albedo + normal/height/AO/roughness). |
| Foam, sediment, caustic tint inputs | Indirectly | Driven by palette data (foam tint, turbidity, extinction/scatter), not by painting an albedo. A reference photo can inform palette numbers, not replace the shader. |
| Ice and frozen spray | Yes | `MAT_ICE`/`MAT_GLASS` detail can come from scans or generated maps like any hard surface. |
| Wakes, splashes, wetness | Not yet | Separate planned stage (height-field grid, impulse stamps, foam advection, hull wetness). No image input designed for it. |

What the non-best waters are missing (parity checklist): per-body optical parameters
and refraction on every tier that should have them (v0.1.33 uses one scene-wide FFT
flag, so local bodies need their own flags); the full-resolution depth guard and
camera-path attenuation wherever refraction is claimed; the turbidity/foam/SSS terms
from the six-palette table; the Golden/Sapito crest/whirlpool/geyser behavior where
selected; and the pending wakes/splashes/wetness + underwater exit integration that
no style has yet. Those are engine + measurement tasks, not texture-painting tasks.

## 7. Why the generated textures did not look like Alien terrain

Running the script only fills the north PBR rows. The `ALIEN` brush and the 26 south
pads are vertex-color code plus the shared `MAT_*` detail, so they cannot change from
`library.json` output. Spectral synthesis also washes long ribs into mottling, organic
synthesis only emits ribs/highlights when the reference DNA clears the
`anisotropy > 0.18` / `glossiness > 0.30` gates, and flat references produce flat
heights, weak Sobel normals and matte roughness. Judge image results on the north
monoliths and POM closeups (`texlab_pom_closeup.png`), then wire keepers into a
`Ground` entry or a `MAT_*` HD override before comparing with terrain.

## 8. Advancement plan

- [ ] P0 — Water parity survey (game-side, no renderer changes): capture
  `water_styles_tour.txt`, `water_lab_tour.txt`, `local_water_tour.txt` and
  `water_refraction_tour.txt` on the same build; record per style which of
  refraction/depth-guard/palette/foam/SSS/geyser is visibly active. Validation:
  screenshots in `sandbox/out/` + a parity table in the PR/tour notes.
- [ ] P1 — Publish the renderer pin: update the engine tag once the renderer API is
  released, drop the local patch path, re-run the four water tours. Validation:
  `cargo check --all-targets`, iter build, all four saved-map folder tests.
- [ ] P2 — Refraction cost measurement on a fixed route/resolution (High vs Ultra,
  on/off), then surface-exit + sky tint. Validation: recorded GPU timings, no
  clock-frequency comparisons across runs.
- [ ] P3 — Wakes, splashes, wetness as a separate stage behind the existing plan in
  [WATER_RENDERING.md](WATER_RENDERING.md). Validation: stamped-impulse captures,
  hull-drying checks, foam advection review.
- [ ] P4 — Optional texture follow-ups only after water parity: new `Ground` brushes
  via the recipe below, `MAT_*` HD overrides via `raw/banana/` + pack + `textures hd`
  A/B in `texture_lab_tour.txt`. Validation: neutral-albedo check, seamless tiling,
  POM closeup, editor pad + in-game capture.

## 9. Agent recipes

Add a ground brush: append a `Ground` variant (name + label), set `tones()` and
`material()`, extend the `color()` library branch if it needs new veining, confirm
the paint letter (`a` + index) and `paint.r8` round-trip, capture the south pad and
an in-game painted patch in both modes. Add an HD override: drop the seamless
neutral-`0.5` PNG in `tools/textures/raw/banana/`, repack, toggle `textures hd`,
A/B with `textures_tour.txt` and the POM closeup. Add a water comparison: use the
same cameras as `water_styles_tour.txt`, state style + palette + preset + tier in the
notes, and never compare GPU times across runs.

## 10. Addendum — rain on water, fog, shoreline transition, impostor generator

Gap analysis against the plan in section 8: rain rings on water, fog quality, and
the shoreline wet band were not tracked, and neither was a general impostor
generator. All four are real gaps, confirmed below.

### 10.1 Rain drops on water (missing)

Rain today is camera-box streak particles with wind drift (`falling()` in
`src/game/weather.rs`): up to ~900 streaks in PHOTOREAL, culled under roofs, with
no interaction with the water surface — no rings, ripples or splash stamps. The
only planned water impulses are gait contacts, swim strokes, hull displacement and
surface impacts feeding a camera-centered 64 m ping-pong height field with foam
advection (see [WATER_RENDERING.md](WATER_RENDERING.md)). Rain is not in that impulse
list. Feasible fix: route a sparse subset of rain hits (rate × water area bounded,
not one stamp per streak) into the same height-field impulse path plus small ring
sprites/foam dots, reusing the GPU particle pass for droplets. Cost scales with the
stamped subset, so the design must cap stamps per frame and fade rings with the
existing foam decay. This belongs to the P3 interactive-waves stage, not to texture
painting. Decoupled fallback without P3 (03(d)): sample a pre-baked `CircleMap`
across 4 time-shifted layers in world XY, masked by upward normal and
`rain_intensity`, plus a dual flood-level puddle mask (heightmap cracks from
`mat_normal_height.a` + vertex-color puddles) driving `F0 → 0.02` and flattened
upward normals; zero sim grid. When P3 lands it attaches additively.

### 10.2 Fog improvements (missing)

Fog today is per-map linear distance fog (`fog_color/fog_start/fog_end` in
`src/game/lighting.rs`, plus `Fog`/`Mist` dials and storm darkening) with a
palette-driven underwater override (`water_fog(depth, scatter, visibility)`),
and height falloff already exists via the ATMOSPHERE HAZE row (engine `air()`).
Revised spec (03(a), engine request + game wiring): drive height-fog in-scatter
from time-of-day sky irradiance and the active `WaterPalette` scatter tint using
lightweight low-res atmospheric LUTs (real-time multi-scatter approximation);
desaturate fog toward luminance and raise extinction with `rain_intensity`; add an
analytical shoreline mist/spray band parameterized by `water_depth` and
`world_y − water_level`; gate froxel volumetric fog strictly to High/Ultra dGPU
(Toaster/UHD 620/WebGL2 stay analytical). Validation: extend
`water_styles_tour.txt` (or new `p7_haze_shore_tour.txt` [unverified/proposal]) at
dawn/noon/storm across CLEAR/ATLANTIC/GLACIAL; UHD 620 delta ≤ +0.25 ms over the
`height_fog` baseline; froxel profiled separately on dGPU. Rollback: static
in-scatter source, mist/froxel toggles off; no saved-map changes.

### 10.3 Shoreline: from straight line to wet transition (missing)

The water edge is a flat disk plane (`water_disk()` in `src/game/models/custom.rs`)
cutting the terrain, so the boundary reads as a hard line. Existing softening is
partial: a damp-shore tint plus pale sand under water in `color()`, but only for
natural grounds — alien and library grounds skip it — plus palette foam tint and
depth-buffer shoreline foam in the water shader. What is missing is a persistent
wet band: darkened + roughness-lowered terrain just above the waterline that leaves
a moisture trail and decays after the water moves (tide/lake raise/lower, wakes).
That is the "rastro de humedad" asked for. Design: a decaying wetness value per
shore node (written when submerged or splashed, fading over seconds/minutes),
consumed by the terrain color path and by hull wetness on exit. It reuses the same
planned wetness stage as P3, plus a `color()` branch for non-natural grounds so
alien/library shores get the band too. Validation: raise/lower lake tours
(`local_water_tour.txt` patterns) showing the band appearing on wetting and fading
on drying, in both graphics modes. Decoupled fallback without P3 (03(d)):
analytical `shore_wet` from `world_y − water_level` vs the wave-crest envelope
plus a temporal drying curve, with porosity darkening and wet roughness clamp;
when P3 lands, the crest envelope becomes `water_level + h_p3(x, z)`.

### 10.4 Impostor generator for distant 3D models (feasible, phased)

Yes, it is possible, and two precedents already exist: the engine ships RAM-cached
octahedral impostors for 7 vegetation/cloud types (see PENDING "SOTA Graphics"),
and the game builds 5-view panel simplifications for buildings (4 sides + top, two
detail levels: full windows nearby, floor bands for the skyline) in
`src/game/models/far.rs`, alongside per-mesh LOD chains with pixel-error budgets
(`lod_tests.rs`, triangle caps such as `TreeLod <= 200`). A general generator would
extend that pattern: offline render each static model from N octahedral directions
into an atlas (albedo + normal + height/AO), billboard at distance with the same
neutral-`0.5` modulation rule, LOD crossfade at the pixel-error threshold, budget
tests per model. Phasing: (1) static props/vegetation/buildings only — animated,
skinned and emissive/glass-heavy models excluded (impostors cannot carry skeletal
motion or view-dependent glass); (2) atlas memory + transition popping measured in
`bench_bigcity.txt`-style routes before widening coverage; (3) engine owns the
atlas/billboard path (reusable by any game, per the repo rule), the game owns the
model list, budgets and tours. Not a texture-painting task: it is a geometry +
renderer task with texture outputs. Mandatory gate P8-0 (03(c)): before any third
atlas, evaluate unifying `far.rs` 5-view panels onto hemi-octahedral impostors
(2-texture atlas: `Albedo+Alpha`, half-res `Normal+Depth`; IGN-dithered LOD
cross-fade; RTS pitch 5–75° tour; triangle/overdraw/VRAM/UHD 620 measures). Keep
5-view behind a toggle until the gate passes; if close-range parallax distorts,
raise the swap distance or keep the fallback.

### 10.5 Plan update (extends section 8)

- [ ] P5 — Rain-on-water rings (Tier T1; decoupled per 03(d)): stamp a capped
  subset of rain hits into the height-field impulse path + ring/foam dots via the
  particle pass; fallback without P3 is the pre-baked CircleMap + puddle mask
  (zero sim grid). Validate with storm-preset captures over lake and sea (rings
  visible); P5+P6 analytical pass ≤ 0.4 ms on UHD 620, zero ping-pong allocs.
  Rollback: `rain_intensity = 0`.
- [ ] P6 — Shoreline wet band (Tier T1 engine term + T3 game wiring; decoupled per
  03(d)): decaying per-node wetness (submerge/splash writes, time-decay reads) in
  the terrain color path including non-natural grounds, plus hull wetness on exit;
  analytical `shore_wet` fallback without P3. Validate with lake raise/lower tours
  showing wet-then-dry transitions in both modes. Rollback: `shore_wet_enable = 0`.
- [ ] P7 — Water-coupled haze + shoreline mist (Tier T1; 03(a)): palette/time-
  weighted in-scatter via lightweight LUTs, rain desaturation, analytical shore
  mist band; froxel only High/Ultra dGPU (height falloff already ships via
  ATMOSPHERE HAZE). Validate with dawn/noon/storm captures across
  CLEAR/ATLANTIC/GLACIAL; UHD 620 delta ≤ +0.25 ms over baseline.
- [ ] P8-0 — Impostor unification gate, mandatory before any third atlas (Tier T1;
  03(c)): evaluate retiring `far.rs` 5-view panels for hemi-octahedral impostors;
  RTS pitch 5–75° tour + triangle/overdraw/VRAM/UHD 620 measures; keep 5-view
  behind a toggle until it passes.
- [ ] P8 — Impostor program (Tier T1; gated by P8-0): static-only atlas generator
  reusing the octahedral pipeline, LOD crossfade, per-model budgets and long-route
  benchmarks; animated characters/vehicles explicitly out of scope.

## 11. Screen filters (Photoshop-style look controls)

Status: mostly already shipped — this is a grading stack, not a texture task.

### 11.1 What exists today (`Esc` → `GRAPHICS`, 53 live rows, saved to `graphics.txt`)

Tone and color rows in `src/game/graphics.rs`, all live and individually
stepped/toggled: TONE CURVE (ACES punchy / FILM AgX natural highlights / NEUTRAL
true colors), COLOR GRADING (NEUTRAL / TACTICAL / FILMIC / VIBRANT / GRITTY,
zero-cost artistic LUT profiles), AUTO EXPOSURE, EXPOSURE 60–175% (brightness),
CONTRAST 85–125%, SATURATION 0–140% (0% = black and white), plus VIGNETTE,
FILM GRAIN, edge-aware SHARPEN, BLOOM, FILM HALATION and MOTION BLUR. Every row
can be flipped on/off or through its stepped values in front of the live image,
`C` compares against classic PHOTOREAL, and the console drives the same keys
(`gfx set exposure|contrast|color|vignette|grain|grade|curve|autoexp ...`,
see `gfx info`). Extreme GPU rows ask for a 10-second confirm; grading rows cost
~0.

### 11.2 What is missing vs Photoshop

No per-channel curves or black/white-point pickers, no hue-vs-hue wheels, no
custom LUT import, and no named user presets combining several rows (each row is
independent; named looks would be a small game-side preset layer). New grading
profiles or custom LUT slots are engine-side (`ColorGrade` LUTs live in
wiel-engine): request there, wire a new `GRADE` value here. Cheap near-term wins
stay game-side: a couple of curated preset rows (e.g. NIGHT OPS, CINEMA WARM)
built from the existing sliders, and a before/after hold key reusing the `C`
compare path.

## 12. Research rule — proportional tiers, never from memory

No item in this plan (P0–P12, sections 5–11, 13–15) may be implemented from memory or
habit. Classify each change by reversibility and switching cost (One-Way vs Two-Way
Door), then meet only that tier's checklist (03(b)):

| Tier | Decision class and examples | Required artifact | Minimum evidence |
|---|---|---|---|
| **T1 (One-Way / high risk)** | Engine shaders, PDEs/FFT water, refraction depth-guard, impostor/LOD architecture (P8, P8-0), compression format changes, cross-backend contracts | Short immutable ADR + design section | 2–3 primary English sources + fixed-route UHD 620 benchmark + rollback path |
| **T2 (Partially reversible)** | Offline Python tools, baker presets, channel-packing schemas, new runtime toggles | Mini design note in doc or PR | 1 primary reference + automated test or tour |
| **T3 (Two-Way / low risk)** | New `Ground` brush, `WaterPalette` tuning, visual presets, tour additions | 1-line rationale in commit/doc | Visual tour check; no bibliography |

Every item still covers both axes: performance (published cost model — memory
traffic, ALU, bandwidth, VRAM — measured on comparable hardware) and visual quality
(reference captures, named failure modes, written acceptance threshold). Reviewer
checklist (all tiers): no guessed constants without citation + measurement, no
invented numbers, no cross-run GPU comparisons. Engine-side items need their survey
in the engine repo; game-side items here. Process audit: every `PENDING.md` item
declares its Tier (`T1`/`T2`/`T3`) before it may close. Until the survey exists, the
item stays unstarted. Rollback of this rule: restore the prior flat text
(documentary only).

Session protocol (03(e)): documentation-only agents do not edit `PENDING.md` or
`LASTCONTEXT.md`; the session owner registers the item ID (`P0`–`P12`), its Tier,
target repo and required tour/benchmark in `PENDING.md` at item start, and records
captures, timings, fallbacks and the next gate in `LASTCONTEXT.md` at close.

Item tier assignments (defaults; confirm at item start): P0 T3, P1 T2, P2 T3,
P3 T1, P4 T3 (brushes) / T2 (pack rebuilds), P5 T1, P6 T1 (engine term) + T3 (game
wiring), P7 T1, P8 T1, P8-0 T1, P9 T1 (engine) / T3 (assets, tours), P10 T1 (engine
path) / T3 (meshes, tours), P11 T1, P12 T2, P13 T1 (field) / T3 (tuning, tours),
P14 T2 (species, behavior) / T3 (tours), P15 T1.

## 13. Addendum — weather and particle FX: what is generic, what is not

Honest inventory, because the complaint mixes both. Verified in code, not assumed.
Detailed SOTA designs for the gaps below live in [04](04_VFX_PARTICLES_WEATHER_WETNESS_SOTA.md);
this section keeps the verified baseline and the plan items.

### 13.1 What already has real shading (not generic)

- Explosions and gunfire: blackbody fire that cools into gunsmoke (`FlameSprite`
  through `sprite.wgsl`, `src/game/effects.rs`), transient dynamic point lights on
  firing, additive tracers, depth-colliding GPU bursts, heat-haze/shockwave rows,
  optional simulated smoke sheets. Blood/acid are velocity-stretched glossy streaks
  with mist and decals (see PENDING completed gore items). Upgrade path (not a gap):
  04(d) six-way lightmaps, motion-vector flipbooks, soft particles.
- Spills and stains: flat `Puddle`/`PuddleGlow` decal meshes (`src/game/models/gore.rs`,
  `MAT_GLAZED_CERAMIC`/`MAT_GLOW`) driven by a stain system with cubic ease-out
  seep expansion, stretch/yaw variation and oxidation darkening over 10–48 s
  (`src/game/gore.rs`); hazard spills reuse it for fuel, fire, water, poison,
  radiation and toxin (`src/game/hazards.rs`).
- Puddle rings and unit sheen: the `WET RIPPLES & SHEEN` row exists precisely for
  animated raindrop rings in puddles plus wet sheen on units (engine-side, read from
  the quality flags).

### 13.2 What is still generic (confirmed gaps)

- Rain: flat unlit streak quads (`0.018` wide, `0.6–1.0` tall, one shaded color in
  `src/game/weather.rs`), no stretch variation with fall speed, no lighting or
  depth response, no splash or ring where each drop lands, and rain never spawns
  `Puddle` decals. That is why the drops do not read as rain: shape, light and
  impact are all missing. Design: 04(b).
- Snow: flat white quads (`0.035–0.07`), sway only; no flake shape, no sparkle,
  no sheen change on the ground beyond the existing snow-cover tint. Design: 04(c).
- Flying rocks and dirt: `debris::Bit` chunks are flat panel fragments
  (`town::panels::chunk`) with a single solid vertex color (`src/game/debris.rs`);
  no rock/terrain material detail, no dust puff on landing. (Shrapnel and body-part
  gibs reuse real meshes and are the exception.) Design: 04(e).
- Dust and mist: single-color sprites with an erosion factor only; no texture,
  no lighting.
- Wave-level wet look: no coupling between sea state or water level and shore
  gloss. Calm water should mirror, rough water should break reflections (partly an
  engine roughness-from-FFT matter), and a receding wave or lake should leave the
  P6 moisture trail — which is tracked but not built. Design: 04(a).
- Seabed sediment dynamics: sand on the bottom never moves. No shifting ripples,
  no cloud that lifts when something interacts hard (hull scrape, blast, dive
  entry) and slowly resettles, no turbidity plume downstream. Design: 04(b)
  explosions-in-water + height-field impulses, turbidity as a decaying field.
- Fish variety: only the current fauna set (drifters/flocks/crawlers plus the
  Devonian survey species). No expanded reef/pelagic variety, no day/night
  behavior differences.
- Night and from-below look: water lighting does not fully follow time of day
  (moon glitter path, dimmed SSS/scatter at night), and the surface seen from
  below is still map fog — no Snell-window sky, no wave-silhouette ceiling, no
  descent transition.

### 13.3 Plan update (extends sections 8 and 10.5)

- [ ] P9 — Rain and snow look (Tier T1 engine / T3 assets+tours; 04(b)(c)):
  speed-stretched rain streaks with lighting/depth response, impact rings plus
  sparse height-field stamps (with P5), and capped `Puddle` spawning under
  sustained rain; shaped/sparkling snowflakes with ground sheen tied to snow cover.
  Validate with storm vs dry captures over lake and street, both graphics modes.
- [ ] P10 — Debris, dirt, dust and explosion look (Tier T1 engine path / T3 meshes,
  tours; 04(d)(e)): rock/terrain material detail and color variation on flying
  chunks, dust puffs on landing/takeoff, lit textured dust/mist sprites; explosion
  upgrades per 04(d) (six-way lightmaps, motion-vector flipbooks, soft particles).
  Validate with breach/blast captures against the current flat chunks.
- [ ] P11 — Wave-state wet look (Tier T1; 04(a)): shore gloss driven by sea state
  and water level (calm mirror → rough breakup note for the engine), plus the P6
  receding-water moisture trail. Validate with calm/storm and raise/lower lake
  captures.
- [ ] P12 — Close the puddle loop (Tier T2; 04(a)): rain and spills feed one
  `Puddle`/wetness path with growth, evaporation and the existing oxidation model;
  validate with a long storm soak (no unbounded decal count).
- [ ] P13 — Seabed sediment that moves (Tier T1 engine field + T3 tuning; 04(b)):
  sand ripple shift plus resuspension clouds on strong interaction (hull scrape,
  dive entry, blast) with settling over seconds and a downstream turbidity tint;
  intensity scaled by impulse strength, capped particle/plume budget. Validate
  with blast + hull-scrape captures over sand in clear water, day and night.
- [ ] P14 — More fish varieties (Tier T2/T3 game-side): expand the reef/pelagic
  set beyond drifters/flocks/crawlers and the Devonian survey species, with
  day/night presence differences and fright/flock response to blasts and boats.
  Validate with dive tours counting species per transect plus a night-dive pass.
- [ ] P15 — Night water and the view from below (Tier T1; 03(a)/04): moon glitter
  path and dimmed scatter/SSS at night coupled to time of day and palette; surface
  seen from below with Snell-window sky, wave-silhouette ceiling and a descent
  transition instead of flat fog. Validate with sunset→night captures above and
  below the surface on CLEAR and TURBID bodies.

## 14. Incoming external research (triaged, not adopted)

Two zip drops, extracted without modification. Spanish drafts; nothing below is
verified implementation guidance yet, and none of it overrides sections 1–13
without a §12 survey.

### 14.1 Visual SOTA pack (`docs/visual-sota/`, 6 docs)

- `00_INDICE_Y_AUDITORIA_WIEL_RTS.md`: audit of the current pipeline plus the
  index of the other five. Agrees with this document on neutral-`0.5`, HD pack
  direction, heightfield + impulses and tour-based validation.
- `01_NUBES_PROCEDURALES_Y_VOLUMETRICAS.md`: 2D/2.5D vs volumetric cloud tiers,
  baked 3D noise, temporal reprojection, cloud shadows. New area for this plan;
  no game-side cloud work is tracked yet.
- `02_TEXTURAS_BIOMAS_Y_TERRENO_SOTA.md`: biome `MAT_*` splits, height-blending,
  triplanar, hybrid CC0/AI pipeline. Same direction as P4 and [TEXTURES.md](TEXTURES.md)
  Phase 2, but with different layer names — unify naming before any code.
- `03_AGUA_OPTICA_Y_PALETAS_DE_COLOR.md`: full optics struct, FFT errata checklist,
  7 proposed water palettes. Conflicts to resolve first: 7 presets vs the current
  6 local palettes + 3 lab optics (mapping undecided); every engine-file claim
  (cascade sizes, shader line numbers, foam behavior) is engine-side and was not
  verifiable from this repo.
- `04_FLUIDOS_INTERACTIVOS_NADO_BARCOS_GOTAS.md`: heightfield + `WaterImpulse`,
  Kelvin ribbons, lens drops, pass order. Aligns with P3/P5; the impulse struct
  and budgets are proposals, not accepted API.
- `05_OPTIMIZACION_PRESUPUESTOS_Y_PLAN_DE_IMPLEMENTACION.md`: per-tier ms/VRAM
  budgets and a phased engine/game split. Budgets are hypotheses until measured
  here; no cross-run GPU comparisons.

### 14.2 Vegetation drafts (`docs/vegetation/`, 4 docs, separate track)

- `01_PR_Y_ARQUITECTURA_VEGETACION_SOTA.md` (GPU-driven architecture + PR template;
  its proposed filenames differ from the reviewed English set — convention clash
  to resolve), `02_CATALOGO_ASSETS_VEGETACION_BIOMAS.md` (asset catalog),
  `03_EDITOR_PINCEL_MULTIBIOMA.md` (multi-biome brush editor),
  `04_PLAN_INVESTIGACION_Y_MAPAS_DE_PRUEBA.md` (phased plan + 6 test maps).
- Owned by PENDING "Vegetation research"; the English docs 01–05 remain the
  reviewed baseline. Spanish drafts are unreviewed — do not implement from them
  until triaged against that baseline.

### 14.3 Adopted companions 03 + 04 (received; normative deltas applied above)

- `docs/03_TEXTURE_DESIGN_PATCH_SECTIONS.md`: drop-in spec for this document.
  Applied: tiered §12 with T1/T2/T3 + session protocol, revised P7 (§10.2),
  gate P8-0 (§10.4/plan), decoupled P5/P6 fallbacks (§10.1/§10.3/plan). Referenced,
  not duplicated: 03(f) §§1–7 engine-side upgrades (biplanar, height-blend,
  phasor-noise PBR, TMA cascades, POM guardrails) — adopt via engine requests
  with Tier-1 surveys, not by copying.
- `docs/04_VFX_PARTICLES_WEATHER_WETNESS_SOTA.md`: VFX/wetness design elaborating
  §13 and P5/P6/P9–P12 (unified `apply_wetness()`, 3-layer rain, curl-noise snow,
  six-way-lightmap explosions, low-poly debris). Referenced, not duplicated; the
  plan items above are the binding checklist.
- Numbering note: `docs/03|04`, `docs/visual-sota/00–05` and `docs/vegetation/01–04`
  are folder-local schemes that happen to overlap — always cite with the folder.
- Engine-side claims and citations in all four packs are as-authored; nothing
  marked `[unverified/proposal]` may be implemented until its Tier survey passes.
  No URLs were invented in this registration; exact links live in the source docs
  and must be re-verified (reachable, correct paper/section) before use.




