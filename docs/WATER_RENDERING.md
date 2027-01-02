# Water rendering and interaction

The game pins Wiel Engine v0.1.33. The renderer changes below belong in Wiel Engine. The game owns the editor controls, saved bodies, and events produced by soldiers, boats, and impacts.

## Local preview

Use the local Wiel Engine Cargo patch documented in [AGENTS.md](../AGENTS.md) and enable `local-water-optics` in the game. The published pin remains `v0.1.33`. High and Ultra enable refraction for the six optical presets. Use `gfx set waterrefraction 0` to disable the effect at the same quality setting, or set it to `1` to enable it again. Toaster, Photoreal Classic, and OpenGL use the premultiplied blend fallback. The depth guard reads full-resolution opaque depth and checks every contributing texel before bilinear color filtering.

Run [the local-water tour](../sandbox/local_water_tour.txt) in an empty maps directory, then run [the refraction tour](../sandbox/water_refraction_tour.txt) with that directory. The body table uses a bounded read-only uniform buffer so the analytic path can use it without compute or storage buffers. Opaque shading uses the body footprints for attenuation and caustics.

## Editor, shoreline and aquatic environments (2027-01-02)

### 1. Fix and verify live editing (T3 game integration, T1 renderer where needed)

The author reports that switching sea styles and adjusting transparency in the editor fail to produce the expected visual changes. The shoreline in the contact captures also reads as a broad, hard white outline. Reproduce the editor report before attributing it to the renderer, saved settings or UI. The current local WATER COLOR selector sets the palette for new placement and for the separate COLOR LOCAL WATER tool. Make the scope explicit and give the selected body a live preview. Cover the global sea and an existing local body, including live updates, undo/redo and save/reopen, with the same camera and lighting in High and Toaster. Include existing maps and the legacy NEW WATER COLOR key in the checks.

Give the global sea and each local body independent controls for appearance, wave behavior, and aquatic life. Provide useful defaults with optional overrides. Expose water tint and clarity, reflection strength, and refraction strength separately. Map clarity to depth-based transmission so shallow water can reveal the bed while deeper water remains less transparent. Let reflection and transmission coexist with viewing-angle response. Keep wave height, length, speed and wind direction separate from the optical palette and verify that changing one property updates the intended surface immediately.

**Implemented (2027-01-02)**:
- `MapId::Custom` now submits live `Plan::ocean_config()` to `Renderer::set_ocean_config` every frame, wiring `Set::WaterColor`, `Dial::WaterClarity`, `Dial::WaterReflection`, `Dial::WaterRefraction`, and all wave dials directly to the global sea.
- `Editor::selected_water` + `Tool::SelectLocalWater` (`SELECT LAKE` / `EDITING: GLOBAL SEA` scope toggle) lets the author edit either the global sea or any placed local water body live (color, clarity, reflection, refraction, and per-body `waves`), with full undo/redo and JSON save/reload (`clarity`, `reflection`, `refraction`, `waves` default-skipped for backward compatibility; legacy `new_water_color` key preserved).
- Added `NEON WATER ORBS` (`Editor::water_neon` / `make water neon on|off`) in the editor Water panel: 6 vibrant HDR neon lights orbit and plunge in and out of the edited sea or lake, casting real dynamic point lights and emitting water-contact impact ripples on every waterline crossing to test water combinations live.
- Engine `WaterPalette::with_controls` packs `reflection` into `optics.foam.w` (zero uniform size change) and `Renderer::submit_water_body_styled` carries per-body `wave_scale` in `shore.z`. Shoreline shaders (`common.wgsl`, `water_refraction.wgsl`, `water_fft.wgsl`) now feather the contact edge, break up foam into organic world-space patches, and apply organic noise-modulated wet-shore darkening to both local lakes and the global sea.
- See [the live editor tour](../sandbox/water_editor_live_tour.txt).

### 2. Improve shoreline rendering (T1 renderer, T3 map validation)

