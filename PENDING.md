# PENDING.md — Pending Tasks (Wiel RTS)

> **Rule**: Read this file at the start of each session and update it when completing or adding tasks. Engine matters go in the `PENDING.md` of `wiel-engine`.
> **Master Execution Plan**: See [docs/EXECUTION_PLAN.md](docs/EXECUTION_PLAN.md) for the sequenced multi-sprint roadmap covering every priority below.

## Revision 5 — creature dynamics (2027-01-02)

Rex, Raptor, upright alien and Runner use a critically damped response to speed changes, yaw rate and idle gaze targets. Dinosaurs add bounded planar support anchors and toe hinges. The lab and gameplay share the same controller. Local all-targets check, 19 creature tests, rig validation and native command-camera capture passed. Remaining work includes uneven ground, alien horizontal locking, visibility in combat and physical GPU timing.

## Revision 4 — stance compression and recoil
The grounded Rex and Raptor lower the pelvis twice per stride with 0.105 and 0.135 m full-strength local travel, respectively. The chest follows with a short pitch delay around the hip. The upright hive alien absorbs the vertical delta above the ankle while preserving its previous foot path. The Runner adds up to 0.042 m of compression near the two landing phases before its existing paw correction. These are authored phase curves informed by the spring-mass model (https://pmc.ncbi.nlm.nih.gov/articles/PMC5046951/). Amplitudes are visual tuning parameters. Real forces, terrain reactions, collision bounds and AI are unchanged. Review turns, variant meshes and real-GPU frame times separately.

## Revision 3 — 2027-01-02
Rex tail rendering restored by replacing undefined negative-base WGSL pow with a square. Rex and Raptor use an earlier lift peak and smooth toe pitch during recovery. Upright aliens return to original hip and knee motion with the articulated arms, a distance-driven 2.05 rad/m cycle and blended stops. The Runner remains on revision 2. The dinosaur reference checks 44,044 poses including a conservative toe clearance bound. Horizontal sliding and clipping are possible with the restored alien gait. Earlier sections below describe previous revisions.

## Creature contact locomotion (2027-01-02)

- [x] Separate grounded visual gait from the legacy AI phase; advance by resolved distance, blend to rest, preserve packed instance ABI.
- [x] Add sagittal two-bone IK and stance/swing targets for Rex, Raptor and upright hive aliens; add numeric reference and A/B lab lanes.
- [x] Restore the original Runner gallop instead of diagonal support; retain original airborne FK and correct the distal floor contact only. Validate original near/far mesh vertices.
- [x] Add separate, conservative shoulder/elbow motion and matched isolated comparison takes.
- [x] All-targets check, focused tests, numerical reference and native software-Vulkan Animation Lab smoke run.
- [ ] Review/tune gameplay footage on integrated/dedicated GPUs; benchmark 10/100/500 creatures and run full CI.
- [ ] Add persistent 3D world-space foot anchors for turns/terrain, weighted skeletal assets, clips and smooth action transitions. See [CREATURE_CONTACT_LOCOMOTION.md](docs/CREATURE_CONTACT_LOCOMOTION.md).

## Gameplay expansion candidates (2027-01-01)

Proposed, not implemented. See [vehicles, equipment and controls](docs/GAMEPLAY_COMBAT_BACKLOG.md) and [functional buildings, locations and interactions](docs/GAMEPLAY_STRUCTURES_BACKLOG.md) for stable IDs, priorities, dependencies and acceptance criteria.

- [ ] Review P1 candidates and choose the next small playable slice: V01/G01 (armed utility vehicle and manual mount control), V02/W05 (remote scout/probe), V03 (mobile rocket-support truck).
- [ ] Review building slices B01/B02 (repair and supply), C01 (parking garage), C02 (logistics center), C07/E01/E02 (local power and doors), C14/B09 (containment wing and airlock), B11/E04 (extraction).
- [ ] Promote only chosen candidates into the sequenced execution plan, with measured baseline, scope and CI evidence. Other entries remain proposals.

## Devonian Reef & Classic Post-FX Plan (2027-01-02)

- [x] Remodel and retexture playable *Dunkleosteus terrelli* with custom 512×512 procedural PBR maps (osteoderm dermal armor with bone sutures, wet countershaded marine skin, ivory shearing fang-blades, recessed amber eyes, pelvic fins, and heterocercal tail) in `src/game/models/devonian_pbr.rs` and `src/game/models/devonian.rs`.
- [x] Fix floating reef rock slabs, brighten Devonian corals/sponges/wildlife, sculpt above-water coastal limestone islets with open horizon channels, and enable above-water camera, dual water surfaces, above-water lighting/fog, and `Shift + Space` breaching.
- [x] Document the phased implementation plan for missing classic post-processing effects (DOF/Bokeh, Lens Flare & Dirt, Chromatic Aberration, Lens Water/Rain/Blood Droplets, Heat & Underwater Haze, Radial/Shockwave Blur, Visor Lens Distortion, Anti-Banding Dithering, and FFT Convolution Bloom) configurable in `Esc -> SETTINGS -> GRAPHICS -> POST-FX`: [docs/CLASSIC_POSTFX_PLAN.md](docs/CLASSIC_POSTFX_PLAN.md).
- [x] Implement Phase A (zero-pass composite effects: Anti-Banding Dithering, Chromatic Aberration + blast impulse, Optical Lens Distortion for bodycam/visors, and Radial/Shockwave Blur), Phase B (Lens Water/Rain/Blood Droplets on surfacing/breaching/rain/combat, Heat Haze & Underwater Refraction, and Lens Flare / Anamorphic Streaks + Lens Dirt), and Phase C (half-res Bokeh DOF with ADS/cinematic/Devonian auto-focus + `OVERDRIVE` TDR-safe 256×256 radix-2 FFT Convolution Bloom) in `wiel-engine` (`v0.1.35`) and wire every effect into `Tab::PostFx` in `src/game/graphics.rs`, `graphics.txt`, and `gfx` console commands. Validated via `sandbox/postfx_tour.txt` across `NEON SQUARE`, `DEVONIAN REEF`, `EFFECTS LAB`, and `TOWN`.
- [ ] Hand-play a complete Devonian Reef survey including surfacing and breaching to tune swimming, visibility and the chase camera.

## Water rendering

- [x] Implement the six per-body optical palettes and keep the default legacy ocean appearance.
- [x] Add current-frame refraction with an opaque HDR snapshot, full-resolution depth guard and a single camera-path attenuation. High and Ultra enable it for opt-in palettes.
- [x] Merge the renderer in Wiel Engine PR #82 after CI passed. Both local main branches were updated.
- [x] Update the published engine pin after the renderer API is released: tagged `wiel-engine` `v0.1.34`, pinned `tag = "v0.1.34"` in `Cargo.toml`, and enabled `local-water-optics` in default features so editor water color/RGB/clarity/reflection/refraction/lake optics work out of the box.
- [x] Fix frozen editor camera (WASD/drag/orbit/zoom) on entry from gameplay by advancing `self.camera.update(dt)` inside `update_editor` (`src/game/mod.rs`), with regression test `editor_camera_moves_with_wasd_after_gameplay`.
- [ ] Measure the refraction cost on a fixed route and resolution. Extend underwater rendering with surface-exit integration and sky tint.
- [ ] Promote the local wakes, splashes and wetness preview after gameplay and GPU cost are measured. See [the water rendering plan](docs/WATER_RENDERING.md).
- [x] Water interaction first pass (P3/P5/P6, T1 shaders and T3 game integration) — add rain rings, waterline contacts for soldiers and boats, hard aircraft descent splashes, and depth-based refracted shoreline foam. The two-lake tour passed in High and Toaster and rejected a dry depression.
- [ ] Hand-play a route in OPEN SEA with a piloted hard descent and boat movement. Measure the dry and rainy paths on a fixed route and resolution.
- [x] Verify simulated falling bodies and disabled aircraft with isolated maps. The 9 m lake emitted one body impact. OPEN SEA emitted one body impact and one aircraft impact at 0 m. The dry depression emitted none. Capture the bounded lake bank during the rise, retreat and drying in High, with an additional retreat capture in Toaster.
- [x] Prototype directional boat wakes. The OPEN SEA autopilot route emitted four trailing contacts aligned with the measured course. Inspect the High capture before tuning the wake through turns and reverse.
- [x] Reproduce the editor report that sea style and transparency changes are ineffective. Verify immediate updates for the global sea and selected lakes, and preserve them through undo/redo and save/reopen. Expose separate clarity, reflection, refraction and wave controls. Also add `NEON WATER ORBS` preview lights diving in and out of the edited water (`sandbox/water_editor_live_tour.txt`).
- [x] Improve the visible shoreline and foam transition before adding more presets. Compare shallow, steep and elevated banks with fixed cameras in High and Toaster.
- [x] Low-cost visual wins (audit ~0–0.2 ms): post-tonemap CAS sharpen + 4-quadrant auto-exposure + 3-way lift/gamma/gain grading in `post.wgsl`, `AgX` default on `LOW+`, 2×2 PCF on `far_shadow_map` + `fs_shafts` sampling up to 130 m, synced `cloud_shade()` / `cloud_vol_density()`, and advanced daytime ambient rebalance on `BigCity`, `Town`, `Normandy`, and `EarthOutpost`.
- [x] Full-spectrum water colors (Phase 1 of `DEEP_SEA_AND_SUBMARINE_PLAN.md`): added `Amazon`, `DarkRiver`, `LightClay`, and `Abyssal` curated presets plus free `WaterRed`/`WaterGreen`/`WaterBlue` RGB sliders for global sea and selected local lakes with undo/redo, save/reload, and legacy compatibility.
- [x] POM terrains & native BC5 upload (Phase 1 of `TEXTURES_FOOTPRINTS_AND_VFX_PLAN.md`): wired custom-map `Ground::Snow` and `Ground::Ice` to `MAT_SNOW`/`MAT_ICE`, added `MAT_SAND` and `MAT_ASPHALT` procedural POM layers with self-shadowing (respecting partial `hd_pack.wtx` overrides), and enabled native `Bc5RgUnorm` upload without BC7 re-encode in `wiel-engine/src/textures.rs`.
- [x] Display/resolution & advanced graphics Phase 1 (`ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md`): added `DISPLAY MODE` (`Windowed`/`Borderless`/`Fullscreen`), `RESOLUTION` (`Native`..`3840x2160`), `VSYNC` (`Renderer::set_vsync_mode`/`set_present_mode`), `FPS LIMIT`, preset-scaled `POM RAY STEPS` (`8/12/16/24`), and `DISPLAY GAMMA` persisted in `graphics.txt` without breaking `TOASTER`.
- [x] Semantic JSON catalog search Phase 1 (`WILDLIFE_AND_SEARCH_PLAN.md`): added `src/game/catalog_search.rs` (English/Spanish keywords & tags over `KINDS` + `palette`), cross-tab editor search in `panel.rs`, `GET /search` + `GET /catalog` in `agent_link.rs`, and `agent search` / `agent catalog` in `console.rs`.
- [x] Universal swimming & diving Phase 1 (`SWIMMING_AND_DIVING_PLAN.md`): added `World::water_sample`, `World::submersion`, and `World::resolve_circle_swimmable`, generalized `Player::swim` across all water maps (including jumping off the aircraft carrier in `OPEN SEA`), and unified underwater `lighting::water_fog` in `mod.rs`.
- [x] Wave 1 & Wave 2 roadmap milestones (`ATMOSPHERE_AND_CULLING_PLAN.md` Phases A–C, `VEHICLE_PHYSICS_PLAN.md` Phases 1–3, `SWIMMING_AND_DIVING_PLAN.md` Phases 2–3, `ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md` Phase 2, `TEXTURES_FOOTPRINTS_AND_VFX_PLAN.md` Phases 2–3): added 1 m `FogRange`, moving 3D froxel mist, blowing snow drift, intra-cloud lightning + `StormSize`, temporal volumetric cloud reprojection (`Cumulus`/`Stratus`/`Anvil`/`Cirrus`/`ValleyMist`), `Sky::Space` ion/nebula storms, 64-mesh impostor bank, indoor portal culling with `ruins.rs` broken-panel bypass; 2D vehicle lateral grip/drifting, traction-coupled rollover, 4-point suspension/jumps, motocross mid-air control, tank neutral steering, custom-map boat wave riding & `VehicleKind::JetSki`; `Stance::SwimSurface`/`SwimDive` poses, coastal `<12 m`/`<40 m` water nav, 3D open-ocean squad steering & `<30%` oxygen auto-surface AI; 6-tab graphics UI + 10 s display revert dialog; glossy interior floors (`MAT_POLISHED_FLOOR`/`MAT_WOOD_FINE` + civic `EnvProbe`s) and `<35 m` normal-mapped `FootprintLeft`/`FootprintRight`/`TireTrack` decals.
- [ ] Review and prioritize the eight sequenced roadmap plans: [Unified Vehicle Entity, Crew, Seats, Interiors & Aviation](docs/VEHICLE_ARCHITECTURE_PLAN.md) (neutral operator-required vehicles, universal vehicle inventory, FPS-style vehicle weapon controls, unified seat switching, walkable V-22 Osprey/Black Hawk/Chinook with fast-rope & sling-load, Black Hawk lateral MGs, 4-crew tanks + hull riders, 2-seat shooting motorcycles, Tractor, 2/8-seat planes, Fighter Jets, AC-130, Military UAV with inventory controller box, parachutes, air strikes, takeoff/landing, armed spacecraft, crew models, AI hold/orbit modes, naval warships & large `AIRFIELD RANGE` test map), [Atmosphere, Weather, Fog, Volumetric Clouds & Culling](docs/ATMOSPHERE_AND_CULLING_PLAN.md) (temporal cloud reprojection, electric/space storms, 1 m fog, broken-panel indoor portal culling), [Procedural Wildlife, Editor Animals & Semantic Search Index](docs/WILDLIFE_AND_SEARCH_PLAN.md), [Vehicle Driving Physics, Motocross & Jet Ski](docs/VEHICLE_PHYSICS_PLAN.md), [Universal Swimming, Diving & Squad/NPC Water Traversal](docs/SWIMMING_AND_DIVING_PLAN.md), [Realistic PBR Terrains, Glossy Interiors, Footprints & Upgraded VFX](docs/TEXTURES_FOOTPRINTS_AND_VFX_PLAN.md), [Deep-Sea Map, Drivable Submarine, Full Water Color Spectrum & Underwater Ecosystem](docs/DEEP_SEA_AND_SUBMARINE_PLAN.md), and [Advanced Graphics & Display Options](docs/ADVANCED_GRAPHICS_AND_DISPLAY_PLAN.md) (resolution, window/fullscreen mode, VSync, FPS cap, 6-tab advanced UI).
- [ ] Add complete Atlantic ocean, Arctic sea with floating ice, and fully or partially frozen lake presets. Combine optics, waves and ice state as appropriate.
- [ ] Add seeded procedural aquatic life, including fish schools and algae or kelp. Give each body habitat defaults, a disable option and editable groups and density.
- [ ] Next water stage — lens droplets, persistent foam and underwater view with surface exit and sky. Tune the directional wake prototype through turns and reverse. Measure dry and rainy GPU frame times by preset.
- [ ] Texture/VFX SOTA plan ([TEXTURE_DESIGN.md](docs/TEXTURE_DESIGN.md) P0–P15 with Tier tags; specs [03](docs/03_TEXTURE_DESIGN_PATCH_SECTIONS.md), [04](docs/04_VFX_PARTICLES_WEATHER_WETNESS_SOTA.md)): declare Tier (T1/T2/T3) per item at start per 03(e); register items here before implementing.

## Vegetation research

- [x] Import and review the [architecture](docs/vegetation/01_VEGETATION_ARCHITECTURE_AND_OPTIMIZATION.md), [biome asset catalog](docs/vegetation/02_BIOME_ASSET_CATALOG.md), [multi-biome editor brush](docs/vegetation/03_MULTI_BIOME_BRUSH_EDITOR.md), and [experiment plan and six test maps](docs/vegetation/04_RESEARCH_PLAN_AND_TEST_MAPS.md).
- [x] Create the [prioritized vegetation production list](docs/vegetation/05_VEGETATION_PRODUCTION_PLAN.md) with existing assets to adapt and new families to generate.
- [ ] Capture the native TOASTER/LOW baseline on legacy integrated graphics and HIGH/ULTRA on dedicated graphics using deterministic camera routes.
- [ ] Produce the eight Wave 1 assets, starting with short grass and mature wheat, and review them in the designated vegetation test maps.
- [ ] Prototype the wheat and grass slice and measure opaque strips against trimmed cards at matched coverage. Test tactical LOD transitions and shadow proxies.
- [ ] Build the jungle visual reference and compare transmission, wind, impostors, and resident memory. Validate the brush storage and agent interface before implementing them.
- [ ] Triage the four Spanish vegetation drafts in `docs/vegetation/` (`01_PR_Y_ARQUITECTURA...`, `02_CATALOGO...`, `03_EDITOR...`, `04_PLAN...`) against the reviewed English baseline (01–05); resolve the proposed filename clash before adopting anything.

## Repository sync (2027-01-01)

- [x] Update the local `main` checkout to `2361cdf` and reapply the existing working changes. GitHub had no open pull requests.
- [x] Fast-forward local `main` to `85babdb` and verify that all GitHub Actions jobs passed.

## Civilian rig prototypes

- [x] Rig both source civilians and export in-place Idle, Walk, and Run loops. Keep the prototypes in `3d-models/civilian/rigged/`.
- [x] Add the civilian rigs to the map editor and save player or enemy ownership for human units. See [the sandbox tour](sandbox/civilian_players_tour.txt).
- [x] Capture a walking Rex with jaw movement and a walking marine aiming and firing. See [the capture script](sandbox/animation_demos.py).
- [x] Capture a visual stand-to-prone comparison using the marine's existing poses. Video-to-rig conversion remains pending.
- [ ] Implement and validate [the video-to-animation pilot](docs/VIDEO_MOTION_PIPELINE_PROMPT.md).

## Performance on shared memory (2026-12-31)

[Architecture, owners, experiments and acceptance criteria](docs/PERFORMANCE_ARCHITECTURE.md). See game PR #171 and engine PR #81. Both await review.

- [x] P0 — Three 720p release trials of 19 cases with active populations and caps documented. See [trial data](docs/PERFORMANCE_P0.csv).
- [ ] Extend P0 with sustained capacity, pending-block and fully occlusion-tested counts. Investigate allocation spikes and long GPU submission stalls.
- [x] P1 visibility trial — Rejected early returns with no consistent CPU gain. Replay state diverged on repeated map loads.
- [ ] P1 — Specialize visibility queries and validate navigation reuse in combat.
- [x] P2 trial — Keep the fresh-view queue. The broader queue did not clear the hitch threshold.
- [ ] P2 — Select BIG CITY streaming candidates once per update and bound speculative work.
- [x] P3 trial — Discard the cached creature ranges. Look next at HUD and scene data.
- [ ] P3 — Measure and reduce redundant uploads on shared memory.
- [x] P4 trial — Discard 32, 64 and 128 element dynamic claims on the measured workload. Profile worker completion skew before work stealing.
- [ ] P4 — Compare fixed partitions, dynamic batches and work stealing on uneven crowds.
- [x] P5 trial — Retain the current fixed policy. Check a second machine before drawing scaling conclusions.
- [ ] P5 — Test adaptive worker counts against the best fixed setting under sustained CPU and GPU load.
- [ ] P6 — Publish before/after capacity, frame times, parity checks and decisions for each experiment.

## Recent Infrastructure & Editor Additions (2026-12-31)

- [x] **Parallel CI with `cargo-nextest` (`PR #167`, `ci/parallel-nextest`)**: 4 parallel game-test shards + path filters (skipping `models` and `kernels` when unchanged), plus `Church` sloped roof/gable panel fixes (`panels.rs`) and enemy corner probe offset fix (`cover.rs`).
- [x] **Animated civilian model (`PR #168`, `feat/civilian`)**: rigged 8 s loop (`assets/characters/civilian.glb`, 1024×1024 PNG PBR textures, 3.06 MB) in `UNITS -> CIVILIANS -> CIVILIAN` + incoming-view block reservation (`6d1e71b`).

## Squad control and infected behavior (2026-12-31)

- [x] Remove the editor unit cap in placement, agent layers and saved maps. Give infected a separate pursuit policy and restrict infected jumps to Runners. Support selection-based direct control, hero recovery and dropship fire.

## Texture Lab (2026-12-31)

- [x] Add the three gallery rows, ten procedural terrain brushes and 512x512 swatches with height in normal alpha. Pin Wiel Engine v0.1.33 for parallax and self-shadowing.

## Engine Physics Extraction (`wiel_physics` workspace crate, 2026-12-30, [docs/WIEL_PHYSICS_PLAN.md](docs/WIEL_PHYSICS_PLAN.md), [docs/PHYSICS.md](docs/PHYSICS.md))

- [x] **Extract C17 SIMD physics kernels and generic Rust physics core into `wiel-engine/crates/wiel_physics`** ([docs/WIEL_PHYSICS_PLAN.md](docs/WIEL_PHYSICS_PLAN.md)):
  - Added `crates/wiel_physics` as a workspace member in `wiel-engine` (zero dependency on `wgpu`/`winit`), moving `csrc/`, `build.rs`, `ffi.rs`, `ragdoll.rs` (`Batch`, `Motion`), and `struts.rs` (`Struts` + zero-alloc `hold_into`), with pure-Rust / `wasm32` fallback.
  - Re-exported optionally from `wiel_engine` behind feature flags (`physics` and `physics-c-kernels`).
  - Migrated `wiel-rts` to consume `wiel_engine::physics` and verified C17 + pure-Rust builds and multi-ISA parity tests (`struts`, `ragdoll`, `water`, `solver`).
- [x] **Publish & pin `wiel-engine` tag for `wiel_physics`**: pushed and tagged `wiel-engine` `v0.1.29` and pinned `tag = "v0.1.29"` in `wiel-rts/Cargo.toml` with clean GitHub `Cargo.lock`.
- [x] **C17 AVX2 Crowd Separation (`crowd_sep`), Zero-G 6-DoF `SpaceFleet`, Gameplay Physics Helpers & [docs/PHYSICS.md](docs/PHYSICS.md)**: wired `crowd_sep` into `ZombieManager::update`, wired `SpaceFleet` into `PHYSICS LAB` (`lab zerog|assist|zerog_gravity`), added `Status::submerge`/drowning, `slope_speed_mult`, `GroundSurface::traction` (`harm.rs`), `wind`/`frozen` ocean coupling (`lab/water.rs`), and 5-point `ride_waves_5pt` boat tilt (`vehicles.rs`).
- [x] **Multithreaded C17 AVX2 Physics (`wiel-engine v0.1.30`) & Parallel Flow-Field Flood (`nav.rs`)**: persistent zero-alloc worker pool (`pool.rs`, bit-for-bit identical to 1T), `128×128` fine-grid `crowd_sep_parallel` (`3.39 ms` for 10,000 units = 26× faster than initial 5m Rust; `1.66 ms` for 5,000), `SpaceFleet::step_parallel`, `ragdolls_parallel`, and parallel base+flank/breach flood in `Nav::update_prey` for large maps (`span >= 128`).
- [x] **192×108 Hierarchical 8×8 HiZ CPU Occlusion Culling (`wiel-engine v0.1.31`)**: 4× finer CPU occlusion buffer with L1-resident `24×14` `tile_max` pyramid and 8-wide unrolled row tests (`0.356 ms` raster+HiZ, `1.041 ms` for 10k queries, `63.9%` culled before reaching the iGPU).
- [x] **4-Wide Static BVH4 for World Raycasts (`wiel-engine v0.1.32`)**: leaf-inline 4-wide SAH BVH (`wiel_physics::bvh::Bvh4`) wired into `World::index_colliders` and `World::trace` (`72.8×` `trace_batch_parallel` 4T, `128.9×` `any_hit_batch_parallel` 4T on 2,000 boxes × 10,000 rays).
- [x] **Live physics** — Ground traction and slope response for the player, allies and hostiles, water exposure and oxygen HUD, ZERO-G ARENA desk in PHYSICS LAB and optional manual six-axis dropship flight in HIVE WORLD. See [the tour](sandbox/live_physics.txt).
- [ ] **Follow-up** — Independent dive and EVA controls. Measure frame pacing with large crowds on rolling terrain before quoting a TOASTER unit limit.

## AI Training Maps & Playstyle Imitation (2026-12-30, [docs/AI_TRAINING_PLAN.md](docs/AI_TRAINING_PLAN.md))

- [ ] 🟡 **AI training from the main menu (3-level pipeline across Zombies, Aliens, Chimeras, and Humans)** ([docs/AI_TRAINING_PLAN.md](docs/AI_TRAINING_PLAN.md)):
  - **Menu entry & training maps**: add an `AI TRAINING` button in `src/game/menu.rs` opening a selector for focused training maps (**Human Squads vs. Human Squads** as the initial pilot map, plus Bottleneck, Open Field with Cover & Elevation, Urban / Close-Quarters, and Macro / Multi-Front), faction (`Humans | Zombies | Aliens | Chimeras`), mode (`Imitate` / `Counter-Tactic`), and active profile, with quick restart.
  - **Level 1 (Telemetry + Heatmaps)**: zero-alloc tactical event recorder (absolute map coordinates + context-relative features, `game_p50 == 0`) and offline CLI analyzer for per-faction heatmaps and playstyle reports.
  - **Level 2 (Calibrated Utility AI)**: per-faction `FactionProfile` parameter sets over `TacticalDirector`, `Wits`/`ScheduleId`, and `squad.rs`, calibrated offline against recorded player sessions.
  - **Level 3 (Hybrid Behavioral Cloning)**: compact offline-trained model (GBDT or small `f32` MLP exported to static pure-Rust weights, zero heap) predicting high-level tactical intent with confidence-gated fallback to Level 2 and a lightweight DAgger correction loop.

## Enemy AI (2026-12-30, PR #144)

- [ ] 🔴 **Difficulty Levels (`Easy`..`Brutal`, default `Medium`), Movie-Style Zombie Horde AI, Human CQB & Squad Flank Security** ([docs/DIFFICULTY_AND_COMBAT_AI_PLAN.md](docs/DIFFICULTY_AND_COMBAT_AI_PLAN.md)):
  - 5 difficulty presets (`Easy`, `Medium` default, `Hard`, `Very Hard`, `Brutal`) wired into senses, accuracy, reaction, damage, waves, and infection.
  - Movie-style zombie AI: ambient roaming, gunshot/motion wakeup, horde chain-alert, straight-line dense pursuit, multi-zombie heap-climbing, selective Runner-only leap/pin, melee shove knockback, and high-speed sprint-ramming trip/stumble.
  - Human CQB: enemy humans melee human opponents at close range; human AI shoves zombies/creatures back with melee and immediately resumes firing (backpedaling, holding, or repositioning).
  - Soldier 3rd-person ADS firing/recoil animation + contextual AI choice between ADS and hip-fire.
  - Squad follow formation (`CLOSE` / `BOUNDS`) with automatic 360° flank and rear security sectors.
<<<<<<< HEAD

=======
>>>>>>> fix/water-color-legacy-key
- [x] Enemy riflemen fight again: one bullet close by no longer pins them, they leave cover from where they cannot fire, and at most three take windows, only within the reach of their weapon.
- [x] The squad chooses its cover as before (`Search::foe` is for hostiles). Aliens no longer climb out of the room they got into.
- [ ] 🟡 With other seeds (`WIEL_SEED` 0 to 23) some tests still fail that never did before: `a_flanked_soldier_changes_sides_without_leaving_its_order` and `the_squad_and_the_riflemen_lean_out_of_corners` 6 of 24, `aliens_climb_a_wall_alone` 1 of 24. CI uses seed 0, which passes. Enemies in cover fire less, so the squad is hardly pushed.
- [ ] 🟡 Aliens do twice the damage per second: two of them kill a player who stands still in about a second. Decide it by playing.
- [ ] 🟡 `agustindiazcano/feat-alien-ai-movement` changes the same speeds, pounces and dodges: choose one of the two.

## After joining #114 to #117 (2026-12-29)

- [ ] 🟡 The flash of the melta gun covers the whole screen in first person (`sandbox/weapon_fx_tour.txt`, HIGH, by day). Decide whether it stays.
- [ ] 🟢 `the_whole_mission_can_be_done_on_foot` (`hollow.rs`) still fails with `WIEL_SEED=12`, 1 of 132 seeds. CI always uses seed 0, which passes.

## Buildings and scenes made by an agent (2026-12-29)

- [ ] 🟡 **Buildings with insides in the map editor**: the thirty of TOWN, SNOW TOWN, SIEGE and the valley can be placed.
  - [x] A made map has a `World::town` made from its marks, with its floors, paths, bullets, ruins and cut of the storeys, on level ground of its own.
  - [x] Two groups in the palette, and the same names in `map_list_assets`, for the agent.
  - [ ] Procedural ones: a kind, a size and a seed give another plan and another facade (as `lodge` does), with the furniture of `models/rooms/`. Police station and hospital too.
  - [x] Test that every floor and window of the thirty can be reached, each on its own hill.
  - [ ] Place units on an upper floor: today they stand on the ground floor.
- [ ] 🟡 Enemy riflemen and buildings: on the village of `sandbox/agent/village.json`, see whether they go in to clear the rooms or only fire from outside.
- [ ] 🟡 The squad placed by hand leaves its building when the battle starts: a setting for each unit, to stay or to follow.
- [ ] 🟡 The rules of the waves in the patch of an agent, and not only with `make set`.
- [ ] 🟡 **Scenes for videos**: a file with shots, actors and times that an agent writes, a command that plays it and one that records numbered frames. Until then, a script or a module (`AGENTS.md`).
- [x] The buildings of a made map were invisible: they had walls, but only the open maps drew them (`World::render`).

## FPS, firefighting and ground vehicles (2026-12-29)

- [x] Tune first-person recoil, spread and rapid semi-auto input. Check tactical grenade smoke.
- [x] Separate ordinary and fuel fires. Let loose objects cross the shoreline and cool in water.
- [x] Add hull, engine, tire and armor damage to active ground vehicles. Share work between kits, welders and engineers.
- [x] Fit the first interactive body to the drivable Saloon and add a test lineup to PROVING STATION.
- [x] Vehicles with wheels that catch fire, blow up if they have fuel and are put out with water or an extinguisher (`feat/vehicle-fire`).
- [x] Vehicles that roll over from mass-based crashes, explosions, steep slopes or sharp high-speed turns, settle on side or roof as cover, and can be righted by several people (`E` / `J`) or another vehicle (`feat/vehicle-rollover`).
- [x] Burning houses and improved floor destruction (`feat/burning-houses-and-floors`): panel-level fire (wood & furniture ignite, char, spread with wind and collapse in ~2–3 min; brick/concrete/metal act as firebreaks; 48-fire cap; quenched by water, rain or extinguisher) plus smaller floor panels (1.55 m), splintered hole edges, sagging/creaking wooden planks and heavy-weight floor damage.
- [ ] 🟡 Play burning houses and floor collapse by hand: tuning of fire spread pace, wind jump distance, creak timing and heavy-vehicle floor breakthrough; burning trees/foliage still pending.
- [ ] 🟡 Play vehicle rollover by hand: tuning of sharp-turn threshold, blast flip impulse, and righting feel with squad or another vehicle; background traffic and scripted convoys still do not roll over.
- [ ] 🟡 Play the vehicle fires by hand: time to get out, reach of the blast, price and duration of the extinguisher.
- [ ] 🟢 Vehicle fires: rain does not put them out yet; the squad does not use the extinguisher by itself nor under orders; the traffic of BIG CITY and scripted convoys do not burn.
- [ ] Extend the saloon panel and glass system to other chassis. Add moving panel colliders, animated hinges and seated occupants. Preserve each original body style.
- [ ] Extend component hits to background traffic and scripted convoys. Test pressure waves against parked scenery and integrate enemy hits on individual parts.
- [ ] Tune recoil, tire handling and armor in human playtests. Check rain under custom roofs and distinguish additional water surfaces and ambient map fires.

## Live map editor (2026-12-29, `feat/live-map-editor`)
- [x] `START` and `FINISH`, with the units still while the map is edited.
- [x] Layer of the agent with ids, validator, one step of undo, reload from disk, and the link (`wiel_studio mcp`).
- [x] Camera and drone of the agent, brushes (`scatter`, `line`, `curve`, `ragged`, `rough`) and soft borders of the ground.
- [x] Buildings with insides.
- [x] Live models of `wiel_studio`: `map_make_model` sculpts one, and it is in the palette of the open map and in its folder (`crafted.rs`).
- [ ] 🟡 The agent walking the map to check it, and marks of the author.
- [x] New models for the palette: bridges and a pier to walk on, fences, trees, bushes, rocks, and street furniture.
- [ ] 🟡 Shed, barn, church and factory, with insides, as kinds of `models/town.rs`. After #155, which changes that file.
- [ ] 🟢 While a map is edited there are no decks: grass comes out through the planks of a bridge, and units cannot be placed on it. No light comes from the lantern, only its glass shines.
- [x] Rest of phase 1: the map of the author in a folder with an id for each thing, older files imported without touching them, and any number of maps.
- [ ] 🟡 Phase 2A: surfaces that change how one moves, gizmos, zones, own lights, color and level of the water, more weather.
- [ ] 🟡 Phase 2B: players 0 to 20 and Nature, relations, orders, whole inventories and corpses.
- [ ] 🟡 Phase 2C: triggers, and units and lights on the maps of the game.
- [ ] 🟡 Phase 3: **AI-first Blueprint-to-Real-Map generator & Lush-inspired authoring tools** ([docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md](docs/AI_MAP_EDITOR_AND_BLUEPRINT_PLAN.md)): non-destructive heightmap stamps, slope/altitude/water auto-texturing, spline roads (auto-grading, junctions, bridges, traffic/AI splines) and river/creek carving, semantic 2D/3D sketch canvas (draw rivers, water, vegetation, roads, building plots, directives) compiled deterministically (`Tier A`) and refined via `wiel_studio mcp` + `map_audit` (`Tier B`).
- [ ] 🟢 Phase 4: the agent that runs by itself from the editor.

## Lake Valley (2026-12-29, `map amoeba`)

- [x] Connect the lake, farm, woods and town to the playable organism campaign. Add terrain blocks, distant buildings, breakable windows, three views, body switching, corpse feeding and the police and military response.
- [ ] 🔴 Play a full campaign by hand: only a scripted player has won it. Difficulty, length, controls, sound, and mouse capture after switching applications on Windows.
- [ ] 🟡 Run the whole suite on GitHub before merging, and see whether the playthrough test holds on Linux.
- [ ] 🟡 `CAPTURE` on a host infects instead of dragging. The sac next to the Heart is not solid. Notices show behind the evolution menu.
- [ ] 🟢 The reception of the hospital is sparse and the back of the market is dim. Armed hosts in first person and the other mutated roles have not been captured.
- [x] Slow frames of the military wave: they were the paths (`nav/floors.rs`).
- [x] Moving police and convoy vehicles carry breakable windshields over their stock cabs. The armored carrier has no windshield. Parked kits have individual panes.

## Master Prioritized Backlog (2026-12-26)

### 1. SOTA Graphics & Active Pipeline (`feat/nextgen-graphics` → Phases 3–4)
- [x] **Live validation of `HOLLOW STATION` lighting & aesthetics** (`feat/graphics-phase3a`): confirmed crisp dark corridor contrast, zero froxel washout, LTC fluorescent ceiling strip reflections, and palette/texture parity across `PHOTOREAL (CLASSIC)`, `HIGH`, and `ULTRA` via headless GPU captures.
- [x] **Publish `wiel-engine` `v0.1.10` (PR #48)** and pin `tag = "v0.1.10"` in `Cargo.toml` (clean `Cargo.lock` pointing to GitHub).
- [ ] **Phase 3 — SOTA Graphics** ([docs/GRAPHICS_ROADMAP.md](docs/GRAPHICS_ROADMAP.md)):
  - [x] **Phase 3A (`wiel-engine v0.1.16`, branch `feat/graphics-phase3a`)**:
    - [x] Per-object velocity vectors (`Rg16Float` / `prev_model`) wired for soldiers, vehicles, traffic, drones, and creatures (zero per-frame heap allocations) to eliminate TAA and motion-blur ghosting.
    - [x] Two-pass Hi-Z GPU occlusion culling (`v0.1.15`) exposed in `Esc -> SETTINGS -> GRAPHICS` (`GPU CULLING (HI-Z)`, synced with `gpucull on|off`) and validated in `BIG CITY` (`-23%` to `-37%` GPU ms, `+28%` to `+45%` FPS, zero popping) and `TOWN` (off by default on iGPUs).
    - [x] Scalable local lighting: 16×16 Stochastic Tile-Based Lighting (**SRS**, up to 128 point lights in an L1-cached data texture) + 64×64 LUT branchless **LTC Area Lights** (neon billboards, window strips, fluorescent ceiling tubes) + exponential-depth **Froxel Volumetric Fog & Spotlights** (`80×45×32` / `160×90×64`, 6-neighbor variance clipping) wired across `NEON SQUARE`, `BIG CITY`, `HOLLOW STATION`, `GRAPHICS LAB`, and vehicles/aircraft.
  - [x] **Phase 3B (`wiel-engine v0.1.17`, branch `feat/graphics-phase3b`)** — World-space GI: 16,384-cell 2-cascade spatial-hash radiance cache + quarter-res compute **SDF GI (GI-1.0 / Brixelizer-style, no RT cores)** + staggered local env probes (`EnvProbe`) + 5-mip **Rough SSR** with virtual reflection motion vectors.
  - [x] **Phase 3B** — SOTA water: 3-cascade GPU **JONSWAP/TMA FFT ocean** (`64×64` radix-2 IFFT, deep swells in `OPEN SEA` + coastal shoaling in `OMAHA BEACH`), Jacobian folding whitecaps (`det(J) < 0`) + depth-buffer shoreline foam, and Snell-dispersed projected RGB underwater caustics (preserving `TOASTER`/`CLASSIC` and `WATER LAB` optics).
  - [x] **Phase 3B** — Materials, foliage & optimization: POM self-shadowing, translucent smoke shadows, grass actor collision + wind in `vs_shadow`, RAM-cached **Octahedral Impostors** (`Tree`, `DeadTree`, `JungleTree`, `Palm`, `StreetTree`, `CapTree`, `StormCloud`), projected combat **decal pool** (`BulletHole`, `Scorch`, `Crater`, `Blood`, `Acid`), depth-colliding compute GPU particles, and `WTX2` **BC7/BC5 1K–2K** loader/packer (`WTX_FLAG_BC7_BC5`).
- [ ] **Split `MAT_WOOD` in the engine** (fine wood for floors, doors and furniture; rough planks for crates and fences): the HD pack has one layer for both, now oak.
- [ ] **Phase 4 — `OVERDRIVE` ("PC Destroyer")**:
  - [ ] `8192` shadow maps + 3–4 cascade CSM + 64-tap PCSS + ReSTIR-sampled shadow maps for local lights.
  - [ ] Planar water reflections + interactive wakes, **FFT Convolution Bloom** (aperture diffraction), cinematic **Bokeh DOF**, full-resolution GI (SDF GI / Radiance Cascades), and Windows TDR-safe dispatch splitting.
- [ ] **Dedicated GPU & `--release` benchmarks**: run all presets and `sandbox/bench_graphics.txt` on a dedicated GPU (only Intel UHD 620 measured so far).

- [ ] 🟡 **EFFECTS LAB** (`map fxlab`): the author walks through it and says what to change in the smoke, the snow and the ice.
- [ ] 🔴 **Phase 2: cover and soldiers** (one pull request per step):
  - [x] Diagnosis: fixed scenes and numbers (`drill`, `docs/TACTICS.md`).
  - [x] Ways of following (`F4`): close, by bounds and stay. One notice of what changed in the map, for cover and paths.
  - [x] Stillness: who is in cover stays there but for a flank, a grenade, broken cover or an order; `H` keeps the cover.
  - [x] Placing soldiers in the command view: right click for the place, drag to face, with silhouettes. Three heights of cover.
  - [ ] 🟢 Whoever is left without cover may get a place of the formation in a hole between bags and crates, and stops a meter away (`formation_place`).
  - [ ] 🟢 Somebody flanked by the last bullets leaves the cover during a lull (`a_lull_does_not_take_them_out_of_their_cover_and_the_end_does` fails with some seeds, on `main` too).
  - [x] The self-preservation of #134 (`squad.rs`, rule 1b) now applies only to whoever has no cover and is not running to one (`fix/squad-self-preservation`): abandoned spots per fight dropped from 2.8 to 1.2 in `Field/Still` and 7.4 to 3.9 in `Cars/Moves` (`DRILL_SEEDS=12`, `BOUNDS`).
  - [x] Lampposts, trees and signs that fall (`world/fall.rs`, `feat/falling-props`): blasts and moving vehicles topple them by momentum, lampposts extinguish their spill lights, falling trunks crush hostiles underneath, and fallen trees settle into low cover (`changes.note` + `nav.touch`).
  - [x] More cover (`PR #165`, `feat/more-cover` + fix in `PR #167`): stationary vehicles with exact rotated hulls (releasing cover immediately when they move), building/wall corners with oblique step-out probing, building windows (`Holder::Window`, `cover::find_window`, multi-floor sill `shelter`), collapsed building rubble heaps (`low_walls` from 0.55 m), and dug craters (`Holder::Crater`, rim `shelter`).
  - [ ] 🟡 Step 6 — Suppression and morale (behind a toggle until approved).
  - [ ] 🟡 Step 7 — Fight or flee (behind a toggle until approved).
  - [ ] 🟡 Step 8 — Same rules for enemy soldiers.
  - [ ] 🟡 Step 11 — Crashes with mass (review what `PR #150` `feat/vehicle-rollover` already covers vs remaining dents/crushing/traffic gaps).
  - [ ] 🟡 Step 12 — Vehicles by zones and wrecks that stay (review what `PR #149` `feat/vehicle-fire` and `PR #150` already cover vs remaining chassis/zone gaps).
  - [ ] 🟢 Step 13 — Houses: damage that shows, furniture that breaks, creaks and fire (panel fire, sagging/creaking wooden floors and heavy-weight breakthrough landed in `PR #155`; review remaining visible damage & breakable furniture).
- [ ] 🔴 **SNOW TOWN, a village that can be destroyed** (sections 2, 3, 9.D and 12 of `docs/GAMEPLAY_SYSTEMS_PLAN.md`), in this order:
  - [x] The map: houses from seeds with insides, lake of clear ice, new ambulance and fire engine.
  - [x] Cost of the map: measured again with nothing else on the UHD 620, in LOW it takes 25.3 ms on the street against 23.1 of TOWN, the same from above (26) and has no long frames. The 41.8 ms of before did not come back; the likely cause is another game open at the same time, which took 88 % of the GPU. `sandbox/bench_snowtown_parts.txt` measures it part by part.
  - [x] Bullets that are felt: a jerk by zone, a step back, a fall if the blow is strong. By weight (`zombie/jolt.rs`, branch `feat/hit-reactions`). The fall uses the pose of whoever crawls, always face down, until the living ragdoll of the next step.
  - [x] Unstable tests (about 1 % of the runs on `main`): they shared the switches of `clip.rs` and `legs.rs` with the tests that ran beside them, and each run had another chance. Now each test has its own switches and a fixed chance (`dice.rs`); `WIEL_SEED` tries others. With seed 47, `tactics::unseen_the_player_is_not_hunted_until_somebody_notices` still fails: the infected that heard the shot does not come 2 m closer in 3 s.
  - [x] Flying without dying: a living ragdoll that stays down 1 to 4 s and gets up from that pose. Hostiles, squad and player.
  - [x] The wounded crawl and look for cover; they only die if they are finished off. The player too, who waits for a medic (today the player dies at once).
  - [x] Infected leap too (today only aliens and beasts, `pounce.rs`). Getting up depends on how many hold, their weight and the blow.
  - [x] Blasts in three levels: pushed, thrown, torn. Walls shelter.
  - [x] Walls by panels: the whole floor is one mesh until it is hit, and then it is drawn by pieces. Debris in the C17 solver.
  - [x] Collapse of what nothing holds, in C17.
  - [x] Craters in snow and earth, on SNOW TOWN, EARTH OUTPOST and ANTARCTICA (`wiel-engine` v0.1.22).
  - [x] Ice that breaks: cracks, holes with water and plates that float, people that fall in and climb out, vehicles that sink and paths that go around.
  - [ ] 🟢 The notices of the state of the player (`COLD`, `WET`) are written over the lines of the radio.
  - [ ] 🔴 Play all of it by hand: behind something solid a blast now does 15 % of its damage on every map, and the player falls wounded instead of dying when the squad can help.
  - [ ] 🟡 Measure flights and falling buildings with nothing else running. The one of flights was taken while the PC was building.
  - [x] Test that companions free whoever is held down (`companions_free_whoever_is_under_a_hostile_sooner`).
  - [x] Distant houses as a single mesh, 70 m away and more (`perf/snowtown-draw`, `town far METERS|0`).
  - [x] Craters drawn before the ground under them (engine `v0.1.25`, `omit order` for the old order). The hexagons of the texture were not the cause: the coarse ground, sunk under the craters, was shaded and then covered.
  - [x] Craters all over the screen cost 2.5 ms in LOW on a quiet PC, under the goal of 3.
  - [ ] 🟢 A coarser level for the craters (half the triangles per side) would take them to 1.0 ms. Its borders have to be sewn to the ground around.
  - [x] `gpucull` measured again on SNOW TOWN: it stays off (the same from above, 2.2 and 2.8 ms slower from the street and behind a house).
  - [x] Distant houses measured: 0.16 ms from the street and 0.65 from above, in LOW.
  - [x] Dark pines in HIGH: fixed in the engine (`v0.1.28`).
  - [ ] 🟢 Ragdolls go through each other. Rex, queen, tyrant, worm, squid, sentinel, walker, harpy, lurker and sower still fall as before.
  - [x] Ragdolls: wake up when the floor goes away, pushed by vehicles, and creatures with another skeleton.
- [ ] 🟢 **Shadow of the smoke on the ground**: from the command view it would say how high a plume is.
- [ ] 🟡 **Simulated smoke** (`feat/smoke-sheets`, game and engine): play it by hand. Denser late smoke and the kinds (fuel, charge, earth) are done in `feat/smoke-variants`; charges in the maps made in the editor always leave gray smoke, whatever their ground.
- [ ] 🟡 **Snow and ice** (`feat/snow-ice`, game and engine): done on ANTARCTICA. Left: play it by hand; the tracks of the vehicles can hardly be seen among the relief; footprints; the SNOW and ICE grounds of the maps made in the editor still use `MAT_PLAIN`; try another GPU.

### 2. High-Priority Manual Playtesting, Missions, UI & Audio
- [ ] **`HOLLOW STATION`**: play full mission by hand (stage difficulty, 110 s escape, squad through doors, `J` radial orders, stalking/ceiling aliens), and decide whether large close creatures should fade in over-the-shoulder view. (`sandbox/bench_hollow.txt` `--release` baseline recorded in `LASTCONTEXT.md`.)
- [ ] **`THE VAULT`**: play full mission by hand (exosuit weight/speed, cannon, queen, bridge steam, 80 s escape) and add dedicated suit/gate/voice audio.
- [ ] **New interface**: test every menu, shop, inventory, and editor with a real mouse; finalize **game name and logo** (exosuit HUD, `HOLLOW STATION`/`THE VAULT` title cards, and `ui::game_brand` hook unified in `src/game/ui.rs`).
- [ ] **Large maps & modes balance**: manual playtest for `PROVING GROUND`, `PROVING STATION`, `HOSPITAL SIEGE`, `OMAHA BEACH`, `CHIMERA OUTBREAK`, `HIVE WORLD`, and `BIG CITY` (2×2 km, civic buildings, homes, shops, nightlife). (Idle `--release` baselines for `bench_hollow`, `bench_civic`, `bench_town`, `bench_hive_world`, `bench_combat_ai`, and `bench_bigcity` recorded in `LASTCONTEXT.md`.)
- [ ] **Voices & dialogue ([docs/VOICES.md](docs/VOICES.md))**: generate varied female and new male voices, expanded dialogue/barks (civilians, scientists, police/S.W.A.T., military, sci-fi crew), sci-fi station PA / AI alarms, and audio for new radio calls (`Pinned`, `NeedAmmo`, `HereAmmo`, `Resupplied`, `Abducted`, `Cocooned`).

### 3. Missing Models, Engine Features, Stability & Cleanup
- [ ] **Missing models ([docs/ASSETS.md](docs/ASSETS.md))**: Phase 3 (temperate nature with engine plant LODs), weapon attachments (red dot, scope, suppressor, foregrip, bipod), and dedicated female tactical avatars (`MarineF`/`OfficerF`/`MedicF`).
- [ ] **Engine & gameplay features**:
  - [ ] Picture-in-picture bodycam screens in HUD (requires secondary render-to-texture view in `wiel-engine`).
  - [ ] Single-mesh vertex updates in `wiel-engine` for smooth map-editor terrain sculpting.
  - [ ] Enemies entering/climbing floors in `BIG CITY` buildings and enclosed-space senses extended to `TOWN`, `BIG CITY`, and hives.
  - [ ] Author's remaining `WATER LAB` formulas (small-wave parallax, neon orbs, flat mirror, ice) and shader optimization.
  - [ ] Phase 3.3: parallelize SoA zombie loop for >2,000 entities.
- [x] **Sprint 1 — Flaky tests, traffic bumps, GPU spike profiling & warnings** (`fix/sprint-1-stability-ui`):
  - [x] Stabilized `a_soldier_pushes_away_whoever_comes_close` and `any_selected_soldier_can_be_controlled_and_the_group_goes_along`, added deterministic `who_follows_the_player_does_not_stay_behind_to_aim` (with ADS follow fix in `allies.rs`) and `hostiles_reach_the_player_in_the_big_city`, and reduced `an_ordered_car_makes_its_way_through_the_traffic` bumps from 10 to 5 across 12 runs.
  - [x] Fixed low-speed rear-end bumps in `BIG CITY` traffic (`src/game/traffic.rs`) and profiled isolated >100 ms frame spikes with `--release --gpu-timing` (recorded in `LASTCONTEXT.md`).
  - [x] Cleaned all compiler warnings (`cargo check --all-targets` passes with 0 warnings across default and `--features alloc-meter`).
  - [ ] Nothing tests that the cleverer hostiles foresee where somebody went and search wider: `the_cleverer_foresee_where_somebody_went_and_search_wider` was removed (7 of 60 runs failed with the code of `main`; the soldier strayed 3.98 m and the limit was 4).
  - [ ] Nothing tests that a soldier gives ground to creatures, holds when told to and does not do it against riflemen: `soldiers_give_ground_to_creatures_and_not_to_riflemen` was removed (4 of 600 runs failed with the code of `main`). The game was right: the player stood 5 m away, and when the infected went for them the soldier guarded the player instead of stepping back. A new test needs the player far away.

## THE VAULT (2026-12-26)
- [ ] Play the whole mission by hand: weight and speed of the exosuit, ammunition of the cannon, how long the growths and the queen last, the steam of the bridge and the 80 s of the escape.
- [ ] Listen to it: the suit, the gates and the scenes use sounds that the game already had, and the radio lines have no recorded voice.

## HOLLOW STATION and view over the shoulder (2026-12-26)
- [ ] Play the whole mission by hand: difficulty of each stage, the 110 s of the escape, whether the squad keeps up through the doors, and sounds.
- [ ] Play with the orders at the crosshair (`J`): whether the wheel is comfortable to choose, and which other things should be hacked. Doors that open and close exist only in HOLLOW STATION and PROVING STATION.
- [ ] Play against the aliens that stalk, hang and use the ducts: how often they do it, and whether it is fair in the dark.
- [ ] The senses of closed places only work in HOLLOW STATION. On TOWN, BIG CITY and the hives the waves still know where everybody is.
- [ ] Big creatures at close range cover the view over the shoulder (hives). See whether they should fade.
- [x] Measure it in release with `sandbox/bench_hollow.txt` (41.7–44.7 FPS `PHOTOREAL`, 46.3 FPS `TOASTER` at `1920x1009`, 0 hitches; see `LASTCONTEXT.md`).

## Squad, aircraft and foliage follow-up (2026-12-25)
- [ ] Check the draft PR's full GitHub Actions run before merging. Rebuild the executable after the last animation and aircraft changes.
- [ ] Test walk, sprint, low steps, corner peeks and recoil with real input, especially strafing backwards and transitions to prone. Check foot sliding and aiming through sights.
- [ ] Repeat Omaha with a moving Sherman under sustained fire, verify paired advances with each fire rule and check crowd behavior with mixed infected and aliens.
- [ ] Repeat sandbox/aircraft_detail.txt after the last inlet, gear and canopy edits. Inspect pilot views, boarding, rotor clearances, VTOL conversion and distant LODs in both graphics modes.
- [ ] Benchmark the final aircraft and squad against main in release, including CPU update, GPU, draw calls and frame pacing. Offer a lower aircraft detail setting if the added geometry hurts performance.
- [ ] Repeat sandbox/bench_leaves.txt in release and on a dedicated GPU, including a moving camera at the distance thresholds. Keep Lucas's experimental offline tree separate.

## Interface
- [ ] Playtest the 3D inventory and armory with a mouse. Check rotation after selecting a rifle and inspect small supplies at low resolution. Compare F8 layouts while aiming and moving, check quick slots and transfers with a full pack, and try a distant stash in command view. See [the comparison plan](docs/UI_PLAN.md).
- [ ] Try the menus, the shop, the inventory and the editor by hand with a mouse. Only seen in headless captures.
- [ ] Final name and logo of the game for the main menu. It shows the code name.
- [x] The dash of the exosuit and the titles of HOLLOW STATION and THE VAULT are unified in `ui.rs` (`fix/sprint-1-stability-ui`).

## Graphics
- [ ] **Next-gen SOTA graphics overhaul — Phase 4** ([docs/GRAPHICS_ROADMAP.md](docs/GRAPHICS_ROADMAP.md)): Phases 0–2 (`v0.1.10`), Phase 3A (`v0.1.16`: per-object velocity vectors, Hi-Z GPU culling UI/validation, SRS tiled lighting, LTC area lights, froxel volumetric spotlights), and Phase 3B (`v0.1.17`: compute SDF World GI + Rough SSR + local env probes, JONSWAP/TMA FFT ocean + Jacobian/shoreline foam + RGB caustics, POM self-shadowing, smoke shadows, grass collision, RAM-cached octahedral impostors, projected decals, depth-colliding GPU particles, `WTX2` BC7/BC5 1K–2K) are complete; remaining: Phase 4 (`OVERDRIVE` 8K/CSM/ReSTIR, planar water, FFT bloom, Bokeh DOF).
- [x] Publish `wiel-engine` `feat/nextgen-graphics` as `v0.1.10` (PR #48) and update `tag` in `Cargo.toml`.
- [ ] Try the presets by hand and on a dedicated GPU. Only an Intel UHD 620 was measured.
- [x] Velocity of each object, for TAA and motion blur (`wiel-engine v0.1.16`, `feat/graphics-phase3a`).

## C17 / C++ / ISPC Native Kernels Plan (2026-12-26)
- [ ] **Master Priority Plan** ([docs/C_KERNELS_PLAN.md](docs/C_KERNELS_PLAN.md)): feature `c-kernels` (on by default) using coarse-grained `#[repr(C)]` SoA batch FFI with live Rust vs C17 A/B toggles; keep tactical AI (`squad.rs`, `wits.rs`, `stalker.rs`, `entry.rs`), maps, editor, and UI **100% in Rust**.
- [ ] **Engine Graphics Priorities (`wiel-engine`)**:
  - [ ] **P1 — Texture Compression & Native GPU Upload (`src/textures.rs`)**: integrate C++/ISPC (`ispc_texcomp` / `bc7enc_rdo` / `basis_universal`) for Phase 3 1K–2K BC7/BC5 bakes and upload BC3/BC7 natively to GPU (stop CPU decode-to-RGBA8 wasting 4× bandwidth on Intel UHD 620).
  - [ ] **P2 — Masked Software Occlusion Culling (`src/occlusion.rs`)**: replace 96×54 scalar `CPU Assist` with C++ AVX2 (`Intel MaskedOcclusionCulling`) or ISPC 8×4 tile rasterizer for iGPUs (alongside Two-Pass Hi-Z in WGSL for modern GPUs).
  - [ ] **P5 — Geometry / Cluster LOD (`src/mesh/optimize.rs`)**: extend existing C++ `meshoptimizer` FFI with `clusterlod.h` Continuous Cluster LOD + quantized vertices.
- [ ] **Game Kernels (`wiel-rts`)**:
  - [x] **Phase 0**: Record `--release` baselines (`lab_cost`, new `water_lab_cost`, new `crowd_cost`) and wire `build.rs` (`cc`) + `csrc/wiel_kernels.h`.
  - [x] **P4 / Phases 1–2 — C17 Physics & Water in `PHYSICS LAB` & `WATER LAB`**: 2.8× to 6.3× faster than Rust, pyramids that move 0.16 cm, same tests on both backends ([results](docs/C_KERNELS_PLAN.md)). `M` or `lab backend rust|c17` switches.
  - [x] **Benchmark with 500 and 2,000 hostiles (`stage5_profile`, `perf/c-kernels-500-2000`)**: measured all Stage 5 candidates on `wiel_physics v0.1.30` (`--profile iter`): crowd separation is already C17 AVX2 (`0.54 ms` at 500, `2.32–2.87 ms` at 2,000); particles (`0.002–0.004 ms`), 16 rolling/colliding vehicles (`0.06–0.09 ms`), and 5 Hz building fire (`~0.20 ms/frame` @ 60 Hz, firebreak AABBs pre-filtered in Rust) do not justify C kernels. Replaced `VecDeque` + divisions in `Nav::flood` with a flat packed `Vec<u32>` queue; clean A B B A timing of `Nav::flood` on an idle PC remains to decide if it ever needs a C17 kernel in `wiel_engine`. Line of sight stays in Rust.
  - [ ] 🟡 **Left of P4**: 2,400 balls in one heap take 4.3 ms (goal: 3); real inertia of flat boxes and box against box; `trace` over the BVH4.
  - [ ] **P3 & P6 / Phase 3 — Batched BVH4 LOS/Ballistics & Spatial Crowd AI**: C17/ISPC static BVH4 batched LOS/ballistics (`senses.rs`, `ballistics.rs`, `cover.rs`), fused 2D CSR SIMD crowd separation + pack-count + heavy-shield sweep (`zombie.rs`, Phase 3.3 >2,000 hostiles, benchmarked vs Rust `pulp`/`wide`), bit-packed BFS/HPA\* flow-field kernel (`nav.rs`), and AI LOD (>45 m).

## Agent-First 3D & Animation Studio (`wiel-studio`) & `MODEL SHOWCASE` Map (2026-12-27)
- [x] **Master Architecture & SOTA Plan** ([docs/AGENT_3D_STUDIO_PLAN.md](docs/AGENT_3D_STUDIO_PLAN.md)): the plan that M0 to M5 follow.
- [x] **M0 + M1 + M2 Rust Core + M3 + M4 Core + Colab Pro GPU Bridge (`feat/wiel-studio-m0`)**: added `MapId::ModelShowcase` (`MODEL SHOWCASE`, 8 dedicated bays + central 5×5 m turntable + south procedural comparison bay + live `.glb` mtime hot-reload via `Renderer::set_meshes`), added `3D STUDIO` menu button (`src/game/menu.rs`, `src/game/studio_launch.rs`), and built standalone workspace crate `crates/wiel_studio/` (`doctor` with Colab Pro CLI check, `docs ls|find|cat|schema`, `asset_ir.schema.json` with `schemars 1.0`, stdio JSON-RPC 2.0 server `rpc`, native MCP stdio server `mcp`, `init`/`build`/`inspect`/`preset`/`rig-hard-surface`/`bake`/`animate`/`export-chr`/`project-texture`/`sidecar-status`, smooth curved geometry engine `geom.rs` (`ParametricLathe`/`ParametricLoft`/`ParametricCapsule`), pure-Rust BSP CSG booleans & Loop subdivision (`mesh_ops.rs`), native `gltf-json` `.glb` packer with `TEXCOORD_0` UVs, embedded PNG `baseColorTexture`, and glTF 2.0 `animations` channels, headless `wgpu` 6-view `validate_and_render` with all 5 diagnostic modes + textured sampling + two-pass Fresnel transmissive glass + fallback smooth normals, WGSL compute Layered PBR Material Graph baker, pure-Rust reference photo texture & vertex-color projector (`texture.rs`), lazy Python/CUDA sidecar + Google Colab Pro remote GPU runner (`sidecar/colab_neural_runner.py`, verified live on T4 with `VAST-AI/TripoSG` + `project-texture` on `.357 Magnum` in `assets/studio/revolver.glb`), Universal Declarative Motion DSL, C17 XPBD soft-tissue kernel `csrc/soft_tissue.c` (`wk_soft_step`), 13-bone `wiel-engine` `.chr` retargeter (`chr.rs`), standalone `crates/wiel_studio/README.md`, and interactive `eframe`/`egui` + `wgpu` window with live inline 6-view GPU preview & Wear/Dirt/Damage/Wetness sliders).
- [x] **M0–M5 Completion (`feat/wiel-studio-m5` + `wiel-engine` `feat/pbr-glass-skin`)**:
  - Pure-Rust 0-VRAM manifold mesh repairer (`wiel_studio repair` + `project-texture --repair`, JSON-RPC `asset.repair`, MCP `studio_repair`) welding duplicate vertices, collapsing degenerate slivers without opening holes, resolving non-manifold edges, capping boundary loops, orienting outward normals (`>= 0.98`), and grounding to `Y = 0` while preserving meter scale & embedded textures (`assets/studio/revolver.glb` now passes `validate-and-render --mode all` with `non_manifold_edges: 0`, `boundary_edges: 0`, `degenerate_triangles: 0`, `outward_normals_ratio: 0.9977`, `grounded_y0: true`).
  - Generic `wiel-engine` M5 PBR asset pipeline (`src/pbr_asset.rs`, `src/shaders/pbr_asset.wgsl`): UV-textured PBR (`baseColorTexture`, optional `normalTexture` & ORM via embedded PNG), two-pass `KHR_materials_transmission` + IOR Schlick Fresnel glass, and glTF 2.0 skinning + keyframe animation channels (`Renderer::set_pbr_asset`, `Renderer::submit_pbr_asset`), wired into `MODEL SHOWCASE` (`src/game/model_showcase.rs`) with zero Cargo dependency on `wiel_studio`.
  - Extended `crates/wiel_studio/sidecar/colab_neural_runner.py` with `--texture-360` multi-view neural texturing (`TRELLIS.2-4B` on L4 24 GB / `MV-Adapter` on T4 16 GB).
- [x] **Publish `wiel-engine` `v0.1.13` (PR #63)** and pin `tag = "v0.1.13"` in `Cargo.toml` (clean `Cargo.lock` pointing to GitHub).
- [x] **Sculptor on the CPU (`wiel_studio sculpt`, branch `feat/studio-models`)**: taxi, ambulance, marine and police officer in `MODEL LAB`, beside those of Blender ([tools/studio-models](tools/studio-models/README.md)).
  - [ ] The author compares both and says which ones stay. The replaced ones can then leave the executable: each person takes 8.4 MB of textures.
- [ ] **Standalone Repo Extraction**: optionally extract `crates/wiel_studio/` into its own Git repository (`git subtree split`).

## Memory & VRAM Optimization Plan (2026-12-27)
- [x] **Master Memory & VRAM Plan** ([docs/MEMORY_AND_VRAM_PLAN.md](docs/MEMORY_AND_VRAM_PLAN.md), with the results of M1 to M5). What is left:
  - [ ] Measure `gpucull on` in `BIG CITY` and `TOWN` on a dedicated GPU: on the UHD 620 it costs what it saves, so it is off.
  - [ ] Meshes (94 MB) and characters (66 MB) are now the largest things on the GPU, far over the material textures (13 MB): load only the meshes of the open map, or the characters that it uses.
  - [ ] The textures of the models with their own materials (`PbrAssetData`) go to the GPU in RGBA8 and without mips: BC7 with `wiel_engine::bc7` would take a quarter.
  - [ ] Make an HD pack of 1024 in `WTX2` from the scans. The packer has only been tried with made-up images.
  - [ ] Try a real PC of 8 GB (the paths for little memory were only forced), DX12, and a soak of 10 minutes of combat.
  - [ ] The first start compresses the textures for some seconds: see whether it needs a notice.

## MODEL LAB: what is left (2026-12-27)
- [x] Police officer, taxi, ambulance, fire engine, house, tyrannosaurus and our own alien, with doors that open and glass that breaks (branch `feat/real-models`).
- [x] `wiel-engine` 0.1.12 (`MAT_GLASS`) published and pinned.
- [ ] Use the new taxi, ambulance and fire engine in the traffic of `BIG CITY` (they need far versions), and the house in its streets.
- [ ] Doors and glass of the kits on other maps, for the squad and the hostiles, and driving the kits.
- [ ] Cost of `MODEL LAB` in `--release` with the kits on the UHD 620.
- [x] Models by Blender scripts (AK-47, police car, human figure, golem, replica of the marine) and their map, with movements of our own.
- [ ] Replica of the marine: narrower shoulders with the arms down, and a face with more detail.
- [ ] If the author likes them: use the replica as an outfit, the AK-47 as a weapon of the shop, the car in the traffic, and the golem as the giant of section 17 of [docs/GAMEPLAY_SYSTEMS_PLAN.md](docs/GAMEPLAY_SYSTEMS_PLAN.md). The car and the AK need a cheaper model first.

## Realistic animation and models (2026-12-27)
- [x] Steps A1 to A5: meter, planted feet, 16 free clips, clips in the game and the comparison in ANIMATION LAB.
- [ ] **Author**: look at the clips against the formulas (`B` in ANIMATION LAB, `clips on|off`) and say whether A6 goes on.
- [ ] Name 100STYLE (Ian Mason, Sebastian Starke, Taku Komura, CC BY 4.0) in the credits of the game: there is no credits page yet.
- [ ] Clips fast enough for crouching, going back, going sideways and sprinting: the free ones are not.
- [ ] A turn of 90 degrees in one frame still moves the knees too fast. The same synthetic stress test fell from 1619 to 1023 degrees/s at its worst frame; the in-game corner fell from 1114 to 1057 (limit 714), with no extra contact slip. The remaining knee/toe/snap violations and the existing sprint snap remain in the motion meter.
- [x] Give civilians, crowd, crew, garrison, beach walkers, guests, Normandy troops and hostile riflemen the common foot and transition memory. The synthetic civilian stop went from 32.28 to 0.17 mm of supported-foot slip per frame; body scale is respected.
- [x] Track the exact previous GPU creature pose (infected, xenomorph and beast rigs) for temporal rendering rather than reconstructing it from an assumed phase rate.
- [ ] Review locomotion in motion on the author's Windows GPU and measure a large crowd; specialty poses and scripted cinematics were not reauthored.
- [ ] **Motion clips** ([docs/ANIMATION_AND_MODELS_PLAN.md](docs/ANIMATION_AND_MODELS_PLAN.md), part A; [research](docs/ANIMATION_AND_MODELS_RESEARCH.md)): meter of foot sliding, feet planted with IK, free clips of Rocketbox and 100STYLE, reader of clips, and then clips taken from our own video.
- [ ] **Models by an agent** (part B): Blender to model and bake, vgpu to look and measure, LODs by error in pixels, and a test of UV and normal map before touching the engine.
- [ ] 🟡 **Decisions of the author**: GPU account and who is filmed; whether the game will be sold, which decides which tools may be used.

## Try vgpu, by Vercel (2026-12-27)
- [x] **Evaluated [vgpu](https://vgpu.sh)** ([docs/VGPU.md](docs/VGPU.md)): decision is to **not adopt `vgpu`** and replace `tools/vgpu-lab/` with our native Rust `wgpu` headless renderer in `wiel-studio`, keeping only its agent-DX patterns (`doctor`, offline CLI docs, diagnostic render modes, MCP).

## Expanded Sandbox Physics, Perks, Weapon Customization & Fire Plan (2026-12-27)
- [ ] **Master Gameplay & Physics Expansion Plan** ([docs/GAMEPLAY_SYSTEMS_PLAN.md](docs/GAMEPLAY_SYSTEMS_PLAN.md)) & **Universal World Rules** ([docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md](docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md)):
  - [ ] 🔴 **Universal World Rules rollout** ([docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md](docs/WORLD_DESTRUCTION_PHYSICS_AND_STREAMING_RULES.md)): all buildings destructible with playable interiors and structural collapse (including tank/heavy-vehicle kinetic wall breaching), indoor/outdoor portal culling (windows, doors & broken wall holes), progressive LOD/octahedral impostors & draw distance, sequential chunk streaming for large maps, universal explosion craters on all maps, and global `PHYSICS LAB` physics (`physics: off | light | full` with proximity wake bubbles).
  - [ ] **`PHYSICS LAB` by stations, about 400×400 m** (section 15): panels with `START`, `CLEAN` and `RESET` in each one, nothing starts by itself. Crashes, running over, explosions among living units, helicopters with soldiers or a container on ropes, shooting down with missiles, crash landing, glass tank that floods, crushing, types of ground, houses, doors and fences, craters, strength and fire.
  - [ ] **Five zones of the lab** (section 1, now stations of the bigger lab): gravity/pyramids, destructible 2-storey house/bunker, ragdoll range, Half-Life prop-stacking/climbing course, and fire/trees yard.
  - [x] **Yard of 400 × 400 m with desks** (`lab/stations.rs`): pyramids, ramp, orbits, rain, crash and crushing. Left: play it by hand; a sky and a strip for aircraft come with them.
  - [x] **C17 ragdolls in `PHYSICS LAB`** (`ragdoll.rs`, station RAGDOLLS): 13 points, they settle and freeze, and a blast or a bullet wakes them.
  - [x] **Ragdolls on the maps** (`limp.rs`): infected, soldiers, civilians and passersby, 24 moving in PHOTOREAL and 8 in TOASTER, dragging, floors and stairs of `TOWN`, and the shoulders of each textured character.
  - [ ] 🟢 **What is left of the ragdolls**: play them by hand; creatures with another skeleton (xenos, beasts, machines and androids) keep their own death, and so do the player and swimmers; the wounded keep their pose for the medics; they do not float, moving vehicles do not push them, they give no velocity to the TAA of the advanced renderer (`submit_moving`), and they do not wake if what holds them goes away. Blasts still only scare the passersby of `BIG CITY`.
  - [ ] **Vehicle Physics** (section 9 of the plan; `vehicles/wheels.rs`, `Game::run_over`): crashes by mass and speed (the heavy one pushes, throws or crushes the light one), dents and wrecks, street objects that break or fall, people run over who fly as ragdolls without always dying and get up, bicycle and train.
  - [ ] **The squad lifts, carries, drags, stacks and throws on orders**, and the player drags heavy things and not only bodies (section 10).
  - [ ] **`TOWN` with physics on** (`map townphysics`): buildings that are destroyed and collapse, fires that spread from house to house, crashes, ragdolls and craters, with a switch `off`, `light` or `full` for each map (section 16).
  - [ ] **Aircraft** that crash against each other and against buildings, run over or crush who is under them, are shot down and slide along the ground; ropes for soldiers and loads (section 11).
  - [ ] **Giants in the lab, asleep until their button**: squid whose tentacles grab and throw, and golems that fight, throw, fall and crush (section 17).
  - [ ] **Craters** of explosions and crashes; doors by material (a metal one is only knocked down whole) and fences that break or bend (section 12).
  - [ ] **Types of ground**: ice, mud, sand, earth, grass, snow and water to the waist, for people, vehicles and objects (section 13).
  - [ ] **Swimming, floating and drowning** for living units and bodies (section 14).
  - [ ] **Modular Building Destruction & Collapse**: subdivided `Piece` panels, C17 BFS support graph, 64–128 physical debris pool, single-mesh `GeometryArena` update, BVH4 `active_mask` sync with `ballistics.rs`/`senses.rs`/`cover.rs`/`nav.rs`.
  - [x] **Object grabbing, charged throws and climbing on stacks** (`haul.rs`, `world/loose.rs`, station GRAB of `PHYSICS LAB`): crates, drums, furniture and small things by weight; a click tosses and holding the button throws; hard things hurt and soft ones hardly; blows make noise; nobody lifts what they stand on.
  - [ ] 🟢 **What is left of grabbing**: play it by hand; what is held is not pushed by a spring nor falls when it gets stuck; thrown things do not break, and do not meet the balls, crates and ragdolls of the lab; weapons on the ground are still taken as loot; strength does not change with the player yet (milestone 4).
  - [ ] **Per-Unit Kill Counter, XP Levels & Shop-Gated Perks** (`perks.rs`, `shop.rs`, `allies.rs`): individual `kills`/`xp`/`level` per unit (player + every squadmate), perks & high-tier items bought with Gold and gated by XP level.
  - [ ] **Modular Weapon & Attachment Customization** (`attachments.rs`, `models/firearms.rs`, `shop.rs`): live attach/detach sockets for optics/sights, muzzle/suppressor, side rail (laser sight, weapon flashlight), stock, foregrip/bipod, and magazines with real stat & stealth-noise modifiers.
  - [ ] **Fire Propagation & Material Consumption** (`fire.rs`, `hazards.rs`): wind-driven spread with BVH4 stone firebreaks, progressive charring & collapse of wood/fuel/trees, and water/rain extinction.

## Combat playtesting
- [ ] Playtest the Enemy AI Phase A + B upgrades (fixed `goes_over` frontal climb bypass, LOS-occluded `TacticalGrid`, dual-side `prey_flank`/`prey_flank_r` pincer fields, HL2 attack/flank slots, 8-dir Context Steering in `steering.rs`, real `FlankCommit` + near-miss dodges + healthy alien cover-hopping + global burrow telegraphs) by hand on `LV-426`, `EARTH OUTPOST`, `PROVING STATION`, and `SNOW TOWN`.
- [ ] Next AI phases: Friendly Squad AI Phases C & D (cover stillness, follow modes, bidirectional enemy-fire `TacticalGrid`, roles/formations, priority radio queue & tactical overlays).
- [ ] Check the feel of rifle tracking, movement, corner peeks and alternating fire on EARTH OUTPOST and crowded maps with a keyboard and mouse.

## Omaha Beach
- [x] Use the stationary Sherman as cover for squad orders and landing waves. Check the rotated hull against infantry shots and release the cover when the tank moves.

## Completed
- [x] **Blood/acid gore overhaul, upgraded Plasma & explosion VFX, and W40k Melta Gun** (`models/gore.rs`, `models/heavy.rs`, `effects.rs`, `gore.rs`, `munitions.rs`, `weapons.rs`, `zombie.rs`, `shop.rs`, `sound.rs`, `mod.rs`): glossy velocity-stretched `BloodDrop`/`AcidDrop` fluid streaks, species-distinct `BloodKind` (`Human`/`Zombie`/`AlienAcid`/`MachineOil`) with volumetric blood mist, glowing alien acid steam/lights/pools, clean blackbody explosion fireballs, multi-layered Plasma Rifle bolts & ion detonations, and the new W40k-inspired `MELTA GUN` with piercing superheated thermal beam & 2x Melta Range rule.
- [x] Combat pacing, infected crowd steering, alien flanks, fire rules, covering fire and intermediate shelter on ground orders. See [CONTROLS.md](CONTROLS.md) and [docs/TACTICS.md](docs/TACTICS.md).
- [x] **Graphics settings** (`graphics.rs`, `Esc` → `GRAPHICS`): seven presets, thirty settings, live GPU time and a saved file. See [docs/GRAPHICS.md](docs/GRAPHICS.md).
- [x] **Environment** (`harm.rs`, `hazards.rs`, `gore.rs`, `zombie/climb.rs`, `gadgets.rs`, map PROVING GROUND): surfaces and conditions, drums by color, torn bodies, crawling, climbing aliens, heaps of infected, C4, incendiary and gas charges, claymores and sentry guns. See [docs/ENVIRONMENT.md](docs/ENVIRONMENT.md).
- [x] **Combat AI overhaul** (`dodge.rs`, `pounce.rs`, `cocoon.rs`, `squad/arsenal.rs`, `squad.rs`, `zombie.rs`, `soldier.rs`, `shaders/anim_*.wgsl`): contact cover and melee abandonment, lateral combat dodges, zig-zag approach, xenomorph climbing up to 3 m, pounce-and-pin attacks, hide-and-ambush, heavy meat-shielding, pack regrouping and pincer flanking, corpse feasting, downed-marine rescue, marine abduction and alien cocooning with hatching eggs, autonomous weapon switching/scavenging/ammo sharing, and procedural/shader combat poses. See [docs/TACTICS.md](docs/TACTICS.md) and [docs/ENEMIES.md](docs/ENEMIES.md).
- [x] **New map editor** (`editor/ui.rs`, `panel.rs`, `pointer.rs`, `custom/dials.rs`, `custom/rules.rs`): bar and tabs, selection of several things, copy and paste, search, trying the map with `F5`, roads, structures, nests, equipment of each unit, own waves with bosses, missions, export and import.
- [x] **Optional HD Texture Pack (OFF by default)** (`textures.rs`, `tools/textures/`, `assets/textures/hd_pack.wtx`, `docs/TEXTURES.md`): 18 CC0 PBR material layers (512x512 BC3-packed `WTX1`), toggleable live via `Esc` → `TEXTURES: DEFAULT (PROCEDURAL)` / `HD PACK (CC0)`, sandbox `textures default|hd`, and `--hd-textures`. Uses `wiel_engine` `v0.1.7` (`Renderer::set_texture_pack`).
- [x] **Soundscape and music**. Embedded original music, spoken radio, civilian and scientist dialogue, colony warnings, alarms, creature variations, weapon and surface cues. See the audio section in [LASTCONTEXT.md](LASTCONTEXT.md).
- [x] **Wiel Engine v0.1.6**: window rooms (#17) and the leaves and sky of PHOTOREAL (#27), tagged on `6cfaa5a` and pinned in `Cargo.toml`.
- [x] **AI hip-fire vs ADS, FPS weapon realism and RTS command upgrades** (`allies.rs`, `squad.rs`, `soldier.rs`, `weapons.rs`, `player.rs`, `zombie.rs`, `effects.rs`, `mod.rs`): uncontrolled soldiers (allied squad, command-view player, enemy riflemen) now aim down sights only while stationary or walking (capped at `gait::WALK`) with higher accuracy and headshot chance, and hip-fire on the run or at close range with distinct 3rd-person weapon pose (`SoldierPose::sights`); FPS fire modes (Auto/Burst/Semi), per-weapon recoil and elastic pitch recovery, ADS sway + hold breath (`Shift`), tactical and shell-by-shell shotgun reloads, distance falloff, shell casings, real spread crosshair, directional damage indicator, enemy suppression, explosive barrels, and Command-view (`V`) focus fire, queued waypoints (`Shift`+RMB), Attack-Move (`Alt`+RMB), control groups (`Ctrl+1..5` / `1..5`), posture/ROE toggles (`T`/`R`), and clickable squad roster strip.
- [x] **Loadout `Q` quick-select, armor, male/female units, welding/repair/barricades, RTS engineering orders, interactive NPCs & `PROVING STATION`** (`quickslot.rs`, `barriers.rs`, `engineer.rs`, `npc.rs`, `world/station_test.rs`, `docs/VOICES.md`): configurable weapon/grenade/tool slots and armor in `I`, hold/tap `Q` selector, mixed-gender squads (`MarineF`/`OfficerF`/`MedicF`), weldable & destructible sci-fi doors, wooden door/window barricading with hammer & planks, vehicle/structure repair, RTS squad engineering orders, interactive NPC dialogue & recruitment, and `map station` test map.
- [x] **S.W.A.T. tactics and HOSPITAL SIEGE** (`gait.rs`, `leap.rs`, `lean.rs`, `entry.rs`, `siege.rs`): walk, run and sprint with breath, jumps, climbs and grenades on both sides, leaning, entries by sectors, giving ground to creatures, and a map to try it all.
- [x] **Lifting and rescue** (`haul.rs`, `medevac.rs`, `allies/rescue.rs`, `world/loose.rs`, `zombie/bodies.rs`): crates, drums and bodies lifted and thrown by weight, wounded dragged or carried by the player and the squad, medical vehicles, defibrillator and adrenaline.
- [x] **Tactics** (`cover.rs`, `senses.rs`, `squad.rs`, `tactics.rs`): cover from the objects of the map, sight and hearing by unit and weapon, stealth (`U`), squad AI with turns to move and radio, and postures that raise precision and damage. See [docs/TACTICS.md](docs/TACTICS.md).
- [x] **Enemies** (`senses.rs`, `stalker.rs`, `infection.rs`): senses regulated from the menu, corner of the eye, sneak attacks, a stalker with a director and an infection by bites. See [docs/ENEMIES.md](docs/ENEMIES.md).
- [x] **Inventory** (`items.rs`, `loot.rs`, `bag.rs`, `I`): backpacks with weight and space for every unit, magazines, jerry cans, things on the ground and bodies to search.
- [x] **Buildings of BIG CITY** (`highrise.rs`, `world/bigcity/inside.rs`, `models/rooms.rs`): soldiers on the flat roofs, insides made from a seed only while the player is there, stairs, lifts and doors to the roof.
- [x] **Windows with rooms** (`models/panes.rs`): the game marks the glass. They show since Wiel Engine v0.1.6.
- [x] **Maps made in the editor** (`Esc` → `MY MAPS`, `custom.rs`, `workshop.rs`): four sizes, relief, ground textures, water, sky, light, weather, seasons, wind, lightning, units, fires and lamps, saved in `maps/custom1.txt` to `custom8.txt`.
- [x] Enable CPU Assist on every map and both labs with static geometry support in Wiel Engine v0.1.5.
- [x] Measure CPU Assist on two moving routes with active simulation. Reduce duplicate wall projection and sphere tests in the engine. See [live results](docs/CPU_ASSIST.md).
- [x] **Experimental CPU Assist** in both BIG CITY variants with Wiel Engine v0.1.4. The standard build includes the menu and console controls. OFF by default.
- [x] **Top 1% Optimization Plan (Phases 1, 2, 3.1 and 3.2)**: early-out PCF, opaque pass, `u16` indices, 20B `Vertex`, shadow culling, CSR grid, SoA `ZombieManager`, GPU animation, native build with `lto = "fat"`.
- [x] **Pause Menu + Dual Graphics Mode + Time of Day** (`TOASTER` / `PHOTOREAL`, `DAY` / `SUNSET` / `NIGHT`).
- [x] **FPS (`C`), 5 weapons, economy, allied squad and shop (`B` / `Tab`)**.
- [x] **LV-426 Alien Hive map** (`world.rs`): its own basalt terrain, hive spires, eggs, resin walls, landed dropship with supplies.
- [x] **Xenomorphs** (`mesh.rs`, `xeno*.wgsl`, `zombie.rs`): Drone, bipedal Warrior, quadruped Runner and Praetorian; GPU-animated tail; emissive green acid blood.
- [x] **Dropship cinematic** (`cinematic.rs`): approach, VTOL turn, landing with dust and flames, ramp and deployment of 4 marines (`SPACE` skips).
- [x] **RTS control of the squad**: `CTRL`+click/drag selects, right click moves, `F1` all, `F2` none, `G` regroup.
- [x] **Map selector in the `Esc` menu** and `lv426` argument to start directly in the hive.
- [x] **PHOTOREAL fixed**: mipmaps + LOD by derivatives (no moiré), object-space UVs (they do not "swim"), `MAT_PLAIN` material, burlap on sandbags, organic resin on hive/chitin.
- [x] **New models**: soldier (helmet with goggles/NVG, face, MOLLE vest, radio, knee pads, boots) and a separate mesh per weapon (pistol, SMG, rifle, flamethrower, M249).
- [x] **Improved EARTH map**: ruined farms, watchtower, burnt-out truck, fuel depot, wire fences.
- [x] **Sandbox for agents** (`console.rs`): scripts, stdin, PNG captures from the GPU, `stats`, `bench`, `--novsync`.
- [x] **perf(gpu)**: terrain last (early-Z) + PCF with early-out in all shaders. UHD 620: LV-426 PHOTOREAL 41.4 → 65.9 FPS.
- [x] **Remote repository** connected: `https://github.com/agustindiazcano/wiel-engine`.
- [x] **Complete visual remodel**: marines with elbows and knees (IK), 5 weapons, zombies, xenomorphs, props of both maps, dropship, 15 PBR materials at 512x512, procedural sky, grass with wind, baked AO and LOD.
- [x] **Optimization Phase 4** (`docs/PERFORMANCE_ARCHITECTURE.md`): geometry arena, LOD by on-screen error, cached static shadows, 56 B instances, bilinear PCF, HUD in the last pass, `StagingBelt`, a single grid build per tick.
- [x] **glTF model pipeline** (`tools/models`, `assets/models`, `mesh/assets.rs`): marine, infected, stalker, barrel, crate, sandbags, brood pod and rock, plus STL exports and CI. Weapons stay procedural and are not exported.
- [x] **Tactical police officer** (`mesh/officer.rs`): 83k triangles, the player's default outfit (`Outfit::Officer`); the squad remains marines.
- [x] **The officer's black carbine** (`mesh/carbine.rs`): replaces the rifle only with `Outfit::Officer`; same anchors as `weapons::rifle`. Grip, trigger guard and stock remade with `mesh/plate.rs`; `MAT_MOLDED` and `MAT_ANODIZED` finishes.
- [x] **Textured marine and officer** (`characters.rs`, `tools/characters/convert.py`): Microsoft Rocketbox avatars (MIT) with skinning, 2048 BC1 color, 1024 BC3 normals and roughness, 3 LODs and first-person arms. They replace the procedural ones, which stay as a fallback.
- [x] **`MAT_GLOW` material + 12 point lights** in `common.wgsl`, shared by all the color pipelines.
- [x] **GPU beast pipeline** (`anim_beast.wgsl`): theropods, squid, android, juggernaut, sentinel and walker with LOD and shadow per species.
- [x] **NEON SQUARE map** (`map city`): Times Square style crossing at night, animated signs, police cars and ambulances with sirens that light up the street, raptors, rex and land squids in addition to zombies.
- [x] **BLACKSTORM FRONT map** (`map blackstorm`): 22 s cinematic of Operation Blackstorm (bombers seed the cloud, solar blackout, lightning), permanent storm and waves of machines that evolve: androids, war frames, sentinels, siege walkers. Tour in `sandbox/blackstorm_tour.txt`.
- [x] **Integration of all the branches** (PRs #1 to #6 and benchmarks): glTF/textured base; from `art/industrial-horror` came maps, beasts, lights and headless mode, not its patrol, weapon and enemy models.
- [x] **Measurement on the UHD 620** of the four maps with 300 hostiles (`sandbox/bench.txt`, `sandbox/bench_new_maps.txt`); table in `LASTCONTEXT.md`.
- [x] **Frame pacing**: stable simulation step (`frame_clock.rs`), a single BRDF for flashlight and muzzle flash, and per-pass GPU instrumentation.
- [x] **Even frame delivery**: the CPU runs at most one frame ahead of the GPU and takes the image before reading input (`Renderer::acquire`), window title once per second, thread priority (`os.rs`). GPU-limited PHOTOREAL: p99 from ~41 to ~24 ms at the same FPS.
- [x] **Shadow map copy**: measured (0.4 to 0.5 ms) and replaced by a draw (`shadow_restore.wgsl`), with an identical image.
- [x] **Uniform patches**: decided by the author on 2026-12-22, the marine's US flag and the officer's `S.W.A.T.` stay.
- [x] **Sound** (`engine/audio.rs`, `game/sound.rs`): 27 effects and 7 ambiences synthesized at startup, custom 32-voice mixer, volume in `Esc` and `--mute`. Mixing costs 2 to 5% of one core, with no measurable effect on FPS.
- [x] **Combat** (`game/ballistics.rs`): 3D bullets with head (x2.5), torso and legs (x0.55), sights with the right button in first person, recoil, spread and bursts from allies.
- [x] **Compass and motion detector** (`game/hud.rs`) with enemies and allies.
- [x] **Soldiers by specialty** (`game/allies.rs`): rifle, SMG, heavy machine gun and a medic who looks for, heals and revives the wounded; bought in the shop.
- [x] **Drones** (`game/drones.rs`): gun and missile drones that follow you and can be bought.
- [x] **100% RTS command view** (`V`): the player can also be selected and receives orders.
- [x] **Pathfinding** (`game/nav.rs`): flow fields shared by allies, civilians and hordes.
- [x] **LV-2 REFINERY** (`map lv2`, starting map when the game opens without arguments): mothership → colony → refinery cinematic (`game/arrival.rs`), warehouse with containers, 30 civilians and contamination alert (`game/civilians.rs`).
- [x] **NEON SQUARE enlarged**: bigger city, buildings and vehicles; 16 soldiers arrive in two helicopters that land (`game/insertion.rs`).
- [x] **OPEN SEA** (`map carrier`): aircraft carrier without enemies, flyable aircraft and a drivable boat with the squad on board (`game/vehicles.rs`).
- [x] **OPEN SEA enlarged**: 280 m carrier, three islands, transparent water, Little Bird, V-22 and a Black Hawk; vehicles are selected and receive orders in command mode (`V`).
- [x] **LOST VALLEY** (`map jungle`): jungle with a river, temple, packs of raptors and rex.
- [x] **ANTARCTICA** (`map antarctica`): polar station, frozen lake, infected and squids.
- [x] **Engine and game in separate packages**: `wiel_engine` library and `game/` (`wiel_rts`), with a minimal example in `examples/hello.rs`.
- [x] **FORTRESS ISLAND** (`map fortress`): night assault with a 182 s cinematic, vertical takeoff fighters, anti-aircraft guns, V-22s, hovercraft, AC-130, first-person shots and paratroopers.
- [x] **Engine v0.1.2**: depth prepass in PHOTOREAL.
- [x] **Map editor** (`game/editor.rs`, `Esc` → `MAP EDITOR`): add, move, turn, scale, copy and delete objects, undo and save in `maps/`.
- [x] **PHYSICS LAB** (`game/lab.rs`, `Esc` → `LABS`): experimental solver in Rust with pyramids, explosions, ramp and orbits. The rest of the game does not use it.
- [x] **WATER LAB** (`game/lab/water.rs`, `Esc` → `LABS`): waves, current, whirlpool and buoyancy by density. `L` switches between the standard formulas and the author's (`area` and `sapito`).
- [x] **WALL STREET** (`map wallstreet`): Manhattan crossing with a sandbag fort, checkpoint, abandoned traffic and infected. 35 new models, 22 of them also in the editor's palette (`STREET`, `ARMY`, `DEFENSE`).
- [x] **Combat and movement**: jump, crouch, prone, view up to the sky, shotgun, grenade launcher, missile launcher, hand grenade and melee (player and squad). Controls in `CONTROLS.md`.
- [x] **Soldiers reload** (squad and enemies with rifles), **revolver and sniper rifle** with two zooms, and **stances in the command view** (`X`, `Z`, double right click to run).
- [x] **Gear** (`game/gear.rs`): flashlight for each unit (`L`), night and thermal goggles for sale (`N`) and full-screen bodycam of soldiers, vehicles and drones (`P`).
- [x] **Wheeled vehicles** (`game/vehicles/wheels.rs`): drive any parked car, truck, bus or motorcycle; fuel tank that does not go down for now (`BURN`). Motorcycles on BIG CITY.
- [x] **Climbing** (`player.rs`, `world/hull.rs`): holding `Space` climbs onto crates and vehicles, which carry whoever is on top.
- [x] **BIG CITY traffic and pedestrians** (`traffic.rs`, `crowd.rs`): 30 cars and motorcycles and 36 people around the player; vehicles under orders brake and dodge.
- [x] **OMAHA BEACH** (`map dday`, `game/dday.rs`): D-Day with a 59 s cinematic, waves of boats, nests and cannons to silence, a platoon of 10, 13 weapons from 1944 and uniforms of both sides.
- [x] **TOWN** (`map town`, `world/town.rs`, `models/town.rs`, `nav/floors.rs`): town with 36 buildings you can enter, insides drawn only up close and in sight, squad on roofs and at windows, enemies that climb stairs, and drivable patrol car, school bus and bulldozer.
- [x] **Gatling, plasma, smart gun and combat visor** (`game/targeting.rs`): bought in the shop.
- [x] **RED MESA** (`map desert`): desert with a camp, abandoned town, helipad, waves and construction mode (`K`) with 16 structures, engineers and bulldozers.
- [x] **TERRAFORMATION** (`map terraformation`): planet with a colony, refinery, hive with seven chambers plus the queen's, five new creatures, builder androids, drivable rover and APC and two flyable dropships, and a cinematic with the big ship.
- [x] **Its own repository**, with the engine as a dependency pinned to a version.
- [x] **Everything in English**: in-game text and documentation translated; rule in `AGENTS.md`.
- [x] **HIVE WORLD map** (`map hiveworld`): big ship with an interior generated by seed, ten marines in its hangar, space flight and a procedural alien planet with a hive, rivers and fauna.
- [x] **Dropship from the inside** (`cabin.rs`): walk, sit and fly, with a ramp that closes before taking off. It works on every map with a flyable dropship.
- [x] **CHIMERA OUTBREAK map** (`map chimera`): landing of colonists and marines, an excavation that wakes up an organism, spores that turn people into hostiles, biomass, five brood sacs and a heart, and four new creatures that walk, fly or swim, plus worms that dig.
- [x] **Vehicles in pieces** (`models/chassis.rs`, `fleet.rs`, `tank.rs`): wheels that roll and steer, detailed bodies, hatchback, SUV and van, in PHOTOREAL near the camera. Two tanks that can be driven, with tracks that move and guns that go up and down.
- [x] **Models for the insides**: 33 pieces of furniture and goods, placed in the buildings of BIG CITY and TOWN instead of boxes, and in the editor.
- [x] **Food**: five kinds that recover stamina and some health, on the tables and tills of TOWN, in supplies and on the infected.

## Pending (Next Iteration)
- [ ] 🔴 **Environment to the author's taste**: try by hand PROVING GROUND, the damage of fire, poison and radiation, how often legs give way, and the prices.
- [ ] 🟢 **Drums in somebody's hands** stop having something inside until the map starts again.
- [ ] 🟢 **Climbing** does not work on TOWN, BIG CITY, HIVE WORLD nor the maps with construction.
- [ ] 🔴 **Combat AI overhaul to the author's taste**: try by hand the dodges, zig-zag, xenomorph climbing, pounce-and-pin, pack regrouping, corpse feasting, alien cocooning, squad weapon switching/scavenging/ammo sharing, and measure `sandbox/bench_combat_ai.txt`.
- [ ] 🟡 **Voices of the new radio calls**: `Pinned`, `NeedAmmo`, `HereAmmo`, `Resupplied`, `Abducted` and `Cocooned` only show their text (`RADIO` in `sound/bank.rs`).
- [ ] 🟢 **Close-quarters hostage body-shielding**: deferred from the combat AI overhaul.
- [ ] 🟡 **Nano Banana Pro overrides for alien/military layers** (`MAT_RESIN`, `MAT_CHITIN`, `MAT_CAMO`, `MAT_SKIN`, `MAT_MOLDED`): `gemini-nano-banana-3` returned HTTP 503 capacity errors; drop PNGs into `tools/textures/raw/banana/` and re-run `pack_textures.py` when available.
- [ ] 🔴 **Playtest `PROVING STATION` and new mechanics by hand**: `cargo check --all-targets` and 7 unit/integration tests pass; run `sandbox/station_test_tour.txt` and tune balance (armor mitigation, weld/barricade timings, NPC prices).
- [ ] 🔴 **Voices and dialogue scripts ([docs/VOICES.md](docs/VOICES.md))**: generate varied **female voices** and additional **male voices**, write expanded dialogue scripts/barks for **civilians, sci-fi crew, military, police/S.W.A.T., scientists and officers**, and create **sci-fi AI alarm / station PA voices** (containment breach, door welded/breached, biohazard, hull integrity).
- [ ] 🟡 **Additional female Rocketbox avatars**: `MarineF`, `OfficerF` and `MedicF` currently reuse `ScientistF` with uniform dyes; convert dedicated female tactical/marine avatars when available.
- [ ] 🔴 **HOSPITAL SIEGE to the author's taste**: try by hand the entries, the aim of the gunmen, the night light and the pace of the cinematic. The frame time of the map and of the new squad AI has not been measured.
- [ ] 🔴 **Missing models** ([docs/ASSETS.md](docs/ASSETS.md)): phases 0 to 2 and 4 are done (catalog, interiors, food, vehicles), and phase 5, weapons, except the attachments. Next: phase 3, temperate nature, which needs levels of detail for plants in the engine.
- [ ] 🟡 **Attachments of the weapons**: the models of the list (red dot, scope, suppressor, foregrip, bipod) need the author to decide first what each one changes (spread, zoom, noise, recoil), on which weapons, and how it is put on. Today they are part of the four detailed models.
- [ ] 🔴 **Smoke and stun grenades to the author's taste**: radius and time of the cloud (5 m, 16 s), and of the flash (9 m, up to 5 s); they start as one of each and come with the waves. The shop does not sell them yet.
- [ ] 🔴 **Tanks to the author's taste**: try by hand their speed, the time between shells (5 s the battle tank, 4 s the one of 1944) and their damage (260 in 4.2 m and 170 in 3.4 m). They are in `MY MAPS` and in the editor, and the one of 1944 waits on OMAHA BEACH: try there how much it changes the difficulty. Its armor lets 10% of the shots through to whoever drives, and it cannot be destroyed.
- [ ] 🟡 **Vehicles in pieces, measure on the UHD 620**: `sandbox/bench_wallstreet.txt` and `sandbox/bench_bigcity.txt` in PHOTOREAL. If it costs too much, lower `chassis::reach`. Measure BIG CITY in TOASTER too: the new cars add up to 9 draw calls there.
- [ ] 🟡 **Traffic of BIG CITY**: cars still touch the one ahead at low speed in some runs (8 of 160 seeds of 240 s; before, 44, most of them crashes in the crossings).
- [ ] 🟡 **For the missing models, in the engine**: levels of detail for plants, fine wood and other materials, and more materials in the glTF importer.
- [ ] 🔴 **CHIMERA OUTBREAK to the author's taste**: try by hand the difficulty, how fast the infection goes, the dives of the harpies and the reach of the lurkers.
- [ ] 🟡 **CHIMERA OUTBREAK, measure on a real GPU**: it was only drawn with a software renderer (llvmpipe).
- [ ] 🔴 **HIVE WORLD to the author's taste**: try by hand the length and speed of the space flight, handling, difficulty of the swarms and the hive.
- [ ] 🟡 **HIVE WORLD, measure with the PC idle**: `sandbox/bench_hive_world.txt`; the figures in `LASTCONTEXT.md` were taken with other sessions running.
- [ ] 🟡 **Missing models, limit of cost**: at most 5% of the frame rate per phase, a proposal to validate on the UHD 620. Measure `sandbox/bench_interiors.txt` and the market of TOWN first: it went from 188,000 to 563,000 triangles per frame. If it is too much, the goods can change to fewer triangles closer to the camera.
- [ ] 🟢 **Food inside BIG CITY**: its insides are made when the player arrives and forgotten later, so nothing there can be taken yet.
- [ ] 🟢 **Unstable test**: `any_selected_soldier_can_be_controlled_and_the_group_goes_along` failed 1 of 80 runs. It was not checked whether it already failed before the dropship.
- [ ] 🔴 **BIG CITY of 2 x 2 km to the author's taste**: try by hand the highway, beach, forest, farmland and base, and driving from end to end.
- [ ] 🔴 **Doors, lift panel and night life to the author's taste**: try them by hand and listen to the music, which was only checked by tests.
- [x] **BIG CITY, public buildings**: police station, hospital and mall with their own insides (`models/civic.rs`, `models/rooms/civic.rs`).
- [ ] 🔴 **Public buildings of BIG CITY to the author's taste**: walk them by hand, with the moving stairs of the mall (they do not move: they are climbed on foot) and the cells.
- [ ] 🟡 **Public buildings of BIG CITY, measure with the PC idle**: `sandbox/bench_civic.txt`. The figures in `LASTCONTEXT.md` were taken while something else used the GPU.
- [x] **BIG CITY, the rest of the buildings**: houses, flats, offices and shops with insides of their own (`models/rooms/homes.rs`, `models/rooms/work.rs`).
- [ ] 🔴 **Houses, flats, offices and shops of BIG CITY to the author's taste**: walk some of them by hand.
- [ ] 🟢 **Signs of the shops of BIG CITY**: the names on the facades are part of the model and do not match what each shop sells. Lobbies and warehouses keep their simple insides.
- [ ] 🟢 **Light at the top of the inner walls of BIG CITY**: with the sun up, a thin saw-toothed line of light shows where some walls meet the ceiling.
- [x] **BIG CITY, military base**: soldiers (`garrison.rs`) and four kinds of barracks with their insides (`models/rooms/barracks.rs`).
- [ ] 🔴 **Military base of BIG CITY to the author's taste**: walk it by hand, with a car too, and bring creatures to a gate.
- [ ] 🟡 **Military base of BIG CITY, measure with the PC idle**: FPS with the platoon in sight, in both graphics modes.
- [ ] 🟢 **Soldiers of the base**: nobody climbs the towers, they do not take cover, do not talk to the player, and do not mind when the player shoots.
- [x] **BIG CITY, beach**: people under the parasols, on towels, in the water, along the shore and around a net (`beach.rs`).
- [ ] 🔴 **Beach of BIG CITY to the author's taste**: walk it by hand, drive a car over the sand and shoot by the water.
- [ ] 🟡 **Beach of BIG CITY, measure with the PC idle**: FPS with and without people (`beach off`), in both graphics modes.
- [ ] 🟢 **Beach of BIG CITY, details**: no splashes, waves nor sound of the sea; the lifeguard does not leave the hut, and people do not leave the sand for the streets.
- [x] **BIG CITY, highways over the streets** (`models/viaduct.rs`): two viaducts, one over the other, with a ramp at the seafront and one at the side of each; traffic on top and below.
- [ ] 🔴 **Highways of BIG CITY to the author's taste**: drive up the three ramps, get out up there, and walk under them with the camera in third person.
- [ ] 🟢 **Highways of BIG CITY, details**: the traffic only uses the ramp of the seafront; soldiers and vehicles cannot be sent up there with an order (soldiers do follow the player); creatures do not climb; nobody jumps over the walls.
- [ ] 🟢 **Thin solids and the dash**: with the longest frame a dash crosses boxes under 1.36 m thick.
- [ ] 🟢 **Open doors of BIG CITY from the street**: a dark panel shows behind them, because the model of the facade has no hole.
- [ ] 🔴 **Buildings of BIG CITY to the author's taste**: try by hand the lifts, third-person camera in the halls and the time that soldiers take to climb.
- [ ] 🟡 **Enemies in the buildings of BIG CITY**: they do not go in or climb. Orders to a floor or a window do not exist there either.
- [ ] Profile city panel selection and the effect of AUTO on frame pacing across adapters before considering wider support.
- [ ] 🔴 **Build and look at the English texts**: they were changed on a PC without Rust, so `cargo check`, `cargo test` and the tours still have to be run. Look at the HUD of vehicles and construction, and the signs of TOWN (`sandbox/town_tour.txt`).
- [ ] 🔴 **OMAHA BEACH to the author's taste**: try by hand the difficulty, pace of the cinematic, prices and damage of the 1944 weapons.
- [ ] 🟡 **OMAHA BEACH, performance**: 37 FPS in PHOTOREAL and 50 in TOASTER on the UHD 620 (FORTRESS ISLAND: 48 and 68, same run). It is almost all GPU, in the main pass (22 of 24 ms); how much is the sea and how much the soldiers remains to be separated.
- [ ] 🟡 **Sea color in the engine**: `SCATTER` (`common.wgsl`) is fixed and tropical. Normandy needs to be able to pass it from `SceneLook`.
- [ ] 🟢 **1944 uniforms**: they are the modern avatars dyed, with helmet and webbing on top; they keep glasses and vest.
- [ ] 🔴 **RED MESA and TERRAFORMATION to the author's taste**: try by hand the prices, difficulty of the waves and the hive, pace of the cinematic (25 s) and handling of the new vehicles.
- [ ] 🟡 **Without a test**: that whoever follows the player does not stay behind to aim, and that hostiles reach the player anywhere in BIG CITY (one of about 30 is sometimes late). Their tests failed at random (5 of 30 and 3 of 9 runs) and were removed. A new one needs a fixed seed or a measure that tells right from wrong.
- [ ] 🟢 **Closing without a window**: after about 45 s of `--headless` without captures, the process ends with a wgpu error because the GPU was left with frames behind. It happens on any map; with a window it does not.
- [ ] 🔴 **Small bodycam screens**: needs an engine change. Today `Renderer::render` draws a single view per frame and the HUD only accepts colored rectangles. It has to draw a second, small scene into a texture and be able to show it in the HUD.
- [ ] 🟡 **Vehicles and gear to the author's taste**: try by hand the speed, brakes, damage when running people over, flashlight range and goggle prices.
- [ ] 🟢 **What still cannot be driven**: the fighters and armor of FORTRESS ISLAND, and the ships of LV-426 and LV-2 (the same ship can already be flown on TERRAFORMATION).
- [ ] 🟡 **New weapons and melee to the author's taste**: try by hand the damage, prices, push and speed of each stance.
- [ ] 🔴 **LV-2 to the author's taste**: try by hand the difficulty (10 marines and a drone may turn out to be too much), length of the cinematic (56 s) and of the calm (11 s, `CALM` in `civilians.rs`).
- [ ] 🔴 **Big maps to the author's taste**: try by hand the handling of the three aircraft and the boat (also from `V`), and the difficulty of jungle and Antarctica with 16 soldiers.
- [ ] 🔴 **Trees and palms of PHOTOREAL**: measure `sandbox/bench_foliage.txt` and `sandbox/bench_art_shaders.txt` on the UHD 620 and look at the change of level at 32 and 60 m while walking.
- [ ] 🔴 **FORTRESS ISLAND to the author's taste**: shots and pace of the cinematic, and difficulty of the battle with soldiers who shoot.
- [ ] 🔴 **TOWN to the author's taste**: try by hand entering and climbing, orders to windows and roofs, difficulty of the waves and handling of the bulldozer.
- [ ] 🟡 **TOWN, measure with the PC idle**: `sandbox/bench_town.txt`; the figures in `LASTCONTEXT.md` were taken with another session compiling.
- [ ] 🟢 **TOWN, next version**: doors that open, glass that breaks, walls the bulldozer can knock down and drones that enter buildings.
- [ ] 🔴 **BIG CITY to the author's taste**: try by hand the route, camera between buildings, command view and light.
- [ ] 🟡 **BIG CITY, third-person camera**: when running right next to a facade, the cornices and moldings (which stick out of the building's collider) can hide the player.
- [ ] 🟡 **BIG CITY, content**: waves and missions by area. Today it starts without enemies.
- [ ] 🔴 **Inventory to the author's taste**: try it by hand, above all how scarce the ammunition feels now that the soldier under control spends magazines.
- [ ] 🟡 **Inventory, performance**: frame time was not measured in pull request #15. Compare before and after it with the PC idle.
- [ ] 🔴 **Tactics to the author's taste**: try by hand the difficulty of stealth, the ranges of sight, the damage bonus of the postures and how often the squad moves and talks.
- [ ] 🔴 **Enemies to the author's taste**: try by hand the stalker (pace, damage, 1500 HP), how fast the infection goes, whether it should be on by default, and measure both on the UHD 620.
- [ ] 🟡 **Light by place in stealth**: a lamp or a shadow does not change how much somebody shows; darkness is one value per map.
- [ ] 🟡 **`an_ordered_car_makes_its_way_through_the_traffic`** fails on the Linux cloud machine with 6 bumps, also before this branch.
- [ ] 🟢 **Tactics, second version**: hearing through walls, cover inside the buildings of TOWN, grenades thrown by the squad and alarms because of bodies.
- [ ] 🟡 **Enemy riflemen that are flanked** stay in the open place: they only check their cover when its time runs out. `cover::shelter`, which the squad already uses, would tell them.
- [ ] 🟢 **Medics under fire** leave their cover for somebody who still has 79% of health.
- [ ] 🟢 **Turrets in stealth** were not reviewed: they may shoot before anybody is found.
- [ ] 🟢 **Keys left to decide**: `Enter` does not take control of a selected soldier while driving, `B` opens the shop during a cinematic, and `X` in the command view with nothing selected gets in or out of the vehicle at hand.
- [ ] 🟢 **Tactics in `--release`**: the cost was measured with the `iter` profile and other programs running.
- [ ] 🔴 **Traffic and pedestrians to the author's taste**: try by hand the amount, speed, length of the traffic lights and look of the people.
- [ ] 🟡 **`town_tour.txt` sometimes gives black captures or does not finish**: it happened with the squad in the 4-story building (captures 17 to 19). It also happens on the `feat/town` branch; repeating those steps separately works. The cause is still unknown.
- [ ] 🟢 **Measure BIG CITY with 96 vehicles and 72 people** in `--release` and with the machine idle. If it is not enough, lower `CARS` and `PEOPLE` or simplify distant people.
- [ ] 🟢 **Pedestrians and soldiers**: have bullets and cars hurt pedestrians (decide it first) and have soldiers climb.
- [ ] 🟡 **Isolated frames of 100 ms or more waiting for the GPU**: they also appear on WALL STREET and without loading blocks; the cause remains to be found.
- [ ] ⚪ **Editor on BIG CITY**: needs to save by block and object, not by index.
- [ ] 🟢 **Unstable test**: `a_soldier_pushes_away_whoever_comes_close` fails at random every so often (28 of 300 runs; 26 of 300 before the vehicles).
- [ ] 🔴 **WALL STREET to the author's taste**: try by hand the difficulty, light and route of the hordes.
- [ ] 🟢 **WALL STREET**: the mounted machine guns, the armored vehicles and the Humvees are scenery; nobody operates them.
- [ ] 🔴 **Editor to the author's taste**: try by hand the new panel, the mouse and the keys. It was only tried with tests and captures.
- [ ] 🟢 **Editor, compared with zombie-horde-survivors**: several players, locks and links of doors, physical parameters of floating things and fog with a height are missing.
- [ ] 🔴 **PHYSICS LAB to the author's taste**: try by hand the keys, force of explosions and bullets, and compare with and without sleep (`I`).
- [ ] 🔴 **WATER LAB to the author's taste**: try by hand the waves, force of the whirlpool and explosions in the water.
- [ ] 🟢 **The author's formulas in WATER LAB**: still missing are the parallax of the small waves, the neon orbs, the flat mirror and the ice of their demo.
- [ ] 🟡 **Frame rate of WATER LAB**: 26–27 FPS in TOASTER and 22–24 in PHOTOREAL at 1920x1009 on the UHD 620, with either solver: the frame goes in drawing the water, not in the physics. Compare the three styles and optimize `golden_surface` and `light_brake` in the engine.
- [ ] 🟢 **WATER LAB**: the player does not swim, and objects do not splash when they fall. With the Rust solver whatever floats never sleeps; with C17 it does in calm water.
- [ ] 🟢 **Rust solver**: the pyramid of balls shifts 1.8 cm and falls apart without sleep; awake crates are expensive. Solved in the C17 one.
- [ ] 🔴 **Maps of the editor to the author's taste**: try by hand the brushes, the tabs, the weather and the colors of each season.
- [ ] 🟡 **Sculpting in jumps**: the engine only replaces the whole list of meshes, so the ground on screen follows the brush a few times per second (0.2 to 0.5 s per change on a loaded UHD 620). The engine needs to update the vertices of one mesh.
- [ ] 🟡 **Measure the maps of the editor** in `--release` with the machine idle (`sandbox/bench_made_map.txt`): the only figures were taken while other programs were compiling.
- [ ] 🟢 **Crash of the Intel driver when closing**: on a UHD 620, some runs end with a segmentation fault inside `ig9icd64.dll` (OpenGL) during `ExitProcess`, after the game has finished. It also happens on EARTH. Asking the engine not to load OpenGL when Vulkan works may avoid it.
- [x] **Local water in the map editor** — Place and recolor independent elevated surfaces, save and undo their edits, and swim or dive with local visibility and breath. The map-wide sea is optional.
- [ ] **Water renderer** — Add per-body optical flags and palettes, current-frame depth-guarded refraction, localized caustics, interactive wakes, and shoreline wetness in the engine. See [the rendering design](docs/WATER_RENDERING.md).
- [ ] 🟢 **Wind does not move grass or trees**, and the sky of the engine has no cloud cover setting: clouds are objects. Both need the engine.
- [ ] ⚪ **Lights and enemies on the maps that already existed**: their editor still only has objects.
- [ ] 🟢 **Flyable fighters**: today they fly by themselves; `J` only sends them to fly or to land.
- [ ] 🟢 **Civilians**: they do not talk.
- [ ] 🟢 **City with time of day**: NEON SQUARE forces `NIGHT`; the `DAY`/`SUNSET` presets exist but were not adjusted visually.
- [ ] 🟢 **BLACKSTORM clouds**: 200 opaque instances; evaluate impostors or cheap volumetric fog.
- [ ] 🟡 **Dropship in the cinematic with VTOL flames more visible in TOASTER** (the HDR glow only shows in PHOTOREAL).
- [ ] 🟢 **Hitbox of quadruped runners** (approximate hit height `1.18`).
- [ ] 🟢 **Warning cleanup** (`dead_code` / re-exports in `src/engine/mod.rs`, legacy `HumanoidLimb`).
- [ ] 🟢 **Phase 3.3**: parallelize the SoA zombie loop for >2,000 entities.
- [ ] **Audio follow-up**. Check live levels and frame times on the UHD 620. Connect the two crash cues when aircraft destruction events exist. Replace the pitch-shifted wood effects with dedicated recordings.
- [ ] ⚪ **Explosions**: the `Sfx::Boom` sound already exists (the dropship landing uses it) and drums of fuel explode.
- [ ] ⚪ **Final name of the game**: Wiel RTS is a code name.

- [x] Broadleaf decorative plant (`MeshId::BroadleafPlant`, PR #55) integrated as a second catalog plant with distant LODs (`[3084, 1380, 619, 263, 118]` tris) and mixed into building interiors alongside `MeshId::PottedPlant`.
- [ ] Inspect `MeshId::BroadleafPlant` in-game by hand (both `TOASTER` and `PHOTOREAL` / HD pack) and measure interior frame time on UHD 620.

## Leo Ridge experiment (2026-12-28)
- [ ] Playtest the long zoom with a physical mouse. Compare plume overdraw on integrated and dedicated GPUs, including ULTRA and OVERDRIVE. A true local smoke volume would require an engine rendering feature.
- [x] Add LEO RIDGE to the map menu, script the convoy, fit cargo racks, check the scoped shot and compare TOASTER and HIGH on the UHD 620.

## Hollow Station visuals (2027-01-01)

- [x] Integrate the West Hall service corridor pilot and its station lighting. See [the comparison procedure](docs/HOLLOW_VISUAL.md).
- [ ] Play the full mission with the new lighting and review West Hall before extending the architecture to other rooms.
