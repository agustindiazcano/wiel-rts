# Atmosphere, Weather, Fog, Volumetric Clouds & Culling Plan

> **Scope**: Visual calibration, extreme weather (electric/space/snow storms), Half-Life 2-style dense/moving mist fog, Skyrim/Nubis3-style volumetric clouds, draw distance, distant impostors, and indoor/window occlusion culling.
> **Split**: Reusable shaders, sky/fog/cloud passes, impostors, and portal culling primitives live in **`wiel-engine`**; editor dials, weather presets, map overrides, and room/window definitions live in **`wiel-rts`**.

---

## 1. Current Baseline Audit

| System | Existing State | Key Gaps |
| --- | --- | --- |
| **Lighting & Sky** | `custom.rs` (`Set::Sky`: Fair/Overcast/Storm/Alien/Space, `FogColor`, `LightColor`, `SunHeight`, `Sun`, `Moon`, `Season`); `dials.rs` (`Hour`, `DayCycle`, `SunHeading`, `Halo`, `LightPower`, `Shade`, `NightLight`, `Red/Green/Blue`). | No localized storm lighting cells, no space-storm nebula/ion sky mode, no per-map draw distance override. |
| **Thunder / Lightning** | `StormDirector` (`blackstorm.rs`) spawns single ground bolts within 14–44 m + uniform global `flash`. | No intra-cloud / cloud-to-cloud sheet lightning, no adjustable storm cell size (small squall vs. massive supercell), no distance-delayed thunder. |
| **Snowstorms** | `BLIZZARD` preset (`Snow=1.0`, `Wind=0.8`, `Fog=0.65`) + `WeatherShow` snow particles. | No blowing ground-drift whiteout layer (unlike sand `dust()`), snow fog bottoms out at `15..190 m` instead of true whiteout. |
| **Fog & Mist** | `reach_of_fog(1.0)` bottoms out at `6..85 m`; `WeatherShow::mist()` fades sprites out within 4–14 m; `froxel.wgsl` has static height falloff. | Cannot reach **1 m dense visibility**; no wind-advected moving 3D mist/fog pockets; no HL2-style layered near-fog + skybox fog blend. |
| **Volumetric Clouds** | `engine-test/src/shaders/sky.wgsl` has Nubis3 3D raymarched `volumetric_clouds` (`CloudMode`), while editor `Clouds`/`CloudSize` only drive `MeshId::StormCloud` geometry puffs. | Editor dials do not drive volumetric cloud type, altitude, density, anvil thickness, or internal cloud lightning illumination. |
| **Draw Distance & Impostors** | Global `graphics.rs` `draw` (50–300%) + `ImpostorBank` (16 meshes / 4096 instances, trees/storm clouds only). | No per-map/editor draw-distance calibration; buildings, props, and custom models are not registered in `ImpostorBank`. |
| **Indoor / Window Culling** | General CPU 192×108 HiZ (`occlusion.rs`) + GPU Hi-Z (`hiz.rs`) + `World::indoors` / `town.rs` storey cuts. | No dedicated **indoor room/window portal culling** that skips exterior geometry when indoors except through visible window/door openings. |

---

## 2. Electric, Space & Snow Storms

### 2.1 Electric Storms (Engine + Game)
- **Storm Cell Model (`src/game/weather.rs`, `src/game/blackstorm.rs`)**:
  - Add editor dials: `StormSize` (`"storm_size"`, `0.1..=2.0`, Small Squall → Massive Supercell) and `CloudLightning` (`"cloud_bolts"`, `0.0..=1.0`).
  - Support two bolt classes:
    1. **Cloud-to-Ground (CG)**: jagged branching bolt from cloud base (`CEILING`) to terrain, casting a transient point light + ground scorch.
    2. **Intra-Cloud / Sheet Lightning (IC)**: horizontal/diagonal luminous branches inside the cloud deck + localized volumetric cloud glow pulse (`cloud_flash_pos`, `cloud_flash_radius`, `cloud_flash_intensity` passed in `SceneUniform` or `sky.wgsl` uniform) so lightning visibly illuminates clouds from within!
  - **Realistic Thunder**: compute sound delay `dist / 343.0` s and low-pass rumble attenuation based on distance and storm cell size.

### 2.2 Giant Space Storms (`Sky::Space`)
- Add `Set::SpaceStorm` (`OFF`, `NEBULA`, `ION STORM`, `SOLAR FLARE`) or drive from `Dial::Lightning` + `Dial::Wind` when `Sky::Space` is selected:
  - **Engine (`sky.wgsl`)**: procedural multi-octave swirling cosmic nebula & aurora ribbons in the sky dome, pulsed by ion-storm discharges.
  - **Game (`weather.rs`)**: high-altitude glowing plasma/ion arcs, drifting charged dust motes, and optional `radiation`/`emp` gameplay hazard ticks.

### 2.3 Realistic Snowstorms / Blizzards
- Add a ground-hugging **blowing snow-drift sheet** in `WeatherShow` (mirroring `dust()` for sandstorms, tinted cold white-blue and aligned with `wind()`).
- Extend snow fog curve so `Snow >= 0.8` + `Wind >= 0.7` can drop visibility to `4..25 m` whiteout with gusting opacity waves.

---

## 3. Half-Life 2 / SOTA Fog & Moving Mist

Goal: Support everything from crisp clear air to **1 meter zero-visibility soup**, static or wind-driven moving mist, with atmospheric depth.

- **New Editor Dials (`dials.rs`)**:
  - `FogRange` (`"fog_range"`, `1.0..=500.0` m, logarithmic slider): explicit visibility distance where fog reaches 95% opacity — allows true **1 m** visibility!
  - `MistSpeed` (`"mist_speed"`, `0.0..=2.0`, `0.0` = static eerie mist, `>0` = drifting wind-driven banks).
  - `MistHeight` (`"mist_height"`, `0.5..=25.0` m): ceiling height of ground-hugging mist.
