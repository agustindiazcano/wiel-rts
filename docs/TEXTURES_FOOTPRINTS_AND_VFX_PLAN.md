# Realistic PBR Terrains, Glossy Interiors, Footprints & Upgraded VFX Plan

> **Extends**: [TEXTURE_DESIGN.md](TEXTURE_DESIGN.md) and [04_VFX_PARTICLES_WEATHER_WETNESS_SOTA.md](04_VFX_PARTICLES_WEATHER_WETNESS_SOTA.md).
> **Goal**: Give every outdoor terrain (sand, snow, grass, dirt, mud, asphalt) deep POM relief & self-shadowing on par with Alien terrain (`MAT_RESIN`), add glossy/reflective interior floors for houses and shopping malls, add persistent human footprints in sand/snow/mud, and upgrade rock debris, sparks, and combat VFX particles.

---

## 1. Why Alien Terrain Pops Today (and How to Match It Everywhere)

In `docs/TEXTURE_DESIGN.md`:
- `Alien` / library brushes use `MAT_RESIN` with high-contrast height in `mat_normal_height.a`, driving **Steep POM + soft self-shadowing (`Quality::pom_self_shadow`)** in `fs_photoreal.wgsl`.
- Meanwhile, `Grass`, `Dry Grass`, `Dirt`, `Mud`, `Sand`, and `Red Sand` all share one generic `MAT_TERRAIN` layer, `Asphalt` shares `MAT_CONCRETE`, and custom-map `Snow`/`Ice` still fall back to flat `MAT_PLAIN` instead of `MAT_SNOW`/`MAT_ICE` (`v0.1.19`).

### Plan: Dedicated High-Relief Terrain Material Layers (`wiel-engine` + `wiel-rts`)
1. **Expand `MAT_*` array (`wiel-engine/src/textures.rs` & `material_params`)**:
   - **`MAT_SAND` (new)**: wind-carved sand dunes & micro-ripples, high-frequency quartz sparkle specular glints, deep height-map troughs in `.a` so low-angle sun casts crisp POM micro-shadows across every ripple.
   - **`MAT_SNOW` (wire to editor `Ground::Snow` & `Ice` -> `MAT_ICE`)**: fix custom-map `Ground::Snow` and `Ground::Ice` in `models/custom.rs` to use `MAT_SNOW` / `MAT_ICE` instead of `MAT_PLAIN`, with subsurface blue-tinted snow scattering, crystalline sparkles, and drifted height-map relief.
   - **`MAT_GRASS` (split from `MAT_TERRAIN`)**: directional tufted blade-clump normal + height map with deep root cavity AO (`.b`) so grazing light gives rich shadow depth even between 3D grass tufts.
   - **`MAT_ASPHALT` (split from `MAT_CONCRETE`)**: coarse aggregate pebbles in normal/height `.a`, subtle tar-crack relief, and oil-sheen roughness variation (especially striking when wet!).
   - **`MAT_MUD` / `MAT_DIRT`**: deep rutted clay height map + wet puddle specular pockets in cavities (`height < 0.35` -> roughness `0.08`).
2. **POM & Shadow Calibration**:
   - Enable `pom_scale` per material in `material_params(mat_id)` (e.g., `MAT_SAND = 0.045`, `MAT_SNOW = 0.050`, `MAT_ASPHALT = 0.025`, `MAT_GRASS = 0.040`, `MAT_ROCK = 0.065`) with self-shadowing (`pom_self_shadow`) on `HIGH`/`ULTRA` and crisp normal-mapped relief on `LOW`/`TOASTER`.

---

## 2. Glossy & Reflective Interior Floors (Houses & Shopping Malls)

- **New Material Layer: `MAT_POLISHED_FLOOR` (`wiel-engine`)**:
  - Two sub-styles via vertex color + roughness/normal:
    - **Mall / Hospital / Civic Marble & Ceramic Tile**: crisp grout grid in normal/AO, low roughness (`0.08..0.18`), clearcoat sheen (`Rough SSR` + `EnvProbe` + `LTC Area Lights` ceiling strip reflections!).
    - **House Polished Hardwood / Parquet (`MAT_WOOD_FINE`)**: splits fine varnished floorboards (`roughness 0.18..0.28`) from rough wooden crates/fences (`MAT_WOOD`, already tracked in `PENDING.md`).
- **Game Wiring (`wiel-rts`)**:
  - Assign `MAT_POLISHED_FLOOR` to `BIG CITY` shopping mall concourses, hospital lobbies, police station floors (`models/rooms/civic.rs`), and bathroom/kitchen tiles in `models/town.rs`.
  - Assign `MAT_WOOD_FINE` to living room/bedroom floors in `TOWN` / `SNOW TOWN` / custom houses.
  - Ensure `EnvProbe` (`push_env_probe`) is placed inside major mall/civic halls so glossy floors reflect ceiling lights and storefronts even when SSR rays go off-screen!

