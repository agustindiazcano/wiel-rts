# LASTCONTEXT.md — Latest Context (Wiel RTS, the game)

> **Last updated**: 2027-01-02
> **Archived history**: Full log through 2026-12-31 (1,223 lines) archived in [docs/LASTCONTEXT_2026-12-31.md](docs/LASTCONTEXT_2026-12-31.md).

## Classic Post-Processing & Lens Effects (`wiel-engine v0.1.35`, 2027-01-02)

Implemented all three phases of [docs/CLASSIC_POSTFX_PLAN.md](docs/CLASSIC_POSTFX_PLAN.md) across `wiel-engine` (`v0.1.35`) and `wiel-rts`:
- **Phase A (zero-pass composite in `post.wgsl`)**: Anti-Banding triangular-PDF Dithering (`dither`), radial Chromatic Aberration (`chroma` + blast/damage impulse), Optical Lens Distortion (`lens_warp` for bodycam, tactical visors, and exosuit), and Radial/Shockwave Blur (`shockwave` wired from `ordnance.rs`).
- **Phase B (environmental & lens optics)**: Sparse refractive Lens Water/Rain/Blood Droplets (`lens_drops`, triggered on surfacing/breaching in `DEVONIAN REEF`, `AMOEBA`, and universal swim, rain, and combat hits), upgraded 8-emitter Heat Haze & Underwater Caustic Refraction (`heat_haze`), and Lens Flare / Anamorphic Streaks + Lens Dirt (`lens_flare`, reusing the bloom pyramid).
- **Phase C (high-end optics)**: Half-resolution 16-tap Vogel-disk Bokeh Depth of Field (`dof` = `OFF/ADS/CINEMATIC/FULL` + `dof_strength`, auto-focusing on ADS raycast, cinematics, and *Dunkleosteus* in `DEVONIAN REEF`) and `OVERDRIVE` TDR-safe 256×256 radix-2 compute FFT Convolution Bloom (`bloom -> CONVOLUTION` in `fft_bloom.rs`/`fft_bloom.wgsl`, 64-invocation downlevel-safe workgroups).
- **UI & Verification**: Wired all settings into `Tab::PostFx` in `src/game/graphics.rs` with GPU cost ratings, preset defaults (`LOW`..`OVERDRIVE`, keeping `TOASTER` and `PHOTOREAL (CLASSIC)` pixel-identical with zero extra passes/VRAM), and `graphics.txt` round-trip tests (9/9 passing). Verified via `sandbox/postfx_tour.txt` on Intel UHD Graphics 620 (Vulkan) across `NEON SQUARE`, `DEVONIAN REEF`, `EFFECTS LAB`, and `TOWN`.

## Editor Water Optics Default (`v0.1.34`) & Editor Camera WASD Fix (2027-01-02)

Tagged and pushed `wiel-engine` `v0.1.34` (`31603de`), pinned `tag = "v0.1.34"` in `Cargo.toml`, and enabled `local-water-optics` in default features so all live editor water controls (palette, RGB channels, clarity, reflection, refraction, and per-lake waves) work in standard builds without a local engine patch. Fixed the frozen editor camera on entry from gameplay by calling `self.camera.update(dt)` in `Game::update_editor` (`src/game/mod.rs`) so `TacticalCamera`'s mode-switch transition (`blend_from`/`blend_t`) completes instead of freezing `eye_position()`, verified with regression test `editor_camera_moves_with_wasd_after_gameplay`. Built both `target/iter/wiel_rts.exe` and `target/iter/wiel_studio.exe`.

## Devonian Reef Overhaul & Classic Post-FX Plan (2027-01-02)

Remodeled and retextured `DEVONIAN REEF` (`feat/devonian-overhaul`) with custom 512×512 procedural PBR maps (`src/game/models/devonian_pbr.rs`) for the articulated *Dunkleosteus terrelli* (replacing `MAT_CHITIN` noise with osteoderm armor plates, fine sutures, wet countershaded marine skin, ivory shearing fang-blades, recessed amber eyes, pelvic fins, and heterocercal tail), grounded all reef rocks on slopes, enriched coral/sponge/wildlife palettes, sculpted above-water Devonian coastal islets, and enabled above-water camera visibility, dual water surfaces (`DevonianSurface` + `WaterLabSea`), smooth underwater/air lighting transitions, and `Shift + Space` breaching. Also added [docs/CLASSIC_POSTFX_PLAN.md](docs/CLASSIC_POSTFX_PLAN.md) specifying the phased rollout and `Esc -> SETTINGS -> GRAPHICS -> POST-FX` configuration for DOF/Bokeh, Lens Flare & Dirt, Chromatic Aberration, Lens Droplets, Heat/Underwater Haze, Radial/Shockwave Blur, Visor Distortion, Anti-Banding Dithering, and FFT Convolution Bloom.

## Unified Vehicle Entity, Crew, Seats, Interiors & Aviation Plan (2027-01-02)

Created and expanded [docs/VEHICLE_ARCHITECTURE_PLAN.md](docs/VEHICLE_ARCHITECTURE_PLAN.md) and implemented all 15 modular foundations across 7 supervised `Gemini Helium (Medium)` subagent waves (`src/game/vehicles/{seats,weapons,cargo,interiors,ropes,flight,uav}.rs`, `src/game/airstrike.rs`, `src/game/models/{crew,chinook,tractor,planes,spacecraft,warships}.rs`, `src/game/world/airfield.rs`), wired `MapId::AirfieldRange` (`airfield`, 2.6 × 2.6 km combined-arms airfield) into the game, and updated `Goggles::Thermal` (`N`) in `src/game/targeting.rs` to highlight all living hostiles (enemy soldiers, zombies, aliens, and beasts) with thermal brackets, distance, health bar, edge arrows, and `THERMAL CONTACTS` HUD counter. Verified with `cargo check --all-targets`, 53/53 focused unit tests passing, and `--profile iter` build (`target/iter/wiel_rts.exe`).

