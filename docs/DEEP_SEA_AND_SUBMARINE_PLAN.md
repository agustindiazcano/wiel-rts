# Deep-Sea Map, Drivable Submarine, Full Water Color Spectrum & Underwater Ecosystem Plan

> **Extends**: [WATER_RENDERING.md](WATER_RENDERING.md) and [SWIMMING_AND_DIVING_PLAN.md](SWIMMING_AND_DIVING_PLAN.md).
> **Builds on**: Existing `MapId::Devonian` (`DEVONIAN REEF`) underwater swimming/fish-school foundation, `wiel-engine` `WaterPalette` + `froxel.wgsl` volumetric spotlights, and `vehicles.rs`.

---

## 1. Full Water Color Spectrum (Presets + Free RGB Gamut)

### Current State
Today `water::Palette` (`src/game/custom/water.rs`) has **6 fixed presets**: `Clear`, `Tropical`, `Atlantic`, `Turbid`, `Glacial`, and `Mineral`.

### Planned Expansion
1. **Expanded Curated Presets** (both global sea and local bodies):
   - `Clear` (crystal cyan-blue)
   - `Tropical` (bright lagoon turquoise)
   - `Atlantic` (deep cold slate-blue)
   - `Abyssal` (deep midnight navy-black for open trench)
   - `Amazon` (warm muddy river ochre-brown, high sediment turbidity)
   - `DarkRiver` (dark coffee/peat/tannin brown, low visibility)
   - `LightClay` (light sandy-ochre silt brown, shallow river/estuary)
   - `Turbid` (murky algae green-brown)
   - `Glacial` (cold pale alpine blue)
   - `Mineral` (vivid emerald-teal)
2. **Free RGB Custom Water Tint (`WaterRed`, `WaterGreen`, `WaterBlue`)**:
   - Add optional custom RGB tint sliders (`0.0..=1.5`, default `1.0` = pure preset) for both the global sea and any selected local water body, multiplying `scatter` and `sss` smoothly so the author can dial in **any color in the full spectrum** (from dark chocolate brown or milky clay to neon alien violet or deep indigo) while preserving realistic depth-based Beer-Lambert absorption!

---

## 2. Underwater Flashlight, Volumetric Beams & Suspended Particles

### 2.1 Underwater Flashlight & Submarine Floodlights
- **Volumetric Light Cone (`wiel-engine/src/shaders/froxel.wgsl`)**:
  - When `camera_eye` is submerged (`depth > 0`), boost froxel scattering anisotropy (`g ~ 0.65`) and tie local fog density to the active water body's `turbidity` + depth zone.
  - Player handheld **underwater flashlight (`F`)** and **submarine dual floodlights** submit as `Renderer::push_spotlight`, carving crisp volumetric light shafts through dark or murky water!
- **Underwater Suspended Particles (`wiel-rts` `src/game/weather.rs` / `underwater.rs`)**:
  - Camera-relative 3D drifting particle volume (reusing the zero-alloc wrapping box architecture of `WeatherShow`) active whenever submerged:
    - **Shallow / Sunlit**: bright drifting plankton motes, sand silt stirred near the seabed, rising air bubbles, and shimmering Snell-dispersed RGB caustic shafts.
    - **Murky / River (`Amazon`, `DarkRiver`, `Turbid`)**: dense slow-drifting organic sediment specks illuminated strongly by the flashlight cone.
    - **Deep / Abyssal**: slow-falling **marine snow** (organic detritus flakes) catching the submarine headlights and flashlight beam in pitch darkness.

---

## 3. Depth-Stratified Seabed & Procedural Marine Ecosystem

A single continuous depth gradient drives lighting, visibility, seabed biomes, and procedural marine fauna:

| Depth Zone | Visibility & Light | Seabed & Flora | Procedural Marine Fauna |
| --- | --- | --- | --- |
| **Sunlight Zone (`0–20 m`)** | Bright turquoise/clear, strong RGB caustics, sun shafts from surface | White sand ripples, rocky coral shelves, colorful branching/brain corals, swaying kelp & seagrass beds, sunken rocks | Vibrant tropical fish schools (boids), crabs scuttling on sand/rocks, octopuses clinging to crevices (camouflaging & jetting away), sea turtles & rays |
| **Twilight Zone (`20–75 m`)** | Rapidly deepening Atlantic blue, fading caustics, long-range silhouettes | Steep continental drop-off walls, kelp overhangs, shipwrecks, rocky arches | Patrolling sharks (reef & great white), distant **whales** (blue/humpback whales gliding slowly with low-frequency whale song), large pelagic fish schools, drifting translucent jellyfish |
| **Midnight / Abyssal Zone (`75–200+ m`)** | Near-zero sunlight (pitch-black without flashlight or submarine headlights), dense marine snow | Volcanic trench floor, basalt pillars, glowing hydrothermal black-smoker vents, abyssal canyons | **Bioluminescent creatures** (emissive HDR glow + real dynamic point lights!): glowing deep-sea jellyfish, bioluminescent lanternfish schools, anglerfish with glowing lure, glowing tube worms/vents, **giant squids** prowling the deep |

