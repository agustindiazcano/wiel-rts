# LASTCONTEXT.md — Latest Context (Wiel RTS, the game)

> **Last updated**: 2027-01-02
> **Archived history**: Full log through 2026-12-31 (1,223 lines) archived in [docs/LASTCONTEXT_2026-12-31.md](docs/LASTCONTEXT_2026-12-31.md).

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