## Editor Blueprint, Universal World Rules & Combat AI Plans (2027-01-02)

Added three planning documents and updated [docs/MAP_AGENT.md](docs/MAP_AGENT.md), [docs/GAMEPLAY_SYSTEMS_PLAN.md](docs/GAMEPLAY_SYSTEMS_PLAN.md), and [PENDING.md](PENDING.md):
- [docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md](docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md): Lush-inspired heightmap stamps, auto-texture, spline roads/bridges/creeks (with auto traffic/AI splines), AI-first `blueprint.json` sketch-to-real-map two-tier compiler (`Tier A` deterministic Rust + `Tier B` MCP director + `map_audit`), and open multi-backend authoring (Blueprint IR, scripts, Blender `.glb`, native Rust maps).
- [docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md](docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md): Universal destructible buildings with structural collapse and tank/heavy-vehicle kinetic wall breaching, playable interiors, indoor/outdoor portal culling (windows, doors, broken wall panels), progressive LOD/octahedral impostors & draw distance, sequential chunk streaming for large maps, universal explosion craters, and global `PHYSICS LAB` physics (`physics: off | light | full` with proximity wake bubbles).
- [docs/DIFFICULTY_AND_COMBAT_AI_PLAN.md](docs/DIFFICULTY_AND_COMBAT_AI_PLAN.md): Five global difficulty levels (`Easy`, `Medium` default, `Hard`, `Very Hard`, `Brutal`), movie-style zombie horde AI (roaming, gunshot/motion senses, chain-alert, straight-line dense pursuit, pile-up climbing, selective Runner pounce, melee shove & sprint-ramming trip/stumble), human CQB (enemy human-vs-human melee, human-AI shove-back + immediate resume-fire loop vs creatures), 3rd-person soldier ADS firing/recoil animations with contextual AI ADS vs. hip-fire choice, and 360° flank/rear security sectors for following marines. Documentation-only update; no runtime code changed.

## Revision 5 — creature dynamics (2027-01-02)

Rex, Raptor, upright alien and Runner use a critically damped response to speed changes, yaw rate and idle gaze targets. Dinosaurs add bounded planar support anchors and toe hinges. The lab and gameplay share the same controller. Local all-targets check, 19 creature tests, rig validation and native command-camera capture passed. Remaining work includes uneven ground, alien horizontal locking, visibility in combat and physical GPU timing.