---

## 3. Human Footprints & Vehicle Tracks in Sand, Snow & Mud

- **Engine Decal Extension (`wiel-engine/src/decals.rs`)**:
  - Add `DecalKind::FootprintLeft`, `DecalKind::FootprintRight`, and `DecalKind::TireTrack` to the projected screen-space decal pool (`MAX_DECALS` raised to `1024` ring buffer).
  - Shade footprints with a **normal-mapped recessed boot-tread depression** + subtle darkened cavity AO + raised rim highlight so each footprint catches directional sunlight and shadows!
  - Optional depth tint: darker wet soil in `Mud`, cool blue shadow in `Snow`, warm ochre shadow in `Sand`.
- **Game Emission (`wiel-rts` `player.rs`, `allies.rs`, `zombie.rs`, `crowd.rs`)**:
  - Hook into the gait step phase (`legs.rs` / `gait.rs` foot-plant event): whenever a human unit's left or right foot plants on `GroundSurface::Sand | Snow | Mud | WetDirt` (or wet shoreline!), submit a rotated `FootprintLeft`/`FootprintRight` decal aligned with the unit's `yaw` and foot lateral offset (`±0.14 m`).
  - Scale footprint depth by unit weight (heavy `Exosuit` / `Juggernaut` leaves deep prints) and fade out cleanly over 45–90 seconds (faster in heavy rain or snowstorm!).

---

## 4. Upgraded Rock Debris, Sparks & Combat VFX Particles

### 4.1 3D Rock & Concrete Debris (`debris.rs`, `ruins.rs`, `effects.rs`)
- Replace flat single-box/particle rubble with **4 sculpted faceted 3D rock/concrete chunk meshes** (`MeshId::ChunkA..D`, 12–24 tris each, random non-uniform scale & angular spin) with real bounce, ground friction, and dust trails on impact.
- Surface-aware debris: bullets/explosions on `Rock`/`Concrete`/`Asphalt` eject gray stone chunks + mineral dust; on `Dirt`/`Grass`/`Sand` eject clods + billowing dirt plumes; on `Wood` eject elongated splinters; on `Snow` eject powdery snow bursts.

### 4.2 Realistic Sparks & Ricochets (`engine-test/src/particles.rs` + `ordnance.rs`)
- **Velocity-Stretched Emissive Sparks**: elongate GPU compute particles along their instantaneous screen-space velocity vector (`length(vel)`) with temperature-to-color cooling (`white-yellow 4000K` -> `bright orange` -> `deep red ember`) over lifetime!
- **Depth-Colliding Spark Bounces**: leverage `Quality::gpu_particles` screen-space depth collision (`particles.rs`) with high restitution (`0.55`) and tangential scatter so sparks spray off metal armor, tanks, concrete walls, and asphalt roads and skitter across the floor!
- Add dedicated **muzzle-flash embers**, **welding/grinding spark showers** (engineer repairs & burning vehicles), and **bullet ricochet streaks**.

### 4.3 Multi-Layered Explosions & Impacts
- Combine 4 synchronized layers on explosions/impacts:
  1. Core HDR fireball flash + dynamic point light + shockwave distortion ring.
  2. Velocity-stretched glowing sparks & burning embers.
  3. 3D spinning rock/metal debris chunks (`ChunkA..D`) + persistent crater/scorch decal.
  4. Volumetric/sheet smoke plume (`SmokeSheet`) tinted by ground surface (`earth`, `fuel`, `snow`, `sand`).

---

## 5. Sequenced Rollout

1. **Phase 1 (Sand, Snow & Terrain POM Parity — Started 2027-01-02)**: Wire `Ground::Snow`/`Ice` to `MAT_SNOW`/`MAT_ICE`, add `MAT_SAND` and `MAT_ASPHALT` with high-relief height maps + POM self-shadowing (respecting partial `hd_pack.wtx` overrides), and upload native BC5 normals in `textures.rs` without CPU decode/BC7 re-encode. Remaining: `MAT_GRASS`/`MAT_MUD` dedicated layers.
2. **Phase 2 (Glossy Interior Floors)**: Add `MAT_POLISHED_FLOOR` + `MAT_WOOD_FINE`, wire to `BIG CITY` mall/hospital/police and `TOWN` houses, and place interior `EnvProbe`s.
3. **Phase 3 (Human Footprints)**: Add `DecalKind::FootprintLeft/Right` normal-mapped recessed decals in `wiel-engine` (distance-culled `< 35 m` with fade to bound UHD 620 overdraw) and emit on foot-plant across sand, snow, mud, and wet shorelines.
4. **Phase 4 (3D Rock Debris & Velocity-Stretched Sparks)**: Add faceted `ChunkA..D` debris meshes, velocity-stretched temperature-graded GPU sparks in `particles.rs`, and surface-aware impact kits.