- **Engine (`froxel.wgsl` + `common.wgsl`)**:
  - Add 3D world-space animated fBm / simplex noise (`p * scale + wind * time * mist_speed`) into `froxel.wgsl` density injection so mist visibly rolls and swirls through streets, forests, and doorways.
  - Add HL2-style **dual-zone fog** in `common.wgsl` (`fog_factor` for Toaster/Classic too): smooth exponential-squared close-range density + horizon sky-color blending so silhouettes emerge naturally out of dense fog without harsh pop-in.
  - Remove the `4..14 m` near-fade hole in `WeatherShow::mist()` when dense mist is enabled, replacing it with soft depth-faded camera-close fog wisps.

---

## 4. Volumetric Clouds (Skyrim / Nubis3-Style)

- **Cloud Types (`Set::CloudType`)**:
  1. `CUMULUS` — puffy fair-weather clouds (default).
  2. `STRATUS` — flat overcast blanket.
  3. `ANVIL` — towering cumulonimbus storm towers with dark bases and bright tops.
  4. `CIRRUS` — high wispy streaks.
  5. `VALLEY_MIST` — **Skyrim-style low-altitude volumetric mountain/valley cloud banks** hugging ridges and peaks!
- **Engine (`sky.wgsl`)**:
  - **Temporal Reprojection (Prerequisite)**: add a quarter-res / temporal reprojection buffer for volumetric clouds before expanding cloud types, preventing UHD 620 stalls when adding `VALLEY_MIST` or `ANVIL`.
  - Expose `cloud_params: vec4<f32>` (`coverage`, `thickness`, `altitude`, `type_id`) and `cloud_flash: vec4<f32>` (`xyz = world pos`, `w = intensity`) in the sky/scene uniform.
  - In `volumetric_clouds`, shape vertical density profiles per `type_id` and add single-scattering internal flash glow from `cloud_flash` for dramatic lightning inside storm clouds.
  - Keep `TOASTER` / `Fast2D` fallback lightweight using matching 2D layered procedural dome noise + `StormCloud` impostors.

---

## 5. Draw Distance, Distant Impostors & Indoor/Window Culling

### 5.1 Draw Distance Calibration
- Expose a per-map/editor `DrawRange` override (or quick preview slider in `SKY` / `GRAPHICS`) synced with `camera.far` and `Quality::draw_distance` so map authors can test visibility budgets from 80 m (foggy horror) to 2,500 m (mountain vista).

### 5.2 Expanded Octahedral Impostors (`engine-test/src/impostors.rs`)
- Raise `MAX_IMPOSTOR_MESHES` from `16` to `64` and `MAX_IMPOSTOR_INSTANCES` from `4096` to `16384`.
- Register distant static buildings (`House`, `Cabin`, `Lodge`, `BigCity` towers), vehicles, and large props beyond `detail_distance` with dithered cross-fade (`impostor_fade`) so popping is invisible while cutting distant triangle count by >80%.

### 5.3 Indoor / Portal / Window Occlusion Culling
- **Problem**: When the player enters a building (`World::indoors(eye)`), the renderer still submits and shades exterior terrain, trees, distant buildings, and traffic even when solid walls block 95% of the view.
- **Design**:
  1. **Room & Portal Metadata (`wiel-rts` `world/town.rs`, `world/bigcity/inside.rs`)**:
     - Each building room already knows its AABB (`floor`, `walls`) and exact window/door openings (`Holder::Window`, door rects).
     - Build a lightweight `RoomPortal { center: Vec3, right: Vec3, up: Vec3, half_size: Vec2, open: bool }` list per building (zero per-frame heap allocation).
     - **Destructible Panel Support (`ruins.rs`)**: track `broken_panels` per room — either emit each breached wall panel as an open portal, or automatically bypass portal culling for any damaged room so exterior objects are never falsely culled through blown-up walls.
  2. **Portal Frustum Clipping (`wiel-engine` `src/culling.rs`)**:
     - When `renderer.set_indoor_portals(room_aabb, &visible_portals)` is active:
       - Objects **inside** `room_aabb` (or adjacent connected rooms) are tested against the normal camera frustum.
       - Objects **outside** `room_aabb` are tested against the **union of narrowed frustums** projected from `camera_pos` through each front-facing, in-frustum window/door portal!
       - If the player looks at a solid interior wall (zero portals in view), **100% of exterior props, terrain tiles, traffic, and distant buildings are culled on CPU in <0.05 ms**!
       - If the player looks through a window, ONLY exterior objects intersecting that window's portal frustum are rendered.
  3. **Validation**: Verify in `TOWN`, `SNOW TOWN`, `BIG CITY` hospital/police/mall, and custom editor buildings using `sandbox/bench_town.txt` (measuring draw calls, GPU ms, and zero missing exterior objects through windows/doors).

---

## 6. Sequenced Rollout

1. **Phase A (Fog & Storms)**: `FogRange` (down to 1 m), moving 3D mist in `froxel.wgsl`, blowing snow drift, and intra-cloud sheet lightning + `StormSize`.
2. **Phase B (Volumetric Clouds & Space Storms)**: `Set::CloudType` (including Skyrim-style `VALLEY_MIST` & `ANVIL`), cloud-internal lightning glow, and `Sky::Space` ion/nebula storms.
3. **Phase C (Impostors & Indoor Portal Culling)**: 64-mesh `ImpostorBank` expansion + `RoomPortal` frustum culling for `TOWN`/`BIG CITY`/custom buildings, benchmarked on Intel UHD 620.