Break up the uniform foam outline. Shape the transition from dry and wet ground to shallow water using depth and actual ground intersection. Let foam gather in patches, carry it with wave run-up where available, and fade it as the water retreats. Use the same camera to compare the old and new edge on a shallow beach, a steep bank and an elevated lake. Also check grazing angles near docks and confirm that a dry depression stays dry.

### 3. Distinct water environments (T1 renderer and simulation, T3 editor presets)

- **Atlantic ocean** — Combine a long directional swell with shorter wind waves. Tune wind direction, fetch, crest roughness and whitecaps, then verify from sea level, above the coast and from a moving boat. The existing ATLANTIC optical palette is one input to this preset. The broader wave behavior is a separate requirement.
- **Arctic sea** — Support cold-water optics, patches of thin ice, floating floes and open leads where waves remain visible. Start with rendering, placement and clear boundaries between ice and liquid. Treat drifting floes, collisions and breaking ice as a follow-up.
- **Frozen lakes** — Let the editor freeze a selected local lake fully or partially. Support frost, a readable ice edge and optional cracks or visible water under clear ice. Tie the selected state to liquid contacts and walkable ice rules. Keep any breakage follow-up distinct from the initial preview.

### 4. Procedural aquatic life (T3 game integration)

Give each body a default aquatic community derived from its habitat. The editor should allow the author to keep the default, disable life, or choose groups and density for fish schools, algae or kelp, and other aquatic life as assets become available. Make placement repeatable from the map seed. Place rooted vegetation on suitable submerged beds, reserve open swimming and boat lanes, and filter fauna by depth, temperature, fresh or salt water, and ice cover. Save and reload overrides per body. The engine supplies reusable rendering, instancing, animation, culling and LOD. Habitat rules, species, defaults and editor choices belong to the game. See [Deep-Sea Map, Drivable Submarine, Full Water Color Spectrum & Underwater Ecosystem](DEEP_SEA_AND_SUBMARINE_PLAN.md) for the full custom RGB water spectrum, underwater volumetric flashlight + marine snow, drivable submarine, and depth-stratified marine life (corals, kelp, crabs, octopuses, sharks, whales, jellyfish, bioluminescent abyssals, and giant squids).

## Optical parameters

In `src/ocean.rs`, define `WaterPalette` with `extinction: [f32; 3]` in inverse meters, linear RGB `scatter`, `sss`, and `foam_tint`, plus scalar `turbidity` and `refraction`. Turbidity controls caustic contrast and the near-surface sediment contribution. Add `OceanConfig::palette` with the legacy optical constants as the default. Pack four aligned lanes after `params` in `OceanRenderUniform` and mirror them in `water_fft.wgsl`.

| Lane | RGB | W |
| --- | --- | --- |
| `extinction` | absorption per meter | turbidity |
| `scatter` | deep scattering color | refraction strength |
| `sss` | crest scattering color | reserved |
| `foam_tint` | foam color | reserved |

The resulting ocean uniform is 96 bytes. Write the active values in the render uniform upload, independently of spectrum rebuilds. In `src/types.rs` and `common.wgsl`, append two named `vec4` fields for `water_extinction` and `water_scatter` to `SceneUniform`; keep the existing `fx` indices unchanged. `Renderer` fills both from its selected global palette in the scene update, with existing per-map scattering overrides resolved there. Mirror the layout wherever the scene uniform is declared independently and verify the Rust/WGSL size and offsets before enabling the pass.

| Preset | Extinction | Scatter | Crest SSS | Foam tint | Turbidity | Refraction |
| --- | --- | --- | --- | --- | --- | --- |
| Clear | 0.24, 0.05, 0.03 | 0.012, 0.180, 0.220 | 0.06, 0.50, 0.55 | 0.98, 0.99, 1.00 | 0.03 | 0.055 |
| Tropical | 0.38, 0.06, 0.04 | 0.008, 0.140, 0.190 | 0.05, 0.45, 0.42 | 0.96, 0.99, 1.00 | 0.05 | 0.055 |
| Atlantic | 0.48, 0.19, 0.16 | 0.014, 0.042, 0.052 | 0.03, 0.14, 0.16 | 0.88, 0.92, 0.93 | 0.30 | 0.045 |
| Turbid | 0.95, 0.55, 0.85 | 0.025, 0.075, 0.032 | 0.08, 0.22, 0.06 | 0.82, 0.85, 0.74 | 0.72 | 0.030 |
| Glacial | 0.32, 0.09, 0.05 | 0.010, 0.065, 0.115 | 0.04, 0.28, 0.38 | 0.92, 0.96, 1.00 | 0.12 | 0.050 |
| Mineral | 0.65, 0.18, 0.55 | 0.022, 0.110, 0.085 | 0.12, 0.55, 0.32 | 0.82, 0.98, 0.90 | 0.25 | 0.050 |