- **Procedural Spawning & Controls**:
  - Deterministic seeded placement around the player/submarine within a streaming bubble (`MAX_SCHOOLS`, `MAX_CREATURES` zero-alloc pools).
  - Editor & map controls to toggle marine life (`AUTO`, `OFF`, `CUSTOM`) and adjust density per group (fish schools, predators/sharks, whales, jellyfish, seabed crabs/octopuses, bioluminescent abyssals, kelp/corals).
  - Engine provides reusable instanced swim-cycle vertex shaders (`anim_fish`, `anim_jelly`, `anim_tentacle`), emissive bioluminescent bloom, and LOD culling.

---

## 4. Drivable Submarine (`VehicleKind::Submarine`)

### 4.1 Model & Views (`src/game/models/vehicles.rs`, `src/game/vehicles.rs`)
- Compact research/tactical submersible (`~7.5 m` long) with panoramic acrylic dome viewport, twin articulated floodlights, dorsal conning fin, twin rear thrusters, side dive planes, and robotic sample arm.
- **Three Camera Views (`C`)**:
  1. External chase camera (with trailing propeller bubble stream and water-contact wake at the surface).
  2. **First-person glass cockpit view**: looking out through the pressurized acrylic dome with integrated diegetic HUD gauges (depth in meters, hull pressure, pitch/roll horizon, heading compass, sonar display, headlight toggle).
  3. Free/orbit inspection camera.

### 4.2 Piloting & Systems
- **Controls**:
  - `W`/`S`: forward/reverse thruster (`max ~14 m/s` submerged, `10 m/s` surfaced).
  - `A`/`D`: yaw rudder turn with realistic hydrodynamic banking & drag.
  - `Space` / `Ctrl`: ballast buoyancy ascend / descend (plus optional pitch-to-dive with mouse).
  - `F`: toggle high-power volumetric floodlights (essential in the Midnight/Abyssal zone).
  - `Q` / `G`: **Active Sonar Ping** — emits an expanding acoustic pulse + HUD sweep highlighting trench walls, sunken wrecks, sharks, whales, and giant squids in total darkness!
  - `E`: enter/exit submarine (when underwater, exiting transitions seamlessly into player scuba/diving; player can swim back and re-board).
- **Depth Pressure & Hull Integrity**: optional pressure warning/creaking audio near crush depth (`>180 m`) with hull damage if pushed past safe rating.

---

## 5. Dedicated Deep-Sea Exploration Map (`ABYSSAL TRENCH` / `DEEP OCEAN`)

- **Map Layout (`src/game/world/abyss.rs`)**:
  - Starts on the sunlit surface beside a floating research platform / carrier dock with a moored **Submarine** (plus a Boat/Jet Ski and free-dive platform).
  - **North/Center (`0–20 m`)**: sunlit coral lagoon & kelp forest teeming with fish schools, crabs, and octopuses.
  - **Mid-Shelf Drop-off (`20–75 m`)**: dramatic canyon wall descending into twilight waters patrolled by sharks, jellyfish, and passing whales, with a sunken freighter wreck to explore.
  - **Deep Trench (`75–180 m`)**: pitch-black abyssal gorge lit only by hydrothermal vents, bioluminescent flora/fauna, giant squids, and the player's submarine floodlights / handheld flashlight!
  - Supports both free exploration and optional survey/discovery objectives (scanning wrecks, vents, and abyssal species).

---

## 6. Sequenced Rollout

1. **Phase 1 (Full Water Color Spectrum — Implemented 2027-01-02)**: Add `Amazon`, `DarkRiver`, `LightClay`, `Abyssal` presets + free full-spectrum RGB sliders (`WaterRed`/`WaterGreen`/`WaterBlue`) for global sea and local bodies with save/undo/redo and backwards compatibility.
2. **Phase 2 (Underwater Flashlight & Marine Snow)**: Wire submerged volumetric spotlight scattering in `froxel.wgsl` + stateless GPU vertex-shader / `GpuParticles` underwater particle volume (plankton, silt, marine snow, bubbles — zero CPU per-particle uploads).
3. **Phase 3 (Drivable Submarine)**: Implement `VehicleKind::Submarine` model, 3D ballast/thruster physics, cockpit view, dual floodlights, and sonar ping; expose in `UNITS -> VEHICLES`.
4. **Phase 4 (Deep-Sea Map & Depth-Stratified Marine Ecosystem)**: Build `ABYSSAL TRENCH` map with Sunlight → Twilight → Midnight zones, coral/kelp beds, crabs, octopuses, sharks, whales, jellyfish, bioluminescent deep-sea life, and giant squids.