## Revision 4 — stance compression and recoil
The grounded Rex and Raptor lower the pelvis twice per stride with 0.105 and 0.135 m full-strength local travel, respectively. The chest follows with a short pitch delay around the hip. The upright hive alien absorbs the vertical delta above the ankle while preserving its previous foot path. The Runner adds up to 0.042 m of compression near the two landing phases before its existing paw correction. These are authored phase curves informed by the spring-mass model (https://pmc.ncbi.nlm.nih.gov/articles/PMC5046951/). Amplitudes are visual tuning parameters. Real forces, terrain reactions, collision bounds and AI are unchanged. Review turns, variant meshes and real-GPU frame times separately.

## Revision 3 — 2027-01-02
Rex tail rendering restored by replacing undefined negative-base WGSL pow with a square. Rex and Raptor use an earlier lift peak and smooth toe pitch during recovery. Upright aliens return to original hip and knee motion with the articulated arms, a distance-driven 2.05 rad/m cycle and blended stops. The Runner remains on revision 2. The dinosaur reference checks 44,044 poses including a conservative toe clearance bound. Horizontal sliding and clipping are possible with the restored alien gait. Earlier sections below describe previous revisions.

## Creature contact locomotion (2027-01-02)

The grounded Rex, Raptor and hive alien rendering path samples resolved movement distance, uses a stride envelope, and solves biped stance/swing targets with planar two-bone IK. After user feedback, phase 2 restored the original Runner gallop: original asymmetric phase offsets, spine flexion, yaw, bob, forelimb swing and hind tuck, with smooth distal landing-only correction instead of a diagonal trot. At full stride above the contact band the original limb pose is retained exactly. The near/far GLB CPU reference evaluates 21,208 mesh poses; original forelimb penetration up to 0.3295 model-local m was reduced to a minimum corrected clearance of +0.0078 m, keeping the posed sagittal lengths. Upright aliens now counter-swing flexed arms; Rex and Raptor use separate, conservative anatomical shoulder/elbow motion. Animation Lab can isolate matched takes, and the Runner route reaches 8 m/s. All-targets check, 18 focused creature tests, rig validation, native iter build and llvmpipe Vulkan smoke passed. The biped CPU reference passed 66,066 chain poses. Full CI and real GPU timings are pending. Remaining gates and scope are detailed in [CREATURE_CONTACT_LOCOMOTION.md](docs/CREATURE_CONTACT_LOCOMOTION.md): no full skeleton, terrain-adaptive locks or horizontal locking of Runner paws yet.

## Water editor and aquatic environments (2027-01-02)

Document the reported shoreline and live editor issues. Define acceptance checks for independent optics and wave controls, Atlantic and Arctic seas, frozen lakes, and procedural aquatic life with habitat defaults.

## Wave 1 & Wave 2 Roadmap Execution (2027-01-02)

Completed Wave 1 (4 fronts) and Wave 2 (glossy interior floors + `<35 m` normal-mapped footprints) across `../engine-test` and `wiel-rts`, verified with `cargo check --all-targets` on both the local `../engine-test` patch (`--features local-water-optics`) and the published `v0.1.33` pin, plus **19/19** focused unit tests in `wiel-rts` and engine shader/occlusion/decal tests:

- **Atmosphere, 1 m Fog, Volumetric Clouds & Indoor Portal Culling (`ATMOSPHERE_AND_CULLING_PLAN.md` Phases A–C)**:
  - Engine (`../engine-test`, commit `b7613db`): added `AtmosphereFx` + `Renderer::set_atmosphere_fx`, 1 m HL2-style dual-zone fog + animated 3D fBm mist in `froxel.wgsl`/`common.wgsl`, temporal volumetric cloud amortization/reprojection with 5 cloud profiles (`Cumulus`, `Stratus`, `Anvil`, `Cirrus`, `ValleyMist`), internal `cloud_flash` scattering glow, `Sky::Space` nebula/ion-storm ribbons, `MAX_IMPOSTOR_MESHES = 64` / `16384` instances, and `RoomPortal` / `PortalCuller` wired into `Renderer::set_indoor_portals`.
  - Game (`wiel-rts`): added `FogRange` (down to 1 m), `MistSpeed`, `MistHeight`, `StormSize`, `CloudLightning` dials and `Set::CloudType`/`Set::SpaceStorm`; blowing snow-drift whiteout sheet, intra-cloud lightning + `cloud_flash`, distance-delayed thunder (`dist / 343.0`), space ion arcs; zero-alloc `Town::indoor_portals` (bypassing automatically whenever `b.wreck.is_some()` from `ruins.rs` so broken walls never hide exteriors) and `City::indoor_portals`.
- **Vehicle 2D Physics, Motocross, Tank Neutral Steering & Jet Ski (`VEHICLE_PHYSICS_PLAN.md` Phases 1–3)**:
  - Upgraded `vehicles/wheels.rs` to 2D XZ velocity (`v_fwd`/`v_lat`), `GroundSurface::traction` + AWD/tracked bonuses, handbrake drifting, mass-weighted slope gravity, 4-point suspension/jumps/airtime, motocross wheelie + mid-air pitch/lean, and tracked neutral/pivot steering.
  - Coupled `vehicles/rollover.rs` lateral G-load to traction-scaled cornering acceleration (`ice_slides_instead_of_rolling_while_asphalt_rolls`).
  - Added `MeshId::JetSki` / `VehicleKind::JetSki` (`models/vehicles.rs`, `vehicles.rs`, `custom.rs`, `catalog_search.rs`) and enabled 5-point wave riding (`ride_waves_5pt`) + wave-crest hopping on custom maps as well as sea maps (5/5 focused vehicle/rollover/JetSki tests passed).
- **Universal Swimming & Diving Phases 2–3 (`SWIMMING_AND_DIVING_PLAN.md`, commit `44428d8`)**:
  - Added `Stance::SwimSurface` / `Stance::SwimDive` procedural poses (`player.rs`, `soldier.rs`, `placing.rs`), coastal water-aware `Nav` (`3.5×` land cost, restricted to `depth < 12 m` or `< 40 m` from shore), 3D open-ocean squad steering (`allies.rs`, `squad.rs`), humanoid enemy soldier shallow-water swim (`zombie.rs`), and `<30%` oxygen `UrgentSurface` override holding until `>= 85%` at the surface (4/4 focused nav/ally tests passed).
- **6-Tab Graphics UI & 10 s Display Revert (`ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md` Phase 2, commit `5b3ba45`)**:
  - Reorganized `src/game/graphics.rs` into 6 tabs (`DISPLAY`, `QUALITY`, `LIGHTING`, `WATER`, `POST-FX`, `PERF`) with `Q`/`E`/`Tab`/mouse navigation, persistent preset header, and 10-second auto-revert confirmation for display mode/resolution and extreme GPU changes (8/8 focused graphics tests passed).
- **Glossy Interior Floors & `<35 m` Normal-Mapped Footprints (`TEXTURES_FOOTPRINTS_AND_VFX_PLAN.md` Phases 2–3)**:
  - Engine (`../engine-test`, commit `0ead1f9`): added `MAT_POLISHED_FLOOR` (`29`) and `MAT_WOOD_FINE` (`30`) procedural layers preserving `MAT_COUNT = 19`, raised `MAX_DECALS` to `1024` ring buffer, and added `DecalKind::FootprintLeft` / `FootprintRight` (`< 35 m` distance-culled normal-mapped recessed tread) + `TireTrack`.
  - Game (`wiel-rts`): wired `FLOOR_POLISHED` / `FLOOR_WOOD_FINE` (gated behind `local-water-optics`) to `BIG CITY` mall/hospital/police and `TOWN` houses (`models/rooms.rs`, `models/rooms/civic.rs`, `models/town.rs`), added interior `EnvProbe`s in `world/bigcity/inside.rs`, and upgraded `effects.rs` footprints to `FootprintLeft`/`FootprintRight` with `±0.14 m` offset and snow/sand/mud tinting (2/2 focused footprint tests passed).
- **Status**: All commits remain local (no push, tag, or merge; `Cargo.lock` not committed with local patch). Shared files (`ids.rs`, `models.rs`, `vehicles.rs`, `custom.rs`, `mod.rs`) also contain concurrent `AirfieldRange` work in the working tree and were left unstaged to avoid mixing commits.

## Difficulty Levels, Movie-Style Zombie AI, Human CQB & Squad Flank Plan (2027-01-02)

Created [docs/DIFFICULTY_AND_COMBAT_AI_PLAN.md](docs/DIFFICULTY_AND_COMBAT_AI_PLAN.md) and added it to [PENDING.md](PENDING.md): five global difficulty levels (`Easy`, `Medium` default, `Hard`, `Very Hard`, `Brutal`), movie-style zombie horde AI (ambient roaming, gunshot/motion perception, horde chain-alert, straight-line dense pursuit, multi-zombie pile-up climbing, selective Runner-only pounce, melee shove knockback, and sprint-ramming trip/stumble), human CQB (enemy human-vs-human melee, human-AI melee shove-back against creatures followed immediately by firing while backpedaling/holding/repositioning), soldier 3rd-person ADS firing/recoil animations with contextual AI ADS vs. hip-fire choice, and automatic 360° flank/rear security sectors for following marines. Documentation-only update; no runtime code changed.

## Universal World Rules: Destructible Buildings, Interiors, Craters, Physics & Streaming (2027-01-02)

Formalized the universal world & performance contract in [docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md](docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md) and linked it across [docs/GAMEPLAY_SYSTEMS_PLAN.md](docs/GAMEPLAY_SYSTEMS_PLAN.md), [docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md](docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md), and [PENDING.md](PENDING.md): all buildings destructible with structural collapse and tank/heavy-vehicle kinetic breaching, universal enterable interiors, indoor/outdoor portal culling (windows, doors, and breached wall holes), distance-based LOD/octahedral impostors and draw distance, sequential chunk streaming for large maps, universal explosion craters on every map, and global `PHYSICS LAB` physics (`physics: off | light | full` with proximity wake bubbles). Documentation-only update; no runtime code changed.

## AI-First Map Editor & Blueprint-to-Map Generator Plan (2027-01-02)

Researched Lush Map Editor (heightmap stamps, auto-texture, spline roads/junctions/bridges with automatic traffic/AI splines, creek carving, and first-person preview) alongside modern procedural world-building workflows (MicroVerse stamp stacks, Unreal PCG rules, Canvas of Kings path/plot generation, and semantic sketch-to-3D painting). Documented the AI-first architecture and phased roadmap in [docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md](docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md), linked it from [docs/MAP_AGENT.md](docs/MAP_AGENT.md), and updated `Live map editor` Phase 3 in [PENDING.md](PENDING.md). Documentation-only update; no runtime code changed.

## Unified Vehicle Entity, Crew, Seats, Interiors & Aviation Plan (2027-01-02)

Created and expanded [docs/VEHICLE_ARCHITECTURE_PLAN.md](docs/VEHICLE_ARCHITECTURE_PLAN.md) and implemented all 15 modular foundations across 7 supervised `Gemini Helium (Medium)` subagent waves (`src/game/vehicles/{seats,weapons,cargo,interiors,ropes,flight,uav}.rs`, `src/game/airstrike.rs`, `src/game/models/{crew,chinook,tractor,planes,spacecraft,warships}.rs`, `src/game/world/airfield.rs`), wired into `vehicles.rs`, `models.rs`, `world.rs`, and `mod.rs`, plus updated `Goggles::Thermal` (`N`) in `src/game/targeting.rs` to highlight all living hostiles (enemy soldiers, zombies, aliens, and beasts) with thermal brackets, distance, health bar, edge arrows, and `THERMAL CONTACTS` HUD counter. Verified with `cargo check --all-targets` and 51/51 focused unit tests passing. Next step: full interactive runtime/HUD/input wiring (keybinds, `bag.rs` vehicle cargo panel, `MapId::AirfieldRange` map entry, and `--profile iter` headless tours).

## Display/resolution options, JSON catalog search & universal swimming Phase 1 (2027-01-02)

Completed three parallel roadmap milestones (coordinating two subagents on disjoint files) and verified with `cargo check --all-targets` (both local patch with `local-water-optics` and published `v0.1.33` pin), 18/18 focused unit tests, and `--profile iter` build (`target/iter/wiel_rts.exe`):

- **Display, Resolution & Advanced Graphics (`ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md` Phase 1 + audit POM steps/gamma)**:
  - Engine (`../engine-test`): added `Quality::pom_steps` (`0/8/12/16/24` in `fs_photoreal.wgsl`), `Quality::gamma` (`post.rs`/`post.wgsl`), and `Renderer::set_present_mode` / `set_vsync_mode` (`renderer.rs`).
  - Game (`src/game/graphics.rs`, `src/main.rs`): added `DISPLAY MODE` (`Windowed`/`Borderless`/`Fullscreen`), `RESOLUTION` (`Native` through `3840x2160`), `VSYNC`, `FPS LIMIT`, `POM RAY STEPS`, and `DISPLAY GAMMA` persisted in `graphics.txt` as machine/display settings (keeping `TOASTER` untouched).
- **Semantic JSON Catalog Search (`WILDLIFE_AND_SEARCH_PLAN.md` Phase 1)**:
  - Added `src/game/catalog_search.rs` indexing all `KINDS`, `palette`, and `crafted` models with English/Spanish keywords and tags; upgraded `editor/panel.rs::lay_found` to cross-tab semantic search; added `GET /search` and `GET /catalog` to `agent_link.rs`; added `agent search <query>` and `agent catalog` to `console.rs`.
- **Universal Swimming & Diving (`SWIMMING_AND_DIVING_PLAN.md` Phase 1)**:
  - Added `World::water_sample`, `World::submersion`, and `World::resolve_circle_swimmable` in `world.rs`; generalized `Player::swim` in `player.rs` across `Carrier` (including jumping/stepping off the flight deck into the sea), `BigCity`, `EmptyCity`, `Normandy`, `Fortress`, `WaterLab`, `Chimera`, `Amoeba`, and `Custom`; unified underwater `lighting::water_fog` in `mod.rs`.

## Low-cost visual wins, full-spectrum water colors & POM terrains (2027-01-02)

Completed the ~0–0.2 ms visual audit wins, Phase 1 full-spectrum water colors, and Phase 1 POM terrain + native BC5 upload across `../engine-test` and `wiel-rts` while preserving all local water changes (live clarity/reflection/refraction/wave controls, neon orbs, soft shores, impacts, wet shore, and wakes):

- **Engine (`../engine-test`)**:
  - `src/shaders/post.wgsl` + `src/post.rs` + `src/renderer.rs`: moved AMD CAS sharpen after tonemapping in perceptual space (eliminating HDR highlight ringing), replaced single-texel auto-exposure with a 4-quadrant average, added 3-way lift/gamma/gain to `apply_grade`, and bound `far_shadow_map` (`@binding(9)`) + `far_light_view_proj` in `fs_shafts` up to `130 m`.
  - `src/quality.rs`: switched `Quality::low()` (inherited by `LOW+`) default tonemap to `Tonemap::Agx` (matching `graphics.rs` UI; classic modes stay `Aces`).
  - `src/shaders/fs_photoreal.wgsl` + `src/shaders/common.wgsl` + `src/shaders/sky.wgsl`: added 2×2 PCF to `far_shadow_map` in `sunlight()`, moved `cloud_vol_density()` into `common.wgsl` so `cloud_shade()` matches visible 3D Nubis3 clouds.
  - `src/ocean.rs`: added `WaterPalette::AMAZON`, `DARK_RIVER`, `LIGHT_CLAY`, `ABYSSAL`, and `WaterPalette::with_rgb_tint([f32; 3])`.
  - `src/types.rs` + `src/textures.rs`: added `MAT_SAND` (`27`, `SAND_LAYER`) and `MAT_ASPHALT` (`28`, `ASPHALT_LAYER`) procedural POM layers with self-shadowing (preserving `MAT_COUNT = 19` and partial `hd_pack.wtx` overrides), plus native `Bc5RgUnorm` upload for `WTX_FLAG_BC7_BC5` packs without CPU decode/BC7 re-encode (with `nh.b` guard in `fs_photoreal.wgsl`).
- **Game (`wiel-rts`)**:
  - `src/game/lighting.rs` + `src/game/graphics.rs` + `src/game/mod.rs`: added `lighting::rebalance_advanced_day()` (lowering flat daytime ambient on `BigCity`/`EmptyCity`/`Town`, `Normandy`, and `EarthOutpost` only when `Graphics::is_advanced()`).
  - `src/game/custom/water.rs`, `dials.rs`, `custom.rs`, `world/made.rs`, `editor/panel.rs`, `editor/pointer.rs`, `console.rs`: added `Amazon`, `DarkRiver`, `LightClay`, `Abyssal` presets and free `WaterRed`/`WaterGreen`/`WaterBlue` sliders for global sea and selected local lakes (full undo/redo, JSON/text save/reload, legacy compatibility).
  - `src/game/models/custom.rs`: wired `Ground::Snow` -> `MAT_SNOW`, `Ground::Ice` -> `MAT_ICE`, and (under `local-water-optics`) `Ground::Sand`/`RedSand` -> `MAT_SAND` and `Ground::Asphalt` -> `MAT_ASPHALT`.
- **Verification**: Engine `cargo check --all-targets` and 7/7 focused tests (`scene_shaders_validate`, `quality::tests`, `textures::tests` including native BC5 roundtrip) passed. Game `cargo check --all-targets` passed with both local patch (`--features local-water-optics`) and published `v0.1.33` pin, 26/26 focused tests passed, `target/iter/wiel_rts.exe` built, and both `sandbox/water_editor_live_tour.txt` and `sandbox/visual_water_pom_tour.txt` passed in isolated `--maps` directories on Intel UHD Graphics 620 (Vulkan, High + Toaster). Comparison sheet saved to `sandbox/out/visual_water_pom_comparison.png`.
- **Roadmap docs**: Updated the six plans with audit fixes (temporal cloud reprojection, broken-panel indoor portal culling, tire-grip coupled rollover, coastal swim nav, GPU marine snow) and added [docs/ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md](docs/ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md). All changes remain local pending author approval before publishing or merging.

## Live water editor, shoreline refinement, neon preview orbs & roadmap plans (2027-01-02)

Reproduced and fixed why editor sea style and transparency edits had no live effect: `MapId::Custom` never submitted a live `OceanConfig` to the renderer, `Set::WaterColor` only affected newly placed or recolored lakes (never the global sea), and there was no selected-lake editing scope or independent clarity/reflection/refraction controls.

- **Game (`wiel-rts`)**: `MapId::Custom` now submits `Plan::ocean_config()` to `Renderer::set_ocean_config` every frame. Added `Dial::WaterClarity`, `Dial::WaterReflection`, `Dial::WaterRefraction`, per-body `clarity`/`reflection`/`refraction`/`waves` fields in `water::Body` (serde-defaulted for full backward compatibility; legacy `new_water_color` key preserved), `Editor::selected_water` + `Tool::SelectLocalWater` (`SELECT LAKE` / `GLOBAL SEA` scope), and `NEON WATER ORBS` (`Editor::water_neon` / `make water neon on|off`) flying glowing lights that dive in and out of the edited sea/lake with dynamic point lights and waterline impact rings.
- **Engine (`../engine-test`)**: Added `WaterPalette::reflection` + `WaterPalette::with_controls` (packed in `optics.foam.w`, preserving 96-byte uniform layout) and `Renderer::submit_water_body_styled` (per-body `wave_scale`). Improved shoreline transitions in `common.wgsl`, `water_refraction.wgsl`, and `water_fft.wgsl` by feathering the shallow contact edge, breaking foam into sparse organic patches, and adding noise-modulated wet-shore darkening to both local lakes and the global sea.
- **Verification**: Engine and game all-targets checks passed (both local patch with `local-water-optics` and published `v0.1.33` pin), 23/23 focused `custom::` and `editor::pointer::tests` passed, `target/iter/wiel_rts.exe` built, and both `sandbox/water_editor_live_tour.txt` and `sandbox/water_contacts_tour.txt` passed in isolated maps folders on Intel UHD 620 Vulkan (High + Toaster).
- **New roadmap plans**: Created [docs/ATMOSPHERE_AND_CULLING_PLAN.md](docs/ATMOSPHERE_AND_CULLING_PLAN.md), [docs/WILDLIFE_AND_SEARCH_PLAN.md](docs/WILDLIFE_AND_SEARCH_PLAN.md), [docs/VEHICLE_PHYSICS_PLAN.md](docs/VEHICLE_PHYSICS_PLAN.md), and [docs/SWIMMING_AND_DIVING_PLAN.md](docs/SWIMMING_AND_DIVING_PLAN.md). Changes remain local pending author review before publishing or merging.

## Water editor and aquatic environments (2027-01-02)

Recorded the author's report about hard shoreline rims and ineffective live water style and transparency changes. The local palette selector currently supplies the placement and recolor tools. The plan now calls for direct selected-body preview, separate optical and wave controls, and save/reload checks for both global and local water. Added targets for Atlantic-scale swell, Arctic sea with floes, frozen lakes, and procedural aquatic life with habitat defaults and per-body overrides. See [the water rendering plan](docs/WATER_RENDERING.md). This was a documentation update.

## Falling water contacts and drying shorelines (2027-01-01)

The gameplay ragdoll pool sweeps the collision spheres and emits at most one water impact per fall. Rotorcraft disabled in flight descend under gravity and emit on the crossed water surface. The same path retains hard-descent effects for piloted aircraft. The bounded lake bank retains a high-water mark and gradually dries. The sandbox now places falling actors, queries emitted rings, and captures the rising and retreating bank from the same camera. Open-sea impacts use the gameplay waterline at 0 m. The isolated tour recorded one ragdoll ring at 9 m, one ragdoll ring and one aircraft ring at 0 m, and zero rings in the dry depression. The same camera tracked the lake during its rise, retreat and drying. The OPEN SEA boat route emitted four stern wake stamps matching its measured course. The local-engine all-targets checks, engine shore test, iter build and full headless tour passed on Intel UHD 620 Vulkan at 960×540. The final tour used an isolated maps directory. The build is at target/iter/wiel_rts.exe. The published engine pin remains unchanged.

## Water contact preview (2027-01-01)

The game now submits surface contacts for soldiers, boat sterns and hard aircraft descents. The engine preview adds rain rings and expanding impact normals in the analytic and FFT paths, and shapes refracted foam by depth normal to the surface. The existing aircraft controller still owns flight and crashes. See [the design](docs/WATER_RENDERING.md) and [the isolated two-lake tour](sandbox/water_contacts_tour.txt). The local engine patch passed the all-targets check and iter build, and the focused falling-contact test passed. The final High and Toaster captures on Intel UHD 620 (Vulkan, 960×540) confirmed impacts at 9 m and 6.5 m and rejected the dry depression. The tour used scripted impacts. Open-sea gameplay, GPU cost and GitHub Actions remain unverified. Follow-ups cover falling ragdolls, scripted wrecks, directional wakes, wet shore and drying, lens droplets and underwater surface exit.

## Gameplay expansion idea backlog (2027-01-01)

Reviewed the game source at `fb1f08c` and recorded proposed vehicles, equipment, controls, functional structures, placeable buildings and environment loops in [GAMEPLAY_COMBAT_BACKLOG.md](docs/GAMEPLAY_COMBAT_BACKLOG.md) and [GAMEPLAY_STRUCTURES_BACKLOG.md](docs/GAMEPLAY_STRUCTURES_BACKLOG.md). The documents distinguish existing mounts, rocket batteries, construction roles and town building plans from new functionality. P1 candidates are recommendations; no runtime changes, builds or gameplay results are claimed by this documentation-only update. See PENDING.md for triage.

## Texture point of truth + local-water sync (2027-01-01)

Merged PR #186 (`docs/texture-design-point-of-truth`): [TEXTURE_DESIGN.md](docs/TEXTURE_DESIGN.md) as single point of truth (rendering facts, ground system, image pipeline, master index, water systems, plan P0–P12 with tiers) plus registered research inputs (visual-sota 00–05, Spanish vegetation drafts, 03/04 SOTA specs). Follow-up PR bundles the whole local tree: local water bodies in custom maps (editor tools, body file format, swimming/diving, boats, underwater fog and audio, refraction tours, `local-water-optics` feature) and civilian rig prototypes in `3d-models/civilian/rigged/`.

## Devonian Reef (2027-01-01)

Choose DEVONIAN REEF from PLAY or pass `devonian` at launch. The original Dunkleosteus model has an articulated tail, fins and jaw. The map is a free-swim survey of the Coral Shelf, Crinoid Garden and Ammonoid Channel. The game supplies the scene and animal animation. Wiel Engine supplies the water surface, absorption, caustics and fog.

The [sandbox tour](sandbox/devonian_tour.txt) exercises swimming, vertical limits, survey completion, both graphics modes and returning from EARTH OUTPOST. The focused controls and survey tests passed. GitHub Actions runs the game test shards on the pull request.

## Water optics and current-frame refraction

Wiel Engine PR #82 passed the workspace tests and both WebAssembly checks, then merged as `a626125`. Local engine `main` was fast-forwarded to that merge. Local game `main` was fast-forwarded to `131cece` and the working changes were reapplied. The engine tag and the game's published pin remain `v0.1.33`.

The local Wiel Engine checkout adds six optical palettes and per-body selection. High and Ultra resolve refraction against the current opaque HDR frame. Each color texel must pass the full-resolution opaque depth test against the surface tangent plane. The opaque pass attenuates illumination for the sun path and the water pass attenuates the camera path. Toaster and Photoreal Classic use the palette with the blend path. The first-person underwater view still uses the existing map fog.

The game integration is enabled with `--features local-water-optics` and the `../engine-test` Cargo patch. The published dependency stays on `v0.1.33`. The [refraction tour](sandbox/water_refraction_tour.txt) uses the saved lakes from [the local-water tour](sandbox/local_water_tour.txt) and captures the shoreline, hull and camera at three heights around the waterline.

On Intel UHD 620 (Vulkan, 960×540), both tours passed. The lakes reloaded at 9 m and 6.5 m, and the point at (0, −0.5, 22) stayed dry. The hull and shoreline were checked in High with refraction on and off, the shore in Ultra and with FFT disabled, and the hull and lakes in Toaster and Photoreal Classic. OPEN SEA matched the previous Photoreal Classic capture exactly. Toaster differed by two pixels and High by seven, at most one 8-bit color step. The game all-targets check passed with the local patch and the published pin. The iter build and all four saved-map folder tests passed. Captures and logs are in `target/water-rendering/`. The GitHub workflow has no manual dispatch. No refraction timings were recorded.

## Local water in custom maps

The editor saves water bodies with a center, radius, world elevation and color. Each is editable and undoable. The global sea can be disabled independently, and underwater fog, audio, swimming and oxygen sample local water. The engine follow-up for current-frame refraction, per-body optical parameters and interactive wakes is described in [Water rendering and interaction](docs/WATER_RENDERING.md).

The local all-targets check and iter build passed. The [sandbox tour](sandbox/local_water_tour.txt) verified lakes at 9 m and 6.5 m, with undo and redo, save and reload, and a dry point below zero. The first-person captures show oxygen dropping under water and recovering at the surface. Both Toaster and Photoreal drew the lakes. The full GitHub Actions suite awaits a remote branch.

## Vegetation research

The four [vegetation planning documents](docs/vegetation/04_RESEARCH_PLAN_AND_TEST_MAPS.md) are available in English. Start with a native 720p TOASTER/LOW baseline on legacy integrated graphics and a separate HIGH/ULTRA visual reference. The review adds matched-coverage geometry trials, temporal LOD checks, shadow proxies, and memory/streaming measurements. Published frame and memory targets in the plan are hypotheses. Renderer and editor implementation remain pending.

The [production plan](docs/vegetation/05_VEGETATION_PRODUCTION_PLAN.md) now lists the eight initial assets, the follow-up families for every biome, and which shipped plants to adapt. Short grass and mature wheat are the first production pair. Asset generation and integration remain pending.

## Repository sync (2027-01-01)

Local `main` fast-forwarded 99 commits to `2361cdf`. Git reapplied its four modified source files without conflicts. `feat/redline` already contained the remote `main` tip. GitHub listed no open pull requests. The CI run for `2361cdf` passed all four game test shards, the model tests, and both kernel jobs.

Local `main` then fast-forwarded 12 commits to `85babdb`. GitHub Actions run `53096094693` passed all jobs. The local all-targets check and iter build passed with three dead-code warnings. The West Hall headless tour captured Dark, Powered, Open, and Escape, and exited successfully.

## Civilian rig prototypes

Both local source models have 15-joint GLB rigs with in-place Idle, Walk, and Run clips. The prototypes reuse the repository's Rocketbox motion, with separate joint landmarks and skin weights for each mesh. Blender imported both rigs and rendered all three clips. The editor uses PNG-textured builds in `assets/characters/` and offers all six previews under `UNITS → CIVILIANS`. The selection panel saves the `PLAYER` setting for placed human units. Assigned civilians use squad or enemy infantry behavior, and their locomotion follows their speed. The old `civilian` map key still loads as the neutral male Idle preset. See [the sandbox tour](sandbox/civilian_players_tour.txt).

The headless editor rendered both assets and saved a test map with one civilian on each side. Reopening the map restored both sides, and Enter transferred direct control to the friendly civilian. The player then moved her with the normal movement input. The local Wiel 3D Studio README documents GLB validation, asset editing, and motion export. Video capture remains pending in [the animation plan](docs/ANIMATION_AND_MODELS_PLAN.md).

## Runtime animation demos

[The sandbox generator](sandbox/animation_demos.py) captures two 720p clips at 24 fps with seed 0. The Rex walks while its jaw opens and closes in the creature shader. The marine keeps walking while the aim transitions and two firing bursts play through the player animation system. The reference clips are under `sandbox/out/animation_demos/`. Both demos use existing in-game rigs and animation systems.

The `stand-to-prone` scene adds a four-second marine clip based on the broad pose changes visible in the supplied Short's preview stills. It plays standing, crouched, and prone poses through the game and generates `soldier-stand-to-prone.mp4`. The clip uses the existing runtime transitions and does not extract joint motion from the reference.

## P5 crowd concurrency

No adaptive policy retained. The short fixed sweep favored one thread for total frame pacing. Four threads finished the range kernel faster. The sustained controller trial did not isolate a repeatable whole-frame gain. The shipped worker policy stays unchanged.

## P4 dynamic crowd batches

Keep static partitions for the tested crowd. The fastest dynamic batch still spent 399 µs in the range kernel against 375 µs for static dispatch. Dense heaps bypassed this kernel entirely.

## P3 creature uploads

Reject the creature buffer cache. It saved 32,000 B/frame when frozen, with matching captures. Moving crowds showed little saving and worse p95. Keep the optional engine counters.

## P2 fresh-view streaming

PR #173 uses a preallocated min-priority queue only for fresh views. All three initial views loaded 59 blocks and 2,479 pieces with one shadow redraw. Median streaming time fell from 5.623 to 2.830 ms. Ordinary updates retain the original selection and stage budget.

## P1 visibility trial

The TOWN doorway trial showed no repeatable CPU gain. No runtime change retained. Compare full snapshots before another combat trial. Navigation already shares fields by target cell. Movement constraints and obstacle revisions still need coverage before broader reuse.

## P0 baseline (2026-12-31)

Game PR #171 adds seeded fixed-frame measurements. Engine PR #81 meters logical writes and guards the shared physics job against concurrent dispatch after a zero-G parity failure. CI passed after the fix. The tag is unchanged. See [results and limitations](docs/PERFORMANCE_ARCHITECTURE.md) and [57 measurements](docs/PERFORMANCE_P0.csv).

The highest tested dispersed population was 2,000 active hostiles. All three short trials met 33.33 ms p95. No tested population consistently met 16.67 ms. TOWN market was dominated by its main GPU pass. The six allocation medians were zero, with a peak of 223. No merge or release.

## Current Baseline (`main` at `15ab186`)
- **Engine**: `wiel-engine` pinned to `v0.1.33` (includes `wiel_physics` C17 AVX2/SSE2/scalar workspace crate, multithreaded worker pool, `192×108` HiZ CPU occlusion, 4-wide static `Bvh4`, and PBR asset Steep POM + soft self-shadowing).
- **CI (`PR #167`, `ci/parallel-nextest`)**: Game tests run across 4 parallel `cargo-nextest` shards with path filters (`models` and `kernels` jobs are skipped when untouched). Full CI validated PR #168 in 4m 19s. Also fixed `Church` sloped roof/gable panels (`models/town/panels.rs`) and preserved enemy corner probe offsets (`cover.rs`).
- **Worktree hygiene**: Never build one worktree against another worktree's `target/` (stale C kernel ABI or cached objects can break startup).

## Latest Merged Milestones (2026-12-30 – 2026-12-31)
- **Animated Civilian Model (`PR #168`, `feat/civilian`)**: Added rigged animated civilian (`assets/characters/civilian.glb`, 8 s loop, 1024×1024 PNG PBR textures, 3.06 MB) in the map editor under `UNITS -> CIVILIANS -> CIVILIAN`, plus incoming-view city-block reservation (`6d1e71b`). Tour: `sandbox/civilian_tour.txt`.
- **Phase 2 Step 5 — More Cover (`PR #165`, `feat/more-cover` + fix in `PR #167`)**: Zero-alloc cover support for stationary vehicles (`Holder::Vehicle` with exact rotated OBBs, releasing cover immediately on movement), building/wall corners with oblique step-out probing (`0.36..1.25 m`), building windows (`Holder::Window`, `cover::find_window`, multi-floor sill `shelter`), collapsed rubble heaps (`low_walls >= 0.55 m`), and dug craters (`Holder::Crater`, rim `shelter`). Added parallel GitHub CI rule to `AGENTS.md`. Tour: `sandbox/more_cover_tour.txt`. **Next in Phase 2**: Step 6 (suppression and morale, behind a toggle until approved).
- **Editor Buildings (`PR #166`, `feat/editor-buildings`)**: Added Shed, Barn, Church, and Factory buildings with interiors, lit lantern props, and bridge grass/crossing fixes.
- **Stage 5 Profiling & Nav/Fire Perf (`PR #164`, `perf/c-kernels-500-2000`)**: Profiled 500/2,000 enemies (`ZombieManager::update` median `2.90 ms` / `11.16 ms`; C17 `crowd_sep` `0.54 ms` / `2.32–2.87 ms`), replaced `Nav::flood` `VecDeque` with flat packed `Vec<u32>`, and pre-filtered firebreak AABBs in `world/town/fire.rs`. Particles, vehicle rollover, and building fire stay in Rust (too small for C).
- **Squad Control & Infected Behavior (`PR #163`, `feat/squad-control`)**: Lifted editor unit caps, gave infected a dedicated pursuit policy (jumps restricted to Runners), and kept direct squad control after casualties + hero recovery + dropship fire. Tour: `sandbox/squad_control_tour.txt`.
- **Texture Lab & POM (`PR #162`, `feat/texture-lab-pom`)**: Added `MapId::TextureLab` (`texturelab`) showing 30 PBR library swatches (Banana Pro, spectral, organic, 512×512 height-in-normal-alpha), 26 editor grounds, and 18 engine materials, plus 10 procedural terrain brushes in the editor (`wiel-engine v0.1.33`). Tour: `sandbox/texture_lab_tour.txt`.
- **Live Physics & Engine Perf (`PR #161`, `PR #160`, `PR #158`, `PR #156`, `PR #153`)**: Ground traction/slope (`harm::footing`), water submersion + oxygen HUD, `ZERO-G ARENA` (`SpaceFleet`) in `PHYSICS LAB`, optional `voyage 6dof on` dropship flight in `HIVE WORLD`, `Bvh4` raycasts (`v0.1.32`), `192×108` HiZ CPU occlusion (`v0.1.31`), and multithreaded `wiel_physics` (`v0.1.30`). See [docs/PHYSICS.md](docs/PHYSICS.md).
- **Phase 2 Related Already Merged**:
  - **Step 10 (`PR #154`, `feat/falling-props`)**: Blasts and rolling vehicles topple lampposts, traffic lights, signs, and trees (`world/fall.rs`); fallen trunks settle as low cover.
  - **Step 11/12 partial (`PR #149` `feat/vehicle-fire`, `PR #150` `feat/vehicle-rollover`)**: Vehicle fires, fuel explosions, burnt wrecks, fire extinguisher, mass-based vehicle-vs-vehicle crashes (`Vehicle::collide_pair`), blast rollover, side/roof cover, and righting (`E` / `J`). Review remaining gaps before closing Steps 11–12.
  - **Step 13 partial (`PR #155`, `feat/burning-houses-and-floors`)**: Panel-level house fire (`world/town/fire.rs`, wood/furniture ignite, char, spread downwind, collapse in ~2–3 min), 1.55 m floor slabs, splintered edges, sagging/creaking wooden planks (`Sfx::HitWood`), and heavy-weight floor breakthrough (`Town::weigh_floor`).

## Key Reference Docs
- Roadmap & priorities: [PENDING.md](PENDING.md), [docs/EXECUTION_PLAN.md](docs/EXECUTION_PLAN.md)
- Combat & AI: [docs/TACTICS.md](docs/TACTICS.md), [docs/ENEMIES.md](docs/ENEMIES.md), [docs/AI_TRAINING_PLAN.md](docs/AI_TRAINING_PLAN.md)
- Physics, vehicles & graphics: [docs/PHYSICS.md](docs/PHYSICS.md), [docs/VEHICLE_DAMAGE.md](docs/VEHICLE_DAMAGE.md), [docs/GRAPHICS.md](docs/GRAPHICS.md), [docs/GRAPHICS_ROADMAP.md](docs/GRAPHICS_ROADMAP.md)
- Editor & studio: [docs/MAP_AGENT.md](docs/MAP_AGENT.md), [docs/AGENT_3D_STUDIO_PLAN.md](docs/AGENT_3D_STUDIO_PLAN.md)

## West Hall visual pilot (2027-01-01)

West Hall uses the original room plan with layered corridor meshes, stage-driven station lighting, and two service steam outlets. Use [the comparison script](sandbox/hollow_west_comparison.txt) for fixed views in Dark, Powered, Open and Escape.