Use separate settings for the optical palette and the wave spectrum. For local water, bind the body index per draw. Pass its level, palette, and horizontal bounds in a read-only buffer. Opaque lighting can use a spatial index of water bodies when it needs to project localized caustics or evaluate wetness. In v0.1.33 the water draw uses one scene-wide flag for FFT and transparency. A local body needs its own flags to keep ocean waves and optics from overriding its appearance.

## Current-frame refraction

1. In `src/renderer.rs`, reuse the HDR output of the opaque pass through a separate, sampleable color attachment. End the opaque pass before the water loop, snapshot the opaque HDR color, then resume with color and depth load operations. Keep the snapshot current through fast camera motion and moving props. The existing `last_frame` includes the previous water pass and uses a different view than current `screen_depth`. Begin on High and measure full-resolution color. For a half-resolution tier, downsample with a conservative depth-aware filter and use point-sampled depth for the guard.
2. Bind color and opaque scene depth for the water pipelines in a dedicated group. Rebuild these bindings when draw scale or window dimensions change. Pass explicit texture dimensions or use `textureDimensions` for address conversion. Fall back to the existing blend path when those resources are unavailable.
3. In `src/shaders/water_fft.wgsl`, derive the water depth from `scene.view_proj * vec4(world_position, 1)`. Its clip W is comparable with engine linear depth. Reconstruct the opaque hit from linear depth and the view ray. For an above-water camera, estimate the segment length in water from the surface hit to the opaque hit. Test the displaced sample against the intersection of its view ray with the water surface or its tangent plane. At depth discontinuities, use the nearest foreground depth over the color filter footprint. Reject offsets past the viewport and offsets whose samples lie in front of that intersection. Fall back to the undisplaced sample and retain Fresnel reflection when a valid background hit is unavailable.
4. In `src/shaders/common.wgsl`, separate illumination reaching submerged geometry from extinction along the view ray. With refraction active, the opaque source includes light attenuation on the path from the sun and any caustics. The water pass applies camera-path Beer–Lambert once, using `T = exp(-path_meters * extinction)`, then combines `opaque_rgb * T + scatter_lit * (1 - T)` with Fresnel, crests, glint, and foam. The legacy blend path still needs opaque-pass view attenuation. The same optical inputs should drive both paths. Use the palette's turbidity to damp caustics in `submerge()` and its foam tint to color the shoreline and Jacobian foam in `water_fft.wgsl`.
5. Preserve premultiplied alpha. When compositing an explicit refracted background, output the full resolved water color multiplied by geometric edge coverage and use that coverage for alpha. The fallback continues to output premultiplied reflection over the opaque framebuffer. Keep depth writes off in the water pass and validate occlusion at the shoreline, under docks, and around partially submerged characters.

## Underwater and interactive passes

### First interaction pass (T1 renderer and T3 game integration)

Use world-space rain rings and a bounded list of 16 expanding contact rings to perturb the existing water normals. The analytic, FFT and Water Lab golden surfaces use the same effect. This adds no simulation texture and leaves the wave displacement and buoyancy calculations intact. Retain elevation and footprint when matching each contact to a submitted water body. Keep the shallow foam adjustment in the depth-guarded refraction path, using depth normal to the surface so its width is less dependent on camera angle.

