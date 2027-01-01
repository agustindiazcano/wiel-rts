# SOTA VFX, Weather, Particles and Unified Wetness Design (`wiel-rts` / `wiel-engine`)

- **Target repository**: `wiel-rts` (game repo). Shader, GPU particle compute, and instancing pipeline changes are requested against `wiel-engine`; `wiel-rts` owns weather controls, debris archetypes, palette/material wiring, flipbook assets, and validation tours.
- **Scope**: Architecture design, validation gates (tour or benchmark per item), and rollback paths only. No source code is included.
- **Verification note**: Paths and symbols verified in `docs/TEXTURE_DESIGN.md` are cited directly. Engine-side shader filenames, proposed WGSL functions, and proposed validation tour scripts not verified in this repo checkout are marked `[unverified/proposal]`.

---

## (a) Unified Wetness: Wave-Driven Shoreline Wetness Sharing the Rain Wetness Path

### Ownership Split
- **Engine (`wiel-engine` request)**: Implement one shared `apply_wetness()` `[unverified/proposal]` shading function in `common.wgsl` `[unverified/proposal]` consumed by terrain, rock, concrete, prop, and hull shaders.
- **Game (`wiel-rts`)**: Supply per-material porosity defaults, weather `rain_wetness` state, and shoreline/rain validation tours.

### Design Specification
Unify rain wetness and wave/water-level shoreline wetness into a single physically based shading path so wet beaches, rocks, and seawalls exhibit the same darkening and specular sky/sun reflection as rain-soaked surfaces:

1. **Unified wetness driver**: Evaluate `wet_level = max(rain_wetness, shore_wet)` per fragment.
2. **Wave-driven `shore_wet` with drying memory**: Compute `shore_wet` from `world_y - (water_level + wave_crest_envelope)` (using the active sea/body wave amplitude without P3, or `water_level + h_p3(x, z)` when P3 exists), paired with a 4-10 second temporal drying memory so retreating waves leave a glistening wet band that dries gradually rather than snapping dry instantly.
3. **Physically based optical response ([Lagarde 2013, Water drop 3b](https://seblagarde.wordpress.com/2013/04/14/water-drop-3b-physically-based-wet-surfaces/))**:
   - **Porosity darkening**: Darken diffuse albedo proportionally to `(1.0 - metalness) * porosity * wet_level` (porous sand, soil, rock, and concrete darken strongly; metals do not darken diffusely).
   - **Specular reflection and roughness drop**: Clamp wet roughness down to `0.08-0.15`, shift dielectric `F0` toward water (`0.02`), and subtly flatten micro-normals in wash films so wet shores catch crisp sun glints and sky/planar reflections.
   - **Physical drying rule**: Wet specular sheen decays faster than porous diffuse darkening (sigmoid drying behavior); mask rain wetness by upward normal so overhangs and interiors stay dry.

### Validation
- **Visual tour**: Capture `sandbox/wetness_shore_tour.txt` `[unverified/proposal]` showing a sloped shoreline across calm, heavy swell, and rain toggles, confirming identical reflection/darkening quality between wave run-up and rain and zero wetness bleed on overhangs.
- **Benchmark**: Confirm <= 0.15 ms overhead on Intel UHD 620 with zero additional texture fetches.

### Rollback
- Force `shore_wet = 0.0` via shader uniform while retaining existing rain wetness, or bypass `apply_wetness()` `[unverified/proposal]` completely on Toaster tier.

---

## (b) Realistic Rain in 3 Layers (Replacing Generic Raindrops)

### Ownership Split
- **Engine (`wiel-engine` request)**: Toroidal 3D GPU rain volume in `gpu_particles.wgsl` `[unverified/proposal]`, screen-space velocity-stretched streak billboarding, nested parallax rain-sheet cylinder/cone pass, and ground-hit splash triggers.
- **Game (`wiel-rts`)**: Storm intensity presets, streak/sheet texture assets, and weather tour validation.

### Design Specification
Generic spheres or unstretched dots fail to read as rain because real drops fall at 7-9 m/s and motion-blur into thin translucent streaks illuminated by refracted and reflected scene light ([Tatarchuk, SIGGRAPH 2006 PDF](https://advances.realtimerendering.com/s2006/Tatarchuk-Rain.pdf); [Lagarde 2012, Water drop 2a](https://seblagarde.wordpress.com/2012/12/27/water-drop-2a-dynamic-rain-and-its-effects/)):

1. **Layer 1 - Near/Mid Camera-Wrapped Toroidal Volume**: Maintain 1,500-4,000 drops in a camera-centered 3D toroidal box inside `gpu_particles.wgsl` `[unverified/proposal]` (modulo-wrapped on camera movement so density stays constant without CPU respawns). Stretch each quad strictly along screen-space relative velocity (`rain_vel - cam_vel`) with tapered streak alpha and subtle luminance/refraction bias (plus lightning-flash opacity modulation per Tatarchuk 2006 so rainfall remains readable against bright skies).
2. **Layer 2 - Far Parallax Rain Sheets**: Render 2-3 nested camera-centered translucent cylinders/cones with scrolling wind-tilted rain-sheet textures and vertical/distance fade to convey heavy storm depth in ~3 draw calls instead of tens of thousands of particles.
3. **Layer 3 - Impact Micro-Splashes**: Pair ground and water hits with small upward-facing 4-frame splash sprites synchronized with the P5 `CircleMap` surface ripples ([Lagarde 2013, Water drop 2b](https://seblagarde.wordpress.com/2013/01/03/water-drop-2b-dynamic-rain-and-its-effects/)).

### Validation
- **Visual tour**: Create `sandbox/vfx_weather_rain_tour.txt` `[unverified/proposal]` testing static camera, fast RTS pan, and FPS sprint under light drizzle and heavy storm to verify velocity-streak alignment, absence of box-edge popping, and ground splash/ripple sync.
- **Benchmark**: Total 3-layer rain pass <= 0.6 ms at 1080p on Intel UHD 620 (<= 0.25 ms on Medium with Layer 1 capped at 1,500 streaks).

### Rollback
- Disable Layer 2 sheets and Layer 3 splashes independently via quality tier flags, or revert to legacy rain particles via a weather-renderer toggle.

---

## (c) Snowflakes: Curl-Noise Volume and Soft Lit Sprites

### Ownership Split
- **Engine (`wiel-engine` request)**: Divergence-free 3D Curl-Noise advection inside the shared toroidal particle volume in `gpu_particles.wgsl` `[unverified/proposal]`, 2D flake tumble rotation, directional forward-scattering tint, and near-camera/depth fade.
- **Game (`wiel-rts`)**: 2x2 soft flake sprite atlas asset, winter biome/weather presets, and tour captures.

### Design Specification
1. **Turbulent Curl-Noise drift**: Reuse the Layer 1 camera-wrapped 3D toroidal volume from Rain, advecting flakes by divergence-free **3D Curl-Noise** ([Bridson, Hourihan & Nordenstam, SIGGRAPH 2007 PDF](https://www.cs.ubc.ca/~rbridson/docs/bridson-siggraph2007-curlnoise.pdf)) so snow swirls naturally in wind gusts without artificial clumping or sinks.
2. **Soft sprite atlas and lighting**: Sample a 2x2 soft-alpha flake atlas (4 organic silhouettes with radial falloff, mipmapped) with per-particle 2D tumble rotation, size variance, and subtle sun forward-scattering plus sky ambient tint so snow matches time-of-day lighting instead of glowing flat white at night.
3. **Mandatory fades**: Apply near-camera frustum fade (eliminating giant lens-clipping quads) and soft-particle depth fade against roofs and terrain.

### Validation
- **Visual tour**: Create `sandbox/vfx_weather_snow_tour.txt` `[unverified/proposal]` testing daytime and nighttime snowfall across both RTS high-angle and FPS eye-level cameras.
- **Benchmark**: Snow pass <= 0.5 ms on Intel UHD 620 (reusing the toroidal buffer from Rain so zero extra persistent VRAM is added when only one weather mode is active).

### Rollback
- Substitute simple wind-vector linear drift (disabling 3D Curl-Noise) on Toaster/WebGL2, or disable snow sprites via weather tier flag.

---

## (d) Explosions: Six-Way Lightmaps, Motion-Vector Flipbooks, Blackbody Core and Soft Particles

### Ownership Split
- **Engine (`wiel-engine` request)**: Six-Way Lightmap particle shader, 0.5-centered RG motion-vector flipbook interpolation, blackbody temperature ramp, short-lived explosion flash point-light hook, and depth-buffer soft-particle fade in `gpu_particles.wgsl` `[unverified/proposal]`.
- **Game (`wiel-rts`)**: Offline baked 4x4 (16-frame) 2-texture Six-Way + motion-vector flipbook assets, explosion archetype definitions (artillery, vehicle, grenade), and combat VFX validation tour.

### Design Specification
Replace generic untextured explosion geometry with a layered GPU particle stack ([Gareth Thomas, Compute-Based GPU Particle Systems, GDC 2014 PDF](https://media.gdcvault.com/GDC2014/Presentations/Gareth_Thomas_Compute-based_GPU_Particle.pdf)):

1. **Six-Way Lightmap Volumetric Smoke and Fire**: Bake 6 directional lightmaps into **2 RGBA flipbook textures** ([Unity VFX Graph Six-Way Lighting Docs](https://docs.unity3d.com/Packages/com.unity.visualeffectgraph@17.2/manual/six-way-lighting.html)): `Lightmap A` (`R = Right, G = Top, B = Back, A = Alpha`) and `Lightmap B` (`R = Left, G = Bottom, B = Front, A = Emissive temperature`). Blend the 6 channels at runtime against sun direction, sky ambient, and the explosion's own flash light so smoke plumes gain coherent 3D self-shadowing day and night.
2. **Motion-Vector Flipbook Blending**: Pair compact **4x4 (16-frame)** flipbooks with a 0.5-centered RG optical-flow motion-vector sheet ([TFlow - Real Time VFX](https://realtimevfx.com/t/tflow-motion-vector-generator/18214); [EmberGen Motion-Vector Flipbook Guide, Dec 2026](https://docs.mint.gg/guides/embergen-realtime-volumetric-fire-smoke-vdb-export-and-flipbook-sheets-guide)) so slow-motion and close-up explosions interpolate smoothly without frame stepping or large VRAM atlases.
3. **Blackbody Fire Core and Flash Light**: Map `Lightmap B.a` through a 1D blackbody temperature ramp (white-hot -> yellow -> orange -> dark soot) as particle age progresses, coupled with a 0.25-0.4 s decaying point light illuminating nearby terrain and debris.
4. **Soft Particles (Depth Fade)**: Fade particle alpha smoothly as `scene_depth - particle_depth -> 0` ([Unity Standard Particle Shaders](https://docs.unity3d.com/2021.1/Documentation/Manual/shader-StandardParticleShaders.html); [Gareth Thomas GDC 2014 PDF](https://media.gdcvault.com/GDC2014/Presentations/Gareth_Thomas_Compute-based_GPU_Particle.pdf)) to eliminate hard flat intersection seams against terrain, buildings, and water.
5. **Sparks and Shockwave**: Pair with additive velocity-stretched sparks (gravity + ground bounce) and a brief expanding dust/refraction ring.

### Validation
- **Visual tour**: Create `sandbox/vfx_explosions_tour.txt` `[unverified/proposal]` capturing day, dusk, and night explosions at both RTS and FPS distances, verifying 3D directional lighting on smoke, smooth slow-motion frame blending, and soft terrain intersections.
- **Benchmark**: 5 simultaneous explosions on screen <= 1.2 ms total particle shading on Intel UHD 620; flipbook VRAM budget <= 8 MB compressed (BC7/BC3).

### Rollback
- On Toaster/WebGL2, disable motion-vector warp (standard linear flipbook blend) and fall back from 6-way lightmap to 1-texture alpha+emissive flipbook with depth-fade disabled; zero gameplay or save-file impact.

---

## (e) Flying Rocks, Dirt Clods and Debris (Replacing Generic Untextured Models)

### Ownership Split
- **Engine (`wiel-engine` request)**: GPU-instanced ballistic debris update (gravity, angular spin, heightmap bounce/rest/sink) and instanced draw path reusing the standard 20-byte `Vertex` + `MAT_*` material pipeline.
- **Game (`wiel-rts`)**: Author 3-5 low-poly chipped debris mesh variants (12-28 tris each), wire impact `Ground::tones()` (`src/game/models/custom.rs`) to `instance_tint`, and configure secondary soft-particle dust puffs.

### Design Specification
1. **Chipped low-poly meshes reusing existing `MAT_*` arrays**: Replace untextured spheres/cubes with 3-5 angular faceted mesh variants (12-28 tris each: rock shard, dirt clod, concrete chunk, wood splinter) packed in the engine's existing **20-byte `Vertex`** format carrying `MAT_ROCK`, `MAT_TERRAIN`, `MAT_CONCRETE`, or `MAT_WOOD` in `color.a`.
2. **Automatic biome color matching (zero new textures)**: Pass the impact cell's `Ground::tones()` palette into `instance_tint`. Combined with the neutral 0.5 `mat_albedo_rough` modulation rule (Section 1.3 of `docs/TEXTURE_DESIGN.md`), flying debris automatically matches grass dirt, red sand, basalt, concrete, or alien crust without allocating any new texture layers.
3. **GPU-instanced ballistics and ground bounce**: Simulate ballistic trajectory, random tumble spin, heightmap bounce with damped restitution, and 2-4 s settle/sink in `gpu_particles.wgsl` `[unverified/proposal]` (1 instanced draw call per mesh variant).
4. **Secondary dust trails and bounce puffs**: Spawn soft-particle dust puffs tinted by local `Ground::tones()` at crater launch and first high-speed ground bounce so airborne clods visually tie back to the terrain.

### Validation
- **Visual tour**: Extend `sandbox/vfx_explosions_tour.txt` `[unverified/proposal]` with impacts across GRASS, RED SAND, CONCRETE, and BIOLUM BASALT grounds, verifying silhouette variety, biome tint parity, heightmap bounce, and dust puffs.
- **Benchmark**: 512 active debris instances + dust puffs <= 0.35 ms on Intel UHD 620 in <= 5 instanced draw calls.

### Rollback
- Cap maximum active debris instances per quality tier (e.g., 64 on Toaster) or swap back to legacy debris emitter behind a config flag; zero changes to `Vertex` or `mat_*` texture arrays.