The game emits contacts for swimmers, wading squad members, boat sterns and hard aircraft arrivals at the waterline or its existing clearance floor. The current aircraft controller still owns flight and crash behavior. The sandbox can replay different sizes at a known contact point using `make water impact X Z SIZE`. The [water contacts tour](../sandbox/water_contacts_tour.txt) exercises a small contact, a heavy splash, a dry depression and rain on two elevated lakes. Compare fixed-resolution, fixed-camera GPU timings on UHD 620 before promoting the preview. To roll back the first pass, build against the published engine pin with `local-water-optics` disabled. That first pass left lens droplets, wet banks and drying, ragdoll contacts, directional wakes, and underwater exit integration for later work.

### Falling bodies, aircraft and exposed banks (T1 renderer and T3 game integration)

Falling ragdolls sweep the bottoms of their collision spheres in the physics step and size the impact from the approach speed. Disabled aircraft fall under gravity and register the first downward surface crossing. The game resolves eligible contacts at the highest crossed water surface within its footprint and above the terrain. A single contact feeds both the expanding ring and spray. The open sea uses its gameplay waterline at 0 m.

Each bounded water body sends its recent high-water level to the engine. When a bank is exposed, the engine retains that level for 0.8 seconds and reduces the wet material response over the next five seconds. The height and footprint tests restrict the effect to the lake bank. Both High and Toaster use the retained level to darken and smooth the ground. This preview covers height changes on bounded bodies. Sea-wave run-up requires additional work.

The extended contact tour drops a ragdoll into the 9 m lake and disables an aircraft over OPEN SEA. Its dry control drops both actor types. The final fixed-camera series raises and lowers the 9 m lake, then captures the exposed bank during and after drying.

The directional wake prototype sends the boat's measured horizontal course with each stern contact. The engine perturbs normals along two widening arms behind the hull with the same bounded contact buffer used for rings. The tour sends a boat along an open-sea autopilot route. The wake stays in the normal pass. Persistent advected foam is a later stage.

The separate ripple and displacement layers follow the approach described by [Mark Finch, Effective Water Simulation from Physical Models](https://developer.nvidia.com/gpugems/gpugems/part-i-natural-effects/chapter-1-effective-water-simulation-physical-models). For the rain normal treatment, see [Sébastien Lagarde, Dynamic Rain and Its Effects](https://seblagarde.wordpress.com/2013/01/03/water-drop-2b-dynamic-rain-and-its-effects/).

- Classify the camera against the same body and surface used by gameplay. When looking through water, integrate only the portion of the view ray inside that body. Use the palette for fog, and include the exit intersection for rays that see sky. Start with depth tint and a continuous waterline. Add bubbles, screen-space light shafts and a refractive meniscus once the color and depth inputs are stable.
- Start with a camera-centered, world-locked 256×256 ping-pong height field over 64 m, stepped at a fixed rate. Snap the origin to texels, clear newly exposed strips, and damp the boundary. Mask out dry ground and select the body by ID so stamps in an elevated lake never affect the ocean below it. Use the local surface height for the footprint test. The laplacian step needs a stable wave speed and fixed timestep. Foam can advect and decay separately.
- Upload bounded impulses from gait contacts, swim strokes, hull displacement and propeller wash, and surface impacts. Read the gradient into water normals, height into vertex displacement, and persistent foam into the surface shading. Treat the wake angle as a measurement of the chosen model. A constant-speed 2D wave equation is nondispersive and does not reproduce a deep-water Kelvin wake on its own.
- Reuse the GPU particle pass for ballistic droplets and mist. Emit a liquid sheet only for stronger impulses. Mask lens droplets to the camera and feed them current-frame color for refraction on emergence, heavy rain, and nearby splashes.
- Add wetness at the shoreline using distance to the actual surface. Hold and decay wetness on hulls and bodies after exit. Filter the FFT gradient by footprint and feed its unresolved normal variance into roughness. Compare CPU buoyancy against sampled FFT height, normals, and phase on the same timed camera route before choosing a shared spectral subset or asynchronous readback.

Compare Toaster, High and Ultra across a dry depression below sea level, two elevated lakes at different heights, a submerged/above-water shoreline crossing, a moving boat, and dry/wet actors in front of the refracted sample. Record opaque-copy bandwidth and the added GPU time separately. The proposed grid and texture sizes are starting points for those measurements.
